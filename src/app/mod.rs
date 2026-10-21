//! 主应用：把「剪暂停」需要的界面形态整套摆出来，供能力验收。
//!
//! 注意：egui 0.36 的 `eframe::App` 实现的是 `fn ui(&mut self, ui, frame)`（而不是旧版的
//! `update(ctx, frame)`），面板也统一成了 `egui::Panel::top/bottom/left/right`。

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

// ═══════════════════════════ 面板与停靠 ═══════════════════════════

/// 四个可停靠的面板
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

    /// 默认尺寸：侧边停靠时是宽，上下停靠时是高
    pub fn 默认尺寸(self) -> f32 {
        match self {
            面板::参数 => 320.0,
            面板::预览 => 330.0,
            面板::操作 => 300.0,
            // ⚠️ 时间面板 = 面板头 + 工具条 + 画布。画布高度的真源在
            //    `timeline.rs::画布高`，别在这里写死数字 —— 两边对不上会被压出
            //    一条没用的竖向滚动条。画布底部自带 12px 常显滚动条带（含在
            //    `画布高` 里），不额外占行（2026-10-17）。
            面板::时间 => 46.0 + crate::timeline::画布高,
        }
    }

    /// 最小尺寸：侧边停靠时是**宽**，上下/中央停靠时是**高**。
    /// ⚠️ 这个值同时用于「本面板不低于它」和「本面板最多占到 · 可用 − 后续面板最小值之和」，
    /// 后者才是"新面板顶开旧面板"的实现：先来的面板不许把空间吃光。
    pub fn 最小尺寸(self, 位: 停靠位) -> f32 {
        if self == 面板::时间 && !位.判断是否侧边() {
            // 时间轴画布是**固定高**（标尺 + 双序列 + 滚动条带）：面板比它矮就
            // 会把底部的滚动条带切掉。2026-10-17 用户要求「自动扩大时间轴高度
            // 让水平滚动条显示」——最小高 = 内容高，历史存过的小尺寸会被自动抬回。
            46.0 + crate::timeline::画布高
        } else if 位.判断是否侧边() {
            190.0
        } else {
            110.0
        }
    }
}

/// 调色板截图 → PNG（调试用；`png` 本来就是依赖，见 Cargo.toml）。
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

/// 停靠位。中央位**不独占**：多个面板停中央就纵向堆叠，之间是原生可拖拽分界线。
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

/// 默认布局：参数在左、操作在右、预览在中央，时间在底 —— 对齐 PR 的工作区。
pub const 默认停靠: [停靠位; 4] = [
    停靠位::左, // 参数
    停靠位::中, // 预览
    停靠位::右, // 操作（段列表 / 日志 / 自检）
    停靠位::下, // 时间轴
];

/// 「插件」窗口的状态快照（打开时 / 手动刷新 / 下载完成时重建）
#[derive(Default, Clone)]
struct 组件快照 {
    mui: bool,
    /// None = 缺失；Some(版本串) = 就绪（版本串可能为空）
    帧生成: Option<String>,
    dlaa: Option<String>,
    dlisr: bool,
    核心: bool,
    工具zt: bool,
    工具超分: bool,
}

/// 页面路由（2026-10-19 UI 大更新）：**开始 / 工作 / 导出**。
///
/// * 工作页 = 干活的地方，**里面装「区」**（[`区`]）；同一时刻只显示一个区。
///   现在只有一个「编辑」区（= 原来的 4 面板工作区）。
/// * 开始页 = PR 式首页（最近存档 + 工作区）；导出页 = PR 式导出（目标/设置/预览/信息）。
///
/// ⚠️ 命名（2026-10-19 用户纠正）：**「编辑」是区的名字，不是页面的名字**。
/// 页面叫「工作页」——「一个页面至少有一个区」，将来可以有别的区。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum 页面 {
    开始,
    工作,
    导出,
}

/// 工作页里的「区」（Area）——**同一时刻只显示一个**。
///
/// 切区 = **直接刷新**（区自己不保留 UI 状态），但**重数据必须复用/保活**：
/// 分析结果（`analysis`）、预览器（`previewer`）、预览帧（`live`）、纹理、存档
/// 全部挂在 [`App`] 上 —— 切区不丢、也不重算。将来加区时按这个约定接。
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

