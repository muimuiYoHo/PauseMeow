//! 解码分析主体喵 探针 地板 帧差 扫描都在这

mod hud_scan;
mod segment;
mod signature;

use crate::domain::log_codes as 日志;

use crate::domain::analysis::{PreviewFrame, Shared, PROC_H, PROC_W, PX};
use crate::domain::hud::{Detector, HudState};
use crate::infrastructure::ffmpeg_setup;
use std::collections::VecDeque;
use std::io::{BufReader, Read};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::Instant;

pub const VF_SMALL: &str = "scale=400:225:flags=area+accurate_rnd,format=gray";

pub fn vf_hud() -> String {

    "crop=iw*0.1875:ih*0.13889:iw*0.8125:0,scale=360:150:flags=bilinear,format=gray".to_string()
}

pub const HUD_BYTES: usize = 360 * 150;

pub fn resolve_ffmpeg(explicit: &str) -> Option<String> {
    ffmpeg_setup::找一个能用的(explicit)
}

#[allow(non_upper_case_globals)]
const probe缓存名: &str = "pause-meow.probe.ini";

fn probe指纹(video: &str) -> Option<(String, u64, u64)> {
    let 路径 = std::fs::canonicalize(video).ok()?;
    let m = std::fs::metadata(&路径).ok()?;
    let t = m.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?;
    Some((路径.to_string_lossy().into_owned(), m.len(), t.as_secs()))
}

fn 判断probe行命中(行: &str, 路径: &str, 大小: u64, mtime: u64) -> Option<(usize, f32)> {
    let mut it = 行.trim().splitn(4, '|');
    let (Some(f), Some(sz), Some(mt), Some(pa)) = (it.next(), it.next(), it.next(), it.next())
    else {
        return None;
    };
    if pa != 路径
        || sz.trim().parse::<u64>().ok() != Some(大小)
        || mt.trim().parse::<u64>().ok() != Some(mtime)
    {
        return None;
    }
    let (nf, ff) = f.trim().split_once('@').unwrap_or((f.trim(), "0"));
    let n = nf.parse::<usize>().ok().filter(|n| *n > 0)?;
    let fps = ff.trim().parse::<f32>().ok().unwrap_or(0.0);
    Some((n, fps))
}

fn probe合并(旧: &str, 新行: &str, 路径: &str) -> Vec<String> {
    let mut 条目: Vec<String> = Vec::new();
    for 行 in 旧.lines() {
        let 行 = 行.trim();
        if 行.is_empty() || 行.splitn(4, '|').count() < 4 {
            continue;
        }
        if 行.splitn(4, '|').nth(3) == Some(路径) {
            continue;
        }
        条目.push(行.to_owned());
    }
    条目.push(新行.to_owned());
    let 超 = 条目.len().saturating_sub(64);
    条目.drain(0..超);
    条目
}

fn probe缓存_读(video: &str) -> Option<(usize, f32)> {
    let (路径, 大小, mtime) = probe指纹(video)?;
    for p in ffmpeg_setup::收集旁路文件候选(probe缓存名) {
        let Ok(s) = std::fs::read_to_string(&p) else { continue };
        for 行 in s.lines() {
            if let Some(果) = 判断probe行命中(行, &路径, 大小, mtime) {
                return Some(果);
            }
        }
    }
    None
}

fn probe缓存_写(video: &str, frames: usize, fps: f32) {
    let Some((路径, 大小, mtime)) = probe指纹(video) else { return };
    let 候选 = ffmpeg_setup::收集旁路文件候选(probe缓存名);
    let 旧 = 候选
        .iter()
        .find_map(|p| std::fs::read_to_string(p).ok())
        .unwrap_or_default();
    let 条目 = probe合并(&旧, &format!("{frames}@{fps}|{大小}|{mtime}|{路径}"), &路径);
    let 正文 = 条目.join("\n") + "\n";
    for p in &候选 {
        if let Some(父) = p.parent() {
            if !父.exists() && std::fs::create_dir_all(父).is_err() {
                continue;
            }
        }
        if std::fs::write(p, &正文).is_ok() {
            return;
        }
    }
}

const 地板缓存名: &str = "pause-meow.floor.ini";

pub fn 读解码地板(video: &str) -> Option<f64> {
    let (路径, 大小, mtime) = probe指纹(video)?;
    for p in ffmpeg_setup::收集旁路文件候选(地板缓存名) {
        let Ok(s) = std::fs::read_to_string(&p) else {
            continue;
        };
        for 行 in s.lines() {
            if let Some(fps) = 判断地板行命中(行, &路径, 大小, mtime) {
                return Some(fps);
            }
        }
    }
    None
}

fn 判断地板行命中(行: &str, 路径: &str, 大小: u64, mtime: u64) -> Option<f64> {
    let mut it = 行.trim().splitn(4, '|');
    let (Some(f), Some(sz), Some(mt), Some(pa)) = (it.next(), it.next(), it.next(), it.next())
    else {
        return None;
    };
    if pa != 路径
        || sz.trim().parse::<u64>().ok() != Some(大小)
        || mt.trim().parse::<u64>().ok() != Some(mtime)
    {
        return None;
    }
    f.trim().parse::<f64>().ok().filter(|v| v.is_finite() && *v > 0.0)
}

fn 地板缓存_写(video: &str, fps: f64) {
    let Some((路径, 大小, mtime)) = probe指纹(video) else {
        return;
    };
    let 候选 = ffmpeg_setup::收集旁路文件候选(地板缓存名);
    let 旧 = 候选
        .iter()
        .find_map(|p| std::fs::read_to_string(p).ok())
        .unwrap_or_default();
    let 条目 = probe合并(&旧, &format!("{fps:.1}|{大小}|{mtime}|{路径}"), &路径);
    let 正文 = 条目.join("\n") + "\n";
    for p in &候选 {
        if let Some(父) = p.parent() {
            if !父.exists() && std::fs::create_dir_all(父).is_err() {
                continue;
            }
        }
        if std::fs::write(p, &正文).is_ok() {
            return;
        }
    }
}

fn 有wrapped编码器(ff: &str) -> bool {
    match Command::new(ff)
        .args(["-hide_banner", "-loglevel", "error", "-nostdin", "-encoders"])
        .output()
    {
        Ok(o) => String::from_utf8_lossy(&o.stdout).lines().any(|l| {
            let mut it = l.split_whitespace();
            it.next();
            it.next() == Some("wrapped_avframe")
        }),
        Err(_) => false,
    }
}

fn 找wrapped引擎(ffmpeg: &str) -> Option<String> {
    if 有wrapped编码器(ffmpeg) {
        return Some(ffmpeg.to_owned());
    }
    for c in ffmpeg_setup::收集候选("") {
        if c == "ffmpeg" || c == ffmpeg || !std::path::Path::new(&c).exists() {
            continue;
        }
        if 有wrapped编码器(&c) {
            return Some(c);
        }
    }
    None
}

