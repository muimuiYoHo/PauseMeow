//! 引擎入口喵 分析流程和分段调度在这

pub mod audio;
pub mod classify;
pub mod decode;
pub mod dlss;
pub mod export;
pub mod ffmpeg_setup;
pub mod hud;
pub mod hw;
pub mod preview;

use crate::log_codes as 码;

use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Instant;

pub use hud::HudState;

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
        crate::engine::classify::结构性误删(&self.diffs, &self.states, &self.segments, &self.签名)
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

pub fn 安装日志显示端(共享状态: &Arc<Mutex<Shared>>) {

    const 日志面板行数上限: usize = 300;

    let 共享状态 = Arc::clone(共享状态);
    crate::log::安装日志显示端(move |日志文本| {
        let Ok(mut 状态) = 共享状态.try_lock() else {
            return;
        };
        状态.日志序号 += 1;
        let 面板行号 = 状态.日志序号;
        状态.日志行.push(format!("[{面板行号}] {日志文本}"));
        let 超出条数 = 状态.日志行.len().saturating_sub(日志面板行数上限);
        if 超出条数 > 0 {
            状态.日志行.drain(0..超出条数);
        }
    });
    码::记日志(码::日志面板已挂载, "");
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

    pub gpu段数: usize,

    pub ffmpeg_mui: Option<String>,

    pub gpu中后段: bool,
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
            gpu段数: 1,
            ffmpeg_mui: ffmpeg_setup::找一个能用的mui(),
            gpu中后段: true,
        }
    }
}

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

