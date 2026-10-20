//! 分析引擎：公共类型 + 真实分析主流程。
//!
//! 真实链路（判据已实测标定，见 `文档/P0-判据验证报告.md`）：
//!
//! ```text
//!   第 1 遍  ffmpeg → 400×225 灰度 → 逐帧帧差        （找"画面冻结"）
//!   第 2 遍  ffmpeg → 原生 HUD 区域 360×150 → 定点 NCC（找"暂停"与"倍速图标"）
//!   判定     冻结  AND  大按钮=▶  AND  倍速图标存在  →  自动删除
//! ```
//!
//! 为什么要两遍：帧差需要整幅缩略图，图标匹配需要**原生分辨率**（模板最宽 104px，
//! 缩到 1/4.8 就只有 21px，根本认不出）。两遍各解码一次，31 分钟素材约 90 秒。

pub mod audio;
pub mod classify;
pub mod decode;
pub mod dlss;
pub mod export;
pub mod ffmpeg_setup;
pub mod hud;
pub mod hw;
pub mod preview;
// ⚠️ `sim`（造 2400 帧假数据的"模拟分析"）**已删除** —— 它让界面上分不清
//    哪些色块是真分析出来的。现在没有素材就是空的，要数据必须真打开一个视频。

use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Instant;

pub use hud::HudState;

// ── 四态帧掩码 ────────────────────────────────────────────
pub const FRAME_NORMAL: u8 = 0; // 正常播放
pub const FRAME_AUTO_DEL: u8 = 1; // 自动删除
pub const FRAME_MANUAL_DEL: u8 = 2; // 手动作废
pub const FRAME_MANUAL_KEEP: u8 = 3; // 手动抢救

pub fn state_name(s: u8) -> &'static str {
    use crate::ui_text as T;
    match s {
        FRAME_AUTO_DEL => T::状态名_自动删除,
        FRAME_MANUAL_DEL => T::状态名_手动作废,
        FRAME_MANUAL_KEEP => T::状态名_手动抢救,
        _ => T::状态名_正常,
    }
}

// ── 处理尺度（帧差用）──────────────────────────────────────
pub const PROC_W: usize = 400;
pub const PROC_H: usize = 225;
/// **预览取帧**尺寸（和 `PROC_W/H` 分开：那两个是分析抽样帧的口径）。
/// 2026-10-19 用户要求"预览帧不要压缩分辨率"—— 400×225 放大后糊，提到 640×360。
pub const PREV_W: usize = 640;
pub const PREV_H: usize = 360;
pub const PX: usize = PROC_W * PROC_H;

// ── 暂停段 ────────────────────────────────────────────────
/// 注意：`index` / `keep_head` / `keep_tail` 目前只是给 UI 与将来的导出用的展示性字段，
/// 现在还没读，先留着（导出会说清楚每段首尾留了帧）。
#[allow(dead_code)]
#[derive(Clone)]
pub struct Segment {
    pub index: usize,
    pub start: usize, // 含
    pub end: usize,   // 不含
    pub boundary_diff: f32,
    pub gradient: bool,
    pub keep_head: usize,
    pub keep_tail: usize,
    /// 段类型学判定结果（10-19）：无效/跳跃/行为/杂鱼/无效外壳/行为核心/跳跃核心
    pub 类型: classify::段类型,
}

impl Segment {
    pub fn len(&self) -> usize {
        self.end.saturating_sub(self.start)
    }
}

/// 段的当前处置（段内多数帧状态决定，可被右键改写）
pub fn segment_state(a: &Analysis, i: usize) -> u8 {
    let s = &a.segments[i];
    let mut counts = [0usize; 4];
    for f in s.start..s.end.min(a.states.len()) {
        counts[a.states[f] as usize] += 1;
    }
    let mut best = 0;
    for k in 1..4 {
        if counts[k] > counts[best] {
            best = k;
        }
    }
    best as u8
}

// ── 分析结果 ──────────────────────────────────────────────
#[derive(Clone, Default)]
pub struct Analysis {
    pub frames: usize,
    pub fps: f32,
    /// 逐帧「大按钮=▶（暂停）」的匹配分 —— 时间轴曲线用
    pub scores: Vec<f32>,
    pub diffs: Vec<f32>,
    /// 逐帧 HUD 状态（四路匹配分）；关掉 HUD 判据时为空
    pub hud: Vec<HudState>,
    pub states: Vec<u8>,
    pub segments: Vec<Segment>,
    /// 逐帧微型签名（16×9 灰度，144B/帧）——类型判定/误删口径的跨帧信号。
    /// 两遍路径不采集（空 = 各判定退回 diffs 口径）。
    pub 签名: Vec<u8>,
    pub source: String,
    pub elapsed_ms: f64,
    /// 判据是否用到了 HUD 信号
    pub used_hud: bool,
    /// 第 1 遍**实算**的帧数（跳帧掩码里 true 的个数）。
    ///
    /// 这是"跳帧到底省了多少"的直接指标 —— 第 2 遍 HUD 严格照掩码走，
    /// 所以它同时也等于第 2 遍要跑定点匹配的帧数。
    pub 实算: usize,
    /// **响度序列（0..1，逐帧）** —— 时间轴音频序列轨渲染用（`timeline.rs`）。
    ///
    /// 2026-10-17 时间轴改造的**预留接入点**：未来音频分析（响度/波形）产出后按
    /// 帧号填充即可自动出图（#9ECB79 响度色）。空 = 音频轨只画底色。
    pub 响度: Vec<f32>,
}

impl Analysis {
    pub fn deleted_frames(&self) -> usize {
        self.states
            .iter()
            .filter(|s| **s == FRAME_AUTO_DEL || **s == FRAME_MANUAL_DEL)
            .count()
    }
    pub fn kept_frames(&self) -> usize {
        self.states
            .iter()
            .filter(|s| **s == FRAME_MANUAL_KEEP)
            .count()
    }
    pub fn seconds_saved(&self) -> f32 {
        if self.fps > 0.0 {
            self.deleted_frames() as f32 / self.fps
        } else {
            0.0
        }
    }
    pub fn duration(&self) -> f32 {
        if self.fps > 0.0 {
            self.frames as f32 / self.fps
        } else {
            0.0
        }
    }
    /// 误删风险评估：**结构性**误删（口径见 `classify::结构性误删`，GUI / bench 共用）。
    pub fn certain_misdelete(&self) -> usize {
        crate::engine::classify::结构性误删(&self.diffs, &self.states, &self.segments, &self.签名)
    }
}

/// 预览帧（400×225 灰度）
#[derive(Clone)]
pub struct PreviewFrame {
    pub w: usize,
    pub h: usize,
    /// **彩色**（RGB24，w×h×3）—— 2026-10-19 从灰度改过来：导出预览要用彩色帧，
    /// 暗示"导出的是正常视频"。节目面板要灰度就自己折算（90K 像素，忽略不计）。
    pub rgb: Vec<u8>,
    /// 递增序号 —— UI 靠它判断要不要重新上传纹理。
    /// ⚠️ 不能用 `rgb.len()`：每帧长度恒定，预览会永远停在第一帧。
    pub seq: u64,
    /// 该帧对应的视频帧号（按需预览填真实值；分析阶段的抽样帧填 0）
    pub frame: usize,
}

// ── 后台任务共享状态 ──────────────────────────────────────
#[derive(Default)]
pub struct Shared {
    pub running: bool,
    pub progress: f32,
    pub stage: String,
    pub result: Option<Analysis>,
    pub preview: Option<PreviewFrame>,
    pub log: Vec<String>,
    pub tick: u64,
    /// 导出时从源视频探到的编码家族（`h264` / `hevc` …）—— 只用于日志与信息展示。
    pub 源编码: Option<String>,
    /// 导出时探到的源视频轨码率（kb/s）。`None` = 没读到，输出就不带 `-b:v`。
    pub 源码率_kbps: Option<u32>,
    /// **混合档**：两遍分析是否正在**并行**跑（两条 ffmpeg 管道）。
    ///
    /// 并行的两个连带后果都靠这个开关分开处理：
    /// * 进度由两遍各写一个槽位、取平均（见 `decode::写进度`）；
    /// * 阶段文案由 `spawn_real` 统一写，两遍都不许动（否则来回闪）。
    pub 并行中: bool,
    /// 并行时的各槽进度：**分析两遍**用 [第 1 遍帧差, 第 2 遍HUD]（取平均）；
    /// **导出并行**用 [0..路数) 槽存各路的**已完成帧数**（求和 ÷ 总帧）。
    /// 开 4 槽：导出并行最多 4 路（`export::导出并行路数`）；两者不同时发生。
    pub 并行进度: [f32; 4],
    /// **帧哈希表（v2 快进锚定用，2026-10-17）**：每帧一个采样哈希，
    /// **index = 帧号**（`decode::采样哈希` 对合并帧算）。
    ///
    /// 由合并链（`decode::scan_合并`）在分析读帧时**顺带收集**（全片 ~193MB
    /// 扫描、~0.1s 量级，零滤镜依赖——中途实测 ffmpeg_mui 没有 showinfo，
    /// 不能用「管道挂 showinfo」方案）。导出侧用它把 `-ss` 快进输出与
    /// 「分析口径帧号」对位（见 `export::快进锚定`）。
    ///
    /// **其他分析路径（段版/两遍/小素材预览）不产表**——`spawn_real` 开头统一
    /// 清空，导出侧见空表自动不快进（保正确）。
    pub 帧哈希表: Vec<u32>,
    /// **分析链第 1 遍（合并链）的最终解码参数**（v2 快进锚定用，2026-10-17）。
    ///
    /// 含 `-skip_loop_filter all`（如启用——**会改像素**）与 `-threads` 等。
    /// 导出侧「快进锚定」的探测命令必须用**完全相同**的参数——否则探测输出
    /// 的采样哈希与「帧哈希表」（分析口径）口径不一致、必然对位失败
    /// （2026-10-17 实测踩坑）。
    pub 分析解码参数: Vec<String>,
    /// **分析时实际用的 ffmpeg 路径**（v2 快进锚定用，2026-10-17）。
    ///
    /// 探测必须用**同一个二进制**——分析链常用 mui、导出链会升级到完整版，
    /// 两个版本的滤镜输出有 ±1 像素差（历史已知 0.6%）——哈希口径不一致
    /// 会对位失败（2026-10-17 实测踩坑二）。
    pub 分析引擎: Option<String>,
    /// **段版各段的全局帧位**（0..1，每段写自己的槽）——2026-10-17 修「进度条
    /// 前后抽搐」：总进度 = 各槽最小值（单段单调 ⇒ min 单调，不会在 4 个段
    /// 各自的读数之间来回跳）。`段数` = 当前段版会话的段数（0 = 非段版；
    /// 收集/回退时清 0，重新交给常规进度写入）。
    pub 段进度: [f32; 8],
    pub 段数: usize,
    /// 当前分析/导出的**总帧数**（状态栏「帧/s」换算用；0 = 未知）。
    /// 分析侧在 probe 后写入；导出侧在编码开始前写入。
    pub 总帧: usize,
}

