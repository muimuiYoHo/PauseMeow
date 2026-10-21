//! 时间轴喵 画布和交互都在这里

use crate::engine::{
    segment_state, Analysis, FRAME_AUTO_DEL, FRAME_MANUAL_DEL, FRAME_MANUAL_KEEP, FRAME_NORMAL,
};
use eframe::egui::{self, Align2, Color32, FontId, Rect, Sense, Stroke, Vec2};

pub struct TimelineState {
    pub px_per_frame: f32,
    pub offset: usize,

    pub 滚余: f32,

    pub 视宽: f32,

    pub 拖条中: bool,

    pub 抓偏移: f32,
}

impl Default for TimelineState {
    fn default() -> Self {
        Self {
            px_per_frame: 0.30,
            offset: 0,
            滚余: 0.0,
            视宽: 0.0,
            拖条中: false,
            抓偏移: 0.0,
        }
    }
}

#[derive(Default)]
pub struct TimelineAction {
    pub seek: Option<usize>,
    pub toggle_segment: Option<usize>,
    pub hovered: Option<usize>,
}

pub const 画布高: f32 = 164.0;

pub const 条带高: f32 = 12.0;

struct Palette {
    bg: Color32,
    ruler_bg: Color32,
    grid: Color32,
    tick_text: Color32,
    normal: Color32,
    auto_del: Color32,
    manual_del: Color32,
    manual_keep: Color32,
    score: Color32,
    diff: Color32,
    playhead: Color32,
}

impl Palette {
    fn of(dark: bool) -> Self {
        if dark {
            Self {

                bg: Color32::from_rgb(0x23, 0x23, 0x23),

                ruler_bg: Color32::from_rgb(0x35, 0x35, 0x35),
                grid: Color32::from_rgb(0x4C, 0x4C, 0x4C),
                tick_text: Color32::from_rgb(0xA8, 0xAE, 0xB6),
                normal: Color32::from_rgb(0x44, 0x4A, 0x54),
                auto_del: Color32::from_rgb(0xA0, 0x4A, 0x42),
                manual_del: Color32::from_rgb(0xCE, 0x52, 0x44),
                manual_keep: Color32::from_rgb(0x4E, 0xA0, 0x6E),
                score: Color32::from_rgb(0x6A, 0xA8, 0xE8),
                diff: Color32::from_rgb(0xD6, 0xA0, 0x58),
                playhead: Color32::from_rgb(0xFF, 0xFF, 0xFF),
            }
        } else {
            Self {
                bg: Color32::from_rgb(248, 249, 251),
                ruler_bg: Color32::from_rgb(236, 239, 243),
                grid: Color32::from_rgb(214, 219, 226),
                tick_text: Color32::from_rgb(90, 100, 112),
                normal: Color32::from_rgb(206, 213, 222),
                auto_del: Color32::from_rgb(233, 168, 160),
                manual_del: Color32::from_rgb(198, 78, 64),
                manual_keep: Color32::from_rgb(112, 190, 140),
                score: Color32::from_rgb(58, 122, 186),
                diff: Color32::from_rgb(196, 136, 56),
                playhead: Color32::from_rgb(28, 32, 38),
            }
        }
    }
}

