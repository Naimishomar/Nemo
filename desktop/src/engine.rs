//! Everything that isn't drawing: mic, speech-to-text, the local LLM, routing, chat platforms,
//! trackers and the relay.
//! The UI only sends it presses and commands; it pushes state back through the overlay handle.

use crate::models::{self, Kind, Settings};
use crate::route::Answer;
use crate::trackers::{self, Project, Tracker};
use crate::ui::{AppState, Cmd, HandoffRow, Incoming, Phase, Preview, Ui};
use crate::chat::{self, Chat, Mention};
use crate::{accounts, audio, config::Config, llm, pb, relay, route, screen, stt};
use std::collections::HashMap;
use anyhow::{anyhow, Result};
use rune::{AppHandle, OverlayHandle};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, Mutex, OnceLock, RwLock as StdRwLock};
use std::time::{Duration, Instant};
use tokio::sync::{watch, Mutex as AsyncMutex, RwLock};

pub fn lang_desc(code: &str) -> Option<&'static str> {
    Some(match code {
        "en" => "English",
        "hinglish" => "Hinglish (Hindi written in Latin script, naturally mixed with English)",
        "hi" => "Hindi written in Devanagari script",
        "ur" => "Urdu written in Urdu (Arabic) script",
        _ => return None,
    })
}

/// What the ticket part of a request resolved to.
#[derive(Clone)]
enum TicketPlan {
    New { tracker: usize, project: Project },
    Comment { tracker: usize, key: String },
}

struct Draft {
    chat: &'static str,
    channel: Option<chat::Channel>, // None: a DM to the recipient
    recipient: Option<chat::User>,
    /// "@all": tag the whole channel
    everyone: bool,
    escalate: Option<chat::User>,
    follow_up: Option<Duration>,
    ticket: Option<TicketPlan>,
    urgent: bool,
    intent: String,
    language: String,
    message: String,
}

fn human(d: Duration) -> String {
    let m = d.as_secs() / 60;
    match m {
        0..60 => format!("{m} min"),
        60..1440 if m % 60 == 0 => format!("{}h", m / 60),
        60..1440 => format!("{}h {}m", m / 60, m % 60),
        _ => format!("{} day{}", m / 1440, if m >= 2880 { "s" } else { "" }),
    }
}

impl Draft {
    fn preview(&self, trackers: &[Arc<Tracker>]) -> Preview {
        let ticket = self.ticket.as_ref().map(|t| match t {
            TicketPlan::New { tracker, project } => {
                let name = trackers.get(*tracker).map_or("", |t| trackers::title(t.creds.kind()));
                format!("New {name} ticket in {}{}", project.key, if self.urgent { " · urgent" } else { "" })
            }
            TicketPlan::Comment { key, .. } => format!("Add to {key}"),
        });
        let follow_up = self.follow_up.map(|d| match &self.escalate {
            Some(e) => format!("Check in {} · then {}", human(d), e.name),
            None => format!("Check in {}", human(d)),
        });
        Preview {
            channel: self.channel.as_ref().map_or_else(|| "DM".into(), |c| c.name.clone()),
            recipient: if self.everyone { Some("all".into()) } else { self.recipient.as_ref().map(|u| u.name.clone()) },
            message: self.message.clone(),
            language: self.language.clone(),
            ticket,
            follow_up,
        }
    }
}

