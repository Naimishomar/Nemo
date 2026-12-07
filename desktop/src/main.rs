//! Nemo: hold a hotkey, speak, and the message lands in the right Slack channel, tagged and in
//! the right language. Speech-to-text and the LLM run on this laptop.

mod accounts;
mod audio;
mod chat;
mod config;
mod engine;
mod llm;
mod models;
mod relay;
mod route;
mod screen;
mod stt;
mod trackers;
mod ui;

pub mod pb {
    tonic::include_proto!("nemo.v1");
}

use engine::Engine;
use rune::{Align, App, AppSpec, OverlayInput, OverlayOptions, OverlaySpec, ScreenEdge, Tray, TrayEvent, TrayIcon, TrayItem, TraySpec, Tx};
use std::sync::{Arc, OnceLock};
use ui::{AppState, Cmd, Ui};

/// The view callbacks are plain fns, so they reach the engine through this one global.
static ENGINE: OnceLock<Arc<Engine>> = OnceLock::new();

pub fn with_engine(f: impl FnOnce(&Arc<Engine>)) {
    if let Some(e) = ENGINE.get() {
        f(e);
    }
}

pub fn dispatch(cmd: Cmd) {
    with_engine(|e| e.command(cmd));
}

fn init() -> AppState {
    AppState {
        ram_gb: models::ram_gb(),
        chats: Default::default(),
        connecting: None,
        login: None,
        login_checked: false,
        login_provider: "",
        signing_in: None,
        login_error: None,
        onboard: Default::default(),
        connect_error: None,
        page: Default::default(),
        word_edit: Default::default(),
        dictations: vec![],
        words_typed: 0,
        trackers: Default::default(),
        form: None,
        form_edits: vec![Default::default(), Default::default(), Default::default()],
        form_error: None,
        form_busy: false,
        handoffs: vec![],
        expanded: None,
        settings: ENGINE.get().map_or_else(models::Settings::load, |e| e.settings()),
        progress: Default::default(),
        status: "Starting…".into(),
        ready: false,
        demo: None,
    }
}

fn on_quit(_: &mut AppState, _: &mut Tx) {
    with_engine(|e| e.shutdown()); // don't leave llama-server running after we exit
}

fn main() {
    rune::prewarm_gpu();
    let cfg = match config::Config::from_env() {
        Ok(c) => c,
        Err(e) => {
            eprintln!("[nemo] cannot start: {e:#}");
            std::process::exit(1);
        }
    };
    let mut app = App::new(AppSpec { scenes: ui::SCENES, setup: Some(|_, w| ui::load_logos(w, false)), ..AppSpec::new("Nemo", (900.0, 660.0), init, ui::app_view) })
        .accessory()
        .keep_running()
        .on_quit(on_quit); // hotkeys are registered by the engine, so they can change while running
    let overlay = app.overlay(
        OverlaySpec {
            name: "nemo-pill",
            size: (560.0, 300.0),
            edge: ScreenEdge::Bottom,
            margin: 0.0,
            align: Align::Center,
            inset: 0.0,
            interactive: true,
            view: ui::overlay_view,
        }
        // Only the card and its buttons take clicks; the rest of the strip passes through.
        .options(OverlayOptions { input: OverlayInput::Regions, prewarm: true, ..Default::default() }),
        Ui::default(),
    );
    let engine = match Engine::new(cfg, overlay) {
        Ok(e) => e,
        Err(e) => {
            eprintln!("[nemo] cannot start: {e:#}");
            std::process::exit(1);
        }
    };
    let _ = ENGINE.set(engine.clone());
    let handle = app.handle();
    // The app has no Dock icon, so the menu bar icon is the way back to a closed window.
    let tray_app = app.handle();
    let spec = TraySpec::new("dev.nemo.app", "Nemo", tray_icon())
        .tooltip("Nemo")
        .menu(vec![TrayItem::action("open", "Open Nemo"), TrayItem::Separator, TrayItem::action("quit", "Quit Nemo")]);
    let _tray = match Tray::new(spec, move |event| match event {
        TrayEvent::Activate { token: Some(t) } => tray_app.activate(t),
        TrayEvent::Activate { token: None } => tray_app.open(),
        TrayEvent::Menu(id) if id == "open" => tray_app.open(),
        TrayEvent::Menu(id) if id == "quit" => tray_app.quit(),
        _ => {}
    }) {
        Ok(t) => Some(t),
        Err(e) => { eprintln!("[nemo] menu bar icon unavailable: {e}"); None }
    };
    app.on_ready(move |_| engine.start(handle.clone())).run();
}

/// The logo's seven bars as a 36 px template image (macOS tints it for light and dark menu bars).
fn tray_icon() -> TrayIcon {
    const N: u32 = 36;
    // (centre x, half height) per bar, from assets/nemo-icon.svg scaled to N
    const BARS: [(f32, f32); 7] = [(6.5, 4.1), (10.3, 7.5), (14.1, 9.0), (17.9, 8.0), (21.7, 6.0), (25.5, 3.5), (29.3, 5.6)];
    let (half_w, mid) = (1.3, N as f32 / 2.0);
    let mut px = vec![0u8; (N * N * 4) as usize];
    for y in 0..N {
        for x in 0..N {
            let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
            // signed distance to a vertical capsule; 1 px of antialiasing
            let d = BARS.iter().map(|&(cx, h)| {
                let dy = ((fy - mid).abs() - (h - half_w)).max(0.0);
                ((fx - cx).powi(2) + dy * dy).sqrt() - half_w
            }).fold(f32::MAX, f32::min);
            px[((y * N + x) * 4 + 3) as usize] = ((0.5 - d).clamp(0.0, 1.0) * 255.0) as u8;
        }
    }
    TrayIcon::rgba(N, N, px).template(true)
}