pub fn show(
    ui: &mut egui::Ui,
    st: &mut TimelineState,
    a: &Analysis,
    cur: usize,
    opt: (bool, bool),
) -> TimelineAction {
    let dark = ui.visuals().dark_mode;
    let pal = Palette::of(dark);
    let mut act = TimelineAction::default();

    let (rect, resp) = ui.allocate_exact_size(
        Vec2::new(ui.available_width().max(1.0), 画布高),
        Sense::click_and_drag(),
    );
    let p = ui.painter_at(rect);
    p.rect_filled(rect, 0.0, pal.bg);

    let ruler_h = 22.0;
    let 轨高 = 64.0;
    let 帧顶 = rect.top() + ruler_h;
    let 帧底 = 帧顶 + 轨高;
    let 音顶 = 帧底 + 2.0;

    let 音底 = rect.bottom() - 条带高;
    let 段条高 = 20.0;
    let 态顶 = 帧顶 + 段条高;

    let 帧底bg = Color32::from_rgb(0x00, 0x4B, 0x67);
    let 音底bg = Color32::from_rgb(0x2A, 0x55, 0x07);
    let 响度色 = Color32::from_rgb(0x9E, 0xCB, 0x79);

    p.rect_filled(
        Rect::from_min_max(egui::pos2(rect.left(), 帧顶), egui::pos2(rect.right(), 帧底)),
        0.0,
        帧底bg,
    );
    p.rect_filled(
        Rect::from_min_max(egui::pos2(rect.left(), 音顶), egui::pos2(rect.right(), 音底)),
        0.0,
        音底bg,
    );

    p.rect_filled(
        Rect::from_min_max(egui::pos2(rect.left(), 帧底), egui::pos2(rect.right(), 音顶)),
        0.0,
        pal.bg,
    );

    if resp.hovered() && ui.input(|i| i.modifiers.alt) {
        let scroll = ui.input_mut(|i| {
            let d = i.smooth_scroll_delta.y;
            i.smooth_scroll_delta = Vec2::ZERO;
            d
        });
        if scroll.abs() > 0.1 {
            let k = (scroll * 0.0015).exp();

            if let Some(pos) = resp.hover_pos() {
                let 位移 = (pos.x - rect.left()) as f64;
                let 锚 = st.offset as f64 + 位移 / st.px_per_frame as f64;
                let mut 新 = (st.px_per_frame * k).clamp(0.02, 40.0);
                if a.frames > 0 {
                    新 = 新.max(rect.width() / a.frames.max(1) as f32);
                }
                st.px_per_frame = 新;
                st.offset = (锚 - 位移 / 新 as f64).max(0.0).round() as usize;
            } else {
                st.px_per_frame = (st.px_per_frame * k).clamp(0.02, 40.0);
            }
        }
    }

    let n = a.frames.max(1);

    if a.frames > 0 {
        let fit = rect.width() / n as f32;
        if st.px_per_frame < fit {
            st.px_per_frame = fit;
        }
    }
    let max_off = (n as f32 - rect.width() / st.px_per_frame).max(0.0) as usize;
    st.offset = st.offset.min(max_off);
    st.视宽 = rect.width();
    let ppf = st.px_per_frame;

    if resp.hovered() && ui.input(|i| i.modifiers.ctrl) {
        let 倍 = ui.input(|i| i.zoom_delta());
        if (倍 - 1.0).abs() > 1e-4 {
            let 点 = 倍.ln() * 200.0;
            ui.scroll_with_delta(Vec2::new(0.0, 点));
        }
    }

    if resp.hovered() && !ui.input(|i| i.modifiers.alt || i.modifiers.ctrl || i.modifiers.shift) {
        let 滚 = ui.input_mut(|i| {
            let d = i.smooth_scroll_delta.x + i.smooth_scroll_delta.y;
            if d != 0.0 {
                i.smooth_scroll_delta = Vec2::ZERO;
            }
            d
        });
        if 滚 != 0.0 {
            st.滚余 += 滚;
        }
        let 整 = (st.滚余 / ppf).trunc() as i64;
        if 整 != 0 {
            st.滚余 -= 整 as f32 * ppf;
            let 期望 = st.offset as i64 - 整;
            let 夹 = 期望.clamp(0, max_off as i64);
            if 夹 != 期望 {
                st.滚余 = 0.0;
            }
            st.offset = 夹 as usize;
        }
    }

    let 样 = ui.spacing().scroll;

    let 条上 = 音底;
    let 轨宽 = rect.width();
    let 可见帧 = 轨宽 / ppf;

    let 有滚动条 = max_off > 0;
    let 柄宽 = (轨宽 * (可见帧 / n as f32)).clamp(样.handle_min_length, 轨宽);
    let 行程 = (轨宽 - 柄宽).max(1.0);
    let 柄左 = |off: usize| {
        rect.left() + egui::remap_clamp(off as f32, 0.0..=max_off as f32, 0.0..=行程)
    };
    let 反解 = |x: f32| {
        egui::remap_clamp(x - rect.left(), 0.0..=行程, 0.0..=max_off as f32).round() as usize
    };

    let 原点 = st.offset;
    let fx = |f: f32| rect.left() + (f - 原点 as f32) * ppf;
    let frame_at = |x: f32| -> usize {
        原点 + (((x - rect.left()) / ppf).round().max(0.0) as usize)
    };

    p.rect_filled(
        Rect::from_min_size(rect.left_top(), Vec2::new(rect.width(), ruler_h)),
        0.0,
        pal.ruler_bg,
    );
    let fps = if a.fps > 0.0 { a.fps } else { 60.0 };
    let sec_px = ppf * fps;
    let mut step = 1usize;
    while sec_px * (step as f32) < 58.0 {
        step += 1;
    }
    let first_sec = (原点 as f32 / fps).floor() as usize;

    let 末秒 = (n as f32 / fps).ceil() as usize + 1;
    let last_sec = ((((原点 as f32 + rect.width() / ppf) / fps).ceil()) as usize).min(末秒);
    for s in first_sec..=last_sec {
        let x = fx(s as f32 * fps);
        if x < rect.left() - 1.0 || x > rect.right() + 1.0 {
            continue;
        }
        if s % step == 0 {

            p.line_segment(
                [egui::pos2(x, rect.top() + ruler_h - 14.0), egui::pos2(x, 帧顶)],
                Stroke::new(1.0, pal.tick_text),
            );
            let mm = s / 60;
            let ss = s % 60;
            p.text(
                egui::pos2(x + 3.0, rect.top() + 3.0),
                Align2::LEFT_TOP,
                format!("{:02}:{:02}", mm, ss),
                FontId::proportional(10.0),
                pal.tick_text,
            );
        }
    }

    if ppf >= 2.0 {
        let 首帧 = 原点;
        let 末帧 = ((原点 as f32 + rect.width() / ppf).ceil() as usize + 1).min(n);
        for f in 首帧..=末帧 {
            let x = fx(f as f32);
            if x < rect.left() - 1.0 || x > rect.right() + 1.0 {
                continue;
            }
            p.line_segment(
                [egui::pos2(x, rect.top() + ruler_h - 5.0), egui::pos2(x, 帧顶)],
                Stroke::new(1.0, pal.tick_text.gamma_multiply(0.45)),
            );
        }
    }

    let width = rect.width();
    let cols = (width.ceil() as usize).max(1);
    let 渲染帧段 = step == 1 && ppf >= 1.6;
    if 渲染帧段 {
        let 首 = 原点;
        let 末 = (原点 + (width / ppf).ceil() as usize + 1).min(n);

        let 杂鱼色 = Color32::from_rgb(0xFC, 0xDD, 0xA5);
        let mut 段指针 = 0usize;
        while 段指针 < a.segments.len() && a.segments[段指针].end <= 首 {
            段指针 += 1;
        }
        for f in 首..末 {
            let s = a.states.get(f).copied().unwrap_or(FRAME_NORMAL);
            let x0 = fx(f as f32) + 0.5;
            let x1 = (fx((f + 1) as f32) - 0.5).max(x0 + 1.0);
            while 段指针 < a.segments.len() && a.segments[段指针].end <= f {
                段指针 += 1;
            }
            let 杂鱼 = s == FRAME_AUTO_DEL
                && a.segments
                    .get(段指针)
                    .map_or(false, |sg| f >= sg.start && sg.类型 == crate::engine::classify::段类型::杂鱼);

            if s != FRAME_NORMAL {
                let color = if 杂鱼 {
                    杂鱼色
                } else {
                    match s {
                        FRAME_AUTO_DEL => pal.auto_del,
                        FRAME_MANUAL_DEL => pal.manual_del,
                        FRAME_MANUAL_KEEP => pal.manual_keep,
                        _ => pal.normal,
                    }
                };
                p.rect_filled(
                    Rect::from_min_max(egui::pos2(x0, 态顶 + 1.0), egui::pos2(x1, 帧底 - 1.0)),
                    0.0,
                    color,
                );
            }
        }
    } else {
    let mut agg = vec![FRAME_NORMAL; cols];
    for c in 0..cols {
        let f0 = 原点 + (c as f32 / ppf) as usize;
        let f1 = 原点 + ((c as f32 + 1.0) / ppf).ceil() as usize;
        let mut cnt = [0usize; 4];

        for f in f0..f1.min(n) {
            let s = a.states.get(f).copied().unwrap_or(FRAME_NORMAL);
            cnt[(s as usize).min(3)] += 1;
        }

        let mut best = FRAME_NORMAL;
        if cnt[FRAME_MANUAL_KEEP as usize] > 0 {
            best = FRAME_MANUAL_KEEP;
        } else if cnt[FRAME_MANUAL_DEL as usize] > 0 {
            best = FRAME_MANUAL_DEL;
        } else if cnt[FRAME_AUTO_DEL as usize] * 2 > cnt[FRAME_NORMAL as usize] + 1 {
            best = FRAME_AUTO_DEL;
        }
        agg[c] = best;
    }

    let mut c = 0usize;
    while c < cols {
        let stt = agg[c];
        let mut c2 = c + 1;
        while c2 < cols && agg[c2] == stt {
            c2 += 1;
        }
        if stt != FRAME_NORMAL {
            let color = match stt {
                FRAME_AUTO_DEL => pal.auto_del,
                FRAME_MANUAL_DEL => pal.manual_del,
                FRAME_MANUAL_KEEP => pal.manual_keep,
                _ => pal.normal,
            };
            let x0 = rect.left() + c as f32;
            let x1 = rect.left() + c2 as f32;
            p.rect_filled(
                Rect::from_min_max(egui::pos2(x0, 态顶 + 1.0), egui::pos2(x1, 帧底 - 1.0)),
                0.0,
                color,
            );
        }
        c = c2;
    }
    }

    let 杂鱼色 = Color32::from_rgb(0xFC, 0xDD, 0xA5);
    let 段色 = |stt: u8| -> Color32 {
        match stt {
            FRAME_AUTO_DEL => pal.auto_del,
            FRAME_MANUAL_DEL => pal.manual_del,
            FRAME_MANUAL_KEEP => pal.manual_keep,
            _ => Color32::from_rgb(0x2E, 0x6E, 0x8E),
        }
    };
    for (i, s) in a.segments.iter().enumerate() {
        let x0 = fx(s.start as f32);
        let x1 = fx(s.end as f32);
        if x1 < rect.left() - 2.0 || x0 > rect.right() + 2.0 {
            continue;
        }
        let b = Rect::from_min_max(
            egui::pos2(x0.max(rect.left()), 帧顶 + 2.0),
            egui::pos2(x1.min(rect.right()), 态顶 - 1.0),
        );
        if b.width() < 1.5 {
            continue;
        }
        let stt = crate::engine::segment_state(a, i);

        let 色 = if s.类型 == crate::engine::classify::段类型::杂鱼 && stt == FRAME_AUTO_DEL {
            杂鱼色
        } else {
            段色(stt)
        };
        p.rect_filled(b, 2.0, 色.gamma_multiply(0.88));
        p.rect_stroke(
            b,
            2.0,
            Stroke::new(1.0, 色.gamma_multiply(1.35)),
            egui::StrokeKind::Inside,
        );
        let w = b.width();
        if w >= 26.0 {
            let 文 = if w >= 132.0 {
                format!("段{} {}–{}", i + 1, s.start, s.end)
            } else if w >= 64.0 {
                format!("段{}", i + 1)
            } else {
                (i + 1).to_string()
            };
            ui.painter_at(b).text(
                egui::pos2(b.left() + 3.0, b.center().y),
                Align2::LEFT_CENTER,
                文,
                FontId::proportional(9.5),
                Color32::from_white_alpha(235),
            );
        }
    }

    let 曲线高 = (帧底 - 态顶) - 8.0;
    let 曲线底 = 帧底 - 3.0;
    if opt.0 && !a.scores.is_empty() {
        let mut pts: Vec<egui::Pos2> = Vec::new();
        for c in 0..cols.min(1600) {
            let f = 原点 + (c as f32 * (cols as f32 / cols.min(1600) as f32) / ppf) as usize;
            if f >= a.scores.len() {
                break;
            }
            let x = rect.left() + c as f32 * (width / cols.min(1600) as f32);
            let y = 曲线底 - a.scores[f].clamp(0.0, 1.0) * 曲线高;
            pts.push(egui::pos2(x, y));
        }
        for w in pts.windows(2) {
            p.line_segment([w[0], w[1]], Stroke::new(1.2, pal.score));
        }
    }
    if opt.1 && !a.diffs.is_empty() {
        let mut pts: Vec<egui::Pos2> = Vec::new();
        for c in 0..cols.min(1600) {
            let f = 原点 + (c as f32 * (cols as f32 / cols.min(1600) as f32) / ppf) as usize;
            if f >= a.diffs.len() {
                break;
            }
            let x = rect.left() + c as f32 * (width / cols.min(1600) as f32);
            let y = 曲线底 - (a.diffs[f] / 10.0).clamp(0.0, 1.0) * 曲线高;
            pts.push(egui::pos2(x, y));
        }
        for w in pts.windows(2) {
            p.line_segment([w[0], w[1]], Stroke::new(1.0, pal.diff));
        }
    }

    if !a.响度.is_empty() {
        let 高 = (音底 - 音顶) - 4.0;
        let 底y = 音底 - 2.0;
        let mut 网格 = egui::epaint::Mesh::default();
        for c in 0..cols {
            let v = if ppf >= 1.0 {

                let 位 = 原点 as f32 + (c as f32 + 0.5) / ppf;
                let 整 = 位.floor().max(0.0);
                let f = 整 as usize;
                let 小数 = 位 - 整;
                let v0 = a.响度.get(f).copied().unwrap_or(0.0).clamp(0.0, 1.0);
                let v1 = a.响度.get(f + 1).copied().unwrap_or(v0).clamp(0.0, 1.0);
                v0 + (v1 - v0) * 小数
            } else {

                let f0 = 原点 + (c as f32 / ppf) as usize;
                let f1 = 原点 + ((c as f32 + 1.0) / ppf).ceil() as usize;
                let mut v = 0.0f32;
                for f in f0..f1.min(a.响度.len()) {
                    v = v.max(a.响度[f].clamp(0.0, 1.0));
                }
                v
            };

            let x0 = rect.left() + c as f32;
            let x1 = x0 + 1.0;
            let 顶y = 底y - v.clamp(0.0, 1.0) * 高;
            let i = 网格.vertices.len() as u32;
            网格.colored_vertex(egui::pos2(x0, 顶y), 响度色);
            网格.colored_vertex(egui::pos2(x0, 底y), 响度色);
            网格.colored_vertex(egui::pos2(x1, 底y), 响度色);
            网格.colored_vertex(egui::pos2(x1, 顶y), 响度色);
            网格.add_triangle(i, i + 1, i + 2);
            网格.add_triangle(i, i + 2, i + 3);
        }

        p.add(egui::Shape::mesh(网格));
    }

    let 在条上 = |y: f32| 有滚动条 && y >= 条上;
    if resp.drag_started() {
        if let Some(pos) = resp.interact_pointer_pos() {
            if 在条上(pos.y) {

                st.拖条中 = true;
                st.抓偏移 = pos.x - 柄左(st.offset);
            }
        }
    }
    if resp.drag_stopped() {
        st.拖条中 = false;
    }
    if let Some(pos) = resp.interact_pointer_pos() {
        if st.拖条中 && resp.dragged() {

            st.offset = 反解(pos.x - st.抓偏移);
        } else if resp.dragged() {
            act.seek = Some(frame_at(pos.x).min(n - 1));
        } else if resp.clicked() {
            if 在条上(pos.y) {

                st.offset = 反解(pos.x - 柄宽 * 0.5);
            } else {
                act.seek = Some(frame_at(pos.x).min(n - 1));
            }
        }
    }

    if resp.hovered() {
        if let Some(pos) = resp.hover_pos() {
            let f = frame_at(pos.x).min(n - 1);
            act.hovered = Some(f);
            let sec = f as f32 / fps;
            let sc = a.scores.get(f).copied().unwrap_or(0.0);
            let df = a.diffs.get(f).copied().unwrap_or(0.0);

            let hud_line = match a.hud.get(f) {
                Some(h) => {
                    let t = crate::engine::Cfg::default().hud_thresh;
                    crate::ui_text::悬停_HUD行(h.describe(t), h.btn_pause, h.btn_run, h.spd1, h.spd2)
                }
                None => String::new(),
            };

            let 在段条 = pos.y >= 帧顶 && pos.y < 态顶;
            let 在音轨 = pos.y >= 音顶 && pos.y < 条上;
            let text = if 在条上(pos.y) {
                crate::ui_text::时间轴_滚动条提示.to_owned()
            } else if 在音轨 {
                crate::ui_text::悬停_音频行(
            f,
            sec,
            a.响度.get(f).copied(),
            crate::engine::decode::响度底dB,
            crate::engine::decode::响度顶dB,
        )
            } else if 在段条 {
                match a.segments.iter().position(|s| f >= s.start && f < s.end) {
                    Some(i) => crate::ui_text::悬停_段条(
                        i,
                        a.segments[i].start,
                        a.segments[i].end,
                        fps,
                        crate::engine::state_name(crate::engine::segment_state(a, i)),
                        a.segments[i].类型.名(),
                    ),
                    None => crate::ui_text::悬停_帧信息(
                        f,
                        (sec as usize) / 60,
                        (sec as usize) % 60,
                        ((sec.fract()) * 1000.0) as usize,
                        sc,
                        df,
                        crate::engine::state_name(
                            a.states.get(f).copied().unwrap_or(FRAME_NORMAL),
                        ),
                    ),
                }
            } else {
                crate::ui_text::悬停_帧信息(
                    f,
                    (sec as usize) / 60,
                    (sec as usize) % 60,
                    ((sec.fract()) * 1000.0) as usize,
                    sc,
                    df,
                    crate::engine::state_name(
                        a.states.get(f).copied().unwrap_or(FRAME_NORMAL),
                    ),
                )
            };
            resp.clone().on_hover_text(format!("{}{}", text, hud_line));
        }
    }

    if resp.secondary_clicked() {
        if let Some(pos) = resp.interact_pointer_pos() {
            let f = frame_at(pos.x).min(n - 1);
            let idx = a.segments.iter().position(|s| f >= s.start && f < s.end);
            resp.context_menu(|ui| {
                use crate::ui_text as T;
                ui.label(T::右键_标题);
                ui.separator();
                match idx {
                    Some(i) => {
                        let s = &a.segments[i];
                        ui.label(T::右键_段信息(i, s.start, s.end, s.len(), s.类型.名()));
                        ui.separator();
                        let stt = segment_state(a, i);
                        if ui.button(T::右键_翻转).clicked() {
                            act.toggle_segment = Some(i);
                            ui.close();
                        }
                        ui.label(T::右键_当前状态(crate::engine::state_name(stt)));
                    }
                    None => {
                        ui.label(T::右键_非段);
                        it_seek(ui, &mut act, f);
                    }
                }
            });
        }
    }

    let px = fx(cur as f32);
    if px >= rect.left() - 2.0 && px <= rect.right() + 2.0 {
        p.line_segment(
            [egui::pos2(px, rect.top()), egui::pos2(px, 音底)],
            Stroke::new(2.0, pal.playhead),
        );

        p.rect_filled(
            Rect::from_center_size(egui::pos2(px, rect.top() + 6.0), Vec2::new(9.0, 9.0)),
            2.0,
            pal.playhead,
        );
    }

    p.rect_stroke(
        rect,
        0.0,
        Stroke::new(1.0, pal.grid),
        egui::StrokeKind::Inside,
    );

    {
        let 槽 = Rect::from_min_max(
            egui::pos2(rect.left(), 条上),
            egui::pos2(rect.right(), rect.bottom()),
        );
        let 条p = ui.painter_at(槽);

        条p.rect_filled(槽, 0.0, pal.bg);
        if 有滚动条 {
            let 悬停条 = resp.hovered()
                && resp.hover_pos().is_some_and(|q| q.y >= 条上)
                || st.拖条中;
            let 条id = resp.id.with("滚动条");
            let 悬停条_t = ui.ctx().animate_bool_responsive(条id.with("条热"), 悬停条);

            let 视 = ui.visuals();
            let 件 = if resp.is_pointer_button_down_on() && st.拖条中 {
                &视.widgets.active
            } else if 悬停条 {
                &视.widgets.hovered
            } else {
                &视.widgets.inactive
            };
            let 柄色 = if 样.foreground_color { 件.fg_stroke.color } else { 件.bg_fill };
            let 圆角 = 件.corner_radius;

            条p.rect_filled(
                Rect::from_min_max(
                    egui::pos2(rect.left() + 2.0, 条上 + 条带高 * 0.5 - 1.5),
                    egui::pos2(rect.right() - 2.0, 条上 + 条带高 * 0.5 + 1.5),
                ),
                1.5,
                Color32::from_white_alpha(12),
            );

            let 柄 = Rect::from_min_size(
                egui::pos2(柄左(st.offset), 条上 + 2.0),
                Vec2::new(柄宽, (条带高 - 4.0).max(4.0)),
            );
            let 柄透明 = if 悬停条 {
                1.0
            } else {
                egui::lerp(0.5..=0.85, 悬停条_t)
            };
            条p.rect_filled(柄, 圆角, 柄色.gamma_multiply(柄透明));
        }
    }

    crate::selftest::note_shapes(cols + a.segments.len() * 4 + 12);
    act
}