pub fn 测解码地板(ffmpeg: &str, video: &str, 总帧: usize, fps: f32) -> Option<f64> {
    if 总帧 == 0 || fps <= 0.0 {
        return None;
    }
    let (引擎, 用raw兜底) = match 找wrapped引擎(ffmpeg) {
        Some(e) => (e, false),
        None => (ffmpeg.to_owned(), true),
    };
    let 段数 = 4usize.min(总帧.max(1));
    let 每段 = 总帧.div_ceil(段数);
    let t0 = Instant::now();
    let mut 子们 = Vec::new();
    for i in 0..段数 {
        let 起 = i * 每段;
        if 起 >= 总帧 {
            break;
        }
        let 数 = (总帧 - 起).min(每段);
        let mut cmd = Command::new(&引擎);
        cmd.args(["-hide_banner", "-loglevel", "error", "-nostats", "-nostdin"]);
        if 起 > 0 {
            cmd.args(["-ss", &format!("{:.6}", 起 as f64 / fps as f64)]);
        }
        cmd.args(["-i", video, "-frames:v", &数.to_string()]);
        cmd.args(["-threads", "16"]);
        cmd.args(["-an"]);
        if 用raw兜底 {
            cmd.args(["-c:v", "rawvideo"]);
        }
        cmd.args(["-f", "null", "-", "-progress", "pipe:1"]);
        cmd.stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::null());
        if let Ok(c) = cmd.spawn() {
            子们.push(c);
        }
    }
    if 子们.is_empty() {
        return None;
    }

    let mut 合计 = 0usize;
    for mut c in 子们 {
        if let Some(out) = c.stdout.take() {
            let r = std::io::BufReader::new(out);
            let mut 本段 = 0usize;
            for line in std::io::BufRead::lines(r).map_while(Result::ok) {
                if let Some(v) = line.strip_prefix("frame=") {
                    本段 = v.trim().parse().unwrap_or(本段);
                }
            }
            合计 += 本段;
        }
        let _ = c.wait();
    }
    let 秒 = t0.elapsed().as_secs_f64();
    if 合计 == 0 || 秒 <= 0.0 {
        return None;
    }
    Some(合计 as f64 / 秒)
}

pub fn 确保解码地板(ffmpeg: &str, video: &str, 总帧: usize, fps: f32) -> Option<(f64, bool)> {
    if std::env::var_os("ZT_NOFLOORCACHE").is_none() {
        if let Some(v) = 读解码地板(video) {
            return Some((v, false));
        }
    }
    let fps_out = 测解码地板(ffmpeg, video, 总帧, fps)?;
    if std::env::var_os("ZT_NOFLOORCACHE").is_none() {
        地板缓存_写(video, fps_out);
    }
    Some((fps_out, true))
}

pub fn probe_帧数率(ffmpeg: &str, video: &str) -> Option<(usize, f32)> {
    let 免缓存 = std::env::var_os("ZT_NOPROBECACHE").is_some();
    if !免缓存 {
        if let Some((n, fps)) = probe缓存_读(video) {

            if fps > 1.0 {
                if std::env::var_os("ZT_TIMELINE").is_some() {
                    eprintln!("[时间线] 探测帧数: 命中磁盘缓存 → {n} 帧 @ {fps:.3}fps");
                }
                return Some((n, fps));
            }
        }
    }
    let t起 = Instant::now();
    let 果 = probe_frames_裸(ffmpeg, video);
    if std::env::var_os("ZT_TIMELINE").is_some() {
        match &果 {
            Some((n, f)) => eprintln!(
                "[时间线] 探测帧数: spawn {:.3}s → {n} 帧 @ {f:.3}fps（未命中缓存）",
                t起.elapsed().as_secs_f64()
            ),
            None => eprintln!(
                "[时间线] 探测帧数: spawn {:.3}s → 失败",
                t起.elapsed().as_secs_f64()
            ),
        }
    }
    if let (Some((n, f)), false) = (果, 免缓存) {
        probe缓存_写(video, n, f);
    }
    果
}

fn probe_frames_裸(ffmpeg: &str, video: &str) -> Option<(usize, f32)> {
    let out = Command::new(ffmpeg)
        .args(["-hide_banner", "-nostdin", "-i", video])
        .output()
        .ok()?;
    let s = String::from_utf8_lossy(&out.stderr);

    let 秒 = s.lines().find_map(|l| {
        let l = l.trim();
        let t = l.split_once("Duration:")?.1.trim();
        let t = t.split(',').next()?.trim();
        let mut it = t.split(':');
        let h: f64 = it.next()?.trim().parse().ok()?;
        let m: f64 = it.next()?.trim().parse().ok()?;
        let sec: f64 = it.next()?.trim().parse().ok()?;
        Some(h * 3600.0 + m * 60.0 + sec)
    })?;

    let fps = s.lines().find_map(|l| {
        let l = l.trim();
        if !l.starts_with("Stream #") || !l.contains("Video:") {
            return None;
        }
        let i = l.find(" fps")?;
        l[..i]
            .split([' ', ','])
            .filter(|t| !t.is_empty())
            .next_back()?
            .parse::<f64>()
            .ok()
    })?;

    if 秒 > 0.0 && fps > 0.0 {
        Some(((秒 * fps).round() as usize, fps as f32))
    } else {
        None
    }
}

#[derive(Clone, Debug)]
pub struct 源视频 {

    pub 编码: Option<String>,

    pub 码率_kbps: Option<u32>,

    pub 位深: u8,

    pub 宽: u32,

    pub 高: u32,
}

impl Default for 源视频 {
    fn default() -> Self {
        Self {
            编码: None,
            码率_kbps: None,
            位深: 8,
            宽: 0,
            高: 0,
        }
    }
}

fn 从视频行取像素格式(行: &str) -> Option<String> {
    let 尾 = 行.split_once("Video:").map(|(_, t)| t)?;
    尾.split(',')
        .nth(1)
        .map(|t| t.trim().split('(').next().unwrap_or("").trim().to_owned())
}

fn 像素格式位深(名: &str) -> u8 {
    const 后缀表: &[(&str, u8)] = &[
        ("10le", 10),
        ("10be", 10),
        ("12le", 12),
        ("12be", 12),
        ("14le", 14),
        ("14be", 14),
        ("16le", 16),
        ("16be", 16),
        ("48le", 48),
        ("48be", 48),
        ("64le", 64),
        ("64be", 64),
    ];
    for (尾, 深) in 后缀表 {
        if 名.ends_with(尾) {
            return *深;
        }
    }
    8
}

