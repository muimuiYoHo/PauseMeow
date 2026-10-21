//! App 本体喵 状态和命令都归它 尽量别再长胖

use crate::log_codes as 码;

use crate::engine::{self, Analysis, Shared};
use crate::ui_text as T;
use crate::selftest::SelfTest;
use crate::timeline::{self, TimelineState};
use eframe::egui;
use std::sync::{Arc, Mutex};

mod export_page;
mod export_settings;
mod layout;
mod menu;
mod panels;
mod runtime;
mod new_project;
mod params_column;
mod start_page;
mod windows;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum 面板 {
    参数,
    预览,
    操作,
    时间,
}

impl 面板 {
    pub const 全部: [面板; 4] = [面板::参数, 面板::预览, 面板::操作, 面板::时间];

    pub fn 序号(self) -> usize {
        self as usize
    }

    pub fn 取名称(self) -> &'static str {
        match self {
            面板::参数 => T::面板名_参数,
            面板::预览 => T::面板名_预览,
            面板::操作 => T::面板名_操作,
            面板::时间 => T::面板名_时间,
        }
    }

    pub fn 默认尺寸(self) -> f32 {
        match self {
            面板::参数 => 320.0,
            面板::预览 => 330.0,
            面板::操作 => 300.0,

            面板::时间 => 46.0 + crate::timeline::画布高,
        }
    }

    pub fn 最小尺寸(self, 位: 停靠位) -> f32 {
        if self == 面板::时间 && !位.判断是否侧边() {

            46.0 + crate::timeline::画布高
        } else if 位.判断是否侧边() {
            190.0
        } else {
            110.0
        }
    }
}

fn 存png(路径: &str, img: &egui::ColorImage) -> Result<(), String> {
    let f = std::fs::File::create(路径).map_err(|e| e.to_string())?;
    let mut e = png::Encoder::new(
        std::io::BufWriter::new(f),
        img.size[0] as u32,
        img.size[1] as u32,
    );
    e.set_color(png::ColorType::Rgba);
    e.set_depth(png::BitDepth::Eight);
    let mut w = e.write_header().map_err(|x| x.to_string())?;
    let mut 数据: Vec<u8> = Vec::with_capacity(img.pixels.len() * 4);
    for p in &img.pixels {
        数据.extend_from_slice(&[p.r(), p.g(), p.b(), 255]);
    }
    w.write_image_data(&数据).map_err(|x| x.to_string())?;
    Ok(())
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum 停靠位 {
    左,
    右,
    上,
    下,
    中,
}

impl 停靠位 {
    pub const 顺序: [停靠位; 4] = [停靠位::上, 停靠位::下, 停靠位::左, 停靠位::右];

    pub fn 取名称(self) -> &'static str {
        match self {
           停靠位::左 => T::停靠_左,
           停靠位::右 => T::停靠_右,
           停靠位::上 => T::停靠_上,
           停靠位::下 => T::停靠_下,
           停靠位::中 => T::停靠_中,
        }
    }

    pub fn 判断是否侧边(self) -> bool {
        matches!(self, 停靠位::左 | 停靠位::右)
    }
}

pub const 默认停靠: [停靠位; 4] = [
    停靠位::左,
    停靠位::中,
    停靠位::右,
    停靠位::下,
];

#[derive(Default, Clone)]
struct 组件快照 {
    mui: bool,

    帧生成: Option<String>,
    dlaa: Option<String>,
    dlisr: bool,
    核心: bool,
    工具zt: bool,
    工具超分: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum 页面 {
    开始,
    工作,
    导出,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum 区 {
    编辑,
}
impl 页面 {
    pub fn 取名称(self) -> &'static str {
        match self {
            Self::开始 => "开始",
            Self::工作 => "工作",
            Self::导出 => "导出",
        }
    }
    pub const 全部: [页面; 3] = [页面::开始, 页面::工作, 页面::导出];
}

pub struct 新建窗态 {
    pub 名称: String,
    pub 源: String,
    pub 错误: String,

    pub 要开: bool,

    pub 动作: u8,

    pub 亚克力试过: bool,

    pub 深色: bool,

    pub 宽已算: bool,
}

impl Default for 新建窗态 {
    fn default() -> Self {
        Self {
            名称: String::new(),
            源: String::new(),
            错误: String::new(),
            要开: false,
            动作: 0,
            亚克力试过: false,
            深色: true,
            宽已算: false,
        }
    }
}

pub struct 采集窗态 {
    pub 邮箱: String,

    pub 动作: u8,

    pub 阶段: u8,

    pub 结果: String,
}

impl Default for 采集窗态 {
    fn default() -> Self {

        let 预览: u8 = std::env::var("ZT_COLLECT_STAGE")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(0);
        let 结果 = match 预览 {
            2 => "1220 字符 → 回复：{\"ok\":true,\"id\":3,\"via\":\"db\"}".to_string(),
            3 => {
                "POST https://mui-d7gax0z2m2cc26e1a-1503326486.ap-shanghai.app.tcloudbase.com/collect：                 error sending request for url"
                    .to_string()
            }
            _ => String::new(),
        };
        Self {
            邮箱: String::new(),
            动作: 0,
            阶段: 预览,
            结果,
        }
    }
}

pub struct 插件窗态 {

    pub 态: [u8; 4],
    pub 进度: [(u64, u64); 4],
    pub 核心: bool,

