//! 导出：把「删掉暂停段」这件事落成真正的 mp4/mkv。
//!
//! ## 为什么是「trim + concat 滤镜图」而不是逐帧重编码
//!
//! Python 版（`py开发板/analyzer.py`）踩过一条完整的阶梯，我们直接继承其中
//! **已被 31 分钟真实素材验证过**的那一级：
//!
//! ```text
//!   1) 关键帧无损直通：段起点都落在关键帧 → 逐段 -c copy + concat，零重编码
//!   2) 单遍滤镜编码：一张 filter_complex 里 trim + concat，一次成型
//!   3) 逐帧管道写入器（兜底，我们暂时不做）
//! ```
//!
//! ## ★ 音频（以及其他一切非视频的东西）：**复制流，绝不自动重压**
//!
//! 产品口径（用户原话）：「除了工具改的视频，其他东西应该复制流，不要自动压」。
//!
//! 视频之所以必须重编，只是因为**要删帧**（滤镜 `trim` 要求解码）；
//! 音频从头到尾只是**被切段再拼回去**，没有任何理由重新压一遍 ——
//! 重压会白掉一代音质、白丢一次体积、还白等一次编码。
//!
//! 所以音频走 `剪音频`：逐区间 `-ss/-t + -c:a copy` 抽片段 → `concat -c copy`
//! 拼成整条 → 与无声视频 `-c copy` 混流。**全链路零重编码。**
//! 只有当源音频的编解码/容器组合真装不进目标容器时（例如 Opus 塞进老版本 MP4），
//! 才回退到 `剪音频_重编`（AAC 192k）—— 能复制就复制，不能才压，并且**明说原因**。
//!
//! 界面上的「保留音频」开关只决定「音频要不要 **进成品**」，不再决定「要不要压」。
//!
//! ## 音频不再进滤镜图（推翻 Python 版的老经验，实测见 `导出一块` 注释）
//!
//! Python 版留下的两条结论，现在**只对「回退到重编」那条路**还成立：
//!
//! 1. ~~滤镜图里音频分支必须永远存在~~ —— 老经验说 `concat=n=N:v=1:a=0`
//!    在分支多时只吐极少帧（100 个单帧分支只出 2 帧）。**在本机 ffmpeg 7.1 上
//!    复测不成立**：60 个 10 帧区间输出恰好 600 帧。而「补一条音频分支 + `anullsink`」
//!    反倒会让 ffmpeg 收尾抛断言、返回非 0 退出码。⇒ 视频遍直接 `a=0`。
//! 2. **源没有音频时用 `anullsrc` 补一路静音** —— 只在 `剪音频_重编`（兜底）里还需要。
//! 3. **绝不能用 `-shortest` 收尾**。AAC 按包对齐，音频会比视频短零点几秒，
//!    `-shortest` 会把尾部视频帧砍掉。**混流那一步同样不能加**。
//!
//! 另外 Python 版还踩了「区间一多，音频滤镜图会慢到几十分钟」，
//! 所以那边有 `_MAX_RANGES_PER_CHUNK = 200` 的分组。我们这里同样分组。
//!
//! ## 与 Python 版的差异（都是有意的）
//!
//! * Python 侧逐区间用「最近关键帧做输入 seek」优化；我们第一遍就把区间
//!   收敛到通常只有几十段（57326 帧素材里真暂停约 2 分钟），单遍滤镜足够快。
//! * Python 侧有 GPU 能力探测（qsv/amf/videotoolbox）；我们只暴露
//!   **导出硬件 {CPU, GPU, CUDA, DLSS} × 编码格式 {跟随源, H.264, H.265} + 容器**，
//!   真正的 `-c:v` 靠 `ffmpeg -encoders` 实测过滤 —— 没有就沿回退链降级。
//! * ★ **Python 侧音频是重编码的**（滤镜 `atrim` 走一遍 → `-c:a aac`，直通路径
//!   也重新压成 AAC 192k）。我们**不沿用这一条**：音频改走复制流，理由见上。
//!   这是本模块与 Python 版**唯一一处有意的行为分歧**。

mod audio;
mod capability;
mod dlss;
mod filters;
mod format;
mod plan;

use self::audio::*;
use self::capability::*;
use self::dlss::*;
use self::filters::*;
use self::format::*;
use self::plan::*;

use crate::log_codes as 码;

use crate::engine::{Shared, FRAME_AUTO_DEL, FRAME_MANUAL_DEL};
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};

/// 单次滤镜图里最多放多少个区间 —— 与 Python 版 `_MAX_RANGES_PER_CHUNK` 一致。
///
/// 超过这个数 ffmpeg 的滤镜图初始化会指数级变慢，而且**期间不输出 `-progress`**，
/// 界面上看就是「卡住不动」。
const 每块区间上限: usize = 200;

/// 导出并行路数（**CPU 编码**专用；2026-10-16 B98 首标定，**2026-10-17 重标定 4→2**）。
///
/// B98（qp0 时代）：medium 串行 ≈45s → faster×4 路 **22.2s**——4 路最优。
/// **10-17 视觉无损（crf14）重标定**——编码变轻、重复解码（每路从源全片解码）占比升：
/// - 矩阵同会话：2 路 124.1s / 3 路 135.4s / 6 路 149.4s——3/6 显著劣于 2；
/// - 交错（方向三组一致）：4 路 136.3/136.2（慢窗）、93.8（冷却后）
///   vs **2 路 123.7/125.8（慢窗）、88.4（冷却后）**——2 路快 5.8~9%。
/// - 机制：N 路 = N× 全片重复解码；crf14 下「2× 解码」的账优于「4× 解码」。
///   `ZT_PARALLEL_N=2..8` 可手动覆盖（排障/复测用）。
/// 每路线程 = `cpu×2/路数`（2× 超订是关键，与合并链段版同源）。GPU（nvenc）不并行。
pub const 导出并行路数: usize = 2;

/// （UI「CPU 分段」行可覆盖本默认：`选项::cpu分段 ∈ 1..=4`；`ZT_PARALLEL_N` 调试口仍在。）

// ══════════════════════════ 导出硬件 · 编码格式 · 容器 ══════════════════════════
//
// 「用什么硬件跑导出」和「压成什么格式」是**两件正交的事**，所以拆成两张表：
//
//     硬件 ∈ { CPU, GPU, CUDA, DLSS }  ← 用户选（2026-10-16 定名「导出硬件」）
//     格式 ∈ { 跟随源, H.264, H.265 }   ← 用户选
//     真正的 `-c:v` = f(硬件, 格式, 源视频编码家族)   ← 见 `编码器名`
//
// 四档的含义（2026-10-16 用户定案）：
//     CPU  = 软解 + 软编（最稳）
//     GPU  = 软解 + NVENC 硬编
//     CUDA = NVDEC 硬解 + NVENC 硬编（全显卡链；吸收原「CUDA 硬解」开关）
//     DLSS = AI 超分链（RTX VSR 引擎）—— **尚未接入**，下拉里置灰
//
// 用户原话：「导出中独立一个编码选择，编码器不管格式」——
// 之前那张表把两者捆成四个交叉项（`CPU (H.264)` / `GPU(H.265)` …），
// 既啰嗦、又没地方写硬件型号。现在拆开，交叉点只在 `编码器名` 一处收口。



impl 导出硬件 {
    pub fn 取短名(self) -> &'static str {
        match self {
            Self::CPU => "CPU",
            Self::GPU => "GPU",
            Self::CUDA => "CUDA",
            Self::DLSS => "DLSS",
        }
    }

    /// 输入侧要不要硬解（`-hwaccel cuda`）—— **只有 CUDA 档要**。
    ///
    /// CUDA 档 = NVDEC 硬解 + NVENC 硬编（全显卡链）；原「CUDA 硬解」开关
    /// 并入此档后退役（2026-10-16 用户定案）。
    pub fn 要硬解(self) -> bool {
        matches!(self, Self::CUDA)
    }

    /// 是否**可用** —— DLSS 需要系统里有超分引擎（NVIDIA App）或已复制到收纳目录；
    /// 其余档位永远可用。UI 用它决定置灰（每次读两个文件系统状态，轻量）。
    pub fn 判断是否可用(self) -> bool {
        match self {
            Self::DLSS => crate::engine::dlss::判断引擎是否可用(),
            _ => true,
        }
    }

    /// 下拉里显示的名字：`CPU · i9-14900HX`（读不到型号就只留档位名）
    pub fn 取显示名(self) -> String {
        let 型 = match self {
            Self::CPU => crate::engine::hw::紧凑cpu(),
            Self::GPU | Self::CUDA | Self::DLSS => crate::engine::hw::紧凑gpu(),
        };
        if 型.is_empty() {
            self.取短名().to_owned()
        } else {
            format!("{} · {}", self.取短名(), 型)
        }
    }

    pub fn 取说明(self) -> &'static str {
        match self {
            Self::CPU => "用 CPU 压缩：哪台机器都能跑，显卡再老也不出岔子",
            Self::GPU => "用显卡压缩（NVENC）：快得多；显卡不可用会自动回退 CPU",
            Self::CUDA => "全显卡链：NVDEC 硬解 + NVENC 硬编（原「CUDA 硬解」开关并入此档）",
            Self::DLSS => {
                "AI 超分 + 插帧（RTX VSR 引擎 ×2/×4/×8）——借用系统能力（NVIDIA App），首次自动复制引擎"
            }
        }
    }
}



