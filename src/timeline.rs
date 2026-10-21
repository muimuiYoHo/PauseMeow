//! 自研时间轴组件：按像素列聚合绘制帧状态，支持拖动定位、Alt+滚轮缩放、
//! 右键改写暂停段状态、悬停查看帧信息，底部带一条**水平滚动条**。
//!
//! 这一块对应工具里 474 行的 PIL 手绘位图实现 —— 在 egui 里是即时模式绘制，
//! 不需要离屏位图，也不需要 @2x/@3x 素材。
//!
//! ## 水平滚动条
//!
//! 时间轴唯一的水平导航手段：在此之前只能靠 Alt+滚轮缩放（锚点缩放会顺带把视图
//! 挪走），既没有平移手势，也看不出"现在处于全片的哪一段"。
//!
//! 口径，别混：
//!   · **只改视图**（`TimelineState::offset`），**不动播放头**（`cur`）——
//!     画布上的拖动/单击才是定位播放头；但底部那条**专用条带**例外，它归滚动条。
//!   · **常显不隐藏**（2026-10-17 用户要求「自动扩大时间轴高度让水平滚动条
//!     显示」）：画布底部留了 12px 专用带（`条带高`，`画布高` 152→164），
//!     闲置 50% 不透明、悬停更亮 —— 一眼能看见"现在处于全片的哪一段"。
//!   · 滚轮在画布上**就是横向平移**（不是留给外层 ScrollArea —— 这个面板的内容
//!     只有一条时间轴，外层没有可滚的余量，让出去的结果就是"滚不动"）。
//!     连**缩放**也得先说好：Alt+滚轮 缩放，普通滚轮 平移。
//!
//! ⚠️ 滚动条**不另开一个 widget**。早先试过在画布底边再 `ui.interact` 一条热区，
//!    结果和画布（`Sense::click_and_drag`）抢命中，拖动直接失效 ——
//!    现在只有画布这一个 widget，靠"起拖时指针落在底边 10 px 以内"分流。
//!
//! ## 2026-10-17 改造：双序列布局（用户定案）
//!
//! ```
//! 标尺 22 ｜ 帧序列 64 ｜ 分隔 2 ｜ 音频序列 64 ｜ 滚动条带 12   （帧/音频**等高**）
//!            ├ 上 20px：分段条（PR 式剪辑块，帧/时间段对应）
//!            └ 下 44px：帧状态色块 + 匹配分/帧差双曲线（叠加渲染）
//! ```
//!
//! * 帧序列基本背景 **#004B67** —— normal 帧不另画色块，露出底色即「正常帧」；
//! * 音频序列基本背景 **#2A5507**，响度曲线色 **#9ECB79**（`Analysis::响度`，
//!   分析尾段已真算）；
//! * 分段条 = `Analysis::segments` 每段一块，颜色随处置（自动删/手动删/保留/未处置），
//!   宽度够就标「段n 起–止」；悬停出完整信息（帧范围/时间段/状态）。

use crate::engine::{
    segment_state, Analysis, FRAME_AUTO_DEL, FRAME_MANUAL_DEL, FRAME_MANUAL_KEEP, FRAME_NORMAL,
};
use eframe::egui::{self, Align2, Color32, FontId, Rect, Sense, Stroke, Vec2};

