//! 分析模型喵 帧状态 段 配置 共享状态都在这（原 engine/mod.rs 的模型部分）
//!
//! 只放数据与纯规则；流程调度在 application/engine.rs。

pub use crate::domain::hud::HudState;

use crate::domain::classify;
use crate::infrastructure::{ffmpeg_setup, hw};

pub const FRAME_NORMAL: u8 = 0;
pub const FRAME_AUTO_DEL: u8 = 1;
pub const FRAME_MANUAL_DEL: u8 = 2;
pub const FRAME_MANUAL_KEEP: u8 = 3;

pub fn state_name(s: u8) -> &'static str {
    match s {
        FRAME_AUTO_DEL => 状态名_自动删除,
        FRAME_MANUAL_DEL => 状态名_手动作废,
        FRAME_MANUAL_KEEP => 状态名_手动抢救,
        _ => 状态名_正常,
    }
}

pub const PROC_W: usize = 400;
pub const PROC_H: usize = 225;

pub const PREV_W: usize = 640;
pub const PREV_H: usize = 360;
pub const PX: usize = PROC_W * PROC_H;

#[allow(dead_code)]
#[derive(Clone)]
pub struct Segment {
    pub index: usize,
    pub start: usize,
    pub end: usize,
    pub boundary_diff: f32,
    pub gradient: bool,
    pub keep_head: usize,
    pub keep_tail: usize,

    pub 类型: classify::段类型,
}

impl Segment {
    pub fn len(&self) -> usize {
        self.end.saturating_sub(self.start)
    }
}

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

#[derive(Clone, Default)]
pub struct Analysis {
    pub frames: usize,
    pub fps: f32,

    pub scores: Vec<f32>,
    pub diffs: Vec<f32>,

    pub hud: Vec<HudState>,
    pub states: Vec<u8>,
    pub segments: Vec<Segment>,

    pub 签名: Vec<u8>,
    pub source: String,
    pub elapsed_ms: f64,

    pub used_hud: bool,

    pub 实算: usize,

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

    pub fn certain_misdelete(&self) -> usize {
        crate::domain::classify::结构性误删(&self.diffs, &self.states, &self.segments, &self.签名)
    }
}

#[derive(Clone)]
pub struct PreviewFrame {
    pub w: usize,
    pub h: usize,

    pub rgb: Vec<u8>,

    pub seq: u64,

    pub frame: usize,
}

#[derive(Default)]
pub struct Shared {
    pub running: bool,
    pub progress: f32,
    pub stage: String,
    pub result: Option<Analysis>,
    pub preview: Option<PreviewFrame>,

    pub 日志行: Vec<String>,

    pub 日志序号: u64,
    pub tick: u64,

    pub 源编码: Option<String>,

    pub 源码率_kbps: Option<u32>,

    pub 并行中: bool,

    pub 并行进度: [f32; 4],

    pub 帧哈希表: Vec<u32>,

    pub 分析解码参数: Vec<String>,

    pub 分析引擎: Option<String>,

    pub 段进度: [f32; 8],
    pub 段数: usize,

    pub 总帧: usize,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum 跳帧判据 {
    定长,
    状态窗口,
}

#[derive(Clone)]
pub struct Cfg {

    pub freeze_diff: f32,

    pub hud_thresh: f32,

    pub min_seg: usize,

    pub keep_head: usize,
    pub keep_tail: usize,

    pub 删除无效暂停: bool,

    pub 跳跃暂停反向缓冲: bool,

    pub use_hud: bool,

    pub per_frame: bool,

    pub skip: usize,

    pub 跳帧判据: 跳帧判据,

    pub 跳帧子步长: usize,

    pub 冻结解码: hw::解码硬件,

    pub 冻结计算: hw::计算硬件,

    pub cpu线程: usize,

    pub 跳过去块滤波: bool,

    pub 流水线: bool,

    pub 合并链: bool,

    pub ncc硬件: usize,

    pub 工作池: usize,

    pub 分片段数: usize,

    /// true = 段数按 CPU 线程数自动算（分片段数 被忽略）；false = 用 分片段数
    pub 段数自动: bool,

    /// 线程超订系数：每段线程 = CPU线程 × 超订 / CPU段数。实测甜点 2.0，允许 1.0~2.0（0.1 步进）
    pub 超订: f64,

    pub gpu段数: usize,

    /// 显式指定 CPU 解码段数；None = 自动（总段数 − GPU 段数）
    pub cpu段数: Option<usize>,

    pub ffmpeg_mui: Option<String>,
}

impl Default for Cfg {
    fn default() -> Self {

        Self {
            freeze_diff: 0.05,
            hud_thresh: 0.85,
            min_seg: 3,
            keep_head: 4,
            keep_tail: 4,

            删除无效暂停: true,
            跳跃暂停反向缓冲: true,
            use_hud: true,
            per_frame: true,

            skip: 2,

            跳帧判据: 跳帧判据::状态窗口,

            跳帧子步长: 1,
            冻结解码: hw::解码硬件::CPU,
            冻结计算: hw::计算硬件::CPU,

            cpu线程: hw::默认线程(),

            跳过去块滤波: true,
            流水线: true,
            合并链: true,
            ncc硬件: 0,
            工作池: hw::默认池(),

            分片段数: 4,
            段数自动: true,
            超订: 2.0,
            gpu段数: 1,
            cpu段数: None,
            ffmpeg_mui: ffmpeg_setup::找一个能用的mui(),
        }
    }
}

pub const 状态名_正常: &str = "正常播放";

pub const 状态名_自动删除: &str = "拟删除";

pub const 状态名_手动作废: &str = "作废";

pub const 状态名_手动抢救: &str = "抢救";
