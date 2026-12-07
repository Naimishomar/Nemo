//! The chat platforms a user connects: Slack, Microsoft Teams, Google Chat and Discord.
//! Each loads its people and channels once, so voice commands resolve names locally, and posts
//! as the user (Discord: as Nemo's bot through the relay, since Discord lets only bots post).

use crate::accounts::{self, ChatAccount};
use crate::relay;
use anyhow::{bail, Result};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, RwLock};

pub const PROVIDERS: [&str; 4] = ["slack", "teams", "gchat", "discord"];

pub fn title(provider: &str) -> &'static str {
    match provider {
        "slack" => "Slack",
        "teams" => "Microsoft Teams",
        "gchat" => "Google Chat",
        _ => "Discord",
    }
}

#[derive(Clone, Debug)]
pub struct User {
    pub id: String,
    pub name: String,
    pub email: String,
}

#[derive(Clone, Debug)]
pub struct Channel {
    /// Slack channel id, "team/channel" for Teams, "spaces/…" for Google Chat, Discord channel id
    pub id: String,
    pub name: String,
}

fn now_ms() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as i64
}

fn s(v: &Value) -> String {
    v.as_str().unwrap_or_default().to_string()
}

fn html_escape(t: &str) -> String {
    t.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

/// The Nemo account (Google or GitHub). Every relay call carries it; None = signed out.
pub static LOGIN: std::sync::RwLock<Option<Arc<Auth>>> = std::sync::RwLock::new(None);

pub fn signed_in() -> bool {
    LOGIN.read().unwrap().is_some()
}

/// The Nemo sign-in for a relay call, refreshed first if it is about to expire.
pub async fn login() -> Result<crate::pb::Login> {
    let a = LOGIN.read().unwrap().clone().ok_or_else(|| anyhow::anyhow!("sign in to Nemo first"))?;
    let token = a.token().await?;
    Ok(crate::pb::Login { provider: a.account().await.provider, token })
}

/// A connected account. Tokens that expire (Teams, Google, Discord) are refreshed through the
/// relay, which holds the client secret, and the new token goes back into the keychain.
pub struct Auth {
    relay_url: String,
    acc: tokio::sync::Mutex<ChatAccount>,
}

impl Auth {
    pub fn new(relay_url: &str, acc: ChatAccount) -> Self {
        Self { relay_url: relay_url.into(), acc: tokio::sync::Mutex::new(acc) }
    }

    pub async fn account(&self) -> ChatAccount {
        self.acc.lock().await.clone()
    }

    pub async fn token(&self) -> Result<String> {
        let mut a = self.acc.lock().await;
        if a.expires_at_ms > 0 && a.expires_at_ms - now_ms() < 5 * 60_000 {
            let n = relay::refresh(&self.relay_url, &a.provider, &a.refresh_token).await?;
            a.token = n.token;
            if !n.refresh_token.is_empty() {
                a.refresh_token = n.refresh_token;
            }
            a.expires_at_ms = n.expires_at_ms;
            let saved = a.clone();
            tokio::task::spawn_blocking(move || accounts::save_chat(&saved)).await??;
        }
        Ok(a.token.clone())
    }

    /// For relay calls: who we are on this platform.
    pub async fn relay_auth(&self) -> Result<crate::pb::Auth> {
        let token = self.token().await?;
        let login = Some(login().await?);
        let a = self.acc.lock().await;
        Ok(crate::pb::Auth { provider: a.provider.clone(), token, team: a.team_id.clone(), login })
    }
}

/// Who a message tags.
#[derive(Clone, Copy)]
pub enum Mention<'a> {
    None,
    User(&'a User),
    /// the whole channel ("@all")
    Everyone,
}

pub struct Chat {
    pub provider: &'static str,
    pub auth: Arc<Auth>,
    http: reqwest::Client,
    pub users: Vec<User>,
    pub channels: Vec<Channel>,
    /// channel id -> member user ids, for "which of Abhinav's groups?". A channel missing here
    /// has unknown members (Slack fills in the background; Discord never: everyone sees all).
    members: RwLock<HashMap<String, HashSet<String>>>,
}

const GRAPH: &str = "https://graph.microsoft.com/v1.0";
const GCHAT: &str = "https://chat.googleapis.com/v1";

impl Chat {
    pub async fn load(provider: &'static str, auth: Arc<Auth>) -> Result<Self> {
        let mut c = Self { provider, auth, http: reqwest::Client::new(), users: vec![], channels: vec![], members: RwLock::default() };
        match provider {
            "slack" => c.load_slack().await?,
            "teams" => c.load_teams().await?,
            "gchat" => c.load_gchat().await?,
            _ => c.load_discord().await?,
        }
        Ok(c)
    }

    pub fn name(&self, id: &str) -> String {
        self.users.iter().find(|u| u.id == id).map_or_else(|| id.to_string(), |u| u.name.clone())
    }

    pub fn user(&self, id: &str) -> User {
        self.users.iter().find(|u| u.id == id).cloned().unwrap_or(User { id: id.into(), name: id.into(), email: String::new() })
    }

    /// The channels `user` is in, for asking where to tag them. When no membership is known on
    /// this platform at all, every channel.
    pub fn channels_with(&self, user: &str) -> Vec<Channel> {
        let m = self.members.read().unwrap();
        if m.is_empty() {
            return self.channels.clone();
        }
        self.channels.iter().filter(|c| m.get(&c.id).is_some_and(|ids| ids.contains(user))).cloned().collect()
    }

    /// Slack lists members per channel, one call each: fetched after connecting, off the voice
    /// path, so asking "which group?" later is a memory lookup.
    pub async fn load_members(self: Arc<Self>) {
        use futures_util::StreamExt;
        if self.provider != "slack" {
            return;
        }
        let ids: Vec<String> = self.channels.iter().map(|c| c.id.clone()).collect();
        futures_util::stream::iter(ids)
            .for_each_concurrent(4, |id| {
                let me = self.clone();
                async move {
                    for attempt in 0..3u64 {
                        match me.slack_paged("conversations.members", "members", &[("channel", &id)]).await {
                            Ok(v) => {
                                let set = v.iter().filter_map(|m| m.as_str().map(String::from)).collect();
                                me.members.write().unwrap().insert(id, set);
                                return;
                            }
                            // Slack allows ~100 of these a minute; back off and retry.
                            Err(e) if e.to_string().contains("ratelimited") => tokio::time::sleep(std::time::Duration::from_secs(5 * (attempt + 1))).await,
                            Err(e) => {
                                eprintln!("[nemo] slack members {id}: {e:#}");
                                return;
                            }
                        }
                    }
                }
            })
            .await;
        eprintln!("[nemo] slack: members of {} channels", self.members.read().unwrap().len());
    }

    /// Only Slack posts a DM to a person; the others need a channel.
    pub fn can_dm(&self) -> bool {
        self.provider == "slack"
    }

    /// A ticket link in this platform's message format.
    pub fn link(&self, url: &str, label: &str) -> String {
        match self.provider {
            "slack" => format!("<{url}|{label}>"),
            "discord" => format!("[{label}](<{url}>)"),
            _ => format!("{label}: {url}"),
        }
    }

    /// Posts `text`, tagging `mention` first, as a reply in `thread` when given. Returns the
    /// channel and the id a later reply should thread under.
    pub async fn post(&self, channel: &str, mention: Mention<'_>, text: &str, thread: Option<&str>) -> Result<(String, String)> {
        match self.provider {
            "slack" => {
                let text = match mention {
                    Mention::User(u) => format!("<@{}> {text}", u.id),
                    Mention::Everyone => format!("<!channel> {text}"),
                    Mention::None => text.to_string(),
                };
                let mut body = json!({"channel": channel, "text": text});
                if let Some(ts) = thread {
                    body["thread_ts"] = ts.into();
                }
                let r = self.slack(self.http.post("https://slack.com/api/chat.postMessage").json(&body)).await?;
                Ok((r["channel"].as_str().unwrap_or(channel).into(), s(&r["ts"])))
            }
            "teams" => {
                let Some((team, ch)) = channel.split_once('/') else { bail!("bad Teams channel id") };
                let content = html_escape(text).replace('\n', "<br>");
                let (name, mentioned) = match mention {
                    Mention::User(u) => (u.name.clone(), Some(json!({"user": {"id": u.id, "displayName": u.name, "userIdentityType": "aadUser"}}))),
                    Mention::Everyone => {
                        let name = self.channels.iter().find(|c| c.id == channel).and_then(|c| c.name.split(" / ").nth(1)).unwrap_or("channel").to_string();
                        (name.clone(), Some(json!({"conversation": {"id": ch, "displayName": name, "conversationIdentityType": "channel"}})))
                    }
                    Mention::None => (String::new(), None),
                };
                let body = match mentioned {
                    Some(m) => json!({
                        "body": {"contentType": "html", "content": format!("<at id=\"0\">{}</at> {content}", html_escape(&name))},
                        "mentions": [{"id": 0, "mentionText": name, "mentioned": m}],
                    }),
                    None => json!({"body": {"contentType": "html", "content": content}, "mentions": []}),
                };
                let url = match thread {
                    Some(m) => format!("{GRAPH}/teams/{team}/channels/{ch}/messages/{m}/replies"),
                    None => format!("{GRAPH}/teams/{team}/channels/{ch}/messages"),
                };
                let r = self.bearer(self.http.post(url).json(&body)).await?;
                Ok((channel.to_string(), thread.map_or_else(|| s(&r["id"]), String::from)))
            }
            "gchat" => {
                let text = match mention {
                    Mention::User(u) => format!("<users/{}> {text}", u.id),
                    Mention::Everyone => format!("<users/all> {text}"),
                    Mention::None => text.to_string(),
                };
                let mut body = json!({"text": text});
                let mut url = format!("{GCHAT}/{channel}/messages");
                if let Some(t) = thread {
                    body["thread"] = json!({"name": t});
                    url.push_str("?messageReplyOption=REPLY_MESSAGE_FALLBACK_TO_NEW_THREAD");
                }
                let r = self.bearer(self.http.post(url).json(&body)).await?;
                Ok((channel.to_string(), s(&r["thread"]["name"])))
            }
            _ => {
                let text = match mention {
                    Mention::User(u) => format!("<@{}> {text}", u.id),
                    Mention::Everyone => format!("@everyone {text}"),
                    Mention::None => text.to_string(),
                };
                let auth = self.auth.relay_auth().await?;
                relay::discord_post(&self.auth.relay_url, auth, channel, &text, thread.unwrap_or_default()).await
            }
        }
    }

    // ---- Slack ------------------------------------------------------------------------------

    async fn slack(&self, req: reqwest::RequestBuilder) -> Result<Value> {
        let r: Value = req.bearer_auth(self.auth.token().await?).send().await?.json().await?;
        if r["ok"].as_bool() != Some(true) {
            bail!("slack: {}", r["error"].as_str().unwrap_or("unknown error"));
        }
        Ok(r)
    }

    async fn slack_paged(&self, method: &str, key: &str, extra: &[(&str, &str)]) -> Result<Vec<Value>> {
        let (mut out, mut cursor) = (vec![], String::new());
        loop {
            let mut q: Vec<(&str, &str)> = vec![("limit", "200"), ("cursor", &cursor)];
            q.extend_from_slice(extra);
            let r = self.slack(self.http.get(format!("https://slack.com/api/{method}")).query(&q)).await?;
            out.extend(r[key].as_array().cloned().unwrap_or_default());
            cursor = s(&r["response_metadata"]["next_cursor"]);
            if cursor.is_empty() {
                return Ok(out);
            }
        }
    }

    async fn load_slack(&mut self) -> Result<()> {
        for m in self.slack_paged("users.list", "members", &[]).await? {
            if m["deleted"].as_bool() == Some(true) || m["is_bot"].as_bool() == Some(true) || m["id"] == "USLACKBOT" {
                continue;
            }
            let p = &m["profile"];
            let name = [&p["real_name"], &p["display_name"], &m["name"]].iter().filter_map(|v| v.as_str()).find(|v| !v.is_empty()).unwrap_or_default().to_string();
            self.users.push(User { id: s(&m["id"]), name, email: s(&p["email"]) });
        }
        for c in self.slack_paged("users.conversations", "channels", &[("types", "public_channel,private_channel"), ("exclude_archived", "true")]).await? {
            self.channels.push(Channel { id: s(&c["id"]), name: s(&c["name"]) });
        }
        Ok(())
    }

    // ---- Teams and Google (bearer + paging) ---------------------------------------------------

    async fn bearer(&self, req: reqwest::RequestBuilder) -> Result<Value> {
        let r = req.bearer_auth(self.auth.token().await?).send().await?;
        let status = r.status();
        let v: Value = r.json().await.unwrap_or(Value::Null);
        if !status.is_success() {
            let msg = v["error"]["message"].as_str().unwrap_or_default();
            bail!("{} {status}: {msg}", title(self.provider));
        }
        Ok(v)
    }

    /// Graph's `@odata.nextLink` paging.
    async fn graph_all(&self, url: String) -> Result<Vec<Value>> {
        let (mut out, mut next) = (vec![], Some(url));
        while let Some(u) = next {
            let r = self.bearer(self.http.get(u)).await?;
            out.extend(r["value"].as_array().cloned().unwrap_or_default());
            next = r["@odata.nextLink"].as_str().map(String::from);
        }
        Ok(out)
    }

    async fn load_teams(&mut self) -> Result<()> {
        let mut people: HashMap<String, User> = HashMap::new();
        for team in self.graph_all(format!("{GRAPH}/me/joinedTeams")).await? {
            let (tid, tname) = (s(&team["id"]), s(&team["displayName"]));
            let mut in_team = HashSet::new();
            for m in self.graph_all(format!("{GRAPH}/teams/{tid}/members")).await? {
                let id = s(&m["userId"]);
                if !id.is_empty() {
                    in_team.insert(id.clone());
                    people.entry(id.clone()).or_insert(User { id, name: s(&m["displayName"]), email: s(&m["email"]) });
                }
            }
            // ponytail: standard channels share the team's members; private channels list their own (/channels/{id}/members) if that matters.
            for ch in self.graph_all(format!("{GRAPH}/teams/{tid}/channels")).await? {
                let id = format!("{tid}/{}", s(&ch["id"]));
                self.members.get_mut().unwrap().insert(id.clone(), in_team.clone());
                self.channels.push(Channel { id, name: format!("{tname} / {}", s(&ch["displayName"])) });
            }
        }
        self.users = people.into_values().collect();
        Ok(())
    }

    /// Google's `nextPageToken` paging.
    async fn google_all(&self, url: &str, key: &str) -> Result<Vec<Value>> {
        let (mut out, mut token) = (vec![], String::new());
        loop {
            let sep = if url.contains('?') { '&' } else { '?' };
            let page = if token.is_empty() { url.to_string() } else { format!("{url}{sep}pageToken={token}") };
            let r = self.bearer(self.http.get(page)).await?;
            out.extend(r[key].as_array().cloned().unwrap_or_default());
            token = s(&r["nextPageToken"]);
            if token.is_empty() {
                return Ok(out);
            }
        }
    }

    async fn load_gchat(&mut self) -> Result<()> {
        let spaces = self.google_all(&format!("{GCHAT}/spaces?pageSize=1000"), "spaces").await?;
        let mut ids: Vec<String> = vec![];
        // ponytail: members of the first 50 named spaces; page further if people go missing.
        for sp in spaces.iter().filter(|sp| s(&sp["spaceType"]) == "SPACE").take(50) {
            let name = s(&sp["name"]);
            self.channels.push(Channel { id: name.clone(), name: s(&sp["displayName"]) });
            let mut in_space = HashSet::new();
            for m in self.google_all(&format!("{GCHAT}/{name}/members?pageSize=1000"), "memberships").await? {
                if s(&m["member"]["type"]) == "HUMAN" {
                    if let Some(id) = m["member"]["name"].as_str().and_then(|n| n.strip_prefix("users/")) {
                        in_space.insert(id.to_string());
                        if !ids.iter().any(|x| x == id) {
                            ids.push(id.to_string());
                        }
                    }
                }
            }
            self.members.get_mut().unwrap().insert(name, in_space);
        }
        // Chat gives ids only; names and emails come from the Workspace directory.
        for chunk in ids.chunks(200) {
            let mut q: Vec<(&str, String)> = chunk.iter().map(|id| ("resourceNames", format!("people/{id}"))).collect();
            q.push(("personFields", "names,emailAddresses".into()));
            q.push(("sources", "READ_SOURCE_TYPE_PROFILE".into()));
            q.push(("sources", "READ_SOURCE_TYPE_DOMAIN_CONTACT".into()));
            let r = self.bearer(self.http.get("https://people.googleapis.com/v1/people:batchGet").query(&q)).await?;
            for p in r["responses"].as_array().cloned().unwrap_or_default() {
                let person = &p["person"];
                let id = s(&p["requestedResourceName"]).trim_start_matches("people/").to_string();
                let name = s(&person["names"][0]["displayName"]);
                if !name.is_empty() {
                    self.users.push(User { id, name, email: s(&person["emailAddresses"][0]["value"]) });
                }
            }
        }
        Ok(())
    }

    async fn load_discord(&mut self) -> Result<()> {
        let auth = self.auth.relay_auth().await?;
        let d = relay::discord_directory(&self.auth.relay_url, auth).await?;
        self.channels = d.channels.into_iter().map(|c| Channel { id: c.id, name: c.name }).collect();
        self.users = d.users.into_iter().map(|u| User { id: u.id, name: u.name, email: u.email }).collect();
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn links_and_escaping() {
        let chat = |p: &'static str| Chat { provider: p, auth: Arc::new(Auth::new("http://x", ChatAccount::default())), http: reqwest::Client::new(), users: vec![], channels: vec![], members: RwLock::default() };
        assert_eq!(chat("slack").link("https://j/1", "DEVOPS-1"), "<https://j/1|DEVOPS-1>");
        assert_eq!(chat("discord").link("https://j/1", "DEVOPS-1"), "[DEVOPS-1](<https://j/1>)");
        assert_eq!(chat("teams").link("https://j/1", "DEVOPS-1"), "DEVOPS-1: https://j/1");
        assert!(chat("slack").can_dm() && !chat("teams").can_dm());
        assert_eq!(html_escape("<b>&"), "&lt;b&gt;&amp;");
        assert_eq!(chat("gchat").user("42").name, "42", "unknown ids still render");

        let mut c = chat("slack");
        c.channels = vec![Channel { id: "C1".into(), name: "acme".into() }, Channel { id: "C2".into(), name: "devops".into() }];
        assert_eq!(c.channels_with("U1").len(), 2, "no membership known: every channel");
        c.members.get_mut().unwrap().insert("C2".into(), ["U1".to_string()].into());
        let with: Vec<String> = c.channels_with("U1").into_iter().map(|c| c.name).collect();
        assert_eq!(with, ["devops"]);
    }
}