impl 编码格式 {
    pub fn 取名称(self) -> &'static str {
        match self {
            Self::跟随源 => "跟随源视频",
            Self::H264 => "H.264",
            Self::H265 => "H.265",
        }
    }

    pub fn 取说明(self) -> &'static str {
        match self {
            Self::跟随源 => "源是 H.264 就用 H.264、是 H.265 就用 H.265，不动片子原本的编码家族（推荐）",
            Self::H264 => "兼容性最好（老设备、浏览器都认），同画质体积略大",
            Self::H265 => "同画质体积更小，编码慢些，很老的设备可能不认",
        }
    }

    /// 这一档要不要 H.265（`跟随源` 得看源视频编码家族说话）
    pub fn 要265(self, 源编码: Option<&str>) -> bool {
        match self {
            Self::H264 => false,
            Self::H265 => true,
            Self::跟随源 => {
                matches!(源编码, Some(c) if c.starts_with("hevc") || c.starts_with("h265"))
            }
        }
    }
}



// ⚠️ 这里原来还有一张 `质量档`（CRF 16~28）—— 已**整表删除**。
//    本工具的职责是"把暂停段剪掉"，不是当转码器。画质/预设不该由用户在这里选：
//    视频不走有损档（直通 `-c copy` 或「视觉无损」重编码，见 `编码效率` / `编码参数`）。



// ══════════════════════ 音频导出格式（完整导出，2026-10-15） ══════════════════════
//
// 用户需求：「音频导出格式为 PR 支持的格式 + FLAC；原格式 > 音质要求下 PR 能用」。
// 落在实现上：
// * **跟随原格式（默认）** —— 能直接复制就复制（aac→m4a / mp3 / flac / pcm→wav）；
//   复制不了的（opus/vorbis 等 PR 不认或封装不稳）**自动转 FLAC**（无损、PR 能用）；
// * FLAC / WAV = 无损转码；MP3 / AAC = 有损通用档。
// PR（Premiere Pro）对 aac/mp3/wav/flac/alac 均原生支持。



// ══════════════════════════ 编码效率选择（2026-10-16，2026-10-17 修订）══════════════════════════
//
// 用户定案：「工具要求完全无损、一点画质都不丢」——**不再提供「有损」档**。
// 导出视频只有两种走法，区别在效率与切点精度：
//
// * 关键帧直通（默认）：吸附切点 → `-c copy` 原样拼（快数十倍、体积≈源、**逐字节无损**）；
//   直通不可行（罕见）时**自动转「视觉无损」**——绝不退回普通有损。
// * 视觉无损：不直通、不吸附；全程 crf14/cq17 视觉无损重编码。切点帧精确；
//   体积 ≈1/3.6、全生态可播。
//
// ⚠️ 2026-10-17 修订：原「无损重编码」档（x264 qp=0 / nvenc lossless）**整体退役**——
//    数学无损在 H.264 里**物理上强制 High 4:4:4 profile**，系统播放器/多数硬件解码器
//    不认 444 → 用户实报「非 dlss 导出都是黑屏」。数学无损与广泛可播互斥、无两全解，
//    故重编码档统一改「视觉无损」（实测 vs 数学无损：x264 crf14=48.8dB / nvenc
//    p1+cq17=47.5dB——肉眼不可辨、体积 ≈1/3.6）；「真无损」需求由直通档承担
//    （-c copy 原样保留、本身可播）。用户拍板（2026-10-17 早）。
//
// 取代此前的「保留原关键帧」「切点吸附关键帧」两个开关（吸附并入直通档内建）。
// 历史实测（B99f/B102）：qp0 / nvenc lossless 逐像素 `inf`；全片耗时直通 ~16s vs
// 重编码 ~105s（15.8min 素材）。



impl 编码效率 {
    pub fn 取名称(self) -> &'static str {
        match self {
            Self::关键帧直通 => "关键帧直通",
            Self::视觉无损 => "视觉无损",
        }
    }

    /// 下拉逐项说明（悬停用）
    pub fn 取说明(self) -> &'static str {
        match self {
            Self::关键帧直通 => {
                "不重编码、直接拼原片（切点吸附到关键帧）；不可行时自动转视觉无损。\
                 逐字节无损、快数十倍、体积≈源"
            }
            Self::视觉无损 => {
                "全程重新压缩（crf14/cq17，≈48dB 肉眼不可辨）；切点帧精确、不吸附。\
                 体积≈1/3.6、全生态可播（数学无损因 4:4:4 播放问题已退役）"
            }
        }
    }
}

// ══════════════════════════ DLSS：超分倍数 · 插帧帧率（2026-10-16）══════════════════════════
//
// 用户定案（2026-10-16 深夜）：
// * 「那就都用 ×2 / ×4 / ×8 吧」—— 超分直接用**引擎原生倍数**（DLISR 只支持
//   ×2/×4/×8，Scale=3 报 InvalidParameter，官方文档实锤"could be 2, 4 or 8"），
//   **零缩放直达**：输出 = 源分辨率 × 倍数，不做任何重采样对齐（缩放在数学上
//   不可逆——"超到超过目标再缩回"的质量顾虑被这个设计直接绕开）。
//   ×8 的典型用途：小源救赎（480p×8≈4K、360p×8≈2.9K）。
// * 「1 DLAA / 2 / 4 / 8」（2026-10-16 深夜升级）—— 新增 **DLAA（×1）** 档：
//   分辨率不变，走 DLSS 超分引擎的 DLAA 模式（PerfQuality=5）做画面增强
//   （抗锯齿/微锐化/颗粒收敛）。其余 ×2/×4/×8 仍走 DLISR 引擎原生倍数。
// * 「帧生成 {1 2 4}」（2026-10-16 深夜改版）—— 从「光流 minterpolate 目标帧率」
//   升级为 **DLSS 帧生成（DLSSG）×1/×2/×4 倍率**：×2 = 帧数翻倍（2N-1 帧），
//   ×4 = 两级 DLSSG 连乘（4N-3 帧）。内置块级场景切换检测（auto-reset），
//   场景突变处用干净副本替代混乱伪影。工具 = zt_dlssg.exe（内嵌释放）。



impl 超分倍数 {
    /// 输出 = 源 × 倍数（DLAA = ×1 不变分辨率）
    pub fn 取倍数(self) -> u32 {
        match self {
            Self::DLAA => 1,
            Self::X2 => 2,
            Self::X4 => 4,
            Self::X8 => 8,
        }
    }

    pub fn 取名称(self) -> &'static str {
        match self {
            Self::DLAA => "DLAA",
            Self::X2 => "×2",
            Self::X4 => "×4",
            Self::X8 => "×8",
        }
    }

    /// 下拉逐项说明（悬停用）
    pub fn 取说明(self) -> &'static str {
        match self {
            Self::DLAA => "分辨率不变（1×）：DLSS 抗锯齿引擎做画面增强（去锯齿/微锐化/颗粒收敛）",
            Self::X2 => "分辨率翻倍：540p→1080p、1080p→4K、720p→1440p",
            Self::X4 => "分辨率四倍：540p→4K、480p→1080p 以上；算力约为 ×2 的几倍",
            Self::X8 => "分辨率八倍（小源救赎）：480p→4K 级、360p→2.9K；算力开销最大",
        }
    }
}



impl 插帧 {
    /// 帧生成倍率（1/2/4）
    pub fn 取倍数(self) -> u32 {
        match self {
            Self::X1 => 1,
            Self::X2 => 2,
            Self::X4 => 4,
        }
    }

    pub fn 取名称(self) -> &'static str {
        match self {
            Self::X1 => "1×",
            Self::X2 => "2×",
            Self::X4 => "4×",
        }
    }

    /// 下拉逐项说明（悬停用）
    pub fn 取说明(self) -> &'static str {
        match self {
            Self::X1 => "不插帧（保持原帧率，只做超分/增强）",
            Self::X2 => "帧数翻倍：30→60fps（DLSS 帧生成，每两帧间生成一帧；内置场景切换检测）",
            Self::X4 => "帧数四倍：30→120fps（帧生成两级连乘）；耗时约为 ×2 的两倍",
        }
    }
}

// ══════════════════════════ 导出选项 ══════════════════════════

#[derive(Clone)]
pub struct 选项 {
    pub 视频: String,
    pub 输出: PathBuf,
    pub fps: f32,
    /// 保留区间（左闭右开）
    pub 区间: Vec<(usize, usize)>,
    /// `导出硬件表` 的下标（CPU / GPU / CUDA / DLSS）—— 用哪套硬件跑导出
    pub 导出硬件: usize,
    /// `编码格式表` 的下标（跟随源 / H.264 / H.265）—— 只管"压成什么"
    pub 编码格式: usize,
    pub 容器: usize,
    /// 音频轨（复用 Python 版做法：源有音频就剪进去，没有就补静音）
    pub 要音频: bool,
    /// 音频处理方式（2026-10-15 用户设计）：`false` = 跟随剪切（默认，音频跟着
    /// 保留区间剪、混入成片）；`true` = **完整导出**（源音频不剪，整条导出为
    /// 独立音频文件——**成片不含音频**）。仅当 [`要音频`] 为 true 时有意义。
    pub 音频完整导出: bool,
    /// 完整导出的音频格式（[`音频格式表`] 下标，默认 0 = 跟随原格式）。
    /// 仅 [`音频完整导出`] 为 true 时使用。
    pub 音频导出格式: usize,
    /// 编码效率选择（2026-10-16 用户定案）：**两档都零损失**，见 [`编码效率`]。
    /// 关键帧直通 = 直通优先（吸附内建）+ 失败自动转视觉无损；
    /// 视觉无损 = 不直通、不吸附、全程 crf14/cq17。
    pub 编码效率: 编码效率,
    /// DLSS 链的**超分倍数**（[`超分倍数表`] 下标，默认 0 = ×2）——仅 DLSS 档使用
    pub 超分倍数: usize,
    /// DLSS 链的**插帧目标帧率**（[`插帧表`] 下标，默认 0 = 关）——仅 DLSS 档使用
    pub 插帧帧率: usize,
    /// **CPU 档并行分段数**（1..=4，默认 2）——2026-10-17 用户设计（UI「CPU 分段」行）。
    /// 仅 CPU 编码路径生效（nvenc 硬件编码与 DLSS 链固定单路，nvenc 并行实测净亏）。
    pub cpu分段: usize,
}

