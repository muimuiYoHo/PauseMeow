//! 主题 —— 深色走 Premiere Pro 的配色，浅色保留 egui 默认。
//!
//! PR 深色的取色要点：
//!   · 大面积是很深的灰（面板 #232323 / 窗口底 #1E1E1E），**不是纯黑**
//!   · 层次靠"背景比控件深一点点"拉开：#1E1E1E < #232323 < #2B2B2B < #383838
//!   · 唯一的高饱和色是**强调蓝 #2D8CEB**（选中/进度条）
//!   · 文字是暖灰 #D4D4D4，次要文字 #8A8A8A
//!   · 圆角很小（3~4px），整体偏方正
//!
//! ## 面板分界与焦点（2026-10-10 按 PR 实测证据调整）
//!
//! 从 `dvaui.dll` 里扒到的真实 token（详见 `文档/面板停靠机制-PR实测.md`）：
//!
//! ```text
//!   dvaworkspace-layoutmanager-border-thickness   = 1px   ← 面板外框
//!   dvaworkspace-layoutmanager-gripper-thickness  = 2px   ← 可拖拽分割条
//!   focus-indicator-color / focus-indicator-thickness     ← Spectrum 焦点环
//!   TabUndockThreshold{Left,Right,Up,Down}                ← 拖出即脱离的阈值
//! ```
//!
//! PR 的**分割条本身是"真空"**（露出窗口底色 `#1E1E1E`，即视觉上的黑线），
//! 而不是一条浅灰线 —— 所以这里把 `分隔线` 改成 `PR_底`，粗细保持 2px。
//! 焦点/悬停则用高饱和的 `#00A1D6`（青蓝），与 PR 蓝 `#2D8CEB`（选中）分工不同：
//! **蓝 = 选中态，青 = 焦点/悬停态**。

use eframe::egui::{self, Color32, CornerRadius, Stroke};
use std::sync::OnceLock;

// ── 字体 ──────────────────────────────────────────────────
//
// ## 为什么不用系统字体？（重要）
//
// 「系统字体」只是说**文件不用随 exe 分发**，但进程要渲染文字，就必须把字体数据
// 读进自己的内存 —— egui 保留的是整个字体文件字节 + 解析出的字形表。实测：
//
//   微软雅黑 msyh.ttc  18.8 MB → 进程 RSS +43 MB（而且它是 .ttc 集合，
//                                 装了两个字体，我们只用其中一个，白扔一半）
//   Noto Sans SC       10.1 MB → 进程 RSS +20 MB
//   本内嵌子集          2.37 MB → 进程 RSS 约 +5 MB
//
// 系统字体是为「全字符覆盖」设计的，从不裁剪 —— 所以**反而更费内存**。
//
// ## 现在的做法：完全自包含，零系统字体依赖
//
// `assets/cjk.ttf` 两步合成，两条命令都记在 README 里：
//   ① `开发工具/make_font_subset.py` 从 **Noto Sans SC**（OFL）裁出
//      ASCII + GB2312 全部（6763 汉字 + 标点）+ 界面用到的全部符号
//   ② `开发工具/merge_icons.py` 从 **Noto Sans Symbols 2 / Noto Emoji**（都是 OFL）
//      把 ⠿⬛⏮⏭⏸✔⭮⭯📂📁🎬 这些图标字形抠进来
//
// ⚠️ 微软的 Segoe UI Symbol 虽然也有这些符号，但**不允许再分发字形**，
//    所以一个字都不用它。现在整个字体链都是 OFL，可以随 exe 自由分发。
//
// 想临时换字体做对比，设环境变量 ZT_FONT 即可（内置子集仍会挂在后面兜符号，
// 因为汉字字体普遍不带箭头/方框/emoji）：
//   ZT_FONT=C:/Windows/Fonts/msyh.ttc  ./zanting-miao.exe

/// 实际用上的字体描述（运行时探测，见 [`安装字体`]）—— 「关于字体」浮窗读它。
static 来源: OnceLock<String> = OnceLock::new();

pub fn 字体来源() -> &'static str {
    来源.get().map(|s| s.as_str()).unwrap_or("（还没初始化）")
}

pub fn 安装字体(ctx: &egui::Context) -> String {
    let mut fonts = egui::FontDefinitions::default();

    // 内嵌子集永远挂上（它自带全部界面符号，所以既能当主字体，也能当外挂字体的符号兜底）
    fonts.font_data.insert(
        "内置".to_owned(),
        egui::FontData::from_static(include_bytes!("../assets/cjk.ttf")).into(),
    );

    let mut 外挂 = false;
    let 描述 = match std::env::var("ZT_FONT")
        .ok()
        .filter(|p| std::path::Path::new(p).exists())
    {
        Some(p) => match std::fs::read(&p) {
            Ok(bytes) => {
                fonts
                    .font_data
                    .insert("外挂".to_owned(), egui::FontData::from_owned(bytes).into());
                外挂 = true;
                format!("外挂 {} ＋ 内置子集（补符号）", 取短名(&p))
            }
            Err(e) => format!("读取 {p} 失败（{e}），回退内置子集"),
        },
        None => "内置子集（ASCII + GB2312 + 界面图标，全 OFL）".to_string(),
    };

    for fam in [egui::FontFamily::Proportional, egui::FontFamily::Monospace] {
        let list = fonts.families.entry(fam).or_default();
        if 外挂 {
            list.push("外挂".to_owned());
        }
        list.push("内置".to_owned());
    }
    ctx.set_fonts(fonts);

    来源.get_or_init(|| 描述.clone()).clone()
}

fn 取短名(p: &str) -> &str {
    std::path::Path::new(p)
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or(p)
}

// ── PR 深色取色表 ──────────────────────────────────────────
/// 窗口最底 / 时间轴轨道底。
///
/// ⚠️ 现在**没有任何地方用它当底色**了 —— 用户的规则是「只有面板之间的分割条是黑的」，
/// 面板内部一律不用黑。留着是因为深色主题的层次字典里它是第 0 档，
/// 将来（比如需要一块比面板更深的"凹槽"）还会用到。
#[allow(dead_code)]
pub const PR_底: Color32 = Color32::from_rgb(0x1E, 0x1E, 0x1E);
/// 面板背景
pub const PR_面板: Color32 = Color32::from_rgb(0x23, 0x23, 0x23);
/// 面板标题栏 / 工具条
pub const PR_标题栏: Color32 = Color32::from_rgb(0x2D, 0x2D, 0x2D);
/// 控件底色（按钮、输入框、下拉框）
pub const PR_控件: Color32 = Color32::from_rgb(0x1A, 0x1A, 0x1A);
/// 悬停
pub const PR_悬停: Color32 = Color32::from_rgb(0x38, 0x38, 0x38);
/// 按下 / 激活
pub const PR_激活: Color32 = Color32::from_rgb(0x45, 0x45, 0x45);
/// 交替行 / 次级底
pub const PR_交替: Color32 = Color32::from_rgb(0x26, 0x26, 0x26);
/// 面板**之间**的分割条 —— **黑**。
///
/// PR 的分割条本质是"露出窗口底色"，所以视觉上是一条黑缝；
/// 我们照抄：用最深的 `PR_底` 当分割线色，而不是浅灰。
/// 粗细另见 [`分割条粗细`]。
pub const PR_分割条: Color32 = Color32::from_rgb(0x12, 0x12, 0x12);
/// 面板**内部**的分隔线（标题栏下方、分区之间）—— **浅灰白**。
///
/// 和面板之间的黑缝刻意拉开：黑缝是"两个面板的边界"，
/// 浅灰白是"同一个面板里的分节"。两者一眼可分。
pub const PR_分内线: Color32 = Color32::from_rgb(0x33, 0x33, 0x33);
/// 折叠分组卡片的底 —— 比面板底 `#232323` **亮两档**，让"这一块是一组"看得出来。
pub const PR_分组底: Color32 = Color32::from_rgb(0x2A, 0x2A, 0x2A);
/// 折叠分组卡片的极淡描边 —— 深色主题下只有一丁点轮廓，用来补底色对比不足
pub const PR_分组边: Color32 = Color32::from_rgb(0x33, 0x33, 0x33);
/// 预览画布的底 —— 已废弃。
///
/// ⚠️ 用户要求「预览里的画布也不要边框/背景」，所以 `预览面板内容` 不再铺任何底色，
/// 直接用面板本色。留着常量是因为它记下了"为什么不用底色"。
#[allow(dead_code)]
pub const PR_预览底: Color32 = Color32::from_rgb(0x26, 0x26, 0x26);
/// 控件描边
pub const PR_描边: Color32 = Color32::from_rgb(0x4A, 0x4A, 0x4A);
/// 正文
pub const PR_文字: Color32 = Color32::from_rgb(0xD4, 0xD4, 0xD4);
/// 次要文字
pub const PR_弱文字: Color32 = Color32::from_rgb(0x8A, 0x8A, 0x8A);
/// 强调蓝（PR 的**选中**色）
pub const PR_蓝: Color32 = Color32::from_rgb(0x2D, 0x8C, 0xEB);
/// 焦点 / 悬停的青蓝（业界常见的 #00A1D6）
///
/// 与 `PR_蓝` 明确分工：**蓝 = 选中，青 = 焦点/悬停**。
pub const 焦点: Color32 = Color32::from_rgb(0x00, 0xA1, 0xD6);
/// 警告 / 危险
pub const PR_红: Color32 = Color32::from_rgb(0xE0, 0x5A, 0x5A);

// ── PR「属性」面板专用（对着真截图取色）─────────────────────
/// 属性面板里**数值**的颜色 —— PR 那种偏冷的蓝紫（`#7B9FE0` 一线）。
///
/// 和 `PR_蓝`（选中色 #2D8CEB）刻意区分：数值不是"选中态"，
/// 只是"可编辑的数字"，PR 用的是更暗更灰的蓝紫。
pub const PR_数值: Color32 = Color32::from_rgb(0x6E, 0x96, 0xD8);
/// 属性面板的**行悬停底** —— 鼠标扫过一行时整行微亮，PR 就是这样
pub const PR_行悬停: Color32 = Color32::from_rgb(0x2E, 0x2E, 0x2E);
/// 属性面板分组头的文字色（PR 里组名比正文略亮一点）
pub const PR_组名: Color32 = Color32::from_rgb(0xDC, 0xDC, 0xDC);
/// 关键帧菱形（未启用）的描边色
pub const PR_菱形: Color32 = Color32::from_rgb(0x6A, 0x6A, 0x6A);
/// 分组头下面那条横贯分隔线 —— 比 `PR_分内线` 暗得多，PR 用的是很含蓄的灰
pub const PR_组线: Color32 = Color32::from_rgb(0x3A, 0x3A, 0x3A);
/// 属性行的高度（PR 实测约 26px @100% 缩放）
pub const 属性行高: f32 = 38.0;