/// 统一的日志入口（过渡期）：自由文本 → [`crate::log`]（**落盘 + 显示端**）。
///
/// 2026-10-18 起（用户定案）：**全部日志无论是否显示都落盘**——
/// `依赖/日志/yymmddhh.log`，只追加、不重建。`sh` 参数退役中：
/// 显示端由 [`安装日志显示端`] 安装（创建 `Shared` 后立刻调一次）。
/// 新代码直接用 `crate::log::记日志(码, 参, 显)`，文案写在 `log::文案`。
pub fn push_log(_sh: &Arc<Mutex<Shared>>, msg: impl Into<String>) {
    let m: String = msg.into();
    crate::log::记文本(m.clone(), true);
    // 诊断口（2026-10-17，保留）：`ZT_LOGFILE=<路径>` → epoch 秒.毫秒 追加
    //（旧口子带毫秒、新系统只到秒；排查黑盒问题时继续可用）
    if let Some(path) = std::env::var_os("ZT_LOGFILE") {
        use std::io::Write;
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&path) {
            let t = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_secs_f64())
                .unwrap_or(0.0);
            let _ = writeln!(f, "{t:.3} {m}");
        }
    }
}

/// 把 UI 日志面板装成「显示端」（创建 `Shared` 后立刻调一次）。
pub fn 安装日志显示端(sh: &Arc<Mutex<Shared>>) {
    let sh = sh.clone();
    crate::log::安装显示端(move |文本| {
        if let Ok(mut g) = sh.lock() {
            let idx = g.log.len() + 1;
            g.log.push(format!("[{}] {}", idx, 文本));
            if g.log.len() > 300 {
                g.log.remove(0);
            }
        }
    });
}

// ── 判定参数 ──────────────────────────────────────────────

/// 跳帧的**判据** —— 2026-10-10 按用户要求把分析目标从「帧暂停」换成「帧状态」。
///
/// 两者的差别只在**什么时候回补被跳过的帧**：
///
/// | 判据 | 回补条件 | 直觉 |
/// |---|---|---|
/// | [`定长`](跳帧判据::定长) | 当前采样帧**画面冻结**（帧差 < 冻结阈值） | "画面静止了，回头看看刚才漏没漏" |
/// | [`状态窗口`](跳帧判据::状态窗口) | 窗口**两端的帧状态不同** | "两头不一样，中间一定发生了事，逐帧看" |
///
/// `状态窗口` 是 `定长` 的**超集**：它连"冻结 → 运动"这种**暂停结束**的边界
/// 也会回补，而旧判据只认"运动 → 冻结"那一侧（旧判据下暂停段的**尾边界**靠下一次
/// 采样的随机命中兜着）。换句话说：新判据更准一点、也多花一点。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum 跳帧判据 {
    定长,
    状态窗口,
}