pub fn probe_source_video(ffmpeg: &str, video: &str) -> 源视频 {
    let mut 信息 = 源视频::default();

    let out = match Command::new(ffmpeg)
        .args(["-hide_banner", "-nostdin", "-i", video])
        .output()
    {
        Ok(o) => o,
        Err(_) => return 信息,
    };
    let s = String::from_utf8_lossy(&out.stderr);

    let Some(行) = s
        .lines()
        .map(str::trim)
        .find(|l| l.starts_with("Stream #") && l.contains("Video:"))
    else {
        return 信息;
    };

    if let Some(尾) = 行.split_once("Video:").map(|(_, t)| t) {
        信息.编码 = 尾
            .split([' ', ','])
            .find(|t| !t.is_empty())
            .map(|t| t.to_owned());
    }

    信息.位深 = 从视频行取像素格式(行)
        .map(|px| 像素格式位深(&px))
        .unwrap_or(8);

    if let Some(尾) = 行.split_once("Video:").map(|(_, t)| t) {
        for seg in 尾.split(',') {
            let seg = seg.trim();
            let Some((a, b)) = seg.split_once('x') else {
                continue;
            };
            let w = a.trim().parse::<u32>().ok();

            let h = b
                .trim()
                .split_whitespace()
                .next()
                .and_then(|t| t.parse::<u32>().ok());
            if let (Some(w), Some(h)) = (w, h) {
                if (16..=100_000).contains(&w) && (16..=100_000).contains(&h) {
                    信息.宽 = w;
                    信息.高 = h;
                    break;
                }
            }
        }
    }

    if let Some(i) = 行.find(" kb/s") {
        信息.码率_kbps = 行[..i]
            .split([' ', ','])
            .filter(|t| !t.is_empty())
            .next_back()
            .and_then(|t| t.parse::<u32>().ok());
    }

    信息
}

pub fn probe_source_audio(ffmpeg: &str, video: &str) -> Option<String> {
    let out = Command::new(ffmpeg)
        .args(["-hide_banner", "-nostdin", "-i", video])
        .output()
        .ok()?;
    let s = String::from_utf8_lossy(&out.stderr);
    let 行 = s
        .lines()
        .map(str::trim)
        .find(|l| l.starts_with("Stream #") && l.contains("Audio:"))?;
    let 尾 = 行.split_once("Audio:").map(|(_, t)| t)?;
    尾.split([' ', ','])
        .find(|t| !t.is_empty())
        .map(|t| t.to_owned())
}

fn spawn(ffmpeg: &str, video: &str, vf: &str, 解码参数: &[String]) -> Result<Child, String> {
    let mut cmd = Command::new(ffmpeg);
    cmd.args(["-hide_banner", "-loglevel", "error", "-nostdin"])
        .args(解码参数)
        .args(["-i", video])
        .args(["-vf", vf])
        .args(["-f", "rawvideo", "-pix_fmt", "gray", "-"])
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    if std::env::var_os("ZT_SEGDIAG").is_some() {
        eprintln!("[SPAWN] {} {:?}", ffmpeg, cmd.get_args().collect::<Vec<_>>());
    }
    cmd.spawn()
        .map_err(|e| format!("启动 ffmpeg 失败（{}）：{e}", ffmpeg))
}

fn spawn_段(
    ffmpeg: &str,
    video: &str,
    vf: &str,
    解码参数前: &[String],
    取帧数: usize,
) -> Result<Child, String> {

    let 诊断 = std::env::var_os("ZT_TIMELINE").is_some();
    let mut cmd = Command::new(ffmpeg);
    if 诊断 {
        cmd.args(["-hide_banner", "-loglevel", "info", "-nostats", "-benchmark", "-nostdin"]);
    } else {
        cmd.args(["-hide_banner", "-loglevel", "error", "-nostdin"]);
    }
    cmd.args(解码参数前)
        .args(["-i", video, "-frames:v", &取帧数.to_string()])
        .args(["-vf", vf])
        .args(["-f", "rawvideo", "-pix_fmt", "gray", "-"])
        .stdout(Stdio::piped())
        .stderr(if 诊断 { Stdio::piped() } else { Stdio::null() });
    if std::env::var_os("ZT_SEGDIAG").is_some() {
        eprintln!("[SPAWN] {} {:?}", ffmpeg, cmd.get_args().collect::<Vec<_>>());
    }
    cmd.spawn()
        .map_err(|e| format!("启动 ffmpeg 失败（{}）：{e}", ffmpeg))
}

fn progress(done: usize, total: Option<usize>, lo: f32, hi: f32) -> f32 {
    let r = match total {
        Some(t) if t > 0 => (done as f32 / t as f32).min(1.0),
        _ => (done as f32 / 4000.0).min(1.0),
    };
    lo + (hi - lo) * r
}

fn 写进度(g: &mut Shared, n: usize, total: Option<usize>, lo: f32, hi: f32, 槽: usize) {
    if g.并行中 {
        let 原始 = match total {
            Some(t) if t > 0 => (n as f32 / t as f32).min(1.0),
            _ => (n as f32 / 4000.0).min(1.0),
        };
        g.并行进度[槽] = 原始;
        g.progress = (g.并行进度[0] + g.并行进度[1]) * 0.5 * 0.99;
    } else {
        g.progress = progress(n, total, lo, hi);
    }
}

pub const 未知帧差: f32 = 255.0;

pub struct 跳帧器 {

    pub skip: usize,

    跳过剩余: usize,

    pub 待补: Vec<usize>,

    pub 已读: usize,
}

impl 跳帧器 {
    pub fn new(skip: usize) -> Self {
        Self {
            skip,
            跳过剩余: 0,
            待补: Vec::new(),
            已读: 0,
        }
    }

    #[must_use]
    pub fn 喂入数据(&mut self) -> bool {
        let i = self.已读;
        self.已读 += 1;
        if i == 0 {
            return true;
        }
        if self.跳过剩余 > 0 {
            self.跳过剩余 -= 1;
            self.待补.push(i);
            return false;
        }

        self.跳过剩余 = self.skip;
        true
    }

    pub fn 取走待补(&mut self) -> Vec<usize> {
        std::mem::take(&mut self.待补)
    }
}

#[derive(Clone)]
pub struct 帧号闸门 {

    内: Arc<(Mutex<usize>, Condvar)>,

    结束: Arc<AtomicBool>,
}

impl Default for 帧号闸门 {
    fn default() -> Self {
        Self::new()
    }
}

impl 帧号闸门 {
    pub fn new() -> Self {
        Self {
            内: Arc::new((Mutex::new(0), Condvar::new())),
            结束: Arc::new(AtomicBool::new(false)),
        }
    }

    pub fn 发布消息(&self, 帧号: usize) {
        let (锁, cv) = &*self.内;
        let mut 已 = 锁.lock().unwrap_or_else(|e| e.into_inner());
        if 帧号 > *已 {
            *已 = 帧号;
        }
        cv.notify_all();
    }

    pub fn 收尾统计(&self) {
        self.结束.store(true, Ordering::Release);
        let (_, cv) = &*self.内;
        cv.notify_all();
    }

