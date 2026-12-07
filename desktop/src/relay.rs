//! Long-lived gRPC stream to nemo-relay: posts go out, deliveries and receipts come in.
//! Reconnects with backoff; unconfirmed posts are resent (the relay dedupes by client_id).

use crate::pb::{
    client_frame, link_event, relay_client::RelayClient, server_frame, Account, Ack, AckKind, Auth, ClientFrame, Delivery, Directory, DiscordPostRequest,
    Hello, LinkRequest, Post, Receipt, RefreshRequest, Task, TasksRequest,
};
use anyhow::Result;
use std::sync::Mutex;
use std::time::Duration;
use tokio::sync::{mpsc, watch};
use tokio_stream::wrappers::ReceiverStream;
use tonic::transport::{ClientTlsConfig, Endpoint};

pub enum Inbound {
    Delivery(Delivery),
    Receipt(Receipt),
}

#[derive(Default)]
pub struct Relay {
    live: Mutex<Option<mpsc::Sender<ClientFrame>>>,
    pending: Mutex<Vec<Post>>,
}

fn cf(k: client_frame::Kind) -> ClientFrame {
    ClientFrame { kind: Some(k) }
}

impl Relay {
    pub fn post(&self, p: Post) {
        self.pending.lock().unwrap().push(p.clone());
        if let Some(tx) = self.live.lock().unwrap().as_ref() {
            let _ = tx.try_send(cf(client_frame::Kind::Post(p)));
        }
    }

    pub fn ack(&self, seq: u64, kind: AckKind, note: &str) {
        if let Some(tx) = self.live.lock().unwrap().as_ref() {
            let _ = tx.try_send(cf(client_frame::Kind::Ack(Ack { seq, kind: kind as i32, note: note.into() })));
        }
    }

    /// Stays connected while `auth` holds an account; reconnects when it changes or drops.
    pub async fn run(&self, url: String, mut auth: watch::Receiver<Option<Auth>>, on: impl Fn(Inbound) + Send + Sync) {
        let mut backoff = Duration::from_millis(250);
        loop {
            let Some(a) = auth.borrow_and_update().clone() else {
                if auth.changed().await.is_err() {
                    return;
                }
                continue;
            };
            let r = tokio::select! {
                r = self.session(&url, a, &on) => r,
                _ = auth.changed() => Ok(()),
            };
            match r {
                Ok(()) => backoff = Duration::from_millis(250),
                Err(e) => eprintln!("[nemo] relay: {e:#}; retry in {backoff:?}"),
            }
            *self.live.lock().unwrap() = None;
            tokio::time::sleep(backoff).await;
            backoff = (backoff * 2).min(Duration::from_secs(15));
        }
    }

    async fn session(&self, url: &str, auth: Auth, on: &impl Fn(Inbound)) -> Result<()> {
        let mut client = client(url).await?;
        let (tx, rx) = mpsc::channel(256);
        tx.send(cf(client_frame::Kind::Hello(Hello { auth: Some(auth) }))).await?;
        for p in self.pending.lock().unwrap().iter() {
            tx.try_send(cf(client_frame::Kind::Post(p.clone())))?;
        }
        let mut inbound = client.session(ReceiverStream::new(rx)).await?.into_inner();
        *self.live.lock().unwrap() = Some(tx);
        while let Some(f) = inbound.message().await? {
            match f.kind {
                Some(server_frame::Kind::Welcome(w)) => eprintln!("[nemo] relay connected as {}", w.name),
                Some(server_frame::Kind::Posted(p)) => self.pending.lock().unwrap().retain(|x| x.client_id != p.client_id),
                Some(server_frame::Kind::Delivery(d)) => on(Inbound::Delivery(d)),
                Some(server_frame::Kind::Receipt(r)) => on(Inbound::Receipt(r)),
                None => {}
            }
        }
        Ok(())
    }
}

async fn client(url: &str) -> Result<RelayClient<tonic::transport::Channel>> {
    let mut ep = Endpoint::from_shared(url.to_string())?
        .tcp_nodelay(true)
        .http2_keep_alive_interval(Duration::from_secs(20))
        .keep_alive_while_idle(true);
    if url.starts_with("https://") {
        ep = ep.tls_config(ClientTlsConfig::new().with_native_roots())?;
    }
    Ok(RelayClient::new(ep.connect().await?))
}

/// "Connect": asks the relay for the sign-in URL, hands it to `open`, then waits for the
/// user to approve in the browser and returns the account.
pub async fn link(url: &str, provider: &str, state: &str, login: Option<crate::pb::Login>, open: impl FnOnce(String)) -> Result<Account> {
    let mut events = client(url).await?.link(LinkRequest { provider: provider.into(), state: state.into(), login }).await?.into_inner();
    let mut open = Some(open);
    while let Some(ev) = events.message().await? {
        match ev.kind {
            Some(link_event::Kind::AuthorizeUrl(u)) => {
                if let Some(f) = open.take() {
                    f(u);
                }
            }
            Some(link_event::Kind::Account(a)) => return Ok(a),
            None => {}
        }
    }
    anyhow::bail!("sign-in ended without an account")
}

/// The handoff records this user sent, owns or is the escalation contact for.
pub async fn tasks(url: &str, auth: Auth) -> Result<Vec<Task>> {
    Ok(client(url).await?.tasks(TasksRequest { auth: Some(auth) }).await?.into_inner().tasks)
}

pub async fn refresh(url: &str, provider: &str, refresh_token: &str) -> Result<Account> {
    Ok(client(url).await?.refresh(RefreshRequest { provider: provider.into(), refresh_token: refresh_token.into() }).await?.into_inner())
}

pub async fn discord_directory(url: &str, auth: Auth) -> Result<Directory> {
    Ok(client(url).await?.discord_directory(auth).await?.into_inner())
}

pub async fn discord_post(url: &str, auth: Auth, channel: &str, text: &str, reply_to: &str) -> Result<(String, String)> {
    let req = DiscordPostRequest { auth: Some(auth), channel: channel.into(), text: text.into(), reply_to: reply_to.into() };
    let r = client(url).await?.discord_post(req).await?.into_inner();
    Ok((r.channel_id, r.message_id))
}