    pub 动作: u8,
}

impl Default for 插件窗态 {
    fn default() -> Self {
        Self {
            态: [1, 1, 1, 3],
            进度: [(0, 0); 4],
            核心: false,
            动作: 0,
        }
    }
}

static 子窗保活: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub struct App {
    shared: Arc<Mutex<Shared>>,

    当前页: 页面,

    当前区: 区,

    导出组展开: [bool; 4],

    源信息: Option<engine::decode::源视频>,

    导出范围: usize,

    入点: usize,
    出点: usize,

    导出缩放: usize,

    视起: usize,
    视止: usize,

    设备已记: bool,

    窗口风格: u8,

    插件态: std::sync::Arc<std::sync::Mutex<插件窗态>>,

    插件详情态: [std::sync::Arc<std::sync::Mutex<u8>>; 4],

    采集窗: bool,
    采集态: std::sync::Arc<std::sync::Mutex<采集窗态>>,

    应用图标: Option<egui::TextureHandle>,

    图标已试: bool,

    信息面板高: f32,

    导出拖拽: u8,

    当前工作区: String,

    存档列表: Vec<crate::save::索引条>,

    当前项目: Option<String>,

    跳过下次自动存: bool,

    新建窗: bool,

    新建态: std::sync::Arc<std::sync::Mutex<新建窗态>>,

    analysis: Option<Arc<Analysis>>,
    timeline: TimelineState,
    selftest: SelfTest,

    freeze_diff: f32,

    hud_thresh: f32,

    最短段: u32,

    keep_frames: u32,

    删除无效暂停: bool,

    跳跃暂停反向缓冲: bool,

    use_hud: bool,

    per_frame: bool,

    skip: usize,

    编码效率: usize,

    超分倍数: usize,

    插帧帧率: usize,

    导出分段: usize,

    keep_audio: bool,

    音频完整导出: bool,

    音频导出格式: usize,

    冻结解码: usize,

    冻结计算: usize,

    cpu线程: usize,

    工作池: usize,

    分段数: usize,

    gpu混合: bool,

    gpu段位置: usize,

    自动补下载: bool,

    设置待落盘: bool,

    上次设置变更: Option<std::time::Instant>,

    ffmpeg_mui: Option<String>,

    mui下载: Option<(u64, u64)>,

    mui下载_rx: Option<std::sync::mpsc::Receiver<T::MUI下载消息>>,

    dlss下载: Option<(String, u64, u64)>,

    dlss下载_rx: Option<std::sync::mpsc::Receiver<T::DLSS下载消息>>,

    show_components: bool,

    组件快照: 组件快照,

    跳过去块滤波: bool,

    ncc硬件: usize,

    流水线: bool,

    导出硬件: usize,

    编码格式: usize,

    container: usize,
    out_name: String,

    exporting: bool,

    export_cancel: std::sync::Arc<std::sync::atomic::AtomicBool>,

    export_rx: Option<std::sync::mpsc::Receiver<engine::export::结果>>,

    export_report: Option<String>,

    export_ok: bool,
    show_scores: bool,
    show_diffs: bool,
    dark: bool,

    cur: usize,
    playing: bool,
    tab: usize,

    show_selftest: bool,

    show_about: [bool; 3],

    插件详情: [bool; 4],
    #[allow(dead_code)]
    #[allow(dead_code)]
    picker_dir: std::path::PathBuf,
    #[allow(dead_code)]
    picker_sel: Option<std::path::PathBuf>,
    log_filter: String,

    tex: Option<egui::TextureHandle>,
    tex_ver: Option<u64>,

    previewer: Option<engine::preview::Previewer>,

    live: Option<engine::PreviewFrame>,

    吞吐: f32,

    吞吐基准: (f32, std::time::Instant),

    播音: Option<engine::audio::播音>,

    播放起跑: Option<(std::time::Instant, usize)>,

    音频追帧: Option<(usize, std::time::Instant)>,

    video: Option<String>,

    停靠: [停靠位; 4],

    顺序: Vec<面板>,

    面板尺寸: [f32; 4],

    尺寸需重置: [bool; 4],

    #[allow(dead_code)]

    拖动中: Option<面板>,
    #[allow(dead_code)]

    吸附目标: Option<停靠位>,
    #[allow(dead_code)]

    吸附候选: Option<停靠位>,
    #[allow(dead_code)]

    吸附停留: u32,

    焦点框: Option<(egui::LayerId, egui::Rect)>,

    本帧面板区: [Option<egui::Rect>; 面板::全部.len()],

    焦点面板: Option<面板>,

    自检已跑过: bool,

    自检已因失败弹出: bool,

    参数组展开: [bool; 4],

    属性子页: usize,

    调试截图: Option<(String, f32, bool)>,

    焦点预置: Option<usize>,

    tick刻: Option<std::time::Instant>,

    已居中: bool,

    file_rx: Option<std::sync::mpsc::Receiver<Option<std::path::PathBuf>>>,

    file_rx_是ffmpeg: bool,

    #[allow(dead_code)]
    picker_选exe: bool,

    ff: Option<String>,

    ff_探测中: bool,

    ff_rx: Option<std::sync::mpsc::Receiver<Option<String>>>,

    ff_不可用原因: String,

    下载: Option<(u64, u64, String)>,

    下载_rx: Option<std::sync::mpsc::Receiver<T::下载消息>>,

    ff_已检测: bool,

    dump: bool,

    open_path: Option<String>,
    frames_drawn: u64,
    analysis_frames: u32,
    dumped: bool,

    启动时刻: std::time::Instant,

    已记首帧: bool,

    上次心跳: std::time::Instant,

    上次窗口态: Option<(bool, bool, bool)>,

    上次阶段: String,

    上次进度档: u8,

    已记关闭请求: bool,

    上次子窗: Vec<&'static str>,

    上次下载档: std::collections::HashMap<String, u8>,

    待通知分析完成: bool,
}

fn 生成时间码(帧: usize, fps: f32) -> String {
    let n = (fps.round() as usize).max(1);
    let 秒 = 帧 / n;
    format!(
        "{:02}:{:02}:{:02}:{:02}",
        秒 / 3600,
        (秒 / 60) % 60,
        秒 % 60,
        帧 % n
    )
}

fn 绘制主按钮(ui: &mut egui::Ui, 文: &str) -> bool {
    let r = ui.add(
        egui::Button::new(
            egui::RichText::new(文)
                .size(14.0)
                .color(egui::Color32::WHITE),
        )
        .fill(egui::Color32::from_rgb(0x00, 0xA1, 0xD6))
        .min_size(egui::vec2(112.0, 34.0)),
    );
    r.clicked()
}

fn 绘制次按钮(ui: &mut egui::Ui, 文: &str) -> bool {
    ui.add(
        egui::Button::new(egui::RichText::new(文).size(14.0))
            .min_size(egui::vec2(112.0, 34.0)),
    )
    .clicked()
}

fn 绘制底部栏(ui: &mut egui::Ui, 提示: &str, 预留: f32, 按钮: impl FnOnce(&mut egui::Ui)) {
    crate::theme::内部分隔线(ui);
    ui.add_space(12.0);
    ui.horizontal(|ui| {
        ui.set_min_height(34.0);
        if !提示.is_empty() {
            ui.weak(提示);
        }

        let 剩 = ui.available_width() - 预留;
        if 剩 > 0.0 {
            ui.add_space(剩);
        }
        按钮(ui);
    });
}
impl App {
    pub fn new(cc: &eframe::CreationContext<'_>, dump: bool, open_path: Option<String>) -> Self {

        let dark = std::env::var("ZT_THEME").map(|v| v != "light").unwrap_or(true);

        let 要显示窗 = {
            let 指 = std::env::var("ZT_SHOW").unwrap_or_default();
            let 列: Vec<String> = 指
                .split(',')
                .map(|x| x.trim().to_lowercase())
                .filter(|x| !x.is_empty())
                .collect();
            let 全 = 列.iter().any(|x| x == "all");
            move |名: &str| 全 || 列.iter().any(|x| x == 名)
        };

        let 停靠 = {
            let mut d = 默认停靠;
            if let Ok(s) = std::env::var("ZT_LAYOUT") {
                let 表 = [
                    停靠位::左,
                    停靠位::右,
                    停靠位::上,
                    停靠位::下,
                    停靠位::中,
                ];
                for (i, t) in s.split(',').enumerate().take(4) {
                    if let Ok(k) = t.trim().parse::<usize>() {
                        if k < 表.len() {
                            d[i] = 表[k];
                        }
                    }
                }

                if !d.contains(&停靠位::中) {
                    d[1] = 停靠位::中;
                }
            }
            d
        };
        let d = engine::Cfg::default();

        let 尺寸覆盖 = std::env::var("ZT_SIZE")
            .ok()
            .and_then(|s| s.trim().parse::<f32>().ok());
        let 共享 = Arc::new(Mutex::new(Shared::default()));
        engine::安装日志显示端(&共享);
        let mut app = Self {
            shared: 共享,

            当前页: match std::env::var("ZT_PAGE").ok().as_deref() {
                Some("edit") | Some("编辑") | Some("work") | Some("工作") => 页面::工作,
                Some("export") | Some("导出") => 页面::导出,
                _ => 页面::开始,
            },
            当前区: 区::编辑,
            导出范围: 0,
            导出组展开: [true, false, false, false],
            源信息: None,
            入点: 0,
            出点: 0,
            导出缩放: 0,
            视起: 0,
            视止: 0,
            设备已记: false,
            窗口风格: 0,
            插件态: std::sync::Arc::new(std::sync::Mutex::new(插件窗态::default())),
            插件详情态: std::array::from_fn(|_| {
                std::sync::Arc::new(std::sync::Mutex::new(0u8))
            }),
            采集窗: 要显示窗("collect") || crate::collect::service::信息采集服务::default().是否需要询问(),
            采集态: std::sync::Arc::new(std::sync::Mutex::new(采集窗态::default())),
            应用图标: None,
            图标已试: false,
            信息面板高: 96.0,
            导出拖拽: 0,
            当前工作区: String::new(),
            存档列表: crate::save::读索引(),
            当前项目: None,
            跳过下次自动存: false,

            新建窗: false,
            新建态: std::sync::Arc::new(std::sync::Mutex::new(新建窗态::default())),
            analysis: None,
            timeline: TimelineState::default(),
            selftest: SelfTest::new(),
            freeze_diff: d.freeze_diff,
            hud_thresh: d.hud_thresh,
            最短段: d.min_seg as u32,
            keep_frames: d.keep_head as u32,
            删除无效暂停: d.删除无效暂停,
            跳跃暂停反向缓冲: d.跳跃暂停反向缓冲,
            use_hud: d.use_hud,
            per_frame: d.per_frame,
            skip: d.skip,

            编码效率: 0,
            超分倍数: 0,
            插帧帧率: 0,
            导出分段: 1,
            keep_audio: true,
            音频完整导出: false,
            音频导出格式: 0,

            冻结解码: 0,
            冻结计算: 0,

            cpu线程: engine::hw::默认线程(),
            工作池: engine::hw::默认池(),

            分段数: 4,
            gpu混合: true,
            gpu段位置: 1,
            自动补下载: false,
            设置待落盘: false,
            上次设置变更: None,
            ffmpeg_mui: 探测ffmpeg_mui(),
            mui下载: None,
            mui下载_rx: None,
            dlss下载: None,
            dlss下载_rx: None,

            show_components: 要显示窗("plugins"),
            组件快照: 组件快照::default(),
            跳过去块滤波: true,
            流水线: true,
            ncc硬件: 0,
            导出硬件: 1,
            编码格式: 0,
            container: 0,
            out_name: T::参数_输出名默认.into(),
            焦点框: None,
            本帧面板区: [None; 面板::全部.len()],
            焦点面板: None,
            exporting: false,
            export_cancel: std::sync::Arc::new(
                std::sync::atomic::AtomicBool::new(false),
            ),
            export_rx: None,
            export_ok: 要显示窗("export"),
            export_report: 要显示窗("export").then(|| {
                "导出成功\n\nD:/work/out.mp4\n\n编码器：hvc1（视觉无损）\n用时：27.6 秒".to_string()
            }),
            show_scores: true,
            show_diffs: true,
            dark,
            cur: 0,
            playing: false,
            tab: 0,

            show_selftest: std::env::var("ZT_SELFTEST").is_ok()
                || std::env::var("ZT_SHOW").map(|v| v == "selftest").unwrap_or(false),
            show_about: [要显示窗("about"), false, false],
            插件详情: [false; 4],
            picker_dir: std::env::current_dir().unwrap_or_else(|_| ".".into()),
            picker_sel: None,
            log_filter: String::new(),
            tex: None,
            tex_ver: None,
            previewer: None,
            live: None,
            吞吐: 0.0,
            吞吐基准: (0.0, std::time::Instant::now()),
            播音: None,
            播放起跑: None,
            音频追帧: None,
            video: None,
            停靠,
            顺序: 面板::全部.to_vec(),
            面板尺寸: 面板::全部.map(|p| 尺寸覆盖.unwrap_or(p.默认尺寸())),
            尺寸需重置: [false; 4],
            拖动中: None,
            吸附目标: None,
            吸附候选: None,
            吸附停留: 0,
            file_rx: None,
            file_rx_是ffmpeg: false,
            picker_选exe: false,
            自检已跑过: false,
            自检已因失败弹出: false,

            参数组展开: [true, true, true, true],
            属性子页: 0,
            调试截图: std::env::var("ZT_SHOT").ok().map(|p| {
                (
                    p,
                    std::env::var("ZT_SHOT_AF")
                        .ok()
                        .and_then(|s| s.parse().ok())
                        .unwrap_or(20.0),
                    false,
                )
            }),
            焦点预置: std::env::var("ZT_FOCUS_SET").ok().and_then(|s| s.parse().ok()),
            tick刻: None,
            已居中: false,
            ff: None,
            ff_探测中: false,
            ff_rx: None,
            ff_不可用原因: String::new(),
            下载: None,
            下载_rx: None,
            ff_已检测: false,
            dump,
            open_path,
            frames_drawn: 0,
            analysis_frames: 0,
            dumped: false,
            启动时刻: std::time::Instant::now(),
            已记首帧: false,
            上次心跳: std::time::Instant::now(),
            上次窗口态: None,
            上次阶段: String::new(),
            上次进度档: 0,
            已记关闭请求: false,
            上次子窗: Vec::new(),
            上次下载档: std::collections::HashMap::new(),
            待通知分析完成: false,
        };

        app.恢复性能设置();

        if std::env::var_os("ZT_NEW").is_some() || 要显示窗("new") {
            app.新建项目();
        }

        if 要显示窗("details") {
            app.插件详情 = [true; 4];
        }

        {
            let 保活ctx = cc.egui_ctx.clone();
            std::thread::spawn(move || loop {
                std::thread::sleep(std::time::Duration::from_millis(200));
                if 子窗保活.load(std::sync::atomic::Ordering::Relaxed) {
                    保活ctx.request_repaint_of(egui::ViewportId::ROOT);
                }
            });
        }

        let 采集服务 = crate::collect::service::信息采集服务::default();
        let 采集ini存在 = !采集服务.是否需要询问();
        let 采集设 = match 采集服务.读取设置() {
            Ok(设) => 设,
            Err(错误) => {
                码::记日志(
                    码::采集配置读取失败,
                    format!("{错误}（按默认值处理）"),
                );
                crate::collect::model::采集设置::default()
            }
        };
        码::记日志(
            码::采集询问判定,
            format!(
                "ini {} · 同意={} · 邮箱={} · 已上传={}",
                if 采集ini存在 { "存在" } else { "不存在（首次询问）" },
                match 采集设.同意 {
                    0 => "未选择",
                    1 => "同意",
                    2 => "拒绝",
                    _ => "未知",
                },
                if 采集设.邮箱.trim().is_empty() { "未填" } else { "已填" },
                采集设.已上传 as u8,
            ),
        );
        if app.采集窗 {
            码::记日志(
                码::采集窗口打开,
                format!(
                    "原因：{} · 上报地址：{}",
                    if !采集ini存在 {
                        "首次启动（ini 不存在）"
                    } else {
                        "ZT_SHOW=collect 调试打开"
                    },
                    if std::env::var("ZT_COLLECT_URL").is_ok() {
                        "ZT_COLLECT_URL 覆盖"
                    } else {
                        "默认开发云"
                    },
                ),
            );
            if let Ok(阶段) = std::env::var("ZT_COLLECT_STAGE") {
                码::记日志(码::采集窗口阶段, format!("ZT_COLLECT_STAGE={阶段}（排版预览）"));
            }
        }

        码::记日志(
            码::界面初始化,
            format!(
                "页面 {} · 解码 {} / 计算 {} · 线程 {} · 分段 {} · GPU混合 {} · dump={dump}",
                app.当前页.取名称(),
                app.冻结解码,
                app.冻结计算,
                app.cpu线程,
                app.分段数,
                app.gpu混合 as u8,
            ),
        );
        app
    }

