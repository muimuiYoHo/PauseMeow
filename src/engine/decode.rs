//! ffmpeg 解码封装：探测、按帧流式读取、两遍扫描。
//!
//! ⚠️ 所有读取都走 `BufReader::read_exact` —— 管道 `read` 允许短读，
//! 若按缓冲区长度自行切帧，一次短读就会让之后所有帧整体错位（收到剪切过的图）。
//! 这个坑在 Python 探针里真实踩到过。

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

/// **v2 采样哈希（2026-10-17）**：对 400×375 的合并帧做「17 行均匀采样
/// （行 0, 23, 46, …, 368，每行 400B）」的 adler32。
///
/// 用途：把「导出侧的 `-ss` 快进流」与「分析口径的帧号」对齐（见
/// `export::快进锚定`）。**分析链与导出探测两侧使用同一函数**——哈希口径
/// 完全一致。
///
/// 为什么采样而不是全帧哈希：全帧 md5/adler32 对全片 ~88GB 帧数据太贵
/// （秒~十秒级）；17 行采样 = 6.8KB/帧、全片 ~193MB（~0.1s 量级），而
/// 导出侧的对位判据是「**连续 20 帧指纹全等**」——单帧采样到非采样区的
/// 差异会被其余帧兜住，判别强度足够。
///
/// （历史：2026-10-17 首版曾用「管道挂 showinfo 收集」——实锤 ffmpeg_mui
/// （min 构建）**没有 showinfo 滤镜**，而 mui 是分析链首选引擎——方案整体
/// 改为本函数，零滤镜依赖、全引擎通用。）
pub fn 采样哈希(帧: &[u8]) -> u32 {
    const MOD: u32 = 65521;
    let mut a: u32 = 1;
    let mut b: u32 = 0;
    let mut n: u32 = 0; // zlib 风格延迟取模计数（每 5552 字节取一次）
    let mut 行 = 0usize;
    while 行 < 375 {
        let 起 = 行 * 400;
        let 终 = 起 + 400;
        if 终 > 帧.len() {
            break;
        }
        for &x in &帧[起..终] {
            a += x as u32;
            b += a;
            n += 1;
            if n == 5552 {
                a %= MOD;
                b %= MOD;
                n = 0;
            }
        }
        行 += 23; // 0, 23, …, 368 → 共 17 行
    }
    ((b % MOD) << 16) | (a % MOD)
}

/// **微型签名（2026-10-19，暂停类型学）**：把 400×225 帧差图缩成 **16×9 灰度
/// 块均值**（每块 25×25 采 5×5=25 个点）——**144 字节/帧**，全片 28432 帧 ≈ 4MB。
///
/// 用途：分析结束后对「暂停段」做**跨帧对拍**（段前帧 vs 恢复帧），支撑
/// 「无效 = 前后冻结 / 跳跃 = 前后大变」判定（漏删率优化核心信号）。
/// 与 [`采样哈希`] 同哲学：读帧循环里顺带算（≈3600 次读/帧），不重解一遍。
///
/// ⚠️ 尺度提醒：签名域 MAD 与 160×90 灰度域**不同源**——阈值（冻结 ≤5 等）
///    需按实跑输出校准（三样本金标：2.31 / 8.20 / 2.89 / 3.36 @160×90）。
pub const 签名字节: usize = 16 * 9;

/// 把一帧（400×225 灰度，帧差图）的微型签名追加到 `out`。
pub fn 采样签名(帧: &[u8], out: &mut Vec<u8>) {
    for by in 0..9usize {
        for bx in 0..16usize {
            let mut s = 0u32;
            for yy in 0..5usize {
                let y = by * 25 + yy * 5;
                let 行 = y * 400 + bx * 25;
                s += 帧[行] as u32
                    + 帧[行 + 5] as u32
                    + 帧[行 + 10] as u32
                    + 帧[行 + 15] as u32
                    + 帧[行 + 20] as u32;
            }
            out.push((s / 25) as u8);
        }
    }
}

/// **相邻帧差（签名域）**：第 `i` 帧与其前一帧的签名 MAD（144 字节平均绝对差）。
///
/// 为什么单开一个：**跳帧分析时 `diffs` 里非采样帧是「继承值」**（省 64% 的代价），
/// 用它数「头尾冻长 / 段内活动」会被继承值污染 —— 实测 GUI 默认 skip=2 时
/// 通用-1 的分类分布整个跑偏（杂鱼 83 vs 逐帧的 21）。签名是**逐帧真值**，
/// 且已在读帧循环里免费采好，用它数才不受跳帧影响。
pub fn 签名相邻差(签名: &[u8], i: usize) -> Option<f32> {
    let bs = 签名字节;
    if i == 0 || 签名.len() < (i + 1) * bs {
        return None;
    }
    let a = &签名[(i - 1) * bs..i * bs];
    let b = &签名[i * bs..(i + 1) * bs];
    let mut acc = 0u32;
    for k in 0..bs {
        acc += (a[k] as i32 - b[k] as i32).unsigned_abs();
    }
    Some(acc as f32 / bs as f32)
}

/// **两帧签名的 MAD**（0..255 域，144 字节）。签名不可用返回 None。
///
/// 用于「段内某帧与段首/段尾的距离」——比相邻帧差更稳：暂停屏的物理特征是
/// **画面完全不变**（与段首差≈0），战斗画面每帧都在动（差会累积）。相邻帧差
/// 则会被单帧噪声打断（16×9 太粗，实测 3.6% 的冻结帧仍被误判为活动）。
pub fn 签名帧距(签名: &[u8], i: usize, j: usize) -> Option<f32> {
    let bs = 签名字节;
    let m = i.max(j);
    if 签名.len() < (m + 1) * bs {
        return None;
    }
    let a = &签名[i * bs..(i + 1) * bs];
    let b = &签名[j * bs..(j + 1) * bs];
    let mut acc = 0u32;
    for k in 0..bs {
        acc += (a[k] as i32 - b[k] as i32).unsigned_abs();
    }
    Some(acc as f32 / bs as f32)
}

