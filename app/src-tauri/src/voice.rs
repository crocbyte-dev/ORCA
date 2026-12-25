//! Voice input: the microphone → text, on this computer. Nothing you say leaves it.
//!
//! The speech model (NVIDIA Parakeet TDT 0.6b v3, CC BY 4.0, 25 European languages) is downloaded once, checked
//! against known SHA-256 sums, and run on the CPU by sherpa-onnx. It is loaded when you start to talk and dropped
//! again a little later, because it takes about 1 GB of memory. Recordings are only ever held in memory.

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use sherpa_onnx::{OfflineRecognizer, OfflineRecognizerConfig};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager};

const BASE: &str = "https://huggingface.co/csukuangfj/sherpa-onnx-nemo-parakeet-tdt-0.6b-v3-int8/resolve/1b9656b62082e659d631466eedad15e7fa75b2e0/";
/// name, size, SHA-256
const FILES: [(&str, u64, &str); 4] = [
    ("tokens.txt", 93_939, "d58544679ea4bc6ac563d1f545eb7d474bd6cfa467f0a6e2c1dc1c7d37e3c35d"),
    ("joiner.int8.onnx", 6_355_277, "cbd02f3696e9944970111fb439d9c3fd365a80374565f13f2b9c7007d253fc98"),
    ("decoder.int8.onnx", 11_845_274, "0222a86147299d4dee90edf95b6d13827edb42ad8b7c9cf0b2582f030937c0b5"),
    ("encoder.int8.onnx", 653_312_901, "75746d7d8c3c386eb12e4a853f97bc821c577f2635aba078777ed3466c5dfd2f"),
];
const KEEP_LOADED: Duration = Duration::from_secs(120);
const MAX_SECS: usize = 600;

struct Recording {
    stop: mpsc::Sender<()>,
    sound: Arc<Mutex<Vec<f32>>>,
    rate: u32,
    thread: std::thread::JoinHandle<()>,
}

#[derive(Default)]
pub struct Voice {
    rec: Mutex<Option<Recording>>,
    engine: Mutex<Option<OfflineRecognizer>>,
    used: Mutex<Option<Instant>>,
    downloading: AtomicBool,
    cancel: AtomicBool,
}

fn dir() -> Result<PathBuf, String> {
    Ok(dirs::data_dir().ok_or("no data folder")?.join("yeacrew/voice/parakeet-v3"))
}
/// A file only gets its final name after its checksum was right, so name + size is enough here.
fn ready_in(d: &Path) -> bool {
    FILES.iter().all(|(n, size, _)| std::fs::metadata(d.join(n)).is_ok_and(|m| m.len() == *size))
}
fn ready() -> bool {
    dir().is_ok_and(|d| ready_in(&d))
}

// ---------- the model ----------
#[tauri::command]
pub fn voice_status(v: tauri::State<Voice>) -> Value {
    json!({ "ready": ready(), "downloading": v.downloading.load(Ordering::Relaxed), "size": FILES.iter().map(|f| f.1).sum::<u64>(), "path": dir().ok() })
}