// ══════════════════════════════════════════════════════════
// 浅色主题专用色
//
// 之前浅色是「egui 默认 + 分割线加粗」，实际看起来很脏：
//   · 面板底 `#F5F5F5` 太平，跟控件底几乎一样，层次全丢
//   · 深色的 PR 组件色（弱文字 `#8A8A8A`、组线 `#3A3A3A`、行悬停 `#2E2E2E`）
//     在浅底上要么看不见、要么变成一坨脏灰
// 所以这里给浅色单独一套，并保留「面板之间仍为黑缝」的规则 —— 黑缝在浅底上
// 反而更像真的"沟"，层次更清楚。
// ══════════════════════════════════════════════════════════
/// 浅色 · 面板底（比控件底略深，PR 浅色也是这个层次）
pub const LT_面板: Color32 = Color32::from_rgb(0xE4, 0xE4, 0xE6);
/// 浅色的「整页底色」（开始页那种统一底）—— 比面板再浅一档
pub const LT_页底: Color32 = Color32::from_rgb(0xFA, 0xFA, 0xFA);
/// 浅色 · 面板标题栏 / 工具条（比面板底亮一档）
pub const LT_标题栏: Color32 = Color32::from_rgb(0xEC, 0xEC, 0xEE);
/// 浅色 · 控件底
pub const LT_控件: Color32 = Color32::from_rgb(0xF6, 0xF6, 0xF7);
/// 浅色 · 悬停行
pub const LT_悬停: Color32 = Color32::from_rgb(0xDC, 0xDC, 0xDF);
/// 浅色 · 选中/按下
pub const LT_激活: Color32 = Color32::from_rgb(0xCE, 0xCE, 0xD3);
/// 浅色 · 交替行
pub const LT_交替: Color32 = Color32::from_rgb(0xE9, 0xE9, 0xEB);
/// 浅色 · 正文
pub const LT_文字: Color32 = Color32::from_rgb(0x25, 0x25, 0x28);
/// 浅色 · 次要文字
pub const LT_弱文字: Color32 = Color32::from_rgb(0x6B, 0x6B, 0x70);
/// 浅色 · 控件描边
pub const LT_描边: Color32 = Color32::from_rgb(0xA9, 0xA9, 0xB0);
/// 浅色 · 面板内部的分隔线（浅底上要**深灰**，不能再用 `#C8C8C8` 那种浅灰白）
pub const LT_分内线: Color32 = Color32::from_rgb(0x9A, 0x9A, 0xA0);
/// 浅色 · 分组头下面那条含蓄灰线
pub const LT_组线: Color32 = Color32::from_rgb(0xB8, 0xB8, 0xBE);
/// 浅色 · 属性值（蓝紫，浅底上要更深一点才看得清）
pub const LT_数值: Color32 = Color32::from_rgb(0x2C, 0x54, 0x9E);
/// 浅色 · 组名
pub const LT_组名: Color32 = Color32::from_rgb(0x33, 0x33, 0x38);
/// 浅色 · 关键帧菱形
pub const LT_菱形: Color32 = Color32::from_rgb(0x9A, 0x9A, 0xA2);
/// 浅色 · 红色（警告）
pub const LT_红: Color32 = Color32::from_rgb(0xC0, 0x30, 0x30);
/// 浅色 · 面板之间的分割缝 —— **仍然是黑**（比深色那条略浅，纯黑在浅底上过于扎眼）
pub const LT_分割条: Color32 = Color32::from_rgb(0x1A, 0x1A, 0x1A);
/// 浅色 · 焦点 / 悬停描边 —— 深一档的青蓝（`#00A1D6` 在白底上太亮）
pub const LT_焦点: Color32 = Color32::from_rgb(0x00, 0x7C, 0xA6);

// ── 自适应取色 ────────────────────────────────────────────
//
// PR 风格组件（属性行 / 组头 / 分隔线）原先直接写死深色常量，
// 浅色主题下会一片脏灰。这里统一改成「按当前主题取色」，
// 组件代码只管调用，不再关心深浅。

/// 当前是否深色（ui 的实际 visuals，比全局变量可靠）
#[inline]
fn 深(ui: &egui::Ui) -> bool {
    ui.visuals().dark_mode
}

/// 次要文字色
#[inline]
pub fn 弱文字色(ui: &egui::Ui) -> Color32 {
    if 深(ui) { PR_弱文字 } else { LT_弱文字 }
}

/// 「置灰」文字色 —— 控件被**结构性限制**（开了也用不了）时用。
///
/// 不另写死一个灰：拿当前主题的次要文字色按比例压暗，深浅主题都成立。
#[inline]
pub fn 禁用文字色(ui: &egui::Ui) -> Color32 {
    let c = 弱文字色(ui);
    Color32::from_rgb(
        (c.r() as f32 * 0.55) as u8,
        (c.g() as f32 * 0.55) as u8,
        (c.b() as f32 * 0.55) as u8,
    )
}

/// 正文色
#[inline]
pub fn 文字色(ui: &egui::Ui) -> Color32 {
    if 深(ui) { PR_文字 } else { LT_文字 }
}

/// 分组名色
#[inline]
pub fn 组名色(ui: &egui::Ui) -> Color32 {
    if 深(ui) { PR_组名 } else { LT_组名 }
}

/// 属性值（蓝紫）色
#[inline]
pub fn 数值色(ui: &egui::Ui) -> Color32 {
    if 深(ui) { PR_数值 } else { LT_数值 }
}

/// 关键帧菱形色
#[inline]
pub fn 菱形色(ui: &egui::Ui) -> Color32 {
    if 深(ui) { PR_菱形 } else { LT_菱形 }
}

/// 属性行悬停底色
#[inline]
pub fn 行悬停色(ui: &egui::Ui) -> Color32 {
    if 深(ui) { PR_行悬停 } else { LT_悬停 }
}

/// 控件底色（属性开关那排小按钮用）
#[inline]
pub fn 控件色(ui: &egui::Ui) -> Color32 {
    if 深(ui) { PR_控件 } else { LT_控件 }
}

/// 控件描边
#[inline]
pub fn 描边色(ui: &egui::Ui) -> Color32 {
    if 深(ui) { PR_描边 } else { LT_描边 }
}

/// 焦点 / 悬停描边色（青蓝）—— 属性行进入编辑态时的那个边框
#[inline]
pub fn 焦点色(ui: &egui::Ui) -> Color32 {
    if 深(ui) { 焦点 } else { LT_焦点 }
}

/// 「悬停/拖动时的强调字色」—— 深色下用纯白，浅色下用近黑（白字在浅底上看不见）
#[inline]
pub fn 强调字色(ui: &egui::Ui) -> Color32 {
    if 深(ui) {
        Color32::WHITE
    } else {
        Color32::from_rgb(0x00, 0x00, 0x00)
    }
}


/// 面板**之间**分割条的粗细 —— 「分割条粗 1 倍」→ 2px 的 2 倍 = 4px。
///
/// ⚠️ 它同时是 egui `Panel` 之间那条缝与 `ui.separator()` 的默认描边粗细；
/// 面板**内部**的 `separator` 我们单独覆写（见 `分内线`），所以这里加粗
/// 只会让"面板与面板之间"更明显，不会让面板内部的横线一起变粗块。
pub const 分割条粗细: f32 = 4.0;
/// 面板**内部**分隔线的粗细
pub const 分内线粗细: f32 = 1.0;
/// 焦点环粗细
pub const 焦点粗细: f32 = 2.0;

/// PR 风格深色
pub fn pr_dark() -> egui::Visuals {
    let mut v = egui::Visuals::dark();

    v.dark_mode = true;
    // 半透明：主窗口 Acrylic 要能透上来（2026-10-20）
    // `ZT_ALPHA=200..255` 可调（越小越透，看不出模糊就往 200 走）
    // 关键色走 `palette`（依赖/颜色.ini 可热改）
    v.panel_fill = 面板底(crate::palette::带透明(
        crate::palette::取("深.面板", PR_面板),
        面板透明度(),
    ));
    v.window_fill = crate::palette::取("深.标题栏", PR_标题栏);
    // 输入框 / 下拉弹层 / 代码块的底 —— **跟面板同色**，不再用更深的 `PR_底`。
    // 用户的规则：**只有面板之间的分割条是黑的**，面板内部一律不许出现黑底。
    v.extreme_bg_color = PR_面板;
    v.faint_bg_color = PR_交替; // 斑马纹
    v.code_bg_color = PR_面板;
    v.override_text_color = Some(crate::palette::取("深.文字", PR_文字));
    v.hyperlink_color = crate::palette::取("深.强调", PR_蓝);
    // 悬停 / 选中：**叠在面板上**的层 —— 这里的 alpha 是真生效的
    v.widgets.hovered.weak_bg_fill = crate::palette::取("深.悬停", PR_悬停);
    v.widgets.active.weak_bg_fill = crate::palette::取("深.选中", PR_激活);
    v.warn_fg_color = PR_红;
    v.error_fg_color = PR_红;

    // 选中
    v.selection.bg_fill = PR_蓝.linear_multiply(0.45);
    v.selection.stroke = Stroke::new(1.0, PR_文字);

    // ── 折叠头（CollapsingHeader）不要左侧那条竖线 ──
    //
    // egui 的 `ui.indent()` 默认在缩进区左边画一条竖线（`indent_has_left_vline`），
    // 「暂停检测(判据)」「导出」等分组展开后左边都会拖着这么一条。
    // 它跟"面板内部分隔线是浅灰白"的规则打架（那条竖线取的是 `faint_bg_color`/文字色系），
    // 而且会让面板看起来像被切成了好几栏。直接关掉。
    v.indent_has_left_vline = false;

    // 窗口边框：粗一点的深色描边，让浮窗从背景里"浮"出来
    v.window_stroke = Stroke::new(1.0, PR_描边);
    v.window_corner_radius = CornerRadius::same(4);

    // 非交互元件 = 面板底 + **面板之间的分割条**。
    // 这里给的是"面板与面板之间"那条缝；面板内部的分隔线由 `分内线()` 单独画。
    v.widgets.noninteractive.bg_fill = PR_标题栏;
    v.widgets.noninteractive.weak_bg_fill = PR_标题栏;
    v.widgets.noninteractive.bg_stroke = Stroke::new(分割条粗细, PR_分割条);
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0, PR_弱文字);
    v.widgets.noninteractive.corner_radius = CornerRadius::same(3);

    // 未激活控件
    v.widgets.inactive.bg_fill = PR_控件;
    v.widgets.inactive.weak_bg_fill = PR_控件;
    v.widgets.inactive.bg_stroke = Stroke::new(1.0, PR_描边);
    v.widgets.inactive.fg_stroke = Stroke::new(1.0, PR_文字);
    v.widgets.inactive.corner_radius = CornerRadius::same(3);

    // 悬停 —— 边框走**焦点色**（青蓝），不再是半透明的 PR 蓝
    v.widgets.hovered.bg_fill = PR_悬停;
    v.widgets.hovered.weak_bg_fill = PR_悬停;
    v.widgets.hovered.bg_stroke = Stroke::new(焦点粗细, 焦点);
    v.widgets.hovered.fg_stroke = Stroke::new(1.0, Color32::WHITE);
    v.widgets.hovered.corner_radius = CornerRadius::same(3);

    // 按下 / 激活 —— 也是焦点色，但底色更深一档
    v.widgets.active.bg_fill = PR_激活;
    v.widgets.active.weak_bg_fill = PR_激活;
    v.widgets.active.bg_stroke = Stroke::new(焦点粗细, 焦点);
    v.widgets.active.fg_stroke = Stroke::new(1.0, Color32::WHITE);
    v.widgets.active.corner_radius = CornerRadius::same(3);

    // 展开的折叠面板 / 菜单
    v.widgets.open.bg_fill = PR_控件;
    v.widgets.open.weak_bg_fill = PR_控件;
    v.widgets.open.bg_stroke = Stroke::new(1.0, PR_描边);
    v.widgets.open.fg_stroke = Stroke::new(1.0, PR_文字);
    v.widgets.open.corner_radius = CornerRadius::same(3);

    v
}

