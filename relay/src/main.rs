//! nemo-relay: pushes messages between Nemo laptops, keeps the handoff record, and runs
//! follow-ups: reminds the owner when no acknowledgment came, then tells the escalation contact.
//! Everything it keeps is in R2 and is deleted 30 days after it was created; its memory is only a
//! cache of R2. User tokens are never stored: one is used per connection to learn who it is.

mod oauth;
mod store;

pub mod pb {
    tonic::include_proto!("nemo.v1");
}

use anyhow::{bail, Context, Result};
use pb::{
    client_frame, link_event, server_frame, AckKind, Account, Auth, ClientFrame, Delivery, DeliveryKind, Directory, DiscordPostRequest,
    DiscordPosted, Entry, LinkEvent, LinkRequest, Named, Pending, Posted, Receipt, RefreshRequest, ServerFrame, Task, TaskList, TaskState,
    TasksRequest, Welcome,
};
use prost::Message;
use std::collections::{HashMap, HashSet};
use std::pin::Pin;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, RwLock};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use store::Store;
use tokio::sync::{mpsc, Mutex as AsyncMutex};
use tokio_stream::{wrappers::ReceiverStream, Stream, StreamExt};
use tonic::{Request, Response, Status, Streaming};

type Tx = mpsc::Sender<Result<ServerFrame, Status>>;

/// Reminders sent before escalating.
const MAX_REMINDERS: u32 = 2;
const TICK: Duration = Duration::from_secs(30);
const DEDUPE: Duration = Duration::from_secs(600);

#[derive(Clone, Debug)]
pub struct Identity {
    /// "{provider}:{team}", so ids from different platforms never mix
    pub team: String,
    pub user: String,
    pub name: String,
    pub team_raw: String,
    pub team_name: String,
    /// the Nemo account behind this call, "google:riya@acme.com" or "github:riya"
    pub login: String,
}

impl Identity {
    fn key(&self) -> String {
        user_key(&self.team, &self.user)
    }
}

fn user_key(team: &str, user: &str) -> String {
    format!("{team}:{user}")
}

fn now_ns() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos() as u64
}

fn now_ms() -> i64 {
    (now_ns() / 1_000_000) as i64
}

fn frame(k: server_frame::Kind) -> ServerFrame {
    ServerFrame { kind: Some(k) }
}

fn delivery(t: &Task, kind: DeliveryKind) -> Delivery {
    Delivery {
        seq: t.seq,
        from: t.from.clone(),
        from_name: t.from_name.clone(),
        channel: t.channel.clone(),
        text: t.text.clone(),
        at_ms: now_ms(),
        ticket_key: t.ticket_key.clone(),
        ticket_url: t.ticket_url.clone(),
        kind: kind as i32,
    }
}

pub struct Hub {
    store: Store,
    // ponytail: one RwLock over all peers; shard by user key if contention ever shows in a profile.
    peers: RwLock<HashMap<String, Vec<Tx>>>,
    // ponytail: every record of the last 30 days cached in RAM, writes serialized by this lock;
    // fine for a few teams, move to per-team locks and lazy loading when it isn't.
    tasks: AsyncMutex<HashMap<u64, Task>>,
    /// (user key, task seq) with a delivery parked in R2, so a DELIVERED ack knows to clean up
    parked: Mutex<HashSet<(String, u64)>>,
    dedupe: Mutex<HashMap<(String, String), (u64, Instant)>>,
    last: AtomicU64,
}

impl Hub {
    pub fn new(store: Store) -> Self {
        Self { store, peers: RwLock::default(), tasks: AsyncMutex::default(), parked: Mutex::default(), dedupe: Mutex::default(), last: AtomicU64::new(0) }
    }

    /// Unique and close to the creation time in ns, so a key's seq tells its age.
    fn seq(&self) -> u64 {
        let now = now_ns();
        let prev = self.last.try_update(Ordering::Relaxed, Ordering::Relaxed, |l| Some(l.max(now - 1) + 1)).unwrap();
        prev.max(now - 1) + 1
    }

    /// Fills the cache from R2 and drops anything past retention.
    pub async fn load(&self) -> Result<usize> {
        let mut tasks = self.tasks.lock().await;
        for key in self.store.list("tasks/").await? {
            if self.expired(&key) {
                self.store.delete(&key).await?;
                continue;
            }
            if let Some(raw) = self.store.get(&key).await? {
                let t = Task::decode(raw.as_slice())?;
                tasks.insert(t.seq, t);
            }
        }
        Ok(tasks.len())
    }

