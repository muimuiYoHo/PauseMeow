//! 主题样式喵 色值从 palette 拿 别自己配

use eframe::egui::{self, Color32, CornerRadius, Stroke};
use std::sync::OnceLock;

static 来源: OnceLock<String> = OnceLock::new();

pub fn 字体来源() -> &'static str {
    来源.get().map(|s| s.as_str()).unwrap_or("（还没初始化）")
}

pub fn 安装字体(ctx: &egui::Context) -> String {
    let mut fonts = egui::FontDefinitions::default();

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

#[allow(dead_code)]
pub const PR_底: Color32 = crate::palette::深色::页面底;

pub const PR_悬停: Color32 = crate::palette::深色::悬停底;

pub const PR_分割条: Color32 = crate::palette::深色::分割条;

#[allow(dead_code)]
pub const PR_预览底: Color32 = crate::palette::深色::预览底;

pub const 焦点: Color32 = crate::palette::深色::主题青;

pub const 属性行高: f32 = 38.0;

pub const LT_悬停: Color32 = crate::palette::浅色::悬停底;

#[inline]
fn 深(ui: &egui::Ui) -> bool {
    ui.visuals().dark_mode
}

#[inline]
pub fn 弱文字色(ui: &egui::Ui) -> Color32 {
    crate::palette::配色(深(ui)).文本次色
}

#[inline]
pub fn 禁用文字色(ui: &egui::Ui) -> Color32 {
    let c = 弱文字色(ui);
    Color32::from_rgb(
        (c.r() as f32 * 0.55) as u8,
        (c.g() as f32 * 0.55) as u8,
        (c.b() as f32 * 0.55) as u8,
    )
}

#[inline]
pub fn 文字色(ui: &egui::Ui) -> Color32 {
    crate::palette::配色(深(ui)).文本主色
}

#[inline]
pub fn 组名色(ui: &egui::Ui) -> Color32 {
    crate::palette::配色(深(ui)).组名
}

#[inline]
pub fn 数值色(ui: &egui::Ui) -> Color32 {
    crate::palette::配色(深(ui)).数值
}

#[inline]
pub fn 菱形色(ui: &egui::Ui) -> Color32 {
    crate::palette::配色(深(ui)).菱形
}

#[inline]
pub fn 行悬停色(ui: &egui::Ui) -> Color32 {
    crate::palette::配色(深(ui)).行悬停
}

#[inline]
pub fn 控件色(ui: &egui::Ui) -> Color32 {
    crate::palette::配色(深(ui)).控件底
}

#[inline]
pub fn 描边色(ui: &egui::Ui) -> Color32 {
    crate::palette::配色(深(ui)).描边
}

#[inline]
pub fn 焦点色(ui: &egui::Ui) -> Color32 {
    crate::palette::配色(深(ui)).主题青
}

#[inline]
pub fn 强调字色(ui: &egui::Ui) -> Color32 {
    if 深(ui) {
        Color32::WHITE
    } else {
        Color32::from_rgb(0x00, 0x00, 0x00)
    }
}

pub const 分割条粗细: f32 = 4.0;

pub const 分内线粗细: f32 = 1.0;

pub const 焦点粗细: f32 = 2.0;

pub fn pr_dark() -> egui::Visuals {
    let mut v = egui::Visuals::dark();
    let 配 = crate::palette::配色(true);

    v.dark_mode = true;

    v.panel_fill = 面板底(crate::palette::带透明(配.面板底, 面板透明度()));
    v.window_fill = 配.标题栏底;

    v.extreme_bg_color = 配.面板底;
    v.faint_bg_color = 配.交替底;
    v.code_bg_color = 配.面板底;
    v.override_text_color = Some(配.文本主色);
    v.hyperlink_color = 配.选中蓝;

    v.widgets.hovered.weak_bg_fill = 配.悬停底;
    v.widgets.active.weak_bg_fill = 配.选中底;
    v.warn_fg_color = 配.危险红;
    v.error_fg_color = 配.危险红;

    v.selection.bg_fill = 配.选中蓝.linear_multiply(0.45);
    v.selection.stroke = Stroke::new(1.0, 配.文本主色);

    v.indent_has_left_vline = false;

    v.window_stroke = Stroke::new(1.0, 配.描边);
    v.window_corner_radius = CornerRadius::same(4);

    v.widgets.noninteractive.bg_fill = 配.标题栏底;
    v.widgets.noninteractive.weak_bg_fill = 配.标题栏底;
    v.widgets.noninteractive.bg_stroke = Stroke::new(分割条粗细, 配.分割条);
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0, 配.文本次色);
    v.widgets.noninteractive.corner_radius = CornerRadius::same(3);

    v.widgets.inactive.bg_fill = 配.控件底;
    v.widgets.inactive.weak_bg_fill = 配.控件底;
    v.widgets.inactive.bg_stroke = Stroke::new(1.0, 配.描边);
    v.widgets.inactive.fg_stroke = Stroke::new(1.0, 配.文本主色);
    v.widgets.inactive.corner_radius = CornerRadius::same(3);

    v.widgets.hovered.bg_fill = 配.悬停底;
    v.widgets.hovered.weak_bg_fill = 配.悬停底;
    v.widgets.hovered.bg_stroke = Stroke::new(焦点粗细, 配.主题青);
    v.widgets.hovered.fg_stroke = Stroke::new(1.0, Color32::WHITE);
    v.widgets.hovered.corner_radius = CornerRadius::same(3);

    v.widgets.active.bg_fill = 配.选中底;
    v.widgets.active.weak_bg_fill = 配.选中底;
    v.widgets.active.bg_stroke = Stroke::new(焦点粗细, 配.主题青);
    v.widgets.active.fg_stroke = Stroke::new(1.0, Color32::WHITE);
    v.widgets.active.corner_radius = CornerRadius::same(3);

    v.widgets.open.bg_fill = 配.控件底;
    v.widgets.open.weak_bg_fill = 配.控件底;
    v.widgets.open.bg_stroke = Stroke::new(1.0, 配.描边);
    v.widgets.open.fg_stroke = Stroke::new(1.0, 配.文本主色);
    v.widgets.open.corner_radius = CornerRadius::same(3);

    v
}