fn it_seek(ui: &mut egui::Ui, act: &mut TimelineAction, f: usize) {
    if ui.button(crate::ui_text::右键_定位).clicked() {
        act.seek = Some(f);
        ui.close();
    }
}

pub fn reveal(st: &mut TimelineState, frame: usize) {
    if st.视宽 <= 0.0 {
        return;
    }
    let visible = st.视宽 / st.px_per_frame;
    if (frame as f32) < st.offset as f32 || (frame as f32) > st.offset as f32 + visible {
        st.offset = (frame as f32 - visible * 0.4).max(0.0) as usize;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn 状态(视宽: f32, px_per_frame: f32) -> TimelineState {
        TimelineState {
            视宽,
            px_per_frame,
            ..Default::default()
        }
    }

    #[test]
    fn 默认状态_字段初值() {
        let st = TimelineState::default();
        assert_eq!(st.offset, 0);
        assert_eq!(st.滚余, 0.0);
        assert_eq!(st.视宽, 0.0);
        assert!(!st.拖条中);
        assert!((st.px_per_frame - 0.30).abs() < 1e-6);
    }

    #[test]
    fn reveal_视宽为0时不动() {
        let mut st = 状态(0.0, 0.5);
        reveal(&mut st, 9999);
        assert_eq!(st.offset, 0, "还没有画过就没有视宽，不该乱改 offset");
    }

    #[test]
    fn reveal_帧在视口内不动() {

        let mut st = 状态(500.0, 0.5);
        reveal(&mut st, 500);
        assert_eq!(st.offset, 0);
    }

    #[test]
    fn reveal_右侧越界_滚到可见且留四成前视() {
        let mut st = 状态(500.0, 0.5);
        reveal(&mut st, 1200);

        assert_eq!(st.offset, 800);
    }

    #[test]
    fn reveal_左侧越界_回到帧前四成() {
        let mut st = 状态(500.0, 0.5);
        st.offset = 800;
        reveal(&mut st, 100);

        assert_eq!(st.offset, 0);
    }
}