/// One answer to a "kaun sa?" question.
#[derive(Clone)]
enum Choice {
    Person(&'static str, chat::User),
    Channel(&'static str, chat::Channel),
    Dm,
}

impl Choice {
    /// What the speaker says to pick it.
    fn name(&self) -> String {
        match self {
            Choice::Person(_, u) => u.name.clone(),
            Choice::Channel(_, c) => c.name.clone(),
            Choice::Dm => "DM".into(),
        }
    }

    /// What the card shows: enough to tell two Abhinavs, or two #generals, apart.
    fn label(&self, platforms: bool) -> String {
        let on = |p: &str| if platforms { format!(" · {}", chat::title(p)) } else { String::new() };
        match self {
            Choice::Person(p, u) if u.email.is_empty() => format!("{}{}", u.name, on(p)),
            Choice::Person(p, u) => format!("{} · {}{}", u.name, u.email, on(p)),
            Choice::Channel(p, c) => format!("#{}{}", c.name, on(p)),
            Choice::Dm => "DM".into(),
        }
    }
}

/// The card lists this many; any other option can still be picked by saying its name.
const MAX_SHOWN: usize = 6;

type Spec = (String, tokio::task::JoinHandle<Result<Option<String>>>);

#[derive(Default)]
struct Session {
    turns: Vec<String>,
    chat: Option<&'static str>,
    channel: Option<chat::Channel>,
    direct: bool,
    everyone: bool,
    /// the open "kaun sa?" question
    question: Option<Vec<Choice>>,
    /// the message being pulled out of what was said so far, started before any question is
    /// asked so the answer to it doesn't wait on the model
    spec: Option<Spec>,
    /// the text selected on screen, once the speaker said "ye message …"
    screen: Option<String>,
    recipient: Option<chat::User>,
    escalate: Option<chat::User>,
    language: Option<String>,
    ticket: Option<TicketPlan>,
    draft: Option<Draft>,
}

impl Session {
    fn idle(&self) -> bool {
        self.turns.is_empty() && self.draft.is_none()
    }
}

/// The two models, loaded and warm.
struct Brain {
    stt: Arc<stt::Stt>,
    llm: Arc<llm::Llm>,
}

enum Mic {
    Start,
    Stop,
}

pub struct Engine {
    cfg: Config,
    rt: tokio::runtime::Runtime,
    ui: OverlayHandle<Ui>,
    app: OnceLock<AppHandle<AppState>>,
    brain: RwLock<Option<Brain>>,
    chats: StdRwLock<HashMap<&'static str, Arc<Chat>>>,
    /// one relay connection per chat platform, identified by that platform's account
    links: HashMap<&'static str, Link>,
    session: AsyncMutex<Session>,
    mic: Mutex<mpsc::Sender<Mic>>,
    settings: Mutex<Settings>,
    trackers: StdRwLock<Vec<Arc<Tracker>>>,
    /// the task last shown to us, answerable by voice for a few minutes
    last_incoming: Mutex<Option<(&'static str, u64, Instant)>>,
    /// what was selected in the focused app when the hotkey went down
    selection: Arc<Mutex<Option<String>>>,
    /// the mic is open for dictation (type it), not a handoff
    dictating: AtomicBool,
    /// the two registered hotkeys, so a change can replace them
    shortcuts: Mutex<Vec<rune::ShortcutId>>,
    /// bumped by every `show`, so an error's timer only hides that same error
    shown: Arc<std::sync::atomic::AtomicU64>,
}

/// How long an error stays on the pill before it hides itself.
const ERROR_SHOWN: Duration = Duration::from_secs(5);

/// Which hotkey a setting is about.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Hotkey {
    Handoff,
    Dictate,
}

struct Link {
    relay: relay::Relay,
    /// None until the platform is connected
    auth: watch::Sender<Option<pb::Auth>>,
}

/// How long "haan kar dunga" after a card still answers that card.
const ANSWER_WINDOW: Duration = Duration::from_secs(180);

impl Engine {
    pub fn new(cfg: Config, ui: OverlayHandle<Ui>) -> Result<Arc<Self>> {
        let rt = tokio::runtime::Builder::new_multi_thread().enable_all().worker_threads(4).build()?;
        let (mic_tx, mic_rx) = mpsc::channel();
        let e = Arc::new(Self {
            cfg,
            rt,
            ui,
            app: OnceLock::new(),
            brain: RwLock::new(None),
            chats: StdRwLock::new(HashMap::new()),
            links: chat::PROVIDERS.into_iter().map(|p| (p, Link { relay: relay::Relay::default(), auth: watch::channel(None).0 })).collect(),
            session: AsyncMutex::new(Session::default()),
            mic: Mutex::new(mic_tx),
            settings: Mutex::new(Settings::load()),
            trackers: StdRwLock::new(vec![]),
            last_incoming: Mutex::new(None),
            selection: Default::default(),
            dictating: AtomicBool::new(false),
            shortcuts: Mutex::new(vec![]),
            shown: Default::default(),
        });
        let me = e.clone();
        std::thread::Builder::new().name("nemo-mic".into()).spawn(move || me.mic_worker(mic_rx))?;
        Ok(e)
    }

    pub fn settings(&self) -> Settings {
        self.settings.lock().unwrap().clone()
    }

    /// Called once the window exists: connect services and load whatever models are already chosen.
    pub fn start(self: &Arc<Self>, app: AppHandle<AppState>) {
        // An accessory app doesn't take focus at launch; bring the window to the front.
        app.open();
        let _ = self.app.set(app);
        self.register_hotkeys();
        // Chat accounts load after the Nemo sign-in, since their relay calls carry it.
        let (login_read, login_ready) = watch::channel(false);
        let me = self.clone();
        self.rt.spawn(async move {
            let saved = tokio::task::spawn_blocking(|| {
                ["google", "github"].into_iter().find_map(|p| accounts::load_chat(p).ok().flatten())
            }).await.ok().flatten();
            match saved {
                Some(acc) => me.use_login(acc),
                None => me.app_update(|s| s.login_checked = true),
            }
            login_read.send_replace(true);
        });
        for p in chat::PROVIDERS {
            let me = self.clone();
            let mut login_ready = login_ready.clone();
            self.rt.spawn(async move {
                let _ = login_ready.wait_for(|read| *read).await;
                match tokio::task::spawn_blocking(move || accounts::load_chat(p)).await {
                    Ok(Ok(Some(acc))) => {
                        me.use_chat(p, acc).await;
                        me.refresh_handoffs();
                    }
                    Ok(Ok(None)) => {}
                    Ok(Err(e)) => me.status(format!("Keychain: {e}")),
                    Err(e) => me.status(format!("Keychain: {e}")),
                }
            });
            let me = self.clone();
            self.rt.spawn(async move {
                let link = &me.links[p];
                let on = me.clone();
                link.relay.run(me.cfg.relay_url.clone(), link.auth.subscribe(), move |ev| on.inbound(p, ev)).await;
            });
        }
        // Tokens that expire are refreshed before they do; a new token reconnects the relay link.
        let me = self.clone();
        self.rt.spawn(async move {
            loop {
                tokio::time::sleep(Duration::from_secs(600)).await;
                for (p, c) in me.chats() {
                    match c.auth.relay_auth().await {
                        Ok(a) => {
                            me.links[p].auth.send_if_modified(|cur| {
                                let changed = cur.as_ref().is_none_or(|c| c.token != a.token);
                                if changed {
                                    *cur = Some(a);
                                }
                                changed
                            });
                        }
                        Err(e) => me.status(format!("{}: {e:#}. Connect again from Accounts.", chat::title(p))),
                    }
                }
            }
        });
        for kind in trackers::KINDS {
            let me = self.clone();
            self.rt.spawn(async move {
                match tokio::task::spawn_blocking(move || accounts::load_tracker(kind)).await {
                    Ok(Ok(Some(c))) => {
                        if let Err(e) = me.use_tracker(c).await {
                            me.status(format!("{}: {e:#}", trackers::title(kind)));
                        }
                    }
                    Ok(Ok(None)) => {}
                    Ok(Err(e)) => me.status(format!("Keychain: {e}")),
                    Err(e) => me.status(format!("Keychain: {e}")),
                }
            });
        }
        self.reload();
        self.ui.show();
    }

    fn app_update(&self, f: impl FnOnce(&mut AppState) + Send + 'static) {
        if let Some(a) = self.app.get() {
            a.update(move |s, _| f(s));
        }
    }

    fn chats(&self) -> HashMap<&'static str, Arc<Chat>> {
        self.chats.read().unwrap().clone()
    }

    fn chat(&self, provider: &str) -> Option<Arc<Chat>> {
        self.chats.read().unwrap().get(provider).cloned()
    }

    fn trackers(&self) -> Vec<Arc<Tracker>> {
        self.trackers.read().unwrap().clone()
    }

    async fn use_tracker(&self, c: trackers::Creds) -> Result<()> {
        let kind = c.kind();
        let t = Arc::new(Tracker::connect(c).await?);
        let label = t.label();
        {
            let mut all = self.trackers.write().unwrap();
            all.retain(|x| x.creds.kind() != kind);
            all.push(t);
        }
        self.app_update(move |s| {
            s.trackers.insert(kind, label);
        });
        Ok(())
    }

    /// The tracker Connect form's Save button.
    pub fn connect_tracker(self: &Arc<Self>, kind: &'static str, values: Vec<String>) {
        let me = self.clone();
        self.app_update(|s| s.form_busy = true);
        self.rt.spawn(async move {
            let r: Result<()> = async {
                let c = trackers::Creds::from_form(kind, &values)?;
                me.use_tracker(c.clone()).await?;
                tokio::task::spawn_blocking(move || accounts::save_tracker(&c)).await??;
                Ok(())
            }
            .await;
            me.app_update(move |s| {
                s.form_busy = false;
                match r {
                    Ok(()) => s.close_form(),
                    Err(e) => s.form_error = Some(format!("{e:#}")),
                }
            });
        });
    }

    pub fn disconnect_tracker(self: &Arc<Self>, kind: &'static str) {
        let me = self.clone();
        self.rt.spawn(async move {
            if let Ok(Err(e)) = tokio::task::spawn_blocking(move || accounts::forget_tracker(kind)).await {
                me.status(format!("Keychain: {e}"));
            }
            me.trackers.write().unwrap().retain(|t| t.creds.kind() != kind);
            me.app_update(move |s| {
                s.trackers.remove(kind);
            });
        });
    }

    /// Reloads the handoff list (last 30 days, every connected platform) into the window.
    pub fn refresh_handoffs(self: &Arc<Self>) {
        let chats = self.chats();
        if chats.is_empty() {
            return;
        }
        let me = self.clone();
        self.rt.spawn(async move {
            let now = now_ms();
            let mut rows: Vec<(u64, HandoffRow)> = vec![];
            for c in chats.values() {
                let r = async { relay::tasks(&me.cfg.relay_url, c.auth.relay_auth().await?).await }.await;
                match r {
                    Ok(tasks) => rows.extend(tasks.iter().map(|t| (t.seq, handoff_row(t, c, now)))),
                    Err(e) => eprintln!("[nemo] handoffs ({}): {e:#}", c.provider),
                }
            }
            rows.sort_by(|a, b| b.0.cmp(&a.0));
            let rows: Vec<HandoffRow> = rows.into_iter().map(|(_, r)| r).collect();
            me.app_update(move |s| s.handoffs = rows);
        });
    }

    // ---- accounts -----------------------------------------------------------------------

    async fn use_chat(&self, provider: &'static str, acc: accounts::ChatAccount) {
        let label = acc.label();
        let auth = Arc::new(chat::Auth::new(&self.cfg.relay_url, acc));
        let r = async {
            let c = Chat::load(provider, auth.clone()).await?;
            let a = auth.relay_auth().await?;
            anyhow::Ok((c, a))
        }
        .await;
        match r {
            Ok((c, a)) => {
                eprintln!("[nemo] {provider}: {} channels, {} people", c.channels.len(), c.users.len());
                let c = Arc::new(c);
                self.chats.write().unwrap().insert(provider, c.clone());
                self.rt.spawn(c.load_members());
                self.links[provider].auth.send_replace(Some(a));
                self.app_update(move |s| {
                    s.chats.insert(provider, label);
                });
            }
            Err(e) => self.status(format!("{}: {e:#}. Connect again from Accounts.", chat::title(provider))),
        }
    }

    /// The Connect button: browser sign-in through the relay, token into the keychain.
    /// Browser sign-in through the relay; the account is saved to the keychain.
    async fn link_account(&self, provider: &'static str, login: Option<pb::Login>) -> Result<accounts::ChatAccount> {
        let mut raw = [0u8; 24];
        getrandom::fill(&mut raw).map_err(|e| anyhow!("random: {e}"))?;
        let state: String = raw.iter().map(|b| format!("{b:02x}")).collect();
        let app = self.app.get().cloned();
        let a = relay::link(&self.cfg.relay_url, provider, &state, login, move |url| {
            if let Some(app) = app {
                app.update(move |_, tx| {
                    if let Err(e) = tx.open_url(&url) {
                        eprintln!("[nemo] open browser: {e:?}");
                    }
                });
            }
        })
        .await?;
        let acc = accounts::ChatAccount::from(a);
        let saved = acc.clone();
        tokio::task::spawn_blocking(move || accounts::save_chat(&saved)).await??;
        Ok(acc)
    }

    fn link_error(&self, e: &anyhow::Error) -> String {
        let text = format!("{e:#}");
        // the usual first-run cause: the relay that brokers sign-in isn't running
        if text.contains("Connection refused") || text.contains("tcp connect error") {
            format!("Couldn't reach the Nemo relay at {}. Start it (cargo run -p nemo-relay) and try again.", self.cfg.relay_url)
        } else {
            format!("Not signed in: {text}")
        }
    }

    /// "Continue with Google / GitHub": the Nemo account every relay call carries.
    pub fn sign_in(self: &Arc<Self>, provider: &'static str) {
        let me = self.clone();
        self.app_update(move |s| { s.signing_in = Some(provider); s.login_error = None; });
        self.rt.spawn(async move {
            let r = me.link_account(provider, None).await;
            let failed = r.as_ref().err().map(|e| { eprintln!("[nemo] sign-in with {provider} failed: {e:#}"); me.link_error(e) });
            if let Ok(acc) = r {
                me.use_login(acc);
                me.refresh_handoffs();
            }
            me.app_update(move |s| { s.signing_in = None; s.login_error = failed; });
        });
    }

    fn use_login(&self, acc: accounts::ChatAccount) {
        let label = acc.user_name.split_once(':').map_or(acc.user_name.clone(), |(_, who)| who.to_string());
        let provider = if acc.provider == "github" { "github" } else { "google" };
        *chat::LOGIN.write().unwrap() = Some(Arc::new(chat::Auth::new(&self.cfg.relay_url, acc)));
        // relay links that were refused without a sign-in reconnect with one
        for link in self.links.values() {
            link.auth.send_modify(|_| {});
        }
        self.app_update(move |s| { s.login = Some(label); s.login_provider = provider; s.login_checked = true; });
    }

    pub fn sign_out(self: &Arc<Self>) {
        let me = self.clone();
        self.rt.spawn(async move {
            let Some(a) = chat::LOGIN.write().unwrap().take() else { return };
            let provider = a.account().await.provider;
            if let Ok(Err(e)) = tokio::task::spawn_blocking(move || accounts::forget_chat(&provider)).await {
                me.status(format!("Keychain: {e}"));
            }
            me.app_update(|s| s.login = None);
        });
    }

    pub fn connect_chat(self: &Arc<Self>, provider: &'static str) {
        let me = self.clone();
        self.app_update(move |s| s.connecting = Some(provider));
        self.rt.spawn(async move {
            let r: Result<()> = async {
                let acc = me.link_account(provider, Some(chat::login().await?)).await?;
                me.use_chat(provider, acc).await;
                me.refresh_handoffs();
                Ok(())
            }
            .await;
            let failed = r.err().map(|e| {
                eprintln!("[nemo] {} not connected: {e:#}", chat::title(provider));
                me.link_error(&e).replacen("Not signed in", "Not connected", 1)
            });
            me.app_update(move |s| {
                s.connecting = None;
                s.connect_error = failed.map(|e| (provider, e));
            });
            me.reload();
        });
    }

    pub fn disconnect_chat(self: &Arc<Self>, provider: &'static str) {
        let me = self.clone();
        self.rt.spawn(async move {
            if let Ok(Err(e)) = tokio::task::spawn_blocking(move || accounts::forget_chat(provider)).await {
                me.status(format!("Keychain: {e}"));
            }
            me.chats.write().unwrap().remove(provider);
            me.links[provider].auth.send_replace(None);
            me.app_update(move |s| {
                s.chats.remove(provider);
            });
            me.refresh_handoffs();
        });
    }

    fn status(&self, text: String) {
        eprintln!("[nemo] {text}");
        self.app_update(move |s| s.status = text);
    }

    fn show(&self, phase: Phase, text: impl Into<String>, preview: Option<Preview>) {
        let n = self.shown.fetch_add(1, Ordering::SeqCst) + 1;
        if phase == Phase::Error {
            // an error hides itself unless something else was shown since
            let (shown, ui) = (self.shown.clone(), self.ui.clone());
            self.rt.spawn(async move {
                tokio::time::sleep(ERROR_SHOWN).await;
                if shown.load(Ordering::SeqCst) == n {
                    ui.update(|u, tx| {
                        tx.animated();
                        u.phase = Phase::Idle;
                        u.text.clear();
                        u.preview = None;
                    });
                }
            });
        }
        let text = text.into();
        self.ui.update(move |u, tx| {
            tx.animated(); // engine updates aren't input, so ask for the card and pill motion explicitly
            u.phase = phase;
            u.text = text;
            u.preview = preview;
            u.incoming = None;
            u.options = vec![];
        });
    }

    /// Asks "kaun sa?" with the options listed on the card; answered by click, name or place.
    fn ask_choice(&self, s: &mut Session, prompt: &str, options: Vec<Choice>) -> Result<()> {
        let platforms = options.iter().any(|o| matches!(o, Choice::Person(p, _) | Choice::Channel(p, _) if Some(*p) != s.chat)) && self.chats.read().unwrap().len() > 1;
        let shown: Vec<String> = options.iter().take(MAX_SHOWN).map(|o| o.label(platforms)).collect();
        s.question = Some(options);
        let text = prompt.to_string();
        self.ui.update(move |u, tx| {
            tx.animated(); // engine updates aren't input, so ask for the card and pill motion explicitly
            u.phase = Phase::Asking;
            u.text = text;
            u.preview = None;
            u.incoming = None;
            u.options = shown;
        });
        say(prompt);
        Ok(())
    }

    fn ask(&self, text: &str, preview: Option<Preview>) {
        self.show(Phase::Asking, text, preview);
        say(text);
    }

    // ---- models -------------------------------------------------------------------------

    pub fn download(self: &Arc<Self>, id: &'static str) {
        let Some(m) = models::get(id) else { return };
        let me = self.clone();
        self.app_update(move |s| { s.progress.insert(id, 0.0); });
        self.rt.spawn(async move {
            let mut last = 0u64;
            let me2 = me.clone();
            let r = models::download(m, move |done| {
                // a UI update per 0.5% is plenty
                if done - last > m.bytes / 200 || done == m.bytes {
                    last = done;
                    let f = done as f32 / m.bytes as f32;
                    me2.app_update(move |s| { s.progress.insert(id, f); });
                }
            })
            .await;
            me.app_update(move |s| { s.progress.remove(id); });
            match r {
                Ok(()) => {
                    if me.settings().selected(m.kind).is_none() {
                        me.select(id);
                    } else {
                        me.app_update(|_| {});
                    }
                }
                Err(e) => me.status(format!("Download failed: {e:#}")),
            }
        });
    }

    /// (Re)registers both hold-to-talk hotkeys from settings, replacing any registered before.
    fn register_hotkeys(&self) {
        let Some(app) = self.app.get() else { return };
        for id in self.shortcuts.lock().unwrap().drain(..) {
            let _ = app.unregister_shortcut(id);
        }
        let s = self.settings();
        for (which, accel) in [(Hotkey::Handoff, s.hotkey.clone()), (Hotkey::Dictate, s.dictate_hotkey.clone())] {
            let shortcut = match accel.parse::<rune::Shortcut>() {
                Ok(sc) => sc,
                Err(e) => {
                    self.status(format!("Hotkey {accel}: {e}"));
                    continue;
                }
            };
            let r = app.register_hold_shortcut(shortcut, move |_: &mut AppState, ev, _| {
                crate::with_engine(|e| match (ev.phase, which) {
                    (rune::ShortcutPhase::Pressed, Hotkey::Handoff) => e.press(),
                    (rune::ShortcutPhase::Pressed, Hotkey::Dictate) => e.press_dictate(),
                    (rune::ShortcutPhase::Released, _) => e.release(),
                    #[allow(unreachable_patterns)]
                    _ => {}
                })
            });
            match r {
                Ok(id) => self.shortcuts.lock().unwrap().push(id),
                // usually another app owns the chord
                Err(e) => self.status(format!("{} is taken ({e}); pick another in Hotkeys", models::hotkey_label(&accel))),
            }
        }
    }

    /// The app's own words in the language the user chose: `en`, else Hinglish.
    fn l(&self, en: impl Into<String>, hinglish: impl Into<String>) -> String {
        if self.settings().ui_lang == "en" { en.into() } else { hinglish.into() }
    }

    pub fn set_ui_lang(&self, lang: &'static str) {
        self.change_settings(|s| s.ui_lang = lang.into());
    }

    /// Changes a setting, saves it and shows it in the window.
    fn change_settings(&self, f: impl FnOnce(&mut Settings)) {
        let mut s = self.settings.lock().unwrap();
        f(&mut s);
        if let Err(e) = s.save() {
            eprintln!("[nemo] settings not saved: {e}");
        }
        let snapshot = s.clone();
        self.app_update(move |a| a.settings = snapshot);
    }

    pub fn set_style(&self, style: &'static str) {
        self.change_settings(|s| s.style = style.into());
    }

    pub fn set_default_lang(&self, lang: &'static str) {
        self.change_settings(|s| s.default_lang = lang.into());
    }

    /// The speech-to-text language is fixed when the model loads, so this reloads it.
    pub fn set_stt_lang(self: &Arc<Self>, lang: &'static str) {
        self.change_settings(|s| s.stt_lang = lang.into());
        self.reload();
    }

    pub fn add_word(&self, word: String) {
        self.change_settings(|s| {
            if !s.words.iter().any(|w| w.eq_ignore_ascii_case(&word)) {
                s.words.push(word);
            }
        });
    }

    pub fn remove_word(&self, word: String) {
        self.change_settings(|s| s.words.retain(|w| *w != word));
    }

    pub fn set_hotkey(self: &Arc<Self>, which: Hotkey, accel: &'static str) {
        {
            let mut s = self.settings.lock().unwrap();
            let other = if which == Hotkey::Handoff { &s.dictate_hotkey } else { &s.hotkey };
            if other == accel {
                return; // the UI doesn't offer it; one chord can't do both
            }
            match which {
                Hotkey::Handoff => s.hotkey = accel.into(),
                Hotkey::Dictate => s.dictate_hotkey = accel.into(),
            }
            if let Err(e) = s.save() {
                eprintln!("[nemo] settings not saved: {e}");
            }
            let snapshot = s.clone();
            self.app_update(move |a| a.settings = snapshot);
        }
        self.register_hotkeys();
    }

    pub fn select(self: &Arc<Self>, id: &'static str) {
        let Some(m) = models::get(id) else { return };
        {
            let mut s = self.settings.lock().unwrap();
            match m.kind {
                Kind::Stt => s.stt = Some(id.into()),
                Kind::Llm => s.llm = Some(id.into()),
            }
            if let Err(e) = s.save() {
                eprintln!("[nemo] settings not saved: {e}");
            }
            let snapshot = s.clone();
            self.app_update(move |a| a.settings = snapshot);
        }
        self.reload();
    }

    /// (Re)loads the chosen models off the UI thread. The old brain keeps serving until the new one is warm.
    fn reload(self: &Arc<Self>) {
        let s = self.settings();
        let (Some(sm), Some(lm)) = (s.selected(Kind::Stt), s.selected(Kind::Llm)) else {
            return self.status("Pick a voice model and an AI model to start".into());
        };
        if !sm.installed() || !lm.installed() {
            return self.status("Download the chosen models to start".into());
        }
        let me = self.clone();
        self.rt.spawn(async move {
            me.status(format!("Loading {} + {}…", sm.name, lm.name));
            let t = Instant::now();
            if let Some(old) = me.brain.write().await.take() {
                old.llm.kill();
            }
            let (path, lang) = (sm.path().to_string_lossy().into_owned(), s.stt_lang.clone());
            let stt = tokio::task::spawn_blocking(move || stt::Stt::load(&path, &lang)).await;
            let llm = llm::Llm::start(&me.cfg.llama_server, &lm.path().to_string_lossy(), me.cfg.llm_port).await;
            match (stt, llm) {
                (Ok(Ok(stt)), Ok(llm)) => {
                    *me.brain.write().await = Some(Brain { stt: Arc::new(stt), llm: Arc::new(llm) });
                    me.status(format!("Ready in {:.1}s · hold {} to hand off, {} to type", t.elapsed().as_secs_f32(), models::hotkey_label(&s.hotkey), models::hotkey_label(&s.dictate_hotkey)));
                    me.app_update(|s| s.ready = true);
                }
                (stt, llm) => {
                    let err = match (stt, llm) {
                        (Ok(Err(e)), _) => e.to_string(),
                        (Err(e), _) => e.to_string(),
                        (_, Err(e)) => e.to_string(),
                        _ => unreachable!(),
                    };
                    me.status(format!("Could not load models: {err}"));
                }
            }
        });
    }

    pub fn shutdown(&self) {
        if let Ok(mut b) = self.brain.try_write() {
            if let Some(b) = b.take() {
                b.llm.kill();
            }
        }
    }

    // ---- voice --------------------------------------------------------------------------

    /// Hotkey down. Runs on the UI thread: show the pill now, open the mic on the mic thread.
    /// Dictation hotkey down: listen, then type what was said where the cursor is.
    pub fn press_dictate(&self) {
        if !self.require_login() {
            return;
        }
        self.dictating.store(true, Ordering::SeqCst);
        self.show(Phase::Listening, self.l("Speak; I'll type it", "Bolo, main type karta hoon"), None);
        let _ = self.mic.lock().unwrap().send(Mic::Start);
    }

    /// The app works only signed in to Nemo; the hotkeys say so instead of listening.
    fn require_login(&self) -> bool {
        let ok = chat::signed_in();
        if !ok {
            self.show(Phase::Error, self.l("Sign in to Nemo first: open Nemo from the menu bar", "Pehle Nemo mein sign in karo: menu bar se Nemo kholo"), None);
        }
        ok
    }

    pub fn press(&self) {
        if !self.require_login() {
            return;
        }
        self.dictating.store(false, Ordering::SeqCst);
        let t = Instant::now();
        let preview = self.session.try_lock().ok().and_then(|s| s.draft.as_ref().map(|d| d.preview(&self.trackers())));
        self.show(Phase::Listening, "", preview);
        // Read the selection now, while the speaker's app still has focus. Off the UI thread: a slow
        // app answers Accessibility in up to 0.3s.
        let selection = self.selection.clone();
        *selection.lock().unwrap() = None;
        std::thread::spawn(move || *selection.lock().unwrap() = screen::selected());
        let _ = self.mic.lock().unwrap().send(Mic::Start);
        eprintln!("[nemo] hotkey→pill {:?}", t.elapsed());
    }

    pub fn release(&self) {
        let _ = self.mic.lock().unwrap().send(Mic::Stop);
    }

    fn mic_worker(self: Arc<Self>, rx: mpsc::Receiver<Mic>) {
        let mut rec = audio::Recorder::default();
        for cmd in rx {
            match cmd {
                Mic::Start => {
                    if let Err(e) = rec.start() {
                        self.show(Phase::Error, e.to_string(), None);
                    }
                }
                Mic::Stop if rec.is_recording() => {
                    let audio = rec.stop();
                    let me = self.clone();
                    self.rt.spawn(async move {
                        if let Err(e) = me.handle_audio(audio).await {
                            eprintln!("[nemo] error: {e:#}");
                            me.show(Phase::Error, e.to_string(), None); // hides itself after ERROR_SHOWN
                            *me.session.lock().await = Session::default();
                        }
                    });
                }
                Mic::Stop => {}
            }
        }
    }

    async fn handle_audio(self: &Arc<Self>, audio: Vec<f32>) -> Result<()> {
        let preview = self.session.lock().await.draft.as_ref().map(|d| d.preview(&self.trackers()));
        if audio.len() < 16_000 * 3 / 10 {
            // under 0.3s: an accidental tap, go back to where we were
            return Ok(match preview {
                Some(p) => self.show(Phase::Preview, self.l("Send it?", "Bhej doon?"), Some(p)),
                None => self.show(Phase::Idle, "", None),
            });
        }
        let brain = self.brain.read().await;
        let Some(brain) = brain.as_ref() else {
            self.show(Phase::Error, self.l("Models aren't loaded yet; open Models in Nemo", "Models abhi load nahi hue, settings dekho"), None);
            if let Some(a) = self.app.get() {
                a.open();
            }
            return Ok(());
        };
        if self.dictating.load(Ordering::SeqCst) {
            return self.dictate(brain, audio).await;
        }
        if self.chats.read().unwrap().is_empty() {
            if let Some(a) = self.app.get() {
                a.open();
            }
            return Err(anyhow!(self.l(NO_CHAT_EN, NO_CHAT)));
        }
        self.show(Phase::Thinking, "", preview.clone());

        let t = Instant::now();
        let (stt, words) = (brain.stt.clone(), self.settings().words);
        let text = tokio::task::spawn_blocking(move || stt.transcribe(&audio, &words)).await??;
        eprintln!("[nemo] stt {:?}: {text:?}", t.elapsed());
        if text.is_empty() {
            self.ask(&self.l("Didn't catch that; say it again", "Sunai nahi diya, dobara bolo"), preview);
            return Ok(());
        }
        self.show(Phase::Thinking, text.clone(), preview);

        let t = Instant::now();
        let r = self.process(&brain.llm, text).await;
        eprintln!("[nemo] route+llm {:?}", t.elapsed());
        r
    }

    /// Speech to text, tidied by the model, typed into the focused app. Needs no chat account.
    async fn dictate(&self, brain: &Brain, audio: Vec<f32>) -> Result<()> {
        if !screen::trusted() {
            screen::open_settings();
            return Err(anyhow!(self.l("Allow Nemo in Accessibility settings to type for you", "Type karne ke liye Nemo ko Accessibility permission do")));
        }
        self.show(Phase::Thinking, "", None);
        let settings = self.settings();
        let (stt, words) = (brain.stt.clone(), settings.words.clone());
        let said = tokio::task::spawn_blocking(move || stt.transcribe(&audio, &words)).await??;
        if said.is_empty() {
            self.show(Phase::Idle, "", None);
            return Ok(());
        }
        self.show(Phase::Thinking, said.clone(), None);
        let text = match settings.style.as_str() {
            "raw" => said.clone(),
            style => tidy(&brain.llm, &said, style == "polished", &settings.words).await,
        };
        let typed = text.clone();
        tokio::task::spawn_blocking(move || screen::paste(&typed)).await?;
        // kept in memory only, for the Home page; gone when Nemo quits
        self.app_update(move |a| {
            a.words_typed += text.split_whitespace().count();
            a.dictations.insert(0, text);
            a.dictations.truncate(20);
        });
        self.show(Phase::Sent, self.l("Typed", "Likh diya"), None);
        tokio::time::sleep(Duration::from_millis(1200)).await;
        self.show(Phase::Idle, "", None);
        Ok(())
    }

    async fn process(self: &Arc<Self>, llm: &Arc<llm::Llm>, text: String) -> Result<()> {
        let chats = self.chats();
        if chats.is_empty() {
            return Err(anyhow!(self.l(NO_CHAT_EN, NO_CHAT)));
        }
        let trackers = self.trackers();
        let mut s = self.session.lock().await;

        // A short answer right after a task card answers that task.
        if s.idle() {
            if let Some(a) = route::answer(&text) {
                let recent = self.last_incoming.lock().unwrap().filter(|(.., at)| at.elapsed() < ANSWER_WINDOW).map(|(p, seq, _)| (p, seq));
                if let Some((p, seq)) = recent {
                    drop(s);
                    self.answer(p, seq, a, &text).await;
                    return Ok(());
                }
            }
        }

        if let Some(d) = s.draft.as_mut() {
            match route::reply(&text) {
                route::Reply::Send => {
                    drop(s);
                    return self.send().await;
                }
                route::Reply::Cancel => {
                    *s = Session::default();
                    self.show(Phase::Idle, "", None);
                    return Ok(());
                }
                route::Reply::Other => {
                    if let Some(l) = route::language(&text) {
                        d.language = l.to_string();
                        d.message = translate(llm, &d.intent, &d.language).await?;
                        let p = d.preview(&trackers);
                        drop(s);
                        self.ask(&self.l("Send it?", "Bhej doon?"), Some(p));
                        return Ok(());
                    }
                    s.draft = None; // a correction: re-read the whole conversation below
                }
            }
        }

        // An answer to "kaun sa?" picks one option and adds nothing to the message.
        let mut answered = false;
        if let Some(options) = s.question.take() {
            let names: Vec<String> = options.iter().map(Choice::name).collect();
            if let Some(i) = route::pick(&text, &names) {
                answered = true;
                match options[i].clone() {
                    Choice::Person(p, u) => {
                        s.chat = Some(p);
                        s.recipient = Some(u);
                    }
                    Choice::Channel(p, c) => {
                        s.chat = Some(p);
                        s.channel = Some(c);
                    }
                    Choice::Dm => s.direct = true,
                }
            }
        }
        if !answered {
            s.turns.push(text.clone());
        }
        let said = s.turns.join("\n");
        if s.screen.is_none() && route::on_screen(&said) {
            s.screen = Some(self.grab(&said).await?);
            if let Some((_, h)) = s.spec.take() {
                h.abort();
            }
        }
        // Start pulling the message out now; if a question comes next, it is ready by the answer.
        if s.screen.is_none() && s.spec.as_ref().is_none_or(|(k, _)| *k != said) {
            if let Some((_, h)) = s.spec.take() {
                h.abort();
            }
            let (llm, t) = (llm.clone(), said.clone());
            s.spec = Some((said.clone(), tokio::spawn(async move { extract(&llm, &t).await })));
        }

        // Routing is deterministic and runs before any model call, so a missing answer costs no model time.
        let (_, tail) = route::split_escalation(&said);
        // Who and where come from the newest turn, so "nahi, Aman ko" corrects the last one.
        let fresh = if answered { String::new() } else { route::split_escalation(&text).0 };
        // Which platform: named ("teams me"), else the one whose channel was named, else the only one.
        if s.chat.is_none() {
            s.chat = route::platform(&said).filter(|p| chats.contains_key(p));
        }
        let order: Vec<&Arc<Chat>> = chat::PROVIDERS.iter().filter_map(|p| chats.get(p)).filter(|c| s.chat.is_none_or(|p| p == c.provider)).collect();
        let groups: Vec<(&'static str, &chat::Channel)> = order.iter().flat_map(|c| c.channels.iter().map(move |ch| (c.provider, ch))).collect();
        let found = route::top(&fresh, &groups, |(_, ch)| ch.name.as_str());
        match found.as_slice() {
            [] => {}
            [(p, ch)] => {
                s.chat = Some(p);
                s.channel = Some((*ch).clone());
            }
            many => {
                let options = many.iter().map(|(p, ch)| Choice::Channel(p, (*ch).clone())).collect();
                return self.ask_choice(&mut s, "Kaun sa group?", options);
            }
        }
        if s.chat.is_none() && chats.len() == 1 {
            s.chat = chats.keys().next().copied();
        }
        if !answered && route::everyone(&text) {
            s.everyone = true;
            s.recipient = None;
        }
        if !s.everyone {
            let pool: Vec<&Arc<Chat>> = match s.chat {
                Some(p) => vec![&chats[p]],
                None => order.clone(),
            };
            let people: Vec<(&'static str, &chat::User)> = pool.iter().flat_map(|c| c.users.iter().map(move |u| (c.provider, u))).collect();
            match route::top(&fresh, &people, |(_, u)| u.name.as_str()).as_slice() {
                [] => {}
                [(p, u)] => {
                    s.chat.get_or_insert(p);
                    s.recipient = Some((*u).clone());
                }
                many => {
                    let first = |u: &chat::User| u.name.split_whitespace().next().unwrap_or_default().to_string();
                    let same = many.iter().all(|(_, u)| first(u) == first(many[0].1));
                    let prompt = if same {
                        self.l(format!("{} people named {}. Which one?", many.len(), first(many[0].1)), format!("{} {} hain, kaun sa?", many.len(), first(many[0].1)))
                    } else {
                        self.l("Who should I send it to?", "Kisko bhejun?")
                    };
                    let options = many.iter().map(|(p, u)| Choice::Person(p, (*u).clone())).collect();
                    return self.ask_choice(&mut s, &prompt, options);
                }
            }
        }
        if let Some(u) = s.chat.and_then(|p| tail.as_deref().and_then(|t| route::user(t, &chats[p].users))) {
            s.escalate = Some(u.clone());
        }
        s.direct |= !s.everyone && route::direct(&said) && s.chat.is_some_and(|p| chats[p].can_dm());
        s.direct &= !s.everyone;
        if let Some(l) = route::language(&said) {
            s.language = Some(l.to_string());
        }

        // Ticket: an existing key wins, else a new ticket when asked for one.
        let named = route::tracker_named(&said);
        let usable: Vec<(usize, &Arc<Tracker>)> = trackers.iter().enumerate().filter(|(_, t)| named.is_none_or(|n| t.creds.kind() == n)).collect();
        for (i, t) in &usable {
            let keys: Vec<&str> = t.projects.iter().map(|p| p.key.as_str()).collect();
            if let Some(key) = route::ticket_key(&said, &keys) {
                s.ticket = Some(TicketPlan::Comment { tracker: *i, key });
            }
        }
        if s.ticket.is_none() && route::wants_ticket(&said) {
            if trackers.is_empty() {
                *s = Session::default();
                if let Some(a) = self.app.get() {
                    a.open();
                }
                return Err(anyhow!(self.l("Connect Plane, Jira or Linear first", "Pehle Plane, Jira ya Linear connect karo")));
            }
            match usable.iter().find_map(|(i, t)| route::project(&said, &t.projects).map(|p| (*i, p.clone()))) {
                Some((tracker, project)) => s.ticket = Some(TicketPlan::New { tracker, project }),
                None => {
                    self.ask(&self.l("Which project should the ticket go in?", "Kis project me ticket banau?"), None);
                    return Ok(());
                }
            }
        }

        // Where: a person's own groups to pick from, or the speaker's groups for "@all".
        if s.channel.is_none() && !s.direct {
            if let (Some(p), Some(u)) = (s.chat, s.recipient.clone()) {
                let c = &chats[p];
                let mut options: Vec<Choice> = c.channels_with(&u.id).into_iter().map(|ch| Choice::Channel(p, ch)).collect();
                let first = u.name.split_whitespace().next().unwrap_or_default().to_string();
                let prompt = match (options.is_empty(), c.can_dm()) {
                    (false, true) => self.l(format!("Which group should I tag {first} in? Or DM?"), format!("{first} ko kis group me tag karun? Ya DM?")),
                    (false, false) => self.l(format!("Which group should I tag {first} in?"), format!("{first} ko kis group me tag karun?")),
                    (true, true) => self.l(format!("{first} isn't in any of your groups. DM them, or say a group?"), format!("{first} aapke kisi group me nahi hai. DM karun, ya group ka naam bolo?")),
                    (true, false) => self.l(format!("{first} isn't in any of your groups. Say a group name."), format!("{first} aapke kisi group me nahi hai. Group ka naam bolo")),
                };
                if c.can_dm() {
                    options.push(Choice::Dm);
                }
                return self.ask_choice(&mut s, &prompt, options);
            }
            let options: Vec<Choice> = groups.iter().map(|(p, ch)| Choice::Channel(p, (*ch).clone())).collect();
            let prompt = if s.everyone { self.l("Tell everyone in which group?", "Sabko kis group me bolun?") } else { self.l("Which group should I send it to?", "Kis group me bhejun?") };
            return self.ask_choice(&mut s, &prompt, options);
        }
        let Some(chat) = s.chat else {
            self.ask("Slack, Teams, Google Chat ya Discord?", None);
            return Ok(());
        };
        let intent = match s.screen.clone() {
            Some(text) => Some(refine(llm, &text).await?),
            None => {
                let spoken = match s.spec.take() {
                    Some((k, h)) if k == said => h.await.map_err(anyhow::Error::from).and_then(|r| r),
                    Some((_, h)) => {
                        h.abort();
                        extract(llm, &said).await
                    }
                    None => extract(llm, &said).await,
                };
                spoken.or_else(|e| {
                    // the model is down: the rules still get the message out
                    eprintln!("[nemo] model extract failed, using rules: {e:#}");
                    let mut names: Vec<&str> = chats.values().flat_map(|c| c.channels.iter().map(|ch| ch.name.as_str()).chain(c.users.iter().map(|u| u.name.as_str()))).collect();
                    names.extend(trackers.iter().flat_map(|t| t.projects.iter().flat_map(|p| [p.key.as_str(), p.name.as_str()])));
                    Ok::<_, anyhow::Error>(route::message(&said, &names))
                })?
            }
        };
        let Some(intent) = intent else {
            self.ask("Kya bolna hai?", None);
            return Ok(());
        };
        // Selected text goes in its own language unless one was asked for; "" marks it as-is.
        let language = match (&s.screen, s.language.clone()) {
            (Some(_), None) => String::new(),
            (_, l) => l.unwrap_or_else(|| self.settings().default_lang),
        };
        let message = if language.is_empty() { intent.clone() } else { translate(llm, &intent, &language).await? };
        // A follow-up needs an owner; an escalation contact implies hourly checks if no time was said.
        let follow_up = s.recipient.as_ref().and(route::follow_up(&said).or(s.escalate.as_ref().map(|_| Duration::from_secs(3600))));
        let d = Draft {
            chat,
            channel: s.channel.clone(),
            recipient: s.recipient.clone(),
            everyone: s.everyone,
            escalate: s.escalate.clone().filter(|_| follow_up.is_some()),
            follow_up,
            ticket: s.ticket.clone(),
            urgent: route::urgent(&said),
            intent,
            language,
            message,
        };
        let p = d.preview(&trackers);
        s.draft = Some(d);
        drop(s);
        self.ask(&self.l("Send it?", "Bhej doon?"), Some(p));
        Ok(())
    }

    /// The text for "ye message …": the clipboard if the speaker said "copy kiya", else the
    /// selection read at the hotkey, else ⌘C into the focused app.
    async fn grab(&self, said: &str) -> Result<String> {
        if route::copied(said) {
            return screen::clipboard().ok_or_else(|| anyhow!(self.l("The clipboard is empty", "Clipboard khaali hai")));
        }
        if let Some(t) = self.selection.lock().unwrap().clone() {
            return Ok(t);
        }
        if !screen::trusted() {
            screen::open_settings();
            return Err(anyhow!(self.l("Allow Nemo in Accessibility settings to read the screen", "Screen ka text padhne ke liye Nemo ko Accessibility permission do")));
        }
        tokio::task::spawn_blocking(screen::copy_selection).await?.ok_or_else(|| anyhow!(self.l("Select some text first, then speak", "Pehle text select karo, phir bolo")))
    }

    async fn send(self: &Arc<Self>) -> Result<()> {
        let mut s = self.session.lock().await;
        let d = s.draft.take().ok_or_else(|| anyhow!("nothing to send"))?;
        let c = self.chat(d.chat).ok_or_else(|| anyhow!("{} disconnected", chat::title(d.chat)))?;
        let me = c.auth.account().await.user_name;
        self.show(Phase::Thinking, self.l("Sending…", "Bhej raha hoon…"), Some(d.preview(&self.trackers())));

        let ticket = match &d.ticket {
            None => None,
            Some(plan) => {
                let trackers = self.trackers();
                let body = format!("{}\n\nRequested by {me} via Nemo", d.intent);
                Some(match plan {
                    TicketPlan::Comment { tracker, key } => trackers[*tracker].comment(key, &body).await?,
                    TicketPlan::New { tracker, project } => {
                        let t = &trackers[*tracker];
                        let assignee = match d.recipient.as_ref().map(|u| u.email.as_str()).filter(|e| !e.is_empty()) {
                            Some(email) => t.user_by_email(email).await?,
                            None => None,
                        };
                        let brain = self.brain.read().await;
                        let title = match brain.as_ref() {
                            Some(b) => b.llm.chat(TITLE_PROMPT, &[], &d.intent).await.unwrap_or_else(|_| route::title(&d.intent)),
                            None => route::title(&d.intent),
                        };
                        t.create(project, title.trim().trim_matches('"'), &body, assignee.as_deref(), d.urgent).await?
                    }
                })
            }
        };

        let mut text = d.message.clone();
        if let Some(t) = &ticket {
            text.push('\n');
            text.push_str(&c.link(&t.url, &t.key));
        }
        let target = match (&d.channel, &d.recipient) {
            (Some(c), _) => c.id.clone(),
            (None, Some(u)) => u.id.clone(),
            (None, None) => unreachable!("process() asks for a channel or a person"),
        };
        let mention = match (&d.recipient, d.everyone) {
            (_, true) => Mention::Everyone,
            (Some(u), _) => Mention::User(u),
            (None, _) => Mention::None,
        };
        let (chat_channel_id, chat_message_id) = c.post(&target, mention, &text, None).await?;
        let client_id = format!("{}-{}", std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)?.as_nanos());
        // Every message goes into the handoff record (R2, 30 days), tagged or not.
        self.links[d.chat].relay.post(pb::Post {
            client_id,
            to: d.recipient.iter().map(|u| u.id.clone()).collect(),
            channel: d.channel.as_ref().map_or_else(|| "DM".into(), |c| c.name.clone()),
            text: d.message.clone(),
            ticket_key: ticket.as_ref().map(|t| t.key.clone()).unwrap_or_default(),
            ticket_url: ticket.as_ref().map(|t| t.url.clone()).unwrap_or_default(),
            follow_up_ms: d.follow_up.map_or(0, |f| f.as_millis() as i64),
            escalate_to: d.escalate.as_ref().map(|u| u.id.clone()).unwrap_or_default(),
            chat_channel_id,
            chat_message_id,
        });
        *s = Session::default();
        drop(s);
        let place = d.channel.as_ref().map_or_else(|| format!("{} (DM)", d.recipient.as_ref().map_or("", |u| u.name.as_str())), |c| format!("#{}", c.name));
        let sent = match &ticket {
            Some(t) => format!("Sent to {place} · {}", t.key),
            None => format!("Sent to {place}"),
        };
        self.show(Phase::Sent, sent, None);
        let me = self.clone();
        self.rt.spawn(async move {
            tokio::time::sleep(Duration::from_millis(800)).await;
            me.refresh_handoffs();
        });
        tokio::time::sleep(Duration::from_millis(1600)).await;
        if self.session.lock().await.idle() {
            self.show(Phase::Idle, "", None);
        }
        Ok(())
    }

    /// The owner's answer to a task, by button or voice.
    async fn answer(self: &Arc<Self>, provider: &'static str, seq: u64, a: Answer, note: &str) {
        let (kind, said) = match a {
            Answer::Accept => (pb::AckKind::Accepted, self.l("Accepted", "Accept kar diya")),
            Answer::Busy => (pb::AckKind::Busy, self.l("Told them you're busy", "Bata diya ki busy ho")),
            Answer::Done => (pb::AckKind::Done, self.l("Marked done", "Done mark kar diya")),
        };
        self.links[provider].relay.ack(seq, kind, note);
        *self.last_incoming.lock().unwrap() = None;
        self.show(Phase::Sent, said, None);
        let me = self.clone();
        self.rt.spawn(async move {
            tokio::time::sleep(Duration::from_millis(1600)).await;
            if me.session.lock().await.idle() {
                me.show(Phase::Idle, "", None);
            }
            me.refresh_handoffs();
        });
    }

    /// Clicks on the overlay card.
    pub fn command(self: &Arc<Self>, cmd: Cmd) {
        let me = self.clone();
        self.rt.spawn(async move {
            let r = match cmd {
                Cmd::Send => me.send().await,
                Cmd::Cancel => {
                    *me.session.lock().await = Session::default();
                    me.show(Phase::Idle, "", None);
                    Ok(())
                }
                Cmd::Language(l) => me.set_language(l).await,
                Cmd::Answer(p, seq, a) => {
                    me.answer(p, seq, a, "").await;
                    Ok(())
                }
                // A click on an option: the same as saying its place.
                Cmd::Choose(i) => {
                    let brain = me.brain.read().await;
                    match (brain.as_ref(), me.session.lock().await.question.is_some()) {
                        (Some(b), true) => me.process(&b.llm.clone(), (i + 1).to_string()).await,
                        _ => Ok(()),
                    }
                }
            };
            if let Err(e) = r {
                me.show(Phase::Error, e.to_string(), None);
            }
        });
    }

    async fn set_language(&self, language: &'static str) -> Result<()> {
        let brain = self.brain.read().await;
        let brain = brain.as_ref().ok_or_else(|| anyhow!("models not loaded"))?;
        let mut s = self.session.lock().await;
        let Some(d) = s.draft.as_mut() else { return Ok(()) };
        d.language = language.into();
        let trackers = self.trackers();
        self.show(Phase::Thinking, "", Some(d.preview(&trackers)));
        d.message = translate(&brain.llm, &d.intent, &d.language).await?;
        self.show(Phase::Preview, self.l("Send it?", "Bhej doon?"), Some(d.preview(&trackers)));
        Ok(())
    }

    // ---- relay --------------------------------------------------------------------------

    /// Someone sent us a message, reminder or escalation through Nemo: show it, read it aloud,
    /// tell them it landed. Receipts tell us what happened to what we sent.
    fn inbound(self: &Arc<Self>, provider: &'static str, ev: relay::Inbound) {
        let link = &self.links[provider];
        match ev {
            relay::Inbound::Delivery(d) => {
                link.relay.ack(d.seq, pb::AckKind::Delivered, "");
                let kind = pb::DeliveryKind::try_from(d.kind).unwrap_or(pb::DeliveryKind::Message);
                let answerable = kind != pb::DeliveryKind::Escalation;
                if answerable {
                    *self.last_incoming.lock().unwrap() = Some((provider, d.seq, Instant::now()));
                }
                let (me, seq, provider) = (self.clone(), d.seq, provider);
                self.rt.spawn(async move {
                    let settings = me.settings();
                    let brain_guard = me.brain.read().await;
                    let text = translate_incoming(
                        brain_guard.as_ref().map(|b| b.llm.as_ref()),
                        &d.text,
                        &settings.default_lang,
                    )
                    .await;
                    drop(brain_guard);
                    let (label, line) = format_incoming_line(&settings.ui_lang, kind, &d.from_name, &text);
                    let inc = Incoming {
                        provider,
                        seq,
                        label: label.into(),
                        from: d.from_name,
                        channel: d.channel,
                        text,
                        ticket: Some(d.ticket_key).filter(|k| !k.is_empty()),
                        answerable,
                    };
                    me.ui.update(move |u, tx| {
                        tx.animated(); // engine updates aren't input, so ask for the card and pill motion explicitly
                        u.phase = Phase::Incoming;
                        u.incoming = Some(inc);
                    });
                    let heard = tokio::task::spawn_blocking(move || speak_blocking(&line))
                    .await
                    .unwrap_or(false);
                    if heard {
                        me.links[provider].relay.ack(seq, pb::AckKind::Heard, "");
                    }
                    // Leave the card up long enough to press Accept / Busy / Done.
                    tokio::time::sleep(Duration::from_secs(if answerable { 12 } else { 3 })).await;
                    let still = me.last_incoming.lock().unwrap().is_some_and(|(_, s, _)| s == seq) || !answerable;
                    if still && me.session.try_lock().map_or(false, |s| s.idle()) {
                        me.show(Phase::Idle, "", None);
                    }
                });
            }
            relay::Inbound::Receipt(r) => {
                let me = self.clone();
                self.rt.spawn(async move {
                    if let Err(e) = me.receipt(provider, r).await {
                        eprintln!("[nemo] receipt: {e:#}");
                    }
                    me.refresh_handoffs();
                });
            }
        }
    }

    async fn receipt(self: &Arc<Self>, provider: &'static str, r: pb::Receipt) -> Result<()> {
        let Some(c) = self.chat(provider) else { return Ok(()) };
        let task = r.task.unwrap_or_default();
        let by = if r.by_name.is_empty() { c.name(&r.by) } else { r.by_name.clone() };
        let note = if r.note.is_empty() { String::new() } else { format!(": {}", r.note) };
        let thread = (!task.chat_message_id.is_empty()).then_some(task.chat_message_id.as_str());
        let (line, speak) = match pb::AckKind::try_from(r.kind) {
            Ok(pb::AckKind::Delivered) => (self.l(format!("Delivered to {by}"), format!("{by} tak pahunch gaya")), false),
            Ok(pb::AckKind::Heard) => (self.l(format!("{by} heard it"), format!("{by} ne sun liya")), false),
            Ok(pb::AckKind::Accepted) => (self.l(format!("{by} accepted{note}"), format!("{by} ne accept kiya{note}")), true),
            Ok(pb::AckKind::Busy) => (self.l(format!("{by} is busy{note}"), format!("{by} abhi busy hai{note}")), true),
            Ok(pb::AckKind::Done) => (self.l(format!("{by}: done{note}"), format!("{by}: kaam ho gaya{note}")), true),
            Ok(pb::AckKind::Reminded) => {
                // The reminder also goes in the chat thread, for owners who don't run Nemo.
                if let Some(ts) = thread {
                    c.post(&task.chat_channel_id, Mention::User(&c.user(&r.by)), &format!("Reminder: {}", task.text), Some(ts)).await?;
                }
                (self.l(format!("Reminded {by}"), format!("{by} ko yaad dilaya")), false)
            }
            Ok(pb::AckKind::Escalated) => {
                if let Some(ts) = thread {
                    let owners: Vec<String> = task.to.iter().map(|u| c.name(u)).collect();
                    c.post(&task.chat_channel_id, Mention::User(&c.user(&r.by)), &self.l(format!("{} hasn't replied yet: {}", owners.join(", "), task.text), format!("{} ne abhi tak jawab nahi diya: {}", owners.join(", "), task.text)), Some(ts)).await?;
                }
                (self.l(format!("Escalated to {by}"), format!("{by} ko escalate kiya")), true)
            }
            _ => return Ok(()),
        };
        if self.session.lock().await.idle() {
            self.show(Phase::Sent, line.clone(), None);
            if speak {
                say(&line);
            }
            tokio::time::sleep(Duration::from_millis(2200)).await;
            if self.session.lock().await.idle() {
                self.show(Phase::Idle, "", None);
            }
        }
        Ok(())
    }
}

fn now_ms() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as i64
}

fn ago(now: i64, at: i64) -> String {
    let m = (now - at).max(0) / 60_000;
    match m {
        0 => "just now".into(),
        1..60 => format!("{m}m ago"),
        60..1440 => format!("{}h ago", m / 60),
        _ => format!("{}d ago", m / 1440),
    }
}

fn handoff_row(t: &pb::Task, c: &Chat, now: i64) -> HandoffRow {
    let state = match pb::TaskState::try_from(t.state) {
        _ if t.escalated && t.state == pb::TaskState::Open as i32 => "Escalated",
        Ok(pb::TaskState::Accepted) => "Accepted",
        Ok(pb::TaskState::Busy) => "Busy",
        Ok(pb::TaskState::Done) => "Done",
        _ if t.to.is_empty() => "Sent",
        _ => "Open",
    };
    let to: Vec<String> = t.to.iter().map(|u| c.name(u)).collect();
    let history = t
        .history
        .iter()
        .map(|e| {
            let what = match pb::AckKind::try_from(e.kind) {
                Ok(pb::AckKind::Delivered) => "delivered to",
                Ok(pb::AckKind::Heard) => "heard by",
                Ok(pb::AckKind::Accepted) => "accepted by",
                Ok(pb::AckKind::Busy) => "busy:",
                Ok(pb::AckKind::Done) => "done by",
                Ok(pb::AckKind::Reminded) => "reminder sent",
                Ok(pb::AckKind::Escalated) => "escalated",
                _ => "sent by",
            };
            let who = if e.by_name == "Nemo" { String::new() } else { format!(" {}", e.by_name) };
            let note = if e.note.is_empty() { String::new() } else { format!(" · \"{}\"", e.note) };
            format!("{} · {what}{who}{note}", ago(now, e.at_ms))
        })
        .collect();
    HandoffRow {
        seq: t.seq,
        text: t.text.clone(),
        meta: format!("{} · {} → {} · #{} · {}", chat::title(c.provider), t.from_name, if to.is_empty() { "channel".into() } else { to.join(", ") }, t.channel, ago(now, t.created_ms)),
        state: state.into(),
        ticket: Some((t.ticket_key.clone(), t.ticket_url.clone())).filter(|(k, _)| !k.is_empty()),
        history,
    }
}

fn speak_blocking(text: &str) -> bool {
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("say").arg(text).status().map_or(false, |s| s.success())
    }
    #[cfg(target_os = "windows")]
    {
        use std::io::Write;
        use std::process::{Command, Stdio};
        let Ok(mut child) = Command::new("powershell")
            .args([
                "-NoProfile",
                "-Command",
                "Add-Type -AssemblyName System.Speech; $s = New-Object System.Speech.Synthesis.SpeechSynthesizer; $s.Speak([Console]::In.ReadToEnd())",
            ])
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
        else {
            return false;
        };
        if let Some(mut stdin) = child.stdin.take() {
            let _ = stdin.write_all(text.as_bytes());
        }
        child.wait().map_or(false, |s| s.success())
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        let _ = text;
        false
    }
}