/// 浅色（对齐 PR 浅色的层次感，但**面板之间仍然用黑缝**）
///
/// ## 之前的问题
///
/// 原来是 `egui::Visuals::light()` 改两笔：分割线加粗 + 强调色。
/// 结果面板底 `#F5F5F5` 和控件底几乎一样 —— 面板、标题栏、输入框全糊在一层，
/// 而深色的 PR 组件色（`PR_弱文字`/`PR_组线`/`PR_行悬停`）在浅底上又脏又重。
///
/// ## 现在的取色
///
/// 层次靠**背景比控件深**（PR 浅色也是这个思路，只是方向相反）：
///   面板 `#E4E4E6` < 标题栏 `#ECECEE` < 控件 `#F6F6F7`
/// 面板之间的缝仍然取**近黑**（比深色主题那条略浅一点，`#1A1A1A`）——
/// 浅底上的黑缝对比更强，边界反而更清楚。
pub fn pr_light() -> egui::Visuals {
    let mut v = egui::Visuals::light();

    v.dark_mode = false;
    // 关键色走 `palette`（依赖/颜色.ini 可热改）
    v.panel_fill = 面板底浅(crate::palette::带透明(
        crate::palette::取("浅.面板", LT_面板),
        面板透明度(),
    ));
    v.window_fill = crate::palette::取("浅.标题栏", LT_标题栏);
    v.extreme_bg_color = LT_控件;
    // 悬停 / 选中（浅色）：叠在面板上，alpha 生效
    v.widgets.hovered.weak_bg_fill = crate::palette::取("浅.悬停", LT_悬停);
    v.widgets.active.weak_bg_fill = crate::palette::取("浅.选中", LT_激活);
    v.faint_bg_color = LT_交替;
    v.code_bg_color = LT_控件;
    v.override_text_color = Some(crate::palette::取("浅.文字", LT_文字));
    v.hyperlink_color = PR_蓝;
    v.warn_fg_color = LT_红;
    v.error_fg_color = LT_红;

    v.selection.bg_fill = PR_蓝.linear_multiply(0.28);
    v.selection.stroke = Stroke::new(1.0, LT_文字);

    v.indent_has_left_vline = false;

    v.window_stroke = Stroke::new(1.0, LT_描边);
    v.window_corner_radius = CornerRadius::same(4);

    // 面板之间的缝：**保持黑色**（浅底上近黑，边界最清楚）
    v.widgets.noninteractive.bg_fill = LT_标题栏;
    v.widgets.noninteractive.weak_bg_fill = LT_标题栏;
    v.widgets.noninteractive.bg_stroke = Stroke::new(分割条粗细, LT_分割条);
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0, LT_弱文字);
    v.widgets.noninteractive.corner_radius = CornerRadius::same(3);

    v.widgets.inactive.bg_fill = LT_控件;
    v.widgets.inactive.weak_bg_fill = LT_控件;
    v.widgets.inactive.bg_stroke = Stroke::new(1.0, LT_描边);
    v.widgets.inactive.fg_stroke = Stroke::new(1.0, LT_文字);
    v.widgets.inactive.corner_radius = CornerRadius::same(3);

    // 浅底上"焦点青蓝 #00A1D6"太亮看不清边框，改用同一色但压深一档
    v.widgets.hovered.bg_fill = LT_悬停;
    v.widgets.hovered.weak_bg_fill = LT_悬停;
    v.widgets.hovered.bg_stroke = Stroke::new(焦点粗细, LT_焦点);
    v.widgets.hovered.fg_stroke = Stroke::new(1.0, LT_文字);
    v.widgets.hovered.corner_radius = CornerRadius::same(3);

    v.widgets.active.bg_fill = LT_激活;
    v.widgets.active.weak_bg_fill = LT_激活;
    v.widgets.active.bg_stroke = Stroke::new(焦点粗细, LT_焦点);
    v.widgets.active.fg_stroke = Stroke::new(1.0, LT_文字);
    v.widgets.active.corner_radius = CornerRadius::same(3);

    v.widgets.open.bg_fill = LT_控件;
    v.widgets.open.weak_bg_fill = LT_控件;
    v.widgets.open.bg_stroke = Stroke::new(1.0, LT_描边);
    v.widgets.open.fg_stroke = Stroke::new(1.0, LT_文字);
    v.widgets.open.corner_radius = CornerRadius::same(3);

    v
}

/// 面板**内部**的分隔线（浅灰白细线）。
///
/// `ui.separator()` 拿的是 `widgets.noninteractive.bg_stroke` —— 那条现在是
/// 面板之间的黑粗缝。所以面板内部要单独画，用这个：
///
/// ```ignore
/// ui.vertical(|ui| theme::内部分隔线(ui, ui.available_width()));
/// ```
pub fn 内部分隔线(ui: &mut egui::Ui) {
    // ⚠️ 用 `max_rect` 而不是 `available_width()`：可用宽度受当前布局（右对齐、
    //    缩进、边距）影响，会画出一条"只到半截"的短线。max_rect 是这一层的
    //    完整内容矩形，横线才能从最左铺到最右。
    let 全 = ui.max_rect();
    let 高 = 分内线粗细;

    // ★ **测量趟必须报 0 宽，而且不画。**
    //
    // 菜单/下拉这类弹层是 `Area`：它**第一趟是"测量趟"**，此时 Ui 的 `max_rect`
    // 是**整屏**。照 `max_rect` 铺一条线，弹层就被撑成整屏宽 ——
    // 用户看到的"顶部菜单怎么这么长"就是这个。
    // （egui 自带的 `Separator` 也是这么躲的：`if ui.is_sizing_pass() { Vec2::ZERO }`。）
    //
    // 面板里没有测量趟，所以这一条对面板毫无影响。
    let 宽 = if ui.is_sizing_pass() { 0.0 } else { 全.width() };
    let (rect, _) = ui.allocate_exact_size(egui::vec2(宽, 高), egui::Sense::hover());
    if 宽 <= 0.0 {
        return;
    }
    // 起点也拉回这一层的左边，避免 horizontal 布局里被"当前位置"带偏
    let 线 = egui::Rect::from_min_size(
        egui::pos2(全.left(), rect.center().y - 高 * 0.5),
        egui::vec2(全.width(), 高),
    );
    ui.painter().rect_filled(线, 0.0, 分内线色(ui));
}

/// 面板**内部**分隔线的颜色（浅色下必须换成深灰，见 [`LT_分内线`]）。
#[inline]
pub fn 分内线色(ui: &egui::Ui) -> Color32 {
    if 深(ui) { PR_分内线 } else { LT_分内线 }
}

/// 面板**内部**的竖分隔（工具条里两组控件之间）。
///
/// 和 `内部分隔线` 配对：横的用那个，竖的用这个。
/// 不能拿 `ui.separator()` 顶替 —— 它取的是 `noninteractive.bg_stroke`，
/// 那条现在是面板之间的**黑粗缝**（4px），放进工具条里像一道栅栏。
///
/// ## ⚠️「底部白线」的真凶就在这
///
/// 老写法拿 `ui.available_height()` 当高度，那个值在 `ui.horizontal()` 里不是行高
/// （可能是 0，也可能是一整块内容区），被 `.max(10.0)` 兜成 10px 后就成了
/// 一小截短棒。后面又改成"按钮高度+2"，但**状态栏只有 24px 高，按钮行高却有 26px**，
/// 于是这一格把行**撑破**，竖线被挤出容器边界；`egui` 的 painter 在容器外仍然画
/// （只是被裁到边界上），露出来的那一截就变成**贴着客户区底边的一条 2px 灰白横线**。
///
/// 正确的两条约束：
///   1. 高度**取小**：`min(按钮行高, 当前可用高度)`，绝不撑破容器；
///   2. 画之前**裁剪**：`painter.with_clip_rect(ul的矩形)`，越界部分不画。
pub fn 内部竖线(ui: &mut egui::Ui) {
    let 宽 = 分内线粗细;
    // ① 高度取小：**绝不能超过这一行还剩多少高度**
    //
    //    ⚠️ 这里原来是 `.max(6.0)` —— 它正是"底部白线"活下来的原因：
    //    状态栏 24px 高，`horizontal` 里前面几个 label 已经把高度吃掉，
    //    `available_height()` 只剩 2px，`.max(6.0)` 把它抬回 6px，
    //    于是竖线仍然越界 4px，被裁到客户区底边上 → 看起来是条**横贯的灰白线**。
    //    正确做法：剩多少画多少，剩得太少就干脆不画。
    let 可用 = ui.available_height();
    let 高 = 行高(ui).min(可用);
    if 高 < 6.0 {
        return; // 空间不够，不画 —— 宁可没有分隔，也不要一条跑到边界外的短线
    }
    let (rect, _) = ui.allocate_exact_size(egui::vec2(宽, 高), egui::Sense::hover());
    let 线 = egui::Rect::from_min_size(
        egui::pos2(rect.center().x - 宽 * 0.5, rect.top()),
        egui::vec2(宽, 高),
    );
    // ② 再裁剪一次：`ui.max_rect()` 与本层 clip 相交，越界一律不画
    let 裁剪 = ui.max_rect().intersect(ui.clip_rect());
    let 色 = 分内线色(ui);
    ui.painter()
        .with_clip_rect(裁剪)
        .rect_filled(线, 0.0, 色);
}

/// 一行交互控件的高度（按钮/输入框那种），拿不到就退回一行文字高。
fn 行高(ui: &egui::Ui) -> f32 {
    let 按钮 = ui.spacing().interact_size.y;
    let 文字 = ui.text_style_height(&egui::TextStyle::Body);
    按钮.max(文字).max(12.0)
}

/// 折叠分组（CollapsingHeader）的**归属容器**。
///
/// ## 为什么要它
///
/// 之前靠 egui 默认的"缩进竖线"表达「这些控件属于上面那个折叠头」。
/// 但那条竖线一关掉，层级就糊了：折叠头下面跟的一串滑块/复选框
/// 到底归谁，完全看不出来。
///
/// 换一种更稳的表达 —— **卡片式分组**：
/// 每个折叠头 + 它的内容包在一块略亮于面板的底上，
/// 组与组之间留白分开。这样即使没有竖线、甚至折叠起来，
/// 也能一眼看出"这一块是一组"。
///
/// 视觉规则（配合「只有面板之间是黑」的总原则）：
///   · 卡片底 = `PR_交替`（#262626），比面板 #232323 **亮一档**，绝不用黑
///   · 圆角 3px、无描边（描边会和面板边框打架）
///   · 卡片内部再缩进一点，让标题和数据有层次
pub fn 分组框<R>(ui: &mut egui::Ui, 加内容: impl FnOnce(&mut egui::Ui) -> R) -> R {
    // 浅色下卡片要比面板**亮**（深色下是靠"亮两档"分节，浅色反过来压深一档）
    let (底, 边) = if 深(ui) {
        (PR_分组底, PR_分组边)
    } else {
        (LT_交替, LT_组线)
    };
    egui::Frame::new()
        .fill(底)
        .stroke(egui::Stroke::new(1.0, 边))
        .inner_margin(egui::Margin {
            left: 7,
            right: 7,
            top: 5,
            bottom: 7,
        })
        .corner_radius(egui::CornerRadius::same(3))
        .show(ui, |ui| {
            // 撑满宽度，否则卡片会缩到内容那么宽，看着像标签而不是分区
            ui.set_min_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 3.0;
            加内容(ui)
        })
        .inner
}

