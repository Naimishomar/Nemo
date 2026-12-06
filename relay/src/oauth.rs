//! Brokers "Connect Slack": the app can't hold our Slack app's client_secret, so the relay does the
//! code→token exchange and hands the token straight back to the waiting app. Nothing is stored.

use crate::pb::Account;
use anyhow::{bail, Context, Result};
use axum::extract::{Query, State};
use axum::response::Html;
use serde::Deserialize;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::sync::oneshot;

pub const SCOPES: &str = "chat:write,users:read,users:read.email,channels:read,groups:read";
pub const TTL: Duration = Duration::from_secs(600);

type Waiter = oneshot::Sender<Result<Account, String>>;

pub struct SlackOAuth {
    client_id: String,
    client_secret: String,
    redirect: String,
    http: reqwest::Client,
    pending: Mutex<HashMap<String, (Instant, Waiter)>>,
}

impl SlackOAuth {
    pub fn new(client_id: String, client_secret: String, public_url: &str) -> Self {
        Self {
            client_id,
            client_secret,
            redirect: format!("{}/oauth/slack/callback", public_url.trim_end_matches('/')),
            http: reqwest::Client::new(),
            pending: Mutex::new(HashMap::new()),
        }
    }

    /// Reserves `state` for one sign-in and returns where to send the user plus the answer channel.
    pub fn begin(&self, state: &str) -> Result<(String, oneshot::Receiver<Result<Account, String>>)> {
        if state.len() < 32 || !state.bytes().all(|b| b.is_ascii_alphanumeric()) {
            bail!("state must be >= 32 alphanumeric chars");
        }
        let mut p = self.pending.lock().unwrap();
        p.retain(|_, (t, _)| t.elapsed() < TTL);
        if p.contains_key(state) {
            bail!("state already in use");
        }
        let (tx, rx) = oneshot::channel();
        p.insert(state.to_string(), (Instant::now(), tx));
        let url = reqwest::Url::parse_with_params(
            "https://slack.com/oauth/v2/authorize",
            &[("client_id", self.client_id.as_str()), ("user_scope", SCOPES), ("redirect_uri", &self.redirect), ("state", state)],
        )?;
        Ok((url.into(), rx))
    }

    pub fn forget(&self, state: &str) {
        self.pending.lock().unwrap().remove(state);
    }

    async fn exchange(&self, code: &str) -> Result<Account> {
        let r: serde_json::Value = self.http.post("https://slack.com/api/oauth.v2.access")
            .form(&[("client_id", self.client_id.as_str()), ("client_secret", &self.client_secret), ("code", code), ("redirect_uri", &self.redirect)])
            .send().await?.json().await?;
        if r["ok"].as_bool() != Some(true) {
            bail!("slack: {}", r["error"].as_str().unwrap_or("exchange failed"));
        }
        let u = &r["authed_user"];
        let token = u["access_token"].as_str().context("no user token: add user scopes to the Slack app")?;
        let user_id = u["id"].as_str().unwrap_or_default().to_string();
        // Name for the UI; auth.test with the fresh token confirms it works too.
        let who: serde_json::Value = self.http.post("https://slack.com/api/auth.test").bearer_auth(token).send().await?.json().await?;
        Ok(Account {
            provider: "slack".into(),
            token: token.into(),
            user_id,
            user_name: who["user"].as_str().unwrap_or_default().into(),
            team_id: r["team"]["id"].as_str().unwrap_or_default().into(),
            team_name: r["team"]["name"].as_str().unwrap_or_default().into(),
        })
    }
}

#[derive(Deserialize)]
pub struct Callback {
    code: Option<String>,
    state: Option<String>,
    error: Option<String>,
}

pub async fn callback(State(o): State<Arc<SlackOAuth>>, Query(q): Query<Callback>) -> Html<String> {
    let Some(waiter) = q.state.as_deref().and_then(|s| o.pending.lock().unwrap().remove(s)).map(|(_, w)| w) else {
        return Html(page("This sign-in link expired. Press Connect in Nemo again."));
    };
    let result = match (q.code, q.error) {
        (Some(code), None) => o.exchange(&code).await.map_err(|e| e.to_string()),
        (_, err) => Err(err.unwrap_or_else(|| "cancelled".into())),
    };
    let ok = result.is_ok();
    let _ = waiter.send(result);
    Html(if ok { page("Slack connected. You can close this tab and go back to Nemo.") } else { page("Slack was not connected. Go back to Nemo and try again.") })
}

fn page(msg: &str) -> String {
    format!("<!doctype html><meta charset=utf-8><title>Nemo</title><body style=\"font:16px -apple-system,sans-serif;display:grid;place-items:center;height:90vh;color:#16181d\"><p>{msg}</p>")
}