#[derive(Clone)]
pub struct Cfg {
    /// ① 帧差低于此值算「画面冻结」
    pub freeze_diff: f32,
    /// ②③ HUD 图标匹配阈值
    pub hud_thresh: f32,
    /// 一个暂停段至少多少帧
    pub min_seg: usize,
    /// 段首尾各保留几帧（宁留勿删）
    pub keep_head: usize,
    pub keep_tail: usize,
    /// **删除无效暂停**（2026-10-18 漏删率优化，默认开）：段长 ≤ 缓冲帧×2
    /// （keep_head+keep_tail）的暂停视为「无效暂停」—— 开 → 整段删除（不施缓冲，
    /// 否则 ≤8 帧的段会被头尾缓冲整段救回 = 等于没删）；关 → 老行为（不剪）。
    pub 删除无效暂停: bool,
    /// **跳跃暂停·反向使用缓冲帧**（2026-10-18 用户定，默认开）：对「跳跃暂停」
    /// （进出边界各一次大跳 + 暂停按钮分值位移、严格判据抓不到的那种）只保留
    /// 缓冲帧部分（段首尾各 keep 帧），其余删除；关 → 整段保留（老行为）。
    pub 跳跃暂停反向缓冲: bool,
    /// 是否启用 HUD 判据。关掉 → 退回「只冻结」，仅用于没有 HUD 的素材
    pub use_hud: bool,
    /// 逐帧：段内只要不是每帧都满足条件就不剪（true = 逐帧版，false = 段级版）
    pub per_frame: bool,
    /// **跳帧**：每分析 1 帧跳过几帧（0 = 不跳）。
    ///
    /// 命中（帧差冻结）时把跳过的帧**补算**一遍，然后**继续跳**（节奏恒定）。
    /// 要效率就接受漏删。详见 `decode::跳帧器`。UI 限定 0~3。
    pub skip: usize,
    /// 跳帧判据 —— 见 [`跳帧判据`]。默认就是用户要的「帧状态」版。
    pub 跳帧判据: 跳帧判据,
    /// `状态窗口` 判据下，窗口内**抽样步长 k**（1 = 逐帧，最保真）。
    ///
    /// 只有窗口宽度 `n > k` 时才有意义：`n = 3, k = 2` 表示中间 3 帧里只查
    /// 第 1、3 帧（两端各留一帧、中间跳过 1 帧）。抽样是为了省时间，代价是
    /// 可能漏掉窗口里那一两个状态反转的帧。
    pub 跳帧子步长: usize,
    /// **冻结分析的解码硬件** —— 谁把 H.264 解成像素帧（见 `hw::解码硬件`）。
    ///
    /// 默认 `CPU`：软解实测最快（1204 帧/秒，而 NVDEC 只有 912），
    /// 而且这条路从来没出过岔子。能不能用由 `hw::解析` 现场判，
    /// 判不过就回退 CPU 并写日志 —— **绝不静默换档**。
    pub 冻结解码: hw::解码硬件,
    /// **冻结分析的计算硬件** —— 谁做缩放（见 `hw::计算硬件`）。
    ///
    /// 「计算」在这里指第 1 遍除解码之外唯一的活：把 1080p 缩到 400×225。
    /// 选 CUDA 会**自动把解码也切成 CUDA**（`scale_cuda` 要求帧留在显存）。
    ///
    /// 2026-10-12 从原来的「冻结计算硬件」拆出来 —— 那一个下拉同时管解码与滤镜，
    /// 名字却叫「计算」，名不副实（用户指出）。
    pub 冻结计算: hw::计算硬件,
    /// **CPU 线程预算** —— 分析时喂给 ffmpeg 软解的 `-threads`。
    ///
    /// 只对**软解那一路**有意义：硬解的解码在显卡上，`-threads` 管不到；
    /// 我们自己的缩放/匹配本来就是单线程。范围 `1..=hw::线程上限()`，
    /// `0` = 不写 `-threads`（交给 ffmpeg 自己决定）。
    pub cpu线程: usize,
    /// **跳过 H.264 去块滤波**（`-skip_loop_filter all`）—— 解码提速 ~9.5%。
    ///
    /// ⚠️ 会改变像素值。实测（6000 帧真实素材）：
    /// · 帧差整体只偏移 **+0.58%**
    /// · 冻结/运动两类在阈值 0.05 上**仍然完全分开**（间隔没变窄）
    /// · 判定翻转 **37 帧 / 5999（0.62%）**，且**全部是孤立单帧**、
    ///   全部紧贴阈值（离阈值中位仅 0.0006 = 1.2%）→ 噪声级边界抖动，非系统性偏移
    ///
    /// 代价：翻转帧若落在暂停段里，逐帧判定要求"段内每帧都成立"→ **整段作废**
    /// ⇒ 表现为**漏删增加**，绝不会误删（P0 底线安全）。
    /// **★ 默认 `true`** —— 因为整片实测（57327 帧 / n=2）三轮下来
    /// **判定结果逐位一致**（15 段 / 2525 帧，与不去块滤波分毫不差），
    /// 而墙钟提速 **4.6% ~ 9.8%**（63.0→56.9 / 61.8→55.8 / 63.2→60.3 s）。
    ///
    /// 那 0.62% 的翻转帧虽然存在，但它们**全都落在阈值附近、且孤立**，
    /// 恰好被「逐帧判定要求段内每帧成立」吸收掉 —— 翻转帧所在的段本来就不满足
    /// 全部三条判据（缺 HUD 图标），少一个帧差条件不改变结论。
    /// 这不是运气：帧差是**三条判据里最廉价的一条**（几乎零成本），
    /// 让它承担精度风险本来就不划算；但它在冻结/运动边缘的裕度足够大
    /// （实测两类完全分开、间隔未变窄），所以关掉滤波也还在安全区。
    ///
    /// 万一某素材上出现「该删的没删」，把这个开关关掉即可恢复原行为。
    pub 跳过去块滤波: bool,
    /// **两遍流水线**：第 2 遍的 ffmpeg 提前启动、预读待命，
    /// 第 1 遍每定好一帧的掩码就发布，第 2 遍据此实时决定算/跳过。
    ///
    /// 为什么能成立：**两条管道的帧号天然对齐**（同源同参数链，只差 `-vf`），
    /// 所以「第 i 帧」这个下标本身就是同步信号 —— 不必预估掩码、也不必事后校验重扫。
    /// 这比"第 2 遍猜掩码、错了再重扫"高明得多（后者要多算 + 要重扫）。
    ///
    /// ⚠️ 与「混合」档的区别：混合两遍都开但**第 2 遍拿不到掩码**（全帧算 NCC）；
    ///    流水线两遍都开**而且掩码精确**。
    pub 流水线: bool,
    /// **单解码双输出（合并链）**：一遍扫描同时产帧差与 HUD。
    ///
    /// 两遍结构的本来面目是**两次完整解码**；合并链把「帧差图」与「HUD 区」
    /// 两路滤镜并进一条管道（`split` + `vstack` 单帧单流输出），解码工作量
    /// 减半。实测（通用-1，28432 帧）：16T 20.7s ≈ 单链 20.2s（双路几乎免费）、
    /// 32T 16.3s —— 旧两遍为 30.5s @16T / 23.8s @32T。
    ///
    /// 与「流水线」的关系：合并链把两遍**变成了一遍**，单管道内没有可重叠
    /// 的对象 —— 开着流水线也自动无事可做（不单独留痕：单遍本身就比重叠
    /// 两遍快，见上）。适用范围：**纯 CPU 档**；CUDA 档自动退回旧两遍路径。
    pub 合并链: bool,
    /// **NCC 跑在哪个硬件上** —— `hud::计算硬件` 的下标。
    ///
    /// 2026-10-11 用户要求「预留 NCC 计算硬件选择」。CPU 档内部会按
    /// `is_x86_feature_detected!("avx2")` 自动分派 SIMD/标量；
    /// CUDA 档是**预留接口**（`就绪()` 恒 false，选了会退回 CPU 并写日志）。
    pub ncc硬件: usize,
    /// **第 2 遍（NCC）工作池线程数**：`0/1` = 关（串行匹配），`>=2` = 开。
    ///
    /// ⚠️ NCC 是整条链里**最重且单线程**的一段（约占分析时间 36%），
    /// 而解码阶段 CPU 有富余核 → 这里才是能真正"压榨"的地方。
    /// 但它与 ffmpeg 解码线程**抢同一份 CPU**，开大反而更慢 —— 实测见 README。
    pub 工作池: usize,
    /// **段版（多段合并链）段数**：`0/1` = 关（单管道），`≥2` = 拆段并行。
    ///
    /// 见 `decode` 模块头「段版」——把单管道拆成 N 段（每段一个 ffmpeg）突破
    /// 单进程帧级并行上限（≈6.18 核）；骨架实测 4 段×8T ≈ 14.1s vs 单管道
    /// 32T 16.3s。任何一段对齐失败 → 整体回退单管道（宁慢勿错）。
    /// 目前只有 CLI（`--seg`），不进 UI。
    pub 分片段数: usize,
    /// **GPU 混合（2026-10-15）**：末尾 N 段改用 GPU 链（`ffmpeg_mui` + `canvasgrab`）。
    /// `0` = 关（默认）。GPU ffmpeg 路径来自环境变量 `ZT_FFMPEG_MUI`——未设 = 不可用
    /// （回退全 CPU，留痕）。启用时会话**全链像素基线统一为非 skip_lf**（NVDEC 无法
    /// `skip_loop_filter`；NVDEC == 软解全滤波已全片逐帧验证）。CLI 实测（全片级）：
    /// 「3C+1G」9.1~9.3s vs 「4C+SL」9.8~10.0s（-0.7s；基线统一的 CPU 代价 ~9% 已被
    /// GPU 段的吞吐收益抵消）。
    pub gpu段数: usize,
    /// GPU 链 ffmpeg 路径（`ZT_FFMPEG_MUI` 环境变量；`None` = 不可用）。
    /// 该 ffmpeg 需带 `canvasgrab` 滤镜（ffmpeg_mui 自编译，见其 BUILD_NOTES §9）。
    pub ffmpeg_mui: Option<String>,
    /// **GPU 段位置（2026-10-15）**：`false` = 末尾段（通用稳妥）；`true` = 中后段
    /// （倒数第二段，抹平「内容慢段」——NVDEC 不挑内容，慢段只拖 CPU）。
    /// UI「GPU 段位置」= 此开关；CLI 仍可用 `ZT_GPUSEG_IDX` 指定任意段。
    pub gpu中后段: bool,
}

impl Default for Cfg {
    fn default() -> Self {
        // 全部取自 57326 帧真实素材的实测标定（见 文档/P0-判据验证报告.md）：
        //   ε=0.05：真暂停帧的帧差中位数只有 0.004，ε 取得很小也够
        //   阈值 0.85：A 类（有倍速）≥0.99，B 类（无倍速）≤0.452，中间 0 帧 —— 极稳
        Self {
            freeze_diff: 0.05,
            hud_thresh: 0.85,
            min_seg: 3,
            keep_head: 4,
            keep_tail: 4,
            // ★ 2026-10-18 漏删率优化（用户定）：两开关都默认开
            //   （无效暂停整段删 / 跳跃暂停只留缓冲帧）——「分析设置」组可随时回退。
            删除无效暂停: true,
            跳跃暂停反向缓冲: true,
            use_hud: true,
            per_frame: true,
            // ★ 跳帧间隔默认 **2**（2026-10-11 用户定）。
            //   实测矩阵（57327 帧，基准=逐帧）：
            //     n=1 → 实算帧 ~62%   n=2 → **36.7%（漏删 44 / 误删 0）**   n=3 → 28.3% 但漏删翻到 71
            //   n=2 是**甜点**：比 n=0 少算 63% 的帧，漏删仍在两位数，
            //   而 n=3 只再省 8% 却让漏删涨到 71 —— 不划算。
            //   P0 底线「误删 = 0」在 n=2 上成立（帧状态判据的窗口两端比较把它兜住了）。
            skip: 2,
            // 用户要求：分析目标从「帧暂停」改成「帧状态」
            跳帧判据: 跳帧判据::状态窗口,
            // k = 1 = 窗口内逐帧（先按最保真的来，抽样是否有收益由 `--bench --matrix` 量）
            跳帧子步长: 1,
            冻结解码: hw::解码硬件::CPU,
            冻结计算: hw::计算硬件::CPU,
            // 2026-10-11 起默认给满全部逻辑线程（实测分析时 CPU 只到 61%）
            cpu线程: hw::默认线程(),
            // 工作池默认**关**：NCC SIMD 化后实测已无收益（池 0/2/4 总墙钟无差别），
            // 见 `hw::默认池` 的注释。代码与 UI 都保留，可手动开。
            // 实测三轮判定逐位一致且提速 ~10%，默认开（见字段文档）
            跳过去块滤波: true,
            流水线: true,
            合并链: true,
            ncc硬件: 0, // CPU（内部自动 AVX2 分派）；CUDA 档已预留但未启用
            工作池: hw::默认池(),
            // ★ 2026-10-17 按**历史最优实测**填默认（用户要求「按历史最好数据
            //   填默认参数值」）：4 段 + GPU 混合 1 段（中后段）+ 满线程 ——
            //   即 3k 达成的那套 `--seg 4 --gpu-seg 1 --cthreads 32`。
            分片段数: 4,
            gpu段数: 1,
            ffmpeg_mui: ffmpeg_setup::找一个能用的mui(),
            gpu中后段: true,
        }
    }
}

// ── 真实分析主流程 ────────────────────────────────────────
/// 把 ffmpeg 参数里的 `-threads N` 改成指定值；没有就**插到最前面**。
///
/// ⚠️ 位置很关键：`-threads` 必须落在 `-i` **之前**（它是输入侧解码选项）。
/// 而 `spawn` 把整个参数表都放在 `-i` 前面，所以这里只需保证它在表里。
fn 限线程(参数: &[String], n: usize) -> Vec<String> {
    let mut v = 参数.to_vec();
    if let Some(pos) = v.iter().position(|x| x == "-threads") {
        if pos + 1 < v.len() {
            v[pos + 1] = n.to_string();
        } else {
            v.push(n.to_string());
        }
    } else {
        v.insert(0, "-threads".to_owned());
        v.insert(1, n.to_string());
    }
    v
}