    fn 恢复性能设置(&mut self) {
        let 快照 = engine::ffmpeg_setup::配置快照();
        let 读 = |键: &str| engine::ffmpeg_setup::查询注册表键(&快照, 键);
        let 取数 = |键: &str, 上限: usize| -> Option<usize> {
            读(键).parse::<usize>().ok().filter(|v| *v <= 上限)
        };
        let 取布 = |键: &str| -> Option<bool> {
            match 读(键).as_str() {
                "0" => Some(false),
                "1" => Some(true),
                _ => None,
            }
        };

        let mut 变了 = false;
        let 取到 = |字段: &mut usize, 键: &str, 上限: usize, 变了: &mut bool| {
            if let Some(v) = 取数(键, 上限) {
                if *字段 != v {
                    *字段 = v;
                    *变了 = true;
                }
            }
        };
        let 取到布 = |字段: &mut bool, 键: &str, 变了: &mut bool| {
            if let Some(v) = 取布(键) {
                if *字段 != v {
                    *字段 = v;
                    *变了 = true;
                }
            }
        };

        取到(&mut self.冻结解码, "set_dec_hw", 1, &mut 变了);
        取到(&mut self.冻结计算, "set_calc_hw", 1, &mut 变了);
        {

            let 上限 = engine::hw::全部线程();
            if let Some(v) = 取数("set_cthreads", 上限) {
                let v = v.clamp(1, 上限);
                if self.cpu线程 != v {
                    self.cpu线程 = v;
                    变了 = true;
                }
            }
        }
        取到布(&mut self.跳过去块滤波, "set_skiplf", &mut 变了);
        {

            if let Some(v) = 取数("set_seg", 8) {
                if [0usize, 2, 3, 4, 6, 8].contains(&v) && self.分段数 != v {
                    self.分段数 = v;
                    变了 = true;
                }
            }
        }
        取到布(&mut self.gpu混合, "set_gpu_mix", &mut 变了);
        取到(&mut self.gpu段位置, "set_gpu_seg_pos", 1, &mut 变了);
        取到布(&mut self.自动补下载, "set_auto_dl", &mut 变了);
        取到(&mut self.skip, "set_skip", 3, &mut 变了);
        {
            let 上限 = engine::hw::全部线程();
            if let Some(v) = 取数("set_pool", 上限) {
                let v = v.clamp(0, 上限);
                if self.工作池 != v {
                    self.工作池 = v;
                    变了 = true;
                }
            }
        }
        取到(&mut self.ncc硬件, "set_ncc", 1, &mut 变了);
        取到布(&mut self.流水线, "set_pipeline", &mut 变了);

        取到(&mut self.导出硬件, "set_enc_hw", 3, &mut 变了);
        取到(&mut self.编码格式, "set_enc_fmt", 2, &mut 变了);
        取到(&mut self.container, "set_container", 1, &mut 变了);
        取到布(&mut self.keep_audio, "set_audio", &mut 变了);
        取到布(&mut self.音频完整导出, "set_audio_mode", &mut 变了);
        取到(&mut self.音频导出格式, "set_audio_fmt", 4, &mut 变了);
        取到(&mut self.编码效率, "set_enc_eff", 1, &mut 变了);
        取到(&mut self.超分倍数, "set_sr_scale", 2, &mut 变了);
        取到(&mut self.插帧帧率, "set_interp", 2, &mut 变了);
        取到(&mut self.导出分段, "set_cpu_seg", 3, &mut 变了);

        if 读("set_enc_eff").is_empty() && 读("set_keyframe") == "0" && self.编码效率 != 1 {
            self.编码效率 = 1;
            变了 = true;
        }

        let (解, 算) = 联动硬件(false, self.冻结计算, self.冻结解码);
        if (解, 算) != (self.冻结解码, self.冻结计算) {
            self.冻结解码 = 解;
            self.冻结计算 = 算;
            变了 = true;
        }

        if 读("perf_ver") != "2" {
            self.冻结解码 = 0;
            self.冻结计算 = 0;
            self.cpu线程 = engine::hw::默认线程();
            self.跳过去块滤波 = true;
            self.分段数 = 4;
            self.gpu混合 = true;
            self.gpu段位置 = 1;
            self.skip = 2;
            self.工作池 = engine::hw::默认池();
            self.ncc硬件 = 0;
            self.流水线 = true;
            self.导出硬件 = 1;
            变了 = true;
            码::记日志(码::性能默认已填入, "");
            self.存性能设置();
        }

        if 变了 {
            码::记日志(码::性能设置已恢复, "");
        }
        码::记日志(
            码::设置恢复详情,
            format!(
                "解码 {} / 计算 {} · 线程 {} · 跳SL {} · 分段 {} · GPU混合 {} · 池 {} · NCC {} · 流水线 {}",
                self.冻结解码,
                self.冻结计算,
                self.cpu线程,
                self.跳过去块滤波 as u8,
                self.分段数,
                self.gpu混合 as u8,
                self.工作池,
                self.ncc硬件,
                self.流水线 as u8,
            ),
        );

        if std::env::var("ZT_DUMP_SETTINGS").is_ok() {
            码::记日志(码::恢复性能设置, format!("解码={} 计算={} 线程={} 跳SL={} 分段={} GPU混合={} GPU段位={} 自动补下载={} 跳帧={} 工作池={} NCC={} 流水线={}", self.冻结解码, self.冻结计算, self.cpu线程, self.跳过去块滤波 as u8, self.分段数, self.gpu混合 as u8, self.gpu段位置, self.自动补下载 as u8, self.skip, self.工作池, self.ncc硬件, self.流水线 as u8));
            std::process::exit(0);
        }

        if self.自动补下载 && self.gpu混合 && self.ffmpeg_mui.is_none() {
            码::记日志(码::自动补下载MUI, "");
            self.开始下载mui();
        }
    }

    fn 存性能设置(&mut self) {
        self.设置待落盘 = true;
        self.上次设置变更 = Some(std::time::Instant::now());
    }

    fn 设置落盘_tick(&mut self, ctx: &egui::Context) {
        if !self.设置待落盘 {
            return;
        }
        let 安静了 = self
            .上次设置变更
            .map(|t| t.elapsed().as_millis() >= 220)
            .unwrap_or(true);
        if 安静了 {
            self.设置待落盘 = false;
            self.落盘性能设置();
        } else {

            ctx.request_repaint_after(std::time::Duration::from_millis(240));
        }
    }

    fn 落盘性能设置(&self) {
        let 布 = |b: bool| if b { "1".to_string() } else { "0".to_string() };
        let 条目: Vec<(&str, String)> = vec![
            ("set_dec_hw", self.冻结解码.to_string()),
            ("set_calc_hw", self.冻结计算.to_string()),
            ("set_cthreads", self.cpu线程.to_string()),
            ("set_skiplf", 布(self.跳过去块滤波)),
            ("set_seg", self.分段数.to_string()),
            ("perf_ver", "2".to_string()),
            ("set_gpu_mix", 布(self.gpu混合)),
            ("set_gpu_seg_pos", self.gpu段位置.to_string()),
            ("set_auto_dl", 布(self.自动补下载)),
            ("set_skip", self.skip.to_string()),
            ("set_pool", self.工作池.to_string()),
            ("set_ncc", self.ncc硬件.to_string()),
            ("set_pipeline", 布(self.流水线)),

            ("set_enc_hw", self.导出硬件.to_string()),
            ("set_enc_fmt", self.编码格式.to_string()),
            ("set_container", self.container.to_string()),
            ("set_audio", 布(self.keep_audio)),
            ("set_audio_mode", 布(self.音频完整导出)),
            ("set_audio_fmt", self.音频导出格式.to_string()),
            ("set_enc_eff", self.编码效率.to_string()),
            ("set_sr_scale", self.超分倍数.to_string()),
            ("set_interp", self.插帧帧率.to_string()),
            ("set_cpu_seg", self.导出分段.to_string()),
        ];
        match engine::ffmpeg_setup::写配置键们(&条目) {
            Ok(()) => 码::记日志(
                码::性能设置已落盘,
                format!("{} 项设置已写盘", 条目.len()),
            ),
            Err(错误原因) => 码::记日志(码::设置落盘失败, 错误原因),
        }
    }

    fn 构建引擎配置(&self, _fps: f32) -> engine::Cfg {
        engine::Cfg {
            freeze_diff: self.freeze_diff,
            hud_thresh: self.hud_thresh,
            min_seg: self.最短段 as usize,

            keep_head: self.keep_frames as usize,
            keep_tail: self.keep_frames as usize,
            删除无效暂停: self.删除无效暂停,
            跳跃暂停反向缓冲: self.跳跃暂停反向缓冲,
            use_hud: self.use_hud,
            per_frame: self.per_frame,
            skip: self.skip.min(3),

            跳帧判据: engine::跳帧判据::状态窗口,
            跳帧子步长: 1,
            冻结解码: engine::hw::解码硬件表
                .get(self.冻结解码)
                .copied()
                .unwrap_or(engine::hw::解码硬件::CPU),
            冻结计算: engine::hw::计算硬件表
                .get(self.冻结计算)
                .copied()
                .unwrap_or(engine::hw::计算硬件::CPU),
            cpu线程: self.cpu线程,
            跳过去块滤波: self.跳过去块滤波,
            流水线: self.流水线,

            合并链: true,
            ncc硬件: self.ncc硬件,
            工作池: self.工作池,

            分片段数: self.分段数,

            gpu段数: if self.gpu混合 { 1 } else { 0 },
            gpu中后段: self.gpu段位置 == 1,
            ffmpeg_mui: self.ffmpeg_mui.clone(),
        }
    }