/// 「新建项目」**原生窗口**的共享状态（2026-10-19）。
///
/// ⚠️ `show_viewport_deferred` 的回调是 `Fn + Send + Sync + 'static`，
/// **借不到 `&mut App`** —— 窗口和主界面之间只能靠这块内存通信：
/// 窗口写 `动作`，主界面每帧读并执行。
pub struct 新建窗态 {
    pub 名称: String,
    pub 源: String,
    pub 错误: String,
    /// 窗口该不该存在（false → 主界面不再 show，窗口自动关）
    pub 要开: bool,
    /// 窗口发起的动作：0 无 / 1 创建 / 2 取消
    pub 动作: u8,
    /// 亚克力试过了（只试一次，成不成都不再试）
    pub 亚克力试过: bool,
    /// 应用当前是不是深色（亚克力/遮罩要跟着变）
    pub 深色: bool,
    /// 宽度按内容算过一次了（只在首帧算，之后交给用户拖动/记住）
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

/// 信息采集窗的共享态（2026-10-20：原生窗口用）。
pub struct 采集窗态 {
    pub 邮箱: String,
    /// 0 无 / 1 同意并上传 / 2 暂不（或关窗）/ 3 收尾关窗
    pub 动作: u8,
    /// 0 询问 / 1 上传中 / 2 成功 / 3 失败
    pub 阶段: u8,
    /// 成功摘要 或 失败原因
    pub 结果: String,
}

impl Default for 采集窗态 {
    fn default() -> Self {
        // `ZT_COLLECT_STAGE=1|2|3` 直接预览「上传中 / 成功 / 失败」三屏（调排版用）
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

/// 插件窗口的共享态（2026-10-20：原生窗口用）。
pub struct 插件窗态 {
    /// 每项状态：0 就绪 / 1 缺失 / 2 下载中 / 3 筹备中
    pub 态: [u8; 4],
    pub 进度: [(u64, u64); 4],
    pub 核心: bool,
    /// 0 无 / 1 刷新 / 2 mui / 3 cuda / 4 dlss / 9 关闭 / 10+i 打开详情 i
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

/// 「子窗口开着」= 需要后台线程敲 ROOT 重绘（见 `App::new` 里的保活线程）。
///
/// ⚠️ eframe 0.36 实测：`App::ui` 里的 `request_repaint` 有时唤不醒 ROOT，
/// 而子窗口自己的重绘请求只作用于它自己 —— 于是「子窗点 X」这种需要主界面
/// 收尾的动作（把窗口从 show_viewport_deferred 里撤掉）就可能永远等不到。
static 子窗保活: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub struct App {
    shared: Arc<Mutex<Shared>>,
    /// 当前页面（路由）
    当前页: 页面,
    /// 工作页当前显示的**区**（同一时刻只有一个；切区 = 直接刷新，重数据在 App 上保活）
    当前区: 区,
    /// 导出页四个设置组的展开状态（视频 / 音频 / **性能** / 多路复用器；
    /// 常规在顶部不折叠）
    导出组展开: [bool; 4],
    /// 源视频探测信息（编码 / 分辨率 / 码率）—— 导出页「信息」面板用
    源信息: Option<engine::decode::源视频>,
    /// 导出范围（PR 式）：0 = 整个源，1 = 自定义（入点/出点由导出页时间轴拖出来）
    导出范围: usize,
    /// 自定义范围：入点（含）/ 出点（不含），**帧号**。`出点 == 0` = 还没拖过 = 到片尾。
    /// 跟着项目走（打开项目重置为整个源），不落盘 —— 它依赖帧数，跨素材会错。
    入点: usize,
    出点: usize,
    /// 导出页时间轴的缩放**预设档**（0 = 缩放以适合，1 = 2×，2 = 4×，3 = 8×，
    /// 4 = 自定义 —— 用户拖了把手之后就是它）。
    导出缩放: usize,
    /// 时间轴**可视窗口**（帧号，左闭右开）；两个 0 = 全片。
    /// 用户定 2026-10-19：那两个圆是**拖拽把手**，同时也是滚动条的一部分。
    视起: usize,
    视止: usize,
    /// 主窗口亚克力应用过没有（窗口建出来才能设）
    /// 上次检查「颜色.ini」mtime 的时刻（1 秒节流）
    上次查颜色: std::time::Instant,
    /// 设备信息记过了没（只记一次）
    设备已记: bool,
    /// 窗口风格：0 自动 / 1 Win11 亚克力 / 2 Win10 高斯 / 3 关
    窗口风格: u8,
    /// 插件窗口的共享态（原生窗口）
    插件态: std::sync::Arc<std::sync::Mutex<插件窗态>>,
    /// 插件详情窗的共享态（原生窗口用）：0 无 / 1 请求下载 / 2 关窗
    插件详情态: [std::sync::Arc<std::sync::Mutex<u8>>; 4],
    /// 信息采集窗（首次启动询问；`采集态` 是它的共享态）
    采集窗: bool,
    采集态: std::sync::Arc<std::sync::Mutex<采集窗态>>,
    /// 应用图标纹理（导航栏 logo 用，懒加载一次）
    应用图标: Option<egui::TextureHandle>,
    /// 图标加载**试过了**（失败也不每帧重试 —— 解 512×512 PNG 很贵）
    图标已试: bool,
    /// 信息面板高度（用户拖过就按用户的；`Panel` 的 resizable 自己记不住）
    信息面板高: f32,
    /// 导出页时间轴正在拖谁：0 = 没拖，1 = 入点，2 = 出点，3 = 播放头。
    /// 只在 `drag_started` 判定一次 —— 否则一拖就"跳把"，入点出点互相抢。
    导出拖拽: u8,
    /// 当前工作区（空 = 主页）—— 开始页左栏用
    当前工作区: String,
    /// 存档索引（`存档/索引.muiidx` 的内存副本，按最后操作倒序）
    存档列表: Vec<crate::save::索引条>,
    /// 当前项目名（= 存档文件名；None = 还没存过，用源文件主干兜底）
    当前项目: Option<String>,
    /// 刚读过存档 → 下一次「分析结果回传」不要再存一遍
    跳过下次自动存: bool,
    /// 「新建项目」子窗口是否打开（用户定：**不走系统文件对话框**）
    新建窗: bool,
    /// 子窗口里的项目名（= 存档文件名）
    新建态: std::sync::Arc<std::sync::Mutex<新建窗态>>,

    /// 子窗口里的源视频路径（可手输，也可把视频拖进窗口）

    /// 子窗口的校验提示（红字）

    /// 用 Arc 包住：57327 帧的分析结果约 520 KB，若每帧深拷贝会白烧几百 MB/s
    analysis: Option<Arc<Analysis>>,
    timeline: TimelineState,
    selftest: SelfTest,

    // ── 参数（判据见 文档/P0-判据验证报告.md，全部实测标定）──
    /// ① 帧差冻结阈值 ε
    freeze_diff: f32,
    /// ②③ HUD 图标匹配阈值
    hud_thresh: f32,
    /// 最短段长（帧）：比这更短的候选段还原为正常帧（噪声过滤；2026-10-19 改为帧数语义）
    最短段: u32,
    /// 段首尾各保留几帧（宁留勿删）
    keep_frames: u32,
    /// 删除无效暂停（≤缓冲帧×2 的短暂停，整段剪掉不施缓冲；2026-10-18）
    删除无效暂停: bool,
    /// 跳跃暂停·反向使用缓冲帧（只保留缓冲帧部分；2026-10-18，默认开）
    跳跃暂停反向缓冲: bool,
    /// 启用 HUD 判据（关掉 → 退回"只冻结"，仅用于没有 HUD 的素材）
    use_hud: bool,
    /// true=逐帧版；false=段级最保守（暂停片段里出现操作就整段不剪）
    per_frame: bool,
    /// 跳帧：每分析 1 帧跳过几帧（0 = 不跳，见 `engine::decode::跳帧器`）
    skip: usize,
    /// 编码效率选择（`engine::export::编码效率表` 下标，默认 0 = 关键帧直通）。
    /// 2026-10-16 用户设计：取代原「保留原关键帧」「切点吸附关键帧」两个开关；
    /// **两档都不丢画质**（关键帧直通 / 视觉无损），由 `engine::export::编码效率` 承载。
    编码效率: usize,
    /// DLSS 链的超分倍数（`engine::export::超分倍数表` 下标，默认 0 = ×2）——
    /// 仅「导出硬件 = DLSS」时生效（引擎原生 ×2/×4/×8，零缩放直达）。
    超分倍数: usize,
    /// DLSS 链的插帧目标帧率（`engine::export::插帧表` 下标，默认 0 = 关）——
    /// 仅「导出硬件 = DLSS」时生效（光流插帧，源 ≥ 目标时自动跳过）。
    插帧帧率: usize,
    /// **CPU 分段**：CPU 编码时导出按帧数均分的并行段数（0..=3 → 1..=4 段，
    /// 默认 1 → 2 段）。2026-10-17 用户设计；仅 CPU 档生效。
    导出分段: usize,
    /// 保留音频（复用 Python 版的音频拼接方案）
    keep_audio: bool,
    /// 音频处理方式（2026-10-15 用户设计）：false = 跟随剪切（默认）；
    /// true = **完整导出**（源音频不剪，整条导出为独立音频文件——成片不含音频）。
    /// 仅当 [`Self::keep_audio`] 开时有效（UI 行置灰）。
    音频完整导出: bool,
    /// 完整导出的音频格式（`export::音频格式表` 下标，默认 0 = 跟随原格式）。
    /// 仅「完整导出」模式使用。
    音频导出格式: usize,
    /// **分析前帧解码硬件**（下标进 `hw::解码硬件表`）—— 谁把画面解出来
    冻结解码: usize,
    /// **冻结前帧缩放硬件**（下标进 `hw::计算硬件表`）—— 谁做缩放
    ///
    /// 2026-10-12 从原来的「冻结计算硬件」拆出来：那一个下拉实际管的是**解码**，
    /// 名字却叫「计算」。拆开后两者各自独立，且有**自动协同**（见 `hw::解析`）。
    冻结计算: usize,
    /// 分析时喂给 ffmpeg 软解的线程数（1..=hw::全部线程()，默认给满）
    cpu线程: usize,
    /// 第 2 遍（NCC）工作池线程数（0 = 关，默认 hw::默认池()）
    工作池: usize,
    /// **并行分段数**（段版）：0 = 关 / 2/3/4/6/8 = 拆段数（**默认 4**）
    ///
    /// 段版把单管道拆成 N 段（每段一个 ffmpeg）并行扫描 —— 3 段实测最快（10.28s），
    /// 输出与单管道逐字节等价，任一段失败自动回退单管道。结构性依赖：
    /// CPU 解码（合并链路径）+ HUD + 池化（工作池 ≥2）—— 见 [`段版可用`]。
    分段数: usize,
    /// **GPU 混合**（段版内一段走 NVDEC + canvasgrab）—— 2026-10-15 落地，默认关。
    /// 需 ffmpeg_mui（见 [`App::ffmpeg_mui`]）；结构性依赖同段版。
    gpu混合: bool,
    /// GPU 段位置：0 = 末尾段（通用稳妥）/ 1 = 中后段（倒数第二段，抹平内容慢段）。
    gpu段位置: usize,
    /// **自动补下载**（2026-10-15，默认关）：ffmpeg_mui 缺失且 GPU 混合曾启用时，
    /// 启动后自动从云端补下载 —— 见 `恢复性能设置` 末尾的触发。
    /// 首次安装 / 首次开启 GPU 混合仍需手动（点「开」）触发，不会静默下大文件。
    自动补下载: bool,
    /// 性能设置待落盘（合并写：拖拽中的高频变更只会在安静后落一次盘）。
    设置待落盘: bool,
    /// 最近一次设置变更时刻（落盘节流用；`None` = 无待写）。
    上次设置变更: Option<std::time::Instant>,
    /// ffmpeg_mui 路径（启动时探测一次：`ZT_FFMPEG_MUI` → ini `ffmpeg_mui_path` →
    /// 收纳目录下载位置 → exe 旁旧位；无效 = `None`，UI 行可点击触发云端下载）。
    ffmpeg_mui: Option<String>,
    /// ffmpeg_mui 的下载进度（已 / 总；`None` = 没在下载）
    mui下载: Option<(u64, u64)>,
    /// ffmpeg_mui 下载线程的回传通道
    mui下载_rx: Option<std::sync::mpsc::Receiver<T::MUI下载消息>>,
    /// AI 引擎（帧生成/DLAA）的下载进度：引擎名 + 已/总；`None` = 没在下载
    dlss下载: Option<(String, u64, u64)>,
    /// AI 引擎下载线程的回传通道
    dlss下载_rx: Option<std::sync::mpsc::Receiver<T::DLSS下载消息>>,
    /// 「插件」窗口开关（菜单「插件」）
    show_components: bool,
    /// 「插件」窗口的状态快照
    组件快照: 组件快照,
    /// 跳过 H.264 去块滤波（解码提速 ~9.5%，会改像素值 → 少量漏删，绝不误删）
    跳过去块滤波: bool,
    /// NCC 计算硬件下标（0 = CPU〔内部自动 AVX2〕/ 1 = CUDA〔预留，未启用〕）
    ncc硬件: usize,
    /// 两遍流水线（第 2 遍管道提前启动、按帧号待命，默认开）
    流水线: bool,
    /// `engine::export::导出硬件表` 的下标（CPU / GPU / CUDA / DLSS）—— 用哪套硬件跑导出
    导出硬件: usize,
    /// `engine::export::编码格式表` 的下标（跟随源 / H.264 / H.265）—— 只管"压成什么"
    编码格式: usize,
    /// `engine::export::容器表` 的下标
    container: usize,
    out_name: String,
    /// 正在导出
    exporting: bool,
    /// 取消导出的原子标志（后台线程轮询）
    export_cancel: std::sync::Arc<std::sync::atomic::AtomicBool>,
    /// 导出线程 → UI 的结果
    export_rx: Option<std::sync::mpsc::Receiver<engine::export::结果>>,
    /// 导出结束后弹出的结果摘要
    export_report: Option<String>,
    /// 导出结果窗：成功（绿）/ 失败（红）—— 报告首行是标题，颜色单独存
    export_ok: bool,
    show_scores: bool,
    show_diffs: bool,
    dark: bool,

    // ── 播放 / 标签 ──
    cur: usize,
    playing: bool,
    tab: usize,

    // ── 浮窗 ──
    show_selftest: bool,
    /// 「关于」三个窗各自的开合（索引同 `ui_text::帮助_条目`）。
    /// ⚠️ 是**三个独立窗**，不是"一个窗切换页" —— 用户明确要求别共用。
    show_about: [bool; 3],
    /// 插件详情子窗各自的开合（索引 = 插件列表项；窗口标题 = 项名称 —— 2026-10-17 用户要求）
    插件详情: [bool; 4],
    #[allow(dead_code)]
    #[allow(dead_code)]
    picker_dir: std::path::PathBuf,
    #[allow(dead_code)]
    picker_sel: Option<std::path::PathBuf>,
    log_filter: String,

    // ── 纹理 ──
    tex: Option<egui::TextureHandle>,
    tex_ver: Option<u64>,

    /// 按需取帧预览器 —— 分析完成后让预览跟着时间轴指针走
    previewer: Option<engine::preview::Previewer>,
    /// 当前按需预览帧（由 previewer 回传）
    live: Option<engine::PreviewFrame>,
    /// 处理帧/s（分析/导出的平滑吞吐）—— 状态栏「帧/s」显示（2026-10-17）
    吞吐: f32,
    /// 吞吐采样基准（上次 progress 与时刻）
    吞吐基准: (f32, std::time::Instant),
    /// 预览播放的音频会话（rodio）——「预览时也播放声音」（2026-10-17）。
    /// 播放头以它为主时钟（位置秒）；无音轨 / 起播失败 → None + 墙钟兜底。
    播音: Option<engine::audio::播音>,
    /// 墙钟兜底（无音频时用）：(起跑时刻, 起跑帧)
    播放起跑: Option<(std::time::Instant, usize)>,
    /// 播放中拖动定位的"追帧"：拖完静一瞬再重起音频（拖动中反复杀/起进程很伤）
    音频追帧: Option<(usize, std::time::Instant)>,
    /// 当前打开的视频（供「重新分析」用）
    video: Option<String>,
    // ── 面板布局 ──
    /// 每个面板的停靠位（下标 = 面板序号）
    停靠: [停靠位; 4],
    /// 排列顺序（**最近移动过的排最前**）。
    /// 同一位上先排列的靠外侧、并且优先拿到空间 —— 这就是"新面板顶开旧面板"。
    顺序: Vec<面板>,
    /// 每个面板的目标尺寸（侧边=宽，上下=高）。
    /// ⚠️ 这**不是**实时尺寸真源 —— 拖动结果由 egui 的 `PanelState` 保管，
    /// 这里只是「切换停靠位 / 恢复默认」时用来覆盖一次的目标值。
    面板尺寸: [f32; 4],
    /// 该面板的 egui `PanelState` 是否需要在下一帧清掉（清掉后才认 `面板尺寸`）
    尺寸需重置: [bool; 4],
    // ── 拖拽改停靠位：**整套状态暂时停用**（2026-10-10）──
    //
    // 用户实测：面板任意位置一拽就换位，按设计应该只有 `⠿` 抓手能触发。
    // 在查清"是谁在吃这个拖动"之前先把功能关掉（用户要求），
    // 这几个字段与 `吸附层` / `停靠位::命中/区域` 一起保留备用，
    // 恢复时把 `ui()` 里的 `self.绘制吸附层(&ctx)` 与 `面板头` 里的
    // `self.拖动中 = Some(p)` 两行取消注释即可。
    #[allow(dead_code)]
    /// 正在拖动的面板
    拖动中: Option<面板>,
    #[allow(dead_code)]
    /// 拖动时鼠标悬停的吸附区（**已生效**的目标，用于高亮与落地）
    吸附目标: Option<停靠位>,
    #[allow(dead_code)]
    /// 吸附**候选**（刚命中的目标，尚未过防抖）—— 对应 PR 的 DragOver 事件
    吸附候选: Option<停靠位>,
    #[allow(dead_code)]
    /// 候选已连续稳定的帧数（防抖计数）
    吸附停留: u32,
    /// 本帧要描的焦点环（所有面板画完后统一画 —— 2026-10-17 修「边框融合」）
    焦点框: Option<(egui::LayerId, egui::Rect)>,
    /// 本帧各面板的**实际矩形**（画焦点环前用来夹一次边界）。
    ///
    /// 背景（2026-10-21 用户报「节目和操作面板的焦点边框融合」）：
    /// egui 0.36 的 `CentralPanel::show` 在「从开始页切进工作页」那一帧，
    /// `response.rect` 可能没有扣掉右侧停靠面板（实测 预览 区右边界 = 1507，
    /// 而窗口只有 1450、操作面板从 1150 开始）—— 焦点环按这个超宽矩形画，
    /// 就会横穿/框住相邻面板。所以记录真实矩形，描环前按邻板夹一次。
    本帧面板区: [Option<egui::Rect>; 面板::全部.len()],
    /// **当前获得焦点的面板**（点过哪个面板就是哪个）。
    ///
    /// 同一时刻**只有一个**：点另一个面板会直接顶掉前一个（PR 也是这个行为）。
    /// 只有这个面板会被描上 `#00A1D6` 的边框，用来告诉用户"接下来的快捷键/操作作用在谁身上"。
    焦点面板: Option<面板>,

    /// 自检是否已经跑过一轮（用来判断"检查时机到了"）
    自检已跑过: bool,
    /// 自检因失败自动弹过窗了（避免反复弹）
    自检已因失败弹出: bool,

    // ── PR 风格属性面板的分组展开状态 ──
    //
    // 对应参数面板的各分组头（ffmpeg / 性能 / 判据 / 导出）。
    // 状态放这里而不是交给 egui 的 `CollapsingHeader` 临时记忆，是为了
    // ① 能跟其它设置一起存盘；② 组头要画成 PR 那种"名字 + 右侧重置按钮"，
    // 而 egui 原生折叠头拖不出那个版式。
    /// 参数面板的四个分组头（ffmpeg / 性能 / 判据 / 导出）的展开状态
    参数组展开: [bool; 4],
    /// 属性面板的**子页**：0 = 元数据 / 1 = 参数（**切换显示**，不是两块常驻
    /// 摊开 —— 2026-10-17 用户定稿；和「操作」面板的标签页同款）
    属性子页: usize,
    /// 调试截图（`ZT_SHOT=<png 路径>`，配合 `ZT_SHOT_AF` 秒数）：跑够时间抓一帧
    /// 存盘 —— 自动化复核 UI 用（配合 `ZT_FOCUS_SET` 预置焦点）
    调试截图: Option<(String, f32, bool)>,
    /// `ZT_FOCUS_SET=<0..3>`：启动后把焦点预置到指定面板（0=属性/1=节目/2=操作/3=时间）
    焦点预置: Option<usize>,
    /// 首次 tick 的时刻（调试截图计时用）
    tick刻: Option<std::time::Instant>,
    /// 首帧精确居中是否已做（只做一次；见 `首帧居中`）
    已居中: bool,

    /// 系统文件对话框在独立线程里跑，结果用 channel 回传（见 open_system_dialog）
    file_rx: Option<std::sync::mpsc::Receiver<Option<std::path::PathBuf>>>,
    /// 上面那个 channel 当前**是为选 ffmpeg 开的**（否则按选视频处理）
    file_rx_是ffmpeg: bool,
    /// ⚠️ 已无入口（同上）
    #[allow(dead_code)]
    picker_选exe: bool,

    // ── ffmpeg 定位 / 下载 ──
    /// 检测到的可用 ffmpeg 路径（None = 还没找到）
    ff: Option<String>,
    /// 当前正在探测的候选（用于状态条显示"检测中"）
    ff_探测中: bool,
    /// 检测线程 → UI 的 channel
    ff_rx: Option<std::sync::mpsc::Receiver<Option<String>>>,
    /// 本机 ffmpeg 存在但能力不全时的说明（用来提示"为什么不能用"）
    ff_不可用原因: String,
    /// 下载进度（None = 没在下载）
    下载: Option<(u64, u64, String)>,
    /// 下载线程 → UI 的消息
    下载_rx: Option<std::sync::mpsc::Receiver<T::下载消息>>,
    /// 启动时只自动检测一次
    ff_已检测: bool,

    // 自检 dump
    dump: bool,
    /// `--open <视频>` 时启动即加载该文件
    open_path: Option<String>,
    frames_drawn: u64,
    analysis_frames: u32,
    dumped: bool,

    // ── Core 生命周期/状态日志（2026-10-26 加量）──
    /// 启动时刻（首帧 / 心跳 / 退出计时）
    启动时刻: std::time::Instant,
    /// 首帧启动日志记过没
    已记首帧: bool,
    /// 上次状态心跳时刻
    上次心跳: std::time::Instant,
    /// 上次窗口状态（焦点 / 最小化 / 最大化）
    上次窗口态: Option<(bool, bool, bool)>,
    /// 上次阶段文案（阶段切换留痕）
    上次阶段: String,
    /// 上次进度档（0..=10，每 10% 一条）
    上次进度档: u8,
    /// 关闭请求记过没
    已记关闭请求: bool,
    /// 上次打开的子窗口名单（UI 日志：对比出开/关）
    上次子窗: Vec<&'static str>,
    /// 上次各下载任务的进度档（0..=10，每 10% 一条）
    上次下载档: std::collections::HashMap<String, u8>,
    /// 这次结果来自真分析（分析完成要发系统通知；打开存档置 false）
    待通知分析完成: bool,
}

/// 时间码（PR 风）：`HH:MM:SS:FF`。
///
/// `fps` 先四舍五入成整数帧率（29.97 → 30）—— 只用于显示，不影响任何计算。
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

/// 对话框的主按钮（主色底 + 白字）。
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

/// 对话框的次按钮（默认描边，尺寸跟主按钮对齐）。
fn 绘制次按钮(ui: &mut egui::Ui, 文: &str) -> bool {
    ui.add(
        egui::Button::new(egui::RichText::new(文).size(14.0))
            .min_size(egui::vec2(112.0, 34.0)),
    )
    .clicked()
}

/// 对话框底部操作栏：左边一句弱提示，右边若干按钮（**从右往左**排）。
///
/// `按钮` 里按「从右到左」的顺序返回 —— 第一个是最靠右的主按钮。
fn 绘制底部栏(ui: &mut egui::Ui, 提示: &str, 预留: f32, 按钮: impl FnOnce(&mut egui::Ui)) {
    crate::theme::内部分隔线(ui);
    ui.add_space(12.0);
    ui.horizontal(|ui| {
        ui.set_min_height(34.0);
        if !提示.is_empty() {
            ui.weak(提示);
        }
        // 按钮个数/宽度由调用方声明（`预留`）—— 写死成两个按钮，
        // 只有「完成」一个按钮的那屏就会偏左（2026-10-21 用户实拍）。
        // 不用 `with_layout(right_to_left)`：那种嵌套在这个布局里交互容易出问题。
        let 剩 = ui.available_width() - 预留;
        if 剩 > 0.0 {
            ui.add_space(剩);
        }
        按钮(ui);
    });
}
impl App {
    pub fn new(cc: &eframe::CreationContext<'_>, dump: bool, open_path: Option<String>) -> Self {
        // 默认深色（PR 风格）；用户可在「视图」里切浅色。
        // `ZT_THEME=light` 可强制浅色启动（抓屏/对比用）。
        let dark = std::env::var("ZT_THEME").map(|v| v != "light").unwrap_or(true);
        // 调试口：`ZT_SHOW=plugins,picker,export,about,new,collect` 一次开多个，
        // 或者直接 `ZT_SHOW=all` 全开（截图 / 冒烟用）。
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
        // 调试/配置入口：ZT_LAYOUT=0,4,1,3 分别指定 参数/预览/操作/时间 的停靠位
        //   0=左 1=右 2=上 3=下 4=中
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
                // 中央位不能空，否则界面上什么都没了
                if !d.contains(&停靠位::中) {
                    d[1] = 停靠位::中;
                }
            }
            d
        };
        let d = engine::Cfg::default();
        // 调试入口：ZT_SIZE=450 把所有面板的初始尺寸放大（用来复现"多个面板互相挤压"）
        let 尺寸覆盖 = std::env::var("ZT_SIZE")
            .ok()
            .and_then(|s| s.trim().parse::<f32>().ok());
        let 共享 = Arc::new(Mutex::new(Shared::default()));
        engine::安装日志显示端(&共享);
        let mut app = Self {
            shared: 共享,
            // `ZT_PAGE=start|edit|export`：启动直达指定页（自动化截图/自检用）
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
            上次查颜色: std::time::Instant::now(),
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
            // `ZT_NEW=1` 的启动即弹窗在 `App::new` 末尾处理（走 `新建项目()`）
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
            // ★ 默认「关键帧直通」（用户 2026-10-16 定）：直通优先、两档都零损失
            编码效率: 0,
            超分倍数: 0, // DLSS 链：×2（最常用档）
            插帧帧率: 0, // DLSS 链：关（只超分不插帧）
            导出分段: 1, // CPU 分段：默认 2 段（10-17 重标定甜点）
            keep_audio: true,
            音频完整导出: false, // 默认跟随剪切（完整导出是可选模式）
            音频导出格式: 0,     // 0 = 跟随原格式（复制优先）
            // 默认全部走最稳的那一档：CPU 解码 + CPU 缩放 + CPU 编码 + 格式跟随源
            冻结解码: 0,
            冻结计算: 0,
            // 用户口径：默认 = 逻辑线程 − 4
            cpu线程: engine::hw::默认线程(),
            工作池: engine::hw::默认池(), // SIMD 后实测无收益，默认关（UI 可开）
            // ★ 以下三行 = 历史最优实测（用户 2026-10-17 要求「按历史最好数据
            //   填默认参数值」）：4 段 + GPU 混合 + 中后段 = 3k 达成的那套。
            分段数: 4,
            gpu混合: true, // GPU 混合（需 ffmpeg_mui）—— 历史最优默认开
            gpu段位置: 1,  // 1 = 中后段（实测更快）
            自动补下载: false, // 默认关（首次下载必须手动同意；见字段文档）
            设置待落盘: false,
            上次设置变更: None,
            ffmpeg_mui: 探测ffmpeg_mui(),
            mui下载: None,
            mui下载_rx: None,
            dlss下载: None,
            dlss下载_rx: None,
            // 调试口：`ZT_SHOW=plugins|picker|export` 启动即开某个子窗口（截图用）
            show_components: 要显示窗("plugins"),
            组件快照: 组件快照::default(),
            跳过去块滤波: true,
            流水线: true,
            ncc硬件: 0,
            导出硬件: 1, // GPU（历史最优：全片 35.9s）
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
            // 自检浮窗**默认不弹**：它只在"有项目不通过"时才自动出现（见 `绘制布局()` 里
            // 的自动弹出逻辑），一切正常就不打扰用户。想强制打开：菜单 → 视图 → 能力自检。
            // `ZT_NOSELFTEST=1` 则连"不通过也不弹"（抓屏/自动化用）。
            // `ZT_SELFTEST=1` 强制弹出（调试自检本身用）。
            // 调试：`ZT_SHOW=selftest|plugins` 启动即开某个子窗口（截图/自检用）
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
        // ── 恢复持久化的性能设置（2026-10-15）──
        // 顺序在最后：清缓存/迁移旧位文件等启动动作都在各字段就绪之后。
        app.恢复性能设置();
        // `ZT_NEW=1`：启动即开「新建项目」原生窗口（自动化截图/自检用）
        if std::env::var_os("ZT_NEW").is_some() || 要显示窗("new") {
            app.新建项目();
        }
        // 调试/自动化：ZT_SHOW=details（或 all）一次打开 4 个插件详情窗
        if 要显示窗("details") {
            app.插件详情 = [true; 4];
        }

        // ── ROOT 保活线程：子窗口开着时每 200ms 敲一次 ROOT 重绘 ──
        // （子窗按钮/关闭要主界面收尾；ROOT 空闲时不会自己醒，见 子窗保活 注释）
        {
            let 保活ctx = cc.egui_ctx.clone();
            std::thread::spawn(move || loop {
                std::thread::sleep(std::time::Duration::from_millis(200));
                if 子窗保活.load(std::sync::atomic::Ordering::Relaxed) {
                    保活ctx.request_repaint_of(egui::ViewportId::ROOT);
                }
            });
        }

        // ── Core：信息采集询问判定（ini 状态 + 是否弹窗 + 环境覆盖）──
        // 展示层只依赖服务接口；读失败是**类型化错误**，这里降级成默认值并留 Warn。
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

        // ── Core：界面构造完成（启动链最后一条，带关键状态）──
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

    /// 从 ini 恢复性能组设置（2026-10-15）。
    ///
    /// * 缺失 / 坏值（乱文本、越界数字）→ 保持默认，绝不 panic；
    /// * 硬件组合做一次**联动纠正**：手改 ini 出现「CPU 解码 + CUDA 计算」这种
    ///   不成立的组合时，自动拉回合法状态（与界面上两个下拉的联动同一规则）；
    /// * 恢复出的 GPU 混合 = 用户此前明确同意过 → 若 ffmpeg_mui 缺失且「自动补下载」
    ///   已开，启动后自动补下载（见方法末尾）。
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
        // 注意闭包捕获冲突：`取数`/`取布` 只借用快照（不可变），上面两个应用闭包
        // 拿 `&mut` 字段 —— 分开写避开借用打架。
        取到(&mut self.冻结解码, "set_dec_hw", 1, &mut 变了);
        取到(&mut self.冻结计算, "set_calc_hw", 1, &mut 变了);
        {
            // CPU 线程上限是运行时算的（换台机器就变）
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
            // 分段数白名单：只认界面下拉里存在的档位（手改的怪值直接忽略）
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
        // ── 导出组（2026-10-15 补：导出设置一并持久化）──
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
        // 旧键迁移（2026-10-16「编码效率选择」取代 保留原关键帧/吸附 两开关）：
        // 此前「保留原关键帧 = 关」= 总是重编码 → 对应新档「视觉无损」(1)。
        if 读("set_enc_eff").is_empty() && 读("set_keyframe") == "0" && self.编码效率 != 1 {
            self.编码效率 = 1;
            变了 = true;
        }

        // ── 硬件联动纠正：存档直接把两个下拉的值塞了进来，可能不是它们会产生的组合
        //    （手改 ini / 版本变化）。跑一遍联动规则，非法组合自动拉回。──
        let (解, 算) = 联动硬件(false, self.冻结计算, self.冻结解码);
        if (解, 算) != (self.冻结解码, self.冻结计算) {
            self.冻结解码 = 解;
            self.冻结计算 = 算;
            变了 = true;
        }

        // ── 一次性迁移（2026-10-17，用户要求「按历史最好数据填默认参数值」）──
        // 性能组 + 导出硬件这组键换到「历史最优默认」= 4 段 + GPU 混合（中后段）
        // + 满线程 + 导出 GPU（3k 达成的那套）。旧存档里的 set_seg=3 等值不再沿用。
        // 只做一次：落一个 perf_ver=2 记号，之后一切照常（用户此后改的值继续尊重）。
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
            self.存性能设置(); // 同时落 perf_ver=2 记号（下次不再迁移）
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

        // 诊断出口：ZT_DUMP_SETTINGS=1 → 打印恢复后的设置并退出（自动化验证用，
        // 与 ZT_THEME / ZT_SIZE 等调试开关同风格）。
        if std::env::var("ZT_DUMP_SETTINGS").is_ok() {
            码::记日志(码::恢复性能设置, format!("解码={} 计算={} 线程={} 跳SL={} 分段={} GPU混合={} GPU段位={} 自动补下载={} 跳帧={} 工作池={} NCC={} 流水线={}", self.冻结解码, self.冻结计算, self.cpu线程, self.跳过去块滤波 as u8, self.分段数, self.gpu混合 as u8, self.gpu段位置, self.自动补下载 as u8, self.skip, self.工作池, self.ncc硬件, self.流水线 as u8));
            std::process::exit(0);
        }

        // ── 自动补下载（预留机制，默认关）──
        // 条件：用户开过「自动补下载」+ GPU 混合此前已启用（= 明确同意过该功能）
        // + ffmpeg_mui 现在缺失（新机器 / 文件被清理）→ 启动后自动补。
        // 首次安装 / 首次开启 GPU 混合不在此列 —— 仍需手动（点「开」）触发。
        if self.自动补下载 && self.gpu混合 && self.ffmpeg_mui.is_none() {
            码::记日志(码::自动补下载MUI, "");
            self.开始下载mui();
        }
    }

    /// 标记性能设置待落盘（2026-10-15）。
    ///
    /// 只标记 + 记时刻；真正的写盘由 [`设置落盘_tick`] 在「安静 220ms」后合并执行 ——
    /// 属性行拖拽（CPU 线程等）会每帧触发变更，直接写会变成每秒几十次文件 IO。
    fn 存性能设置(&mut self) {
        self.设置待落盘 = true;
        self.上次设置变更 = Some(std::time::Instant::now());
    }

    /// 落盘 tick（每帧调）：变更安静后一次性写出全部设置键。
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
            // 还没安静 → 保活重绘，保证 220ms 后一定有一次机会落盘
            ctx.request_repaint_after(std::time::Duration::from_millis(240));
        }
    }

    /// 真写：把性能组全部设置（12+1 键）合并落盘（读-改-写，保留其它键；失败静默）。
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
            // 导出组（2026-10-15）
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

    /// 把界面上的滑块打包成引擎参数
    fn 构建引擎配置(&self, _fps: f32) -> engine::Cfg {
        engine::Cfg {
            freeze_diff: self.freeze_diff,
            hud_thresh: self.hud_thresh,
            min_seg: self.最短段 as usize,
            // （fps 参数保留：其余口径仍要用）
            keep_head: self.keep_frames as usize,
            keep_tail: self.keep_frames as usize,
            删除无效暂停: self.删除无效暂停,
            跳跃暂停反向缓冲: self.跳跃暂停反向缓冲,
            use_hud: self.use_hud,
            per_frame: self.per_frame,
            skip: self.skip.min(3),
            // 判据与抽样步长**在界面上不可改**（2026-10-11 定稿）：
            //   判据固定「帧状态」——实测同窗口下比「定长」少算 13% 帧、漏删少 24%。
            //   步长固定 k=1（逐帧）—— k>1 只省 1~4% 实算帧，却开始出误删（P0 底线是 0）。
            //   两者仍保留在 Cfg 里，供 `--bench --rule/--k` 做同机 A/B。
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
            // 合并链（单解码双输出）是引擎内部实现路径，暂不暴露 UI 开关 ——
            // 默认开；CUDA 档会自动退回旧两遍路径（引擎侧留痕）。
            合并链: true,
            ncc硬件: self.ncc硬件,
            工作池: self.工作池,
            // 段版（多段合并链）：UI 的「并行分段数」= 0（关）/ 2 / 4 / 6 / 8。
            // 引擎侧条件不满足（HUD 关 / 池关 / 非 CPU 解码）时会自己留痕不启用。
            分片段数: self.分段数,
            // GPU 混合（ffmpeg_mui + canvasgrab）：2026-10-15 从 CLI 上到 UI 性能组。
            gpu段数: if self.gpu混合 { 1 } else { 0 },
            gpu中后段: self.gpu段位置 == 1,
            ffmpeg_mui: self.ffmpeg_mui.clone(),
        }
    }

    // ⚠️ **没有"模拟分析"了。** 原来这里有个 `start()`，用 `engine::sim` 造 2400 帧
    //    假数据铺满界面，菜单里叫「模拟分析」。它唯一的用处是"开箱就能看 UI 形态"，
    //    代价是让人分不清界面上那些色块到底是真分析还是假的 —— 已整条删除
    //    （菜单项、`engine::sim` 模块、`--dump` 的兜底都一起清了）。
    //    现在**没素材就是空的**：要看数据，必须真的打开一个视频。

    fn start_real(&mut self, path: &str) {
        码::静默记日志(码::分析开始, format!("{path}"));
        // **整个分析设置组**（12 项）—— 出问题时光看日志就能复现参数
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
                // 没有 ffmpeg 就到此为止 —— 早先会退回模拟数据，等于"假装分析成功"，
                // 用户接着按导出才发现根本没有片子可编。宁可停在这一条红字上。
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
        // ⚠️ 这个 30 只是**占位值**（探测失败时的兜底）——引擎会用 `ffmpeg -i`
        //    探到的**真帧率**覆盖它（2026-10-17「非 30fps 素材分析只有 1k」的
        //    根因就是这里硬编码 30；引擎侧修复见 `engine::spawn_real` 真帧率段）。
        let fps = 30.0f32;
        let cfg = self.构建引擎配置(fps);
        码::记日志(码::启动参数快照, T::拼装日志_判据参数(
                cfg.freeze_diff,
                cfg.hud_thresh,
                if cfg.per_frame { T::模式_逐帧 } else { T::模式_段级 },
            ));
        // 源视频探测（编码/分辨率/码率）—— 导出页「信息」面板用；一次性，很便宜
        self.源信息 = Some(engine::decode::probe_source_video(&ff, path));
        // 新项目 = 整个源（范围依赖帧数，跨素材不能沿用）
        self.重置导出范围();
        // 按需取帧预览器：让预览跟着时间轴指针走（Drop 会自动结束旧线程）
        self.previewer = Some(engine::preview::Previewer::new(ff.clone(), path.to_string(), fps));
        self.video = Some(path.to_string());
        // 换片先把播放停掉：旧片的音频会话/墙钟都要撤，别让声音跨片跑
        self.设置播放(false);
        engine::spawn_real(self.shared.clone(), path.to_string(), ff, fps, cfg);
        self.selftest.mark("后台线程 + 进度回传", "真实 ffmpeg 任务");
    }

    // ══════════════════ 导出 ══════════════════

    /// 起一次导出。区间来自当前逐帧状态（手动改写过的段也算数）。
    fn 开始导出(&mut self) {
        码::记日志(码::开始导出, format!("开始导出：格式{} · 硬件{}", self.编码格式, self.导出硬件), );
        // **整个导出设置组** —— 含格式/硬件/容器/音频/范围/缩放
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
        // 保留区间（= 分析后要留下的段）
        let mut 区间 = engine::export::保留区间(&arc.states, arc.frames);
        // 导出范围（PR 式，2026-10-19）：自定义时把区间裁到 [入点, 出点)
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

        // 输出路径：与源视频同目录（用户不用再找地方）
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


    // ══════════════════ ffmpeg 定位 / 下载 ══════════════════

    /// 在后台线程里逐个候选做「能力核查」。
    ///
    /// ⚠️ 必须后台：核查要跑 4 次 `ffmpeg -version/-filters/-pix_fmts/-decoders`，
    /// 命中 PATH 上的大 build 时每次几十毫秒，同步做会把首帧卡住。
    /// 先把路径扫一遍（纯文件系统，微秒级），再交给线程核查。
    fn 检测ffmpeg(&mut self) {
        if self.ff_探测中 {
            return;
        }
        self.ff_探测中 = true;
        let 候选: Vec<String> = engine::ffmpeg_setup::收集候选("")
            .into_iter()
            .filter(|c| c == "ffmpeg" || std::path::Path::new(c).exists())
            .collect();
        // 先把"文件存在"的候选写进日志（让用户看到我们看过哪儿）
        for c in &候选 {
            码::记日志(码::ffmpeg候选核查, T::拼装日志_ffmpeg候选(c, "待核查"));
        }
        // 顺带清理**旧位置**（exe 旁）的历史残留 —— 收纳改造前的散落文件；
        // 收纳目录里的 .part / 分片缓存故意留着（断点续传资产，见 清理残留 文档）
        engine::ffmpeg_setup::清理残留();
        // 旧位置（exe 旁）的设置 / 缓存搬进收纳目录（新位置已有则不动；失败静默）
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


    /// 启动 ffmpeg_mui 的云端下载（后台线程 + 通道回传）。
    ///
    /// 触发点：用户在「GPU 混合」行点「开」但 local 无 ffmpeg —— 意图明确才下载。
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


    // ══════════════════ AI 引擎（帧生成/DLAA）下载 ══════════════════

    /// 开始下载缺失的 AI 引擎（帧生成 → DLAA 依次；缺哪个下哪个）。
    fn 开始下载dlss缺失(&mut self) {
        let 缺: Vec<&'static str> = [engine::dlss::帧生成引擎名, engine::dlss::DLAA引擎名]
            .into_iter()
            .filter(|n| !engine::dlss::本地帧生成引擎(n).is_file())
            .collect();
        self.开始下载dlss引擎们(缺);
    }

    /// 开始下载指定的 AI 引擎（依次进行；被占用时忽略）。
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

    /// 轮询 AI 引擎下载线程的回传（每帧调）。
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

    // ══════════════════ 插件窗口（2026-10-16 建 / 10-17 改造）══════════════════

    /// 重建「插件」快照（版本读取等重操作集中在这里）。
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

    /// 「插件」窗口内容（2026-10-17 由「额外组件」改造）：**按能力打包**的两大插件 ——
    /// mui（视频引擎）与 CUDA DLSS（工具 + 引擎全家桶）。各自状态 + 按需下载。
    /// 把「组件快照 / 两个下载进度」压成 `插件窗态`（原生窗口每帧同步用）。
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

    /// 下载指定插件的全部缺失项（工具→云端直链；引擎→先借用、借不到再下载）。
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
                // 工具=下载；引擎=先借用（驱动/游戏）、借不到再下载；DLISR=从 App 复制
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
        // 用户定：翻转需要更新存档（重写本体 + 刷索引时间）
        self.更新存档();
    }

    /// 系统文件对话框：**必须放到独立线程**。
    ///
    /// rfd 在 Windows 上会 `CoInitializeEx(STA)`；而 winit 的事件循环线程已经以
    /// 另一种 apartment 初始化过 COM，直接同步调用会冲突（RPC_E_CHANGED_MODE）
    /// —— 这正是一点「系统对话框」就闪退的原因。改成独立线程 + channel 回传。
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

    /// 选一个自定义的 `ffmpeg.exe`（用户 2026-10-11 要求）。
    ///
    /// ⚠️ 与 [`Self::open_system_dialog`] 一样：**必须放独立线程**。
    /// rfd 在 Windows 上要 `CoInitializeEx(STA)`，而 winit 的事件循环线程
    /// 已经以别的 apartment 初始化过 COM，同步调用会 `RPC_E_CHANGED_MODE` 闪退。
    fn 选ffmpeg(&mut self) {
        if self.file_rx.is_some() {
            return; // 已经有一个对话框在跑了
        }
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let r = rfd::FileDialog::new()
                .set_title(T::ffmpeg_自定义标题)
                // exe 只列一种，但必须允许「所有文件」—— 用户可能拿的是改名过的
                .add_filter("ffmpeg.exe", &["exe"])
                .pick_file();
            let _ = tx.send(r);
        });
        self.file_rx = Some(rx);
        // 记住这次收到的结果是 ffmpeg 而不是视频（见 ffmpeg_tick 的分支）
        self.file_rx_是ffmpeg = true;
    }




