//! Ticket trackers the user connects in the app: Plane, Jira and Linear. Credentials come from the
//! keychain (see accounts.rs); calls go straight from this laptop to the tracker.

use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

pub const KINDS: [&str; 3] = ["plane", "jira", "linear"];

#[derive(Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Creds {
    /// `url`: https://app.plane.so or a self-hosted Plane
    Plane { url: String, workspace: String, api_key: String },
    /// `site`: yourco, yourco.atlassian.net or its full URL
    Jira { site: String, email: String, token: String },
    Linear { api_key: String },
}

impl Creds {
    pub fn kind(&self) -> &'static str {
        match self {
            Self::Plane { .. } => "plane",
            Self::Jira { .. } => "jira",
            Self::Linear { .. } => "linear",
        }
    }

    /// Builds credentials from the Connect form, in `fields(kind)` order.
    pub fn from_form(kind: &str, v: &[String]) -> Result<Self> {
        let v: Vec<String> = v.iter().map(|s| s.trim().to_string()).collect();
        if v.iter().any(String::is_empty) {
            bail!("fill in every field");
        }
        Ok(match kind {
            "plane" => Self::Plane { url: v[0].clone(), workspace: v[1].clone(), api_key: v[2].clone() },
            "jira" => Self::Jira { site: v[0].clone(), email: v[1].clone(), token: v[2].clone() },
            "linear" => Self::Linear { api_key: v[0].clone() },
            _ => bail!("unknown tracker {kind}"),
        })
    }
}

pub fn title(kind: &str) -> &'static str {
    match kind {
        "plane" => "Plane",
        "jira" => "Jira",
        _ => "Linear",
    }
}

/// The Connect form: (label, placeholder, secret).
pub fn fields(kind: &str) -> &'static [(&'static str, &'static str, bool)] {
    match kind {
        "plane" => &[("Plane URL", "https://app.plane.so", false), ("Workspace slug", "acme", false), ("API key", "Profile › API tokens", true)],
        "jira" => &[("Jira site", "yourco.atlassian.net", false), ("Email", "you@yourco.com", false), ("API token", "id.atlassian.com › API tokens", true)],
        _ => &[("API key", "Settings › Security & access › API keys", true)],
    }
}

#[derive(Clone, Debug)]
pub struct Project {
    pub id: String,
    /// DEVOPS: the prefix of its ticket keys
    pub key: String,
    pub name: String,
}

#[derive(Clone, Debug)]
pub struct Ticket {
    pub key: String,
    pub url: String,
}

pub struct Tracker {
    pub creds: Creds,
    http: reqwest::Client,
    pub projects: Vec<Project>,
}

fn origin(s: &str, default_suffix: &str) -> String {
    let s = s.trim().trim_end_matches('/');
    let host = s.trim_start_matches("https://").trim_start_matches("http://");
    let host = if host.contains('.') { host.to_string() } else { format!("{host}{default_suffix}") };
    format!("https://{}", host.split('/').next().unwrap_or_default())
}

/// Jira descriptions and comments are Atlassian Document Format, not plain text.
fn adf(text: &str) -> Value {
    let paras: Vec<Value> = text.split('\n').filter(|l| !l.trim().is_empty()).map(|l| json!({"type": "paragraph", "content": [{"type": "text", "text": l}]})).collect();
    json!({"type": "doc", "version": 1, "content": paras})
}

fn html(text: &str) -> String {
    let esc = text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
    esc.split('\n').map(|l| format!("<p>{l}</p>")).collect()
}

fn list(v: &Value) -> Vec<Value> {
    v.as_array().or_else(|| v["results"].as_array()).cloned().unwrap_or_default()
}

fn s(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Number(n) => n.to_string(),
        _ => String::new(),
    }
}

impl Tracker {
    /// Checks the credentials by loading the projects.
    pub async fn connect(creds: Creds) -> Result<Self> {
        let mut t = Self { creds, http: reqwest::Client::new(), projects: vec![] };
        t.projects = t.load_projects().await.with_context(|| format!("{} rejected these details", title(t.creds.kind())))?;
        Ok(t)
    }

    pub fn label(&self) -> String {
        let n = self.projects.len();
        let place = match &self.creds {
            Creds::Plane { workspace, .. } => workspace.clone(),
            Creds::Jira { site, .. } => origin(site, ".atlassian.net").trim_start_matches("https://").to_string(),
            Creds::Linear { .. } => "Linear".into(),
        };
        format!("{place} · {n} project{}", if n == 1 { "" } else { "s" })
    }

