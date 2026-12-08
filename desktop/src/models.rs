//! The models a user can download and pick from, stored on their own laptop.

use anyhow::{bail, Context, Result};
use futures_util::StreamExt;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use tokio::io::AsyncWriteExt;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Stt,
    Llm,
}

pub struct Model {
    pub id: &'static str,
    pub kind: Kind,
    pub name: &'static str,
    pub note: &'static str,
    pub bytes: u64,
    pub min_ram_gb: u32,
    pub url: &'static str,
}

// Sizes are the exact Content-Length served by Hugging Face; a finished download must match.
pub const CATALOG: &[Model] = &[
    Model { id: "whisper-small", kind: Kind::Stt, name: "Whisper Small", note: "Fastest, okay with accents",
        bytes: 190_085_487, min_ram_gb: 4,
        url: "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-small-q5_1.bin" },
    Model { id: "whisper-turbo", kind: Kind::Stt, name: "Whisper Large v3 Turbo", note: "Best balance for Hindi + English",
        bytes: 574_041_195, min_ram_gb: 8,
        url: "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-large-v3-turbo-q5_0.bin" },
    Model { id: "whisper-turbo-q8", kind: Kind::Stt, name: "Whisper Large v3 Turbo (high)", note: "Most accurate, a little slower",
        bytes: 874_188_075, min_ram_gb: 8,
        url: "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-large-v3-turbo-q8_0.bin" },
    Model { id: "qwen3-1.7b", kind: Kind::Llm, name: "Qwen3 1.7B", note: "Fastest; weak in Hindi and Urdu script",
        bytes: 1_834_426_016, min_ram_gb: 8,
        url: "https://huggingface.co/Qwen/Qwen3-1.7B-GGUF/resolve/main/Qwen3-1.7B-Q8_0.gguf" },
    Model { id: "llama3.2-3b", kind: Kind::Llm, name: "Llama 3.2 3B", note: "Strong in English, Llama license",
        bytes: 2_019_377_696, min_ram_gb: 8,
        url: "https://huggingface.co/bartowski/Llama-3.2-3B-Instruct-GGUF/resolve/main/Llama-3.2-3B-Instruct-Q4_K_M.gguf" },
    Model { id: "gemma3-4b", kind: Kind::Llm, name: "Gemma 3 4B", note: "Good multilingual, Gemma license",
        bytes: 2_489_894_016, min_ram_gb: 8,
        url: "https://huggingface.co/unsloth/gemma-3-4b-it-GGUF/resolve/main/gemma-3-4b-it-Q4_K_M.gguf" },
    Model { id: "qwen3-4b", kind: Kind::Llm, name: "Qwen3 4B", note: "Fast, good English and Hinglish",
        bytes: 2_497_280_256, min_ram_gb: 8,
        url: "https://huggingface.co/Qwen/Qwen3-4B-GGUF/resolve/main/Qwen3-4B-Q4_K_M.gguf" },
    Model { id: "qwen3-8b", kind: Kind::Llm, name: "Qwen3 8B", note: "Best Hindi and Urdu, ~2x slower",
        bytes: 5_027_783_488, min_ram_gb: 16,
        url: "https://huggingface.co/Qwen/Qwen3-8B-GGUF/resolve/main/Qwen3-8B-Q4_K_M.gguf" },
];

pub fn get(id: &str) -> Option<&'static Model> {
    CATALOG.iter().find(|m| m.id == id)
}

pub fn home() -> PathBuf {
    dirs::data_dir().unwrap_or_else(std::env::temp_dir).join("Nemo")
}

impl Model {
    pub fn path(&self) -> PathBuf {
        home().join("models").join(self.url.rsplit('/').next().unwrap())
    }

    pub fn installed(&self) -> bool {
        std::fs::metadata(self.path()).map_or(false, |m| m.len() == self.bytes)
    }
}

/// Picks the model to suggest: the best one this laptop has the memory for.
pub fn recommended(kind: Kind, ram_gb: u32) -> &'static Model {
    let pick = match (kind, ram_gb >= 16) {
        (Kind::Stt, _) => "whisper-turbo",
        (Kind::Llm, true) => "qwen3-8b",
        (Kind::Llm, false) => "qwen3-4b",
    };
    get(pick).unwrap()
}

pub fn ram_gb() -> u32 {
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("sysctl").args(["-n", "hw.memsize"]).output().ok()
            .and_then(|o| String::from_utf8(o.stdout).ok())
            .and_then(|s| s.trim().parse::<u64>().ok())
            .map_or(8, |b| (b / (1 << 30)) as u32)
    }
    #[cfg(target_os = "windows")]
    {
        #[repr(C)]
        struct MemoryStatusEx {
            dw_length: u32,
            dw_memory_load: u32,
            ull_total_phys: u64,
            ull_avail_phys: u64,
            ull_total_page_file: u64,
            ull_avail_page_file: u64,
            ull_total_virtual: u64,
            ull_avail_virtual: u64,
            ull_avail_extended_virtual: u64,
        }
        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn GlobalMemoryStatusEx(lp_buffer: *mut MemoryStatusEx) -> i32;
        }
        let mut status = MemoryStatusEx {
            dw_length: std::mem::size_of::<MemoryStatusEx>() as u32,
            dw_memory_load: 0,
            ull_total_phys: 0,
            ull_avail_phys: 0,
            ull_total_page_file: 0,
            ull_avail_page_file: 0,
            ull_total_virtual: 0,
            ull_avail_virtual: 0,
            ull_avail_extended_virtual: 0,
        };
        if unsafe { GlobalMemoryStatusEx(&mut status) } != 0 {
            (status.ull_total_phys / (1 << 30)) as u32
        } else {
            8
        }
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        8
    }
}