    // ── 面板内容：参数 ──────────────────────────────────
    fn 参数面板内容(&mut self, ui: &mut egui::Ui) {
        // ── 子页切换（2026-10-17 用户定稿）──
        // 「元数据 / 参数」两个切换标签**水平并列**、内容**切换显示** —— 不再
        // 两块常驻摊开占空间（与「操作」面板的标签页同款）。
        // ⚠️ 面板宽度已**撤回**到原来的 280 默认（上一版为两列加宽到 460、
        //    最小 330 —— 用户点名"为什么参数面板会自动扩大"，一并撤回）。
        ui.add_space(2.0);
        ui.horizontal(|ui| {
            ui.selectable_value(&mut self.属性子页, 0, T::子面板_元数据);
            ui.selectable_value(&mut self.属性子页, 1, T::子面板_参数);
        });
        crate::theme::内部分隔线(ui);
        // 子页内容：整幅面板宽度 + 自己的滚动条（滚动条由子面板提供）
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





    /// 多路复用器：容器格式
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
                // 容器换了扩展名要跟着改，否则 mp4 里塞 mkv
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

    /// 常规：输出文件名 / CPU 分段
    /// 新项目 / 新素材进来时把导出范围打回「整个源」。
    ///
    /// `ZT_RANGE=入点,出点` 时直接摆成自定义（自动化截图用）。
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
        // `ZT_ZOOM=1..3` 调试口（自动化截图看放大档）
        self.导出缩放 = std::env::var("ZT_ZOOM")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(0);
        self.视起 = 0;
        self.视止 = 0;
    }

