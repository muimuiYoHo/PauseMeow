//! 面板内容喵 预览 状态栏 时间线这些

use super::*;

impl App {
    pub(super) fn 预览面板内容(&mut self, ui: &mut egui::Ui) {
        ui.scope(|ui| {

            ui.add_space(2.0);

            let 整块 = ui.max_rect().intersect(ui.clip_rect());
            ui.horizontal(|ui| {
                ui.add_space(2.0);

                ui.label(egui::RichText::new(self.取视频名()).strong());
                ui.weak(match &self.analysis {
                    Some(a) => T::预览_来源(&a.source),
                    None => T::预览_无数据.into(),
                });

            });

            crate::theme::细分隔线(ui);

            let rect = egui::Rect::from_min_max(
                egui::pos2(整块.left(), ui.cursor().top()),
                egui::pos2(整块.right(), 整块.bottom()),
            );

            ui.allocate_rect(
                egui::Rect::from_min_size(
                    rect.min,
                    egui::vec2(rect.width().max(1.0), rect.height().max(1.0)),
                ),
                egui::Sense::hover(),
            );
            let p = ui.painter_at(rect);

            let running = self.shared.lock().map(|g| g.running).unwrap_or(false);
            let pf = if !running && self.live.is_some() {
                self.live.clone()
            } else {
                self.shared.lock().ok().and_then(|g| g.preview.clone())
            };
            let mut tex_ready = false;
            if let Some(f) = &pf {

                if self.tex_ver != Some(f.seq) {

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

                if running && self.吞吐 > 0.0 {
                    crate::theme::内部竖线(ui);
                    ui.weak(T::状态_帧s(self.吞吐));
                }

                if self.playing && self.播音.as_ref().is_some_and(|b| !b.已起播()) {
                    crate::theme::内部竖线(ui);
                    ui.weak(T::状态_缓冲音频);
                }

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

                let 左端x = ui.cursor().min.x;

                let 播fps = self
                    .analysis
                    .as_ref()
                    .map(|a| if a.fps > 0.0 { a.fps } else { 60.0 })
                    .unwrap_or(60.0);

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

    pub(super) fn 时间面板内容(&mut self, ui: &mut egui::Ui) {
        ui.scope(|ui| {
            ui.horizontal(|ui| {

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

                crate::theme::内部竖线(ui);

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

    pub(super) fn ffmpeg_状态条(&mut self, ui: &mut egui::Ui) {

        crate::theme::分组框(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new(T::ffmpeg_标题).strong());
                match (&self.ff, &self.下载, &self.ff_探测中) {

                    (_, Some((已, 总, _)), _) => {
                        ui.spinner();
                        if *总 > 0 {
                            crate::theme::下载进度条(ui, *已, *总);
                        } else {

                            ui.label(T::ffmpeg_检测中);
                        }
                    }

                    (Some(p), None, _) => {
                        let ok = egui::Color32::from_rgb(80, 190, 110);
                        let 摘要 = engine::ffmpeg_setup::核查缓存(p)
                            .map(|a| a.摘要())
                            .unwrap_or_default();
                        ui.colored_label(ok, T::ffmpeg_就绪)
                            .on_hover_text(T::ffmpeg_路径提示(p, &摘要));
                    }

                    (None, None, true) => {
                        ui.spinner();
                        ui.label(T::ffmpeg_检测中);
                    }

                    (None, None, false) => {
                        let bad = egui::Color32::from_rgb(200, 90, 80);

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

            ui.horizontal(|ui| {
                let 当前 = engine::ffmpeg_setup::记住的自定义();
                if ui
                    .small_button(T::ffmpeg_自定义按钮)
                    .on_hover_text(T::ffmpeg_自定义提示(&当前))
                    .clicked()
                {
                    self.选ffmpeg();
                }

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
