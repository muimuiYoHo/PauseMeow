//! 预览取帧喵 单独线程干活

use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::{self, JoinHandle};

use crate::domain::analysis::{PreviewFrame, PREV_H, PREV_W};

pub struct Previewer {

    req: Arc<(Mutex<Option<usize>>, Condvar)>,
    stop: Arc<AtomicBool>,
    rx: Receiver<PreviewFrame>,
    handle: Option<JoinHandle<()>>,

    last_req: Option<usize>,

    pub last_got: Option<usize>,

    fps: Arc<Mutex<f32>>,
}

impl Previewer {
    pub fn new(ffmpeg: String, video: String, fps: f32) -> Self {
        let req = Arc::new((Mutex::new(None), Condvar::new()));
        let stop = Arc::new(AtomicBool::new(false));
        let (tx, rx) = channel();
        let seq = Arc::new(AtomicU64::new(1));
        let fps = Arc::new(Mutex::new(fps));

        let handle = {
            let (req, stop, seq, fps) = (req.clone(), stop.clone(), seq.clone(), fps.clone());
            thread::spawn(move || worker(ffmpeg, video, fps, req, stop, seq, tx))
        };

        Self { req, stop, rx, handle: Some(handle), last_req: None, last_got: None, fps }
    }

    pub fn 设帧率(&self, f: f32) {
        if f > 1.0 {
            if let Ok(mut g) = self.fps.lock() {
                *g = f;
            }
        }
    }

    pub fn request(&mut self, frame: usize) {
        if self.last_req == Some(frame) {
            return;
        }
        self.last_req = Some(frame);
        let (m, c) = &*self.req;
        if let Ok(mut g) = m.lock() {
            *g = Some(frame);
        }
        c.notify_one();
    }

    pub fn poll(&mut self) -> Option<PreviewFrame> {
        let mut out = None;
        while let Ok(f) = self.rx.try_recv() {
            self.last_got = Some(f.frame);
            out = Some(f);
        }
        out
    }

    pub fn stop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        let (m, c) = &*self.req;
        if let Ok(mut g) = m.lock() {
            *g = None;
        }
        c.notify_all();

        if let Some(h) = self.handle.take() {
            std::thread::spawn(move || {
                let _ = h.join();
            });
        }
    }
}

impl Drop for Previewer {
    fn drop(&mut self) {
        self.stop();
    }
}

fn worker(
    ffmpeg: String,
    video: String,
    fps: Arc<Mutex<f32>>,
    req: Arc<(Mutex<Option<usize>>, Condvar)>,
    stop: Arc<AtomicBool>,
    seq: Arc<AtomicU64>,
    tx: Sender<PreviewFrame>,
) {
    loop {
        let target = {
            let (m, c) = &*req;
            let mut g = match m.lock() {
                Ok(g) => g,
                Err(_) => return,
            };
            while g.is_none() && !stop.load(Ordering::Relaxed) {
                g = match c.wait(g) {
                    Ok(g) => g,
                    Err(_) => return,
                };
            }
            if stop.load(Ordering::Relaxed) {
                return;
            }
            match g.take() {
                Some(目标) => 目标,
                None => return,
            }
        };

        let fps = *fps.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(mut pf) = decode_one(&ffmpeg, &video, target, fps) {
            pf.seq = seq.fetch_add(1, Ordering::Relaxed);
            pf.frame = target;
            if tx.send(pf).is_err() {
                return;
            }
        }
    }
}

pub fn decode_one(ffmpeg: &str, video: &str, frame: usize, fps: f32) -> Option<PreviewFrame> {
    let t = (frame as f64 + 0.5) / fps.max(1.0) as f64;
    let out = Command::new(ffmpeg)
        .args(["-v", "error", "-nostdin"])
        .args(["-ss", &format!("{:.6}", t)])
        .args(["-i", video, "-frames:v", "1"])

        .args(["-vf", "scale=640:360:flags=area,format=rgb24"])
        .args(["-f", "rawvideo", "-pix_fmt", "rgb24", "-"])
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    let need = PREV_W * PREV_H * 3;
    if out.stdout.len() < need {
        return None;
    }
    let mut rgb = vec![0u8; need];
    rgb.copy_from_slice(&out.stdout[..need]);
    Some(PreviewFrame { w: PREV_W, h: PREV_H, rgb, seq: 0, frame })
}