    fn expired(&self, key: &str) -> bool {
        store::seq_of(key).map_or(false, |seq| now_ns().saturating_sub(seq) > store::RETENTION.as_nanos() as u64)
    }

    /// Deletes every record and parked frame older than the retention window.
    pub async fn sweep(&self) -> Result<usize> {
        let mut n = 0;
        for key in self.store.list("inbox/").await?.into_iter().chain(self.store.list("tasks/").await?) {
            if self.expired(&key) {
                self.store.delete(&key).await?;
                n += 1;
            }
        }
        let cutoff = now_ns().saturating_sub(store::RETENTION.as_nanos() as u64);
        self.tasks.lock().await.retain(|seq, _| *seq > cutoff);
        Ok(n)
    }

    fn push(&self, key: &str, f: &ServerFrame) -> bool {
        let peers = self.peers.read().unwrap();
        let mut sent = false;
        for tx in peers.get(key).into_iter().flatten() {
            sent |= tx.try_send(Ok(f.clone())).is_ok();
        }
        sent
    }

    /// Live if the laptop is online, else parked in R2 for when it comes back.
    async fn deliver(&self, team: &str, user: &str, task: u64, f: ServerFrame) -> Result<()> {
        if self.push(&user_key(team, user), &f) {
            return Ok(());
        }
        let is_delivery = matches!(f.kind, Some(server_frame::Kind::Delivery(_)));
        let body = Pending { team: team.into(), to: user.into(), frame: Some(f) }.encode_to_vec();
        self.store.put(&store::inbox_key(team, user, task, self.seq(), is_delivery), body).await.context("could not park frame for offline laptop")?;
        if is_delivery {
            self.parked.lock().unwrap().insert((user_key(team, user), task));
        }
        Ok(())
    }

    async fn save(&self, t: &Task) -> Result<()> {
        self.store.put(&store::task_key(&t.team, t.seq), t.encode_to_vec()).await.context("could not save the handoff record")
    }

    async fn receipt(&self, t: &Task, kind: AckKind, by: &str, by_name: &str, note: String) -> Result<()> {
        let r = Receipt { seq: t.seq, by: by.into(), by_name: by_name.into(), kind: kind as i32, note, at_ms: now_ms(), task: Some(t.clone()) };
        self.deliver(&t.team, &t.from, t.seq, frame(server_frame::Kind::Receipt(r))).await
    }

    /// Registers a device, then hands it whatever waited in R2 while it was offline.
    pub async fn attach(&self, id: &Identity, tx: Tx) -> Result<()> {
        let _ = tx.try_send(Ok(frame(server_frame::Kind::Welcome(Welcome { user_id: id.user.clone(), name: id.name.clone() }))));
        self.peers.write().unwrap().entry(id.key()).or_default().push(tx.clone());
        for key in self.store.list(&store::inbox_prefix(&id.team, &id.user)).await? {
            let raw = match self.store.get(&key).await? {
                Some(raw) if !self.expired(&key) => raw,
                _ => {
                    self.store.delete(&key).await?;
                    continue;
                }
            };
            let Some(f) = Pending::decode(raw.as_slice())?.frame else { continue };
            if let Some(server_frame::Kind::Delivery(d)) = &f.kind {
                self.parked.lock().unwrap().insert((id.key(), d.seq));
            } else {
                self.store.delete(&key).await?;
            }
            let _ = tx.try_send(Ok(f));
        }
        Ok(())
    }

    pub fn detach(&self, id: &Identity) {
        let mut peers = self.peers.write().unwrap();
        if let Some(v) = peers.get_mut(&id.key()) {
            v.retain(|tx| !tx.is_closed());
            if v.is_empty() {
                peers.remove(&id.key());
            }
        }
    }