    fn start_real(&mut self, path: &str) {
        码::静默记日志(码::分析开始, format!("{path}"));

        let 分析参数快照 = [
            format!("解码={}", self.冻结解码),
            format!("计算={}", self.冻结计算),
            format!("线程={}", self.cpu线程),
            format!("跳SL={}", self.跳过去块滤波 as u8),
            format!("分段={}", self.分段数),
            format!("GPU混合={}", self.gpu混合 as u8),
            format!("GPU段位={}", self.gpu段位置),
            format!("跳帧={}", self.skip),
            format!("池={}", self.工作池),
            format!("NCC={}", self.ncc硬件),
            format!("流水线={}", self.流水线 as u8),
            format!("自动补下载={}", self.自动补下载 as u8),
        ]
        .join(" ");
        码::静默记日志(码::分析参数快照, format!("{分析参数快照}"));
        let ff = match engine::decode::resolve_ffmpeg("") {
            Some(p) => p,
            None => {

                码::记日志(码::未找到ffmpeg, "");
                return;
            }
        };
        {
            let mut s = self.shared.lock().unwrap_or_else(|e| e.into_inner());
            s.result = None;
            s.日志行.clear();
        }
        self.analysis = None;
        self.cur = 0;
        self.live = None;
        self.吞吐 = 0.0;
        self.吞吐基准 = (0.0, std::time::Instant::now());
        码::记日志(码::启动参数快照, T::拼装日志_ffmpeg路径(&ff));
        match engine::hud::Detector::load() {
            Ok(d) => 码::记日志(码::启动参数快照, T::拼装日志_模板清单(&d.describe_templates())),
            Err(e) => 码::记日志(码::模板加载失败, format!("{}: {e}", crate::log_text::日志_模板加载失败)),
        }

        let fps = 30.0f32;
        let cfg = self.构建引擎配置(fps);
        码::记日志(码::启动参数快照, T::拼装日志_判据参数(
                cfg.freeze_diff,
                cfg.hud_thresh,
                if cfg.per_frame { T::模式_逐帧 } else { T::模式_段级 },
            ));

        self.源信息 = Some(engine::decode::probe_source_video(&ff, path));

        self.重置导出范围();

        self.previewer = Some(engine::preview::Previewer::new(ff.clone(), path.to_string(), fps));
        self.video = Some(path.to_string());

        self.设置播放(false);
        engine::spawn_real(self.shared.clone(), path.to_string(), ff, fps, cfg);
        self.selftest.mark("后台线程 + 进度回传", "真实 ffmpeg 任务");
    }

    fn 开始导出(&mut self) {
        码::记日志(码::开始导出, format!("开始导出：格式{} · 硬件{}", self.编码格式, self.导出硬件), );

        let 导出参数快照 = [
            format!("格式={}", self.编码格式),
            format!("硬件={}", self.导出硬件),
            format!("容器={}", self.container),
            format!("音频={}", self.keep_audio as u8),
            format!("音频格式={}", self.音频导出格式),
            format!("范围={}", self.导出范围),
            format!("缩放={}", self.导出缩放),
        ]
        .join(" ");
        码::静默记日志(码::导出参数快照, format!("{导出参数快照}"));
        let Some(arc) = self.analysis.as_ref() else {
            return;
        };
        let 视频 = match self.video.clone() {
            Some(v) => v,
            None => {
                码::记日志(码::没有可导出源视频, "");
                return;
            }
        };
        let ff = match engine::decode::resolve_ffmpeg("") {
            Some(p) => p,
            None => {
                码::记日志(码::未找到ffmpeg, "");
                return;
            }
        };

        let mut 区间 = engine::export::保留区间(&arc.states, arc.frames);

        if self.导出范围 == 1 {
            let (起, 止) = self.生效范围(arc.frames);
            区间 = 区间
                .iter()
                .filter_map(|(s, e)| {
                    let s2 = (*s).max(起);
                    let e2 = (*e).min(止);
                    (e2 > s2).then_some((s2, e2))
                })
                .collect();
        }
        if 区间.is_empty() {
            码::记日志(码::导出失败, format!("{}", crate::log_text::导出失败_无保留区间));
            码::记日志(码::导出失败, crate::log_text::导出失败_无保留区间);
            return;
        }

        let 源目录 = std::path::Path::new(&视频)
            .parent()
            .map(|p| p.to_path_buf())
            .unwrap_or_else(|| std::path::PathBuf::from("."));
        let 输出 = 源目录.join(&self.out_name);

        let 参 = engine::export::选项 {
            视频,
            输出,
            fps: arc.fps,
            区间,
            导出硬件: self.导出硬件,
            编码格式: self.编码格式,
            容器: self.container,
            要音频: self.keep_audio,
            音频完整导出: self.音频完整导出,
            音频导出格式: self.音频导出格式,
            编码效率: engine::export::编码效率表
                .get(self.编码效率)
                .copied()
                .unwrap_or_default(),
            超分倍数: self.超分倍数,
            插帧帧率: self.插帧帧率,
            cpu分段: self.导出分段 + 1,
        };

        self.exporting = true;
        self.export_report = None;
        self.吞吐 = 0.0;
        self.吞吐基准 = (0.0, std::time::Instant::now());
        self.export_cancel
            .store(false, std::sync::atomic::Ordering::Relaxed);
        let (tx, rx) = std::sync::mpsc::channel();
        self.export_rx = Some(rx);
        let 共享状态 = self.shared.clone();
        {
            let mut g = 共享状态.lock().unwrap_or_else(|e| e.into_inner());
            g.progress = 0.0;
            g.stage = crate::log_text::阶段_导出准备.into();
        }
        engine::export::spawn(共享状态, 参, ff, tx);
        self.selftest.mark("导出（trim+concat）", "已启动后台导出");
    }