fn hash_file(p: &Path, h: &mut Sha256) -> std::io::Result<u64> {
    let mut f = std::fs::File::open(p)?;
    std::io::copy(&mut f, h)
}
fn hex(h: Sha256) -> String {
    h.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

/// Fetch one file; continues a broken download where it stopped.
fn fetch(url: &str, to: &Path, size: u64, sum: &str, stop: &AtomicBool, mut got: impl FnMut(u64)) -> Result<(), String> {
    let part = to.with_extension("part");
    let mut h = Sha256::new();
    let mut have = hash_file(&part, &mut h).unwrap_or(0);
    if have > size {
        have = 0;
    }
    if have < size {
        let agent = ureq::AgentBuilder::new().timeout_connect(Duration::from_secs(15)).timeout_read(Duration::from_secs(30)).user_agent("yeacrew").build();
        let mut req = agent.get(url);
        if have > 0 {
            req = req.set("Range", &format!("bytes={have}-"));
        }
        let res = req.call().map_err(|e| format!("The download did not start: {e}"))?;
        if have > 0 && res.status() != 206 {
            have = 0; // the server sends it from the beginning
        }
        if have == 0 {
            h = Sha256::new();
        }
        let mut out = std::fs::OpenOptions::new().create(true).write(true).append(have > 0).truncate(have == 0).open(&part).map_err(|e| e.to_string())?;
        let mut r = res.into_reader();
        let mut buf = vec![0u8; 256 * 1024];
        got(have);
        loop {
            if stop.load(Ordering::Relaxed) {
                return Err("stopped".into());
            }
            let n = r.read(&mut buf).map_err(|e| format!("The connection broke off ({e}). Try again: it goes on where it stopped."))?;
            if n == 0 {
                break;
            }
            have += n as u64;
            if have > size {
                break;
            }
            out.write_all(&buf[..n]).map_err(|e| format!("Couldn't save it: {e}"))?;
            h.update(&buf[..n]);
            got(have);
        }
        out.sync_all().map_err(|e| e.to_string())?;
        if have < size {
            return Err("The connection broke off. Try again: it goes on where it stopped.".into());
        }
    }
    if hex(h) != sum {
        let _ = std::fs::remove_file(&part);
        return Err("The downloaded file was damaged, so it was thrown away. Try again.".into());
    }
    std::fs::rename(&part, to).map_err(|e| e.to_string())
}

/// Download the speech model. Progress goes out as `voice-progress` { done, total }.
#[tauri::command]
pub async fn voice_download(app: AppHandle) -> Result<(), String> {
    let v = app.state::<Voice>();
    if v.downloading.swap(true, Ordering::SeqCst) {
        return Err("It is already downloading.".into());
    }
    v.cancel.store(false, Ordering::SeqCst);
    let a = app.clone();
    let r = tauri::async_runtime::spawn_blocking(move || {
        let v = a.state::<Voice>();
        let d = dir()?;
        std::fs::create_dir_all(&d).map_err(|e| e.to_string())?;
        let total: u64 = FILES.iter().map(|f| f.1).sum();
        let mut before = 0;
        let mut told = Instant::now() - Duration::from_secs(1);
        for (name, size, sum) in FILES {
            let to = d.join(name);
            if !std::fs::metadata(&to).is_ok_and(|m| m.len() == size) {
                fetch(&format!("{BASE}{name}"), &to, size, sum, &v.cancel, |have| {
                    if told.elapsed() > Duration::from_millis(250) {
                        told = Instant::now();
                        let _ = a.emit("voice-progress", json!({ "done": before + have, "total": total }));
                    }
                })?;
            }
            before += size;
        }
        Ok::<(), String>(())
    })
    .await
    .map_err(|e| e.to_string())
    .and_then(|r| r);
    v.downloading.store(false, Ordering::SeqCst);
    r
}

#[tauri::command]
pub fn voice_download_stop(v: tauri::State<Voice>) {
    v.cancel.store(true, Ordering::SeqCst);
}

/// Take the model off the disk again (it can be downloaded anew).
#[tauri::command]
pub fn voice_remove(v: tauri::State<Voice>) -> Result<(), String> {
    if v.downloading.load(Ordering::SeqCst) {
        return Err("It is still downloading.".into());
    }
    *v.engine.lock().unwrap() = None;
    let d = dir()?;
    for (n, ..) in FILES {
        for p in [d.join(n), d.join(n).with_extension("part")] {
            if p.exists() {
                std::fs::remove_file(p).map_err(|e| e.to_string())?;
            }
        }
    }
    let _ = std::fs::remove_dir(d);
    Ok(())
}

fn load(d: &Path) -> Result<OfflineRecognizer, String> {
    let at = |n: &str| Some(d.join(n).to_string_lossy().into_owned());
    let mut c = OfflineRecognizerConfig::default();
    c.model_config.transducer.encoder = at("encoder.int8.onnx");
    c.model_config.transducer.decoder = at("decoder.int8.onnx");
    c.model_config.transducer.joiner = at("joiner.int8.onnx");
    c.model_config.tokens = at("tokens.txt");
    c.model_config.model_type = Some("nemo_transducer".into());
    c.model_config.num_threads = std::thread::available_parallelism().map_or(2, |n| (n.get() / 2).clamp(1, 4)) as i32;
    OfflineRecognizer::create(&c).ok_or_else(|| "The speech model could not be started. Remove it in Settings › General › Voice and download it again.".into())
}

/// Drop the model once it has not been used for a while.
fn unload_later(app: AppHandle) {
    std::thread::spawn(move || {
        std::thread::sleep(KEEP_LOADED + Duration::from_secs(1));
        let v = app.state::<Voice>();
        if v.rec.lock().unwrap().is_none() && v.used.lock().unwrap().is_none_or(|t| t.elapsed() >= KEEP_LOADED) {
            free(&v);
        }
    });
}

/// Drop the model and give its memory back to the system (the C library would keep most of it otherwise).
fn free(v: &Voice) {
    *v.engine.lock().unwrap() = None;
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    {
        extern "C" {
            fn malloc_trim(pad: usize) -> i32;
        }
        // SAFETY: plain C library call without pointers
        unsafe { malloc_trim(0) };
    }
}

// ---------- the microphone ----------
fn loudness(s: &[f32]) -> f32 {
    if s.is_empty() {
        return 0.0;
    }
    (s.iter().map(|x| x * x).sum::<f32>() / s.len() as f32).sqrt()
}

fn open_mic(sound: Arc<Mutex<Vec<f32>>>, broke: Arc<AtomicBool>) -> Result<(cpal::Stream, u32), String> {
    let mic = cpal::default_host().default_input_device().ok_or("No microphone was found.")?;
    let conf = mic.default_input_config().map_err(|e| format!("The microphone can't be used: {e}"))?;
    let (rate, ch) = (conf.sample_rate(), conf.channels().max(1) as usize);
    let max = rate as usize * MAX_SECS;
    fn build<T: cpal::SizedSample>(mic: &cpal::Device, conf: cpal::StreamConfig, ch: usize, max: usize, sound: Arc<Mutex<Vec<f32>>>, broke: Arc<AtomicBool>) -> Result<cpal::Stream, cpal::Error>
    where
        f32: cpal::FromSample<T>,
    {
        mic.build_input_stream(
            conf,
            move |data: &[T], _: &_| {
                let mut s = sound.lock().unwrap();
                if s.len() < max {
                    s.extend(data.chunks(ch).map(|f| f.iter().map(|x| <f32 as cpal::FromSample<T>>::from_sample_(*x)).sum::<f32>() / f.len() as f32));
                }
            },
            move |e| {
                if e.kind() == cpal::ErrorKind::DeviceNotAvailable {
                    broke.store(true, Ordering::Relaxed);
                }
            },
            None,
        )
    }
    let format = conf.sample_format();
    let c: cpal::StreamConfig = conf.into();
    let stream = match format {
        cpal::SampleFormat::F32 => build::<f32>(&mic, c, ch, max, sound, broke),
        cpal::SampleFormat::I16 => build::<i16>(&mic, c, ch, max, sound, broke),
        cpal::SampleFormat::I32 => build::<i32>(&mic, c, ch, max, sound, broke),
        cpal::SampleFormat::U8 => build::<u8>(&mic, c, ch, max, sound, broke),
        f => return Err(format!("This microphone uses a sound format Yeacrew can't read ({f}).")),
    }
    .map_err(|e| format!("The microphone can't be opened: {e}"))?;
    stream.play().map_err(|e| format!("The microphone did not start: {e}"))?;
    Ok((stream, rate))
}

/// Start listening. `voice-level` { level 0–1, secs, broke } goes out about ten times a second.
#[tauri::command]
pub async fn voice_start(app: AppHandle) -> Result<(), String> {
    if !ready() {
        return Err("The speech model is not downloaded yet.".into());
    }
    let v = app.state::<Voice>();
    if v.rec.lock().unwrap().is_some() {
        return Err("It is already listening.".into());
    }
    let sound = Arc::new(Mutex::new(Vec::new()));
    let (stop, stopped) = mpsc::channel::<()>();
    let (up, started) = mpsc::channel::<Result<u32, String>>();
    let (s2, a2) = (sound.clone(), app.clone());
    // a sound stream has to stay on the thread that made it
    let thread = std::thread::spawn(move || {
        let broke = Arc::new(AtomicBool::new(false));
        let (_stream, rate) = match open_mic(s2.clone(), broke.clone()) {
            Ok(x) => x,
            Err(e) => return drop(up.send(Err(e))),
        };
        let _ = up.send(Ok(rate));
        while let Err(mpsc::RecvTimeoutError::Timeout) = stopped.recv_timeout(Duration::from_millis(100)) {
            let (level, n) = {
                let s = s2.lock().unwrap();
                (loudness(&s[s.len().saturating_sub(rate as usize / 10)..]), s.len())
            };
            let _ = a2.emit("voice-level", json!({ "level": (level * 12.0).min(1.0), "secs": n / rate as usize, "max": MAX_SECS, "broke": broke.load(Ordering::Relaxed) }));
        }
    });
    let rate = started.recv_timeout(Duration::from_secs(6)).map_err(|_| "The microphone does not answer.".to_string())??;
    *v.rec.lock().unwrap() = Some(Recording { stop, sound, rate, thread });
    // get the model ready while you talk, so the text comes at once
    std::thread::spawn(move || {
        let v = app.state::<Voice>();
        let mut e = v.engine.lock().unwrap();
        if e.is_none() {
            *e = dir().and_then(|d| load(&d)).ok();
        }
    });
    Ok(())
}

fn finish(v: &Voice) -> Option<(Vec<f32>, u32)> {
    let r = v.rec.lock().unwrap().take()?;
    let _ = r.stop.send(());
    let _ = r.thread.join();
    let s = std::mem::take(&mut *r.sound.lock().unwrap());
    Some((s, r.rate))
}

/// Long recordings go to the model in pieces of at most 30 s, cut where it is quietest.
pub(crate) fn pieces(s: &[f32], rate: usize) -> Vec<&[f32]> {
    let (max, min, w) = (rate * 30, rate * 18, rate / 5);
    let mut out = Vec::new();
    let mut rest = s;
    while rest.len() > max {
        let cut = (min..max - w).step_by(w / 4).min_by(|a, b| loudness(&rest[*a..a + w]).total_cmp(&loudness(&rest[*b..b + w]))).unwrap_or(max) + w / 2;
        out.push(&rest[..cut]);
        rest = &rest[cut..];
    }
    out.push(rest);
    out
}

fn to_text(engine: &OfflineRecognizer, sound: &[f32], rate: u32) -> String {
    pieces(sound, rate as usize)
        .into_iter()
        .filter_map(|p| {
            let s = engine.create_stream();
            s.accept_waveform(rate as i32, p);
            engine.decode(&s);
            s.get_result().map(|r| r.text.trim().to_string())
        })
        .filter(|t| !t.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

/// Stop listening and give what was said ("" when no words were heard).
#[tauri::command]
pub async fn voice_stop(app: AppHandle) -> Result<String, String> {
    let a = app.clone();
    let r = tauri::async_runtime::spawn_blocking(move || {
        let v = a.state::<Voice>();
        let (sound, rate) = finish(&v).ok_or("It was not listening.")?;
        let loudest = sound.chunks((rate / 20).max(1) as usize).map(loudness).fold(0.0, f32::max);
        if loudest < 0.0008 {
            return Err("The microphone was silent. Is it muted, or is another one chosen in your system's sound settings?".to_string());
        }
        let mut e = v.engine.lock().unwrap();
        if e.is_none() {
            *e = Some(load(&dir()?)?);
        }
        Ok(to_text(e.as_ref().unwrap(), &sound, rate))
    })
    .await
    .map_err(|e| e.to_string())?;
    *app.state::<Voice>().used.lock().unwrap() = Some(Instant::now());
    unload_later(app);
    r
}

/// Stop listening and forget it.
#[tauri::command]
pub async fn voice_cancel(app: AppHandle) {
    let a = app.clone();
    let _ = tauri::async_runtime::spawn_blocking(move || finish(&a.state::<Voice>()).is_some()).await;
    *app.state::<Voice>().used.lock().unwrap() = Some(Instant::now());
    unload_later(app);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_recordings_are_cut_in_the_quiet_parts() {
        let rate = 1000;
        let mut s: Vec<f32> = (0..70_000).map(|i| if i % 2 == 0 { 0.5 } else { -0.5 }).collect();
        s[25_000..25_400].fill(0.0);
        let p = pieces(&s, rate);
        assert!((25_000..25_400).contains(&p[0].len()), "{}", p[0].len());
        assert!(p.iter().all(|x| x.len() <= 30_000));
        assert_eq!(p.iter().map(|x| x.len()).sum::<usize>(), s.len(), "nothing is lost");
        assert_eq!(pieces(&s[..5000], rate).len(), 1);
    }

    #[test]
    fn a_download_continues_and_is_checked() {
        let d = tempfile::tempdir().unwrap();
        let body = b"hello speech model".to_vec();
        let mut h = Sha256::new();
        h.update(&body);
        let sum = hex(h);
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/f", l.local_addr().unwrap());
        let b = body.clone();
        std::thread::spawn(move || {
            for c in l.incoming().take(2) {
                let mut c = c.unwrap();
                let mut q = [0u8; 2048];
                let n = c.read(&mut q).unwrap();
                let ranged = String::from_utf8_lossy(&q[..n]).to_lowercase().contains("range: bytes=5-");
                let (code, part) = if ranged { ("206 Partial Content", &b[5..]) } else { ("200 OK", &b[..]) };
                write!(c, "HTTP/1.1 {code}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", part.len()).unwrap();
                c.write_all(part).unwrap();
            }
        });
        let to = d.path().join("m.onnx");
        std::fs::write(d.path().join("m.part"), &body[..5]).unwrap();
        let no = AtomicBool::new(false);
        fetch(&url, &to, body.len() as u64, &sum, &no, |_| {}).unwrap();
        assert_eq!(std::fs::read(&to).unwrap(), body);
        let bad = d.path().join("x.onnx");
        assert!(fetch(&url, &bad, body.len() as u64, "00", &no, |_| {}).unwrap_err().contains("damaged"));
        assert!(!bad.exists() && !d.path().join("x.part").exists());
    }

    /// Needs the model: YEACREW_VOICE_MODEL=<folder> cargo test --release voice -- --ignored --nocapture
    #[test]
    #[ignore]
    fn reads_the_sample_recordings() {
        let d = PathBuf::from(std::env::var("YEACREW_VOICE_MODEL").unwrap());
        let t = Instant::now();
        let e = load(&d).unwrap();
        println!("load {:?}", t.elapsed());
        for l in ["en", "de", "es", "fr"] {
            let raw = std::fs::read(d.join(format!("test_wavs/{l}.wav"))).unwrap();
            let rate = u32::from_le_bytes(raw[24..28].try_into().unwrap());
            let s: Vec<f32> = raw[44..].chunks_exact(2).map(|b| i16::from_le_bytes([b[0], b[1]]) as f32 / 32768.0).collect();
            let t = Instant::now();
            let text = to_text(&e, &s, rate);
            println!("{l} {:?}: {text}", t.elapsed());
            assert!(text.split(' ').count() > 3);
        }
        #[cfg(target_os = "linux")]
        {
            let ram = || std::fs::read_to_string("/proc/self/status").unwrap().lines().find(|l| l.starts_with("VmRSS")).unwrap().to_string();
            println!("loaded {}", ram());
            let v = Voice::default();
            drop(e);
            println!("dropped {}", ram());
            free(&v);
            println!("freed {}", ram());
        }
    }
}