    pub async fn post(&self, from: &Identity, p: pb::Post) -> Result<Posted> {
        if p.text.is_empty() || p.client_id.is_empty() {
            bail!("post needs client_id and text");
        }
        if p.follow_up_ms < 0 || (p.follow_up_ms > 0 && p.follow_up_ms < 60_000) {
            bail!("follow-up must be at least a minute");
        }
        if p.follow_up_ms > 0 && p.to.is_empty() {
            bail!("a follow-up needs someone to own the task");
        }
        let dedupe_key = (from.key(), p.client_id.clone());
        {
            let mut d = self.dedupe.lock().unwrap();
            d.retain(|_, (_, t)| t.elapsed() < DEDUPE);
            if let Some((seq, _)) = d.get(&dedupe_key) {
                return Ok(Posted { client_id: p.client_id, seq: *seq });
            }
        }
        let now = now_ms();
        let t = Task {
            seq: self.seq(),
            team: from.team.clone(),
            from: from.user.clone(),
            from_name: from.name.clone(),
            from_login: from.login.clone(),
            to: p.to,
            channel: p.channel,
            text: p.text,
            created_ms: now,
            ticket_key: p.ticket_key,
            ticket_url: p.ticket_url,
            follow_up_ms: p.follow_up_ms,
            escalate_to: p.escalate_to,
            chat_channel_id: p.chat_channel_id,
            chat_message_id: p.chat_message_id,
            state: TaskState::Open as i32,
            next_check_ms: if p.follow_up_ms > 0 { now + p.follow_up_ms } else { 0 },
            history: vec![Entry { at_ms: now, kind: AckKind::AckUnspecified as i32, by_name: from.name.clone(), note: String::new() }],
            ..Default::default()
        };
        let mut tasks = self.tasks.lock().await;
        // Online recipients get it before the record is written: the hop stays in memory.
        for u in &t.to {
            self.deliver(&t.team, u, t.seq, frame(server_frame::Kind::Delivery(delivery(&t, DeliveryKind::Message)))).await?;
        }
        self.save(&t).await?;
        let seq = t.seq;
        tasks.insert(seq, t);
        drop(tasks);
        self.dedupe.lock().unwrap().insert(dedupe_key, (seq, Instant::now()));
        Ok(Posted { client_id: p.client_id, seq })
    }

    async fn task(&self, tasks: &mut HashMap<u64, Task>, team: &str, seq: u64) -> Result<()> {
        if !tasks.contains_key(&seq) {
            let raw = self.store.get(&store::task_key(team, seq)).await?.with_context(|| format!("unknown or expired task {seq}"))?;
            tasks.insert(seq, Task::decode(raw.as_slice())?);
        }
        Ok(())
    }

    pub async fn ack(&self, by: &Identity, a: pb::Ack) -> Result<()> {
        let kind = AckKind::try_from(a.kind).unwrap_or(AckKind::AckUnspecified);
        let changes_state = matches!(kind, AckKind::Accepted | AckKind::Busy | AckKind::Done);
        if !(changes_state || matches!(kind, AckKind::Delivered | AckKind::Heard)) {
            bail!("ack kind must be DELIVERED, HEARD, ACCEPTED, BUSY or DONE");
        }
        let mut tasks = self.tasks.lock().await;
        self.task(&mut tasks, &by.team, a.seq).await?;
        let t = tasks.get_mut(&a.seq).unwrap();
        let owner = t.to.contains(&by.user);
        if t.team != by.team || !(owner || (t.escalate_to == by.user && !changes_state)) {
            bail!("not a recipient of {}", a.seq);
        }
        if kind == AckKind::Delivered && self.parked.lock().unwrap().remove(&(by.key(), a.seq)) {
            let prefix = format!("{}{:020}-", store::inbox_prefix(&by.team, &by.user), a.seq);
            for key in self.store.list(&prefix).await? {
                if key.ends_with("-d.pb") {
                    self.store.delete(&key).await?;
                }
            }
        }
        t.history.push(Entry { at_ms: now_ms(), kind: kind as i32, by_name: by.name.clone(), note: a.note.clone() });
        if changes_state {
            t.state = match kind {
                AckKind::Accepted => TaskState::Accepted,
                AckKind::Busy => TaskState::Busy,
                _ => TaskState::Done,
            } as i32;
            t.next_check_ms = 0; // an answer arrived: no more reminders
            t.owner_name = by.name.clone();
        }
        let t = t.clone();
        self.save(&t).await?;
        drop(tasks);
        self.receipt(&t, kind, &by.user, &by.name, a.note).await
    }