pub fn pr_light() -> egui::Visuals {
    let mut v = egui::Visuals::light();
    let 配 = crate::palette::配色(false);

    v.dark_mode = false;
    v.panel_fill = 面板底浅(crate::palette::带透明(配.面板底, 面板透明度()));
    v.window_fill = 配.标题栏底;
    v.extreme_bg_color = 配.控件底;

    v.widgets.hovered.weak_bg_fill = 配.悬停底;
    v.widgets.active.weak_bg_fill = 配.选中底;
    v.faint_bg_color = 配.交替底;
    v.code_bg_color = 配.控件底;
    v.override_text_color = Some(配.文本主色);
    v.hyperlink_color = 配.选中蓝;
    v.warn_fg_color = 配.危险红;
    v.error_fg_color = 配.危险红;

    v.selection.bg_fill = 配.选中蓝.linear_multiply(0.28);
    v.selection.stroke = Stroke::new(1.0, 配.文本主色);

    v.indent_has_left_vline = false;

    v.window_stroke = Stroke::new(1.0, 配.描边);
    v.window_corner_radius = CornerRadius::same(4);

    v.widgets.noninteractive.bg_fill = 配.标题栏底;
    v.widgets.noninteractive.weak_bg_fill = 配.标题栏底;
    v.widgets.noninteractive.bg_stroke = Stroke::new(分割条粗细, 配.分割条);
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0, 配.文本次色);
    v.widgets.noninteractive.corner_radius = CornerRadius::same(3);

    v.widgets.inactive.bg_fill = 配.控件底;
    v.widgets.inactive.weak_bg_fill = 配.控件底;
    v.widgets.inactive.bg_stroke = Stroke::new(1.0, 配.描边);
    v.widgets.inactive.fg_stroke = Stroke::new(1.0, 配.文本主色);
    v.widgets.inactive.corner_radius = CornerRadius::same(3);

    v.widgets.hovered.bg_fill = 配.悬停底;
    v.widgets.hovered.weak_bg_fill = 配.悬停底;
    v.widgets.hovered.bg_stroke = Stroke::new(焦点粗细, 配.主题青);
    v.widgets.hovered.fg_stroke = Stroke::new(1.0, 配.文本主色);
    v.widgets.hovered.corner_radius = CornerRadius::same(3);

    v.widgets.active.bg_fill = 配.选中底;
    v.widgets.active.weak_bg_fill = 配.选中底;
    v.widgets.active.bg_stroke = Stroke::new(焦点粗细, 配.主题青);
    v.widgets.active.fg_stroke = Stroke::new(1.0, 配.文本主色);
    v.widgets.active.corner_radius = CornerRadius::same(3);

    v.widgets.open.bg_fill = 配.控件底;
    v.widgets.open.weak_bg_fill = 配.控件底;
    v.widgets.open.bg_stroke = Stroke::new(1.0, 配.描边);
    v.widgets.open.fg_stroke = Stroke::new(1.0, 配.文本主色);
    v.widgets.open.corner_radius = CornerRadius::same(3);

    v
}