    /// 当前生效的导出范围（左闭右开，帧号）。
    ///
    /// * `整个源` → `0..帧数`
    /// * `自定义` → 入点/出点（拖时间轴得到）；还没拖过出点 = 到片尾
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

    /// 时间轴当前的可视窗口（帧号，左闭右开）。
    ///
    /// 倍率由 [`Self::导出缩放`] 定：1× = 全片；放大时**以播放头为中心**，
    /// 到头就贴边（拖到头不空转）。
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

    /// 套用缩放**预设档**（下拉用）：把视窗设成"以导出范围中点为中心"的那一段。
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
        // （原「CUDA 硬解」开关 2026-10-16 退役：硬解 = 「导出硬件」的
        //   CUDA 档的一部分，见 engine::export::导出硬件）
        // 输出名：一行文本，不画框（跟 PR 的"值"同款观感）
        crate::theme::属性文本行(ui, T::导出_输出文件名, &mut self.out_name);
    }

    /// 性能组（2026-10-19 用户定：放在「音频」下面）—— 现在只有 CPU 分段，
    /// 将来导出的并行/缓存项都往这里放。
    fn 导出设置_性能(&mut self, ui: &mut egui::Ui) {
        // ── CPU 分段（2026-10-17 用户设计）：CPU 编码并行段数 1~4 ──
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




    // ── 面板内容：预览 ──────────────────────────────────

    /// 预览面板标题 —— 导入视频后显示**视频文件名**（不含扩展名），没导入时才是「预览」。
    ///
    /// 取自 `Analysis.source`（ffmpeg 那边存的是完整路径），
    /// 这里只取文件名主干，避免标题行被一长串 `D:\Users\…` 撑爆。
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


    // ── 面板内容：操作（段列表 / 日志 / 自检）────────────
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








    // ═══════════════ 预览播放：声音 + 主时钟 ═══════════════
    //
    // 「预览时也播放声音」（2026-10-17 用户要求）。播放头**以音频位置为准**
    // （rodio `get_pos`）——音频卡了画面等它、播完画面到头，不累积漂移；
    // 视频没音轨 / 起播失败 → 回退墙钟（绝对时刻推算，任何刷新率下 1:1 实速，
    // 不像旧版 `dt*60` 在 30fps 素材上跑 2 倍速还跳帧）。

    /// 统一开关播放（▶ 按钮与空格都走这里）。
    fn 设置播放(&mut self, 播: bool) {
        // Core：播放/暂停切换留痕（帧位 + 音轨状态；仅在状态真变化时写）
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
            self.播音 = None; // Drop：杀 ffmpeg + 停声
            self.播放起跑 = None;
            self.音频追帧 = None;
        }
    }

