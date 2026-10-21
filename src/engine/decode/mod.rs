//! ffmpeg 解码封装：探测、按帧流式读取、两遍扫描。
//!
//! ⚠️ 所有读取都走 `BufReader::read_exact` —— 管道 `read` 允许短读，
//! 若按缓冲区长度自行切帧，一次短读就会让之后所有帧整体错位（收到剪切过的图）。
//! 这个坑在 Python 探针里真实踩到过。

mod hud_scan;
mod segment;
mod signature;


use crate::log_codes as 码;

use crate::engine::{
    ffmpeg_setup, hud::Detector, hud::HudState, PreviewFrame, Shared, PROC_H, PROC_W, PX,
};
use std::collections::VecDeque;
use std::io::{BufReader, Read};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::Instant;

/// 第 1 遍用的滤镜链：整幅缩到分析尺度 + 灰度
///
/// ⚠️ `accurate_rnd` 别删（2026-10-15）：cat 默认 flags 下 vscale 会走 MMX 近似链
/// （yuv2yuvX 的 16bit 截断，7.1 x86/yuv2yuvX.asm），与 canvasgrab（GPU 精确数学）
/// 差 ±1 级像素——GPU 混合段与 CPU 段必须同语义，详见
/// `文档/a区残差全案告破-2026-10-15.md`。速度无代价（B58 实测微快 ~1%）。
pub const VF_SMALL: &str = "scale=400:225:flags=area+accurate_rnd,format=gray";

/// 第 2 遍用的滤镜链：只裁右上角 HUD 区（**原生分辨率**，缩了图标就认不出）。
/// 从 `hud::HUD_CROP` 推导，保证裁剪窗口与锚点坐标系永远一致。
pub fn vf_hud() -> String {
    // 与 [`vf_合并`] 同一套**比例裁剪**（1080p 标定点 / 1920×1080），再缩回 360×150：
    // 1440p 素材的按钮等比放大右移，固定像素裁不到（实测大按钮 0 帧）。
    // 缩放回固定尺寸 → 模板/锚点/`HUD_BYTES` 全部不用改。
    "crop=iw*0.1875:ih*0.13889:iw*0.8125:0,scale=360:150:flags=bilinear,format=gray".to_string()
}

/// 第 2 遍一帧的字节数（原生分辨率裁 360×150 灰度）。
/// 公开是因为并行探针要按这个尺寸切帧（见 `取hud帧`）。
pub const HUD_BYTES: usize = 360 * 150;

// ── ffmpeg 定位 ───────────────────────────────────────────
//
// 逻辑搬到 `ffmpeg_setup`：那边多了「按 API 能力核查」与「找不到就下载」。
// 这里保留一个同名薄封装，老的调用点（main.rs / app.rs / preview）一个字不用改。
pub fn resolve_ffmpeg(explicit: &str) -> Option<String> {
    ffmpeg_setup::找一个能用的(explicit)
}

// ── probe 结果的磁盘缓存 ───────────────────────────────────
//
// `probe_frames` 一次 = spawn 一个 ffmpeg（cat-ffmpeg 87.6MB，实测 ~0.4s），
// 只为了从 stderr 里读 Duration/fps。同一视频反复分析（GUI 开开关关、
// bench 多轮对照）每次都白付这笔钱 —— 存盘，第二次起 0 spawn。
//
// 键 = **(规范路径, 文件大小, mtime)**：文件被替换/改动会自动重探，
// 永不错用过期结果（与 `ffmpeg_setup` 的能力缓存同哲学；写失败静默）。
// 结果只取决于**文件自身**（Duration×fps 是媒体属性，与用哪个 ffmpeg 无关），
// 故不把 ffmpeg 纳入键 —— 换 ffmpeg 后旧缓存依然有效。
//
// 文件格式：一行一个条目 `帧数|大小|mtime|路径`（Windows 路径不含 `|`，分隔安全）。

/// probe 缓存文件名（与 `zanting-miao.ini` / `.cap.ini` 同目录）
#[allow(non_upper_case_globals)] // 中文常量名 + ascii 前缀，语义清晰优先于 lint
const probe缓存名: &str = "zanting-miao.probe.ini";

/// 视频文件指纹：规范路径 + 大小 + mtime 秒。拿不到（不存在/无元数据）→ None。
fn probe指纹(video: &str) -> Option<(String, u64, u64)> {
    let 路径 = std::fs::canonicalize(video).ok()?;
    let m = std::fs::metadata(&路径).ok()?;
    let t = m.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?;
    Some((路径.to_string_lossy().into_owned(), m.len(), t.as_secs()))
}

/// 单行是否命中（纯函数，好测）：路径/大小/mtime 全对上才返回 `(帧数, 帧率)`。
///
/// 字段 0 为 `帧数@帧率`（2026-10-17 起；帧率供段版 -ss / 播放头换算用）；
/// 老格式（只有帧数）也接受——帧率返回 0.0 = 未知，调用方会当作未命中重探一次
/// 把帧率补齐（一次性升级成本，见 `probe_帧数率`）。
/// 帧数 0 视为无效条目（探测成功只可能 >0，0 说明文件被手改过）。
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

/// 合并缓存条目（纯函数，好测）：丢掉同路径旧条目与坏行，新条目追加，最多 64 条。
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

/// 读磁盘缓存：候选文件里逐行找，命中即返回 `(帧数, 帧率)`。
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

/// 写磁盘缓存（同路径覆盖、保留其它视频条目；尽力而为，失败静默）。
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

// ══════════════════ 纯解码地板（帧效率基准，2026-10-15）════════════════════════
//
// 「帧效率」= 实际处理帧率 ÷ **纯解码帧率** —— 分母随视频难度（分辨率/码率/内容）
// 自动缩放，于是**不同视频之间可以直接对比**（f/s 本身做不到：难视频天然低）。
// 另有「×实时」= 内容秒数 ÷ 处理耗时 —— 消除帧率口径差（30fps 与 60fps 视频
// 的 f/s 天然差 2 倍，但处理内容的「倍速」可比）。
//
// 测量 = 单进程满线程、无滤镜、无输出（`-f null`）的**全片纯解码**跑一遍；
// 结果按 (规范路径, 大小, mtime) 磁盘缓存（`zanting-miao.floor.ini`）——
// 同一文件只测一次（首次分析后由后台线程懒测量，见 `spawn_real` 收尾）。
// `ZT_NOFLOORCACHE=1` 绕过缓存（对照用）。

/// 地板缓存文件名（与 probe/cap 缓存同目录策略）
const 地板缓存名: &str = "zanting-miao.floor.ini";

/// 读「纯解码地板」磁盘缓存（单位：帧/秒；未测过 / 文件变了 = None）。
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

/// 单行是否命中（纯函数，好测）：`fps|大小|mtime|路径`，fps 必须是有限正数。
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

/// 写磁盘缓存（同路径覆盖、其余保留；尽力而为、失败静默）。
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

/// 引擎是否有 `wrapped_avframe` 编码器（`-f null` 的默认编码器，零拷贝）。
///
/// mui（min 构建）**裁掉了它** —— 没有它 `-f null` 直接报
/// 「Default encoder for format null (codec wrapped_avframe) is probably disabled」
/// （2026-10-15 实测）。完整版有。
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

/// 地板测量用的引擎：找有 `wrapped_avframe` 的（零拷贝、口径干净——一般是完整版）。
/// 全都没有 → 返回 `None`（调用方退回「当前引擎 + rawvideo 编码」兜底，有拷贝开销）。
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

/// 测量「纯解码地板」：**4 段并行**、无滤镜、无输出，全片纯解码一遍。
///
/// ⚠️ **必须与典型处理同构**（4 段 × 16 线程超订，与 B22 纯解码矩阵/分析链同款）——
/// 单进程 `-threads 0` 实测 1093 fps，而分析链 4 段并行 2682 fps，单进程口径会让
/// 「帧效率」显示成 245%（口径错误）。同构后地板 ≈ 3200 fps 量级，分析效率落在
/// ~80% 的合理区间（分析链多付滤镜/合成开销）。
///
/// 引擎与输出端的两条纪律（2026-10-15 实测踩坑）：
/// * `-f null` 需要 **`wrapped_avframe`**（mui 裁了它）→ 优先换有它的引擎；
///   实在没有就 `-c:v rawvideo` 兜底（多一次帧拷贝，指标略偏保守）；
/// * **`-an`** —— 纯视频地板：音频不进口径，也避免 null 端索要 pcm 编码器
///   （mui 同样没有，实测「Encoder not found」）。
///
/// 段界简单等分（地板只是基准，无需与分析的 mod 周期修正一致）。
/// 阻塞式（全片并行解码 ≈ 十秒级）——**只在后台线程调用**。
/// 帧数用各段 `-progress pipe:1` 的 `frame=` 累加（与导出进度同款解析）。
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
    // 逐个收帧数并等待（读第一个的 stdout 时，其余进程都在并行跑）。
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

