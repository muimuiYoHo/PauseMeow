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

/// 导出**硬件**档 —— 选「用哪套硬件跑导出」，**不管输出格式**。
///
/// ⚠️ 显示名里的型号是**运行时**从注册表读出来的（见 `engine::hw`），
/// 所以这里给的是函数而不是常量字符串。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum 导出硬件 {
    CPU,
    GPU,
    CUDA,
    DLSS,
}

pub const 导出硬件表: [导出硬件; 4] =
    [导出硬件::CPU, 导出硬件::GPU, 导出硬件::CUDA, 导出硬件::DLSS];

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

/// 编码**格式**档 —— 与硬件正交，随便搭。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum 编码格式 {
    跟随源,
    H264,
    H265,
}

pub const 编码格式表: [编码格式; 3] = [编码格式::跟随源, 编码格式::H264, 编码格式::H265];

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

/// 硬件 × 格式 × 源编码 → ffmpeg 的 `-c:v` 值。**唯一的合成点。**
///
/// CUDA 档的编码同样走 NVENC（它的区别在**解码**侧，见 [`导出硬件::要硬解`]）；
/// DLSS 档（未接入）将来也以 NVENC 出片 —— 先按同族占位。
pub fn 编码器名(硬: 导出硬件, 格: 编码格式, 源编码: Option<&str>) -> &'static str {
    match (硬, 格.要265(源编码)) {
        (导出硬件::CPU, false) => "libx264",
        (导出硬件::CPU, true) => "libx265",
        (导出硬件::GPU | 导出硬件::CUDA | 导出硬件::DLSS, false) => "h264_nvenc",
        (导出硬件::GPU | 导出硬件::CUDA | 导出硬件::DLSS, true) => "hevc_nvenc",
    }
}

/// 编码器不可用时的**回退链**：先同族软编，最后一定落到 libx264。
fn 取回退链(名: &str) -> &'static [&'static str] {
    match 名 {
        "hevc_nvenc" => &["libx265", "libx264"],
        "h264_nvenc" => &["libx264"],
        "libx265" => &["libx264"],
        _ => &[],
    }
}

// ⚠️ 这里原来还有一张 `质量档`（CRF 16~28）—— 已**整表删除**。
//    本工具的职责是"把暂停段剪掉"，不是当转码器。画质/预设不该由用户在这里选：
//    视频不走有损档（直通 `-c copy` 或「视觉无损」重编码，见 `编码效率` / `编码参数`）。

/// 容器格式。`扩展名` 用来自动改输出文件名。
#[derive(Clone, Copy)]
pub struct 容器项 {
    pub 名称: &'static str,
    pub 扩展名: &'static str,
    pub 说明: &'static str,
    /// 追加的 ffmpeg 参数（`-movflags +faststart` 之类）
    pub 附加: &'static [&'static str],
}

pub const 容器表: &[容器项] = &[
    容器项 {
        名称: "MP4",
        扩展名: "mp4",
        说明: "通用性Max",
        附加: &["-movflags", "+faststart"],
    },
    容器项 {
        名称: "MKV",
        扩展名: "mkv",
        说明: "如果你不知道就不要管",
        附加: &[],
    }
];

// ══════════════════════ 音频导出格式（完整导出，2026-10-15） ══════════════════════
//
// 用户需求：「音频导出格式为 PR 支持的格式 + FLAC；原格式 > 音质要求下 PR 能用」。
// 落在实现上：
// * **跟随原格式（默认）** —— 能直接复制就复制（aac→m4a / mp3 / flac / pcm→wav）；
//   复制不了的（opus/vorbis 等 PR 不认或封装不稳）**自动转 FLAC**（无损、PR 能用）；
// * FLAC / WAV = 无损转码；MP3 / AAC = 有损通用档。
// PR（Premiere Pro）对 aac/mp3/wav/flac/alac 均原生支持。

/// 音频导出格式项
pub struct 音频格式项 {
    pub 名称: &'static str,
    /// 目标扩展名（跟随原格式时按源编码动态定，此项为空）
    pub 扩展: &'static str,
    /// 转码编码器（None = 跟随原格式：复制优先、FLAC 兜底）
    pub 编码: Option<&'static str>,
}

pub const 音频格式表: [音频格式项; 5] = [
    音频格式项 {
        名称: "跟随原格式",
        扩展: "",
        编码: None,
    },
    音频格式项 {
        名称: "FLAC",
        扩展: "flac",
        编码: Some("flac"),
    },
    音频格式项 {
        名称: "WAV",
        扩展: "wav",
        编码: Some("pcm_s16le"),
    },
    音频格式项 {
        名称: "MP3",
        扩展: "mp3",
        编码: Some("libmp3lame"),
    },
    音频格式项 {
        名称: "AAC",
        扩展: "m4a",
        编码: Some("aac"),
    },
];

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

/// 编码效率选择（见上方块注释；两档：逐字节直通 / 视觉无损重编码）。
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum 编码效率 {
    /// 关键帧直通（默认）：直通优先（切点吸附到关键帧）；不可行时自动转视觉无损。
    #[default]
    关键帧直通,
    /// 视觉无损：不直通、不吸附，切点帧精确；全程 crf14/cq17 视觉无损重编码。
    视觉无损,
}

pub const 编码效率表: [编码效率; 2] = [编码效率::关键帧直通, 编码效率::视觉无损];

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

/// DLSS 链的**超分倍数**（仅「导出硬件 = DLSS」使用）。
///
/// `DLAA` = ×1（不变分辨率，画面增强；走 DLSS 超分引擎的 DLAA 模式）。
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum 超分倍数 {
    #[default]
    X2,
    DLAA,
    X4,
    X8,
}

/// 下拉顺序（用户定案：1 DLAA → 2 → 4 → 8）。
pub const 超分倍数表: [超分倍数; 4] = [
    超分倍数::DLAA,
    超分倍数::X2,
    超分倍数::X4,
    超分倍数::X8,
];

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

/// DLSS 链的**帧生成倍率**（DLSS 帧生成；仅「导出硬件 = DLSS」使用）。
///
/// `X1` = 不插帧（只超分）；`X2` = 帧数翻倍；`X4` = 两级连乘（帧数四倍）。
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum 插帧 {
    #[default]
    X1,
    X2,
    X4,
}

pub const 插帧表: [插帧; 3] = [插帧::X1, 插帧::X2, 插帧::X4];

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

/// 读出视频所有关键帧的时间（秒）。
///
/// 用 `-skip_frame nokey` 让 ffmpeg 只吐关键帧，再从 `showinfo` 的
/// `pts_time:` 里取值 —— **不需要 ffprobe**（我们不分发第二个二进制）。
fn 关键帧时刻(ffmpeg: &str, 视频: &str) -> Vec<f32> {
    let out = match Command::new(ffmpeg)
        .args(["-hide_banner", "-loglevel", "info", "-nostdin"])
        .args(["-skip_frame", "nokey", "-i", 视频, "-vf", "showinfo"])
        .args(["-f", "null", "-"])
        .output()
    {
        Ok(o) => o,
        Err(_) => return Vec::new(),
    };
    let s = String::from_utf8_lossy(&out.stderr);
    let mut v: Vec<f32> = s
        .lines()
        .filter_map(|l| {
            //   ... pts_time:12.345 ...
            let i = l.find("pts_time:")?;
            l[i + 9..]
                .split(|c: char| !c.is_ascii_digit() && c != '.')
                .next()?
                .parse::<f32>()
                .ok()
        })
        .collect();
    v.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    v
}

/// 帧号 → 时间。关键帧判定留 1 帧容差（浮点 + VFR 都会带来亚帧误差）。
fn 区间全在关键帧上(区间: &[(usize, usize)], fps: f32, 关键帧: &[f32]) -> bool {
    if 关键帧.is_empty() || fps <= 0.0 {
        return false;
    }
    let 容差 = 1.0 / fps;
    区间.iter().all(|(s, _)| {
        let t = *s as f32 / fps;
        关键帧.iter().any(|k| (k - t).abs() <= 容差)
    })
}

// ══════════════════════════ 切点吸附关键帧 ══════════════════════════

/// 把每个保留区间的**起点**向前吸到最近的关键帧 —— 由「编码效率选择」的
/// [`编码效率::关键帧直通`] 档内建调用（见块顶注释与 [`编码效率`]）。
///
/// 返回 `(吸附后的区间, 多留帧数, 被合并掉的空档数)`。
///
/// ## 为什么只需动「起点」，而且只能往前
///
/// `-c copy` 只要求区间**起点**落在关键帧上（终点随便，帧边界即可）。
/// 向前吸 = 把原本要删的那一小段改成保留 ⇒ **只会少删（漏删），不会多删（误删）**。
/// 向后吸则相反：等于把删除区间推进游戏画面里 —— 那是**误删**，碰 P0 底线，禁止。
///
/// 另一层原因：`-ss <非关键帧> -c copy` 时 ffmpeg 会**从上一个关键帧开始拷**，
/// 也就是它会自作主张地多带一段。与其让它猜，不如我们把起点算准 ——
/// 这样每一段拷出来的帧与预期**分毫不差**。
///
/// ## ★ 吸不动就「合并」，而不是放弃
///
/// 若 `s` 前面最近的关键帧落在上一个区间之内（`k <= 上一段的终点`），
/// 说明这一小段空档**比关键帧间隔还短**（实测素材里 15 个空档有 12 个只有 7~38 帧，
/// 而 GOP 是 60 帧）—— 它里面**根本没有关键帧**，所以**无损删不掉**。
///
/// 这时把**上一个区间延长到本区间的终点**（等于整段空档保留）。
/// 好处：其余区间仍然全部对齐 ⇒ 直通照样生效。
/// 代价：这一小段暂停留在成片里（**漏删**，安全方向）。
///
/// > 早期版本在这里选择「整体放弃吸附」，实测结果是在本素材上 12/15 空档吸不动，
/// > 整片退回重编码，功能等于没生效。改成合并后才真正跑通。
fn 吸附到关键帧(
    区间: &[(usize, usize)],
    fps: f32,
    关键帧: &[f32],
) -> (Vec<(usize, usize)>, usize, usize) {
    if 关键帧.is_empty() || fps <= 0.0 {
        return (区间.to_vec(), 0, 0);
    }
    let 容差 = 1.0 / fps;
    // 距离 s 最近的、**不大于** s 的关键帧（帧号）。`None` = 前面一个都没有。
    let 前一个关键帧 = |s: usize| -> Option<usize> {
        let t = s as f32 / fps;
        let k = 关键帧
            .iter()
            .copied()
            .filter(|k| *k <= t + 容差)
            .fold(f32::NEG_INFINITY, f32::max);
        if k.is_finite() {
            Some((k * fps).round() as usize)
        } else {
            None
        }
    };

    let mut 出: Vec<(usize, usize)> = Vec::with_capacity(区间.len());
    let mut 多留 = 0usize;
    let mut 合并 = 0usize;

    for &(s, e) in 区间.iter() {
        match 出.last_mut() {
            // 第一个区间：没有「上一段」可撞，能吸就吸
            None => {
                let 新起 = 前一个关键帧(s).filter(|k| *k < s).unwrap_or(s);
                多留 += s - 新起;
                出.push((新起, e));
            }
            Some(上一段) => {
                match 前一个关键帧(s) {
                    // 能吸：关键帧落在上一段之后、本段起点之前
                    Some(k) if k > 上一段.1 && k < s => {
                        多留 += s - k;
                        出.push((k, e));
                    }
                    // 已经对齐（s 本身就是关键帧）—— 但同样不能撞上一段
                    _ if s > 上一段.1 && 关键帧.iter().any(|k| (k - s as f32 / fps).abs() <= 容差) => {
                        出.push((s, e));
                    }
                    // 吸不动：这一小段空档里没有关键帧 ⇒ 无损删不掉，合并掉
                    _ => {
                        多留 += s - 上一段.1;
                        上一段.1 = e;
                        合并 += 1;
                    }
                }
            }
        }
    }
    (出, 多留, 合并)
}