    /// 起一个「从 起帧 开始」的音频会话；无音轨 / 失败 → 墙钟兜底（绝不静默卡住）。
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
            // 分析里响度表空 = 没音轨 → 直接墙钟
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
                // 新建项目窗口开着 → 拖进来的视频当源（不直接开分析）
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

// ═══════════════════════════ 布局引擎 ═══════════════════════════

impl 停靠位 {
    /// 吸附高亮区 —— **命中判定与视觉都用它，保证所见即所得**。
    ///
    /// 对应 PR 的 `UI_FreeformView::GetSnapThresholds`：吸附区是**明确的矩形**，
    /// 不是"指针落在某个带里就算"。所以这里四条边带 + 中央块互不重叠、
    /// 也不留缝 —— 中央块是"抠掉四条边带后剩下的矩形"，与边带严格互补。
    ///
    /// ⚠️ 拖拽改停靠位暂时停用（见 `App::ui` 里的说明），这里连带没人调用了 ——
    /// 代码整段保留，恢复时去掉 `allow` 即可。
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
            // 中央 = 抠掉四条边带后剩下的矩形（与边带严格互补，不留缝也不重叠）。
            // ⚠️ 不用 `shrink2` 是因为上下边带的"高度比例"和左右边带的"宽度比例"
            //    是分别算的，中央块必须跟它们**逐像素对齐**，否则指针会掉进缝里。
            停靠位::中 => egui::Rect::from_min_max(
                egui::pos2(全.left() + w * 边, 全.top() + h * 边),
                egui::pos2(全.right() - w * 边, 全.bottom() - h * 边),
            ),
        }
    }

    /// 指针命中的停靠位 —— **命中判定唯一入口**。
    ///
    /// 逻辑就是「按 取区域() 的矩形求包含」，于是高亮画哪儿、指针判定就准到哪儿，
    /// 不会再出现「高亮看着在左边、松手却落到中央」这类错位。
    ///
    /// 判定顺序：先四个边带（**矮/窄的一边优先**，即上下带比左右带先判，
    /// 避免在角落同时满足两条边带时结果随鼠标抖动而反复横跳），
    /// 都不中才归中央。
    ///
    /// ⚠️ 同 `区域`：拖拽改停靠位停用期间没有调用点，代码保留备用。
    #[allow(dead_code)]
    pub fn 判断命中(全: egui::Rect, 边: f32, pos: egui::Pos2) -> 停靠位 {
        // 角落优先给「更靠近的那条边」：比较到上下边带与左右边带的"深入程度"。
        let 上带 = 全.top() + 全.height() * 边;
        let 下带 = 全.bottom() - 全.height() * 边;
        let 左带 = 全.left() + 全.width() * 边;
        let 右带 = 全.right() - 全.width() * 边;

        let 在上下 = pos.y < 上带 || pos.y > 下带;
        let 在左右 = pos.x < 左带 || pos.x > 右带;

        // 角落：两条边带都命中 → 谁"更贴边"就归谁（相对深入了多少）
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
    /// 某停靠位上、按**排列顺序**排列的面板（最近移动过的在最前 = 最外侧）
    fn 该位的面板(&self, 位: 停靠位) -> Vec<面板> {
        self.顺序
            .iter()
            .copied()
            .filter(|p| self.停靠[p.序号()] == 位)
            .collect()
    }

    /// 改停靠位。**中央不允许空**：若把最后一个中央面板挪走，撤销这次操作。
    /// 成功时把该面板移到排列顺序最前 —— 于是它会占外侧、优先分到空间，
    /// 视觉上就是"新面板把旧面板顶开"。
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
        // 换了停靠位 → 轴可能从"宽"变"高"（或反过来），旧尺寸无意义，
        // 让它下次按 `面板尺寸`（默认尺寸）重新起算。
        self.面板尺寸[p.序号()] = p.默认尺寸();
        self.尺寸需重置[p.序号()] = true;
    }

    /// 某面板之后（排列序更靠后、且同位）的最小尺寸之和 —— 留给它们的保底空间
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
        // ── 滚动结构（2026-10-17 用户定案）──
        // · 操作面板：**面板级不滚动** —— 滚动条由各标签页内容自己提供，
        //   标签栏固定不动。之前外层 `ScrollArea::both` 水平一滚，会把它
        //   连同内容一起拖走，体现不出"标签栏在上、内容在下"的层级与隔离。
        // · 属性 / 时间：外层只做**纵向**滚（滚轮；子面板多了就用它滚）——
        //   水平滚动整个去掉（横向一拖所有子面板一起滑的怪相，用户点名不要）。
        if p == 面板::预览 {
            self.预览面板内容(ui);
        } else if p == 面板::操作 {
            self.操作面板内容(ui);
        } else if p == 面板::参数 {
            // 属性：元数据/参数两列，各自带滚动条（2026-10-17 用户定案）
            self.参数面板内容(ui);
        } else {
            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    // 进入本分支的只可能是「时间」（其余三块上面已分流）
                    self.时间面板内容(ui);
                });
        }
    }

    /// 单个侧边/顶部面板。中央位也是走这里，只是用 Panel::top 占位以便堆叠。
    ///
    /// ## ⚠️ 尺寸真源在谁手里（踩过的坑）
    ///
    /// egui 的 `Panel` **自己**把 `outer_rect` 按 id 存进 `PanelState`（每帧、非拖动时），
    /// `outer_size()` 优先读它，我们传的 `default_size` **只在没有 state 时**生效。
    ///
    /// 曾经的写法是每帧 `self.面板尺寸[p] = r.height()` 读回来 —— **这会每帧缩水**：
    /// egui 内部 `outer_rect` 与 `response.rect` 差了约 10px（frame margin / 分割线），
    /// 读回值比传入值小 10，下一帧又拿它当 `default_size`，于是一帧掉 10px，
    /// 看起来就是「拖动改好的面积自己恢复/缩水了」。
    ///
    /// 现在：**拖动结果交给 egui 的 `PanelState` 保管**，我们只在两处覆盖它 ——
    /// ① 切换停靠位后（轴变了，旧 state 无意义）；② 恢复默认。
    /// 覆盖方式：把 `面板尺寸[p]` 设成目标值，并在**这一帧**传给 `default_size`，
    /// 同时清掉 egui 的 state，让它重新以新值起步。
    fn 绘制单面板(&mut self, ui: &mut egui::Ui, p: 面板, 位: 停靠位) {
        let id = egui::Id::new(("面板", p.序号()));
        let 最小 = p.最小尺寸(位);
        // 该位此刻还剩多少可用（同侧前列的面板已经占走了一部分）
        let 可用 = if 位.判断是否侧边() {
            ui.available_width()
        } else {
            ui.available_height()
        };
        // 「顶开」的核心：本面板最多占到 `可用 − 后面同侧面板的最小值之和`，
        // 于是先来的面板没法把空间吃光，每个面板都保得住自己的最小尺寸。
        let 上限 = (可用 - self.后续最小和(p, 位)).max(最小);
        let 尺寸 = self.面板尺寸[p.序号()].clamp(最小, 上限);

        // 覆盖 egui 的 state：只在这一帧（用户点过按钮 / 刚换过停靠位）才做
        if self.尺寸需重置[p.序号()] {
            let ctx = ui.ctx().clone();
            ctx.data_mut(|d| {
                d.remove::<egui::containers::panel::PanelState>(id);
            });
            self.尺寸需重置[p.序号()] = false;
        }

        // ⚠️ 面板级分割条（4px 黑缝）**保留在所有面板之间**。
        //
        // 曾经试过把底部面板的顶边缝也关掉（`.show_separator_line(位 != 下)`），
        // 结果"时间面板和上面那块"之间失去边界，看起来像一整块 —— 用户要求回滚。
        // 结论：**黑缝是面板与面板之间的唯一边界，一律保留**。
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
        // 返回值只用来确认绘制成功；**不读它的宽高**（见上方文档）。
        let 区 = panel.show(ui, |ui| self.绘制面板体(ui, p));
        // 记下真实矩形：焦点环在布局末尾统一画时，要按邻板夹一次边界（见字段注释）
        self.本帧面板区[p.序号()] = Some(区.response.rect);
        // ⚠️ 传**根层**（面板所在的那一层），别另开一层 —— 见 `面板焦点` 的说明。
        let 根层 = ui.layer_id();
        self.应用面板焦点(ui.ctx(), p, 区.response.rect, 根层);
    }

    /// 面板焦点：**事后命中判定** + 给聚焦面板描一圈 `#00A1D6`。
    ///
    /// ## 为什么用"事后命中"而不是 `ui.interact`
    ///
    /// 面板里全是按钮 / 下拉 / 滑杆。如果拿 `ui.interact(整个面板矩形, Sense::click())`
    /// 去抢点击，会和子控件**争同一个指针事件** —— 要么子控件点不动，
    /// 要么得手写一套"先让子控件消费"的顺序，怎么改都是坑。
    /// 这里改成绘制**结束后**回看这一帧的点击落在哪个矩形里：不注册任何交互，
    /// 天然不会抢事件，也天然支持"面板内部任意位置点击都算"。
    ///
    /// ⚠️ 必须在**面板内容画完之后**调用：拖拽分界线时指针在缝隙上，
    ///    那时矩形还未定，提前判定会把焦点给错的面板。
    fn 应用面板焦点(
        &mut self,
        ctx: &egui::Context,
        p: 面板,
        区: egui::Rect,
        根层: egui::LayerId,
    ) {
        // 这一帧有没有发生点击、点在哪
        let 点 = ctx.input(|i| {
            if i.pointer.any_click() {
                i.pointer.interact_pos()
            } else {
                None
            }
        });
        if let Some(pt) = 点 {
            // ⚠️ **光判"点在不在面板矩形里"不够**：浮窗 / 菜单 / 下拉是**盖在面板上面**的，
            //    点它们的时候指针**同样落在下面那个面板的矩形里** ⇒ 会把焦点判给面板。
            //    表现就是用户报的"点子窗口会穿透触发下面的焦点"。
            //
            //    `Context::layer_id_at()` 只认**可交互的 `Area`**（浮窗 / 菜单 / 下拉），
            //    返回 `None` 才说明这一下真的打到了面板那一层上。
            //    （tooltip 是不可交互的，会被它忽略 —— 那正好：tooltip 本来就不该挡点击。）
            let 顶层 = ctx.layer_id_at(pt);
            // ⚠️ **不能用 `is_some()`**：根 `Ui`（也就是面板所在的那一层）自己
            //    就是一个 `Area`（Background），`layer_id_at` 对面板上的点击
            //    照样返回 `Some(根层)`。得比的是"顶层**是不是**根层"：
            //    顶层不是根层（浮窗 / 菜单 / 下拉）才算打在浮层上。
            let 打在浮层上 = 顶层.is_some() && 顶层 != Some(根层);
            // 调试入口：ZT_FOCUS=1 打印焦点判定的每一步（只读，不改行为）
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
                // 直接覆盖 —— 这就是"焦点同时只有 1 个"的实现。
                self.焦点面板 = Some(p);
            }
        }

        // 只有聚焦的那个面板描边。用 `StrokeKind::Inside` 让它画在面板自己的
        // 矩形**以内**，不去碰面板之间那条 4px 黑缝（那是停靠分隔条的地盘，
        // 覆盖上去会让人以为分界线被选中了）。
        //
        // ★★ **必须画进「根层」，不能另开一层、也不能用 `Foreground`。**（两个 bug 的教训）
        //
        //   · `Order::Foreground` 是**弹层的地盘**（菜单/下拉/tooltip），
        //     这圈框又是在面板画完之后才补的 ⇒ 会**压在弹出来的菜单上面**。
        //   · 改成 `Order::Middle` 只解决了一半：`Window`（浮窗）**也是 Middle**，
        //     而同一 `Order` 里不同 layer 的先后是**按 layer id 的哈希排的**，
        //     不按"谁后创建"——于是框还是会随机压在某几个浮窗上面
        //     （用户第二次报的"边框压在子窗口"就是这个）。
        //
        //   正解：**画进面板自己那一层**（根 `Ui` 的 layer）。同一层内按**绘制先后**
        //   排序，这一步在所有面板之后 ⇒ 框稳稳盖在面板内容上、又稳稳待在
        //   所有 `Area`（浮窗/菜单/提示）之下。
        // ── 只**记录**，不在这里画（2026-10-17 修「节目和操作的面板焦点边框融合」）──
        //
        // 旧版：在面板画完后立刻描边 —— 后面才画的面板（左/右/中央）的背景会把
        // 先画那块的环边缘**盖掉一截**，环就断断续续、和邻板的黑缝粘在一起，
        // 观感就是"两个面板的边框融合了"。
        // 现在：所有面板画完之后（见 `布局` 尾部）统一描一遍，且**向内收 2px、
        // 圆角 3** —— 环老老实实待在被聚焦面板内部，和黑缝有明确间隙。
        if self.焦点面板 == Some(p) {
            self.焦点框 = Some((根层, 区));
        }
    }

    /// 中央堆叠：除最后一个，其余用 Panel::top 占位（自带可拖拽分界线），最后一个吃掉剩余空间
    ///
    /// ## 已知问题（**未修**，留档）
    ///
    /// egui 0.36 里 `Panel::show` 每次都从**根 `Ui` 的完整 available_rect** 起算
    /// （`panel.rs:697`），它**不会**把"先前那个 Panel 占了多少"从父 `Ui` 里扣掉，
    /// 所以侧边板与中央板会互相盖住：
    ///
    /// | 顺序 | 结果（`ZT_DEBUG_SIZE=1` 实测） |
    /// |---|---|
    /// | 侧边 → 中央（当前） | `CentralPanel` 按满宽铺，**把左右侧板整个盖住** —— 右边面板"消失" |
    /// | 中央 → 侧边 | 侧边板压在中央板上，**中央板被挤没** |
    ///
    /// 试过"手工算中央矩形 + `Area` + `scope_builder` 钉 `max_rect`"（本函数早前版本），
    /// 能让侧板不被盖，但中央板**失去 `Panel` 的可拖分界线**，且 `Area` 是浮层、
    /// 与 side panel 的层级关系难控 —— 属于用一个坑换另一个坑。
    ///
    /// → 所以回退到 `CentralPanel`。**要真正解决得换布局方案**：
    ///   把"四个可重排面板"改成"固定槽位"（左/中/右/下各一格），
    ///   或者整体换成 `egui::containers::Resize` 手写一套，不再依赖 egui 的 Panel 避让。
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
                // 最后一块吃剩余空间；给它一个最小高，别让内容被压成一条线
                let 区 = egui::CentralPanel::default_margins().show(ui, |ui| {
                    ui.set_min_height(p.最小尺寸(停靠位::中));
                    self.绘制面板体(ui, p)
                });
                self.本帧面板区[p.序号()] = Some(区.response.rect);
                // 中央面板同样要参与焦点竞争（它在屏幕上最大，点它最自然）
                let 根层 = ui.layer_id();
                self.应用面板焦点(ui.ctx(), p, 区.response.rect, 根层);
            }
        }
    }

    /// 固定底部状态栏
    ///
    /// ## 两个坑（都踩过）
    ///
    /// **① 高度必须够一行**。原来 24px —— 正好卡在行高上，`inner_margin` 上下各 2px
    ///    一吃，内容区只剩 20px，行内元素越界。现在给 28px。
    ///
    /// **② 必须关掉 `show_separator_line`**，这就是「底部白线」的真凶。
    ///    `Panel::bottom` 的分隔线画在 `side.resize_pos(Bottom)` —— 也就是**客户区最底边**，
    ///    而 `resolve_frame` 又给那一侧的 `outer_margin` 加了 `bg_stroke.width`(4px)，
    ///    线因此落在裁剪区外，被 egui 按默认底色混合渲染成一条 **159 灰白的 2px 横贯线**，
    ///    而不是我们设的黑 4px（因为黑是在 `bg_stroke` 里，实际绘制时被裁掉/混合了）。
    ///    实验证据：`show_separator_line(false)` 之后，底扫再无横贯亮线（底部全是 42/18）。
    ///
    ///    而且语义上也不该有：状态栏**贴窗口底边**，它上面是下面板、下面是窗口边缘，
    ///    没有"两个相邻面板"需要分隔 —— 面板之间的黑缝由各面板自己画。
    fn 绘制状态栏(&mut self, ui: &mut egui::Ui) {
        egui::Panel::bottom("状态栏_固定")
            .show_separator_line(false)
            .exact_size(28.0)
            .show(ui, |ui| {
                // 内容纵向居中，别贴着上边缘
                ui.vertical_centered(|ui| self.状态栏内容(ui));
            });
    }

    // ══════════════ 页面路由（2026-10-19 UI 大更新）══════════════


    // ══════════════ 存档（2026-10-19）══════════════

    /// 「新建项目」= 开一个**原生窗口**让用户填名字与源视频（2026-10-19：
    /// 用户定不走系统文件对话框；又改成原生窗口以便上系统亚克力）。
    ///
    /// 项目名就是存档文件名。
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


    /// 打开一份存档（开始页列表 / `--open xxx.MuiSave`）。
    fn 打开存档(&mut self, 名: &str) {
        码::记日志(码::打开存档, format!("{名}"));
        match crate::save::读(名) {
            Ok(sv) => {
                if !std::path::Path::new(&sv.源).exists() {
                    // **源视频丢了要打断注意力**（用户定 2026-10-19）：走系统通知，
                    // 同码同文案进日志。不阻断：先把结果摆上来（时间轴/段还能看），
                    // 导出时自然会报错。
                    crate::notify::发送系统通知(码::存档源丢失, format!("存档「{}」的源视频找不到了：{}", sv.名, sv.源));
                }
                let a = crate::save::转分析(&sv);
                {
                    let mut g = self.shared.lock().unwrap_or_else(|e| e.into_inner());
                    g.result = Some(a);
                    g.running = false;
                }
                // 源还在 → 把视频与预览器一起接上（否则导出预览取不到帧、
                // 信息里的「来源」是空的）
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
                // 置空让主循环接管（顺带校准预览帧率、切预览源）
                self.analysis = None;
                self.跳过下次自动存 = true;
                self.当前项目 = Some(sv.名.clone());
                self.当前工作区 = sv.工作区.clone();
                self.cur = 0;
                // 调试：显式给了 `ZT_PAGE` 就尊重它（自动化截图要停在导出页看数据）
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

    /// 分析结果回传后**自动存盘**（用户定：分析完成即存）。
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

    /// 处置翻转后**更新存档**（用户定：翻转需要更新存档）。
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




    /// 导出页的一个设置组：折叠头 +（展开时）组内设置。
    ///
    /// 「重置」按钮只重置**本组**的项 —— 与编辑页原来的整组重置同语义。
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


    // ── 总布局 ──
    /// 是否还有子窗口开着（决定主界面要不要保持重绘）。
    /// 当前打开的子窗口名单（UI 日志：`tick` 里对比出开/关）。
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


    /// 下载进度留痕：每 10% 一条（同一任务档位不回退；完成/失败时清掉档位）。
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
            // 插件详情是独立原生窗 —— 插件主窗关掉后它还能单独开着，
            // 漏掉它会让「保活线程」停摆（详情窗的关闭/下载按钮就点不动了）。
            || self.插件详情.iter().any(|&b| b)
            || self.export_report.is_some()
            || self.show_about.iter().any(|&b| b)
            || self.新建窗
    }


}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.绘制布局(ui);
        // 子窗口画在所有面板之后（模态感：盖在内容上）
        let ctx = ui.ctx().clone();
        self.新建项目窗(&ctx);
        // ⚠️ **只要有子窗口开着，主界面就一直重绘**（2026-10-21 真 bug）：
        // 子窗口里的按钮只往共享态写「动作」，由**主界面**读取并执行；
        // 但主 viewport 没事干时 egui 不会重绘 → 点了按钮永远没人处理，
        // 表现就是「控件无效」。子窗口自己的 `request_repaint` 只作用于它自己。
        let 有子窗 = self.判断有子窗();
        子窗保活.store(有子窗, std::sync::atomic::Ordering::Relaxed);
        if 有子窗 {
            ctx.request_repaint();
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
        }
    }

    /// 退出前把「待落盘」的性能设置刷掉 —— 覆盖合并窗口内的最后一次变更
    /// （在 220ms 窗口里 Alt+F4 / 点关闭时，不丢设置）。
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

    /// 视口清屏色 —— **必须覆写**，这就是「底部白线」的真凶。
    ///
    /// ## 为什么
    ///
    /// eframe 的默认实现是：
    ///
    /// ```text
    /// egui::Color32::from_rgba_unmultiplied(12, 12, 12, 180).to_normalized_gamma_f32()
    /// ```
    ///
    /// 注意 **alpha = 180（半透明）** —— 它是为「透明窗口 / 圆角阴影」准备的，
    /// 注释里也写着"用一点点透明，这样用户开 transparent 时能立刻看到效果"。
    ///
    /// 我们的窗口**不透明**，于是这个半透明清屏色会跟**窗口背后的桌面**混合。
    /// 桌面是浅色时（浅色壁纸、浏览器白底），混合出来是一条 **亮度 160~200 的灰白**。
    ///
    /// 它出现在**客户区最底边那 2px**，因为 egui 的内容（状态栏）在像素对齐时
    /// 偶尔差半行没铺满，那半行就露出了清屏色 → 肉眼就是**一条横贯的灰白横线**。
    ///
    /// 这也解释了它为什么"间歇出现"：完全取决于抓拍那一刻窗口背后是什么。
    ///
    /// ## 修法
    ///
    /// 返回**不透明**的窗口底色。这样即使露出来，也跟面板/黑缝同色，肉眼不可见。
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        // ⚠️ 必须**透明**（2026-10-20 最终结论）：
        // * **主窗口**不透明（`with_transparent` 已删）→ alpha 被忽略，画面由
        //   `磨砂底` 铺满，不会露黑；
        // * **子窗口**（新建项目 / 关于）是透明窗口 → 这里的透明让 frame buffer
        //   带上 alpha，遮罩的 178 才有效，DWM 的 Acrylic 才透得上来。
        // 之前改成不透明磨砂色，把子窗口的透明一起闷死了（用户实测）。
        [0.0, 0.0, 0.0, 0.0]
    }
}