    fn 检测ffmpeg(&mut self) {
        if self.ff_探测中 {
            return;
        }
        self.ff_探测中 = true;
        let 候选: Vec<String> = engine::ffmpeg_setup::收集候选("")
            .into_iter()
            .filter(|c| c == "ffmpeg" || std::path::Path::new(c).exists())
            .collect();

        for c in &候选 {
            码::记日志(码::ffmpeg候选核查, T::拼装日志_ffmpeg候选(c, "待核查"));
        }

        engine::ffmpeg_setup::清理残留();

        engine::ffmpeg_setup::迁移旧位文件();
        let _ = 候选;

        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let r = engine::ffmpeg_setup::找一个能用的("");
            let _ = tx.send(r);
        });
        self.ff_rx = Some(rx);
    }

    fn 开始下载(&mut self) {
        if self.下载.is_some() {
            return;
        }
        self.下载 = Some((0, 0, T::ffmpeg_检测中.to_string()));
        let (tx, rx) = std::sync::mpsc::channel::<T::下载消息>();
        let tx2 = tx.clone();
        std::thread::spawn(move || {
            let 目标 = engine::ffmpeg_setup::目标路径();
            let mut 报 = |已: u64, 总: u64| {
                let _ = tx.send(T::下载消息::进度(已, 总));
            };
            match engine::ffmpeg_setup::下载文件(&目标, &mut 报) {
                Ok((源, 路径)) => {
                    let 摘要 = engine::ffmpeg_setup::核查缓存(&路径.to_string_lossy())
                        .map(|a| a.摘要())
                        .unwrap_or_else(|| crate::engine::ffmpeg_setup::核查_齐备.to_string());
                    let _ = tx2.send(T::下载消息::完成(源, 摘要));
                }
                Err(e) => {
                    let _ = tx2.send(T::下载消息::失败(e));
                }
            }
        });
        self.下载_rx = Some(rx);
    }

    fn 开始下载mui(&mut self) {
        码::记日志(码::下载MUI, "");
        if self.mui下载.is_some() {
            return;
        }
        self.mui下载 = Some((0, 0));
        码::记日志(码::开始下载MUI组件, "");
        let (tx, rx) = std::sync::mpsc::channel::<T::MUI下载消息>();
        std::thread::spawn(move || {
            let r = {
                let mut 报 = |已: u64, 总: u64| {
                    let _ = tx.send(T::MUI下载消息::进度(已, 总));
                };
                engine::ffmpeg_setup::下载mui(&mut 报)
            };
            let _ = match r {
                Ok(p) => tx.send(T::MUI下载消息::完成(p)),
                Err(e) => tx.send(T::MUI下载消息::失败(e)),
            };
        });
        self.mui下载_rx = Some(rx);
    }

    fn 开始下载dlss缺失(&mut self) {
        let 缺: Vec<&'static str> = [engine::dlss::帧生成引擎名, engine::dlss::DLAA引擎名]
            .into_iter()
            .filter(|n| !engine::dlss::本地帧生成引擎(n).is_file())
            .collect();
        self.开始下载dlss引擎们(缺);
    }

    fn 开始下载dlss引擎们(&mut self, 名们: Vec<&'static str>) {
        if self.dlss下载.is_some() {
            return;
        }
        let 缺: Vec<&'static str> = 名们
            .into_iter()
            .filter(|n| !engine::dlss::本地帧生成引擎(n).is_file())
            .collect();
        if 缺.is_empty() {
            return;
        }
        self.dlss下载 = Some((缺[0].to_string(), 0, 0));
        码::记日志(码::开始下载AI引擎, "");
        let (tx, rx) = std::sync::mpsc::channel::<T::DLSS下载消息>();
        std::thread::spawn(move || {
            for 名 in 缺 {
                let mut 报 = |已: u64, 总: u64| {
                    let _ = tx.send(T::DLSS下载消息::进度(名.to_string(), 已, 总));
                };
                match engine::dlss::下载引擎(名, &mut 报) {
                    Ok(p) => {
                        let _ = tx.send(T::DLSS下载消息::完成(名.to_string(), p));
                    }
                    Err(e) => {
                        let _ = tx.send(T::DLSS下载消息::失败(名.to_string(), e));
                        break;
                    }
                }
            }
        });
        self.dlss下载_rx = Some(rx);
    }

    fn dlss_tick(&mut self, ctx: &egui::Context) {
        let mut 消息集 = Vec::new();
        let mut 清 = false;
        if let Some(rx) = &self.dlss下载_rx {
            loop {
                match rx.try_recv() {
                    Ok(m) => 消息集.push(m),
                    Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                        清 = true;
                        break;
                    }
                    Err(std::sync::mpsc::TryRecvError::Empty) => break,
                }
            }
        }
        for m in 消息集 {
            match m {
                T::DLSS下载消息::进度(名, 已, 总) => {
                    self.记下载进度(&名, 已, 总);
                    self.dlss下载 = Some((名, 已, 总));
                    ctx.request_repaint_after(std::time::Duration::from_millis(80));
                }
                T::DLSS下载消息::完成(名, p) => {
                    self.上次下载档.remove(&名);
                    码::记日志(码::组件下载进度, format!("组件 {名} 就位：{}", p.display()));
                    self.dlss下载 = None;
                    if self.show_components {
                        self.刷新组件快照();
                    }
                }
                T::DLSS下载消息::失败(名, e) => {
                    self.上次下载档.remove(&名);
                    码::记日志(码::组件下载失败, format!("组件 {名} 下载/就位失败：{e}"));
                    self.dlss下载 = None;
                }
            }
        }
        if 清 {
            self.dlss下载_rx = None;
        }
        if self.dlss下载.is_some() {
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
        }
    }

    fn 刷新组件快照(&mut self) {
        码::记日志(码::刷新组件快照, "");
        use engine::dlss;
        let 版本串 = |p: &std::path::Path| -> String {
            dlss::读文件版本(p)
                .map(|v| format!("{}.{}.{}", v.0, v.1, v.2))
                .unwrap_or_default()
        };
        let 帧生成路径 = dlss::本地帧生成引擎(dlss::帧生成引擎名);
        let dlaa路径 = dlss::本地帧生成引擎(dlss::DLAA引擎名);
        self.组件快照 = 组件快照 {
            mui: self.ffmpeg_mui.is_some(),
            帧生成: 帧生成路径.is_file().then(|| 版本串(&帧生成路径)),
            dlaa: dlaa路径.is_file().then(|| 版本串(&dlaa路径)),
            dlisr: dlss::本地引擎().is_file(),
            核心: dlss::系统核心路径().is_some(),
            工具zt: dlss::本地帧生成引擎(dlss::帧生成工具名).is_file(),
            工具超分: crate::paths::依赖目录()
                .join(dlss::工具名)
                .is_file(),
        };
    }

    fn 同步插件态(&self, g: &mut 插件窗态) {
        g.态[0] = if self.mui下载.is_some() {
            2
        } else if self.组件快照.mui {
            0
        } else {
            1
        };
        g.进度[0] = self.mui下载.unwrap_or((0, 0));
        g.态[3] = 3;
        g.核心 = self.组件快照.核心;
        for i in 1..=2usize {
            let 组成 = if i == 1 {
                engine::dlss::CUDA插件组成
            } else {
                engine::dlss::DLSS插件组成
            };
            let 缺 = engine::dlss::插件缺失项(组成);
            let 进度 = self
                .dlss下载
                .as_ref()
                .filter(|(n, _, _)| 组成.iter().any(|(_, f)| f == n))
                .map(|(_, 已, 总)| (*已, *总));
            g.态[i] = match 进度 {
                Some(_) => 2,
                None if 缺.is_empty() => 0,
                None => 1,
            };
            g.进度[i] = 进度.unwrap_or((0, 0));
        }
    }

    fn 开始下载插件(&mut self, 组成: &'static [(&'static str, &'static str)]) {
        let 首 = 组成.first().map(|(n, _)| *n).unwrap_or("?");
        码::记日志(码::下载插件开始, format!("{首}"));
        if self.dlss下载.is_some() {
            return;
        }
        let 缺: Vec<&'static str> = engine::dlss::插件缺失项(组成);
        if 缺.is_empty() {
            return;
        }
        self.dlss下载 = Some((缺[0].to_string(), 0, 0));
        码::记日志(码::组件下载进度, format!("开始下载插件组件（{} 项缺失，可断点续传）……", 缺.len()));
        let (tx, rx) = std::sync::mpsc::channel::<T::DLSS下载消息>();
        std::thread::spawn(move || {
            for 名 in 缺 {
                let mut 报 = |已: u64, 总: u64| {
                    let _ = tx.send(T::DLSS下载消息::进度(名.to_string(), 已, 总));
                };

                match engine::dlss::获取插件项(名, &mut 报) {
                    Ok(p) => {
                        let _ = tx.send(T::DLSS下载消息::完成(名.to_string(), p));
                    }
                    Err(e) => {
                        let _ = tx.send(T::DLSS下载消息::失败(名.to_string(), e));
                        break;
                    }
                }
            }
        });
        self.dlss下载_rx = Some(rx);
    }

    fn toggle_segment(&mut self, i: usize) {        let Some(arc) = self.analysis.as_mut() else {
            return;
        };
        let a = Arc::make_mut(arc);
        if i >= a.segments.len() {
            return;
        }
        let cur = engine::segment_state(a, i);
        let next = if cur == engine::FRAME_AUTO_DEL {
            engine::FRAME_MANUAL_KEEP
        } else {
            engine::FRAME_AUTO_DEL
        };
        let (s, e) = (a.segments[i].start, a.segments[i].end);
        let n = a.states.len();
        for f in s..e.min(n) {
            a.states[f] = next;
        }
        self.selftest.mark("右键上下文菜单", "已翻转段状态");

        self.更新存档();
    }

    fn open_system_dialog(&mut self) {
        码::静默记日志(码::系统对话框, "打开系统文件对话框");
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let r = rfd::FileDialog::new()
                .add_filter("视频", &["mp4", "mkv", "mov", "avi", "flv", "ts", "m4s"])
                .pick_file();
            let _ = tx.send(r);
        });
        self.file_rx = Some(rx);
        self.file_rx_是ffmpeg = false;
    }

    fn 选ffmpeg(&mut self) {
        if self.file_rx.is_some() {
            return;
        }
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let r = rfd::FileDialog::new()
                .set_title(T::ffmpeg_自定义标题)

                .add_filter("ffmpeg.exe", &["exe"])
                .pick_file();
            let _ = tx.send(r);
        });
        self.file_rx = Some(rx);

        self.file_rx_是ffmpeg = true;
    }

    fn 参数面板内容(&mut self, ui: &mut egui::Ui) {

        ui.add_space(2.0);
        ui.horizontal(|ui| {
            ui.selectable_value(&mut self.属性子页, 0, T::子面板_元数据);
            ui.selectable_value(&mut self.属性子页, 1, T::子面板_参数);
        });
        crate::theme::内部分隔线(ui);

        match self.属性子页 {
            0 => {
                egui::ScrollArea::vertical()
                    .id_salt("属性页_元数据")
                    .auto_shrink([false, false])
                    .show(ui, |ui| self.属性_元数据列(ui));
            }
            _ => {
                egui::ScrollArea::vertical()
                    .id_salt("属性页_参数")
                    .auto_shrink([false, false])
                    .show(ui, |ui| self.属性_参数列(ui));
            }
        }
    }

    fn 导出设置_复用器(&mut self, ui: &mut egui::Ui) {
        {
            let 名: Vec<&str> =
                engine::export::容器表.iter().map(|c| c.名称).collect();
            let 说: Vec<&str> =
                engine::export::容器表.iter().map(|c| c.说明).collect();
            if let Some(i) = crate::theme::属性下拉(
                ui,
                "容器格式",
                &名,
                self.container,
                &说,
                T::说明_容器,
                false,
                &[],
            ) {
                self.container = i;

                let 新扩展 = engine::export::容器表[i].扩展名;
                let p = std::path::Path::new(&self.out_name);
                let 干 = p.file_stem().map(|s| s.to_string_lossy().into_owned());
                if let Some(干) = 干 {
                    self.out_name = format!("{干}.{新扩展}");
                }
                self.存性能设置();
            }
        }
    }

    fn 重置导出范围(&mut self) {
        let 调试 = std::env::var("ZT_RANGE").ok().and_then(|v| {
            let p: Vec<usize> = v.split(',').filter_map(|x| x.trim().parse().ok()).collect();
            (p.len() == 2).then(|| (p[0], p[1]))
        });
        match 调试 {
            Some((a, b)) => {
                self.导出范围 = 1;
                self.入点 = a;
                self.出点 = b;
            }
            None => {
                self.导出范围 = 0;
                self.入点 = 0;
                self.出点 = 0;
            }
        }

        self.导出缩放 = std::env::var("ZT_ZOOM")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(0);
        self.视起 = 0;
        self.视止 = 0;
    }

    fn 生效范围(&self, 帧数: usize) -> (usize, usize) {
        if 帧数 == 0 {
            return (0, 0);
        }
        if self.导出范围 == 0 {
            return (0, 帧数);
        }
        let a = self.入点.min(帧数 - 1);
        let b = if self.出点 == 0 {
            帧数
        } else {
            self.出点.min(帧数)
        };
        (a, b.max(a + 1).min(帧数))
    }

    fn 时间轴视窗(&self, 帧数: usize) -> (usize, usize) {
        if 帧数 == 0 {
            return (0, 0);
        }
        let 长 = self.视止.saturating_sub(self.视起);
        if 长 >= 4 && self.视止 <= 帧数 {
            return (self.视起, self.视止);
        }
        (0, 帧数)
    }

    fn 设缩放档(&mut self, 档: usize, 帧数: usize) {
        if 帧数 == 0 || 档 > 3 {
            return;
        }
        self.导出缩放 = 档;
        if 档 == 0 {
            self.视起 = 0;
            self.视止 = 0;
            return;
        }
        let 倍 = [1usize, 2, 4, 8][档];
        let 长 = (帧数 / 倍).max(8).min(帧数);
        let (起, 止) = self.生效范围(帧数);
        let 心 = ((起 + 止) / 2).min(帧数 - 1);
        let a = 心.saturating_sub(长 / 2).min(帧数 - 长);
        self.视起 = a;
        self.视止 = a + 长;
    }

    fn 导出设置_常规(&mut self, ui: &mut egui::Ui) {

        crate::theme::属性文本行(ui, T::导出_输出文件名, &mut self.out_name);
    }

    fn 导出设置_性能(&mut self, ui: &mut egui::Ui) {

        let 名: Vec<&str> = vec!["1", "2", "3", "4"];
        if let Some(i) = crate::theme::属性下拉(
            ui,
            T::参数_CPU分段行,
            &名,
            self.导出分段,
            &[],
            T::说明_CPU分段,
            false,
            &[],
        ) {
            self.导出分段 = i;
            self.selftest.mark("CPU 分段选择", 名[i]);
            self.存性能设置();
        }
    }

    fn 取视频名(&self) -> String {
        let 全 = self
            .analysis
            .as_ref()
            .map(|a| a.source.as_str())
            .unwrap_or("");
        let 名 = std::path::Path::new(全)
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("");
        if 名.is_empty() {
            T::预览_标题.to_owned()
        } else {
            名.to_owned()
        }
    }

    fn 操作面板内容(&mut self, ui: &mut egui::Ui) {
        ui.scope(|ui| {
            ui.horizontal(|ui| {
                ui.selectable_value(&mut self.tab, 0, T::标签_暂停段列表);
                ui.selectable_value(&mut self.tab, 1, T::标签_事件日志);
                ui.selectable_value(&mut self.tab, 2, T::标签_自检清单);
                self.selftest.mark("标签页选择 SelectableLabel", "3 个标签");
            });
            crate::theme::内部分隔线(ui);

            match self.tab {
                0 => self.segments_table(ui),
                1 => self.log_view(ui),
                _ => self.selftest.show(ui),
            }
        });
    }

    fn 设置播放(&mut self, 播: bool) {

        if self.playing != 播 {
            let 有音轨 = self
                .analysis
                .as_ref()
                .map(|分析| !分析.响度.is_empty())
                .unwrap_or(false);
            码::记日志(
                码::播放状态,
                format!(
                    "{} · 帧 {} · 音轨 {}",
                    if 播 { "播放" } else { "暂停" },
                    self.cur,
                    if 有音轨 { "有" } else { "无" },
                ),
            );
        }
        self.playing = 播;
        if 播 {
            self.音频追帧 = None;
            self.启动播音(self.cur);
        } else {
            self.播音 = None;
            self.播放起跑 = None;
            self.音频追帧 = None;
        }
    }

    fn 启动播音(&mut self, 起帧: usize) {
        self.播音 = None;
        self.播放起跑 = None;
        let (有音频, fps) = match self.analysis.as_ref() {
            Some(a) => (!a.响度.is_empty(), if a.fps > 0.0 { a.fps } else { 30.0 }),
            None => (false, 30.0),
        };
        let Some(视频) = self.video.clone() else {
            码::记日志(码::播放源, format!("起帧 {起帧} · 无视频 → 墙钟兜底"));
            self.播放起跑 = Some((std::time::Instant::now(), 起帧));
            return;
        };
        if !有音频 {

            码::记日志(码::播放源, format!("起帧 {起帧} · 无音轨 → 墙钟兜底"));
            self.播放起跑 = Some((std::time::Instant::now(), 起帧));
            return;
        }
        let ff = self.ff.clone().or_else(|| engine::decode::resolve_ffmpeg(""));
        let Some(ff) = ff else {
            码::记日志(码::播放源, format!("起帧 {起帧} · 无 ffmpeg → 墙钟兜底"));
            self.播放起跑 = Some((std::time::Instant::now(), 起帧));
            return;
        };
        match engine::audio::播音::起(&ff, &视频, fps, 起帧) {
            Ok(b) => {
                码::记日志(码::播放源, format!("起帧 {起帧} · 音频会话已开启（{fps:.2} fps）"));
                self.播音 = Some(b)
            }
            Err(e) => {
                码::记日志(码::音频链降级, crate::ui_text::拼装日志_音频降级(&e));
                码::记日志(码::播放源, format!("起帧 {起帧} · 音频失败 → 墙钟兜底"));
                self.播放起跑 = Some((std::time::Instant::now(), 起帧));
            }
        }
    }

    fn handle_dropped(&mut self, ctx: &egui::Context) {
        let dropped: Vec<String> = ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .map(|f| f.path().to_string_lossy().to_string())
                .collect()
        });
        if let Some(p) = dropped.first() {
            码::记日志(码::拖入文件, format!(" {p}"));
            let p = p.clone();
            if self.新建窗 {

                {
                    let mut g = self.新建态.lock().unwrap_or_else(|e| e.into_inner());
                    g.源 = p;
                    if g.名称.trim().is_empty() {
                        g.名称 = 文件名主干(&g.源);
                    }
                }
                self.selftest.mark("文件拖放", "已填入新建项目");
                return;
            }
            self.start_real(&p);
            self.selftest.mark("文件拖放", "已接收拖入文件");
        }
    }
}