    async fn send(&self, req: reqwest::RequestBuilder) -> Result<Value> {
        let req = match &self.creds {
            Creds::Plane { api_key, .. } => req.header("X-API-Key", api_key),
            Creds::Jira { email, token, .. } => req.basic_auth(email, Some(token)),
            Creds::Linear { api_key } => req.header("Authorization", api_key),
        };
        let r = req.header("Accept", "application/json").send().await?;
        let status = r.status();
        let body = r.text().await?;
        if !status.is_success() {
            bail!("{} {status}: {}", title(self.creds.kind()), body.chars().take(200).collect::<String>());
        }
        let v: Value = if body.is_empty() { Value::Null } else { serde_json::from_str(&body)? };
        if let Some(e) = v["errors"].as_array().and_then(|e| e.first()) {
            bail!("Linear: {}", e["message"].as_str().unwrap_or("error"));
        }
        Ok(v)
    }

    fn plane_api(&self) -> (String, String, String) {
        let Creds::Plane { url, workspace, .. } = &self.creds else { unreachable!() };
        let app = origin(url, ".plane.so");
        // Plane Cloud serves its API on api.plane.so; self-hosted serves it on the same host.
        let api = if app == "https://app.plane.so" { "https://api.plane.so".to_string() } else { app.clone() };
        (format!("{api}/api/v1/workspaces/{workspace}"), app, workspace.clone())
    }

    async fn linear(&self, query: &str, vars: Value) -> Result<Value> {
        Ok(self.send(self.http.post("https://api.linear.app/graphql").json(&json!({"query": query, "variables": vars}))).await?["data"].clone())
    }

    async fn load_projects(&self) -> Result<Vec<Project>> {
        let p = |id: &Value, key: &Value, name: &Value| Project { id: s(id), key: s(key), name: s(name) };
        Ok(match &self.creds {
            Creds::Plane { .. } => {
                let (api, ..) = self.plane_api();
                list(&self.send(self.http.get(format!("{api}/projects/"))).await?).iter().map(|x| p(&x["id"], &x["identifier"], &x["name"])).collect()
            }
            Creds::Jira { site, .. } => {
                let url = format!("{}/rest/api/3/project/search?maxResults=100", origin(site, ".atlassian.net"));
                list(&self.send(self.http.get(url)).await?["values"]).iter().map(|x| p(&x["id"], &x["key"], &x["name"])).collect()
            }
            Creds::Linear { .. } => {
                let d = self.linear("{ teams(first: 100) { nodes { id key name } } }", json!({})).await?;
                list(&d["teams"]["nodes"]).iter().map(|x| p(&x["id"], &x["key"], &x["name"])).collect()
            }
        })
    }

    /// The tracker's id for a teammate, matched by their Slack email.
    pub async fn user_by_email(&self, email: &str) -> Result<Option<String>> {
        let email = email.to_lowercase();
        Ok(match &self.creds {
            Creds::Plane { .. } => {
                let (api, ..) = self.plane_api();
                list(&self.send(self.http.get(format!("{api}/members/"))).await?).iter().find_map(|m| {
                    let m = if m["member"].is_object() { &m["member"] } else { m };
                    (m["email"].as_str()?.to_lowercase() == email).then(|| s(&m["id"]))
                })
            }
            Creds::Jira { site, .. } => {
                let url = format!("{}/rest/api/3/user/search", origin(site, ".atlassian.net"));
                list(&self.send(self.http.get(url).query(&[("query", &email)])).await?).first().map(|u| s(&u["accountId"]))
            }
            Creds::Linear { .. } => {
                let d = self.linear("query($e: String!) { users(filter: { email: { eq: $e } }) { nodes { id } } }", json!({"e": email})).await?;
                list(&d["users"]["nodes"]).first().map(|u| s(&u["id"]))
            }
        })
    }

