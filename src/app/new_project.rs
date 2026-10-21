//! 新建项目窗口喵

use super::*;

impl App {

    pub(super) fn 新建项目窗(&mut self, ctx: &egui::Context) {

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

        if !self.新建窗 {
            return;
        }
        let 态 = self.新建态.clone();
        let 视口 = egui::ViewportId::from_hash_of("暂停喵_新建项目");

        {
            let mut g = 态.lock().unwrap_or_else(|e| e.into_inner());
            if !g.要开 {
                self.新建窗 = false;

                ctx.send_viewport_cmd_to(视口, egui::ViewportCommand::Close);
                return;
            }
            match g.动作 {
                2 => {

                    g.动作 = 0;
                    g.要开 = false;
                    self.新建窗 = false;
                    ctx.send_viewport_cmd_to(视口, egui::ViewportCommand::Close);
                    return;
                }
                1 => {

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

        let mut 构 = egui::ViewportBuilder::default()
            .with_title(T::新建_标题)
            .with_inner_size([520.0, 270.0])
            .with_min_inner_size([520.0, 260.0])
            .with_resizable(false)

            .with_close_button(false)
            .with_minimize_button(true)

            .with_taskbar(true)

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

                if !g.亚克力试过 {
                    g.亚克力试过 = true;
                    if std::env::var("ZT_NO_ACRYLIC").is_err() {
                        match crate::acrylic::设亚克力(T::新建_标题, g.深色, false, 0) {
                            Ok(()) => 码::静默记日志(码::亚克力成功, "亚克力已开启（Acrylic）"),
                            Err(e) => 码::记日志(码::亚克力失败, format!("{e}")),
                        }
                    }
                }

                if ctx.input(|i| i.viewport().close_requested()) {
                    g.要开 = false;
                }

                let 拖入 = ctx.input(|i| i.raw.dropped_files.clone());
                if let Some(f) = 拖入.first() {

                    g.源 = f.path().to_string_lossy().to_string();
                    if g.名称.is_empty() {
                        g.名称 = 文件名主干(&g.源);
                    }
                }

                let 遮罩 = if g.深色 {
                    egui::Color32::from_rgba_unmultiplied(0x1A, 0x1A, 0x1A, 178)
                } else {
                    egui::Color32::from_rgba_unmultiplied(0xF2, 0xF2, 0xF2, 178)
                };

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

                                    let 蓝 = egui::Color32::from_rgb(0x2D, 0x8C, 0xFF);
                                    let (钮宽, 钮高) = (96.0, 36.0);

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

                    let 目标宽 = (最宽文 + 36.0 + 150.0).clamp(520.0, 720.0);
                    if let Some(当前) = ctx.input(|i| i.viewport().inner_rect) {
                        ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(
                            egui::vec2(目标宽, 当前.height()),
                        ));
                    }
                }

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