    pub fn 等第i帧(&self, i: usize) -> bool {
        if self.结束.load(Ordering::Acquire) {
            return false;
        }
        let (锁, cv) = &*self.内;
        let mut 已 = 锁.lock().unwrap_or_else(|e| e.into_inner());
        while *已 < i {
            if self.结束.load(Ordering::Acquire) {
                return false;
            }
            let (g, r) = cv
                .wait_timeout(已, std::time::Duration::from_millis(200))
                .unwrap_or_else(|e| e.into_inner());
            已 = g;

            if r.timed_out() && self.结束.load(Ordering::Acquire) {
                return false;
            }
        }
        true
    }
}

fn 计算帧差(a: &[u8], b: &[u8]) -> f32 {
    let mut acc = 0u32;
    for k in 0..a.len() {
        acc += (a[k] as i32 - b[k] as i32).unsigned_abs();
    }
    acc as f32 / a.len() as f32
}

#[derive(Clone, Copy)]
pub struct 跳帧参 {

    pub 窗口: usize,
    pub 判据: crate::domain::analysis::跳帧判据,

    pub 子步长: usize,

    pub 冻结阈值: f32,
}

impl 跳帧参 {

    pub fn 继承未分析(self) -> bool {
        matches!(self.判据, crate::domain::analysis::跳帧判据::状态窗口)
    }
}

pub fn 要回补(
    判据: crate::domain::analysis::跳帧判据,
    上一状态: Option<bool>,
    本状态: bool,
) -> bool {
    match 判据 {

        crate::domain::analysis::跳帧判据::定长 => 本状态,

        crate::domain::analysis::跳帧判据::状态窗口 => 上一状态 != Some(本状态),
    }
}

pub fn scan_small(
    共享状态: &Arc<Mutex<Shared>>,
    ffmpeg: &str,
    video: &str,
    total: Option<usize>,
    diffs: &mut Vec<f32>,
    跳: 跳帧参,
    已分析掩码: &mut Vec<bool>,
    解码参数: &[String],

    滤镜: &str,
    闸门: Option<&帧号闸门>,

    共享掩码: Option<&Arc<Mutex<Vec<bool>>>>,
) {
    let skip = 跳.窗口;
    let 步长 = 跳.子步长.max(1);
    let 冻结阈值 = 跳.冻结阈值;
    let mut child = match spawn(ffmpeg, video, 滤镜, 解码参数) {
        Ok(c) => c,
        Err(e) => {
            日志::记("Error-Data-002", e);
            return;
        }
    };
    let Some(stdout) = child.stdout.take() else {
        日志::记("Error-Data-001", "");
        return;
    };
    let mut r = BufReader::with_capacity(1 << 20, stdout);
    let mut buf = vec![0u8; PX];

    let 环容 = skip + 2;
    let mut 环: Vec<(usize, Vec<u8>)> = Vec::with_capacity(环容);

    let mut 时钟 = 跳帧器::new(skip);

    let mut 基准: Option<(usize, Vec<u8>)> = None;

    let mut 上一状态: Option<bool> = None;

    let mut 基准差: f32 = 0.0;

    let mut 差: Vec<f32> = Vec::new();

    let mut 掩码: Vec<bool> = Vec::new();
    let mut 读计数: usize = 0;

    while r.read_exact(&mut buf).is_ok() {
        let i = 读计数;
        读计数 += 1;
        环.push((i, buf.clone()));
        if 环.len() > 环容 {
            环.remove(0);
        }

        if 时钟.喂入数据() {

            let d = match &基准 {

                None => 0.0,
                Some((_, px)) => 计算帧差(&buf, px),
            };
            差.push(d);
            掩码.push(true);
            基准 = Some((i, buf.clone()));

            let 本状态 = d < 冻结阈值;
            let 中间 = 时钟.取走待补();

            let 上一差 = 基准差;

            let 要查 = 要回补(跳.判据, 上一状态, 本状态);
            上一状态 = Some(本状态);

            if 要查 {

                let 找 = |k: usize| 环.iter().find(|(kk, _)| *kk == k).map(|(_, p)| p);
                for (位置, j) in 中间.iter().enumerate() {
                    let j = *j;
                    if 位置 % 步长 == 0 {

                        if let (Some(a), Some(b)) = (找(j), 找(j.wrapping_sub(1))) {
                            差[j] = 计算帧差(a, b);
                            掩码[j] = true;
                        }
                    } else if 跳.继承未分析() {
                        差[j] = 上一差;
                    }
                }
            } else if 跳.继承未分析() {

                for j in &中间 {
                    差[*j] = 上一差;
                }
            }

            基准差 = d;
        } else {

            差.push(未知帧差);
            掩码.push(false);
        }

        let n = 差.len();

        if let Some(共) = 共享掩码 {
            let mut g = 共.lock().unwrap_or_else(|e| e.into_inner());
            if g.len() < 掩码.len() {
                g.resize(掩码.len(), false);
            }

            g[..掩码.len()].copy_from_slice(&掩码[..]);
        }

        if let Some(g) = 闸门 {
            if n >= 1 {
                g.发布消息(n - 1);
            }
        }
        if let Ok(mut g) = 共享状态.lock() {
            g.tick += 1;
            写进度(&mut g, n, total, 0.0, 0.5, 0);
            if n % 30 == 0 {

                if !g.并行中 {
                    g.stage = crate::domain::log_text::阶段_帧差(n, total);
                }
                g.preview = Some(PreviewFrame {
                    w: PROC_W,
                    h: PROC_H,

                    rgb: buf.iter().flat_map(|g| [*g, *g, *g]).collect(),
                    seq: g.tick,
                    frame: n.saturating_sub(1),
                });
            }
        }
    }
    let _ = child.wait();

    if let Some(g) = 闸门 {
        g.收尾统计();
    }
    diffs.clear();
    diffs.extend(差);
    已分析掩码.clear();
    已分析掩码.extend(掩码);
}

pub const 合并帧字节: usize = 400 * 375;

pub fn vf_合并() -> String {

    "split[a][b];\
     [a]format=yuv420p,scale=400:225:flags=area+accurate_rnd,format=gray[a1];\
     [b]format=yuv420p,crop=iw*0.1875:ih*0.13889:iw*0.8125:0,scale=360:150:flags=bilinear,format=gray[b1];\
     [b1]pad=400:150:0:0[b2];\
     [a1][b2]vstack"
        .to_string()
}

#[inline]
fn 拆_hud(帧: &[u8], dst: &mut [u8]) {
    debug_assert_eq!(帧.len(), 合并帧字节);
    debug_assert_eq!(dst.len(), HUD_BYTES);
    let 下半起 = PX;
    for r in 0..150 {
        let 起 = 下半起 + r * 400;
        dst[r * 360..(r + 1) * 360].copy_from_slice(&帧[起..起 + 360]);
    }
}

fn 填充进度槽(槽: &mut Vec<Option<HudState>>, j: usize, h: HudState) {
    if 槽.len() <= j {
        槽.resize(j + 1, None);
    }
    槽[j] = Some(h);
}

#[derive(Default)]
pub struct 合并产物 {

    pub diff: Vec<f32>,

    pub 掩码: Vec<bool>,