impl 选项 {
    pub fn 硬件(&self) -> 导出硬件 {
        导出硬件表.get(self.导出硬件).copied().unwrap_or(导出硬件::CPU)
    }
    pub fn 格式档(&self) -> 编码格式 {
        编码格式表
            .get(self.编码格式)
            .copied()
            .unwrap_or(编码格式::跟随源)
    }
    /// 真正要用的 `-c:v` 值 —— 格式选了 `跟随源` 时得看源视频的编码家族。
    pub fn 解析编码器名(&self, 源编码: Option<&str>) -> &'static str {
        编码器名(self.硬件(), self.格式档(), 源编码)
    }
    pub fn 容器(&self) -> &'static 容器项 {
        容器表.get(self.容器).unwrap_or(&容器表[0])
    }
    /// DLSS 链的超分倍数（越界回退 ×2）
    pub fn 超分(&self) -> 超分倍数 {
        超分倍数表
            .get(self.超分倍数)
            .copied()
            .unwrap_or(超分倍数::X2)
    }
    /// DLSS 链的插帧目标（越界回退「关」）
    pub fn 插帧(&self) -> 插帧 {
        插帧表.get(self.插帧帧率).copied().unwrap_or(插帧::X1)
    }
}

/// 导出结果（回给 UI 弹窗显示）
pub struct 结果 {
    pub 成功: bool,
    pub 消息: String,
    pub 用时秒: f32,
    pub 实际编码器: String,
    pub 直通: bool,
    /// 成片帧数（保留区间总帧，吸附后口径）——性能指标用（见 `log_text::指标行`）
    pub 总帧: usize,
    /// 导出完成文案（含指标行；GUI 层用它发系统通知，CLI 层用它写日志）
    pub 完成文案: String,
}

// ══════════════════════════ 区间 → 关键帧核对 ══════════════════════════



// ══════════════════════════ 切点吸附关键帧 ══════════════════════════



// ══════════════════════════ 音频探测 ══════════════════════════


// ══════════════════════════ 滤镜图 ══════════════════════════







// ══════════════════════════ v2 快进锚定（2026-10-17）══════════════════════════
//
// 背景：并行导出每一路都要「从源 0 解到自己的区间」（ffmpeg 顺序解码），N 路
// 就付 N 遍全片解码。实测（§报告）：2 路时非编码时间的大头就是这 N 遍重复解码。
//
// 方案：每路用「输入级 -ss 快进」跳过自己第一个区间之前的大部分内容，
// 滤镜链的区间帧号整体平移 `-F0`（F0 = `-ss` 的**实际落点帧号**）。
//
// `-ss` 的落点有 ±0~+3 帧的「地址相关漂移」（实测 19 值矩阵：无简单公式，
// 但对同一条命令 100% 确定性）——所以 F0 **不能算、只能测**。测量原理：
//
//   1. 分析链读帧时顺带收集「帧哈希表」（每帧一个采样哈希，index=帧号；
//      `decode::采样哈希`，全片 ~193MB 扫描、~0.1s）；
//   2. 探测命令用**与导出完全相同**的 `-ss` + 滤镜取 22 帧（rawvideo →
//      rust 算同一采样哈希）；
//   3. 枚举 F0 候选（请求点 ±若干帧）：把「表[x..x+20]」与「探测前 20 帧」
//      逐项比——**连续 20 帧指纹全等**即命中 → `F0 = x`（零假设）；
//   4. 多命中（周期性内容）或全落空 → 弃用（回退全解）。
//
// 安全性：全链「测出来才用、测不出就退」——失败路径 = 现行全解行为，正确性
// 与 v2 前完全一致。`ZT_NO_V2=1` 强制关闭（对照实验用）。
//
// （历史：首版曾用「关键帧 + showinfo 双锚」——实锤 ffmpeg_mui 没有 showinfo
// 滤镜（而 mui 是分析链首选引擎）→ 换成「采样哈希 + 连续指纹对位」，零滤镜
// 依赖、全引擎通用，且不需要「关键帧」概念。）






// ══════════════════════════ 单遍执行 ══════════════════════════

/// 跑一个 ffmpeg，解析 `-progress pipe:1` 推进进度；返回是否成功。
fn 运行命令(ffmpeg: &str, 参数: &[String], 共享状态: &Arc<Mutex<Shared>>, 总帧: usize) -> Result<(), String> {
    跑_数帧(ffmpeg, 参数, 共享状态, 总帧).map(|_| ())
}

/// 与 [`跑`] 相同，但额外返回 ffmpeg `-progress` 的**最终 `frame=` 计数**
/// （参数里需带 `-progress pipe:1`；没有该参数时返回 0）。
///
/// 用途：直通「抽片段」的**帧数校验** —— `-c copy` 的输入 seek 落点在部分
/// 容器（如无关键帧索引的 flv）上不可预测，会让片段丢帧/多帧；帧数对不上
/// `(e - s)` 就否决直通（调用方回退重编码，宁慢勿错）。
/// 根因与实测数据见 `文档/flv直通丢帧调查-2026-10-15.md`。
fn 跑_数帧(
    ffmpeg: &str,
    参数: &[String],
    共享状态: &Arc<Mutex<Shared>>,
    总帧: usize,
) -> Result<usize, String> {
    跑_数帧_槽(ffmpeg, 参数, 共享状态, 总帧, None)
}

/// [`跑_数帧`] 的并行版：`槽 = Some(i)` 时进度写进 `Shared.并行进度[i]`
/// （存该路**已完成帧数**），总进度 = 各槽之和 ÷ 总帧 —— 因各路口径一致、
/// 常驻单调，天然不闪跳。单路传 `None`，行为与老路径逐字节等价。
fn 跑_数帧_槽(
    ffmpeg: &str,
    参数: &[String],
    共享状态: &Arc<Mutex<Shared>>,
    总帧: usize,
    槽: Option<usize>,
) -> Result<usize, String> {
    // ── 调试口（2026-10-17 nvenc 并行排查）：ZT_DUMP_CMD=1 → 完整命令行打 stderr ──
    if std::env::var("ZT_DUMP_CMD").is_ok() {
        eprintln!("[ZT_DUMP_CMD] ffmpeg = {ffmpeg}");
        for (i, a) in ["-y", "-hide_banner", "-loglevel", "error", "-nostats", "-nostdin"]
            .iter()
            .map(|s| s.to_string())
            .chain(参数.iter().cloned())
            .enumerate()
        {
            eprintln!("[ZT_DUMP_CMD]   [{i}] {a}");
        }
    }
    let mut child = Command::new(ffmpeg)
        .args(["-y", "-hide_banner", "-loglevel", "error", "-nostats", "-nostdin"])
        .args(参数)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("启动 ffmpeg 失败：{e}"))?;

    // `-progress pipe:1` 打在 stdout；逐行读 `frame=N`（进度 + 最终帧数）。
    let 帧数 = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let mut 读线程 = None;
    if let Some(out) = child.stdout.take() {
        let 共享状态副本 = 共享状态.clone();
        let 帧数2 = 帧数.clone();
        读线程 = Some(std::thread::spawn(move || {
            let r = BufReader::new(out);
            for line in r.lines().map_while(Result::ok) {
                if let Some(v) = line.strip_prefix("frame=") {
                    let n: usize = v.trim().parse().unwrap_or(0);
                    帧数2.store(n, std::sync::atomic::Ordering::Relaxed);
                    if let Ok(mut g) = 共享状态副本.lock() {
                        if 总帧 > 0 {
                            match 槽 {
                                None => g.progress = (n as f32 / 总帧 as f32).min(1.0) * 0.98,
                                Some(i) if i < g.并行进度.len() => {
                                    g.并行进度[i] = n as f32;
                                    let 合: f32 = g.并行进度.iter().sum();
                                    g.progress = (合 / 总帧 as f32).min(1.0) * 0.98;
                                }
                                Some(_) => {}
                            }
                        }
                    }
                }
            }
        }));
    }
    let out = child.wait_with_output().map_err(|e| format!("等待 ffmpeg 失败：{e}"))?;
    if let Some(t) = 读线程 {
        let _ = t.join();
    }
    if out.status.success() {
        Ok(帧数.load(std::sync::atomic::Ordering::Relaxed))
    } else {
        let e = String::from_utf8_lossy(&out.stderr);
        Err(format!("ffmpeg 退出码 {:?}：{}", out.status.code(), e.trim().chars().take(400).collect::<String>()))
    }
}