/// Downloads into `<file>.part`, resuming from where a previous attempt stopped, then renames.
pub async fn download(m: &Model, mut progress: impl FnMut(u64) + Send) -> Result<()> {
    let path = m.path();
    tokio::fs::create_dir_all(path.parent().unwrap()).await?;
    let part = path.with_extension("part");
    let have = tokio::fs::metadata(&part).await.map_or(0, |x| x.len());
    let mut req = reqwest::Client::new().get(m.url);
    if have > 0 {
        req = req.header("Range", format!("bytes={have}-"));
    }
    let r = req.send().await?.error_for_status()?;
    let resumed = r.status() == reqwest::StatusCode::PARTIAL_CONTENT;
    let mut file = tokio::fs::OpenOptions::new().create(true).append(resumed).write(true).truncate(!resumed).open(&part).await?;
    let mut done = if resumed { have } else { 0 };
    let mut stream = r.bytes_stream();
    while let Some(chunk) = stream.next().await {
        let chunk = chunk.context("download interrupted; it resumes next time")?;
        file.write_all(&chunk).await?;
        done += chunk.len() as u64;
        progress(done);
    }
    file.flush().await?;
    if done != m.bytes {
        bail!("{}: got {done} of {} bytes", m.name, m.bytes);
    }
    tokio::fs::rename(&part, &path).await?;
    Ok(())
}

/// The user's choices, saved on this laptop. No secrets here: account tokens live in the keychain.
#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub stt: Option<String>,
    pub llm: Option<String>,
    /// hold to give a handoff; Rune accelerator syntax, one of HOTKEYS
    pub hotkey: String,
    /// hold to dictate: what you say is typed where the cursor is
    pub dictate_hotkey: String,
    /// en | hinglish | hi | ur
    pub default_lang: String,
    /// whisper hint; "en" keeps Hinglish in Roman script, "auto" detects
    pub stt_lang: String,
    /// names and terms speech-to-text should expect and the tidy step should spell as written
    pub words: Vec<String>,
    /// how dictated text is typed: raw | clean | polished
    pub style: String,
    /// the language Nemo talks to the user in (pill, read-aloud, reminders): en | hinglish
    pub ui_lang: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self { stt: None, llm: None, hotkey: "alt+space".into(), dictate_hotkey: "alt+shift+space".into(), default_lang: "hinglish".into(), stt_lang: "en".into(), words: vec![], style: "clean".into(), ui_lang: "hinglish".into() }
    }
}

/// The chords offered for the two hotkeys. A fixed list because macOS turns ⌥ plus a letter
/// into a different character, so recording any key press can't tell which key it was.
/// ⌃ Space is left out: macOS uses it to switch input sources.
pub const HOTKEYS: &[(&str, &str)] = &[
    ("alt+space", "⌥ Space"),
    ("alt+shift+space", "⌥⇧ Space"),
    ("ctrl+alt+space", "⌃⌥ Space"),
    ("ctrl+shift+space", "⌃⇧ Space"),
    ("super+shift+space", "⌘⇧ Space"),
];

/// "⌥ Space" for "alt+space"; the accelerator itself when it isn't in the list.
pub fn hotkey_label(accel: &str) -> String {
    HOTKEYS.iter().find(|(a, _)| *a == accel).map_or_else(|| accel.to_string(), |(_, l)| l.to_string())
}

impl Settings {
    fn file() -> PathBuf {
        home().join("settings.json")
    }

    pub fn load() -> Self {
        std::fs::read(Self::file()).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
    }

    pub fn save(&self) -> Result<()> {
        std::fs::create_dir_all(home())?;
        std::fs::write(Self::file(), serde_json::to_vec_pretty(self)?)?;
        Ok(())
    }

    pub fn selected(&self, kind: Kind) -> Option<&'static Model> {
        let id = match kind { Kind::Stt => &self.stt, Kind::Llm => &self.llm };
        id.as_deref().and_then(get)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalog_is_sane() {
        for m in CATALOG {
            assert!(m.url.starts_with("https://huggingface.co/") && m.bytes > 0, "{}", m.id);
            assert_eq!(CATALOG.iter().filter(|x| x.id == m.id).count(), 1, "duplicate id {}", m.id);
        }
        assert_eq!(recommended(Kind::Llm, 8).id, "qwen3-4b");
        assert_eq!(recommended(Kind::Llm, 32).id, "qwen3-8b");
        assert!(recommended(Kind::Llm, 16).min_ram_gb <= 16);
    }

    #[test]
    fn ram_gb_returns_sane_value() {
        let gb = ram_gb();
        assert!((1..=4096).contains(&gb), "unexpected ram_gb: {gb}");
    }
}