// ══════════════════════════ 「关于」三页的正文 ══════════════════════════
//
// 都是纯绘制，不碰 `self` —— 所以放成自由函数，别塞进 `impl App` 里占篇幅。
// ⚠️ 换行/分段一律走 `ui.label` 一行一条：别往 label 里塞 `\n`
//    （egui 的 Label 默认不换行，多行要靠 `RichText` + `Label::wrap` 或多次 label）。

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
    // 可选中：授权原文是给人复制走的，不能只能看
    ui.add(
        egui::Label::new(egui::RichText::new(T::OFL_原文).monospace().size(11.0))
            .selectable(true),
    );
}

fn 关于_许可页(ui: &mut egui::Ui) {
    use crate::ui_text as T;
    ui.label(T::关于_许可_开头);
    ui.add_space(3.0);
    // 可选中：许可证原文是给人复制走的，不能只能看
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

/// 「关于」三个窗的**初始**位置（只生效一次，之后由 egui 记住用户拖到哪了）。
///
/// ⚠️ 用 `default_pos` 而**不是** `anchor`：`Area` 每帧都按锚点重设位置，
///    锚定过的窗根本拖不动（拖完下一帧就弹回去）。三个错开一点，
///    同时开三个也不会完全叠在一起。
/// 组件窗口的一行：名称（左）+ 状态/按钮（右）+ 说明（小字）；返回 true = 点了动作按钮。
/// 插件列表行的状态徽章（2026-10-17 列表改「4 项 + 详情子窗」后的形状）
enum 插件态 {
    就绪,
    缺失,
    下载中((u64, u64)),
    筹备中,
}

/// 插件列表的一行：**项名可点**（→ 该项详情子窗，子窗标题 = 项名称）+
/// 右侧状态/进度/按钮。返回 (项名被点, 按钮被点)。
/// 原生子窗口开亚克力（**可重试**）。
///
/// 窗口刚创建的那一帧，`设亚克力` 可能枚举不到 HWND —— 老写法先置"已试过"标记，
/// 一次失败就**永久没有模糊**。这里改成成功才置标记，失败隔 250ms 再试
/// （最多重试 40 次 ≈ 10 秒，之后放弃，不无限骚扰）。
/// `ZT_NO_ACRYLIC` 一律不试。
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

/// 保存采集选择并记日志：成功 Info-Core-042（带路径/字段摘要），失败记信息采集失败。
///
/// 说明：日志留痕属展示/应用层职责 —— `信息采集服务` 只返回类型化错误，不写日志。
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

/// 组件明细子行（✓/✗ + 名 + 可选版本）—— 插件详情子窗用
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
/// 两个硬件下拉（解码 / 计算）的**联动** —— 纯函数，便于单测。
///
/// ## 为什么必须有这条约束
///
/// `scale_cuda` 的输入必须是**留在显存**的帧，而只有 CUDA 解码才产出那种帧。
/// 所以「CPU 解码 + CUDA 计算」（下标 `(0, 1)`）**物理上不成立** ——
/// 界面上不该允许用户选出来（解析层也有一层兜底，但那是最后一道，不该当主路）。
///
/// ## 两个方向
///
/// * `动了解码 == true`：用户改的是**解码**那一行 ⇒ 退回 CPU 时，
///   计算也必须跟着回 CPU（否则就出现不成立的组合了）。
/// * `动了解码 == false`：用户改的是**计算**那一行 ⇒ 它切到 CUDA 时，
///   解码必须一起切上去。
///
/// ⚠️ 另外两个组合都**合法**，别顺手把它们也「规范」掉：
/// `(0,0)` 全 CPU；**`(1,0)` 只换解码** —— 走 `hwdownload` 后 CPU 缩，物理上成立。
fn 联动硬件(动了解码: bool, 新值: usize, 另一个: usize) -> (usize, usize) {
    if 动了解码 {
        // 解码变了：它回 CPU 就带不动 GPU 缩放
        (新值, if 新值 == 0 { 0 } else { 另一个 })
    } else if 新值 != 0 {
        // 计算切到 CUDA：解码必须一起上
        (1, 新值)
    } else {
        (另一个, 新值)
    }
}

/// 流水线开关的**可用性** —— 纯函数，便于单测。
///
/// 返回 `Some(原因)` = 现在开不了：界面整行置灰、浮层解释、显示实际生效值。
///
/// 这两条约束都是**结构性**的，不是性能取舍 —— 所以界面上直接禁掉，
/// 而不是「让它开着但引擎偷偷忽略」。后者正是「设了没生效」的来源：
/// 用户看着开关是「开」，跑起来却是串行，还查不出为什么。
///
/// ① **合并链生效**（= CPU 解码，默认）⇒ 两遍已被并成一遍，没有可重叠的对象；
/// ② **HUD 关** ⇒ 第 2 遍不存在，两遍无从重叠。
fn 判断流水线是否可用(依据hud: bool, 合并链生效: bool) -> Option<&'static str> {
    if 合并链生效 {
        Some(T::流水线_禁用于_合并链)
    } else if !依据hud {
        Some(T::流水线_禁用于_HUD关)
    } else {
        None
    }
}

