//! Audio sintetizzato inviato ad `aplay` (alsa-utils). Se manca, il gioco resta muto.
use std::io::Write;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

const RATE: u32 = 11025;

#[derive(Default)]
struct Shared {
    freq: AtomicU32,
    fx: AtomicU32,
    stop: AtomicBool,
}

pub struct Audio {
    shared: Arc<Shared>,
    thread: Option<thread::JoinHandle<()>>,
}

impl Audio {
    pub fn start() -> Option<Audio> {
        let mut child = Command::new("aplay")
            .args(["-q", "-t", "raw", "-f", "U8", "-r", "11025", "-c", "1", "--buffer-time=120000"])
            .stdin(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .ok()?;
        let mut pipe = child.stdin.take()?;
        let shared = Arc::new(Shared::default());
        let s = shared.clone();
        let thread = thread::spawn(move || {
            let (start, mut sent) = (Instant::now(), 0u64);
            let (mut phase, mut noise, mut kind, mut left) = (0.0f32, 1u32, 0u32, 0u32);
            let mut chunk = [128u8; 256];
            while !s.stop.load(Relaxed) {
                let fx = s.fx.swap(0, Relaxed);
                if fx != 0 {
                    kind = fx;
                    left = RATE / 3;
                }
                let freq = s.freq.load(Relaxed) as f32;
                for out in chunk.iter_mut() {
                    phase = (phase + freq / RATE as f32) % 1.0;
                    let mut v = if freq > 0.0 { phase * 24.0 - 12.0 + if phase < 0.5 { 8.0 } else { -8.0 } } else { 0.0 };
                    if left > 0 {
                        left -= 1;
                        noise = noise.wrapping_mul(1_103_515_245).wrapping_add(12_345);
                        v += if kind == 1 {
                            ((noise >> 24) as f32 - 128.0) * 0.35
                        } else if (left / 6) % 2 == 0 {
                            30.0
                        } else {
                            -30.0
                        };
                    }
                    *out = (128.0 + v) as u8;
                }
                if pipe.write_all(&chunk).is_err() {
                    break;
                }
                sent += chunk.len() as u64;
                while sent as f32 / RATE as f32 > start.elapsed().as_secs_f32() + 0.1 {
                    thread::sleep(Duration::from_millis(5));
                }
            }
            drop(pipe);
            let _ = child.kill();
            let _ = child.wait();
        });
        Some(Audio { shared, thread: Some(thread) })
    }

    pub fn engine(&self, hz: f32) {
        self.shared.freq.store(hz as u32, Relaxed);
    }

    /// 1 = urto, 2 = checkpoint
    pub fn effect(&self, kind: u32) {
        self.shared.fx.store(kind, Relaxed);
    }
}

impl Drop for Audio {
    fn drop(&mut self) {
        self.shared.stop.store(true, Relaxed);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}
