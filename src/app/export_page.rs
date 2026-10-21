//! 导出页（整页）绘制（从 app.rs 拆出，2026-10-21）。

use super::*;

impl App {
    /// 导出页（PR 式）：左「目标」/ 中「设置」（折叠组）/ 右「预览 + 信息」/ 底部决定条。
    ///
    /// 设置项本身**不在这里写**：它们是 `导出设置_视频/_音频/_复用器/_常规` 四个方法
    /// （2026-10-19 从编辑页「参数」组 3 整块搬来），这里只负责分组与摆位。
    pub(super) fn 绘制导出页(&mut self, ui: &mut egui::Ui) {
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
}
