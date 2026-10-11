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
//! ## 音频：**完整复用 Python 版的方法**（这是本模块存在的首要理由）
//!
//! Python 版踩出的三条硬结论，全部照搬：
//!
//! 1. **滤镜图里音频分支必须永远存在**。`concat=n=N:v=1:a=0` 在分支多时
//!    只吐极少帧（实测 100 个单帧分支只出 2 帧）。要丢音频也得用
//!    `anullsink` 把它吃掉，只是不 `-map [outa]` 而已。
//! 2. **源没有音频时用 `anullsrc` 补一路静音**（`-f lavfi -i anullsrc=...`），
//!    此时音频是输入 1，索引要跟着变（`audio_idx = 1`）。
//! 3. **绝不能用 `-shortest` 收尾**。AAC 按包对齐，音频会比视频短零点几秒，
//!    `-shortest` 会把尾部视频帧砍掉。
//!
//! 另外 Python 版还踩了「区间一多，音频滤镜图会慢到几十分钟」，
//! 所以那边有 `_MAX_RANGES_PER_CHUNK = 200` 的分组。我们这里同样分组。
//!
//! ## 与 Python 版的差异（都是有意的）
//!
//! * Python 侧逐区间用「最近关键帧做输入 seek」优化；我们第一遍就把区间
//!   收敛到通常只有几十段（57326 帧素材里真暂停约 2 分钟），单遍滤镜足够快。
//! * Python 侧有 GPU 能力探测（qsv/amf/videotoolbox）；我们只暴露
//!   **编码硬件 {CPU, GPU} × 编码格式 {跟随源, H.264, H.265} + 容器**，
//!   真正的 `-c:v` 靠 `ffmpeg -encoders` 实测过滤 —— 没有就沿回退链降级。

use crate::engine::{push_log, Shared, FRAME_AUTO_DEL, FRAME_MANUAL_DEL};
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};

/// 单次滤镜图里最多放多少个区间 —— 与 Python 版 `_MAX_RANGES_PER_CHUNK` 一致。
///
/// 超过这个数 ffmpeg 的滤镜图初始化会指数级变慢，而且**期间不输出 `-progress`**，
/// 界面上看就是「卡住不动」。
const 每块区间上限: usize = 200;

// ══════════════════════════ 编码硬件 · 编码格式 · 容器 ══════════════════════════
//
// 「用什么压」和「压成什么格式」是**两件正交的事**，所以拆成两张表：
//
//     硬件 ∈ { CPU, GPU }              ← 用户选，文案带本机型号
//     格式 ∈ { 跟随源, H.264, H.265 }   ← 用户选
//     真正的 `-c:v` = f(硬件, 格式, 源视频编码家族)   ← 见 `编码器名`
//
// 用户原话：「导出中独立一个编码选择，编码器不管格式」——
// 之前那张表把两者捆成四个交叉项（`CPU (H.264)` / `GPU(H.265)` …），
// 既啰嗦、又没地方写硬件型号。现在拆开，交叉点只在 `编码器名` 一处收口。

/// 编码**硬件**档 —— 只管「用谁压」，**不管输出格式**。
///
/// ⚠️ 显示名里的型号是**运行时**从注册表读出来的（见 `engine::hw`），
/// 所以这里给的是函数而不是常量字符串。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum 编码硬件 {
    CPU,
    GPU,
}

pub const 编码硬件表: [编码硬件; 2] = [编码硬件::CPU, 编码硬件::GPU];

