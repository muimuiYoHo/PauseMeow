//! 「新建项目」原生子窗口（从 app.rs 拆出，2026-10-21）。

use super::*;

impl App {
    /// 新建项目窗（**原生系统窗口** + Win11 亚克力）。
    ///
    /// 为什么要原生窗口：亚克力是 DWM 对**窗口**做的合成，egui 的应用内
    /// `Window` 只是主画布上的一块区域（没有 HWND），够不着。
    ///
    /// ⚠️ `show_viewport_deferred` 的回调是 `Fn + Send + Sync + 'static`，
    /// **借不到 `&mut App`** —— 所以窗口与主界面只能靠 [`新建窗态`] 通信：
    /// 窗口写 `动作`，这里每帧读出来执行。
    pub(super) fn 新建项目窗(&mut self, ctx: &egui::Context) {
        // 子窗口「创建」写下的待办 —— 它自己已经校验过并关窗，这里补建成
        if let Some((名, 源)) = ctx
            .data(|d| d.get_temp::<(String, String)>(egui::Id::new("新建待办")))
        {
            ctx.data_mut(|d| d.remove::<(String, String)>(egui::Id::new("新建待办")));
            self.新建窗 = false;
            self.当前项目 = Some(名.clone());
            码::记日志(码::新建项目, format!("{名}（源：{源}）"));
            self.当前页 = 页面::工作;
            if !源.is_empty() {
                self.start_real(&源);
            }
        }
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
                                        // 自处理：校验放这儿（窗口还开着，错了能显示），
                                        // 通过就写待办 + 自己关窗，主窗口重绘时真正建项目。
                                        let 源 = g.源.trim().to_string();
                                        let mut 名 = g.名称.trim().to_string();
                                        if 名.is_empty() && 源.is_empty() {
                                            g.错误 = T::新建_错_都空.into();
                                        } else if !源.is_empty()
                                            && !std::path::Path::new(&源).exists()
                                        {
                                            g.错误 = T::新建_错_找不到(&源);
                                        } else {
                                            if 名.is_empty() {
                                                名 = 文件名主干(&源);
                                            }
                                            ui.ctx().data_mut(|d| {
                                                d.insert_temp(
                                                    egui::Id::new("新建待办"),
                                                    (名, 源),
                                                )
                                            });
                                            g.要开 = false;
                                            ui.ctx().send_viewport_cmd(
                                                egui::ViewportCommand::Close,
                                            );
                                        }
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
}