// ══════════════════════════════════════════════════════════════
// PR「属性」面板风格组件
//
// 对着 PR 真截图复刻。核心特征（与我们原来的 egui 原生控件差别很大）：
//
//   · **不是卡片**：分组之间没有底色块、没有边框，靠"组名 + 一条灰线"分节
//   · **组头**：`⌄ 组名` 左对齐，**右侧一个重置按钮**（不是竖线、不是加粗标题）
//   · **参数行**：`标签` 靠左，`值` 靠右偏中（蓝紫色、可拖可点），
//                 最右一个 `◇` 关键帧菱形
//   · **行高紧凑**，鼠标扫过整行微亮
// ══════════════════════════════════════════════════════════════

/// 分组头下面那种**含蓄的灰线**（`PR_组线`，比 `PR_分内线` 暗得多）。
///
/// PR 的属性面板分节靠它，不靠底色块。铺满整宽。
pub fn 细分隔线(ui: &mut egui::Ui) {
    let 全 = ui.max_rect();
    let (rect, _) = ui.allocate_exact_size(egui::vec2(全.width(), 1.0), egui::Sense::hover());
    let 色 = if 深(ui) { PR_组线 } else { LT_组线 };
    ui.painter().rect_filled(
        egui::Rect::from_min_size(
            egui::pos2(全.left(), rect.center().y - 0.5),
            egui::vec2(全.width(), 1.0),
        ),
        0.0,
        色,
    );
}