    pub hud: Vec<HudState>,

    pub 签名: Vec<u8>,

    pub 读秒: f64,

    pub 算秒: f64,

    pub 差秒: f64,

    pub 拆秒: f64,

    pub ncc秒: f64,
    pub ncc次: usize,

    pub 池等秒: f64,

    pub 池尾秒: f64,

    pub 帧数: usize,
}

pub fn scan_合并(
    共享状态: &Arc<Mutex<Shared>>,
    ffmpeg: &str,
    video: &str,
    total: Option<usize>,
    跳: 跳帧参,
    要hud: bool,
    det: Option<&Detector>,
    ncc档: crate::domain::hud::计算硬件,
    池线程: usize,
    解码参数: &[String],
    继承: bool,
    out: &mut 合并产物,
) {
    let skip = 跳.窗口;
    let 步长 = 跳.子步长.max(1);
    let 冻结阈值 = 跳.冻结阈值;

    let 要hud = 要hud && det.is_some();

    let 池化 = 要hud && 池线程 >= 2;

    let 合并vf = vf_合并();
    let mut child = match spawn(ffmpeg, video, &合并vf, 解码参数) {
        Ok(c) => c,
        Err(e) => {
            日志::记("Error-Data-002", e);
            return;
        }
    };
    let Some(stdout) = child.stdout.take() else {
        日志::记("Error-Data-001", "");
        return;
    };
    let mut r = BufReader::with_capacity(1 << 20, stdout);
    let mut buf = vec![0u8; 合并帧字节];

    let 环容 = skip + 2;
    let mut 环: Vec<(usize, Vec<u8>)> = Vec::with_capacity(环容);
    let mut 时钟 = 跳帧器::new(skip);
    let mut 基准: Option<(usize, Vec<u8>)> = None;
    let mut 上一状态: Option<bool> = None;
    let mut 基准差: f32 = 0.0;
    let mut 差: Vec<f32> = Vec::new();
    let mut 掩码: Vec<bool> = Vec::new();
    let mut 读计数: usize = 0;

    let mut 帧哈希: Vec<u32> = Vec::with_capacity(total.unwrap_or(4096));

    let mut 签名v: Vec<u8> = Vec::with_capacity(total.unwrap_or(4096) * 签名字节);

    let 延迟 = skip + 2;
    let mut p2队列: VecDeque<(usize, Vec<u8>)> = VecDeque::new();

    let mut 槽: Vec<Option<HudState>> = Vec::new();
    let mut 读秒 = 0.0f64;
    let mut 算秒 = 0.0f64;

    let mut 差秒 = 0.0f64;
    let mut 拆秒 = 0.0f64;
    let mut ncc秒 = 0.0f64;
    let mut ncc次 = 0usize;
    let mut 池等秒 = 0.0f64;
    let mut 池尾秒 = 0.0f64;
    let mut 池尾起点: Option<Instant> = None;
    let mut ncc纳秒: Option<Arc<AtomicU64>> = None;
    let mut rx果: Option<std::sync::mpsc::Receiver<(usize, HudState)>> = None;

    let mut tx任务: Option<std::sync::mpsc::SyncSender<(usize, Vec<u8>)>> = None;
    let mut tx果: Option<std::sync::mpsc::Sender<(usize, HudState)>> = None;
    let mut rx任务: Option<Arc<Mutex<std::sync::mpsc::Receiver<(usize, Vec<u8>)>>>> = None;
    if 池化 {
        use std::sync::mpsc::{channel, sync_channel};
        let (t, r2) = sync_channel::<(usize, Vec<u8>)>(256);
        let (t2, r3) = channel::<(usize, HudState)>();
        tx任务 = Some(t);
        rx任务 = Some(Arc::new(Mutex::new(r2)));
        tx果 = Some(t2);
        rx果 = Some(r3);
        ncc纳秒 = Some(Arc::new(AtomicU64::new(0)));
    }

    std::thread::scope(|s| {
        if 池化 {
            for _ in 0..池线程 {
                let (Some(rx池), Some(tx果池), Some(ncc纳秒池)) =
                    (rx任务.as_ref(), tx果.as_ref(), ncc纳秒.as_ref())
                else {

                    continue;
                };
                let rx任务 = Arc::clone(rx池);
                let tx果 = tx果池.clone();
                let ncc纳秒 = Arc::clone(ncc纳秒池);
                s.spawn(move || {
                    let det = match Detector::载入检测器(ncc档) {
                        Ok(d) => d,
                        Err(e) => {
                            日志::记("Warn-Data-010", format!("NCC 工作池载入失败（该 worker 退出）：{e}"));
                            return;
                        }
                    };
                    loop {
                        let 活 = rx任务.lock().unwrap_or_else(|e| e.into_inner()).recv();
                        let Ok((j, p2d)) = 活 else { break };
                        let t = Instant::now();
                        let h = det.detect(&p2d, 360, 150);
                        ncc纳秒.fetch_add(t.elapsed().as_nanos() as u64, Ordering::Relaxed);
                        if tx果.send((j, h)).is_err() {
                            break;
                        }
                    }
                });
            }
        }

        drop(tx果.take());

        loop {
            let t读 = Instant::now();
            if r.read_exact(&mut buf).is_err() {
                break;
            }
            读秒 += t读.elapsed().as_secs_f64();
            let t算 = Instant::now();
            let i = 读计数;
            读计数 += 1;
            帧哈希.push(采样哈希(&buf));
            采样签名(&buf[..PX], &mut 签名v);

            let t差 = Instant::now();
            环.push((i, buf[..PX].to_vec()));
            if 环.len() > 环容 {
                环.remove(0);
            }
            if 时钟.喂入数据() {
                let d = match &基准 {
                    None => 0.0,
                    Some((_, px)) => 计算帧差(&buf[..PX], px),
                };
                差.push(d);
                掩码.push(true);
                基准 = Some((i, buf[..PX].to_vec()));
                let 本状态 = d < 冻结阈值;
                let 中间 = 时钟.取走待补();
                let 上一差 = 基准差;
                let 要查 = 要回补(跳.判据, 上一状态, 本状态);
                上一状态 = Some(本状态);
                if 要查 {
                    let 找 = |k: usize| 环.iter().find(|(kk, _)| *kk == k).map(|(_, p)| p);
                    for (位置, j) in 中间.iter().enumerate() {
                        let j = *j;
                        if 位置 % 步长 == 0 {
                            if let (Some(a), Some(b)) = (找(j), 找(j.wrapping_sub(1))) {
                                差[j] = 计算帧差(a, b);
                                掩码[j] = true;
                            }
                        } else if 跳.继承未分析() {
                            差[j] = 上一差;
                        }
                    }
                } else if 跳.继承未分析() {
                    for j in &中间 {
                        差[*j] = 上一差;
                    }
                }
                基准差 = d;
            } else {
                差.push(未知帧差);
                掩码.push(false);
            }
            差秒 += t差.elapsed().as_secs_f64();

            if 要hud {
                let t拆 = Instant::now();
                let mut p2 = vec![0u8; HUD_BYTES];
                拆_hud(&buf, &mut p2);
                p2队列.push_back((i, p2));
                拆秒 += t拆.elapsed().as_secs_f64();
                while p2队列.front().map_or(false, |(j, _)| *j + 延迟 <= i) {
                    if let Some((j, p2d)) = p2队列.pop_front() {
                        let 要算 = 掩码.get(j).copied().unwrap_or(false);
                        if 要算 {
                            if let Some(tx) = &tx任务 {

                                let t发 = Instant::now();
                                let _ = tx.send((j, p2d));
                                池等秒 += t发.elapsed().as_secs_f64();
                                ncc次 += 1;
                            } else if let Some(det) = det {
                                let t检 = Instant::now();
                                let h = det.detect(&p2d, 360, 150);
                                ncc秒 += t检.elapsed().as_secs_f64();
                                ncc次 += 1;
                                填充进度槽(&mut 槽, j, h);
                            }
                        }
                    }
                }
            }

            let n = 差.len();
            if let Ok(mut g) = 共享状态.lock() {
                g.tick += 1;
                写进度(&mut g, n, total, 0.0, 1.0, 0);
                if n % 30 == 0 {
                    g.stage = crate::domain::log_text::阶段_合并分析(n, total);
                    g.preview = Some(PreviewFrame {
                        w: PROC_W,
                        h: PROC_H,
                        rgb: buf[..PX].iter().flat_map(|g| [*g, *g, *g]).collect(),
                        seq: g.tick,
                        frame: n.saturating_sub(1),
                    });
                }
            }
            算秒 += t算.elapsed().as_secs_f64();
        }

        if 要hud {
            while let Some((j, p2d)) = p2队列.pop_front() {
                let 要算 = 掩码.get(j).copied().unwrap_or(false);
                if 要算 {
                    if let Some(tx) = &tx任务 {
                        let t发 = Instant::now();
                        let _ = tx.send((j, p2d));
                        池等秒 += t发.elapsed().as_secs_f64();
                        ncc次 += 1;
                    } else if let Some(det) = det {
                        let t检 = Instant::now();
                        let h = det.detect(&p2d, 360, 150);
                        ncc秒 += t检.elapsed().as_secs_f64();
                        ncc次 += 1;
                        填充进度槽(&mut 槽, j, h);
                    }
                }
            }
        }

        drop(tx任务.take());
        if 池化 {
            池尾起点 = Some(Instant::now());
        }
    });

    if let Some(rx) = rx果.take() {
        for (j, h) in rx {
            填充进度槽(&mut 槽, j, h);
        }
    }
    if let Some(ns) = &ncc纳秒 {

        ncc秒 = ns.load(Ordering::Relaxed) as f64 / 1e9;
    }
    if let Some(t) = 池尾起点 {
        池尾秒 = t.elapsed().as_secs_f64();
    }

    let mut hud: Vec<HudState> = Vec::new();
    if 要hud {
        hud.reserve(读计数);
        let mut 上次 = HudState::default();
        for i in 0..读计数 {
            match 槽.get_mut(i).and_then(|o| o.take()) {
                Some(h) => {
                    上次 = h;
                    hud.push(h);
                }
                None if 继承 => hud.push(上次),
                None => hud.push(HudState::default()),
            }
        }
    }

    let _ = child.wait();

    let 表长 = 帧哈希.len();
    if let Ok(mut g) = 共享状态.lock() {
        g.帧哈希表 = 帧哈希;
    }
    if 表长 > 0 {
        日志::记("Info-Data-022", crate::domain::log_text::拼装日志_帧哈希表(表长));
    }
    日志::记("Info-Data-022", crate::domain::log_text::拼装日志_耗时分解("合并链", 读秒, 算秒, 读计数));
    out.diff = 差;
    out.掩码 = 掩码;
    out.hud = hud;
    out.签名 = 签名v;
    out.读秒 = 读秒;
    out.算秒 = 算秒;
    out.差秒 = 差秒;
    out.拆秒 = 拆秒;
    out.ncc秒 = ncc秒;
    out.ncc次 = ncc次;
    out.池等秒 = 池等秒;
    out.池尾秒 = 池尾秒;
    out.帧数 = 读计数;
}