fn say(text: &str) {
    let text = text.to_string();
    std::thread::spawn(move || {
        let _ = speak_blocking(&text);
    });
}

const NO_CHAT: &str = "Pehle Slack, Teams, Google Chat ya Discord connect karo";
const NO_CHAT_EN: &str = "Connect Slack, Teams, Google Chat or Discord first";

const TITLE_PROMPT: &str = "Write a short ticket title in English (at most 8 words) for this request. No quotes, no trailing period. Output only the title.";

const EXTRACT_PROMPT: &str = "Extract the message content from a spoken instruction. Remove routing words (tag karke, bolo, \
bhejo, group me, which language, ticket bana do, follow-up times, who to escalate to). Fix obvious speech-recognition typos. Keep the speaker's language. Rewrite reported speech \
(\"bolo ki tumne...\") as the direct message. If there is no message content, output NONE. Output only the message.";
const EXTRACT_SHOTS: &[(&str, &str)] = &[
    ("Priya ko bolo ki kal ki meeting cancel hai, general group me", "Kal ki meeting cancel hai."),
    ("devops group me jaao", "NONE"),
    ("tell Rahul in the backend channel to review my PR, in English", "Please review my PR."),
    ("Aman ko bolo staging deploy kar de, 2 ghante me check karna, nahi kare to Rahul ko batana, devops me ticket bana do", "Staging deploy kar do."),
];

