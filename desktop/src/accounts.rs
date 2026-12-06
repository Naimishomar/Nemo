//! Connected accounts, kept only in the OS credential store (Keychain on macOS). Never sent to
//! our servers for storage; the relay only sees a token in transit to verify who is connecting.
//! Every call blocks (the store can prompt), so call these off the UI thread.

use anyhow::Result;
use rune::credentials::Credentials;
use serde::{Deserialize, Serialize};

const SLACK: &str = "app.nemo.desktop.slack";

#[derive(Clone, Serialize, Deserialize)]
pub struct SlackAccount {
    pub token: String,
    pub user_id: String,
    pub user_name: String,
    pub team_id: String,
    pub team_name: String,
}

impl SlackAccount {
    pub fn label(&self) -> String {
        format!("{} · {}", self.user_name, self.team_name)
    }
}

pub fn load_slack() -> Result<Option<SlackAccount>> {
    Ok(match Credentials::system().read(SLACK)? {
        Some(c) => Some(serde_json::from_slice(c.secret())?),
        None => None,
    })
}

pub fn save_slack(a: &SlackAccount) -> Result<()> {
    Credentials::system().write(SLACK, &format!("{}:{}", a.team_id, a.user_id), &serde_json::to_vec(a)?)?;
    Ok(())
}

pub fn forget_slack() -> Result<()> {
    Credentials::system().delete(SLACK)?;
    Ok(())
}

fn tracker_service(kind: &str) -> String {
    format!("app.nemo.desktop.{kind}")
}

pub fn load_tracker(kind: &str) -> Result<Option<crate::trackers::Creds>> {
    Ok(match Credentials::system().read(&tracker_service(kind))? {
        Some(c) => Some(serde_json::from_slice(c.secret())?),
        None => None,
    })
}

pub fn save_tracker(c: &crate::trackers::Creds) -> Result<()> {
    Credentials::system().write(&tracker_service(c.kind()), c.kind(), &serde_json::to_vec(c)?)?;
    Ok(())
}

pub fn forget_tracker(kind: &str) -> Result<()> {
    Credentials::system().delete(&tracker_service(kind))?;
    Ok(())
}