/// PR 风格的**分组头**：`⌄ 组名` + 右侧重置按钮，下面一条横贯灰线。
///
/// 返回 `(是否展开, 是否点了重置)`。调用方拿到 `展开` 后自己决定画不画内容 ——
/// 这样"折叠"状态由调用方保管（能跟配置一起存盘），而不是藏在 egui 的临时 memory 里。
pub fn 属性组头(ui: &mut egui::Ui, 组名: &str, 展开: bool) -> (bool, bool) {
    let 宽 = ui.available_width();
    let 高 = 24.0;
    let (rect, 响应) =
        ui.allocate_exact_size(egui::vec2(宽, 高), egui::Sense::click());
    let 悬停 = 响应.hovered();

    let 画 = ui.painter_at(rect);
    if 悬停 {
        画.rect_filled(rect, 2.0, 行悬停色(ui));
    }

    // ── 左侧箭头：展开是 ⌄、折叠是 ⌃（用 egui 内置的折叠箭头形状）──
    let 箭头心 = egui::pos2(rect.left() + 11.0, rect.center().y);
    let 半 = 3.6;
    let pts = if 展开 {
        vec![
            egui::pos2(箭头心.x - 半, 箭头心.y - 半 * 0.5),
            egui::pos2(箭头心.x + 半, 箭头心.y - 半 * 0.5),
            egui::pos2(箭头心.x, 箭头心.y + 半 * 0.7),
        ]
    } else {
        vec![
            egui::pos2(箭头心.x - 半 * 0.5, 箭头心.y - 半),
            egui::pos2(箭头心.x - 半 * 0.5, 箭头心.y + 半),
            egui::pos2(箭头心.x + 半 * 0.7, 箭头心.y),
        ]
    };
    画.add(egui::Shape::convex_polygon(
        pts,
        弱文字色(ui),
        egui::Stroke::NONE,
    ));

    // ── 组名 ──
    画.text(
        egui::pos2(rect.left() + 22.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        组名,
        egui::FontId::proportional(13.0),
        组名色(ui),
    );

    // ── 右侧「重置」圆形箭头（和 PR 一致：一个带箭头的圆圈）──
    let 重置心 = egui::pos2(rect.right() - 14.0, rect.center().y);
    let 重置框 = egui::Rect::from_center_size(重置心, egui::vec2(20.0, 20.0));
    let 重置响应 = ui.interact(重置框, ui.id().with(("重置", 组名)), egui::Sense::click());
    let 重置色 = if 重置响应.hovered() {
        文字色(ui)
    } else {
        菱形色(ui)
    };
    // 圆环
    画.circle_stroke(重置心, 5.2, egui::Stroke::new(1.2, 重置色));
    // 环上的小箭头（朝左上）
    画.add(egui::Shape::convex_polygon(
        vec![
            egui::pos2(重置心.x - 5.6, 重置心.y - 3.4),
            egui::pos2(重置心.x - 5.6, 重置心.y + 0.6),
            egui::pos2(重置心.x - 1.6, 重置心.y - 3.4),
        ],
        重置色,
        egui::Stroke::NONE,
    ));

    // ── 下面一条横贯灰线 ──
    let (线框, _) = ui.allocate_exact_size(egui::vec2(宽, 1.0), egui::Sense::hover());
    let 组线 = if 深(ui) { PR_组线 } else { LT_组线 };
    ui.painter().rect_filled(
        egui::Rect::from_min_size(
            egui::pos2(rect.left(), 线框.center().y),
            egui::vec2(宽, 1.0),
        ),
        0.0,
        组线,
    );

    (响应.clicked() && !重置响应.hovered(), 重置响应.clicked())
}

/// PR 风格的**参数行**：`标签` … `值` … `◇`。
///
/// `值` **只支持左右拖动改数值**（PR 的做法）—— 双击输入框已去掉。
/// 返回 `(新值, 是否有变化)`。
///
/// * `范围`：拖动的上下限
/// * `后缀`：显示在数值后面的单位（如 ` %`、` 帧`）
/// * `小数位`：显示精度；`0` 表示整数
/// * `可关键帧`：最右是否画 `◇`（我们的参数暂时都不支持关键帧，
///   画出来是为了**对齐 PR 的版式**，视觉上一行三列才像属性面板）
pub fn 属性行(
    ui: &mut egui::Ui,
    标签: &str,
    值: &mut f32,
    范围: std::ops::RangeInclusive<f32>,
    后缀: &str,
    小数位: usize,
    可关键帧: bool,
    行提示: &str,
) -> bool {
    属性行内(ui, 标签, 值, 范围, 后缀, 小数位, 可关键帧, false, 行提示)
}

/// 同 [`属性行`]，但多一个「对数」开关 —— 给跨数量级的阈值用（如冻结阈值 0.005~0.5）。
pub fn 属性行对数(
    ui: &mut egui::Ui,
    标签: &str,
    值: &mut f32,
    范围: std::ops::RangeInclusive<f32>,
    后缀: &str,
    小数位: usize,
    可关键帧: bool,
    行提示: &str,
) -> bool {
    属性行内(ui, 标签, 值, 范围, 后缀, 小数位, 可关键帧, true, 行提示)
}

/// **只读参数行**：显示「标签 … 值」但不接受任何修改（用于已定稿锁定的参数）。
///
/// 与 [`属性行`] 同一套几何（标签左 26px、值右对齐「数值列」），但：
/// * 值区无拖拽、无单击编辑、无关键帧菱形；
/// * 值用「禁用色」显示（锁定感），悬停只弹 tooltip（不画悬停底色）。
///
/// 用途：把「已定稿、不开放修改」的参数从"看不见"变成"看得见但锁着"——
/// 用户能看到引擎实际在用什么（如跳帧抽样步长 k=1）。
pub fn 属性只读行(ui: &mut egui::Ui, 标签: &str, 值显示: &str, 行提示: &str) {
    let 宽 = ui.available_width();
    let (rect, 行响应) = ui.allocate_exact_size(egui::vec2(宽, 属性行高), egui::Sense::hover());
    if !行提示.is_empty() {
        行响应.clone().on_hover_text(行提示);
    }
    ui.painter().text(
        egui::pos2(rect.left() + 26.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        标签,
        egui::FontId::proportional(12.5),
        弱文字色(ui),
    );
    // 值右对齐到与「属性行（无关键帧）」一致的数值列（right − 8 − 6）
    ui.painter().text(
        egui::pos2(rect.right() - 14.0, rect.center().y),
        egui::Align2::RIGHT_CENTER,
        值显示,
        egui::FontId::proportional(12.0),
        禁用文字色(ui),
    );
}

/// **下载进度条** —— 图形化「下载中 x.x / y.y MB（NN%）」。
///
/// * `总 == 0`（大小未知）时不画：调用方自行退化为文字 / 转圈；
/// * 填充色取主题蓝（`selection.bg_fill`），与自检页进度条同款几何；
/// * **断点续传时「已」从断点起跳** —— 进度条天然把"不是从 0 开始"显示出来。
pub fn 下载进度条(ui: &mut egui::Ui, 已: u64, 总: u64) {
    if 总 == 0 {
        return;
    }
    const MB: f64 = 1048576.0;
    let 比例 = (已 as f64 / 总 as f64).clamp(0.0, 1.0) as f32;
    ui.add(
        egui::ProgressBar::new(比例)
            .desired_width(220.0)
            .text(format!(
                "下载中 {:.1} / {:.1} MB（{:.0}%）",
                已 as f64 / MB,
                总 as f64 / MB,
                比例 * 100.0
            )),
    );
}

#[allow(clippy::too_many_arguments)]
fn 属性行内(
    ui: &mut egui::Ui,
    标签: &str,
    值: &mut f32,
    范围: std::ops::RangeInclusive<f32>,
    后缀: &str,
    小数位: usize,
    可关键帧: bool,
    对数: bool,
    行提示: &str,
) -> bool {
    let 宽 = ui.available_width();
    let (rect, 行响应) = ui.allocate_exact_size(egui::vec2(宽, 属性行高), egui::Sense::hover());
    // 行提示 = 浮层 tooltip（用户要求：说明一律走浮层，不在面板上铺文本）
    if !行提示.is_empty() {
        行响应.clone().on_hover_text(行提示);
    }

    // 三列锚点：标签左对齐 / 值右对齐到「菱形左边 26px」/ 菱形贴最右
    let 菱形区 = if 可关键帧 { 22.0 } else { 8.0 };
    let 值右边 = rect.right() - 菱形区 - 6.0;
    let 值左边 = rect.left() + 26.0; // 跟组名的缩进一致

    // 后缀（` s` / ` 帧`）单独占一列，画在数值右侧 —— 拼进字符串会让
    // 不同单位长度的行数字列参差不齐（"0.5 s" 与 "4 帧" 对不上）。
    let 后后缀宽 = if 后缀.is_empty() { 0.0 } else { 16.0 };
    let 数字右边 = 值右边 - 后后缀宽;

    // ── 值：一块可拖动的区域 ──
    let 值宽 = (值右边 - 值左边).max(60.0);
    let 值框 = egui::Rect::from_min_size(
        egui::pos2(值左边, rect.top()),
        egui::vec2(值宽, rect.height()),
    );

    // ⚠️ **绘制顺序**：底色必须在文字**之前**画。
    //    原来是「标签 → 数值 → 悬停底色 → 重画数值」，那条 `rect_filled` 落在
    //    最后，把**标签**整块盖住了 —— 用户反馈「参数 hover 时遮挡 UI」。
    //    现在改成：① 悬停底色 ② 标签 ③ 数值，一次画对，不需要任何重画。
    if 行响应.hovered() || 行响应.dragged() {
        ui.painter()
            .rect_filled(rect.expand2(egui::vec2(-2.0, 0.0)), 2.0, 行悬停色(ui));
    }

    // ── 标签 ──
    ui.painter().text(
        egui::pos2(rect.left() + 26.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        标签,
        egui::FontId::proportional(12.5),
        弱文字色(ui),
    );

    // ── 值：可拖动改 + 单击原地键入 ──
    //
    // PR 的数值是「横拖 = 连续调」「点一下 = 直接键入精确值」两套并存。
    // 之前只做了拖 —— 用户点一下毫无反应，就会觉得「参数根本改不了」。
    let 值id = ui.id().with(("属性值", 标签));
    let 编辑id = ui.id().with(("属性值编辑", 标签));
    let 在编辑 = ui.memory(|m| m.has_focus(编辑id));

    let mut 变了 = false;
    // 编辑态下**不要再抢交互**，否则 TextEdit 收不到点击与按键
    let 悬停或拖动 = if 在编辑 {
        false
    } else {
        let r = ui.interact(值框, 值id, egui::Sense::click_and_drag());
        // 拖动改值：PR 的横向拖 = 按像素增减
        if r.dragged() {
            let d = r.drag_delta().x;
            if d != 0.0 {
                let (lo, hi) = (*范围.start(), *范围.end());
                let 步 = (hi - lo) * 0.004; // 拖 250px 走完全程
                let 新 = (*值 + d * 步).clamp(lo, hi);
                if 新 != *值 {
                    *值 = 新;
                    变了 = true;
                }
            }
        }
        // ⚠️ 这里**故意不改鼠标样式**（曾经 hover/拖动时设 ResizeHorizontal）：
        //    一改光标，这一行的「说明」浮层就不出了 —— 用户实测反馈"会影响说明"。
        //    拖动改值的手感不靠光标提示，靠行内数值随拖动实时变化。
        // 单击（没拖动）→ 进编辑：把当前值灌进临时缓冲并聚焦
        if r.clicked() {
            let 文 = 数字文本(*值, 小数位, 对数);
            ui.data_mut(|d| d.insert_temp(编辑id, 文.clone()));
            // 一进编辑就**整段选中**（PR / AE 的数值框行为）。
            // 不只为了手感：右对齐的小框里，如果光标被点到字符串中间，
            // 后半截会被挤出可视区（实测截图就是这个症状）；
            // 全选之后文本整体反色显示，敲字直接覆盖旧值，也就不存在挤没的问题。
            let mut 态 = egui::text_edit::TextEditState::load(ui.ctx(), 编辑id).unwrap_or_default();
            态.cursor.set_char_range(Some(egui::text::CCursorRange::two(
                egui::text::CCursor::new(0),
                egui::text::CCursor::new(文.chars().count()),
            )));
            态.store(ui.ctx(), 编辑id);
            ui.memory_mut(|m| m.request_focus(编辑id));
        }
        r.hovered() || r.dragged()
    };

    let 弱 = 弱文字色(ui);

    if 在编辑 {
        // ── 编辑态：原地换成输入框 ──
        //
        // ⚠️ 早期版本把框铺满整条「值列」（从缩进一路拉到菱形前）。
        //    常态下一个 `0.05` 只占 ~30px，一点击突然变成 230px 的大方块 ——
        //    用户反馈「输入框大小不对」。现在改成**跟着文本走的小框**：
        //    宽 = 文本实测宽 + 内边距，右边缘对齐「数字列」；
        //    高压到「行高 − 8」并垂直居中。视觉上就是数字原地变成一块小格子。
        let 字体 = egui::FontId::proportional(12.5);
        let mut 文本 = ui
            .data(|d| d.get_temp::<String>(编辑id))
            .unwrap_or_else(|| 数字文本(*值, 小数位, 对数));
        let 文字宽 = ui.ctx().fonts_mut(|f| {
            f.layout(文本.clone(), 字体.clone(), 数值色(ui), f32::INFINITY)
                .rect
                .width()
        });
        // 内边距刻意做成**左右不等**：右对齐时输入光标画在文本末尾，
        // 若右侧只留 4px，光标会正好压在内边界上、跟 1px 边框糊成一条亮线
        // （实测截图就是这么糊的）。右边留 8px，光标落回框内。
        let 左内 = 4.0_f32;
        let 右内 = 7.0_f32;
        // ⚠️ 框宽**只贴着文本**（用户 2026-10-11 反馈「参数项的输入框太长」）。
        //    原来 `clamp(48.0, 最宽)` 的下限 48 太宽：常态值 `0.05` 才 ~26px 宽，
        //    一进编辑就变成 48px 的大方块；而 `最宽` 又一路拉到值列左边缘，
        //    于是**值越长框越宽**（`0.05` 小框、`14900` 变成 80px 长条）——
        //    一列数字忽大忽小，整列视觉全是跳的。
        //    现在下限收到 30（够放 `0.05` + 光标）、上限收到 96
        //    （超长的值会横向滚动，但我们的值最多 4 位数，实际到不了）。
        let 最宽 = 96.0_f32.min((数字右边 + 右内 - 值左边).max(30.0));
        let 框宽 = (文字宽 + 左内 + 右内).clamp(30.0, 最宽);
        let 框高 = (rect.height() - 8.0).max(16.0);
        let 框 = egui::Rect::from_min_size(
            // 右边缘 = 数字列 + 右内边距 ⇒ 框内文本的右端正好落在原数字位上，点了不跳
            egui::pos2(数字右边 + 右内 - 框宽, rect.center().y - 框高 * 0.5),
            egui::vec2(框宽, 框高),
        );
        let 边距 = egui::Margin {
            left: 左内 as i8,
            right: 右内 as i8,
            top: 1,
            bottom: 1,
        };
        let 编辑响应 = ui.put(
            框,
            egui::TextEdit::singleline(&mut 文本)
                .id(编辑id)
                .horizontal_align(egui::Align::RIGHT)
                .vertical_align(egui::Align::Center)
                .font(字体)
                .text_color(数值色(ui))
                .margin(边距)
                // ⚠️ 一旦给了自定义 `frame`，TextEdit 就**不再**拿 `margin` 当外框
                //    内边距了（源码 text_edit/builder.rs：
                //    `frame.unwrap_or_else(|| Frame::new().inner_margin(margin))`），
                //    必须自己补上 `inner_margin`，否则字会顶着边框。
                .frame(
                    egui::Frame::NONE
                        .inner_margin(边距)
                        .fill(控件色(ui))
                        .stroke(egui::Stroke::new(1.0, 焦点色(ui)))
                        .corner_radius(3),
                )
                .desired_width(框宽 - 左内 - 右内),
        );
        ui.data_mut(|d| d.insert_temp(编辑id, 文本.clone()));

        let 取消 = ui.input(|i| i.key_pressed(egui::Key::Escape));
        let 回车 = ui.input(|i| i.key_pressed(egui::Key::Enter));
        if 取消 {
            // Esc = 放弃本次输入，原值不动
            ui.memory_mut(|m| m.surrender_focus(编辑id));
        } else if 回车 || 编辑响应.lost_focus() {
            // 回车 / 点到别处 = 提交（解析失败就当没改过）
            if let Ok(新) = 文本.trim().parse::<f32>() {
                let 新 = 新.clamp(*范围.start(), *范围.end());
                if 新 != *值 {
                    *值 = 新;
                    变了 = true;
                }
            }
            ui.memory_mut(|m| m.surrender_focus(编辑id));
        }
    } else {
        // 常态：数字右对齐到「数字列」，后缀另起一列 —— 保证不同单位的行也整齐
        ui.painter().text(
            egui::pos2(数字右边, rect.center().y),
            egui::Align2::RIGHT_CENTER,
            数字文本(*值, 小数位, 对数),
            egui::FontId::proportional(12.5),
            if 悬停或拖动 { 强调字色(ui) } else { 数值色(ui) },
        );
    }
    if !后缀.is_empty() {
        ui.painter().text(
            egui::pos2(值右边, rect.center().y),
            egui::Align2::RIGHT_CENTER,
            后缀.trim_start(),
            egui::FontId::proportional(11.5),
            弱,
        );
    }

    // ── 关键帧菱形 ──
    if 可关键帧 {
        let 心 = egui::pos2(rect.right() - 12.0, rect.center().y);
        let r = 4.0;
        ui.painter().add(egui::Shape::closed_line(
            vec![
                egui::pos2(心.x, 心.y - r),
                egui::pos2(心.x + r, 心.y),
                egui::pos2(心.x, 心.y + r),
                egui::pos2(心.x - r, 心.y),
            ],
            egui::Stroke::new(1.0, 菱形色(ui)),
        ));
    }

    变了
}

/// PR 风格的**下拉行**：`标签` … 右侧一个下拉框（PR 里编码器/预设/格式都是这种）。
///
/// 比 [`属性开关`] 好在**选项数不限**（编码器常有 4~6 个），
/// 且能在下拉项上挂各自的说明（`说明` 与 `选项` 等长，可省略）。
///
/// `禁用` 的语义与 [`属性开关`] 完全一致：整行置灰、点击递不进来
/// （`Sense::hover()` 而非 click），**浮层照常弹** —— 原因由调用方拼进 `行提示`；
/// 且禁用时调用方应传**实际生效值**当 `当前`，别显示「用户存的值」。
///
/// `禁项` = 个别选项的下标列表，命中的选项在弹层里**置灰**（点不着，
/// 但各自的说明照常弹）—— 用于「功能已列队、尚未接入」的档位（如 DLSS）。
///
/// 返回被选中的下标（没改、或禁用时返回 `None`）。
#[allow(clippy::too_many_arguments)]
pub fn 属性下拉(
    ui: &mut egui::Ui,
    标签: &str,
    选项: &[&str],
    当前: usize,
    说明: &[&str],
    行提示: &str,
    禁用: bool,
    禁项: &[usize],
) -> Option<usize> {
    let 宽 = ui.available_width();
    let (rect, 行响应) = ui.allocate_exact_size(egui::vec2(宽, 属性行高), egui::Sense::hover());
    // 行提示 = 浮层 tooltip（说明一律走浮层，不在面板上铺文本）
    if !行提示.is_empty() {
        行响应.clone().on_hover_text(行提示);
    }
    // 置灰行不画悬停底色 —— 它不该对悬停做反应（但 tooltip 照弹）
    if 行响应.hovered() && !禁用 {
        ui.painter()
            .rect_filled(rect.expand2(egui::vec2(-2.0, 0.0)), 2.0, 行悬停色(ui));
    }

    ui.painter().text(
        egui::pos2(rect.left() + 26.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        标签,
        egui::FontId::proportional(12.5),
        if 禁用 { 禁用文字色(ui) } else { 弱文字色(ui) },
    );

    let 钮宽 = 168.0;
    let 框 = egui::Rect::from_min_size(
        egui::pos2(rect.right() - 8.0 - 钮宽, rect.center().y - 16.0),
        egui::vec2(钮宽, 32.0),
    );
    let id = ui.id().with(("下拉", 标签));
    // 禁用的行只留 hover 感知（tooltip 用），点击根本递不到这里
    let 响应 = ui.interact(
        框,
        id,
        if 禁用 { egui::Sense::hover() } else { egui::Sense::click() },
    );

    // 底 + 描边 + 文字 + 右侧小三角
    let 控件底 = 控件色(ui);
    let 悬停底 = if 深(ui) { PR_悬停 } else { LT_悬停 };
    ui.painter().rect_filled(
        框,
        3.0,
        if 响应.hovered() && !禁用 { 悬停底 } else { 控件底 },
    );
    ui.painter()
        .rect_stroke(框, 3.0, egui::Stroke::new(1.0, 描边色(ui)), egui::StrokeKind::Inside);
    let cur = 当前.min(选项.len().saturating_sub(1));
    let 弱 = 弱文字色(ui);
    ui.painter().text(
        egui::pos2(框.left() + 8.0, 框.center().y),
        egui::Align2::LEFT_CENTER,
        选项.get(cur).copied().unwrap_or("—"),
        egui::FontId::proportional(12.5),
        if 禁用 { 禁用文字色(ui) } else { 文字色(ui) },
    );
    // 下拉三角
    let ax = 框.right() - 12.0;
    let ay = 框.center().y;
    ui.painter().add(egui::Shape::convex_polygon(
        vec![
            egui::pos2(ax - 3.5, ay - 1.6),
            egui::pos2(ax + 3.5, ay - 1.6),
            egui::pos2(ax, ay + 2.4),
        ],
        if 禁用 { 禁用文字色(ui) } else { 弱 },
        egui::Stroke::NONE,
    ));

    // ── 弹层宽度：**贴合选项文字**，不沿用下拉按钮那 132px ──
    //
    // 用户截图反馈：「选项矩形溢出，应该随选项大小」——
    // 原先弹层里写的是 `ui.set_min_width(钮宽)`（跟按钮一样宽），
    // 于是 MP4/MKV 这种两三个字的选项会被撑出一大块空白，
    // 而且弹层还比按钮宽，往右溢出一点。现在按**最长选项的实测像素宽**开弹层。
    let 项字宽 = 选项
        .iter()
        .map(|s| {
            ui.ctx().fonts_mut(|f| {
                f.layout(
                    (*s).to_owned(),
                    egui::FontId::proportional(13.0),
                    文字色(ui),
                    f32::INFINITY,
                )
                .rect
                .width()
            })
        })
        .fold(0.0_f32, f32::max);
    // 左右各留 12px，选项高亮块不会贴着字
    let 项宽 = (项字宽 + 24.0).max(56.0);

    let mut 选中 = None;
    // `Popup::show` 自己会按内容定尺寸；这里只管内容，**不给它按钮宽度**。
    egui::Popup::from_toggle_button_response(&响应)
        .kind(egui::PopupKind::Menu)
        .show(|ui| {
            ui.set_min_width(项宽);
            // 选项行也要跟着放大（用户：选择框大了、选项还是旧样式）
            ui.spacing_mut().interact_size.y = 28.0;
            ui.spacing_mut().item_spacing.y = 3.0;
            ui.spacing_mut().button_padding = egui::vec2(10.0, 6.0);
            ui.style_mut().text_styles.insert(
                egui::TextStyle::Button,
                egui::FontId::proportional(13.0),
            );
            for (i, 名) in 选项.iter().enumerate() {
                let 项禁用 = 禁项.contains(&i);
                let 项响应 = if 项禁用 {
                    // egui 0.36：SelectableLabel 已并入 Button::selectable
                    ui.add_enabled(false, egui::Button::selectable(false, *名))
                } else {
                    ui.selectable_label(i == cur, *名)
                };
                if 项响应
                    .on_hover_text(说明.get(i).copied().unwrap_or(""))
                    .clicked()
                    && !项禁用
                {
                    选中 = Some(i);
                    ui.close();
                }
            }
        });
    选中
}


/// PR 风格的**开关行**：`标签` … 右侧一个「填充/适合」那种小胶囊按钮组。
///
/// `禁用` = 这一行当前**开了也用不了**（结构性限制，不是性能建议）：
/// 整行置灰、按钮连点击感知都不给（不是「点了返回 None」，是「点不到」），
/// 但**浮层照常弹出** —— 用户得知道为什么不能开，原因由调用方拼进 `行提示`。
///
/// ⚠️ 禁用时调用方传的 `当前` 应传**实际生效值**而不是「用户存的值」，
/// 否则置灰行显示「开」而引擎跑的是「关」，那是另一种莫名其妙。
///
/// 返回被点中的选项下标（没点、或禁用时返回 `None`）。
pub fn 属性开关(
    ui: &mut egui::Ui,
    标签: &str,
    选项: &[&str],
    当前: usize,
    行提示: &str,
    禁用: bool,
) -> Option<usize> {
    let 宽 = ui.available_width();
    let (rect, 行响应) = ui.allocate_exact_size(egui::vec2(宽, 属性行高), egui::Sense::hover());
    // 行提示 = 浮层 tooltip（说明一律走浮层，不在面板上铺文本）
    if !行提示.is_empty() {
        行响应.clone().on_hover_text(行提示);
    }
    // 底色先画（同 `属性行内`：底色画在文字之后会把标签盖住）
    // 置灰行不画悬停底色 —— 它不该对悬停做反应（但 tooltip 照弹）
    if 行响应.hovered() && !禁用 {
        ui.painter()
            .rect_filled(rect.expand2(egui::vec2(-2.0, 0.0)), 2.0, 行悬停色(ui));
    }

    ui.painter().text(
        egui::pos2(rect.left() + 26.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        标签,
        egui::FontId::proportional(12.5),
        if 禁用 { 禁用文字色(ui) } else { 弱文字色(ui) },
    );

    // 从右边往左排按钮
    let n = 选项.len().max(1);
    let 钮宽 = 52.0;
    let 间距 = 6.0;
    let 总宽 = 钮宽 * n as f32 + 间距 * (n - 1) as f32;
    let mut x = rect.right() - 8.0 - 总宽;
    let mut 命中 = None;

    let 控件底 = 控件色(ui);
    let 悬停底 = if 深(ui) { PR_悬停 } else { LT_悬停 };
    let 激活底 = if 深(ui) { PR_激活 } else { LT_激活 };
    let 描边 = 描边色(ui);
    let 正文 = 文字色(ui);
    let 弱 = 弱文字色(ui);
    let 禁用字 = 禁用文字色(ui);

    for (i, 名) in 选项.iter().enumerate() {
        let 框 = egui::Rect::from_min_size(
            egui::pos2(x, rect.center().y - 9.0),
            egui::vec2(钮宽, 18.0),
        );
        // 禁用的行只留 hover 感知（tooltip 用），点击根本递不到调用方
        let 响应 = ui.interact(
            框,
            ui.id().with(("开关", 标签, i)),
            if 禁用 { egui::Sense::hover() } else { egui::Sense::click() },
        );
        // 置灰时「选中态」也不画 —— 那一抹蓝紫是「可操作」的信号，
        //  inert 的行不该有。两个钮一样暗，整行读作「用不了」。
        let 选中 = i == 当前 && !禁用;
        let 底 = if 选中 {
            激活底
        } else if 响应.hovered() && !禁用 {
            悬停底
        } else {
            控件底
        };
        ui.painter().rect_filled(框, 3.0, 底);
        if 选中 {
            ui.painter()
                .rect_stroke(框, 3.0, egui::Stroke::new(1.0, 描边), egui::StrokeKind::Inside);
        }
        ui.painter().text(
            框.center(),
            egui::Align2::CENTER_CENTER,
            名,
            egui::FontId::proportional(12.0),
            if 禁用 { 禁用字 } else if 选中 { 正文 } else { 弱 },
        );
        if 响应.clicked() {
            命中 = Some(i);
        }
        x += 钮宽 + 间距;
    }
    命中
}

/// PR 风格的**文本行**：`标签` … 右侧可编辑文本（常态显示为普通文字，双击才出框）。
///
/// PR 的"输出名称"这类字段平时就是一行白字，点进去才变成输入框 ——
/// 一路摆着个带边框的 `TextEdit` 会立刻出戏。
pub fn 属性文本行(ui: &mut egui::Ui, 标签: &str, 值: &mut String) {
    let 宽 = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(egui::vec2(宽, 属性行高), egui::Sense::hover());
    ui.painter().text(
        egui::pos2(rect.left() + 26.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        标签,
        egui::FontId::proportional(12.5),
        弱文字色(ui),
    );

    // 值 = **常态可编辑**的输入框（2026-10-19 用户定：背景黑色、常态显示）。
    //
    // ⚠️ 旧版是"点一下才把它换成 TextEdit"，用户反馈「文件名无法修改」——
    // 那套靠 `interact` + `request_focus` 再下一帧 `put` 的做法太脆（焦点
    // 要跨帧传递）。现在直接常驻一个 TextEdit：点进去就能打字，没有状态机。
    // 左边界要给标签让位（"输出文件名" 5 字 ≈ 65px，26 起步 → 128 留足）
    let 左 = (rect.left() + 128.0).min(rect.right() - 120.0);
    let 右 = rect.right() - 8.0;
    let 框高 = 32.0_f32.min(rect.height() - 2.0);
    let 框 = egui::Rect::from_min_size(
        egui::pos2(左, rect.center().y - 框高 * 0.5),
        egui::vec2((右 - 左).max(80.0), 框高),
    );
    let 边距 = egui::Margin {
        left: 10,
        right: 8,
        top: 2,
        bottom: 2,
    };
    let 编辑id = ui.id().with(("属性文本", 标签));
    let 聚焦 = ui.memory(|m| m.has_focus(编辑id));
    ui.put(
        框,
        egui::TextEdit::singleline(值)
            .id(编辑id)
            // 用户定 2026-10-19：文本**靠左**（跟选择框一致，右对齐像数值列）
            .vertical_align(egui::Align::Center)
            .font(egui::FontId::proportional(12.5))
            .text_color(数值色(ui))
            .frame(
                egui::Frame::NONE
                    .inner_margin(边距)
                    // 用户定 2026-10-19：输入框底色**黑色**（不是控件的灰）
                    .fill(egui::Color32::from_rgb(0x08, 0x08, 0x08))
                    .stroke(egui::Stroke::new(
                        1.0,
                        if 聚焦 { 焦点色(ui) } else { 描边色(ui) },
                    ))
                    .corner_radius(3),
            )
            .desired_width((框.width() - 14.0).max(40.0)),
    );
    // Enter / Esc 收键盘（单击别处也会自动失焦）
    if 聚焦 && ui.input(|i| i.key_pressed(egui::Key::Enter) || i.key_pressed(egui::Key::Escape))
    {
        ui.memory_mut(|m| m.surrender_focus(编辑id));
    }
}

/// 把参数值转成显示文本（**不含后缀** —— 后缀由调用方单独画在一列）。
fn 数字文本(v: f32, 小数位: usize, 对数: bool) -> String {
    if 对数 {
        // 跨数量级用 3 位有效数字更好读（0.005 / 0.05 / 0.5）
        有效数字(v)
    } else if 小数位 == 0 {
        format!("{}", v as i64)
    } else {
        format!("{:.*}", 小数位, v)
    }
}

/// `0.005` / `0.05` / `0.5` 这种跨数量级的数，用 3 位有效数字显示，避免出现 `0.005000`。
fn 有效数字(v: f32) -> String {
    let 量级 = v.abs().log10().floor() as i32;
    // 大数（>=100）不带小数，小数按量级给 3 位有效数字
    if 量级 >= 2 {
        format!("{}", v.round() as i64)
    } else if 量级 >= 0 {
        format!("{:.*}", (2 - 量级).max(0) as usize, v)
    } else {
        let 位 = (-量级 + 2) as usize;
        let s = format!("{:.*}", 位, v);
        // 去掉尾随 0
        let s = s.trim_end_matches('0').trim_end_matches('.');
        s.to_string()
    }
}

/// 把主题应用到 Context。
///
/// egui 0.36 是「按主题存 style」的（`ctx.style()` / `set_style()` 已经没了），
/// 所以要**先切主题偏好，再往对应主题里塞 visuals**，最后统一调间距。
pub fn 应用(ctx: &egui::Context, 深色: bool) {
    if 深色 {
        ctx.set_theme(egui::ThemePreference::Dark);
        ctx.set_visuals_of(egui::Theme::Dark, pr_dark());
    } else {
        ctx.set_theme(egui::ThemePreference::Light);
        ctx.set_visuals_of(egui::Theme::Light, pr_light());
    }
    ctx.all_styles_mut(|style| {
        // PR 的整体密度偏紧凑
        style.spacing.item_spacing = egui::vec2(6.0, 4.0);
        style.spacing.button_padding = egui::vec2(7.0, 3.0);
        style.spacing.menu_margin = egui::Margin::same(6);

        // ⚠️ 全工程的「说明」一律走浮层 tooltip（面板上不铺文本），
        //    而 egui 默认要**鼠标停稳 0.5 秒**才弹浮层 —— 用户快速划过时
        //    会以为「提示没出现」。这里把延迟清零、并允许鼠标在动时就弹，
        //    做到「悬停即见」。
        style.interaction.tooltip_delay = 0.0;
        style.interaction.show_tooltips_only_when_still = false;

        // ── **控件外观统一**（2026-10-21 用户要求）──
        // 按钮 / 输入框 / 下拉 / 滑块……全部走同一套：圆角 4、内边距 9×4、交互高 26。
        // 以前各控件用的是 egui 默认值，圆角/密度不一致，看起来"东一块西一块"。
        let 圆角 = egui::CornerRadius::same(4);
        style.visuals.widgets.noninteractive.corner_radius = 圆角;
        style.visuals.widgets.inactive.corner_radius = 圆角;
        style.visuals.widgets.hovered.corner_radius = 圆角;
        style.visuals.widgets.active.corner_radius = 圆角;
        style.visuals.widgets.open.corner_radius = 圆角;
        style.spacing.button_padding = egui::vec2(9.0, 4.0);
        style.spacing.interact_size.y = 26.0;
    });
}

// ══════════════════════════ 测试：参数值「单击改值」 ══════════════════════════
//
// `属性行` 的数值以前**只能横向拖动**改，用户点一下毫无反应，体感就是
// 「参数根本改不了」。这里用无头 egui 注入真实指针 / 键盘事件，把
// 「单击 → 进编辑 → 键入 → 回车提交」整条路径跑一遍，防止以后又退化回拖拽-only。
#[cfg(test)]
mod 参数值点击测试 {
    use super::*;

    /// 行内数值框的中点：行从 (0,0) 开始、宽 300，
    /// 值区 = `left+26 .. right-22(菱形)-6`。
    fn 数值中点() -> egui::Pos2 {
        let 右 = 300.0 - 22.0 - 6.0;
        egui::pos2((26.0 + 右) / 2.0, 属性行高 / 2.0)
    }

    fn 跑一帧(ctx: &egui::Context, 值: &mut f32, 事件: Vec<egui::Event>) {
        let 输入 = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(400.0, 300.0),
            )),
            events: 事件,
            ..Default::default()
        };
        let mut 输出 = ctx.run_ui(输入, |ui| {
            let (rect, _) =
                ui.allocate_exact_size(egui::vec2(300.0, 属性行高), egui::Sense::hover());
            let mut 子 = ui.new_child(egui::UiBuilder::new().max_rect(rect));
            属性行(&mut 子, "测试值", 值, 0.0..=1.0, "", 2, true, "");
        });
        // 无头测试没有渲染后端，纹理增量必须自己清掉（否则 drop 时会 panic）
        输出.textures_delta.clear();
    }

    fn 鼠标(p: egui::Pos2, pressed: bool) -> egui::Event {
        egui::Event::PointerButton {
            pos: p,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Default::default(),
        }
    }

    fn 按键(key: egui::Key, modifiers: egui::Modifiers) -> egui::Event {
        egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers,
        }
    }

    #[test]
    fn 单击数值_键入并回车能改值() {
        let ctx = egui::Context::default();
        let mut 值: f32 = 0.05;
        let p = 数值中点();

        跑一帧(&ctx, &mut 值, vec![]); // 布局
        跑一帧(&ctx, &mut 值, vec![egui::Event::PointerMoved(p)]);
        跑一帧(&ctx, &mut 值, vec![鼠标(p, true)]);
        跑一帧(&ctx, &mut 值, vec![鼠标(p, false)]); // 抬起 → clicked()
        跑一帧(&ctx, &mut 值, vec![]); // 编辑器出现并聚焦
        跑一帧(&ctx, &mut 值, vec![按键(egui::Key::A, egui::Modifiers::COMMAND)]); // 全选
        跑一帧(&ctx, &mut 值, vec![egui::Event::Text("0.42".to_owned())]);
        跑一帧(&ctx, &mut 值, vec![按键(egui::Key::Enter, Default::default())]);
        跑一帧(&ctx, &mut 值, vec![]);

        assert!(
            (值 - 0.42).abs() < 1e-4,
            "单击数值应进入编辑，键入 0.42 回车后值应为 0.42，实际 {值}"
        );
    }

    #[test]
    fn 键入超范围的值会被钳到上限() {
        let ctx = egui::Context::default();
        let mut 值: f32 = 0.05;
        let p = 数值中点();

        跑一帧(&ctx, &mut 值, vec![]);
        跑一帧(&ctx, &mut 值, vec![egui::Event::PointerMoved(p)]);
        跑一帧(&ctx, &mut 值, vec![鼠标(p, true)]);
        跑一帧(&ctx, &mut 值, vec![鼠标(p, false)]);
        跑一帧(&ctx, &mut 值, vec![]);
        跑一帧(&ctx, &mut 值, vec![按键(egui::Key::A, egui::Modifiers::COMMAND)]);
        跑一帧(&ctx, &mut 值, vec![egui::Event::Text("99".to_owned())]);
        跑一帧(&ctx, &mut 值, vec![按键(egui::Key::Enter, Default::default())]);
        跑一帧(&ctx, &mut 值, vec![]);

        assert!((值 - 1.0).abs() < 1e-4, "99 应被钳到范围上限 1.0，实际 {值}");
    }
}

// ══════════════════════════════ 测试：开关行的「置灰」 ══════════════════════════
//
// 2026-10-12：流水线 / 切点吸附在结构性不满足时整行置灰。
// 置灰必须是**点不到**，不是「点了返回 None 但看着还能点」——
// 后者的体感就是「设了没生效」，正是这次要消灭的东西。
#[cfg(test)]
mod 开关置灰测试 {
    use super::*;

    /// 「开」钮的中点：行宽 300，两钮各 52 宽、间距 6，从右往左排。
    fn 开钮中点() -> egui::Pos2 {
        let 总宽 = 52.0 * 2.0 + 6.0;
        let x = 300.0 - 8.0 - 总宽 + 52.0 / 2.0;
        egui::pos2(x, 属性行高 / 2.0)
    }

    // 复刻 `参数值点击测试` 里的鼠标助手（两个 mod 保持独立，不互相拆私有项）
    fn 鼠标(p: egui::Pos2, pressed: bool) -> egui::Event {
        egui::Event::PointerButton {
            pos: p,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Default::default(),
        }
    }

    fn 跑一帧(
        ctx: &egui::Context,
        禁用: bool,
        当前: usize,
        事件: Vec<egui::Event>,
    ) -> Option<usize> {
        let 输入 = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(400.0, 300.0),
            )),
            events: 事件,
            ..Default::default()
        };
        let mut 选中 = None;
        let mut 输出 = ctx.run_ui(输入, |ui| {
            let (rect, _) =
                ui.allocate_exact_size(egui::vec2(300.0, 属性行高), egui::Sense::hover());
            let mut 子 = ui.new_child(egui::UiBuilder::new().max_rect(rect));
            选中 = 属性开关(&mut 子, "测试开关", &["开", "关"], 当前, "", 禁用);
        });
        // 无头测试没有渲染后端，纹理增量必须自己清掉（否则 drop 时会 panic）
        输出.textures_delta.clear();
        选中
    }

    /// 在指定位置完成一次「移动 → 按下 → 抬起」。
    fn 点一下(ctx: &egui::Context, 禁用: bool, 当前: usize, p: egui::Pos2) -> Option<usize> {
        跑一帧(ctx, 禁用, 当前, vec![]); // 布局
        跑一帧(ctx, 禁用, 当前, vec![egui::Event::PointerMoved(p)]);
        跑一帧(ctx, 禁用, 当前, vec![鼠标(p, true)]);
        跑一帧(ctx, 禁用, 当前, vec![鼠标(p, false)]) // 抬起 → clicked()
    }

    /// 核心断言：置灰 = 点不到（不是点了没反应，是点击感知都没给）。
    #[test]
    fn 置灰行点不到() {
        let ctx = egui::Context::default();
        assert!(
            点一下(&ctx, true, 1, 开钮中点()).is_none(),
            "置灰的开关行不该把点击递给调用方"
        );
    }

    /// 回归护栏：新增的 `禁用` 参数不许把正常行的点击弄坏。
    #[test]
    fn 正常行照样点得动() {
        let ctx = egui::Context::default();
        assert_eq!(
            点一下(&ctx, false, 1, 开钮中点()),
            Some(0),
            "不禁用的行必须照常返回被点中的下标"
        );
    }
}