pub struct TimelineState {
    pub px_per_frame: f32,
    pub offset: usize,
    /// 滚轮平移的**点数累加器**（2026-10-17）：跨过整帧才移动、余量留到下一格 ——
    /// 双向完全对称（旧版每帧把 `滚/ppf` 直接截断成整数帧，余量被丢掉，
    /// 反向就会出现"按帧走"的感觉，用户反馈"向左很快、向右却按帧"）
    pub 滚余: f32,
    /// 上一帧画布的实际宽度（**点**）—— `reveal()` 要用它算"一屏多少帧"。
    /// 以前 `reveal` 由调用方硬塞一个 900.0，和真实宽度差多少全凭运气。
    pub 视宽: f32,
    /// 正在拖底边那条滚动条的柄（**必须锁住**：拖的过程中指针可能离开条区，
    /// 若不锁就会中途变成"拖动定位"，把播放头拖走）
    pub 拖条中: bool,
    /// 起拖时指针相对柄左端的偏移 —— 锁住它才不会一按下去柄就跳到指针下面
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

/// 时间轴画布的高度 —— `app.rs` 拿它算下方面板的**默认与最小**尺寸
/// （面板比这矮就会把滚动条带切掉，见 `app.rs::最小尺寸`）。
///
/// 2026-10-17：标尺 22 ｜ 帧序列 64 ｜ 分隔 2 ｜ 音频序列 64 ｜ **滚动条带 12**
/// = **164**（帧/音频序列等高；双曲线叠加进帧序列；条带常显 ——
/// 「自动扩大时间轴高度让水平滚动条显示」按此落实）。
pub const 画布高: f32 = 164.0;

/// 底部专用滚动条带的高度（在画布内、不再浮在序列上）
pub const 条带高: f32 = 12.0;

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
        Vec2::new(ui.available_width().max(1.0), 画布高),
        Sense::click_and_drag(),
    );
    let p = ui.painter_at(rect);
    p.rect_filled(rect, 0.0, pal.bg);

    // ── 轨道几何（2026-10-17 改造）──
    // 布局：标尺 22 ｜ 帧序列 64 ｜ 分隔 2 ｜ 音频序列 64（帧/音频**等高**）。
    // 帧序列内部：上 20px = 分段条（PR 式剪辑块）；下 44px = 帧状态 + 双曲线叠加。
    let ruler_h = 22.0;
    let 轨高 = 64.0;
    let 帧顶 = rect.top() + ruler_h;
    let 帧底 = 帧顶 + 轨高;
    let 音顶 = 帧底 + 2.0;
    // 底部一条**专用滚动条带**（2026-10-17 用户要求「自动扩大时间轴高度让
    // 水平滚动条显示」）：条不再浮在音频序列上，而是独占画布最底 12px，
    // 常显不隐藏（画布总高同步 152 → 164，见 `画布高`）。
    let 音底 = rect.bottom() - 条带高;
    let 段条高 = 20.0;
    let 态顶 = 帧顶 + 段条高;
    // 用户定案配色：帧序列基本背景 / 音频序列基本背景 / 响度
    let 帧底bg = Color32::from_rgb(0x00, 0x4B, 0x67);
    let 音底bg = Color32::from_rgb(0x2A, 0x55, 0x07);
    let 响度色 = Color32::from_rgb(0x9E, 0xCB, 0x79);

    // ── 两条序列的底（网格/色块/曲线全画在这上面）──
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
    // 分隔条 = 面板底色（与「面板之间的分割条是黑的」规则一致）
    p.rect_filled(
        Rect::from_min_max(egui::pos2(rect.left(), 帧底), egui::pos2(rect.right(), 音顶)),
        0.0,
        pal.bg,
    );

    // ── 缩放：**只有 Alt + 滚轮**才缩放，以鼠标位置为锚点 ──
    //
    // egui 的 ScrollArea 会先消费滚轮，所以这里要在悬停时**主动把事件取回来**：
    // `input_mut` 里清掉 `smooth_scroll_delta`，滚轮就不会再传到 ScrollArea。
    if resp.hovered() && ui.input(|i| i.modifiers.alt) {
        let scroll = ui.input_mut(|i| {
            let d = i.smooth_scroll_delta.y;
            i.smooth_scroll_delta = Vec2::ZERO; // 消费掉，别让 ScrollArea 也滚
            d
        });
        if scroll.abs() > 0.1 {
            let k = (scroll * 0.0015).exp();
            // 指针锚定（2026-10-17 重写，用户反馈「缩放漂移、要手动挪回指针」）：
            // ① 锚点用**连续帧位**（f64，不先取整）——旧版每步取整，多帧平滑的
            //    一次缩放里一格一格地丢，越缩越偏；
            // ② 先算好新缩放（含最小缩放钳制）**再**反解 offset；先后顺序反了
            //    就是"钳一次、锚一次"，照样漂；
            // ③ 缩放**不动播放头**——旧版顺手 seek 到光标帧，指针被带走，
            //    这正是用户说的"漂移、要手动回到指针位置"。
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
    // ── 视图不许超出素材（2026-10-17 修「15min 视频拉出 35min 刻度」）──
    // 最小缩放 = 整片恰好铺满当前宽度：往外再套也套不出素材，就不会出现
    // 「右边一大片空底 + 刻度比视频长一倍多」的画面。
    // ⚠️ 只在对素材真有数据时钳（空素材 n=1 会把缩放抬到全宽，
    //    下一个视频接上时会变成「一屏一帧」的怪状态）。
    if a.frames > 0 {
        let fit = rect.width() / n as f32;
        if st.px_per_frame < fit {
            st.px_per_frame = fit;
        }
    }
    let max_off = (n as f32 - rect.width() / st.px_per_frame).max(0.0) as usize;
    st.offset = st.offset.min(max_off);
    st.视宽 = rect.width(); // 给 reveal() 用，别再让调用方猜一屏多宽
    let ppf = st.px_per_frame;

    // ── Ctrl+滚轮＝时间面板整体上下滚 ──
    //
    // ⚠️ 这一条**没法"让给"外层 ScrollArea**：egui 把 Ctrl+滚轮认成**缩放手势**
    //    （`InputOptions::zoom_modifier` 默认就是 COMMAND = Ctrl），
    //    于是它压根不产生 `smooth_scroll_delta` —— 外层注定收不到东西，
    //    表现就是"Ctrl+滚轮完全没反应"。只能在这里把它换算回点数，
    //    再用 `scroll_with_delta` 交给外面那个 ScrollArea。
    //
    //    倍率→点数：`zoom_factor = exp(dy / 200)`，那个 200 是
    //    `InputOptions::scroll_zoom_speed`(1/200) 的倒数；符号与滚轮一致
    //    （滚轮下 = dy 负 = 视图往下走），不用再翻。
    if resp.hovered() && ui.input(|i| i.modifiers.ctrl) {
        let 倍 = ui.input(|i| i.zoom_delta());
        if (倍 - 1.0).abs() > 1e-4 {
            let 点 = 倍.ln() * 200.0;
            ui.scroll_with_delta(Vec2::new(0.0, 点));
        }
    }

    // ── 普通滚轮＝横向平移（双向同速；2026-10-17 重写）──
    //
    // ⚠️ 这里**必须**自己吃掉，不能再让给外层 ScrollArea（让出去 = "滚不动"）。
    //    位移按**点**算（与 `ScrollArea` 的口径一致）：缩放级别越小、
    //    一格滚轮跨过的帧越多 —— 这正是"一格 = 屏宽的一小截"该有的比例。
    //
    // 🐛 用户反馈「向左很快、向右却按帧」——旧实现每帧把 `滚/ppf` 直接
    //    **截断成整数帧**，余量当场丢掉：同一格滚轮两个方向走的帧数能差 ±1，
    //    放大后几乎"一格滚轮 = 一帧"，观感就是"向左快、向右按帧"。
    //    现在改用**点数累加器**：跨过整帧才移动、不足一帧的余量留到下一格 ——
    //    两个方向完全对称，慢滚也终会走满。
    //
    // ⚠️ **带修饰键就一律不碰**：Ctrl 归"面板上下滚"（上面那段）、Alt 归缩放，
    //    只有**光秃秃的滚轮**才是时间轴前进/后退 —— 三种手势各归各的。
    //    横向分量（横拨轮/触控板的 x）同口径并入。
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
                st.滚余 = 0.0; // 顶到边界：清余量，不"顶着墙蓄力"
            }
            st.offset = 夹 as usize;
        }
    }

    // ── 滚动条几何（先算好，交互和绘制都要用）──
    //
    // 条区 = 画布**底边**那条 `bar_width` 高的带子。命中判定用"起拖/点击时指针的 y"，
    // 而不是另开一个 widget（见文件头的说明）。
    let 样 = ui.spacing().scroll;
    // 条区 = 画布最底部的专用条带（见几何段「条带高」）。「指针 y 落在条带内
    // = 滚动条」的分流判定沿用 —— 只是这 12px 现在始终归条带、不压内容。
    let 条上 = 音底;
    let 轨宽 = rect.width();
    let 可见帧 = 轨宽 / ppf;
    // 全片都装得下就没有滚动条，那 10 px 也还给"拖动定位"
    let 有滚动条 = max_off > 0;
    let 柄宽 = (轨宽 * (可见帧 / n as f32)).clamp(样.handle_min_length, 轨宽);
    let 行程 = (轨宽 - 柄宽).max(1.0);
    let 柄左 = |off: usize| {
        rect.left() + egui::remap_clamp(off as f32, 0.0..=max_off as f32, 0.0..=行程)
    };
    let 反解 = |x: f32| {
        egui::remap_clamp(x - rect.left(), 0.0..=行程, 0.0..=max_off as f32).round() as usize
    };

    // ⚠️ 下面所有绘制都用这个**帧初的 offset 快照**，不再读 `st.offset`：
    //    交互段要写 `st.offset`，闭包若还借着 `st` 就是同时可变+不可变借用。
    let 原点 = st.offset;
    let fx = |f: f32| rect.left() + (f - 原点 as f32) * ppf;
    let frame_at = |x: f32| -> usize {
        原点 + (((x - rect.left()) / ppf).round().max(0.0) as usize)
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
    let first_sec = (原点 as f32 / fps).floor() as usize;
    // 双保险：刻度不越过素材末尾（与「视图不出素材」配合）
    let 末秒 = (n as f32 / fps).ceil() as usize + 1;
    let last_sec = ((((原点 as f32 + rect.width() / ppf) / fps).ceil()) as usize).min(末秒);
    for s in first_sec..=last_sec {
        let x = fx(s as f32 * fps);
        if x < rect.left() - 1.0 || x > rect.right() + 1.0 {
            continue;
        }
        if s % step == 0 {
            // 2026-10-17 用户定案：时间线**不画进序列**（去掉贯穿两轨的网格），
            // 刻度线只留在标尺区、且加高。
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

    // ── 帧刻度（与秒刻度「画一起」）──
    // 2026-10-17 用户定案：「帧段和时间段画一起，不要画在序列上」——
    // 帧格线不再画进帧序列（那里只留状态色块），而是作为更细的一档刻度，
    // 跟秒刻度同住标尺区（只占标尺下沿 5px；每帧 ≥2px 才画）。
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

    // ── 帧状态色块 ──
    // 逐帧渲染保留（非正常帧填色，放大后能看清每一帧），但**帧格线归标尺**
    // （上一段，与时间刻度画一起）；更远缩放下按像素列聚合（老行为）。
    let width = rect.width();
    let cols = (width.ceil() as usize).max(1);
    let 渲染帧段 = step == 1 && ppf >= 1.6;
    if 渲染帧段 {
        let 首 = 原点;
        let 末 = (原点 + (width / ppf).ceil() as usize + 1).min(n);
        // 杂鱼段的帧也标用户色（10-19）：段按 start 有序 → 双指针推进，O(n+m)。
        // 只在「自动删」的帧上生效：手动处置（保留/删除）的可视反馈不能被盖掉。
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
            // 正常帧不画（帧格线已归标尺区：与时间刻度画一起）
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

    // 画成连续横条（相邻同色列合并，减少图元数量）；normal 跳过（露底色）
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

    // ── 分段条（PR 式剪辑块，2026-10-17 用户设计）──────────────────────
    // 帧序列顶部 20px 子道：每个「段」画成一个块（对应自己的帧范围/时间段），
    // 颜色 = 当前处置（自动删/手动删/保留/未处置）；宽度够就标「段n 起–止」。
    // 段类型色（10-19）：杂鱼玩家暂停 → #FCDDA5（用户指定色；手动处置仍优先显示）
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
        // 杂鱼玩家暂停 → #FCDDA5（手动处置优先）；其余按处置色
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

    // ── 双曲线（叠加渲染在帧序列上，2026-10-17 用户设计）──────────────
    // 匹配分（蓝）与帧差（橙）都画在「帧状态」子道里：曲线背后就是帧色块，
    // 一眼看出「信号强度 ↔ 这里为什么被删」。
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

    // ── 音频序列：响度曲线（分析尾段真算；#9ECB79）────────────────────────
    //
    // 2026-10-17 用户反馈三件事：「还是按帧、一格一格的台阶」+「太小的地方
    // 没有响度」+「不要在音频序列上画段线」——①② 见下（插值 / dB 底 −65）；
    // ③「段线」= 旧版**逐列画 1px 竖线**（line_segment）：在 125% 缩放下每根
    //    线被抗锯齿摊到物理像素上，列间覆盖率在 0.6~1.0 起伏——整片响度看
    //    着就是"一条一条的细线"（梳状栅纹 / picket fence）。改成**单网格实心
    //    填充**：每列一个四边形、相邻列共边焊死，整个波形 = 一个 Shape ——
    //    egui 的抗锯齿只作用于整个 Shape 的外缘，内部零描边、零接缝，只剩下
    //    数据本身的包络起伏。
    if !a.响度.is_empty() {
        let 高 = (音底 - 音顶) - 4.0;
        let 底y = 音底 - 2.0;
        let mut 网格 = egui::epaint::Mesh::default();
        for c in 0..cols {
            let v = if ppf >= 1.0 {
                // 深放大：按列中心连续取样 → 相邻帧之间画斜坡（像波形包络线）
                let 位 = 原点 as f32 + (c as f32 + 0.5) / ppf;
                let 整 = 位.floor().max(0.0);
                let f = 整 as usize;
                let 小数 = 位 - 整;
                let v0 = a.响度.get(f).copied().unwrap_or(0.0).clamp(0.0, 1.0);
                let v1 = a.响度.get(f + 1).copied().unwrap_or(v0).clamp(0.0, 1.0);
                v0 + (v1 - v0) * 小数
            } else {
                // 缩略：按像素列取峰值（不漏峰）
                let f0 = 原点 + (c as f32 / ppf) as usize;
                let f1 = 原点 + ((c as f32 + 1.0) / ppf).ceil() as usize;
                let mut v = 0.0f32;
                for f in f0..f1.min(a.响度.len()) {
                    v = v.max(a.响度[f].clamp(0.0, 1.0));
                }
                v
            };
            // 空列也出一片 0 高度四边形（列间不留缝——缝在密集竖线里
            // 就是"一条一条"的观感来源之一）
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
        // 单网格提交：整个波形是一个 Shape —— 抗锯齿只作用于外缘，
        // 内部零描边、零接缝（旧版逐列 line_segment 的"一条一条"由此根治）
        p.add(egui::Shape::mesh(网格));
    }

    // ── 交互：定位 / 滚屏 / 右键改写 ──
    //
    // 分流规则只有一条：**起拖/点击时指针的 y 落在底部条带（12px）内 = 滚动条**，
    // 其余都是定位。用一个 widget 干两件事，是为了绕开"两个 widget 抢命中"
    // （见文件头）—— 那版实测拖不动。
    //
    // ⚠️ 右键不在这里处理 —— 早先用 `resp.secondary_clicked()` 在这里做翻转是错的：
    // `Response::clicked()` 只对主键为真，右键点根本进不了这个分支，
    // 于是"右键翻转"失效，而右键拖动还会被当成拖动去 seek。右键统一交给下面的 context_menu。
    let 在条上 = |y: f32| 有滚动条 && y >= 条上;
    if resp.drag_started() {
        if let Some(pos) = resp.interact_pointer_pos() {
            if 在条上(pos.y) {
                // 锁住"指针相对柄左端的偏移"：否则一按下去柄就跳到指针下面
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
            // 拖柄：**只滚视图**
            st.offset = 反解(pos.x - st.抓偏移);
        } else if resp.dragged() {
            act.seek = Some(frame_at(pos.x).min(n - 1));
        } else if resp.clicked() {
            if 在条上(pos.y) {
                // 单击轨道：柄**中心**落到点击处（与 egui 的滚动条一致）
                st.offset = 反解(pos.x - 柄宽 * 0.5);
            } else {
                act.seek = Some(frame_at(pos.x).min(n - 1));
            }
        }
    }
    // ⚠️ 这里**不改鼠标光标**：条区只有底边 10 px，指针扫过就变手型会很吵；
    //    而且悬停浮层也依赖指针不换形状（这条规矩在数值框那边也踩过一次）。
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
            // 悬停分三区：滚动条 / 音频序列 / 段条 / 帧区（2026-10-17 改造）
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

    // ── 播放头 ──
    let px = fx(cur as f32);
    if px >= rect.left() - 2.0 && px <= rect.right() + 2.0 {
        p.line_segment(
            [egui::pos2(px, rect.top()), egui::pos2(px, 音底)],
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

    // ── 水平滚动条（画布底部专用条带，常显）─────────────────
    //
    // 2026-10-17 用户要求「自动扩大时间轴高度让水平滚动条显示」——旧版沿用
    // `ScrollArea` 的**浮条**（闲置透明、悬停才浮现），实际观感就是"看不出
    // 有没有滚动条、还压在音频序列上"。现在：画布底部留 12px 专用带
    // （`条带高`），条**常显**（闲置 50% 不透明、悬停更亮），样式仍读
    // `WidgetVisuals` 保持与 egui 同源；交互走上文"指针 y 落在条带内"分流。
    {
        let 槽 = Rect::from_min_max(
            egui::pos2(rect.left(), 条上),
            egui::pos2(rect.right(), rect.bottom()),
        );
        let 条p = ui.painter_at(槽);
        // 带底：与画布同底色，形成"独立的一条"
        条p.rect_filled(槽, 0.0, pal.bg);
        if 有滚动条 {
            let 悬停条 = resp.hovered()
                && resp.hover_pos().is_some_and(|q| q.y >= 条上)
                || st.拖条中;
            let 条id = resp.id.with("滚动条");
            let 悬停条_t = ui.ctx().animate_bool_responsive(条id.with("条热"), 悬停条);
            // 配色与 `ScrollArea` 同源（仍读 WidgetVisuals）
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
            // 轨道暗槽（内凹细线，常显，作为"全片范围"的定位参考）
            条p.rect_filled(
                Rect::from_min_max(
                    egui::pos2(rect.left() + 2.0, 条上 + 条带高 * 0.5 - 1.5),
                    egui::pos2(rect.right() - 2.0, 条上 + 条带高 * 0.5 + 1.5),
                ),
                1.5,
                Color32::from_white_alpha(12),
            );
            // ⚠️ 柄的位置要用**本帧交互之后**的 `st.offset`（拖的时候要跟手），
            //    不能用上面那个绘制快照。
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

    // 图元统计（自检用）
    crate::selftest::note_shapes(cols + a.segments.len() * 4 + 12);
    act
}

fn it_seek(ui: &mut egui::Ui, act: &mut TimelineAction, f: usize) {
    if ui.button(crate::ui_text::右键_定位).clicked() {
        act.seek = Some(f);
        ui.close();
    }
}

/// 把时间轴可视范围拉到包含某帧（只在**播放头真的动过**的时候调，见下）。
///
/// ⚠️ **不能每帧无条件调。** 这一条是血亏换来的：
///    调用方原来在 `hotkeys()` 末尾每帧调一次 `reveal(cur)`，而 `cur` 停在 0、
///    用户刚把视图滚到别处（`offset > 0`）——于是下一帧判定"0 不在可视区"，
///    反手把 `offset` 拉回 0。表现就是**滚了立刻弹回去，看起来"滚不动"**。
///    现在只在"播放中 / 按了 ←→ End / 段表定位"这些**播放头被主动移动**的帧才调。
///
/// 一屏多少帧用 `st.视宽`（`show()` 每帧写入的真实画布宽度），不再由调用方塞常数。
pub fn reveal(st: &mut TimelineState, frame: usize) {
    if st.视宽 <= 0.0 {
        return;
    }
    let visible = st.视宽 / st.px_per_frame;
    if (frame as f32) < st.offset as f32 || (frame as f32) > st.offset as f32 + visible {
        st.offset = (frame as f32 - visible * 0.4).max(0.0) as usize;
    }
}

/// 时间轴状态纯函数测试（不启动 egui）。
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
        // 视宽 500 / 0.5 = 一屏 1000 帧；offset=0 → 可见 0..1000
        let mut st = 状态(500.0, 0.5);
        reveal(&mut st, 500);
        assert_eq!(st.offset, 0);
    }

    #[test]
    fn reveal_右侧越界_滚到可见且留四成前视() {
        let mut st = 状态(500.0, 0.5);
        reveal(&mut st, 1200);
        // offset = 1200 - 1000*0.4 = 800
        assert_eq!(st.offset, 800);
    }

    #[test]
    fn reveal_左侧越界_回到帧前四成() {
        let mut st = 状态(500.0, 0.5);
        st.offset = 800;
        reveal(&mut st, 100);
        // 100 - 400 < 0 → 0
        assert_eq!(st.offset, 0);
    }
}