impl 停靠位 {

    #[allow(dead_code)]
    pub fn 取区域(self, 全: egui::Rect, 边: f32) -> egui::Rect {
        let w = 全.width();
        let h = 全.height();
        match self {
            停靠位::左 => egui::Rect::from_min_size(全.min, egui::vec2(w * 边, h)),
            停靠位::右 => egui::Rect::from_min_size(
                egui::pos2(全.right() - w * 边, 全.top()),
                egui::vec2(w * 边, h),
            ),
            停靠位::上 => egui::Rect::from_min_size(全.min, egui::vec2(w, h * 边)),
            停靠位::下 => egui::Rect::from_min_size(
                egui::pos2(全.left(), 全.bottom() - h * 边),
                egui::vec2(w, h * 边),
            ),

            停靠位::中 => egui::Rect::from_min_max(
                egui::pos2(全.left() + w * 边, 全.top() + h * 边),
                egui::pos2(全.right() - w * 边, 全.bottom() - h * 边),
            ),
        }
    }

    #[allow(dead_code)]
    pub fn 判断命中(全: egui::Rect, 边: f32, pos: egui::Pos2) -> 停靠位 {

        let 上带 = 全.top() + 全.height() * 边;
        let 下带 = 全.bottom() - 全.height() * 边;
        let 左带 = 全.left() + 全.width() * 边;
        let 右带 = 全.right() - 全.width() * 边;

        let 在上下 = pos.y < 上带 || pos.y > 下带;
        let 在左右 = pos.x < 左带 || pos.x > 右带;

        if 在上下 && 在左右 {
            let 竖 = if pos.y < 上带 {
                上带 - pos.y
            } else {
                pos.y - 下带
            };
            let 横 = if pos.x < 左带 {
                左带 - pos.x
            } else {
                pos.x - 右带
            };
            return if 竖 >= 横 {
                if pos.y < 上带 { 停靠位::上 } else { 停靠位::下 }
            } else if pos.x < 左带 {
                停靠位::左
            } else {
                停靠位::右
            };
        }
        if 在上下 {
            return if pos.y < 上带 { 停靠位::上 } else { 停靠位::下 };
        }
        if 在左右 {
            return if pos.x < 左带 { 停靠位::左 } else { 停靠位::右 };
        }
        停靠位::中
    }
}

impl App {

    fn 该位的面板(&self, 位: 停靠位) -> Vec<面板> {
        self.顺序
            .iter()
            .copied()
            .filter(|p| self.停靠[p.序号()] == 位)
            .collect()
    }

    fn 停靠面板到(&mut self, p: 面板, 位: 停靠位) {
        let 旧位 = self.停靠[p.序号()];
        if 旧位 == 位 {
            return;
        }
        self.停靠[p.序号()] = 位;
        if self.该位的面板(停靠位::中).is_empty() {
            self.停靠[p.序号()] = 旧位;
            return;
        }
        self.顺序.retain(|q| *q != p);
        self.顺序.insert(0, p);

        self.面板尺寸[p.序号()] = p.默认尺寸();
        self.尺寸需重置[p.序号()] = true;
    }

    fn 后续最小和(&self, p: 面板, 位: 停靠位) -> f32 {
        let at = self.顺序.iter().position(|q| *q == p);
        match at {
            None => 0.0,
            Some(i) => self.顺序[i + 1..]
                .iter()
                .filter(|q| self.停靠[q.序号()] == 位)
                .map(|q| q.最小尺寸(位))
                .sum(),
        }
    }