/// 段版（多段合并链）——见 `decode` 模块头的「相位后置」设计。
///
/// 成功返回 `true`（`diffs/已分析/hud` 已填好）；任何一段失败 → `false`
/// （调用方回退单管道；失败原因已逐段留痕，不静默）。
#[allow(clippy::too_many_arguments)]
fn 跑段版(
    sh: &Arc<Mutex<Shared>>,
    ffmpeg: &str,
    video: &str,
    总帧: usize,
    fps: f32,
    跳帧: decode::跳帧参,
    ncc档: hud::计算硬件,
    分片段数: usize,
    cpu线程: usize,
    跳过去块滤波: bool,
    gpu段数: usize,
    ffmpeg_mui: Option<&str>,
    gpu中后段: bool,
    diffs: &mut Vec<f32>,
    已分析: &mut Vec<bool>,
    hud: &mut Vec<HudState>,
    签名: &mut Vec<u8>,
) -> bool {
    let 周期 = 跳帧.窗口 + 1;
    let 继承 = 跳帧.继承未分析();
    // ── 段表：边界 ≡ 1 (mod 周期)（全局采样网格；首段 S=0 特例）──
    let 段数预 = 分片段数
        .clamp(2, 8)
        .min((总帧 / (周期 * 8).max(1)).max(1));
    if 段数预 < 2 {
        return false;
    }
    // ── 引擎加权（2026-10-15）：GPU 段读循环快 ~22%（967 vs 790 fps，B66 收尾细分），
    // 等分会让 GPU 段富余、最慢 CPU 段决定总时（总时 = max 各段读完，锚链不累加）。
    // 按权重把更多帧分给 GPU 段——「引擎速度修正」（结构性），不是内容拟合
    // （与 B28 否决的内容加权再平衡不同）。权重全 1 时与原等分公式逐位一致。
    // ZT_GPUSEG_WEIGHT 可覆盖（实验用；默认 1.17 ≈ 含启动差的速度比）。
    let gpu段数预 = if ffmpeg_mui.is_some() { gpu段数.min(段数预) } else { 0 };
    // 实验开关（ZT_GPUSEG_IDX=k）：指定第 k 个段用 GPU（默认「最后 gpu段数 段」）。
    // 用途：把 GPU 给「内容最慢段」（测试中段常慢 4~5%），验证位置无关性是否成立。
    // UI「GPU 段位置 = 中后段」（gpu中后段）优先：倒数第二段——实测慢段多在「中后」。
    // ⚠️ `gpu段数预 == 0`（混合关掉 / 10bit 源被门控）时不能走「中后段」分支——
    //    否则 `用gpu` 只查「idx == k && mui 可用」，会把混合关了还跑一个 GPU 段。
    let 指定gpu段 = if gpu段数预 > 0 && gpu中后段 && 段数预 >= 3 {
        Some(段数预 - 2)
    } else {
        std::env::var("ZT_GPUSEG_IDX")
            .ok()
            .and_then(|s| s.parse::<usize>().ok())
    };
    let 是gpu段预 = |idx: usize| -> bool {
        if ffmpeg_mui.is_none() {
            false
        } else if let Some(k) = 指定gpu段 {
            idx == k
        } else {
            gpu段数预 > 0 && idx >= 段数预 - gpu段数预
        }
    };
    let gpu权重 = std::env::var("ZT_GPUSEG_WEIGHT")
        .ok()
        .and_then(|s| s.parse::<f64>().ok())
        .filter(|w| (1.0..=2.0).contains(w))
        .unwrap_or(1.17);
    let 段权重 = |idx: usize| -> f64 {
        if 是gpu段预(idx) { gpu权重 } else { 1.0 }
    };
    let 权重总: f64 = (0..段数预).map(段权重).sum();
    let mut 界: Vec<usize> = vec![0];
    let mut 累计权重 = 0.0f64;
    for k in 1..段数预 {
        累计权重 += 段权重(k - 1);
        let mut b = ((累计权重 / 权重总) * 总帧 as f64).ceil() as usize;
        // ⚠️ `周期 == 1`（skip=0，逐帧全算）时**没有任何网格约束**：`b % 1` 恒为 0。
        //    旧代码无条件 `while b % 周期 != 1` 会在这里**死循环**——
        //    2026-10-18 实锤：`--skip 0` + 段版直接卡死在段表计算（连 ffmpeg 都没派）。
        if 周期 > 1 {
            while b % 周期 != 1 {
                b += 1;
            }
        }
        if b >= 总帧 || b <= 界.last().copied().unwrap_or(0) + 周期 {
            continue;
        }
        界.push(b);
    }
    if 界.len() < 2 {
        return false;
    }
    let 段数 = 界.len();
    // **超订（2026-10-14 落地）**：2× 全局超订——标定与生产双重实测依据：
    // · 解码器内部同步税使单线程平均一半时间在等待（有效并发 = 线程数 26~61%），
    //   超订填洞：纯 ffmpeg 8×8 = +15.6%（两轮交错）；生产 4×16 = +8.8%
    //   （10.97s/2556 vs 11.97s/2349，三轮交错零波动，帧差逐字节一致）
    // · 生产最优 = 「4 段 × 16 线程」（8 段要多付一倍 Rust 合并开销）
    // · 4 段时 32×2/4 = 16 线程/段（= 生产实测最优）；8 段时 8 线程/段（+5.8%）
    // · GPU 混合（2026-10-15）：超订按 **CPU 段数** 分摊（B63：3C+1G 时
    //   21T 优于 16T，64/3=21 = 「3 个 CPU 段摊全局 2× 超订」）。
    let gpu段数实 = if ffmpeg_mui.is_some() { gpu段数.min(段数) } else { 0 };
    let cpu段数 = 段数.saturating_sub(gpu段数实).max(1);
    let 每段线程 = (cpu线程 * 2 / cpu段数).max(2);
    let 每段池 = (每段线程 / 2).clamp(2, 4);
    let 前缀基准 = (15 + 周期).max(16);
    let 尾窗 = 2 * 周期 + 2;

    let 锚们: Vec<Arc<decode::锚通道>> =
        (0..段数 - 1).map(|_| Arc::new(decode::锚通道::new())).collect();
    // 合并滤镜只算一次（GPU 段用 canvasgrab，CPU 段用它）
    let 合并vf = decode::vf_合并();
    let 结果们 = Mutex::new(Vec::<(usize, Result<decode::段扫描产物, String>)>::new());
    let 起 = Instant::now();
    // 段版进度注册（2026-10-17）：各段槽清零——段内写全局帧位，总进度 = 各段 min。
    if let Ok(mut g) = sh.lock() {
        g.段数 = 段数;
        g.段进度 = [0.0; 8];
    }

    thread::scope(|s| {
        for idx in 0..段数 {
            let 段起点 = 界[idx];
            let 段长 = 界
                .get(idx + 1)
                .copied()
                .unwrap_or(总帧)
                .saturating_sub(段起点);
            let 下一段起点 = 界.get(idx + 1).copied();
            let 锚入 = if idx > 0 { Some(锚们[idx - 1].as_ref()) } else { None };
            let 锚出 = if idx + 1 < 段数 { Some(锚们[idx].as_ref()) } else { None };
            // `-ss` 目标往前退「前缀」帧；前缀自缩防小段取负。
            let 前缀 = 前缀基准.min(段起点.saturating_sub(1));
            // 与单管道同源的公共参数（CPU 档参数为空，只剩 skip_lf）——
            // ⚠️ 两者必须一致：skip_lf 会改像素值，漏了它帧差全对不上（实测踩过）。
            //
            // GPU 段（混合会话，末尾 `gpu段数` 段）：ffmpeg 换 ffmpeg_mui、滤镜换
            // canvasgrab、解码走 NVDEC。输出与 CPU 段逐字节同构（400×375 gray 流，
            // B59 全片逐帧验证），Rust 侧读循环/本地计算一视同仁。
            let 用gpu = if let Some(k) = 指定gpu段 {
                idx == k && ffmpeg_mui.is_some()
            } else {
                gpu段数实 > 0 && idx >= 段数 - gpu段数实
            };
            let (段ffmpeg, 段vf): (&str, &str) = if 用gpu {
                (ffmpeg_mui.unwrap_or(ffmpeg), "canvasgrab")
            } else {
                (ffmpeg, 合并vf.as_str())
            };
            let mut 解码参数前: Vec<String> = Vec::new();
            if 用gpu {
                // NVDEC：硬解 + 全显卡流水线；不需要（也不支持）skip_lf / -threads
                解码参数前.push("-hwaccel".into());
                解码参数前.push("cuda".into());
                解码参数前.push("-hwaccel_output_format".into());
                解码参数前.push("cuda".into());
            } else {
                if 跳过去块滤波 {
                    解码参数前.push("-skip_loop_filter".into());
                    解码参数前.push("all".into());
                }
                解码参数前.push("-threads".into());
                解码参数前.push(每段线程.to_string());
            }
            if 段起点 > 0 {
                let 秒 = (段起点 - 前缀) as f64 / fps.max(1.0) as f64;
                解码参数前.push("-ss".into());
                解码参数前.push(format!("{秒:.6}"));
            }
            if 用gpu {
                crate::log::记日志(
                    crate::log::码::段版_GPU行,
                    &[&(idx + 1).to_string(), &段起点.to_string()],
                    true,
                );
            }
            let 取帧数 = if 段起点 == 0 {
                段长 + 尾窗
            } else {
                前缀 + 段长 + 尾窗 + 4
            };
            let 结果们 = &结果们;
            let sh = sh;
            let video = video;
            let 跳帧 = 跳帧;
            s.spawn(move || {
                let mut 产物 = decode::段扫描产物::default();
                let 果 = decode::scan_合并_段(
                    sh, 段ffmpeg, video, 段vf, 段起点, 段长, 下一段起点,
                    idx, 总帧,
                    跳帧, true, ncc档, 每段池,
                    &解码参数前, 取帧数, 继承,
                    锚入, 锚出, &mut 产物,
                );
                if let Err(e) = &果 {
                    if let Some(通道) = 锚出 {
                        通道.发布失败(e.clone());
                    }
                }
                结果们
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .push((idx, 果.map(|_| 产物)));
            });
        }
    });

    // 段版进度注销（成功/失败都会走到这；回退单管道后恢复常规进度写入）
    if let Ok(mut g) = sh.lock() {
        g.段数 = 0;
    }

    // ── 收集 + 校验 + 拼接 ──
    let mut 结果们 = 结果们.into_inner().unwrap_or_else(|e| e.into_inner());
    结果们.sort_by_key(|(i, _)| *i);
    if 结果们.len() != 段数 {
        crate::log::记日志(
            crate::log::码::段版_缺段行,
            &[&结果们.len().to_string(), &段数.to_string()],
            true,
        );
        return false;
    }
    let mut 有败 = false;
    for (idx, 果) in &结果们 {
        match 果 {
            Ok(产) => crate::log::记日志(
                crate::log::码::段版_确认行,
                &[
                    &(idx + 1).to_string(),
                    &界[*idx].to_string(),
                    &产.差.len().to_string(),
                    &产.对齐.起点.to_string(),
                    &产.对齐.相位.to_string(),
                    &产.对齐.首帧.to_string(),
                ],
                true,
            ),
            Err(e) => {
                crate::log::记日志(
                    crate::log::码::段版_失败行,
                    &[&(idx + 1).to_string(), &e.to_string()],
                    true,
                );
                有败 = true;
            }
        }
    }
    if 有败 {
        return false;
    }
    let mut 差2: Vec<f32> = Vec::new();
    let mut 掩2: Vec<bool> = Vec::new();
    let mut hud2: Vec<HudState> = Vec::new();
    let mut 签名2: Vec<u8> = Vec::new();
    let mut 读帧和 = 0.0f64;
    let mut 本地和 = 0.0f64;
    let mut 收尾和 = 0.0f64;
    for (_, 果) in 结果们 {
        if let Ok(产) = 果 {
            读帧和 += 产.读帧秒;
            本地和 += 产.本地秒;
            收尾和 += 产.收尾秒;
            差2.extend(产.差);
            掩2.extend(产.掩码);
            hud2.extend(产.hud);
            签名2.extend(产.签名);
        }
    }
    let 总产出 = 差2.len();
    let 实采样 = 掩2.iter().filter(|b| **b).count();
    *diffs = 差2;
    *已分析 = 掩2;
    *hud = hud2;
    *签名 = 签名2;
    crate::log::记日志(
        crate::log::码::段版_拼接行,
        &[
            &段数.to_string(),
            &总产出.to_string(),
            &实采样.to_string(),
            &每段线程.to_string(),
            &每段池.to_string(),
            &format!("{:.1}", 起.elapsed().as_secs_f32()),
        ],
        true,
    );
    // 段版耗时细分（每段均值）—— 与单管道的「合并链细分」对齐，定位瓶颈用
    let n = 段数 as f64;
    crate::log::记日志(
        crate::log::码::段版_细分行,
        &[
            &format!("{:.2}", 读帧和 / n),
            &format!("{:.2}", 本地和 / n),
            &format!("{:.2}", 收尾和 / n),
            &段数.to_string(),
        ],
        true,
    );
    true
}

