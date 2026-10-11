//! ffmpeg 解码封装：探测、按帧流式读取、两遍扫描。
//!
//! ⚠️ 所有读取都走 `BufReader::read_exact` —— 管道 `read` 允许短读，
//! 若按缓冲区长度自行切帧，一次短读就会让之后所有帧整体错位（收到剪切过的图）。
//! 这个坑在 Python 探针里真实踩到过。

use crate::engine::{
    ffmpeg_setup, hud::Detector, hud::HudState, push_log, PreviewFrame, Shared, PROC_H, PROC_W, PX,
};
use std::io::{BufReader, Read};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};

/// 第 1 遍用的滤镜链：整幅缩到分析尺度 + 灰度
pub const VF_SMALL: &str = "scale=400:225:flags=area,format=gray";

/// 第 2 遍用的滤镜链：只裁右上角 HUD 区（**原生分辨率**，缩了图标就认不出）。
/// 从 `hud::HUD_CROP` 推导，保证裁剪窗口与锚点坐标系永远一致。
pub fn vf_hud() -> String {
    let [x, y, w, h] = crate::engine::hud::HUD_CROP;
    format!("crop={}:{}:{}:{},format=gray", w, h, x, y)
}

const HUD_BYTES: usize = 360 * 150;

// ── ffmpeg 定位 ───────────────────────────────────────────
//
// 逻辑搬到 `ffmpeg_setup`：那边多了「按 API 能力核查」与「找不到就下载」。
// 这里保留一个同名薄封装，老的调用点（main.rs / app.rs / preview）一个字不用改。
pub fn resolve_ffmpeg(explicit: &str) -> Option<String> {
    ffmpeg_setup::找一个能用的(explicit)
}

/// 探测总帧数（失败返回 None，进度条退化为不确定态）
///
/// ⚠️ 故意**不用 ffprobe.exe** —— 那会让我们不得不多分发一个 87 MB 的二进制
/// （ffprobe.exe 和 ffmpeg.exe 是同一个 87 MB 的量级）。
/// 其实 `ffmpeg -i <file>`（不给输出参数）就会把完整的 input 信息打到 stderr
/// 然后以 "At least one output file must be specified" 退出 —— 白拿 Duration 和 fps，
/// 相乘就是帧数，**一个 exe 全搞定**。
pub fn probe_frames(ffmpeg: &str, video: &str) -> Option<usize> {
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
        Some((秒 * fps).round() as usize)
    } else {
        None
    }
}

/// 源视频的编码信息 —— 导出时「视频参数照抄不动」就靠它。
#[derive(Clone, Debug, Default)]
pub struct 源视频 {
    /// 编码家族，例如 `h264` / `hevc` / `av1`（取 `Video:` 后第一个词）
    pub 编码: Option<String>,
    /// **视频轨**码率（kb/s）
    pub 码率_kbps: Option<u32>,
}

/// 探测源视频的编码家族与视频轨码率。
///
/// 跟 `probe_frames` 一样只跑 `ffmpeg -i`（不给输出），从 stderr 里白拿：
/// ```text
/// Stream #0:0(und): Video: h264 (High) (avc1 / 0x31637661), yuv420p,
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

/// 起一个「解码 → 滤镜 → 裸灰度帧」的 ffmpeg 管道。
///
/// `解码参数` 是**输入侧**的附加参数（`-hwaccel d3d11va` 之类，由
/// `engine::hw::解析` 给出；空切片 = 软件解码）。⚠️ 必须落在 `-i` **前面** ——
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

fn progress(done: usize, total: Option<usize>, lo: f32, hi: f32) -> f32 {
    let r = match total {
        Some(t) if t > 0 => (done as f32 / t as f32).min(1.0),
        _ => (done as f32 / 4000.0).min(1.0),
    };
    lo + (hi - lo) * r
}

/// 写进度。**混合档时两遍是并行的**，谁都不能独占 `Shared::progress` ——
/// 于是并行时两遍各写自己的槽位（第 1 遍 = 0，第 2 遍 = 1），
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
// 一律填「不像暂停」：帧差填`未知帧差`，HUD 填全 0。
// 这是**保守方向**（宁留勿删）—— 判据三条里任何一条不成立就不删，
// 跳过的帧等于「自动放弃删除」。实测被跳过的帧本来就在动，误留的代价比误删小得多。