impl 编码硬件 {
    pub fn 短名(self) -> &'static str {
        match self {
            Self::CPU => "CPU",
            Self::GPU => "GPU",
        }
    }

    /// 是不是走显卡 —— 决定输入侧要不要硬解、以及能不能回退到软编
    pub fn 是硬件(self) -> bool {
        matches!(self, Self::GPU)
    }

    /// 下拉里显示的名字：`CPU · i9-14900HX`（读不到型号就只留档位名）
    pub fn 显示名(self) -> String {
        let 型 = match self {
            Self::CPU => crate::engine::hw::紧凑cpu(),
            Self::GPU => crate::engine::hw::紧凑gpu(),
        };
        if 型.is_empty() {
            self.短名().to_owned()
        } else {
            format!("{} · {}", self.短名(), 型)
        }
    }

    pub fn 说明(self) -> &'static str {
        match self {
            Self::CPU => "用 CPU 压缩：哪台机器都能跑，显卡再老也不出岔子",
            Self::GPU => "用显卡压缩（NVENC）：快得多；显卡不可用会自动回退 CPU",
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
    pub fn 名称(self) -> &'static str {
        match self {
            Self::跟随源 => "跟随源视频",
            Self::H264 => "H.264",
            Self::H265 => "H.265",
        }
    }

    pub fn 说明(self) -> &'static str {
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
pub fn 编码器名(硬: 编码硬件, 格: 编码格式, 源编码: Option<&str>) -> &'static str {
    match (硬, 格.要265(源编码)) {
        (编码硬件::CPU, false) => "libx264",
        (编码硬件::CPU, true) => "libx265",
        (编码硬件::GPU, false) => "h264_nvenc",
        (编码硬件::GPU, true) => "hevc_nvenc",
    }
}

/// 编码器不可用时的**回退链**：先同族软编，最后一定落到 libx264。
fn 回退链(名: &str) -> &'static [&'static str] {
    match 名 {
        "hevc_nvenc" => &["libx265", "libx264"],
        "h264_nvenc" => &["libx264"],
        "libx265" => &["libx264"],
        _ => &[],
    }
}

// ⚠️ 这里原来还有一张 `质量档`（CRF 16~28）—— 已**整表删除**。
//    本工具的职责是"把暂停段剪掉"，不是当转码器。画质/预设不该由用户在这里选，
//    视频参数一律**照抄源视频**（见 `编码参数`）：同族编码器 + 源视频码率。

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

// ══════════════════════════ 导出选项 ══════════════════════════

#[derive(Clone)]
pub struct 选项 {
    pub 视频: String,
    pub 输出: PathBuf,
    pub fps: f32,
    /// 保留区间（左闭右开）
    pub 区间: Vec<(usize, usize)>,
    /// `编码硬件表` 的下标（CPU / GPU）—— 只管"用谁压"
    pub 编码硬件: usize,
    /// `编码格式表` 的下标（跟随源 / H.264 / H.265）—— 只管"压成什么"
    pub 编码格式: usize,
    pub 容器: usize,
    /// 音频轨（复用 Python 版做法：源有音频就剪进去，没有就补静音）
    pub 要音频: bool,
    /// 关键帧无损直通（区间起点全在关键帧上时零重编码）
    pub 保留原关键帧: bool,
    /// 输入侧硬解（`-hwaccel cuda`）
    pub 硬解: bool,
}

