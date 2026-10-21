//! 导出参数表喵 格式 硬件 容器都在这

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum 导出硬件 {
    CPU,
    GPU,
    CUDA,
    DLSS,
}

pub const 导出硬件表: [导出硬件; 4] =
    [导出硬件::CPU, 导出硬件::GPU, 导出硬件::CUDA, 导出硬件::DLSS];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum 编码格式 {
    跟随源,
    H264,
    H265,
}

pub const 编码格式表: [编码格式; 3] = [编码格式::跟随源, 编码格式::H264, 编码格式::H265];

pub fn 编码器名(硬: 导出硬件, 格: 编码格式, 源编码: Option<&str>) -> &'static str {
    match (硬, 格.要265(源编码)) {
        (导出硬件::CPU, false) => "libx264",
        (导出硬件::CPU, true) => "libx265",
        (导出硬件::GPU | 导出硬件::CUDA | 导出硬件::DLSS, false) => "h264_nvenc",
        (导出硬件::GPU | 导出硬件::CUDA | 导出硬件::DLSS, true) => "hevc_nvenc",
    }
}

pub(super) fn 取回退链(名: &str) -> &'static [&'static str] {
    match 名 {
        "hevc_nvenc" => &["libx265", "libx264"],
        "h264_nvenc" => &["libx264"],
        "libx265" => &["libx264"],
        _ => &[],
    }
}

#[derive(Clone, Copy)]
pub struct 容器项 {
    pub 名称: &'static str,
    pub 扩展名: &'static str,
    pub 说明: &'static str,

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

pub struct 音频格式项 {
    pub 名称: &'static str,

    pub 扩展: &'static str,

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

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum 编码效率 {

    #[default]
    关键帧直通,

    视觉无损,
}

pub const 编码效率表: [编码效率; 2] = [编码效率::关键帧直通, 编码效率::视觉无损];

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum 超分倍数 {
    #[default]
    X2,
    DLAA,
    X4,
    X8,
}

pub const 超分倍数表: [超分倍数; 4] = [
    超分倍数::DLAA,
    超分倍数::X2,
    超分倍数::X4,
    超分倍数::X8,
];

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum 插帧 {
    #[default]
    X1,
    X2,
    X4,
}

pub const 插帧表: [插帧; 3] = [插帧::X1, 插帧::X2, 插帧::X4];