/// 应用内子窗口的统一外观（2026-10-20 用户：「所有子窗口换新外观」）。
///
/// 和「新建项目」那个原生窗口一个调子：深底 `#1A1A1A` / 浅底 `#F7F7F7`、
/// 1px 描边、圆角 8、轻阴影。标题栏画在 frame 里，所以也会跟着这个底色。
pub fn 子窗口框(深色: bool) -> egui::Frame {
    // 底色**半透明**（2026-10-20 用户：试试浅色下不要背景、看可读性）——
    // 留着 86% 不透明：能透出一点下面的内容，文字仍然读得清。
    // `ZT_SUB_CLEAR=1` 可以彻底去掉背景（纯实验口）。
    let 全透 = std::env::var("ZT_SUB_CLEAR").is_ok();
    let (底, 边, 影) = if 深色 {
        (
            if 全透 {
                Color32::TRANSPARENT
            } else {
                Color32::from_rgba_unmultiplied(0x1A, 0x1A, 0x1A, 220)
            },
            Color32::from_rgb(0x32, 0x32, 0x32),
            Color32::from_black_alpha(90),
        )
    } else {
        (
            if 全透 {
                Color32::TRANSPARENT
            } else {
                Color32::from_rgba_unmultiplied(0xF7, 0xF7, 0xF7, 220)
            },
            Color32::from_rgb(0xDC, 0xDC, 0xDC),
            Color32::from_black_alpha(28),
        )
    };
    egui::Frame::NONE
        .inner_margin(egui::Margin::same(12))
        .fill(底)
        .stroke(egui::Stroke::new(1.0, 边))
        .corner_radius(egui::CornerRadius::same(8))
        .shadow(egui::epaint::Shadow {
            offset: [0, 6],
            blur: 18,
            spread: 0,
            color: 影,
        })
}