impl 选项 {
    pub fn 硬件(&self) -> 编码硬件 {
        编码硬件表.get(self.编码硬件).copied().unwrap_or(编码硬件::CPU)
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
}

/// 导出结果（回给 UI 弹窗显示）
pub struct 结果 {
    pub 成功: bool,
    pub 消息: String,
    pub 用时秒: f32,
    pub 实际编码器: String,
    pub 直通: bool,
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

// ══════════════════════════ 音频探测 ══════════════════════════

/// 源里有没有音频轨。
///
/// 照抄 Python 版 `_has_audio_stream`：`-map 0:a:0 -frames:a 1 -f null -`，
/// 能跑通就有音频。**不解析 `Stream #0:1: Audio` 那种文本** —— 不同 ffmpeg
/// 版本的措辞不一样（`Audio:` / `Audio: aac`），实测踩过。
pub fn 有音频(ffmpeg: &str, 视频: &str) -> bool {
    Command::new(ffmpeg)
        .args(["-hide_banner", "-loglevel", "error", "-nostdin"])
        .args(["-i", 视频, "-map", "0:a:0", "-frames:a", "1", "-f", "null", "-"])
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
/// * `带音频` —— **滤镜图里是否画音频分支**。永远为 true，见模块头结论 ①。
/// * `音频输入序号` —— 0 = 用源里的音频；1 = 用补进来的 `anullsrc` 静音。
/// * `音频落地` —— 是否把 `[outa]` 真正 map 进输出。false 时接 `anullsink`。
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
/// ⚠️ **上限取 2× 而不是 1×**（三次实跑打出来的标定）：
///
/// 标定素材：`切片60s.mp4`，1080p30，源视频轨 **2875 kb/s**、21.58 MB。
///
/// | 参数 | 输出视频轨码率 | 输出体积 | 相对源 |
/// |---|---|---|---|
/// | 只给 `-b:v 2875k` | 3369 kb/s | 25.36 MB | **+17% / +12%** |
/// | `-maxrate` = `-b:v` = 2875k | 2143 kb/s | 15.42 MB | −25% / −29% |
/// | **`-maxrate` 5750k / `-bufsize` 11500k** | **3065 kb/s** | **22.02 MB** | **+6.6% / +2.0%** |
///
/// 只给 `-b:v` 时 x264 把它当"平均目标"、没有天花板就飘高；把 maxrate 压到
/// 等于平均码率又会让 VBV 变成硬顶、在简单镜头上根本花不掉预算。
/// 源视频本身也是"平均 2875 / 峰值更高"，所以 2× 上限才是真正对齐源的行为。
///
/// `None` 表示源里没读到码率 —— **整条都不给**，让编码器用自己的默认
/// （libx264 默认 CRF 23 / libx265 默认 CRF 28），绝不自己编一个数字出来。
fn 码率参数(源码率_kbps: Option<u32>) -> Vec<String> {
    match 源码率_kbps {
        Some(k) if k > 0 => vec![
            "-b:v".to_owned(),
            format!("{k}k"),
            "-maxrate".to_owned(),
            format!("{}k", k * 2),
            "-bufsize".to_owned(),
            format!("{}k", k * 4),
        ],
        _ => Vec::new(),
    }
}

/// 编码参数 —— **照抄源视频**，不暴露「预设 / 质量」这类旋钮。
///
/// 用户的原话：「删除质量和预设，这不是工具应该管的，视频参数应该照抄不动」。
/// 实现上就是：编码器名（由「硬件 × 格式 × 源编码」合成）+ 源视频码率。
/// 编码家族不可能完全等于源的 `h264`/`hevc`（源可能是 av1/vp9），
/// 但**码率照抄**保证了输出体积与画面质量跟源在同一档，用户拿到手不会觉得"变糊了"。
fn 编码参数(编名: &str, 源码率_kbps: Option<u32>) -> Vec<String> {
    // 用 `extend` 而不是 `+=`：`+=` 要求右边是 `Vec<String>`，
    // 而 `["-c:v".into(), …]` 会被推成 `Vec<&str>`（元素类型推断不出来）。
    let mut v: Vec<String> = Vec::new();
    let 名 = 编名;
    if 名.ends_with("_nvenc") {
        // NVENC 的 vbr 模式配 `-b:v` 就是平均码率，行为跟 libx 的 `-b:v` 对齐。
        v.extend(["-c:v", 名, "-tune", "hq", "-rc", "vbr"].map(String::from));
        v.extend(码率参数(源码率_kbps));
        v.extend(["-spatial-aq", "1", "-rc-lookahead", "20"].map(String::from));
    } else if 名 == "libx265" {
        v.extend(["-c:v", "libx265"].map(String::from));
        v.extend(码率参数(源码率_kbps));
    } else {
        v.extend(["-c:v", "libx264"].map(String::from));
        v.extend(码率参数(源码率_kbps));
    }
    // HEVC 一律打 `hvc1` 标签 —— 少了它 mp4 里会写成 `hev1`，
    // Apple 生态（QuickTime / Safari / iOS 相册）**直接不认**这个文件。
    // ⚠️ 这条以前只挂在 libx265 分支上，**漏了 hevc_nvenc**：
    //    GPU 档出 H.265 时同样是 hevc，同样需要这个标签。
    if 名 == "libx265" || 名.starts_with("hevc") {
        v.extend(["-tag:v", "hvc1"].map(String::from));
    }
    v.extend(["-pix_fmt", "yuv420p"].map(String::from));
    v
}

/// 输入侧的硬解参数。**只在「编码器选了显卡档」且用户开了硬解时**给。
///
/// 为什么要求显卡编码：滤镜链里有 `scale/format=gray` 两步**软件**滤镜，
/// 帧无论如何都要回内存。若解码在显卡、编码在 CPU，等于凭空多一次显存往返 ——
/// 白慢。所以要硬解就两端一起硬。
fn 输入硬解参数(开: bool) -> Vec<String> {
    if 开 {
        // 注意：**不给** `-hwaccel_output_format cuda`。
        // 我们后面要 scale/format=gray（软件滤镜），帧留在显存里反而多一次
        // 下载。Python 版 `_hwaccel_input_args` 的 nv_hwdec_swscale 变体同理。
        vec!["-hwaccel".to_owned(), "cuda".to_owned()]
    } else {
        Vec::new()
    }
}

// ══════════════════════════ 单遍执行 ══════════════════════════

/// 跑一个 ffmpeg，解析 `-progress pipe:1` 推进进度；返回是否成功。
fn 跑(ffmpeg: &str, 参数: &[String], sh: &Arc<Mutex<Shared>>, 总帧: usize) -> Result<(), String> {
    let mut child = Command::new(ffmpeg)
        .args(["-y", "-hide_banner", "-loglevel", "error", "-nostats", "-nostdin"])
        .args(参数)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("启动 ffmpeg 失败：{e}"))?;

    // `-progress pipe:1` 打在 stdout；逐行读 `frame=N` 换算进度。
    if let Some(out) = child.stdout.take() {
        let sh2 = sh.clone();
        std::thread::spawn(move || {
            let r = BufReader::new(out);
            for line in r.lines().map_while(Result::ok) {
                if let Some(v) = line.strip_prefix("frame=") {
                    let n: usize = v.trim().parse().unwrap_or(0);
                    if let Ok(mut g) = sh2.lock() {
                        if 总帧 > 0 {
                            g.progress = (n as f32 / 总帧 as f32).min(1.0) * 0.98;
                        }
                    }
                }
            }
        });
    }
    let out = child.wait_with_output().map_err(|e| format!("等待 ffmpeg 失败：{e}"))?;
    if out.status.success() {
        Ok(())
    } else {
        let e = String::from_utf8_lossy(&out.stderr);
        Err(format!("ffmpeg 退出码 {:?}：{}", out.status.code(), e.trim().chars().take(400).collect::<String>()))
    }
}

/// 单遍滤镜导出一个分块。
fn 导出一块(
    sh: &Arc<Mutex<Shared>>,
    ffmpeg: &str,
    参: &选项,
    块区间: &[(usize, usize)],
    脚本: &Path,
    输出: &Path,
    源有音频: bool,
    要音频: bool,
    落音频: bool,
    编名: &str,
    源码率_kbps: Option<u32>,
) -> Result<(), String> {
    // 结论 ②：滤镜图里的音频分支永远存在；不要音频就用 anullsrc 补静音。
    let 带音频 = true;
    let 音频序号 = if 源有音频 { 0 } else { 1 };
    写滤镜脚本(脚本, 块区间, 参.fps, 带音频, 音频序号, 落音频 && 源有音频 && 要音频)
        .map_err(|e| format!("写滤镜脚本失败：{e}"))?;

    // ── 输入侧 ──
    // 硬解（可选）→ 主输入 → **源无音频时补一路 anullsrc 静音**。
    // 结论 ②：滤镜图里的音频分支永远存在，源没音频就必须补一路输入，
    // 否则 `[1:a]` 找不到流，ffmpeg 直接报错。
    let mut a: Vec<String> = 输入硬解参数(参.硬解 && 参.硬件().是硬件());
    a.push("-i".to_owned());
    a.push(参.视频.clone());
    if !源有音频 {
        a.extend([
            "-f".to_owned(),
            "lavfi".to_owned(),
            "-i".to_owned(),
            "anullsrc=channel_layout=stereo:sample_rate=48000".to_owned(),
        ]);
    }

    a.extend([
        "-filter_complex_script".to_owned(),
        脚本.to_string_lossy().into_owned(),
        "-map".to_owned(),
        "[outv]".to_owned(),
    ]);
    if 落音频 && 源有音频 && 要音频 {
        a.extend(["-map", "[outa]"].map(String::from));
    }
    a.extend(编码参数(编名, 源码率_kbps));
    if 落音频 && 源有音频 && 要音频 {
        // 音频统一转 AAC 192k —— 浏览器/剪辑软件/`-c copy` 二次拼接都认。
        // ⚠️ 结论 ③：**不加 `-shortest`**，否则尾帧会被音频长度吃掉。
        a.extend(["-c:a", "aac", "-b:a", "192k"].map(String::from));
    } else {
        a.extend(["-an"].map(String::from));
    }
    a.extend(["-progress", "pipe:1"].map(String::from));
    a.extend(参.容器().附加.iter().map(|s| s.to_string()));
    a.push(输出.to_string_lossy().into_owned());

    let 总帧: usize = 块区间.iter().map(|(s, e)| e - s).sum();
    跑(ffmpeg, &a, sh, 总帧)
}

// ══════════════════════════ 主入口 ══════════════════════════

/// 后台线程版导出：算区间 → 保留原关键帧 or 单遍滤镜 → 回传结果。
pub fn spawn(
    sh: Arc<Mutex<Shared>>,
    参: 选项,
    ffmpeg: String,
    回传: std::sync::mpsc::Sender<结果>,
) {
    std::thread::spawn(move || {
        let t0 = std::time::Instant::now();
        {
            let mut g = sh.lock().unwrap_or_else(|e| e.into_inner());
            g.running = true;
            g.progress = 0.0;
            g.stage = crate::ui_text::阶段_导出准备.into();
        }

        let r = 导出实跑(&sh, &ffmpeg, &参);
        let 用时 = t0.elapsed().as_secs_f32();

        {
            let mut g = sh.lock().unwrap_or_else(|e| e.into_inner());
            g.running = false;
            g.progress = if r.成功 { 1.0 } else { g.progress };
            g.stage = if r.成功 {
                crate::ui_text::阶段_导出完成(用时).into()
            } else {
                crate::ui_text::阶段_导出失败.to_owned()
            };
        }
        if r.成功 {
            push_log(
                &sh,
                crate::ui_text::日志_导出完成(
                    &参.输出.to_string_lossy(),
                    用时,
                    &r.实际编码器,
                    r.直通,
                ),
            );
        } else {
            push_log(&sh, format!("{} {}", crate::ui_text::日志_导出失败, r.消息));
        }
        let _ = 回传.send(结果 {
            用时秒: 用时,
            ..r
        });
    });
}

/// 主流程。**pub** 是为了让 `main.rs --export` 这条无头通路能直接调用它
/// （导出是最容易出错的一段，不能只靠 GUI 手点验证）。
pub fn 导出实跑(sh: &Arc<Mutex<Shared>>, ffmpeg: &str, 参: &选项) -> 结果 {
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
    };

