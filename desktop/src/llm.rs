use anyhow::{bail, Context, Result};
use serde_json::{json, Value};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

/// Local llama.cpp server kept warm for the app's lifetime. Separate process so ggml from
/// whisper-rs and llama.cpp never link into one binary (duplicate symbols).
pub struct Llm {
    child: std::sync::Mutex<Option<Child>>,
    url: String,
    http: reqwest::Client,
}

impl Llm {
    pub async fn start(bin: &str, model: &str, port: u16) -> Result<Self> {
        let child = Command::new(bin)
            .args(["-m", model, "--port", &port.to_string(), "--host", "127.0.0.1", "-ngl", "99", "-c", "4096", "--jinja"])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .with_context(|| format!("failed to spawn {bin}"))?;
        let llm = Self { child: std::sync::Mutex::new(Some(child)), url: format!("http://127.0.0.1:{port}"), http: reqwest::Client::new() };

        let t = Instant::now();
        loop {
            if let Ok(r) = llm.http.get(format!("{}/health", llm.url)).send().await {
                if r.status().is_success() {
                    break;
                }
            }
            if let Some(code) = llm.child.lock().unwrap().as_mut().and_then(|c| c.try_wait().transpose()).transpose()? {
                bail!("llama-server exited early ({code}); is port {port} free?");
            }
            if t.elapsed() > Duration::from_secs(120) {
                bail!("llama-server not healthy after 120s");
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        llm.chat("Reply with OK.", &[], "ping").await?; // warm-up
        Ok(llm)
    }

    /// One completion. `shots` are (user, assistant) few-shot pairs placed before `user`.
    pub async fn chat(&self, system: &str, shots: &[(&str, &str)], user: &str) -> Result<String> {
        let mut messages = vec![json!({"role": "system", "content": system})];
        for (u, a) in shots {
            messages.push(json!({"role": "user", "content": u}));
            messages.push(json!({"role": "assistant", "content": a}));
        }
        messages.push(json!({"role": "user", "content": user}));
        let body = json!({
            "messages": messages,
            "temperature": 0,
            "max_tokens": 160,
            "cache_prompt": true,
            "chat_template_kwargs": {"enable_thinking": false},
        });
        let r: Value = self.http.post(format!("{}/v1/chat/completions", self.url)).json(&body).send().await?.error_for_status()?.json().await?;
        let text = r["choices"][0]["message"]["content"].as_str().context("empty LLM reply")?;
        Ok(strip_think(text).trim().to_string())
    }

    pub fn kill(&self) {
        if let Some(child) = self.child.lock().unwrap().as_mut() {
            let _ = child.kill();
        }
    }

    #[cfg(test)]
    pub fn mock(url: String) -> Self {
        Self { child: std::sync::Mutex::new(None), url, http: reqwest::Client::new() }
    }
}

fn strip_think(s: &str) -> &str {
    match s.find("</think>") {
        Some(i) => &s[i + "</think>".len()..],
        None => s,
    }
}