    pub async fn create(&self, project: &Project, title_: &str, body: &str, assignee: Option<&str>, urgent: bool) -> Result<Ticket> {
        match &self.creds {
            Creds::Plane { .. } => {
                let (api, app, ws) = self.plane_api();
                let mut b = json!({"name": title_, "description_html": html(body), "priority": if urgent { "urgent" } else { "none" }});
                if let Some(a) = assignee {
                    b["assignees"] = json!([a]);
                }
                let r = self.send(self.http.post(format!("{api}/projects/{}/issues/", project.id)).json(&b)).await?;
                let key = format!("{}-{}", project.key, s(&r["sequence_id"]));
                Ok(Ticket { url: format!("{app}/{ws}/browse/{key}/"), key })
            }
            Creds::Jira { site, .. } => {
                let base = origin(site, ".atlassian.net");
                // Issue type names differ per project; take the project's first non-subtask type.
                let types = self.send(self.http.get(format!("{base}/rest/api/3/issue/createmeta/{}/issuetypes", project.id))).await?;
                let types = list(&types["issueTypes"]);
                let kind = types.iter().find(|t| s(&t["name"]) == "Task").or_else(|| types.iter().find(|t| t["subtask"] != true)).context("Jira project has no issue types")?;
                let summary = if urgent { format!("[Urgent] {title_}") } else { title_.to_string() };
                let mut fields = json!({"project": {"id": project.id}, "summary": summary, "issuetype": {"id": s(&kind["id"])}, "description": adf(body)});
                if let Some(a) = assignee {
                    fields["assignee"] = json!({"accountId": a});
                }
                let r = self.send(self.http.post(format!("{base}/rest/api/3/issue")).json(&json!({"fields": fields}))).await?;
                let key = s(&r["key"]);
                Ok(Ticket { url: format!("{base}/browse/{key}"), key })
            }
            Creds::Linear { .. } => {
                let mut input = json!({"teamId": project.id, "title": title_, "description": body});
                if let Some(a) = assignee {
                    input["assigneeId"] = json!(a);
                }
                if urgent {
                    input["priority"] = json!(1);
                }
                let d = self.linear("mutation($i: IssueCreateInput!) { issueCreate(input: $i) { issue { identifier url } } }", json!({"i": input})).await?;
                let i = &d["issueCreate"]["issue"];
                Ok(Ticket { key: s(&i["identifier"]), url: s(&i["url"]) })
            }
        }
    }

    /// Adds the message to an existing ticket ("DEVOPS-12").
    pub async fn comment(&self, key: &str, body: &str) -> Result<Ticket> {
        match &self.creds {
            Creds::Plane { .. } => {
                let (api, app, ws) = self.plane_api();
                let issue = self.send(self.http.get(format!("{api}/issues/{key}/"))).await?;
                let url = format!("{api}/projects/{}/issues/{}/comments/", s(&issue["project"]), s(&issue["id"]));
                self.send(self.http.post(url).json(&json!({"comment_html": html(body)}))).await?;
                Ok(Ticket { key: key.into(), url: format!("{app}/{ws}/browse/{key}/") })
            }
            Creds::Jira { site, .. } => {
                let base = origin(site, ".atlassian.net");
                self.send(self.http.post(format!("{base}/rest/api/3/issue/{key}/comment")).json(&json!({"body": adf(body)}))).await?;
                Ok(Ticket { key: key.into(), url: format!("{base}/browse/{key}") })
            }
            Creds::Linear { .. } => {
                let d = self.linear("query($id: String!) { issue(id: $id) { id url } }", json!({"id": key})).await?;
                let (id, url) = (s(&d["issue"]["id"]), s(&d["issue"]["url"]));
                if id.is_empty() {
                    bail!("Linear has no ticket {key}");
                }
                self.linear("mutation($i: CommentCreateInput!) { commentCreate(input: $i) { success } }", json!({"i": {"issueId": id, "body": body}})).await?;
                Ok(Ticket { key: key.into(), url })
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats() {
        assert_eq!(origin("yourco", ".atlassian.net"), "https://yourco.atlassian.net");
        assert_eq!(origin("https://yourco.atlassian.net/jira/software", ".atlassian.net"), "https://yourco.atlassian.net");
        assert_eq!(origin("plane.yourco.com/", ".plane.so"), "https://plane.yourco.com");
        assert_eq!(adf("a\n\nb")["content"].as_array().unwrap().len(), 2);
        assert_eq!(html("<b> & x"), "<p>&lt;b&gt; &amp; x</p>");
        assert!(Creds::from_form("jira", &["yourco".into(), "a@b.c".into(), " ".into()]).is_err(), "blank field refused");
        assert_eq!(Creds::from_form("linear", &["lin_api_x".into()]).unwrap().kind(), "linear");
    }
}