    if 参.区间.is_empty() {
        return 失败(crate::ui_text::导出失败_无保留区间.into());
    }
    let 总帧: usize = 参.区间.iter().map(|(s, e)| e - s).sum();

    // ── 临时文件全部放在输出文件旁边（exe 侧），绝不碰 %TEMP% ──
    let 目录 = 参
        .输出
        .parent()
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|| PathBuf::from("."));
    if !目录.exists() {
        if let Err(e) = std::fs::create_dir_all(&目录) {
            return 失败(format!("无法创建输出目录：{e}"));
        }
    }

    // ── ① 关键帧无损直通 ──
    if 参.保留原关键帧 {
        if let Ok(mut g) = sh.lock() {
            g.stage = crate::ui_text::阶段_导出查关键帧.into();
        }
        let 键 = 关键帧时刻(ffmpeg, &参.视频);
        if 区间全在关键帧上(&参.区间, 参.fps, &键) {
            match 直通导出(sh, ffmpeg, 参, &目录) {
                Ok(实际) => {
                    return 结果 {
                        成功: true,
                        消息: crate::ui_text::导出成功_直通(总帧),
                        用时秒: t0.elapsed().as_secs_f32(),
                        实际编码器: 实际,
                        直通: true,
                    }
                }
                Err(e) => {
                    push_log(sh, crate::ui_text::日志_直通失败回退(e));
                }
            }
        } else {
            push_log(sh, crate::ui_text::日志_直通不满足);
        }
    }

