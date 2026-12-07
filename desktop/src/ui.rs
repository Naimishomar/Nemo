//! Views. The overlay is the Wispr-style pill + preview card at the bottom of the screen;
//! the window is where the user picks and downloads models.

use crate::models::{self, Kind, Model, Settings};
use crate::route::Answer;
use crate::{chat, trackers};
use rune::{Color, Cx, El, Icon, Image, ImageCache, LoopSpec, Stagger, SurfaceFit, TextEdit, TextStyle, Transition, Waker, col, el, icon, row, text, text_input};
use std::collections::HashMap;
use std::sync::OnceLock;

// ---- brand logos ------------------------------------------------------------------------

/// Same marks as the website (frontend/src/components/Brands.jsx), keyed like chat::PROVIDERS
/// and trackers::KINDS.
const BRANDS: [(&str, &[u8]); 9] = [
    ("google", include_bytes!("../assets/brands/google.svg")),
    ("github", include_bytes!("../assets/brands/github.svg")),
    ("slack", include_bytes!("../assets/brands/slack.svg")),
    ("teams", include_bytes!("../assets/brands/teams.svg")),
    ("gchat", include_bytes!("../assets/brands/gchat.svg")),
    ("discord", include_bytes!("../assets/brands/discord.svg")),
    ("plane", include_bytes!("../assets/brands/plane.svg")),
    ("jira", include_bytes!("../assets/brands/jira.svg")),
    ("linear", include_bytes!("../assets/brands/linear.svg")),
];
const LOGO: f32 = 28.0;
static LOGOS: OnceLock<(ImageCache, Vec<(&'static str, Image)>)> = OnceLock::new();

/// Rasterizes the brand logos off-thread once; `wait` blocks until done (headless scenes).
pub fn load_logos(waker: Waker, wait: bool) {
    let (_, logos) = LOGOS.get_or_init(|| {
        let cache = ImageCache::new(waker);
        let logos = BRANDS.iter().map(|&(k, svg)| (k, cache.svg(svg, LOGO, 2.0))).collect();
        (cache, logos)
    });
    if wait {
        for (_, img) in logos { img.wait().ok(); }
    }
}

/// The logo for a provider or tracker, or an empty box of the same size while it decodes.
fn brand(key: &str) -> El {
    brand_sized(key, LOGO)
}

fn brand_sized(key: &str, size: f32) -> El {
    let img = LOGOS.get().and_then(|(_, l)| l.iter().find(|(k, _)| *k == key)).map(|(_, i)| i).filter(|i| i.size().is_some());
    let b = el().size(size, size);
    match img { Some(i) => b.pixels_fit(i.pixels(), SurfaceFit::Fit), None => b }
}

// ---- nav icons (stroke, tinted by .color()) ---------------------------------------------

macro_rules! stroke_icon {
    ($name:literal, $body:literal) => {
        Icon::svg($name, concat!(r#"<svg viewBox="0 0 24 24" fill="none" stroke="black" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round">"#, $body, "</svg>"))
    };
}
static I_HOME: Icon = stroke_icon!("home", r#"<rect x="3" y="3" width="7" height="7" rx="1.5"/><rect x="14" y="3" width="7" height="7" rx="1.5"/><rect x="3" y="14" width="7" height="7" rx="1.5"/><rect x="14" y="14" width="7" height="7" rx="1.5"/>"#);
static I_SEND: Icon = stroke_icon!("handoffs", r#"<path d="M22 2 11 13"/><path d="M22 2l-7 20-4-9-9-4z"/>"#);
static I_BOOK: Icon = stroke_icon!("dictionary", r#"<path d="M4 19.5A2.5 2.5 0 0 1 6.5 17H20V2H6.5A2.5 2.5 0 0 0 4 4.5z"/><path d="M6.5 17A2.5 2.5 0 0 0 4 19.5 2.5 2.5 0 0 0 6.5 22H20v-5"/>"#);
static I_TYPE: Icon = stroke_icon!("style", r#"<path d="M4 7V4h16v3"/><path d="M9 20h6"/><path d="M12 4v16"/>"#);
static I_KEY: Icon = stroke_icon!("shortcuts", r#"<rect x="2" y="6" width="20" height="12" rx="2"/><path d="M6 10h.01M10 10h.01M14 10h.01M18 10h.01M7 14h10"/>"#);
static I_CPU: Icon = stroke_icon!("models", r#"<rect x="5" y="5" width="14" height="14" rx="2"/><path d="M9 9h6v6H9zM9 1v4M15 1v4M9 19v4M15 19v4M1 9h4M1 15h4M19 9h4M19 15h4"/>"#);
static I_USERS: Icon = stroke_icon!("accounts", r#"<path d="M17 21v-2a4 4 0 0 0-4-4H5a4 4 0 0 0-4 4v2"/><circle cx="9" cy="7" r="4"/><path d="M23 21v-2a4 4 0 0 0-3-3.87M16 3.13a4 4 0 0 1 0 7.75"/>"#);

fn page_icon(p: Page) -> &'static Icon {
    match p {
        Page::Home => &I_HOME,
        Page::Handoffs => &I_SEND,
        Page::Dictionary => &I_BOOK,
        Page::Style => &I_TYPE,
        Page::Shortcuts => &I_KEY,
        Page::Models => &I_CPU,
        Page::Accounts => &I_USERS,
    }
}

// ---- state ------------------------------------------------------------------------------

#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub enum Phase {
    #[default]
    Idle,
    Listening,
    Thinking,
    Asking,
    Preview,
    Sent,
    Incoming,
    Error,
}

#[derive(Clone, Debug)]
pub struct Preview {
    pub channel: String,
    pub recipient: Option<String>,
    pub message: String,
    pub language: String,
    /// "New Jira ticket in DEVOPS" / "Add to DEVOPS-12"
    pub ticket: Option<String>,
    /// "Check in 2h · then Rahul Verma"
    pub follow_up: Option<String>,
}

#[derive(Clone, Debug)]
pub struct Incoming {
    /// which chat platform's relay link it came through
    pub provider: &'static str,
    pub seq: u64,
    /// "", "Reminder" or "Escalation"
    pub label: String,
    pub from: String,
    pub channel: String,
    pub text: String,
    pub ticket: Option<String>,
    /// escalations are for information; only the owner answers
    pub answerable: bool,
}

#[derive(Clone, Copy, Debug)]
pub enum Cmd {
    Send,
    Cancel,
    Language(&'static str),
    Answer(&'static str, u64, Answer),
    /// an option on the "kaun sa?" card
    Choose(usize),
}

/// One handoff record in the window's list.
#[derive(Clone, Debug)]
pub struct HandoffRow {
    pub seq: u64,
    pub text: String,
    pub meta: String,
    pub state: String,
    pub ticket: Option<(String, String)>,
    pub history: Vec<String>,
}

/// Overlay state, written by the engine through `OverlayHandle::update`.
#[derive(Clone, Default, Debug)]
pub struct Ui {
    pub phase: Phase,
    pub text: String,
    pub preview: Option<Preview>,
    pub incoming: Option<Incoming>,
    /// the answers to the question being asked, listed on a card
    pub options: Vec<String>,
}

/// The window's pages, in sidebar order.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Page {
    #[default]
    Home,
    Handoffs,
    Dictionary,
    Style,
    Shortcuts,
    Models,
    Accounts,
}

const PAGES: [(Page, &str, &str); 7] = [
    (Page::Home, "Home", "Set up, and what Nemo did for you lately."),
    (Page::Handoffs, "Handoffs", "Who was asked what, and what happened. Kept 30 days."),
    (Page::Dictionary, "Dictionary", "Names and words Nemo should always hear and spell right."),
    (Page::Style, "Style", "Languages, and how typed text reads."),
    (Page::Shortcuts, "Shortcuts", "Hold one and speak. Two keys, so Nemo always knows which you meant."),
    (Page::Models, "Models", "Speech-to-text and the AI model. Both run on this laptop."),
    (Page::Accounts, "Accounts", "Chat apps for messages, trackers for tickets. Sign-in stays in this laptop's keychain."),
];

/// Settings window state.
pub struct AppState {
    pub page: Page,
    /// the Dictionary page's input
    pub word_edit: TextEdit,
    /// text typed by voice this run, newest first; memory only
    pub dictations: Vec<String>,
    pub words_typed: usize,
    pub ram_gb: u32,
    /// provider -> "riya · Acme" for each connected chat platform
    pub chats: HashMap<&'static str, String>,
    /// the platform whose browser sign-in is in progress
    pub connecting: Option<&'static str>,
    /// the Nemo account ("riya@acme.com" / "riya"); None = signed out, and the app shows sign-in
    pub login: Option<String>,
    /// the keychain was read, so a None login really means signed out
    pub login_checked: bool,
    /// google | github, for the account row's logo
    pub login_provider: &'static str,
    /// google | github while its browser sign-in is open
    pub signing_in: Option<&'static str>,
    pub login_error: Option<String>,
    /// the first-run questions; answers live only here, for the screens, and are never saved or sent
    pub onboard: Onboard,
    /// why the last Connect failed, shown on that platform's row until the next try
    pub connect_error: Option<(&'static str, String)>,
    /// tracker kind -> "workspace · 4 projects" when connected
    pub trackers: HashMap<&'static str, String>,
    /// the tracker whose Connect form is open
    pub form: Option<&'static str>,
    pub form_edits: Vec<TextEdit>,
    pub form_error: Option<String>,
    pub form_busy: bool,
    pub handoffs: Vec<HandoffRow>,
    pub expanded: Option<u64>,
    pub settings: Settings,
    pub progress: HashMap<&'static str, f32>,
    pub status: String,
    pub ready: bool,
    /// Headless scenes render an overlay state here, since headless runs don't draw overlays.
    pub demo: Option<Ui>,
}

/// Where the first-run flow is and what was picked on each question screen.
#[derive(Default)]
pub struct Onboard {
    pub step: usize,
    pub picks: [Vec<usize>; QUESTIONS.len()],
}

impl AppState {
    pub fn close_form(&mut self) {
        self.form = None;
        self.form_error = None;
        self.form_edits = vec![TextEdit::default(), TextEdit::default(), TextEdit::default()];
    }
}

// ---- palette (same as the demo) ---------------------------------------------------------

/// sRGB "#rrggbb" / "#rrggbbaa" to Rune's linear Color.
fn c(hex: &str) -> Color {
    rune::color::hex(hex).expect("valid hex")
}
fn ink() -> Color { c("#16181d") }
fn ink2() -> Color { c("#5b616e") }
fn ink3() -> Color { c("#9aa0ab") }
fn accent() -> Color { c("#ff6a3d") }
fn accent_soft() -> Color { c("#fff0ea") }
fn accent_ink() -> Color { c("#c94a1f") }
fn pill_bg() -> Color { c("#121316") }
fn ok() -> Color { c("#1f9d63") }
fn soft() -> Color { c("#f3f4f6") }
fn line() -> Color { c("#e6e7eb") }

fn t(size: f32, weight: f32) -> TextStyle {
    TextStyle::new(size, weight)
}

const LANGS: [(&str, &str); 4] = [("en", "English"), ("hinglish", "Hinglish"), ("hi", "हिंदी"), ("ur", "اردو")];

// ---- overlay ----------------------------------------------------------------------------

/// Cards slide up a little and fade in; they leave the same way.
fn rise() -> Transition {
    Transition::offset(0.0, 14.0).combined(Transition::opacity())
}

/// Dark and light buttons with a hover and press response.
fn button(label: &str, dark: bool) -> El {
    let (bg, hover, fg) = if dark { (ink(), c("#2b2e36"), Color::WHITE) } else { (soft(), line(), ink()) };
    row().h(30.0).px(14.0).radius(8.0).items_center().role("button").label(label).focusable(true)
        .fill(bg).hover_fill(hover).press_fill(if dark { c("#000000") } else { c("#dcdde2") }).motion(rune::tok::motion::SNAPPY)
        .child(text(label.to_string()).font(t(12.5, 600.0)).color(fg))
}

/// The voice bars. `live` while the mic is open: each bar pulses a beat after the one before.
// ponytail: a pulse, not the mic level; drive heights from the level via Live<f32> if it feels fake.
fn wave(color: Color, live: bool) -> El {
    row().h(20.0).gap(2.5).items_center().children([5.0, 12.0, 18.0, 10.0, 16.0, 7.0, 13.0].into_iter().enumerate().map(|(i, h)| {
        let bar = el().w(3.0).h(h).radius(1.5).fill(color);
        if live { bar.looping(LoopSpec::scale(0.7, i as f64 * 0.09, 0.45, 1.0)) } else { bar }
    }))
}

fn chip(label: String, bg: Color, fg: Color) -> El {
    row().h(24.0).px(10.0).radius(12.0).fill(bg).items_center().gap(6.0).child(text(label).font(t(12.0, 500.0)).color(fg))
}

fn card<S: 'static>(p: &Preview) -> El {
    let to = row().gap(8.0).items_center()
        .child(text("To").font(t(12.0, 400.0)).color(ink2()))
        .child(chip(format!("#{}", p.channel), soft(), ink()))
        .children(p.recipient.iter().map(|r| chip(format!("@{r}"), accent_soft(), accent_ink())));
    // The tag is shown once, in the To row; Slack puts it in front of the message when sent.
    let msg = text(p.message.clone()).key("message").w_full().font(t(16.0, 400.0)).color(ink());
    let meta: Vec<El> = [(&p.ticket, "ticket", "▣"), (&p.follow_up, "follow-up", "◷")]
        .into_iter()
        .filter_map(|(v, k, icon)| v.as_ref().map(|v| row().key(k).gap(5.0).items_center()
            .child(text(icon).font(t(11.0, 500.0)).color(accent_ink()))
            .child(text(v.clone()).font(t(12.0, 500.0)).color(ink2()))))
        .collect();
    let meta = (!meta.is_empty()).then(|| row().key("meta").gap(14.0).items_center().children(meta));
    let langs = row().padding(2.0).gap(2.0).radius(8.0).fill(soft()).children(LANGS.map(|(code, label)| {
        let on = p.language == code;
        let b = el().key(format!("lang-{code}")).role("button").label(label).hit().px(9.0).py(4.0).radius(6.0).hover_fill(c("#ffffffaa")).motion(rune::tok::motion::SNAPPY)
            .on_press(move |_: &mut S| crate::dispatch(Cmd::Language(code)))
            .child(text(label).font(t(11.5, if on { 600.0 } else { 400.0 })).color(if on { ink() } else { ink2() }));
        if on { b.fill(Color::WHITE).shadow(1.0, 2.0, c("#00000014")) } else { b }
    }));
    let send = row().key("send").role("button").label("Send").hit().h(30.0).px(13.0).gap(7.0).radius(8.0).fill(ink()).hover_fill(c("#2b2e36")).press_fill(c("#000000")).items_center()
        .on_press(|_: &mut S| crate::dispatch(Cmd::Send))
        .child(text("Send").font(t(12.5, 600.0)).color(Color::WHITE))
        .child(el().px(5.0).radius(5.0).fill(c("#ffffff29")).child(text("⏎").font(t(11.0, 500.0)).color(Color::WHITE)));
    col().key("card").hit().w(430.0).px(18.0).pt(16.0).pb(14.0).gap(12.0).radius(14.0).fill(Color::WHITE).transition(rise()).animate_layout()
        .border(1.0, c("#14161c14")).shadow(24.0, 60.0, c("#14161c52"))
        .child(to).children(meta).child(msg)
        .child(row().w_full().justify_between().items_center().child(langs).child(send))
}

fn options_card<S: 'static>(options: &[String]) -> El {
    col().key("options").hit().w(380.0).padding(6.0).gap(2.0).radius(14.0).fill(Color::WHITE).transition(rise())
        .border(1.0, c("#14161c14")).shadow(24.0, 60.0, c("#14161c52"))
        .children(options.iter().enumerate().map(|(i, o)| {
            row().key(format!("option-{i}")).role("button").label(o.as_str()).focusable(true).hit().w_full().h(36.0).px(10.0).gap(10.0).radius(9.0).items_center()
                .hover_fill(soft()).motion(rune::tok::motion::SNAPPY).transition(Transition::offset(0.0, 6.0).combined(Transition::opacity())).enter_delay(0.03 * i as f32)
                .on_press(move |_: &mut S| crate::dispatch(Cmd::Choose(i)))
                .child(el().size(20.0, 20.0).radius(6.0).fill(soft()).center().child(text(format!("{}", i + 1)).font(t(11.0, 600.0)).color(ink2())))
                .child(text(o.clone()).font(t(13.5, 500.0)).color(ink()).truncate())
        }))
}

fn incoming_card<S: 'static>(i: &Incoming) -> El {
    let (seq, provider) = (i.seq, i.provider);
    let answer = |label: &'static str, a: Answer, dark: bool| {
        row().key(format!("answer-{label}")).role("button").label(label).hit().h(28.0).px(12.0).radius(8.0).items_center()
            .fill(if dark { ink() } else { soft() }).hover_fill(if dark { c("#2b2e36") } else { line() })
            .on_press(move |_: &mut S| crate::dispatch(Cmd::Answer(provider, seq, a)))
            .child(text(label).font(t(12.0, 600.0)).color(if dark { Color::WHITE } else { ink() }))
    };
    let answers = i.answerable.then(|| row().key("answers").pt(8.0).gap(6.0)
        .child(answer("Accept", Answer::Accept, true))
        .child(answer("Busy", Answer::Busy, false))
        .child(answer("Done", Answer::Done, false)));
    let tag = (!i.label.is_empty()).then(|| chip(i.label.clone(), accent_soft(), accent_ink()).h(18.0).px(7.0));
    let ticket = i.ticket.as_ref().map(|k| chip(k.clone(), soft(), ink2()).h(18.0).px(7.0));
    col().key("incoming").hit().w(370.0).padding(14.0).gap(4.0).radius(16.0).fill(c("#ffffffee")).transition(rise())
        .border(1.0, c("#14161c14")).shadow(20.0, 50.0, c("#14161c59"))
        .child(row().gap(7.0).items_center()
            .child(el().size(16.0, 16.0).radius(5.0).fill(pill_bg()).center().child(el().size(6.0, 6.0).radius(3.0).fill(accent())))
            .child(text("Nemo").font(t(11.0, 400.0)).color(ink3()))
            .children(tag).children(ticket))
        .child(text(format!("{} · #{}", i.from, i.channel)).font(t(13.0, 600.0)).color(ink()))
        .child(text(i.text.clone()).font(t(13.0, 400.0)).color(ink()))
        .child(row().pt(5.0).gap(8.0).items_center().child(wave(accent(), true).h(14.0)).child(text("Reading it aloud").font(t(11.5, 400.0)).color(ink2())))
        .children(answers)
}

fn pill(u: &Ui) -> El {
    if u.phase == Phase::Idle || u.phase == Phase::Incoming {
        return el().key("pill").size(64.0, 12.0).radius(6.0).fill(c("#2a2c31")).motion(rune::tok::motion::SNAPPY);
    }
    let (lead, color) = match u.phase {
        Phase::Listening => (Some(wave(Color::WHITE, true)), Color::WHITE),
        Phase::Asking | Phase::Preview => (Some(wave(accent(), false)), accent()),
        // a ring with one bright dot going round it
        Phase::Thinking => (Some(el().key("spinner").size(16.0, 16.0).radius(8.0).border(2.0, c("#ffffff33")).items_center()
            .looping(LoopSpec::rotation(0.9))
            .child(el().size(4.0, 4.0).mt(-1.0).radius(2.0).fill(Color::WHITE))), Color::WHITE),
        Phase::Sent => (Some(el().key("sent").size(18.0, 18.0).radius(9.0).fill(ok()).center().transition(Transition::scale(0.5))
            .child(text("✓").font(t(11.0, 700.0)).color(Color::WHITE))), Color::WHITE),
        Phase::Error => (None, c("#ff8a8a")),
        Phase::Idle | Phase::Incoming => unreachable!(),
    };
    let ring = matches!(u.phase, Phase::Asking | Phase::Preview);
    let p = row().key("pill").h(44.0).pl(14.0).pr(18.0).gap(12.0).radius(22.0).fill(pill_bg()).items_center()
        .shadow(10.0, 30.0, c("#00000073")).motion(rune::tok::motion::SNAPPY)
        .children(lead)
        .child(text(u.text.clone()).key("pill-text").font(t(14.0, 500.0)).color(color).truncate());
    if ring { p.border(1.5, accent()) } else { p }
}

pub fn overlay_el<S: 'static>(u: &Ui) -> El {
    let top: Option<El> = match (&u.incoming, &u.preview) {
        (Some(i), _) if u.phase == Phase::Incoming => Some(incoming_card::<S>(i)),
        (_, Some(p)) => Some(card::<S>(p)),
        _ if u.phase == Phase::Asking && !u.options.is_empty() => Some(options_card::<S>(&u.options)),
        _ => None,
    };
    col().w_full().h_full().items_center().justify_end().gap(12.0).pb(24.0).children(top).child(pill(u))
}

pub fn overlay_view(u: &Ui, _: &mut Cx<Ui>) -> El {
    overlay_el::<Ui>(u)
}

// ---- settings window --------------------------------------------------------------------

fn model_row(s: &AppState, m: &'static Model) -> El {
    let selected = s.settings.selected(m.kind).is_some_and(|x| x.id == m.id);
    let installed = m.installed();
    let recommended = models::recommended(m.kind, s.ram_gb).id == m.id;
    let fits = s.ram_gb >= m.min_ram_gb;
    let gb = m.bytes as f32 / 1e9;

    let mut title = row().gap(8.0).items_center().child(text(m.name).font(t(14.0, 600.0)).color(ink()));
    if recommended {
        title = title.child(chip("Recommended".into(), accent_soft(), accent_ink()).h(20.0).px(8.0));
    }
    let info = col().grow(1.0).shrink().gap(3.0)
        .child(title)
        .child(text(format!("{} · {gb:.1} GB · {} GB+ RAM", m.note, m.min_ram_gb)).font(t(12.0, 400.0)).color(ink2()).truncate());

    let id = m.id;
    let action = if let Some(f) = s.progress.get(m.id) {
        col().w(96.0).gap(5.0).items_end()
            .child(text(format!("{:.0}%", f * 100.0)).key(format!("pct-{id}")).font(t(12.0, 600.0).features("'tnum' 1")).color(ink()))
            .child(el().w(96.0).h(4.0).radius(2.0).fill(line()).child(el().w(96.0 * f).h(4.0).radius(2.0).fill(accent())))
    } else if installed && selected {
        chip("In use".into(), c("#e8f6ef"), ok()).h(30.0)
    } else if installed {
        button("Use", false).key(format!("use-{id}")).on_press(move |_: &mut AppState| crate::with_engine(|e| e.select(id)))
    } else if !fits {
        text(format!("Needs {} GB", m.min_ram_gb)).font(t(12.0, 500.0)).color(ink3())
    } else {
        button("Download", true).key(format!("dl-{id}")).on_press(move |_: &mut AppState| crate::with_engine(|e| e.download(id)))
    };

    row().key(format!("model-{id}")).w_full().px(16.0).py(14.0).gap(14.0).radius(12.0).items_center().hover_border(c("#d4d6dc")).motion(rune::tok::motion::SNAPPY)
        .fill(if selected { c("#fffaf7") } else { Color::WHITE })
        .border(1.0, if selected { c("#ffd9c9") } else { line() })
        .child(info).child(action)
}

fn section(s: &AppState, title: &str, sub: &str, kind: Kind) -> El {
    col().w_full().gap(10.0)
        .child(col().gap(3.0).pb(6.0)
            .child(text(title.to_string()).font(t(13.0, 650.0)).color(ink()))
            .child(text(sub.to_string()).font(t(12.0, 400.0)).color(ink2())))
        .children(models::CATALOG.iter().filter(|m| m.kind == kind).map(|m| model_row(s, m)))
}

fn account_row(name: &str, sub: String, action: El, key: &str) -> El {
    row().key(format!("acct-{key}")).w_full().px(16.0).py(14.0).gap(14.0).radius(12.0).items_center().fill(Color::WHITE).border(1.0, line())
        .hover_border(c("#d4d6dc")).motion(rune::tok::motion::SNAPPY)
        .child(brand(key))
        .child(col().grow(1.0).shrink().gap(3.0)
            .child(text(name.to_string()).font(t(14.0, 600.0)).color(ink()))
            .child(text(sub).font(t(12.0, 400.0)).color(ink2()).truncate()))
        .child(action)
}

// ---- first run: a few questions, then sign-in ---------------------------------------------

/// One question screen: title, line under it, options, and whether several may be picked.
pub struct Question {
    title: &'static str,
    sub: &'static str,
    options: &'static [(&'static str, &'static str)],
    multi: bool,
}

/// Asked once before sign-in, to make the start feel like it's yours. Answers are never kept.
pub const QUESTIONS: [Question; 5] = [
    Question { title: "What will you use Nemo for?", sub: "Pick all that fit.", multi: true, options: &[
        ("send", "Handing off work"), ("type", "Typing by voice"), ("follow", "Following up on tasks"), ("ticket", "Opening tickets")] },
    Question { title: "What do you do?", sub: "So the examples sound like your day.", multi: false, options: &[
        ("eng", "Engineering"), ("product", "Product"), ("design", "Design"), ("ops", "Operations"), ("sales", "Sales or support"), ("lead", "Founder or team lead")] },
    Question { title: "How big is your team?", sub: "Nemo works the same for one person or a hundred.", multi: false, options: &[
        ("1", "Just me"), ("10", "2 to 10"), ("50", "11 to 50"), ("200", "51 to 200"), ("more", "More than 200")] },
    Question { title: "Which languages do you speak at work?", sub: "Mix them freely; Nemo keeps up.", multi: true, options: &[
        ("en", "English"), ("hinglish", "Hinglish"), ("hi", "हिंदी"), ("ur", "اردو")] },
    Question { title: "Where does your team talk?", sub: "You'll connect it after signing in.", multi: true, options: &[
        ("slack", "Slack"), ("teams", "Microsoft Teams"), ("gchat", "Google Chat"), ("discord", "Discord")] },
];
/// welcome + questions + sign-in
const STEPS: usize = QUESTIONS.len() + 2;

/// A screen entering from the side it's moving toward, the way the next page of a book does.
fn step_in() -> Transition {
    Transition::offset(28.0, 0.0).combined(Transition::opacity()).combined(Transition::blur(6.0))
}

fn primary(label: &str, enabled: bool) -> El {
    let b = row().h(44.0).px(22.0).radius(22.0).items_center().justify_center().role("button").label(label).focusable(enabled)
        .motion(rune::tok::motion::SNAPPY)
        .child(text(label.to_string()).font(t(14.0, 650.0)).color(if enabled { Color::WHITE } else { ink3() }));
    if enabled { b.fill(ink()).hover_fill(c("#2b2e36")).press_fill(c("#000000")).shadow(4.0, 14.0, c("#16181d33")) } else { b.fill(soft()) }
}

fn onboarding(s: &AppState) -> El {
    let o = &s.onboard;
    let step = o.step.min(STEPS - 1);
    // progress: grows a segment per screen
    let bar = el().w_full().h(4.0).radius(2.0).fill(c("#ece7e0"))
        .child(el().key("progress").h_full().radius(2.0).fill(accent()).w_frac((step as f32 + 1.0) / STEPS as f32).motion(rune::tok::motion::SMOOTH));
    let back = (step > 0).then(|| row().key("ob-back").role("button").label("Back").focusable(true).h(32.0).px(12.0).radius(16.0).items_center()
        .hover_fill(c("#ece7e0")).motion(rune::tok::motion::SNAPPY)
        .on_press(|s: &mut AppState| s.onboard.step = s.onboard.step.saturating_sub(1))
        .child(text("← Back").font(t(13.0, 550.0)).color(ink2())));
    let top = row().w_full().h(40.0).items_center().gap(14.0)
        .child(el().w(84.0).children(back))
        .child(el().grow(1.0).child(bar))
        .child(el().w(84.0).items_end().children((step > 0 && step < STEPS - 1).then(|| row().key("ob-skip").role("button").label("Skip").focusable(true)
            .h(32.0).px(12.0).radius(16.0).items_center().hover_fill(c("#ece7e0"))
            .on_press(|s: &mut AppState| s.onboard.step = STEPS - 1)
            .child(text("Skip").font(t(13.0, 550.0)).color(ink3())))));

    let screen = match step {
        0 => welcome(),
        n if n == STEPS - 1 => sign_in(s),
        n => question(s, n - 1),
    };
    col().w_full().h_full().fill(c("#f6f3ee")).pt(44.0).px(40.0).pb(36.0).gap(10.0)
        .child(top)
        .child(col().key(format!("ob-step-{step}")).w_full().grow(1.0).items_center().justify_center().transition(step_in()).child(screen))
}

fn welcome() -> El {
    let stagger = Stagger::new(0.09);
    let line = |i: usize, e: El| e.transition(rise()).enter_delay(0.15 + stagger.delay(i, 4));
    let mark = el().size(88.0, 88.0).radius(24.0).fill(pill_bg()).center().shadow(10.0, 30.0, c("#ff6a3d33"))
        .transition(Transition::scale(0.6).combined(Transition::opacity()))
        .child(wave(accent(), true));
    col().items_center().gap(18.0).max_w(460.0)
        .child(mark)
        .child(line(0, text("Say it once. It lands.").font(t(34.0, 750.0)).color(ink())))
        .child(line(1, text("Hold a key, say who should do what. Nemo posts it, tags them, opens the ticket and follows up until it's done.")
            .w(440.0).wrap().align(rune::Align::Center).font(t(14.5, 400.0)).color(ink2())))
        .child(line(2, el().h(10.0)))
        .child(line(3, primary("Get started", true).key("ob-start").on_press(|s: &mut AppState| s.onboard.step = 1)))
}

fn question(s: &AppState, qi: usize) -> El {
    let q = &QUESTIONS[qi];
    let picked = &s.onboard.picks[qi];
    let stagger = Stagger::new(0.045);
    let n = q.options.len();
    let options = q.options.iter().enumerate().map(|(i, &(id, label))| {
        let on = picked.contains(&i);
        let multi = q.multi;
        let mark = if multi {
            el().size(20.0, 20.0).radius(6.0).center().motion(rune::tok::motion::SNAPPY)
                .fill(if on { accent() } else { Color::WHITE }).border(1.5, if on { accent() } else { c("#cfc9c0") })
                .children(on.then(|| text("✓").key("tick").font(t(12.0, 800.0)).color(Color::WHITE).transition(Transition::scale(0.3).combined(Transition::opacity()))))
        } else {
            el().size(20.0, 20.0).radius(10.0).motion(rune::tok::motion::SNAPPY).border(if on { 6.0 } else { 1.5 }, if on { accent() } else { c("#cfc9c0") })
        };
        let lead = (qi == QUESTIONS.len() - 1).then(|| brand_sized(id, 22.0));
        row().key(format!("q{qi}-{id}")).w(420.0).h(54.0).px(18.0).gap(14.0).radius(14.0).items_center()
            .role(if multi { "checkbox" } else { "radio" }).label(label).focusable(true)
            .fill(if on { c("#fff4ee") } else { Color::WHITE }).border(1.5, if on { c("#ffb899") } else { c("#ebe5dc") })
            .hover_border(if on { c("#ff9a70") } else { c("#d8d1c6") }).press_scale(0.98)
            .shadow(if on { 3.0 } else { 1.0 }, if on { 12.0 } else { 3.0 }, if on { c("#ff6a3d26") } else { c("#16181d0d") })
            .motion(rune::tok::motion::SNAPPY)
            .transition(rise()).enter_delay(0.12 + stagger.delay(i, n))
            .on_press(move |s: &mut AppState| {
                let p = &mut s.onboard.picks[qi];
                if multi {
                    if let Some(at) = p.iter().position(|&x| x == i) { p.remove(at); } else { p.push(i); }
                } else {
                    *p = vec![i];
                }
            })
            .child(mark)
            .children(lead)
            .child(text(label).font(t(14.5, if on { 650.0 } else { 520.0 })).color(ink()))
    });
    let ready = !picked.is_empty();
    let next = primary("Continue", ready).key("ob-next");
    let next = if ready { next.on_press(|s: &mut AppState| s.onboard.step += 1) } else { next };
    col().items_center().gap(10.0)
        .child(text(format!("{} of {}", qi + 1, QUESTIONS.len())).font(t(12.0, 650.0).features("'tnum' 1")).color(accent_ink()).transition(rise()))
        .child(text(q.title).font(t(28.0, 750.0)).color(ink()).transition(rise()).enter_delay(0.04))
        .child(text(q.sub).font(t(14.0, 400.0)).color(ink2()).pb(14.0).transition(rise()).enter_delay(0.08))
        .child(col().gap(10.0).children(options))
        .child(el().h(10.0))
        .child(next.transition(rise()).enter_delay(0.12 + stagger.delay(n, n + 1)))
}

/// Last screen: sign in to Nemo with Google or GitHub.
fn sign_in(s: &AppState) -> El {
    let stagger = Stagger::new(0.07);
    let option = |i: usize, provider: &'static str, label: &str| {
        let busy = s.signing_in == Some(provider);
        let mut b = row().key(format!("signin-{provider}")).w(340.0).h(52.0).px(18.0).gap(12.0).radius(26.0).items_center().justify_center()
            .role("button").label(label).focusable(true)
            .fill(Color::WHITE).border(1.5, c("#ebe5dc")).hover_border(c("#cfc9c0")).press_scale(0.98).shadow(2.0, 8.0, c("#16181d10"))
            .motion(rune::tok::motion::SNAPPY)
            .transition(rise()).enter_delay(0.2 + stagger.delay(i, 2))
            .child(el().size(20.0, 20.0).child(brand_sized(provider, 20.0)))
            .child(text(if busy { "Finish in your browser…".to_string() } else { label.to_string() }).font(t(14.5, 620.0)).color(ink()))
            .on_press(move |s: &mut AppState| {
                if s.signing_in.is_none() {
                    crate::with_engine(|e| e.sign_in(provider));
                }
            });
        if busy {
            b = b.looping(LoopSpec::scale(0.985, 0.0, 0.9, 1.0));
        }
        b
    };
    let err = s.login_error.clone().map(|e| text(e).key("signin-error").w(340.0).wrap().align(rune::Align::Center).font(t(12.5, 400.0)).color(c("#c23b3b")).transition(rise()));
    col().items_center().gap(14.0)
        .child(logo(56.0).transition(Transition::scale(0.6).combined(Transition::opacity())))
        .child(text("You're all set. Sign in to start.").font(t(28.0, 750.0)).color(ink()).transition(rise()).enter_delay(0.06))
        .child(text("Your account keeps your handoffs. Sign-in stays in this laptop's keychain.").font(t(14.0, 400.0)).color(ink2()).pb(12.0).transition(rise()).enter_delay(0.1))
        .child(option(0, "google", "Continue with Google"))
        .child(option(1, "github", "Continue with GitHub"))
        .children(err)
}

fn accounts(s: &AppState) -> El {
    let chat_rows = chat::PROVIDERS.map(|p| {
        let name = chat::title(p);
        let failed = s.connect_error.as_ref().filter(|(q, _)| *q == p).map(|(_, e)| e.clone());
        let row = match (s.chats.get(p), s.connecting == Some(p)) {
            (_, true) => account_row(name, "Finish signing in in your browser…".into(), text("Waiting…").font(t(12.0, 500.0)).color(ink3()), p),
            (Some(who), _) => account_row(name, format!("Connected as {who}"),
                button("Disconnect", false).key(format!("{p}-disconnect")).on_press(move |_: &mut AppState| crate::with_engine(|e| e.disconnect_chat(p))), p),
            (None, _) => account_row(name, "Send to channels, tag people".into(),
                button(if failed.is_some() { "Try again" } else { "Connect" }, true).key(format!("{p}-connect")).on_press(move |s: &mut AppState| {
                    if s.connecting.is_none() {
                        s.connect_error = None;
                        crate::with_engine(|e| e.connect_chat(p));
                    }
                }), p),
        };
        let err = failed.filter(|_| !s.chats.contains_key(p)).map(|e| text(e).key(format!("{p}-error")).px(4.0).font(t(12.0, 400.0)).color(c("#c23b3b")));
        col().w_full().gap(6.0).child(row).children(err)
    });
    let tracker_rows = trackers::KINDS.map(|kind| {
        let name = trackers::title(kind);
        let r = match (s.trackers.get(kind), s.form == Some(kind)) {
            (Some(label), _) => account_row(name, format!("Connected · {label}"),
                button("Disconnect", false).key(format!("{kind}-disconnect")).on_press(move |_: &mut AppState| crate::with_engine(|e| e.disconnect_tracker(kind))), kind),
            (None, true) => account_row(name, "Create tickets, add to existing ones".into(),
                button("Cancel", false).key(format!("{kind}-cancel")).on_press(|s: &mut AppState| s.close_form()), kind),
            (None, false) => account_row(name, "Create tickets, add to existing ones".into(),
                button("Connect", true).key(format!("{kind}-connect")).on_press(move |s: &mut AppState| { s.close_form(); s.form = Some(kind); }), kind),
        };
        let form = (s.form == Some(kind) && !s.trackers.contains_key(kind)).then(|| tracker_form(s, kind));
        col().w_full().gap(8.0).child(r).children(form)
    });
    let who = s.login.clone().unwrap_or_default();
    let nemo = account_row("Nemo account", format!("Signed in as {who}"),
        button("Sign out", false).key("nemo-signout").on_press(|_: &mut AppState| crate::with_engine(|e| e.sign_out())), s.login_provider);
    col().w_full().gap(28.0)
        .child(col().w_full().gap(10.0).child(subhead("Nemo", "The account your handoffs belong to.")).child(nemo))
        .child(col().w_full().gap(10.0).child(subhead("Chat apps", "Where handoffs are posted and people are tagged.")).children(chat_rows))
        .child(col().w_full().gap(10.0).child(subhead("Trackers", "Where tickets are opened, assigned and commented on.")).children(tracker_rows))
}

/// One hotkey: the chords to choose from. The one the other hotkey uses is greyed out.
fn hotkey_row(title: &str, sub: &str, which: crate::engine::Hotkey, current: &str, taken: &str) -> El {
    let chips = models::HOTKEYS.iter().map(|&(accel, label)| {
        let on = accel == current;
        let free = accel != taken;
        let chip = row().key(format!("hotkey-{which:?}-{accel}")).h(28.0).px(10.0).radius(7.0).items_center().role("button").label(label)
            .fill(if on { ink() } else { soft() }).motion(rune::tok::motion::SNAPPY)
            .child(text(label).font(t(12.0, if on { 600.0 } else { 500.0 })).color(if on { Color::WHITE } else if free { ink() } else { ink3() }));
        if on || !free { chip } else {
            chip.focusable(true).hover_fill(line()).on_press(move |_: &mut AppState| crate::with_engine(|e| e.set_hotkey(which, accel)))
        }
    });
    col().key(format!("hotkey-{which:?}")).w_full().px(16.0).py(14.0).gap(10.0).radius(12.0).fill(Color::WHITE).border(1.0, line())
        .child(col().gap(3.0)
            .child(text(title.to_string()).font(t(14.0, 600.0)).color(ink()))
            .child(text(sub.to_string()).font(t(12.0, 400.0)).color(ink2())))
        .child(row().gap(6.0).items_center().children(chips))
}

fn hotkeys(s: &AppState) -> El {
    use crate::engine::Hotkey;
    let (h, d) = (s.settings.hotkey.as_str(), s.settings.dictate_hotkey.as_str());
    col().w_full().gap(10.0)
        .child(hotkey_row("Hand off", "Say who should do what; Nemo posts it, tags them and follows up.", Hotkey::Handoff, h, d))
        .child(hotkey_row("Type by voice", "What you say is cleaned up and typed where your cursor is.", Hotkey::Dictate, d, h))
}

fn tracker_form(s: &AppState, kind: &'static str) -> El {
    let fields = trackers::fields(kind);
    let inputs = fields.iter().enumerate().map(|(i, (label, hint, secret))| {
        let mut f = text_input(&s.form_edits[i], t(13.0, 400.0)).key(format!("{kind}-field-{i}")).label(*label).single_line().w_full()
            .color(ink()).placeholder(*hint, ink3()).caret(ink(), c("#ff6a3d40"))
            .on_edit(move |s: &mut AppState| &mut s.form_edits[i]);
        if *secret {
            f = f.secure();
        }
        col().w_full().gap(4.0)
            .child(text(label.to_string()).font(t(11.5, 500.0)).color(ink2()))
            .child(el().w_full().px(10.0).py(7.0).radius(7.0).fill(Color::WHITE).border(1.0, line()).child(f))
    });
    let n = fields.len();
    let save = row().key(format!("{kind}-save")).h(30.0).px(14.0).radius(8.0).items_center().role("button").label("Save").focusable(true)
        .fill(if s.form_busy { ink3() } else { ink() }).hover_fill(if s.form_busy { ink3() } else { c("#2b2e36") })
        .child(text(if s.form_busy { "Checking…" } else { "Save" }).font(t(12.5, 600.0)).color(Color::WHITE))
        .on_press(move |s: &mut AppState| {
            if !s.form_busy {
                let values: Vec<String> = s.form_edits[..n].iter().map(|e| e.text.clone()).collect();
                crate::with_engine(|e| e.connect_tracker(kind, values));
            }
        });
    let err = s.form_error.as_ref().map(|e| text(e.clone()).key("form-error").font(t(12.0, 400.0)).color(c("#c23b3b")));
    col().key(format!("{kind}-form")).w_full().padding(16.0).gap(12.0).radius(12.0).fill(soft()).transition(Transition::offset(0.0, -6.0).combined(Transition::opacity()))
        .children(inputs)
        .children(err)
        .child(row().w_full().justify_between().items_center()
            .child(text("Saved in this laptop's keychain only").font(t(11.5, 400.0)).color(ink3()))
            .child(save))
}

fn state_colors(state: &str) -> (Color, Color) {
    match state {
        "Accepted" | "Done" => (c("#e8f6ef"), ok()),
        "Busy" => (c("#fff6e0"), c("#a86b00")),
        "Escalated" => (c("#fdecec"), c("#c23b3b")),
        "Open" => (accent_soft(), accent_ink()),
        _ => (soft(), ink2()),
    }
}

fn handoffs(s: &AppState) -> El {
    let rows = s.handoffs.iter().take(30).map(|h| {
        let seq = h.seq;
        let open = s.expanded == Some(seq);
        let (bg, fg) = state_colors(&h.state);
        let ticket = h.ticket.clone().map(|(key, url)| {
            row().key(format!("ticket-{seq}")).role("link").label(key.clone()).h(22.0).px(8.0).radius(6.0).items_center().fill(soft())
                .on_press_tx(move |_: &mut AppState, tx| { let _ = tx.open_url(&url); })
                .child(text(key).font(t(11.5, 600.0)).color(ink()))
        });
        let history = open.then(|| col().key(format!("history-{seq}")).pt(6.0).gap(4.0).transition(Transition::offset(0.0, -4.0).combined(Transition::opacity()))
            .children(h.history.iter().map(|l| text(l.clone()).font(t(11.5, 400.0)).color(ink2()))));
        col().key(format!("handoff-{seq}")).w_full().px(16.0).py(13.0).gap(5.0).radius(12.0).fill(Color::WHITE).border(1.0, line())
            .hover_border(c("#d4d6dc")).motion(rune::tok::motion::SNAPPY).animate_layout()
            .role("button").label(h.text.clone()).focusable(true)
            .on_press(move |s: &mut AppState| s.expanded = if s.expanded == Some(seq) { None } else { Some(seq) })
            .child(row().w_full().gap(10.0).items_center()
                .child(text(h.text.clone()).grow(1.0).shrink().font(t(13.5, 500.0)).color(ink()).truncate())
                .children(ticket)
                .child(chip(h.state.clone(), bg, fg).h(22.0).px(8.0)))
            .child(text(h.meta.clone()).font(t(11.5, 400.0)).color(ink3()).truncate())
            .children(history)
    });
    let empty = s.handoffs.is_empty().then(|| text("Nothing yet. Hold the hotkey and give someone a task.").font(t(12.0, 400.0)).color(ink3()));
    col().w_full().gap(10.0)
        .child(row().w_full().justify_between().items_center().pb(4.0)
            .child(text(format!("{} in the last 30 days", s.handoffs.len())).font(t(12.5, 500.0)).color(ink2()))
            .child(row().key("refresh").role("button").label("Refresh").focusable(true).h(28.0).px(12.0).radius(8.0).items_center().fill(soft()).hover_fill(line())
                .on_press(|_: &mut AppState| crate::with_engine(|e| e.refresh_handoffs()))
                .child(text("Refresh").font(t(12.0, 500.0)).color(ink()))))
        .children(empty)
        .children(rows)
}

fn subhead(title: &str, sub: &str) -> El {
    col().w_full().gap(3.0).pb(4.0)
        .child(text(title.to_string()).font(t(13.5, 650.0)).color(ink()))
        .child(text(sub.to_string()).w_full().wrap().font(t(12.0, 400.0)).color(ink2()))
}

fn logo(size: f32) -> El {
    let k = size / 36.0;
    el().size(size, size).radius(9.0 * k).fill(pill_bg()).center()
        .child(row().gap(3.0 * k).items_center().children([8.0, 16.0, 12.0, 6.0].map(|h| el().w(3.0 * k).h(h * k).radius(1.5 * k).fill(accent()))))
}

/// A choice among a few, as a card with a radio dot.
fn choice(key: String, title: &str, sub: &str, on: bool, pick: impl Fn(&mut AppState) + 'static) -> El {
    let dot = el().size(16.0, 16.0).radius(8.0).border(if on { 5.0 } else { 1.5 }, if on { accent() } else { c("#c9ccd3") }).motion(rune::tok::motion::SNAPPY);
    let card = row().key(key).w_full().px(16.0).py(13.0).gap(12.0).radius(12.0).items_center().role("radio").label(title).focusable(true)
        .fill(if on { c("#fffaf7") } else { Color::WHITE }).border(1.0, if on { c("#ffd9c9") } else { line() })
        .motion(rune::tok::motion::SNAPPY)
        .child(dot)
        .child(col().grow(1.0).shrink().gap(2.0)
            .child(text(title.to_string()).font(t(13.5, 600.0)).color(ink()))
            .child(text(sub.to_string()).w_full().wrap().font(t(12.0, 400.0)).color(ink2())));
    if on { card } else { card.hover_border(c("#d4d6dc")).on_press(pick) }
}

fn sidebar(s: &AppState) -> El {
    let stagger = Stagger::new(0.03);
    let items = PAGES.map(|(p, label, _)| {
        let on = s.page == p;
        let i = PAGES.iter().position(|(q, ..)| *q == p).unwrap_or(0);
        let item = row().key(format!("nav-{p:?}")).role("button").label(label).focusable(true).w_full().h(38.0).px(12.0).gap(11.0).radius(10.0).items_center()
            .fill(if on { c("#ebe5dc") } else { Color::TRANSPARENT }).motion(rune::tok::motion::SNAPPY).press_scale(0.98)
            .transition(Transition::offset(-10.0, 0.0).combined(Transition::opacity())).enter_delay(stagger.delay(i, PAGES.len()))
            .on_press(move |s: &mut AppState| s.page = p)
            .child(icon(page_icon(p), 17.0).color(if on { ink() } else { ink2() }))
            .child(text(label).font(t(14.0, if on { 650.0 } else { 520.0 })).color(if on { ink() } else { ink2() }));
        if on { item } else { item.hover_fill(c("#efeae3")) }
    });
    let state = row().gap(7.0).items_center()
        .child(el().size(8.0, 8.0).radius(4.0).fill(if s.ready { ok() } else { c("#d99a00") })
            .looping(LoopSpec::scale(0.75, 0.0, 1.2, 1.0)))
        .child(text(if s.ready { "Ready" } else { "Not ready" }).font(t(12.5, 650.0)).color(ink()));
    let who = s.login.clone().map(|w| row().w_full().gap(9.0).items_center().pt(10.0)
        .child(el().size(26.0, 26.0).radius(13.0).fill(accent_soft()).center()
            .child(text(w.chars().next().unwrap_or('•').to_uppercase().to_string()).font(t(12.0, 700.0)).color(accent_ink())))
        .child(text(w).grow(1.0).shrink().font(t(12.5, 550.0)).color(ink()).truncate()));
    col().w(228.0).h_full().pt(52.0).pb(20.0).px(14.0).gap(3.0)
        .child(row().px(8.0).pb(22.0).gap(10.0).items_center().child(logo(30.0)).child(text("Nemo").font(t(19.0, 750.0)).color(ink())))
        .children(items)
        .child(el().grow(1.0))
        .child(col().w_full().padding(14.0).gap(4.0).radius(14.0).fill(c("#efeae3"))
            .child(state)
            .child(text(s.status.clone()).key("status").w_full().wrap().font(t(11.5, 400.0)).color(ink2()))
            .child(text(format!("This laptop: {} GB RAM", s.ram_gb)).font(t(11.5, 400.0)).color(ink3()))
            .children(who))
}

fn home(s: &AppState) -> El {
    let trusted = crate::screen::trusted();
    let steps: [(&str, &str, bool, El); 3] = [
        ("Download the models", "A voice model and an AI model, once. They run on this laptop.", s.ready,
            button("Open Models", true).key("go-models").on_press(|s: &mut AppState| s.page = Page::Models)),
        ("Allow Accessibility", "Lets Nemo type for you and read the text you select.", trusted,
            button("Open Settings", true).key("go-ax").on_press(|_: &mut AppState| crate::screen::open_settings())),
        ("Connect a chat app", "Slack, Teams, Google Chat or Discord, for handoffs.", !s.chats.is_empty(),
            button("Open Accounts", true).key("go-accounts").on_press(|s: &mut AppState| s.page = Page::Accounts)),
    ];
    let left = steps.iter().filter(|(.., done, _)| !done).count();
    let setup = (left > 0).then(|| {
        let rows = steps.into_iter().enumerate().map(|(i, (title, sub, done, action))| {
            let mark = if done {
                el().size(22.0, 22.0).radius(11.0).fill(ok()).center().child(text("✓").font(t(11.0, 700.0)).color(Color::WHITE))
            } else {
                el().size(22.0, 22.0).radius(11.0).border(1.5, c("#c9ccd3")).center().child(text(format!("{}", i + 1)).font(t(11.0, 600.0)).color(ink2()))
            };
            row().key(format!("step-{i}")).w_full().py(12.0).gap(12.0).items_center()
                .child(mark)
                .child(col().grow(1.0).shrink().gap(2.0)
                    .child(text(title).font(t(13.5, 600.0)).color(if done { ink3() } else { ink() }))
                    .child(text(sub).w_full().wrap().font(t(12.0, 400.0)).color(ink2())))
                .children((!done).then_some(action))
        });
        col().key("setup").w_full().px(18.0).py(8.0).radius(14.0).fill(Color::WHITE).border(1.0, line())
            .child(row().pt(10.0).pb(2.0).justify_between().items_center()
                .child(text("Get set up").font(t(14.0, 650.0)).color(ink()))
                .child(text(format!("{} of 3 left", left)).font(t(12.0, 500.0)).color(ink2())))
            .children(rows)
    });

    let key_card = |key: &str, title: &str, accel: &str, sub: &str| {
        col().key(key.to_string()).grow(1.0).w(0.0).px(18.0).py(16.0).gap(8.0).radius(14.0).fill(Color::WHITE).border(1.0, line())
            .role("button").label(title).focusable(true).hover_border(c("#d4d6dc")).motion(rune::tok::motion::SNAPPY)
            .on_press(|s: &mut AppState| s.page = Page::Shortcuts)
            .child(text(title.to_string()).font(t(12.0, 600.0)).color(ink2()))
            .child(row().gap(6.0).items_center()
                .child(text("Hold").font(t(15.0, 500.0)).color(ink()))
                .child(el().px(8.0).py(3.0).radius(6.0).fill(soft()).border(1.0, line()).child(text(models::hotkey_label(accel)).font(t(14.0, 600.0)).color(ink()))))
            .child(text(sub.to_string()).w_full().wrap().font(t(12.0, 400.0)).color(ink2()))
    };
    let keys = row().w_full().gap(12.0)
        .child(key_card("key-handoff", "Hand off", &s.settings.hotkey, "Say who should do what. Nemo posts, tags and follows up."))
        .child(key_card("key-dictate", "Type by voice", &s.settings.dictate_hotkey, "Speak anywhere; clean text appears at your cursor."));

    let done = s.handoffs.iter().filter(|h| h.state == "Done").count();
    let stat = |n: String, label: &str| {
        col().grow(1.0).w(0.0).px(18.0).py(14.0).gap(2.0).radius(14.0).fill(Color::WHITE).border(1.0, line())
            .child(text(n).font(t(26.0, 700.0).features("'tnum' 1")).color(ink()))
            .child(text(label.to_string()).font(t(12.0, 400.0)).color(ink2()))
    };
    let stats = row().w_full().gap(12.0)
        .child(stat(s.handoffs.len().to_string(), "Handoffs, last 30 days"))
        .child(stat(done.to_string(), "Marked done"))
        .child(stat(s.words_typed.to_string(), "Words typed by voice"));

    let recent = col().w_full().gap(10.0)
        .child(subhead("Typed by voice", "This run only. Nothing typed is saved to disk."))
        .children(s.dictations.is_empty().then(|| text(format!("Nothing yet. Put your cursor in any app, hold {} and speak.", models::hotkey_label(&s.settings.dictate_hotkey))).font(t(12.0, 400.0)).color(ink3())))
        .children(s.dictations.iter().enumerate().map(|(i, d)| {
            let copy = d.clone();
            row().key(format!("typed-{i}")).w_full().px(16.0).py(11.0).gap(12.0).radius(12.0).items_center().fill(Color::WHITE).border(1.0, line())
                .child(text(d.clone()).grow(1.0).shrink().font(t(13.0, 400.0)).color(ink()).truncate())
                .child(button("Copy", false).key(format!("copy-{i}")).on_press(move |_: &mut AppState| crate::screen::set_clipboard(&copy)))
        }));

    let hero = row().key("hero").w_full().h(150.0).px(28.0).radius(20.0).items_center().gap(20.0).fill(pill_bg())
        .shadow(8.0, 26.0, c("#16181d2e")).transition(Transition::scale(0.97).combined(Transition::opacity())).enter_delay(0.05)
        .child(col().grow(1.0).shrink().gap(6.0)
            .child(text("Say it once. It lands.").font(t(24.0, 750.0)).color(c("#f3ece2")))
            .child(text(format!("Hold {} and say who should do what. Nemo posts, tags and follows up.", models::hotkey_label(&s.settings.hotkey)))
                .w_full().wrap().font(t(13.0, 400.0)).color(c("#b9b2a8"))))
        .child(el().size(86.0, 86.0).radius(43.0).fill(c("#ff6a3d1f")).center().looping(LoopSpec::scale(0.92, 0.0, 2.4, 1.0))
            .child(wave(accent(), true)));
    let _ = stats; // the numbers live in the rail on the right
    let rail_stat = |n: String, label: &str, i: usize| row().gap(8.0).items_end()
        .transition(rise()).enter_delay(0.12 + 0.06 * i as f32)
        .child(text(n).font(t(34.0, 300.0).features("'tnum' 1")).color(ink()))
        .child(text(label.to_string()).pb(6.0).font(t(13.5, 450.0)).color(ink2()));
    let rail = col().key("rail").w(230.0).padding(22.0).gap(14.0).radius(18.0).fill(c("#f8f5f0")).border(1.0, c("#efeae3"))
        .child(rail_stat(s.handoffs.len().to_string(), "handoffs", 0))
        .child(rail_stat(done.to_string(), "done", 1))
        .child(rail_stat(s.words_typed.to_string(), "words typed", 2));
    let main = col().grow(1.0).shrink().min_w(0.0).gap(26.0).child(hero).children(setup).child(keys).child(recent);
    row().w_full().gap(22.0).items_start().child(main).child(rail)
}

fn dictionary(s: &AppState) -> El {
    let add = |s: &mut AppState| {
        let w = s.word_edit.text.trim().to_string();
        if !w.is_empty() {
            crate::with_engine(move |e| e.add_word(w));
            s.word_edit = TextEdit::default();
        }
    };
    let input = text_input(&s.word_edit, t(13.5, 400.0)).key("word-input").label("New word").single_line().w_full()
        .color(ink()).placeholder("A name, product or term, e.g. Kambala", ink3()).caret(ink(), c("#ff6a3d40"))
        .on_edit(|s: &mut AppState| &mut s.word_edit)
        .on_submit(move |s: &mut AppState, _| add(s));
    let entry = row().w_full().gap(10.0).items_center()
        .child(el().grow(1.0).px(12.0).py(9.0).radius(9.0).fill(Color::WHITE).border(1.0, line()).child(input))
        .child(button("Add", true).key("word-add").on_press(move |s: &mut AppState| add(s)));
    let words = s.settings.words.iter().map(|w| {
        let gone = w.clone();
        row().key(format!("word-{w}")).h(30.0).pl(12.0).pr(4.0).gap(6.0).radius(15.0).items_center().fill(Color::WHITE).border(1.0, line())
            .transition(Transition::scale(0.9))
            .child(text(w.clone()).font(t(13.0, 500.0)).color(ink()))
            .child(el().key(format!("word-x-{w}")).size(22.0, 22.0).radius(11.0).center().role("button").label("Remove").hover_fill(soft())
                .on_press(move |_: &mut AppState| { let g = gone.clone(); crate::with_engine(move |e| e.remove_word(g)) })
                .child(text("×").font(t(14.0, 500.0)).color(ink2())))
    });
    col().w_full().gap(18.0)
        .child(entry)
        .child(text("Speech-to-text expects these, and typed text spells them exactly as written. Saved on this laptop.").w_full().wrap().font(t(12.0, 400.0)).color(ink2()))
        .children(s.settings.words.is_empty().then(|| text("No words yet. Add your team's names and the products you talk about.").font(t(12.0, 400.0)).color(ink3())))
        .child(row().w_full().gap(8.0).flex_wrap().children(words))
}

fn style(s: &AppState) -> El {
    const STYLES: [(&str, &str, &str); 3] = [
        ("raw", "As spoken", "Exactly the words heard. Fastest; the AI model isn't used."),
        ("clean", "Clean", "Punctuation added; ums, repeats and false starts removed. Recommended."),
        ("polished", "Polished", "Clean, plus full sentences and a polite, professional tone."),
    ];
    const HEARD: [(&str, &str, &str); 4] = [
        ("en", "English or Hinglish", "Hindi words come out in Roman letters. Best for mixed speech."),
        ("hi", "Hindi", "Written in Devanagari."),
        ("ur", "Urdu", "Written in Urdu script."),
        ("auto", "Detect each time", "Works for any language; can guess wrong on short clips."),
    ];
    let styles = STYLES.map(|(id, title, sub)| choice(format!("style-{id}"), title, sub, s.settings.style == id, move |_| crate::with_engine(|e| e.set_style(id))));
    let langs = row().padding(3.0).gap(2.0).radius(10.0).fill(soft()).children(LANGS.map(|(code, label)| {
        let on = s.settings.default_lang == code;
        let b = el().key(format!("send-lang-{code}")).role("radio").label(label).focusable(true).px(14.0).py(7.0).radius(8.0).motion(rune::tok::motion::SNAPPY)
            .child(text(label).font(t(13.0, if on { 600.0 } else { 500.0 })).color(if on { ink() } else { ink2() }));
        if on { b.fill(Color::WHITE).shadow(1.0, 2.0, c("#00000014")) } else { b.hover_fill(c("#ffffffaa")).on_press(move |_: &mut AppState| crate::with_engine(|e| e.set_default_lang(code))) }
    }));
    const SPEAKS: [(&str, &str, &str); 2] = [
        ("en", "English", "Send it? · Which group should I send it to?"),
        ("hinglish", "Hinglish", "Bhej doon? · Kis group me bhejun?"),
    ];
    let speaks = SPEAKS.map(|(id, title, sub)| choice(format!("ui-lang-{id}"), title, sub, s.settings.ui_lang == id, move |_| crate::with_engine(|e| e.set_ui_lang(id))));
    let heard = HEARD.map(|(id, title, sub)| choice(format!("heard-{id}"), title, sub, s.settings.stt_lang == id, move |_| crate::with_engine(|e| e.set_stt_lang(id))));
    col().w_full().gap(30.0)
        .child(col().w_full().gap(10.0).child(subhead("Nemo talks to you in", "Its questions, the pill, what it reads aloud and the reminders it posts.")).children(speaks))
        .child(col().w_full().gap(10.0).child(subhead("Typed text", "For type by voice. Handoff messages are always written for the person receiving them.")).children(styles))
        .child(col().w_full().gap(10.0).child(subhead("Handoffs go in", "The language a handoff is sent in unless you say another (\"English me bhejna\").")).child(langs))
        .child(col().w_full().gap(10.0).child(subhead("You speak", "Tells speech-to-text what to expect. Changing it reloads the voice model.")).children(heard))
}

fn models_page(s: &AppState) -> El {
    col().w_full().gap(30.0)
        .child(section(s, "Voice to text", "Turns your voice into text on this laptop. Your voice never leaves it.", Kind::Stt))
        .child(section(s, "AI model", "Pulls the message out, writes ticket titles, tidies and translates.", Kind::Llm))
}

pub fn app_view(s: &AppState, _: &mut Cx<AppState>) -> El {
    if let Some(u) = &s.demo {
        return el().w_full().h_full().fill(c("#eef1f5")).child(overlay_el::<AppState>(u));
    }
    if !s.login_checked {
        return el().w_full().h_full().fill(c("#fafafb"));
    }
    if s.login.is_none() {
        return onboarding(s);
    }
    let (_, title, sub) = PAGES.iter().find(|(p, ..)| *p == s.page).copied().unwrap_or(PAGES[0]);
    let body = match s.page {
        Page::Home => home(s),
        Page::Handoffs => handoffs(s),
        Page::Dictionary => dictionary(s),
        Page::Style => style(s),
        Page::Shortcuts => hotkeys(s),
        Page::Models => models_page(s),
        Page::Accounts => accounts(s),
    };
    let heading = if s.page == Page::Home {
        format!("Welcome back{}!", s.login.as_deref().map(|w| format!(", {}", w.split(['@', ' ']).next().unwrap_or(w))).unwrap_or_default())
    } else {
        title.to_string()
    };
    let page = col().key(format!("page-{:?}", s.page)).w_full().px(40.0).pt(40.0).pb(40.0).gap(26.0)
        .transition(Transition::offset(0.0, 12.0).combined(Transition::opacity()).combined(Transition::blur(4.0)))
        .child(col().gap(6.0)
            .child(text(heading).font(t(28.0, 750.0)).color(ink()))
            .children((s.page != Page::Home).then(|| text(sub).w_full().wrap().font(t(13.5, 400.0)).color(ink2()))))
        .child(body);
    let panel = col().key("content").grow(1.0).h_full().min_h(0.0).radius(22.0).fill(Color::WHITE).border(1.0, c("#ece6dd"))
        .shadow(2.0, 18.0, c("#16181d0f"))
        .scroll(rune::ScrollSpec { stick_bottom: false }).child(page);
    row().w_full().h_full().fill(c("#f6f3ee")).pr(14.0).pt(14.0).pb(14.0)
        .child(sidebar(s))
        .child(panel)
}

// ---- headless scenes ----------------------------------------------------------------------

fn sample_preview(lang: &str, msg: &str) -> Preview {
    Preview { channel: "acme-team".into(), recipient: Some("Abhinav Sharma".into()), message: msg.into(), language: lang.into(), ticket: None, follow_up: None }
}

pub const SCENES: &[(&str, fn(&mut AppState))] = &[
    ("connected", |s| {
        load_logos(std::sync::Arc::new(|| {}), true);
        s.page = Page::Accounts;
        s.chats.insert("slack", "riya · Acme".into());
        s.chats.insert("teams", "Riya Sen · Acme Corp".into());
        s.status = "Ready in 3.2s · hold alt+space and speak".into();
        s.ready = true;
    }),
    ("downloading", |s| {
        s.page = Page::Models;
        s.progress.insert("qwen3-4b", 0.42);
        s.status = "Pick a voice model and an AI model to start".into();
    }),
    ("overlay-listening", |s| s.demo = Some(Ui { phase: Phase::Listening, text: "Abhinav ko tag karke bolo ki tumne mera kaam kiya?".into(), ..Ui::default() })),
    ("overlay-asking", |s| s.demo = Some(Ui { phase: Phase::Asking, text: "Kis group me bhejun?".into(), ..Ui::default() })),
    ("overlay-choose", |s| s.demo = Some(Ui { phase: Phase::Asking, text: "Abhinav ko kis group me tag karun? Ya DM?".into(),
        options: vec!["#acme-team".into(), "#devops".into(), "#release-war-room".into(), "DM".into()], ..Ui::default() })),
    ("overlay-preview", |s| s.demo = Some(Ui { phase: Phase::Asking, text: "Bhej doon?".into(), preview: Some(sample_preview("en", "Did you finish the task I gave you?")), ..Ui::default() })),
    ("overlay-urdu", |s| s.demo = Some(Ui { phase: Phase::Asking, text: "Bhej doon?".into(), preview: Some(sample_preview("ur", "تم نے میرا کام کیا؟")), ..Ui::default() })),
    ("overlay-sent", |s| s.demo = Some(Ui { phase: Phase::Sent, text: "Sent to #acme-team".into(), ..Ui::default() })),
    ("overlay-incoming", |s| s.demo = Some(Ui { phase: Phase::Incoming, incoming: Some(Incoming { provider: "slack", seq: 1, label: String::new(), from: "Riya".into(), channel: "acme-team".into(), text: "Did you finish the task I gave you?".into(), ticket: None, answerable: true }), ..Ui::default() })),
    ("overlay-reminder", |s| s.demo = Some(Ui { phase: Phase::Incoming, incoming: Some(Incoming { provider: "slack", seq: 2, label: "Reminder".into(), from: "Riya".into(), channel: "devops".into(), text: "Staging deploy kar do.".into(), ticket: Some("DEVOPS-12".into()), answerable: true }), ..Ui::default() })),
    ("overlay-ticket", |s| s.demo = Some(Ui { phase: Phase::Asking, text: "Bhej doon?".into(), preview: Some(Preview {
        channel: "devops".into(), recipient: Some("Aman Gupta".into()), message: "Staging deploy kar do.".into(), language: "hinglish".into(),
        ticket: Some("New Jira ticket in DEVOPS".into()), follow_up: Some("Check in 2h · then Rahul Verma".into()),
    }), ..Ui::default() })),
    ("handoffs", |s| {
        s.chats.insert("slack", "riya · Acme".into());
        s.chats.insert("teams", "Riya Sen · Acme Corp".into());
        s.trackers.insert("jira", "acme.atlassian.net · 6 projects".into());
        s.status = "Ready in 3.2s · hold alt+space and speak".into();
        s.ready = true;
        let row = |seq: u64, text: &str, meta: &str, state: &str, ticket: Option<&str>| HandoffRow {
            seq, text: text.into(), meta: meta.into(), state: state.into(),
            ticket: ticket.map(|k| (k.into(), String::new())),
            history: vec!["2h ago · sent by riya".into(), "2h ago · delivered to Aman Gupta".into(), "1h ago · reminder sent".into(), "40m ago · accepted by Aman Gupta · \"5 baje tak\"".into()],
        };
        s.handoffs = vec![
            row(3, "Staging deploy kar do.", "riya → Aman Gupta · #devops · 2h ago", "Accepted", Some("DEVOPS-12")),
            row(2, "Did you finish the task I gave you?", "riya → Abhinav Sharma · #acme-team · 5h ago", "Escalated", None),
            row(1, "Kal ki meeting 11 baje hai.", "riya → channel · #general · 1d ago", "Sent", None),
        ];
        s.expanded = Some(3);
        s.page = Page::Handoffs;
    }),
    ("home", |s| {
        s.status = "Pick a voice model and an AI model to start".into();
        s.chats.insert("slack", "riya · Acme".into());
        s.dictations = vec!["Kal ki meeting teen baje hai, sab log time pe aana.".into(), "Can you share the deck before the review?".into()];
        s.words_typed = 21;
    }),
    ("dictionary", |s| {
        s.page = Page::Dictionary;
        s.settings.words = ["Kambala", "TechExcel", "Thinq", "Abhinav", "DEVOPS"].map(String::from).to_vec();
    }),
    ("style", |s| s.page = Page::Style),
    ("shortcuts", |s| s.page = Page::Shortcuts),
    ("connect-jira", |s| {
        s.page = Page::Accounts;
        s.chats.insert("slack", "riya · Acme".into());
        s.chats.insert("teams", "Riya Sen · Acme Corp".into());
        s.form = Some("jira");
        s.form_edits[0] = TextEdit::new("acme.atlassian.net");
        s.form_error = Some("Jira rejected these details: Jira 401 Unauthorized".into());
    }),
];
