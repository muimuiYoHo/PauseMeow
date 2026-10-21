//! 导出参数表与纯映射（从 export.rs 拆出，2026-10-21）：硬件档/格式/容器/音频格式/
//! 编码效率/超分/插帧的枚举与表，以及编码器名与回退链。**无 IO，纯数据 + 纯函数。**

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

/// 编码**格式**档 —— 与硬件正交，随便搭。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum 编码格式 {
    跟随源,
    H264,
    H265,
}

pub const 编码格式表: [编码格式; 3] = [编码格式::跟随源, 编码格式::H264, 编码格式::H265];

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
pub(super) fn 取回退链(名: &str) -> &'static [&'static str] {
    match 名 {
        "hevc_nvenc" => &["libx265", "libx264"],
        "h264_nvenc" => &["libx264"],
        "libx265" => &["libx264"],
        _ => &[],
    }
}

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