/// 单遍滤镜导出一个分块 —— **只出画面**。
///
/// 音频不在这里落地（进 `anullsink`），因为音频统一在编码完成后单独走
/// 「复制流」剪接再混流（见 `剪音频` / `混流`）。这样音频一次都不会被重压，
/// 而且多块拼接时也不会出现「只有最后一块有音频」的问题。
#[allow(clippy::too_many_arguments)]
fn 导出一块(
    共享状态: &Arc<Mutex<Shared>>,
    ffmpeg: &str,
    参: &选项,
    块区间: &[(usize, usize)],
    脚本: &Path,
    输出: &Path,
    编名: &str,
    槽: Option<usize>,
    线程: usize,
    源8bit: bool,
    快进: Option<(f64, usize)>,
) -> Result<(), String> {
    // **这一遍只出画面**：滤镜图里根本不画音频分支（`a=0`）。
    // 音频统一等编码结束后单独走「复制流」剪接再混流（见 `剪音频` / `混流`）。
    //
    // ⚠️ 旧代码在这里画一条音频分支再拿 `anullsink` 吃掉，理由是
    //    「`concat=n=N:v=1:a=0` 在分支多时只吐极少帧」（Python 版的老经验）。
    //    **实测在本机 ffmpeg 7.1 上不成立**：60 个 10 帧区间、纯视频 concat
    //    输出恰好 600 帧，分毫不差。反倒是 `anullsink` 那条路会让 ffmpeg
    //    收尾时抛 `Assertion best_input >= 0 failed` 并**返回非 0 退出码**
    //    （产物其实是完整的，但工具按失败处理会把文件删掉）。
    //    两头一权衡：干脆不出音频分支，也不再需要补 `anullsrc` 输入。
    // v2 快进链（2026-10-17）：区间帧号整体平移 `-f0`（相对 `-ss` 落点）。
    let 平移 = match 快进 {
        Some((_, f0)) => 平移区间(块区间, f0),
        None => 块区间.to_vec(),
    };
    写滤镜脚本(脚本, &平移, 参.fps, false, 0, false)
        .map_err(|e| format!("写滤镜脚本失败：{e}"))?;

    // ── 输入侧：只有主输入一路 ──
    // 零拷贝链条件（2026-10-17）三件事：用户选了 CUDA 档 + 编码**实际**落在 NVENC
    // 上（回退成软编时自动撤掉，不产生「硬解 + 软编」的白往返）+ **源为 8bit**。
    // 10bit 源的「静默降 8」依赖 `-pix_fmt yuv420p`（CPU 侧显式转换），与零拷贝
    // 互斥 —— 位深 >8 时不启用零拷贝（走下载模式，保旧行为）。
    let 零拷贝 = 参.硬件().要硬解() && 编名.ends_with("_nvenc") && 源8bit;
    let mut a: Vec<String> = 输入硬解参数(零拷贝);
    if let Some((t0, _)) = 快进 {
        // v2：输入级快进（探测与导出的字符串必须一致 —— 同一 f64 同一格式化）。
        a.push("-ss".to_owned());
        a.push(format!("{t0:.6}"));
    }
    a.push("-i".to_owned());
    a.push(参.视频.clone());

    // ⚠️ `-filter_complex_script` 在 ffmpeg 9.0 已被**删除**（7.1 起弃用）——
    //    我们的 mui（9.0.2）直接报 Unrecognized option（2026-10-15 B96 实锤：
    //    GPU 重编码经 mui 全挂）。新语法 `-/filter_complex <文件>` 在 7.1
    //    （cat / gyan）与 9.0.2（mui）上都可用，统一用它（语义完全等价）。
    a.extend([
        "-/filter_complex".to_owned(),
        脚本.to_string_lossy().into_owned(),
        "-map".to_owned(),
        "[outv]".to_owned(),
    ]);
    a.extend(编码参数(编名, 线程));
    if 零拷贝 {
        // `-pix_fmt yuv420p` 与零拷贝互斥（2026-10-17 实锤：它让 ffmpeg 在编码前
        // 插 `auto_scale`，显存帧→CPU yuv420p 是非法转换，报 `Impossible to
        // convert between the formats supported by the filter 'Parsed_concat_9'
        // and the filter 'auto_scale_0'`）——移除之。nvenc 显存帧输出天然
        // yuv420p（实测 `h264 (Main), yuv420p`），本参数对 8bit 源本就冗余。
        if let Some(p) = a.iter().position(|x| x == "-pix_fmt") {
            a.drain(p..=p + 1);
        }
    }
    // 视频遍一律 `-an`：音频稍后**单独**剪、单独混流（全链路 `-c:a copy`）。
    a.extend(["-an"].map(String::from));
    a.extend(["-progress", "pipe:1"].map(String::from));
    a.extend(参.容器().附加.iter().map(|s| s.to_string()));
    a.push(输出.to_string_lossy().into_owned());

    let 总帧: usize = 块区间.iter().map(|(s, e)| e - s).sum();
    match 跑_数帧_槽(ffmpeg, &a, 共享状态, 总帧, 槽) {
        Ok(_) => Ok(()),
        Err(e) => {
            // ── 零拷贝兜底（2026-10-17）──
            // 个别环境/素材上 `-hwaccel_output_format cuda` 可能失败（旧驱动等）——
            // 自动撤掉该参数、按标准硬解（下载模式）重试一次：速度回落到旧档位，
            // 但保证能出片（生产语义不变；8bit 源下无 `-pix_fmt` 不影响输出格式，
            // nvenc 默认即 yuv420p）。
            if a.iter().any(|x| x == "-hwaccel_output_format") {
                码::记日志(码::零拷贝链回退, "");
                let mut a2 = a.clone();
                if let Some(p) = a2.iter().position(|x| x == "-hwaccel_output_format") {
                    a2.drain(p..=p + 1);
                }
                return 跑_数帧_槽(ffmpeg, &a2, 共享状态, 总帧, 槽).map(|_| ());
            }
            Err(e)
        }
    }
}

// ══════════════════════════ DLSS：AI 超分链（2026-10-16）══════════════════════════



// ══════════════════════════ 音频：复制流（默认） ══════════════════════════








// ══════════════════════ 完整音频导出（2026-10-15 用户设计）══════════════════════





// ══════════════════════════ 主入口 ══════════════════════════

/// 后台线程版导出：算区间 → 关键帧直通 or 视觉无损重编码 → 回传结果。
pub fn spawn(
    共享状态: Arc<Mutex<Shared>>,
    参: 选项,
    ffmpeg: String,
    回传: std::sync::mpsc::Sender<结果>,
) {
    std::thread::spawn(move || {
        let t0 = std::time::Instant::now();
        {
            let mut g = 共享状态.lock().unwrap_or_else(|e| e.into_inner());
            g.running = true;
            g.progress = 0.0;
            g.stage = crate::log_text::阶段_导出准备.into();
        }

        let r = 实际运行导出(&共享状态, &ffmpeg, &参);
        let 用时 = t0.elapsed().as_secs_f32();

        {
            let mut g = 共享状态.lock().unwrap_or_else(|e| e.into_inner());
            g.running = false;
            g.progress = if r.成功 { 1.0 } else { g.progress };
            g.stage = if r.成功 {
                crate::log_text::阶段_导出完成(用时).into()
            } else {
                crate::log_text::阶段_导出失败.to_owned()
            };
        }
        let mut 完成文案 = String::new();
        if r.成功 {
            完成文案 = 完成上报(&参, &r, 用时);
        } else {
            码::记日志(码::导出失败, &r.消息);
        }
        let _ = 回传.send(结果 {
            用时秒: 用时,
            完成文案,
            ..r
        });
    });
}

/// 导出完成「上报」：算好完成文案并返回（**不弹通知** —— 通知属展示层职责）。
///
/// 调用方：GUI 的 [`spawn`] 把文案塞进结果、由 app 轮询时发通知；
/// CLI `--export` 直接把文案写进日志。
pub fn 完成上报(参: &选项, r: &结果, 用时: f32) -> String {
    let 地板 = crate::engine::decode::读解码地板(&参.视频);
    let 指标 = crate::log_text::指标行(r.总帧, 用时, 参.fps, 地板);
    let 输出路径 = 参.输出.to_string_lossy();
    // 文案统一由 log_text 维护（i18n 时只翻这一层；引擎不拼用户可见文案）
    if r.直通 {
        crate::log_text::完成文案_直通(&输出路径, &指标)
    } else {
        crate::log_text::完成文案_重编码(&输出路径, &r.实际编码器, &指标)
    }
}