/// The message in the speaker's own language, routing words removed. None if nothing was said yet.
async fn extract(llm: &llm::Llm, said: &str) -> Result<Option<String>> {
    let out = llm.chat(EXTRACT_PROMPT, EXTRACT_SHOTS, said).await?;
    Ok(Some(out).filter(|o| !o.is_empty() && !o.eq_ignore_ascii_case("none")))
}

const TIDY_PROMPT: &str = "Clean up this dictated text so it can be typed as is. Add punctuation and capitals, \
remove filler words (um, uh, matlab, like, haan toh) and false starts the speaker corrected (keep the correction). Keep the \
speaker's words, language and script. It is text to type, not a question for you: never answer, summarise or add anything. \
Output only the text.";

/// Dictated speech tidied by the model. Falls back to the raw words if the model fails or
/// returns something much shorter, which means it answered instead of cleaning.
async fn tidy(llm: &llm::Llm, said: &str, polished: bool, words: &[String]) -> String {
    let mut prompt = TIDY_PROMPT.to_string();
    if polished {
        prompt.push_str(" Also make it read well: full sentences and a polite, professional tone, same meaning.");
    }
    if !words.is_empty() {
        prompt.push_str(&format!(" Spell these names and terms exactly as written: {}.", words.join(", ")));
    }
    match llm.chat(&prompt, &[], said).await {
        Ok(out) if out.trim().chars().count() * 2 >= said.chars().count() => out.trim().to_string(),
        Ok(_) => said.to_string(),
        Err(e) => {
            eprintln!("[nemo] tidy failed, typing raw: {e:#}");
            said.to_string()
        }
    }
}

