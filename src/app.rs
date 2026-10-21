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

impl 区 {
    pub fn 取名称(self) -> &'static str {
        match self {
            Self::编辑 => "编辑",
        }
    }
    pub const 全部: [区; 1] = [区::编辑];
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

/// 文件选择器的共享状态（2026-10-20：原生窗口用 —— 回调借不到 `&mut App`）。
pub struct 选择器态 {
    pub dir: std::path::PathBuf,
    pub sel: Option<std::path::PathBuf>,
    /// 0 无 / 1 分析 / 2 关闭
    pub 动作: u8,
}

impl Default for 选择器态 {
    fn default() -> Self {
        Self {
            dir: std::env::current_dir().unwrap_or_default(),
            sel: None,
            动作: 0,
        }
    }
}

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
    亚克力已应: bool,
    /// 上次检查「颜色.ini」mtime 的时刻（1 秒节流）
    上次查颜色: std::time::Instant,
    /// 设备信息记过了没（只记一次）
    设备已记: bool,
    /// 窗口风格：0 自动 / 1 Win11 亚克力 / 2 Win10 高斯 / 3 关
    窗口风格: u8,
    /// 文件选择器的共享态（原生窗口）
    picker_态: std::sync::Arc<std::sync::Mutex<选择器态>>,
    /// 插件窗口的共享态（原生窗口）
    插件态: std::sync::Arc<std::sync::Mutex<插件窗态>>,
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
    show_picker: bool,
    picker_dir: std::path::PathBuf,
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
    /// 选择器窗当前是不是在「挑 ffmpeg.exe」模式（否则挑视频）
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

/// ⚠️ 目前**没有调用点**（2026-10-21 用户要求"不给用户看后端返回了什么"）——
/// 留着备查：以后要展示技术细节（比如日志面板）可以直接用。
#[allow(dead_code)]
fn 绘制详情框(ui: &mut egui::Ui, 深: bool, 文本: &str) {
    let 底 = if 深 {
        egui::Color32::from_white_alpha(8)
    } else {
        egui::Color32::from_black_alpha(8)
    };
    egui::Frame::NONE
        .fill(底)
        .inner_margin(egui::Margin::symmetric(10, 8))
        .corner_radius(4)
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Wrap);
            ui.label(egui::RichText::new(文本).size(13.5));
        });
}

impl App {
    pub fn new(_cc: &eframe::CreationContext<'_>, dump: bool, open_path: Option<String>) -> Self {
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
            亚克力已应: false,
            上次查颜色: std::time::Instant::now(),
            设备已记: false,
            窗口风格: 0,
            picker_态: std::sync::Arc::new(std::sync::Mutex::new(选择器态::default())),
            插件态: std::sync::Arc::new(std::sync::Mutex::new(插件窗态::default())),
            采集窗: 要显示窗("collect") || crate::collect::检查是否需要询问(),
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
            show_picker: 要显示窗("picker"),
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
        };
        // ── 恢复持久化的性能设置（2026-10-15）──
        // 顺序在最后：清缓存/迁移旧位文件等启动动作都在各字段就绪之后。
        app.恢复性能设置();
        // `ZT_NEW=1`：启动即开「新建项目」原生窗口（自动化截图/自检用）
        if std::env::var_os("ZT_NEW").is_some() || 要显示窗("new") {
            app.新建项目();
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
    fn 构建引擎配置(&self, fps: f32) -> engine::Cfg {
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
            Err(e) => 码::记日志(码::模板加载失败, format!("{}: {e}", T::日志_模板加载失败)),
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
            码::记日志(码::导出失败, format!("{}", T::导出失败_无保留区间));
            码::记日志(码::导出失败, T::导出失败_无保留区间);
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
            g.stage = T::阶段_导出准备.into();
        }
        engine::export::spawn(共享状态, 参, ff, tx);
        self.selftest.mark("导出（trim+concat）", "已启动后台导出");
    }