pub fn spawn_real(sh: Arc<Mutex<Shared>>, video: String, ffmpeg: String, fps: f32, cfg: Cfg) {
    // 帧哈希表（v2）：每次分析开头清空 —— 只有合并链会重新填。
    // 段版/两遍/预览路径不产表 → 导出见空表不锚定（正确性优先）。
    // （分析引擎存真实路径：探测必须同二进制——见 `Shared::分析引擎`。）
    if let Ok(mut g) = sh.lock() {
        g.帧哈希表.clear();
        g.分析解码参数.clear();
        g.分析引擎 = Some(ffmpeg.clone());
    }
    thread::spawn(move || {
        {
            let mut g = sh.lock().unwrap_or_else(|e| e.into_inner());
            g.running = true;
            g.progress = 0.0;
            g.stage = crate::ui_text::阶段_探测视频.into();
            g.result = None;
        }
        crate::log::记日志(crate::log::码::分析_开始, &[&video], true);
        let t0 = Instant::now();
        let 探测 = decode::probe_帧数率(&ffmpeg, &video);
        // ★ 真帧率（2026-10-17 修「非 30fps 素材分析只有 1k」）——
        //   app 侧传进来的 fps 是占位值 30（app.rs 有注释）。非 30fps 素材拿它算：
        //   ① 段版 `-ss` 秒数全错：23.98fps 的片段起点 8167 被算成 271.6s（应 339.9s），
        //      段读起点偏 1600+ 帧 → 锚匹配 MAD 51（CLI 对拍实测：正确 seek 落点
        //      MAD 0.00、内容与顺序解码逐字节一致——错的只是秒数本身）→ seek 段
        //      全灭 → 回退单管道（慢 3 倍，用户看到的就是「只有 1k 帧/s」）；
        //   ② Analysis::fps 也是 30 → 播放头/悬停时间偏差 25%。
        //   这里用探测到的真帧率盖过占位值，之后全流程（含结果字段）都吃它。
        let mut cfg = cfg;
        let 真fps = 探测.as_ref().map(|(_, f)| *f).filter(|f| *f > 1.0);
        if let Some(f) = 真fps {
            if (f - fps).abs() > 0.01 {
                // min_seg 已是**帧数**语义（2026-10-19 改），不再随 fps 折算。
            }
        }
        let fps = 真fps.unwrap_or(fps);
        let total = 探测.map(|(n, _)| n);
        if let Some(n) = total {
            // 探测耗时写进日志（用户反馈「探测视频好慢」——先让这一步可度量）
            crate::log::记日志(
                crate::log::码::分析_视频帧数,
                &[&n.to_string(), &format!("{:.1}", t0.elapsed().as_secs_f64() * 1000.0)],
                true,
            );
        }
        if let Ok(mut g) = sh.lock() {
            g.总帧 = total.unwrap_or(0); // 状态栏「帧/s」换算用
            // 探测完成 → 进入准备（硬件解析 / 模板加载）。
            // ⚠️ 从前这里到重活开始之间不切阶段：界面一直挂着「探测视频」，
            //    用户看到的"探测视频好慢"其实是整段分析（2026-10-17 反馈）。
            g.stage = crate::ui_text::阶段_准备分析.into();
        }

        // ── GPU 混合在**高位深源**上不可用（2026-10-17 实测）──
        // canvasgrab 只吃 CUDA nv12；10bit HEVC 的 NVDEC 出 p010le → 滤镜配置
        // 直接失败（"canvasgrab needs CUDA (nv12) input, got cuda/p010le"）→
        // GPU 段零帧产出 → 锚匹配 MAD=f32::MAX → 段版全灭回退单管道（动漫片实测）。
        // 补救路（`scale_cuda=format=nv12` 先转一层）能跑，但像素与 CPU 链差
        // MAD≈1.9 / 最大 5 灰阶（同区间对拍）——撕开「GPU 段与 CPU 段逐字节同构」
        // 的前提（锚对齐阈值 3.0、接缝帧差都会冒风险）。
        // **宁慢勿错：高位深源本会话段版全 CPU**（关混合 ⇒ 联动保留 skip_lf，
        // 全 CPU 口径一致、解码还赚 ~9%）。
        if cfg.gpu段数 > 0 && cfg.ffmpeg_mui.is_some() {
            let 位深 = decode::probe_source_video(&ffmpeg, &video).位深;
            if 位深 > 8 {
                cfg.gpu段数 = 0;
                crate::log::记日志(crate::log::码::GPU混合_10bit, &[], true);
            }
        }

        // ── 冻结前帧缩放硬件：把两个档位翻成 ffmpeg 的输入参数与滤镜 ──
        //    GPU 会先 `-hwaccels` 查能力、再**实测一帧**，过不了就回退 CPU；
        //    CUDA 目前按用户要求直接路由到 CPU；
        //    混合档 = 第 1 遍 CPU 软解 + 第 2 遍 GPU 硬解，两条管道并行。
        //    无论落在哪一档都写一行日志留痕。
        let 硬件方案 = hw::解析(cfg.冻结解码, cfg.冻结计算, &ffmpeg, &video);
        crate::log::记日志(
            crate::log::码::分析_硬件,
            &[
                硬件方案.实际解码.短名(),
                硬件方案.实际计算.短名(),
                硬件方案.备注.as_deref().unwrap_or(""),
            ],
            true,
        );
        // ── GPU 混合会话（`--gpu-seg` + ffmpeg_mui 就绪）：像素基线统一为非 skip_lf ──
        //
        // NVDEC 无法 skip_loop_filter（硬解必经 deblock）；若 CPU 段带 skip_lf 而
        // GPU 段不带，两类段的像素基线不一致，会干扰段间锚对齐与边界帧差。统一到
        // 「非 skip_lf」= 与 NVDEC 一致（NVDEC == 软解全滤波：B33/B59 全片逐帧已验证）。
        // 代价：CPU 解码慢 ~9%（B62：10.16→10.74 系）；收益：GPU 段吞吐（B60：净 -0.7s）。
        let 混合启用 = cfg.gpu段数 > 0 && cfg.ffmpeg_mui.is_some();
        let 有效跳过去块滤波 = cfg.跳过去块滤波 && !混合启用;
        if cfg.gpu段数 > 0 && cfg.ffmpeg_mui.is_none() {
            crate::log::记日志(crate::log::码::GPU混合_无mui, &[], true);
        }

        // 第 2 遍（HUD/NCC）的解码**固定 CPU** —— 实测它配硬解慢 49%：
        // 要在原生分辨率裁 360×150，而这个 ffmpeg 没有 crop_cuda，
        // 帧只要过显存就得多一次整帧往返。
        let (mut 参数1, mut 参数2): (Vec<String>, Vec<String>) =
            (硬件方案.参数.clone(), Vec::new());
        // CPU 线程上限：只对**软解那一路**有意义（硬解的解码在显卡上，
        // `-threads` 管不到它；我们自己的缩放/定点匹配本来就是单线程）。
        // ⚠️ `-threads` 是**输入选项**，必须落在 `-i` 前面（见 `decode::spawn`）。
        if cfg.cpu线程 > 0 {
            let t = vec!["-threads".to_owned(), cfg.cpu线程.to_string()];
            if 参数1.is_empty() {
                参数1.extend(t.clone());
            }
            if 参数2.is_empty() {
                参数2.extend(t);
            }
        }
        let 并行 = false; // 「混合」档已删（2026-10-12 拆成解码/计算两行）
        // 第 1 遍的滤镜：正常就是 VF_SMALL；CUDA 档换成 scale_cuda 那条链。
        // 拿到 `String` 是为了避免闭包里借用 `硬件方案`。
        let 帧差滤镜 = 硬件方案.滤镜.clone();
        let 线程文案 = if cfg.cpu线程 == 0 {
            "auto".to_owned()
        } else {
            cfg.cpu线程.to_string()
        };
        crate::log::记日志(crate::log::码::分析_CPU线程, &[&线程文案], true);

        let 跳帧 = decode::跳帧参 {
            窗口: cfg.skip,
            判据: cfg.跳帧判据,
            子步长: cfg.跳帧子步长,
            冻结阈值: cfg.freeze_diff,
        };
        crate::log::记日志(
            crate::log::码::分析_跳帧策略,
            &[
                match cfg.跳帧判据 {
                    crate::engine::跳帧判据::状态窗口 => "帧状态",
                    crate::engine::跳帧判据::定长 => "定长",
                },
                &cfg.skip.to_string(),
                &cfg.跳帧子步长.max(1).to_string(),
            ],
            true,
        );

        // ── NCC 计算硬件（CPU 内部自动 AVX2 分派 / CUDA 预留未启用）──
        let ncc档 = crate::engine::hud::计算硬件::表
            .get(cfg.ncc硬件)
            .copied()
            .unwrap_or(crate::engine::hud::计算硬件::Cpu);
        if !ncc档.就绪() {
            // 选了未就绪的档必须**明写一行日志**，绝不静默换档
            push_log(&sh, crate::ui_text::日志_NCC硬件(ncc档.短名(), false));
        }

        // ── 可选：跳过 H.264 去块滤波（实测解码提速 ~9.5%）──
        //
        // 位置说明：**必须在 `-i` 之前**（它是输入侧解码选项，不是滤镜）。
        // 两遍都加 —— 省下来的时间直接抵掉第 1 遍那 30% 的解码。
        // ⚠️ 会改像素值，详见 `Cfg::跳过去块滤波` 的文档（实测翻转 0.62%、全孤立、只漏删不误删）。
        if 有效跳过去块滤波 {
            参数1.insert(0, "-skip_loop_filter".into());
            参数1.insert(1, "all".into());
            参数2.insert(0, "-skip_loop_filter".into());
            参数2.insert(1, "all".into());
            crate::log::记日志(crate::log::码::分析_跳过去块滤波, &[], true);
        } else if 混合启用 && cfg.跳过去块滤波 {
            crate::log::记日志(crate::log::码::GPU混合_基线, &[], true);
        }
        // v2（2026-10-17）：第 1 遍（合并链）解码参数定稿 → 存 Shared。
        // 导出侧「快进锚定」探测用它保持同口径（-skip_loop_filter 改像素，
        // 口径不一致哈希必不对位）。
        if let Ok(mut g) = sh.lock() {
            g.分析解码参数 = 参数1.clone();
        }

        // ── 第 1 遍：帧差（skip > 0 时走跳帧策略）──
        let mut diffs: Vec<f32> = Vec::new();
        // 哪些帧真正分析过 —— 串行时第 2 遍必须照它走，否则两遍帧号对不上
        let mut 已分析: Vec<bool> = Vec::new();
        let mut hud: Vec<HudState> = Vec::new();
        // 微型签名（10-19）：跨帧对拍信号（合并链/段版采集；两遍路径为空 = 降级）
        let mut 签名: Vec<u8> = Vec::new();

        // ══════════════ 合并链（单解码双输出）单管道 ══════════════
        //
        // 两遍结构的本来面目是**两次完整解码**。合并链把「帧差图」与「HUD 区」
        // 两路滤镜并进**一条** ffmpeg 管道（`split` + `vstack` 拼成单帧单流），
        // 客户端读一帧拆两路，在一遍循环里把两遍都算掉 —— 解码工作量减半。
        // 实测（通用-1，28432 帧）：16T 20.7s ≈ 单链 20.2s（双路几乎免费）、
        // 32T 16.3s（旧两遍为 30.5s @16T / 23.8s @32T）。
        //
        // 适用范围：**纯 CPU 档**。CUDA 档的帧差滤镜是 scale_cuda 链，
        // 与合并链的 vstack 图不兼容 —— 选 CUDA 时自动走旧两遍路径（留痕）。
        let 合并链用 = cfg.合并链 && !并行 && 硬件方案.实际解码 == hw::解码硬件::CPU;
        if cfg.合并链 && !合并链用 && !并行 {
            push_log(
                &sh,
                crate::ui_text::日志_合并链退两遍(
                    if 并行 { "混合档占着" } else { "CUDA 档与合并链不兼容" },
                ),
            );
        }
        // 段版（并行分段数）挂在合并链路径下 —— 合并链不生效时它也不会跑。
        // UI 已按同样条件置灰，但 CLI / 配置差异没有那道界面 —— 绝不静默。
        if cfg.分片段数 > 1 && !合并链用 {
            push_log(
                &sh,
                crate::ui_text::日志_段版未启用(
                    cfg.分片段数,
                    "合并链未生效（段版只在 CPU 解码路径可用）",
                ),
            );
        }

        if 合并链用 {
            let t = Instant::now();
            let det = if cfg.use_hud {
                match hud::Detector::载(ncc档) {
                    Ok(d) => Some(d),
                    Err(e) => {
                        push_log(&sh, crate::ui_text::日志_模板失败退回顾(e.to_string()));
                        None
                    }
                }
            } else {
                None
            };
            // NCC 工作池线程（0 = 自动 / 1 = 关闭 / ≥2 = 指定）：
            //
            // 实测（2026-10-13）NCC = 消费侧绝对大头（11.4s / 总 17.0s，
            // 1.12 ms/次 × 10246 次）—— 按每 4 个 CPU 线程 1 个 worker 启池，
            // 把 NCC 从主循环摘出去和 ffmpeg 解码并行跑。
            let 池线程 = match cfg.工作池 {
                0 => hw::自动池线程(cfg.cpu线程),
                1 => 0,
                n => n,
            };

            // 段版设了段数却没跑成时的留痕：条件不满足（HUD 关 / 池关 / 总帧未知）
            // 也必须有声 —— 绝不静默降级。UI 侧已按同样条件置灰，这里兜 CLI / 配置差异。
            if cfg.分片段数 > 1 && !(cfg.use_hud && 池线程 >= 2 && total.is_some()) {
                let 因 = if !cfg.use_hud {
                    "HUD 判断已关（段版依赖 NCC 池化）"
                } else if 池线程 < 2 {
                    "工作池已关（段版需要池化）"
                } else {
                    "总帧数未知（探测失败）"
                };
                push_log(&sh, crate::ui_text::日志_段版未启用(cfg.分片段数, 因));
            }

            // 重活开始（段版合并链 / 单管道回退都在下面）——阶段切到「解码分析」
            if let Ok(mut g) = sh.lock() {
                g.stage = crate::ui_text::阶段_解码分析.into();
            }

            // ── 段版（多段合并链）优先尝试：见 `decode` 模块头「相位后置」──
            //
            // 条件：显式开了段数（CLI `--seg` / UI「并行分段数」）、HUD 在
            // （NCC 池必需）、池线程 ≥2（段内池化是性能前提）。任何失败 → 回退单管道。
            let mut 段版成 = false;
            if cfg.分片段数 > 1 && cfg.use_hud && 池线程 >= 2 {
                if let Some(总) = total {
                    段版成 = 跑段版(
                        &sh,
                        &ffmpeg,
                        &video,
                        总,
                        fps,
                        跳帧,
                        ncc档,
                        cfg.分片段数,
                        cfg.cpu线程,
                        有效跳过去块滤波,
                        cfg.gpu段数,
                        cfg.ffmpeg_mui.as_deref(),
                        cfg.gpu中后段,
                        &mut diffs,
                        &mut 已分析,
                        &mut hud,
                        &mut 签名,
                    );
                    if !段版成 {
                        push_log(&sh, crate::ui_text::日志_段版回退单片);
                    }
                }
            }
            if 段版成 {
                push_log(
                    &sh,
                    crate::ui_text::日志_单遍耗时("段版合并链", t.elapsed().as_secs_f32()),
                );
                push_log(&sh, crate::ui_text::日志_帧差完成(diffs.len()));
                let 实算 = 已分析.iter().filter(|b| **b).count();
                if cfg.skip > 0 {
                    push_log(
                        &sh,
                        crate::ui_text::日志_跳帧统计(cfg.skip, diffs.len(), 实算),
                    );
                }
                if cfg.use_hud {
                    push_log(&sh, crate::ui_text::日志_HUD完成(hud.len()));
                }
            } else {

                let mut 产物 = decode::合并产物::default();
                decode::scan_合并(
                    &sh,
                    &ffmpeg,
                    &video,
                    total,
                    跳帧,
                    det.is_some(),
                    det.as_ref(),
                    ncc档,
                    池线程,
                    &参数1,
                    跳帧.继承未分析(),
                    &mut 产物,
                );
                if 池线程 >= 2 {
                    push_log(
                        &sh,
                        crate::ui_text::日志_合并细分池(
                            产物.差秒, 产物.拆秒, 产物.ncc秒, 产物.ncc次,
                            池线程, 产物.池等秒, 产物.池尾秒,
                        ),
                    );
                } else {
                    push_log(
                        &sh,
                        crate::ui_text::日志_合并细分(产物.差秒, 产物.拆秒, 产物.ncc秒, 产物.ncc次),
                    );
                }
                diffs = 产物.diff;
                已分析 = 产物.掩码;
                hud = 产物.hud;
                签名 = 产物.签名;
                push_log(
                    &sh,
                    crate::ui_text::日志_单遍耗时("合并链", t.elapsed().as_secs_f32()),
                );
                push_log(&sh, crate::ui_text::日志_帧差完成(diffs.len()));
                let 实算 = 已分析.iter().filter(|b| **b).count();
                if cfg.skip > 0 {
                    push_log(
                        &sh,
                        crate::ui_text::日志_跳帧统计(cfg.skip, diffs.len(), 实算),
                    );
                }
                if cfg.use_hud {
                    push_log(&sh, crate::ui_text::日志_HUD完成(hud.len()));
            }
            }
        } else if 并行 && !cfg.流水线 {
            // ══ 混合档：两条 ffmpeg 管道**同时**跑 ══
            //
            // 第 1 遍（帧差）走 CPU 软解、第 2 遍（HUD）走 GPU 硬解。
            // 两条线程用 `scope` 借本地变量，不需要 Arc/Mutex 打包来打包去。
            if let Ok(mut g) = sh.lock() {
                g.并行中 = true;
                g.并行进度 = [0.0; 4];
                g.stage = crate::ui_text::阶段_并行分析.into();
            }
            std::thread::scope(|s| {
                let 帧差线程 = s.spawn(|| {
                    let t = Instant::now();
                    decode::scan_small(
                        &sh,
                        &ffmpeg,
                        &video,
                        total,
                        &mut diffs,
                        跳帧,
                        &mut 已分析,
                        &参数1,
                        &帧差滤镜,
                        None,
                        None,
                    );
                    push_log(
                        &sh,
                        crate::ui_text::日志_单遍耗时(crate::ui_text::阶段名_帧差, t.elapsed().as_secs_f32()),
                    );
                });
                let hud线程 = if cfg.use_hud {
                    Some(s.spawn(|| {
                        // ⚠️ 并行时第 1 遍的「已分析掩码」还没算出来 → 传**空掩码**。
                        //    `scan_hud` 里"空掩码 = 逐帧全算"，多花的只是那点定点匹配；
                        //    换来的是两遍真正并行（否则只能串行等掩码）。
                        //    跳帧间隔 > 0 时这确实多算了 —— 日志里会说清楚。
                        match hud::Detector::载(ncc档) {
                            Ok(det) => {
                                let t = Instant::now();
                                decode::scan_hud(
                                    &sh,
                                    &ffmpeg,
                                    &video,
                                    total.unwrap_or(0),
                                    &det,
                                    &mut hud,
                                    &[],
                                    &参数2,
                                    跳帧.继承未分析(),
                                );
                                push_log(
                                    &sh,
                                    crate::ui_text::日志_单遍耗时(
                                        crate::ui_text::阶段名_HUD,
                                        t.elapsed().as_secs_f32(),
                                    ),
                                );
                                push_log(&sh, crate::ui_text::日志_HUD完成(hud.len()));
                            }
                            Err(e) => {
                                push_log(&sh, crate::ui_text::日志_模板失败退回顾(e.to_string()));
                            }
                        }
                    }))
                } else {
                    None
                };
                帧差线程.join().ok();
                if let Some(t) = hud线程 {
                    t.join().ok();
                }
            });
            if let Ok(mut g) = sh.lock() {
                g.并行中 = false;
                g.progress = 0.99;
            }
            push_log(&sh, crate::ui_text::日志_帧差完成(diffs.len()));
            let 实算 = 已分析.iter().filter(|b| **b).count();
            if cfg.skip > 0 {
                push_log(
                    &sh,
                    crate::ui_text::日志_跳帧统计(cfg.skip, diffs.len(), 实算),
                );
                // 并行时掩码派不上用场，等于白算了一部分 HUD —— 明说，别让用户以为跳帧在这档失效了
                push_log(&sh, crate::ui_text::日志_混合档掩码失效);
            }
            // 硬解与软解万一差帧：**整份 HUD 作废**（退回"只看冻结"）。
            // 错位的 HUD 比没有 HUD 危险得多 —— 判据会张冠李戴。
            if cfg.use_hud && !hud.is_empty() && hud.len() != diffs.len() {
                push_log(
                    &sh,
                    crate::ui_text::日志_HUD帧数不符(hud.len(), diffs.len()),
                );
                hud.clear();
            }
        } else if !cfg.流水线 {
            let t = Instant::now();
            decode::scan_small(
                &sh,
                &ffmpeg,
                &video,
                total,
                &mut diffs,
                跳帧,
                &mut 已分析,
                &参数1,
                &帧差滤镜,
                None,
                None,
            );
            push_log(
                &sh,
                crate::ui_text::日志_单遍耗时(crate::ui_text::阶段名_帧差, t.elapsed().as_secs_f32()),
            );
            push_log(&sh, crate::ui_text::日志_帧差完成(diffs.len()));
            let 实算 = 已分析.iter().filter(|b| **b).count();
            if cfg.skip > 0 {
                push_log(
                    &sh,
                    crate::ui_text::日志_跳帧统计(cfg.skip, diffs.len(), 实算),
                );
            }
        }

        // ══════════════ 流水线模式（默认开）：两遍重叠 ══════════════
        //
        // 现状是**完全串行**：第 1 遍全跑完第 2 遍才启动，两份解码时间相加。
        // 流水线里第 2 遍的 ffmpeg **提前启动、预读待命**，第 1 遍每定好一帧的掩码
        // 就通过 [`decode::帧号闸门`] 发布，第 2 遍据此实时决定那帧算 NCC 还是照抄。
        //
        // 为什么掩码能实时用上（这是它比"预估掩码"高明的地方）：
        // 两条管道的**帧号天然对齐**（同源同参数链，只差 `-vf`），
        // 所以「第 i 帧」这个下标本身就是同步信号 —— 不必猜、也不必事后校验重扫。
        //
        // ⚠️ 与「混合」档的区别：混合两遍都开但**第 2 遍拿不到掩码**（全帧算 NCC）；
        //    流水线两遍都开**而且掩码精确**。本机实测 GPU 硬解更慢，所以两边都软解。
        let 流水线 = cfg.流水线 && cfg.use_hud && !并行 && !合并链用;
        // 开了却没生效 —— 必须留痕。UI 侧已置灰拦住（见 `app::流水线可用`），
        // CLI / 配置差异没有那道界面，走这条兜底。
        if cfg.流水线 && !流水线 && !合并链用 {
            let 因 = if !cfg.use_hud {
                "HUD 检测已关，没有第 2 遍可重叠"
            } else {
                "两遍并行占着"
            };
            push_log(&sh, crate::ui_text::日志_流水线未生效(因));
        }
        if 流水线 {
            let 总起 = Instant::now();
            let 闸门 = decode::帧号闸门::new();
            {
                let mut g = sh.lock().unwrap_or_else(|e| e.into_inner());
                g.并行中 = true;
                g.并行进度 = [0.0; 4];
                g.stage = crate::ui_text::阶段_并行分析.into();
            }
            push_log(&sh, crate::ui_text::日志_流水线启动(cfg.工作池));

            // 两边各分一半解码线程（实测 16+16 与 12+12 等价）
            let 半 = (cfg.cpu线程 / 2).max(2);
            let 参数1p = 限线程(&参数1, 半);
            let 参数2p = 限线程(&参数2, 半);
            let 池线程 = cfg.工作池.max(2);
            // 两遍共享的实时掩码：第 1 遍边算边写，第 2 遍边等边读
            let 共享掩码 = Arc::new(Mutex::new(Vec::<bool>::new()));

            std::thread::scope(|s| {
                // 两个闭包都只捕获**引用**，外层的值之后还能继续用
                let 帧差线程 = s.spawn(|| {
                    let t = Instant::now();
                    let sh_ = &sh;
                    let 闸 = 闸门.clone();
                    decode::scan_small(
                        sh_, &ffmpeg, &video, total,
                        &mut diffs, 跳帧, &mut 已分析, &参数1p, &帧差滤镜, Some(&闸),
                        Some(&共享掩码),
                    );
                    push_log(sh_, crate::ui_text::日志_单遍耗时(
                        crate::ui_text::阶段名_帧差, t.elapsed().as_secs_f32()));
                });
                s.spawn(|| {
                    let t = Instant::now();
                    let sh_ = &sh;
                    let 闸 = 闸门.clone();
                    let n = decode::scan_hud_池(
                        sh_, &ffmpeg, &video, 0, 池线程, &mut hud,
                        &[], &参数2p, 跳帧.继承未分析(), Some(&闸),
                        Some(&共享掩码),
                    );
                    if n == 0 {
                        // ⚠️ 流水线**无法降级**：第 1 遍的掩码已经被消费掉了，
                        //    重跑一遍就得从头再来。所以这里直接把 HUD 清空，
                        //    退回"只看冻结"判据 —— 慢，但绝不拿错位的 HUD 往下走。
                        push_log(sh_, crate::ui_text::日志_工作池退回);
                        hud.clear();
                    }
                    push_log(sh_, crate::ui_text::日志_单遍耗时(
                        crate::ui_text::阶段名_HUD, t.elapsed().as_secs_f32()));
                });
                帧差线程.join().ok();
            });
            // 收尾保险：万一第 1 遍 panic 了，确保第 2 遍不会死等
            闸门.收尾();
            if let Ok(mut g) = sh.lock() {
                g.并行中 = false;
            }
            push_log(&sh, crate::ui_text::日志_单遍耗时(
                "两遍合计", 总起.elapsed().as_secs_f32()));
            push_log(&sh, crate::ui_text::日志_帧差完成(diffs.len()));
            let 实 = 已分析.iter().filter(|b| **b).count();
            if cfg.skip > 0 {
                push_log(&sh, crate::ui_text::日志_跳帧统计(cfg.skip, diffs.len(), 实));
            }
            // ⚠️ 帧数不符 → 整份 HUD 作废（错位的 HUD 比没有 HUD 危险得多）
            if !hud.is_empty() && hud.len() != diffs.len() {
                push_log(&sh, crate::ui_text::日志_HUD帧数不符(hud.len(), diffs.len()));
                hud.clear();
            }
            push_log(&sh, crate::ui_text::日志_HUD完成(hud.len()));
        }


        let frames = diffs.len();
        // 验收设施：`ZT_DIFFS` 指到哪就把帧差序列落到哪（对照实验用，正常跑不设）。
        // 「帧差相同 = 判定输入相同」——这是新旧路径对齐的最低门槛。
        if let Ok(路径) = std::env::var("ZT_DIFFS") {
            let 文本: String = diffs.iter().map(|d| format!("{d}\n")).collect();
            std::fs::write(&路径, 文本).ok();
        }
        // 掩码里 true 的个数 = 真正算过帧差的帧数 = 第 2 遍要跑定点匹配的帧数
        let 实算 = 已分析.iter().filter(|b| **b).count();

        // ── 第 2 遍：HUD 状态（串行路径；混合档已在上面并行跑完）──
        //
        // ⚠️ 这里原来还有一条**工作池**分支（`decode::scan_hud_池`，生产者 ‖ 工作池）。
        //    2026-10-11 实现并实测后**删除**：本机分析端到端已 CPU 饱和，池只是
        //    把同样多的计算换几个核跑，墙钟逐项平局（69.4 s vs 69.6 s 等），
        //    抢解码的核反而更慢。详见 README「算法验证」。
        if cfg.use_hud && !并行 && !流水线 && !合并链用 {
            // 工作池（>=2 线程）：结果与串行逐帧一致，失败自动退回串行
            if cfg.工作池 >= 2 {
                let t = Instant::now();
                let n = decode::scan_hud_池(
                    &sh, &ffmpeg, &video, frames, cfg.工作池, &mut hud,
                    &已分析, &参数2, 跳帧.继承未分析(), None, None,
                );
                if n > 0 {
                    push_log(&sh, crate::ui_text::日志_工作池(cfg.工作池, 实算));
                    push_log(&sh, crate::ui_text::日志_单遍耗时(
                        crate::ui_text::阶段名_HUD, t.elapsed().as_secs_f32()));
                    push_log(&sh, crate::ui_text::日志_HUD完成(hud.len()));
                } else {
                    push_log(&sh, crate::ui_text::日志_工作池退回);
                }
            }
            if cfg.工作池 < 2 || hud.is_empty() {
              match hud::Detector::载(ncc档) {
                Ok(det) => {
                    let t = Instant::now();
                    decode::scan_hud(
                        &sh,
                        &ffmpeg,
                        &video,
                        frames,
                        &det,
                        &mut hud,
                        &已分析,
                        &参数2,
                        跳帧.继承未分析(),
                    );
                    push_log(
                        &sh,
                        crate::ui_text::日志_单遍耗时(
                            crate::ui_text::阶段名_HUD,
                            t.elapsed().as_secs_f32(),
                        ),
                    );
                    push_log(&sh, crate::ui_text::日志_HUD完成(hud.len()));
                }
                Err(e) => {
                    push_log(&sh, crate::ui_text::日志_模板失败退回顾(e.to_string()));
                }
              }
            }
        }

        // ── 判定 ──
        if !diffs.is_empty() && 签名.len() != diffs.len() * decode::签名字节 {
            push_log(&sh, "微型签名不可用（该分析路径未采集）——类型判定降级为缓冲处理");
        }
        let mut states = classify::classify(&diffs, &hud, &签名, &cfg);
        let segments = classify::build_segments(&mut states, &diffs, &hud, &签名, &cfg);
        // 段类型统计（10-19）：一次跑完按类型一目了然（调试/验证用，生产也留痕）
        if !segments.is_empty() {
            let mut cnt = std::collections::BTreeMap::new();
            for s in &segments {
                *cnt.entry(s.类型.名()).or_insert(0usize) += 1;
            }
            let 汇 = cnt
                .iter()
                .map(|(k, v)| format!("{k}×{v}"))
                .collect::<Vec<_>>()
                .join(" ");
            push_log(&sh, format!("段类型统计：{汇}"));
        }
        let scores: Vec<f32> = if hud.len() == frames {
            hud.iter().map(|h| h.btn_pause).collect()
        } else {
            vec![0.0; frames]
        };
        let elapsed_ms = t0.elapsed().as_secs_f64() * 1000.0;
        // 帧效率基准（纯解码地板）：缓存有就读（同步一次 IO，快）；没有则先显示
        // 其它指标，测量交给下面的后台线程（首次分析后懒测量，只测一次/视频）。
        let 地板 = decode::读解码地板(&video);

        // ── 音频响度（时间轴音频轨；2026-10-17 用户报「音频序列没有响度」）──
        // 解码音频（单声道 8k s16）→ 逐帧 RMS → 0..1。全片 1 秒级；
        // 无音频/失败 → 空表（轨道只画底色）。用与分析同一个 ffmpeg（mui 有全套音频解码）。
        if let Ok(mut g) = sh.lock() {
            g.stage = crate::ui_text::阶段_响度.into();
        }
        let 响度 = decode::音频响度(&ffmpeg, &video, fps, frames);
        if !响度.is_empty() {
            push_log(&sh, crate::ui_text::日志_响度(响度.len()));
        }

        let mut g = sh.lock().unwrap_or_else(|e| e.into_inner());
        g.result = Some(Analysis {
            frames,
            fps,
            scores,
            diffs,
            hud,
            states,
            segments,
            签名: 签名.clone(),
            source: video.clone(),
            elapsed_ms,
            used_hud: cfg.use_hud,
            实算,
            响度,
        });
        g.running = false;
        g.progress = 1.0;
        g.stage = crate::ui_text::阶段_完成耗时(elapsed_ms / frames.max(1) as f64);
        drop(g);
        let 指标 = crate::ui_text::指标行(frames, (elapsed_ms / 1000.0) as f32, fps, 地板);
        // ★ 通知点（分析完成）——同码同文案：日志 + Windows 系统通知
        crate::notify::通知(
            crate::log::码::分析_完成,
            &[&frames.to_string(), &format!("{:.0}", elapsed_ms), &指标],
        );

        // ── 帧效率基准懒测量（2026-10-15）──
        // 首次分析该视频时后台跑一遍「纯解码地板」（全片 `-f null`，数秒~十几秒；
        // 不阻塞任何界面），测完写磁盘缓存 → 之后分析/导出的完成信息带帧效率。
        // 命中缓存 / 失败都静默（只是指标，不影响流程）。
        if 地板.is_none() {
            let ff = ffmpeg.clone();
            let vid = video.clone();
            let sh2 = sh.clone();
            thread::spawn(move || {
                if let Some((f, 新测)) = decode::确保解码地板(&ff, &vid, frames, fps) {
                    if 新测 {
                        push_log(&sh2, crate::ui_text::日志_地板已测(f));
                    }
                }
            });
        }
    });
}