pub fn 内部分隔线(ui: &mut egui::Ui) {

    let 全 = ui.max_rect();
    let 高 = 分内线粗细;

    let 宽 = if ui.is_sizing_pass() { 0.0 } else { 全.width() };
    let (rect, _) = ui.allocate_exact_size(egui::vec2(宽, 高), egui::Sense::hover());
    if 宽 <= 0.0 {
        return;
    }

    let 线 = egui::Rect::from_min_size(
        egui::pos2(全.left(), rect.center().y - 高 * 0.5),
        egui::vec2(全.width(), 高),
    );
    ui.painter().rect_filled(线, 0.0, 分内线色(ui));
}

#[inline]
pub fn 分内线色(ui: &egui::Ui) -> Color32 {
    crate::palette::配色(深(ui)).分内线
}

pub fn 内部竖线(ui: &mut egui::Ui) {
    let 宽 = 分内线粗细;

    let 可用 = ui.available_height();
    let 高 = 行高(ui).min(可用);
    if 高 < 6.0 {
        return;
    }
    let (rect, _) = ui.allocate_exact_size(egui::vec2(宽, 高), egui::Sense::hover());
    let 线 = egui::Rect::from_min_size(
        egui::pos2(rect.center().x - 宽 * 0.5, rect.top()),
        egui::vec2(宽, 高),
    );

    let 裁剪 = ui.max_rect().intersect(ui.clip_rect());
    let 色 = 分内线色(ui);
    ui.painter()
        .with_clip_rect(裁剪)
        .rect_filled(线, 0.0, 色);
}

fn 行高(ui: &egui::Ui) -> f32 {
    let 按钮 = ui.spacing().interact_size.y;
    let 文字 = ui.text_style_height(&egui::TextStyle::Body);
    按钮.max(文字).max(12.0)
}

pub fn 分组框<R>(ui: &mut egui::Ui, 加内容: impl FnOnce(&mut egui::Ui) -> R) -> R {

    let 配 = crate::palette::配色(深(ui));
    let (底, 边) = (配.分组底, 配.分组边);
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

            ui.set_min_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 3.0;
            加内容(ui)
        })
        .inner
}