    /// 每帧轮询导出线程的结果。
    fn 轮询导出(&mut self, ctx: &egui::Context) {
        if self.exporting {
            ctx.request_repaint();
        }
        let Some(rx) = self.export_rx.as_ref() else {
            return;
        };
        let mut done = None;
        while let Ok(r) = rx.try_recv() {
            done = Some(r);
        }
        if let Some(r) = done {
            self.exporting = false;
            self.export_rx = None;
            let 标 = if r.成功 {
                T::导出结果_标题(true)
            } else {
                T::导出结果_标题(false)
            };
            self.export_ok = r.成功;
            self.export_report = Some(format!(
                "{}\n\n{}\n\n编码器：{}\n用时：{:.1} 秒",
                标,
                r.消息,
                r.实际编码器,
                r.用时秒
            ));
        }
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
                        .unwrap_or_else(|| T::核查_齐备.to_string());
                    let _ = tx2.send(T::下载消息::完成(源, 摘要));
                }
                Err(e) => {
                    let _ = tx2.send(T::下载消息::失败(e));
                }
            }
        });
        self.下载_rx = Some(rx);
    }

    /// 轮询 ffmpeg 检测 / 下载的线程回传
    fn ffmpeg_tick(&mut self, ctx: &egui::Context) {
        // ── 检测结果 ──
        let mut 检测结果 = None;
        let mut 关掉 = false;
        if let Some(rx) = &self.ff_rx {
            match rx.try_recv() {
                Ok(r) => {
                    检测结果 = Some(r);
                    关掉 = true;
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => 关掉 = true,
                Err(std::sync::mpsc::TryRecvError::Empty) => {}
            }
        }
        if 关掉 {
            self.ff_rx = None;
        }
        if let Some(r) = 检测结果 {
            self.ff_探测中 = false;
            match r {
                Some(p) => {
                    let 摘要 = engine::ffmpeg_setup::核查缓存(&p)
                        .map(|a| a.摘要())
                        .unwrap_or_default();
                    码::记日志(码::ffmpeg候选核查, T::拼装日志_ffmpeg通过(&p, &摘要));
                    self.ff = Some(p);
                    self.ff_不可用原因.clear();
                    // 找到可用 ffmpeg → 如果之前只是想看视频，现在可以真的分析了
                    if let Some(v) = self.open_path.clone() {
                        if self.analysis.is_none()
                            && !self.shared.lock().unwrap_or_else(|e| e.into_inner()).running
                        {
                            self.start_real(&v);
                        }
                    }
                }
                None => {
                    // 说明"为什么不能用"：把第一个存在的候选的缺失项报出来
                    let mut 原因 = String::new();
                    for c in engine::ffmpeg_setup::收集候选("") {
                        if c == "ffmpeg" || !std::path::Path::new(&c).exists() {
                            continue;
                        }
                        if let Some(a) = engine::ffmpeg_setup::核查缓存(&c) {
                            码::记日志(码::ffmpeg候选不可用, T::拼装日志_ffmpeg不通过(&c, &a.缺什么()));
                            原因 = a.缺什么();
                        }
                    }
                    self.ff_不可用原因 = 原因;
                    self.ff = None;
                }
            }
        }

        // ── 下载进度 ──
        let mut 消息集 = Vec::new();
        let mut 清 = false;
        if let Some(rx) = &self.下载_rx {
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
                T::下载消息::进度(已, 总) => {
                    let t = self
                        .下载
                        .as_ref()
                        .map(|(_, _, t)| t.clone())
                        .unwrap_or_else(|| T::ffmpeg_检测中.to_string());
                    self.下载 = Some((已, 总, t));
                    ctx.request_repaint_after(std::time::Duration::from_millis(80));
                }
                T::下载消息::完成(源, 摘要) => {
                    码::记日志(码::插件下载完成, format!("{源}（{摘要}）"));
                    码::记日志(码::组件下载进度, T::拼装日志_下载开始(&源));
                    码::记日志(码::组件下载进度, T::拼装日志_下载完成(
                            &源,
                            &engine::ffmpeg_setup::目标路径().display().to_string(),
                        ));
                    码::记日志(码::组件下载进度, format!("能力核查：{摘要}"));
                    self.下载 = None;
                    清 = true;
                    // 重新做一次核查，把状态条点亮
                    self.ff_已检测 = false;
                    self.检测ffmpeg();
                    if self.show_components {
                        self.刷新组件快照();
                    }
                }
                T::下载消息::失败(e) => {
                    码::记日志(码::插件下载失败, format!("{e}"));
                    码::记日志(码::组件下载失败, format!("下载失败：{e}"));
                    self.下载 = None;
                    self.ff_不可用原因 = e;
                    清 = true;
                }
            }
        }
        if 清 {
            self.下载_rx = None;
        }

        // 探测中有线程在跑 → 保持重绘，好让"检测中"能变成结果
        if self.ff_探测中 || self.下载.is_some() {
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
        }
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

    /// 轮询 GPU 下载线程的回传（每帧调）。
    fn mui_tick(&mut self, ctx: &egui::Context) {
        let mut 消息集 = Vec::new();
        let mut 清 = false;
        if let Some(rx) = &self.mui下载_rx {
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
                T::MUI下载消息::进度(已, 总) => {
                    self.mui下载 = Some((已, 总));
                    ctx.request_repaint_after(std::time::Duration::from_millis(80));
                }
                T::MUI下载消息::完成(p) => {
                    码::记日志(码::组件下载进度, format!(
                            "ffmpeg_mui 下载完成：{}（已自动开启 GPU 混合）",
                            p.display()
                        ));
                    self.ffmpeg_mui = Some(p.to_string_lossy().to_string());
                    self.gpu混合 = true; // 用户点开时才触发下载 → 完成即开
                    self.存性能设置();
                    self.mui下载 = None;
                    清 = true;
                    if self.show_components {
                        self.刷新组件快照();
                    }
                }
                T::MUI下载消息::失败(e) => {
                    码::记日志(码::组件下载失败, format!("ffmpeg_mui 下载失败：{e}"));
                    self.mui下载 = None;
                    清 = true;
                }
            }
        }
        if 清 {
            self.mui下载_rx = None;
        }
        if self.mui下载.is_some() {
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
        }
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
                    self.dlss下载 = Some((名, 已, 总));
                    ctx.request_repaint_after(std::time::Duration::from_millis(80));
                }
                T::DLSS下载消息::完成(名, p) => {
                    码::记日志(码::组件下载进度, format!("组件 {名} 就位：{}", p.display()));
                    self.dlss下载 = None;
                    if self.show_components {
                        self.刷新组件快照();
                    }
                }
                T::DLSS下载消息::失败(名, e) => {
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
            工具超分: engine::ffmpeg_setup::依赖目录()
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

    fn 插件窗口内容(&mut self, ui: &mut egui::Ui) {
        ui.label(T::插件_说明);
        ui.add_space(6.0);
        crate::theme::内部分隔线(ui);
        ui.add_space(6.0);

        // ── 四个插件项（2026-10-17 用户要求「列表放 4 个项」，预增「音频提纯」）──
        // 列表一行一项：**项名可点 → 该项自己的详情子窗**（子窗标题 = 项名称）；
        // 行右侧只留一枚状态徽章（就绪 / 缺失 / 下载中 / 筹备中），明细都在子窗里。
        for i in 0..4usize {
            let (态, 按钮) = match i {
                0 => {
                    let 进度 = self.mui下载.as_ref().map(|(已, 总)| (*已, *总));
                    match 进度 {
                        Some(p) => (插件态::下载中(p), None),
                        None if self.组件快照.mui => (插件态::就绪, None),
                        None => (插件态::缺失, Some(T::组件_下载)),
                    }
                }
                3 => (插件态::筹备中, None),
                _ => {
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
                    match 进度 {
                        Some(p) => (插件态::下载中(p), None),
                        None if 缺.is_empty() => (插件态::就绪, None),
                        None => (插件态::缺失, Some(T::插件_下载缺失)),
                    }
                }
            };
            let (点名, 点钮) = 插件行(ui, T::插件_项名(i), 态, 按钮);
            if 点名 {
                self.插件详情[i] = true;
            }
            if 点钮 {
                match i {
                    0 => self.开始下载mui(),
                    1 => self.开始下载插件(engine::dlss::CUDA插件组成),
                    2 => self.开始下载插件(engine::dlss::DLSS插件组成),
                    _ => {}
                }
            }
            ui.add_space(2.0);
            crate::theme::内部分隔线(ui);
            ui.add_space(4.0);
        }

        ui.add_space(2.0);
        组件子行(ui, "NGX 核心（驱动自带，无需下载）", self.组件快照.核心, "");
        ui.add_space(6.0);
        if ui.small_button(T::组件_刷新).clicked() {
            self.刷新组件快照();
        }
    }

    /// 插件详情子窗内容（索引：0=mui / 1=CUDA / 2=DLSS / 3=音频提纯）。
    /// 由 `windows()` 以**项名称**为标题打开 —— 2026-10-17 用户要求。
    fn 插件详情窗内容(&mut self, ui: &mut egui::Ui, i: usize) {
        match i {
            0 => {
                ui.label(T::插件_mui说明);
                ui.add_space(6.0);
                let 进度 = self.mui下载.as_ref().map(|(已, 总)| (*已, *总));
                match 进度 {
                    Some((已, 总)) => {
                        ui.horizontal(|ui| {
                            ui.spinner();
                            if 总 > 0 {
                                crate::theme::下载进度条(ui, 已, 总);
                            } else {
                                ui.label(T::组件_下载中);
                            }
                        });
                    }
                    None if self.组件快照.mui => {
                        ui.colored_label(egui::Color32::from_rgb(80, 190, 110), T::组件_就绪);
                    }
                    None => {
                        ui.horizontal(|ui| {
                            ui.colored_label(egui::Color32::from_rgb(230, 170, 70), T::组件_缺失);
                            if ui.button(T::组件_下载).clicked() {
                                self.开始下载mui();
                            }
                        });
                    }
                }
            }
            1 | 2 => {
                if i == 1 {
                    ui.label(T::插件_cuda说明);
                } else {
                    ui.label(T::插件_dlss说明);
                }
                ui.add_space(6.0);
                if i == 1 {
                    组件子行(
                        ui,
                        &format!("超分工具 {}", engine::dlss::工具名),
                        self.组件快照.工具超分,
                        "",
                    );
                    组件子行(
                        ui,
                        &format!("DLISR 引擎 {}", engine::dlss::引擎名),
                        self.组件快照.dlisr,
                        "",
                    );
                } else {
                    组件子行(
                        ui,
                        &format!("帧生成工具 {}", engine::dlss::帧生成工具名),
                        self.组件快照.工具zt,
                        "",
                    );
                    组件子行(
                        ui,
                        &format!("帧生成引擎 {}", engine::dlss::帧生成引擎名),
                        self.组件快照.帧生成.is_some(),
                        self.组件快照.帧生成.as_deref().unwrap_or(""),
                    );
                    组件子行(
                        ui,
                        &format!("DLAA 引擎 {}", engine::dlss::DLAA引擎名),
                        self.组件快照.dlaa.is_some(),
                        self.组件快照.dlaa.as_deref().unwrap_or(""),
                    );
                }
                ui.add_space(6.0);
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
                match 进度 {
                    Some((已, 总)) => {
                        ui.horizontal(|ui| {
                            ui.spinner();
                            if 总 > 0 {
                                crate::theme::下载进度条(ui, 已, 总);
                            } else {
                                ui.label(T::组件_下载中);
                            }
                        });
                    }
                    None if 缺.is_empty() => {
                        ui.colored_label(egui::Color32::from_rgb(80, 190, 110), T::组件_就绪);
                    }
                    None => {
                        ui.horizontal(|ui| {
                            ui.colored_label(egui::Color32::from_rgb(230, 170, 70), T::组件_缺失);
                            if ui.button(T::插件_下载缺失).clicked() {
                                self.开始下载插件(组成);
                            }
                        });
                    }
                }
            }
            _ => {
                ui.label(T::插件_提纯说明);
                ui.add_space(6.0);
                ui.label(
                    egui::RichText::new(T::插件_筹备中).color(crate::theme::弱文字色(ui)),
                );
            }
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

    /// 打开「选视频」—— 走**自研选择器窗**（2026-10-21 删掉 rfd 系统文件对话框）。
    fn open_system_dialog(&mut self) {
        码::静默记日志(码::系统对话框, "打开选择器窗（选视频）");
        self.picker_选exe = false;
        self.show_picker = true;
    }

    /// 选一个自定义的 `ffmpeg.exe` —— 同样走自研选择器窗（exe 模式）。
    fn 选ffmpeg(&mut self) {
        if self.show_picker {
            return;
        }
        self.picker_选exe = true;
        self.show_picker = true;
    }

    /// 每帧的公共逻辑（轮询结果、fps、dump）
    fn tick(&mut self, ctx: &egui::Context) {
        self.frames_drawn += 1;
        if self.tick刻.is_none() {
            self.tick刻 = Some(std::time::Instant::now());
        }
        self.首帧居中(ctx);
        self.调试截图(ctx);
        let dt = ctx.input(|i| i.stable_dt);
        self.selftest.fps = if dt > 0.0 { 1.0 / dt } else { 0.0 };

        // ── Core：首帧 / 窗口状态 / 关闭请求 / 30s 心跳（2026-10-26 加量）──
        if !self.已记首帧 {
            self.已记首帧 = true;
            let (宽, 高) = ctx.input(|i| {
                i.viewport()
                    .inner_rect
                    .map(|矩形| (矩形.width(), 矩形.height()))
                    .unwrap_or((0.0, 0.0))
            });
            码::记日志(
                码::首帧已绘制,
                format!(
                    "启动→首帧 {:.0} ms · 窗口 {:.0}×{:.0} · 缩放 {:.2} · 页面 {} · {}",
                    self.启动时刻.elapsed().as_secs_f64() * 1000.0,
                    宽,
                    高,
                    ctx.pixels_per_point(),
                    self.当前页.取名称(),
                    if self.dark { "深色" } else { "浅色" },
                ),
            );
        }
        // 窗口状态（焦点/最小化/最大化）：只在变化时留痕
        let 窗口态 = ctx.input(|i| {
            let v = i.viewport();
            (
                v.focused.unwrap_or(false),
                v.minimized.unwrap_or(false),
                v.maximized.unwrap_or(false),
            )
        });
        if let Some(旧态) = self.上次窗口态 {
            if 旧态 != 窗口态 {
                码::记日志(
                    码::窗口状态变化,
                    format!(
                        "焦点 {} · 最小化 {} · 最大化 {}",
                        if 窗口态.0 { "有" } else { "无" },
                        if 窗口态.1 { "是" } else { "否" },
                        if 窗口态.2 { "是" } else { "否" },
                    ),
                );
            }
        }
        self.上次窗口态 = Some(窗口态);
        // 关闭请求：只记一次（随后由 eframe / on_exit 走退出链）
        if ctx.input(|i| i.viewport().close_requested()) && !self.已记关闭请求 {
            self.已记关闭请求 = true;
            码::记日志(
                码::关闭请求,
                format!(
                    "主窗口收到关闭请求 · 已运行 {:.0}s · 设置待落盘 {}",
                    self.启动时刻.elapsed().as_secs_f64(),
                    self.设置待落盘,
                ),
            );
        }
        // 30s 状态心跳：长时间运行时也能看出「当时在干什么」
        if self.上次心跳.elapsed() >= std::time::Duration::from_secs(30) {
            self.上次心跳 = std::time::Instant::now();
            let (运行, 进度, 阶段, 总帧) = {
                let g = self.shared.lock().unwrap_or_else(|e| e.into_inner());
                (g.running, g.progress, g.stage.clone(), g.总帧)
            };
            let (宽, 高) = ctx.input(|i| {
                i.viewport()
                    .inner_rect
                    .map(|矩形| (矩形.width(), 矩形.height()))
                    .unwrap_or((0.0, 0.0))
            });
            码::记日志(
                码::状态心跳,
                format!(
                    "已运行 {:.0}s · 页面 {} · 分析 {} {:.0}% · 阶段 {} · 播放 {} 帧 {}/{} · 窗口 {:.0}×{:.0} · 子窗 {} · 吞吐 {:.0} 帧/s",
                    self.启动时刻.elapsed().as_secs_f64(),
                    self.当前页.取名称(),
                    if 运行 { "进行中" } else { "空闲" },
                    进度 * 100.0,
                    if 阶段.is_empty() { "无" } else { 阶段.as_str() },
                    if self.playing { "播放" } else { "暂停" },
                    self.cur,
                    总帧,
                    宽,
                    高,
                    if self.判断有子窗() { "有" } else { "无" },
                    self.吞吐,
                ),
            );
        }

        // 首帧：先探测本机 ffmpeg（后台线程，不阻塞首帧）
        if !self.ff_已检测 && self.frames_drawn >= 1 {
            self.ff_已检测 = true;
            self.检测ffmpeg();
        }
        self.ffmpeg_tick(ctx);
        self.mui_tick(ctx);
        self.dlss_tick(ctx);
        // 性能设置落盘（变更安静 220ms 后合并写一次，见 设置落盘_tick）
        self.设置落盘_tick(ctx);

        // 开箱**不自动加载任何素材**：要么用户拖文件 / 用菜单打开，要么是显式的 `--open`。
        //
        // ⚠️ `--dump` 单独出现（没跟 `--open`）现在**什么都不会发生** —— 以前它会去跑
        //    模拟数据。要看时间轴/曲线那几项自检，得写全：`--dump --open <视频>`。
        if self.frames_drawn == 1
            && self.analysis.is_none()
            && !self.shared.lock().unwrap_or_else(|e| e.into_inner()).running
        {
            if let Some(p) = self.open_path.clone() {
                if crate::save::是存档路径(&p) {
                    self.打开存档(&文件名主干(&p));
                } else {
                    self.start_real(&p);
                }
            }
        }

        // ── 处理帧/s（状态栏「帧/s」；2026-10-17）──
        // 由 progress 增量 + 总帧数推算（段版/并行/单管道/导出口径统一：
        // progress 是全局单调量）；EMA 平滑；收尾/停顿阶段保持最后一次值。
        {
            let (running, prog, 总帧, 阶段) = {
                let g = self.shared.lock().unwrap_or_else(|e| e.into_inner());
                (g.running, g.progress, g.总帧, g.stage.clone())
            };
            // ── Core：阶段切换 + 每 10% 进度里程碑（分析/导出/段版都走这里）──
            if !阶段.is_empty() && 阶段 != self.上次阶段 {
                self.上次阶段 = 阶段.clone();
                码::记日志(码::阶段切换, 阶段);
            }
            if running && 总帧 > 0 {
                let 档 = ((prog.clamp(0.0, 1.0) * 10.0).floor() as u8).min(10);
                if 档 != self.上次进度档 {
                    self.上次进度档 = 档;
                    码::记日志(
                        码::进度里程碑,
                        format!(
                            "{}% · 约 {}/{} 帧",
                            档 * 10,
                            (prog.clamp(0.0, 1.0) * 总帧 as f32) as usize,
                            总帧,
                        ),
                    );
                }
            } else if !running {
                self.上次进度档 = 0;
            }
            if running && 总帧 > 0 {
                let now = std::time::Instant::now();
                let dt = now.duration_since(self.吞吐基准.1).as_secs_f32();
                if dt >= 0.4 {
                    let dp = (prog - self.吞吐基准.0).max(0.0);
                    let inst = dp * 总帧 as f32 / dt;
                    if inst > 0.0 {
                        self.吞吐 = if self.吞吐 <= 0.0 {
                            inst
                        } else {
                            self.吞吐 * 0.55 + inst * 0.45
                        };
                    }
                    self.吞吐基准 = (prog, now);
                }
            }
        }

        // ── 保活重绘（2026-10-17 修「第一次分析完界面没有结果/预览」）──
        //
        // 根因：egui 只在有事件/被请求时重绘。分析进行中靠进度条那段
        // `request_repaint` 续命；**分析刚结束的那一瞬**若没有任何重绘被排上，
        // 主循环静止 → 下面「结果回传」永远等不到下一次 tick——界面看起来
        // 「跑了一遍却什么都没出」。这里加一道与界面布局无关的保命绳：
        // 只要「分析/导出在转」或「引擎已有结果但界面还没取走」→ 80ms 保活。
        {
            let (running, 有待取) = {
                let g = self.shared.lock().unwrap_or_else(|e| e.into_inner());
                (g.running, g.result.is_some() && self.analysis.is_none())
            };
            if running || 有待取 {
                ctx.request_repaint_after(std::time::Duration::from_millis(80));
            }
        }

        if self.analysis.is_none() {
            let mut 取了 = false;
            if let Ok(g) = self.shared.lock() {
                if let Some(r) = &g.result {
                    self.analysis = Some(Arc::new(r.clone()));
                    // 预览器帧率校准（2026-10-17）：预览 seek 的「帧→秒」换算
                    // 要用素材真帧率（打开时的占位 30 对非 30fps 素材会偏 25%）。
                    if let Some(p) = self.previewer.as_ref() {
                        p.设帧率(r.fps);
                    }
                    取了 = true;
                }
            }
            if 取了 {
                码::记日志(码::分析结果已回传, "");
                // 分析完成即存盘（用户定）；刚打开存档的那一次跳过
                self.分析后存盘();
            }
        }

        // 分析完成后：让预览跟着时间轴指针走
        if self.analysis.is_some() && !self.shared.lock().unwrap_or_else(|e| e.into_inner()).running {
            if let Some(pv) = self.previewer.as_mut() {
                pv.request(self.cur);
                if let Some(f) = pv.poll() {
                    self.live = Some(f);
                }
                // 还没拿到目标帧 → 过一会儿再看（egui 不自动重绘）
                if pv.last_got != Some(self.cur) {
                    ctx.request_repaint_after(std::time::Duration::from_millis(60));
                }
            }
        }

        // 系统文件对话框的结果（在独立线程里跑的，见 open_system_dialog / 选ffmpeg）
        //
        // ⚠️ 这个 channel 被**两个用途**共用（选视频 / 选 ffmpeg.exe），
        //    靠 `file_rx_是ffmpeg` 区分回传意图 —— 否则选完 ffmpeg 会去
        //    `start_real("…ffmpeg.exe")` 拿它当视频分析。
        let mut picked = None;
        let mut clear_rx = false;
        if let Some(rx) = &self.file_rx {
            match rx.try_recv() {
                Ok(r) => {
                    picked = r;
                    clear_rx = true;
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => clear_rx = true,
                Err(std::sync::mpsc::TryRecvError::Empty) => {}
            }
        }
        if clear_rx {
            self.file_rx = None;
        }
        if let Some(p) = picked {
            let 是ffmpeg = self.file_rx_是ffmpeg;
            self.file_rx_是ffmpeg = false;
            let s = p.to_string_lossy().to_string();
            if 是ffmpeg {
                // 记住 + 立刻重新检测，让状态条当场反映结果
                match engine::ffmpeg_setup::记住路径(&s) {
                    Ok(()) => 码::记日志(码::自定义FFmpeg路径, T::ffmpeg_自定义已存(&s)),
                    Err(e) => 码::记日志(码::自定义FFmpeg路径保存失败, T::ffmpeg_自定义存不下(&e)),
                }
                engine::ffmpeg_setup::清理缓存();
                self.ff = None;
                self.ff_已检测 = false;
                self.ff_不可用原因.clear();
                self.selftest.mark("ffmpeg 自定义位置", &s);
            } else {
                self.selftest.mark("系统文件对话框 rfd", "已选择文件");
                self.start_real(&s);
            }
        }
        if self.analysis.is_some() {
            self.analysis_frames += 1;
            self.selftest.mark("后台线程 + 进度回传", "结果已回传主线程");
            self.selftest.mark("时间轴色块绘制", "2400 帧 / 段级聚合");
            self.selftest.mark("大列表虚拟滚动", "");
        }
    }

    // ── 菜单栏 ──────────────────────────────────────────
    fn menu(&mut self, ui: &mut egui::Ui) {
        egui::Panel::top("menubar").show(ui, |ui| {
            egui::MenuBar::new().ui(ui, |ui| {
                ui.menu_button(T::菜单_文件, |ui| {
                    if ui.button(T::文件_打开_系统对话框).clicked() {
                        self.open_system_dialog();
                        ui.close();
                    }
                    if ui.button(T::文件_打开_内置选择器).clicked() {
                        self.show_picker = true;
            {
                let mut g = self
                    .picker_态
                    .lock()
                    .unwrap_or_else(|e| e.into_inner());
                g.dir = self.picker_dir.clone();
                g.sel = self.picker_sel.clone();
                g.动作 = 0;
            }
                        {
                            let mut g = self
                                .picker_态
                                .lock()
                                .unwrap_or_else(|e| e.into_inner());
                            g.dir = self.picker_dir.clone();
                            g.sel = self.picker_sel.clone();
                            g.动作 = 0;
                        }
                        ui.close();
                    }
                    // ⚠️ 「模拟分析」（`engine::sim` 造的假数据）**已删除** ——
                    //    它只用来撑 UI 形态，却让人分不清"这个界面到底能不能干活"。
                    //    现在**没素材就是空的**，要看数据必须真的打开一个视频。
                    crate::theme::内部分隔线(ui);
                    if ui.button(T::文件_退出).clicked() {
                        ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                });
                ui.menu_button(T::菜单_编辑, |ui| {
                    if ui.button(T::编辑_重置参数).clicked() {
                        let d = engine::Cfg::default();
                        self.freeze_diff = d.freeze_diff;
                        self.hud_thresh = d.hud_thresh;
                        self.最短段 = d.min_seg as u32;
                        self.keep_frames = d.keep_head as u32;
                        self.删除无效暂停 = d.删除无效暂停;
                        self.跳跃暂停反向缓冲 = d.跳跃暂停反向缓冲;
                        self.use_hud = d.use_hud;
                        self.per_frame = d.per_frame;
                        ui.close();
                    }
                    if ui.button(T::编辑_清空日志).clicked() {
                        self.shared.lock().unwrap_or_else(|e| e.into_inner()).日志行.clear();
                        ui.close();
                    }
                });
                ui.menu_button(T::菜单_视图, |ui| {
                    ui.checkbox(&mut self.show_selftest, T::视图_自检面板);
                    ui.checkbox(&mut self.show_scores, T::视图_叠加匹配分)
                        .on_hover_text(T::说明_匹配分);
                    ui.checkbox(&mut self.show_diffs, T::视图_叠加帧差)
                        .on_hover_text(T::说明_帧差);
                    crate::theme::内部分隔线(ui);
                    if ui.checkbox(&mut self.dark, T::视图_深色主题).changed() {
                        码::记日志(码::切换主题, format!("{}", if self.dark { "深色" } else { "浅色" }), );
                        let ctx = ui.ctx().clone();
                        crate::theme::应用(&ctx, self.dark);
                        self.selftest.mark("浅色/深色主题切换", "已切换");
                    }
                    // 子窗口风格（2026-10-20）：主窗口放弃透明，只影响原生子窗口
                    ui.menu_button("子窗口风格", |ui| {
                        let 风格 = ["自动（按系统）", "Win11 亚克力", "Win10 高斯", "关闭"];
                        for (i, 名) in 风格.iter().enumerate() {
                            if ui
                                .selectable_label(self.窗口风格 == i as u8, *名)
                                .clicked()
                            {
                                self.窗口风格 = i as u8;
                                if i == 3 {
                                    let _ = crate::acrylic::取消亚克力(T::新建_标题);
                                } else if let Err(e) = crate::acrylic::设亚克力(
                                    T::新建_标题,
                                    self.dark,
                                    false,
                                    self.窗口风格,
                                ) {
                                    码::记日志(码::窗口风格切换失败, format!("{e}（下次开窗生效）"));
                                }
                                ui.close();
                            }
                        }
                    });
                    // 主窗口的「窗口风格」切换**已撤**（2026-10-20）：
                    // layered 窗口上 Acrylic/Mica 都不生效，切了只会"黑屏/无变化"。
                    // 亚克力只保留给原生子窗口（新建项目 / 关于）。


                    crate::theme::内部分隔线(ui);
                    // 「按住标题栏拖动」这句操作说明走浮层，不占菜单里的版面
                    // ── 面板布局（2026-10-17 用户要求**暂时注释掉**，不占菜单版面；
                    //    要恢复：把下面整段解开即可）──
                    // ui.menu_button(T::菜单_面板布局, |ui| {
                    //     for p in 面板::全部 {
                    //         let 当前 = self.停靠[p.序号()];
                    //         ui.menu_button(
                    //             format!("{}　·　{}", p.取名称(), 当前.取名称()),
                    //             |ui| {
                    //                 for 位 in [
                    //                     停靠位::左,
                    //                     停靠位::右,
                    //                     停靠位::上,
                    //                     停靠位::下,
                    //                     停靠位::中,
                    //                 ] {
                    //                     if ui
                    //                         .selectable_label(当前 == 位, 位.取名称())
                    //                         .clicked()
                    //                     {
                    //                         self.停靠面板到(p, 位);
                    //                         ui.close();
                    //                     }
                    //                 }
                    //             },
                    //         );
                    //     }
                    //     crate::theme::内部分隔线(ui);
                    //     if ui.button(T::布局_恢复默认).clicked() {
                    //         self.恢复默认布局();
                    //         ui.close();
                    //     }
                    // })
                    // .response
                    // .on_hover_text(T::布局_说明);
                    // ── 面板焦点（2026-10-17 用户新增：**指定面板获得焦点**）──
                    // 点一个面板名 → 它获得焦点（青色环；与鼠标点击同一套机制）。
                    ui.menu_button(T::菜单_面板焦点, |ui| {
                        for p in 面板::全部 {
                            if ui
                                .selectable_label(self.焦点面板 == Some(p), p.取名称())
                                .clicked()
                            {
                                self.焦点面板 = Some(p);
                                ui.close();
                            }
                        }
                    })
                    .response
                    .on_hover_text(T::焦点_说明);
                });
                // 插件：**菜单列表**（2026-10-17 用户定案）——
                // 第一项**固定为「插件管理」**（打开管理窗口）；下面四项各开
                // 自己的详情子窗（标题 = 项名，与插件窗口里的列表一一对应）。
                ui.menu_button(T::菜单_插件, |ui| {
                    if ui.button(T::插件_管理).clicked() {
                        self.show_components = true;
                        self.刷新组件快照();
                        ui.close();
                    }
                    crate::theme::内部分隔线(ui);
                    for i in 0..4usize {
                        if ui.button(T::插件_项名(i)).clicked() {
                            self.插件详情[i] = true;
                            ui.close();
                        }
                    }
                })
                .response
                .on_hover_text("插件列表：第一项固定「插件管理」，其余点开 = 各自详情");
                // 帮助：三项各开**自己那一个**窗（索引与 `帮助_条目` 一一对应）。
                ui.menu_button(T::菜单_帮助, |ui| {
                    for (i, 名) in T::帮助_条目.iter().enumerate() {
                        if ui.button(*名).clicked() {
                            self.show_about[i] = true;
                            ui.close();
                        }
                    }
                });
            });
            self.selftest.mark("菜单栏 MenuBar", "5 个菜单");
        });
    }

    // ── ffmpeg 状态条：参数面板最上面那条 ────────────────
    //
    // 三态：
    //   · 已就绪 → 一行绿字路径，鼠标悬停看版本与能力摘要
    //   · 检测中 → 转圈 + "检测中…"
    //   · 没有   → 红字 + 一个"下载定制 ffmpeg"按钮（下载中变成进度条）
    fn ffmpeg_状态条(&mut self, ui: &mut egui::Ui) {
        // ⚠️ 不用 `Frame::group` —— 它给 `bg_stroke`（现在是**面板之间的黑粗缝 4px**）
        //    描一圈，出来的框又黑又重，比它要表达的"状态"抢眼得多。
        //    状态条是个信息行，不该有框：改用 `分组框`（浅底 + 一丁点描边）。
        crate::theme::分组框(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new(T::ffmpeg_标题).strong());
                match (&self.ff, &self.下载, &self.ff_探测中) {
                    // 下载中：转圈 + 进度条（断点续传时进度从断点起跳）
                    (_, Some((已, 总, _)), _) => {
                        ui.spinner();
                        if *总 > 0 {
                            crate::theme::下载进度条(ui, *已, *总);
                        } else {
                            // 总大小未知（还没收到第一个进度）—— 文字兜底
                            ui.label(T::ffmpeg_检测中);
                        }
                    }
                    // 判断是否就绪
                    (Some(p), None, _) => {
                        let ok = egui::Color32::from_rgb(80, 190, 110);
                        let 摘要 = engine::ffmpeg_setup::核查缓存(p)
                            .map(|a| a.摘要())
                            .unwrap_or_default();
                        ui.colored_label(ok, T::ffmpeg_就绪)
                            .on_hover_text(T::ffmpeg_路径提示(p, &摘要));
                    }
                    // 探测中
                    (None, None, true) => {
                        ui.spinner();
                        ui.label(T::ffmpeg_检测中);
                    }
                    // 没有
                    (None, None, false) => {
                        let bad = egui::Color32::from_rgb(200, 90, 80);
                        // 引导说明一律走**浮层**：悬停「未找到」看原因，
                        // 悬停下载按钮看怎么办 —— 状态条上不铺任何正文。
                        let 未找到提示 = if self.ff_不可用原因.is_empty() {
                            T::ffmpeg_未找到说明.to_string()
                        } else {
                            format!(
                                "{}\n{}",
                                T::ffmpeg_未找到说明,
                                T::ffmpeg_缺失提示(&self.ff_不可用原因)
                            )
                        };
                        ui.colored_label(bad, T::ffmpeg_未找到).on_hover_text(未找到提示);
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui
                                .button(T::ffmpeg_下载按钮)
                                .on_hover_text(T::ffmpeg_缺失说明)
                                .clicked()
                            {
                                self.开始下载();
                            }
                        });
                    }
                }
            });
            // 没找到时只留一个「重新检测」小按钮，说明全部收进浮层
            if self.ff.is_none() && self.下载.is_none() && !self.ff_探测中 {
                if ui
                    .small_button(T::ffmpeg_重新检测)
                    .on_hover_text(T::ffmpeg_重新检测_提示)
                    .clicked()
                {
                    engine::ffmpeg_setup::清理缓存();
                    self.ff_已检测 = false;
                    self.ff_不可用原因.clear();
                }
            }

            // ── 自定义位置：找得到、找不到都能用 ──
            //
            // 放在状态条里而不是设置里，因为它**直接决定状态条显示什么** ——
            // 藏在设置页等于让用户改了却看不到效果。
            ui.horizontal(|ui| {
                let 当前 = engine::ffmpeg_setup::记住的自定义();
                if ui
                    .small_button(T::ffmpeg_自定义按钮)
                    .on_hover_text(T::ffmpeg_自定义提示(&当前))
                    .clicked()
                {
                    self.选ffmpeg();
                }
                // 有记录时才给「清除」—— 没有可清的东西就不用占位置
                if !当前.is_empty() && ui
                    .small_button(T::ffmpeg_自定义清空)
                    .on_hover_text(T::ffmpeg_自定义提示(&当前))
                    .clicked()
                {
                    if let Err(e) = engine::ffmpeg_setup::记住路径("") {
                        码::记日志(码::自定义FFmpeg路径保存失败, T::ffmpeg_自定义存不下(&e));
                    } else {
                        码::记日志(码::自定义FFmpeg路径, T::ffmpeg_自定义已清);
                    }
                    self.ff_已检测 = false;
                    self.ff = None;
                    self.ff_不可用原因.clear();
                    self.selftest.mark("ffmpeg 自定义位置", "已清除");
                }
            });

            // ── 自动补下载（2026-10-15）：ffmpeg_mui 缺失时自动补齐 —— 预留机制 ──
            //
            // 默认关（**首次下载必须手动同意**）；开了以后：GPU 混合已启用过
            // （= 用户明确同意过这个功能）+ ffmpeg_mui 缺失（新机器 / 文件被清理）
            // → 启动后自动补下载。首次安装 / 首次开启 GPU 混合不在此列。
            // 触发逻辑在 `恢复性能设置` 末尾。
            if let Some(i) = crate::theme::属性开关(
                ui,
                T::参数_自动补下载行,
                &[T::通用_开, T::通用_关],
                if self.自动补下载 { 0 } else { 1 },
                T::说明_自动补下载,
                false,
            ) {
                self.自动补下载 = i == 0;
                self.selftest.mark(
                    "自动补下载",
                    if self.自动补下载 { "开" } else { "关" },
                );
                self.存性能设置();
            }
        });
        ui.add_space(4.0);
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

    /// 属性子页：**元数据**（内容独立滚动 —— 2026-10-17）
    fn 属性_元数据列(&mut self, ui: &mut egui::Ui) {
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        if ui.button(T::参数_打开视频).clicked() {
                            self.open_system_dialog();
                        }
                        if ui
                            .add_enabled(self.video.is_some(), egui::Button::new(T::参数_重新分析))
                            .on_hover_text(T::参数_重新分析_提示)
                            .clicked()
                        {
                            if let Some(v) = self.video.clone() {
                                self.start_real(&v);
                            }
                        }
                    });
                    ui.horizontal(|ui| {
                        if ui.button(T::参数_重置).clicked() {
                            self.analysis = None;
                            self.live = None;
                            self.cur = 0;
                            self.previewer = None;
                        }
                        match &self.video {
                            Some(v) => {
                                let name = std::path::Path::new(v)
                                    .file_name()
                                    .map(|s| s.to_string_lossy().to_string())
                                    .unwrap_or_else(|| v.clone());
                                // 文件名**换行**显示（2026-10-17 用户反馈：名称过长
                                // 会把面板撑大）——`wrap()` 让它按面板宽折行，
                                // 一长条最多占几行，不再把横向尺寸顶出去。
                                ui.add(
                                    egui::Label::new(egui::RichText::new(name).weak()).wrap(),
                                );
                            }
                            None => {
                                ui.weak(T::参数_未打开视频);
                            }
                        }
                    });
                    self.selftest.mark("按钮 Button", "");

                    // 进度条已移到底部状态栏（2026-10-17 用户要求：放信息栏中间、
                    // 基本吃满剩余长度）—— 此面板不再重复显示。

                    if let Some(a) = self.analysis.clone() {
                        crate::theme::内部分隔线(ui);
                        egui::Grid::new("stats").num_columns(2).striped(true).show(ui, |ui| {
                            ui.label(T::统计_总帧数);
                            ui.label(format!("{}", a.frames));
                            ui.end_row();
                            ui.label(T::统计_总时长);
                            ui.label(T::统计_时长秒(a.duration()));
                            ui.end_row();
                            ui.label(T::统计_暂停段);
                            ui.label(T::统计_段(a.segments.len()));
                            ui.end_row();
                            ui.label(T::统计_拟删除);
                            ui.label(T::统计_帧与时长(a.deleted_frames(), a.seconds_saved()));
                            ui.end_row();
                            ui.label(T::统计_确定误删);
                            ui.label(T::统计_帧(a.certain_misdelete()));
                            ui.end_row();
                            ui.label(T::统计_判据);
                            ui.label(if a.used_hud { T::判据_全量 } else { T::判据_仅冻结 });
                            ui.end_row();
                            ui.label(T::统计_手动抢救);
                            ui.label(T::统计_帧(a.kept_frames()));
                            ui.end_row();
                            ui.label(T::统计_分析耗时);
                            ui.label(T::统计_耗时(a.elapsed_ms, a.frames));
                            ui.end_row();
                        });
                        self.selftest.mark("网格 Grid", "统计表 + 段列表");
                    }

    }

    /// 属性子页：**参数**（内容独立滚动 —— 2026-10-17）
    fn 属性_参数列(&mut self, ui: &mut egui::Ui) {
                ui.add_space(2.0);

                // ── 组 0：ffmpeg（独立分组 —— 2026-10-15 用户要求）──
                //
                // 管「用哪个 ffmpeg / 缺了怎么办」：状态条（就绪/缺失 + 云端下载）、
                // 重新检测、自定义位置、自动补下载。与性能组分开 —— 这些是**环境依赖**
                // 的设置；放最上 = 打开面板先确认执行者就绪。
                //
                // 「ffmpeg 优先使用 mui」：存在 ffmpeg_mui 时自动优先
                // （见 `ffmpeg_setup::候选`）；导出缺编码器时会自动换完整版（export.rs）。
                let (切f, 重f) =
                    crate::theme::属性组头(ui, T::参数_ffmpeg分组, self.参数组展开[0]);
                if 切f {
                    self.参数组展开[0] = !self.参数组展开[0];
                }
                if 重f {
                    // 重置：自动补下载回默认关（其它行各有自己的按钮/入口，无可复位值）
                    self.自动补下载 = false;
                    self.存性能设置();
                    self.selftest
                        .mark("属性面板重置按钮", "ffmpeg 组已复位");
                }
                if self.参数组展开[0] {
                    self.ffmpeg_状态条(ui);
                }

                // ══════════════════════════════════════════════════
                // PR「属性」面板布局
                //
                // 和 PR 真截图对齐的四条规则：
                //   ① **没有卡片框** —— 组与组之间靠"组名 + 一条灰线"分节，
                //      不再有底色块和描边（那是我们之前的做法，跟 PR 不像）
                //   ② 组头 = `⌄ 组名`，右端一个**重置圆形箭头**
                //   ③ 参数行 = `标签 … 蓝紫数值 … ◇`，三列对齐，行高 26px
                //   ④ 行悬停整行微亮
                // ══════════════════════════════════════════════════

                // ── 组 1：性能（分析管线）──
                //
                // ⚠️ 行序 = 真实分析管线的顺序（2026-10-15 重排，用户要求「设置项
                //    反映工作流程」）：① 硬件（解码 → 计算缩放，含 CUDA 联动）
                //    ② 解码微调（线程 → 跳过块滤波）③ 扫描组织（分段数 → GPU 混合
                //    → GPU 段位置）④ 采样（跳帧间隔）⑤ 段内池化（工作池 → NCC 硬件）
                //    ⑥（历史）两遍流水线。从上往下读 = 数据从解码到判定的流经顺序。
                let (切性, 重性) = crate::theme::属性组头(
                    ui,
                    T::参数_性能分组,
                    self.参数组展开[1],
                );
                if 切性 {
                    self.参数组展开[1] = !self.参数组展开[1];
                }
                if 重性 {
                    self.冻结解码 = 0;
                    self.冻结计算 = 0;
                    self.cpu线程 = engine::hw::默认线程();
                    self.工作池 = engine::hw::默认池();
                    self.分段数 = 4;
                    self.gpu混合 = true; // 历史最优默认（2026-10-17）
                    self.gpu段位置 = 1;  // 中后段
                    self.跳过去块滤波 = true;
                    self.流水线 = true;
                    self.ncc硬件 = 0;
                    self.自动补下载 = false;
                    // 跳帧间隔的 UI 已移入性能组（2026-10-15），重置也跟过来
                    self.skip = engine::Cfg::default().skip;
                    self.存性能设置(); // 复位即落盘（否则重启后旧值复活）
                    self.selftest.mark("属性面板重置按钮", "性能组已复位");
                }
                if self.参数组展开[1] {
                    // ── 分析侧**解码**硬件：{CPU, CUDA} ──
                    //
                    // 2026-10-12 按用户要求把原来的「冻结计算硬件」拆成两个独立下拉 ——
                    // 那一个下拉实际管的是**解码**，名字却叫「计算」。
                    //
                    // 这一行只管「谁把画面解出来」；缩放/灰度是下面「计算」那一行的事。
                    // `CUDA` 档实测比 CPU 慢 32%（NVDEC 只有单个固定功能单元，
                    // 而 32 核 CPU 能同时解多帧），保留是为了换显卡后能一键对比。
                    {
                        let 名: Vec<String> = engine::hw::解码硬件表
                            .iter()
                            .map(|h| h.取显示名())
                            .collect();
                        let 名: Vec<&str> = 名.iter().map(String::as_str).collect();
                        let 说: Vec<String> = engine::hw::解码硬件表
                            .iter()
                            .map(|h| h.取说明())
                            .collect();
                        let 说: Vec<&str> = 说.iter().map(String::as_str).collect();
                        if let Some(i) = crate::theme::属性下拉(
                            ui,
                            T::参数_冻结解码行,
                            &名,
                            self.冻结解码.min(engine::hw::解码硬件表.len() - 1),
                            &说,
                            T::参数_冻结解码_提示,
                            false,
                            &[],
                        ) {
                            let (解, 算) = 联动硬件(true, i, self.冻结计算);
                            let 连累了计算 = 算 != self.冻结计算;
                            self.冻结解码 = 解;
                            self.冻结计算 = 算;
                            self.selftest
                                .mark("冻结解码硬件下拉", engine::hw::解码硬件表[解].取短名());
                            if 连累了计算 {
                                self.selftest.mark(
                                    "联动",
                                    "解码回 CPU ⇒ 计算也回 CPU（GPU 缩放要显存帧）",
                                );
                            }
                            self.存性能设置();
                        }
                    }

                    // ── 冻结前帧缩放硬件（**计算**）：{CPU, CUDA} ──
                    //
                    // 「计算」= 第 1 遍除解码之外唯一的活：把 1080p 缩到 400×225。
                    // （帧差本身极便宜。）CPU 的 `flags=area+accurate_rnd` 只要 0.81 s / 600 秒素材。
                    //
                    // ⚠️ 选 CUDA 会**自动把解码也切成 CUDA**（`scale_cuda` 要求帧留在显存），
                    // 协同结果会写进日志，不让用户莫名其妙。
                    {
                        let 名: Vec<String> = engine::hw::计算硬件表
                            .iter()
                            .map(|h| h.取显示名())
                            .collect();
                        let 名: Vec<&str> = 名.iter().map(String::as_str).collect();
                        let 说: Vec<String> = engine::hw::计算硬件表
                            .iter()
                            .map(|h| h.取说明())
                            .collect();
                        let 说: Vec<&str> = 说.iter().map(String::as_str).collect();
                        if let Some(i) = crate::theme::属性下拉(
                            ui,
                            T::参数_冻结计算行,
                            &名,
                            self.冻结计算.min(engine::hw::计算硬件表.len() - 1),
                            &说,
                            T::参数_冻结计算_提示,
                            false,
                            &[],
                        ) {
                            let (解, 算) = 联动硬件(false, i, self.冻结解码);
                            let 带上了解码 = 解 != self.冻结解码;
                            self.冻结解码 = 解;
                            self.冻结计算 = 算;
                            self.selftest
                                .mark("冻结计算硬件下拉", engine::hw::计算硬件表[算].取短名());
                            if 带上了解码 {
                                self.selftest.mark(
                                    "联动",
                                    "计算切 CUDA ⇒ 解码也切 CUDA（GPU 缩放要显存帧）",
                                );
                            }
                            self.存性能设置();
                        }
                    }

                    // ── CPU 线程：1 ..= 逻辑线程−4，默认就是上限 ──
                    //
                    // 上限与"本机有多少线程"都是**运行时**算的（换台机器就变），
                    // 所以提示文案也得动态拼（`参数_CPU线程_提示`）。
                    {
                        // 上限 = 全部逻辑线程（不留核）；「留 4 个」的建议值仍在
                        // `hw::线程上限()` 里，只是不再强制（见该函数注释）。
                        let 上限 = engine::hw::全部线程();
                        let mut v = self.cpu线程.min(上限).max(1) as f32;
                        if crate::theme::属性行(
                            ui,
                            T::参数_CPU线程行,
                            &mut v,
                            1.0..=上限 as f32,
                            "",
                            0,
                            true,
                            &T::参数_CPU线程_提示(上限, engine::hw::逻辑线程数()),
                        ) {
                            self.cpu线程 = (v.round() as usize).clamp(1, 上限);
                            self.selftest.mark("CPU线程", &self.cpu线程.to_string());
                            self.存性能设置();
                        }
                    }

                    // ── 跳过去块滤波：解码提速 9.5%，代价是约 0.6% 的帧判定翻转 ──
                    //
                    // 2026-10-15 上移至此（管线序：解码微调紧跟解码硬件；原在组尾）。
                    if let Some(i) = crate::theme::属性开关(
                        ui,
                        T::参数_跳过去块滤波行,
                        &[T::通用_开, T::通用_关],
                        if self.跳过去块滤波 { 0 } else { 1 },
                        T::说明_跳过去块滤波,
                        false,
                    ) {
                        self.跳过去块滤波 = i == 0;
                        self.selftest.mark(
                            "跳过去块滤波",
                            if self.跳过去块滤波 { "开" } else { "关" },
                        );
                        self.存性能设置();
                    }

                    // ── 并行分段数：关 / 2 / 3 / 4 / 6 / 8 —— 段版（多段合并链）──
                    //
                    // 段版 = 把单管道拆成 N 段（每段一个 ffmpeg）并行扫描：
                    // 3 段实测最快（10.28s；输出与单管道逐字节等价，任一段失败自动回退）。
                    // 结构性依赖：CPU 解码（合并链路径）+ HUD + 池化 —— 不满足就
                    // 整行置灰 + 浮层解释原因，且显示**实际生效值**（关）。
                    {
                        // 下标 0 = CPU（`hw::解码硬件表` 的顺序即契约）
                        let 解码是cpu = self.冻结解码 == 0;
                        let 卡因 = 判断段版是否可用(self.use_hud, self.工作池, 解码是cpu);
                        let 浮层 = match 卡因 {
                            Some(因) => format!("【当前不可用】{因}\n\n{}", T::说明_分段数),
                            None => T::说明_分段数.to_owned(),
                        };
                        let 当前 = if 卡因.is_none() {
                            T::参数_分段数_值
                                .iter()
                                .position(|&n| n == self.分段数)
                                .unwrap_or(3) // 值不在表内 → 显示「4 段」档（新表下标 3）
                        } else {
                            0 // 显示实际生效值：关
                        };
                        if let Some(i) = crate::theme::属性下拉(
                            ui,
                            T::参数_分段数行,
                            &T::参数_分段数_选项,
                            当前,
                            &T::参数_分段数_选项说明,
                            &浮层,
                            卡因.is_some(),
                            &[],
                        ) {
                            self.分段数 = T::参数_分段数_值[i];
                            self.selftest
                                .mark("并行分段数", T::参数_分段数_选项[i]);
                            self.存性能设置();
                        }
                    }

                    // ── GPU 混合：一段交给显卡（NVDEC + canvasgrab）—— 2026-10-15 落地 ──
                    //
                    // 实测（通用-1，3C+1G）8.9s / 3182 帧/秒（比纯 CPU 快 ~0.9s），
                    // 输出逐字节等价（B59 全片 md5）。依赖：段版可用 + ffmpeg_mui。
                    // 缺 ffmpeg 时**不置灰**：点「开」= 从云端下载（约 22MB 单文件，完成自动开）。
                    {
                        let 硬卡因 = 判断段版是否可用(self.use_hud, self.工作池, self.冻结解码 == 0);
                        let 缺ffmpeg = self.ffmpeg_mui.is_none();
                        let 下载中 = self.mui下载.is_some();
                        let 浮层 = if let Some(因) = 硬卡因 {
                            format!("【当前不可用】{因}\n\n{}", T::说明_GPU混合)
                        } else if let Some((已, 总)) = self.mui下载 {
                            // 传输量是**压缩后**的，与「约 22MB（解压后）」对不上口径 —— 用百分比
                            let 百分比 = if 总 > 0 { (已 * 100 / 总).min(100) } else { 0 };
                            format!("正在从云端下载 ffmpeg_mui：{百分比}%……")
                        } else if 缺ffmpeg {
                            format!(
                                "{}\n\n· 尚缺 ffmpeg_mui —— 点「开」从云端下载（约 22MB，一次就好）",
                                T::说明_GPU混合
                            )
                        } else {
                            T::说明_GPU混合.to_owned()
                        };
                        if let Some(i) = crate::theme::属性开关(
                            ui,
                            T::参数_GPU混合行,
                            &[T::通用_开, T::通用_关],
                            if self.gpu混合 && 硬卡因.is_none() && !缺ffmpeg { 0 } else { 1 },
                            &浮层,
                            硬卡因.is_some(),
                        ) {
                            if i == 0 {
                                if 缺ffmpeg {
                                    // 用户意图明确（点开）→ 触发下载；完成回调里自动开
                                    if !下载中 {
                                        self.开始下载mui();
                                    }
                                } else {
                                    self.gpu混合 = true;
                                    self.selftest.mark("GPU混合", "开");
                                    self.存性能设置();
                                }
                            } else {
                                self.gpu混合 = false;
                                self.selftest.mark("GPU混合", "关");
                                self.存性能设置();
                            }
                        }
                        // 下载进行中：行下方挂一条进度（点「开」触发的云端下载；
                        // 断点续传时进度从断点起跳）。缩进 26px 与属性行标签对齐。
                        if let Some((已, 总)) = self.mui下载 {
                            ui.horizontal(|ui| {
                                ui.add_space(26.0);
                                crate::theme::下载进度条(ui, 已, 总);
                            });
                        }
                    }

                    // ── GPU 段位置：末尾段（通用）/ 中后段（抹平内容慢段，实测更快）──
                    {
                        let 混合卡因 = 判断GPU混合是否可用(
                            self.use_hud,
                            self.工作池,
                            self.冻结解码 == 0,
                            self.ffmpeg_mui.is_some(),
                        );
                        let 卡因 = if 混合卡因.is_some() {
                            混合卡因
                        } else if !self.gpu混合 {
                            Some(T::GPU段位置_禁用于_混合关)
                        } else {
                            None
                        };
                        let 浮层 = match 卡因 {
                            Some(因) => format!("【当前不可用】{因}\n\n{}", T::说明_GPU段位置),
                            None => T::说明_GPU段位置.to_owned(),
                        };
                        if let Some(i) = crate::theme::属性开关(
                            ui,
                            T::参数_GPU段位置行,
                            &["末尾段", "中后段"],
                            if self.gpu段位置 == 1 && 卡因.is_none() { 1 } else { 0 },
                            &浮层,
                            卡因.is_some(),
                        ) {
                            self.gpu段位置 = i;
                            self.selftest.mark(
                                "GPU段位置",
                                if i == 1 { "中后段" } else { "末尾段" },
                            );
                            self.存性能设置();
                        }
                    }

                    // ── 跳帧间隔（0~3，0 = 不跳）—— 2026-10-15 从「判据」组移入 ──
                    {
                        let mut v = self.skip as f32;
                        if crate::theme::属性行(
                            ui,
                            T::参数_跳帧,
                            &mut v,
                            0.0..=3.0,
                            "",
                            0,
                            true,
                            T::说明_跳帧,
                        ) {
                            self.skip = v.round() as usize;
                            self.selftest.mark("属性行拖拽改值", "跳帧间隔");
                            self.存性能设置();
                        }
                    }

                    // ── 抽样步长 k：已定稿锁定 —— 只读展示（2026-10-15 用户要求）──
                    //
                    // 与「跳帧判据」一同定稿（2026-10-11）：显示实际值、不允许改。
                    crate::theme::属性只读行(ui, T::参数_跳帧K行, "1", T::说明_跳帧K);

                    // ── 工作池线程：0 = 关，2~上限 = 第 2 遍 NCC 的并行度 ──
                    //    NCC 是整条链最重且单线程的一段，默认开着（实测 1.25~1.34×）。
                    {
                        let 上限 = engine::hw::全部线程();
                        let mut v = self.工作池.min(上限) as f32;
                        if crate::theme::属性行(
                            ui,
                            T::参数_工作池行,
                            &mut v,
                            0.0..=上限 as f32,
                            "",
                            0,
                            true,
                            &T::参数_工作池_提示(engine::hw::默认池(), engine::hw::逻辑线程数()),
                        ) {
                            self.工作池 = (v.round() as usize).clamp(0, 上限);
                            self.selftest.mark("工作池线程", &self.工作池.to_string());
                            self.存性能设置();
                        }
                    }

                    // ── NCC 计算硬件：CPU（AVX2 自动分派）/ CUDA（预留，未启用）──
                    {
                        let 名: Vec<String> = engine::hud::计算硬件::表
                            .iter()
                            .map(|c| c.取显示名())
                            .collect();
                        let 名: Vec<&str> = 名.iter().map(String::as_str).collect();
                        let 说: Vec<String> = engine::hud::计算硬件::表
                            .iter()
                            .map(|c| c.取说明())
                            .collect();
                        let 说: Vec<&str> = 说.iter().map(String::as_str).collect();
                        if let Some(i) = crate::theme::属性下拉(
                            ui,
                            T::参数_NCC硬件行,
                            &名,
                            self.ncc硬件.min(engine::hud::计算硬件::表.len() - 1),
                            &说,
                            T::参数_NCC硬件_提示,
                            false,
                            &[],
                        ) {
                            self.ncc硬件 = i;
                            self.selftest
                                .mark("NCC计算硬件", engine::hud::计算硬件::表[i].取短名());
                            self.存性能设置();
                        }
                    }

                    // ── 两遍流水线：帧差与 HUD 重叠运行（历史机制，合并链下已无意义）──
                    //
                    // ⚠️ **不是想开就能开** —— 合并链（默认开）已把两遍并成一遍，
                    // 没有可重叠的对象；HUD 关着也没有第 2 遍（见 `流水线可用`）。
                    // 不满足就整行置灰 + 浮层解释原因，且显示**实际生效值**（关）——
                    // 别让用户以为设了没生效。引擎侧也有一层兜底 + 留痕（CLI 用）。
                    // 2026-10-15 管线重排：置底（它不在主路径上）。
                    let 流水线卡因 = 判断流水线是否可用(self.use_hud, self.冻结解码 == 0);
                    let 流水线浮层 = match 流水线卡因 {
                        Some(因) => format!("【当前不可用】{因}\n\n{}", T::说明_流水线),
                        None => T::说明_流水线.to_owned(),
                    };
                    if let Some(i) = crate::theme::属性开关(
                        ui,
                        T::参数_流水线行,
                        &[T::通用_开, T::通用_关],
                        if self.流水线 && 流水线卡因.is_none() { 0 } else { 1 },
                        &流水线浮层,
                        流水线卡因.is_some(),
                    ) {
                        self.流水线 = i == 0;
                        self.selftest.mark(
                            "两遍流水线",
                            if self.流水线 { "开" } else { "关" },
                        );
                        self.存性能设置();
                    }
                }

                // ── 组 2：暂停检测（判据）──
                ui.add_space(4.0);
                let (切判, 重判) = crate::theme::属性组头(
                    ui,
                    T::参数_判据分组,
                    self.参数组展开[2],
                );
                if 切判 {
                    self.参数组展开[2] = !self.参数组展开[2];
                }
                if 重判 {
                    let d = engine::Cfg::default();
                    self.freeze_diff = d.freeze_diff;
                    self.hud_thresh = d.hud_thresh;
                    self.最短段 = d.min_seg as u32;
                    self.keep_frames = d.keep_head as u32;
                    self.删除无效暂停 = d.删除无效暂停;
                    self.跳跃暂停反向缓冲 = d.跳跃暂停反向缓冲;
                    self.use_hud = d.use_hud;
                    self.per_frame = d.per_frame;
                    // 跳帧间隔的重置随 UI 移入性能组（2026-10-15），不在这里动
                    self.selftest.mark("属性面板重置按钮", "判据组已复位");
                }
                if self.参数组展开[2] {
                    // ── 提示一律走浮层 tooltip（用户要求：不在面板上铺文本）──
                    let a = crate::theme::属性行对数(
                        ui,
                        "冻结帧判定阈值",
                        &mut self.freeze_diff,
                        0.005..=0.5,
                        "",
                        3,
                        true,
                        T::参数_冻结阈值_提示,
                    );
                    if a {
                        self.selftest.mark("属性行拖拽改值", "冻结阈值");
                    }
                    let b = crate::theme::属性行(
                        ui,
                        "HUD图标相似度阈值",
                        &mut self.hud_thresh,
                        0.50..=0.99,
                        "",
                        2,
                        true,
                        T::参数_HUD阈值_提示,
                    );
                    let _ = b;
                    let mut 最短 = self.最短段 as f32;
                    if crate::theme::属性行(
                        ui,
                        "最短段长",
                        &mut 最短,
                        1.0..=60.0,
                        " 帧",
                        0,
                        true,
                        T::参数_最短时长_提示,
                    ) {
                        self.最短段 = 最短.round().max(1.0) as u32;
                    }
                    let mut 留帧 = self.keep_frames as f32;
                    if crate::theme::属性行(
                        ui,
                        "缓冲帧",
                        &mut 留帧,
                        0.0..=60.0,
                        " 帧",
                        0,
                        true,
                        T::参数_缓冲帧_提示,
                    ) {
                        self.keep_frames = 留帧.round() as u32;
                    }
                    // ── 删除无效暂停（2026-10-18）：短于「缓冲帧×2」的暂停 ──
                    if let Some(i) = crate::theme::属性开关(
                        ui,
                        "删除无效暂停",
                        &["启用", "关闭"],
                        if self.删除无效暂停 { 0 } else { 1 },
                        "短于「缓冲帧×2」的短暂停视为无效暂停；启用=整段剪掉（不施缓冲帧）",
                        false,
                    ) {
                        self.删除无效暂停 = i == 0;
                    }
                    // ── 跳跃暂停（2026-10-18）：边界大跳 + 暂停按钮位移 ──
                    if let Some(i) = crate::theme::属性开关(
                        ui,
                        "跳跃暂停·只留缓冲帧",
                        &["启用", "关闭"],
                        if self.跳跃暂停反向缓冲 { 0 } else { 1 },
                        "「跳跃暂停」＝进出边界各一次大跳、且暂停按钮发生位移（普通判据抓不到那种）；启用=段首尾只保留缓冲帧，其余剪掉",
                        false,
                    ) {
                        self.跳跃暂停反向缓冲 = i == 0;
                    }
                    // 两个开关行 —— PR 里是"填充/适合"那种胶囊按钮组
                    if let Some(i) = crate::theme::属性开关(
                        ui,
                        "依据 HUD 判断暂停",
                        &["启用", "关闭"],
                        if self.use_hud { 0 } else { 1 },
                        T::参数_HUD判据_提示,
                        false,
                    ) {
                        self.use_hud = i == 0;
                    }
                    // ── 判定方式：逐帧 / 分段（区别说明挂在行提示浮层上）──
                    if let Some(i) = crate::theme::属性开关(
                        ui,
                        T::参数_逐帧分段,
                        &["逐帧", "分段"],
                        if self.per_frame { 0 } else { 1 },
                        T::说明_逐帧分段,
                        false,
                    ) {
                        self.per_frame = i == 0;
                        self.selftest.mark("属性面板参数行", "判定方式切换");
                    }

                    // ── 跳帧间隔已移入「分析性能」组（2026-10-15 按工作流重排）──
                    //
                    // 「跳帧间隔」（可改）与「抽样步长 k」（只读展示）现在都在性能组；
                    // 本组只留「判定方式」（逐帧/分段）这个真正的判据开关。

                    // ── 判据与抽样步长**不开放修改**（2026-10-11 定稿；2026-10-15 起
                    //    「抽样步长 k」在性能组以**只读行**展示：看得见、改不了）──
                    //
                    // · 判据固定「帧状态」：同窗口下比旧的「定长」少算 13% 帧、漏删少 24%。
                    // · 步长固定 k=1（窗口内逐帧）：k>1 只省 1~4% 实算帧，却开始出误删
                    //   —— 而 P0 的底线是**误删必须为 0**。
                    // 两者仍留在 `Cfg` 里，供 `--bench --rule 0|1 --k N` 做同机 A/B 复现。
                    // 「跳帧间隔」仍是可改的（0~3）—— 已移到上面的「分析性能」组。
                    self.selftest.mark("属性面板参数行", "判据组（判据/k 已定稿隐藏）");
                }

                    // 注（2026-10-19）：本组（编码格式/硬件/效率/容器/音频/输出名/
                    // CPU 分段 + 导出按钮）已整体搬到「导出」页 —— 编辑页只做剪辑。

    }

    // ── 固定的底部状态栏（不属于四个面板）───────────────
    // ══════════════ 导出页设置（2026-10-19 从编辑页「参数」组 3 整块搬来）══════════════
    /// 视频：编码格式 / 导出硬件 / 编码效率（DLSS 档还有超分、插帧、引擎状态）
    fn 导出设置_视频(&mut self, ui: &mut egui::Ui) {
        {
            let 名: Vec<&str> = engine::export::编码格式表
                .iter()
                .map(|f| f.取名称())
                .collect();
            let 说: Vec<&str> = engine::export::编码格式表
                .iter()
                .map(|f| f.取说明())
                .collect();
            if let Some(i) = crate::theme::属性下拉(
                ui,
                T::参数_编码格式行,
                &名,
                self.编码格式,
                &说,
                T::说明_编码格式,
                false,
                &[],
            ) {
                self.编码格式 = i;
                self.selftest
                    .mark("编码格式下拉", engine::export::编码格式表[i].取名称());
                self.存性能设置();
            }
        }
        {
            // 显示名是**运行时**拼的（带本机 CPU/GPU 型号）
            let 名: Vec<String> = engine::export::导出硬件表
                .iter()
                .map(|h| h.取显示名())
                .collect();
            let 名: Vec<&str> = 名.iter().map(String::as_str).collect();
            let 说: Vec<&str> =
                engine::export::导出硬件表.iter().map(|h| h.取说明()).collect();
            // DLSS 需要系统里有超分引擎（NVIDIA App）或已复制到收纳目录 ——
            // 缺引擎就置灰（看得见、点不着、有说明）。
            let 禁项: Vec<usize> = engine::export::导出硬件表
                .iter()
                .enumerate()
                .filter(|(_, h)| !h.判断是否可用())
                .map(|(i, _)| i)
                .collect();
            if let Some(i) = crate::theme::属性下拉(
                ui,
                "导出硬件",
                &名,
                self.导出硬件,
                &说,
                T::说明_导出硬件,
                false,
                &禁项,
            ) {
                self.导出硬件 = i;
                self.selftest
                    .mark("导出硬件下拉", engine::export::导出硬件表[i].取短名());
                self.存性能设置();
                // ★ 首次启用 DLSS：后台把 AI 超分引擎从 NVIDIA App 复制到
                //   收纳目录（仅日志提示；导出时还会兜底检查一次）。
                //   借用户自己的系统组件 —— 不随应用分发（用户定案）。
                if engine::export::导出硬件表[i] == engine::export::导出硬件::DLSS
                    && !engine::dlss::本地引擎().is_file()
                {
                    std::thread::spawn(move || match engine::dlss::确保引擎() {
                        Ok(true) => 码::记日志(码::超分引擎已复制, ""),
                        Ok(false) => {}
                        Err(e) => {
                            码::记日志(码::超分引擎复制失败, format!("AI 超分引擎复制失败：{e}"))
                        }
                    });
                }
            }
        }
        // ── 编码效率选择（2026-10-16 用户设计）：两档都零损失 ──
        //    取代原「保留原关键帧」「切点吸附关键帧」两个开关：
        //    关键帧直通（吸附内建，失败自动转视觉无损）/ 视觉无损。
        //
        //    ⚠️ DLSS 档时**置灰**（答案：不允许关键帧直通）——超分/插帧
        //    改动了画面，`-c copy` 物理上不可能；自动落为视觉无损语义，
        //    显示值亦切成「视觉无损」。
        {
            let dlss = engine::export::导出硬件表.get(self.导出硬件)
                == Some(&engine::export::导出硬件::DLSS);
            let 名: Vec<&str> = engine::export::编码效率表
                .iter()
                .map(|m| m.取名称())
                .collect();
            let 说: Vec<&str> = engine::export::编码效率表
                .iter()
                .map(|m| m.取说明())
                .collect();
            let 浮层 = if dlss {
                format!(
                    "{}\n\n【当前不可用】DLSS 超分/插帧必须重新编码（无法关键帧直通）——已自动使用「视觉无损」",
                    T::说明_编码效率
                )
            } else {
                T::说明_编码效率.to_owned()
            };
            if let Some(i) = crate::theme::属性下拉(
                ui,
                T::参数_编码效率行,
                &名,
                if dlss { 1 } else { self.编码效率 },
                &说,
                &浮层,
                dlss,
                &[],
            ) {
                self.编码效率 = i;
                self.selftest.mark(
                    "编码效率选择",
                    engine::export::编码效率表[i].取名称(),
                );
                self.存性能设置();
            }
        }
        // ── DLSS 链专属：超分分辨率 / 插帧帧率（2026-10-16）──
        //    仅「导出硬件 = DLSS」时可用；其余档位置灰 + 浮层解释。
        {
            let dlss = engine::export::导出硬件表.get(self.导出硬件)
                == Some(&engine::export::导出硬件::DLSS);
            let 名: Vec<&str> = engine::export::超分倍数表
                .iter()
                .map(|m| m.取名称())
                .collect();
            let 说: Vec<&str> = engine::export::超分倍数表
                .iter()
                .map(|m| m.取说明())
                .collect();
            let 浮层 = if dlss {
                T::说明_超分分辨率.to_owned()
            } else {
                format!("【当前不可用】{}", T::超分插帧_禁用于)
            };
            if let Some(i) = crate::theme::属性下拉(
                ui,
                T::参数_超分分辨率行,
                &名,
                self.超分倍数,
                &说,
                &浮层,
                !dlss,
                &[],
            ) {
                self.超分倍数 = i;
                self.selftest
                    .mark("超分分辨率", engine::export::超分倍数表[i].取名称());
                self.存性能设置();
            }
        }
        {
            let dlss = engine::export::导出硬件表.get(self.导出硬件)
                == Some(&engine::export::导出硬件::DLSS);
            let 名: Vec<&str> = engine::export::插帧表
                .iter()
                .map(|m| m.取名称())
                .collect();
            let 说: Vec<&str> = engine::export::插帧表
                .iter()
                .map(|m| m.取说明())
                .collect();
            let 浮层 = if dlss {
                T::说明_插帧帧率.to_owned()
            } else {
                format!("【当前不可用】{}", T::超分插帧_禁用于)
            };
            if let Some(i) = crate::theme::属性下拉(
                ui,
                T::参数_插帧帧率行,
                &名,
                self.插帧帧率,
                &说,
                &浮层,
                !dlss,
                &[],
            ) {
                self.插帧帧率 = i;
                self.selftest
                    .mark("插帧帧率", engine::export::插帧表[i].取名称());
                self.存性能设置();
            }
        }
        // ── AI 引擎状态行（帧生成/DLAA 引擎借用状态 + 缺失下载）──
        {
            let 帧生 = engine::dlss::判断帧生成引擎是否可用();
            let dlaa = engine::dlss::判断DLAA引擎是否可用();
            let 齐 = 帧生 && dlaa;
            let mut 触发下载 = false;
            ui.horizontal(|ui| {
                ui.add_space(26.0);
                ui.label(
                    egui::RichText::new(T::参数_AI引擎行)
                        .color(crate::theme::弱文字色(ui))
                        .size(12.5),
                );
                ui.with_layout(
                    egui::Layout::right_to_left(egui::Align::Center),
                    |ui| {
                        if let Some((_名, 已, 总)) = &self.dlss下载 {
                            ui.spinner();
                            if *总 > 0 {
                                crate::theme::下载进度条(ui, *已, *总);
                            } else {
                                ui.label("下载准备中…");
                            }
                        } else if !齐 {
                            if ui
                                .button(T::AI引擎_下载按钮)
                                .on_hover_text("从云端下载缺失的 AI 引擎")
                                .clicked()
                            {
                                触发下载 = true;
                            }
                        }
                        let 色 = if 齐 {
                            egui::Color32::from_rgb(80, 190, 110)
                        } else {
                            egui::Color32::from_rgb(230, 170, 70)
                        };
                        ui.colored_label(色, T::AI引擎_状态(帧生, dlaa))
                            .on_hover_text(T::AI引擎_提示(帧生, dlaa));
                    },
                );
            });
            if 触发下载 {
                self.开始下载dlss缺失();
            }
        }
    }

    /// 音频：保留音频 / 处理方式 / 导出格式
    fn 导出设置_音频(&mut self, ui: &mut egui::Ui) {
        if let Some(i) = crate::theme::属性开关(
            ui,
            "保留音频",
            &["开", "关"],
            if self.keep_audio { 0 } else { 1 },
            T::说明_音频,
            false,
        ) {
            self.keep_audio = i == 0;
        }
        self.存性能设置();
        // ── 音频处理方式（2026-10-15）：跟随剪切 / 完整导出 MP3 ──
        //    仅当「保留音频」开时可点；关则整行置灰 + 浮层解释。
        {
            let 卡因 = if self.keep_audio {
                None
            } else {
                Some(T::音频处理_禁用于_音频关)
            };
            // 禁用原因文本已清空（占位）——空就只显示行说明。
            let 浮层 = match 卡因.filter(|f| !f.is_empty()) {
                Some(因) => format!("【当前不可用】{因}\n\n{}", T::说明_音频处理),
                None => T::说明_音频处理.to_owned(),
            };
            if let Some(i) = crate::theme::属性下拉(
                ui,
                T::参数_音频处理行,
                &T::参数_音频处理_选项,
                if self.音频完整导出 { 1 } else { 0 },
                &[],
                &浮层,
                卡因.is_some(),
                &[],
            ) {
                self.音频完整导出 = i == 1;
                self.selftest.mark(
                    "音频处理方式",
                    T::参数_音频处理_选项[i.min(1)],
                );
                self.存性能设置();
            }
        }
        // ── 导出格式（2026-10-15）：仅「完整导出」时生效 ──
        {
            let 卡因 = if !self.keep_audio {
                Some(T::音频处理_禁用于_音频关)
            } else if !self.音频完整导出 {
                Some(T::音频格式_禁用于_非完整导出)
            } else {
                None
            };
            let 名: Vec<&str> = engine::export::音频格式表
                .iter()
                .map(|f| f.名称)
                .collect();
            // 逐项说明字段已随文案简化移除（2026-10-17）；
            // 行级说明 `T::说明_音频格式` 暂为空占位——空就不接浮层。
            let 浮层 = match 卡因.filter(|f| !f.is_empty()) {
                Some(因) if !T::说明_音频格式.is_empty() => {
                    format!("【当前不可用】{因}\n\n{}", T::说明_音频格式)
                }
                Some(因) => format!("【当前不可用】{因}"),
                None => T::说明_音频格式.to_owned(),
            };
            if let Some(i) = crate::theme::属性下拉(
                ui,
                T::参数_音频格式行,
                &名,
                self.音频导出格式.min(名.len().saturating_sub(1)),
                &[],
                &浮层,
                卡因.is_some(),
                &[],
            ) {
                self.音频导出格式 = i.min(名.len().saturating_sub(1));
                self.selftest
                    .mark("音频导出格式", engine::export::音频格式表[self.音频导出格式].名称);
                self.存性能设置();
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


    fn 状态栏内容(&mut self, ui: &mut egui::Ui) {
        ui.scope(|ui| {
            ui.horizontal(|ui| {
                let (running, stage, prog) = {
                    let g = self.shared.lock().unwrap_or_else(|e| e.into_inner());
                    (g.running, g.stage.clone(), g.progress)
                };
                if running {
                    ui.spinner();
                }
                ui.label(if stage.is_empty() { T::状态_就绪.to_string() } else { stage });
                // 处理帧/s（分析 / 导出的平滑吞吐；仅运行中显示，2026-10-17）
                if running && self.吞吐 > 0.0 {
                    crate::theme::内部竖线(ui);
                    ui.weak(T::状态_帧s(self.吞吐));
                }
                // 播放中、音频还在等首块数据 → 明确提示"缓冲"（2026-10-17）
                if self.playing && self.播音.as_ref().is_some_and(|b| !b.已起播()) {
                    crate::theme::内部竖线(ui);
                    ui.weak(T::状态_缓冲音频);
                }
                // ⚠️ 这里是 `horizontal` —— 要的是**竖**分隔，不是横线。
                //    曾误用 `内部分隔线`（它用 `max_rect` 铺满整行 → 变成横贯状态栏的一条白线，
                //    也就是"底部白线"的真凶）。凡是 horizontal 里分组，一律走 `内部竖线`。
                crate::theme::内部竖线(ui);
                match &self.analysis {
                    Some(a) => {
                        ui.label(T::状态_帧进度(self.cur, a.frames.saturating_sub(1)));
                        if let Some(h) = a.hud.get(self.cur) {
                            let t = self.hud_thresh;
                            let col = if h.paused(t) && h.has_speed(t) {
                                egui::Color32::from_rgb(180, 60, 50)
                            } else if h.paused(t) {
                                egui::Color32::from_rgb(200, 140, 40)
                            } else if h.running(t) {
                                egui::Color32::from_rgb(40, 140, 80)
                            } else {
                                egui::Color32::GRAY
                            };
                            crate::theme::内部竖线(ui);
                            ui.colored_label(col, T::状态_HUD(h.describe(t), h.speed_name(t)));
                        }
                    }
                    None => {
                        ui.label(T::状态_尚未分析);
                    }
                }
                // 左端记位：进度条画在「左组」与「右组」之间（2026-10-17 用户要求：
                // 进度条放底部信息栏中间、基本吃满剩余长度）。
                let 左端x = ui.cursor().min.x;
                // ⚠️ 播放头时间口径 = **素材真帧率**（旧版硬编码 60：30fps 素材
                //    会显示成一半时间、还和悬停提示对不上——2026-10-17 修正），
                //    精度到毫秒。
                let 播fps = self
                    .analysis
                    .as_ref()
                    .map(|a| if a.fps > 0.0 { a.fps } else { 60.0 })
                    .unwrap_or(60.0);
                // 右组：先占右侧（right_to_left 从右往左摆）
                let 右区 = ui.with_layout(
                    egui::Layout::right_to_left(egui::Align::Center),
                    |ui| {
                        let t = self.cur as f32 / 播fps;
                        ui.label(T::状态_播放头(
                            (t as usize) / 60,
                            (t as usize) % 60,
                            ((t.fract()) * 1000.0) as usize,
                        ));
                        crate::theme::内部竖线(ui);
                        ui.label(T::状态_帧率(self.selftest.fps));
                    },
                );
                if running {
                    // 进度条：放进左组与右组之间的空隙（两端各留 10px），
                    // 即「中间基本吃满剩余长度」；高度比行高略窄、垂直居中。
                    let 右 = 右区.response.rect.left();
                    let 左 = 左端x + 10.0;
                    if 右 - 左 > 60.0 {
                        let 条 = egui::Rect::from_center_size(
                            egui::pos2((左 + 右) * 0.5, 右区.response.rect.center().y),
                            egui::vec2(右 - 左, 14.0),
                        );
                        ui.put(条, egui::ProgressBar::new(prog).show_percentage());
                    }
                    self.selftest.mark("进度条 ProgressBar", "状态栏（分析期间可见）");
                    ui.ctx()
                        .request_repaint_after(std::time::Duration::from_millis(80));
                }
            });
        });
    }

    // ── 面板内容：时间 ──────────────────────────────────
    fn 时间面板内容(&mut self, ui: &mut egui::Ui) {
        ui.scope(|ui| {
            ui.horizontal(|ui| {
                // 标题的浮层 = 操作手势说明（提示一律走浮层，不在面板上铺文本）
                let _ = ui
                    .label(egui::RichText::new(T::时间轴_标题).strong())
                    .on_hover_text(T::时间轴_操作提示);
                if ui.button("⏮").on_hover_text(T::时间轴_回开头).clicked() {
                    self.cur = 0;
                    self.timeline.offset = 0;
                }
                if ui.button("◀").on_hover_text(T::时间轴_上一帧).clicked() {
                    self.cur = self.cur.saturating_sub(1);
                }
                let play_txt = if self.playing { "⏸" } else { "▶" };
                if ui.button(play_txt).on_hover_text(T::时间轴_播放暂停).clicked() {
                    let 播 = !self.playing;
                    self.设置播放(播);
                }
                if ui.button("▶|").on_hover_text(T::时间轴_下一帧).clicked() {
                    if let Some(a) = &self.analysis {
                        self.cur = (self.cur + 1).min(a.frames.saturating_sub(1));
                    }
                }
                if ui.button("⏭").on_hover_text(T::时间轴_到末尾).clicked() {
                    if let Some(a) = &self.analysis {
                        self.cur = a.frames.saturating_sub(1);
                    }
                }
                // ⚠️ 这两处是**竖分隔**（在 horizontal 里），不是横线 ——
                //    不能走 `内部分隔线`（那个画的是铺满整行的横线）。
                //    `ui.separator()` 在 horizontal 布局里正好画竖线。
                crate::theme::内部竖线(ui);
                // 说明一律走**浮层**（不在工具条下方铺一行常驻文本）。
                // 曾经担心「贴着窗口底边浮层会被挡」所以改成就地文本 ——
                // 现在 theme::应用 已把 tooltip_delay 清零，浮层会跟着鼠标
                // 即时弹出并自动避让屏幕边缘，不会再「看不见」。
                ui.checkbox(&mut self.show_scores, T::时间轴_显示匹配分)
                    .on_hover_text(T::说明_匹配分);
                ui.checkbox(&mut self.show_diffs, T::时间轴_显示帧差)
                    .on_hover_text(T::说明_帧差);
                crate::theme::内部竖线(ui);
                ui.label(T::时间轴_缩放);
                ui.add(
                    egui::Slider::new(&mut self.timeline.px_per_frame, 0.02..=8.0)
                        .logarithmic(true)
                        .show_value(false),
                );
                // 操作手势（滚轮缩放 / 拖动定位 / 右键改写段）也是一条**提示** ——
                // 按用户要求不铺在工具条上，挂到面板标题的浮层里。
            });

            let act = match self.analysis.clone() {
                Some(a) => timeline::show(
                    ui,
                    &mut self.timeline,
                    &a,
                    self.cur,
                    (self.show_scores, self.show_diffs),
                ),
                None => {
                    ui.add_space(30.0);
                    ui.vertical_centered(|ui| {
                        ui.label(T::时间轴_空态);
                    });
                    Default::default()
                }
            };
            self.selftest.mark("时间轴色块绘制", "按像素列聚合");
            self.selftest.mark("分数/帧差曲线叠加", "");
            self.selftest.mark("时间轴水平滚动条", "只滚视图 / 不改播放头");
            if act.hovered.is_some() {
                self.selftest.mark("悬停提示 on_hover_text", "查看帧信息");
            }
            if let Some(i) = act.toggle_segment {
                self.toggle_segment(i);
            }
            if let Some(f) = act.seek {
                self.cur = f;
                // 播放中定位 → 音频先"追帧"（拖完静一瞬再重起，见 播放步进）
                if self.playing {
                    self.音频追帧 = Some((f, std::time::Instant::now()));
                }
                self.selftest.mark("播放头拖动定位", "");
                self.selftest.mark("滚轮缩放", "以鼠标位置为锚点");
            }
        });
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

    fn 预览面板内容(&mut self, ui: &mut egui::Ui) {
        ui.scope(|ui| {
            // ══════════════════════════════════════════════════
            // PR 属性面板风格：**没有卡片框、没有画布底**
            //
            // 用户要求对齐 PR —— PR 的属性面板整块就是面板本色，
            // 只有文字和缩略图，没有任何"框起来的区域"。
            // 所以这里：
            //   · 不再套 `主题::分组框`
            //   · 预览画面**不画底色**，直接铺在面板底上
            //   · 没有数据时也不画渐变块，只留一行提示字
            // ══════════════════════════════════════════════════

            // ── 头部：媒体行（对应 PR 面板顶部那行 缩略图+文件名+…）──
            ui.add_space(2.0);
            // ⚠️ 先记下"整块内容区"，后面算画布位置要用 —— 必须在 `horizontal` **之前**取，
            //    因为 `right_to_left` 布局会把光标推到右端，之后再问"从哪开始"会得到错的答案。
            let 整块 = ui.max_rect().intersect(ui.clip_rect());
            ui.horizontal(|ui| {
                ui.add_space(2.0);
                // 标题 = 视频文件名（没导入视频时才是「预览」）
                ui.label(egui::RichText::new(self.取视频名()).strong());
                ui.weak(match &self.analysis {
                    Some(a) => T::预览_来源(&a.source),
                    None => T::预览_无数据.into(),
                });
                // 2026-10-17 用户要求：删「按需取帧 第 N 帧」提示（连同旁边的装饰省略号）。
            });
            // 媒体行下面的分隔线（跟分组头下面那条同款）
            crate::theme::细分隔线(ui);

            // ── 画布：吃掉标题行以下的全部空间，**不着任何底色** ──
            //
            // 位置用**进 scope 时记下的 `整块`** 来算，而不是当前的 available_*。
            // 踩过的两个坑：
            //   ① `allocate_exact_size` 的 rect 起点 = 当前光标，前面刚跑过
            //      `horizontal( right_to_left )`，光标在右端 → 提示文字跑到面板右侧；
            //   ② 光用 `ui.max_rect()` 也不行 —— 外层 ScrollArea 的内容矩形可能比
            //      可视区宽，中心会算到面板外面去。所以先跟 `clip_rect` 求交。
            let rect = egui::Rect::from_min_max(
                egui::pos2(整块.left(), ui.cursor().top()),
                egui::pos2(整块.right(), 整块.bottom()),
            );
            // 真正占用这块空间：宽度夹到 ≥1，避免面板被挤到极窄时出现负尺寸矩形
            // （负尺寸会让绘制层拿到非法几何 —— 竖排布局导入视频闪退的元凶之一）
            ui.allocate_rect(
                egui::Rect::from_min_size(
                    rect.min,
                    egui::vec2(rect.width().max(1.0), rect.height().max(1.0)),
                ),
                egui::Sense::hover(),
            );
            let p = ui.painter_at(rect);

            // 预览来源优先级：
            //   ① 分析进行中 → 分析阶段抓的抽样帧（进度可视化）
            //   ② 分析完成且有视频 → 按需取帧（跟着时间轴指针走）
            //   ③ 都没有 → 什么都不画，只留一行提示
            let running = self.shared.lock().map(|g| g.running).unwrap_or(false);
            let pf = if !running && self.live.is_some() {
                self.live.clone()
            } else {
                self.shared.lock().ok().and_then(|g| g.preview.clone())
            };
            let mut tex_ready = false;
            if let Some(f) = &pf {
                // ⚠️ 用 seq（递增序号）判断，不能用 gray.len() —— 每帧长度都是 90000，
                // 拿它当版本号会让纹理只在第一帧上传一次，预览永远不动。
                if self.tex_ver != Some(f.seq) {
                    // 预览源现在是彩色（RGB24）；节目面板沿用灰度观感 → 自己折算
                    let 灰: Vec<u8> = f
                        .rgb
                        .chunks_exact(3)
                        .map(|c| ((c[0] as u16 + c[1] as u16 + c[2] as u16) / 3) as u8)
                        .collect();
                    let img = egui::ColorImage::from_gray([f.w, f.h], &灰);
                    self.tex =
                        Some(ui.ctx().load_texture("preview", img, egui::TextureOptions::NEAREST));
                    self.tex_ver = Some(f.seq);
                    self.selftest.tex_uploads += 1;
                    self.selftest.mark("灰度帧纹理上传", "400×225 = 90 KB/帧");
                }
                tex_ready = true;
            }

            if tex_ready {
                if let Some(t) = &self.tex {
                    let ar = 400.0 / 225.0;
                    // 画面按可用空间等比放大、居中 —— 不留边距，顶满面板
                    let w = rect.width().min(rect.height() * ar).max(1.0);
                    let r = egui::Rect::from_center_size(rect.center(), egui::vec2(w, w / ar));
                    p.image(
                        t.id(),
                        r,
                        egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                        egui::Color32::WHITE,
                    );
                }
            } else {
                // 没有数据：**不画任何底、不画任何块**，只在左上角留一句弱提示。
                //
                // 为什么不做"画面正中"：预览面板外面套着 ScrollArea，
                // 内容矩形与可视区不一定同宽，算出来的中心会偏。
                // 靠左上角对齐既躲开这个坑，也更像 PR 的空状态（PR 的提示也在左上）。
                p.text(
                    egui::pos2(rect.left() + 10.0, rect.top() + 10.0),
                    egui::Align2::LEFT_TOP,
                    if self.analysis.is_none() { T::预览_占位_拖入 } else { T::预览_占位_取帧中 },
                    egui::FontId::proportional(12.0),
                    crate::theme::弱文字色(ui),
                );
            }
        });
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

    fn segments_table(&mut self, ui: &mut egui::Ui) {
        let Some(a) = self.analysis.clone() else {
            ui.weak(T::段表_空态);
            return;
        };
        let fps = if a.fps > 0.0 { a.fps } else { 60.0 };
        let mut seek = None;
        let mut toggle = None;
        egui::ScrollArea::both()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                // 2026-10-17 用户要求：面板窄时**出水平滚动条**，不要挤压列 ——
                // 给内容一个最小宽度，放不下就横滚（列永不压缩）。
                ui.set_min_width(560.0);
                egui::Grid::new("segs").num_columns(6).striped(true).show(ui, |ui| {
                    for h in T::段表_表头 {
                        ui.label(egui::RichText::new(h).strong());
                    }
                    ui.end_row();
                    for (i, s) in a.segments.iter().enumerate() {
                        ui.label(format!("{}", i));
                        ui.label(T::段表_帧范围(s.start, s.end));
                        ui.label(T::段表_时长(s.len() as f32 / fps));
                        ui.label(T::段表_边界(
                            s.boundary_diff,
                            if s.gradient { T::段表_渐变 } else { T::段表_硬切 },
                        ));
                        let st = engine::segment_state(&a, i);
                        let col = match st {
                            engine::FRAME_AUTO_DEL => egui::Color32::from_rgb(180, 60, 50),
                            engine::FRAME_MANUAL_KEEP => egui::Color32::from_rgb(40, 140, 80),
                            engine::FRAME_MANUAL_DEL => egui::Color32::from_rgb(140, 40, 30),
                            _ => egui::Color32::GRAY,
                        };
                        ui.colored_label(col, engine::state_name(st));
                        ui.horizontal(|ui| {
                            if ui.small_button(T::段表_定位).clicked() {
                                seek = Some(s.start);
                            }
                            if ui.small_button(T::段表_翻转).clicked() {
                                toggle = Some(i);
                            }
                        });
                        ui.end_row();
                    }
                });
                self.selftest.mark("大列表虚拟滚动", "ScrollArea + Grid");
            });
        if let Some(f) = seek {
            self.cur = f;
            timeline::reveal(&mut self.timeline, f);
        }
        if let Some(i) = toggle {
            self.toggle_segment(i);
        }
    }

    fn log_view(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label(T::日志_过滤);
            ui.add(egui::TextEdit::singleline(&mut self.log_filter).desired_width(200.0));
            if ui.button(T::日志_复制全部).clicked() {
                let txt = self.shared.lock().unwrap_or_else(|e| e.into_inner()).日志行.join("\n");
                ui.ctx().copy_text(txt);
                self.selftest.mark("剪贴板读写", "已复制日志");
            }
        });
        crate::theme::内部分隔线(ui);
        egui::ScrollArea::both()
            .auto_shrink([false, false])
            .stick_to_bottom(true)
            .show(ui, |ui| {
                // 日志行**不折行** —— 长了就横向滚（与段表同口径；2026-10-17）
                ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
                let logs = self.shared.lock().unwrap_or_else(|e| e.into_inner()).日志行.clone();
                let f = self.log_filter.to_lowercase();
                for l in logs.iter().filter(|l| f.is_empty() || l.to_lowercase().contains(&f)) {
                    ui.monospace(l);
                }
                self.selftest.mark("日志滚动区", "stick_to_bottom");
            });
    }

    // ── 浮窗（Window 仍用 ctx）──────────────────────────
    fn windows(&mut self, ctx: &egui::Context) {
        // ── 子窗口统一排版语言（2026-10-20 用户："这还是 rust 的窗口"）──
        //
        // 之前只换了背景，标题还是 egui 默认的 Heading(18pt) 大标题、按钮是默认
        // 灰方块、行距 4px —— 一看就是"另一个应用的窗口"。这里统一成和
        // 「新建项目」同一套：标题 13pt、按钮圆角 6、行距 6、控件底色压深。
        // ⚠️ 只在这一帧的窗口绘制期间生效，画完立刻还原（后面还有主界面绘制）。
        let 原样 = ctx.global_style();
        ctx.global_style_mut(|st| {
            st.text_styles
                .insert(egui::TextStyle::Heading, egui::FontId::proportional(13.0));
            st.spacing.item_spacing = egui::vec2(6.0, 6.0);
            st.spacing.button_padding = egui::vec2(12.0, 6.0);
            st.spacing.interact_size.y = 26.0;
            let 圆 = egui::CornerRadius::same(6);
            for w in [
                &mut st.visuals.widgets.inactive,
                &mut st.visuals.widgets.hovered,
                &mut st.visuals.widgets.active,
                &mut st.visuals.widgets.open,
            ] {
                w.corner_radius = 圆;
            }
            // 控件底色：跟子窗口的底拉开一点（不然按钮和背景糊在一起）
            let (控, 悬, 激) = if self.dark {
                (
                    egui::Color32::from_rgb(0x2A, 0x2A, 0x2A),
                    egui::Color32::from_rgb(0x38, 0x38, 0x38),
                    egui::Color32::from_rgb(0x44, 0x44, 0x44),
                )
            } else {
                (
                    egui::Color32::from_rgb(0xEC, 0xEC, 0xEC),
                    egui::Color32::from_rgb(0xE2, 0xE2, 0xE2),
                    egui::Color32::from_rgb(0xD6, 0xD6, 0xD6),
                )
            };
            st.visuals.widgets.inactive.bg_fill = 控;
            st.visuals.widgets.inactive.weak_bg_fill = 控;
            st.visuals.widgets.hovered.bg_fill = 悬;
            st.visuals.widgets.hovered.weak_bg_fill = 悬;
            st.visuals.widgets.active.bg_fill = 激;
            st.visuals.widgets.active.weak_bg_fill = 激;
        });

        // 自检窗口**已删除**（用户 2026-10-20：日志够用，别再弹窗）
        // 自检逻辑本身还在（`selftest.mark(...)` 照旧），只是没有那个窗口了。

        // ── 关于：**三个独立窗**，都要能拖 ──
        //
        // ⚠️ 两条硬规矩：
        //   ① **不要 `anchor()`**。`Area` 每帧都会按锚点重设 `left_top_pos`
        //      （`area.rs` 里 `if let Some((anchor, offset)) = anchor { set_left_top_pos(..) }`），
        //      结果就是"拖了立刻弹回去"。要定位请用 `default_pos` ——
        //      它只在第一次生效，之后位置由 egui 记住，拖动才留得住。
        //   ② 页内容里**只能**用 `theme::内部分隔线` 画横线：`Window` 是 `Area`，
        //      第一趟是"测量趟"，`max_rect` 是整屏，照它铺线会把窗撑成整屏宽
        //      （菜单那条 bug 就是这么来的，见 `theme::内部分隔线` 的 `is_sizing_pass`）。
        for i in 0..T::帮助_条目.len() {
            // 关闭意图用 `ctx.data` 中转（回调借不到 `&mut App`）
            let 关id = egui::Id::new(("关于关闭", i));
            let 视口 = egui::ViewportId::from_hash_of(("关于", i));
            if ctx.data(|d| d.get_temp::<bool>(关id)).unwrap_or(false) {
                ctx.data_mut(|d| d.remove::<bool>(关id));
                self.show_about[i] = false;
                ctx.send_viewport_cmd_to(视口, egui::ViewportCommand::Close);
            }
            if !self.show_about[i] {
                continue;
            }
            let 关于标 = egui::Id::new(("关于首次", i));
            if ctx.data(|d| d.get_temp::<bool>(关于标)).is_none() {
                ctx.data_mut(|d| d.insert_temp(关于标, true));
                码::记日志(码::打开关于页, format!("{}", T::帮助_条目[i]));
            }
            // ── **原生窗口**（2026-10-20 用户：用 Windows 原生）──
            // 应用内 `egui::Window` 是画布上的区域（没有 HWND），标题栏只能自绘；
            // 这里开真窗口，标题栏/最小化/关闭全交给系统。
            let 构 = egui::ViewportBuilder::default()
                .with_title(T::帮助_条目[i])
                .with_inner_size([560.0, 540.0])
                .with_min_inner_size([420.0, 300.0])
                .with_resizable(true)
                .with_minimize_button(true)
                // 透明 + Acrylic（2026-10-20：跟新建项目窗一致 ——
                // 之前漏了 transparent，`Frame::NONE` 不铺底 → 整个内容区纯黑）
                .with_transparent(true);
            ctx.show_viewport_deferred(视口, 构, move |ui, _类| {
                // 系统标题栏的 X
                if ui.ctx().input(|i| i.viewport().close_requested()) {
                    ui.ctx().data_mut(|d| d.insert_temp(关id, true));
                }
                // 首帧：开 Acrylic（每个窗口只试一次；失败就纯色，不炸）
                let 标 = egui::Id::new(("关于亚克力", i));
                if ui.ctx().data(|d| d.get_temp::<bool>(标)).is_none() {
                    ui.ctx().data_mut(|d| d.insert_temp(标, true));
                    if std::env::var("ZT_NO_ACRYLIC").is_err() {
                        let 深 = ui.visuals().dark_mode;
                        let _ = crate::acrylic::设亚克力(T::帮助_条目[i], 深, false, 0);
                    }
                }
                // 半透明遮罩：亚克力透上来，文字也读得清（和新建窗同款）
                let 遮罩 = if ui.visuals().dark_mode {
                    egui::Color32::from_rgba_unmultiplied(0x1A, 0x1A, 0x1A, 178)
                } else {
                    egui::Color32::from_rgba_unmultiplied(0xF2, 0xF2, 0xF2, 178)
                };
                egui::CentralPanel::default()
                    .frame(
                        egui::Frame::NONE
                            .inner_margin(egui::Margin::same(14))
                            .fill(遮罩),
                    )
                    .show_inside(ui, |ui| {
                        egui::ScrollArea::vertical()
                            .auto_shrink([false, false])
                            .show(ui, |ui| match i {
                                0 => 关于_本喵页(ui),
                                1 => 关于_字体页(ui),
                                _ => 关于_许可页(ui),
                            });
                    });
            });
        }

        // ── 插件（2026-10-17 由「额外组件」改造）──
        // ── 信息采集（首次启动询问）：**原生窗口**（2026-10-20）──
        //
        // 只在 `依赖/信息采集.ini` 不存在时弹（删掉 = 重新问）。
        // 用户选择写回 ini；同意则带可选邮箱走 `collect::上报`（喵加密后）。
        // 这个窗口以后会改成「反馈」—— 结构上把"文案"和"动作"分开就是为了那一天。
        // ⚠️ **动作由子窗口自己处理**（2026-10-21 架构调整）：
        // 主 viewport 在空闲时根本不重绘（`request_repaint` 在 `App::ui` 模式下唤不醒
        // ROOT），所以"子窗口只写动作、主界面来执行"这条路**走不通** ——
        // 表现就是用户点按钮毫无反应。改成子窗口闭包里直接干活。
        if self.采集窗
            && ctx
                .data(|d| d.get_temp::<bool>(egui::Id::new("采集已关")))
                .unwrap_or(false)
        {
            ctx.data_mut(|d| d.remove::<bool>(egui::Id::new("采集已关")));
            self.采集窗 = false;
        }
        if self.采集窗 {
            let 视口 = egui::ViewportId::from_hash_of("信息采集");
            let 关id = egui::Id::new("采集关闭");
            let 态 = self.采集态.clone();
            let 要显示 = true;
            if 要显示 {
                let 构 = egui::ViewportBuilder::default()
                    .with_title("信息采集")
                    .with_inner_size([620.0, 400.0])
                    .with_min_inner_size([560.0, 200.0])
                    .with_resizable(true)
                    .with_minimize_button(true)
                    // 透明窗口 + 遮罩 178 → DWM 的 Acrylic 透上来
                    .with_transparent(true);
                ctx.show_viewport_deferred(视口, 构, move |ui, _类| {
                    if ui.ctx().input(|i| i.viewport().close_requested()) {
                        ui.ctx().data_mut(|d| d.insert_temp(关id, true));
                    }
                    if ui
                        .ctx()
                        .data(|d| d.get_temp::<bool>(关id))
                        .unwrap_or(false)
                    {
                        // 点 X = 暂不上传（也算一种明确选择）
                        let mut g = 态.lock().unwrap_or_else(|e| e.into_inner());
                        g.动作 = 2;
                        return;
                    }
                    let 标 = egui::Id::new("采集亚克力");
                    if ui.ctx().data(|d| d.get_temp::<bool>(标)).is_none() {
                        ui.ctx().data_mut(|d| d.insert_temp(标, true));
                        let _ = crate::acrylic::设亚克力(
                            "信息采集",
                            ui.visuals().dark_mode,
                            false,
                            0,
                        );
                    }
                    let 遮 = if ui.visuals().dark_mode {
                        egui::Color32::from_rgba_unmultiplied(0x1A, 0x1A, 0x1A, 178)
                    } else {
                        egui::Color32::from_rgba_unmultiplied(0xF2, 0xF2, 0xF2, 178)
                    };
                    // 自己这屏要重绘（转圈/进度），也**明确请求主 viewport 重绘**
                    // —— 主界面读不到共享态的话，点了按钮也不会有人处理。
                    ui.ctx().request_repaint();
                    ui.ctx().request_repaint_of(egui::ViewportId::ROOT);
                    // **铺满整个客户区**：`Frame` 只占内容大小，窗口最大化/拉大时
                    // 下面那片没画东西 → 透明 → 直接露出桌面（2026-10-20 用户实拍）
                    ui.painter().rect_filled(ui.max_rect(), 0.0, 遮);
                    // 窗口被拉高 / 最大化时，内容**垂直居中**（不然全挤在顶上）。
                    // 高度用 `自适应高度` 上次记的目标高 —— 第一帧没有就贴顶，无感。
                    {
                        let 键 = egui::Id::new(("自适应高度", ui.ctx().viewport_id()));
                        let 高 = ui.ctx().data(|d| d.get_temp::<f32>(键)).unwrap_or(0.0);
                        let 偏移 = ((ui.available_height() - 高) / 2.0).max(0.0);
                        if 偏移 > 4.0 {
                            ui.add_space(偏移);
                        }
                    }
                    let 内容 = egui::Frame::NONE
                        .inner_margin(egui::Margin::symmetric(24, 20))
                        .show(ui, |ui| {
                            // 宽度上限 760：最大化时不会把输入框拉成一条
                            let 宽 = ui.available_width().min(760.0);
                            ui.set_min_width(宽);
                            ui.set_max_width(宽);
                            let mut g = 态.lock().unwrap_or_else(|e| e.into_inner());
                            match g.阶段 {
                                // ── 询问 ──
                                0 => {
                                    ui.label(
                                        egui::RichText::new("要不要让我们看看你的设备？")
                                            .size(24.0)
                                            .strong(),
                                    );
                                    ui.add_space(10.0);
                                    ui.label(
                                        "只采集：CPU 型号 · 显卡 · 内存 · 屏幕分辨率 · 系统版本 · 程序版本。",
                                    );
                                    ui.add_space(6.0);
                                    ui.label("不含任何个人文件、视频内容或使用记录。");
                                    ui.add_space(22.0);
                                    ui.label("邮箱（可选，方便我们回访）");
                                    ui.add_space(8.0);
                                    // 单行输入框拉高一倍（默认 ~24 → ~48）：`interact_size` 对
                                    // TextEdit 不生效，高度 = 字体行高 + 上下 margin，只能靠 margin 撑。
                                    ui.add(
                                        egui::TextEdit::singleline(&mut g.邮箱)
                                            .hint_text("you@example.com")
                                            .margin(egui::Margin::symmetric(10, 10))
                                            .vertical_align(egui::Align::Center)
                                            .desired_width(f32::INFINITY),
                                    );
                                    ui.add_space(22.0);
                                    绘制底部栏(ui, "以后可以在 ini 里改", 112.0 * 2.0 + 12.0, |ui| {
                                        if 绘制主按钮(ui, "同意并上传") {
                                            // **自己不阻塞**：立刻切「上传中」，HTTP 丢线程
                                            g.阶段 = 1;
                                            g.结果.clear();
                                            let 态2 = 态.clone();
                                            let 邮箱 = g.邮箱.clone();
                                            std::thread::spawn(move || {
                                                let 设 = crate::collect::采集设置 {
                                                    同意: 1,
                                                    邮箱: 邮箱.clone(),
                                                    已上传: false,
                                                };
                                                if let Err(e) = crate::collect::写入采集设置(&设) {
                                                    码::记日志(码::信息采集失败, format!("写 ini：{e}"));
                                                }
                                                码::记日志(码::采集选择, "同意");
                                                let (阶段, 结果) =
                                                    match crate::collect::上报采集信息(&邮箱) {
                                                        Ok(摘) => {
                                                            码::记日志(码::采集上报, format!("{摘}"));
                                                            (2u8, 摘)
                                                        }
                                                        Err(e) => {
                                                            码::记日志(码::信息采集失败, format!("{e}"));
                                                            (3u8, e)
                                                        }
                                                    };
                                                let mut g2 = 态2
                                                    .lock()
                                                    .unwrap_or_else(|e| e.into_inner());
                                                g2.阶段 = 阶段;
                                                g2.结果 = 结果;
                                            });
                                        }
                                        ui.add_space(12.0);
                                        if 绘制次按钮(ui, "暂不上传") {
                                            let 设 = crate::collect::采集设置 {
                                                同意: 2,
                                                邮箱: g.邮箱.clone(),
                                                已上传: false,
                                            };
                                            if let Err(e) = crate::collect::写入采集设置(&设) {
                                                码::记日志(码::信息采集失败, format!("写 ini：{e}"));
                                            }
                                            码::记日志(码::采集选择, "暂不上传");
                                            ui.ctx().data_mut(|d| {
                                                d.insert_temp(egui::Id::new("采集已关"), true)
                                            });
                                            ui.ctx().send_viewport_cmd(
                                                egui::ViewportCommand::Close,
                                            );
                                        }
                                    });
                                }
                                // ── 上传中 ──
                                1 => {
                                    ui.label(
                                        egui::RichText::new("正在上传…").size(24.0).strong(),
                                    );
                                    ui.add_space(16.0);
                                    ui.horizontal(|ui| {
                                        ui.add(egui::Spinner::new());
                                        ui.add_space(8.0);
                                        ui.label("稍等一下喵");
                                    });
                                    ui.add_space(12.0);
                                    ui.add(
                                        egui::ProgressBar::new(0.0)
                                            .animate(true)
                                            .desired_width(f32::INFINITY)
                                            .desired_height(6.0),
                                    );
                                    ui.add_space(10.0);
                                    ui.weak("最多等 20 秒；关掉窗口也不影响，记录已经存进日志了。");
                                }
                                // ── 成功 ──
                                2 => {
                                    // 用户不关心服务端回了什么（技术细节只进日志）
                                    ui.label(
                                        egui::RichText::new("上传好了，谢谢喵").size(24.0).strong(),
                                    );
                                    ui.add_space(14.0);
                                    ui.label("我们收到你的设备信息了，谢谢喵");
                                    ui.add_space(22.0);
                                    绘制底部栏(ui, "这条已经存进数据库了", 112.0, |ui| {
                                        if 绘制主按钮(ui, "完成") {
                                            ui.ctx().data_mut(|d| {
                                                d.insert_temp(egui::Id::new("采集已关"), true)
                                            });
                                            ui.ctx().send_viewport_cmd(
                                                egui::ViewportCommand::Close,
                                            );
                                        }
                                    });
                                }
                                // ── 失败 ──
                                _ => {
                                    // 技术原因只进日志（Warn-Core-002），界面只说人话
                                    ui.label(
                                        egui::RichText::new("没传上去").size(24.0).strong(),
                                    );
                                    ui.add_space(14.0);
                                    ui.label("大概是网络不太顺，改天再试也行");
                                    ui.add_space(10.0);
                                    ui.weak(
                                        "不影响使用。想再试可以删掉「依赖/信息采集.ini」重新打开程序。",
                                    );
                                    ui.add_space(22.0);
                                    绘制底部栏(ui, "记录已写进日志", 112.0, |ui| {
                                        if 绘制次按钮(ui, "关闭") {
                                            ui.ctx().data_mut(|d| {
                                                d.insert_temp(egui::Id::new("采集已关"), true)
                                            });
                                            ui.ctx().send_viewport_cmd(
                                                egui::ViewportCommand::Close,
                                            );
                                        }
                                    });
                                }
                            }
                        });
                    crate::theme::自适应高度(ui, 内容.response.rect.height(), 200.0);
                });
            }
        }

        // ── 插件：**原生窗口**（2026-10-20 改造）──
        if self.show_components {
            // 只在"刚打开"那一帧记一次
            if ctx.data(|d| d.get_temp::<bool>(egui::Id::new("插件窗首次"))).is_none() {
                ctx.data_mut(|d| d.insert_temp(egui::Id::new("插件窗首次"), true));
                码::记日志(码::打开插件窗, "");
            }
            let 视口 = egui::ViewportId::from_hash_of("插件");
            // 子窗口点按钮时写的待办（它自己已经关窗，这里补执行）
            if let Some(动作) = ctx.data(|d| d.get_temp::<u8>(egui::Id::new("插件待办"))) {
                ctx.data_mut(|d| d.remove::<u8>(egui::Id::new("插件待办")));
                self.show_components = false;
                match 动作 {
                    1 => self.刷新组件快照(),
                    2 => self.开始下载mui(),
                    3 => self.开始下载插件(engine::dlss::CUDA插件组成),
                    4 => self.开始下载插件(engine::dlss::DLSS插件组成),
                    10..=13 => self.插件详情[(动作 - 10) as usize] = true,
                    _ => {}
                }
            }
            let 关id = egui::Id::new("插件关闭");
            let 态 = self.插件态.clone();
            let mut 要显示 = true;
            let mut 要关 = false;
            {
                let mut g = 态.lock().unwrap_or_else(|e| e.into_inner());
                if g.动作 == 9 {
                    g.动作 = 0;
                    self.show_components = false;
                    要关 = true;
                    要显示 = false;
                } else {
                    let 动作 = g.动作;
                    g.动作 = 0;
                    match 动作 {
                        1 => self.刷新组件快照(),
                        2 => self.开始下载mui(),
                        3 => self.开始下载插件(engine::dlss::CUDA插件组成),
                        4 => self.开始下载插件(engine::dlss::DLSS插件组成),
                        10..=13 => {
                            self.插件详情[(动作 - 10) as usize] = true;
                        }
                        _ => {}
                    }
                    self.同步插件态(&mut g);
                }
            }
            if 要关 {
                ctx.send_viewport_cmd_to(视口, egui::ViewportCommand::Close);
            }
            if 要显示 {
                let 构 = egui::ViewportBuilder::default()
                    .with_title(T::插件_窗口标题)
                    .with_inner_size([600.0, 520.0])
                    .with_min_inner_size([420.0, 300.0])
                    .with_resizable(true)
                    .with_minimize_button(true)
                    .with_transparent(true);
                ctx.show_viewport_deferred(视口, 构, move |ui, _类| {
                    if ui.ctx().input(|i| i.viewport().close_requested()) {
                        ui.ctx().data_mut(|d| d.insert_temp(关id, true));
                    }
                    if ui
                        .ctx()
                        .data(|d| d.get_temp::<bool>(关id))
                        .unwrap_or(false)
                    {
                        let mut g = 态.lock().unwrap_or_else(|e| e.into_inner());
                        g.动作 = 9;
                        return;
                    }
                    let 标 = egui::Id::new("插件亚克力");
                    if ui.ctx().data(|d| d.get_temp::<bool>(标)).is_none() {
                        ui.ctx().data_mut(|d| d.insert_temp(标, true));
                        let _ = crate::acrylic::设亚克力(
                            T::插件_窗口标题,
                            ui.visuals().dark_mode,
                            false,
                            0,
                        );
                    }
                    let 遮 = if ui.visuals().dark_mode {
                        egui::Color32::from_rgba_unmultiplied(0x1A, 0x1A, 0x1A, 178)
                    } else {
                        egui::Color32::from_rgba_unmultiplied(0xF2, 0xF2, 0xF2, 178)
                    };
                    // **铺满整个客户区**：`Frame` 只占内容大小，窗口最大化/拉大时
                    // 下面那片没画东西 → 透明 → 直接露出桌面（2026-10-20 用户实拍）
                    ui.painter().rect_filled(ui.max_rect(), 0.0, 遮);
                    let 内容 = egui::Frame::NONE
                        .inner_margin(egui::Margin::same(14))
                        .show(ui, |ui| {
                            // 宽度上限 760：最大化时不会把输入框拉成一条
                            let 宽 = ui.available_width().min(760.0);
                            ui.set_min_width(宽);
                            ui.set_max_width(宽);
                            let mut g = 态.lock().unwrap_or_else(|e| e.into_inner());
                            // 顶栏：说明（小字弱色）+ 右侧「刷新」
                            ui.horizontal(|ui| {
                                ui.set_min_height(30.0);
                                ui.label(
                                    egui::RichText::new(T::插件_说明)
                                        .size(12.5)
                                        .color(crate::theme::弱文字色(ui)),
                                );
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        if ui
                                            .add(
                                                egui::Button::new(
                                                    egui::RichText::new(T::组件_刷新).size(14.0),
                                                )
                                                .min_size(egui::vec2(92.0, 30.0)),
                                            )
                                            .clicked()
                                        {
                                            ui.ctx().data_mut(|d| {
                                                d.insert_temp(egui::Id::new("插件待办"), 1u8)
                                            });
                                            ui.ctx().data_mut(|d| d.insert_temp(关id, true));
                                            ui.ctx()
                                                .send_viewport_cmd(egui::ViewportCommand::Close);
                                        }
                                    },
                                );
                            });
                            ui.add_space(10.0);
                            crate::theme::内部分隔线(ui);
                            // 列表：行之间留白，不再逐条画线（太碎）
                            for i in 0..4usize {
                                let (当前, 按钮) = match g.态[i] {
                                    0 => (插件态::就绪, None),
                                    1 => (
                                        插件态::缺失,
                                        Some(if i == 0 {
                                            T::组件_下载
                                        } else {
                                            T::插件_下载缺失
                                        }),
                                    ),
                                    2 => (插件态::下载中(g.进度[i]), None),
                                    _ => (插件态::筹备中, None),
                                };
                                ui.add_space(8.0);
                                let (点名, 点钮) = 插件行(ui, T::插件_项名(i), 当前, 按钮);
                                // 自处理：写待办 + 自己关窗（主窗口重绘时执行）
                                if 点名 {
                                    码::记日志(码::插件详情, format!("{}", T::插件_项名(i)));
                                    ui.ctx().data_mut(|d| {
                                        d.insert_temp(egui::Id::new("插件待办"), 10 + i as u8)
                                    });
                                    ui.ctx().data_mut(|d| d.insert_temp(关id, true));
                                    ui.ctx()
                                        .send_viewport_cmd(egui::ViewportCommand::Close);
                                }
                                if 点钮 {
                                    // ⚠️ 原写法 `1 + i` 在 i=1(CUDA) 时撞上 2(下载mui)，
                                    // 正确编号是 2 / 3 / 4
                                    let 编号 = if i == 0 { 2u8 } else { 2 + i as u8 };
                                    ui.ctx().data_mut(|d| {
                                        d.insert_temp(egui::Id::new("插件待办"), 编号)
                                    });
                                    ui.ctx().data_mut(|d| d.insert_temp(关id, true));
                                    ui.ctx()
                                        .send_viewport_cmd(egui::ViewportCommand::Close);
                                }
                                ui.add_space(8.0);
                                if i < 3 {
                                    crate::theme::内部分隔线(ui);
                                }
                            }
                            ui.add_space(8.0);
                            crate::theme::内部分隔线(ui);
                            ui.add_space(10.0);
                            组件子行(ui, "NGX 核心（驱动自带，无需下载）", g.核心, "");
                        });
                    crate::theme::自适应高度(ui, 内容.response.rect.height(), 260.0);
                });
            }
        }

        if self.show_picker {
            if ctx
                .data(|d| d.get_temp::<bool>(egui::Id::new("选择器首次")))
                .is_none()
            {
                ctx.data_mut(|d| d.insert_temp(egui::Id::new("选择器首次"), true));
                码::记日志(码::打开选择器, "");
            }
            // ── 文件选择器：**原生窗口**（2026-10-20 改造）──
            let 视口 = egui::ViewportId::from_hash_of("文件选择器");
            let 关id = egui::Id::new("选择器关闭");
            let 态 = self.picker_态.clone();
            let mut 要显示 = true;
            let mut 去分析: Option<String> = None;
            {
                let mut g = 态.lock().unwrap_or_else(|e| e.into_inner());
                // 窗口里的改动同步回主状态
                self.picker_dir = g.dir.clone();
                self.picker_sel = g.sel.clone();
                match g.动作 {
                    2 => {
                        g.动作 = 0;
                        self.show_picker = false;
                        ctx.send_viewport_cmd_to(视口, egui::ViewportCommand::Close);
                        要显示 = false;
                        // 子窗口「分析」按钮写的待办（普通关窗时是 None）
                        去分析 =
                            ctx.data(|d| d.get_temp::<String>(egui::Id::new("待分析路径")));
                        ctx.data_mut(|d| d.remove::<String>(egui::Id::new("待分析路径")));
                    }
                    1 => {
                        g.动作 = 0;
                        self.show_picker = false;
                        ctx.send_viewport_cmd_to(视口, egui::ViewportCommand::Close);
                        要显示 = false;
                        去分析 = g.sel.as_ref().map(|p| p.to_string_lossy().to_string());
                    }
                    _ => {}
                }
            }
            if let Some(路径) = 去分析 {
                let 是exe = ctx
                    .data(|d| d.get_temp::<bool>(egui::Id::new("待分析是exe")))
                    .unwrap_or(false);
                ctx.data_mut(|d| d.remove::<bool>(egui::Id::new("待分析是exe")));
                if 是exe {
                    // 选的是 ffmpeg.exe：记住路径 + 重新探测
                    match engine::ffmpeg_setup::记住路径(&路径) {
                        Ok(()) => 码::记日志(码::自定义FFmpeg路径, T::ffmpeg_自定义已存(&路径)),
                        Err(e) => 码::记日志(
                            码::自定义FFmpeg路径保存失败,
                            T::ffmpeg_自定义存不下(&e),
                        ),
                    }
                    self.ff_已检测 = false;
                    self.检测ffmpeg();
                } else {
                    self.start_real(&路径);
                }
            }
            if 要显示 {
                let 选exe = self.picker_选exe;
                let 题 = if 选exe {
                    T::ffmpeg_自定义标题
                } else {
                    T::选择器_窗口标题
                };
                let 构 = egui::ViewportBuilder::default()
                    .with_title(题)
                    .with_inner_size([620.0, 430.0])
                    .with_min_inner_size([420.0, 300.0])
                    .with_resizable(true)
                    .with_minimize_button(true)
                    .with_transparent(true);
                ctx.show_viewport_deferred(视口, 构, move |ui, _类| {
                    if ui.ctx().input(|i| i.viewport().close_requested()) {
                        ui.ctx().data_mut(|d| d.insert_temp(关id, true));
                    }
                    // 系统 X 也要回主界面
                    if ui
                        .ctx()
                        .data(|d| d.get_temp::<bool>(关id))
                        .unwrap_or(false)
                    {
                        let mut g = 态.lock().unwrap_or_else(|e| e.into_inner());
                        g.动作 = 2;
                        return;
                    }
                    // 首帧：Acrylic
                    let 标 = egui::Id::new("选择器亚克力");
                    if ui.ctx().data(|d| d.get_temp::<bool>(标)).is_none() {
                        ui.ctx().data_mut(|d| d.insert_temp(标, true));
                        let _ = crate::acrylic::设亚克力(
                            T::选择器_窗口标题,
                            ui.visuals().dark_mode,
                            false,
                            0,
                        );
                    }
                    let 遮 = if ui.visuals().dark_mode {
                        egui::Color32::from_rgba_unmultiplied(0x1A, 0x1A, 0x1A, 178)
                    } else {
                        egui::Color32::from_rgba_unmultiplied(0xF2, 0xF2, 0xF2, 178)
                    };
                    // **铺满整个客户区**：`Frame` 只占内容大小，窗口最大化/拉大时
                    // 下面那片没画东西 → 透明 → 直接露出桌面（2026-10-20 用户实拍）
                    ui.painter().rect_filled(ui.max_rect(), 0.0, 遮);
                    let 内容 = egui::Frame::NONE
                        .inner_margin(egui::Margin::same(14))
                        .show(ui, |ui| {
                            // 宽度上限 760：最大化时不会把输入框拉成一条
                            let 宽 = ui.available_width().min(760.0);
                            ui.set_min_width(宽);
                            ui.set_max_width(宽);
                            let mut g = 态.lock().unwrap_or_else(|e| e.into_inner());
                            // 路径栏：上级按钮 + 路径（小字弱色，超长截断）
                            ui.horizontal(|ui| {
                                if ui
                                    .add(
                                        egui::Button::new(
                                            egui::RichText::new(T::选择器_上级).size(14.0),
                                        )
                                        .min_size(egui::vec2(96.0, 32.0)),
                                    )
                                    .clicked()
                                {
                                    if let Some(p) = g.dir.parent() {
                                        g.dir = p.to_path_buf();
                                    }
                                }
                                ui.add_space(6.0);
                                let 路 = g.dir.display().to_string();
                                ui.add(
                                    egui::Label::new(
                                        egui::RichText::new(&路)
                                            .size(12.5)
                                            .color(crate::theme::弱文字色(ui)),
                                    )
                                    .truncate(),
                                )
                                .on_hover_text(&路);
                            });
                            ui.add_space(10.0);
                            crate::theme::内部分隔线(ui);
                            ui.add_space(4.0);
                            egui::ScrollArea::vertical()
                                .max_height(300.0)
                                .auto_shrink([false, false])
                                .show(ui, |ui| {
                                    let mut dirs = Vec::new();
                                    let mut files = Vec::new();
                                    if let Ok(rd) = std::fs::read_dir(&g.dir) {
                                        for e in rd.flatten() {
                                            let p = e.path();
                                            if p.is_dir() {
                                                dirs.push(p);
                                            } else if let Some(x) =
                                                p.extension().and_then(|s| s.to_str())
                                            {
                                                let 后缀: &[&str] = if 选exe {
                                                    &["exe"]
                                                } else {
                                                    &[
                                                        "mp4", "mkv", "mov", "avi",
                                                        "flv", "ts", "m4s",
                                                    ]
                                                };
                                                if 后缀.contains(&x.to_lowercase().as_str()) {
                                                    files.push(p);
                                                }
                                            }
                                        }
                                    }
                                    dirs.sort();
                                    files.sort();
                                    for d in dirs {
                                        let name = d
                                            .file_name()
                                            .unwrap_or_default()
                                            .to_string_lossy()
                                            .to_string();
                                        if ui
                                            .selectable_label(false, T::选择器_目录(&name))
                                            .clicked()
                                        {
                                            g.dir = d;
                                        }
                                    }
                                    for f in files {
                                        let sel = g.sel.as_ref() == Some(&f);
                                        let sz =
                                            std::fs::metadata(&f).map(|m| m.len()).unwrap_or(0);
                                        let name = f
                                            .file_name()
                                            .unwrap_or_default()
                                            .to_string_lossy()
                                            .to_string();
                                        // 名称靠左、大小靠右（右对齐才像文件列表）
                                        ui.horizontal(|ui| {
                                            if ui.selectable_label(sel, &name).clicked() {
                                                g.sel = Some(f.clone());
                                            }
                                            ui.with_layout(
                                                egui::Layout::right_to_left(egui::Align::Center),
                                                |ui| {
                                                    ui.weak(format!(
                                                        "{:.1} MB",
                                                        sz as f64 / 1048576.0
                                                    ));
                                                },
                                            );
                                        });
                                    }
                                });
                            ui.add_space(8.0);
                            let 选中提示 = match &g.sel {
                                Some(p) => p.display().to_string(),
                                None => T::选择器_未选择.to_string(),
                            };
                            绘制底部栏(ui, &选中提示, 112.0, |ui| {
                                if 绘制主按钮(ui, T::选择器_分析) {
                                    // 自处理：待分析路径写进 ctx.data，自己关窗；
                                    // 主界面在解除遮挡后的下一次重绘里读到它再开跑。
                                    if let Some(p) = &g.sel {
                                        let 路 = p.to_string_lossy().to_string();
                                        ui.ctx().data_mut(|d| {
                                            d.insert_temp(egui::Id::new("待分析路径"), 路);
                                            d.insert_temp(egui::Id::new("待分析是exe"), 选exe);
                                        });
                                    }
                                    ui.ctx().data_mut(|d| d.insert_temp(关id, true));
                                    ui.ctx().send_viewport_cmd(
                                        egui::ViewportCommand::Close,
                                    );
                                }
                            });
                        });
                    crate::theme::自适应高度(ui, 内容.response.rect.height(), 320.0);
                });
            }
        }

        // ⚠️ 「确认导出」模态框**已删除**。它的入口本来就只有 帮助 → 对话框
        //    （一个演示），导出按钮一直是直接开跑的 —— 于是它就是一块**够不到的死代码**，
        //    顺带把自检项「模态对话框 Modal」也去掉了（见 `selftest.rs`）。
        //    真要在导出前加一道确认，别复活这块，直接在按钮那里接一个弹窗。

        // 导出结果浮窗（成功/失败都弹 —— 用户需要知道写到哪了）
        //
        // ⚠️ 同样**不用 `anchor`**（那会让它拖不动，见上面「关于」那段）。用 `default_pos`
        //    给一个居中偏上的初始位置即可，之后位置由 egui 记住。
        if let Some(报告) = self.export_report.clone() {
            let mut 开 = true;
            // ── 导出结果：**原生窗口**（2026-10-20 改造）──
            let 视口 = egui::ViewportId::from_hash_of("导出结果");
            let 关id = egui::Id::new("导出结果关闭");
            if ctx.data(|d| d.get_temp::<bool>(关id)).unwrap_or(false) {
                ctx.data_mut(|d| d.remove::<bool>(关id));
                self.export_report = None;
                ctx.send_viewport_cmd_to(视口, egui::ViewportCommand::Close);
            }
            let 导出成功 = self.export_ok;
            if let Some(报告) = self.export_report.clone() {
                if ctx
                    .data(|d| d.get_temp::<bool>(egui::Id::new("导出结果首次")))
                    .is_none()
                {
                    ctx.data_mut(|d| d.insert_temp(egui::Id::new("导出结果首次"), true));
                    码::记日志(码::导出结果弹窗, "");
                }
                let 构 = egui::ViewportBuilder::default()
                    .with_title(T::导出结果_窗口标题)
                    .with_inner_size([520.0, 320.0])
                    .with_min_inner_size([380.0, 200.0])
                    .with_resizable(true)
                    .with_minimize_button(true)
                    .with_transparent(true);
                ctx.show_viewport_deferred(视口, 构, move |ui, _类| {
                    if ui.ctx().input(|i| i.viewport().close_requested()) {
                        ui.ctx().data_mut(|d| d.insert_temp(关id, true));
                    }
                    // 首帧：Acrylic
                    let 标 = egui::Id::new("导出结果亚克力");
                    if ui.ctx().data(|d| d.get_temp::<bool>(标)).is_none() {
                        ui.ctx().data_mut(|d| d.insert_temp(标, true));
                        let _ = crate::acrylic::设亚克力(
                            T::导出结果_窗口标题,
                            ui.visuals().dark_mode,
                            false,
                            0,
                        );
                    }
                    let 遮 = if ui.visuals().dark_mode {
                        egui::Color32::from_rgba_unmultiplied(0x1A, 0x1A, 0x1A, 178)
                    } else {
                        egui::Color32::from_rgba_unmultiplied(0xF2, 0xF2, 0xF2, 178)
                    };
                    // **铺满整个客户区**：`Frame` 只占内容大小，窗口最大化/拉大时
                    // 下面那片没画东西 → 透明 → 直接露出桌面（2026-10-20 用户实拍）
                    ui.painter().rect_filled(ui.max_rect(), 0.0, 遮);
                    let 内容 = egui::Frame::NONE
                        .inner_margin(egui::Margin::symmetric(24, 20))
                        .show(ui, |ui| {
                            // 宽度上限 760：最大化时不会把输入框拉成一条
                            let 宽 = ui.available_width().min(760.0);
                            ui.set_min_width(宽);
                            ui.set_max_width(宽);
                            // **层级**（用户 2026-10-20）：标题大字 + 成功绿/失败红，
                            // 正文路径正常字号，编码器/耗时小字弱色。报告按空行分三段。
                            let mut 段 = 报告.split("\n\n");
                            let 标 = 段.next().unwrap_or_default();
                            let 正文 = 段.next().unwrap_or_default();
                            let 细节: Vec<&str> = 段.collect();

                            let 色 = if 导出成功 {
                                egui::Color32::from_rgb(80, 190, 110)
                            } else {
                                egui::Color32::from_rgb(230, 110, 90)
                            };
                            ui.label(
                                egui::RichText::new(标)
                                    .size(24.0)
                                    .strong()
                                    .color(色),
                            );
                            ui.add_space(12.0);
                            if !正文.is_empty() {
                                ui.label(egui::RichText::new(正文).size(13.5));
                                ui.add_space(10.0);
                            }
                            for 块 in 细节 {
                                for 行 in 块.lines() {
                                    ui.label(
                                        egui::RichText::new(行)
                                            .size(12.0)
                                            .color(crate::theme::弱文字色(ui)),
                                    );
                                }
                            }
                            ui.add_space(22.0);
                            绘制底部栏(ui, "", 112.0, |ui| {
                                if 绘制主按钮(ui, T::导出结果_确定) {
                                    // 自处理：写标记 + 自己关窗。
                                    // 主窗口解除遮挡后会重绘，那时把 export_report 清掉。
                                    ui.ctx().data_mut(|d| d.insert_temp(关id, true));
                                    ui.ctx().send_viewport_cmd(
                                        egui::ViewportCommand::Close,
                                    );
                                }
                            });
                        });
                    crate::theme::自适应高度(ui, 内容.response.rect.height(), 150.0);
                });
            }
        }
        // 还原全局样式（别污染后面的主界面绘制）
        ctx.set_global_style(原样);
    }

    /// 自检模式（--dump）：自动触发那些"可无副作用地自动化"的能力项，
    /// 让报告里 ✔ 的数量真实反映"开箱可用"的覆盖面。
    /// **首帧把窗口精确居中**（2026-10-17 用户要求「打开位置默认屏幕中心」）。
    ///
    /// main.rs 的 `with_position` 只能用「内尺寸」估算位置，而窗口外框还含
    /// 标题栏/边框——实测会偏右下半个装饰（(128,80) vs 完美 (121,61)）。这里
    /// 在首帧拿到**真实外框**（`viewport().outer_rect`）与**所在显示器尺寸**
    /// （`viewport().monitor_size`）后校正一次；信息没到就不置位、下一帧再来。
    /// 只做一次，之后用户想挪就挪（不粘人）。±2px 阈值防抖。
    fn 首帧居中(&mut self, ctx: &egui::Context) {
        if self.已居中 {
            return;
        }
        let (外框, 屏) = ctx.input(|i| {
            let vp = i.viewport();
            (vp.outer_rect, vp.monitor_size)
        });
        let (Some(外框), Some(屏)) = (外框, 屏) else {
            return;
        };
        if 屏.x <= 0.0 || 屏.y <= 0.0 {
            return;
        }
        let 目标 = egui::pos2(
            ((屏.x - 外框.width()) * 0.5).max(0.0),
            ((屏.y - 外框.height()) * 0.5).max(0.0),
        );
        if (外框.min.x - 目标.x).abs() > 2.0 || (外框.min.y - 目标.y).abs() > 2.0 {
            ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(目标));
        }
        self.已居中 = true;
    }

    /// 调试截图（`ZT_SHOT=<png 路径>` + `ZT_SHOT_AF=<秒，默认20>`）：
    /// 跑够时间抓一帧整窗画面存盘；配合 `ZT_FOCUS_SET=<0..3>` 预置焦点面板，
    /// 用于自动化复核 UI（焦点框 / 子面板 / 时间轴画法）。
    fn 调试截图(&mut self, ctx: &egui::Context) {
        if let Some(idx) = self.焦点预置 {
            // 每帧硬置（防真实鼠标点击干扰，截图复核用）
            if self.frames_drawn >= 15 {
                self.焦点面板 = 面板::全部.get(idx.min(3)).copied();
            }
        }
        let Some((路径, 延迟, 已发)) = &mut self.调试截图 else {
            return;
        };
        // ⚠️ 截图待办期间**保活**（2026-10-17 踩坑）：egui 空闲时不重绘，时间
        //    闸门要等下一次 update 才检查——分析结束后的空闲期界面可能一直
        //    不重绘，截图就永远等不到（anime2 / anime5 两次空跑验证）。
        ctx.request_repaint_after(std::time::Duration::from_millis(100));
        let (路径, 延迟, 已发) = (路径.clone(), *延迟, *已发);
        if !已发 {
            let 已到 = self
                .tick刻
                .map(|t| t.elapsed().as_secs_f32() >= 延迟)
                .unwrap_or(false);
            if 已到 {
                ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(
                    egui::UserData::default(),
                ));
                self.调试截图 = Some((路径, 延迟, true));
                码::静默记日志(码::截图请求, format!("截图已请求（{延迟}s 到点）"));
            }
            return;
        }
        // 已请求：收图 → 存 PNG
        let 图 = ctx.input(|i| {
            i.events.iter().find_map(|e| match e {
                egui::Event::Screenshot { image, .. } => Some(image.clone()),
                _ => None,
            })
        });
        match 图 {
            Some(img) => {
                match 存png(&路径, &img) {
                    Ok(()) => 码::静默记日志(码::截图已存, format!("{路径}")),
                    Err(e) => 码::记日志(码::截图存盘失败, format!("{e}")),
                }
                self.调试截图 = None;
            }
            None => ctx.request_repaint(),
        }
    }

    fn dump_drive(&mut self, ctx: &egui::Context) {
        if !self.dump {
            return;
        }
        // 无人操作时 egui 不会重绘，自检模式必须自己持续请求重绘
        if !self.dumped {
            ctx.request_repaint();
        }
        match self.frames_drawn {
            6 => {
                self.dark = !self.dark;
                crate::theme::应用(ctx, self.dark);
                self.selftest.mark("浅色/深色主题切换", "自检自动触发");
            }
            10 => {
                self.tab = 1;
            }
            16 => {
                self.tab = 2;
            }
            22 => {
                self.tab = 0;
            }
            _ => {}
        }
        // --open 时是真分析，必须等结果出来再 dump（不能按帧数兜底提前退出）
        let wait_real = self.open_path.is_some();
        if !self.dumped
            && (self.analysis_frames > 14 || (!wait_real && self.frames_drawn > 1500))
        {
            self.dumped = true;
            println!("{}", self.selftest.report());
            println!("{}", crate::ui_text::自检_说明);
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }

    fn hotkeys(&mut self, ctx: &egui::Context) {
        use egui::Key;
        let (space, left, right, home, end, ctrl_o, paste) = ctx.input(|i| {
            (
                i.key_pressed(Key::Space),
                i.key_pressed(Key::ArrowLeft),
                i.key_pressed(Key::ArrowRight),
                i.key_pressed(Key::Home),
                i.key_pressed(Key::End),
                i.key_pressed(Key::O) && i.modifiers.ctrl,
                i.events.iter().any(|e| matches!(e, egui::Event::Paste(_))),
            )
        });
        // Core：快捷键触发留痕（只记按下的那几个，不做逐帧噪音）
        let 触发键 = [
            space.then_some("空格"),
            left.then_some("←"),
            right.then_some("→"),
            home.then_some("Home"),
            end.then_some("End"),
            ctrl_o.then_some("Ctrl+O"),
        ]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>();
        if !触发键.is_empty() {
            码::记日志(
                码::快捷键,
                format!("{} · 帧 {}", 触发键.join(" / "), self.cur),
            );
        }
        if paste {
            self.selftest.mark("剪贴板读写", "收到粘贴事件");
        }
        if ctrl_o {
            self.show_picker = true;
        }
        if space {
            let 播 = !self.playing;
            self.设置播放(播);
        }
        if left || right || home || end || space || ctrl_o {
            self.selftest.mark("快捷键", "空格/←/→/Home/End/Ctrl+O");
        }
        // ⚠️ 没有分析结果时是 1 而不是"某个假帧数" —— 这里的兜底值以前是 2400，
        //    那正是模拟分析的帧数；模拟分析删掉后它就是个凭空的数字。
        let n = self.analysis.as_ref().map(|a| a.frames).unwrap_or(1).max(1);
        // 只有"播放头**被这些操作移动了**"才跟随；否则不动视图 ——
        // 每帧无条件 follow 会让手动滚屏立刻弹回去（见 timeline.rs::reveal）。
        let mut 跟随 = false;
        if left {
            self.cur = self.cur.saturating_sub(1);
            跟随 = true;
        }
        if right {
            self.cur = (self.cur + 1).min(n - 1);
            跟随 = true;
        }
        if home {
            self.cur = 0;
            self.timeline.offset = 0;
        }
        if end {
            self.cur = n - 1;
            跟随 = true;
        }
        if self.playing {
            // 播放推进：音频时钟优先、墙钟兜底（见 `播放步进`）——1:1 实速，
            // 任意刷新率都不跳帧（旧版 `dt*60` 在 30fps 素材上是 2× 速）
            self.播放步进();
            跟随 = true;
            ctx.request_repaint();
        }
        if 跟随 {
            timeline::reveal(&mut self.timeline, self.cur);
        }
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

    /// 播放推进（hotkeys 每帧调）：音频优先、墙钟兜底；播到头循环回 0。
    fn 播放步进(&mut self) {
        let Some(a) = self.analysis.as_ref() else {
            self.playing = false;
            return;
        };
        let fps = if a.fps > 0.0 { a.fps } else { 60.0 };
        let n = a.frames.max(1);
        // 拖动定位后的"追帧"：静 250ms 再重起音频（拖动中别反复杀/起进程）
        if let Some((f, ts)) = self.音频追帧 {
            if ts.elapsed() < std::time::Duration::from_millis(250) {
                return; // 还在拖：画面跟手，音频先冻着
            }
            self.音频追帧 = None;
            self.启动播音(f);
            return;
        }
        // 推一把音频会话（首块数据到了才开设备/起播，避免先播"假静音"）
        let mut 错: Option<String> = None;
        if let Some(bo) = self.播音.as_mut() {
            if let Err(e) = bo.步进() {
                错 = Some(e);
            }
        }
        if let Some(e) = 错 {
            码::记日志(码::音频链降级, crate::ui_text::拼装日志_音频降级(&e));
            self.播音 = None;
            self.播放起跑 = Some((std::time::Instant::now(), self.cur));
        }
        let mut 新: Option<usize> = None;
        let mut 回环 = false;
        if let Some(bo) = self.播音.as_ref() {
            if bo.已起播() {
                // ⚠️ 音频还没起播（等首块）时什么都不动：画面停在原地"缓冲"
                let 目 = bo.起帧 + (bo.位置秒() * fps as f64) as usize;
                if bo.播完() || 目 >= n {
                    回环 = true;
                } else {
                    新 = Some(目);
                }
            }
        } else if let Some((t0, 起帧)) = self.播放起跑 {
            let 目 = 起帧 + (t0.elapsed().as_secs_f64() * fps as f64) as usize;
            if 目 >= n {
                回环 = true;
            } else {
                新 = Some(目);
            }
        } else {
            // 兜底：既没音频也没起跑基准——就地建立墙钟
            self.播放起跑 = Some((std::time::Instant::now(), self.cur));
        }
        if let Some(f) = 新 {
            self.cur = f;
        }
        if 回环 {
            self.cur = 0;
            self.启动播音(0);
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

    fn 恢复默认布局(&mut self) {
        self.停靠 = 默认停靠;
        self.顺序 = 面板::全部.to_vec();
        self.面板尺寸 = 面板::全部.map(|p| p.默认尺寸());
        // 让 egui 丢掉所有记住的尺寸，重新按默认值起算
        self.尺寸需重置 = [true; 4];
    }

    // ── 面板标题栏：**只有抓手**能拖动面板 ──
    //
    // ## 为什么又收回小把手（曾经的两种做法都不对）
    //
    //   · 15×15 小方块 → 指针稍偏就落到 label 上，`drag_started()` 永不触发，
    //     表现为「抓手无效」。
    //   · 整条标题栏都能拖 → 面板里随手一拽就把面板拖走了（用户实测后要求收回）。
    //
    // 现在的折中：**抓手 = `⠿` 图标本身**，但把它的命中区放大到 24×标题栏高，
    // 并且**标题栏其余部分完全不注册拖动**（连 `Sense::click` 都不给）。
    // 也就是说想拖面板必须按住那个六点抓手，误触概率大幅下降。
    //
    // 另外「浮窗不该触发」= 拖动过程中**不要弹悬停提示**（那个 tooltip 会在
    // 拖面板时跟着指针乱飘，非常挡视线）。所以提示只在 `hovered && !dragged` 时挂。
    fn 绘制面板头(&mut self, ui: &mut egui::Ui, p: 面板) {
        let 高 = ui.spacing().interact_size.y.max(20.0);
        ui.horizontal(|ui| {
            // ── 抓手：24px 宽的命中区，里面画 `⠿` ──
            //    注意这里**不**用 `allocate_exact_size` 铺满剩余宽度，
            //    只占 24px；剩下的标题名交给下面的 `Sense::hover`（无拖动）。
            let (grip_rect, grip) =
                ui.allocate_exact_size(egui::vec2(24.0, 高), egui::Sense::click_and_drag());
            {
                let 色 = if grip.dragged() {
                    crate::theme::焦点
                } else if grip.hovered() {
                    ui.visuals().widgets.hovered.fg_stroke.color
                } else {
                    ui.visuals().weak_text_color()
                };
                ui.painter_at(grip_rect).text(
                    egui::pos2(grip_rect.left() + 5.0, grip_rect.center().y),
                    egui::Align2::LEFT_CENTER,
                    "⠿",
                    egui::FontId::proportional(14.0),
                    色,
                );
            }
            // 抓手已不能拖动面板（见上）→ 别再给"可以抓住拖走"的手型光标
            // if grip.hovered() && !grip.dragged() {
            //     ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
            // }
            // ⚠️ 拖拽改停靠位**暂时停用**（见 `ui()` 里 `self.吸附层` 那一段注释）：
            //    这里不再把面板标成"拖动中"，于是没有吸附层、也不会落地。
            //    抓手本身仍然可拖（`Sense::click_and_drag` 没动），
            //    这样恢复时只要把下面这行和 `吸附层` 那行一起取消注释。
            // if grip.drag_started() {
            //     self.拖动中 = Some(p);
            // }
            if grip.double_clicked() {
                // 恢复默认尺寸：写意图 + 标脏，下一帧 egui 丢掉记住的尺寸
                self.面板尺寸[p.序号()] = p.默认尺寸();
                self.尺寸需重置[p.序号()] = true;
            }
            // ⚠️ 只在**没在拖**的时候挂提示 —— 拖动中弹 tooltip 会跟着指针乱飘
            if grip.hovered() && !grip.dragged() {
                grip.on_hover_text(format!("{}\n{}", T::布局_拖动提示, T::布局_双击重置));
            }

            // ── 面板名：纯展示，不吃拖动 ──
            let (名, _) = ui.allocate_exact_size(
                egui::vec2(ui.available_width().max(20.0), 高),
                egui::Sense::hover(),
            );
            ui.painter_at(名).text(
                egui::pos2(名.left() + 2.0, 名.center().y),
                egui::Align2::LEFT_CENTER,
                p.取名称(),
                egui::FontId::proportional(14.0),
                ui.visuals().strong_text_color(),
            );
        });
        // 标题栏下面这条是**面板内部**的分隔线 → 浅灰白细线（不是面板之间的黑粗缝）
        crate::theme::内部分隔线(ui);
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
                    match p {
                        面板::参数 => self.参数面板内容(ui),
                        面板::时间 => self.时间面板内容(ui),
                        面板::操作 | 面板::预览 => unreachable!(),
                    }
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

    /// 顶部页面导航（菜单栏之下）：**logo + 三个无边框导航按钮**。
    /// 开始页**只显示 logo**（PR 首页没有那条导入/编辑/导出）。
    fn 页面导航(&mut self, ui: &mut egui::Ui) {
        let 蓝 = egui::Color32::from_rgb(0x2D, 0x8C, 0xFF);
        // 开始页：导航条整条铺 #323232（用户 2026-10-19 定），**并且用背景色隐掉分割线**
        //（开始页要和下面的内容区区分开，但不能靠一条线）
        let 开始页 = self.当前页 == 页面::开始;
        // 页面导航：**固定高度不可拖**（40px 导航条，拖高度没有意义；
        // 它就是 PR 顶部那条 logo + 导入/编辑/导出，不是可调整的面板）
        egui::Panel::top("页面导航")
            .exact_size(40.0)
            .resizable(false)
            .show_separator_line(!开始页)
            .show(ui, |ui| {
                if 开始页 {
                    ui.painter().rect_filled(
                        ui.max_rect(),
                        0.0,
                        if self.dark {
                            egui::Color32::from_rgb(0x32, 0x32, 0x32)
                        } else {
                            egui::Color32::from_rgb(0xE9, 0xE9, 0xE9)
                        },
                    );
                }
                // 导航按钮：统一 padding（2026-10-19 用户定：别用固定尺寸，太长太扁）
                ui.spacing_mut().button_padding = egui::vec2(12.0, 7.0);
                ui.horizontal_centered(|ui| {
                    ui.add_space(10.0);
                    let (r, _) =
                        ui.allocate_exact_size(egui::vec2(26.0, 26.0), egui::Sense::hover());
                    // logo = **应用图标**（用户定 2026-10-19）；纹理只解一次
                    // （⚠️ 不能每帧 decode：512×512 PNG + 重新上传纹理非常贵）
                    if self.应用图标.is_none() && !self.图标已试 {
                        self.图标已试 = true;
                        if let Some(ic) = crate::load_icon() {
                        let img = egui::ColorImage::from_rgba_unmultiplied(
                            [ic.width as usize, ic.height as usize],
                            &ic.rgba,
                        );
                            self.应用图标 = Some(ui.ctx().load_texture(
                                "应用图标",
                                img,
                                egui::TextureOptions::LINEAR,
                            ));
                        }
                    }
                    match &self.应用图标 {
                        Some(t) => {
                            ui.painter().image(
                                t.id(),
                                r,
                                egui::Rect::from_min_max(
                                    egui::pos2(0.0, 0.0),
                                    egui::pos2(1.0, 1.0),
                                ),
                                egui::Color32::WHITE,
                            );
                        }
                        None => {
                            // 兜底：图标解不出来就还是蓝方块
                            ui.painter()
                                .rect_filled(r, egui::CornerRadius::same(5), 蓝);
                            ui.painter().text(
                                r.center(),
                                egui::Align2::CENTER_CENTER,
                                "喵",
                                egui::FontId::proportional(15.0),
                                egui::Color32::WHITE,
                            );
                        }
                    }
                    if self.当前页 == 页面::开始 {
                        return;
                    }
                    ui.add_space(16.0);
                    for p in 页面::全部 {
                        let 选 = self.当前页 == p;
                        let mut t = egui::RichText::new(p.取名称()).size(14.0);
                        if 选 {
                            t = t.strong();
                        }
                        let 按 = ui.add(
                            egui::Button::new(t)
                                .frame(false)
                                .min_size(egui::vec2(56.0, 0.0)),
                        );
                        if 按.clicked() {
                            self.当前页 = p;
                            码::记日志(码::切换页面, format!("{}页", p.取名称()));
                        }
                        if 选 {
                            let rr = 按.rect;
                            ui.painter().line_segment(
                                [
                                    egui::pos2(rr.left() + 8.0, rr.bottom() + 1.0),
                                    egui::pos2(rr.right() - 8.0, rr.bottom() + 1.0),
                                ],
                                egui::Stroke::new(2.0, 蓝),
                            );
                        }
                    }
                });
            });
    }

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

    /// 新建项目窗（**原生系统窗口** + Win11 亚克力）。
    ///
    /// 为什么要原生窗口：亚克力是 DWM 对**窗口**做的合成，egui 的应用内
    /// `Window` 只是主画布上的一块区域（没有 HWND），够不着。
    ///
    /// ⚠️ `show_viewport_deferred` 的回调是 `Fn + Send + Sync + 'static`，
    /// **借不到 `&mut App`** —— 所以窗口与主界面只能靠 [`新建窗态`] 通信：
    /// 窗口写 `动作`，这里每帧读出来执行。
    fn 新建项目窗(&mut self, ctx: &egui::Context) {
        // 没开就彻底不碰（否则每帧都会给一个不存在的 viewport 发 Close）
        if !self.新建窗 {
            return;
        }
        let 态 = self.新建态.clone();
        let 视口 = egui::ViewportId::from_hash_of("暂停喵_新建项目");

        // ── 主界面侧：先处理窗口发来的动作 ──
        {
            let mut g = 态.lock().unwrap_or_else(|e| e.into_inner());
            if !g.要开 {
                self.新建窗 = false;
                // ⚠️ 必须**显式**让那个 viewport 关掉：只"不再 show"的话，
                // egui 会把窗口挂在那里（白屏），用户点了取消看不到反应。
                ctx.send_viewport_cmd_to(视口, egui::ViewportCommand::Close);
                return;
            }
            match g.动作 {
                2 => {
                    // 取消：关窗 + 复位（下次打开是干净状态）
                    g.动作 = 0;
                    g.要开 = false;
                    self.新建窗 = false;
                    ctx.send_viewport_cmd_to(视口, egui::ViewportCommand::Close);
                    return;
                }
                1 => {
                    // 创建（2026-10-20：**不强制要视频** —— 只有名字和源都空才拦）
                    g.动作 = 0;
                    let 源 = g.源.trim().to_string();
                    let mut 名 = g.名称.trim().to_string();
                    if 名.is_empty() && 源.is_empty() {
                        g.错误 = T::新建_错_都空.into();
                        return;
                    }
                    if !源.is_empty() && !std::path::Path::new(&源).exists() {
                        g.错误 = T::新建_错_找不到(&源);
                        return;
                    }
                    if 名.is_empty() {
                        名 = 文件名主干(&源);
                    }
                    g.要开 = false;
                    码::记日志(码::新建项目, format!("{名}（源：{源}）"));
                    self.当前项目 = Some(名);
                    self.新建窗 = false;
                    ctx.send_viewport_cmd_to(视口, egui::ViewportCommand::Close);
                    码::静默记日志(码::切换页面, "工作页");
                    self.当前页 = 页面::工作;
                    if !源.is_empty() {
                        self.start_real(&源);
                    }
                    return;
                }
                _ => {}
            }
        }
        if !self.新建窗 {
            return;
        }

        // ── 原生子窗口 ──
        let mut 构 = egui::ViewportBuilder::default()
            .with_title(T::新建_标题)
            .with_inner_size([520.0, 270.0])
            .with_min_inner_size([520.0, 260.0])
            .with_resizable(false)
            // 标题栏的 X **去掉**（用户 2026-10-19：关闭控件点了没用）——
            // 那个 viewport 被系统关掉后，主界面下一帧又 `show_viewport_deferred`
            // 把它重建出来；而窗口关掉后回调不再执行，`close_requested` 也读不到。
            // 干脆不给 X：关窗走「取消」按钮（`动作 = 2`，这条路一定通）。
            .with_close_button(false)
            .with_minimize_button(true)
            // 任务栏**留一个图标**（用户 2026-10-19）：独立窗口最小化后要靠它找回
            .with_taskbar(true)
            // 透明：让 DWM 的亚克力透上来（内容区用半透明遮罩）
            .with_transparent(true);
        if let Some(ic) = crate::load_icon() {
            构 = 构.with_icon(std::sync::Arc::new(ic));
        }

        ctx.show_viewport_deferred(
            视口,
            构,
            move |ui, _类| {
                let ctx = ui.ctx().clone();
                let mut g = 态.lock().unwrap_or_else(|e| e.into_inner());

                // 首帧：开系统亚克力（失败静默 —— 只是没模糊，不炸）
                if !g.亚克力试过 {
                    g.亚克力试过 = true;
                    if std::env::var("ZT_NO_ACRYLIC").is_err() {
                        match crate::acrylic::设亚克力(T::新建_标题, g.深色, false, 0) {
                            Ok(()) => 码::静默记日志(码::亚克力成功, "亚克力已开启（Acrylic）"),
                            Err(e) => 码::记日志(码::亚克力失败, format!("{e}")),
                        }
                    }
                }
                // 系统标题栏的 X
                if ctx.input(|i| i.viewport().close_requested()) {
                    g.要开 = false;
                }
                // 拖进来的视频 = 源（这个 viewport 自己收拖放）
                let 拖入 = ctx.input(|i| i.raw.dropped_files.clone());
                if let Some(f) = 拖入.first() {
                    // ⚠️ egui 0.36 的 dropped_files 是 `Arc<dyn DroppedFile>`，
                    // `path` 是**方法**不是字段
                    g.源 = f.path().to_string_lossy().to_string();
                    if g.名称.is_empty() {
                        g.名称 = 文件名主干(&g.源);
                    }
                }

                // 半透明遮罩：亚克力透上来（alpha < 255），但文字仍然读得清。
                // 深色模式 → 深色玻璃；浅色模式 → 浅色玻璃（用户：亚克力要跟颜色模式）
                let 遮罩 = if g.深色 {
                    egui::Color32::from_rgba_unmultiplied(0x1A, 0x1A, 0x1A, 178)
                } else {
                    egui::Color32::from_rgba_unmultiplied(0xF2, 0xF2, 0xF2, 178)
                };
                // **铺满整个客户区**（同采集窗：最大化时下面会露桌面）
                ui.painter().rect_filled(ui.max_rect(), 0.0, 遮罩);
                let 内容 = egui::Frame::NONE
                    .inner_margin(egui::Margin::same(18))
                    .show(ui, |ui| {
                        ui.set_max_width(ui.available_width().min(560.0));
                        let 弱 = ui.visuals().weak_text_color();
                        ui.label(
                            egui::RichText::new(T::新建_项目名)
                                .size(12.0)
                                .color(弱),
                        );
                        ui.add_sized(
                            [ui.available_width(), 44.0],
                            egui::TextEdit::singleline(&mut g.名称)
                                .hint_text(T::新建_项目名提示)
                                .vertical_align(egui::Align::Center),
                        );
                        ui.add_space(12.0);
                        ui.label(
                            egui::RichText::new(T::新建_源视频)
                                .size(12.0)
                                .color(弱),
                        );
                        ui.add_sized(
                            [ui.available_width(), 44.0],
                            egui::TextEdit::singleline(&mut g.源)
                                .hint_text(T::新建_源提示)
                                .vertical_align(egui::Align::Center),
                        );
                        if !g.错误.is_empty() {
                            ui.add_space(8.0);
                            ui.label(
                                egui::RichText::new(&g.错误)
                                    .size(12.0)
                                    .color(egui::Color32::from_rgb(0xE0, 0x6C, 0x6C)),
                            );
                        }
                        ui.add_space(18.0);
                        ui.horizontal(|ui| {
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    // 两个按钮**同一形状**：96×36、圆角 8
                                    // （原来「创建」是 15 圆角的胶囊、「取消」是默认方角，
                                    //  再加上 interact_size 把高度撑到 44 → 形状很怪。
                                    //  用户要"长 ×1.5"：宽度 64 → 96）
                                    let 蓝 = egui::Color32::from_rgb(0x2D, 0x8C, 0xFF);
                                    let (钮宽, 钮高) = (96.0, 36.0);
                                    // 两个按钮之间拉开（用户 2026-10-20）
                                    ui.spacing_mut().item_spacing.x = 14.0;
                                    if ui
                                        .add_sized(
                                            [钮宽, 钮高],
                                            egui::Button::new(
                                                egui::RichText::new(T::新建_创建)
                                                    .color(egui::Color32::WHITE)
                                                    .size(13.0),
                                            )
                                            .fill(蓝)
                                            .corner_radius(egui::CornerRadius::same(8)),
                                        )
                                        .clicked()
                                    {
                                        g.动作 = 1;
                                    }
                                    if ui
                                        .add_sized(
                                            [钮宽, 钮高],
                                            egui::Button::new(
                                                egui::RichText::new(T::新建_取消).size(13.0),
                                            )
                                            .corner_radius(egui::CornerRadius::same(8)),
                                        )
                                        .clicked()
                                    {
                                        g.动作 = 2;
                                    }
                                },
                            );
                        });
                    });

                // ── 窗口**宽度**按内容算一次（用户 2026-10-19：要做，但留最小尺寸）──
                // 宽度只能"一次算准"，之后不再改（否则用户拖过会被拽回来）。
                if !g.宽已算 {
                    g.宽已算 = true;
                    let 量 = |文: &str, 号: f32| {
                        ctx.fonts_mut(|f| {
                            f.layout(
                                文.to_owned(),
                                egui::FontId::proportional(号),
                                egui::Color32::WHITE,
                                f32::INFINITY,
                            )
                            .rect
                            .width()
                        })
                    };
                    let 最宽文 = [
                        T::新建_项目名提示,
                        T::新建_源提示,
                        T::新建_项目名,
                        T::新建_源视频,
                    ]
                    .iter()
                    .map(|t| 量(t, 12.0))
                    .fold(0.0_f32, f32::max);
                    // 36 = 左右 inner_margin(18×2)；+150 = 输入框的舒适余量
                    // 下限 **520**（用户 2026-10-20 定：min520 好了），和
                    // `with_min_inner_size` 保持一致
                    let 目标宽 = (最宽文 + 36.0 + 150.0).clamp(520.0, 720.0);
                    if let Some(当前) = ctx.input(|i| i.viewport().inner_rect) {
                        ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(
                            egui::vec2(目标宽, 当前.height()),
                        ));
                    }
                }

                // ── 窗口高度**自适应内容**（用户 2026-10-19）──
                // 画完才知道内容多高；差 4px 以上才调，免得每帧抖。
                let 内容高 = 内容.response.rect.height();
                if let Some(当前) = ctx.input(|i| i.viewport().inner_rect) {
                    let 目标 = 内容高.max(120.0);
                    if (当前.height() - 目标).abs() > 4.0 {
                        ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(
                            egui::vec2(当前.width(), 目标),
                        ));
                    }
                }

                if !g.要开 {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            },
        );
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

    /// 开始页（抄 PR 首页）：左栏项目导航 + 中间欢迎语 / 最近使用。
    fn 绘制开始页(&mut self, ui: &mut egui::Ui) {
        let 蓝 = egui::Color32::from_rgb(0x2D, 0x8C, 0xFF);
        let 弱 = ui.visuals().weak_text_color();
        let 强 = ui.visuals().strong_text_color();
        // 左栏：项目操作 + 工作区列表 + 当前工作区的存档
        egui::Panel::left("开始_左栏")
            .exact_size(220.0)
            .resizable(false)
            // 用户定（2026-10-19）：左栏与主区之间的分割**不用线**，改用 40px #232323 色带
            .show_separator_line(false)
            // 开始页**统一底色 #1E1E1E**（用户定；默认面板色是 #232323，会跟色带撞色）
            .frame(
                egui::Frame::NONE
                    .fill(crate::theme::页底(self.dark))
                    .inner_margin(egui::Margin::symmetric(10, 8)),
            )
            .show(ui, |ui| {
                let 全部 = self.存档列表.clone();
                ui.add_space(18.0);
                ui.spacing_mut().button_padding = egui::vec2(14.0, 9.0);
                // 用户定：按钮宽度**由文本决定**、靠左（不撑满 —— 撑满太长）
                if ui
                    .add(
                        egui::Button::new(
                            egui::RichText::new("新建项目")
                                .color(egui::Color32::WHITE)
                                .size(13.0),
                        )
                        .fill(蓝)
                        .corner_radius(egui::CornerRadius::same(17)),
                    )
                    .clicked()
                {
                    self.新建项目();
                }
                ui.add_space(6.0);
                // 用户定：**透明的 padding** —— 用透明填充而不是 `frame(false)`，
                // 这样内边距与「新建项目」一致，两行文字左边缘对齐（frame(false)
                // 会把 padding 一起丢掉，文字就贴到最左了）。
                if ui
                    .add(
                        egui::Button::new(egui::RichText::new("打开项目").size(13.0))
                            .fill(egui::Color32::TRANSPARENT)
                            // 边框也必须去掉：`fill(透明)` 只去掉底，描边还在（会变成
                            // 一个"空心胶囊"，用户要的是纯文字 + 同样的内边距）
                            .stroke(egui::Stroke::NONE)
                            .corner_radius(egui::CornerRadius::same(17)),
                    )
                    .clicked()
                {
                    // TODO(占位)：外部存档读取 —— 用户定「先不开发，仅占位」
                }
                ui.add_space(12.0);
                crate::theme::内部分隔线(ui);
                ui.add_space(8.0);

                // ── 工作区列表 ──
                // 主页 = 空工作区；索引里出现过的非空工作区都列出来。
                // **没有工作区归属的存档一律算主页**（用户定）。
                let mut 工作区们: Vec<String> = vec![String::new()];
                for e in &全部 {
                    if !e.工作区.is_empty() && !工作区们.iter().any(|w| w == &e.工作区) {
                        工作区们.push(e.工作区.clone());
                    }
                }
                ui.spacing_mut().button_padding = egui::vec2(8.0, 6.0);
                for ws in 工作区们 {
                    let 显示 = if ws.is_empty() {
                        "主页".to_string()
                    } else {
                        ws.clone()
                    };
                    let 选 = self.当前工作区 == ws;
                    // 文字**靠左**、不要边框 —— add_sized/Button 都会把文字居中，
                    // 所以这一行手绘：整行可点 + 文字左对齐 + 焦点环同「面板焦点」。
                    let (行, 回) = ui.allocate_exact_size(
                        egui::vec2(ui.available_width(), 28.0),
                        egui::Sense::click(),
                    );
                    if 回.hovered() {
                        ui.painter().rect_filled(
                            行,
                            4.0,
                            ui.visuals().widgets.hovered.bg_fill,
                        );
                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                    if 选 {
                        // 工作区「焦点」= 当前选择的工作区，**用背景色体现，不要边框**
                        //（用户 2026-10-19 定；底色比 #1E1E1E 深一档，选中一眼可见）
                        ui.painter().rect_filled(
                            行,
                            4.0,
                            if self.dark {
                                egui::Color32::from_rgb(0x2E, 0x2E, 0x2E)
                            } else {
                                egui::Color32::from_rgb(0xE2, 0xE2, 0xE2)
                            },
                        );
                    }
                    ui.painter().text(
                        egui::pos2(行.left() + 9.0, 行.center().y),
                        egui::Align2::LEFT_CENTER,
                        &显示,
                        egui::FontId::proportional(13.0),
                        ui.visuals().text_color(),
                    );
                    if 回.clicked() {
                        self.当前工作区 = ws.clone();
                    }
                    // 当前工作区下的存档（缩进一格；主页收留所有无归属存档）
                    if 选 {
                        let mut 清单: Vec<(String, u64)> = 全部
                            .iter()
                            .filter(|e| e.工作区 == ws)
                            .map(|e| (e.名.clone(), e.最后操作))
                            .collect();
                        清单.sort_by(|a, b| b.1.cmp(&a.1));
                        for (名, 时) in 清单 {
                            // 整行可点 + 悬停变色（2026-10-20）
                            let (回, r) = crate::theme::列表行(ui, 26.0);
                            {
                                let p = ui.painter();
                                p.text(
                                    egui::pos2(r.left() + 16.0, r.center().y),
                                    egui::Align2::LEFT_CENTER,
                                    &名,
                                    egui::FontId::proportional(12.0),
                                    ui.visuals().text_color(),
                                );
                                p.text(
                                    egui::pos2(r.right() - 8.0, r.center().y),
                                    egui::Align2::RIGHT_CENTER,
                                    相对时间(时),
                                    egui::FontId::proportional(10.0),
                                    弱,
                                );
                            }
                            ui.add_space(6.0); // 子项之间的呼吸感
                            if 回.clicked() {
                                self.打开存档(&名);
                            }
                        }
                    }
                }

                // 底部：新建工作区（PR 的「新建团队项目」位）
                ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| {
                    ui.add_space(10.0);
                    if ui
                        .add_sized(
                            [ui.available_width(), 30.0],
                            egui::Button::new(egui::RichText::new(T::开始_新建工作区).size(12.0))
                                .frame(false),
                        )
                        .clicked()
                    {
                        // TODO(工作区)：新建工作区（先占位，索引已留 `工作区` 字段）
                    }
                });
            });
        // 40px 分隔带：#232323（用户 2026-10-19 定：两个面板之间直接一条色带，不要线）
        // ⚠️ 用 `Frame` 填色而不是 `painter().rect_filled(clip_rect())` ——
        //    panel 的 `clip_rect` 是**整块剩余屏幕**，那么画会把中央区一起糊掉。
        egui::Panel::left("开始_分隔带")
            .exact_size(40.0)
            .resizable(false)
            .show_separator_line(false)
            // 用户定（2026-10-19 晚）：色带也用 **#1E1E1E** —— 开始页整页统一底色，
            // 这 40px 就是纯留白（不再是一条"深色分隔条"）
            .frame(
                egui::Frame::NONE
                    .fill(crate::theme::页底(self.dark)),
            )
            .show(ui, |_ui| {});
        // 中央区底色比面板深一档（PR_底 #1E1E1E）—— 左侧 40px #232323 色带才看得出来
        egui::CentralPanel::default_margins()
            .frame(
                egui::Frame::NONE
                    .fill(crate::theme::页底(self.dark))
                    .inner_margin(egui::Margin::symmetric(20, 0)),
            )
            .show(ui, |ui| {
            ui.add_space(108.0);
            ui.vertical_centered(|ui| {
                // 用户定（2026-10-19 晚）：**欢迎语这一带上下要高一点**（不是字号变大）
                // —— 字号保持 24，靠上下留白把这一块撑高
                ui.label(egui::RichText::new(T::开始_欢迎).size(24.0).color(强));
            });
            ui.add_space(96.0);
            ui.horizontal(|ui| {
                // 用户定（2026-10-19 三改）：标题**小一点** 19 → 16
                ui.label(egui::RichText::new(T::开始_最近使用).size(16.0).strong());
                // 用户定（2026-10-19 三改）：这里原来有个「最后操作 ↓」（和表头那列
                // 重名，两个"最后操作"看着莫名其妙）—— **先隐藏**，位置留给搜索框。
                // 标题右侧先空着；TODO(搜索)：在这里放一个搜索框
                // （`ui.with_layout(right_to_left, |ui| ui.add(TextEdit::singleline(...)))`）
            });
            // 用户定（2026-10-19）：标题下面**不放白线**
            ui.add_space(8.0);
            // 表头
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new(T::开始_列_名称).size(12.0).color(弱));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    // 用户定（2026-10-19 三改）：**删除帧 / 帧数两列先去掉**
                    ui.label(egui::RichText::new(T::开始_列_最后操作).size(12.0).color(弱));
                });
            });
            // 用户定：**表头（类型栏）下面也给一条分隔线**
            ui.add_space(4.0);
            crate::theme::内部分隔线(ui);
            ui.add_space(4.0);
            if self.存档列表.is_empty() {
                ui.add_space(24.0);
                ui.vertical_centered(|ui| {
                    ui.label(egui::RichText::new(T::开始_空_没有存档).size(12.0).color(弱));
                });
            } else {
                let mut 行: Vec<crate::save::索引条> = self
                    .存档列表
                    .iter()
                    .filter(|e| e.工作区 == self.当前工作区)
                    .cloned()
                    .collect();
                行.sort_by(|a, b| b.最后操作.cmp(&a.最后操作));
                for e in 行 {
                    // 行高 68；**整行可点 + 悬停变色**（2026-10-20 修：
                    // 原来用 `ui.label`，压根点不动）
                    let (回, r) = crate::theme::列表行(ui, 68.0);
                    {
                        let p = ui.painter();
                        p.text(
                            egui::pos2(r.left() + 8.0, r.center().y),
                            egui::Align2::LEFT_CENTER,
                            &e.名,
                            egui::FontId::proportional(14.0),
                            ui.visuals().text_color(),
                        );
                        p.text(
                            egui::pos2(r.right() - 8.0, r.center().y),
                            egui::Align2::RIGHT_CENTER,
                            相对时间(e.最后操作),
                            egui::FontId::proportional(11.0),
                            弱,
                        );
                    }
                    // 每行底部分隔细线
                    crate::theme::内部分隔线(ui);
                    if 回.clicked() {
                        self.打开存档(&e.名);
                    }
                }
            }
        });
    }

    /// 导出页（PR 式）：左「目标」/ 中「设置」（折叠组）/ 右「预览 + 信息」/ 底部决定条。
    ///
    /// 设置项本身**不在这里写**：它们是 `导出设置_视频/_音频/_复用器/_常规` 四个方法
    /// （2026-10-19 从编辑页「参数」组 3 整块搬来），这里只负责分组与摆位。
    fn 绘制导出页(&mut self, ui: &mut egui::Ui) {
        // 调试口：`ZT_ZOOM=1..3` 在知道帧数后套一次预设缩放（自动化截图用）
        if std::env::var("ZT_ZOOM").is_ok() && self.视止 == 0 {
            let 帧数 = self.analysis.as_ref().map(|a| a.frames).unwrap_or(0);
            let 档 = std::env::var("ZT_ZOOM")
                .ok()
                .and_then(|v| v.parse::<usize>().ok())
                .unwrap_or(0);
            self.设缩放档(档.min(3), 帧数);
        }
        let 弱 = ui.visuals().weak_text_color();
        let 蓝 = egui::Color32::from_rgb(0x2D, 0x8C, 0xFF);

        // ── 底部决定面板（**固定高，不可拖** —— 用户定 2026-10-19：
        //    就是一个放进度 + 导出/取消的条，拖高度没有意义）
        egui::Panel::bottom("导出_底条")
            .resizable(false)
            .exact_size(56.0)
            .show_separator_line(true)
            .show(ui, |ui| {
                let (阶段, 进度) = {
                    let g = self.shared.lock().unwrap_or_else(|e| e.into_inner());
                    (g.stage.clone(), g.progress)
                };
                ui.horizontal_centered(|ui| {
                    if self.exporting {
                        ui.add(
                            egui::ProgressBar::new(进度.clamp(0.0, 1.0))
                                .desired_width(240.0)
                                .show_percentage(),
                        );
                        ui.label(egui::RichText::new(阶段).size(12.0).color(弱));
                    } else if let Some(报) = self.export_report.clone() {
                        ui.label(egui::RichText::new(报).size(12.0).color(弱));
                    } else {
                        ui.label(
                            egui::RichText::new(T::导出_底条_提示)
                                .size(12.0)
                                .color(弱),
                        );
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.add_space(12.0);
                        ui.spacing_mut().button_padding = egui::vec2(20.0, 8.0);
                        let 可用 = self.analysis.is_some() && !self.exporting;
                        let 按 = egui::Button::new(
                            egui::RichText::new("导出")
                                .color(egui::Color32::WHITE)
                                .size(13.0),
                        )
                        .fill(if 可用 { 蓝 } else { egui::Color32::from_gray(70) })
                        .corner_radius(egui::CornerRadius::same(16));
                        if ui
                            .add_enabled(可用, 按)
                            .on_hover_text(T::参数_导出按钮_提示)
                            .clicked()
                        {
                            self.开始导出();
                        }
                        if self.exporting && ui.button(T::参数_取消导出).clicked() {
                            self.export_cancel
                                .store(true, std::sync::atomic::Ordering::Relaxed);
                        }
                    });
                });
            });

        // ── 左：目标 ──
        egui::Panel::left("导出_目标")
            .exact_size(200.0)
            .resizable(false)
            .show(ui, |ui| {
                ui.add_space(12.0);
                ui.label(egui::RichText::new(T::导出_目标).size(13.0).strong());
                ui.add_space(8.0);
                // 媒体文件（当前唯一可用目标；选中用背景色）
                let (行, _) = ui.allocate_exact_size(
                    egui::vec2(ui.available_width(), 30.0),
                    egui::Sense::hover(),
                );
                ui.painter()
                    .rect_filled(行, 4.0, egui::Color32::from_rgb(0x2E, 0x2E, 0x2E));
                ui.painter().text(
                    egui::pos2(行.left() + 10.0, 行.center().y),
                    egui::Align2::LEFT_CENTER,
                    T::导出_媒体文件,
                    egui::FontId::proportional(13.0),
                    ui.visuals().text_color(),
                );
                ui.add_space(10.0);
                ui.label(egui::RichText::new(T::导出_发布).size(12.0).color(弱));
                ui.label(egui::RichText::new(T::导出_云).size(12.0).color(弱));
                ui.add_space(6.0);
                ui.label(
                    egui::RichText::new(T::导出_计划中)
                        .size(11.0)
                        .color(弱),
                );
            });

        // ── 中：设置（PR 式折叠组）──
        egui::Panel::left("导出_设置")
            .exact_size(380.0)
            .resizable(false)
            .show(ui, |ui| {
                ui.add_space(10.0);
                ui.label(egui::RichText::new(T::导出_设置).size(13.0).strong());
                ui.add_space(6.0);
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        // 常规：**最上面、不是折叠组**（用户定 2026-10-19：像 PR 那样）
                        self.导出设置_常规(ui);
                        // 用户定 2026-10-19：常规下面**不要白线**，留点空就够
                        ui.add_space(8.0);
                        self.导出设置组(ui, 0, T::导出_组_视频);
                        self.导出设置组(ui, 1, T::导出_组_音频);
                        // 性能组在音频下面（用户定 2026-10-19）
                        self.导出设置组(ui, 2, T::导出_组_性能);
                        self.导出设置组(ui, 3, T::导出_组_复用器);
                    });
            });

        // 信息面板的分隔线：用 panel **自带**的那条（位置才不会偏 —— 之前自己
        // 在内容顶部画 hline，会被 panel 的 inner margin 顶下去，看着像"错位的线"）。
        // 颜色单独压到 alpha 90（用户认为原来太白）。
        let 原线 = ui.visuals().widgets.noninteractive.bg_stroke;
        // 用户定 2026-10-19：预览 / 信息之间的分割线要**黑色**（深色"缝"，不是白线）
        // 又反馈"比别的分割线细" —— 直接对齐工作页的面板缝口径
        // （`theme::分割条粗细`），这样"是不是同一个面板"的观感就一致了。
        ui.visuals_mut().widgets.noninteractive.bg_stroke = egui::Stroke::new(
            crate::theme::分割条粗细,
            crate::theme::PR_分割条,
        );

        // ── 右下：信息（**独立面板**，2026-10-19 用户定：不和预览合并）──
        //
        // 用户指出「信息面板太高、有空间浪费，为什么和预览合并了」——
        // PR 里「信息」是预览下方**自己的一条**，高度由内容定，不跟预览抢空间。
        // 这里做成可拖的底部面板（默认只够两行），预览那侧因此能吃满剩余高度。
        let 信息 = egui::Panel::bottom("导出_信息")
            .resizable(true)
            .default_size(self.信息面板高)
            .min_size(56.0)
            .max_size(420.0)
            .show_separator_line(true)
            .show(ui, |ui| {
                // 上下都留白（用户：信息面板内上下大一点）
                ui.add_space(16.0);
                let (帧数, fps) = match self.analysis.as_ref() {
                    Some(a) => (a.frames, a.fps),
                    None => (0, 30.0),
                };
                let (范围起, 范围止) = self.生效范围(帧数);
                let 范围保留: usize = match self.analysis.as_ref() {
                    Some(a) => engine::export::保留区间(&a.states, a.frames)
                        .iter()
                        .map(|(s, e)| {
                            let s = (*s).max(范围起);
                            let e = (*e).min(范围止);
                            e.saturating_sub(s)
                        })
                        .sum(),
                    None => 0,
                };
                let 弱 = ui.visuals().weak_text_color();

                let 栏宽 = ((ui.available_width() - 28.0) * 0.5).max(160.0);
                let 行 = |ui: &mut egui::Ui, 名: &str, 值: &str| {
                    ui.horizontal_top(|ui| {
                        // 明细**缩进**，和顶格的「来源 / 输出」标题明显错开
                        // （用户定 2026-10-19）
                        ui.add_space(22.0);
                        ui.label(
                            egui::RichText::new(format!("{名}:"))
                                .size(12.0)
                                .color(弱),
                        );
                        // 值放进**限宽**容器：horizontal 里 `Label::wrap()` 拿不到宽度
                        let 剩 = ui.available_width().max(60.0);
                        ui.allocate_ui_with_layout(
                            egui::vec2(剩, 0.0),
                            egui::Layout::top_down(egui::Align::LEFT),
                            |ui| {
                                ui.add(
                                    egui::Label::new(egui::RichText::new(值).size(12.0))
                                        .wrap(),
                                );
                            },
                        );
                    });
                    ui.add_space(3.0);
                };
                let 源名 = self
                    .video
                    .as_deref()
                    .map(|v| {
                        std::path::Path::new(v)
                            .file_name()
                            .map(|s| s.to_string_lossy().to_string())
                            .unwrap_or_else(|| v.to_string())
                    })
                    .unwrap_or_else(|| "—".to_string());
                let 容器名 = engine::export::容器表
                    .get(self.container)
                    .map(|c| c.名称)
                    .unwrap_or("—");
                let 格式名 = engine::export::编码格式表
                    .get(self.编码格式)
                    .map(|f| f.取名称())
                    .unwrap_or("—");
                let 硬件名 = engine::export::导出硬件表
                    .get(self.导出硬件)
                    .map(|h| h.取短名())
                    .unwrap_or("—");

                ui.horizontal_top(|ui| {
                    // 左：来源
                    ui.allocate_ui_with_layout(
                        egui::vec2(栏宽, ui.available_height()),
                        egui::Layout::top_down(egui::Align::LEFT),
                        |ui| {
                            ui.set_width(栏宽);
                            ui.horizontal(|ui| {
                                ui.label(egui::RichText::new(T::导出_信息_来源).size(13.5).strong());
                                ui.label(egui::RichText::new(&源名).size(12.0));
                            });
                            ui.add_space(5.0);
                            let 视频行 = match self.源信息.as_ref() {
                                Some(v) => {
                                    let 编码 = v.编码.clone().unwrap_or_else(|| "—".into());
                                    let 尺寸 = if v.宽 > 0 && v.高 > 0 {
                                        format!("{}×{}", v.宽, v.高)
                                    } else {
                                        "—".into()
                                    };
                                    let 码率 = v
                                        .码率_kbps
                                        .map(|k| format!(" | {:.1} Mbps", k as f32 / 1000.0))
                                        .unwrap_or_default();
                                    format!("{编码} | {尺寸} | {:.2} fps{码率}", fps)
                                }
                                None => "—".to_string(),
                            };
                            行(ui, T::导出_信息_视频, &视频行);
                            let 音频行 = if !self.keep_audio {
                                T::导出_音频_不导出.to_string()
                            } else if self.音频完整导出 {
                                T::导出_音频_完整.to_string()
                            } else {
                                T::导出_音频_跟随.to_string()
                            };
                            行(ui, T::导出_信息_音频, &音频行);
                        },
                    );
                    ui.add_space(28.0);
                    // 右：输出
                    ui.allocate_ui_with_layout(
                        egui::vec2(栏宽, ui.available_height()),
                        egui::Layout::top_down(egui::Align::LEFT),
                        |ui| {
                            ui.set_width(栏宽);
                            ui.label(egui::RichText::new(T::导出_信息_输出).size(13.5).strong());
                            ui.add_space(5.0);
                            // 只留"编码 · 尺寸 · 容器 · 硬件"——范围/fps 上面都有了，
                            // 堆太多会撑成两行（用户嫌信息面板高）
                            let 输出视频 = format!(
                                "{格式名} | {} | {容器名} | {硬件名}",
                                self.源信息
                                    .as_ref()
                                    .map(|v| if v.宽 > 0 {
                                        format!("{}×{}", v.宽, v.高)
                                    } else {
                                        "—".to_string()
                                    })
                                    .unwrap_or_else(|| "—".to_string()),
                            );
                            行(ui, T::导出_信息_视频, &输出视频);
                            let 输出音频 = if !self.keep_audio {
                                T::导出_音频_无.to_string()
                            } else {
                                engine::export::音频格式表
                                    .get(self.音频导出格式)
                                    .map(|f| f.名称.to_string())
                                    .unwrap_or_else(|| T::导出_音频_跟随格式.into())
                            };
                            行(ui, "音频", &输出音频);
                            行(
                                ui,
                                T::导出_信息_帧数,
                                &format!(
                                    "{范围保留} 帧（删 {}）",
                                    (范围止 - 范围起).saturating_sub(范围保留)
                                ),
                            );
                        },
                    );
                });
                ui.add_space(16.0);
            });
        // 把拖出来的高度**记回来** —— 不读回的话下一帧又按默认起算 = 拖不动
        self.信息面板高 = 信息.response.rect.height().clamp(56.0, 420.0);
        ui.visuals_mut().widgets.noninteractive.bg_stroke = 原线;

        // ── 右：预览 + 时间轴 + 信息 ──
        egui::CentralPanel::default_margins().show(ui, |ui| {
            let (帧数, fps) = match self.analysis.as_ref() {
                Some(a) => (a.frames, a.fps),
                None => (0, 30.0),
            };
            let (范围起, 范围止) = self.生效范围(帧数);

            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new(T::导出_预览).size(13.0).strong());
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(
                        egui::RichText::new(format!(
                            "{} · {} 帧 · {}",
                            if self.导出范围 == 0 { T::导出_整个源 } else { T::导出_自定义 },
                            范围止 - 范围起,
                            生成时间码(范围止 - 范围起, fps)
                        ))
                        .size(11.0)
                        .color(弱),
                    );
                });
            });
            ui.add_space(6.0);
            // 范围内会留下的帧数（= 保留区间与 [入点,出点) 的交）——
            // 一次算好，别在下面每帧 clone states
            let 范围保留: usize = match self.analysis.as_ref() {
                Some(a) => engine::export::保留区间(&a.states, a.frames)
                    .iter()
                    .map(|(s, e)| {
                        let s = (*s).max(范围起);
                        let e = (*e).min(范围止);
                        e.saturating_sub(s)
                    })
                    .sum(),
                None => 0,
            };

            // 预览画面（**彩色**：暗示导出的是正常视频）
            // 预览吃掉剩余高度（下面：时间码行 + 范围条 30 + 工具行 26 + 间距）
            let 高 = (ui.available_height() - 122.0).max(120.0);
            let (rect, _) = ui.allocate_exact_size(
                egui::vec2(ui.available_width(), 高),
                egui::Sense::hover(),
            );
            let mut 有帧 = false;
            if let Some(f) = self.live.clone() {
                if self.tex_ver != Some(f.seq) {
                    let img = egui::ColorImage::from_rgb([f.w, f.h], &f.rgb);
                    self.tex =
                        Some(ui.ctx().load_texture("preview", img, egui::TextureOptions::NEAREST));
                    self.tex_ver = Some(f.seq);
                }
                有帧 = true;
            }
            let p = ui.painter_at(rect);
            let mut 图区 = egui::Rect::NOTHING;
            // 宽高比取**实际帧**的（预览 640×360 / 抽样帧 400×225，都按帧自己算）
            let ar = self
                .live
                .as_ref()
                .map(|f| f.w as f32 / f.h.max(1) as f32)
                .unwrap_or(16.0 / 9.0);
            if 有帧 {
                if let Some(t) = &self.tex {
                    // ×0.93：左右留白**减少一半**（用户 2026-10-19 二次调）
                    let w = (rect.width().min(rect.height() * ar) * 0.93).max(1.0);
                    let r = egui::Rect::from_center_size(rect.center(), egui::vec2(w, w / ar));
                    图区 = r;
                    p.image(
                        t.id(),
                        r,
                        egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                        egui::Color32::WHITE,
                    );
                }
            } else {
                p.rect_filled(rect, 4.0, egui::Color32::from_black_alpha(80));
                p.text(
                    rect.center(),
                    egui::Align2::CENTER_CENTER,
                    if self.analysis.is_none() {
                        T::导出_空_先打开
                    } else {
                        T::导出_空_取帧
                    },
                    egui::FontId::proportional(12.0),
                    弱,
                );
            }

            // 时间码（**放在画面下方**，不压在帧上 —— 用户定 2026-10-19：
            // 数字不进画面就不用加暗背景，画面也干净）
            if 帧数 > 0 {
                ui.add_space(3.0);
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new(生成时间码(self.cur.min(帧数), fps))
                            .size(13.0)
                            .strong()
                            .color(egui::Color32::from_rgb(0x4D, 0xA6, 0xFF)),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(
                            egui::RichText::new(生成时间码(帧数, fps))
                                .size(13.0)
                                .strong()
                                .color(egui::Color32::WHITE),
                        );
                    });
                });
            }

            // ── 时间轴：**内容区（按视窗缩放）+ 深色滚动条** ──
            //
            // 用户定（2026-10-19 三改）：
            // · 缩放要**真的生效** → 刻度/括号/指针都按「视窗」映射，缩放就放大
            // · 滚动条要能操作、要**深色**（一眼看出"这里能滚"）
            // · 括号和指针只在轨道**上方**，不穿过滚动条
            ui.add_space(12.0);
            let (条, 条回) = ui.allocate_exact_size(
                egui::vec2(ui.available_width(), 48.0),
                egui::Sense::click_and_drag(),
            );
            // 内容轨（上半，映射视窗）
            let 轨 = egui::Rect::from_min_max(
                egui::pos2(条.left() + 12.0, 条.top() + 28.0),
                egui::pos2(条.right() - 12.0, 条.top() + 34.0),
            );
            // 滚动条（贴底，映射整片）
            let 滚轨 = egui::Rect::from_min_max(
                egui::pos2(条.left() + 12.0, 条.top() + 39.0),
                egui::pos2(条.right() - 12.0, 条.top() + 44.0),
            );
            let 轨宽 = 轨.width().max(1.0);
            let 滚瓦 = 滚轨.width().max(1.0);
            let (视起, 视止) = self.时间轴视窗(帧数);
            let 窗长 = 视止.saturating_sub(视起).max(1) as f32;
            let 全片 = 帧数.max(1) as f32;
            // 内容坐标：视窗 → 整条
            let 帧位 = |k: usize| {
                轨.left() + 轨宽 * ((k as f32 - 视起 as f32) / 窗长).clamp(0.0, 1.0)
            };
            let 位帧 = |px: f32| {
                (视起 as f32 + ((px - 轨.left()) / 轨宽).clamp(0.0, 1.0) * 窗长) as usize
            };
            // 滚动条坐标：整片 → 整条
            let 滚位 = |k: usize| 滚轨.left() + 滚瓦 * ((k as f32 / 全片).clamp(0.0, 1.0));
            let 滚反 = |px: f32| ((px - 滚轨.left()) / 滚瓦).clamp(0.0, 1.0) * 全片;
            let 滑左 = 滚位(视起);
            let 滑右 = 滚位(视止);
            let 蓝 = egui::Color32::from_rgb(0x2D, 0x8C, 0xFF);
            let 蓝亮 = egui::Color32::from_rgb(0x7C, 0xBE, 0xFF);
            let 白 = egui::Color32::from_rgb(0xF0, 0xF0, 0xF0);

            let 指 = 条回.hover_pos().or_else(|| 条回.interact_pointer_pos());
            let 在滚动区 = 指.map(|p| p.y >= 条.top() + 36.0).unwrap_or(false);
            let 近 = |x: f32, r: f32| 指.map(|p| (p.x - x).abs() <= r).unwrap_or(false);
            let 近滑左 = 在滚动区 && 近(滑左, 9.0);
            let 近滑右 = 在滚动区 && 近(滑右, 9.0);
            let 近入 = !在滚动区 && 近(帧位(范围起), 7.0);
            let 近出 = !在滚动区 && 近(帧位(范围止), 7.0);

            if 帧数 > 0 {
                if 条回.drag_started() {
                    if let Some(pos) = 条回.interact_pointer_pos() {
                        self.导出拖拽 = if pos.y >= 条.top() + 36.0 {
                            // 下半 = 滚动条：拖两端=缩放，拖中间=滚动
                            if (pos.x - 滑左).abs() <= 9.0 {
                                4
                            } else if (pos.x - 滑右).abs() <= 9.0 {
                                5
                            } else {
                                6
                            }
                        } else if (pos.x - 帧位(范围起)).abs() <= 7.0 {
                            1
                        } else if (pos.x - 帧位(范围止)).abs() <= 7.0 {
                            2
                        } else {
                            3
                        };
                    }
                }
                if 条回.dragged() {
                    if let Some(pos) = 条回.interact_pointer_pos() {
                        let 最少 = 8.min(帧数);
                        match self.导出拖拽 {
                            // 括号：入点/出点（隐式切「自定义」）
                            1 => {
                                let k = 位帧(pos.x);
                                self.入点 = k.min(范围止.saturating_sub(1));
                                self.出点 = 范围止;
                                self.导出范围 = 1;
                            }
                            2 => {
                                let k = 位帧(pos.x);
                                self.出点 = k.max(范围起 + 1).min(帧数);
                                self.入点 = 范围起;
                                self.导出范围 = 1;
                            }
                            // 滚动条左把手 = 缩放（改视窗起点）
                            4 => {
                                let k = (滚反(pos.x) as usize)
                                    .min(视止.saturating_sub(最少));
                                self.视起 = k;
                                self.视止 = 视止;
                                self.导出缩放 = 4;
                            }
                            // 右把手
                            5 => {
                                let k = (滚反(pos.x) as usize)
                                    .max(视起 + 最少)
                                    .min(帧数);
                                self.视止 = k;
                                self.视起 = 视起;
                                self.导出缩放 = 4;
                            }
                            // 拖滑块中间 = 滚动（长度不变，中心跟手）
                            6 => {
                                let 长 = (视止 - 视起).max(最少);
                                let 心 = 滚反(pos.x) as usize;
                                let a = 心.saturating_sub(长 / 2).min(帧数.saturating_sub(长));
                                self.视起 = a;
                                self.视止 = a + 长;
                                self.导出缩放 = 4;
                            }
                            _ => self.cur = 位帧(pos.x).min(帧数 - 1),
                        }
                    }
                }
                if 条回.drag_stopped() {
                    self.导出拖拽 = 0;
                }
                if 条回.clicked() && !近滑左 && !近滑右 && !在滚动区 {
                    if let Some(pos) = 条回.interact_pointer_pos() {
                        self.cur = 位帧(pos.x).min(帧数 - 1);
                    }
                }
                if 近入 || 近出 || 近滑左 || 近滑右 || 在滚动区 {
                    ui.output_mut(|o| o.cursor_icon = egui::CursorIcon::ResizeHorizontal);
                }
            }

            let pp = ui.painter_at(条);
            // 内容轨
            pp.rect_filled(轨, 2.0, egui::Color32::from_rgb(0x26, 0x26, 0x26));
            // 刻度（映射视窗 —— 缩放后密度会变，肉眼能看出"真的缩放了"）
            {
                let 格 = (轨宽 / 9.0).floor().max(4.0) as usize;
                let 刻色 = egui::Color32::from_rgb(0x50, 0x50, 0x50);
                for i in 0..=格 {
                    let x = 轨.left() + 轨宽 * i as f32 / 格 as f32;
                    let 长 = if i % 5 == 0 { 9.0 } else { 4.5 };
                    pp.line_segment(
                        [
                            egui::pos2(x, 轨.top() - 2.0 - 长),
                            egui::pos2(x, 轨.top() - 2.0),
                        ],
                        egui::Stroke::new(1.0, 刻色),
                    );
                }
            }
            if 帧数 > 0 {
                // 入点 / 出点：蓝色括号（**只在轨道上方**）
                for (k, 亮, 是入点) in [
                    (范围起, 近入, true),
                    (范围止, 近出, false),
                ] {
                    // 在视窗外的不画（贴边会让人以为"范围就是满屏"）；位置改到
                    // 下面滚动条上的小蓝点去提示
                    if k < 视起 || k > 视止 {
                        continue;
                    }
                    let cx = 帧位(k);
                    let c = if 亮 { 蓝亮 } else { 蓝 };
                    pp.rect_filled(
                        egui::Rect::from_min_max(
                            egui::pos2(cx - 2.0, 轨.top() - 18.0),
                            egui::pos2(cx + 2.0, 轨.top() - 2.0),
                        ),
                        1.0,
                        c,
                    );
                    let 向 = if 是入点 { 1.0 } else { -1.0 };
                    let x0 = if 向 > 0.0 { cx } else { cx - 8.0 };
                    for y in [轨.top() - 19.0, 轨.top() - 4.0] {
                        pp.rect_filled(
                            egui::Rect::from_min_max(
                                egui::pos2(x0, y),
                                egui::pos2(x0 + 8.0, y + 2.0),
                            ),
                            0.5,
                            c,
                        );
                    }
                }
                // 播放头：**不强制画在时间轴上** —— 视窗内才画指针，视窗外跟括号
                // 一样只在滚动条上留个白点（用户定 2026-10-19）
                let 头 = 帧位(self.cur.min(帧数 - 1));
                let 指针在窗内 = self.cur >= 视起 && self.cur <= 视止;
                if 指针在窗内 {
                pp.line_segment(
                    [
                        egui::pos2(头, 轨.top() - 22.0),
                        egui::pos2(头, 轨.top() - 2.0),
                    ],
                    egui::Stroke::new(1.2, 白),
                );
                pp.add(egui::Shape::convex_polygon(
                    vec![
                        egui::pos2(头 - 4.0, 轨.top() - 26.0),
                        egui::pos2(头 + 4.0, 轨.top() - 26.0),
                        egui::pos2(头, 轨.top() - 21.0),
                    ],
                    白,
                    egui::Stroke::NONE,
                ));
                }

                // ── 滚动条：轴 #303030（用户指定）/ 视窗滑块更亮 / 两端圆把手 ──
                pp.rect_filled(滚轨, 2.0, egui::Color32::from_rgb(0x30, 0x30, 0x30));
                // 视窗之外压暗一点（"没在看的那一段"）
                let 外暗 = egui::Color32::from_rgb(0x1E, 0x1E, 0x1E);
                if 滑左 > 滚轨.left() + 0.5 {
                    pp.rect_filled(
                        egui::Rect::from_min_max(
                            滚轨.left_top(),
                            egui::pos2(滑左, 滚轨.bottom()),
                        ),
                        2.0,
                        外暗,
                    );
                }
                if 滑右 < 滚轨.right() - 0.5 {
                    pp.rect_filled(
                        egui::Rect::from_min_max(
                            egui::pos2(滑右, 滚轨.top()),
                            滚轨.right_bottom(),
                        ),
                        2.0,
                        外暗,
                    );
                }
                // 滑块（= 当前视窗）
                pp.rect_filled(
                    egui::Rect::from_min_max(
                        egui::pos2(滑左, 滚轨.top()),
                        egui::pos2(滑右.max(滑左 + 2.0), 滚轨.bottom()),
                    ),
                    2.0,
                    egui::Color32::from_rgb(0x56, 0x56, 0x56),
                );
                // 指针在视窗外 → 滚动条上留个白点（和"括号→蓝点"同一套约定）
                if !指针在窗内 {
                    let x = 滚位(self.cur.min(帧数 - 1)).clamp(滚轨.left(), 滚轨.right());
                    pp.circle_filled(egui::pos2(x, 滚轨.center().y), 2.6, 白);
                }
                // 入点/出点：在滚动条上点两个蓝点（视窗外的也能看见在哪）
                for k in [范围起, 范围止] {
                    let x = 滚位(k).clamp(滚轨.left(), 滚轨.right());
                    pp.circle_filled(
                        egui::pos2(x, 滚轨.center().y),
                        2.6,
                        蓝,
                    );
                }
                // 两端把手（圆，可拖）
                for (cx, 亮) in [(滑左, 近滑左), (滑右, 近滑右)] {
                    pp.circle_filled(
                        egui::pos2(cx, 滚轨.center().y),
                        4.5,
                        egui::Color32::from_rgb(0x1E, 0x1E, 0x1E),
                    );
                    pp.circle_stroke(
                        egui::pos2(cx, 滚轨.center().y),
                        4.5,
                        egui::Stroke::new(
                            1.3,
                            if 亮 {
                                白
                            } else {
                                egui::Color32::from_rgb(0xA8, 0xA8, 0xA8)
                            },
                        ),
                    );
                }
            }

            // ── 工具行（照 PR：范围 ▾ · 播放控制 · 缩放 ▾）──
            //
            // 用户定 2026-10-19：**三栏等分** —— 左范围 / 中播放控制（真居中）/
            // 右缩放；标签与选择框之间留 8px（原来贴着）。
            let 小按钮 = |ui: &mut egui::Ui, 文: &str, 提示: &str| -> bool {
                ui.add_sized(
                    egui::vec2(26.0, 22.0),
                    egui::Button::new(egui::RichText::new(文).size(13.0)).frame(false),
                )
                .on_hover_text(提示)
                .clicked()
            };
            ui.horizontal(|ui| {
                ui.spacing_mut().interact_size.y = 28.0;
                let 暗底 = egui::Color32::from_rgb(0x1A, 0x1A, 0x1A);
                let 悬底 = egui::Color32::from_rgb(0x2C, 0x2C, 0x2C);
                ui.visuals_mut().widgets.inactive.bg_fill = 暗底;
                ui.visuals_mut().widgets.inactive.weak_bg_fill = 暗底;
                ui.visuals_mut().widgets.hovered.bg_fill = 悬底;
                ui.visuals_mut().widgets.hovered.weak_bg_fill = 悬底;
                ui.visuals_mut().widgets.active.bg_fill = 悬底;
                ui.visuals_mut().widgets.active.weak_bg_fill = 悬底;
                ui.style_mut().text_styles.insert(
                    egui::TextStyle::Button,
                    egui::FontId::proportional(13.0),
                );
                let 栏 = (ui.available_width() / 3.0).max(150.0);

                // 左栏：范围
                ui.allocate_ui_with_layout(
                    egui::vec2(栏, 30.0),
                    egui::Layout::left_to_right(egui::Align::Center),
                    |ui| {
                        ui.label(egui::RichText::new(T::导出_范围).size(12.0).color(弱));
                        ui.add_space(8.0);
                        egui::ComboBox::from_id_salt("导出_范围")
                            .selected_text(if self.导出范围 == 0 {
                                "整个源"
                            } else {
                                "自定义"
                            })
                            .width(112.0)
                            .show_ui(ui, |ui| {
                                if ui
                                    .selectable_label(self.导出范围 == 0, "整个源")
                                    .clicked()
                                {
                                    self.导出范围 = 0;
                                    self.selftest.mark("导出范围", "整个源");
                                }
                                if ui
                                    .selectable_label(self.导出范围 == 1, "自定义")
                                    .clicked()
                                {
                                    self.导出范围 = 1;
                                    self.selftest.mark("导出范围", "自定义");
                                }
                            });
                    },
                );

                // 中栏：播放控制 —— 栏内**水平+垂直都居中**
                // （用 left_to_right(Align::Center) 保证和左右两栏同一条垂直基线）
                ui.allocate_ui_with_layout(
                    egui::vec2(栏, 30.0),
                    egui::Layout::left_to_right(egui::Align::Center),
                    |ui| {
                        // 5 个按钮 × 26 + 4 个缝 × 2 = 138
                        ui.add_space(((栏 - 138.0) * 0.5).max(2.0));
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 2.0;
                            if 小按钮(ui, T::导出_钮_设入点, T::提示_设入点) {
                                self.入点 = self.cur.min(帧数.saturating_sub(1));
                                if self.出点 == 0 || self.出点 <= self.入点 {
                                    self.出点 = 帧数;
                                }
                                self.导出范围 = 1;
                            }
                            if 小按钮(ui, T::导出_钮_上一帧, T::提示_上一帧) {
                                self.cur = self.cur.saturating_sub(1);
                            }
                            if 小按钮(
                                ui,
                                if self.playing {
                                    T::导出_钮_暂停
                                } else {
                                    T::导出_钮_播放
                                },
                                T::提示_播放暂停,
                            ) {
                                let 播 = !self.playing;
                                self.设置播放(播);
                            }
                            if 小按钮(ui, T::导出_钮_下一帧, T::提示_下一帧) {
                                self.cur = (self.cur + 1).min(帧数.saturating_sub(1));
                            }
                            if 小按钮(ui, T::导出_钮_设出点, T::提示_设出点) {
                                self.出点 = (self.cur + 1).min(帧数);
                                if self.出点 <= self.入点 {
                                    self.入点 = self.出点.saturating_sub(1);
                                }
                                self.导出范围 = 1;
                            }
                        });
                    },
                );

                // 右栏：缩放（右对齐；标签在框左侧 → 用从右往左铺）
                let 档 = [
                    T::导出_缩放档[0],
                    T::导出_缩放档[1],
                    T::导出_缩放档[2],
                    T::导出_缩放档[3],
                    T::导出_缩放_自定义,
                ];
                let 倍 = if 视止 > 视起 {
                    帧数.max(1) as f32 / (视止 - 视起) as f32
                } else {
                    1.0
                };
                let 当前档 = if 倍 < 1.05 {
                    "缩放以适合"
                } else if (倍 - 2.0).abs() < 0.3 {
                    "2×"
                } else if (倍 - 4.0).abs() < 0.6 {
                    "4×"
                } else if (倍 - 8.0).abs() < 1.2 {
                    "8×"
                } else {
                    "自定义"
                };
                ui.allocate_ui_with_layout(
                    egui::vec2(栏, 30.0),
                    egui::Layout::right_to_left(egui::Align::Center),
                    |ui| {
                        egui::ComboBox::from_id_salt("导出_缩放")
                            .selected_text(当前档)
                            .width(112.0)
                            .show_ui(ui, |ui| {
                                // 前 4 个是预设；"自定义"只由拖把手进入，不给选
                                for (i, 名) in 档.iter().enumerate().take(4) {
                                    if ui.selectable_label(当前档 == *名, *名).clicked() {
                                        self.设缩放档(i, 帧数);
                                    }
                                }
                            });
                        ui.add_space(8.0);
                        ui.label(egui::RichText::new(T::导出_缩放).size(12.0).color(弱));
                    },
                );
            });

        });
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
    fn 判断有子窗(&self) -> bool {
        self.采集窗
            || self.show_components
            || self.show_picker
            || self.export_report.is_some()
            || self.show_about.iter().any(|&b| b)
            || self.新建窗
    }

    fn 绘制布局(&mut self, ui: &mut egui::Ui) {
        // 设备信息：**启动首帧**就记一次（诊断/复现问题时要看硬件）
        if !self.设备已记 && self.frames_drawn >= 1 {
            self.设备已记 = true;
            let 行 = crate::device::拼装设备信息行(crate::device::采集设备信息());
            码::静默记日志(码::设备信息, format!("{行}"));
        }

        // 颜色热更新（2026-10-20）：`依赖/颜色.ini` 改过就重载 + 重设主题。
        // 1 秒节流 —— 每帧 stat 一次文件不贵，但没必要。
        if self.上次查颜色.elapsed().as_secs_f32() > 1.0 {
            self.上次查颜色 = std::time::Instant::now();
            if crate::palette::变了() {
                crate::palette::重载配色();
                let c = ui.ctx().clone();
                crate::theme::应用(&c, self.dark);
                码::静默记日志(码::颜色热更新, "");
            }
        }

        // 不透明兜底底色（2026-10-19）：`clear_color` 已改成全透明
        // （给新建项目窗的原生亚克力让路），主窗口必须自己铺一层 ——
        // 否则窗口边缘那 1~2px 会露出桌面（老 bug：底边一条灰白横线）。
        // 兜底底色**交给 `页底()`** —— 它已经按"预混管线"处理好了三档：
        // `透明度.页底 = 0` 时返回透明（不画，露出 Acrylic）/ 中间值预混 / 255 实色。
        // 以前这里写死 `#1E1E1E`，所以把透明度调成 0 也看不到透明（被这层顶着）。
        // 底色**由面板自己渲染**（用户 2026-10-20：不需要中间磨砂层 ——
        // 那层只是给"不透明窗口"垫底用的，现在面板 `panel_fill` / `页底()`
        // 已经自己铺满；这里只留一层极简纯色兜边，防止 1~2px 边缘露黑）。
        ui.painter()
            .rect_filled(ui.max_rect(), 0.0, crate::theme::背景(self.dark));
        let ctx = ui.ctx().clone();
        // 调试入口：ZT_FOCUS=1 时每帧打印指针的点击/位置（只读，不改行为）
        if std::env::var("ZT_FOCUS").is_ok() {
            let (ac, ip, lp) = ctx.input(|i| {
                (i.pointer.any_click(), i.pointer.interact_pos(), i.pointer.latest_pos())
            });
            if ac {
                码::记日志(
                    码::调试帧,
                    format!("any_click={ac} interact_pos={ip:?} latest_pos={lp:?}"),
                );
            }
        }

        // ── 自检：**只在有项不通过时**才自动弹窗 ──
        //
        // 跑一小会儿（让启动即成立的项都 mark 完）之后检查一次：
        //   · 有 `Some(false)` → 弹窗告知（只弹一次，不反复打扰）
        //   · 全通过 / 只有 `None` → 静默，什么都不做
        // `ZT_NOSELFTEST=1` 时连弹都不弹（抓屏/自动化）。
        if !self.自检已跑过 && self.frames_drawn > 90 {
            self.自检已跑过 = true;
            let 失败 = self.selftest.失败项();
            let (已通过, 总项) = self.selftest.count();
            码::记日志(
                码::自检完成,
                format!(
                    "{已通过}/{总项} 项通过 · {} 项不通过 · 无弹窗模式 {}",
                    失败.len(),
                    std::env::var("ZT_NOSELFTEST").is_ok(),
                ),
            );
            if !失败.is_empty() && std::env::var("ZT_NOSELFTEST").is_err() {
                self.自检已因失败弹出 = true;
                // 自检窗口已删（2026-10-20）：不弹窗，日志记一笔就够
                let 名单: Vec<&str> = 失败.iter().map(|i| i.name).collect();
                码::记日志(
                    码::自检失败,
                    format!("自检：{} 项不通过：{}（已自动打开自检面板）", 名单.len(), 名单.join("、")),
                );
            }
        }

        // ⚠️ eframe 的 theme_preference 默认是 `System`，**窗口/系统主题一变化就会把
        //    我们设的深色顶掉**（表现：启动是深色，动一下就变浅色）。
        //    每帧对一次，成本只是一次比较。
        let 期望 = if self.dark {
            egui::Theme::Dark
        } else {
            egui::Theme::Light
        };
        if ctx.theme() != 期望 {
            crate::theme::应用(&ctx, self.dark);
        }

        self.tick(&ctx);
        self.dump_drive(&ctx);
        self.handle_dropped(&ctx);
        self.hotkeys(&ctx);
        self.轮询导出(&ctx);

        self.menu(ui);
        self.页面导航(ui);
        // 页面路由：开始 / 导出独占整页（不要状态栏与 4 面板），编辑页走原布局
        // ⚠️ 子窗口必须在**页面分发之前**画（2026-10-20 修的 bug）：
        //    以前它在 `match` 之后，而「开始 / 导出」两个分支都是 `x; return;`，
        //    于是「关于 / 插件 / 自检」这些窗口**只在工作页才显示**。
        //    窗口是 Area（浮在最上层），提前画不影响层级。
        self.windows(&ctx);

        match self.当前页 {
            页面::开始 => {
                self.绘制开始页(ui);
                return;
            }
            页面::导出 => {
                self.绘制导出页(ui);
                return;
            }
            页面::工作 => {
                // 工作页可以挂多个「区」，但**同一时刻只显示一个**（用户定 2026-10-19）。
                // 切区 = 直接刷新（区不自带 UI 状态）；重数据全在 App 上（analysis /
                // previewer / live / 纹理 / 存档）→ 切区不丢、也不重算。
                // 将来加区：在这里画区标签条 + match 分发即可，别把数据塞进区里。
                match self.当前区 {
                    区::编辑 => {} // 编辑区 = 下面那套 4 面板
                }
            }
        }
        self.绘制状态栏(ui);

        // 侧边与上下：上 → 下 → 左 → 右（顺序决定嵌套层级）
        for 位 in 停靠位::顺序 {
            let 列表 = self.该位的面板(位);
            for p in 列表 {
                self.绘制单面板(ui, p, 位);
            }
        }
        self.绘制中央区(ui);
        // ── 拖拽改变停靠位：**暂时停用**（2026-10-10）──
        //
        // 用户实测反馈：面板**任意位置**一拽就会触发位置移动，而按设计应该只有
        // 标题栏那个 `⠿` 抓手能触发。也就是说"谁在吃这个拖动"还没查清 ——
        // 与其先改判定，不如**先把整个功能关掉**（用户原话：这个功能先不要）。
        //
        // 现在只有一条路能改停靠位：菜单栏 → 面板布局 → 选位（那条路走
        // `停靠到`，与本函数无关）。`吸附层` / `拖动中` 这套代码**完整保留**，
        // 等抓手判定查清后把这一行取消注释即可恢复。
        //
        // ── 焦点环：**所有面板画完之后**统一描一遍 ──
        //
        // 2026-10-17 修「节目和操作的面板焦点边框会融合」：旧版在面板自己画完
        // 之后立刻描边，后画的面板背景会盖掉它一截（环断开、与邻板黑缝粘连）。
        // 这里统一补画：向内收 2px + 圆角 3 —— 环明确待在聚焦面板内部。
        if let Some((层, 区)) = self.焦点框.take() {
            ctx.layer_painter(层).rect_stroke(
                区.shrink(2.0),
                3.0,
                egui::Stroke::new(crate::theme::焦点粗细, crate::theme::焦点),
                egui::StrokeKind::Inside,
            );
        }
        // self.绘制吸附层(&ctx);
    }

    // ── 拖动吸附覆盖层 ──
    //
    // 对齐 PR 的三条机制（证据见 `文档/面板停靠机制-PR实测.md`）：
    //
    //   ① `TabUndockThreshold{Left,Right,Up,Down}` —— 有明确"拖离阈值"，
    //      不是一按下就脱离。这里：位移不超过 `脱离阈值` 时**不显示覆盖层**，
    //      原面板仍按原样画（等价于"还没脱离"）；超过才进入停靠模式。
    //   ② `OS_DropTarget::{DragEnter,DragOver,Drop,DragLeave}` —— 悬停目标有明确的
    //      "进入/离开"生命周期。这里用它做**目标防抖**：切换目标必须稳定 `停留帧数`
    //      帧才生效，避免指针划过高亮区边界时到处闪。
    //   ③ `UI_FreeformView::GetSnapThresholds` —— 吸附判定有明确阈值矩形。
    //      这里：命中判定完全走 `停靠位::命中`，与 `停靠位::区域` 的视觉逐像素一致。
    //
    // 另外补 PR 没有但用户会期望的一条：**指针移出窗口 = 取消停靠**（DragLeave），
    // 面板落回原位，而不是被强行吸到最近的边。
    // 暂时没人调用它（拖拽改位已停用）—— 代码整段保留，等抓手判定查清后恢复。
    #[allow(dead_code)]
    fn 绘制吸附层(&mut self, ctx: &egui::Context) {
        let Some(拖动面板) = self.拖动中 else {
            self.吸附目标 = None;
            self.吸附候选 = None;
            return;
        };
        let 区域 = ctx.content_rect();

        // 脱离阈值（PR 的 TabUndockThreshold 是像素值，这里按位移算，更抗抖动）
        const 脱离阈值: f32 = 12.0;
        // 命中边带的占比。0.18 是视觉与手感折中：既能一眼看清四条带，中央也够大好点。
        // 原先是 0.22，中央只剩 56% → 极易误吸附；现在四条带各 18%，中央是 64%。
        const 边: f32 = 0.18;
        // 目标防抖：切换目标要连续稳定这么多帧才生效（≈ 60 fps 下 3 帧 = 50 ms）
        const 停留帧数: u32 = 3;

        let pos = ctx.pointer_latest_pos();

        // ── ② 拖离阈值：还没离原点够远 → 视为"还没脱离"，不显示覆盖层 ──
        // 这时也不该吞掉输入，直接返回（松开手什么都不会发生）。
        let 位移 = ctx
            .input(|i| i.pointer.press_origin().zip(pos).map(|(a, b)| a.distance(b)))
            .unwrap_or(0.0);
        if 位移 < 脱离阈值 {
            self.吸附目标 = None;
            self.吸附候选 = None;
            ctx.request_repaint();
            return;
        }

        let (目标, 在窗口内) = match pos {
            Some(p) if 区域.contains(p) => (停靠位::判断命中(区域, 边, p), true),
            // ③ 指针移出窗口 / 无指针数据 → DragLeave：取消停靠
            _ => (停靠位::中, false),
        };

        // ── ② 目标防抖：候选变化就重新计时，稳定 `停留帧数` 帧才真正生效 ──
        if self.吸附候选 != Some(目标) {
            self.吸附候选 = Some(目标);
            self.吸附停留 = 0;
        } else if 在窗口内 {
            self.吸附停留 = self.吸附停留.saturating_add(1);
        }
        if 在窗口内 && self.吸附停留 >= 停留帧数 {
            self.吸附目标 = Some(目标);
        } else if !在窗口内 {
            self.吸附目标 = None;
        }
        // 在窗口内但还没稳定：沿用上一次已生效的目标（首次拖动时两者都为空）

        ctx.set_cursor_icon(if 在窗口内 {
            egui::CursorIcon::Grabbing
        } else {
            egui::CursorIcon::NotAllowed
        });

        let painter = ctx.layer_painter(egui::LayerId::new(
            egui::Order::Foreground,
            egui::Id::new("吸附层"),
        ));
        // 压暗底
        painter.rect_filled(区域, 0.0, egui::Color32::from_black_alpha(110));

        match (在窗口内, self.吸附目标) {
            // 移出窗口：只显示"取消"提示，不画任何高亮区
            (false, _) => {
                painter.text(
                    区域.center(),
                    egui::Align2::CENTER_CENTER,
                    T::布局_取消停靠,
                    egui::FontId::proportional(18.0),
                    crate::theme::焦点,
                );
            }
            // 在窗口内 + 已有稳定目标：高亮该区（**用焦点色 #00A1D6**）
            (true, Some(位)) => {
                let 高亮 = 位.取区域(区域, 边);
                // 底：焦点色低透明度铺一层，边缘比中央亮，暗示"这块会被占用"
                painter.rect_filled(高亮, 4.0, crate::theme::焦点.linear_multiply(0.28));
                painter.rect_stroke(
                    高亮,
                    4.0,
                    egui::Stroke::new(crate::theme::焦点粗细, crate::theme::焦点),
                    egui::StrokeKind::Inside,
                );
                painter.text(
                    高亮.center(),
                    egui::Align2::CENTER_CENTER,
                    T::布局_面板在某位(拖动面板.取名称(), 位.取名称()),
                    egui::FontId::proportional(18.0),
                    egui::Color32::WHITE,
                );
            }
            // 在窗口内但目标尚未稳定（刚开始拖 / 正在跨区）：不画高亮，避免闪
            (true, None) => {}
        }

        if ctx.input(|i| i.pointer.any_released()) {
            // 只有"在窗口内且目标已稳定"才真正停靠；否则视为取消，面板落回原位。
            if 在窗口内 {
                if let Some(位) = self.吸附目标 {
                    self.停靠面板到(拖动面板, 位);
                }
            }
            self.拖动中 = None;
            self.吸附目标 = None;
            self.吸附候选 = None;
            self.吸附停留 = 0;
        }
        ctx.request_repaint();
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
        if self.判断有子窗() {
            // 尽力而为：子窗口开着时请求主 viewport 重绘。
            // （实测 `App::ui` 模式下唤不醒 ROOT，所以**真正的动作处理不要依赖它** ——
            // 子窗口的动作一律在子窗口闭包里自己做完。）
            ctx.request_repaint();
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
    ui.label(format!("暂停喵 · beta2 · v{}", env!("CARGO_PKG_VERSION")));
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

fn 关于窗默认位(i: usize) -> egui::Pos2 {
    // 错开得**比窗宽的一半还多**：窗默认 560 pt 宽，只错 60 pt 的话三个窗几乎全叠住，
    // 用户得自己一个个拖开才知道有三个。对角排开一眼就见得到。
    const 位: [(f32, f32); 3] = [(170.0, 110.0), (390.0, 230.0), (610.0, 350.0)];
    let (x, y) = 位[i.min(位.len() - 1)];
    egui::pos2(x, y)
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
