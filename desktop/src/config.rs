use anyhow::{bail, Result};

/// Our own deploy config. Nothing per-user lives here: accounts are connected in the app and
/// kept in the keychain, preferences live in settings.json.
pub struct Config {
    pub relay_url: String,
    pub llama_server: String,
    pub llm_port: u16,
}

impl Config {
    pub fn from_env() -> Result<Self> {
        let _ = dotenvy::dotenv();
        let keys = ["NEMO_RELAY_URL", "NEMO_LLAMA_SERVER", "NEMO_LLM_PORT"];
        let missing: Vec<_> = keys.iter().filter(|k| std::env::var(k).map_or(true, |v| v.trim().is_empty())).collect();
        if !missing.is_empty() {
            bail!("missing env vars: {missing:?} (see desktop/.env.example)");
        }
        let v = |k: &str| std::env::var(k).unwrap();
        Ok(Self { relay_url: v("NEMO_RELAY_URL"), llama_server: v("NEMO_LLAMA_SERVER"), llm_port: v("NEMO_LLM_PORT").parse()? })
    }
}
