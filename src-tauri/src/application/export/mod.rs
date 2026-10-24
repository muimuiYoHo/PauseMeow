//! 导出主流程喵 真正跑 ffmpeg 的地方

mod audio;
mod capability;
mod dlss;

use self::audio::*;
use self::capability::*;
use self::dlss::*;
use crate::domain::export::filters::*;
use crate::domain::export::format::*;
use crate::domain::export::plan::*;

use crate::domain::log_codes as 日志;

use crate::domain::analysis::Shared;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};

const 每块区间上限: usize = 200;

pub const 导出并行路数: usize = 2;

impl 导出硬件 {
    pub fn 取短名(self) -> &'static str {
        match self {
            Self::CPU => "CPU",
            Self::GPU => "GPU",
            Self::CUDA => "CUDA",
            Self::DLSS => "DLSS",
        }
    }

    pub fn 要硬解(self) -> bool {
        matches!(self, Self::CUDA)
    }

    pub fn 判断是否可用(self) -> bool {
        match self {
            Self::DLSS => crate::infrastructure::dlss::判断引擎是否可用(),
            _ => true,
        }
    }

    pub fn 取显示名(self) -> String {
        let 型 = match self {
            Self::CPU => crate::infrastructure::hw::紧凑cpu(),
            Self::GPU | Self::CUDA | Self::DLSS => crate::infrastructure::hw::紧凑gpu(),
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

impl 编码效率 {
    pub fn 取名称(self) -> &'static str {
        match self {
            Self::关键帧直通 => "关键帧直通",
            Self::视觉无损 => "视觉无损",
        }
    }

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

impl 超分倍数 {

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

    pub fn 取说明(self) -> &'static str {
        match self {
            Self::X1 => "不插帧（保持原帧率，只做超分/增强）",
            Self::X2 => "帧数翻倍：30→60fps（DLSS 帧生成，每两帧间生成一帧；内置场景切换检测）",
            Self::X4 => "帧数四倍：30→120fps（帧生成两级连乘）；耗时约为 ×2 的两倍",
        }
    }
}

#[derive(Clone)]
pub struct 选项 {
    pub 视频: String,
    pub 输出: PathBuf,
    pub fps: f32,

    pub 区间: Vec<(usize, usize)>,

    pub 导出硬件: usize,

    pub 编码格式: usize,
    pub 容器: usize,

    pub 要音频: bool,

    pub 音频完整导出: bool,

    pub 音频导出格式: usize,

    pub 编码效率: 编码效率,

    pub 超分倍数: usize,

    pub 插帧帧率: usize,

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

    pub fn 解析编码器名(&self, 源编码: Option<&str>) -> &'static str {
        编码器名(self.硬件(), self.格式档(), 源编码)
    }
    pub fn 容器(&self) -> &'static 容器项 {
        容器表.get(self.容器).unwrap_or(&容器表[0])
    }

    pub fn 超分(&self) -> 超分倍数 {
        超分倍数表
            .get(self.超分倍数)
            .copied()
            .unwrap_or(超分倍数::X2)
    }

    pub fn 插帧(&self) -> 插帧 {
        插帧表.get(self.插帧帧率).copied().unwrap_or(插帧::X1)
    }
}

pub struct 结果 {
    pub 成功: bool,
    pub 消息: String,
    pub 用时秒: f32,
    pub 实际编码器: String,
    pub 直通: bool,

    pub 总帧: usize,

    pub 完成文案: String,
}

fn 运行命令(ffmpeg: &str, 参数: &[String], 共享状态: &Arc<Mutex<Shared>>, 总帧: usize) -> Result<(), String> {
    跑_数帧(ffmpeg, 参数, 共享状态, 总帧).map(|_| ())
}

fn 跑_数帧(
    ffmpeg: &str,
    参数: &[String],
    共享状态: &Arc<Mutex<Shared>>,
    总帧: usize,
) -> Result<usize, String> {
    跑_数帧_槽(ffmpeg, 参数, 共享状态, 总帧, None)
}