#[cfg(test)]
mod 吸附测试 {
    use super::*;

    /// 关键帧在 0 / 2 / 4 / … / 18 秒（即每 60 帧一个，与实测素材同构）
    fn 键() -> Vec<f32> {
        (0..10).map(|i| i as f32 * 2.0).collect()
    }

    #[test]
    fn 已在关键帧上则不动() {
        // 60 帧 = 2.0 s，正好是关键帧
        let (出, 多留, 合并) = 吸附到关键帧(&[(60, 200)], 30.0, &键());
        assert_eq!(出, vec![(60, 200)]);
        assert_eq!((多留, 合并), (0, 0));
    }

    #[test]
    fn 往前吸到最近的关键帧() {
        // 75 帧 = 2.5 s → 前一个关键帧是 2.0 s = 60 帧 ⇒ 多留 15 帧
        let (出, 多留, 合并) = 吸附到关键帧(&[(75, 200)], 30.0, &键());
        assert_eq!(出, vec![(60, 200)]);
        assert_eq!((多留, 合并), (15, 0));
    }

    #[test]
    fn 空档太短没有关键帧就合并() {
        // 区间 A 到 65 帧止，B 从 75 起 —— 空档只有 10 帧、里面没有关键帧
        // （GOP = 60 帧）⇒ 无损删不掉 ⇒ 合并成一段（整段空档保留）
        let (出, 多留, 合并) = 吸附到关键帧(&[(10, 65), (75, 200)], 30.0, &键());
        assert_eq!(出, vec![(0, 200)]); // 第一段前吸到 0；第二段被并进来
        assert_eq!(合并, 1);
        assert_eq!(多留, 10 + 10); // 第一段前吸 10 帧 + 空档 10 帧
    }

    #[test]
    fn 短空档合并但长空档照样吸() {
        // 关键帧在 0/60/120/… 帧（每 2 s）
        let 区间 = vec![(0, 100), (108, 200), (400, 500)];
        let (出, 多留, 合并) = 吸附到关键帧(&区间, 30.0, &键());
        // A 起点 0 已是关键帧；B 的空档 100..108 太短（8 帧）→ 合并；
        // C 的空档 200..400 够长，最近的前一个关键帧是 360 → 吸过去
        assert_eq!(出, vec![(0, 200), (360, 500)]);
        assert_eq!(合并, 1);
        assert_eq!(多留, 8 + 40);
    }

    #[test]
    fn 吸附后每个起点都在关键帧上() {
        // 任意输入下，输出区间的起点都必须能对上某个关键帧 —— 否则直通就是假的
        let 区间 = vec![(7, 100), (108, 260), (300, 500), (505, 900)];
        let 键 = 键();
        let (出, _, _) = 吸附到关键帧(&区间, 30.0, &键);
        for (s, _) in &出 {
            let t = *s as f32 / 30.0;
            assert!(
                键.iter().any(|k| (k - t).abs() <= 1.0 / 30.0),
                "起点 {s}（{t}s）不在关键帧上"
            );
        }
    }

    #[test]
    fn 绝不把区间往后推() {
        // 起点都不得**大于**原起点（否则就是多删），终点不得变小
        for s in 1..200usize {
            let (出, _, _) = 吸附到关键帧(&[(s, s + 50)], 30.0, &键());
            assert!(出[0].0 <= s, "起点被往后推了：{s} → {}", 出[0].0);
            assert!(出[0].1 >= s + 50, "终点被往前拉了：{} → {}", s + 50, 出[0].1);
        }
    }

    #[test]
    fn 没有关键帧时原样返回() {
        let (出, 多留, 合并) = 吸附到关键帧(&[(75, 200)], 30.0, &[]);
        assert_eq!(出, vec![(75, 200)]);
        assert_eq!((多留, 合并), (0, 0));
    }
}

// ══════════════════════════ 音频探测 ══════════════════════════

