use anyhow::Result;
use std::sync::Mutex;
use whisper_rs::{FullParams, SamplingStrategy, WhisperContext, WhisperContextParameters, WhisperState};

pub struct Stt {
    state: Mutex<WhisperState>,
    lang: String,
}

impl Stt {
    pub fn load(model: &str, lang: &str) -> Result<Self> {
        let mut cp = WhisperContextParameters::default();
        cp.flash_attn(true);
        let ctx = WhisperContext::new_with_params(model, cp)?;
        let state = ctx.create_state()?;
        let stt = Self { state: Mutex::new(state), lang: lang.to_string() };
        stt.transcribe(&vec![0.0; 16_000], &[])?; // warm the Metal kernels so the first real call is fast
        Ok(stt)
    }

    /// `words` are the user's dictionary: whisper leans toward spellings it saw in the prompt.
    pub fn transcribe(&self, audio: &[f32], words: &[String]) -> Result<String> {
        let mut p = FullParams::new(SamplingStrategy::Greedy { best_of: 1 });
        p.set_language(Some(&self.lang));
        // Bias toward Roman-script Hinglish instead of Devanagari for mixed speech, and toward the
        // dictionary's spellings.
        // ponytail: whisper reads ~220 prompt tokens; past ~600 chars of words the rest is cut.
        let mut prompt = String::from("Abhinav ko bolo ki kaam ho gaya kya? Acme team group me bhejo.");
        for w in words {
            if prompt.len() + w.len() > 700 {
                break;
            }
            prompt.push_str(if prompt.ends_with('.') { " " } else { ", " });
            prompt.push_str(w);
        }
        p.set_initial_prompt(&prompt);
        p.set_n_threads(std::thread::available_parallelism().map_or(4, |n| n.get() as i32));
        p.set_no_context(true);
        p.set_single_segment(true);
        p.set_suppress_blank(true);
        // Encoder normally runs a fixed 30s window; size it to the clip instead (50 frames/s + margin).
        // ponytail: big speedup for short commands, slight accuracy cost; drop if words get clipped.
        p.set_audio_ctx(((audio.len() as f32 / 16_000.0 * 50.0) as i32 + 64).min(1500));
        p.set_print_progress(false);
        p.set_print_realtime(false);
        p.set_print_special(false);
        p.set_print_timestamps(false);
        let mut st = self.state.lock().unwrap();
        st.full(p, audio)?;
        Ok(st.as_iter().map(|s| s.to_string()).collect::<String>().trim().to_string())
    }
}

#[cfg(test)]
mod tests {
    /// Real-model check, run with:
    /// NEMO_WHISPER_MODEL=... NEMO_TEST_WAV=... cargo test --release stt_real -- --ignored --nocapture
    /// WAV must be 16 kHz mono float32 (e.g. `say -o x.wav --data-format=LEF32@16000 "..."`).
    #[test]
    #[ignore]
    fn stt_real() {
        let bytes = std::fs::read(std::env::var("NEMO_TEST_WAV").unwrap()).unwrap();
        let data = bytes.windows(4).position(|w| w == b"data").unwrap() + 8;
        let audio: Vec<f32> = bytes[data..].chunks_exact(4).map(|c| f32::from_le_bytes(c.try_into().unwrap())).collect();
        let stt = super::Stt::load(&std::env::var("NEMO_WHISPER_MODEL").unwrap(), "en").unwrap();
        let t = std::time::Instant::now();
        let text = stt.transcribe(&audio, &[]).unwrap();
        println!("{:.1}s audio → {:?} in {:?}", audio.len() as f32 / 16_000.0, text, t.elapsed());
        assert!(text.to_lowercase().contains("abhinav"));
    }
}
