//! Everything the relay keeps lives in R2: handoff records (`tasks/`) and frames waiting for
//! offline laptops (`inbox/`). Every key starts its last segment with a creation-time seq in
//! nanoseconds, so the retention sweep can tell its age from the key alone.

use anyhow::{bail, Result};
use rusty_s3::{actions::ListObjectsV2, Bucket, Credentials, S3Action, UrlStyle};
use std::time::Duration;

pub const RETENTION: Duration = Duration::from_secs(30 * 24 * 3600);
const SIGN_FOR: Duration = Duration::from_secs(60);

pub fn task_key(team: &str, seq: u64) -> String {
    format!("tasks/{team}/{seq:020}.pb")
}

pub fn inbox_prefix(team: &str, user: &str) -> String {
    format!("inbox/{team}/{user}/")
}

/// `delivery` frames stay until the laptop acks DELIVERED; status frames go once handed over.
pub fn inbox_key(team: &str, user: &str, task: u64, uniq: u64, delivery: bool) -> String {
    format!("inbox/{team}/{user}/{task:020}-{uniq:020}-{}.pb", if delivery { "d" } else { "s" })
}

/// The creation seq (ns since epoch) at the start of a key's last segment.
pub fn seq_of(key: &str) -> Option<u64> {
    key.rsplit('/').next()?.get(..20)?.parse().ok()
}

pub enum Store {
    R2 { bucket: Bucket, creds: Credentials, http: reqwest::Client },
    #[cfg(test)]
    Memory(std::sync::Mutex<std::collections::BTreeMap<String, Vec<u8>>>),
}

impl Store {
    pub fn r2(account: &str, bucket: &str, key: &str, secret: &str) -> Result<Self> {
        let endpoint = format!("https://{account}.r2.cloudflarestorage.com").parse()?;
        Ok(Self::R2 {
            bucket: Bucket::new(endpoint, UrlStyle::Path, bucket.to_string(), "auto")?,
            creds: Credentials::new(key, secret),
            http: reqwest::Client::new(),
        })
    }

    pub async fn put(&self, key: &str, body: Vec<u8>) -> Result<()> {
        match self {
            Self::R2 { bucket, creds, http } => {
                let url = bucket.put_object(Some(creds), key).sign(SIGN_FOR);
                check(http.put(url.as_str()).body(body).send().await?, key).await.map(|_| ())
            }
            #[cfg(test)]
            Self::Memory(m) => {
                m.lock().unwrap().insert(key.into(), body);
                Ok(())
            }
        }
    }

    pub async fn get(&self, key: &str) -> Result<Option<Vec<u8>>> {
        match self {
            Self::R2 { bucket, creds, http } => {
                let r = http.get(bucket.get_object(Some(creds), key).sign(SIGN_FOR).as_str()).send().await?;
                if r.status() == reqwest::StatusCode::NOT_FOUND {
                    return Ok(None);
                }
                Ok(Some(check(r, key).await?.bytes().await?.to_vec()))
            }
            #[cfg(test)]
            Self::Memory(m) => Ok(m.lock().unwrap().get(key).cloned()),
        }
    }

    pub async fn delete(&self, key: &str) -> Result<()> {
        match self {
            Self::R2 { bucket, creds, http } => {
                let url = bucket.delete_object(Some(creds), key).sign(SIGN_FOR);
                check(http.delete(url.as_str()).send().await?, key).await.map(|_| ())
            }
            #[cfg(test)]
            Self::Memory(m) => {
                m.lock().unwrap().remove(key);
                Ok(())
            }
        }
    }

    /// Keys under `prefix`, oldest first (keys carry a zero-padded seq).
    pub async fn list(&self, prefix: &str) -> Result<Vec<String>> {
        match self {
            Self::R2 { bucket, creds, http } => {
                let (mut out, mut token) = (vec![], None::<String>);
                loop {
                    let mut action = bucket.list_objects_v2(Some(creds));
                    action.with_prefix(prefix);
                    if let Some(t) = &token {
                        action.with_continuation_token(t.clone());
                    }
                    let r = check(http.get(action.sign(SIGN_FOR).as_str()).send().await?, prefix).await?;
                    let page = ListObjectsV2::parse_response(&r.text().await?)?;
                    out.extend(page.contents.into_iter().map(|c| c.key));
                    match page.next_continuation_token {
                        Some(t) => token = Some(t),
                        None => return Ok(out),
                    }
                }
            }
            #[cfg(test)]
            Self::Memory(m) => Ok(m.lock().unwrap().keys().filter(|k| k.starts_with(prefix)).cloned().collect()),
        }
    }
}

async fn check(r: reqwest::Response, what: &str) -> Result<reqwest::Response> {
    if !r.status().is_success() {
        bail!("R2 {what}: {} {}", r.status(), r.text().await.unwrap_or_default());
    }
    Ok(r)
}