/// 源里有没有音频轨。
///
/// 照抄 Python 版 `_has_audio_stream`：`-map 0:a:0 -frames:a 1 -f null -`，
/// 能跑通就有音频。**不解析 `Stream #0:1: Audio` 那种文本** —— 不同 ffmpeg
/// 版本的措辞不一样（`Audio:` / `Audio: aac`），实测踩过。
///
/// ⚠️ **必须带 `-c:a copy`**（2026-10-15 B86 踩坑）：不带时 null 输出端会
/// 给音频配 `pcm_s16le` 编码器 —— mui（min 构建）没有 pcm 链，**源明明有音轨
/// 也退出码非 0** → 误判「源无音频」→ 导出静默丢音轨换静音。加 `-c:a copy`
/// 后流复制绕过编解码器，mui/完整版三案（有音频×2 / 无音频）实测全对。
pub fn 有音频(ffmpeg: &str, 视频: &str) -> bool {
    Command::new(ffmpeg)
        .args(["-hide_banner", "-loglevel", "error", "-nostdin"])
        .args([
            // `0:a`（全部音频轨）——只要任意一轨存在就能跑通；无任何音频轨时
            // map 匹配不到流 → 非 0 退出 → false。「多音轨是视频内容」（用户定）。
            "-i", 视频, "-map", "0:a", "-frames:a", "1", "-c:a", "copy", "-f", "null", "-",
        ])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

// ══════════════════════════ 滤镜图 ══════════════════════════

/// 写一张 `trim + concat` 滤镜脚本，返回脚本路径。
///
/// ## 参数含义（与 Python 版 `_write_filter_script` 完全一致）
///
/// * `带音频` —— **滤镜图里是否画音频分支**。视频遍恒为 `false`
///   （音频已改走复制流，见模块头）；只有兜底的 `剪音频_重编` 会传 `true`。
/// * `音频输入序号` —— 0 = 用源里的音频；1 = 用补进来的 `anullsrc` 静音。
/// * `音频落地` —— 是否把 `[outa]` 真正 map 进输出。`false` 时接 `anullsink`
///   —— ⚠️ 这条路现在**只有兜底重编会走到**，而且实测会让 ffmpeg 收尾抛断言；
///   视频遍已经不用它了。
/// * `只音频` —— **只画音频分支**（直通路径单独剪音频时用）。
///   直通第 ③ 步只 `-map [outa]`，如果这里还画了 `[0:v]trim`+`concat v=1`，
///   `[outv]` 就没人接 → ffmpeg 报
///   `Filter concat has an unconnected output`（实测踩过）。
fn 写滤镜脚本(
    路径: &Path,
    区间: &[(usize, usize)],
    fps: f32,
    带音频: bool,
    音频输入序号: usize,
    音频落地: bool,
) -> std::io::Result<()> {
    写滤镜脚本_模式(路径, 区间, fps, 带音频, 音频输入序号, 音频落地, false)
}

/// `只音频 = true` 时：只出 `atrim + concat(n:v=0:a=1)`，产物是 `[outa]`。
fn 写滤镜脚本_只音频(
    路径: &Path,
    区间: &[(usize, usize)],
    fps: f32,
    音频输入序号: usize,
) -> std::io::Result<()> {
    写滤镜脚本_模式(路径, 区间, fps, true, 音频输入序号, true, true)
}

#[allow(clippy::too_many_arguments)]
fn 写滤镜脚本_模式(
    路径: &Path,
    区间: &[(usize, usize)],
    fps: f32,
    带音频: bool,
    音频输入序号: usize,
    音频落地: bool,
    只音频: bool,
) -> std::io::Result<()> {
    let mut 行: Vec<String> = Vec::with_capacity(区间.len() * 2 + 2);
    let mut 标: Vec<String> = Vec::with_capacity(区间.len() * 2);
    for (i, (s, e)) in 区间.iter().enumerate() {
        // ── 只音频模式：跳过视频分支（否则 [outv] 悬空，见上文）──
        if !只音频 {
            // 视频按**帧号**切：不受容器时间基影响，比按秒切准。
            //
            // ⚠️ 末尾那个 `fps=` **不能少**（2026-10-10 实测踩到）：
            //    `trim` 切完 PTS 还带原时间戳，`setpts=PTS-STARTPTS` 只改 PTS、
            //    **不补帧时长**（duration 字段仍是原值/0）。libx264 不看这个，
            //    但 NVENC 的 VBR 是**按帧时长分配目标码率**的 —— 拿着坏掉的时长
            //    算出来的目标低了一个数量级，编码器于是"省"掉了 12 倍码率。
            //    同一段素材、同一套参数实测（1080p30 / 60s / hevc_nvenc）：
            //      | 滤镜链 | 体积 | SSIM | PSNR |
            //      |---|---|---|---|
            //      | trim + setpts（原状） | 1874 KB | 0.8888 | 9.54 dB |
            //      | trim + setpts + **fps=30** | 23248 KB | **0.9899** | **19.94 dB** |
            //    `fps=` 会把时间戳与帧时长重新铺平，NVENC 的码率控制才回到正轨。
            //    （CPU 侧 libx264 不受影响：同样条件下 1874 KB → 22348 KB 说的是
            //      "有没有 trim" 的差别，加不加 fps 基本不动。）
            行.push(format!(
                "[0:v]trim=start_frame={s}:end_frame={e},setpts=PTS-STARTPTS,fps={fps}[v{i}]"
            ));
            标.push(format!("[v{i}]"));
        }
        if 带音频 {
            // 音频只能按**秒**切（没有"帧"的概念），9 位小数避免累积误差。
            行.push(format!(
                "[{音频输入序号}:a]atrim=start={:.9}:end={:.9},asetpts=PTS-STARTPTS[a{i}]",
                *s as f64 / fps as f64,
                *e as f64 / fps as f64
            ));
            标.push(format!("[a{i}]"));
        }
    }
    // `v=` / `a=` 和输出标签都跟着实际画了几个分支走，**别写死 1**。
    // 只音频模式下 concat 只吐 `[outa]`；若还写 `[outv][outa]` 就多了一个
    // 不存在的标签，ffmpeg 会当成没被 map 的输出报错。
    let v = usize::from(!只音频);
    let a = usize::from(带音频);
    let 出口 = match (v, a) {
        (1, 1) => "[outv][outa]",
        (1, 0) => "[outv]",
        (0, 1) => "[outa]",
        _ => "",
    };
    行.push(format!(
        "{}concat=n={}:v={v}:a={a}{出口}",
        标.concat(),
        区间.len(),
    ));
    if 带音频 && !音频落地 {
        // 不要音频也必须把 outa 吃掉，否则报 "Error binding filtergraph inputs/outputs"
        行.push("[outa]anullsink".to_owned());
    }
    std::fs::write(路径, 行.join(";\n"))
}

/// 推一路「目标码率 + 上限」参数。
///
/// ## 为什么不能只给 `-b:v`（实测教训）
///
/// libx264 单给 `-b:v 2875k` 时它只当"平均目标"看 —— 实测一段 60s、
/// 源视频轨 **2875 kb/s** 的片子，输出跑到了 **3369 kb/s**，体积反而涨了 12%。
/// 加上 `-maxrate` / `-bufsize` 才能真正收住。
///
/// 编码参数 —— **视觉无损**（2026-10-17 修订；原「全链路数学无损」升级退役）。
///
/// 背景：数学无损（qp=0 / lossless）在 H.264 里**物理上强制 High 4:4:4 profile**，
/// 系统播放器/多数硬件解码器不认 444 → 用户实报「非 dlss 导出都是黑屏」。
/// 「数学无损」与「广泛可播」互斥 → 统一改「视觉无损」（用户拍板 2026-10-17）：
///
/// | 编码器 | 视觉无损参数 | 实测（vs 数学无损，seg10s） |
/// |---|---|---|
/// | libx264 | `-preset faster -crf 14` | 48.8dB（肉眼不可辨） |
/// | libx265 | `-preset faster -crf 16` | 同档惯例（HEVC lossless 亦退役） |
/// | `*_nvenc` | `-preset p1 -tune hq -rc vbr -cq 17` | 47.5dB（p5 档则 50.3dB） |
///
/// 体积 ≈1/3.6、全生态可播（High/Main profile）；「真无损」需求由「关键帧直通」档
/// 承担（-c copy 原样保留、可播）。历史（B99f/B102）：qp0 / nvenc lossless 曾逐像素
/// `inf`；史前「码率照抄源」有损档与 2× maxrate 标定见 git 历史与
/// `文档/CPU导出优化-preset与并行-2026-10-16.md` §6。
fn 编码参数(编名: &str, 线程: usize) -> Vec<String> {
    // 用 `extend` 而不是 `+=`：`+=` 要求右边是 `Vec<String>`，
    // 而 `["-c:v".into(), …]` 会被推成 `Vec<&str>`（元素类型推断不出来）。
    // ═══ 视觉无损（2026-10-17 拍板，「数学无损」整体退役）═══════
    // 根因：x264 qp0 / nvenc lossless **物理上强制 High 4:4:4 profile**（H.264 规范），
    // 系统播放器/多数硬件解码器不认 444 → 「非 dlss 导出都黑屏」（用户实报）。
    // 「数学无损」与「广泛可播」互斥、无两全解 → 统一改「视觉无损」：
    // 实测（vs 数学无损，seg10s）：x264 crf14 = 48.8dB / nvenc cq17 = 47.5dB（p1）
    // ——肉眼不可辨；体积 ≈1/3.6；全生态可播（High profile）。
    // 「真无损」需求由「关键帧直通」档承担（-c copy 原样保留、逐字节无损、可播）。
    let mut v: Vec<String> = Vec::new();
    let 名 = 编名;
    if 名.ends_with("_nvenc") {
        // NVENC 视觉无损：cq17 恒定质量。p1 = 最快 preset（比 p5 快 22%、质量 -2.8dB，
        // 47.5dB 仍远超「不可辨」阈值——编码是普通链瓶颈，速度优先）。
        // （DLSS 链的编码不是瓶颈，保持 p5/cq17 的 50.3dB 高质量档。）
        v.extend(
            ["-c:v", 名, "-preset", "p1", "-tune", "hq", "-rc", "vbr", "-cq", "17"]
                .map(String::from),
        );
    } else if 名 == "libx265" {
        // HEVC 视觉无损（crf16 ≈ x264 crf14 同档；HEVC 的 lossless 也已退役）。
        v.extend(
            ["-c:v", "libx265", "-preset", "faster", "-crf", "16"].map(String::from),
        );
    } else {
        // libx264（含一切回退兜底）—— preset faster 保持速度，crf14 视觉无损。
        v.extend(["-c:v", "libx264", "-preset", "faster", "-crf", "14"].map(String::from));
    }
    // HEVC 一律打 `hvc1` 标签 —— 少了它 mp4 里会写成 `hev1`，
    // Apple 生态（QuickTime / Safari / iOS 相册）**直接不认**这个文件。
    // ⚠️ 这条以前只挂在 libx265 分支上，**漏了 hevc_nvenc**：
    //    GPU 档出 H.265 时同样是 hevc，同样需要这个标签。
    if 名 == "libx265" || 名.starts_with("hevc") {
        v.extend(["-tag:v", "hvc1"].map(String::from));
    }
    // 导出并行：每路显式线程数（`0` = 不写、沿用 auto —— 单路老行为；
    // B98c 实测 14×4 与 28×4 等价，2× 超订按路数分摊即可）。
    if 线程 > 0 {
        v.push("-threads".to_owned());
        v.push(线程.to_string());
    }
    // 高位深统一降到 8bit（用户定案 2026-10-15「静默降 8」）——
    // 无条件 `yuv420p`：x264/x265（8bit-only 构建）不再报错、hevc_nvenc 也统一出
    // 8bit，编码出口行为完全一致；x264 若不强制会直接报 not compiled 错误。
    // 8bit 源上该参数为透传，无损性不受影响；无损直通（`-c copy`）不经过编码器。
    v.extend(["-pix_fmt", "yuv420p"].map(String::from));
    v
}

/// DLSS 链的编码参数 —— **播放兼容的视觉无损档**（2026-10-16「无法播放」事件后定案）。
///
/// ⚠️ 为什么 DLSS 链**不能用数学无损**（与普通链不同的根本原因）：
/// H.264 的数学无损（qp0/lossless）**只能**装在 `High 4:4:4 Predictive` profile 里
/// —— 实测：x264 对 `-qp 0 -profile:v high` 直接报 "high profile doesn't support
/// lossless"；nvenc 的 `-tune lossless` 同样强制 444（`-profile:v high` 被忽略）。
/// 而 444 profile 在 Windows 生态（系统播放器 / 多数硬件解码 / 剪辑软件）
/// **普遍不认** —— DLSS 产物实测「无法播放」。
///
/// 所以 DLSS 链固定用**恒定质量档 + 强制 High/Main profile**（4:2:0 8bit，
/// 全生态可播），质量实测（vs 数学无损，1080p 内容段）：
/// `nvenc cq17 → PSNR 49.7dB · SSIM 0.9959`、`x264 crf14 → 48.9dB · 0.9960`
/// —— 肉眼下不可分辨，体积只有无损的 1/5~1/6。
fn dlss编码参数(编名: &str, 线程: usize) -> Vec<String> {
    let mut v: Vec<String> = Vec::new();
    if 编名.ends_with("_nvenc") {
        // NVENC 恒定质量（VBR + cq）；p5/hq 为高质量档（编码不是 DLSS 链瓶颈）。
        v.extend(
            ["-c:v", 编名, "-preset", "p5", "-tune", "hq", "-rc", "vbr", "-cq", "17"]
                .map(String::from),
        );
        v.extend(
            ["-profile:v", if 编名.starts_with("hevc") { "main" } else { "high" }]
                .map(String::from),
        );
    } else if 编名 == "libx265" {
        v.extend(["-c:v", "libx265", "-preset", "medium", "-crf", "16"].map(String::from));
    } else {
        v.extend(
            ["-c:v", "libx264", "-preset", "medium", "-crf", "14", "-profile:v", "high"]
                .map(String::from),
        );
    }
    // HEVC 打 `hvc1` 标签（Apple 生态），与普通链同规则。
    if 编名 == "libx265" || 编名.starts_with("hevc") {
        v.extend(["-tag:v", "hvc1"].map(String::from));
    }
    if 线程 > 0 {
        v.push("-threads".to_owned());
        v.push(线程.to_string());
    }
    v.extend(["-pix_fmt", "yuv420p"].map(String::from));
    v
}

/// 输入侧的硬解参数（**零拷贝链**）。**只在「CUDA 档」且编码实际落在 NVENC 上时**给。
///
/// （2026-10-16：原「CUDA 硬解」开关退役 —— 硬解 = CUDA 档的一部分。）
/// （2026-10-17：升级零拷贝 —— 视频全部改吃显存帧，见下。）
///
/// ## 2026-10-17 零拷贝升级（CUDA 档 52.6s → 30.6s，-42%）
///
/// 原实现只给 `-hwaccel cuda`（**隐式下载模式**）：NVDEC 解出的帧被下载回内存，
/// 软件滤镜链（trim/setpts/fps/concat）处理完再上传给 nvenc —— **每帧 2 次
/// PCIe 往返**。这是 ffmpeg 官方文档明示的 hybrid graph 行为（社区：「failure
/// mode is invisible」），不是库缺陷、是用法。本机实测这层税 ≈ 17s（全片规模）。
///
/// 零拷贝姿势（NVIDIA 官方推荐）：加 `-hwaccel_output_format cuda` 让帧留在
/// 显存，滤镜链与 nvenc 全程吃显存帧。**2026-10-17 实测验证**：
/// * 导出链的滤镜全是**时间域滤镜**（trim/setpts/fps/concat）——均可保显存帧、
///   不触发下载（G1/G2/G3 实验：小片 + 全片全跑通）；
/// * 分段实测：零拷贝链 **30.6s** vs 下载模式 52.6s vs 软解链 35.3s —— **全场最快**；
/// * NVDEC 与软解 bit-exact（分析链早已逐位验证）。
///
/// （旧注释说「滤镜链有 scale/format=gray 软件滤镜」——那是分析链（GPU 混合）
///  的语境，属于 Python 版复制来的错误知识；导出链滤镜是时间域滤镜，零拷贝完全兼容。）
///
/// 兜底：零拷贝若在个别环境/素材上失败（旧驱动 / 未来 10bit 降位路径等），
/// [`导出一块`] 会自动撤掉 `-hwaccel_output_format`、按下载模式**重试一次**
/// （生产语义不变，只损失速度）。
fn 输入硬解参数(开: bool) -> Vec<String> {
    if 开 {
        vec![
            "-hwaccel".to_owned(),
            "cuda".to_owned(),
            "-hwaccel_output_format".to_owned(),
            "cuda".to_owned(),
        ]
    } else {
        Vec::new()
    }
}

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

/// v2：把绝对帧号区间整体平移 `-f0`（快进链用；`saturating` 保险不越界）。
fn 平移区间(区间: &[(usize, usize)], f0: usize) -> Vec<(usize, usize)> {
    区间
        .iter()
        .map(|(s, e)| (s.saturating_sub(f0), e.saturating_sub(f0)))
        .collect()
}

/// v2：快进点 = 路首区间起点前多少帧（2.5 秒）。落点漂移（观测 +0~+3）后
/// 仍远在 s0 之前——平移后区间起点至少留 68 帧缓冲。
const V2快进提前帧: usize = 75;

/// v2：对位指纹长度（连续 20 帧采样哈希全等——判别强度足够）。
const V2指纹帧数: usize = 20;

/// v2 快进锚定（生产入口）：最少省下 100 秒解码才值得锚定。
#[allow(clippy::too_many_arguments)]
fn 快进锚定(
    ffmpeg: &str,
    video: &str,
    表: &[u32],
    解码参数: &[String],
    s0: usize,
    fps: f32,
    路: usize,
) -> Option<(f64, usize)> {
    快进锚定_带门槛(ffmpeg, video, 表, 解码参数, s0, fps, 路, 100.0)
}

/// v2 快进锚定核心（门槛参数化，测试用）。成功返回 `(t0, f0)`：
/// 导出命令用 `-ss {t0:.6}`，滤镜区间平移 `-f0`。
///
/// `解码参数` = 分析链第 1 遍的最终解码参数（`Shared::分析解码参数`）——
/// 探测必须**同口径**（尤其 `-skip_loop_filter` 会改像素，2026-10-17 踩坑：
/// 不带它则哈希全不对位）。
#[allow(clippy::too_many_arguments)]
fn 快进锚定_带门槛(
    ffmpeg: &str,
    video: &str,
    表: &[u32],
    解码参数: &[String],
    s0: usize,
    fps: f32,
    路: usize,
    最少秒: f64,
) -> Option<(f64, usize)> {
    let 未果 = |原因: &str| {
        码::记日志(码::快进锚定未果, crate::log_text::拼装日志_v2锚定未果(路, 原因));
        None::<(f64, usize)>
    };
    if fps <= 0.0 || 表.len() < V2指纹帧数 * 2 {
        return None; // 静默跳过（不值得/表不可用）
    }
    if s0 as f64 / fps as f64 > 0.0 && (s0 as f64 / fps as f64) < 最少秒 {
        return None; // 静默跳过（收益太小）
    }
    let Some(req) = s0.checked_sub(V2快进提前帧) else {
        return None;
    };
    if req < 10 {
        return None;
    }
    let t0 = req as f64 / fps as f64;
    let t0s = format!("{t0:.6}");
    // 探测：与导出同 -ss、同滤镜、**同解码参数**（分析口径）；
    // rawvideo 给 rust 算采样哈希（不依赖 showinfo）。
    let out = match Command::new(ffmpeg)
        .args(["-hide_banner", "-loglevel", "error", "-nostdin"])
        .args(解码参数)
        .args(["-ss", &t0s, "-i", video])
        .args(["-frames:v", "22", "-map", "0:v:0"])
        .args(["-vf", &crate::engine::decode::vf_合并()])
        .args(["-f", "rawvideo", "-pix_fmt", "gray", "-"])
        .output()
    {
        Ok(o) => o,
        Err(_) => return 未果("探测进程启动失败"),
    };
    if !out.status.success() {
        return 未果("探测进程退出非零");
    }
    let 帧长 = crate::engine::decode::合并帧字节;
    let 数 = out.stdout.len() / 帧长;
    if 数 < V2指纹帧数 {
        return 未果("探测帧数不足");
    }
    let 探: Vec<u32> = (0..V2指纹帧数)
        .map(|k| crate::engine::decode::采样哈希(&out.stdout[k * 帧长..(k + 1) * 帧长]))
        .collect();
    // 枚举对位：F0 期望 ∈ [req, req+3]（漂移观测）；窗放宽到 [req-3, req+7]。
    let 低 = req.saturating_sub(3);
    let 高 = req + 7;
    let mut 命中: Option<usize> = None;
    for x in 低..=高 {
        if x + V2指纹帧数 > 表.len() {
            break;
        }
        if 表[x..x + V2指纹帧数] == 探[..] {
            if 命中.is_some() {
                return 未果("对位多命中（周期性内容）");
            }
            命中 = Some(x);
        }
    }
    let Some(f0) = 命中 else {
        return 未果("窗内对位未命中");
    };
    if f0 > s0 {
        return 未果("落点异常（超过区间起点）");
    }
    if f0 == 0 {
        return None;
    }
    码::记日志(码::快进锚定成功, crate::log_text::拼装日志_v2锚定成功(路, t0, f0));
    Some((t0, f0))
}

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

/// 把保留区间按**帧数**均衡切成 K 组（顺序保持）。
///
/// 单条长区间会被从**帧中间**劈开——重编码路径按帧 `trim`，劈开无副作用
/// （每路解码时从各自前一个关键帧解起再丢帧，帧号精确）；直通（`-c copy`）
/// 不走这里，不受影响。
///
/// 导出并行（2026-10-16 B98）的切分器：K 组 → K 个并行 ffmpeg，完成后按序
/// `concat -c copy`。返回的组数可能小于 K（总帧太少时兜底合并为 1 组）。
fn 切分为k段(区间: &[(usize, usize)], k: usize) -> Vec<Vec<(usize, usize)>> {
    let 总: usize = 区间.iter().map(|(s, e)| e - s).sum();
    if k <= 1 || 总 == 0 || 区间.is_empty() {
        return vec![区间.to_vec()];
    }
    let k = k.min(总); // 至少每组 1 帧
    // 切点（全局帧序号口径）——`rev` 后从尾部 pop，即按**从小到大**依次触发
    let mut 切点: Vec<usize> = (1..k).map(|i| 总 * i / k).rev().collect();
    let mut 组们: Vec<Vec<(usize, usize)>> = Vec::new();
    let mut 当前: Vec<(usize, usize)> = Vec::new();
    let mut 已过 = 0usize;
    for &(s, e) in 区间 {
        let mut s = s;
        while s < e {
            // 到达下一个切点 → 结组（可能一次跨多个切点）
            while 切点.last().is_some_and(|&c| 已过 >= c) {
                切点.pop();
                if !当前.is_empty() {
                    组们.push(std::mem::take(&mut 当前));
                }
            }
            let 到这界 = 切点.last().map(|&c| c - 已过).unwrap_or(usize::MAX);
            let take = (e - s).min(到这界.max(1));
            当前.push((s, s + take));
            已过 += take;
            s += take;
        }
    }
    if !当前.is_empty() {
        组们.push(当前);
    }
    if 组们.is_empty() {
        组们.push(区间.to_vec());
    }
    组们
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

/// 帧率文本（去多余 0：60.0 → "60"，29.97 → "29.97"）——给滤镜/命令行用。
fn 帧率文本(fps: f32) -> String {
    let s = format!("{fps:.6}");
    s.trim_end_matches('0').trim_end_matches('.').to_owned()
}

/// DLSS 超分链的「视频遍」：**解码 →〔插帧〕→ 超分 → 编码**，产出「无声」中间视频。
/// 返回成片帧数（插帧后口径）。
///
/// # 拓扑（三进程管道）
/// ```text
/// ffmpeg(解码+剪辑+〔插帧〕) ──rgb24──▶ dlisr_upscale ──rgb24──▶ ffmpeg(无损编码)
/// ```
///
/// # 设计要点
/// * **剪辑复用现有滤镜脚本**（trim/setpts/fps/concat）——音频稍后单独走复制流，
///   与普通重编码链同构：「超分链是导出组的一个选项，不是独立小工具」。
/// * **插帧接在解码侧**（低分辨率）：光流更便宜（实测 540p 15.3fps vs 1080p
///   3.7fps），且超分对插出的帧同样生效。
/// * **超分倍数 = 引擎原生 ×2/×4/×8**（零缩放直达；用户定案 2026-10-16）。
/// * 引擎/工具从收纳目录运行 —— 借用系统组件（见 `engine::dlss`）。
/// * 进度：工具 stderr 每 ~0.5s 一行 `PROG <已处理帧数>`（解析成进度条）。
///
/// # 校验（宁慢勿错）
/// 三个进程退出码全查；超分实际帧数 < 期望 90% 视为异常（防"引擎静默失败出 0 帧"）。
#[allow(clippy::too_many_arguments)]
fn dlss_视频遍(
    共享状态: &Arc<Mutex<Shared>>,
    ffmpeg: &str,
    参: &选项,
    目录: &Path,
    源: &crate::engine::decode::源视频,
    暂: &str,
    无声: &Path,
    编名: &str,
) -> Result<usize, String> {
    use std::io::{BufRead, BufReader};
    use std::process::{Command, Stdio};

    // ── ① 尺寸：引擎原生倍数（×2/×4/×8），零缩放直达 ──
    if 源.宽 < 16 || 源.高 < 16 {
        return Err("未能识别源视频分辨率（DLSS 超分链需要它计算输出尺寸）".into());
    }
    let 倍 = 参.超分().取倍数();
    let 出宽 = 源.宽 * 倍;
    let 出高 = 源.高 * 倍;
    if 出宽 > 8192 || 出高 > 8192 {
        return Err(format!(
            "输出分辨率 {出宽}×{出高} 超过上限 8192 —— 请降低超分倍数或改用更小的源"
        ));
    }

    // （工具/引擎就位已并入 ③.5 —— 按档位精确就位）

    // ── ③ 帧率：插帧倍数（×1/×2/×4）——帧生成由 DLSSG 工具在管道中完成 ──
    let 插帧倍 = 参.插帧().取倍数();
    let 帧生成级数 = (插帧倍 / 2) as usize; // ×2 → 1 级；×4 → 2 级（连乘）
    let 输出fps = 参.fps * 插帧倍 as f32;

    // ── ③.5 工具与引擎就位（借用系统组件；缺失则干净拒绝）──
    let 超分dlaa = matches!(参.超分(), 超分倍数::DLAA);
    let 帧生成工具 = crate::engine::dlss::确保帧生成工具()?;
    if 插帧倍 >= 2 && crate::engine::dlss::确保帧生成引擎(crate::engine::dlss::帧生成引擎名)? {
        码::记日志(码::帧生成引擎就位, "");
    }
    let (超分工具, 超分参, 超分标签): (std::path::PathBuf, Vec<String>, &'static str) = if 超分dlaa {
        if crate::engine::dlss::确保帧生成引擎(crate::engine::dlss::DLAA引擎名)? {
            码::记日志(码::DLAA引擎就位, "");
        }
        (
            帧生成工具.clone(),
            vec![
                "--pipe".into(),
                "--mode".into(),
                "dlaa".into(),
                "--wh".into(),
                源.宽.to_string(),
                源.高.to_string(),
            ],
            "DLAA",
        )
    } else {
        if crate::engine::dlss::确保引擎()? {
            码::记日志(码::超分引擎已复制, "");
        }
        (
            crate::engine::dlss::确保工具()?,
            vec![
                "-".into(),
                源.宽.to_string(),
                源.高.to_string(),
                倍.to_string(),
                "-".into(),
            ],
            "超分",
        )
    };
    let 核心 = crate::engine::dlss::系统核心路径()
        .ok_or_else(|| crate::log_text::导出失败_引擎缺失.to_owned())?;

    // ── ④ 滤镜脚本：现有剪辑链 +（可选）插帧尾 ──
    let 脚本 = 目录.join(format!("{暂}.zfdlss.txt"));
    写滤镜脚本(&脚本, &参.区间, 参.fps, false, 0, false)
        .map_err(|e| format!("写滤镜脚本失败：{e}"))?;
    // 插帧不再走 minterpolate 滤镜 —— 由 zt_dlssg 工具（DLSS 帧生成）在管道中完成。
    let 出口 = "[outv]";

    // ── ⑤ 三进程管道 ──
    let 源宽s = 源.宽.to_string();
    let 源高s = 源.高.to_string();
    let 出尺寸 = format!("{出宽}x{出高}");
    let 出帧率 = 帧率文本(输出fps);

    let mut 解码 = Command::new(ffmpeg);
    解码
        .args([
            "-y",
            "-hide_banner",
            "-loglevel",
            "error",
            "-nostats",
            "-nostdin",
            "-i",
            &参.视频,
            "-/filter_complex",
            &脚本.to_string_lossy(),
            "-map",
            出口,
            "-f",
            "rawvideo",
            "-pix_fmt",
            "rgb24",
            // ⚠️ 管道输出必须写 `pipe:1` —— **不能写裸 `-`**：ffmpeg 9.x 不再把
            //    裸 `-` 映射为 stdin/stdout（报 `Protocol not found` +
            //    `Did you mean file:fd:?`；B106 实测 v4 裸 `-` 挂、`pipe:1` 通）。
            //    `pipe:1` 在 7.1（cat/gyan）与 9.0.2（mui）上都可用。
            "pipe:1",
        ])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    // 超分引擎（DLAA → zt_dlssg 1×；其余 → dlisr 工具）：stdin/stdout 全为 rawvideo rgb24。
    // 核心（驱动组件）走 `NGX_CORE_PATH` 全路径加载 —— 不进收纳目录、零拷贝。
    let mut 超分 = Command::new(&超分工具);
    超分
        .args(&超分参)
        .env("NGX_CORE_PATH", &核心)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    // 编码：视觉无损参数（「编码效率选择」在 DLSS 下自动落为重编码语义）。
    let mut 编码 = Command::new(ffmpeg);
    编码.args([
        "-y",
        "-hide_banner",
        "-loglevel",
        "error",
        "-nostats",
        "-nostdin",
        "-f",
        "rawvideo",
        "-pix_fmt",
        "rgb24",
        "-s",
        &出尺寸,
        "-r",
        &出帧率,
        // 管道输入必须写 `pipe:0`（裸 `-` 在 ffmpeg 9.x 报 Protocol not found，
        // 见上方解码输出处的注释；B106 实测）。
        "-i",
        "pipe:0",
    ]);
    编码.args(dlss编码参数(编名, 0));
    编码
        .args(["-an", &无声.to_string_lossy()])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped());

    let mut 解码子 = 解码.spawn().map_err(|e| format!("启动解码失败：{e}"))?;
    let mut 帧生成子们: Vec<std::process::Child> = Vec::new();
    for i in 0..帧生成级数 {
        let mut c = Command::new(&帧生成工具);
        c.args(["--pipe", "--mode", "interp", "--wh", &源宽s, &源高s])
            .env("NGX_CORE_PATH", &核心)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let child = c
            .spawn()
            .map_err(|e| format!("启动帧生成引擎失败（第{}级）：{e}", i + 1))?;
        帧生成子们.push(child);
    }
    let mut 超分子 = 超分
        .spawn()
        .map_err(|e| format!("启动 AI {超分标签} 引擎失败：{e}"))?;
    let mut 编码子 = 编码.spawn().map_err(|e| format!("启动编码失败：{e}"))?;

    // 管道搬运：decode.stdout → dlisr.stdin；dlisr.stdout → enc.stdin。
    // copy 返回时 drop 写端 → 下游收到 EOF（进程链自然收尾）。
    fn 连接管道(
        mut a: std::process::ChildStdout,
        mut b: std::process::ChildStdin,
    ) -> std::thread::JoinHandle<()> {
        std::thread::spawn(move || {
            // 大缓冲拷贝（2026-10-16 效率优化）：默认 `io::copy` 是 8KB 栈缓冲，
            // 每帧 6.2MB raw 要 ~775 次读写往返——细粒度咬合会把流水线退化成乒乓。
            // 4MB 缓冲下每帧只 ~2 次往返，让上下游各自成块跑满。
            use std::io::{Read, Write};
            let mut buf = vec![0u8; 4 << 20];
            loop {
                match a.read(&mut buf) {
                    Ok(0) => break,
                    Ok(n) => {
                        if b.write_all(&buf[..n]).is_err() {
                            break;
                        }
                    }
                    Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
                    Err(_) => break,
                }
            }
            // b 在此 drop → 下游收到 EOF（进程链自然收尾）
        })
    }
    // ⚠️ 三个子进程的管道句柄必须都在（谁漏了 `.stdin/.stdout(Stdio::piped())`
    //    谁就是 None）—— 用 `ok_or_else` 干净报错，**不许 unwrap panic**
    //    （2026-10-16 踩坑：编码进程漏加 `.stdin(Stdio::piped())` → take() panic）。
    let mut 前出 = 解码子
        .stdout
        .take()
        .ok_or_else(|| "解码管道未建立".to_owned())?;
    let mut 搬运们: Vec<std::thread::JoinHandle<()>> = Vec::new();
    for child in 帧生成子们.iter_mut() {
        let 入 = child
            .stdin
            .take()
            .ok_or_else(|| "帧生成输入管道未建立".to_owned())?;
        let 出 = child
            .stdout
            .take()
            .ok_or_else(|| "帧生成输出管道未建立".to_owned())?;
        搬运们.push(连接管道(前出, 入));
        前出 = 出;
    }
    let 超分入 = 超分子
        .stdin
        .take()
        .ok_or_else(|| "超分输入管道未建立".to_owned())?;
    let 超分出 = 超分子
        .stdout
        .take()
        .ok_or_else(|| "超分输出管道未建立".to_owned())?;
    let 编码入 = 编码子
        .stdin
        .take()
        .ok_or_else(|| "编码输入管道未建立".to_owned())?;
    搬运们.push(连接管道(前出, 超分入));
    搬运们.push(连接管道(超分出, 编码入));

    // stderr 收集（防管道塞满死锁；保留尾部供报错）。
    fn 收集结果(rx: impl std::io::Read + Send + 'static) -> Arc<Mutex<String>> {
        let 存 = Arc::new(Mutex::new(String::new()));
        let 存2 = 存.clone();
        std::thread::spawn(move || {
            let r = BufReader::new(rx);
            let mut s = String::new();
            for line in r.lines().map_while(Result::ok) {
                s.push_str(&line);
                s.push('\n');
                if s.len() > 32_768 {
                    let cut = s.len() - 16_384;
                    s.drain(..cut);
                }
            }
            if let Ok(mut g) = 存2.lock() {
                *g = s;
            }
        });
        存
    }
    fn 取尾部区间(存: &Arc<Mutex<String>>) -> String {
        let g = 存.lock().unwrap_or_else(|e| e.into_inner());
        let t = g.trim();
        let n = t.chars().count();
        if n > 400 {
            t.chars().skip(n - 400).collect()
        } else {
            t.to_owned()
        }
    }

    let 解码错 = 收集结果(
        解码子
            .stderr
            .take()
            .ok_or_else(|| "解码 stderr 未建立".to_owned())?,
    );
    // 帧生成级 stderr：只防管道塞满（进度以超分级 PROG 为准）；保留尾部供报错。
    let mut 帧生成错们: Vec<Arc<Mutex<String>>> = Vec::new();
    for child in 帧生成子们.iter_mut() {
        if let Some(se) = child.stderr.take() {
            帧生成错们.push(收集结果(se));
        }
    }
    let 编码错 = 收集结果(
        编码子
            .stderr
            .take()
            .ok_or_else(|| "编码 stderr 未建立".to_owned())?,
    );

    // 超分 stderr：解析 `PROG n` → 进度条；记最后的帧数（校验用）。
    let 总输入帧: usize = 参.区间.iter().map(|(s, e)| e - s).sum();
    let 倍帧 = 输出fps / 参.fps;
    let 期望帧 = (总输入帧 as f32 * 倍帧).round() as usize;
    let 超分错 = Arc::new(Mutex::new(String::new()));
    let 实产帧 = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    {
        let 共享状态副本 = 共享状态.clone();
        let 存2 = 超分错.clone();
        let 计 = 实产帧.clone();
        let 期望 = 期望帧.max(1);
        let 引擎stderr = 超分子
            .stderr
            .take()
            .ok_or_else(|| "超分 stderr 未建立".to_owned())?;
        std::thread::spawn(move || {
            let r = BufReader::new(引擎stderr);
            let mut s = String::new();
            for line in r.lines().map_while(Result::ok) {
                if let Some(v) = line.strip_prefix("PROG ") {
                    if let Ok(n) = v.trim().parse::<usize>() {
                        计.store(n, std::sync::atomic::Ordering::Relaxed);
                        if let Ok(mut g) = 共享状态副本.lock() {
                            g.stage = crate::log_text::阶段_AI超分(n, 期望);
                            g.progress = (n as f32 / 期望 as f32).min(1.0) * 0.95;
                        }
                    }
                }
                s.push_str(&line);
                s.push('\n');
                if s.len() > 32_768 {
                    let cut = s.len() - 16_384;
                    s.drain(..cut);
                }
            }
            if let Ok(mut g) = 存2.lock() {
                *g = s;
            }
        });
    }

    // ── ⑥ 等待全链收敛 + 校验 ──
    for 搬 in 搬运们 {
        let _ = 搬.join();
    }
    let 解码状 = 解码子.wait().map_err(|e| format!("等待解码失败：{e}"))?;
    let mut 帧生成状们: Vec<std::process::ExitStatus> = Vec::new();
    for child in 帧生成子们.iter_mut() {
        帧生成状们.push(child.wait().map_err(|e| format!("等待帧生成失败：{e}"))?);
    }
    let 超分状 = 超分子.wait().map_err(|e| format!("等待超分失败：{e}"))?;
    let 编码状 = 编码子.wait().map_err(|e| format!("等待编码失败：{e}"))?;
    // 滤镜脚本是纯中间产物，**无论成败都立刻删**（不留在用户目录里）。
    let _ = std::fs::remove_file(&脚本);

    if !解码状.success() {
        return Err(format!("DLSS 链·解码失败：{}", 取尾部区间(&解码错)));
    }
    if let Some((i, _)) = 帧生成状们.iter().enumerate().find(|(_, st)| !st.success()) {
        let 详 = 帧生成错们
            .get(i)
            .map(取尾部区间)
            .unwrap_or_default();
        return Err(format!("帧生成失败（第{}级）：{}", i + 1, 详));
    }
    if !超分状.success() {
        return Err(format!("AI {超分标签} 失败：{}", 取尾部区间(&超分错)));
    }
    if !编码状.success() {
        return Err(format!("DLSS 链·编码失败：{}", 取尾部区间(&编码错)));
    }
    // 帧数自检（宁慢勿错）：引擎静默失败（出 0 帧）必须在这里拦下。
    let 实产 = 实产帧.load(std::sync::atomic::Ordering::Relaxed);
    if 期望帧 > 0 && 实产 < 期望帧 * 9 / 10 {
        return Err(format!(
            "AI 超分帧数异常：期望约 {期望帧} 帧、实际 {实产} 帧（引擎可能失败）"
        ));
    }
    Ok(实产.max(期望帧))
}

// ══════════════════════════ 音频：复制流（默认） ══════════════════════════

/// 音频中间容器。**必须挑一个什么编解码都能装的**：源音频可能是
/// aac / opus / ac3 / flac / pcm…，`.mka`（Matroska 音频）全都能装，
/// 而 `.m4a` 只认 AAC 一族 —— 用错了会在抽第一段时就报错。
const 音频中间容器: &str = "mka";

/// 音频**复制流**剪接：逐区间 `-c:a copy` 抽片段 → `concat -c copy` 拼成整条。
///
/// 这是「除了工具改的视频，其他东西一律复制流」的落地点。
///
/// ⚠️ 三条要点：
/// 1. **`-ss` 要放两次**：`-ss (目标−预跑)` 在 `-i` **之前**（输入 seek，便宜），
///    再补一个 `-ss 预跑` 在 `-i` **之后**（输出 seek，精确）。
///
///    只放输入 seek 是**错的**：实测每段会多带约 **2.09 s** —— 因为 `-c:a copy`
///    的输入 seek 只能落到解复用器给的最近 seek 点上（本素材的粒度就是 ~2.1 s），
///    到达目标之前那一段**不会**被丢掉，于是 16 段累计多出 24 s 音频，
///    成品容器时长比视频长 24 s（实测 30:50.5 vs 30:26.7）。
///    只放输出 seek 是准的（实测 8.000 s 分毫不差），但它必须从文件头读起
///    逐包丢弃，实测每段 0.22 s —— 区间一多就顶不住。
///    两个一起用：输入 seek 负责「便宜」，输出 seek 负责「把多带的丢掉」。
///    实测 `-ss 1500 -t 8` 组合后 **8.000 s / 0.07 s**，两边都拿满。
/// 2. 用 `-t <时长>` 而**不是** `-to <绝对秒>`：`-ss` 已经把时间轴挪过了，
///    `-to` 的语义跟着变，`-t` 没有歧义。
/// 3. **`-map 0:a`（全部音频轨）**：多音轨是视频内容的一部分，必须保留
///    （2026-10-15 用户定）。每条片段都带同样多的轨 → concat 流数一致；
///    混流端对应 `-map 1:a`。完整导出模式（音频独立成文件）不走这里。
///
/// 收尾还有一道**自检**（见 `容器时长秒`）：拼好的音频时长与「保留区间应有总长」
/// 差超过 0.5 s 就报错退回重编 —— 静音轨听不出来，只能靠量。
///
/// 返回 `Err(原因)` 表示复制流这条路走不通（编码器/容器不兼容等），
/// 由 `剪音频` 回退到 AAC 重编 —— **能复制就复制，不能才压**。
fn 音频复制流剪接(
    共享状态: &Arc<Mutex<Shared>>,
    ffmpeg: &str,
    参: &选项,
    目录: &Path,
    暂: &str,
) -> Result<PathBuf, String> {
    let 共 = 参.区间.len();
    let mut 片段: Vec<PathBuf> = Vec::with_capacity(共);
    for (i, (s, e)) in 参.区间.iter().enumerate() {
        if let Ok(mut g) = 共享状态.lock() {
            g.stage = crate::log_text::阶段_导出剪音频(i + 1, 共);
        }
        let 时长 = (*e - *s) as f64 / 参.fps as f64;
        if 时长 <= 0.0 {
            continue;
        }
        let 起 = *s as f64 / 参.fps as f64;
        // 输入 seek 提前量：要盖过解复用器的 seek 粒度（本素材实测 ~2.1 s）。
        // 提前量本身不花钱（输入 seek 是常数开销），给足一点更稳。
        let 预跑 = 起.min(10.0);
        let 输入起 = 起 - 预跑;
        let p = 目录.join(format!("{暂}.zca{i:04}.{音频中间容器}"));
        let mut a: Vec<String> = Vec::new();
        // `-ss 0` 省略不写（同抽片段：0 不需要 seek；flv 等容器对输入 seek 的
        // 落点不可预测，无谓的 seek 反而可能丢内容）。
        if 输入起 > 1e-9 {
            a.push("-ss".into());
            a.push(format!("{输入起:.6}"));
        }
        a.push("-i".into());
        a.push(参.视频.clone());
        if 预跑 > 1e-9 {
            // ★ 输出 seek：把输入 seek 多带进来的那段丢掉。少了这一行，
            //   每段会多出约 2.1 s（见函数头第 1 条）。
            a.push("-ss".into());
            a.push(format!("{预跑:.6}"));
        }
        a.extend([
            "-t".into(),
            format!("{时长:.6}"),
            "-vn".into(),
            "-map".into(),
            "0:a".into(),
            "-c:a".into(),
            "copy".into(),
            p.to_string_lossy().into_owned(),
        ]);
        运行命令(ffmpeg, &a, 共享状态, 1)?;
        片段.push(p);
    }
    if 片段.is_empty() {
        return Err("没有可剪的音频区间".into());
    }
    // 期望总长 = 保留区间应有的音频秒数（自检基准）
    let 期望时长: f64 = 参.区间.iter().map(|(s, e)| (*e - *s) as f64 / 参.fps as f64).sum();
    // 只有一段就不用 concat 了（常见于短素材）
    if 片段.len() == 1 {
        let 单 = 片段.remove(0);
        核对时长(ffmpeg, &单, 期望时长)?;
        return Ok(单);
    }

    let mut 行 = String::new();
    for p in &片段 {
        行.push_str(&format!(
            "file '{}'\n",
            p.to_string_lossy().replace('\'', "'\\''")
        ));
    }
    let 列表 = 目录.join(format!("{暂}.zcal.txt"));
    std::fs::write(&列表, 行).map_err(|e| format!("写音频列表失败：{e}"))?;
    let 全 = 目录.join(format!("{暂}.zca.{音频中间容器}"));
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
            全.to_string_lossy().into_owned(),
        ],
        共享状态,
        1,
    );
    let _ = std::fs::remove_file(&列表);
    for p in &片段 {
        let _ = std::fs::remove_file(p);
    }
    r?;
    核对时长(ffmpeg, &全, 期望时长)?;
    Ok(全)
}