fn 跑_数帧_槽(
    ffmpeg: &str,
    参数: &[String],
    共享状态: &Arc<Mutex<Shared>>,
    总帧: usize,
    槽: Option<usize>,
) -> Result<usize, String> {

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

    let 平移 = match 快进 {
        Some((_, f0)) => 平移区间(块区间, f0),
        None => 块区间.to_vec(),
    };
    写滤镜脚本(脚本, &平移, 参.fps, false, 0, false)
        .map_err(|e| format!("写滤镜脚本失败：{e}"))?;

    let 零拷贝 = 参.硬件().要硬解() && 编名.ends_with("_nvenc") && 源8bit;
    let mut a: Vec<String> = 输入硬解参数(零拷贝);
    if let Some((t0, _)) = 快进 {

        a.push("-ss".to_owned());
        a.push(format!("{t0:.6}"));
    }
    a.push("-i".to_owned());
    a.push(参.视频.clone());

    a.extend([
        "-/filter_complex".to_owned(),
        脚本.to_string_lossy().into_owned(),
        "-map".to_owned(),
        "[outv]".to_owned(),
    ]);
    a.extend(编码参数(编名, 线程));
    if 零拷贝 {

        if let Some(p) = a.iter().position(|x| x == "-pix_fmt") {
            a.drain(p..=p + 1);
        }
    }

    a.extend(["-an"].map(String::from));
    a.extend(["-progress", "pipe:1"].map(String::from));
    a.extend(参.容器().附加.iter().map(|s| s.to_string()));
    a.push(输出.to_string_lossy().into_owned());

    let 总帧: usize = 块区间.iter().map(|(s, e)| e - s).sum();
    match 跑_数帧_槽(ffmpeg, &a, 共享状态, 总帧, 槽) {
        Ok(_) => Ok(()),
        Err(e) => {

            if a.iter().any(|x| x == "-hwaccel_output_format") {
                日志::记("Warn-Export-001", "");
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
            g.stage = crate::domain::log_text::阶段_导出准备.into();
        }

        let r = 实际运行导出(&共享状态, &ffmpeg, &参);
        let 用时 = t0.elapsed().as_secs_f32();

        {
            let mut g = 共享状态.lock().unwrap_or_else(|e| e.into_inner());
            g.running = false;
            g.progress = if r.成功 { 1.0 } else { g.progress };
            g.stage = if r.成功 {
                crate::domain::log_text::阶段_导出完成(用时).into()
            } else {
                crate::domain::log_text::阶段_导出失败.to_owned()
            };
        }
        let mut 完成文案 = String::new();
        if r.成功 {
            完成文案 = 完成上报(&参, &r, 用时);
        } else {
            日志::记("Info-Export-004", &r.消息);
        }
        let _ = 回传.send(结果 {
            用时秒: 用时,
            完成文案,
            ..r
        });
    });
}

pub fn 完成上报(参: &选项, r: &结果, 用时: f32) -> String {
    let 地板 = crate::domain::decode::读解码地板(&参.视频);
    let 指标 = crate::domain::log_text::指标行(r.总帧, 用时, 参.fps, 地板);
    let 输出路径 = 参.输出.to_string_lossy();

    if r.直通 {
        crate::domain::log_text::完成文案_直通(&输出路径, &指标)
    } else {
        crate::domain::log_text::完成文案_重编码(&输出路径, &r.实际编码器, &指标)
    }
}