/// 主流程。**pub** 是为了让 `main.rs --export` 这条无头通路能直接调用它
/// （导出是最容易出错的一段，不能只靠 GUI 手点验证）。
pub fn 实际运行导出(共享状态: &Arc<Mutex<Shared>>, ffmpeg: &str, 参: &选项) -> 结果 {
    // ⚠️ 计时在这里起，而不是靠 `spawn` 外层传进来 ——
    //    `导出实跑` 现在是 pub（无头 `--export` 也调它），外层只覆盖了
    //    `spawn` 那条路径，直接调用时 `用时秒` 一直是 0。
    let t0 = std::time::Instant::now();
    let 失败 = |m: String| 结果 {
        成功: false,
        消息: m,
        用时秒: t0.elapsed().as_secs_f32(),
        实际编码器: "—".into(),
        直通: false,
        总帧: 0,
        完成文案: String::new(),
    };

    // ★ DLSS 档但系统没有超分引擎（未装 NVIDIA App、也未复制到收纳目录）——
    //   干净拒绝（下拉里会置灰，这里兜旧设置 / CLI 传进来的情况；
    //   绝不静默换成别的档跑，宁停勿错）。
    if !参.硬件().判断是否可用() {
        return 失败(crate::log_text::导出失败_引擎缺失.into());
    }

    if 参.区间.is_empty() {
        return 失败(crate::log_text::导出失败_无保留区间.into());
    }
    // ★ 进度归零 —— 分析刚跑完时 `progress` 还是 1.0，导出前几个阶段
    //   （查关键帧、读源参数）又没有进度可报，于是进度条会**顶着 100% 干半天活**。
    //   实测采集日志里第一条导出进度就是 `检查关键帧是否对齐… · 100.0%`，
    //   在曲线图上表现为导出曲线从 100 掉到 0 的假竖线。
    if let Ok(mut g) = 共享状态.lock() {
        g.progress = 0.0;
    }
    let mut 总帧: usize = 参.区间.iter().map(|(s, e)| e - s).sum();

    // ── 临时文件全部放在输出文件旁边（exe 侧），绝不碰 %TEMP% ──
    let 目录 = 绝对路径(
        &参
            .输出
            .parent()
            .map(|p| p.to_path_buf())
            .unwrap_or_else(|| PathBuf::from(".")),
    );
    if !目录.exists() {
        if let Err(e) = std::fs::create_dir_all(&目录) {
            return 失败(format!("无法创建输出目录：{e}"));
        }
    }

    // ── ⓪ 源参数探测 + 编码器/引擎决策（**必须先做**！）──
    //
    // ⚠️ 顺序纪律（2026-10-15 B86 踩坑）：所有探测都必须跑在**最终引擎**上。
    //    此前探测在「进来的引擎」（mui 优先）上做、编码器决策却切到完整版 ——
    //    探测全白做：mui 没 showinfo → 关键帧表空 → 直通静默失效；mui 没 pcm 链
    //    → 音频探测失败 → 误判「源无音频」丢音轨。现在：源参数（`-i` 白拿，
    //    任何引擎都行）→ 定编码器/引擎 → 之后一切探测与执行都在定下来的引擎上。
    //
    // 源参数探测（编码家族 → 编码器选型；码率 → 展示）：**只探一次**，所有块共用。
    // 探不到就 `None` —— 编码家族缺失时按 H.264 兜底（`编码器名` 已处理）。
    if let Ok(mut g) = 共享状态.lock() {
        g.stage = crate::log_text::阶段_导出读源参数.into();
    }
    let 源 = crate::engine::decode::probe_source_video(ffmpeg, &参.视频);
    if let Ok(mut g) = 共享状态.lock() {
        g.源编码 = 源.编码.clone();
        g.源码率_kbps = 源.码率_kbps;
    }
    码::记日志(码::导出准备快照, crate::log_text::拼装日志_源码参数(源.编码.as_deref(), 源.码率_kbps));

    // 编码器能力实测：`ffmpeg -encoders` 里没有就沿着回退链往下走（不猜）。
    // 合成出来的名字只反映"用户想要什么"，机器上有没有得实测过才算数。
    //
    // 2026-10-15「ffmpeg 优先 mui」配套：mui（min 构建）只有 nvenc/rawvideo、
    // **没有 libx264/libx265** —— 选 CPU 编码时沿回退链全挂。此时自动换用其他
    // 候选（完整版 ffmpeg）；换不到就维持原降级（让 ffmpeg 报错，信息最清楚）。
    let 期望名 = 参.解析编码器名(源.编码.as_deref());
    // ── 导出链先升引擎（2026-10-17）：重编码 / DLSS 剪辑需要完整版滤镜 ──
    //
    // 真相（2026-10-17 实锤）：mui（min 构建）**没有 setpts/fps/trim/concat** ——
    // 滤镜脚本在它上面解析直接失败、报错误导（`No option name near 'PTS-STARTPTS'`
    // 其实是「滤镜不存在」）。CPU 档因 mui 缺 libx264 在「选编码器」就换了；
    // GPU 档 nvenc 会留在 mui 就中招（10-16 深夜「4 路全挂」的真根因，
    // 与并行无关）。这里复用 `找引擎` 机制在**编码器选择之前**把引擎升到有
    // 导出滤镜能力的（正常机器是 cat / 收纳完整版 → 无行为变化；只有 mui 时
    // 才切换并留日志）。升完后 选编码器/直通/DLSS 全在完整版上跑。
    let 升 = 寻找引擎(ffmpeg, 有导出滤镜能力).unwrap_or_else(|| {
        码::记日志(码::缺导出滤镜, "");
        ffmpeg.to_owned()
    });
    if 升 != ffmpeg {
        码::记日志(码::导出引擎切换, format!("导出链需要完整版滤镜（setpts/fps/trim）—— 已切换引擎：{升}"));
    }
    let (用ffmpeg, 实际名) = 选编码器(&升, 期望名);
    码::记日志(
        码::导出编码器,
        format!(
            "{期望名} → {实际名}（引擎：{}）",
            if 升 != ffmpeg { "已切换完整版" } else { "原引擎" }
        ),
    );
    if 实际名 != 期望名 {
        码::记日志(码::编码器不可用, crate::log_text::拼装日志_编码器不可用(期望名, 实际名));
    }
    // 硬解留痕（「必须留痕」哲学）：CUDA 档只有在编码**实际**落在 NVENC 上时
    // 才会给 `-hwaccel cuda`；回退成软编时这行不出现（也就没吃白往返）。
    if 参.硬件().要硬解() && 实际名.ends_with("_nvenc") {
        码::记日志(码::输入侧硬解, "");
    }
    let ffmpeg: &str = &用ffmpeg; // shadow：此后一切都在"最终引擎"上

    // ── ① 关键帧核对 + 切点吸附（「关键帧直通」档**内建**）──
    //
    // 直通链（showinfo 核对 + concat 拼接）与「编码器选择」是**两个独立的引擎
    // 决策**：直通全程 `-c copy` 不碰编码器（GPU 编码 nvenc 会留在 mui、直通却
    // 要完整版），各走各的（见 [`直通引擎`]）。
    //
    // 「关键帧直通」档 = 直通优先：吸附切点到关键帧，让绝大多数区间可复制；
    // 吸附只改「区间」这一个东西，其余流程一概不变 —— 所以放在最前面算好，
    // 后面（直通 / 重编码）统一用吸附后的区间，不会出现两套不一致的口径。
    // 「视觉无损」档 = 不直通、不吸附（切点帧精确），直接进重编码。
    //
    // ⚠️ DLSS 档**强制不直通/不吸附**（用户问题「启用 dlss 是否允许关键帧直通」的
    //    答案：不允许）——超分/插帧改动了画面，`-c copy` 物理上不可能；也不吸附
    //    （吸附只为让直通可行，DLSS 必然全量重编码，吸附只会多留内容）。
    //    直通档位在 DLSS 下自动落为重编码语义（编码参数为视觉无损）。
    let 走直通档 =
        参.编码效率 == 编码效率::关键帧直通 && 参.硬件() != 导出硬件::DLSS;
    let mut 键: Vec<f32> = Vec::new();
    let mut 有效区间 = 参.区间.clone();
    let 直通用ffmpeg: Option<String> = if 走直通档 {
        直通引擎(ffmpeg)
    } else {
        None
    };
    if let Some(g) = &直通用ffmpeg {
        if let Ok(mut gg) = 共享状态.lock() {
            gg.stage = crate::log_text::阶段_导出查关键帧.into();
        }
        键 = 关键帧时刻(g, &参.视频);
        let 原数 = 参.区间.len();
        let (吸好, 多留, 合并) = 吸附到关键帧(&参.区间, 参.fps, &键);
        有效区间 = 吸好;
        总帧 = 有效区间.iter().map(|(s, e)| e - s).sum();
        码::记日志(码::导出准备快照, crate::log_text::拼装日志_吸附结果(原数, 有效区间.len(), 多留, 合并));
    } else if 走直通档 {
        码::记日志(码::直通无引擎, "");
    }
    // 后面一律用这个（没吸附时它与原区间完全相同）
    let 吸附后 = 选项 {
        区间: 有效区间,
        ..参.clone()
    };
    let 参 = &吸附后;

    // ── ①.5 源音频探测（直通与重编码两条路径**共用**本次探测）──
    //
    // 完整导出模式（音频独立成文件，见 [`导出完整音频`]）：视频一律**不带音频**、
    // 混流跳过；「源有音频」仍要探（决定有没有得导、以及日志文案）。
    let 源有音频 = 参.要音频 && 有音频(ffmpeg, &参.视频);
    if 参.要音频 && !源有音频 {
        if 参.音频完整导出 {
    码::记日志(码::源无音频完整导出, "");
} else {
    码::记日志(码::源无音频, "");
};
    }

    // ── ② 关键帧无损直通（在直通引擎上执行；仅「关键帧直通」档）──
    if 走直通档 {
        if let Some(g) = &直通用ffmpeg {
            if 区间全在关键帧上(&参.区间, 参.fps, &键) {
                match 直通导出(共享状态, g, 参, &目录, 源有音频, &键) {
                    Ok(实际) => {
                        let 用时 = t0.elapsed().as_secs_f32();
                        let 地板 = crate::engine::decode::读解码地板(&参.视频);
                        let mp3 = 收尾完整音频(共享状态, ffmpeg, 参, 源有音频);
                        let mut 消息 =
                            crate::log_text::导出成功_直通(总帧, 用时, 参.fps, 地板);
                        if let Some(p) = &mp3 {
                            消息.push_str(&format!("\n完整音频：{}", p.display()));
                        }
                        return 结果 {
                            成功: true,
                            消息,
                            用时秒: 用时,
                            实际编码器: 实际,
                            直通: true,
                            总帧,
                            完成文案: String::new(),
                        }
                    }
                    Err(e) => {
                        码::记日志(码::直通回退, crate::log_text::拼装日志_直通失败回退(e));
                    }
                }
            } else {
                码::记日志(码::直通回退, "");
            }
        }
    }

    // ── ③ 单遍滤镜编码（按 Python 版的分组上限切块）──
    //（源有音频已在 ①.5 探测，直通 / 重编码两条路径共用，不再重复 spawn）

    // ★ 高位深（10bit+）**静默降 8bit** 编码（2026-10-15 用户定案，取代早间的
    //   「直接拒绝」）：不失败、不弹错——`编码参数` 统一强制 `yuv420p` 把降位
    //   显式化（x264 原本会直接报 not compiled、x265 会隐式转换，行为不一）。
    //   无损直通全链 `-c copy`，不经过这里、不受影响。
    if 源.位深 > 8 {
        码::记日志(码::高位深降位, crate::log_text::拼装日志_高位深降位(源.位深));
    }

    let 暂 = 生成暂存名(&参.输出);
    // 视频遍的产物一律落「无声」中间文件 —— 音频要单独走复制流，最后才混流，
    // 所以**没有任何一块能直接写最终输出**（否则音频会被后一步的混流覆盖掉）。
    let 无声 = 目录.join(format!("{暂}.zv.mkv"));

    // ══ ③ 视频遍：DLSS 超分链 或 普通滤镜编码 ══
    //
    // DLSS 档 = AI 超分链（解码 →〔插帧〕→ 超分 → 编码；单路，GPU 引擎独占）。
    // 超分/插帧改动了画面 → **必须全量重编码** ——「关键帧直通」在 DLSS 下自动
    // 落为重编码语义（见上文 `走直通档`；答案：DLSS 不允许关键帧直通）。
    if 参.硬件() == 导出硬件::DLSS {
        match dlss_视频遍(共享状态, ffmpeg, 参, &目录, &源, &暂, &无声, 实际名) {
            // 成片帧数 = 插帧后口径（性能指标用）
            Ok(帧) => 总帧 = 帧,
            Err(e) => return 失败(e),
        }
    } else {
    // ── 并行切分（CPU 编码优化 2026-10-16 B98；nvenc 并行 2026-10-17）──
    // 素材 ≥2000 帧 → 按**帧数**均衡切 `导出并行路数` 路，每路独立 ffmpeg 编码、
    // 完成后按序 concat（`-c copy`）。实测（9000 帧切片）：medium 串行 ≈45s →
    // faster×4 路 22.2s；每路线程 = `cpu×2/路数`（2× 超订摊分）。
    //
    // **nvenc 也并行**（2026-10-17 实验翻案）：原「并发 NVENC 会话有限」过时——
    // 实测（全片 28432 帧）单/双/四会话 lossless 编码均 28.1~28.2s（NVENC 硬件
    // ~1000fps 打满即地板，会话共享不劣化）；而「单路大滤镜链（12 段 trim+concat）」
    // 的 ~29s CPU 开销**可被 4 路摊掉** → GPU 档预期 57.1s → ~30-40s。直通不走这里。
    // 图尺寸安全：区间数 > `每块区间上限` 时按需加路（替代老的「串行分块」）。
    // 调试口（2026-10-17）：ZT_NO_PARALLEL=1 → 强制单路（交错实测「并行 vs 单路」用）
    //
    // **nvenc 维持单路**（同日 A/B 实测后收回「放开 nvenc 并行」的改动）：
    //   A(4路) 82.1 / 98.3s vs B(单路) 53.3 / 75.5s —— 两轮全败、方向一致。
    //   原因：每路滤镜链都从源**全片解码**（4× 重复），而 nvenc 编码是硬件
    //   （不占 CPU、地板 ~28.2s 固定）——4 路只摊滤镜却付 4 倍解码，净亏 30-50%。
    //   （CPU 档 x264 编码重、4 路摊开净赢 29%，维持并行。）
    let 想并行 =
        总帧 >= 2000 && !实际名.ends_with("_nvenc") && std::env::var("ZT_NO_PARALLEL").is_err();
    let 需求路数 = 参.区间.len().div_ceil(每块区间上限).max(1);
    // 调试口（2026-10-17）：ZT_PARALLEL_N=2..8 → 覆盖并行路数（路数矩阵实测用）
    let 路数偏 = std::env::var("ZT_PARALLEL_N")
        .ok()
        .and_then(|s| s.parse::<usize>().ok())
        .filter(|n| (1..=8).contains(n));
    // 用户选择（UI「CPU 分段」；0 = 未设置 → 回落默认）。ZT_PARALLEL_N 调试口最优先。
    let 用户段 = if 参.cpu分段 == 0 {
        导出并行路数
    } else {
        参.cpu分段.clamp(1, 4)
    };
    let 组们 = 切分为k段(
        &参.区间,
        if 想并行 {
            需求路数.max(路数偏.unwrap_or(用户段))
        } else {
            需求路数
        },
    );
    let 组数 = 组们.len();
    let 并行 = 想并行 && 组数 > 1;
    // 零拷贝适用性（2026-10-17）：8bit 源才能上零拷贝链（见 `导出一块` 头注）。
    let 源8bit = 源.位深 <= 8;
    let mut 产物: Vec<PathBuf> = Vec::new();

    if 组数 == 1 {
        // 单路：与老路径等价（无 -threads、无并行进度槽）
        if let Ok(mut gg) = 共享状态.lock() {
            gg.stage = crate::log_text::阶段_导出编码块(1, 1);
        }
        let 脚本 = 目录.join(format!("{暂}.zf00.txt"));
        let r = 导出一块(共享状态, ffmpeg, 参, &组们[0], &脚本, &无声, 实际名, None, 0, 源8bit, None);
        // 滤镜脚本是纯中间产物，**无论成败都立刻删**（不留在用户目录里）。
        let _ = std::fs::remove_file(&脚本);
        if let Err(e) = r {
            return 失败(e);
        }
    } else {
        let 每路线程 = (crate::engine::hw::默认线程() * 2 / 组数).max(2);
        if let Ok(mut gg) = 共享状态.lock() {
            gg.stage = if 并行 {
                crate::log_text::阶段_导出编码并行(组数)
            } else {
                crate::log_text::阶段_导出编码块(1, 组数)
            };
            if 并行 {
                gg.并行进度 = [0.0; 4]; // 清槽（各路存“已完成帧数”，总进度=求和÷总帧）
                gg.总帧 = 总帧; // 状态栏「帧/s」换算用（2026-10-17）
            }
        }
        if 并行 {
            码::记日志(码::导出进度快照, format!(
                    "导出并行 {} 路：各组帧数 [{}]",
                    组数,
                    组们
                        .iter()
                        .map(|g| g.iter().map(|(s, e)| e - s).sum::<usize>().to_string())
                        .collect::<Vec<_>>()
                        .join(", ")
                ));
        }
        let 结果: std::sync::Mutex<Vec<(usize, PathBuf, Result<(), String>)>> =
            std::sync::Mutex::new(Vec::new());
        // v2 快进锚定（2026-10-17）：读帧哈希表 + 分析解码参数 + 分析引擎
        //（合并链顺带收集）。表空（未分析/段版/两遍路径）或 `ZT_NO_V2=1`
        //  → 各路不快进。
        //
        // 探测引擎 = **分析时那个二进制**（不能用导出链升级后的）——两份
        // ffmpeg（mui/cat）的滤镜输出有 ±1 像素差，口径必须一致。
        let v2开 = std::env::var("ZT_NO_V2").is_err();
        let (帧哈希表, 分析解码参数, 探测引擎): (Vec<u32>, Vec<String>, String) = if v2开 {
            共享状态.lock()
                .map(|g| {
                    (
                        g.帧哈希表.clone(),
                        g.分析解码参数.clone(),
                        g.分析引擎.clone().unwrap_or_else(|| ffmpeg.to_owned()),
                    )
                })
                .unwrap_or_else(|_| (Vec::new(), Vec::new(), ffmpeg.to_owned()))
        } else {
            (Vec::new(), Vec::new(), ffmpeg.to_owned())
        };
        if 并行 {
            std::thread::scope(|s| {
                for (i, 组) in 组们.iter().enumerate() {
                    let 结果 = &结果;
                    let 共享状态 = 共享状态;
                    let 目录 = &目录;
                    let 暂 = &暂;
                    let 帧哈希表 = &帧哈希表;
                    let 分析解码参数 = &分析解码参数;
                    let 探测引擎 = &探测引擎;
                    s.spawn(move || {
                        let 脚本 = 目录.join(format!("{暂}.zf{i:02}.txt"));
                        let 目标 = 目录.join(format!("{暂}.part{i:02}.mkv"));
                        // v2：以「组首区间起点」为锚定目标（组内区间按时间序，
                        // 切分保序——见 `切k段`）。
                        let 快进 = if 帧哈希表.is_empty() {
                            None
                        } else {
                            快进锚定(
                                探测引擎, &参.视频, 帧哈希表, 分析解码参数,
                                组[0].0, 参.fps, i,
                            )
                        };
                        let r = 导出一块(
                            共享状态, ffmpeg, 参, 组, &脚本, &目标, 实际名, Some(i), 每路线程,
                            源8bit, 快进,
                        );
                        if r.is_err() {
                            // 调试取证（2026-10-17）：失败时把滤镜脚本转存到收纳目录
                            if let Ok(内容) = std::fs::read_to_string(&脚本) {
                                let _ = std::fs::write(
                                    crate::paths::依赖目录()
                                        .join(format!("debug-失败脚本-{i:02}.txt")),
                                    内容,
                                );
                            }
                        }
                        // 滤镜脚本是纯中间产物，**无论成败都立刻删**（不留在用户目录里）。
                        let _ = std::fs::remove_file(&脚本);
                        if r.is_err() {
                            let _ = std::fs::remove_file(&目标);
                        }
                        let mut g = 结果.lock().unwrap_or_else(|e| e.into_inner());
                        g.push((i, 目标, r));
                    });
                }
            });
        } else {
            // 非 CPU（nvenc）的多次切分：按老语义**串行**跑（并发会话限制）
            for (i, 组) in 组们.iter().enumerate() {
                if let Ok(mut gg) = 共享状态.lock() {
                    gg.stage = crate::log_text::阶段_导出编码块(i + 1, 组数);
                }
                let 脚本 = 目录.join(format!("{暂}.zf{i:02}.txt"));
                let 目标 = 目录.join(format!("{暂}.part{i:02}.mkv"));
                let r = 导出一块(共享状态, ffmpeg, 参, 组, &脚本, &目标, 实际名, None, 0, 源8bit, None);
                let _ = std::fs::remove_file(&脚本);
                if r.is_err() {
                    let _ = std::fs::remove_file(&目标);
                }
                结果.lock().unwrap_or_else(|e| e.into_inner()).push((i, 目标, r));
            }
        }
        let mut 结果们 = 结果.into_inner().unwrap_or_else(|e| e.into_inner());
        结果们.sort_by_key(|(i, _, _)| *i);
        if let Some((_, _, Err(e))) = 结果们.iter().find(|(_, _, r)| r.is_err()) {
            for (_, p, _) in &结果们 {
                let _ = std::fs::remove_file(p);
            }
            return 失败(e.clone());
        }
        产物 = 结果们.into_iter().map(|(_, p, _)| p).collect();
        if let Ok(mut gg) = 共享状态.lock() {
            gg.progress = 0.9; // 编码段收尾，余量留给音频/混流
        }
    }

    // ── ③ 多组拼接（`-c copy`，组内已经是同编码参数，copy 无损）──
    if 组数 > 1 {
        let mut 行 = String::new();
        for p in &产物 {
            行.push_str(&format!("file '{}'\n", p.to_string_lossy().replace('\'', "'\\''")));
        }
        let 列表 = 目录.join(format!("{暂}.zvlist.txt"));
        if let Err(e) = std::fs::write(&列表, 行) {
            return 失败(format!("写拼接列表失败：{e}"));
        }
        let r = 运行命令(
            ffmpeg,
            &[
                "-f".into(),
                "concat".into(),
                "-safe".into(),
                "0".into(),
                "-i".into(),
                列表.to_string_lossy().into_owned(),
                "-c".into(),
                "copy".into(),
                无声.to_string_lossy().into_owned(),
            ],
            共享状态,
            1,
        );
        let _ = std::fs::remove_file(&列表);
        for p in &产物 {
            let _ = std::fs::remove_file(p);
        }
        if let Err(e) = r {
            return 失败(e);
        }
    }

    } // end else：普通重编码视频遍（③ 并行切分 / 拼接）

    // ── ④ 音频：**复制流**剪接（不重压），失败才回退 AAC；再与无声视频混流 ──
    let mut 音频: Option<PathBuf> = None;
    // 完整导出模式：视频不带音频（跳过剪接与混流）——音频回到 [`完整音频收尾`] 独立成文件。
    if 源有音频 && !参.音频完整导出 {
        match 剪切音频(共享状态, ffmpeg, 参, &目录, &暂) {
            Ok((p, _)) => 音频 = Some(p),
            Err(e) => {
                let _ = std::fs::remove_file(&无声);
                return 失败(e);
            }
        }
    }
    let 混流结果 = 混流封装(共享状态, ffmpeg, 参, &无声, 音频.as_deref());
    let _ = std::fs::remove_file(&无声);
    if let Some(p) = &音频 {
        let _ = std::fs::remove_file(p);
    }
    if let Err(e) = 混流结果 {
        return 失败(e);
    }

    if !参.输出.exists() {
        return 失败(crate::log_text::导出失败_无产出.into());
    }
    let 用时 = t0.elapsed().as_secs_f32();
    let 地板 = crate::engine::decode::读解码地板(&参.视频);
    let mp3 = 收尾完整音频(共享状态, ffmpeg, 参, 源有音频);
    let mut 消息 = crate::log_text::导出成功_重编码(总帧, 实际名, 用时, 参.fps, 地板);
    if let Some(p) = &mp3 {
        消息.push_str(&format!("\n完整音频：{}", p.display()));
    }
    结果 {
        成功: true,
        消息,
        用时秒: 用时,
        实际编码器: 实际名.to_owned(),
        直通: false,
        总帧,
        完成文案: String::new(),
    }
}