pub fn 细分隔线(ui: &mut egui::Ui) {
    let 全 = ui.max_rect();
    let (rect, _) = ui.allocate_exact_size(egui::vec2(全.width(), 1.0), egui::Sense::hover());
    let 色 = crate::palette::配色(深(ui)).组线;
    ui.painter().rect_filled(
        egui::Rect::from_min_size(
            egui::pos2(全.left(), rect.center().y - 0.5),
            egui::vec2(全.width(), 1.0),
        ),
        0.0,
        色,
    );
}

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

    画.text(
        egui::pos2(rect.left() + 22.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        组名,
        egui::FontId::proportional(13.0),
        组名色(ui),
    );

    let 重置心 = egui::pos2(rect.right() - 14.0, rect.center().y);
    let 重置框 = egui::Rect::from_center_size(重置心, egui::vec2(20.0, 20.0));
    let 重置响应 = ui.interact(重置框, ui.id().with(("重置", 组名)), egui::Sense::click());
    let 重置色 = if 重置响应.hovered() {
        文字色(ui)
    } else {
        菱形色(ui)
    };

    画.circle_stroke(重置心, 5.2, egui::Stroke::new(1.2, 重置色));

    画.add(egui::Shape::convex_polygon(
        vec![
            egui::pos2(重置心.x - 5.6, 重置心.y - 3.4),
            egui::pos2(重置心.x - 5.6, 重置心.y + 0.6),
            egui::pos2(重置心.x - 1.6, 重置心.y - 3.4),
        ],
        重置色,
        egui::Stroke::NONE,
    ));

    let (线框, _) = ui.allocate_exact_size(egui::vec2(宽, 1.0), egui::Sense::hover());
    let 组线 = crate::palette::配色(深(ui)).组线;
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

    ui.painter().text(
        egui::pos2(rect.right() - 14.0, rect.center().y),
        egui::Align2::RIGHT_CENTER,
        值显示,
        egui::FontId::proportional(12.0),
        禁用文字色(ui),
    );
}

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

    if !行提示.is_empty() {
        行响应.clone().on_hover_text(行提示);
    }

    let 菱形区 = if 可关键帧 { 22.0 } else { 8.0 };
    let 值右边 = rect.right() - 菱形区 - 6.0;
    let 值左边 = rect.left() + 26.0;

    let 后后缀宽 = if 后缀.is_empty() { 0.0 } else { 16.0 };
    let 数字右边 = 值右边 - 后后缀宽;

    let 值宽 = (值右边 - 值左边).max(60.0);
    let 值框 = egui::Rect::from_min_size(
        egui::pos2(值左边, rect.top()),
        egui::vec2(值宽, rect.height()),
    );

    if 行响应.hovered() || 行响应.dragged() {
        ui.painter()
            .rect_filled(rect.expand2(egui::vec2(-2.0, 0.0)), 2.0, 行悬停色(ui));
    }

    ui.painter().text(
        egui::pos2(rect.left() + 26.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        标签,
        egui::FontId::proportional(12.5),
        弱文字色(ui),
    );

    let 值id = ui.id().with(("属性值", 标签));
    let 编辑id = ui.id().with(("属性值编辑", 标签));
    let 在编辑 = ui.memory(|m| m.has_focus(编辑id));

    let mut 变了 = false;

    let 悬停或拖动 = if 在编辑 {
        false
    } else {
        let r = ui.interact(值框, 值id, egui::Sense::click_and_drag());

        if r.dragged() {
            let d = r.drag_delta().x;
            if d != 0.0 {
                let (lo, hi) = (*范围.start(), *范围.end());
                let 步 = (hi - lo) * 0.004;
                let 新 = (*值 + d * 步).clamp(lo, hi);
                if 新 != *值 {
                    *值 = 新;
                    变了 = true;
                }
            }
        }

        if r.clicked() {
            let 文 = 数字文本(*值, 小数位, 对数);
            ui.data_mut(|d| d.insert_temp(编辑id, 文.clone()));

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

        let 字体 = egui::FontId::proportional(12.5);
        let mut 文本 = ui
            .data(|d| d.get_temp::<String>(编辑id))
            .unwrap_or_else(|| 数字文本(*值, 小数位, 对数));
        let 文字宽 = ui.ctx().fonts_mut(|f| {
            f.layout(文本.clone(), 字体.clone(), 数值色(ui), f32::INFINITY)
                .rect
                .width()
        });

        let 左内 = 4.0_f32;
        let 右内 = 7.0_f32;

        let 最宽 = 96.0_f32.min((数字右边 + 右内 - 值左边).max(30.0));
        let 框宽 = (文字宽 + 左内 + 右内).clamp(30.0, 最宽);
        let 框高 = (rect.height() - 8.0).max(16.0);
        let 框 = egui::Rect::from_min_size(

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

            ui.memory_mut(|m| m.surrender_focus(编辑id));
        } else if 回车 || 编辑响应.lost_focus() {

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

    if !行提示.is_empty() {
        行响应.clone().on_hover_text(行提示);
    }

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

    let 响应 = ui.interact(
        框,
        id,
        if 禁用 { egui::Sense::hover() } else { egui::Sense::click() },
    );

    let 控件底 = 控件色(ui);
    let 悬停底 = crate::palette::配色(深(ui)).悬停底;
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

    let 项宽 = (项字宽 + 24.0).max(56.0);

    let mut 选中 = None;

    egui::Popup::from_toggle_button_response(&响应)
        .kind(egui::PopupKind::Menu)
        .show(|ui| {
            ui.set_min_width(项宽);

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

    if !行提示.is_empty() {
        行响应.clone().on_hover_text(行提示);
    }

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

    let n = 选项.len().max(1);
    let 钮宽 = 52.0;
    let 间距 = 6.0;
    let 总宽 = 钮宽 * n as f32 + 间距 * (n - 1) as f32;
    let mut x = rect.right() - 8.0 - 总宽;
    let mut 命中 = None;

    let 控件底 = 控件色(ui);
    let 悬停底 = if 深(ui) { PR_悬停 } else { LT_悬停 };
    let 激活底 = crate::palette::配色(深(ui)).选中底;
    let 描边 = 描边色(ui);
    let 正文 = 文字色(ui);
    let 弱 = 弱文字色(ui);
    let 禁用字 = 禁用文字色(ui);

    for (i, 名) in 选项.iter().enumerate() {
        let 框 = egui::Rect::from_min_size(
            egui::pos2(x, rect.center().y - 9.0),
            egui::vec2(钮宽, 18.0),
        );

        let 响应 = ui.interact(
            框,
            ui.id().with(("开关", 标签, i)),
            if 禁用 { egui::Sense::hover() } else { egui::Sense::click() },
        );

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

            .vertical_align(egui::Align::Center)
            .font(egui::FontId::proportional(12.5))
            .text_color(数值色(ui))
            .frame(
                egui::Frame::NONE
                    .inner_margin(边距)

                    .fill(egui::Color32::from_rgb(0x08, 0x08, 0x08))
                    .stroke(egui::Stroke::new(
                        1.0,
                        if 聚焦 { 焦点色(ui) } else { 描边色(ui) },
                    ))
                    .corner_radius(3),
            )
            .desired_width((框.width() - 14.0).max(40.0)),
    );

    if 聚焦 && ui.input(|i| i.key_pressed(egui::Key::Enter) || i.key_pressed(egui::Key::Escape))
    {
        ui.memory_mut(|m| m.surrender_focus(编辑id));
    }
}

fn 数字文本(v: f32, 小数位: usize, 对数: bool) -> String {
    if 对数 {

        有效数字(v)
    } else if 小数位 == 0 {
        format!("{}", v as i64)
    } else {
        format!("{:.*}", 小数位, v)
    }
}

fn 有效数字(v: f32) -> String {
    let 量级 = v.abs().log10().floor() as i32;

    if 量级 >= 2 {
        format!("{}", v.round() as i64)
    } else if 量级 >= 0 {
        format!("{:.*}", (2 - 量级).max(0) as usize, v)
    } else {
        let 位 = (-量级 + 2) as usize;
        let s = format!("{:.*}", 位, v);

        let s = s.trim_end_matches('0').trim_end_matches('.');
        s.to_string()
    }
}

pub fn 应用(ctx: &egui::Context, 深色: bool) {
    if 深色 {
        ctx.set_theme(egui::ThemePreference::Dark);
        ctx.set_visuals_of(egui::Theme::Dark, pr_dark());
    } else {
        ctx.set_theme(egui::ThemePreference::Light);
        ctx.set_visuals_of(egui::Theme::Light, pr_light());
    }
    ctx.all_styles_mut(|style| {

        style.spacing.item_spacing = egui::vec2(6.0, 4.0);
        style.spacing.button_padding = egui::vec2(7.0, 3.0);
        style.spacing.menu_margin = egui::Margin::same(6);

        style.interaction.tooltip_delay = 0.0;
        style.interaction.show_tooltips_only_when_still = false;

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

#[cfg(test)]
mod 参数值点击测试 {
    use super::*;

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

        跑一帧(&ctx, &mut 值, vec![]);
        跑一帧(&ctx, &mut 值, vec![egui::Event::PointerMoved(p)]);
        跑一帧(&ctx, &mut 值, vec![鼠标(p, true)]);
        跑一帧(&ctx, &mut 值, vec![鼠标(p, false)]);
        跑一帧(&ctx, &mut 值, vec![]);
        跑一帧(&ctx, &mut 值, vec![按键(egui::Key::A, egui::Modifiers::COMMAND)]);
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

#[cfg(test)]
mod 开关置灰测试 {
    use super::*;

    fn 开钮中点() -> egui::Pos2 {
        let 总宽 = 52.0 * 2.0 + 6.0;
        let x = 300.0 - 8.0 - 总宽 + 52.0 / 2.0;
        egui::pos2(x, 属性行高 / 2.0)
    }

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

        输出.textures_delta.clear();
        选中
    }

    fn 点一下(ctx: &egui::Context, 禁用: bool, 当前: usize, p: egui::Pos2) -> Option<usize> {
        跑一帧(ctx, 禁用, 当前, vec![]);
        跑一帧(ctx, 禁用, 当前, vec![egui::Event::PointerMoved(p)]);
        跑一帧(ctx, 禁用, 当前, vec![鼠标(p, true)]);
        跑一帧(ctx, 禁用, 当前, vec![鼠标(p, false)])
    }

    #[test]
    fn 置灰行点不到() {
        let ctx = egui::Context::default();
        assert!(
            点一下(&ctx, true, 1, 开钮中点()).is_none(),
            "置灰的开关行不该把点击递给调用方"
        );
    }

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

pub fn 面板透明度() -> u8 {
    std::env::var("ZT_ALPHA")
        .ok()
        .and_then(|v| v.parse::<u8>().ok())
        .unwrap_or(232)
}

#[allow(dead_code)]

pub fn 背景(深色: bool) -> Color32 {
    crate::palette::配色(深色).窗口背景
}

pub fn 面板底(c: Color32) -> Color32 {

    Color32::from_rgb(c.r(), c.g(), c.b())
}

pub fn 面板底浅(c: Color32) -> Color32 {
    Color32::from_rgb(c.r(), c.g(), c.b())
}
pub fn 页底(深色: bool) -> Color32 {

    crate::palette::配色(深色).页面底
}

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

pub fn 自适应高度(ui: &egui::Ui, 内容高: f32, 最小高: f32) {
    let 目标 = 内容高.max(最小高);

    let 键 = egui::Id::new(("自适应高度", ui.ctx().viewport_id()));
    let 帧键 = egui::Id::new(("自适应高度_帧", ui.ctx().viewport_id()));
    let 帧: u32 = ui.ctx().data(|d| d.get_temp(帧键)).unwrap_or(0);
    ui.ctx().data_mut(|d| d.insert_temp(帧键, 帧.saturating_add(1)));

    if 帧 > 3 {
        if let Some(前) = ui.ctx().data(|d| d.get_temp::<f32>(键)) {
            if (前 - 目标).abs() < 4.0 {
                return;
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

#[cfg(test)]
mod 颜色与数字测试 {
    use super::*;

    #[test]
    fn 数字文本_定点与截断() {
        assert_eq!(数字文本(3.14159, 2, false), "3.14");
        assert_eq!(数字文本(3.9, 0, false), "3");
        assert_eq!(数字文本(-2.6, 0, false), "-2");
        assert_eq!(数字文本(0.0, 1, false), "0.0");
    }

    #[test]
    fn 有效数字_跨数量级三位() {
        assert_eq!(数字文本(0.005, 2, true), "0.005");
        assert_eq!(数字文本(0.05, 2, true), "0.05");
        assert_eq!(数字文本(0.5, 2, true), "0.5");
        assert_eq!(数字文本(12.34, 2, true), "12.3");
        assert_eq!(数字文本(123.6, 2, true), "124");
    }

    #[test]
    fn 面板底_去掉alpha成实色() {
        let 半 = Color32::from_rgba_unmultiplied(0x23, 0x23, 0x23, 100);
        let (r, g, b) = (半.r(), 半.g(), 半.b());
        let c = 面板底(半);
        assert_eq!((c.r(), c.g(), c.b(), c.a()), (r, g, b, 255), "只去 alpha、不动 RGB");
        let l = 面板底浅(半);
        assert_eq!((l.r(), l.g(), l.b(), l.a()), (r, g, b, 255));
    }

    #[test]
    fn 页底与背景_不透明且RGB一致() {
        for 深 in [true, false] {
            let c = 页底(深);
            assert_eq!(c.a(), 255, "页底应不透明（深={深}）");
            let b = 背景(深);
            assert_eq!(b.a(), 255);
            assert!(b.r() != 0 || b.g() != 0 || b.b() != 0);
        }
    }

    #[test]
    fn 取短名_保留文件名() {
        assert_eq!(取短名("D:/a/b/ffmpeg.exe"), "ffmpeg.exe");
        assert_eq!(取短名("只有名字"), "只有名字");
    }
}