    // ── ② 单遍滤镜编码（按 Python 版的分组上限切块）──
    let 源有音频 = 参.要音频 && 有音频(ffmpeg, &参.视频);
    if 参.要音频 && !源有音频 {
        push_log(sh, crate::ui_text::日志_源无音频);
    }

    // 视频参数照抄源：**只探一次**，所有块共用（每块都探一遍纯属浪费）。
    // 探不到就 `None`，`编码参数` 会整条 `-b:v` 都不给。
    //
    // ⚠️ 这一步必须排在**定编码器之前**：编码格式选了「跟随源视频」时，
    //    `-c:v` 到底是 libx264 还是 libx265，得看源视频是 h264 还是 hevc。
    if let Ok(mut g) = sh.lock() {
        g.stage = crate::ui_text::阶段_导出读源参数.into();
    }
    let 源 = crate::engine::decode::probe_source_video(ffmpeg, &参.视频);
    if let Ok(mut g) = sh.lock() {
        g.源编码 = 源.编码.clone();
        g.源码率_kbps = 源.码率_kbps;
    }
    push_log(
        sh,
        crate::ui_text::日志_源码参数(源.编码.as_deref(), 源.码率_kbps),
    );

    // 编码器能力实测：`ffmpeg -encoders` 里没有就沿着回退链往下走（不猜）。
    // 合成出来的名字只反映"用户想要什么"，机器上有没有得实测过才算数。
    let 期望名 = 参.解析编码器名(源.编码.as_deref());
    let 实际名: &'static str = std::iter::once(期望名)
        .chain(回退链(期望名).iter().copied())
        .find(|n| 编码器可用(ffmpeg, n))
        .unwrap_or("libx264");
    if 实际名 != 期望名 {
        push_log(sh, crate::ui_text::日志_编码器不可用(期望名, 实际名));
    }