/// 把相对路径钉成绝对路径。
///
/// ⚠️ **concat 列表里的路径必须绝对**：ffmpeg 的 concat demuxer 会把列表里的
/// 相对路径按「**列表文件所在目录**」再解析一次。而列表本身就放在 `目录` 里，
/// 于是 `tools\x.mkv` 被解析成 `tools\tools\x.mkv`，报
/// `Impossible to open '...'` + `Error opening input file` ——
/// 症状长得像"文件不存在"，其实是路径被套了两层（2026-10-11 实测踩到，
/// 触发条件是 `--out` 给了相对/仅文件名的路径）。
///
/// 顺手也修掉「`--out` 只有文件名时 `parent()` 返回空串」这个边界：
/// 空串 join 出来还是相对路径，`create_dir_all("")` 也会失败。
fn 绝对路径(p: &Path) -> PathBuf {
    if p.is_absolute() {
        return p.to_path_buf();
    }
    std::env::current_dir()
        .map(|c| c.join(p))
        .unwrap_or_else(|_| p.to_path_buf())
}

/// 临时名（不含扩展名）。
fn 生成暂存名(p: &Path) -> String {
    p.file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "zanting".into())
}






// ══════════════════════════ 关键帧无损直通 ══════════════════════════


// ══════════════════════════ 从 Analysis 算保留区间 ══════════════════════════


