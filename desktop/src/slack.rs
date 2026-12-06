use anyhow::{bail, Result};
use serde_json::Value;

#[derive(Clone, Debug)]
pub struct User { pub id: String, pub name: String, pub email: String }
#[derive(Clone, Debug)]
pub struct Channel { pub id: String, pub name: String }

pub struct Slack {
    token: String,
    http: reqwest::Client,
    pub users: Vec<User>,
    pub channels: Vec<Channel>,
}

impl Slack {
    /// Loads the people and channels once at startup so every voice command resolves names locally.
    pub async fn load(token: &str) -> Result<Self> {
        let mut s = Self { token: token.into(), http: reqwest::Client::new(), users: vec![], channels: vec![] };
        for m in s.paged("users.list", &[]).await? {
            if m["deleted"].as_bool() == Some(true) || m["is_bot"].as_bool() == Some(true) || m["id"] == "USLACKBOT" {
                continue;
            }
            let p = &m["profile"];
            let name = [&p["real_name"], &p["display_name"], &m["name"]]
                .iter().filter_map(|v| v.as_str()).find(|v| !v.is_empty()).unwrap_or_default().to_string();
            s.users.push(User { id: m["id"].as_str().unwrap_or_default().into(), name, email: p["email"].as_str().unwrap_or_default().into() });
        }
        for c in s.paged("users.conversations", &[("types", "public_channel,private_channel"), ("exclude_archived", "true")]).await? {
            s.channels.push(Channel { id: c["id"].as_str().unwrap_or_default().into(), name: c["name"].as_str().unwrap_or_default().into() });
        }
        Ok(s)
    }

    async fn paged(&self, method: &str, extra: &[(&str, &str)]) -> Result<Vec<Value>> {
        let key = if method == "users.list" { "members" } else { "channels" };
        let (mut out, mut cursor) = (vec![], String::new());
        loop {
            let mut q: Vec<(&str, &str)> = vec![("limit", "200"), ("cursor", &cursor)];
            q.extend_from_slice(extra);
            let r = self.call(self.http.get(format!("https://slack.com/api/{method}")).query(&q)).await?;
            out.extend(r[key].as_array().cloned().unwrap_or_default());
            cursor = r["response_metadata"]["next_cursor"].as_str().unwrap_or_default().to_string();
            if cursor.is_empty() {
                return Ok(out);
            }
        }
    }

    /// Posts as the user and returns (channel id, message ts). `channel` may be a user id: a DM.
    pub async fn post(&self, channel: &str, text: &str, thread_ts: Option<&str>) -> Result<(String, String)> {
        let mut body = serde_json::json!({"channel": channel, "text": text});
        if let Some(ts) = thread_ts {
            body["thread_ts"] = ts.into();
        }
        let r = self.call(self.http.post("https://slack.com/api/chat.postMessage").json(&body)).await?;
        Ok((r["channel"].as_str().unwrap_or(channel).into(), r["ts"].as_str().unwrap_or_default().into()))
    }

    pub fn name(&self, id: &str) -> String {
        self.users.iter().find(|u| u.id == id).map_or_else(|| id.to_string(), |u| u.name.clone())
    }

    async fn call(&self, req: reqwest::RequestBuilder) -> Result<Value> {
        let r: Value = req.bearer_auth(&self.token).send().await?.json().await?;
        if r["ok"].as_bool() != Some(true) {
            bail!("slack: {}", r["error"].as_str().unwrap_or("unknown error"));
        }
        Ok(r)
    }
}
