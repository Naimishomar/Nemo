//! Everything that needs Nemo's own app credentials, so the desktop app never holds them:
//! "Connect" sign-in (code -> token), token refresh, identity checks, and posting with Nemo's
//! Discord bot. Tokens pass through and are never stored.

use crate::pb::Account;
use crate::Identity;
use anyhow::{bail, Context, Result};
use axum::extract::{Path, Query, State};
use axum::response::Html;
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tokio::sync::oneshot;

pub const TTL: Duration = Duration::from_secs(600);
pub const PROVIDERS: [&str; 4] = ["slack", "teams", "gchat", "discord"];
/// Sign-in to Nemo itself. Google shares the Google Chat OAuth client (its own redirect).
pub const LOGINS: [&str; 2] = ["google", "github"];
/// How long a checked Nemo sign-in is trusted before asking the provider again.
const LOGIN_CACHE: Duration = Duration::from_secs(600);

const MS_GRAPH: &str = "https://graph.microsoft.com/v1.0";
const DISCORD_API: &str = "https://discord.com/api/v10";
/// Bot permissions asked for when a Discord server adds Nemo: view channels, send messages,
/// read message history (for replies).
/// view channels, send messages, read history, mention @everyone
const DISCORD_PERMISSIONS: &str = "199680";

struct Spec {
    authorize: &'static str,
    token: &'static str,
    scope_param: &'static str,
    scopes: &'static str,
    extra: &'static [(&'static str, &'static str)],
}

fn spec(provider: &str) -> Spec {
    match provider {
        "slack" => Spec {
            authorize: "https://slack.com/oauth/v2/authorize",
            token: "https://slack.com/api/oauth.v2.access",
            scope_param: "user_scope",
            scopes: "chat:write,users:read,users:read.email,channels:read,groups:read",
            extra: &[],
        },
        "teams" => Spec {
            authorize: "https://login.microsoftonline.com/common/oauth2/v2.0/authorize",
            token: "https://login.microsoftonline.com/common/oauth2/v2.0/token",
            scope_param: "scope",
            scopes: "offline_access User.Read User.ReadBasic.All Team.ReadBasic.All Channel.ReadBasic.All ChannelMessage.Send TeamMember.Read.All",
            extra: &[("response_type", "code"), ("response_mode", "query")],
        },
        "gchat" => Spec {
            authorize: "https://accounts.google.com/o/oauth2/v2/auth",
            token: "https://oauth2.googleapis.com/token",
            scope_param: "scope",
            scopes: "openid email profile https://www.googleapis.com/auth/chat.messages.create https://www.googleapis.com/auth/chat.spaces.readonly https://www.googleapis.com/auth/chat.memberships.readonly https://www.googleapis.com/auth/directory.readonly",
            extra: &[("response_type", "code"), ("access_type", "offline"), ("prompt", "consent")],
        },
        "google" => Spec {
            authorize: "https://accounts.google.com/o/oauth2/v2/auth",
            token: "https://oauth2.googleapis.com/token",
            scope_param: "scope",
            scopes: "openid email profile",
            extra: &[("response_type", "code"), ("access_type", "offline"), ("prompt", "consent")],
        },
        "github" => Spec {
            authorize: "https://github.com/login/oauth/authorize",
            token: "https://github.com/login/oauth/access_token",
            scope_param: "scope",
            scopes: "read:user user:email",
            extra: &[],
        },
        _ => Spec {
            authorize: "https://discord.com/oauth2/authorize",
            token: "https://discord.com/api/oauth2/token",
            scope_param: "scope",
            scopes: "identify bot",
            extra: &[("response_type", "code"), ("permissions", DISCORD_PERMISSIONS)],
        },
    }
}

pub struct App {
    pub client_id: String,
    pub client_secret: String,
}

type Waiter = oneshot::Sender<Result<Account, String>>;

pub struct OAuth {
    apps: HashMap<&'static str, App>,
    discord_bot: Option<String>,
    public_url: String,
    http: reqwest::Client,
    pending: Mutex<HashMap<String, (Instant, &'static str, Waiter)>>,
    /// checked Nemo sign-ins: token -> (when checked, who)
    logins: Mutex<HashMap<String, (Instant, Identity)>>,
}

fn now_ms() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_millis() as i64
}

fn s(v: &Value) -> String {
    v.as_str().unwrap_or_default().to_string()
}