/// 探一个媒体文件的**容器时长**（秒）。只读头部、不解码 —— 一次约 50 ms。
///
/// ffmpeg 在「没有指定输出」时会返回非 0 退出码，但信息都在 stderr 里，
/// 所以这里不看退出码，只看 `Duration: HH:MM:SS.ss` 那一行。
fn 容器时长秒(ffmpeg: &str, p: &Path) -> Option<f64> {
    let out = Command::new(ffmpeg)
        .args(["-hide_banner", "-nostdin", "-i"])
        .arg(p)
        .output()
        .ok()?;
    let s = String::from_utf8_lossy(&out.stderr);
    let i = s.find("Duration:")?;
    let 时刻 = s[i + "Duration:".len()..].split(',').next()?.trim();
    let v: Vec<f64> = 时刻
        .split(':')
        .filter_map(|x| x.trim().parse().ok())
        .collect();
    if v.len() != 3 {
        return None;
    }
    Some(v[0] * 3600.0 + v[1] * 60.0 + v[2])
}

/// 复制流剪接的**自检**：音频总长跟「保留区间应有的总长」对不上就报错。
///
/// 为什么非要有这一步：音轨可能是**纯静音**（本仓库的测试素材就是），
/// 时长错了耳朵听不出来、波形也看不出来，只能靠量。
/// 对不上就返回 Err，让 `剪音频` 退回 AAC 重编（那条路是采样精确的）。
fn 核对时长(ffmpeg: &str, p: &Path, 期望: f64) -> Result<(), String> {
    let Some(实) = 容器时长秒(ffmpeg, p) else {
        return Ok(()); // 探不到就别拦着，宁可放过
    };
    if (实 - 期望).abs() > 0.5 {
        return Err(format!(
            "复制流剪接后音频 {实:.2}s，与保留区间应有的 {期望:.2}s 差 {:.2}s（>0.5s）",
            实 - 期望
        ));
    }
    Ok(())
}