    fn 绘制面板体(&mut self, ui: &mut egui::Ui, p: 面板) {
        self.绘制面板头(ui, p);

        if p == 面板::预览 {
            self.预览面板内容(ui);
        } else if p == 面板::操作 {
            self.操作面板内容(ui);
        } else if p == 面板::参数 {

            self.参数面板内容(ui);
        } else {
            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.set_min_width(ui.available_width());

                    self.时间面板内容(ui);
                });
        }
    }

    fn 绘制单面板(&mut self, ui: &mut egui::Ui, p: 面板, 位: 停靠位) {
        let id = egui::Id::new(("面板", p.序号()));
        let 最小 = p.最小尺寸(位);

        let 可用 = if 位.判断是否侧边() {
            ui.available_width()
        } else {
            ui.available_height()
        };

        let 上限 = (可用 - self.后续最小和(p, 位)).max(最小);
        let 尺寸 = self.面板尺寸[p.序号()].clamp(最小, 上限);

        if self.尺寸需重置[p.序号()] {
            let ctx = ui.ctx().clone();
            ctx.data_mut(|d| {
                d.remove::<egui::containers::panel::PanelState>(id);
            });
            self.尺寸需重置[p.序号()] = false;
        }

        let panel = match 位 {
            停靠位::左 => egui::Panel::left(id),
            停靠位::右 => egui::Panel::right(id),
            停靠位::上 | 停靠位::中 => egui::Panel::top(id),
            停靠位::下 => egui::Panel::bottom(id),
        }
        .resizable(true)
        .default_size(尺寸)
        .min_size(最小)
        .max_size(上限);

        let 区 = panel.show(ui, |ui| self.绘制面板体(ui, p));

        self.本帧面板区[p.序号()] = Some(区.response.rect);

        let 根层 = ui.layer_id();
        self.应用面板焦点(ui.ctx(), p, 区.response.rect, 根层);
    }

    fn 应用面板焦点(
        &mut self,
        ctx: &egui::Context,
        p: 面板,
        区: egui::Rect,
        根层: egui::LayerId,
    ) {

        let 点 = ctx.input(|i| {
            if i.pointer.any_click() {
                i.pointer.interact_pos()
            } else {
                None
            }
        });
        if let Some(pt) = 点 {

            let 顶层 = ctx.layer_id_at(pt);

            let 打在浮层上 = 顶层.is_some() && 顶层 != Some(根层);

            if std::env::var("ZT_FOCUS").is_ok() {
                码::记日志(
                    码::焦点调试,
                    format!(
                        "焦点：pt={pt:?} 顶层={顶层:?} 根层={根层:?} 区={区:?} 含={}",
                        区.contains(pt)
                    ),
                );
            }
            if !打在浮层上 && 区.contains(pt) {

                self.焦点面板 = Some(p);
            }
        }

        if self.焦点面板 == Some(p) {
            self.焦点框 = Some((根层, 区));
        }
    }

    fn 绘制中央区(&mut self, ui: &mut egui::Ui) {
        let 中央 = self.该位的面板(停靠位::中);
        let n = 中央.len();
        if n == 0 {
            return;
        }
        for (k, p) in 中央.into_iter().enumerate() {
            if k + 1 < n {
                self.绘制单面板(ui, p, 停靠位::中);
            } else {

                let 区 = egui::CentralPanel::default_margins().show(ui, |ui| {
                    ui.set_min_height(p.最小尺寸(停靠位::中));
                    self.绘制面板体(ui, p)
                });
                self.本帧面板区[p.序号()] = Some(区.response.rect);

                let 根层 = ui.layer_id();
                self.应用面板焦点(ui.ctx(), p, 区.response.rect, 根层);
            }
        }
    }

    fn 绘制状态栏(&mut self, ui: &mut egui::Ui) {
        egui::Panel::bottom("状态栏_固定")
            .show_separator_line(false)
            .exact_size(28.0)
            .show(ui, |ui| {

                ui.vertical_centered(|ui| self.状态栏内容(ui));
            });
    }

    fn 新建项目(&mut self) {
        {
            let mut g = self.新建态.lock().unwrap_or_else(|e| e.into_inner());
            g.名称.clear();
            g.源.clear();
            g.错误.clear();
            g.动作 = 0;
            g.亚克力试过 = false;
            g.深色 = self.dark;
            g.宽已算 = false;
            g.要开 = true;
        }
        self.新建窗 = true;
    }

    fn 打开存档(&mut self, 名: &str) {
        码::记日志(码::打开存档, format!("{名}"));
        match crate::save::读(名) {
            Ok(sv) => {
                if !std::path::Path::new(&sv.源).exists() {

                    crate::notify::发送系统通知(码::存档源丢失, format!("存档「{}」的源视频找不到了：{}", sv.名, sv.源));
                }
                let a = crate::save::转分析(&sv);
                {
                    let mut g = self.shared.lock().unwrap_or_else(|e| e.into_inner());
                    g.result = Some(a);
                    g.running = false;
                }

                if std::path::Path::new(&sv.源).exists() {
                    self.video = Some(sv.源.clone());
                    if let Some(ff) = engine::decode::resolve_ffmpeg("") {
                        self.源信息 = Some(engine::decode::probe_source_video(&ff, &sv.源));
                        self.重置导出范围();
                        self.previewer = Some(engine::preview::Previewer::new(
                            ff,
                            sv.源.clone(),
                            if sv.帧率 > 0.0 { sv.帧率 } else { 30.0 },
                        ));
                    }
                }

                self.analysis = None;
                self.跳过下次自动存 = true;
                self.当前项目 = Some(sv.名.clone());
                self.当前工作区 = sv.工作区.clone();
                self.cur = 0;

                if std::env::var_os("ZT_PAGE").is_none() {
                    码::记日志(码::切换页面, "工作页");
                    self.当前页 = 页面::工作;
                }
                self.open_path = None;
                码::记日志(码::存档打开详情, format!("已打开存档：{}（{} 帧）", sv.名, sv.帧数));
            }
            Err(e) => 码::记日志(码::存档操作失败, format!("打开存档失败：{e}")),
        }
    }

    fn 分析后存盘(&mut self) {
        if self.跳过下次自动存 {
            self.跳过下次自动存 = false;
            return;
        }
        let 结果 = {
            let Some(a) = self.analysis.as_deref() else {
                return;
            };
            let 名 = self
                 .当前项目
                .clone()
                .unwrap_or_else(|| 文件名主干(&a.source));
            let r = crate::save::存(&名, &self.当前工作区, a);
            (名, r)
        };
        match 结果 {
            (名, Ok(p)) => {
                self.当前项目 = Some(名);
                码::静默记日志(码::存档已保存, format!("{}", p.display()));
                self.刷新存档索引();
            }
            (_, Err(e)) => 码::记日志(码::存档保存失败, format!("{e}")),
        }
    }

    fn 更新存档(&mut self) {
        let 结果 = {
            let (Some(名), Some(a)) = (self.当前项目.clone(), self.analysis.as_deref()) else {
                return;
            };
            (名.clone(), crate::save::存(&名, &self.当前工作区, a))
        };
        match 结果 {
            (_, Ok(_)) => self.刷新存档索引(),
            (_, Err(e)) => 码::记日志(码::存档操作失败, format!("更新存档失败：{e}")),
        }
    }

    fn 刷新存档索引(&mut self) {
        self.存档列表 = crate::save::读索引();
    }

    fn 导出设置组(&mut self, ui: &mut egui::Ui, i: usize, 名: &str) {
        let (切, 重) = crate::theme::属性组头(ui, 名, self.导出组展开[i]);
        if 切 {
            self.导出组展开[i] = !self.导出组展开[i];
        }
        if 重 {
            match i {
                0 => {
                    self.编码格式 = 0;
                    self.导出硬件 = 1;
                    self.编码效率 = 0;
                    self.超分倍数 = 0;
                    self.插帧帧率 = 0;
                }
                1 => {
                    self.keep_audio = true;
                    self.音频完整导出 = false;
                    self.音频导出格式 = 0;
                }
                2 => self.导出分段 = 1,
                _ => self.container = 0,
            }
            self.存性能设置();
        }
        if !self.导出组展开[i] {
            return;
        }
        match i {
            0 => self.导出设置_视频(ui),
            1 => self.导出设置_音频(ui),
            2 => self.导出设置_性能(ui),
            _ => self.导出设置_复用器(ui),
        }
        ui.add_space(6.0);
    }

    fn 子窗名单(&self) -> Vec<&'static str> {
        let mut 名单 = Vec::new();
        if self.新建窗 {
            名单.push("新建项目");
        }
        if self.show_components {
            名单.push("插件");
        }
        for i in 0..4 {
            if self.插件详情[i] {
                名单.push(crate::ui_text::插件_项名(i));
            }
        }
        for (i, 开) in self.show_about.iter().enumerate() {
            if *开 {
                名单.push(crate::ui_text::帮助_条目[i]);
            }
        }
        if self.export_report.is_some() {
            名单.push("导出结果");
        }
        if self.采集窗 {
            名单.push("信息采集");
        }
        名单
    }

    fn 记下载进度(&mut self, 任务: &str, 已: u64, 总: u64) {
        if 总 == 0 {
            return;
        }
        let 档 = ((已 as f32 / 总 as f32).clamp(0.0, 1.0) * 10.0).floor() as u8;
        let 上次 = self.上次下载档.get(任务).copied().unwrap_or(0);
        if 档 > 上次 {
            self.上次下载档.insert(任务.to_owned(), 档);
            码::记日志(
                码::下载进度,
                format!("{任务} {}/{} · {:.0}%", 已, 总, 已 as f32 / 总 as f32 * 100.0),
            );
        }
    }

    fn 判断有子窗(&self) -> bool {
        self.采集窗
            || self.show_components

            || self.插件详情.iter().any(|&b| b)
            || self.export_report.is_some()
            || self.show_about.iter().any(|&b| b)
            || self.新建窗
    }

}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.绘制布局(ui);

        let ctx = ui.ctx().clone();
        self.新建项目窗(&ctx);

        let 有子窗 = self.判断有子窗();
        子窗保活.store(有子窗, std::sync::atomic::Ordering::Relaxed);
        if 有子窗 {
            ctx.request_repaint();
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
        }
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        码::记日志(
            码::程序退出,
            format!(
                "应用侧退出 · 已运行 {:.1}s · 待落盘设置 {} · 分析结果 {}",
                self.启动时刻.elapsed().as_secs_f64(),
                self.设置待落盘,
                if self.analysis.is_some() { "有" } else { "无" },
            ),
        );
        if self.设置待落盘 {
            self.设置待落盘 = false;
            self.落盘性能设置();
        }
    }

    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {

        [0.0, 0.0, 0.0, 0.0]
    }
}

fn 关于_本喵页(ui: &mut egui::Ui) {
    use crate::ui_text as T;
    ui.label(egui::RichText::new(T::关于_本喵_标题).size(19.0).strong());
    ui.label(T::关于_本喵_副标题);
    ui.add_space(6.0);
    crate::theme::内部分隔线(ui);
    for 行 in T::关于_本喵_要点 {
        ui.label(*行);
    }
    ui.add_space(6.0);
    crate::theme::内部分隔线(ui);
    ui.label(T::关于_本喵_署名);
    ui.hyperlink_to(
        "liemark/arknight-auto-editing",
        "https://github.com/liemark/arknight-auto-editing",
    );
    ui.add_space(6.0);
    crate::theme::内部分隔线(ui);
    ui.label(format!("暂停喵 · v{}", env!("CARGO_PKG_VERSION")));
    ui.label(T::关于_版本("0.36.2", "0.36.2"));
}

fn 关于_字体页(ui: &mut egui::Ui) {
    use crate::ui_text as T;
    ui.label(
        egui::RichText::new(format!("当前实际使用：{}", crate::theme::字体来源())).strong(),
    );
    ui.add_space(6.0);
    crate::theme::内部分隔线(ui);
    for 行 in T::关于_字体_要点 {
        ui.label(*行);
    }
    ui.add_space(8.0);
    crate::theme::内部分隔线(ui);
    ui.label(T::关于_字体_OFL);
    ui.add_space(3.0);

    ui.add(
        egui::Label::new(egui::RichText::new(T::OFL_原文).monospace().size(11.0))
            .selectable(true),
    );
}

fn 关于_许可页(ui: &mut egui::Ui) {
    use crate::ui_text as T;
    ui.label(T::关于_许可_开头);
    ui.add_space(3.0);

    ui.add(
        egui::Label::new(
            egui::RichText::new(T::LICENSE_原文).monospace().size(11.0),
        )
        .selectable(true),
    );
    ui.add_space(8.0);
    crate::theme::内部分隔线(ui);
    ui.label(T::关于_许可_第三方);
    ui.add_space(3.0);
    ui.add(
        egui::Label::new(
            egui::RichText::new(T::第三方声明_原文).monospace().size(11.0),
        )
        .selectable(true),
    );
}

enum 插件态 {
    就绪,
    缺失,
    下载中((u64, u64)),
    筹备中,
}

fn 子窗开亚克力(ui: &egui::Ui, 标题: &str, 深色: bool) {
    if std::env::var("ZT_NO_ACRYLIC").is_ok() {
        return;
    }
    let 标 = egui::Id::new(("子窗亚克力", 标题));
    if ui.ctx().data(|d| d.get_temp::<bool>(标)).unwrap_or(false) {
        return;
    }
    let 次mark = egui::Id::new(("子窗亚克力_次数", 标题));
    let 次数: u8 = ui.ctx().data(|d| d.get_temp(次mark)).unwrap_or(0);
    match crate::acrylic::设亚克力(标题, 深色, false, 0) {
        Ok(()) => {
            ui.ctx().data_mut(|d| d.insert_temp(标, true));
            码::静默记日志(码::亚克力成功, format!("{标题}（Acrylic）"));
        }
        Err(错误) => {
            ui.ctx()
                .data_mut(|d| d.insert_temp(次mark, 次数.saturating_add(1)));
            if 次数 == 0 {
                码::记日志(码::亚克力失败, format!("{标题}：{错误}"));
            }
            if 次数 < 40 {
                ui.ctx()
                    .request_repaint_after(std::time::Duration::from_millis(250));
            }
        }
    }
}

fn 保存采集选择并记日志(
    服务: &crate::collect::service::信息采集服务,
    设: &crate::collect::model::采集设置,
) {
    match 服务.保存选择(设) {
        Ok(()) => 码::记日志(
            码::采集配置写入,
            format!(
                "{} · 同意={} · 邮箱={} · 已上传={}",
                服务.配置路径().display(),
                设.同意,
                if 设.邮箱.trim().is_empty() { "未填" } else { "已填" },
                设.已上传 as u8,
            ),
        ),
        Err(错误) => 码::记日志(码::信息采集失败, format!("写 ini：{错误}")),
    }
}

