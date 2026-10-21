//! 按需取帧预览器 —— 让预览跟着时间轴指针走。
//!
//! 分析阶段抓的抽样帧只能看个大概；做完分析后用户会在时间轴上拖来拖去，
//! 这时需要「任意帧 → 画面」的能力。做法是**按需 seek**：
//!
//! ```text
//!   UI 拖动 → request(帧号) → 工作线程 ffmpeg -ss <t> → 640×360 彩色 → 回传
//! ```
//!
//! 关键设计：
//!   · **最新请求优先**（mailbox 而非队列）—— 拖动时连续改帧号，队列会积压到几十秒后才追上，
//!     只留"最新的那个"才能跟上手感；
//!   · 只对**目标帧变化**才解码，避免每帧重算；
//!   · 工作线程独立，UI 从不阻塞。

use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::{self, JoinHandle};

use crate::engine::{PreviewFrame, PREV_H, PREV_W};

pub struct Previewer {
    /// 最新目标帧的"邮箱"（不是队列！）
    req: Arc<(Mutex<Option<usize>>, Condvar)>,
    stop: Arc<AtomicBool>,
    rx: Receiver<PreviewFrame>,
    handle: Option<JoinHandle<()>>,
    /// 上一次请求过的帧号，用来去重
    last_req: Option<usize>,
    /// 上一次收到的帧号（UI 显示用）
    pub last_got: Option<usize>,
    /// 素材真帧率（帧→秒换算用）——**可校准**：分析完成后由 UI 调 `设帧率`
    /// 换成探测到的真帧率（2026-10-17；此前是打开时的占位 30，非 30fps 素材
    /// 预览 seek 会偏 25%）。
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

    /// 用素材真帧率校准（分析结果到达时由 UI 调用；<=1 的输入忽略，防误设）。
    pub fn 设帧率(&self, f: f32) {
        if f > 1.0 {
            if let Ok(mut g) = self.fps.lock() {
                *g = f;
            }
        }
    }

    /// 请求某一帧（重复请求同一帧会被忽略）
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

    /// 取回最新的预览帧（只保留最后一个，丢掉中间的）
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
        // ⚠️ **不在这里 join** —— 工作线程可能正卡在 ffmpeg 解码里（一次 ~300 ms），
        //    在 UI 线程 join 会把界面冻住；连续导入视频时尤其明显。
        //    丢给一个后台线程收尸即可（线程自己会看到 stop 标志后退出）。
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
                None => return, // 循环保证 Some；异常时安静退出，不 panic
            }
        };

        // 每单读一次当前帧率（分析完成后可能已被校准为真帧率）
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

/// 取单帧：`-ss` 放在 `-i` 前（先 seek 到关键帧再精确解码到目标），落在帧区间中点更稳
pub fn decode_one(ffmpeg: &str, video: &str, frame: usize, fps: f32) -> Option<PreviewFrame> {
    let t = (frame as f64 + 0.5) / fps.max(1.0) as f64;
    let out = Command::new(ffmpeg)
        .args(["-v", "error", "-nostdin"])
        .args(["-ss", &format!("{:.6}", t)])
        .args(["-i", video, "-frames:v", "1"])
        // 彩色（2026-10-19）：导出预览要"正常视频"的观感，灰度太像调试画面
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
