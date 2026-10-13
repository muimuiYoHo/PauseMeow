//! ffmpeg 解码封装：探测、按帧流式读取、两遍扫描。
//!
//! ⚠️ 所有读取都走 `BufReader::read_exact` —— 管道 `read` 允许短读，
//! 若按缓冲区长度自行切帧，一次短读就会让之后所有帧整体错位（收到剪切过的图）。
//! 这个坑在 Python 探针里真实踩到过。

use crate::engine::{
    ffmpeg_setup, hud::Detector, hud::HudState, push_log, PreviewFrame, Shared, PROC_H, PROC_W, PX,
};
use std::collections::VecDeque;
use std::io::{BufReader, Read};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::Instant;

/// 第 1 遍用的滤镜链：整幅缩到分析尺度 + 灰度
pub const VF_SMALL: &str = "scale=400:225:flags=area,format=gray";

/// 第 2 遍用的滤镜链：只裁右上角 HUD 区（**原生分辨率**，缩了图标就认不出）。
/// 从 `hud::HUD_CROP` 推导，保证裁剪窗口与锚点坐标系永远一致。
pub fn vf_hud() -> String {
    let [x, y, w, h] = crate::engine::hud::HUD_CROP;
    format!("crop={}:{}:{}:{},format=gray", w, h, x, y)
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

/// 跳帧状态机：每读一帧调一次 `喂()`，返回该帧是否要**真正分析**。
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
/// * 第 1 遍每定好一帧的掩码就 `发布(帧号)`（单调递增）。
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
    pub fn 发布(&self, 帧号: usize) {
        let (锁, cv) = &*self.内;
        let mut 已 = 锁.lock().unwrap_or_else(|e| e.into_inner());
        if 帧号 > *已 {
            *已 = 帧号;
        }
        cv.notify_all();
    }

    /// 第 1 遍读完整个文件后调用 —— 之后的等待全部立即放行。
    pub fn 收尾(&self) {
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
fn 帧差(a: &[u8], b: &[u8]) -> f32 {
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
    sh: &Arc<Mutex<Shared>>,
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

        if 时钟.喂() {
            // ── 本帧真正分析 ──
            let d = match &基准 {
                // 首帧没有前帧可比，记0（与旧行为一致）
                None => 0.0,
                Some((_, px)) => 帧差(&buf, px),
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
                            差[j] = 帧差(a, b);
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
                g.发布(n - 1);
            }
        }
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
    // ⚠️ 必须在两遍 join **之前**收尾 —— 否则第 2 遍片尾那几帧会等不到信号而死等。
    if let Some(g) = 闸门 {
        g.收尾();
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
/// 对应 [`VF_合并`] 的 `vstack` 输出（400×375 灰度）。
pub const 合并帧字节: usize = 400 * 375;

/// 合并链的滤镜链：一次解码 → `split` 两路 → `vstack` 拼成单帧单流。
///
/// * 上半 400×225 = 帧差图（与 [`VF_SMALL`] 逐字节同款：`scale=area`）
/// * 下半 400×150 = HUD 区（与 [`vf_hud`] 同款 crop，只是右侧 pad 到 400 宽）
///
/// pad 的 40 列是拼接的代价（vstack 要求同宽），全片多出的数据量 ≈ 4%。
pub const VF_合并: &str =
    "split[a][b];[a]scale=400:225:flags=area,format=gray[a1];[b]crop=360:150:1560:0,format=gray[b1];[b1]pad=400:150:0:0[b2];[a1][b2]vstack";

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
fn 填槽(槽: &mut Vec<Option<HudState>>, j: usize, h: HudState) {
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
    sh: &Arc<Mutex<Shared>>,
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

    let mut child = match spawn(ffmpeg, video, VF_合并, 解码参数) {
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
                let sh = &sh;
                s.spawn(move || {
                    let det = match Detector::载(ncc档) {
                        Ok(d) => d,
                        Err(e) => {
                            push_log(sh, format!("NCC 工作池载入失败（该 worker 退出）：{e}"));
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

            // ── 帧差路（与 `scan_small` 同一套状态机，逐行同构）──
            let t差 = Instant::now();
            环.push((i, buf[..PX].to_vec()));
            if 环.len() > 环容 {
                环.remove(0);
            }
            if 时钟.喂() {
                let d = match &基准 {
                    None => 0.0,
                    Some((_, px)) => 帧差(&buf[..PX], px),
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
                                差[j] = 帧差(a, b);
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
                                填槽(&mut 槽, j, h);
                            }
                        }
                    }
                }
            }

            // ── 进度 / 预览（单遍 = 整条进度 0..1）──
            let n = 差.len();
            if let Ok(mut g) = sh.lock() {
                g.tick += 1;
                写进度(&mut g, n, total, 0.0, 1.0, 0);
                if n % 30 == 0 {
                    g.stage = crate::ui_text::阶段_合并分析(n, total);
                    g.preview = Some(PreviewFrame {
                        w: PROC_W,
                        h: PROC_H,
                        gray: buf[..PX].to_vec(),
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
                        填槽(&mut 槽, j, h);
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
            填槽(&mut 槽, j, h);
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
    push_log(
        sh,
        crate::ui_text::日志_耗时分解("合并链", 读秒, 算秒, 读计数),
    );
    out.diff = 差;
    out.掩码 = 掩码;
    out.hud = hud;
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
    sh: &Arc<Mutex<Shared>>,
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
    sh: &Arc<Mutex<Shared>>,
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
            push_log(sh, e);
            return 0;
        }
    };
    let Some(stdout) = child.stdout.take() else {
        push_log(sh, "ffmpeg 没有给出标准输出");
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
        let 进度 = Arc::clone(sh);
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
                        g.stage = crate::ui_text::阶段_HUD(i, total);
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
}