/// 响度可视化的 dB 区间：**底 → 0（不画），顶 → 1（满格）**。
///
/// ⚠️ 2026-10-17 底从 −50 放宽到 **−65**——用户反馈「一些地方有声音但太小
/// 导致没有响度信息」；−65 dB 已属"安静但可闻"，再往下基本就是数字静音。
#[allow(non_upper_case_globals)]
pub const 响度底dB: f32 = -65.0;
#[allow(non_upper_case_globals)]
pub const 响度顶dB: f32 = -8.0;

/// **音频响度序列**（时间轴音频轨渲染用，2026-10-17）。
///
/// 用户报「音频序列没有响度，推测音频被丢弃」——此前只是预留空表，现在真算：
/// 把音频解成**单声道 8kHz s16**（`-vn -ac 1 -ar 8000` → WAV，数据量 ≈ 16KB/s，
/// 15 分钟片 ≈ 14MB，全片解码 1 秒级），再按**逐帧时间窗**算 RMS → 归一化 0..1：
/// `响度底dB → 0，响度顶dB → 1`（区间常量见上）。
///
/// 无音频流 / 解码失败 / 引擎不支持 → 空表（轨道只画底色，不报错）。
pub fn 音频响度(ffmpeg: &str, video: &str, fps: f32, 帧数: usize) -> Vec<f32> {
    use std::process::{Command, Stdio};
    if 帧数 == 0 {
        return Vec::new();
    }
    let mut child = match Command::new(ffmpeg)
        .args(["-hide_banner", "-loglevel", "error", "-nostdin"])
        .args(["-i", video, "-vn", "-ac", "1", "-ar", "8000"])
        .args(["-c:a", "pcm_s16le", "-f", "wav", "pipe:1"])
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
    {
        Ok(c) => c,
        Err(_) => return Vec::new(),
    };
    let mut 数据: Vec<u8> = Vec::new();
    if let Some(mut o) = child.stdout.take() {
        use std::io::Read;
        let _ = o.read_to_end(&mut 数据);
    }
    let _ = child.wait();
    if 数据.len() < 44 {
        return Vec::new();
    }
    // 解析 WAV：从 offset 12 起走 chunk（8 字节头 + 载荷，奇数长补 1），找 "data"
    let mut 起 = None;
    let mut i = 12usize;
    while i + 8 <= 数据.len() {
        let id = &数据[i..i + 4];
        let sz = u32::from_le_bytes([数据[i + 4], 数据[i + 5], 数据[i + 6], 数据[i + 7]])
            as usize;
        if id == b"data" {
            起 = Some(i + 8);
            break;
        }
        i += 8 + sz + (sz & 1);
    }
    let Some(起) = 起 else { return Vec::new() };
    let 样本: Vec<i16> = 数据[起..]
        .chunks_exact(2)
        .map(|c| i16::from_le_bytes([c[0], c[1]]))
        .collect();
    if 样本.is_empty() {
        return Vec::new();
    }
    let fps = if fps > 0.0 { fps } else { 30.0 };
    let 每帧样本 = 8000.0f64 / fps as f64;
    let mut 出 = Vec::with_capacity(帧数);
    for f in 0..帧数 {
        let a = (f as f64 * 每帧样本) as usize;
        let b = (((f + 1) as f64 * 每帧样本) as usize).min(样本.len());
        if a >= b {
            出.push(0.0);
            continue;
        }
        let mut 和 = 0.0f64;
        for s in &样本[a..b] {
            let v = *s as f64 / 32768.0;
            和 += v * v;
        }
        let rms = (和 / (b - a) as f64).sqrt();
        let db = 20.0 * (rms.max(1e-6)).log10();
        let 区间 = (响度顶dB - 响度底dB) as f64;
        let v = ((db - 响度底dB as f64) / 区间).clamp(0.0, 1.0) as f32;
        出.push(v);
    }
    出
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
                let rx任务 = Arc::clone(rx任务.as_ref().unwrap());
                let tx果 = tx果.as_ref().unwrap().clone();
                let ncc纳秒 = Arc::clone(ncc纳秒.as_ref().unwrap());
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

/// 段的对齐结果（见各字段文档）。
#[derive(Clone, Copy, Debug, Default)]
pub struct 段落点 {
    /// 管道第 0 帧的全局帧号
    pub 首帧: i64,
    /// 段起点 S 在管道中的位置
    pub 起点: usize,
    /// 时钟相位（喂时钟的起始管道帧号）
    pub 相位: usize,
}

/// 段扫描的产出（产出区 = 全局 `[S, S+实产)`）。
#[derive(Default)]
pub struct 段扫描产物 {
    pub 差: Vec<f32>,
    pub 掩码: Vec<bool>,
    /// 产出区 HUD（`要hud=false` 时为空）
    pub hud: Vec<HudState>,
    /// 产出区微型签名（[`签名字节`] B/帧；与产出帧一一对应；10-19）
    pub 签名: Vec<u8>,
    pub 对齐: 段落点,
    pub 读计数: usize,
    /// 诊断：读帧累计秒（`read_exact` 阻塞 = 等解码 + 管道传输）
    pub 读帧秒: f64,
    /// 诊断：本地计算累计秒（拆帧 + 差分 + NCC 送池）
    pub 本地秒: f64,
    /// 诊断：段尾收尾秒（EOF 回退 + 收 NCC + 对齐 + 重放 + 切片 + 锚）
    pub 收尾秒: f64,
}

/// 段间锚通道：上游发布「全局 S−1 / S−2 的画面」，下游等待取用。
pub struct 锚通道 {
    槽: Mutex<Option<Result<(Vec<u8>, Vec<u8>), String>>>,
    变: Condvar,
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

/// 缩略图：400×225 裁到 220 行后按 10×10 块平均 → 22×40 = 880 维。
///
/// 为什么要缩略：`-ss` 的像素与顺序解码有 ±4 灰阶噪声（11 万像素级），
/// 精确哈希找不到唯一匹配；缩略图 + MAD 最近邻是稳健的（β 离线验证过）。
fn 取缩略图(p1: &[u8]) -> Vec<f32> {
    let mut out = vec![0f32; 22 * 40];
    for br in 0..22usize {
        for bc in 0..40usize {
            let mut acc = 0u32;
            for r in 0..10usize {
                let 行 = br * 10 + r;
                let 起 = 行 * 400 + bc * 10;
                for c in 0..10usize {
                    acc += p1[起 + c] as u32;
                }
            }
            out[br * 40 + bc] = acc as f32 / 100.0;
        }
    }
    out
}

/// 在缓冲缩略图里为锚缩略图找最近邻（MAD）。返回 `(位置, MAD)`。
fn 寻找锚点(锚缩: &[f32], 缓冲缩: &[Vec<f32>]) -> (usize, f32) {
    let mut 最佳 = (0usize, f32::MAX);
    for (j, fr) in 缓冲缩.iter().enumerate() {
        let mut acc = 0f32;
        for k in 0..锚缩.len() {
            acc += (锚缩[k] - fr[k]).abs();
        }
        let v = acc / 锚缩.len() as f32;
        if v < 最佳.1 {
            最佳 = (j, v);
        }
    }
    最佳
}

/// **锚对联合搜索**（2026-10-17 修「锚双校验失败 → 段版回退」）。
///
/// 旧版：两个锚**各自** argmin，再检查「锚2 位置 = 锚1 位置 − 1」。静帧场景下
/// 相邻多帧内容几乎全同（MAD 全 0.00 并列），两个 argmin 会各自挑到**不同
/// 偏移**，双校验就误杀——动漫片段4 实测：锚1@21（对，seek 落点精确）、锚2 在
/// 18/19/20 三个 0.00 并列里「先到先得」挑了 18 → 白白回退单管道（+35s）。
///
/// 这里把「成对约束」放进搜索本身：给「锚1@j 且 锚2@j−1」**整对**打分取最小，
/// 并列时自动落到一致的偏移（实测该案例 j=21 得分 0.000 精确命中真位）。
/// 返回 `(j, 锚1 的 MAD, 锚2 的 MAD)`；`j` = 锚1（全局 S′−1）在缓冲里的位置；
/// 缓冲不足 2 帧返回 None。
fn 寻找锚点对(锚1缩: &[f32], 锚2缩: &[f32], 缓冲缩: &[Vec<f32>]) -> Option<(usize, f32, f32)> {
    if 缓冲缩.len() < 2 {
        return None;
    }
    let 单mad = |a: &[f32], b: &[f32]| -> f32 {
        let mut acc = 0f32;
        for k in 0..a.len() {
            acc += (a[k] - b[k]).abs();
        }
        acc / a.len().max(1) as f32
    };
    let mut 最佳: Option<(usize, f32, f32)> = None;
    for j in 1..缓冲缩.len() {
        let m1 = 单mad(锚1缩, &缓冲缩[j]);
        let m2 = 单mad(锚2缩, &缓冲缩[j - 1]);
        if 最佳.map_or(true, |(_, b1, b2)| m1 + m2 < b1 + b2) {
            最佳 = Some((j, m1, m2));
        }
    }
    最佳
}

/// **状态机重放**（数组版）——把在线帧差状态机的像素操作翻译成查表操作。
///
/// 输入按**管道下标**索引：
/// * `相邻差[p]` = `|帧[p] − 帧[p−1]|`（回补帧 + 首两帧特例用）
/// * `周期差[p]` = `|帧[p] − 帧[p−周期]|`（采样帧用；周期 = skip+1）
///
/// 重放从管道帧 `d` 起（时钟局部下标 0），与 [`scan_小`]/`scan_合并` 的
/// 在线逻辑**逐位一致**（见 `mod tests` 的等价性单测 + 端到端 cmp 验收）。
///
/// ⚠️ 任何逻辑改动必须**同时**同步在线版（两处是镜像）。
pub fn 重放状态机(
    局部帧数: usize,
    相位: usize,
    相邻差: &[f32],
    周期差: &[f32],
    跳: 跳帧参,
) -> (Vec<f32>, Vec<bool>) {
    let skip = 跳.窗口;
    let 步长 = 跳.子步长.max(1);
    let 冻结阈值 = 跳.冻结阈值;
    let mut 差: Vec<f32> = vec![未知帧差; 局部帧数];
    let mut 掩码: Vec<bool> = vec![false; 局部帧数];
    let mut 跳过剩余 = 0usize;
    let mut 待补: Vec<usize> = Vec::new();
    let mut 上一状态: Option<bool> = None;
    let mut 基准差: f32 = 0.0;
    for i in 0..局部帧数 {
        let p = 相位 + i;
        // ── 采样判决（镜像 跳帧器::喂）──
        let 采样 = if i == 0 {
            true
        } else if 跳过剩余 > 0 {
            跳过剩余 -= 1;
            待补.push(i);
            false
        } else {
            跳过剩余 = skip;
            true
        };
        if 采样 {
            // 采样帧差：局部 0 = 首帧特例（基准 None → 0.0）；
            // 局部 1 = 与上一帧差（d1）；其余 = 与 P 帧前（上一个采样帧）差（dP）。
            let cur = if i == 0 {
                0.0
            } else if i == 1 {
                相邻差[p]
            } else {
                周期差[p]
            };
            差[i] = cur;
            掩码[i] = true;
            let 本状态 = cur < 冻结阈值;
            let 中间 = std::mem::take(&mut 待补);
            let 上一差 = 基准差;
            let 要查 = 要回补(跳.判据, 上一状态, 本状态);
            上一状态 = Some(本状态);
            if 要查 {
                for (位置, j) in 中间.iter().enumerate() {
                    let j = *j;
                    if 位置 % 步长 == 0 {
                        // 回补 = 帧[j] 与帧[j−1] 的相邻差。
                        // 在线版「环里找 j / j−1」在环容 = skip+2 内恒成功
                        // （待补最深 j−1 ≥ i−skip−1，环恰覆盖），故此处直接查表。
                        差[j] = 相邻差[相位 + j];
                        掩码[j] = true;
                    } else if 跳.继承未分析() {
                        差[j] = 上一差;
                    }
                }
            } else if 跳.继承未分析() {
                for j in &中间 {
                    差[*j] = 上一差;
                }
            }
            基准差 = cur;
        }
    }
    (差, 掩码)
}

/// 段版合并链扫描：一段一个 ffmpeg，产出全局 `[S, S+实产)` 的帧差/掩码/HUD。
///
/// 见模块头「段版（多段合并链）」的设计。要点：
/// * 全程流式，只存 `d1/dP`（4B/帧）+ 开头 96 帧缩略 + 末尾 32 帧 p1；
/// * `锚入` 到手后缩略图 MAD 对齐（双校验），失败即 `Err`（调用方回退单管道）；
/// * 对齐后重放 + 切片；`锚出` 把「全局 S′−1 / S′−2」画面发布给下一段。
///
/// `解码参数前` = 放在 `-i` 之前的参数（`-threads`、非首段的 `-ss`）；
/// `取帧数` = `-frames:v`（放 `-i` 之后，见 [`spawn_段`]）。
#[allow(clippy::too_many_arguments)]
pub fn scan_合并_段(
    共享状态: &Arc<Mutex<Shared>>,
    ffmpeg: &str,
    video: &str,
    vf: &str,
    段起点: usize,
    段长: usize,
    下一段起点: Option<usize>,
    段序: usize,
    总帧: usize,
    跳: 跳帧参,
    要hud: bool,
    ncc档: crate::engine::hud::计算硬件,
    池线程: usize,
    解码参数前: &[String],
    取帧数: usize,
    继承: bool,
    锚入: Option<&锚通道>,
    锚出: Option<&锚通道>,
    out: &mut 段扫描产物,
) -> Result<(), String> {
    let skip = 跳.窗口;
    let 周期 = skip + 1;
    let 开头缓冲帧数 = 96usize;
    let 末尾保留帧数 = 32usize;

    use std::sync::mpsc::{channel, sync_channel, Receiver, Sender, SyncSender};
    let 池化 = 要hud && 池线程 >= 2;

    // ── 段内时间线（ZT_TIMELINE=1 时打印到 stderr；性能分析用）──
    // 段的一生 = 启动（spawn→首帧读完，含进程装载/seek/首批解码）
    //          + 读循环（读阻塞 ‖ 本地预计算）
    //          + 收尾（EOF 回退 + 收 NCC + 对齐 + 重放 + 切片 + 锚）
    let 计时线 = std::env::var_os("ZT_TIMELINE").is_some();
    let t派出 = Instant::now();
    let mut 首读秒: Option<f64> = None;

    let mut child = spawn_段(ffmpeg, video, vf, 解码参数前, 取帧数)?;
    let Some(stdout) = child.stdout.take() else {
        return Err("ffmpeg 没有给出标准输出".into());
    };
    // 诊断档：并发收段进程 stderr（info 日志 + bench 行），结束一起打出来
    let mut 诊断线程 = None;
    if 计时线 {
        if let Some(mut err) = child.stderr.take() {
            诊断线程 = Some(std::thread::spawn(move || {
                let mut s = String::new();
                let _ = err.read_to_string(&mut s);
                s
            }));
        }
    }
    let mut r = BufReader::with_capacity(1 << 20, stdout);
    let mut buf = vec![0u8; 合并帧字节];
    let mut 开头缩略: Vec<Vec<f32>> = Vec::with_capacity(开头缓冲帧数);
    let mut 末尾环: VecDeque<(usize, Vec<u8>)> = VecDeque::new();
    let mut 小环: VecDeque<(usize, Vec<u8>)> = VecDeque::new();
    let mut 相邻差: Vec<f32> = Vec::with_capacity(取帧数);
    let mut 周期差: Vec<f32> = Vec::with_capacity(取帧数);
    // 微型签名（10-19）：逐读帧顺带收集；收尾按「起点 + k」切片（见收尾注释）
    let mut 签名v: Vec<u8> = Vec::with_capacity(取帧数 * 签名字节);
    let mut 读计数 = 0usize;
    let mut 槽: Vec<Option<HudState>> = Vec::new();

    // NCC 池（任务有界 = 背压；结果无界 = 防死锁；同 `scan_合并`）
    let mut tx任务: Option<SyncSender<(usize, Vec<u8>)>> = None;
    let mut tx果: Option<Sender<(usize, HudState)>> = None;
    let mut rx任务: Option<Arc<Mutex<Receiver<(usize, Vec<u8>)>>>> = None;
    let mut rx果: Option<Receiver<(usize, HudState)>> = None;
    if 池化 {
        let (t, r2) = sync_channel::<(usize, Vec<u8>)>(256);
        let (t2, r3) = channel::<(usize, HudState)>();
        tx任务 = Some(t);
        rx任务 = Some(Arc::new(Mutex::new(r2)));
        tx果 = Some(t2);
        rx果 = Some(r3);
    }

    // ── 流式循环（scope 内：NCC workers 与读取并发）──
    let mut 读帧累计 = 0.0f64;
    let mut 本地累计 = 0.0f64;
    std::thread::scope(|s| {
        if 池化 {
            for _ in 0..池线程 {
                let rx任务 = Arc::clone(rx任务.as_ref().unwrap());
                let tx果 = tx果.as_ref().unwrap().clone();
                s.spawn(move || {
                    let det = match Detector::载入检测器(ncc档) {
                        Ok(d) => d,
                        Err(e) => {
                            码::记日志(码::NCC工作池失败, format!("段内 NCC 池载入失败（该 worker 退出）：{e}"));
                            return;
                        }
                    };
                    loop {
                        let 活 = rx任务.lock().unwrap_or_else(|e| e.into_inner()).recv();
                        let Ok((p, p2d)) = 活 else { break };
                        let h = det.detect(&p2d, 360, 150);
                        if tx果.send((p, h)).is_err() {
                            break;
                        }
                    }
                });
            }
        }
        drop(tx果.take());

        loop {
            let 轮起 = Instant::now();
            if r.read_exact(&mut buf).is_err() {
                break;
            }
            let 读到 = 轮起.elapsed().as_secs_f64();
            读帧累计 += 读到;
            let p = 读计数;
            读计数 += 1;
            if p == 0 {
                首读秒 = Some(t派出.elapsed().as_secs_f64());
            }
            // 诊断（ZT_SEGDIAG=1）：段 4 附近逐帧 hash（定位「Rust 读到的帧」与 CLI 的差异）
            if 段起点 > 20000 && p < 4 && std::env::var_os("ZT_SEGDIAG").is_some() {
                let h: u64 = buf.iter().fold(0u64, |a, &b| a.wrapping_mul(31).wrapping_add(b as u64));
                eprintln!("[FRAMEHASH] 段S={} idx={} hash={:016x} 首16B={:02x?}", 段起点, p, h, &buf[..16]);
            }
            let p1 = &buf[..PX];
            采样签名(p1, &mut 签名v); // 微型签名（10-19）：逐读帧收集

            // 相邻差[p] = |帧[p] − 帧[p−1]|；周期差[p] = |帧[p] − 帧[p−周期]|
            // （相位无关的预计算——重放阶段按对齐结果选用）
            let 邻 = 小环
                .back()
                .filter(|(q, _)| *q + 1 == p)
                .map(|(_, v)| 计算帧差(p1, v))
                .unwrap_or(0.0);
            let 周 = if p >= 周期 {
                小环
                    .iter()
                    .find(|(q, _)| *q + 周期 == p)
                    .map(|(_, v)| 计算帧差(p1, v))
                    .unwrap_or(0.0)
            } else {
                0.0
            };
            相邻差.push(邻);
            周期差.push(周);
            小环.push_back((p, p1.to_vec()));
            while 小环.len() > 周期 + 1 {
                小环.pop_front();
            }

            if p < 开头缓冲帧数 {
                开头缩略.push(取缩略图(p1));
            }
            末尾环.push_back((p, p1.to_vec()));
            while 末尾环.len() > 末尾保留帧数 {
                末尾环.pop_front();
            }

            if 要hud {
                let mut p2 = vec![0u8; HUD_BYTES];
                拆_hud(&buf, &mut p2);
                if let Some(tx) = &tx任务 {
                    let _ = tx.send((p, p2));
                }
            }

            if let Ok(mut g) = 共享状态.lock() {
                g.tick += 1;
                // 段版进度（2026-10-17「前后抽搐」→ 同日二次修正「一半就走完 /
                // 帧率只显示 700+」）：本段只写**自己的槽**——值是「**本段已读
                // 帧数**」（局部计数）。总进度 = 各段之和 ÷ 总帧 = **真实总进度**；
                // 单段单调 ⇒ 求和单调（不抽搐、也不假性到顶）。
                // ⚠️ 此前用「各段取 min」：min 实际等于**段1 的绝对位置**——段1
                //    读满也只到总帧的 1/段数，进度条走到 ~1/4~1/2 就悬停、随后
                //    直接跳到完成；而状态栏「帧/s」= 进度增量×总帧 ⇒ 只显示单段
                //    速率（4 段时约真实总量的 1/4——用户实测显示 700+，真实 ~2.8k）。
                g.段进度[段序.min(7)] = p as f32;
                if g.段数 > 0 {
                    let n = g.段数.min(8);
                    let mut s = 0.0f32;
                    for k in 0..n {
                        s += g.段进度[k];
                    }
                    g.progress = (s / 总帧.max(1) as f32).clamp(0.0, 0.98);
                }
            }
            本地累计 += 轮起.elapsed().as_secs_f64() - 读到;
        }
        drop(tx任务.take());
    });
    let 读毕秒 = t派出.elapsed().as_secs_f64();

    // ── 收尾计时：EOF 回退 + 收 NCC + 对齐 + 重放 + 切片 + 锚 ──
    let t收尾 = Instant::now();

    // ── EOF 残帧回退 ──
    //
    // seek 路径到 EOF 会多吐一个**与末帧完全相同的重复残帧**（failed/seg 时代
    // 的实证现象；单片无 seek 无此现象）。不丢它：① 末段产出会多 1 帧；
    // ② 残帧（相邻差 0）若落在采样点上，会把末尾本应悬空的窗错误结算成
    // 「冻结」——与单片不一致（实测末尾 3 行差异 + 冻结 2708 vs 2705）。
    //
    // 只在「EOF 截断」（实际读到的 < 请求的 `-frames:v`）时检查，且**只丢最后
    // 1 帧**：真视频的连续相同帧只可能被误丢最后一帧，方向是「漏分析」= 安全侧。
    // 丢帧后重放范围自动缩短，末尾悬空窗自然回到 255/false，与单片一致。
    if 读计数 < 取帧数 && 读计数 >= 2 {
        let 末帧 = 末尾环
            .iter()
            .find(|(q, _)| *q == 读计数 - 1)
            .map(|(_, v)| v.clone());
        let 前帧 = 末尾环
            .iter()
            .find(|(q, _)| *q == 读计数 - 2)
            .map(|(_, v)| v.clone());
        if let (Some(a), Some(b)) = (末帧, 前帧) {
            if a == b {
                读计数 -= 1;
                相邻差.pop();
                周期差.pop();
            }
        }
    }

    let t_eof = t收尾.elapsed();

    // ── 收 NCC 结果（乱序 → 按帧号落槽）──
    if 要hud {
        if let Some(rx) = rx果.take() {
            for (p, h) in rx {
                填充进度槽(&mut 槽, p, h);
            }
        }
        let 缺 = (0..读计数)
            .filter(|p| 槽.get(*p).map_or(true, |o| o.is_none()))
            .count();
        if 缺 > 0 {
            let _ = child.wait();
            return Err(format!("段内 NCC 结果缺失 {缺} 帧"));
        }
    }
    let t_ncc = t收尾.elapsed();
    let _ = child.wait();
    let t_wait = t收尾.elapsed();

    // ── 对齐 ──
    let 对齐 = if 段起点 == 0 {
        // 首段从全局帧 0 起（无 -ss）——首帧=0、起点=0、相位=0 天然已知
        段落点 { 首帧: 0, 起点: 0, 相位: 0 }
    } else {
        let 锚 = 锚入
            .ok_or_else(|| "段需要锚但未提供".to_string())?
            .等待完成(std::time::Duration::from_secs(300))?;
        let 锚1缩 = 取缩略图(&锚.0);
        let 锚2缩 = 取缩略图(&锚.1);
        // 成对联合搜索（2026-10-17）——见 `找锚对` 文档：静帧并列时两个独立
        // argmin 会挑到不同偏移，旧「双校验」要相邻就误杀（动漫片段4 实测）。
        let Some((pos, mad, mad2)) = 寻找锚点对(&锚1缩, &锚2缩, &开头缩略) else {
            return Err("锚搜索失败：开头缓冲不足 2 帧".to_string());
        };
        if mad > 3.0 || mad2 > 3.0 {
            return Err(format!("锚匹配质量过低：MAD {mad:.2}/{mad2:.2}"));
        }
        let 起点 = pos + 1;
        if !(8..=64).contains(&起点) {
            return Err(format!("对齐位置 {起点} 超出合理范围 [8,64]"));
        }
        let 首帧 = 段起点 as i64 - 起点 as i64;
        // 相位：让「管道第 相位 帧」扮演全局帧 0 的角色（≡0 mod 周期）——
        // 即 (首帧 + 相位) ≡ 0 (mod 3)，也即 相位 = (−首帧) mod 3。
        let 相位 = ((3 - 首帧.rem_euclid(3)) % 3) as usize;
        段落点 { 首帧, 起点, 相位 }
    };
    let t_align = t收尾.elapsed();

    // ── 诊断（ZT_SEGDIAG=1）：对齐参数 + 相邻/周期差关键区（stderr，绕过日志队列）──
    if std::env::var_os("ZT_SEGDIAG").is_some() {
        eprintln!(
            "[SEGDIAG] S={} 读计数={} 起点={} 相位={} 首帧={}",
            段起点, 读计数, 对齐.起点, 对齐.相位, 对齐.首帧
        );
        let 片: Vec<String> = (0..48usize)
            .filter(|i| *i < 相邻差.len())
            .map(|i| format!("{}:{:.6}/{:.6}", i, 相邻差[i], 周期差[i]))
            .collect();
        eprintln!("[SEGDIAG] S={} 邻/周[0..48]: {}", 段起点, 片.join(" "));
    }

    // ── 重放 + 切片 ──
    let (差v, 掩码v) = 重放状态机(
        读计数.saturating_sub(对齐.相位),
        对齐.相位,
        &相邻差,
        &周期差,
        跳,
    );
    let 起点局部 = 对齐.起点 as i64 - 对齐.相位 as i64;
    if 起点局部 < 0 {
        return Err(format!(
            "产出起点为负（起点={} 相位={}）",
            对齐.起点, 对齐.相位
        ));
    }
    let 起点局部 = 起点局部 as usize;
    if 起点局部 >= 差v.len() {
        return Err(format!(
            "产出起点越界（{起点局部} ≥ {}，读 {读计数} 帧）",
            差v.len()
        ));
    }
    let 实产 = 段长.min(差v.len() - 起点局部);
    if 实产 < 段长 && 下一段起点.is_some() {
        return Err(format!("段产出不足：{实产}/{段长}（非末段不允许截断）"));
    }

    // ── HUD：全算槽 + 重放掩码 → 继承语义（与在线版逐位同构）──
    let mut hud: Vec<HudState> = Vec::new();
    if 要hud {
        let mut h: Vec<HudState> = Vec::with_capacity(差v.len());
        let mut 上次 = HudState::default();
        for (i, m) in 掩码v.iter().enumerate() {
            let p = 对齐.相位 + i;
            if *m {
                let v = 槽[p].ok_or_else(|| format!("NCC 结果缺失 @{p}"))?;
                上次 = v;
                h.push(v);
            } else if 继承 {
                h.push(上次);
            } else {
                h.push(HudState::default());
            }
        }
        hud = h[起点局部..起点局部 + 实产].to_vec();
    }

    // ── 锚发布：把「全局 S′−1 / S′−2」的画面交给下一段 ──
    if let Some(通道) = 锚出 {
        let 下一起点 = 下一段起点.ok_or_else(|| "要求发锚但没有下一段".to_string())?;
        let i1 = (下一起点 as i64 - 1) - 对齐.首帧;
        let i2 = i1 - 1;
        let 取 = |下标: i64| -> Option<Vec<u8>> {
            末尾环
                .iter()
                .find(|(q, _)| *q as i64 == 下标)
                .map(|(_, v)| v.clone())
        };
        match (取(i1), 取(i2)) {
            (Some(a), Some(b)) => 通道.发布消息((a, b)),
            _ => {
                let 起 = 末尾环.front().map(|(q, _)| *q).unwrap_or(0);
                通道.发布失败(format!("锚帧不在保留区：需要 {i1}，保留自 {起}"));
                return Err(format!("锚帧 {i1} 不在末尾保留区"));
            }
        }
    }

    out.差 = 差v[起点局部..起点局部 + 实产].to_vec();
    out.掩码 = 掩码v[起点局部..起点局部 + 实产].to_vec();
    out.hud = hud;
    // 微型签名切片（10-19）：产出第 k 帧 ↔ 读帧「对齐.起点 + k」。
    // ⚠️ 别改成 `起点局部`（= 起点 − 相位）——实测会错位：s3 第二块的 cross 从
    //    2.08（与离线 160×90 真值 3.36 同量级）跳到 30.8，分类从「无效」变「杂鱼」。
    //    `差` 用 `起点局部` 是对的（读帧序列 → 产出帧序列），但签名按**绝对帧号**排，
    //    两者起点语义不同，不要「顺手统一」。
    let 签起 = 对齐.起点 * 签名字节;
    let 签终 = 签起 + 实产 * 签名字节;
    if 签终 > 签名v.len() {
        return Err(format!("签名切片越界（{签终} > {}）", 签名v.len()));
    }
    out.签名 = 签名v[签起..签终].to_vec();
    out.对齐 = 对齐;
    out.读计数 = 读计数;
    out.读帧秒 = 读帧累计;
    out.本地秒 = 本地累计;
    out.收尾秒 = t收尾.elapsed().as_secs_f64();
    if 计时线 {
        let 首 = 首读秒.unwrap_or(0.0);
        let 读循环 = (读毕秒 - 首).max(0.0);
        // 段进程的 ffmpeg 自账（-benchmark；rtime 是 main 内的墙钟，不含进程装载）
        let bench = 诊断线程
            .map(|t| t.join().unwrap_or_default())
            .unwrap_or_default()
            .lines()
            .find(|l| l.contains("bench:"))
            .map(|l| l.trim().to_string())
            .unwrap_or_else(|| "（无 bench 行）".to_string());
        eprintln!(
            "[时间线] 段S={} 启动(spawn→首帧) {:.3}s · 读循环 {:.2}s（{:.0} fps；读 {:.2}s / 本地 {:.2}s）· 收尾 {:.2}s · 共 {:.2}s · {} 帧\n           {}",
            段起点,
            首,
            读循环,
            读计数 as f64 / 读循环.max(1e-9),
            out.读帧秒,
            out.本地秒,
            out.收尾秒,
            t派出.elapsed().as_secs_f64(),
            读计数,
            bench
        );
        eprintln!(
            "[时间线] 收尾细分 S={} EOF回退 {:.3}s · NCC排空 {:.3}s · ffmpeg退出 {:.3}s · 对齐 {:.3}s · 重放切片 {:.3}s",
            段起点,
            t_eof.as_secs_f64(),
            (t_ncc - t_eof).as_secs_f64(),
            (t_wait - t_ncc).as_secs_f64(),
            (t_align - t_wait).as_secs_f64(),
            (out.收尾秒 - t_align.as_secs_f64()).max(0.0),
        );
    }
    Ok(())
}

// ── 第 2 遍：HUD 状态 ─────────────────────────────────────
/// 第 2 遍：HUD 状态（**按第 1 遍的掩码跳帧**）
///
/// ## 为什么必须用第 1 遍给的掩码，而不是自己再跳一次
///
/// 两遍是**两次独立的 ffmpeg 解码**，各自跳帧会选出**不同的帧集合**，
/// 于是 `hud[i]` 说的就不是 `diffs[i]` 那一帧的 HUD 了 —— 张冠李戴，
/// 判据直接失效。所以第 1 遍把「哪些帧真正分析过」记下来传给这边。
///
    // 未分析的帧填全 0（=不可能满足判据）→ `paused()` / `has_speed()` 都为false
/// → 判据第2/3 条不成立 → 不删。**保守方向，宁留勿删。**
/// 取一批**真实的**第 2 遍输入（原生分辨率裁 360×150 灰度），给并行探针用。
///
/// 与 [`scan_hud`] 走的是同一条 ffmpeg 命令（同一个 [`vf_hud`]），
/// 所以拿到的就是那笔定点匹配每天在算的图 —— 不是合成的测试数据。
/// 取够 `帧数` 就立刻把 ffmpeg 杀掉（不必把整片解完）。
pub fn 取hud帧(ffmpeg: &str, video: &str, 帧数: usize, 解码参数: &[String]) -> Vec<Vec<u8>> {
    let mut child = match spawn(ffmpeg, video, &vf_hud(), 解码参数) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("{e}");
            return Vec::new();
        }
    };
    let Some(stdout) = child.stdout.take() else {
        return Vec::new();
    };
    let mut r = BufReader::with_capacity(1 << 20, stdout);
    let mut 出: Vec<Vec<u8>> = Vec::with_capacity(帧数);
    let mut buf = vec![0u8; HUD_BYTES];
    while 出.len() < 帧数 && r.read_exact(&mut buf).is_ok() {
        出.push(buf.clone());
    }
    let _ = child.kill();
    let _ = child.wait();
    出
}