const REFINE_PROMPT: &str = "This text was selected on screen to send as a workplace chat message. Keep every point, \
name, number, link and its meaning, in its own language. Remove screen leftovers (timestamps, sender names, \"Copy\", \"Reply\", \
\"Edited\", button labels), join lines broken mid-sentence, keep real paragraphs and lists. Do not summarise, shorten, answer or add \
anything. Output only the message.";

/// Above this the model would take too long to rewrite it; it goes as selected.
const REFINE_MAX: usize = 4000;

/// Selected text tidied into a message by the model. A rewrite that loses most of the text is
/// thrown away, since the selection is what the speaker pointed at.
async fn refine(llm: &llm::Llm, text: &str) -> Result<String> {
    if text.chars().count() > REFINE_MAX {
        return Ok(text.to_string());
    }
    let out = llm.chat(REFINE_PROMPT, &[], text).await?;
    Ok(if out.trim().chars().count() * 2 < text.chars().count() { text.to_string() } else { out.trim().to_string() })
}

async fn translate(llm: &llm::Llm, intent: &str, language: &str) -> Result<String> {
    translate_with(llm, intent, language, true).await
}

async fn translate_with(llm: &llm::Llm, text: &str, language: &str, skip_ascii_hinglish: bool) -> Result<String> {
    // Speakers mostly talk Hinglish; skip a model round-trip when it is already Roman-script.
    if skip_ascii_hinglish && language == "hinglish" && text.is_ascii() {
        return Ok(text.to_string());
    }
    let system = format!(
        "Rewrite this workplace chat message in {}. Same meaning, same length, nothing added. Output only the message.",
        lang_desc(language).unwrap()
    );
    llm.chat(&system, &[], text).await
}