/// 音频**重编**剪接（**只用作出错兜底**）：`atrim` 逐区间切 → concat → AAC 192k。
///
/// 这就是改造前的默认行为，现在只在 `音频复制流剪接` 失败时才走。
/// 保留它是为了「宁可压一下也别导不出来」—— 但那不该是常态，所以调用方会打日志。
fn 剪音频_重编(
    共享状态: &Arc<Mutex<Shared>>,
    ffmpeg: &str,
    参: &选项,
    目录: &Path,
    暂: &str,
) -> Result<PathBuf, String> {
    let 脚本 = 目录.join(format!("{暂}.zaud.txt"));
    // ⚠️ 必须用「只音频」脚本：这一步只 `-map [outa]`，
    //    若脚本里还画了视频分支，`concat` 的 `[outv]` 没人接 →
    //    `Filter concat has an unconnected output`（实测踩过，整段直通白跑）。
    写滤镜脚本_只音频(&脚本, &参.区间, 参.fps, 0)
        .map_err(|e| format!("写音频脚本失败：{e}"))?;
    let 音频 = 目录.join(format!("{暂}.zaud.m4a"));
    let r = 运行命令(
        ffmpeg,
        &[
            "-i".into(),
            参.视频.clone(),
            // 同 `导出一块`：9.0 删除了 -filter_complex_script，统一 `-/filter_complex`。
            "-/filter_complex".into(),
            脚本.to_string_lossy().into_owned(),
            "-map".into(),
            "[outa]".into(),
            "-c:a".into(),
            "aac".into(),
            "-b:a".into(),
            "192k".into(),
            音频.to_string_lossy().into_owned(),
        ],
        共享状态,
        1,
    );
    let _ = std::fs::remove_file(&脚本);
    r?;
    Ok(音频)
}