/// 页面底色（开始页「整页统一底」用）：深色 `PR_底` / 浅色 `LT_页底`。
///
/// ⚠️ 页面底色**必须**跟主题走 —— 2026-10-20 修：开始页三个面板都写死
/// `PR_底`，浅色主题下变成"深底 + 深字"，字全看不见。
/// 面板透明度。
///
/// ⚠️ **实测结论（2026-10-20）**：eframe 的 glow 后端**没申请 alpha 通道**，
/// 中间 alpha 会被当成不透明画 —— 所以"调 100 和 255 看起来一样"。
/// 只有 **0**（egui 直接跳过绘制 → 露出 Acrylic）和 **255**（实色）有区别。
/// 想看全透效果用 `ZT_CLEAR=1`。
pub fn 面板透明度() -> u8 {
    std::env::var("ZT_ALPHA")
        .ok()
        .and_then(|v| v.parse::<u8>().ok())
        .unwrap_or_else(|| crate::palette::透明("面板", 232))
}

/// **自绘背景层**（2026-10-20；⚠️ 目前**未使用** —— 面板铺满整个窗口，
/// 不再需要中间层。留着备查）。
#[allow(dead_code)]
///
/// 主窗口的 Acrylic 实测不生效（layered 窗口），所以不指望系统模糊了 ——
/// 自己铺一层可配的底色（`深.背景` / `浅.背景`），面板再按它预混，
/// `透明度.面板` 调小就会向这层靠拢，看上去就是"半透"。
pub fn 背景(深色: bool) -> Color32 {
    if 深色 {
        crate::palette::取("深.背景", Color32::from_rgb(0x16, 0x16, 0x18))
    } else {
        crate::palette::取("浅.背景", Color32::from_rgb(0xF2, 0xF2, 0xF4))
    }
}