    /// Runs due follow-ups: remind the owner while unanswered, then tell the escalation contact.
    pub async fn tick(&self, now: i64) -> Result<()> {
        let mut tasks = self.tasks.lock().await;
        let due: Vec<u64> = tasks.values().filter(|t| t.next_check_ms > 0 && t.next_check_ms <= now).map(|t| t.seq).collect();
        for seq in due {
            let t = tasks.get_mut(&seq).unwrap();
            let action = if t.state != TaskState::Open as i32 {
                None
            } else if t.reminders < MAX_REMINDERS {
                t.reminders += 1;
                t.next_check_ms = now + t.follow_up_ms;
                Some(AckKind::Reminded)
            } else if !t.escalate_to.is_empty() && !t.escalated {
                t.escalated = true;
                Some(AckKind::Escalated)
            } else {
                None
            };
            if action != Some(AckKind::Reminded) {
                t.next_check_ms = 0;
            }
            let Some(kind) = action else {
                let t = t.clone();
                self.save(&t).await?;
                continue;
            };
            t.history.push(Entry { at_ms: now, kind: kind as i32, by_name: "Nemo".into(), note: String::new() });
            let t = t.clone();
            self.save(&t).await?;
            let (targets, dkind) = match kind {
                AckKind::Reminded => (t.to.clone(), DeliveryKind::Reminder),
                _ => (vec![t.escalate_to.clone()], DeliveryKind::Escalation),
            };
            for u in &targets {
                self.deliver(&t.team, u, t.seq, frame(server_frame::Kind::Delivery(delivery(&t, dkind)))).await?;
            }
            self.receipt(&t, kind, &targets[0], "", String::new()).await?;
        }
        Ok(())
    }

    pub async fn list(&self, id: &Identity) -> Vec<Task> {
        let tasks = self.tasks.lock().await;
        let mut out: Vec<Task> = tasks
            .values()
            .filter(|t| t.team == id.team && (t.from == id.user || t.to.contains(&id.user) || t.escalate_to == id.user))
            .cloned()
            .collect();
        out.sort_by(|a, b| b.seq.cmp(&a.seq));
        out.truncate(200);
        out
    }
}

struct Service {
    hub: Arc<Hub>,
    oauth: Arc<oauth::OAuth>,
}

impl Service {
    /// The Nemo account first, then the chat platform account. Every call goes through here.
    async fn who(&self, a: Option<Auth>) -> Result<Identity, Status> {
        let a = a.ok_or_else(|| Status::unauthenticated("auth required"))?;
        let login = self.signed_in(a.login.as_ref()).await?;
        let mut id = self.oauth.identify(&a.provider, &a.token, &a.team).await.map_err(|e| Status::unauthenticated(e.to_string()))?;
        id.login = login.name;
        Ok(id)
    }

    async fn signed_in(&self, l: Option<&pb::Login>) -> Result<Identity, Status> {
        let l = l.ok_or_else(|| Status::unauthenticated("sign in to Nemo first"))?;
        self.oauth.login(&l.provider, &l.token).await.map_err(|e| Status::unauthenticated(format!("{e:#}")))
    }
}

#[tonic::async_trait]
impl pb::relay_server::Relay for Service {
    type SessionStream = Pin<Box<dyn Stream<Item = Result<ServerFrame, Status>> + Send>>;
    type LinkStream = Pin<Box<dyn Stream<Item = Result<LinkEvent, Status>> + Send>>;

    async fn link(&self, req: Request<LinkRequest>) -> Result<Response<Self::LinkStream>, Status> {
        let r = req.into_inner();
        if !oauth::LOGINS.contains(&r.provider.as_str()) {
            self.signed_in(r.login.as_ref()).await?;
        }
        let (url, answer) = self.oauth.begin(&r.provider, &r.state).map_err(|e| Status::invalid_argument(e.to_string()))?;
        let (tx, rx) = mpsc::channel(2);
        let (oauth, state) = (self.oauth.clone(), r.state);
        tokio::spawn(async move {
            let _ = tx.send(Ok(LinkEvent { kind: Some(link_event::Kind::AuthorizeUrl(url)) })).await;
            let out = match tokio::time::timeout(oauth::TTL, answer).await {
                Ok(Ok(Ok(account))) => Ok(LinkEvent { kind: Some(link_event::Kind::Account(account)) }),
                Ok(Ok(Err(e))) => Err(Status::permission_denied(e)),
                _ => Err(Status::deadline_exceeded("sign-in not finished in time")),
            };
            oauth.forget(&state);
            let _ = tx.send(out).await;
        });
        Ok(Response::new(Box::pin(ReceiverStream::new(rx))))
    }

    async fn tasks(&self, req: Request<TasksRequest>) -> Result<Response<TaskList>, Status> {
        let id = self.who(req.into_inner().auth).await?;
        Ok(Response::new(TaskList { tasks: self.hub.list(&id).await }))
    }

