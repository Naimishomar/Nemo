use anyhow::{anyhow, bail, Result};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use std::sync::{mpsc, Arc, Mutex};
use std::thread::JoinHandle;

/// cpal::Stream is !Send on macOS, so each recording lives on its own thread that owns the stream.
#[derive(Default)]
pub struct Recorder {
    stop: Option<mpsc::Sender<()>>,
    thread: Option<JoinHandle<()>>,
    buf: Arc<Mutex<Vec<f32>>>,
    rate: Arc<Mutex<u32>>,
}

impl Recorder {
    pub fn is_recording(&self) -> bool {
        self.stop.is_some()
    }

    pub fn start(&mut self) -> Result<()> {
        if self.is_recording() {
            return Ok(());
        }
        self.buf.lock().unwrap().clear();
        let (stop_tx, stop_rx) = mpsc::channel::<()>();
        let (ready_tx, ready_rx) = mpsc::channel::<Result<()>>();
        let (buf, rate) = (self.buf.clone(), self.rate.clone());

        let thread = std::thread::spawn(move || {
            let run = || -> Result<cpal::Stream> {
                let dev = cpal::default_host().default_input_device().ok_or_else(|| anyhow!("no microphone"))?;
                let cfg = dev.default_input_config()?;
                *rate.lock().unwrap() = cfg.sample_rate().0;
                let ch = cfg.channels() as usize;
                let err = |e| eprintln!("[nemo] mic error: {e}");
                let stream = match cfg.sample_format() {
                    cpal::SampleFormat::F32 => dev.build_input_stream(
                        &cfg.into(),
                        move |d: &[f32], _| buf.lock().unwrap().extend(d.chunks(ch).map(|f| f.iter().sum::<f32>() / ch as f32)),
                        err, None)?,
                    cpal::SampleFormat::I16 => dev.build_input_stream(
                        &cfg.into(),
                        move |d: &[i16], _| buf.lock().unwrap().extend(d.chunks(ch).map(|f| f.iter().map(|&s| s as f32 / 32768.0).sum::<f32>() / ch as f32)),
                        err, None)?,
                    f => bail!("unsupported mic sample format {f:?}"),
                };
                stream.play()?;
                Ok(stream)
            };
            match run() {
                Ok(stream) => {
                    let _ = ready_tx.send(Ok(()));
                    let _ = stop_rx.recv();
                    drop(stream);
                }
                Err(e) => {
                    let _ = ready_tx.send(Err(e));
                }
            }
        });

        ready_rx.recv().map_err(|_| anyhow!("mic thread died"))??;
        self.stop = Some(stop_tx);
        self.thread = Some(thread);
        Ok(())
    }

    /// Stops and returns mono 16 kHz samples for whisper.
    pub fn stop(&mut self) -> Vec<f32> {
        if let Some(tx) = self.stop.take() {
            let _ = tx.send(());
        }
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
        let raw = std::mem::take(&mut *self.buf.lock().unwrap());
        to_16k(&raw, *self.rate.lock().unwrap())
    }
}

// ponytail: linear resample, no low-pass; fine for speech into whisper. Swap for rubato if accuracy suffers.
fn to_16k(x: &[f32], rate: u32) -> Vec<f32> {
    if rate == 16_000 || x.is_empty() {
        return x.to_vec();
    }
    let ratio = rate as f64 / 16_000.0;
    let n = (x.len() as f64 / ratio) as usize;
    (0..n)
        .map(|i| {
            let p = i as f64 * ratio;
            let j = p as usize;
            let a = x[j];
            let b = *x.get(j + 1).unwrap_or(&a);
            a + (b - a) * (p - j as f64) as f32
        })
        .collect()
}

#[cfg(test)]
mod tests {
    #[test]
    fn resample_48k_to_16k_keeps_duration() {
        let one_sec: Vec<f32> = (0..48_000).map(|i| (i as f32 / 48_000.0).sin()).collect();
        let out = super::to_16k(&one_sec, 48_000);
        assert_eq!(out.len(), 16_000);
        assert!((out[8_000] - one_sec[24_000]).abs() < 1e-4);
    }
}