/// 剪出整条音频：**先试复制流，不行才重编**。
///
/// 返回 `(音频文件, 是否走了复制流)`；`是否复制流` 只用来写日志与结果说明。
fn 剪切音频(
    共享状态: &Arc<Mutex<Shared>>,
    ffmpeg: &str,
    参: &选项,
    目录: &Path,
    暂: &str,
) -> Result<(PathBuf, bool), String> {
    match 音频复制流剪接(共享状态, ffmpeg, 参, 目录, 暂) {
        Ok(p) => {
            码::记日志(码::音频链快照, crate::log_text::日志_音频复制流);
            Ok((p, true))
        }
        Err(e) => {
            码::记日志(码::音频链降级, crate::log_text::拼装日志_音频复制流回退(e));
            // 复制流会在半路留下残片，重编前先扫干净（同一个 `暂` 前缀）
            for i in 0..参.区间.len() {
                let _ = std::fs::remove_file(目录.join(format!("{暂}.zca{i:04}.{音频中间容器}")));
            }
            let _ = std::fs::remove_file(目录.join(format!("{暂}.zca.{音频中间容器}")));
            剪音频_重编(共享状态, ffmpeg, 参, 目录, 暂).map(|p| (p, false))
        }
    }
}

/// 把「视频（无声） + 音频」合成最终产物。**两端都是 `-c copy`。**
///
/// `音频 = None`（源本来就没音频，或用户关了「保留音频」）时直接把视频搬过去，
/// 同样**不重编**。跨盘时 `rename` 会失败，退化成复制。
/// 最终封装：把「无声」中间视频（与可选音频）写成 `参.输出`。
///
/// # 容器 / 标签纪律（2026-10-18「PR 报压缩类型不支持」反馈修复）
///
/// ① **任何链的「无声」中间体都是 MKV**（直通 `.znov.mkv`；重编码与 DLSS `.zv.mkv`）——
///    目标为 mp4 时**必须真封装**，绝不能改名充数：把 .mkv 改名 .mp4 会产出
///    「内容 Matroska、名字 mp4」的假 mp4，Premiere 直接拒收（实测复现）。
/// ② 目标 mp4 且片子是 **HEVC** 时必须显式 `-tag:v hvc1`：ffmpeg 从 MKV 重封装
///    到 mp4 时默认写 `hev1`，Premiere / QuickTime / Apple 生态只认 `hvc1`。
///    ⚠️ H.264 **绝不能加**（ffmpeg 报 `Tag hvc1 incompatible with output codec id`）
///    ——所以这里的判定基于**实际流的编码探测**；`编码参数` 里的 hvc1 只对直写
///    mp4 的编码器生效，对 mkv 中间体是空操作，最终标签必须在这里补齐。
fn 混流封装(
    共享状态: &Arc<Mutex<Shared>>,
    ffmpeg: &str,
    参: &选项,
    视频: &Path,
    音频: Option<&Path>,
) -> Result<(), String> {
    let 目标mp4 = 参.容器().扩展名 == "mp4";
    let 要hvc1 = 目标mp4
        && crate::engine::decode::probe_source_video(ffmpeg, &视频.to_string_lossy())
            .编码
            .as_deref()
            == Some("hevc");

    let Some(音) = 音频 else {
        if 视频 == 参.输出 {
            return Ok(());
        }
        if 视频.extension() == 参.输出.extension() {
            // 容器一致：直接搬（老行为；内容与扩展名匹配，安全）
            if std::fs::rename(视频, &参.输出).is_err() {
                std::fs::copy(视频, &参.输出).map_err(|e| format!("搬运视频失败：{e}"))?;
            }
            return Ok(());
        }
        // 容器不一致（MKV 中间体 → MP4 目标）→ 真封装（单输入全复制 + 条件 hvc1）
        let mut a: Vec<String> = vec![
            "-i".into(),
            视频.to_string_lossy().into_owned(),
            "-c".into(),
            "copy".into(),
        ];
        a.extend(参.容器().附加.iter().map(|s| s.to_string()));
        if 要hvc1 {
            a.extend(["-tag:v", "hvc1"].map(String::from));
        }
        a.push(参.输出.to_string_lossy().into_owned());
        return 运行命令(ffmpeg, &a, 共享状态, 1);
    };
    if let Ok(mut g) = 共享状态.lock() {
        g.stage = crate::log_text::阶段_导出混流.into();
    }
    let mut a: Vec<String> = vec![
        "-i".into(),
        视频.to_string_lossy().into_owned(),
        "-i".into(),
        音.to_string_lossy().into_owned(),
        "-map".into(),
        "0:v:0".into(),
        "-map".into(),
        // `1:a`（音频文件的全部轨道）——多音轨保留（2026-10-15 用户定）；
        // 与剪接端的 `-map 0:a` 对应。
        "1:a".into(),
        // ★ 视频在编码那一步已经压完了、音频从头到尾没动过 —— 这里只做封装。
        // ⚠️ 结论 ③：**不加 `-shortest`**，否则尾帧会被音频长度吃掉。
        "-c".into(),
        "copy".into(),
    ];
    a.extend(参.容器().附加.iter().map(|s| s.to_string()));
    if 要hvc1 {
        a.extend(["-tag:v", "hvc1"].map(String::from));
    }
    a.push(参.输出.to_string_lossy().into_owned());
    运行命令(ffmpeg, &a, 共享状态, 1)
}

// ══════════════════════ 完整音频导出（2026-10-15 用户设计）══════════════════════