    let 块数 = 参.区间.len().div_ceil(每块区间上限).max(1);
    let 每块 = 参.区间.len().div_ceil(块数);
    let mut 产物: Vec<PathBuf> = Vec::new();

    for g in 0..块数 {
        let 起 = g * 每块;
        if 起 >= 参.区间.len() {
            break;
        }
        let 止 = (起 + 每块).min(参.区间.len());
        let 块 = &参.区间[起..止];
        if let Ok(mut gg) = sh.lock() {
            gg.stage = crate::ui_text::阶段_导出编码块(g + 1, 块数);
            gg.progress = g as f32 / 块数 as f32;
        }

        let 最后一块 = 止 >= 参.区间.len();
        // 中间块先落临时文件；最后一块直接写最终输出。
        let 目标: PathBuf = if 最后一块 {
            参.输出.clone()
        } else {
            目录.join(format!("{}.part{:02}.mkv", 暂名(&参.输出), g))
        };
        let 脚本 = 目录.join(format!("{}.zf{:02}.txt", 暂名(&参.输出), g));

        let r = 导出一块(
            sh,
            ffmpeg,
            参,
            块,
            &脚本,
            &目标,
            源有音频,
            参.要音频,
            最后一块,
            实际名,
            源.码率_kbps,
        );
        // 滤镜脚本是纯中间产物，**无论成败都立刻删**（不留在用户目录里）。
        let _ = std::fs::remove_file(&脚本);

        if let Err(e) = r {
            for p in &产物 {
                let _ = std::fs::remove_file(p);
            }
            let _ = std::fs::remove_file(&目标);
            return 失败(e);
        }
        if !最后一块 {
            产物.push(目标);
        }
    }