impl OAuth {
    pub fn new(apps: HashMap<&'static str, App>, discord_bot: Option<String>, public_url: &str) -> Self {
        Self { apps, discord_bot, public_url: public_url.trim_end_matches('/').into(), http: reqwest::Client::new(), pending: Mutex::new(HashMap::new()), logins: Mutex::new(HashMap::new()) }
    }

    pub fn enabled(&self) -> Vec<&'static str> {
        PROVIDERS.into_iter().chain(LOGINS).filter(|p| self.apps.contains_key(p)).collect()
    }

    /// Who a Nemo sign-in belongs to: `name` is "google:riya@acme.com" or "github:riya".
    /// Asks the provider at most once per LOGIN_CACHE per token.
    pub async fn login(&self, provider: &str, token: &str) -> Result<Identity> {
        if !LOGINS.contains(&provider) || token.is_empty() {
            bail!("sign in to Nemo first");
        }
        let key = format!("{provider}:{token}");
        if let Some((t, id)) = self.logins.lock().unwrap().get(&key) {
            if t.elapsed() < LOGIN_CACHE {
                return Ok(id.clone());
            }
        }
        let id = self.identify(provider, token, "").await.context("Nemo sign-in expired; sign in again")?;
        let mut l = self.logins.lock().unwrap();
        l.retain(|_, (t, _)| t.elapsed() < LOGIN_CACHE);
        l.insert(key, (Instant::now(), id.clone()));
        Ok(id)
    }

    fn app(&self, provider: &str) -> Result<&App> {
        self.apps.get(provider).with_context(|| format!("{provider} is not set up on this relay"))
    }

    fn redirect(&self, provider: &str) -> String {
        format!("{}/oauth/{provider}/callback", self.public_url)
    }

    /// Reserves `state` for one sign-in and returns where to send the user plus the answer channel.
    pub fn begin(&self, provider: &str, state: &str) -> Result<(String, oneshot::Receiver<Result<Account, String>>)> {
        let provider = PROVIDERS.into_iter().chain(LOGINS).find(|p| *p == provider).context("unknown provider")?;
        let app = self.app(provider)?;
        if state.len() < 32 || !state.bytes().all(|b| b.is_ascii_alphanumeric()) {
            bail!("state must be >= 32 alphanumeric chars");
        }
        let mut p = self.pending.lock().unwrap();
        p.retain(|_, (t, ..)| t.elapsed() < TTL);
        if p.contains_key(state) {
            bail!("state already in use");
        }
        let (tx, rx) = oneshot::channel();
        p.insert(state.to_string(), (Instant::now(), provider, tx));
        let sp = spec(provider);
        let redirect = self.redirect(provider);
        let mut q: Vec<(&str, &str)> = vec![("client_id", &app.client_id), (sp.scope_param, sp.scopes), ("redirect_uri", &redirect), ("state", state)];
        q.extend_from_slice(sp.extra);
        Ok((reqwest::Url::parse_with_params(sp.authorize, &q)?.into(), rx))
    }

    pub fn forget(&self, state: &str) {
        self.pending.lock().unwrap().remove(state);
    }

    async fn token_call(&self, provider: &str, form: &[(&str, &str)]) -> Result<Value> {
        let app = self.app(provider)?;
        let mut f: Vec<(&str, &str)> = vec![("client_id", &app.client_id), ("client_secret", &app.client_secret)];
        f.extend_from_slice(form);
        if provider == "teams" {
            f.push(("scope", spec("teams").scopes));
        }
        let r: Value = self.http.post(spec(provider).token).header("Accept", "application/json").form(&f).send().await?.json().await?;
        if provider == "slack" && r["ok"].as_bool() != Some(true) {
            bail!("slack: {}", r["error"].as_str().unwrap_or("exchange failed"));
        }
        if let Some(e) = r["error"].as_str().filter(|_| provider != "slack") {
            bail!("{provider}: {e} {}", r["error_description"].as_str().unwrap_or_default());
        }
        Ok(r)
    }

    async fn exchange(&self, provider: &'static str, code: &str, guild: Option<&str>) -> Result<Account> {
        let redirect = self.redirect(provider);
        let r = self.token_call(provider, &[("code", code), ("redirect_uri", &redirect), ("grant_type", "authorization_code")]).await?;
        let (token, refresh, expires) = if provider == "slack" {
            (s(&r["authed_user"]["access_token"]), String::new(), 0)
        } else {
            (s(&r["access_token"]), s(&r["refresh_token"]), r["expires_in"].as_i64().map_or(0, |e| now_ms() + e * 1000))
        };
        if token.is_empty() {
            bail!("{provider} returned no user token");
        }
        let team_hint = guild.or_else(|| r["guild"]["id"].as_str()).unwrap_or_default();
        let id = self.identify(provider, &token, team_hint).await?;
        Ok(Account { provider: provider.into(), token, user_id: id.user, user_name: id.name, team_id: id.team_raw, team_name: id.team_name, refresh_token: refresh, expires_at_ms: expires })
    }

    pub async fn refresh(&self, provider: &str, refresh_token: &str) -> Result<Account> {
        if provider == "slack" || refresh_token.is_empty() {
            bail!("nothing to refresh for {provider}");
        }
        let r = self.token_call(provider, &[("refresh_token", refresh_token), ("grant_type", "refresh_token")]).await?;
        let refresh = r["refresh_token"].as_str().unwrap_or(refresh_token).to_string();
        Ok(Account {
            provider: provider.into(),
            token: s(&r["access_token"]),
            refresh_token: refresh,
            expires_at_ms: r["expires_in"].as_i64().map_or(0, |e| now_ms() + e * 1000),
            ..Default::default()
        })
    }

    async fn get(&self, url: &str, token: &str, bot: bool) -> Result<Value> {
        let req = self.http.get(url).header("User-Agent", "nemo-relay"); // GitHub refuses requests without one
        let req = if bot { req.header("Authorization", format!("Bot {token}")) } else { req.bearer_auth(token) };
        let r = req.send().await?;
        let status = r.status();
        let v: Value = r.json().await.unwrap_or(Value::Null);
        if !status.is_success() {
            bail!("{url}: {status}");
        }
        Ok(v)
    }

    fn bot(&self) -> Result<&str> {
        self.discord_bot.as_deref().context("discord is not set up on this relay")
    }

    /// Who a provider token belongs to. `team` is only used for Discord, where the user must be
    /// a member of that server.
    pub async fn identify(&self, provider: &str, token: &str, team: &str) -> Result<Identity> {
        let (team_raw, team_name, user, name) = match provider {
            "slack" => {
                let r: Value = self.http.post("https://slack.com/api/auth.test").bearer_auth(token).send().await?.json().await?;
                if r["ok"].as_bool() != Some(true) {
                    bail!("slack auth: {}", r["error"].as_str().unwrap_or("invalid token"));
                }
                (s(&r["team_id"]), s(&r["team"]), s(&r["user_id"]), s(&r["user"]))
            }
            "teams" => {
                let me = self.get(&format!("{MS_GRAPH}/me"), token, false).await?;
                let org = self.get(&format!("{MS_GRAPH}/organization?$select=id,displayName"), token, false).await?;
                let o = &org["value"][0];
                (s(&o["id"]), s(&o["displayName"]), s(&me["id"]), s(&me["displayName"]))
            }
            "gchat" => {
                let me = self.get("https://openidconnect.googleapis.com/v1/userinfo", token, false).await?;
                let email = s(&me["email"]);
                let domain = me["hd"].as_str().map(String::from).unwrap_or_else(|| email.rsplit('@').next().unwrap_or_default().to_string());
                (domain.clone(), domain, s(&me["sub"]), s(&me["name"]))
            }
            "google" => {
                let me = self.get("https://openidconnect.googleapis.com/v1/userinfo", token, false).await?;
                if me["email_verified"].as_bool() != Some(true) {
                    bail!("google: email not verified");
                }
                ("google".into(), "Google".into(), s(&me["sub"]), format!("google:{}", s(&me["email"])))
            }
            "github" => {
                let me = self.get("https://api.github.com/user", token, false).await?;
                let id = me["id"].as_u64().map(|i| i.to_string()).unwrap_or_default();
                ("github".into(), "GitHub".into(), id, format!("github:{}", s(&me["login"])))
            }
            "discord" => {
                if team.is_empty() {
                    bail!("discord needs the server (guild) id");
                }
                let me = self.get(&format!("{DISCORD_API}/users/@me"), token, false).await?;
                let user = s(&me["id"]);
                let bot = self.bot()?;
                self.get(&format!("{DISCORD_API}/guilds/{team}/members/{user}"), bot, true).await.context("not a member of that Discord server, or Nemo's bot isn't in it")?;
                let guild = self.get(&format!("{DISCORD_API}/guilds/{team}"), bot, true).await?;
                let name = me["global_name"].as_str().unwrap_or(me["username"].as_str().unwrap_or_default()).to_string();
                (team.to_string(), s(&guild["name"]), user, name)
            }
            _ => bail!("unknown provider {provider}"),
        };
        if team_raw.is_empty() || user.is_empty() {
            bail!("{provider} did not say who this is");
        }
        Ok(Identity { team: format!("{provider}:{team_raw}"), user, name, team_raw, team_name, login: String::new() })
    }

    pub async fn discord_directory(&self, guild: &str) -> Result<(Vec<(String, String)>, Vec<(String, String)>)> {
        let bot = self.bot()?;
        let channels = self.get(&format!("{DISCORD_API}/guilds/{guild}/channels"), bot, true).await?;
        let channels = channels.as_array().cloned().unwrap_or_default().into_iter()
            .filter(|c| c["type"].as_i64() == Some(0))
            .map(|c| (s(&c["id"]), s(&c["name"])))
            .collect();
        // ponytail: first 1000 members; page with `after` for bigger servers.
        let members = self.get(&format!("{DISCORD_API}/guilds/{guild}/members?limit=1000"), bot, true).await.context("enable the Server Members intent for Nemo's bot")?;
        let users = members.as_array().cloned().unwrap_or_default().into_iter()
            .filter(|m| m["user"]["bot"].as_bool() != Some(true))
            .map(|m| {
                let u = &m["user"];
                let name = [&m["nick"], &u["global_name"], &u["username"]].iter().find_map(|v| v.as_str()).unwrap_or_default().to_string();
                (s(&u["id"]), name)
            })
            .collect();
        Ok((channels, users))
    }

    /// Posts as Nemo's bot, prefixed with who asked. The channel must belong to `guild`.
    pub async fn discord_post(&self, guild: &str, from: &str, channel: &str, text: &str, reply_to: &str) -> Result<(String, String)> {
        let bot = self.bot()?;
        let ch = self.get(&format!("{DISCORD_API}/channels/{channel}"), bot, true).await?;
        if s(&ch["guild_id"]) != guild {
            bail!("that channel is not in your Discord server");
        }
        let mut body = json!({"content": format!("**{from}**: {text}"), "allowed_mentions": {"parse": ["users", "everyone"]}});
        if !reply_to.is_empty() {
            body["message_reference"] = json!({"message_id": reply_to, "fail_if_not_exists": false});
        }
        let r = self.http.post(format!("{DISCORD_API}/channels/{channel}/messages")).header("Authorization", format!("Bot {bot}")).json(&body).send().await?;
        let status = r.status();
        let v: Value = r.json().await.unwrap_or(Value::Null);
        if !status.is_success() {
            bail!("discord: {status} {}", v["message"].as_str().unwrap_or_default());
        }
        Ok((channel.to_string(), s(&v["id"])))
    }
}

