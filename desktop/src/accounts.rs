//! Connected accounts, kept only in the OS credential store (Keychain on macOS). Never sent to
//! our servers for storage; the relay only sees a token in transit to check who is connecting.
//! Every call blocks (the store can prompt), so call these off the UI thread.

use anyhow::Result;
use rune::credentials::Credentials;
use serde::{Deserialize, Serialize};

fn service(kind: &str) -> String {
    format!("app.nemo.desktop.{kind}")
}

/// A chat platform account: Slack, Teams, Google Chat or Discord.
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ChatAccount {
    pub provider: String,
    pub token: String,
    pub refresh_token: String,
    /// 0 = the token does not expire
    pub expires_at_ms: i64,
    pub user_id: String,
    pub user_name: String,
    pub team_id: String,
    pub team_name: String,
}

impl ChatAccount {
    pub fn label(&self) -> String {
        format!("{} · {}", self.user_name, self.team_name)
    }
}

impl From<crate::pb::Account> for ChatAccount {
    fn from(a: crate::pb::Account) -> Self {
        Self {
            provider: a.provider,
            token: a.token,
            refresh_token: a.refresh_token,
            expires_at_ms: a.expires_at_ms,
            user_id: a.user_id,
            user_name: a.user_name,
            team_id: a.team_id,
            team_name: a.team_name,
        }
    }
}

pub fn load_chat(provider: &str) -> Result<Option<ChatAccount>> {
    Ok(match Credentials::system().read(&service(provider))? {
        Some(c) => {
            let mut a: ChatAccount = serde_json::from_slice(c.secret())?;
            a.provider = provider.into(); // entries saved before `provider` existed
            Some(a)
        }
        None => None,
    })
}

pub fn save_chat(a: &ChatAccount) -> Result<()> {
    Credentials::system().write(&service(&a.provider), &format!("{}:{}", a.team_id, a.user_id), &serde_json::to_vec(a)?)?;
    Ok(())
}

pub fn forget_chat(provider: &str) -> Result<()> {
    Credentials::system().delete(&service(provider))?;
    Ok(())
}

pub fn load_tracker(kind: &str) -> Result<Option<crate::trackers::Creds>> {
    Ok(match Credentials::system().read(&service(kind))? {
        Some(c) => Some(serde_json::from_slice(c.secret())?),
        None => None,
    })
}

pub fn save_tracker(c: &crate::trackers::Creds) -> Result<()> {
    Credentials::system().write(&service(c.kind()), c.kind(), &serde_json::to_vec(c)?)?;
    Ok(())
}

pub fn forget_tracker(kind: &str) -> Result<()> {
    Credentials::system().delete(&service(kind))?;
    Ok(())
}