    async fn refresh(&self, req: Request<RefreshRequest>) -> Result<Response<Account>, Status> {
        let r = req.into_inner();
        self.oauth.refresh(&r.provider, &r.refresh_token).await.map(Response::new).map_err(|e| Status::unauthenticated(e.to_string()))
    }

    async fn discord_directory(&self, req: Request<Auth>) -> Result<Response<Directory>, Status> {
        let auth = req.into_inner();
        let guild = auth.team.clone();
        self.who(Some(auth)).await?;
        let (channels, users) = self.oauth.discord_directory(&guild).await.map_err(|e| Status::internal(e.to_string()))?;
        let named = |v: Vec<(String, String)>| v.into_iter().map(|(id, name)| Named { id, name, email: String::new() }).collect();
        Ok(Response::new(Directory { channels: named(channels), users: named(users) }))
    }

    async fn discord_post(&self, req: Request<DiscordPostRequest>) -> Result<Response<DiscordPosted>, Status> {
        let r = req.into_inner();
        let guild = r.auth.as_ref().map(|a| a.team.clone()).unwrap_or_default();
        let id = self.who(r.auth).await?;
        let (channel_id, message_id) = self.oauth.discord_post(&guild, &id.name, &r.channel, &r.text, &r.reply_to).await.map_err(|e| Status::internal(e.to_string()))?;
        Ok(Response::new(DiscordPosted { channel_id, message_id }))
    }

    async fn session(&self, req: Request<Streaming<ClientFrame>>) -> Result<Response<Self::SessionStream>, Status> {
        let mut inbound = req.into_inner();
        let Some(Ok(ClientFrame { kind: Some(client_frame::Kind::Hello(h)) })) = inbound.next().await else {
            return Err(Status::invalid_argument("first frame must be Hello"));
        };
        let id = self.who(h.auth).await?;
        let (tx, rx) = mpsc::channel(256);
        self.hub.attach(&id, tx.clone()).await.map_err(|e| Status::internal(e.to_string()))?;

        let hub = self.hub.clone();
        tokio::spawn(async move {
            while let Some(Ok(f)) = inbound.next().await {
                let r = match f.kind {
                    Some(client_frame::Kind::Post(p)) => hub.post(&id, p).await.map(|posted| {
                        let _ = tx.try_send(Ok(frame(server_frame::Kind::Posted(posted))));
                    }),
                    Some(client_frame::Kind::Ack(a)) => hub.ack(&id, a).await,
                    _ => Ok(()),
                };
                if let Err(e) = r {
                    let _ = tx.try_send(Err(Status::invalid_argument(e.to_string())));
                }
            }
            drop(tx);
            hub.detach(&id);
        });
        Ok(Response::new(Box::pin(ReceiverStream::new(rx))))
    }
}

fn env(k: &str) -> Result<String> {
    std::env::var(k).ok().filter(|v| !v.trim().is_empty()).with_context(|| format!("missing env {k} (see .env.example)"))
}