/// 源音频**不剪**，整条转成独立 MP3 文件（「音频处理方式 = 完整导出」）。
///
/// * 输出 = 成片**同目录、同主文件名、`.mp3` 扩展**；
/// * 多音轨取**第一条**（`0:a:0`）——「完整导出」没有剪辑语义，音轨扩展留后续；
/// * 引擎：找有 libmp3lame 的（一般是完整版；缺失时退回内置 mp3）；
/// * 质量 `-q:a 2`（LAME VBR 约 190kbps）——先固定；「格式可选、现在固定 mp3」
///   （用户定）——将来扩展格式表时再加参数；
/// * 源音频本身就是 mp3 时可优化为直接复制（暂未做——统一重编，代码简单）。
///
/// 这一步失败**不算导出失败**（视频已成功产出）——由 [`完整音频收尾`] 降级为日志。
fn 导出完整音频(共享状态: &Arc<Mutex<Shared>>, ffmpeg: &str, 参: &选项) -> Result<PathBuf, String> {
    let 档 = 音频格式表
        .get(参.音频导出格式)
        .unwrap_or(&音频格式表[0]);

    if let Some(编) = 档.编码 {
        // ── 显式格式：转码（引擎找有该编码器的，一般完整版）──
        let 引擎 = 寻找引擎(ffmpeg, |f| 判断编码器是否可用(f, 编)).ok_or_else(|| {
            format!("所有可用 ffmpeg 都没有「{}」编码器", 档.名称)
        })?;
        let 目标 = 参.输出.with_extension(档.扩展);
        转码音轨(共享状态, &引擎, 参, 编, &目标)?;
        return Ok(目标);
    }

    // ── 跟随原格式：复制优先，FLAC 兜底（无损 + PR 能用）──
    let 源编 = crate::engine::decode::probe_source_audio(ffmpeg, &参.视频);
    let (扩展, 可复制) = match 源编.as_deref() {
        Some("aac") | Some("alac") => ("m4a", true),
        Some("mp3") => ("mp3", true),
        Some("flac") => ("flac", true),
        Some(c) if c.starts_with("pcm") => ("wav", true),
        _ => ("flac", false), // opus/vorbis/ac3… → 自动转无损 FLAC
    };
    let 目标 = 参.输出.with_extension(扩展);

    if 可复制 {
        // 复制不挑编码器、只挑 muxer —— 直接用当前引擎试一把，失败再换/兜底。
        match 复制音轨(共享状态, ffmpeg, 参, &目标) {
            Ok(()) => {
                码::记日志(码::音频链快照, crate::log_text::拼装日志_完整音频复制(源编.as_deref().unwrap_or("?")));
                return Ok(目标);
            }
            Err(e) => {
                码::记日志(码::音频链降级, crate::log_text::拼装日志_完整音频复制回退(e));
            }
        }
    } else if let Some(c) = &源编 {
        码::记日志(码::音频链快照, crate::log_text::拼装日志_完整音频转flac(c));
    }

    // FLAC 兜底（无损、PR 能用）
    let 目标 = 参.输出.with_extension("flac");
    let 引擎 = 寻找引擎(ffmpeg, |f| 判断编码器是否可用(f, "flac"))
        .ok_or_else(|| "所有可用 ffmpeg 都没有 FLAC 编码器".to_string())?;
    转码音轨(共享状态, &引擎, 参, "flac", &目标)?;
    Ok(目标)
}

/// 音轨**复制**为独立文件（`-c:a copy`，不重编）——「跟随原格式」用。
///
/// ⚠️ 音频参数用 `-q:a`/`-c:a` 会与 copy 冲突——这里只有 copy。
/// aac（含 ADTS/ts 源）→ m4a 的 ADTS→ASC 转换由 mov muxer 自动处理（实测 ts 源 OK）。
fn 复制音轨(
    共享状态: &Arc<Mutex<Shared>>,
    ffmpeg: &str,
    参: &选项,
    目标: &Path,
) -> Result<(), String> {
    if let Ok(mut g) = 共享状态.lock() {
        g.stage = crate::log_text::阶段_导出完整音频.into();
    }
    运行命令(
        ffmpeg,
        &[
            "-i".into(),
            参.视频.clone(),
            "-map".into(),
            "0:a:0".into(),
            "-c:a".into(),
            "copy".into(),
            目标.to_string_lossy().into_owned(),
        ],
        共享状态,
        1,
    )
}

/// 音轨**转码**为独立文件（指定编码器；lossless 档加小参数）。
fn 转码音轨(
    共享状态: &Arc<Mutex<Shared>>,
    ffmpeg: &str,
    参: &选项,
    编: &str,
    目标: &Path,
) -> Result<(), String> {
    if let Ok(mut g) = 共享状态.lock() {
        g.stage = crate::log_text::阶段_导出完整音频.into();
    }
    let mut a: Vec<String> = vec![
        "-i".into(),
        参.视频.clone(),
        "-map".into(),
        "0:a:0".into(),
        "-c:a".into(),
        编.to_owned(),
    ];
    // 有损档给质量参数；无损档（flac/pcm）不设。
    match 编 {
        "libmp3lame" | "mp3" => a.extend(["-q:a", "2"].map(String::from)),
        "aac" => a.extend(["-b:a", "192k"].map(String::from)),
        _ => {}
    }
    a.push(目标.to_string_lossy().into_owned());
    运行命令(ffmpeg, &a, 共享状态, 1)
}