pub fn scan_hud(
    共享状态: &Arc<Mutex<Shared>>,
    ffmpeg: &str,
    video: &str,
    expect: usize,
    det: &Detector,
    out: &mut Vec<HudState>,
    掩码: &[bool],
    解码参数: &[String],
    // `继承`：掩码里为 false 的帧要不要**照抄**上一个已分析帧的 HUD？
    //   · `状态窗口` 判据下要（true）：那是"窗口两端同态 ⇒ 中间同态"的落地。
    //     帧差那边已经在 `scan_small` 里继承了左端状态，这里必须跟着一起继承 ——
    //     否则"帧差是冻结、但 HUD 全 0"会让判据第二条不成立，该删的帧全被留下。
    //   · `定长` 判据下不要（false）：未分析帧一律按"必定不满足判据"处理（保守、不删），
    //     保持旧行为原样，A/B 才有意义。
    继承: bool,
) {
    let total = if expect > 0 { Some(expect) } else { None };
    let vf = vf_hud();
    let mut child = match spawn(ffmpeg, video, &vf, 解码参数) {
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
    let mut buf = vec![0u8; HUD_BYTES];
    let mut i = 0usize;
    // 上一个**已分析**帧的 HUD —— 继承模式下用它给没检查的帧"照抄"
    let mut 上次 = HudState::default();
    while r.read_exact(&mut buf).is_ok() {
        // 掩码为空 = 旧调用方式（逐帧全算）；掩码比帧数短 = 后段全当没分析
        let 要算 = 掩码.is_empty() || 掩码.get(i).copied().unwrap_or(false);
        if 要算 {
            上次 = det.detect(&buf, 360, 150);
            out.push(上次);
        } else if 继承 {
            // 状态窗口判据：这一帧落在"两端同态"的窗口里 → 照抄左端采样帧的判定
            out.push(上次);
        } else {
            out.push(HudState {
                btn_pause: 0.0,
                btn_run: 0.0,
                spd1: 0.0,
                spd2: 0.0,
            });
        }
        i += 1;
        let n = i;
        if let Ok(mut g) = 共享状态.lock() {
            g.tick += 1;
            写进度(&mut g, n, total, 0.5, 0.99, 1);
            if n % 60 == 0 && !g.并行中 {
                g.stage = crate::log_text::阶段_HUD(n, total);
            }
        }
    }
    let _ = child.wait();
}

// ── 第 2 遍：工作池版（生产者 ‖ 工作池）──────────────────────
/// 第 2 遍的**并行实现**：1 个生产者读帧 + N 个 worker 算 NCC。
///
/// ## 为什么重新加回来（2026-10-11 第二次尝试）
///
/// 第一次实现后我判定"无收益"就删了，理由是"分析端到端 CPU 已饱和"。
/// 后来用 `tools/cpu_watch.py` 实测**推翻了这个前提**：
    // 31 分钟素材、n=0、32 线程时 CPU 平均只有 **61%**、**≥90% 的时间为 0%**，
/// 而且分段耗时显示 **NCC 那 33 秒（约 36%）全程单线程**。
/// 也就是说：解码阶段有富余核，而最重的一段计算只有 1 个核在跑。
///
/// ## 结构
/// * 生产者：`read_exact` 顺序读帧，只把**掩码 true** 的帧塞进有界队列；
    //   进度也在这里报（= 解码位置，与串行版口径一致）。
/// * N 个 worker：各持一份 `Detector`（含 `RefCell`、**不是 Sync**，必须各自 `load()`）。
    // * 主线程：按**帧号**回填（并行乱序到达 → 先落 `Vec<Option<_>>`），
///   所以结果与串行版**逐帧一致**（已实测：15 段 / 2525 帧 / 漏删 44 / 误删 0）。
///
    // 返回实际解码到的总帧数（`0` = 启动失败，调用方应回退串行）。
pub fn scan_hud_池(
    共享状态: &Arc<Mutex<Shared>>,
    ffmpeg: &str,
    video: &str,
    expect: usize,
    线程数: usize,
    out: &mut Vec<HudState>,
    掩码: &[bool],
    解码参数: &[String],
    继承: bool,
    闸门: Option<&帧号闸门>,
    // 流水线模式下的**共享掩码**（最新值，由第 1 遍实时写入）
    共享掩码: Option<&Arc<Mutex<Vec<bool>>>>,
) -> usize {
    use std::sync::mpsc::sync_channel;

    let total = if expect > 0 { Some(expect) } else { None };
    let mut child = match spawn(ffmpeg, video, &vf_hud(), 解码参数) {
        Ok(c) => c,
        Err(e) => {
            码::记日志(码::解码管道失败, e);
            return 0;
        }
    };
    let Some(stdout) = child.stdout.take() else {
        码::记日志(码::解码管道无输出, "");
        return 0;
    };

    let 线程数 = 线程数.max(2);
    // 有界队列：喂得饱 worker 又不把整片拉进内存（一帧 54 KB）。
    //
    // ⚠️ **流水线模式下要给大缓冲**：这一档是"尽量让 ffmpeg 一直往前跑"，
    // 缓冲太小 → 下游 worker 一慢，管道就被顶住 → 第 2 遍反过来拖住第 1 遍
    // （实测帧差遍 26.4 s → 52.3 s，整个流水线倒退）。2560 帧 ≈ 138 MB。
    let 容量 = if 闸门.is_some() { 2560 } else { (线程数 * 4).clamp(16, 512) };
    let (tx帧, rx帧) = sync_channel::<(usize, Vec<u8>)>(容量);
    let (tx果, rx果) = sync_channel::<(usize, HudState)>(容量);
    // Receiver 不是 Sync → 包 Arc<Mutex>；争用只在 recv() 那一瞬，计算在锁外
    let rx帧 = Arc::new(Mutex::new(rx帧));

    let (总帧, 槽) = std::thread::scope(|s| {
        let 进度 = Arc::clone(共享状态);
        // 流水线模式：掩码还没到就等 —— 但**等待发生在 read_exact 之后**，
        // 于是 ffmpeg 已经把这一帧吐出来了，管道仍在继续解码。
        // ⚠️ 若把等待放到 read_exact 之前，就退化成"两遍同步前进"= 串行。
        let 闸 = 闸门.cloned();
        let 共 = 共享掩码.cloned();
        let 生产 = s.spawn(move || {
            let mut r = BufReader::with_capacity(1 << 20, stdout);
            let mut buf = vec![0u8; HUD_BYTES];
            let mut i = 0usize;
            while r.read_exact(&mut buf).is_ok() {
                // 流水线：等第 1 遍定好第 i 帧的掩码（**在读帧之后等**）
                let 要算 = if let Some(g) = &闸 {
                    if !g.等第i帧(i) {
                        false // 第 1 遍已收尾 → 片尾，按跳过处理
                    } else {
                        // ⚠️ **按已发布的掩码决定**，不是一律送进池。
                        // 一律送 = 全帧算 NCC → 跳帧完全失效、worker 被打满
                        //   → 管道堵住 → 第 2 遍反过来拖死第 1 遍（实测倒退 2 倍）。
                        // `等第i帧` 返回后，第 1 遍已经把这帧的掩码写进共享容器了。
                        match &共 {
                            Some(v) => v
                                .lock()
                                .unwrap_or_else(|e| e.into_inner())
                                .get(i)
                                .copied()
                                .unwrap_or(false),
                            None => 掩码.get(i).copied().unwrap_or(false),
                        }
                    }
                } else {
                    掩码.is_empty() || 掩码.get(i).copied().unwrap_or(false)
                };
                if 要算 && tx帧.send((i, buf.clone())).is_err() {
                    i += 1;
                    break;
                }
                i += 1;
                if let Ok(mut g) = 进度.lock() {
                    g.tick += 1;
                    写进度(&mut g, i, total, 0.5, 0.99, 1);
                    if i % 60 == 0 && !g.并行中 {
                        g.stage = crate::log_text::阶段_HUD(i, total);
                    }
                }
            }
            i
        });

        for _ in 0..线程数 {
            let rx帧 = Arc::clone(&rx帧);
            let tx果 = tx果.clone();
            s.spawn(move || {
                let Ok(det) = Detector::load() else { return };
                loop {
                    let 活 = rx帧.lock().unwrap_or_else(|e| e.into_inner()).recv();
                    match 活 {
                        Ok((idx, buf)) => {
                            if tx果.send((idx, det.detect(&buf, 360, 150))).is_err() {
                                break;
                            }
                        }
                        Err(_) => break,
                    }
                }
            });
        }
        drop(tx果); // 主线程不留 sender，否则下面 `for … in rx果` 永远等不到断开

        let mut 槽: Vec<Option<HudState>> = Vec::new();
        for (idx, h) in rx果 {
            if 槽.len() <= idx {
                槽.resize(idx + 1, None);
            }
            槽[idx] = Some(h);
        }
        (生产.join().unwrap_or(0), 槽)
    });

    // 回填：按帧号铺平；没算的帧按 `继承` / 默认处理（与串行版逐帧一致）
    out.clear();
    out.reserve(总帧);
    let mut 上次 = HudState::default();
    for i in 0..总帧 {
        match 槽.get(i).and_then(|o| o.as_ref()) {
            Some(h) => {
                上次 = *h;
                out.push(*h);
            }
            None if 继承 => out.push(上次),
            None => out.push(HudState::default()),
        }
    }
    let _ = child.wait();
    总帧
}

#[cfg(test)]
mod tests {
    use super::*;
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