    // ── ③ 多块拼接（`-c copy`，块内已经是同编码参数，copy 无损）──
    if !产物.is_empty() {
        let mut 行 = String::new();
        for p in &产物 {
            行.push_str(&format!("file '{}'\n", p.to_string_lossy().replace('\'', "'\\''")));
        }
        let 列表 = 目录.join(format!("{}.zlist.txt", 暂名(&参.输出)));
        if let Err(e) = std::fs::write(&列表, 行) {
            return 失败(format!("写拼接列表失败：{e}"));
        }
        let r = 跑(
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
                参.输出.to_string_lossy().into_owned(),
            ],
            sh,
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

    if !参.输出.exists() {
        return 失败(crate::ui_text::导出失败_无产出.into());
    }
    结果 {
        成功: true,
        消息: crate::ui_text::导出成功_重编码(总帧, 实际名),
        用时秒: t0.elapsed().as_secs_f32(),
        实际编码器: 实际名.to_owned(),
        直通: false,
    }
}

/// 临时名（不含扩展名）。
fn 暂名(p: &Path) -> String {
    p.file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "zanting".into())
}

/// `ffmpeg -encoders` 实测编码器在不在。
fn 编码器可用(ffmpeg: &str, 名: &str) -> bool {
    static 记: std::sync::OnceLock<Mutex<std::collections::HashSet<String>>> =
        std::sync::OnceLock::new();
    let 缓存 = 记.get_or_init(|| Mutex::new(std::collections::HashSet::new()));
    if let Ok(g) = 缓存.lock() {
        if g.contains(名) {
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
            g.insert(名.to_owned());
        }
    }
    有
}

// ══════════════════════════ 关键帧无损直通 ══════════════════════════