#[cfg(test)]
mod tests {
    use super::*;

    /// v2 区间平移：正常平移 + saturating 保护。
    #[test]
    fn v2平移区间() {
        let 区间 = [(150usize, 250usize), (300, 350)];
        assert_eq!(平移区间(&区间, 140), vec![(10, 110), (160, 210)]);
        // saturating：f0 超头也不越界（实际由锚定逻辑保证不超）
        assert_eq!(平移区间(&区间, 200), vec![(0, 50), (100, 150)]);
        assert_eq!(平移区间(&[], 10), Vec::<(usize, usize)>::new());
    }

    /// v2 全链锚定实测（环境感知）：seg10s 跑「全解 + 合并滤镜 + rawvideo」
    /// 构造真帧哈希表 → `快进锚定_带门槛` → 断言落点合理（F0 在漂移观测域
    /// 内、对位成功）。素材/引擎不在 → 跳过（不污染陌生环境）。
    #[test]
    fn v2_快进锚定_本机素材() {
        let ff = std::path::PathBuf::from(r"D://work//MeowZanting//cat-ffmpeg//ffmpeg.exe");
        let 视频 = std::path::PathBuf::from(r"D://work//dlss_exp//seg10s.mp4");
        if !ff.is_file() || !视频.is_file() {
            return;
        }
        // 真帧哈希表（全解 + 合并滤镜 + rawvideo → rust 采样哈希）
        let out = std::process::Command::new(&ff)
            .args(["-hide_banner", "-loglevel", "error", "-nostdin"])
            .args(["-i", 视频.to_string_lossy().as_ref()])
            .args(["-map", "0:v:0"])
            .args(["-vf", &crate::engine::decode::vf_合并()])
            .args(["-f", "rawvideo", "-pix_fmt", "gray", "-"])
            .output()
            .expect("跑全解 rawvideo");
        let 帧长 = crate::engine::decode::合并帧字节;
        let 表: Vec<u32> = (0..out.stdout.len() / 帧长)
            .map(|k| crate::engine::decode::采样哈希(&out.stdout[k * 帧长..(k + 1) * 帧长]))
            .collect();
        if 表.len() < 200 {
            return; // 素材异常时跳过（本测试是标定，不是判据）
        }
        // s0 = 200（seg10s 前 6.7 秒后取锚）；门槛降到 0.5 秒（素材只有 10 秒）
        let r = 快进锚定_带门槛(
            &ff.to_string_lossy(),
            &视频.to_string_lossy(),
            &表,
            &[], // 测试构造的表也是「无解码参数」口径
            200,
            30.0,
            0,
            0.5,
        );
        let (t0, f0) = r.expect("锚定应成功（seg10s 结构已验证）");
        assert!(t0 > 0.0, "t0 应为正：{t0}");
        // req = 200 - 75 = 125；F0 应落在 [req-3, req+7]
        assert!(
            (122..=132).contains(&f0),
            "F0={f0} 应在观测漂移域 [122,132] 内"
        );
        assert!(f0 <= 200, "F0 必须 ≤ s0");
    }

    /// 「硬件」「格式」「源编码」三者正交 —— 每种组合必须一一对上。
    #[test]
    fn 编码器名_是硬件与格式的交叉() {
        use 编码格式::{跟随源, H264, H265};
        use 导出硬件::{CPU, CUDA, DLSS, GPU};
        // 跟随源：看源视频的编码家族
        assert_eq!(编码器名(CPU, 跟随源, Some("h264")), "libx264");
        assert_eq!(编码器名(CPU, 跟随源, Some("hevc")), "libx265");
        assert_eq!(编码器名(GPU, 跟随源, Some("h264")), "h264_nvenc");
        assert_eq!(编码器名(GPU, 跟随源, Some("hevc")), "hevc_nvenc");
        // 跟随源但源是 av1/vp9（我们不认识的家族）→ 保守回 H.264
        assert_eq!(编码器名(CPU, 跟随源, Some("av1")), "libx264");
        assert_eq!(编码器名(CPU, 跟随源, None), "libx264");
        // 明确指定格式时**不看源**
        assert_eq!(编码器名(CPU, H265, Some("h264")), "libx265");
        assert_eq!(编码器名(GPU, H264, Some("hevc")), "h264_nvenc");
        // CUDA / DLSS 的编码出口也是 NVENC（CUDA 的区别在**解码**侧）
        assert_eq!(编码器名(CUDA, 跟随源, Some("hevc")), "hevc_nvenc");
        assert_eq!(编码器名(CUDA, H264, Some("hevc")), "h264_nvenc");
        assert_eq!(编码器名(DLSS, 跟随源, Some("h264")), "h264_nvenc");
    }

    /// 硬解只属于 CUDA 档；DLSS 的可用性依赖本机引擎（不做断言，怕污染 CI/环境）。
    #[test]
    fn 导出硬件_硬解与接入状态() {
        use 导出硬件::*;
        assert!(!CPU.要硬解() && !GPU.要硬解());
        assert!(CUDA.要硬解());
        assert!(!DLSS.要硬解());
        // 前三档永远可用（不依赖任何外部组件）
        assert!(CPU.判断是否可用() && GPU.判断是否可用() && CUDA.判断是否可用());
    }

    /// 输入硬解参数 = **零拷贝链**（2026-10-17）：`-hwaccel cuda` +
    /// `-hwaccel_output_format cuda`（帧留显存，滤镜/编码全程 GPU）。
    /// 回归防线：这两个参数是全片 52.6s→30.6s 的关键，不许被「优化」回去。
    #[test]
    fn 硬解参数_零拷贝() {
        assert_eq!(
            输入硬解参数(true),
            ["-hwaccel", "cuda", "-hwaccel_output_format", "cuda"],
            "CUDA 档硬解参数必须是零拷贝形态"
        );
        assert!(输入硬解参数(false).is_empty(), "非硬解档不给参数");
    }