/// 跳过的帧填的帧差值 —— 取 255（帧差定义域的上界），语义是「明确在动」。
///
/// 不用 `f32::MAX`：两者对阈值判断（`>= freeze_diff`）效果一样，
/// 但 255 在时间轴曲线上是一条平直的高线，能看出「这段没分析」；
/// `MAX` 则会把坐标轴拉爆，整条曲线被压扁。
pub const 未知帧差: f32 = 255.0;

/// 跳帧状态机：每读一帧调一次 `喂()`，返回该帧是否要**真正分析**。
///
/// 结构刻意做得很简单 —— 就是个「分析 1 跳 N」的周期，
/// 没有任何「命中后改变节奏」的分支。补算由调用方根据 `取走待补()` 自行处理。
pub struct 跳帧器 {
    /// 每分析 1 帧跳过几帧（0 = 不跳，逐帧）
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
    pub fn 喂(&mut self) -> bool {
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

// ── 第 1 遍：帧差 ─────────────────────────────────────────

/// 逐像素平均绝对差。两帧灰度图越像，值越小（0 = 完全相同）。
fn 帧差(a: &[u8], b: &[u8]) -> f32 {
    let mut acc = 0u32;
    for k in 0..a.len() {
        acc += (a[k] as i32 - b[k] as i32).unsigned_abs();
    }
    acc as f32 / a.len() as f32
}

/// 第 1 遍：帧差（**支持跳帧**）
///
/// ## `skip` 的语义
///
/// `skip = 0` 就是旧行为（逐帧全算）。`skip = n > 0` 时按 [`跳帧器`] 的策略走：
/// 分析 1 帧 → 跳 n 帧 → 分析 1 帧…… **节奏恒定，命中也不改变**。
/// 命中（帧差 < 冻结阈值）时只把跳过的 n 帧**补算**一遍，然后继续跳。
/// 换来的是效率，代价是短暂停可能整段落在跳过窗口里 —— 要效率就接受漏删。
///
/// ## 关键实现点：环形缓冲
///
/// 补算需要跳过的那些帧的**原始像素**，所以必须留住最近 `skip+2` 帧。
/// 缓冲用 `Vec` + `remove(0)` 而不是 `VecDeque`：`skip ≤ 3`，缓冲最多 5帧，
/// `remove(0)` 的搬移成本可以忽略，换来的是「按帧号线性查找」这种直白写法。
///
/// ## 未分析帧填什么
///
/// [`未知帧差`]（= 255，定义域上界）。语义上等于「明确在动」→ 判据第一条就不成立
/// → 不删。**保守方向**：跳过的帧自动放弃删除，宁留勿删。
pub fn scan_small(
    sh: &Arc<Mutex<Shared>>,
    ffmpeg: &str,
    video: &str,
    total: Option<usize>,
    diffs: &mut Vec<f32>,
    skip: usize,
    冻结阈值: f32,
    已分析掩码: &mut Vec<bool>,
    解码参数: &[String],
) {
    let mut child = match spawn(ffmpeg, video, VF_SMALL, 解码参数) {
        Ok(c) => c,
        Err(e) => {
            push_log(sh, e);
            return;
        }
    };
    let Some(stdout) = child.stdout.take() else {
        push_log(sh, "ffmpeg 没有给出标准输出");
        return;
    };
    let mut r = BufReader::with_capacity(1 << 20, stdout);
    let mut buf = vec![0u8; PX];
    // 环形缓冲：留住最近 skip+2 帧（补算要用）
    let 环容 = skip + 2;
    let mut 环: Vec<(usize, Vec<u8>)> = Vec::with_capacity(环容);
    let mut 跳 = 跳帧器::new(skip);
    // 上一次「真正分析」的帧（像素 + 帧号），帧差就是拿它当基准
    let mut 基准: Option<(usize, Vec<u8>)> = None;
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

        if 跳.喂() {
            // ── 本帧真正分析 ──
            let d = match &基准 {
                // 首帧没有前帧可比，记0（与旧行为一致）
                None => 0.0,
                Some((_, px)) => 帧差(&buf, px),
            };
            差.push(d);
            掩码.push(true);
            基准 = Some((i, buf.clone()));

            // ── 命中：把跳过的帧补算一遍（每次命中都补，再命中再补）──
            //
            // 为什么必须补：跳过的帧刚才被标成了「明确在动」（未知帧差=255）。
            // 命中说明画面很可能已经进入暂停段，那批帧的真实状态是**未知的**——
            // 回头用真实帧差把它们验一遍，是**防止意外**：万一暂停段内混着
            // 几帧运动、或者这是暂停开始前的最后几帧运动，靠真实数据才能
            // 正确保留/删除。放任 255 占位，边界就可能错好几帧。
            // 未命中就清掉待补：本批帧确定不在静止区，255（保留）就是终值。
            let 待补 = if d < 冻结阈值 {
                跳.取走待补()
            } else {
                跳.取走待补();
                Vec::new()
            };
            for j in 待补 {
                // j 的帧差 = |frame[j] − frame[j−1]|，两者都在环里
                // （环容 = skip+2 ≥ 需要的跨度）。
                let 找 = |k: usize| 环.iter().find(|(kk, _)| *kk == k).map(|(_, p)| p);
                if let (Some(a), Some(b)) = (找(j), 找(j.wrapping_sub(1))) {
                    差[j] = 帧差(a, b);
                    掩码[j] = true;
                }
            }
        } else {
            // 跳过的帧：占位，命中时上面回填
            差.push(未知帧差);
            掩码.push(false);
        }

        let n = 差.len();
        if let Ok(mut g) = sh.lock() {
            g.tick += 1;
            写进度(&mut g, n, total, 0.0, 0.5, 0);
            if n % 30 == 0 {
                // 并行（混合档）时阶段文案由 `spawn_real` 统一写，两遍都不许动它 ——
                // 否则两条线程会互相覆盖，进度条旁边那行字会来回闪。
                if !g.并行中 {
                    g.stage = crate::ui_text::阶段_帧差(n, total);
                }
                g.preview = Some(PreviewFrame {
                    w: PROC_W,
                    h: PROC_H,
                    gray: buf.clone(),
                    seq: g.tick,
                    frame: n.saturating_sub(1),
                });
            }
        }
    }
    let _ = child.wait();
    diffs.clear();
    diffs.extend(差);
    已分析掩码.clear();
    已分析掩码.extend(掩码);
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
/// 未分析的帧填全 0（=不像暂停）→ `paused()` / `has_speed()` 都为false
/// → 判据第2/3 条不成立 → 不删。**保守方向，宁留勿删。**
pub fn scan_hud(
    sh: &Arc<Mutex<Shared>>,
    ffmpeg: &str,
    video: &str,
    expect: usize,
    det: &Detector,
    out: &mut Vec<HudState>,
    掩码: &[bool],
    解码参数: &[String],
) {
    let total = if expect > 0 { Some(expect) } else { None };
    let vf = vf_hud();
    let mut child = match spawn(ffmpeg, video, &vf, 解码参数) {
        Ok(c) => c,
        Err(e) => {
            push_log(sh, e);
            return;
        }
    };
    let Some(stdout) = child.stdout.take() else {
        push_log(sh, "ffmpeg 没有给出标准输出");
        return;
    };
    let mut r = BufReader::with_capacity(1 << 20, stdout);
    let mut buf = vec![0u8; HUD_BYTES];
    let mut i = 0usize;
    while r.read_exact(&mut buf).is_ok() {
        // 掩码为空 = 旧调用方式（逐帧全算）；掩码比帧数短 = 后段全当没分析
        let 要算 = 掩码.is_empty() || 掩码.get(i).copied().unwrap_or(false);
        if 要算 {
            out.push(det.detect(&buf, 360, 150));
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
        if let Ok(mut g) = sh.lock() {
            g.tick += 1;
            写进度(&mut g, n, total, 0.5, 0.99, 1);
            if n % 60 == 0 && !g.并行中 {
                g.stage = crate::ui_text::阶段_HUD(n, total);
            }
        }
    }
    let _ = child.wait();
}