/// 完整导出模式的统一收尾（直通 / 重编码两条路径成功后都调）：导出 MP3 + 留日志。
/// 不满足条件（没开 / 源无音频）返回 None；失败降级为日志（不连坐视频）。
fn 收尾完整音频(
    共享状态: &Arc<Mutex<Shared>>,
    ffmpeg: &str,
    参: &选项,
    源有音频: bool,
) -> Option<PathBuf> {
    if !(参.要音频 && 参.音频完整导出 && 源有音频) {
        return None;
    }
    match 导出完整音频(共享状态, ffmpeg, 参) {
        Ok(p) => {
            码::记日志(码::音频链快照, crate::log_text::拼装日志_完整音频已导出(&p.to_string_lossy()));
            Some(p)
        }
        Err(e) => {
            码::记日志(码::音频链降级, crate::log_text::拼装日志_完整音频失败(e));
            None
        }
    }
}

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
    if r.直通 {
        format!("导出完成（关键帧直通；{指标}）：{输出路径}")
    } else {
        format!(
            "导出完成（视觉无损重编码 · {}；{指标}）：{输出路径}",
            r.实际编码器
        )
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

/// `ffmpeg -encoders` 实测编码器在不在。
fn 判断编码器是否可用(ffmpeg: &str, 名: &str) -> bool {
    static 记: std::sync::OnceLock<Mutex<std::collections::HashSet<String>>> =
        std::sync::OnceLock::new();
    let 缓存 = 记.get_or_init(|| Mutex::new(std::collections::HashSet::new()));
    // ⚠️ 缓存键必须带 ffmpeg 路径 —— 「ffmpeg 优先 mui」后同机可能有多个引擎
    //    （mui 有 nvenc 没 libx264；完整版有全套），按名字混存会互相污染。
    let 键 = format!("{ffmpeg}|{名}");
    if let Ok(g) = 缓存.lock() {
        if g.contains(&键) {
            return true;
        }
    }
    let out = Command::new(ffmpeg)
        .args(["-hide_banner", "-loglevel", "error", "-nostdin", "-encoders"])
        .output();
    let 有 = match out {
        Ok(o) => {
            let s = String::from_utf8_lossy(&o.stdout);
            // 行首是 ` V..... libx264   ...` / ` V..... h264_nvenc ...`
            s.lines().any(|l| {
                let l = l.trim();
                l.len() > 7 && (l.starts_with('V') || l.starts_with('A')) && {
                    let mut it = l.split_whitespace();
                    it.next();
                    it.next() == Some(名)
                }
            })
        }
        Err(_) => false,
    };
    if 有 {
        if let Ok(mut g) = 缓存.lock() {
            g.insert(键);
        }
    }
    有
}

/// 在「期望编码器 + 回退链」里选一个**真的存在**的编码器；
/// 若当前引擎全不可用 → 遍历其他候选 ffmpeg（完整版）换一把再试。
///
/// `(使用的 ffmpeg 路径, 选中的编码器名)`；全都不可用时维持原降级
/// (`libx264`)，让 ffmpeg 自己报「Unknown encoder」——错误信息是最清楚的。
fn 选编码器(ffmpeg: &str, 期望名: &'static str) -> (String, &'static str) {
    let 链: Vec<&'static str> = std::iter::once(期望名)
        .chain(取回退链(期望名).iter().copied())
        .collect();
    if let Some(n) = 链.iter().copied().find(|n| 判断编码器是否可用(ffmpeg, n)) {
        return (ffmpeg.to_string(), n);
    }
    // 当前引擎连回退链都全挂 → 换其他候选（ffmpeg_setup 的候选链：mui 优先序，
    // 完整版在后面）里第一个有货的。
    for c in crate::engine::ffmpeg_setup::收集候选("") {
        if c == "ffmpeg" || c == ffmpeg || !std::path::Path::new(&c).exists() {
            continue;
        }
        if let Some(n) = 链.iter().copied().find(|n| 判断编码器是否可用(&c, n)) {
            码::记日志(码::导出引擎切换, format!("所选编码器（{期望名}）当前引擎没有 —— 已切换引擎：{c}"));
            return (c, n);
        }
    }
    (ffmpeg.to_string(), "libx264")
}

/// 引擎是否具备「重编码 / 剪辑链」必需的滤镜：`setpts` / `fps` / `trim` /
/// `concat` / `atrim`。
///
/// 2026-10-17 实锤：mui（min 构建）**一个都没有**（`-filters` 清单里只有
/// aformat/format/scale 等分析链件）——滤镜脚本在它上面解析失败、报错极其
/// 误导（`No option name near 'PTS-STARTPTS'`）。导出链因此必须在开跑前
/// 升到完整版引擎（主流程 `导出一块` 入口处接线）。
/// 缓存键带 ffmpeg 路径（同机多引擎不串味），与 [`有直通能力`] 同款模式。
fn 有导出滤镜能力(ffmpeg: &str) -> bool {
    static 记: std::sync::OnceLock<Mutex<std::collections::HashMap<String, bool>>> =
        std::sync::OnceLock::new();
    let 缓存 = 记.get_or_init(|| Mutex::new(std::collections::HashMap::new()));
    if let Ok(g) = 缓存.lock() {
        if let Some(v) = g.get(ffmpeg) {
            return *v;
        }
    }
    // `-filters` 输出行第二列 = 名字（与 `有直通能力` 同解析口径）。
    let 清单 = match Command::new(ffmpeg)
        .args(["-hide_banner", "-loglevel", "error", "-nostdin", "-filters"])
        .output()
    {
        Ok(o) => String::from_utf8_lossy(&o.stdout).into_owned(),
        Err(_) => String::new(),
    };
    let 有词 = |目标: &str| {
        清单.lines().any(|l| {
            let mut it = l.split_whitespace();
            it.next();
            it.next() == Some(目标)
        })
    };
    let 有 = ["setpts", "fps", "trim", "concat", "atrim"]
        .iter()
        .all(|f| 有词(f));
    if let Ok(mut g) = 缓存.lock() {
        g.insert(ffmpeg.to_owned(), 有);
    }
    有
}

/// 引擎是否具备「直通链」所需的两件能力：`showinfo` 滤镜 + `concat` 解复用器。
///
/// * `showinfo` —— [`关键帧时刻`] 的关键帧核对（`-skip_frame nokey` + 解析输出）；
/// * `concat` —— [`直通导出`] 的片段拼接（`-f concat -c copy`）。
///
/// 「ffmpeg 优先 mui」后 mui（min 构建）**两者都缺** → 关键帧表恒空 → 直通与
/// 吸附静默失效（2026-10-15 B86 实锤：导出日志永远「没有全部落在关键帧上」）。
/// 缓存键带 ffmpeg 路径（同机多引擎不串味），与 [`编码器可用`] 同款模式。
fn 有直通能力(ffmpeg: &str) -> bool {
    static 记: std::sync::OnceLock<Mutex<std::collections::HashMap<String, bool>>> =
        std::sync::OnceLock::new();
    let 缓存 = 记.get_or_init(|| Mutex::new(std::collections::HashMap::new()));
    if let Ok(g) = 缓存.lock() {
        if let Some(v) = g.get(ffmpeg) {
            return *v;
        }
    }
    // 输出行格式：`-filters` → ` ... showinfo   V->V   ...`；`-demuxers` →
    // ` D  concat   ...` —— 都是「第二列 = 名字」。
    let 查 = |参数: &str, 目标: &str| -> bool {
        match Command::new(ffmpeg)
            .args(["-hide_banner", "-loglevel", "error", "-nostdin", 参数])
            .output()
        {
            Ok(o) => String::from_utf8_lossy(&o.stdout).lines().any(|l| {
                let mut it = l.split_whitespace();
                it.next();
                it.next() == Some(目标)
            }),
            Err(_) => false,
        }
    };
    let 有 = 查("-filters", "showinfo") && 查("-demuxers", "concat");
    if let Ok(mut g) = 缓存.lock() {
        g.insert(ffmpeg.to_owned(), 有);
    }
    有
}

/// DLSS **插帧链**的专用能力：`minterpolate`（光流插帧滤镜）。
///
/// mui（min 构建）**没有**编这个滤镜（B106 实测 `No such filter: 'minterpolate'`）
/// —— 开了插帧就沿候选链找完整版（与「直通引擎」同款机制；用户定案
/// 「开发中先用原版」）。
#[allow(dead_code)]
fn 有插帧能力(ffmpeg: &str) -> bool {
    static 记: std::sync::OnceLock<Mutex<std::collections::HashMap<String, bool>>> =
        std::sync::OnceLock::new();
    let 缓存 = 记.get_or_init(|| Mutex::new(std::collections::HashMap::new()));
    if let Ok(g) = 缓存.lock() {
        if let Some(v) = g.get(ffmpeg) {
            return *v;
        }
    }
    // `-filters` 输出行第二列 = 名字（与 `有直通能力` 同解析口径）。
    let 有 = match Command::new(ffmpeg)
        .args(["-hide_banner", "-loglevel", "error", "-nostdin", "-filters"])
        .output()
    {
        Ok(o) => String::from_utf8_lossy(&o.stdout).lines().any(|l| {
            let mut it = l.split_whitespace();
            it.next();
            it.next() == Some("minterpolate")
        }),
        Err(_) => false,
    };
    if let Ok(mut g) = 缓存.lock() {
        g.insert(ffmpeg.to_owned(), 有);
    }
    有
}

/// 在「当前引擎 + 候选链」（ffmpeg_setup，mui 优先序、完整版在后）里找第一个
/// 满足能力的引擎；返回 `None` = 全都没有。各能力探测自带缓存（同机多引擎不串味）。
fn 寻找引擎<F: Fn(&str) -> bool>(ffmpeg: &str, 会: F) -> Option<String> {
    if 会(ffmpeg) {
        return Some(ffmpeg.to_string());
    }
    for c in crate::engine::ffmpeg_setup::收集候选("") {
        if c == "ffmpeg" || c == ffmpeg || !std::path::Path::new(&c).exists() {
            continue;
        }
        if 会(&c) {
            return Some(c);
        }
    }
    None
}

/// 直通路径的专用引擎：找有直通能力（showinfo + concat）的。
/// 全都没有 → `None` = 跳过直通与吸附（走重编码，宁慢勿错）。
///
/// 直通与「编码器选择」是**两个独立的引擎决策**：直通全程 `-c copy` 不碰编码器
/// （GPU 编码 nvenc 会留在 mui，直通却要完整版），各走各的互不牵连。
fn 直通引擎(ffmpeg: &str) -> Option<String> {
    寻找引擎(ffmpeg, 有直通能力)
}

// ══════════════════════════ 关键帧无损直通 ══════════════════════════

/// 逐区间 `-c copy` 抽片段 → concat → 音频复制流剪接 → 混流。**全程零重编码。**
///
/// 1. 每区间一条 `-ss/-to -c copy -an`（**不带 `-avoid_negative_ts`** ——
///    加了它每段 PTS 都从 0 起，concat 反而对不齐；Python 版实测过）
/// 2. `-f concat -c copy` 拼视频
/// 3. 音频走 `剪音频`（**先试复制流**，不行才回退 AAC 重编），最后 `-c copy` 混流
///    （**不用 `-shortest`**，见模块头结论 ③）
///
/// 旧版这一步的音频是 `atrim + concat` → 恒定重编 AAC 192k；现在默认也走复制流，
/// 于是「关键帧直通」这条路径终于是**真正意义上的无损**（视频与音频都没动过）。
fn 直通导出(
    共享状态: &Arc<Mutex<Shared>>,
    ffmpeg: &str,
    参: &选项,
    目录: &Path,
    源有音频: bool,
    键: &[f32],
) -> Result<String, String> {
    let 暂 = 生成暂存名(&参.输出);

    // ① 逐区间抽视频
    let mut 片段: Vec<PathBuf> = Vec::new();
    for (i, (s, e)) in 参.区间.iter().enumerate() {
        if let Ok(mut g) = 共享状态.lock() {
            g.stage = crate::log_text::阶段_导出抽片段(i + 1, 参.区间.len());
            g.progress = i as f32 / 参.区间.len() as f32 * 0.5;
        }
        let p = 目录.join(format!("{}.zcp{:04}.mkv", 暂, i));
        let 期望帧 = e - s;
        let mut a: Vec<String> = vec![
            "-hide_banner".into(),
            "-loglevel".into(),
            "error".into(),
            "-nostdin".into(),
        ];
        // `-ss 0` 省略不写：0 不需要 seek，且部分容器（flv，无关键帧索引）的
        // 输入 seek 落点不可预测 —— 实测 `-ss 0` 会落到第二个关键帧、丢头部
        // 内容（见《flv直通丢帧调查-2026-10-15.md》）。
        //
        // > 0 时用**关键帧表的精确时刻**（而不是「帧号 / fps」换算）：帧号取整
        // 会让目标落在关键帧时刻之前一点点，BACKWARD seek 于是退到**前一个
        // 关键帧**、整段多出 1 个 GOP —— B94 实测期望 4445 帧、实际 4508 帧
        // （多 2.1s），而多出的视频头会与按秒剪的音频错位。加半帧余量保证
        // 「≤ 目标的最近关键帧」就是它自己（半帧远小于任何 GOP）。
        let 目标秒 = if *s > 0 {
            let 帧秒 = *s as f64 / 参.fps as f64;
            let 半帧 = 0.5 / 参.fps as f64;
            // ① 该起点对应的关键帧精确时刻（找不到就退回帧号换算）。
            let 容差 = 1.0 / 参.fps as f64 + 1e-6;
            let 键秒 = 键
                .iter()
                .map(|k| *k as f64)
                .find(|k| (*k - 帧秒).abs() <= 容差)
                .unwrap_or(帧秒);
            // ② seek 目标要**越过**关键帧时刻一段余量：
            //    容器「样本时间轴」与「理想 N/fps 时间轴」常有漂移（edit list、
            //    错乱的 composition offset、双倍帧间隔……）——B94 实测某素材从
            //    52s 起漂移超半帧、900s 处近 1 秒；目标不足时 BACKWARD seek 会
            //    退到**前一个关键帧**（整段多 1 个 GOP、与按秒剪的音频错位）。
            //    1.05s 余量实测覆盖 4s~900s 全部落点测试；但不能越过「下一个
            //    关键帧」（否则 seek 直接跳到它），用键表封顶。
            let 余量 = 1.05f64;
            let 下一键 = 键
                .iter()
                .map(|k| *k as f64)
                .filter(|k| *k > 键秒 + 0.001)
                .fold(f64::INFINITY, f64::min);
            let 上限 = (下一键 - 键秒 - 0.1).max(半帧);
            键秒 + 余量.min(上限)
        } else {
            0.0
        };
        if *s > 0 {
            a.push("-ss".into());
            a.push(format!("{目标秒:.6}"));
        }
        a.extend([
            "-to".into(),
            format!("{:.6}", *e as f64 / 参.fps as f64),
            "-i".into(),
            参.视频.clone(),
            "-c".into(),
            "copy".into(),
            "-an".into(),
            // ★ 数帧（校验用）：seek 落点漂移会让片段丢帧/多帧，帧数对不上
            //   `(e - s)` 就否决直通（调用方回退重编码）。
            "-progress".into(),
            "pipe:1".into(),
            p.to_string_lossy().into_owned(),
        ]);
        let 实际帧 = 跑_数帧(ffmpeg, &a, 共享状态, 期望帧)?;
        码::记日志(码::导出进度快照, format!(
                "抽片段 {}/{}：起 {:.4}s（帧 {s}）· 期望 {期望帧} 帧 · 实际 {实际帧} 帧",
                i + 1,
                参.区间.len(),
                目标秒,
            ));
        // 容差 ±4 帧：正常「边界抖动」（-ss/-to 取整、B 帧重排、时间戳错乱素材
        // 的停止边界）可达 3~4 帧；而「seek 落错关键帧」是整 GOP 级（≥30 帧）
        // 的差异——两者量级悬殊，±4 足以区分。
        if 实际帧.abs_diff(期望帧) > 4 {
            let _ = std::fs::remove_file(&p);
            return Err(format!(
                "抽片段 {} 帧数校验失败：期望 {期望帧}，实际 {实际帧}（seek 落点不可信）",
                i + 1
            ));
        }
        片段.push(p);
    }

    // ② concat 拼视频
    let 无声 = 目录.join(format!("{}.znov.mkv", 暂));
    let mut 行 = String::new();
    for p in &片段 {
        行.push_str(&format!("file '{}'\n", p.to_string_lossy().replace('\'', "'\\''")));
    }
    let 列表 = 目录.join(format!("{}.zcp.txt", 暂));
    std::fs::write(&列表, 行).map_err(|e| format!("写列表失败：{e}"))?;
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
    for p in &片段 {
        let _ = std::fs::remove_file(p);
    }
    let _ = std::fs::remove_file(&列表);
    r?;

    // 源无音频 / 完整导出模式（音频独立成文件）→ 视频无声直搬，跳过剪音频与混流。
    if !源有音频 || 参.音频完整导出 {
        let r = 混流封装(共享状态, ffmpeg, 参, &无声, None);
        let _ = std::fs::remove_file(&无声);
        r?;
        return Ok(if 源有音频 {
            "copy (视频复制 / 音频完整导出)".into()
        } else {
            "copy (无音频)".into()
        });
    }

    // ③ 音频：**复制流**剪接（不行才回退 AAC 重编）
    let (音频, 复制流) = 剪切音频(共享状态, ffmpeg, 参, 目录, &暂)?;

    // ④ 混流（不用 -shortest；两端都是 `-c copy`）
    let r = 混流封装(共享状态, ffmpeg, 参, &无声, Some(&音频));
    let _ = std::fs::remove_file(&无声);
    let _ = std::fs::remove_file(&音频);
    r?;
    Ok(if 复制流 {
        "copy (音视频全复制)".into()
    } else {
        "copy (视频复制 / 音频重编)".into()
    })
}

// ══════════════════════════ 从 Analysis 算保留区间 ══════════════════════════

/// 逐帧状态 → 保留区间（左闭右开）。
///
/// `FRAME_MANUAL_KEEP`（手动抢救）算保留；两种删除态算删。
/// 与 Python 版 `_kept_frame_ranges` 语义一致。
pub fn 保留区间(states: &[u8], frames: usize) -> Vec<(usize, usize)> {
    let mut v: Vec<(usize, usize)> = Vec::new();
    let mut i = 0usize;
    let n = frames.min(states.len());
    while i < n {
        let 删 = matches!(states[i], FRAME_AUTO_DEL | FRAME_MANUAL_DEL);
        if 删 {
            i += 1;
            continue;
        }
        let s = i;
        while i < n && !matches!(states[i], FRAME_AUTO_DEL | FRAME_MANUAL_DEL) {
            i += 1;
        }
        v.push((s, i));
    }
    v
}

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
    /// 都不再有码率档（"码率照抄源"的有损档已整体退役）。
    #[test]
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