impl Default for 锚通道 {
    fn default() -> Self {
        Self::new()
    }
}

impl 锚通道 {
    pub fn new() -> Self {
        Self {
            槽: Mutex::new(None),
            变: Condvar::new(),
        }
    }

    pub fn 发布消息(&self, 锚: (Vec<u8>, Vec<u8>)) {
        let mut g = self.槽.lock().unwrap_or_else(|e| e.into_inner());
        if g.is_none() {
            *g = Some(Ok(锚));
        }
        self.变.notify_all();
    }

    pub fn 发布失败(&self, 因: String) {
        let mut g = self.槽.lock().unwrap_or_else(|e| e.into_inner());
        if g.is_none() {
            *g = Some(Err(因));
        }
        self.变.notify_all();
    }

    pub fn 等待完成(&self, 超时: std::time::Duration) -> Result<(Vec<u8>, Vec<u8>), String> {
        let 起 = Instant::now();
        let mut g = self.槽.lock().unwrap_or_else(|e| e.into_inner());
        loop {
            if let Some(v) = g.take() {
                return v;
            }
            let 剩 = 超时.saturating_sub(起.elapsed());
            if 剩.is_zero() {
                return Err("等待上游锚超时".into());
            }
            let (g2, _) = self
                .变
                .wait_timeout(g, 剩)
                .unwrap_or_else(|e| e.into_inner());
            g = g2;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::segment::*;
    use crate::domain::analysis::跳帧判据::{定长, 状态窗口};

    #[test]
    fn 位深解析_常见像素格式不误报() {

        for px in [
            "yuv420p",
            "yuvj420p",
            "nv12",
            "nv16",
            "nv24",
            "yuv422p",
            "bgr0",
            "argb",
        ] {
            assert_eq!(像素格式位深(px), 8, "{px} 不应被判成高位深");
        }

        assert_eq!(像素格式位深("yuv420p10le"), 10);
        assert_eq!(像素格式位深("p010le"), 10);
        assert_eq!(像素格式位深("gray10be"), 10);
        assert_eq!(像素格式位深("yuv422p12le"), 12);
        assert_eq!(像素格式位深("gbrp16le"), 16);
        assert_eq!(像素格式位深("x2rgb10le"), 10);
        assert_eq!(像素格式位深("rgb48le"), 48);
    }

    #[test]
    fn 位深解析_从视频行取像素格式() {
        let 行 = "Stream #0:0(und): Video: h264 (High 10) (avc1 / 0x31637661), yuv420p10le(tv, bt709), 1920x1080 [SAR 1:1 DAR 16:9], 5968 kb/s, 30 fps, 30 tbr, 1k tbn";
        assert_eq!(从视频行取像素格式(行).as_deref(), Some("yuv420p10le"));

        let 行8 = "Stream #0:0: Video: h264 (High) (avc1 / 0x31637661), yuv420p, 1920x1080, 2000 kb/s, 30 fps";
        assert_eq!(从视频行取像素格式(行8).as_deref(), Some("yuv420p"));

        let 行hevc = "Stream #0:0: Video: hevc (Main 10) (hev1 / 0x31657668), yuv420p10le(tv, progressive), 320x240, 30 fps";
        assert_eq!(从视频行取像素格式(行hevc).as_deref(), Some("yuv420p10le"));
    }

    #[test]
    fn 重放与在线状态机等价() {

        let mut 帧们: Vec<Vec<u8>> = Vec::new();
        let 尺寸 = 16usize;
        let mut 值 = vec![100u8; 尺寸];
        for i in 0..120usize {
            let 模式 = i / 20;
            match 模式 {
                0 => {}
                1 => 值.iter_mut().for_each(|v| *v = v.wrapping_add(1)),
                2 => {}
                3 => {
                    let mut x = i as u64 * 2654435761;
                    for v in 值.iter_mut() {
                        x = x.wrapping_mul(6364136223846793005).wrapping_add(1);
                        *v = (*v).wrapping_add((x >> 60) as u8 % 2);
                    }
                }
                4 => { if i == 100 { 值.iter_mut().for_each(|v| *v = 250); } }
                _ => {}
            }
            帧们.push(值.clone());
        }
        let 跳 = 跳帧参 {
            窗口: 2,
            判据: 状态窗口,
            子步长: 1,
            冻结阈值: 0.05,
        };

        let 参考 = |帧们: &[Vec<u8>]| -> (Vec<f32>, Vec<bool>) {
            let skip = 跳.窗口;
            let 环容 = skip + 2;
            let mut 环: Vec<(usize, Vec<u8>)> = Vec::new();
            let mut 时钟 = 跳帧器::new(skip);
            let mut 基准: Option<(usize, Vec<u8>)> = None;
            let mut 上一状态: Option<bool> = None;
            let mut 基准差: f32 = 0.0;
            let mut 差: Vec<f32> = Vec::new();
            let mut 掩码: Vec<bool> = Vec::new();
            for (i, buf) in 帧们.iter().enumerate() {
                环.push((i, buf.clone()));
                if 环.len() > 环容 {
                    环.remove(0);
                }
                if 时钟.喂入数据() {
                    let d = match &基准 {
                        None => 0.0,
                        Some((_, px)) => 计算帧差(buf, px),
                    };
                    差.push(d);
                    掩码.push(true);
                    基准 = Some((i, buf.clone()));
                    let 本状态 = d < 跳.冻结阈值;
                    let 中间 = 时钟.取走待补();
                    let 上一差 = 基准差;
                    let 要查 = 要回补(跳.判据, 上一状态, 本状态);
                    上一状态 = Some(本状态);
                    if 要查 {
                        let 找 =
                            |k: usize| 环.iter().find(|(kk, _)| *kk == k).map(|(_, p)| p);
                        for (位置, j) in 中间.iter().enumerate() {
                            let j = *j;
                            if 位置 % 跳.子步长.max(1) == 0 {
                                if let (Some(a), Some(b)) = (找(j), 找(j.wrapping_sub(1))) {
                                    差[j] = 计算帧差(a, b);
                                    掩码[j] = true;
                                }
                            } else if 跳.继承未分析() {
                                差[j] = 上一差;
                            }
                        }
                    } else if 跳.继承未分析() {
                        for j in &中间 {
                            差[*j] = 上一差;
                        }
                    }
                    基准差 = d;
                } else {
                    差.push(未知帧差);
                    掩码.push(false);
                }
            }
            (差, 掩码)
        };

        let 预先计算匹配 = |帧们: &[Vec<u8>], 周期: usize| -> (Vec<f32>, Vec<f32>) {
            let mut d1 = Vec::new();
            let mut d周期 = Vec::new();
            for (p, f) in 帧们.iter().enumerate() {
                d1.push(if p >= 1 { 计算帧差(f, &帧们[p - 1]) } else { 0.0 });
                d周期.push(if p >= 周期 {
                    计算帧差(f, &帧们[p - 周期])
                } else {
                    0.0
                });
            }
            (d1, d周期)
        };

        let (参考差, 参考掩码) = 参考(&帧们);
        let (d1, d周期) = 预先计算匹配(&帧们, 跳.窗口 + 1);

        let (重放差, 重放掩码) = 重放状态机(帧们.len(), 0, &d1, &d周期, 跳);
        assert_eq!(参考掩码, 重放掩码, "掩码必须逐位一致");
        assert_eq!(参考差.len(), 重放差.len());
        for (i, (a, b)) in 参考差.iter().zip(重放差.iter()).enumerate() {
            assert_eq!(
                a.to_bits(),
                b.to_bits(),
                "帧 {i}: 参考 {a} vs 重放 {b}（必须 f32 位级一致）"
            );
        }

        assert!(参考掩码.iter().any(|m| !*m), "序列必须包含未分析帧");
        assert!(参考差.iter().any(|d| *d == 未知帧差), "必须出现 255 空洞");
        assert!(参考掩码.iter().filter(|m| **m).count() > 10, "采样帧太少");

        let mut 有回补 = false;
        for i in 2..帧们.len() {
            if 参考掩码[i] && 参考差[i] == 计算帧差(&帧们[i], &帧们[i - 1]) && 参考差[i] != 计算帧差(&帧们[i].clone(), &帧们[i].clone()) {
                有回补 = true;
                break;
            }
        }
        assert!(有回补, "序列必须触发回补分支");

        let (参考差2, 参考掩码2) = 参考(&帧们[2..]);
        let (重放差2, 重放掩码2) = 重放状态机(帧们.len() - 2, 2, &d1, &d周期, 跳);
        assert_eq!(参考掩码2, 重放掩码2, "d=2 掩码必须一致");
        for (i, (a, b)) in 参考差2.iter().zip(重放差2.iter()).enumerate() {
            assert_eq!(a.to_bits(), b.to_bits(), "d=2 帧 {i} 不一致：{a} vs {b}");
        }
    }

    #[test]
    fn 找锚抗噪声定位() {

        let mk = |seed: u8| -> Vec<u8> {
            (0..400 * 225)
                .map(|i| seed.wrapping_add((i % 251) as u8))
                .collect()
        };
        let 帧0 = mk(30);
        let 帧1 = mk(120);
        let 帧2 = mk(200);

        let 锚: Vec<u8> = 帧1
            .iter()
            .enumerate()
            .map(|(i, v)| (*v as i32 + ((i * 7 % 9) as i32 - 4)).clamp(0, 255) as u8)
            .collect();
        let 缓冲缩: Vec<Vec<f32>> = [&帧0, &帧1, &帧2]
            .iter()
            .map(|f| 取缩略图(f))
            .collect();
        let (pos, mad) = 寻找锚点(&取缩略图(&锚), &缓冲缩);
        assert_eq!(pos, 1, "锚应定位在帧 1（MAD {:.3}）", mad);
        assert!(mad < 2.0, "带噪声匹配的 MAD 应该很小，实际 {:.3}", mad);
    }

    #[test]
    fn 找锚对_静帧并列选成对位置() {

        let 锚1 = vec![10.0f32];
        let 锚2 = vec![20.0f32];
        let 缓冲: Vec<Vec<f32>> = vec![
            vec![20.0],
            vec![77.0],
            vec![20.0],
            vec![10.0],
            vec![77.0],
        ];

        assert_eq!(寻找锚点(&锚2, &缓冲).0, 0);
        assert_eq!(寻找锚点(&锚1, &缓冲).0, 3);

        let (j, m1, m2) = 寻找锚点对(&锚1, &锚2, &缓冲).unwrap();
        assert_eq!(j, 3, "联合搜索应选成对一致的位置");
        assert!(m1 < 1e-6 && m2 < 1e-6, "两锚 MAD 都应为 0：{m1}/{m2}");

        assert!(寻找锚点对(&锚1, &锚2, &缓冲[..1]).is_none());
    }

    #[test]
    fn 拆_hud按行剔掉pad() {
        let mut 帧 = vec![0u8; 合并帧字节];
        for b in 帧[..PX].iter_mut() {
            *b = 1;
        }
        for r in 0..150usize {
            let 起 = PX + r * 400;
            for c in 0..360 {
                帧[起 + c] = (r + 1) as u8;
            }
            for c in 360..400 {
                帧[起 + c] = 200;
            }
        }
        let mut dst = vec![0u8; HUD_BYTES];
        拆_hud(&帧, &mut dst);
        for r in 0..150usize {
            for c in 0..360 {
                assert_eq!(dst[r * 360 + c], (r + 1) as u8, "歪了：行{r} 列{c}");
            }
        }
        assert!(dst.iter().all(|&v| v != 200), "pad 数据漏进了 HUD 区");
    }

    #[test]
    fn 定长判据只看本帧状态() {
        assert!(要回补(定长, None, true), "本帧冻结 → 回补前面的帧");
        assert!(!要回补(定长, None, false), "本帧在动 → 不回补");

        assert!(!要回补(定长, Some(true), false));
        assert!(要回补(定长, Some(false), true), "左端在动、本帧冻结 → 回补");
    }

    #[test]
    fn 状态窗口判据看两端是否同态() {

        assert!(!要回补(状态窗口, Some(true), true));
        assert!(!要回补(状态窗口, Some(false), false));

        assert!(要回补(状态窗口, Some(true), false), "冻结 → 运动（暂停结束）");
        assert!(要回补(状态窗口, Some(false), true), "运动 → 冻结（暂停开始）");

        assert!(要回补(状态窗口, None, true));
        assert!(要回补(状态窗口, None, false));
    }

    #[test]
    fn 新旧判据是互补关系() {

        assert!(要回补(定长, Some(true), true));
        assert!(!要回补(状态窗口, Some(true), true));

        assert!(!要回补(定长, Some(true), false));
        assert!(要回补(状态窗口, Some(true), false));

        for 本 in [true, false] {
            assert_eq!(
                要回补(定长, Some(false), 本),
                要回补(状态窗口, Some(false), 本),
                "左端是运动时，两个判据的判断应当一致（本={本}）"
            );
        }
        assert!(要回补(定长, Some(false), true));
        assert!(!要回补(定长, Some(false), false));
    }

    #[test]
    fn 判断probe缓存行命中() {
        let 行 = "28432@23.98|123456|1791611249|D:\\v\\通用-1.mp4";
        assert_eq!(
            判断probe行命中(行, "D:\\v\\通用-1.mp4", 123456, 1791611249),
            Some((28432, 23.98))
        );
        let 老 = "28432|123456|1791611249|D:\\v\\通用-1.mp4";
        assert_eq!(
            判断probe行命中(老, "D:\\v\\通用-1.mp4", 123456, 1791611249),
            Some((28432, 0.0))
        );

        assert_eq!(判断probe行命中(行, "D:\\v\\通用-1.mp4", 1, 1791611249), None);
        assert_eq!(判断probe行命中(行, "D:\\v\\通用-1.mp4", 123456, 1), None);
        assert_eq!(判断probe行命中(行, "D:\\别的.mp4", 123456, 1791611249), None);

        assert_eq!(判断probe行命中("garbage", "x", 1, 1), None);
        assert_eq!(判断probe行命中("0@30|1|2|p", "p", 1, 2), None);
    }

    #[test]
    fn probe缓存合并覆盖同路径() {
        let 旧 = "111|2|3|A\n444|5|6|B\n坏行\n";
        let 新 = probe合并(旧, "999|8|7|A", "A");
        assert_eq!(新, vec!["444|5|6|B".to_owned(), "999|8|7|A".to_owned()]);
    }

    #[test]
    fn 判断地板缓存行命中() {
        let 行 = "3268.4|123456|1791611249|D:\\v\\通用-1.mp4";
        assert_eq!(
            判断地板行命中(行, "D:\\v\\通用-1.mp4", 123456, 1791611249),
            Some(3268.4)
        );

        assert_eq!(判断地板行命中(行, "D:\\v\\通用-1.mp4", 1, 1791611249), None);
        assert_eq!(判断地板行命中(行, "D:\\v\\通用-1.mp4", 123456, 1), None);
        assert_eq!(判断地板行命中(行, "D:\\别的.mp4", 123456, 1791611249), None);

        assert_eq!(判断地板行命中("0|1|2|p", "p", 1, 2), None);
        assert_eq!(判断地板行命中("-5|1|2|p", "p", 1, 2), None);
        assert_eq!(判断地板行命中("NaN|1|2|p", "p", 1, 2), None);
        assert_eq!(判断地板行命中("abc|1|2|p", "p", 1, 2), None);
    }

    #[test]
    fn v2_采样哈希() {
        let 帧 = vec![128u8; 合并帧字节];
        let h = 采样哈希(&帧);
        assert_eq!(采样哈希(&帧), h, "同输入必须同哈希");

        let mut 帧2 = 帧.clone();
        帧2[100] ^= 0xFF;
        assert_ne!(采样哈希(&帧2), h, "采样行内改动必须改变哈希");

        let mut 帧3 = 帧.clone();
        帧3[400 + 10] ^= 0xFF;
        assert_eq!(采样哈希(&帧3), h);

        assert_eq!(采样哈希(&帧[..100]), 1);
    }
}

pub use self::hud_scan::{取hud帧, scan_hud, scan_hud_池};
pub use self::segment::{scan_合并_段, 段扫描产物, 锚通道};
pub use self::signature::{
    采样哈希, 采样签名, 签名相邻差, 音频样本, 音频响度, 按帧响度, 响度底dB, 响度顶dB, 签名字节,
};