/// Each provider is on when all of its variables are set, off when none are; half-set fails.
fn providers() -> Result<oauth::OAuth> {
    let groups: [(&'static str, &[&str]); 6] = [
        ("slack", &["SLACK_CLIENT_ID", "SLACK_CLIENT_SECRET"]),
        ("teams", &["MS_CLIENT_ID", "MS_CLIENT_SECRET"]),
        ("gchat", &["GOOGLE_CLIENT_ID", "GOOGLE_CLIENT_SECRET"]),
        ("google", &["GOOGLE_CLIENT_ID", "GOOGLE_CLIENT_SECRET"]),
        ("discord", &["DISCORD_CLIENT_ID", "DISCORD_CLIENT_SECRET", "DISCORD_BOT_TOKEN"]),
        ("github", &["GITHUB_CLIENT_ID", "GITHUB_CLIENT_SECRET"]),
    ];
    let mut apps = HashMap::new();
    let mut bot = None;
    for (provider, keys) in groups {
        let vals: Vec<Option<String>> = keys.iter().map(|k| env(k).ok()).collect();
        if vals.iter().all(Option::is_none) {
            continue;
        }
        if let Some(i) = vals.iter().position(Option::is_none) {
            bail!("{provider} is half set up: missing env {}", keys[i]);
        }
        let v: Vec<String> = vals.into_iter().flatten().collect();
        if provider == "discord" {
            bot = Some(v[2].clone());
        }
        apps.insert(provider, oauth::App { client_id: v[0].clone(), client_secret: v[1].clone() });
    }
    if !oauth::PROVIDERS.iter().any(|p| apps.contains_key(p)) {
        bail!("set up at least one of Slack, Teams, Google Chat or Discord (see .env.example)");
    }
    if !oauth::LOGINS.iter().any(|p| apps.contains_key(p)) {
        bail!("set up Google or GitHub sign-in (see .env.example)");
    }
    Ok(oauth::OAuth::new(apps, bot, &env("NEMO_PUBLIC_URL")?))
}

#[tokio::main]
async fn main() -> Result<()> {
    let _ = dotenvy::dotenv();
    let addr: std::net::SocketAddr = env("NEMO_RELAY_ADDR")?.parse()?;
    let store = Store::r2(&env("R2_ACCOUNT_ID")?, &env("R2_BUCKET")?, &env("R2_ACCESS_KEY_ID")?, &env("R2_SECRET_ACCESS_KEY")?)?;
    let oauth = Arc::new(providers()?);
    eprintln!("[relay] providers: {}", oauth.enabled().join(", "));

    // HTTP/1.1 too, so the browser's OAuth redirect works behind proxies and tunnels (ngrok)
    // that speak HTTP/1.1 to the upstream; gRPC still uses HTTP/2.
    let mut server = tonic::transport::Server::builder()
        .accept_http1(true)
        .tcp_nodelay(true)
        .http2_keepalive_interval(Some(Duration::from_secs(20)));
    match (env("NEMO_TLS_CERT"), env("NEMO_TLS_KEY")) {
        (Ok(c), Ok(k)) => {
            let id = tonic::transport::Identity::from_pem(std::fs::read(c)?, std::fs::read(k)?);
            server = server.tls_config(tonic::transport::ServerTlsConfig::new().identity(id))?;
        }
        _ if addr.ip().is_loopback() => eprintln!("[relay] no TLS: loopback only, local dev"),
        _ => bail!("NEMO_TLS_CERT and NEMO_TLS_KEY are required on a non-loopback address"),
    }

    let hub = Arc::new(Hub::new(store));
    eprintln!("[relay] {} handoff records loaded from R2", hub.load().await.context("R2 not reachable")?);
    let ticker = hub.clone();
    tokio::spawn(async move {
        let mut last_sweep = Instant::now() - Duration::from_secs(86_400);
        loop {
            if let Err(e) = ticker.tick(now_ms()).await {
                eprintln!("[relay] follow-ups: {e:#}");
            }
            if last_sweep.elapsed() > Duration::from_secs(3600) {
                match ticker.sweep().await {
                    Ok(n) => eprintln!("[relay] retention: deleted {n} objects older than 30 days"),
                    Err(e) => eprintln!("[relay] retention: {e:#}"),
                }
                last_sweep = Instant::now();
            }
            tokio::time::sleep(TICK).await;
        }
    });

    let svc = Service { hub, oauth: oauth.clone() };
    // gRPC for the app plus one plain HTTPS route for the browser's OAuth redirect, on one port.
    let web = axum::Router::new().route("/oauth/{provider}/callback", axum::routing::get(oauth::callback)).with_state(oauth);
    let routes = tonic::service::Routes::from(web).add_service(pb::relay_server::RelayServer::new(svc));
    eprintln!("[relay] listening on {addr}");
    server
        .add_routes(routes)
        .serve_with_shutdown(addr, async { let _ = tokio::signal::ctrl_c().await; })
        .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn who(u: &str) -> Identity {
        Identity { team: "slack:T1".into(), user: u.into(), name: u.into(), team_raw: "T1".into(), team_name: String::new(), login: format!("github:{u}") }
    }

    fn keys(hub: &Hub, prefix: &str) -> Vec<String> {
        match &hub.store {
            Store::Memory(m) => m.lock().unwrap().keys().filter(|k| k.starts_with(prefix)).cloned().collect(),
            _ => unreachable!(),
        }
    }

    async fn next(rx: &mut mpsc::Receiver<Result<ServerFrame, Status>>) -> server_frame::Kind {
        rx.recv().await.unwrap().unwrap().kind.unwrap()
    }

    fn post(id: &str, follow_up_ms: i64, escalate_to: &str) -> pb::Post {
        pb::Post { client_id: id.into(), to: vec!["UA".into()], channel: "devops".into(), text: "staging deploy karo".into(), follow_up_ms, escalate_to: escalate_to.into(), ..Default::default() }
    }

    #[test]
    fn oauth_state_is_single_use_and_strict() {
        let app = |id: &str| oauth::App { client_id: id.into(), client_secret: "secret".into() };
        let o = oauth::OAuth::new(HashMap::from([("slack", app("cid")), ("discord", app("dcid"))]), Some("bot".into()), "https://relay.example.com/");
        assert_eq!(o.enabled(), vec!["slack", "discord"]);
        assert!(o.begin("slack", "short").is_err());
        assert!(o.begin("teams", &"b".repeat(40)).is_err(), "provider not set up");
        let state = "a".repeat(40);
        let (url, _rx) = o.begin("slack", &state).unwrap();
        assert!(url.starts_with("https://slack.com/oauth/v2/authorize?client_id=cid&user_scope=chat%3Awrite"));
        assert!(url.contains("redirect_uri=https%3A%2F%2Frelay.example.com%2Foauth%2Fslack%2Fcallback"));
        assert!(!url.contains("secret"), "client secret never goes to the browser");
        assert!(o.begin("slack", &state).is_err(), "a state can't be reused while pending");
        o.forget(&state);
        assert!(o.begin("slack", &state).is_ok());
        let (url, _rx) = o.begin("discord", &"c".repeat(40)).unwrap();
        assert!(url.contains("scope=identify+bot") && url.contains("permissions=199680") && url.contains("%2Foauth%2Fdiscord%2Fcallback"));
    }

    #[tokio::test]
    async fn nemo_sign_in_is_google_or_github_only() {
        let app = |id: &str| oauth::App { client_id: id.into(), client_secret: "secret".into() };
        let o = oauth::OAuth::new(HashMap::from([("slack", app("cid")), ("github", app("ghid"))]), None, "https://relay.example.com");
        assert_eq!(o.enabled(), vec!["slack", "github"]);
        let (url, _rx) = o.begin("github", &"d".repeat(40)).unwrap();
        assert!(url.starts_with("https://github.com/login/oauth/authorize?client_id=ghid&scope=read%3Auser+user%3Aemail"));
        assert!(url.contains("%2Foauth%2Fgithub%2Fcallback"));
        assert!(o.begin("google", &"e".repeat(40)).is_err(), "google sign-in not set up");
        // a chat token is never a Nemo sign-in, and an empty one is refused without a network call
        assert!(o.login("slack", "xoxp-1").await.is_err());
        assert!(o.login("github", "").await.is_err());
    }

    #[tokio::test]
    async fn records_offline_replay_and_live_hop() {
        let hub = Hub::new(Store::Memory(Default::default()));
        let (riya, abhinav) = (who("UV"), who("UA"));
        let (vtx, mut vrx) = mpsc::channel(512);
        hub.attach(&riya, vtx).await.unwrap();
        next(&mut vrx).await; // welcome

        // Abhinav offline: the record is written and the delivery parked.
        let first = hub.post(&riya, post("c1", 0, "")).await.unwrap();
        assert_eq!(hub.post(&riya, post("c1", 0, "")).await.unwrap().seq, first.seq, "retry is idempotent");
        assert_eq!(keys(&hub, "tasks/").len(), 1);
        assert_eq!(keys(&hub, "inbox/").len(), 1);

        let (atx, mut arx) = mpsc::channel(512);
        hub.attach(&abhinav, atx).await.unwrap();
        next(&mut arx).await;
        let server_frame::Kind::Delivery(d) = next(&mut arx).await else { panic!("no replay") };
        assert_eq!(d.seq, first.seq);
        hub.ack(&abhinav, pb::Ack { seq: d.seq, kind: AckKind::Delivered as i32, note: String::new() }).await.unwrap();
        assert!(keys(&hub, "inbox/").is_empty(), "parked copy deleted once delivered");
        let server_frame::Kind::Receipt(r) = next(&mut vrx).await else { panic!("no receipt") };
        assert_eq!(r.task.unwrap().history.len(), 2, "created + delivered");
        assert!(hub.ack(&riya, pb::Ack { seq: d.seq, kind: AckKind::Done as i32, note: String::new() }).await.is_err(), "only recipients ack");

        let mut times = vec![];
        for i in 0..200 {
            let t = Instant::now();
            hub.post(&riya, post(&format!("p{i}"), 0, "")).await.unwrap();
            next(&mut arx).await;
            times.push(t.elapsed());
        }
        times.sort();
        println!("post→delivery p50 {:?} p99 {:?} (incl. record write to in-memory store)", times[100], times[198]);
        assert_eq!(hub.list(&abhinav).await.len(), 200, "newest 200 of 201");
        assert!(hub.list(&who("UX")).await.is_empty(), "others see nothing");
    }

    #[tokio::test]
    async fn follow_up_reminds_twice_then_escalates_and_stops_on_answer() {
        let hub = Hub::new(Store::Memory(Default::default()));
        let (riya, abhinav, rahul) = (who("UV"), who("UA"), who("UR"));
        let (vtx, mut vrx) = mpsc::channel(64);
        let (atx, mut arx) = mpsc::channel(64);
        hub.attach(&riya, vtx).await.unwrap();
        hub.attach(&abhinav, atx).await.unwrap();
        next(&mut vrx).await;
        next(&mut arx).await;

        let hour = 3_600_000;
        assert!(hub.post(&riya, post("bad", 1000, "")).await.is_err(), "sub-minute follow-up refused");
        let p = hub.post(&riya, post("t1", hour, "UR")).await.unwrap();
        next(&mut arx).await; // the message itself
        let t0 = hub.tasks.lock().await[&p.seq].created_ms;

        hub.tick(t0 + hour - 1).await.unwrap();
        assert!(arx.try_recv().is_err(), "nothing before it's due");

        for n in 1..=2 {
            hub.tick(t0 + n * hour).await.unwrap();
            let server_frame::Kind::Delivery(d) = next(&mut arx).await else { panic!() };
            assert_eq!(d.kind, DeliveryKind::Reminder as i32);
            let server_frame::Kind::Receipt(r) = next(&mut vrx).await else { panic!() };
            assert_eq!((r.kind, r.task.unwrap().reminders), (AckKind::Reminded as i32, n as u32));
        }

        // Rahul is offline: the escalation waits for him in R2.
        hub.tick(t0 + 3 * hour).await.unwrap();
        let server_frame::Kind::Receipt(r) = next(&mut vrx).await else { panic!() };
        assert_eq!(r.kind, AckKind::Escalated as i32);
        assert_eq!(keys(&hub, "inbox/slack:T1/UR/").len(), 1);
        let (rtx, mut rrx) = mpsc::channel(8);
        hub.attach(&rahul, rtx).await.unwrap();
        next(&mut rrx).await;
        let server_frame::Kind::Delivery(d) = next(&mut rrx).await else { panic!() };
        assert_eq!(d.kind, DeliveryKind::Escalation as i32);
        assert!(hub.ack(&rahul, pb::Ack { seq: d.seq, kind: AckKind::Accepted as i32, note: String::new() }).await.is_err(), "escalation contact can't close it");

        hub.tick(t0 + 10 * hour).await.unwrap();
        assert!(arx.try_recv().is_err(), "nothing after escalation");

        // A second task answered before it's due is never reminded.
        let p2 = hub.post(&riya, post("t2", hour, "UR")).await.unwrap();
        next(&mut arx).await;
        hub.ack(&abhinav, pb::Ack { seq: p2.seq, kind: AckKind::Accepted as i32, note: "5 baje tak".into() }).await.unwrap();
        let server_frame::Kind::Receipt(r) = next(&mut vrx).await else { panic!() };
        assert_eq!((r.note.as_str(), r.task.unwrap().state), ("5 baje tak", TaskState::Accepted as i32));
        hub.tick(t0 + 100 * hour).await.unwrap();
        assert!(arx.try_recv().is_err(), "accepted: no reminders");
    }

    #[tokio::test]
    async fn retention_deletes_after_30_days_and_survives_restart() {
        let store = Store::Memory(Default::default());
        let old = now_ns() - store::RETENTION.as_nanos() as u64 - 1;
        store.put(&store::task_key("slack:T1", old), Task { seq: old, team: "slack:T1".into(), ..Default::default() }.encode_to_vec()).await.unwrap();
        store.put(&store::inbox_key("slack:T1", "UA", old, old, true), vec![]).await.unwrap();
        let hub = Hub::new(store);
        hub.post(&who("UV"), post("fresh", 0, "")).await.unwrap();
        assert_eq!(hub.sweep().await.unwrap(), 2);
        assert_eq!(keys(&hub, "tasks/").len(), 1, "fresh record kept");

        // A restart reloads the record from R2.
        let Hub { store, .. } = hub;
        let hub = Hub::new(store);
        assert_eq!(hub.load().await.unwrap(), 1);
    }
}