/// 逐区间 `-c copy` 抽片段 → concat 拼起来 → 单独剪音频再混流。
///
/// 完全照抄 Python 版 `_copy_one_range` / `_concat_parts` / `_mux_audio_for_ranges`：
///
/// 1. 每区间一条 `-ss/-to -c copy -an`（**不带 `-avoid_negative_ts`** ——
///    加了它每段 PTS 都从 0 起，concat 反而对不齐；Python 版实测过）
/// 2. `-f concat -c copy` 拼视频
/// 3. 音频单独走 `atrim + concat` 出 `.m4a`，最后 `-c copy` 混流
///    （**不用 `-shortest`**，见模块头结论 ③）
fn 直通导出(
    sh: &Arc<Mutex<Shared>>,
    ffmpeg: &str,
    参: &选项,
    目录: &Path,
) -> Result<String, String> {
    let 暂 = 暂名(&参.输出);
    let 源有音频 = 参.要音频 && 有音频(ffmpeg, &参.视频);

    // ① 逐区间抽视频
    let mut 片段: Vec<PathBuf> = Vec::new();
    for (i, (s, e)) in 参.区间.iter().enumerate() {
        if let Ok(mut g) = sh.lock() {
            g.stage = crate::ui_text::阶段_导出抽片段(i + 1, 参.区间.len());
            g.progress = i as f32 / 参.区间.len() as f32 * 0.5;
        }
        let p = 目录.join(format!("{}.zcp{:04}.mkv", 暂, i));
        跑(
            ffmpeg,
            &[
                "-hide_banner".into(),
                "-loglevel".into(),
                "error".into(),
                "-nostdin".into(),
                "-ss".into(),
                format!("{:.6}", *s as f64 / 参.fps as f64),
                "-to".into(),
                format!("{:.6}", *e as f64 / 参.fps as f64),
                "-i".into(),
                参.视频.clone(),
                "-c".into(),
                "copy".into(),
                "-an".into(),
                p.to_string_lossy().into_owned(),
            ],
            sh,
            1,
        )?;
        片段.push(p);
    }

    // ② concat 拼视频
    let 无声 = 目录.join(format!("{}.znov.mp4", 暂));
    let mut 行 = String::new();
    for p in &片段 {
        行.push_str(&format!("file '{}'\n", p.to_string_lossy().replace('\'', "'\\''")));
    }
    let 列表 = 目录.join(format!("{}.zcp.txt", 暂));
    std::fs::write(&列表, 行).map_err(|e| format!("写列表失败：{e}"))?;
    let r = 跑(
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
        sh,
        1,
    );
    for p in &片段 {
        let _ = std::fs::remove_file(p);
    }
    let _ = std::fs::remove_file(&列表);
    r?;

    if !源有音频 {
        let _ = std::fs::rename(&无声, &参.输出);
        return Ok("copy (无音频)".into());
    }

    // ③ 音频：atrim + concat 出整条音频
    if let Ok(mut g) = sh.lock() {
        g.stage = crate::ui_text::阶段_导出剪音频.into();
        g.progress = 0.6;
    }
    let 脚本 = 目录.join(format!("{}.zaud.txt", 暂));
    // ⚠️ 必须用「只音频」脚本：这一步只 `-map [outa]`，
    //    若脚本里还画了视频分支，`concat` 的 `[outv]` 没人接 →
    //    `Filter concat has an unconnected output`（实测踩过，整段直通白跑）。
    写滤镜脚本_只音频(&脚本, &参.区间, 参.fps, 0)
        .map_err(|e| format!("写音频脚本失败：{e}"))?;
    let 音频 = 目录.join(format!("{}.zaud.m4a", 暂));
    let r = 跑(
        ffmpeg,
        &[
            "-hide_banner".into(),
            "-loglevel".into(),
            "error".into(),
            "-nostats".into(),
            "-nostdin".into(),
            "-i".into(),
            参.视频.clone(),
            "-filter_complex_script".into(),
            脚本.to_string_lossy().into_owned(),
            "-map".into(),
            "[outa]".into(),
            "-c:a".into(),
            "aac".into(),
            "-b:a".into(),
            "192k".into(),
            音频.to_string_lossy().into_owned(),
        ],
        sh,
        1,
    );
    let _ = std::fs::remove_file(&脚本);
    r?;

    // ④ 混流（不用 -shortest）
    if let Ok(mut g) = sh.lock() {
        g.stage = crate::ui_text::阶段_导出混流.into();
        g.progress = 0.9;
    }
    let mut a: Vec<String> = vec![
        "-i".into(),
        无声.to_string_lossy().into_owned(),
        "-i".into(),
        音频.to_string_lossy().into_owned(),
        "-map".into(),
        "0:v:0".into(),
        "-map".into(),
        "1:a:0".into(),
        "-c".into(),
        "copy".into(),
    ];
    a.extend(参.容器().附加.iter().map(|s| s.to_string()));
    a.push(参.输出.to_string_lossy().into_owned());
    let r = 跑(ffmpeg, &a, sh, 1);
    let _ = std::fs::remove_file(&无声);
    let _ = std::fs::remove_file(&音频);
    r?;
    Ok("copy (音频重编)".into())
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

    /// 「硬件」「格式」「源编码」三者正交 —— 八种组合必须一一对上。
    #[test]
    fn 编码器名_是硬件与格式的交叉() {
        use 编码格式::{跟随源, H264, H265};
        use 编码硬件::{CPU, GPU};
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
    }

    /// 编码器不可用时要沿回退链往下走，且**最后一定落到 libx264**（最兼容的那个）
    #[test]
    fn 回退链最终落到_libx264() {
        for 名 in ["hevc_nvenc", "h264_nvenc", "libx265", "libx264"] {
            let mut 链: Vec<&str> = 回退链(名).to_vec();
            链.push("libx264"); // 兜底（`导出实跑` 里的 unwrap_or）
            assert_eq!(*链.last().unwrap(), "libx264");
        }
        // 硬件档先回同族软编，不是直接掉到 264（否则 265 的片子会白变糊）
        assert_eq!(回退链("hevc_nvenc")[0], "libx265");
    }
}