/// 「并行分段数」的**可用性** —— 纯函数，便于单测。
///
/// 返回 `Some(原因)` = 现在开不了（界面整行置灰、浮层解释、显示实际生效值「关」）。
/// 三条都是**结构性**依赖（不是性能建议），且与引擎侧启用条件一一对应
/// （`engine/mod.rs` 的段版分支：`分片段数 > 1 && use_hud && 池线程 >= 2`）：
///
/// ① **非 CPU 解码** ⇒ 段版挂在「合并链」路径下，CUDA 档没有该路径；
/// ② **HUD 关** ⇒ 段版依赖 NCC 池化（没有 HUD 就没有池）；
/// ③ **工作池 = 1（关）** ⇒ 池线程为 0，段版无法启动。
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

/// 「GPU 混合」的**可用性** —— 纯函数，便于单测。
///
/// = [`段版可用`]（同三条结构性依赖）+ 额外一条：**ffmpeg_mui 就绪**。
/// （GPU 混合是段版的增强——把其中一段换成 NVDEC + canvasgrab 链。）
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

/// 探测 ffmpeg_mui（供「GPU 混合」用；启动时一次）。
///
/// 转调引擎侧统一链：`ZT_FFMPEG_MUI` → ini `ffmpeg_mui_path` → 收纳目录（下载落点）→ exe 旁旧位。
fn 探测ffmpeg_mui() -> Option<String> {
    engine::ffmpeg_setup::找一个能用的mui()
}