fn 插件行(ui: &mut egui::Ui, 名: &str, 态: 插件态, 按钮: Option<&str>) -> (bool, bool) {
    let mut 点名 = false;
    let mut 点钮 = false;
    ui.horizontal(|ui| {
        let t = egui::RichText::new(名).strong().size(14.0);
        if ui
            .add(egui::Button::new(t).frame(false))
            .on_hover_text(crate::ui_text::插件_点名字提示)
            .clicked()
        {
            点名 = true;
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            match 态 {
                插件态::下载中((已, 总)) => {
                    ui.spinner();
                    if 总 > 0 {
                        crate::theme::下载进度条(ui, 已, 总);
                    } else {
                        ui.label(crate::ui_text::组件_下载中);
                    }
                }
                插件态::就绪 => {
                    ui.colored_label(egui::Color32::from_rgb(80, 190, 110), crate::ui_text::组件_就绪);
                }
                插件态::缺失 => {
                    ui.colored_label(egui::Color32::from_rgb(230, 170, 70), crate::ui_text::组件_缺失);
                    if let Some(文案) = 按钮 {
                        if ui
                            .add(
                                egui::Button::new(egui::RichText::new(文案).size(14.0))
                                    .min_size(egui::vec2(76.0, 30.0)),
                            )
                            .clicked()
                        {
                            点钮 = true;
                        }
                    }
                }
                插件态::筹备中 => {
                    ui.label(
                        egui::RichText::new(crate::ui_text::插件_筹备中)
                            .color(crate::theme::弱文字色(ui)),
                    );
                }
            }
        });
    });
    (点名, 点钮)
}

fn 组件子行(ui: &mut egui::Ui, 名: &str, 就绪: bool, 版本: &str) {
    ui.horizontal(|ui| {
        ui.add_space(10.0);
        if 就绪 {
            ui.colored_label(egui::Color32::from_rgb(80, 190, 110), "✓");
        } else {
            ui.colored_label(egui::Color32::from_rgb(230, 170, 70), "✗");
        }
        ui.label(
            egui::RichText::new(名)
                .size(11.5)
                .color(crate::theme::弱文字色(ui)),
        );
        if !版本.is_empty() {
            ui.label(
                egui::RichText::new(format!("v{版本}"))
                    .size(11.0)
                    .color(crate::theme::弱文字色(ui)),
            );
        }
    });
}

fn 联动硬件(动了解码: bool, 新值: usize, 另一个: usize) -> (usize, usize) {
    if 动了解码 {

        (新值, if 新值 == 0 { 0 } else { 另一个 })
    } else if 新值 != 0 {

        (1, 新值)
    } else {
        (另一个, 新值)
    }
}

fn 判断流水线是否可用(依据hud: bool, 合并链生效: bool) -> Option<&'static str> {
    if 合并链生效 {
        Some(T::流水线_禁用于_合并链)
    } else if !依据hud {
        Some(T::流水线_禁用于_HUD关)
    } else {
        None
    }
}

fn 判断段版是否可用(依据hud: bool, 工作池: usize, 解码是cpu: bool) -> Option<&'static str> {
    if !解码是cpu {
        Some(T::段数_禁用于_非CPU解码)
    } else if !依据hud {
        Some(T::段数_禁用于_HUD关)
    } else if 工作池 == 1 {
        Some(T::段数_禁用于_池关)
    } else {
        None
    }
}

fn 判断GPU混合是否可用(
    依据hud: bool,
    工作池: usize,
    解码是cpu: bool,
    ffmpeg_mui就绪: bool,
) -> Option<&'static str> {
    if let Some(因) = 判断段版是否可用(依据hud, 工作池, 解码是cpu) {
        return Some(因);
    }
    if !ffmpeg_mui就绪 {
        return Some(T::GPU混合_禁用于_无ffmpeg);
    }
    None
}

fn 探测ffmpeg_mui() -> Option<String> {
    engine::ffmpeg_setup::找一个能用的mui()
}

#[cfg(test)]
mod 联动测试 {
    use super::联动硬件;

    #[test]
    fn 永不出现不成立的组合() {
        for 解 in 0..2usize {
            for 算 in 0..2usize {
                for 新 in 0..2usize {
                    for 动了解码 in [true, false] {
                        let 另一个 = if 动了解码 { 算 } else { 解 };
                        let (d, c) = 联动硬件(动了解码, 新, 另一个);
                        assert_ne!((d, c), (0, 1), "产出了不成立的组合：({d}, {c})");
                        assert!(d < 2 && c < 2, "下标越界：({d}, {c})");
                    }
                }
            }
        }
    }

    #[test]
    fn 计算切_cuda_会把解码推上去() {
        assert_eq!(联动硬件(false, 1, 0), (1, 1), "CPU 解码时切计算 ⇒ 两个都上 CUDA");
        assert_eq!(联动硬件(false, 1, 1), (1, 1), "解码本来就是 CUDA ⇒ 不动它");
        assert_eq!(联动硬件(false, 0, 0), (0, 0), "计算选 CPU ⇒ 不牵连解码");
    }

    #[test]
    fn 解码退回_cpu_会把计算拉下来() {
        assert_eq!(联动硬件(true, 0, 1), (0, 0), "解码回 CPU ⇒ 计算也得回");
        assert_eq!(联动硬件(true, 0, 0), (0, 0), "本来就全 CPU ⇒ 不动");
    }

    #[test]
    fn 只换解码的组合不被误伤() {
        assert_eq!(联动硬件(true, 1, 0), (1, 0));
    }
}

#[cfg(test)]
mod 流水线测试 {
    use super::判断流水线是否可用;

    #[test]
    fn 合并链生效就禁() {
        let 因 = 判断流水线是否可用(true, true).unwrap();
        assert!(因.contains("合并链"), "应报合并链原因，实际：{因}");
    }

    #[test]
    fn 两遍结构下放行() {
        assert!(判断流水线是否可用(true, false).is_none());
    }

    #[test]
    fn hud_关就禁() {
        let 因 = 判断流水线是否可用(false, false).unwrap();
        assert!(因.contains("HUD"), "应报 HUD 原因，实际：{因}");
    }
}

#[cfg(test)]
mod 段数测试 {
    use super::判断段版是否可用;

    #[test]
    fn 默认配置放行() {
        assert!(判断段版是否可用(true, 0, true).is_none());
    }

    #[test]
    fn 非cpu解码就禁() {
        let 因 = 判断段版是否可用(true, 0, false).unwrap();
        assert!(因.contains("CPU"), "应报 CPU 解码原因，实际：{因}");
    }

    #[test]
    fn hud_关就禁() {
        let 因 = 判断段版是否可用(false, 0, true).unwrap();
        assert!(因.contains("HUD"), "应报 HUD 原因，实际：{因}");
    }

    #[test]
    fn 池关就禁其余放行() {
        assert!(判断段版是否可用(true, 1, true).is_some(), "池=1 必须禁");
        assert!(判断段版是否可用(true, 0, true).is_none(), "池=0（自动）放行");
        assert!(判断段版是否可用(true, 4, true).is_none(), "池=4 放行");
    }
}

#[cfg(test)]
mod gpu混合测试 {
    use super::判断GPU混合是否可用;

    #[test]
    fn 就绪放行() {
        assert!(判断GPU混合是否可用(true, 0, true, true).is_none());
    }

    #[test]
    fn 无ffmpeg就禁() {
        let 因 = 判断GPU混合是否可用(true, 0, true, false).unwrap();
        assert!(因.contains("ffmpeg"), "应报 ffmpeg 原因，实际：{因}");
    }

    #[test]
    fn 段版前置传导() {
        assert!(
            判断GPU混合是否可用(true, 0, false, true).is_some(),
            "非 CPU 解码必须禁"
        );
        assert!(
            判断GPU混合是否可用(false, 0, true, true).is_some(),
            "HUD 关必须禁"
        );
        assert!(
            判断GPU混合是否可用(true, 1, true, true).is_some(),
            "池=1（关）必须禁"
        );
    }
}

fn 相对时间(t: u64) -> String {
    if t == 0 {
        return "—".to_string();
    }
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let d = now.saturating_sub(t);
    match d {
        0..=59 => "刚刚".to_string(),
        60..=3599 => format!("{} 分钟前", d / 60),
        3600..=86399 => format!("{} 小时前", d / 3600),
        86400..=2591999 => format!("{} 天前", d / 86400),
        _ => format!("{} 个月前", d / 2592000),
    }
}

fn 文件名主干(p: &str) -> String {
    std::path::Path::new(p)
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| "未命名".to_string())
}

#[cfg(test)]
mod 格式化测试 {
    use super::*;

    #[test]
    fn 生成时间码_帧进位与fps取整() {
        assert_eq!(生成时间码(0, 30.0), "00:00:00:00");
        assert_eq!(生成时间码(29, 30.0), "00:00:00:29");

        assert_eq!(生成时间码(30, 30.0), "00:00:01:00");
        assert_eq!(生成时间码(30 * 60, 30.0), "00:01:00:00");
        assert_eq!(生成时间码(30 * 3600, 30.0), "01:00:00:00");

        assert_eq!(生成时间码(30, 29.97), "00:00:01:00");
        assert_eq!(生成时间码(29, 29.97), "00:00:00:29");
    }

    #[test]
    fn 生成时间码_fps为0时按1兜底不除零() {
        assert_eq!(生成时间码(5, 0.0), "00:00:05:00");
        assert_eq!(生成时间码(0, -1.0), "00:00:00:00");
    }

    #[test]
    fn 相对时间_分档与零值占位() {
        assert_eq!(相对时间(0), "—", "0 = 从未分析");
        let 现在 = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        assert_eq!(相对时间(现在.saturating_sub(5)), "刚刚");
        assert_eq!(相对时间(现在.saturating_sub(90)), "1 分钟前");
        assert_eq!(相对时间(现在.saturating_sub(7200)), "2 小时前");
        assert_eq!(相对时间(现在.saturating_sub(3 * 86400)), "3 天前");
        assert_eq!(相对时间(现在.saturating_sub(40 * 86400)), "1 个月前");
    }

    #[test]
    fn 文件名主干_去目录与扩展名() {
        assert_eq!(文件名主干(r"D:\work\测试项目.mp4"), "测试项目");
        assert_eq!(文件名主干("C:/a/b/c"), "c");
        assert_eq!(文件名主干("只有名字"), "只有名字");
        assert_eq!(文件名主干(""), "未命名");
    }
}

#[cfg(test)]
mod 页面与面板测试 {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn 面板_全部名称唯一且尺寸为正() {
        assert_eq!(面板::全部.len(), 4);
        let mut 名 = HashSet::new();
        for p in 面板::全部 {
            assert!(名.insert(p.取名称()), "面板名重复：{}", p.取名称());
            assert!(p.默认尺寸() > 0.0, "面板默认尺寸应为正：{:?}", p);
        }
        assert_eq!(面板::参数.取名称(), "属性");
        assert_eq!(面板::时间.默认尺寸(), 46.0 + crate::timeline::画布高);
    }

    #[test]
    fn 页面_名称与全部() {
        assert_eq!(页面::全部.len(), 3);
        assert_eq!(
            (
                页面::开始.取名称(),
                页面::工作.取名称(),
                页面::导出.取名称()
            ),
            ("开始", "工作", "导出")
        );
    }
}