    /// DLSS 枚举表：超分倍数 / 插帧目标帧率
    #[test]
    fn dlss_超分与插帧表() {
        use super::{超分倍数表, 插帧表};
        assert_eq!(
            超分倍数表.map(|m| m.取倍数()),
            [1, 2, 4, 8],
            "1 = DLAA（不变分辨率）；2/4/8 = 引擎原生倍数（B104 实测 Scale=3 报 InvalidParameter）"
        );
        assert_eq!(超分倍数表[0].取名称(), "DLAA", "用户定案顺序：1 DLAA → 2 → 4 → 8");
        assert_eq!(超分倍数表[1].取名称(), "×2");
        assert_eq!(插帧表.map(|i| i.取倍数()), [1, 2, 4], "帧生成倍率 1/2/4");
        assert_eq!(插帧表[0].取名称(), "1×", "默认档 = 1×（不插帧）");
        assert_eq!(插帧表[2].取名称(), "4×");
    }

    /// 编码器不可用时要沿回退链往下走，且**最后一定落到 libx264**（最兼容的那个）
    #[test]
    fn 回退链最终落到_libx264() {
        for 名 in ["hevc_nvenc", "h264_nvenc", "libx265", "libx264"] {
            let mut 链: Vec<&str> = 取回退链(名).to_vec();
            链.push("libx264"); // 兜底（`导出实跑` 里的 unwrap_or）
            assert_eq!(*链.last().unwrap(), "libx264");
        }
        // 硬件档先回同族软编，不是直接掉到 264（否则 265 的片子会白变糊）
        assert_eq!(取回退链("hevc_nvenc")[0], "libx265");
    }

    /// 编码效率默认档 = 关键帧直通（用户 2026-10-16 定）；表序 = 下拉序。
    #[test]
    fn 编码效率_默认与表序() {
        assert_eq!(编码效率::default(), 编码效率::关键帧直通);
        assert_eq!(编码效率表[0], 编码效率::关键帧直通);
        assert_eq!(编码效率表[1], 编码效率::视觉无损);
        assert!(!编码效率::关键帧直通.取说明().is_empty());
    }

    /// 编码参数**全链路无损**（2026-10-16 定案）：三个编码器族都出无损参数、
    /// 导出滤镜能力（2026-10-17）：本机引擎的实测标定——
    /// * mui（min 构建）：**必须没有**导出滤镜（否则本修复的前提失效，需重核）
    /// * 完整版（cat / 收纳 ffmpeg.exe）：**必须有**（否则它也不该被选中）
    /// 环境感知：文件不存在就跳过（不污染陌生环境）。
    #[test]
    fn 导出滤镜能力_本机引擎标定() {
        let mui = crate::paths::依赖目录().join("ffmpeg_mui.exe");
        if mui.is_file() {
            assert!(
                !有导出滤镜能力(&mui.to_string_lossy()),
                "mui 竟然有导出滤镜——修复前提已变，需重新核查"
            );
        }
        for p in [
            std::path::PathBuf::from(r"D://work//MeowZanting//cat-ffmpeg//ffmpeg.exe"),
            crate::paths::依赖目录().join("ffmpeg.exe"),
        ] {
            if p.is_file() {
                assert!(
                    有导出滤镜能力(&p.to_string_lossy()),
                    "完整版引擎缺导出滤镜：{p:?}"
                );
            }
        }
    }

/// 编码参数**视觉无损**（2026-10-17 拍板）：三个编码器族都出视觉无损参数、
/// 不再有 qp0/lossless（数学无损因 4:4:4 播放黑屏整体退役）、也不再有码率档。
#[test]
fn 编码参数_视觉无损() {
    let x264 = 编码参数("libx264", 0);
    assert!(x264.contains(&"-crf".to_string()), "x264 应带 crf");
    assert!(x264.contains(&"14".to_string()), "x264 crf 应为 14");
    assert!(!x264.contains(&"-qp".to_string()), "qp0 已退役");
    assert!(!x264.contains(&"-b:v".to_string()), "不应有码率档");

    let x265 = 编码参数("libx265", 0);
    assert!(x265.join(" ").contains("-crf"), "x265 应带 crf");
    assert!(!x265.join(" ").contains("lossless=1"), "x265 lossless 已退役");
    assert!(!x265.contains(&"-b:v".to_string()));

    let nv = 编码参数("h264_nvenc", 0);
    assert_eq!(
        &nv[..6],
        &["-c:v", "h264_nvenc", "-preset", "p1", "-tune", "hq"],
        "nvenc 前缀应为视觉无损组合"
    );
    assert!(nv.contains(&"-cq".to_string()), "nvenc 应带 cq");
    assert!(nv.contains(&"17".to_string()), "nvenc cq 应为 17");
    assert!(!nv.contains(&"lossless".to_string()), "lossless 已退役");
    assert!(!nv.contains(&"-b:v".to_string()));

    // HEVC 族统一 hvc1 标签（含 nvenc —— 历史踩过漏 hvc1 的坑）
    assert!(编码参数("hevc_nvenc", 0).contains(&"hvc1".to_string()));
    assert!(编码参数("libx265", 0).contains(&"hvc1".to_string()));
}

    /// 切K段：覆盖完整、顺序保持、按帧均衡。
    #[test]
    fn 切k段_均衡与覆盖() {
        let 区间 = vec![(0usize, 100usize), (200, 400), (500, 600)]; // 总 400 帧
        let 组们 = 切分为k段(&区间, 4);
        assert_eq!(组们.len(), 4, "400 帧应切出 4 组");
        let 拍平: Vec<(usize, usize)> = 组们.iter().flatten().copied().collect();
        let 总: usize = 拍平.iter().map(|(s, e)| e - s).sum();
        assert_eq!(总, 400, "帧数守恒");
        assert_eq!(拍平.first().unwrap().0, 0);
        assert_eq!(拍平.last().unwrap().1, 600, "覆盖到最后一个区间末尾");
        for w in 拍平.windows(2) {
            assert!(w[1].0 >= w[0].1, "顺序不乱、不重叠");
        }
        for g in &组们 {
            let n: usize = g.iter().map(|(s, e)| e - s).sum();
            assert!((50..=150).contains(&n), "组帧数 {n} 偏离均衡过大");
        }
    }

    /// 单条长区间允许从帧中间劈开（重编码按帧 trim，无副作用）。
    #[test]
    fn 切k段_单区间从中间劈() {
        let 组们 = 切分为k段(&[(0, 1000)], 4);
        assert_eq!(组们.len(), 4);
        let 总: usize = 组们.iter().flatten().map(|(s, e)| e - s).sum();
        assert_eq!(总, 1000);
        for g in &组们 {
            let n: usize = g.iter().map(|(s, e)| e - s).sum();
            assert!((200..=300).contains(&n), "组帧数 {n}");
        }
        let 拍平: Vec<(usize, usize)> = 组们.iter().flatten().copied().collect();
        for w in 拍平.windows(2) {
            assert_eq!(w[0].1, w[1].0, "劈开的片段应首尾相接");
        }
    }

    /// 退化输入：空 / 零长 / K=1 都原样返回，不 panic。
    #[test]
    fn 切k段_退化输入() {
        assert_eq!(切分为k段(&[], 4), vec![Vec::<(usize, usize)>::new()]);
        assert_eq!(切分为k段(&[(5, 5)], 4), vec![vec![(5, 5)]]);
        assert_eq!(切分为k段(&[(0, 10)], 1), vec![vec![(0, 10)]]);
    }
}

// 外部（app / cli）仍从这里取：导出参数表与规划纯函数
pub use self::format::{
    编码格式表, 编码效率, 编码效率表, 导出硬件, 导出硬件表, 超分倍数表, 容器表, 插帧表,
    音频格式表,
};
pub use self::plan::{保留区间, 快进锚定};

/// 拆分后的纯参数表与保留区间测试。
#[cfg(test)]
mod 拆分纯函数测试 {
    use super::*;
    use crate::engine::{FRAME_AUTO_DEL, FRAME_MANUAL_DEL, FRAME_MANUAL_KEEP, FRAME_NORMAL};
    use std::collections::HashSet;

    #[test]
    fn 保留区间_全保留与全删与交替() {
        assert_eq!(保留区间(&[], 0), Vec::<(usize, usize)>::new());
        assert_eq!(
            保留区间(&[FRAME_NORMAL; 5], 5),
            vec![(0, 5)],
            "全正常 → 一整段保留"
        );
        assert_eq!(
            保留区间(&[FRAME_AUTO_DEL; 4], 4),
            Vec::<(usize, usize)>::new(),
            "全删 → 无保留区间"
        );
        assert_eq!(
            保留区间(&[FRAME_NORMAL, FRAME_AUTO_DEL, FRAME_NORMAL, FRAME_MANUAL_DEL, FRAME_MANUAL_KEEP], 5),
            vec![(0, 1), (2, 3), (4, 5)]
        );
        // frames 大于 states 时按 states 截断
        assert_eq!(保留区间(&[FRAME_NORMAL, FRAME_NORMAL], 10), vec![(0, 2)]);
    }

    #[test]
    fn 参数表_长度与名称唯一() {
        assert_eq!(编码格式表.len(), 3);
        let mut 名 = HashSet::new();
        for f in 编码格式表 {
            assert!(!f.取名称().is_empty());
            assert!(名.insert(f.取名称()), "编码格式名重复：{}", f.取名称());
        }
        assert_eq!(导出硬件表.len(), 4);
        assert_eq!(编码效率表.len(), 2);
        assert_eq!(超分倍数表.len(), 4);
        assert_eq!(插帧表.len(), 3);
        for h in 插帧表 {
            assert!(h.取倍数() >= 1);
        }
    }
}