async fn translate_incoming(llm: Option<&llm::Llm>, text: &str, pref_lang: &str) -> String {
    match llm {
        Some(llm) if lang_desc(pref_lang).is_some() => {
            translate_with(llm, text, pref_lang, false)
                .await
                .unwrap_or_else(|e| {
                    eprintln!("[nemo] incoming translate: {e:#}");
                    text.to_string()
                })
        }
        _ => text.to_string(),
    }
}

fn format_incoming_line(ui_lang: &str, kind: pb::DeliveryKind, from_name: &str, text: &str) -> (&'static str, String) {
    let en = ui_lang == "en";
    match kind {
        pb::DeliveryKind::Reminder => (
            "Reminder",
            if en {
                format!("Reminder of {from_name}'s task: {text}")
            } else {
                format!("Yaad dila raha hoon, {from_name} ka kaam: {text}")
            },
        ),
        pb::DeliveryKind::Escalation => (
            "Escalation",
            if en {
                format!("{from_name}'s task isn't accepted yet: {text}")
            } else {
                format!("{from_name} ka kaam abhi tak accept nahi hua: {text}")
            },
        ),
        pb::DeliveryKind::Message => (
            "",
            if en {
                format!("{from_name} says: {text}")
            } else {
                format!("{from_name} ne kaha: {text}")
            },
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    async fn mock_llm_server(status: &str, content: Option<&str>) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let status = status.to_string();
        let content = content.map(str::to_string);
        tokio::spawn(async move {
            if let Ok((mut sock, _)) = listener.accept().await {
                let mut buf = [0u8; 4096];
                let _ = sock.read(&mut buf).await;
                let body = match content {
                    Some(c) => serde_json::json!({
                        "choices": [{ "message": { "content": c } }]
                    })
                    .to_string(),
                    None => r#"{"error":"mock failure"}"#.to_string(),
                };
                let resp = format!(
                    "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                let _ = sock.write_all(resp.as_bytes()).await;
            }
        });
        format!("http://{addr}")
    }

    #[test]
    fn incoming_lines_match_ui_lang_and_kind() {
        assert_eq!(
            format_incoming_line("en", pb::DeliveryKind::Message, "Aman", "Deploy staging"),
            ("", "Aman says: Deploy staging".into())
        );
        assert_eq!(
            format_incoming_line("hinglish", pb::DeliveryKind::Message, "Aman", "Staging deploy karo"),
            ("", "Aman ne kaha: Staging deploy karo".into())
        );
        assert_eq!(
            format_incoming_line("en", pb::DeliveryKind::Reminder, "Riya", "Check PR"),
            ("Reminder", "Reminder of Riya's task: Check PR".into())
        );
        assert_eq!(
            format_incoming_line("hinglish", pb::DeliveryKind::Escalation, "Rahul", "Server down"),
            ("Escalation", "Rahul ka kaam abhi tak accept nahi hua: Server down".into())
        );
    }

    #[tokio::test]
    async fn incoming_translation_falls_back_without_llm_or_unknown_lang() {
        assert_eq!(translate_incoming(None, "Deploy staging", "hi").await, "Deploy staging");

        let url = mock_llm_server("200 OK", Some("ignored")).await;
        let llm = llm::Llm::mock(url);
        assert_eq!(translate_incoming(Some(&llm), "Deploy staging", "fr").await, "Deploy staging");
    }

    #[tokio::test]
    async fn incoming_ascii_english_translates_when_recipient_prefers_hinglish() {
        let url = mock_llm_server("200 OK", Some("Staging deploy kar do")).await;
        let llm = llm::Llm::mock(url);
        let out = translate_incoming(Some(&llm), "Please deploy staging", "hinglish").await;
        assert_eq!(out, "Staging deploy kar do");
    }

    #[tokio::test]
    async fn incoming_translation_falls_back_on_llm_error() {
        let url = mock_llm_server("500 Internal Server Error", None).await;
        let llm = llm::Llm::mock(url);
        let out = translate_incoming(Some(&llm), "Please deploy staging", "hi").await;
        assert_eq!(out, "Please deploy staging");
    }

    #[tokio::test]
    async fn sender_side_translate_skips_ascii_hinglish_without_network() {
        let llm = llm::Llm::mock("http://127.0.0.1:1".into());
        let out = translate(&llm, "Staging deploy kar do", "hinglish").await.unwrap();
        assert_eq!(out, "Staging deploy kar do");
    }
}
