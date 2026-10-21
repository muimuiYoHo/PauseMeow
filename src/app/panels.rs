//! 面板内容：状态栏 / 时间面板 / 预览 / 段表 / ffmpeg 状态条（从 app.rs 拆出）。

use super::*;

impl App {
    pub(super) fn 预览面板内容(&mut self, ui: &mut egui::Ui) {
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

    pub(super) fn 状态栏内容(&mut self, ui: &mut egui::Ui) {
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
    pub(super) fn 时间面板内容(&mut self, ui: &mut egui::Ui) {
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

    pub(super) fn segments_table(&mut self, ui: &mut egui::Ui) {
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

    // ── ffmpeg 状态条：参数面板最上面那条 ────────────────
    //
    // 三态：
    //   · 已就绪 → 一行绿字路径，鼠标悬停看版本与能力摘要
    //   · 检测中 → 转圈 + "检测中…"
    //   · 没有   → 红字 + 一个"下载定制 ffmpeg"按钮（下载中变成进度条）
    pub(super) fn ffmpeg_状态条(&mut self, ui: &mut egui::Ui) {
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
}
