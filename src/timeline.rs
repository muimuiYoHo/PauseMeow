//! 自研时间轴组件：按像素列聚合绘制帧状态，支持拖动定位、滚轮缩放、
//! 右键改写暂停段状态、悬停查看帧信息。
//!
//! 这一块对应工具里 474 行的 PIL 手绘位图实现 —— 在 egui 里是即时模式绘制，
//! 不需要离屏位图，也不需要 @2x/@3x 素材。

use crate::engine::{
    segment_state, Analysis, FRAME_AUTO_DEL, FRAME_MANUAL_DEL, FRAME_MANUAL_KEEP, FRAME_NORMAL,
};
use eframe::egui::{self, Align2, Color32, FontId, Rect, Sense, Stroke, Vec2};

pub struct TimelineState {
    pub px_per_frame: f32,
    pub offset: usize,
}

impl Default for TimelineState {
    fn default() -> Self {
        Self { px_per_frame: 0.30, offset: 0 }
    }
}

#[derive(Default)]
pub struct TimelineAction {
    pub seek: Option<usize>,
    pub toggle_segment: Option<usize>,
    pub hovered: Option<usize>,
}

/// 一套随主题切换的配色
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
                // ⚠️ 时间轴内容底**不许用黑**：跟面板一个色系（PR_面板 #232323）。
                //    用户的规则是「只有面板之间的分割条是黑的」。
                bg: Color32::from_rgb(0x23, 0x23, 0x23),
                // 标尺比内容区**亮一档**，否则在 #232323 底上等于看不见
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
    opt: (bool, bool), // (显示匹配分, 显示帧差)
) -> TimelineAction {
    let dark = ui.visuals().dark_mode;
    let pal = Palette::of(dark);
    let mut act = TimelineAction::default();

    // ⚠️ 宽度夹到 ≥1：面板被拖到极窄时 available_width 可能为 0 或负，
    //    会连锁生成负尺寸 Rect / 超大 cols
    let (rect, resp) = ui.allocate_exact_size(
        Vec2::new(ui.available_width().max(1.0), 186.0),
        Sense::click_and_drag(),
    );
    let p = ui.painter_at(rect);
    p.rect_filled(rect, 0.0, pal.bg);

    let ruler_h = 22.0;
    let wave_h = 46.0;
    let block_top = rect.top() + ruler_h;
    let block_bot = rect.bottom() - wave_h;
    let wave_top = block_bot;

    // ── 缩放：**只有 Alt + 滚轮**才缩放，以鼠标位置为锚点 ──
    //
    // 普通滚轮**不缩放**，直接让给外层 ScrollArea（面板内容整体可滚）。
    // egui 的 ScrollArea 会先消费滚轮，所以这里要在悬停时**主动把事件取回来**：
    // `input_mut` 里清掉 `smooth_scroll_delta`，滚轮就不会再传到 ScrollArea。
    if resp.hovered() && ui.input(|i| i.modifiers.alt) {
        let scroll = ui.input_mut(|i| {
            let d = i.smooth_scroll_delta.y;
            i.smooth_scroll_delta = Vec2::ZERO; // 消费掉，别让 ScrollArea 也滚
            d
        });
        if scroll.abs() > 0.1 {
            let anchor_frame = resp
                .hover_pos()
                .map(|pos| st.offset + ((pos.x - rect.left()) / st.px_per_frame) as usize)
                .unwrap_or(cur);
            let k = (scroll * 0.0015).exp();
            st.px_per_frame = (st.px_per_frame * k).clamp(0.02, 40.0);
            let new_off = anchor_frame as f32
                - (resp.hover_pos().map(|q| q.x - rect.left()).unwrap_or(0.0)) / st.px_per_frame;
            st.offset = new_off.max(0.0) as usize;
            act.seek = Some(anchor_frame.min(a.frames.saturating_sub(1)));
        }
    }

    let n = a.frames.max(1);
    let max_off = (n as f32 - rect.width() / st.px_per_frame).max(0.0) as usize;
    st.offset = st.offset.min(max_off);
    let ppf = st.px_per_frame;

    let fx = |f: f32| rect.left() + (f - st.offset as f32) * ppf;
    let frame_at = |x: f32| -> usize {
        st.offset + (((x - rect.left()) / ppf).round().max(0.0) as usize)
    };

    // ── 刻度尺 ──
    p.rect_filled(
        Rect::from_min_size(rect.left_top(), Vec2::new(rect.width(), ruler_h)),
        0.0,
        pal.ruler_bg,
    );
    let fps = if a.fps > 0.0 { a.fps } else { 60.0 };
    let sec_px = ppf * fps;
    let mut step = 1usize; // 每几秒一个刻度
    while sec_px * (step as f32) < 58.0 {
        step += 1;
    }
    let first_sec = (st.offset as f32 / fps).floor() as usize;
    let last_sec = ((st.offset as f32 + rect.width() / ppf) / fps).ceil() as usize;
    for s in first_sec..=last_sec {
        let x = fx(s as f32 * fps);
        if x < rect.left() - 1.0 || x > rect.right() + 1.0 {
            continue;
        }
        if s % step == 0 {
            p.line_segment(
                [egui::pos2(x, block_top), egui::pos2(x, rect.bottom())],
                Stroke::new(1.0, pal.grid),
            );
            p.line_segment(
                [egui::pos2(x, rect.top() + ruler_h - 6.0), egui::pos2(x, block_top)],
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

    // ── 按像素列聚合帧状态 ──
    let width = rect.width();
    let cols = (width.ceil() as usize).max(1);
    let mut agg = vec![FRAME_NORMAL; cols];
    for c in 0..cols {
        let f0 = st.offset + (c as f32 / ppf) as usize;
        let f1 = st.offset + ((c as f32 + 1.0) / ppf).ceil() as usize;
        let mut cnt = [0usize; 4];
        // ⚠️ 用 get 取：空分析结果（frames=0）时 states 是空切片，
        //    直接下标会 index out of bounds → 整个界面崩掉
        for f in f0..f1.min(n) {
            let s = a.states.get(f).copied().unwrap_or(FRAME_NORMAL);
            cnt[(s as usize).min(3)] += 1;
        }
        // 手动标记优先：只要有手动状态就按手动显示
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

    // 画成连续的横条（把相邻同色列合并，减少图元数量）
    let mut c = 0usize;
    while c < cols {
        let stt = agg[c];
        let mut c2 = c + 1;
        while c2 < cols && agg[c2] == stt {
            c2 += 1;
        }
        let color = match stt {
            FRAME_AUTO_DEL => pal.auto_del,
            FRAME_MANUAL_DEL => pal.manual_del,
            FRAME_MANUAL_KEEP => pal.manual_keep,
            _ => pal.normal,
        };
        let x0 = rect.left() + c as f32;
        let x1 = rect.left() + c2 as f32;
        p.rect_filled(
            Rect::from_min_max(egui::pos2(x0, block_top + 6.0), egui::pos2(x1, block_bot - 6.0)),
            0.0,
            color,
        );
        c = c2;
    }

    // ── 曲线区 ──
    p.rect_filled(
        Rect::from_min_max(egui::pos2(rect.left(), wave_top), rect.right_bottom()),
        0.0,
        pal.ruler_bg,
    );
    if opt.0 && !a.scores.is_empty() {
        let mut pts: Vec<egui::Pos2> = Vec::new();
        for c in 0..cols.min(1600) {
            let f = st.offset + (c as f32 * (cols as f32 / cols.min(1600) as f32) / ppf) as usize;
            if f >= a.scores.len() {
                break;
            }
            let x = rect.left() + c as f32 * (width / cols.min(1600) as f32);
            let y = wave_top + 40.0 - a.scores[f].clamp(0.0, 1.0) * 38.0;
            pts.push(egui::pos2(x, y));
        }
        for w in pts.windows(2) {
            p.line_segment([w[0], w[1]], Stroke::new(1.2, pal.score));
        }
    }
    if opt.1 && !a.diffs.is_empty() {
        let mut pts: Vec<egui::Pos2> = Vec::new();
        for c in 0..cols.min(1600) {
            let f = st.offset + (c as f32 * (cols as f32 / cols.min(1600) as f32) / ppf) as usize;
            if f >= a.diffs.len() {
                break;
            }
            let x = rect.left() + c as f32 * (width / cols.min(1600) as f32);
            let y = wave_top + 44.0 - (a.diffs[f] / 10.0).clamp(0.0, 1.0) * 40.0;
            pts.push(egui::pos2(x, y));
        }
        for w in pts.windows(2) {
            p.line_segment([w[0], w[1]], Stroke::new(1.0, pal.diff));
        }
    }

    // ── 交互：定位 / 右键改写 ──
    // 左键：定位 / 拖动播放头。
    // ⚠️ 右键不在这里处理 —— 早先用 `resp.secondary_clicked()` 在这里做翻转是错的：
    // `Response::clicked()` 只对主键为真，右键点根本进不了这个分支，
    // 于是"右键翻转"失效，而右键拖动还会被当成拖动去 seek。右键统一交给下面的 context_menu。
    if let Some(pos) = resp.interact_pointer_pos() {
        if resp.dragged() || resp.clicked() {
            act.seek = Some(frame_at(pos.x).min(n - 1));
        }
    }
    if resp.hovered() {
        if let Some(pos) = resp.hover_pos() {
            let f = frame_at(pos.x).min(n - 1);
            act.hovered = Some(f);
            let sec = f as f32 / fps;
            let sc = a.scores.get(f).copied().unwrap_or(0.0);
            let df = a.diffs.get(f).copied().unwrap_or(0.0);
            // HUD 状态：说明"为什么这帧被判成/没被判成暂停"
            let hud_line = match a.hud.get(f) {
                Some(h) => {
                    let t = crate::engine::Cfg::default().hud_thresh;
                    crate::ui_text::悬停_HUD行(h.describe(t), h.btn_pause, h.btn_run, h.spd1, h.spd2)
                }
                None => String::new(),
            };
            let text = crate::ui_text::悬停_帧信息(
                f,
                (sec as usize) / 60,
                (sec as usize) % 60,
                ((sec.fract()) * 100.0) as usize,
                sc,
                df,
                crate::engine::state_name(
                    a.states.get(f).copied().unwrap_or(FRAME_NORMAL),
                ),
            );
            resp.clone().on_hover_text(format!("{}{}", text, hud_line));
        }
    }
    // 右键菜单（段级）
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
                        ui.label(T::右键_段信息(i, s.start, s.end, s.len()));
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

    // ── 播放头 ──
    let px = fx(cur as f32);
    if px >= rect.left() - 2.0 && px <= rect.right() + 2.0 {
        p.line_segment(
            [egui::pos2(px, rect.top()), egui::pos2(px, rect.bottom())],
            Stroke::new(2.0, pal.playhead),
        );
        // 播放头手柄
        p.rect_filled(
            Rect::from_center_size(egui::pos2(px, rect.top() + 6.0), Vec2::new(9.0, 9.0)),
            2.0,
            pal.playhead,
        );
    }

    // 边框
    p.rect_stroke(
        rect,
        0.0,
        Stroke::new(1.0, pal.grid),
        egui::StrokeKind::Inside,
    );

    // 图元统计（自检用）
    crate::selftest::note_shapes(cols + a.segments.len() * 2 + 4);
    act
}

fn it_seek(ui: &mut egui::Ui, act: &mut TimelineAction, f: usize) {
    if ui.button(crate::ui_text::右键_定位).clicked() {
        act.seek = Some(f);
        ui.close();
    }
}

/// 把时间轴可视范围拉到包含某帧
pub fn reveal(st: &mut TimelineState, frame: usize, width: f32) {
    let visible = width / st.px_per_frame;
    if (frame as f32) < st.offset as f32 || (frame as f32) > st.offset as f32 + visible {
        st.offset = (frame as f32 - visible * 0.4).max(0.0) as usize;
    }
}