#[cfg(test)]
mod 联动测试 {
    use super::联动硬件;

    /// **核心不变量**：任何输入、任何动作，都不会产出「CPU 解码 + CUDA 计算」。
    ///
    /// 这条断言就是整个联动的存在理由，破了就等于界面允许了物理上跑不通的组合。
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

    /// `(1, 0)` 是**合法**组合（CUDA 解码 + CPU 缩放，走 hwdownload），
    /// 别被联动误伤。
    #[test]
    fn 只换解码的组合不被误伤() {
        assert_eq!(联动硬件(true, 1, 0), (1, 0));
    }
}

#[cfg(test)]
mod 流水线测试 {
    use super::判断流水线是否可用;

    /// CPU 解码（默认）⇒ 合并链生效 ⇒ 两遍已被并成一遍，放行不了。
    /// 这是**设计行为**：默认体验里「流水线」就该是灰的 —— 它被合并链取代了。
    #[test]
    fn 合并链生效就禁() {
        let 因 = 判断流水线是否可用(true, true).unwrap();
        assert!(因.contains("合并链"), "应报合并链原因，实际：{因}");
    }

    /// 合并链退场（CUDA 解码回到旧两遍结构）+ HUD 开 ⇒ 唯一能用的组合，放行。
    #[test]
    fn 两遍结构下放行() {
        assert!(判断流水线是否可用(true, false).is_none());
    }

    /// HUD 关 ⇒ 没有第 2 遍可重叠，开了也是空转。
    #[test]
    fn hud_关就禁() {
        let 因 = 判断流水线是否可用(false, false).unwrap();
        assert!(因.contains("HUD"), "应报 HUD 原因，实际：{因}");
    }
}

#[cfg(test)]
mod 段数测试 {
    use super::判断段版是否可用;

    /// 默认配置（CPU 解码 + HUD 开 + 工作池自动）必须放行 —— 这条不过就是默认体验坏了。
    #[test]
    fn 默认配置放行() {
        assert!(判断段版是否可用(true, 0, true).is_none());
    }

    /// 非 CPU 解码 ⇒ 段版没有「合并链」路径可挂，拦住。
    #[test]
    fn 非cpu解码就禁() {
        let 因 = 判断段版是否可用(true, 0, false).unwrap();
        assert!(因.contains("CPU"), "应报 CPU 解码原因，实际：{因}");
    }

    /// HUD 关 ⇒ 没有 NCC 池化，拦住。
    #[test]
    fn hud_关就禁() {
        let 因 = 判断段版是否可用(false, 0, true).unwrap();
        assert!(因.contains("HUD"), "应报 HUD 原因，实际：{因}");
    }

    /// 工作池 = 1（关）⇒ 池线程 0，拦住；0（自动）与 ≥2 都放行。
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

    /// 段版条件全满足 + ffmpeg_mui 就绪 → 放行。
    #[test]
    fn 就绪放行() {
        assert!(判断GPU混合是否可用(true, 0, true, true).is_none());
    }

    /// ffmpeg_mui 缺失 ⇒ 拦住（文案要说清怎么补）。
    #[test]
    fn 无ffmpeg就禁() {
        let 因 = 判断GPU混合是否可用(true, 0, true, false).unwrap();
        assert!(因.contains("ffmpeg"), "应报 ffmpeg 原因，实际：{因}");
    }

    /// 段版的三条前置条件逐条传导（GPU 就绪也救不了）。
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

/// 存档时间 → 「刚刚 / N 分钟前 / N 小时前 / N 天前」（开始页列表用）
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

/// 路径 → 文件名主干（项目名/存档名默认值）
fn 文件名主干(p: &str) -> String {
    std::path::Path::new(p)
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| "未命名".to_string())
}

/// 纯格式化/算术函数测试（不碰 App 状态，便于回归）。
#[cfg(test)]
mod 格式化测试 {
    use super::*;

    #[test]
    fn 生成时间码_帧进位与fps取整() {
        assert_eq!(生成时间码(0, 30.0), "00:00:00:00");
        assert_eq!(生成时间码(29, 30.0), "00:00:00:29");
        // 30 帧 = 1 秒
        assert_eq!(生成时间码(30, 30.0), "00:00:01:00");
        assert_eq!(生成时间码(30 * 60, 30.0), "00:01:00:00");
        assert_eq!(生成时间码(30 * 3600, 30.0), "01:00:00:00");
        // 29.97 先四舍五入成 30（只影响显示）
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

/// 页面/面板的纯元数据测试（不建 App、不碰 egui 上下文）。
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