/// 面板底（2026-10-20 实测结论）：
///
/// **alpha 在 eframe 的 glow 后端不起作用** —— 帧缓冲没申请 alpha 通道
/// （`egui_glow` / eframe 里都搜不到 `alpha_size`），半透明颜色会被当成不透明画，
/// 所以"透明度 100 和 255 看起来一模一样"。
///
/// 于是这里只有两个选择：
/// * **默认**：实色面板（稳、字清楚，但 Acrylic 被盖住看不见）；
/// * **`ZT_CLEAR=1`**：面板**完全透明**（不铺底）—— Acrylic 的模糊能整块透出来，
///   但文字直接压在模糊背景上，读起来会飘。属于"想看看效果"的实验档。
pub fn 面板底(c: Color32) -> Color32 {
    // 2026-10-20 最终形态：主窗口**不透明**，面板直接渲染实色。
    // （alpha 在无 alpha 通道的 framebuffer 上本来也没用，预混是多余的复杂度）
    Color32::from_rgb(c.r(), c.g(), c.b())
}

/// 浅色面板底（跟深色同一套：直接实色）
pub fn 面板底浅(c: Color32) -> Color32 {
    Color32::from_rgb(c.r(), c.g(), c.b())
}

/// 页底透明度（页面整块底色）—— 略实一点，保住文字可读性
pub fn 页底透明度() -> u8 {
    std::env::var("ZT_ALPHA")
        .ok()
        .and_then(|v| v.parse::<u8>().ok())
        .unwrap_or_else(|| crate::palette::透明("页底", 240))
}

pub fn 页底(深色: bool) -> Color32 {
    // 主窗口 Acrylic：页面底色留一点透明度（alpha 240）
    let c = if 深色 {
        crate::palette::取("深.页底", PR_底)
    } else {
        crate::palette::取("浅.页底", LT_页底)
    };
    // 2026-10-20：不透明窗口，直接实色（不再预混 / 不再响应 ZT_CLEAR）
    Color32::from_rgb(c.r(), c.g(), c.b())
}

/// 子窗口的**位置记忆 id**（拖动时用它存 `ctx.data`，不给每个窗口加字段）。
pub fn 窗口位置id(标题: &str) -> egui::Id {
    egui::Id::new(("子窗口位置", 标题))
}

/// 读窗口记住的位置（没有就返回 `None`，交给 egui 自己摆）。
pub fn 读窗口位置(ctx: &egui::Context, 标题: &str) -> Option<egui::Pos2> {
    ctx.data(|d| d.get_temp::<egui::Pos2>(窗口位置id(标题)))
}

/// **仿 Win11 的窗口标题栏**（2026-10-20）：
/// 标题左对齐 + 右侧一个 ✕；`title_bar(false)` 之后 egui 自己不画标题栏、
/// 也**拖不动**了 —— 拖动在这里自己实现（`drag_delta` 累加进 `ctx.data`）。
///
/// 用法：
/// ```ignore
/// let 位 = theme::读窗口位置(ctx, 标题).unwrap_or(默认);
/// egui::Window::new(标题).title_bar(false).movable(false).current_pos(位)
///     .show(ctx, |ui| {
///         theme::仿原生标题栏(ui, 标题, &mut 开);
///         ...
///     });
/// ```
pub fn 仿原生标题栏(ui: &mut egui::Ui, 标题: &str, 关闭: &mut bool) {
    let 宽 = ui.available_width();
    let (条, 回) = ui.allocate_exact_size(
        egui::vec2(宽, 30.0),
        egui::Sense::click_and_drag(),
    );
    // 拖动：累加进 ctx.data（下一帧 `current_pos` 生效，滞后一帧无感）
    if 回.dragged() {
        let d = 回.drag_delta();
        let id = 窗口位置id(标题);
        let 旧 = ui
            .ctx()
            .data(|m| m.get_temp::<egui::Pos2>(id))
            .unwrap_or(条.min);
        ui.ctx().data_mut(|m| m.insert_temp(id, 旧 + d));
    }
    // 标题（左对齐，像 Win11）
    ui.painter().text(
        egui::pos2(条.left() + 10.0, 条.center().y),
        egui::Align2::LEFT_CENTER,
        标题,
        egui::FontId::proportional(13.0),
        文字色(ui),
    );
    // 右侧 ✕（悬停变红）
    let 钮 = egui::Rect::from_center_size(
        egui::pos2(条.right() - 16.0, 条.center().y),
        egui::vec2(24.0, 22.0),
    );
    let 响应 = ui.interact(钮, egui::Id::new(("子窗口关闭", 标题)), egui::Sense::click());
    if 响应.hovered() {
        ui.painter()
            .rect_filled(钮, 4.0, egui::Color32::from_rgb(0xC4, 0x2B, 0x1C));
    }
    let 叉色 = if 响应.hovered() {
        egui::Color32::WHITE
    } else {
        弱文字色(ui)
    };
    let c = 钮.center();
    for s in [-3.5_f32, 3.5] {
        ui.painter().line_segment(
            [
                egui::pos2(c.x - 4.0, c.y + s),
                egui::pos2(c.x + 4.0, c.y - s),
            ],
            egui::Stroke::new(1.4, 叉色),
        );
    }
    if 响应.clicked() {
        *关闭 = false;
    }
    // 标题栏下一条细分隔（跟着主题）
    ui.painter().hline(
        条.x_range(),
        条.bottom() + 2.0,
        egui::Stroke::new(1.0, 分内线色(ui)),
    );
    ui.add_space(6.0);
}

/// **整行可点**的列表项（2026-10-20）：整行都是热区 + 悬停背景变色。
///
/// 返回 `(响应, 行矩形)`；调用方用 painter 往 `行` 里画文字。
/// ⚠️ 别再用 `ui.horizontal` + `Button`/`label` —— 那两种**只有文字**是热区，
/// 用户点空白处没反应（2026-10-20 的 bug）。
pub fn 列表行(ui: &mut egui::Ui, 高: f32) -> (egui::Response, egui::Rect) {
    let (rect, 回) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), 高),
        egui::Sense::click(),
    );
    if 回.hovered() {
        ui.painter()
            .rect_filled(rect, 4.0, ui.visuals().widgets.hovered.weak_bg_fill);
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    (回, rect)
}

/// **磨砂底**（2026-10-20）：窗口透明时，glow 的 clear 会落成**纯黑**，
/// 把 DWM 的 Acrylic 整个挡住（帧缓冲没有 alpha 通道，透不出去）。
///
/// 所以干脆在"窗口底"和"面板"之间**自己叠一层假的磨砂**：
/// 深/浅底色 + 一层很淡的噪点（模拟磨砂颗粒）。
/// 面板透明（`透明度.面板 = 0`）时露出的就是这层，观感接近毛玻璃。
#[allow(dead_code)]
pub fn 磨砂底(ui: &mut egui::Ui, 深色: bool) {
    let r = ui.max_rect();
    if r.width() <= 0.0 || r.height() <= 0.0 {
        return;
    }
    // ① 底色（比面板深一档，才是"玻璃后面"的感觉）
    ui.painter().rect_filled(
        r,
        0.0,
        crate::palette::取(
            if 深色 { "深.背景" } else { "浅.背景" },
            if 深色 {
                Color32::from_rgb(0x16, 0x16, 0x18)
            } else {
                Color32::from_rgb(0xF2, 0xF2, 0xF4)
            },
        ),
    );
    // ② 噪点：64×64 的平铺纹理，alpha 很低（只是让底色"有颗粒"，不像纯色板）
    let 纹 = 噪点纹理(ui.ctx());
    let 格 = 64.0;
    let uv = egui::Rect::from_min_max(
        egui::pos2(0.0, 0.0),
        egui::pos2(r.width() / 格, r.height() / 格),
    );
    ui.painter().image(
        纹.id(),
        r,
        uv,
        if 深色 {
            Color32::from_white_alpha(10)
        } else {
            Color32::from_black_alpha(10)
        },
    );
}

/// 64×64 的噪点纹理（第一次用时生成，之后复用）
fn 噪点纹理(ctx: &egui::Context) -> egui::TextureHandle {
    let id = egui::Id::new("主题_磨砂噪点");
    if let Some(t) = ctx.data(|d| d.get_temp::<egui::TextureHandle>(id)) {
        return t;
    }
    let mut 种: u32 = 0x9E37_79B9;
    // egui 0.36 的 `ColorImage::new` 收 `Vec<Color32>`（不再是闭包）
    let mut 像素 = Vec::with_capacity(64 * 64);
    for _ in 0..(64 * 64) {
        种 = 种.wrapping_mul(1664525).wrapping_add(1013904223);
        let v = (种 >> 24) as u8;
        像素.push(Color32::from_rgba_unmultiplied(v, v, v, 255));
    }
    let img = egui::ColorImage::new([64, 64], 像素);
    let t = ctx.load_texture("磨砂噪点", img, egui::TextureOptions::NEAREST);
    ctx.data_mut(|d| d.insert_temp(id, t.clone()));
    t
}

/// **原生子窗口：按内容高度自适应**（2026-10-20 用户要求）。
///
/// `内容高` 用 `egui::Frame::show(...).response.rect.height()` 取
/// （`CentralPanel` 会撑满窗口，取不到内容高）。差 > 4px 才发命令，避免抖动。
pub fn 自适应高度(ui: &egui::Ui, 内容高: f32, 最小高: f32) {
    let 目标 = 内容高.max(最小高);
    // ⚠️ **只在"内容高度变了"的时候动窗口**（2026-10-20 修最大化 bug）：
    // 老写法每帧都拿 `inner_rect` 和目标比，用户一最大化就把窗口压回内容高
    // —— 看起来像"最大化没好"。
    let 键 = egui::Id::new(("自适应高度", ui.ctx().viewport_id()));
    let 帧键 = egui::Id::new(("自适应高度_帧", ui.ctx().viewport_id()));
    let 帧: u32 = ui.ctx().data(|d| d.get_temp(帧键)).unwrap_or(0);
    ui.ctx().data_mut(|d| d.insert_temp(帧键, 帧.saturating_add(1)));
    // 前几帧窗口还没完全就绪，命令可能丢 —— 无条件补几次；之后只在内容变化时才动。
    if 帧 > 3 {
        if let Some(前) = ui.ctx().data(|d| d.get_temp::<f32>(键)) {
            if (前 - 目标).abs() < 4.0 {
                return; // 内容没变 → 用户拖大 / 最大化都不打扰
            }
        }
    }
    ui.ctx().data_mut(|d| d.insert_temp(键, 目标));
    if let Some(当前) = ui.ctx().input(|i| i.viewport().inner_rect) {
        ui.ctx()
            .send_viewport_cmd(egui::ViewportCommand::InnerSize(egui::vec2(
                当前.width(),
                目标,
            )));
    }
}