#[allow(clippy::too_many_arguments)]
fn 跑段版(
    共享状态: &Arc<Mutex<Shared>>,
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

    let 段数预 = 分片段数
        .clamp(2, 8)
        .min((总帧 / (周期 * 8).max(1)).max(1));
    if 段数预 < 2 {
        return false;
    }

    let gpu段数预 = if ffmpeg_mui.is_some() { gpu段数.min(段数预) } else { 0 };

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

    let gpu段数实 = if ffmpeg_mui.is_some() { gpu段数.min(段数) } else { 0 };
    let cpu段数 = 段数.saturating_sub(gpu段数实).max(1);
    let 每段线程 = (cpu线程 * 2 / cpu段数).max(2);
    let 每段池 = (每段线程 / 2).clamp(2, 4);
    let 前缀基准 = (15 + 周期).max(16);
    let 尾窗 = 2 * 周期 + 2;

    let 锚们: Vec<Arc<decode::锚通道>> =
        (0..段数 - 1).map(|_| Arc::new(decode::锚通道::new())).collect();

    let 合并vf = decode::vf_合并();
    let 结果们 = Mutex::new(Vec::<(usize, Result<decode::段扫描产物, String>)>::new());
    let 起 = Instant::now();

    if let Ok(mut g) = 共享状态.lock() {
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

            let 前缀 = 前缀基准.min(段起点.saturating_sub(1));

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
                码::记日志(码::段版GPU行, format!("段版：段{}（S={}）使用 GPU 链（canvasgrab）", idx + 1, 段起点));
            }
            let 取帧数 = if 段起点 == 0 {
                段长 + 尾窗
            } else {
                前缀 + 段长 + 尾窗 + 4
            };
            let 结果们 = &结果们;
            let 共享状态 = 共享状态;
            let video = video;
            let 跳帧 = 跳帧;
            s.spawn(move || {
                let mut 产物 = decode::段扫描产物::default();
                let 果 = decode::scan_合并_段(
                    共享状态, 段ffmpeg, video, 段vf, 段起点, 段长, 下一段起点,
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

    if let Ok(mut g) = 共享状态.lock() {
        g.段数 = 0;
    }

    let mut 结果们 = 结果们.into_inner().unwrap_or_else(|e| e.into_inner());
    结果们.sort_by_key(|(i, _)| *i);
    if 结果们.len() != 段数 {
        码::记日志(码::段版缺段, format!("段版：只收到 {}/{} 段结果（回退单管道）", 结果们.len(), 段数));
        return false;
    }
    let mut 有败 = false;
    for (idx, 果) in &结果们 {
        match 果 {
            Ok(产) => 码::记日志(码::段版确认行, format!(
                    "段版：段{} S={} 产出 {} 帧 · 对齐 起点={} 相位={} 首帧={} ✓",
                    idx + 1,
                    界[*idx],
                    产.差.len(),
                    产.对齐.起点,
                    产.对齐.相位,
                    产.对齐.首帧
                ), ),
            Err(e) => {
                码::记日志(码::段版段失败, format!("段版：段{} 失败——{}（回退单管道）", idx + 1, e));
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
    码::记日志(码::段版拼接行, format!(
            "段版：{} 段拼接 · {} 帧（采样 {}）· 每段 {} 线程 / NCC 池 {} · 用时 {:.1}s",
            段数,
            总产出,
            实采样,
            每段线程,
            每段池,
            起.elapsed().as_secs_f32()
        ), );

    let n = 段数 as f64;
    码::记日志(码::段版细分行, format!(
            "段版细分（每段均值 · {} 段并行）：读帧(等解码+管道) {:.2}s · 本地计算 {:.2}s · 收尾(对齐+重放+切片) {:.2}s",
            段数,
            读帧和 / n,
            本地和 / n,
            收尾和 / n
        ), );
    true
}

pub fn spawn_real(共享状态: Arc<Mutex<Shared>>, video: String, ffmpeg: String, fps: f32, cfg: Cfg) {

    if let Ok(mut g) = 共享状态.lock() {
        g.帧哈希表.clear();
        g.分析解码参数.clear();
        g.分析引擎 = Some(ffmpeg.clone());
    }
    thread::spawn(move || {
        {
            let mut g = 共享状态.lock().unwrap_or_else(|e| e.into_inner());
            g.running = true;
            g.progress = 0.0;
            g.stage = crate::log_text::阶段_探测视频.into();
            g.result = None;
        }
        码::记日志(码::分析开始, format!("{video}"));
        let t0 = Instant::now();
        let 探测 = decode::probe_帧数率(&ffmpeg, &video);

        let mut cfg = cfg;
        let 真fps = 探测.as_ref().map(|(_, f)| *f).filter(|f| *f > 1.0);
        if let Some(f) = 真fps {
            if (f - fps).abs() > 0.01 {

            }
        }
        let fps = 真fps.unwrap_or(fps);
        let total = 探测.map(|(n, _)| n);
        if let Some(n) = total {

            码::记日志(码::分析帧数, crate::log_text::拼装日志_探测帧数(n, t0.elapsed().as_secs_f64() * 1000.0), );
        }
        if let Ok(mut g) = 共享状态.lock() {
            g.总帧 = total.unwrap_or(0);

            g.stage = crate::log_text::阶段_准备分析.into();
        }

        if cfg.gpu段数 > 0 && cfg.ffmpeg_mui.is_some() {
            let 位深 = decode::probe_source_video(&ffmpeg, &video).位深;
            if 位深 > 8 {
                cfg.gpu段数 = 0;
                码::记日志(码::GPU混合高位深, "");
            }
        }

        let 硬件方案 = hw::解析方案(cfg.冻结解码, cfg.冻结计算, &ffmpeg, &video);
        码::记日志(码::分析硬件, crate::log_text::拼装日志_分析硬件(
                硬件方案.实际解码.取短名(),
                硬件方案.实际计算.取短名(),
                硬件方案.备注.as_deref().unwrap_or(""),
            ), );

        let 混合启用 = cfg.gpu段数 > 0 && cfg.ffmpeg_mui.is_some();
        let 有效跳过去块滤波 = cfg.跳过去块滤波 && !混合启用;
        if cfg.gpu段数 > 0 && cfg.ffmpeg_mui.is_none() {
            码::记日志(码::GPU混合缺MUI, "");
        }

        let (mut 参数1, mut 参数2): (Vec<String>, Vec<String>) =
            (硬件方案.参数.clone(), Vec::new());

        if cfg.cpu线程 > 0 {
            let t = vec!["-threads".to_owned(), cfg.cpu线程.to_string()];
            if 参数1.is_empty() {
                参数1.extend(t.clone());
            }
            if 参数2.is_empty() {
                参数2.extend(t);
            }
        }
        let 并行 = false;

        let 帧差滤镜 = 硬件方案.滤镜.clone();
        let 线程文案 = if cfg.cpu线程 == 0 {
            "auto".to_owned()
        } else {
            cfg.cpu线程.to_string()
        };
        let 线程说明 = if 线程文案 == "auto" {
            "CPU 线程：交给 ffmpeg 自己定".to_owned()
        } else {
            format!("CPU 线程：{线程文案}")
        };
        码::记日志(码::分析CPU线程, 线程说明);

        let 跳帧 = decode::跳帧参 {
            窗口: cfg.skip,
            判据: cfg.跳帧判据,
            子步长: cfg.跳帧子步长,
            冻结阈值: cfg.freeze_diff,
        };
        let 跳帧判据文案 = match cfg.跳帧判据 {
            crate::engine::跳帧判据::状态窗口 => "帧状态",
            crate::engine::跳帧判据::定长 => "定长",
        };
        let 跳帧说明 = if cfg.skip == 0 {
            format!("跳帧：{跳帧判据文案} · 窗口 0（逐帧全算）")
        } else {
            format!(
                "跳帧：{跳帧判据文案} · 窗口 {}（每 {} 帧采一帧）· 窗口内抽样步长 {}",
                cfg.skip,
                cfg.skip + 1,
                cfg.跳帧子步长.max(1)
            )
        };
        码::记日志(码::分析跳帧策略, 跳帧说明);

        let ncc档 = crate::engine::hud::计算硬件::表
            .get(cfg.ncc硬件)
            .copied()
            .unwrap_or(crate::engine::hud::计算硬件::Cpu);
        if !ncc档.判断是否就绪() {

            码::记日志(码::分析链降级, crate::log_text::拼装日志_NCC硬件(ncc档.取短名(), false));
        }

        if 有效跳过去块滤波 {
            参数1.insert(0, "-skip_loop_filter".into());
            参数1.insert(1, "all".into());
            参数2.insert(0, "-skip_loop_filter".into());
            参数2.insert(1, "all".into());
            码::记日志(码::启用跳过去块滤波, "", );
        } else if 混合启用 && cfg.跳过去块滤波 {
            码::记日志(码::GPU混合像素基线, "");
        }

        if let Ok(mut g) = 共享状态.lock() {
            g.分析解码参数 = 参数1.clone();
        }

        let mut diffs: Vec<f32> = Vec::new();

        let mut 已分析: Vec<bool> = Vec::new();
        let mut hud: Vec<HudState> = Vec::new();

        let mut 签名: Vec<u8> = Vec::new();

        let 合并链用 = cfg.合并链 && !并行 && 硬件方案.实际解码 == hw::解码硬件::CPU;
        if cfg.合并链 && !合并链用 && !并行 {
            码::记日志(码::分析链降级, crate::log_text::拼装日志_合并链退两遍(
                    if 并行 { "混合档占着" } else { "CUDA 档与合并链不兼容" },
                ));
        }

        if cfg.分片段数 > 1 && !合并链用 {
            码::记日志(码::分析链降级, crate::log_text::拼装日志_段版未启用(
                    cfg.分片段数,
                    "合并链未生效（段版只在 CPU 解码路径可用）",
                ));
        }

        if 合并链用 {
            let t = Instant::now();
            let det = if cfg.use_hud {
                match hud::Detector::载入检测器(ncc档) {
                    Ok(d) => Some(d),
                    Err(e) => {
                        码::记日志(码::分析链降级, crate::log_text::拼装日志_模板失败退回顾(e.to_string()));
                        None
                    }
                }
            } else {
                None
            };

            let 池线程 = match cfg.工作池 {
                0 => hw::自动池线程(cfg.cpu线程),
                1 => 0,
                n => n,
            };

            if cfg.分片段数 > 1 && !(cfg.use_hud && 池线程 >= 2 && total.is_some()) {
                let 因 = if !cfg.use_hud {
                    "HUD 判断已关（段版依赖 NCC 池化）"
                } else if 池线程 < 2 {
                    "工作池已关（段版需要池化）"
                } else {
                    "总帧数未知（探测失败）"
                };
                码::记日志(码::分析链降级, crate::log_text::拼装日志_段版未启用(cfg.分片段数, 因));
            }

            if let Ok(mut g) = 共享状态.lock() {
                g.stage = crate::log_text::阶段_解码分析.into();
            }

            let mut 段版成 = false;
            if cfg.分片段数 > 1 && cfg.use_hud && 池线程 >= 2 {
                if let Some(总) = total {
                    段版成 = 跑段版(
                        &共享状态,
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
                        码::记日志(码::段版回退单片, "");
                    }
                }
            }
            if 段版成 {
                码::记日志(码::分析进度快照, crate::log_text::拼装日志_单遍耗时("段版合并链", t.elapsed().as_secs_f32()));
                码::记日志(码::分析进度快照, crate::log_text::拼装日志_帧差完成(diffs.len()));
                let 实算 = 已分析.iter().filter(|b| **b).count();
                if cfg.skip > 0 {
                    码::记日志(码::分析进度快照, crate::log_text::拼装日志_跳帧统计(cfg.skip, diffs.len(), 实算));
                }
                if cfg.use_hud {
                    码::记日志(码::分析进度快照, crate::log_text::拼装日志_HUD完成(hud.len()));
                }
            } else {

                let mut 产物 = decode::合并产物::default();
                decode::scan_合并(
                    &共享状态,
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
                    码::记日志(码::分析进度快照, crate::log_text::拼装日志_合并细分池(
                            产物.差秒, 产物.拆秒, 产物.ncc秒, 产物.ncc次,
                            池线程, 产物.池等秒, 产物.池尾秒,
                        ));
                } else {
                    码::记日志(码::分析进度快照, crate::log_text::拼装日志_合并细分(产物.差秒, 产物.拆秒, 产物.ncc秒, 产物.ncc次));
                }
                diffs = 产物.diff;
                已分析 = 产物.掩码;
                hud = 产物.hud;
                签名 = 产物.签名;
                码::记日志(码::分析进度快照, crate::log_text::拼装日志_单遍耗时("合并链", t.elapsed().as_secs_f32()));
                码::记日志(码::分析进度快照, crate::log_text::拼装日志_帧差完成(diffs.len()));
                let 实算 = 已分析.iter().filter(|b| **b).count();
                if cfg.skip > 0 {
                    码::记日志(码::分析进度快照, crate::log_text::拼装日志_跳帧统计(cfg.skip, diffs.len(), 实算));
                }
                if cfg.use_hud {
                    码::记日志(码::分析进度快照, crate::log_text::拼装日志_HUD完成(hud.len()));
            }
            }
        } else if 并行 && !cfg.流水线 {

            if let Ok(mut g) = 共享状态.lock() {
                g.并行中 = true;
                g.并行进度 = [0.0; 4];
                g.stage = crate::log_text::阶段_并行分析.into();
            }
            std::thread::scope(|s| {
                let 帧差线程 = s.spawn(|| {
                    let t = Instant::now();
                    decode::scan_small(
                        &共享状态,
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
                    码::记日志(码::分析进度快照, crate::log_text::拼装日志_单遍耗时(crate::log_text::阶段名_帧差, t.elapsed().as_secs_f32()));
                });
                let hud线程 = if cfg.use_hud {
                    Some(s.spawn(|| {

                        match hud::Detector::载入检测器(ncc档) {
                            Ok(det) => {
                                let t = Instant::now();
                                decode::scan_hud(
                                    &共享状态,
                                    &ffmpeg,
                                    &video,
                                    total.unwrap_or(0),
                                    &det,
                                    &mut hud,
                                    &[],
                                    &参数2,
                                    跳帧.继承未分析(),
                                );
                                码::记日志(码::分析进度快照, crate::log_text::拼装日志_单遍耗时(
                                        crate::log_text::阶段名_HUD,
                                        t.elapsed().as_secs_f32(),
                                    ));
                                码::记日志(码::分析进度快照, crate::log_text::拼装日志_HUD完成(hud.len()));
                            }
                            Err(e) => {
                                码::记日志(码::分析链降级, crate::log_text::拼装日志_模板失败退回顾(e.to_string()));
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
            if let Ok(mut g) = 共享状态.lock() {
                g.并行中 = false;
                g.progress = 0.99;
            }
            码::记日志(码::分析进度快照, crate::log_text::拼装日志_帧差完成(diffs.len()));
            let 实算 = 已分析.iter().filter(|b| **b).count();
            if cfg.skip > 0 {
                码::记日志(码::分析进度快照, crate::log_text::拼装日志_跳帧统计(cfg.skip, diffs.len(), 实算));

                码::记日志(码::混合档掩码失效, "");
            }

            if cfg.use_hud && !hud.is_empty() && hud.len() != diffs.len() {
                码::记日志(码::HUD帧数不符, crate::log_text::拼装日志_HUD帧数不符(hud.len(), diffs.len()));
                hud.clear();
            }
        } else if !cfg.流水线 {
            let t = Instant::now();
            decode::scan_small(
                &共享状态,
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
            码::记日志(码::分析进度快照, crate::log_text::拼装日志_单遍耗时(crate::log_text::阶段名_帧差, t.elapsed().as_secs_f32()));
            码::记日志(码::分析进度快照, crate::log_text::拼装日志_帧差完成(diffs.len()));
            let 实算 = 已分析.iter().filter(|b| **b).count();
            if cfg.skip > 0 {
                码::记日志(码::分析进度快照, crate::log_text::拼装日志_跳帧统计(cfg.skip, diffs.len(), 实算));
            }
        }

        let 流水线 = cfg.流水线 && cfg.use_hud && !并行 && !合并链用;

        if cfg.流水线 && !流水线 && !合并链用 {
            let 因 = if !cfg.use_hud {
                "HUD 检测已关，没有第 2 遍可重叠"
            } else {
                "两遍并行占着"
            };
            码::记日志(码::分析链降级, crate::log_text::拼装日志_流水线未生效(因));
        }
        if 流水线 {
            let 总起 = Instant::now();
            let 闸门 = decode::帧号闸门::new();
            {
                let mut g = 共享状态.lock().unwrap_or_else(|e| e.into_inner());
                g.并行中 = true;
                g.并行进度 = [0.0; 4];
                g.stage = crate::log_text::阶段_并行分析.into();
            }
            码::记日志(码::分析进度快照, crate::log_text::拼装日志_流水线启动(cfg.工作池));

            let 半 = (cfg.cpu线程 / 2).max(2);
            let 参数1p = 限线程(&参数1, 半);
            let 参数2p = 限线程(&参数2, 半);
            let 池线程 = cfg.工作池.max(2);

            let 共享掩码 = Arc::new(Mutex::new(Vec::<bool>::new()));

            std::thread::scope(|s| {

                let 帧差线程 = s.spawn(|| {
                    let t = Instant::now();
                    let 共享状态借用 = &共享状态;
                    let 闸 = 闸门.clone();
                    decode::scan_small(
                        共享状态借用, &ffmpeg, &video, total,
                        &mut diffs, 跳帧, &mut 已分析, &参数1p, &帧差滤镜, Some(&闸),
                        Some(&共享掩码),
                    );
                    码::记日志(码::分析进度快照, crate::log_text::拼装日志_单遍耗时(
                        crate::log_text::阶段名_帧差, t.elapsed().as_secs_f32()));
                });
                s.spawn(|| {
                    let t = Instant::now();
                    let 共享状态借用 = &共享状态;
                    let 闸 = 闸门.clone();
                    let n = decode::scan_hud_池(
                        共享状态借用, &ffmpeg, &video, 0, 池线程, &mut hud,
                        &[], &参数2p, 跳帧.继承未分析(), Some(&闸),
                        Some(&共享掩码),
                    );
                    if n == 0 {

                        码::记日志(码::工作池退回, "");
                        hud.clear();
                    }
                    码::记日志(码::分析进度快照, crate::log_text::拼装日志_单遍耗时(
                        crate::log_text::阶段名_HUD, t.elapsed().as_secs_f32()));
                });
                帧差线程.join().ok();
            });

            闸门.收尾统计();
            if let Ok(mut g) = 共享状态.lock() {
                g.并行中 = false;
            }
            码::记日志(码::分析进度快照, crate::log_text::拼装日志_单遍耗时(
                "两遍合计", 总起.elapsed().as_secs_f32()));
            码::记日志(码::分析进度快照, crate::log_text::拼装日志_帧差完成(diffs.len()));
            let 实 = 已分析.iter().filter(|b| **b).count();
            if cfg.skip > 0 {
                码::记日志(码::分析进度快照, crate::log_text::拼装日志_跳帧统计(cfg.skip, diffs.len(), 实));
            }

            if !hud.is_empty() && hud.len() != diffs.len() {
                码::记日志(码::HUD帧数不符, crate::log_text::拼装日志_HUD帧数不符(hud.len(), diffs.len()));
                hud.clear();
            }
            码::记日志(码::分析进度快照, crate::log_text::拼装日志_HUD完成(hud.len()));
        }

        let frames = diffs.len();

        if let Ok(路径) = std::env::var("ZT_DIFFS") {
            let 文本: String = diffs.iter().map(|d| format!("{d}\n")).collect();
            std::fs::write(&路径, 文本).ok();
        }

        let 实算 = 已分析.iter().filter(|b| **b).count();

        if cfg.use_hud && !并行 && !流水线 && !合并链用 {

            if cfg.工作池 >= 2 {
                let t = Instant::now();
                let n = decode::scan_hud_池(
                    &共享状态, &ffmpeg, &video, frames, cfg.工作池, &mut hud,
                    &已分析, &参数2, 跳帧.继承未分析(), None, None,
                );
                if n > 0 {
                    码::记日志(码::分析进度快照, crate::log_text::拼装日志_工作池(cfg.工作池, 实算));
                    码::记日志(码::分析进度快照, crate::log_text::拼装日志_单遍耗时(
                        crate::log_text::阶段名_HUD, t.elapsed().as_secs_f32()));
                    码::记日志(码::分析进度快照, crate::log_text::拼装日志_HUD完成(hud.len()));
                } else {
                    码::记日志(码::工作池退回, "");
                }
            }
            if cfg.工作池 < 2 || hud.is_empty() {
              match hud::Detector::载入检测器(ncc档) {
                Ok(det) => {
                    let t = Instant::now();
                    decode::scan_hud(
                        &共享状态,
                        &ffmpeg,
                        &video,
                        frames,
                        &det,
                        &mut hud,
                        &已分析,
                        &参数2,
                        跳帧.继承未分析(),
                    );
                    码::记日志(码::分析进度快照, crate::log_text::拼装日志_单遍耗时(
                            crate::log_text::阶段名_HUD,
                            t.elapsed().as_secs_f32(),
                        ));
                    码::记日志(码::分析进度快照, crate::log_text::拼装日志_HUD完成(hud.len()));
                }
                Err(e) => {
                    码::记日志(码::分析链降级, crate::log_text::拼装日志_模板失败退回顾(e.to_string()));
                }
              }
            }
        }

        if !diffs.is_empty() && 签名.len() != diffs.len() * decode::签名字节 {
            码::记日志(码::微型签名不可用, "");
        }
        let mut states = classify::classify(&diffs, &hud, &签名, &cfg);
        let segments = classify::build_segments(&mut states, &diffs, &hud, &签名, &cfg);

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
            码::记日志(码::分析进度快照, format!("段类型统计：{汇}"));
        }
        let scores: Vec<f32> = if hud.len() == frames {
            hud.iter().map(|h| h.btn_pause).collect()
        } else {
            vec![0.0; frames]
        };
        let elapsed_ms = t0.elapsed().as_secs_f64() * 1000.0;

        let 地板 = decode::读解码地板(&video);

        if let Ok(mut g) = 共享状态.lock() {
            g.stage = crate::log_text::阶段_响度.into();
        }
        let 响度 = decode::音频响度(&ffmpeg, &video, fps, frames);
        if !响度.is_empty() {
            码::记日志(码::分析进度快照, crate::log_text::拼装日志_响度(响度.len()));
        }

        let mut g = 共享状态.lock().unwrap_or_else(|e| e.into_inner());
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
        g.stage = crate::log_text::阶段_完成耗时(elapsed_ms / frames.max(1) as f64);
        drop(g);
        let 指标 = crate::log_text::指标行(frames, (elapsed_ms / 1000.0) as f32, fps, 地板);

        码::静默记日志(
            码::分析完成,
            format!("{frames} 帧 / {:.0} ms · {指标}", elapsed_ms),
        );

        if 地板.is_none() {
            let ff = ffmpeg.clone();
            let vid = video.clone();
            thread::spawn(move || {
                if let Some((f, 新测)) = decode::确保解码地板(&ff, &vid, frames, fps) {
                    if 新测 {
                        码::记日志(码::分析进度快照, crate::log_text::拼装日志_地板已测(f));
                    }
                }
            });
        }
    });
}

pub const 状态名_正常: &str = "正常播放";

pub const 状态名_自动删除: &str = "拟删除";

pub const 状态名_手动作废: &str = "作废";

pub const 状态名_手动抢救: &str = "抢救";