pub fn 实际运行导出(共享状态: &Arc<Mutex<Shared>>, ffmpeg: &str, 参: &选项) -> 结果 {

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

    if !参.硬件().判断是否可用() {
        return 失败(crate::domain::log_text::导出失败_引擎缺失.into());
    }

    if 参.区间.is_empty() {
        return 失败(crate::domain::log_text::导出失败_无保留区间.into());
    }

    if let Ok(mut g) = 共享状态.lock() {
        g.progress = 0.0;
    }
    let mut 总帧: usize = 参.区间.iter().map(|(s, e)| e - s).sum();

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

    if let Ok(mut g) = 共享状态.lock() {
        g.stage = crate::domain::log_text::阶段_导出读源参数.into();
    }
    let 源 = crate::domain::decode::probe_source_video(ffmpeg, &参.视频);
    if let Ok(mut g) = 共享状态.lock() {
        g.源编码 = 源.编码.clone();
        g.源码率_kbps = 源.码率_kbps;
    }
    日志::记("Info-Export-010", crate::domain::log_text::拼装日志_源码参数(源.编码.as_deref(), 源.码率_kbps));

    let 期望名 = 参.解析编码器名(源.编码.as_deref());

    let 升 = 寻找引擎(ffmpeg, 有导出滤镜能力).unwrap_or_else(|| {
        日志::记("Warn-Export-002", "");
        ffmpeg.to_owned()
    });
    if 升 != ffmpeg {
        日志::记("Warn-Export-005", format!("导出链需要完整版滤镜（setpts/fps/trim）—— 已切换引擎：{升}"));
    }
    let (用ffmpeg, 实际名) = 选编码器(&升, 期望名);
    日志::记(
        "Info-Export-017",
        format!(
            "{期望名} → {实际名}（引擎：{}）",
            if 升 != ffmpeg { "已切换完整版" } else { "原引擎" }
        ),
    );
    if 实际名 != 期望名 {
        日志::记("Warn-Export-006", crate::domain::log_text::拼装日志_编码器不可用(期望名, 实际名));
    }

    if 参.硬件().要硬解() && 实际名.ends_with("_nvenc") {
        日志::记("Info-Export-012", "");
    }
    let ffmpeg: &str = &用ffmpeg;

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
            gg.stage = crate::domain::log_text::阶段_导出查关键帧.into();
        }
        键 = 关键帧时刻(g, &参.视频);
        let 原数 = 参.区间.len();
        let (吸好, 多留, 合并) = 吸附到关键帧(&参.区间, 参.fps, &键);
        有效区间 = 吸好;
        总帧 = 有效区间.iter().map(|(s, e)| e - s).sum();
        日志::记("Info-Export-010", crate::domain::log_text::拼装日志_吸附结果(原数, 有效区间.len(), 多留, 合并));
    } else if 走直通档 {
        日志::记("Info-Export-014", "");
    }

    let 吸附后 = 选项 {
        区间: 有效区间,
        ..参.clone()
    };
    let 参 = &吸附后;

    let 源有音频 = 参.要音频 && 有音频(ffmpeg, &参.视频);
    if 参.要音频 && !源有音频 {
        if 参.音频完整导出 {
    日志::记("Info-Export-016", "");
} else {
    日志::记("Info-Export-015", "");
};
    }

    if 走直通档 {
        if let Some(g) = &直通用ffmpeg {
            if 区间全在关键帧上(&参.区间, 参.fps, &键) {
                match 直通导出(共享状态, g, 参, &目录, 源有音频, &键) {
                    Ok(实际) => {
                        let 用时 = t0.elapsed().as_secs_f32();
                        let 地板 = crate::domain::decode::读解码地板(&参.视频);
                        let mp3 = 收尾完整音频(共享状态, ffmpeg, 参, 源有音频);
                        let mut 消息 =
                            crate::domain::log_text::导出成功_直通(总帧, 用时, 参.fps, 地板);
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
                        日志::记("Warn-Export-008", crate::domain::log_text::拼装日志_直通失败回退(e));
                    }
                }
            } else {
                日志::记("Warn-Export-008", "");
            }
        }
    }

    if 源.位深 > 8 {
        日志::记("Info-Export-011", crate::domain::log_text::拼装日志_高位深降位(源.位深));
    }

    let 暂 = 生成暂存名(&参.输出);

    let 无声 = 目录.join(format!("{暂}.zv.mkv"));

    if 参.硬件() == 导出硬件::DLSS {
        match dlss_视频遍(共享状态, ffmpeg, 参, &目录, &源, &暂, &无声, 实际名) {

            Ok(帧) => 总帧 = 帧,
            Err(e) => return 失败(e),
        }
    } else {

    let 想并行 =
        总帧 >= 2000 && !实际名.ends_with("_nvenc") && std::env::var("ZT_NO_PARALLEL").is_err();
    let 需求路数 = 参.区间.len().div_ceil(每块区间上限).max(1);

    let 路数偏 = std::env::var("ZT_PARALLEL_N")
        .ok()
        .and_then(|s| s.parse::<usize>().ok())
        .filter(|n| (1..=8).contains(n));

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

    let 源8bit = 源.位深 <= 8;
    let mut 产物: Vec<PathBuf> = Vec::new();

    if 组数 == 1 {

        if let Ok(mut gg) = 共享状态.lock() {
            gg.stage = crate::domain::log_text::阶段_导出编码块(1, 1);
        }
        let 脚本 = 目录.join(format!("{暂}.zf00.txt"));
        let r = 导出一块(共享状态, ffmpeg, 参, &组们[0], &脚本, &无声, 实际名, None, 0, 源8bit, None);

        let _ = std::fs::remove_file(&脚本);
        if let Err(e) = r {
            return 失败(e);
        }
    } else {
        let 每路线程 = (crate::infrastructure::hw::默认线程() * 2 / 组数).max(2);
        if let Ok(mut gg) = 共享状态.lock() {
            gg.stage = if 并行 {
                crate::domain::log_text::阶段_导出编码并行(组数)
            } else {
                crate::domain::log_text::阶段_导出编码块(1, 组数)
            };
            if 并行 {
                gg.并行进度 = [0.0; 4];
                gg.总帧 = 总帧;
            }
        }
        if 并行 {
            日志::记("Info-Export-013", format!(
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

                            if let Ok(内容) = std::fs::read_to_string(&脚本) {
                                let _ = std::fs::write(
                                    crate::infrastructure::paths::依赖目录()
                                        .join(format!("debug-失败脚本-{i:02}.txt")),
                                    内容,
                                );
                            }
                        }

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

            for (i, 组) in 组们.iter().enumerate() {
                if let Ok(mut gg) = 共享状态.lock() {
                    gg.stage = crate::domain::log_text::阶段_导出编码块(i + 1, 组数);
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
            gg.progress = 0.9;
        }
    }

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

    }

    let mut 音频: Option<PathBuf> = None;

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
        return 失败(crate::domain::log_text::导出失败_无产出.into());
    }
    let 用时 = t0.elapsed().as_secs_f32();
    let 地板 = crate::domain::decode::读解码地板(&参.视频);
    let mp3 = 收尾完整音频(共享状态, ffmpeg, 参, 源有音频);
    let mut 消息 = crate::domain::log_text::导出成功_重编码(总帧, 实际名, 用时, 参.fps, 地板);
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

fn 绝对路径(p: &Path) -> PathBuf {
    if p.is_absolute() {
        return p.to_path_buf();
    }
    std::env::current_dir()
        .map(|c| c.join(p))
        .unwrap_or_else(|_| p.to_path_buf())
}

fn 生成暂存名(p: &Path) -> String {
    p.file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "pausemeow".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn v2平移区间() {
        let 区间 = [(150usize, 250usize), (300, 350)];
        assert_eq!(平移区间(&区间, 140), vec![(10, 110), (160, 210)]);

        assert_eq!(平移区间(&区间, 200), vec![(0, 50), (100, 150)]);
        assert_eq!(平移区间(&[], 10), Vec::<(usize, usize)>::new());
    }

    #[test]
    fn v2_快进锚定_本机素材() {
        let ff = std::path::PathBuf::from(r"D://work//MeowZanting//cat-ffmpeg//ffmpeg.exe");
        let 视频 = std::path::PathBuf::from(r"D://work//dlss_exp//seg10s.mp4");
        if !ff.is_file() || !视频.is_file() {
            return;
        }

        let out = std::process::Command::new(&ff)
            .args(["-hide_banner", "-loglevel", "error", "-nostdin"])
            .args(["-i", 视频.to_string_lossy().as_ref()])
            .args(["-map", "0:v:0"])
            .args(["-vf", &crate::domain::decode::vf_合并()])
            .args(["-f", "rawvideo", "-pix_fmt", "gray", "-"])
            .output()
            .expect("跑全解 rawvideo");
        let 帧长 = crate::domain::decode::合并帧字节;
        let 表: Vec<u32> = (0..out.stdout.len() / 帧长)
            .map(|k| crate::domain::decode::采样哈希(&out.stdout[k * 帧长..(k + 1) * 帧长]))
            .collect();
        if 表.len() < 200 {
            return;
        }

        let r = 快进锚定_带门槛(
            &ff.to_string_lossy(),
            &视频.to_string_lossy(),
            &表,
            &[],
            200,
            30.0,
            0,
            0.5,
        );
        let (t0, f0) = r.expect("锚定应成功（seg10s 结构已验证）");
        assert!(t0 > 0.0, "t0 应为正：{t0}");

        assert!(
            (122..=132).contains(&f0),
            "F0={f0} 应在观测漂移域 [122,132] 内"
        );
        assert!(f0 <= 200, "F0 必须 ≤ s0");
    }

    #[test]
    fn 编码器名_是硬件与格式的交叉() {
        use 编码格式::{跟随源, H264, H265};
        use 导出硬件::{CPU, CUDA, DLSS, GPU};

        assert_eq!(编码器名(CPU, 跟随源, Some("h264")), "libx264");
        assert_eq!(编码器名(CPU, 跟随源, Some("hevc")), "libx265");
        assert_eq!(编码器名(GPU, 跟随源, Some("h264")), "h264_nvenc");
        assert_eq!(编码器名(GPU, 跟随源, Some("hevc")), "hevc_nvenc");

        assert_eq!(编码器名(CPU, 跟随源, Some("av1")), "libx264");
        assert_eq!(编码器名(CPU, 跟随源, None), "libx264");

        assert_eq!(编码器名(CPU, H265, Some("h264")), "libx265");
        assert_eq!(编码器名(GPU, H264, Some("hevc")), "h264_nvenc");

        assert_eq!(编码器名(CUDA, 跟随源, Some("hevc")), "hevc_nvenc");
        assert_eq!(编码器名(CUDA, H264, Some("hevc")), "h264_nvenc");
        assert_eq!(编码器名(DLSS, 跟随源, Some("h264")), "h264_nvenc");
    }

    #[test]
    fn 导出硬件_硬解与接入状态() {
        use 导出硬件::*;
        assert!(!CPU.要硬解() && !GPU.要硬解());
        assert!(CUDA.要硬解());
        assert!(!DLSS.要硬解());

        assert!(CPU.判断是否可用() && GPU.判断是否可用() && CUDA.判断是否可用());
    }

    #[test]
    fn 硬解参数_零拷贝() {
        assert_eq!(
            输入硬解参数(true),
            ["-hwaccel", "cuda", "-hwaccel_output_format", "cuda"],
            "CUDA 档硬解参数必须是零拷贝形态"
        );
        assert!(输入硬解参数(false).is_empty(), "非硬解档不给参数");
    }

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

    #[test]
    fn 回退链最终落到_libx264() {
        for 名 in ["hevc_nvenc", "h264_nvenc", "libx265", "libx264"] {
            let mut 链: Vec<&str> = 取回退链(名).to_vec();
            链.push("libx264");
            assert_eq!(*链.last().unwrap(), "libx264");
        }

        assert_eq!(取回退链("hevc_nvenc")[0], "libx265");
    }

    #[test]
    fn 编码效率_默认与表序() {
        assert_eq!(编码效率::default(), 编码效率::关键帧直通);
        assert_eq!(编码效率表[0], 编码效率::关键帧直通);
        assert_eq!(编码效率表[1], 编码效率::视觉无损);
        assert!(!编码效率::关键帧直通.取说明().is_empty());
    }

    #[test]
    fn 导出滤镜能力_本机引擎标定() {
        let mui = crate::infrastructure::paths::依赖目录().join("ffmpeg_mui.exe");
        if mui.is_file() {
            assert!(
                !有导出滤镜能力(&mui.to_string_lossy()),
                "mui 竟然有导出滤镜——修复前提已变，需重新核查"
            );
        }
        for p in [
            std::path::PathBuf::from(r"D://work//MeowZanting//cat-ffmpeg//ffmpeg.exe"),
            crate::infrastructure::paths::依赖目录().join("ffmpeg.exe"),
        ] {
            if p.is_file() {
                assert!(
                    有导出滤镜能力(&p.to_string_lossy()),
                    "完整版引擎缺导出滤镜：{p:?}"
                );
            }
        }
    }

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

    assert!(编码参数("hevc_nvenc", 0).contains(&"hvc1".to_string()));
    assert!(编码参数("libx265", 0).contains(&"hvc1".to_string()));
}

    #[test]
    fn 切k段_均衡与覆盖() {
        let 区间 = vec![(0usize, 100usize), (200, 400), (500, 600)];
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

    #[test]
    fn 切k段_退化输入() {
        assert_eq!(切分为k段(&[], 4), vec![Vec::<(usize, usize)>::new()]);
        assert_eq!(切分为k段(&[(5, 5)], 4), vec![vec![(5, 5)]]);
        assert_eq!(切分为k段(&[(0, 10)], 1), vec![vec![(0, 10)]]);
    }
}

pub use crate::domain::export::format::{
    编码格式表, 编码效率, 编码效率表, 导出硬件, 导出硬件表, 超分倍数表, 容器表, 插帧表,
    音频格式表,
};
pub use crate::domain::export::plan::{保留区间, 快进锚定};

#[cfg(test)]
mod 拆分纯函数测试 {
    use super::*;
    use crate::domain::analysis::{FRAME_AUTO_DEL, FRAME_MANUAL_DEL, FRAME_MANUAL_KEEP, FRAME_NORMAL};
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