#[derive(Deserialize)]
pub struct Callback {
    code: Option<String>,
    state: Option<String>,
    error: Option<String>,
    guild_id: Option<String>,
}

pub async fn callback(State(o): State<Arc<OAuth>>, Path(provider): Path<String>, Query(q): Query<Callback>) -> Html<String> {
    let found = q.state.as_deref().and_then(|s| o.pending.lock().unwrap().remove(s));
    let Some((_, expected, waiter)) = found.filter(|(_, p, _)| *p == provider) else {
        return Html(page("This sign-in link expired. Try again in Nemo."));
    };
    let result = match (q.code, q.error) {
        (Some(code), None) => o.exchange(expected, &code, q.guild_id.as_deref()).await.map_err(|e| e.to_string()),
        (_, err) => Err(err.unwrap_or_else(|| "cancelled".into())),
    };
    let ok = result.is_ok();
    let _ = waiter.send(result);
    Html(if ok { page("Signed in. You can close this tab and go back to Nemo.") } else { page("Not signed in. Go back to Nemo and try again.") })
}

fn page(msg: &str) -> String {
    format!("<!doctype html><meta charset=utf-8><title>Nemo</title><body style=\"font:16px -apple-system,sans-serif;display:grid;place-items:center;height:90vh;color:#16181d\"><p>{msg}</p>")
}