/// 「需要时测量」——供后台线程调用：命中缓存直接返回；否则测量 + 写缓存。
/// 返回 `(fps, 是否本次新测)`；`ZT_NOFLOORCACHE=1` 绕过缓存（对照用）。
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

/// 探测 **总帧数 + 真帧率**（失败返回 None，进度条退化为不确定态）。
///
/// ⚠️ 故意**不用 ffprobe.exe** —— 那会让我们不得不多分发一个 87 MB 的二进制
/// （ffprobe.exe 和 ffmpeg.exe 是同一个 87 MB 的量级）。
/// 其实 `ffmpeg -i <file>`（不给输出参数）就会把完整的 input 信息打到 stderr
/// 然后以 "At least one output file must be specified" 退出 —— 白拿 Duration 和 fps，
/// 相乘就是帧数，**一个 exe 全搞定**。
///
/// **帧率一并返回**（2026-10-17「分析只有 1k」的修复）：段版 `-ss` 秒数、
/// 播放头/悬停时间换算、响度逐帧窗口都以它为口径。曾经 app 侧硬编码 30 传进来，
/// 非 30fps 素材全流程偏差 25%（23.98fps 的片段版 seek 少读 1600+ 帧 → 锚全灭
/// → 回退单管道，慢 3 倍）。见 `spawn_real` 的「真帧率」段。
///
/// 结果按 **(规范路径, 大小, mtime)** 磁盘缓存（`zanting-miao.probe.ini`）——
/// 同一文件第二次起 **0 spawn**（省掉 ~0.4s 的 ffmpeg 进程）。见 `probe缓存_*`。
/// `ZT_NOPROBECACHE=1` 可强制绕过（A/B 对照用）。
pub fn probe_帧数率(ffmpeg: &str, video: &str) -> Option<(usize, f32)> {
    let 免缓存 = std::env::var_os("ZT_NOPROBECACHE").is_some();
    if !免缓存 {
        if let Some((n, fps)) = probe缓存_读(video) {
            // 帧率 >1 才算有效命中；老格式条目（帧率 0）落到下面重探一次补齐。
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

/// 真正跑 `ffmpeg -i` 的那半边（无缓存；见 [`probe_帧数率`]）。
fn probe_frames_裸(ffmpeg: &str, video: &str) -> Option<(usize, f32)> {
    let out = Command::new(ffmpeg)
        .args(["-hide_banner", "-nostdin", "-i", video])
        .output()
        .ok()?;
    let s = String::from_utf8_lossy(&out.stderr);

    //   Duration: 00:31:20.20, start: 0.000000, bitrate: ...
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

    //   Stream #0:0: Video: h264 ..., 1920x1080 [SAR 1:1 DAR 16:9], 30 fps, 30 tbr, ...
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

/// 源视频的编码信息 —— 导出时「视频参数照抄不动」就靠它。
#[derive(Clone, Debug)]
pub struct 源视频 {
    /// 编码家族，例如 `h264` / `hevc` / `av1`（取 `Video:` 后第一个词）
    pub 编码: Option<String>,
    /// **视频轨**码率（kb/s）
    pub 码率_kbps: Option<u32>,
    /// 像素格式位深（8 = 普通；10/12/16 = 高位深）。探测不到按 8 处理。
    pub 位深: u8,
    /// 宽（像素，0 = 未识别）—— DLSS 链计算输出尺寸（源 × 倍数）用
    pub 宽: u32,
    /// 高（像素，0 = 未识别）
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

/// 从 `ffmpeg -i` 的 Video 流行里取像素格式：`Video:` 后的**第二个逗号段**
/// （第一段是编码名 + tag），去掉 `(...)` 后缀。
/// `... Video: h264 (High) (avc1 / 0x31637661), yuv420p(tv, bt709), ...` → `yuv420p`
fn 从视频行取像素格式(行: &str) -> Option<String> {
    let 尾 = 行.split_once("Video:").map(|(_, t)| t)?;
    尾.split(',')
        .nth(1)
        .map(|t| t.trim().split('(').next().unwrap_or("").trim().to_owned())
}

/// 从像素格式名判位深：只认常见「高位深后缀」（`...p10le` / `p010le` / `gray16be`）。
/// 不认识的（含 nv12 这类名字带数字的 8bit）一律 8 —— 宁可漏报（编码器层面还会
/// 再报错），绝不误报（误报会把正常 8bit 导出挡死）。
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

/// 探测源视频的编码家族与视频轨码率。
///
/// 跟 `probe_frames` 一样只跑 `ffmpeg -i`（不给输出），从 stderr 里白拿：
/// ```text
    // Stream #0:0(und): Video: h264 (High) (avc1 / 0x31637661), yuv420p,
///   1920x1080 [SAR 1:1 DAR 16:9], 5968 kb/s, 60 fps, 60 tbr, ...
/// ```
/// ⚠️ 只在**视频流那一行**里找 `kb/s`。上面 summary 那行的
/// `bitrate: 6123 kb/s` 是**容器总码率**，含音频轨 —— 拿它当视频码率会把输出撑大一圈。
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

    // "h264 (High) (avc1 / 0x31637661), yuv420p, ..." → 第一个非空词
    if let Some(尾) = 行.split_once("Video:").map(|(_, t)| t) {
        信息.编码 = 尾
            .split([' ', ','])
            .find(|t| !t.is_empty())
            .map(|t| t.to_owned());
    }

    // 位深：给导出侧的「高位深直拒」用（10bit+ 源不许进 8bit-only 编码器）。
    信息.位深 = 从视频行取像素格式(行)
        .map(|px| 像素格式位深(&px))
        .unwrap_or(8);

    // 宽高：DLSS 链（超分）计算输出尺寸用 —— `1920x1080` 形如
    // "h264 (High) (avc1 / 0x31637661), yuv420p, 1920x1080 [SAR 1:1 DAR 16:9], …"
    // 按逗号分段找 `数字x数字`（注意排除 "0x31637661" 这类 hex：宽=0 会被滤掉）。
    if let Some(尾) = 行.split_once("Video:").map(|(_, t)| t) {
        for seg in 尾.split(',') {
            let seg = seg.trim();
            let Some((a, b)) = seg.split_once('x') else {
                continue;
            };
            let w = a.trim().parse::<u32>().ok();
            // "1080 [SAR 1:1 DAR 16:9]" → 取第一个空白前的数字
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

    // "..., 5968 kb/s, 60 fps, ..." → 取 " kb/s" 前面那个数
    if let Some(i) = 行.find(" kb/s") {
        信息.码率_kbps = 行[..i]
            .split([' ', ','])
            .filter(|t| !t.is_empty())
            .next_back()
            .and_then(|t| t.parse::<u32>().ok());
    }

    信息
}

/// 源**第一条音频轨**的编码名（`ffmpeg -i` 白拿；无音频轨 = None）。
///
/// 解析 `Stream #...: Audio: aac (LC), ...` 的第一个词：aac / mp3 / flac / opus /
/// pcm_s16le / ac3 …。行尾的规格后缀（`(LC)` / `(fLaC / 0x...)`）不影响取词。
///
/// 用途：音频完整导出的「跟随原格式」决策（复制 vs 转无损 FLAC），见
/// `export::导出完整音频`。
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

/// 起一个「解码 → 滤镜 → 裸灰度帧」的 ffmpeg 管道。
///
/// `解码参数` 是**输入侧**的附加参数（`-hwaccel d3d11va` 之类，由
    // `engine::hw::解析` 给出；空切片 = 软件解码）。⚠️ 必须落在 `-i` **前面** ——
/// ffmpeg 把 `-hwaccel` 当输入选项，放到 `-i` 后面会被当成输出选项而报错。
fn spawn(ffmpeg: &str, video: &str, vf: &str, 解码参数: &[String]) -> Result<Child, String> {
    Command::new(ffmpeg)
        .args(["-hide_banner", "-loglevel", "error", "-nostdin"])
        .args(解码参数)
        .args(["-i", video])
        .args(["-vf", vf])
        .args(["-f", "rawvideo", "-pix_fmt", "gray", "-"])
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("启动 ffmpeg 失败（{}）：{e}", ffmpeg))
}

/// 段版 spawn：`-ss` 等在 `-i` **前**，`-frames:v` 在 `-i` **后**（输出选项）。
///
/// ⚠️ 与 [`spawn`] 分开是刻意的：`-frames:v` 放错位置会**静默失效**（放前面
/// 就不是输出选项了），分片时代踩过这个坑，别合并两个函数。
fn spawn_段(
    ffmpeg: &str,
    video: &str,
    vf: &str,
    解码参数前: &[String],
    取帧数: usize,
) -> Result<Child, String> {
    // `ZT_TIMELINE=1` 诊断档：加 `-benchmark`、stderr 留给调用方收集
    // （bench 行要 info loglevel，普通档保持 error + null —— 零开销、零输出。
    //   踩过的坑：`-loglevel error` 会把 bench 行压掉，别在诊断档里省这一行）。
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

/// 写进度。**混合档时两遍是并行的**，谁都不能独占 `Shared::progress` ——
    // 于是并行时两遍各写自己的槽位（第 1 遍 = 0，第 2 遍 = 1），
/// 进度条取两槽的**平均值**（两条各自单调，平均也就单调，不会来回跳）。
///
/// 单遍（串行）时保持老行为：直接按 `lo..hi` 段映射。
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

// ── 跳帧分析器 ──────────────────────────────────────────────
//
// ## 要解决的问题
//
// 逐帧分析要对 5.7 万帧各做一次 NCC（定点模板匹配）。但**画面绝大多数时间在动**，
// 而「画面在动」这件事看一帧就能确定 —— 剩下的帧纯属浪费。
//
// ## 跳帧策略
//
//   分析 1 帧 → 跳过 x 帧 → 分析 1 帧 → ……（**无条件周期，不因命中而改变**）
//
//   命中（帧差低于冻结阈值，说明画面静止了）时，只做一件事：
//   把刚才跳过的 x 帧**补算一遍** —— 否则暂停段的**起始边界**会模糊 x 帧，
//   剪出来的片子开头会「晚半拍」。
//
//   命中后**不**改为逐帧精查：那是「多花计算换零漏删」，
//   等于把跳帧省下的时间又还回去，与这个选项的初衷相反。
//   **要效率就必然接受一些漏删**，这是用户明确认可的取舍。
//
// ## 为什么「跳过」不省解码、只省分析
//
// ffmpeg 那边照样逐帧解码（不跳），省下的是**我们自己的 NCC 计算**——
// 那才是瓶颈（解码只占约 1/4，见 P0 报告的 0.42 ms vs 2.02 ms）。
//
// ## 跳过的帧填什么
//
// 一律填「必定不满足判据」：帧差填`未知帧差`，HUD 填全 0。
// 这是**保守方向**（宁留勿删）—— 判据三条里任何一条不成立就不删，
// 跳过的帧等于「自动放弃删除」。实测被跳过的帧本来就在动，误留的代价比误删小得多。

/// 跳过的帧填的帧差值 —— 取 255（帧差定义域的上界），语义是「明确在动」。
///
    // 不用 `f32::MAX`：两者对阈值判断（`>= freeze_diff`）效果一样，
/// 但 255 在时间轴曲线上是一条平直的高线，能看出「这段没分析」；
/// `MAX` 则会把坐标轴拉爆，整条曲线被压扁。
pub const 未知帧差: f32 = 255.0;

/// 跳帧状态机：每读一帧调一次 `喂入数据()`，返回该帧是否要**真正分析**。
///
/// 结构刻意做得很简单 —— 就是个「分析 1 跳 N」的周期，
/// 没有任何「命中后改变节奏」的分支。补算由调用方根据 `取走待补()` 自行处理。
pub struct 跳帧器 {
    // 每分析 1 帧跳过几帧（0 = 不跳，逐帧）
    pub skip: usize,
    /// 还要跳过几帧
    跳过剩余: usize,
    /// 上一次「真正分析」之后被跳过的帧号（升序）
    pub 待补: Vec<usize>,
    /// 已读到的总帧数（下一帧的序号）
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

    /// 喂进一帧，返回该帧是否需要**真正分析**。
    ///
    /// 命中与否**不影响**这个返回值 —— 无论是否命中，节奏都是恒定的
    /// 「分析 1 帧 → 跳 x 帧」。这是「要效率就接受漏删」的直接体现。
    #[must_use]
    pub fn 喂入数据(&mut self) -> bool {
        let i = self.已读;
        self.已读 += 1;
        if i == 0 {
            return true; // 首帧总要分析（它是后面所有帧差的基准）
        }
        if self.跳过剩余 > 0 {
            self.跳过剩余 -= 1;
            self.待补.push(i);
            return false;
        }
        // 本帧该分析了 → 排好下一轮要跳过的帧数
        self.跳过剩余 = self.skip;
        true
    }

    /// 取走待补算的帧号（调用方拿去补算帧差）。
    pub fn 取走待补(&mut self) -> Vec<usize> {
        std::mem::take(&mut self.待补)
    }
}

// ══════════════ 流水线同步闸门（两遍并行时用）══════════════

    // 第 1 遍 → 第 2 遍的**帧号同步闸门**（流水线模式专用）。
///
/// ## 为什么需要它
///
/// 流水线模式下第 2 遍的 ffmpeg **提前启动、预读待命**，于是它会跑到第 1 遍前面。
/// 但「第 i 帧要不要算 NCC」是第 1 遍**读到第 i+窗口 帧之后**才能定的
/// （`状态窗口` 判据要比较窗口两端状态），所以第 2 遍读到第 i 帧时，
/// 那个判定可能还不存在 —— 必须等。
///
/// ## 协议
///
/// * 第 1 遍每定好一帧的掩码就 `发布消息(帧号)`（单调递增）。
/// * 第 2 遍在**帧队列**里遇到第 i 帧时 `等第i帧(i)`，等到再决定算/跳过。
///
/// ## 关键：为什么不会退化成串行
///
/// 第 2 遍的**读取与等待是分离的** —— 它先把帧读进有界队列、继续解码，
/// 只有当某帧真的需要判定时才等。所以它能跑到第 1 遍前面，
/// 这正是流水线的收益来源。
///
/// ⚠️ 若改成「读到帧就立刻等」，就退化成串行了 —— 两遍完全同步前进，
///    等于白开两条管道。
#[derive(Clone)]
pub struct 帧号闸门 {
    /// `(已发布的最大帧号, 条件变量)`
    内: Arc<(Mutex<usize>, Condvar)>,
    /// 第 1 遍读完整个文件后置位 —— 所有等待立即放行，避免片尾死等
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

    /// 第 1 遍：发布「第 `帧号` 帧的掩码已定」。
    ///
    /// 只允许**递增** —— 收到更小的帧号说明逻辑有 bug，直接忽略；
    /// 绝不让已发布进度倒退（那会让第 2 遍去等一个早已等过的帧）。
    pub fn 发布消息(&self, 帧号: usize) {
        let (锁, cv) = &*self.内;
        let mut 已 = 锁.lock().unwrap_or_else(|e| e.into_inner());
        if 帧号 > *已 {
            *已 = 帧号;
        }
        cv.notify_all();
    }

    /// 第 1 遍读完整个文件后调用 —— 之后的等待全部立即放行。
    pub fn 收尾统计(&self) {
        self.结束.store(true, Ordering::Release);
        let (_, cv) = &*self.内;
        cv.notify_all();
    }

    /// 第 2 遍：等第 `i` 帧的掩码可用。
    ///
    // `true` = 按掩码决定算/跳过；`false` = 第 1 遍已收尾（片尾那几帧），按跳过处理。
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
            // 超时只用于兜底重查 `结束` 标志（防止 notify 丢失导致死等）
            if r.timed_out() && self.结束.load(Ordering::Acquire) {
                return false;
            }
        }
        true
    }
}

// ── 第 1 遍：帧差 ─────────────────────────────────────────

    // 逐像素平均绝对差。两帧灰度图越像，值越小（0 = 完全相同）。
fn 计算帧差(a: &[u8], b: &[u8]) -> f32 {
    let mut acc = 0u32;
    for k in 0..a.len() {
        acc += (a[k] as i32 - b[k] as i32).unsigned_abs();
    }
    acc as f32 / a.len() as f32
}

/// 第 1 遍的跳帧参数（打包传，免得 `scan_small` 的签名再长下去）。
#[derive(Clone, Copy)]
pub struct 跳帧参 {
    // 采样间隔 n（旧称 `skip`）：窗口宽 = n + 1
    pub 窗口: usize,
    pub 判据: crate::engine::跳帧判据,
    // 窗口内抽样步长 k（仅 `状态窗口` 判据用；1 = 逐帧）
    pub 子步长: usize,
    /// 「帧状态」的判据：帧差 < 此值 → 冻结
    pub 冻结阈值: f32,
}

impl 跳帧参 {
    /// 未分析的帧要不要**继承**（照抄）上一个已分析帧的判定？
    ///
    /// * `状态窗口`：要。这条判据的全部意义就在这儿 ——
    ///   "窗口两端状态相同 ⇒ 中间的帧也是这个状态"，于是中间的帧**照抄**左端那个
    ///   采样帧的判定结果（帧差 + HUD 都照抄）。做不到这一点的话，"不看中间 n 帧"
    ///   就只能算"主动放弃删除"，那这套判据就退化成了"把窗口开大一号"。
    /// * `定长`：不要。旧判据下未分析帧一律按"明确在动"处理（保守、不删），
    ///   这套行为必须原样保留，否则新旧判据的 A/B 就失去意义了。
    pub fn 继承未分析(self) -> bool {
        matches!(self.判据, crate::engine::跳帧判据::状态窗口)
    }
}

/// **跳帧判据的唯一实现点**：给定窗口两端的帧状态，中间 n 帧要不要逐帧查？
///
    // * `上一状态`：窗口**左端**那个采样帧的状态（`None` = 还没有左端，即首窗）。
    // * `本状态`：窗口**右端**（当前采样帧）的状态。`true` = **画面冻结**。
///
/// !!! 这里的状态只是「**帧差冻结**」，**不是「暂停」** !!!
///
    // 别把这个闸门和真正的暂停判定搞混：
    // * **暂停的识别靠比对图标**（大按钮=▶ AND 倍速图标在，见 `classify`）。
    // * **帧差冻结只是廉价的「前置闸门 / 佐证」** —— 画面得先静止，才值得去比对图标。
///   铁律：**画面冻结 ≠ 暂停**（挂机场景长时间完全静止，但没有 HUD 图标）。
/// 所以本函数只回答"**要不要多花时间去看**"，不回答"是不是暂停"：
/// 被回补的帧会走完整的三条判据，指标比对在那时才发生。
///
/// 抽成独立函数是为了能**用测试把规则钉死**（见 `mod tests`）——
/// 这套判据以后要反复 A/B，行为不能靠读代码猜。
pub fn 要回补(
    判据: crate::engine::跳帧判据,
    上一状态: Option<bool>,
    本状态: bool,
) -> bool {
    match 判据 {
        // 旧：只看"当前这一帧画面冻不冻结"，不看窗口另一端
        crate::engine::跳帧判据::定长 => 本状态,
        // 新：窗口两端**状态不同**才回头细看；相同就认为中间同态、跳过。
        // ⚠️ 左端缺失（首窗）视为"不同"，宁可多查一次（安全侧）。
        crate::engine::跳帧判据::状态窗口 => 上一状态 != Some(本状态),
    }
}

/// 第 1 遍：帧差（**支持跳帧**）
///
/// ## `窗口` 的语义
///
    // `窗口 = 0` 就是旧行为（逐帧全算）。`窗口 = n > 0` 时按 [`跳帧器`] 的策略走：
/// 分析 1 帧 → 跳 n 帧 → 分析 1 帧…… **节奏恒定，命中也不改变**。
/// 被跳过的帧要不要**补算**（回补），由 [`跳帧参::判据`] 决定：
///
/// * `定长`：当前采样帧**画面冻结**才回补（旧判据）。
/// * `状态窗口`：**两端帧状态不同**才回补（新判据，"帧状态"视角）——
///   逐帧看窗口 `[i, i+n+1]`：两端状态一样就认为中间同态、不看；
///   不一样说明中间发生了反转，把中间 n 帧按步长 `k` 抽样算一遍。
///
/// 换来的是效率，代价是短暂停可能整段落在跳过窗口里 —— 要效率就接受漏删。
///
/// ## 关键实现点：环形缓冲
///
/// 补算需要跳过的那些帧的**原始像素**，所以必须留住最近 `窗口+2` 帧。
/// 缓冲用 `Vec` + `remove(0)` 而不是 `VecDeque`：`窗口 ≤ 3`，缓冲最多 5 帧，
/// `remove(0)` 的搬移成本可以忽略，换来的是「按帧号线性查找」这种直白写法。
///
/// ## 未分析帧填什么
///
    // [`未知帧差`]（= 255，定义域上界）。语义上等于「明确在动」→ 判据第一条就不成立
/// → 不删。**保守方向**：跳过的帧自动放弃删除，宁留勿删。
    // * `闸门` —— **流水线模式**下的帧号同步闸门；`None` = 串行模式（不发布）。
///   每定好一帧的掩码就发布一次，第 2 遍据此实时决定算/跳过。
pub fn scan_small(
    共享状态: &Arc<Mutex<Shared>>,
    ffmpeg: &str,
    video: &str,
    total: Option<usize>,
    diffs: &mut Vec<f32>,
    跳: 跳帧参,
    已分析掩码: &mut Vec<bool>,
    解码参数: &[String],
    // 第 1 遍的 `-vf` —— 正常就是 [`VF_SMALL`]；
    // CUDA 档会换成 `scale_cuda=…,hwdownload,…`（见 `hw::帧差滤镜_CUDA`）。
    滤镜: &str,
    闸门: Option<&帧号闸门>,
    // 流水线模式下的**共享掩码**（`Arc<Mutex<Vec<bool>>>`）。
    //
    // ⚠️ 为什么必须共享：第 2 遍读到的掩码若只是启动时的空切片，
    //    它就只能"一律送进池" = 全帧算 NCC → 跳帧失效、worker 被打满、
    //    管道堵住 → 反而拖死第 1 遍（实测帧差遍 26.4 → 52.3 s）。
    // 靠这个共享容器，第 2 遍每等到一帧就能读到**最新**的掩码。
    共享掩码: Option<&Arc<Mutex<Vec<bool>>>>,
) {
    let skip = 跳.窗口;
    let 步长 = 跳.子步长.max(1);
    let 冻结阈值 = 跳.冻结阈值;
    let mut child = match spawn(ffmpeg, video, 滤镜, 解码参数) {
        Ok(c) => c,
        Err(e) => {
            码::记日志(码::解码管道失败, e);
            return;
        }
    };
    let Some(stdout) = child.stdout.take() else {
        码::记日志(码::解码管道无输出, "");
        return;
    };
    let mut r = BufReader::with_capacity(1 << 20, stdout);
    let mut buf = vec![0u8; PX];
    // 环形缓冲：留住最近 skip+2 帧（补算要用）
    let 环容 = skip + 2;
    let mut 环: Vec<(usize, Vec<u8>)> = Vec::with_capacity(环容);
    // 采样时钟（"分析 1 帧、跳 n 帧"的周期）—— 判据在下面按帧决定要不要回补
    let mut 时钟 = 跳帧器::new(skip);
    // 上一次「真正分析」的帧（像素 + 帧号），帧差就是拿它当基准
    let mut 基准: Option<(usize, Vec<u8>)> = None;
    // 上一个**采样帧**的状态（true = 冻结）。
    // `状态窗口` 判据靠它比较"窗口两端状态是否一致"；首帧为 `None`。
    let mut 上一状态: Option<bool> = None;
    // 上一个**采样帧**的帧差 —— 同态窗口里给中间帧继承用（见下面 `else if 跳.继承未分析()`）
    let mut 基准差: f32 = 0.0;
    // 与帧号一一对应的结果；跳过的帧先填 未知帧差，命中后回填
    let mut 差: Vec<f32> = Vec::new();
    // 哪些帧**真正分析过**（含补算的）。第 2 遍 HUD 必须照这张表走，
    // 否则两遍的帧号对不上，`hud[i]` 会张冠李戴。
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
            // ── 本帧真正分析 ──
            let d = match &基准 {
                // 首帧没有前帧可比，记0（与旧行为一致）
                None => 0.0,
                Some((_, px)) => 计算帧差(&buf, px),
            };
            差.push(d);
            掩码.push(true);
            基准 = Some((i, buf.clone()));

            // ── 本帧的**状态**（pass 1 只认得这一种状态：冻结 / 运动）──
            //
            // ⚠️ 这里说的"帧状态"是第 1 遍能当场判定的那个粗状态。完整的
            //    「暂停/正常」还得等第 2 遍的 HUD，两遍前后依赖，所以判据只能用
            //    第 1 遍这层状态。这也正是它能便宜到"随手就能算"的原因。
            let 本状态 = d < 冻结阈值; // true = 冻结
            let 中间 = 时钟.取走待补(); // 上一个采样之后、本采样之前被跳过的帧
            // 上一采样帧的帧差 —— 同态窗口里要给中间帧"继承"用
            let 上一差 = 基准差;

            // ── 要不要回补这 `中间` 帧？两种判据的分歧点就在这里 ──
            let 要查 = 要回补(跳.判据, 上一状态, 本状态);
            上一状态 = Some(本状态);

            if 要查 {
                // 为什么补算有意义：跳过的帧刚才被标成「明确在动」（未知帧差=255）。
                // 补算说明那批帧的真实状态**未知**——用真实帧差验一遍是**防止意外**：
                // 万一暂停段内混着几帧运动、或者这是暂停开始前最后几帧运动，
                // 靠真实数据才能正确保留/删除。放任 255 占位，边界就可能错好几帧。
                //
                // 抽样步长 k：只查 `idx % k == 0` 的那几帧（k=1 就是逐帧，
                // k=2 在 n=3 时查第 1、3 帧）。**没查的那些也要给个交代** ——
                // 同理照抄左端采样帧的判定，否则会在边界窗里留下"未分析"的洞，
                // 而 `逐帧` 判定要求段内每一帧都成立，一个洞就能让整段作废。
                let 找 = |k: usize| 环.iter().find(|(kk, _)| *kk == k).map(|(_, p)| p);
                for (位置, j) in 中间.iter().enumerate() {
                    let j = *j;
                    if 位置 % 步长 == 0 {
                        // j 的帧差 = |frame[j] − frame[j−1]|，两者都在环里
                        // （环容 = 窗口+2 ≥ 需要的跨度）。
                        if let (Some(a), Some(b)) = (找(j), 找(j.wrapping_sub(1))) {
                            差[j] = 计算帧差(a, b);
                            掩码[j] = true;
                        }
                    } else if 跳.继承未分析() {
                        差[j] = 上一差;
                    }
                }
            } else if 跳.继承未分析() {
                // ── 两端同态 ⇒ 中间 n 帧**照抄左端采样帧的判定** ──
                //
                // 这正是「分析目标从帧暂停改为帧状态」的落点：
                // 窗口两端都是同一个状态，就认为中间也是这个状态，不再检查它们，
                // 直接继承左边那个采样帧的帧差（于是"冻结/运动"与它一致）。
                // 第 2 遍也会照抄 HUD（见 `scan_hud` 的 `继承`），两遍一起才完整。
                //
                // ⚠️ 风险是**明确的**：万一这个窗口里藏了一次状态反转、
                //    而两端恰好又同态（比如"冻结 → 闪一下 → 冻结"），这一次反转
                //    就被漏掉了 —— 代价是**漏删**（该删的没删），方向上是安全的。
                for j in &中间 {
                    差[*j] = 上一差;
                }
            }
            // 本帧的帧差成为下一个窗口"继承"的源头
            基准差 = d;
        } else {
            // 跳过的帧：占位，判据说要查时上面回填
            差.push(未知帧差);
            掩码.push(false);
        }

        let n = 差.len();

        // ── 流水线：把最新掩码同步给第 2 遍（**先同步、再发布**）──
        //
        // 顺序很重要：必须先让数据可见，再 `发布` —— 第 2 遍被唤醒后会
        // 立刻读这个 Vec，若此时数据还没到位就会读到"尚未定"的值。
        if let Some(共) = 共享掩码 {
            let mut g = 共.lock().unwrap_or_else(|e| e.into_inner());
            if g.len() < 掩码.len() {
                g.resize(掩码.len(), false);
            }
            // 最后一窗里那些帧此刻还没定（要等下个采样帧），先按 false 占位
            g[..掩码.len()].copy_from_slice(&掩码[..]);
        }

        // ── 流水线：发布"到第几帧为止掩码已全部确定" ──
        //
        // ⚠️ 发布的是**已定帧数的上界**，不是当前读到的帧号：
        //   · 采样帧在循环开头就定了（掩码 true）；
        //   · 被跳过的帧要等**下一个采样帧**才能定（判据说查就补算、说不查就继承）。
        // 所以最后一窗里那些帧的掩码此刻还悬着 —— 只能发布 `n-1`。
        if let Some(g) = 闸门 {
            if n >= 1 {
                g.发布消息(n - 1);
            }
        }
        if let Ok(mut g) = 共享状态.lock() {
            g.tick += 1;
            写进度(&mut g, n, total, 0.0, 0.5, 0);
            if n % 30 == 0 {
                // 并行（混合档）时阶段文案由 `spawn_real` 统一写，两遍都不许动它 ——
                // 否则两条线程会互相覆盖，进度条旁边那行字会来回闪。
                if !g.并行中 {
                    g.stage = crate::log_text::阶段_帧差(n, total);
                }
                g.preview = Some(PreviewFrame {
                    w: PROC_W,
                    h: PROC_H,
                    // 抽样帧缓冲是灰度 → 复制三通道成 RGB（保持 PreviewFrame 只有一种格式）
                    rgb: buf.iter().flat_map(|g| [*g, *g, *g]).collect(),
                    seq: g.tick,
                    frame: n.saturating_sub(1),
                });
            }
        }
    }
    let _ = child.wait();
    // ⚠️ 必须在两遍 join **之前**收尾 —— 否则第 2 遍片尾那几帧会等不到信号而死等。
    if let Some(g) = 闸门 {
        g.收尾统计();
    }
    diffs.clear();
    diffs.extend(差);
    已分析掩码.clear();
    已分析掩码.extend(掩码);
}

// ── 合并链（单解码双输出）──────────────────────────────────
//
// 「两遍」的本来面目是**两次完整解码**：第 1 遍为帧差、第 2 遍为 HUD，
// 各自开一条 ffmpeg 管道把同一份视频解一遍。合并链把这两次并成**一次**：
// 单条管道里 `split` 出两路滤镜（帧差图 / HUD 区），再用 `vstack` 拼成
// **单帧单流**输出 —— 客户端读一帧、拆两路，在一遍循环里把两遍都算掉。
//
// ⚠️ 关键：必须是**单输出**。多输出（`-map` 两条流）会破坏 ffmpeg 的帧级
//    并行（CUDA 文档 §5.6 的 0.33× 老账）；单输出拼接版实测双路几乎免费
//    （16T：20.7s ≈ 单链 20.2s，28432 帧 / 通用-1 实测）。

/// 合并帧一帧的字节数：上 400×225（帧差图）+ 下 400×150（HUD 区 + 右侧 pad）。
/// 对应 [`vf_合并`] 的 `vstack` 输出（400×375 灰度）。
pub const 合并帧字节: usize = 400 * 375;

/// 合并链的滤镜链：一次解码 → `split` 两路 → `vstack` 拼成单帧单流。
///
/// * 上半 400×225 = 帧差图（与 [`VF_SMALL`] 逐字节同款：`scale=area+accurate_rnd`）
/// * 下半 400×150 = HUD 区（与 [`vf_hud`] 同款 crop，只是右侧 pad 到 400 宽）
///
/// pad 的 40 列是拼接的代价（vstack 要求同宽），全片多出的数据量 ≈ 4%。
///
/// ## 为什么每条分支都要先 `format=yuv420p`（2026-10-13 夜实证）
///
/// **没有它，带 `-ss` 的段会与顺序解码出 ±4 灰阶的像素差**（12% 像素、MAD 0.12，
/// 与线程数无关）：split 分支的帧缓冲协商存在路径依赖 —— seek 后解码器给的帧
/// 布局与顺序解码不同，scale/format 的 SIMD 走不同分支。`format=yuv420p`（同
/// 格式声明）把输入拉齐到规范布局，**seek 输出与顺序输出逐字节一致**；
/// 且它本身是**无操作声明**（顺序下与原链输出逐字节相同，语义不变）。
/// ⚠️ `area+accurate_rnd` 与 [`VF_SMALL`] 同步（GPU 混合前提，理由见其文档）。
pub fn vf_合并() -> String {
    // HUD 区按**素材比例**裁右上角再缩回 360×150 —— 模板/锚点是 1080p 标定的，
    // 1440p/4K 素材的按钮会等比放大并右移下移，固定像素裁剪会**完全裁不到**
    // （实测 1440p：大按钮命中 0 帧、0 段；1080p 是 56 帧 / 2 段）。
    //
    // 用 `iw/ih` 表达式而不是传分辨率进来：**滤镜自己算，不用提前探测宽高**。
    // 比例 = 1080p 标定点 / 1920×1080：
    //   crop w 360/1920=0.1875 · h 150/1080=0.13889 · x 1560/1920=0.8125
    //   → 1440p 得 480×200 @ (2080,0)，scale 回 360×150 后落在同一坐标系
    // 1080p 时 crop 正好 360×150，`scale=360:150` 是恒等变换（swscale 直通，零开销）。
    "split[a][b];\
     [a]format=yuv420p,scale=400:225:flags=area+accurate_rnd,format=gray[a1];\
     [b]format=yuv420p,crop=iw*0.1875:ih*0.13889:iw*0.8125:0,scale=360:150:flags=bilinear,format=gray[b1];\
     [b1]pad=400:150:0:0[b2];\
     [a1][b2]vstack"
        .to_string()
}

/// 从合并帧里拆出 HUD 区（360×150 连续灰度，共 [`HUD_BYTES`] 字节）写进 `dst`。
///
/// vstack 下半区每行 400B、有效只有前 360B（右边 40B 是 pad）——
/// 150 次按行搬运，把 pad 剔掉拼成连续块（`Detector::detect` 要连续内存）。
#[inline]
fn 拆_hud(帧: &[u8], dst: &mut [u8]) {
    debug_assert_eq!(帧.len(), 合并帧字节);
    debug_assert_eq!(dst.len(), HUD_BYTES);
    let 下半起 = PX; // 上半 400×225 = 90000B，下半从这儿开始
    for r in 0..150 {
        let 起 = 下半起 + r * 400;
        dst[r * 360..(r + 1) * 360].copy_from_slice(&帧[起..起 + 360]);
    }
}

/// 把 HUD 结果写进**帧号槽**（池化结果乱序返回，统一按帧号落位）。
fn 填充进度槽(槽: &mut Vec<Option<HudState>>, j: usize, h: HudState) {
    if 槽.len() <= j {
        槽.resize(j + 1, None);
    }
    槽[j] = Some(h);
}

/// 合并链一次扫描的全部产出。
#[derive(Default)]
pub struct 合并产物 {
    /// 与帧号一一对应的帧差（未分析帧 = [`未知帧差`]）
    pub diff: Vec<f32>,
    /// 哪些帧真正分析过（含回补）——判据与统计用
    pub 掩码: Vec<bool>,
    /// 与帧号一一对应的 HUD（`要hud=false` 时为空）
    pub hud: Vec<HudState>,
    /// 与帧号一一对应的微型签名（[`签名字节`] B/帧；10-19 暂停类型学用）
    pub 签名: Vec<u8>,
    /// 插桩：`read_exact` 阻塞总时长
    pub 读秒: f64,
    /// 插桩：拆帧 + 帧差 + NCC 总时长
    pub 算秒: f64,
    /// 插桩细分：帧差状态机（含环管理/回补/继承）
    pub 差秒: f64,
    /// 插桩细分：拆帧（拆_hud）
    pub 拆秒: f64,
    /// 插桩细分：NCC 检测时间（串行 = detect 墙钟；池化 = 各 worker 累计 CPU）
    pub ncc秒: f64,
    pub ncc次: usize,
    /// 插桩细分（池化）：任务管道背压等待（send 阻塞）
    pub 池等秒: f64,
    /// 插桩细分（池化）：收尾等待（等 worker 算完剩余任务）
    pub 池尾秒: f64,
    /// 实际读到的帧数
    pub 帧数: usize,
}

/// **合并链扫描**：单遍同时产出帧差、掩码与 HUD。
///
/// ## 与两遍结构的两个关键差异
///
/// ### ① HUD 延迟 `延迟` 帧出队（等掩码结算）
///
/// 第 2 遍的规矩是「掩码 true 的帧算 NCC、false 的继承/填零」。但掩码里
/// **被跳过的帧**要等下一个采样帧（最坏 +2）才被回补或继承 —— 结算前读它
/// 会把「未定」当「跳过」。所以 HUD 不是读到就算，而是**延后几帧**出队：
///
/// ```text
/// 帧 j 的掩码在「j 之后第一个采样帧」处结算（最坏 j+2）
/// ⇒ 读到帧 j+4 时出队 j —— 一定已结算，且出队顺序仍是帧号序
/// ```
///
/// ### ② 没有闸门、没有共享掩码
///
/// 读写都在同一个线程里顺序发生（延迟队列只是逻辑上的重排），
/// 两遍之间不需要任何同步设施 —— 这正是它对「单生产者闸门」那套的替代。
///
/// `要hud=false` 时只走帧差路（hud 留空，与两遍路径「HUD 关」等价）。
pub fn scan_合并(
    共享状态: &Arc<Mutex<Shared>>,
    ffmpeg: &str,
    video: &str,
    total: Option<usize>,
    跳: 跳帧参,
    要hud: bool,
    det: Option<&Detector>,
    ncc档: crate::engine::hud::计算硬件,
    池线程: usize,
    解码参数: &[String],
    继承: bool,
    out: &mut 合并产物,
) {
    let skip = 跳.窗口;
    let 步长 = 跳.子步长.max(1);
    let 冻结阈值 = 跳.冻结阈值;
    // 要 HUD 但没给检测器 = 调用方配置错误 → 降级为只算帧差（不静默半算）
    let 要hud = 要hud && det.is_some();
    // NCC 池化：≥2 线程才开（1 个 worker 比不开更慢 —— 实测口径）
    let 池化 = 要hud && 池线程 >= 2;

    // v2（2026-10-17）：合并链顺带收集「帧哈希表」——读帧循环里对每帧算
    // 采样哈希（见 `采样哈希`；全片 ~193MB 扫描、~0.1s 量级），供导出侧
    // 快进锚定对位。不依赖 showinfo（mui 没有它）。
    let 合并vf = vf_合并();
    let mut child = match spawn(ffmpeg, video, &合并vf, 解码参数) {
        Ok(c) => c,
        Err(e) => {
            码::记日志(码::解码管道失败, e);
            return;
        }
    };
    let Some(stdout) = child.stdout.take() else {
        码::记日志(码::解码管道无输出, "");
        return;
    };
    let mut r = BufReader::with_capacity(1 << 20, stdout);
    let mut buf = vec![0u8; 合并帧字节];
    // 环形缓冲：留最近 skip+2 帧的**帧差图**（补算用）——与 scan_small 同构
    let 环容 = skip + 2;
    let mut 环: Vec<(usize, Vec<u8>)> = Vec::with_capacity(环容);
    let mut 时钟 = 跳帧器::new(skip);
    let mut 基准: Option<(usize, Vec<u8>)> = None;
    let mut 上一状态: Option<bool> = None;
    let mut 基准差: f32 = 0.0;
    let mut 差: Vec<f32> = Vec::new();
    let mut 掩码: Vec<bool> = Vec::new();
    let mut 读计数: usize = 0;
    // v2：帧哈希表（每帧一个采样哈希，index = 帧号）
    let mut 帧哈希: Vec<u32> = Vec::with_capacity(total.unwrap_or(4096));
    // 微型签名（10-19）：逐帧顺带收集——暂停类型学的跨帧对拍信号
    let mut 签名v: Vec<u8> = Vec::with_capacity(total.unwrap_or(4096) * 签名字节);
    // HUD：延迟队列（帧号 + 拆好的 HUD 区）
    //
    // 延迟 = skip + 2：被跳过的帧要等**下一个采样帧**裁决（最晚 j+skip），
    // 延迟必须覆盖它，否则出队时掩码还是「未定」态。skip=2 时 = 4（原硬编码值）。
    let 延迟 = skip + 2;
    let mut p2队列: VecDeque<(usize, Vec<u8>)> = VecDeque::new();
    // HUD 结果槽：**先落槽、后回填**（所有模式统一）。
    //
    // 池化时结果乱序返回，必须按帧号重排；回填的语义与原来「出队即 push」
    // 逐位一致：要算帧用检测值并刷新「上次」，跳过帧照抄（继承）或清零。
    let mut 槽: Vec<Option<HudState>> = Vec::new();
    let mut 读秒 = 0.0f64;
    let mut 算秒 = 0.0f64;
    // 细分插桩：定位次瓶颈用（帧差状态机 / 拆帧 / NCC）
    let mut 差秒 = 0.0f64;
    let mut 拆秒 = 0.0f64;
    let mut ncc秒 = 0.0f64;
    let mut ncc次 = 0usize;
    let mut 池等秒 = 0.0f64;
    let mut 池尾秒 = 0.0f64;
    let mut 池尾起点: Option<Instant> = None;
    let mut ncc纳秒: Option<Arc<AtomicU64>> = None;
    let mut rx果: Option<std::sync::mpsc::Receiver<(usize, HudState)>> = None;

    // ── 池化管道（任务有界 = 背压；结果无界 = worker 永不因结果通道阻塞）──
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

    // ── 主循环（scope 内：池化时与 workers 并发）──
    std::thread::scope(|s| {
        if 池化 {
            for _ in 0..池线程 {
                let (Some(rx池), Some(tx果池), Some(ncc纳秒池)) =
                    (rx任务.as_ref(), tx果.as_ref(), ncc纳秒.as_ref())
                else {
                    // 池化 = true 时上面一定建好了；真出现 None 就少一个 worker，不 panic。
                    continue;
                };
                let rx任务 = Arc::clone(rx池);
                let tx果 = tx果池.clone();
                let ncc纳秒 = Arc::clone(ncc纳秒池);
                s.spawn(move || {
                    let det = match Detector::载入检测器(ncc档) {
                        Ok(d) => d,
                        Err(e) => {
                            码::记日志(码::NCC工作池失败, format!("NCC 工作池载入失败（该 worker 退出）：{e}"));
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
        // 主线程不留结果 sender 的副本（否则下面遍历 rx果 永不结束）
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
            采样签名(&buf[..PX], &mut 签名v); // 微型签名（10-19）：跨帧对拍用

            // ── 帧差路（与 `scan_small` 同一套状态机，逐行同构）──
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

            // ── HUD 路：入队 + 到期出队（延迟 = 等掩码结算，见函数文档）──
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
                                // 池化：送池（send 阻塞 = 池子背压，计入「池等秒」）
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

            // ── 进度 / 预览（单遍 = 整条进度 0..1）──
            let n = 差.len();
            if let Ok(mut g) = 共享状态.lock() {
                g.tick += 1;
                写进度(&mut g, n, total, 0.0, 1.0, 0);
                if n % 30 == 0 {
                    g.stage = crate::log_text::阶段_合并分析(n, total);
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

        // ── 收尾：把延迟队列里剩下的帧全部处理掉 ──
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
        // 断开任务管道：workers 把剩余任务算完后自然退出
        drop(tx任务.take());
        if 池化 {
            池尾起点 = Some(Instant::now());
        }
    });

    // ── 池化结果 → 落槽（按帧号，乱序到达）──
    if let Some(rx) = rx果.take() {
        for (j, h) in rx {
            填充进度槽(&mut 槽, j, h);
        }
    }
    if let Some(ns) = &ncc纳秒 {
        // 池化口径：各 worker 的 detect 累计 CPU 时长（并行时 > 墙钟）
        ncc秒 = ns.load(Ordering::Relaxed) as f64 / 1e9;
    }
    if let Some(t) = 池尾起点 {
        池尾秒 = t.elapsed().as_secs_f64();
    }

    // ── 统一回填：按帧号升序构造 HUD（与「出队即 push」的语义逐位一致）──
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
    // v2：帧哈希表写 Shared（导出侧快进锚定对位用）。
    let 表长 = 帧哈希.len();
    if let Ok(mut g) = 共享状态.lock() {
        g.帧哈希表 = 帧哈希;
    }
    if 表长 > 0 {
        码::记日志(码::分析进度快照, crate::log_text::拼装日志_帧哈希表(表长));
    }
    码::记日志(码::分析进度快照, crate::log_text::拼装日志_耗时分解("合并链", 读秒, 算秒, 读计数));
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


// ══════════════ 段版（多段合并链）══════════════
//
// 目标：把单管道合并链拆成 N 段并行（每段一个 ffmpeg），突破单进程帧级
// 并行上限（≈6.18 核）——骨架实测 4 段×8T ≈ 14.1s vs 单管道 32T 16.3s。
//
// ## 相位后置（核心设计）
//
// 段的 `-ss` 落点不可预测（历史怪癖 ±2 帧）。分片时代靠「先知道落点才能
// 喂时钟」——但那样每段都要等对齐才能处理，帧流会被背压卡死。本实现把
// **相位决策推迟到对齐之后**：
//
//   * 读帧时只做**相位无关**的预计算：d1[p]（相邻差）、dP[p]（周期差，
//     P = skip+1）、NCC **全算**（不等掩码）——全部与「哪帧是采样帧」无关；
//   * 段尾等到「锚」（上一段给的、全局已知帧号的画面）→ 缩略图 MAD 对齐
//     测出 L（本段起点在管道中的位置）→ 相位 d = f(X)、产出切片起点 = L−d；
//   * 用 d1/dP 数组**重放状态机**（与在线扫描位级一致）→ 帧差/掩码；
//   * HUD 用「全算槽 + 重放掩码」按继承语义构造。
//
// 于是**不需要缓存整段像素**（d1/dP 各 4B/帧），也不需要段间串行等待：
// 各段并行解码/预计算，锚到手后只剩数组重放（微秒级）。
//
// ## 锚
//
// 段 k−1 在**对齐后**从「末尾保留帧」里挑出「全局 S_k−1 / S_k−2」的 p1 像素，
// 经 [`锚通道`] 发给段 k——段 1 无锚（X=0 天然已知），链式总延迟 < 1ms。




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

    /// 上游失败时**必须**调用：下游会立即放弃而不是傻等超时。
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
    use crate::engine::跳帧判据::{定长, 状态窗口};

    #[test]
    fn 位深解析_常见像素格式不误报() {
        // 8bit（含名字里带数字、容易误报的）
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
        // 高位深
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

    /// **重放状态机 vs 在线参考**：同一帧序列，两条路径必须逐位一致。
    ///
    /// 参考实现逐行照抄 `scan_合并`/`scan_small` 主循环的帧差部分（帧像素操作）；
    /// 重放吃 d1/dP 预计算数组。这是「相位后置」正确性的基石测试 ——
    /// 两处逻辑互为镜像，任何一侧改动都先让这条红。
    #[test]
    fn 重放与在线状态机等价() {
        // 合成帧序列：覆盖 冻结↔运动 切换（触发回补/继承）、长冻结、随机游走
        let mut 帧们: Vec<Vec<u8>> = Vec::new();
        let 尺寸 = 16usize;
        let mut 值 = vec![100u8; 尺寸];
        for i in 0..120usize {
            let 模式 = i / 20; // 每 20 帧一段
            match 模式 {
                0 => {}                                   // 冻结（100）
                1 => 值.iter_mut().for_each(|v| *v = v.wrapping_add(1)), // 慢运动
                2 => {}                                   // 冻结（承接慢运动后的值）
                3 => {                                    // 随机游走（小幅抖动）
                    let mut x = i as u64 * 2654435761;
                    for v in 值.iter_mut() {
                        x = x.wrapping_mul(6364136223846793005).wrapping_add(1);
                        *v = (*v).wrapping_add((x >> 60) as u8 % 2);
                    }
                }
                4 => { if i == 100 { 值.iter_mut().for_each(|v| *v = 250); } } // 一次大切换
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

        // 在线参考（逐行照抄在线主循环）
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

        // d = 0（首段等价：从帧 0 起喂时钟）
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

        // 覆盖性：这条序列必须真的走到「跳过（255）」「回补」「继承」三类分支——
        // 否则测试是假阳性。
        assert!(参考掩码.iter().any(|m| !*m), "序列必须包含未分析帧");
        assert!(参考差.iter().any(|d| *d == 未知帧差), "必须出现 255 空洞");
        assert!(参考掩码.iter().filter(|m| **m).count() > 10, "采样帧太少");
        // 回补：存在某帧的差 == 与前一帧的相邻差（帧差计算）
        let mut 有回补 = false;
        for i in 2..帧们.len() {
            if 参考掩码[i] && 参考差[i] == 计算帧差(&帧们[i], &帧们[i - 1]) && 参考差[i] != 计算帧差(&帧们[i].clone(), &帧们[i].clone()) {
                有回补 = true;
                break;
            }
        }
        assert!(有回补, "序列必须触发回补分支");

        // d = 2（段中等价：跳过前 2 帧起喂）
        let (参考差2, 参考掩码2) = 参考(&帧们[2..]);
        let (重放差2, 重放掩码2) = 重放状态机(帧们.len() - 2, 2, &d1, &d周期, 跳);
        assert_eq!(参考掩码2, 重放掩码2, "d=2 掩码必须一致");
        for (i, (a, b)) in 参考差2.iter().zip(重放差2.iter()).enumerate() {
            assert_eq!(a.to_bits(), b.to_bits(), "d=2 帧 {i} 不一致：{a} vs {b}");
        }
    }

    /// 缩略图 + 找锚：带 ±4 灰阶噪声的锚必须在缓冲里正确定位。
    #[test]
    fn 找锚抗噪声定位() {
        // 三帧 400×225：帧 1 是锚的「噪声版」，其余是随机噪声帧
        let mk = |seed: u8| -> Vec<u8> {
            (0..400 * 225)
                .map(|i| seed.wrapping_add((i % 251) as u8))
                .collect()
        };
        let 帧0 = mk(30);
        let 帧1 = mk(120);
        let 帧2 = mk(200);
        // 锚 = 帧 1 + 噪声（-4..+4）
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

    /// 找锚对：静帧并列（多个 0.00）时，独立 argmin 会分叉，联合搜索必须
    /// 选到「成对一致」的位置（动漫片段4 实测故障的抽象版）。
    #[test]
    fn 找锚对_静帧并列选成对位置() {
        // 缓冲 = [谎位（锚2 同分靠前）, 杂, 真位（锚2 配 锚1@3）, 锚1, 杂]
        let 锚1 = vec![10.0f32];
        let 锚2 = vec![20.0f32];
        let 缓冲: Vec<Vec<f32>> = vec![
            vec![20.0],
            vec![77.0],
            vec![20.0],
            vec![10.0],
            vec![77.0],
        ];
        // 独立找锚：锚2 先命中 0（并列先到先得）——旧双校验 0+1 != 3 会误杀
        assert_eq!(寻找锚点(&锚2, &缓冲).0, 0);
        assert_eq!(寻找锚点(&锚1, &缓冲).0, 3);
        // 联合：必须落到 j=3（锚1@3 且 锚2@2）
        let (j, m1, m2) = 寻找锚点对(&锚1, &锚2, &缓冲).unwrap();
        assert_eq!(j, 3, "联合搜索应选成对一致的位置");
        assert!(m1 < 1e-6 && m2 < 1e-6, "两锚 MAD 都应为 0：{m1}/{m2}");
        // 缓冲不足 2 帧 → None
        assert!(寻找锚点对(&锚1, &锚2, &缓冲[..1]).is_none());
    }


    /// 拆帧：整帧 → 帧差图（上半连续）+ HUD 区（下半逐行剔除右侧 pad）。
    /// 用「值 = 行号+1」的构造帧把每个字节的落位钉死，pad 绝对不能漏进来。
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
                帧[起 + c] = 200; // pad 专用值（与行号值域 1..=150 不重叠）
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

    /// **定长（旧）**：只看"当前采样帧画面冻不冻结"，完全不看窗口另一端。
    /// 它有个已知缺口：暂停**结束**那一侧（冻结 → 运动）不会回头细看，
    /// 只能等下一次采样随机命中兜着 —— 这正是要换成"帧状态"判据的理由。
    #[test]
    fn 定长判据只看本帧状态() {
        assert!(要回补(定长, None, true), "本帧冻结 → 回补前面的帧");
        assert!(!要回补(定长, None, false), "本帧在动 → 不回补");
        // 左端是冻结、本帧在动（= 暂停刚结束）：旧判据**不**回补
        assert!(!要回补(定长, Some(true), false));
        assert!(要回补(定长, Some(false), true), "左端在动、本帧冻结 → 回补");
    }

    /// **帧状态（新）**：看窗口两端状态是否一致。
    #[test]
    fn 状态窗口判据看两端是否同态() {
        // 两端同态 → 中间没发生事 → **不查**（这就是省时间的那一条）
        assert!(!要回补(状态窗口, Some(true), true));
        assert!(!要回补(状态窗口, Some(false), false));
        // 两端不同态 → 中间一定发生了反转 → 查
        assert!(要回补(状态窗口, Some(true), false), "冻结 → 运动（暂停结束）");
        assert!(要回补(状态窗口, Some(false), true), "运动 → 冻结（暂停开始）");
        // 首窗没有左端 → 视为"不同"，安全侧多查一次
        assert!(要回补(状态窗口, None, true));
        assert!(要回补(状态窗口, None, false));
    }

    /// 新旧判据**不是**包含关系，而是互补 —— 这张表就是"换判据到底换了什么"：
    ///
    /// | 窗口 | 定长（旧） | 状态窗口（新） | 谁省 |
    /// |---|---|---|---|
    /// | 运动 → 运动 | 不查 | 不查 | 一样 |
    /// | 运动 → 冻结（暂停开始） | **查** | **查** | 一样 |
    /// | 冻结 → 运动（暂停结束） | 不查（漏！） | **查** | 新判据**更全** |
    /// | 冻结 → 冻结（暂停中） | **查**（每次都回补） | 不查（继承） | 新判据**更省** |
    ///
    /// 所以：新判据在**长暂停内部**省下大头（那里旧判据是逐帧全算的），
    /// 代价是多查"暂停刚结束"那一侧边界；而省掉的那些帧靠**继承**拿到同样的判定，
    /// 不是"放弃删除"。
    #[test]
    fn 新旧判据是互补关系() {
        // 暂停中（冻结→冻结）：旧的白算，新的跳过 —— 省时间就省在这儿
        assert!(要回补(定长, Some(true), true));
        assert!(!要回补(状态窗口, Some(true), true));
        // 暂停结束（冻结→运动）：旧的漏，新的补
        assert!(!要回补(定长, Some(true), false));
        assert!(要回补(状态窗口, Some(true), false));
        // 这两格两个判据一样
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

    /// probe 缓存：行匹配必须**全字段**对上（路径/大小/mtime），坏行不崩；
    /// 新格式带帧率（`帧数@帧率`）；老格式（只有帧数）帧率返回 0.0 = 待重探补齐。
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
        // 大小 / mtime / 路径任一不符 → 不命中（文件被动过就重探）
        assert_eq!(判断probe行命中(行, "D:\\v\\通用-1.mp4", 1, 1791611249), None);
        assert_eq!(判断probe行命中(行, "D:\\v\\通用-1.mp4", 123456, 1), None);
        assert_eq!(判断probe行命中(行, "D:\\别的.mp4", 123456, 1791611249), None);
        // 坏行 / 帧数 0 不命中也不崩
        assert_eq!(判断probe行命中("garbage", "x", 1, 1), None);
        assert_eq!(判断probe行命中("0@30|1|2|p", "p", 1, 2), None);
    }

    /// probe 缓存：同路径旧条目要被覆盖、其它视频保留、坏行丢弃。
    #[test]
    fn probe缓存合并覆盖同路径() {
        let 旧 = "111|2|3|A\n444|5|6|B\n坏行\n";
        let 新 = probe合并(旧, "999|8|7|A", "A");
        assert_eq!(新, vec!["444|5|6|B".to_owned(), "999|8|7|A".to_owned()]);
    }

    /// 地板缓存单行命中：`fps|大小|mtime|路径`；坏值（0/负/NaN/坏文本）不命中。
    #[test]
    fn 判断地板缓存行命中() {
        let 行 = "3268.4|123456|1791611249|D:\\v\\通用-1.mp4";
        assert_eq!(
            判断地板行命中(行, "D:\\v\\通用-1.mp4", 123456, 1791611249),
            Some(3268.4)
        );
        // 大小 / mtime / 路径任一不符 → 不命中
        assert_eq!(判断地板行命中(行, "D:\\v\\通用-1.mp4", 1, 1791611249), None);
        assert_eq!(判断地板行命中(行, "D:\\v\\通用-1.mp4", 123456, 1), None);
        assert_eq!(判断地板行命中(行, "D:\\别的.mp4", 123456, 1791611249), None);
        // 坏 fps 值（0 / 负 / NaN / 坏文本）不命中也不崩
        assert_eq!(判断地板行命中("0|1|2|p", "p", 1, 2), None);
        assert_eq!(判断地板行命中("-5|1|2|p", "p", 1, 2), None);
        assert_eq!(判断地板行命中("NaN|1|2|p", "p", 1, 2), None);
        assert_eq!(判断地板行命中("abc|1|2|p", "p", 1, 2), None);
    }

    /// v2：采样哈希（确定性 / 采样敏感性 / 短 buf 安全）。
    #[test]
    fn v2_采样哈希() {
        let 帧 = vec![128u8; 合并帧字节];
        let h = 采样哈希(&帧);
        assert_eq!(采样哈希(&帧), h, "同输入必须同哈希");
        // 采样行（0/23/46…）内改 1 字节 → 变
        let mut 帧2 = 帧.clone();
        帧2[100] ^= 0xFF;
        assert_ne!(采样哈希(&帧2), h, "采样行内改动必须改变哈希");
        // 非采样行（行 1）改动 → 不变（采样性质，文档化取舍：20 帧连续
        // 指纹对位由其余帧兜住单帧非采样差异）
        let mut 帧3 = 帧.clone();
        帧3[400 + 10] ^= 0xFF;
        assert_eq!(采样哈希(&帧3), h);
        // 短 buf（残帧）不 panic：不足一行采样 → 空哈希 = 1
        assert_eq!(采样哈希(&帧[..100]), 1);
    }
}

// 外部仍从这里取：HUD 扫描 / 段扫描 / 签名与响度
pub use self::hud_scan::{取hud帧, scan_hud, scan_hud_池};
pub use self::segment::{scan_合并_段, 段扫描产物, 锚通道};
pub use self::signature::{
    采样哈希, 采样签名, 签名相邻差, 音频响度, 响度底dB, 响度顶dB, 签名字节,
};
