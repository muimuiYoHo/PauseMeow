//! 开始页喵 最近存档和工作区

use super::*;

impl App {

    pub(super) fn 绘制开始页(&mut self, ui: &mut egui::Ui) {
        let 蓝 = egui::Color32::from_rgb(0x2D, 0x8C, 0xFF);
        let 弱 = ui.visuals().weak_text_color();
        let 强 = ui.visuals().strong_text_color();

        egui::Panel::left("开始_左栏")
            .exact_size(220.0)
            .resizable(false)

            .show_separator_line(false)

            .frame(
                egui::Frame::NONE
                    .fill(crate::theme::页底(self.dark))
                    .inner_margin(egui::Margin::symmetric(10, 8)),
            )
            .show(ui, |ui| {
                let 全部 = self.存档列表.clone();
                ui.add_space(18.0);
                ui.spacing_mut().button_padding = egui::vec2(14.0, 9.0);

                if ui
                    .add(
                        egui::Button::new(
                            egui::RichText::new("新建项目")
                                .color(egui::Color32::WHITE)
                                .size(13.0),
                        )
                        .fill(蓝)
                        .corner_radius(egui::CornerRadius::same(17)),
                    )
                    .clicked()
                {
                    self.新建项目();
                }
                ui.add_space(6.0);

                if ui
                    .add(
                        egui::Button::new(egui::RichText::new("打开项目").size(13.0))
                            .fill(egui::Color32::TRANSPARENT)

                            .stroke(egui::Stroke::NONE)
                            .corner_radius(egui::CornerRadius::same(17)),
                    )
                    .clicked()
                {

                }
                ui.add_space(12.0);
                crate::theme::内部分隔线(ui);
                ui.add_space(8.0);

                let mut 工作区们: Vec<String> = vec![String::new()];
                for e in &全部 {
                    if !e.工作区.is_empty() && !工作区们.iter().any(|w| w == &e.工作区) {
                        工作区们.push(e.工作区.clone());
                    }
                }
                ui.spacing_mut().button_padding = egui::vec2(8.0, 6.0);
                for ws in 工作区们 {
                    let 显示 = if ws.is_empty() {
                        "主页".to_string()
                    } else {
                        ws.clone()
                    };
                    let 选 = self.当前工作区 == ws;

                    let (行, 回) = ui.allocate_exact_size(
                        egui::vec2(ui.available_width(), 28.0),
                        egui::Sense::click(),
                    );
                    if 回.hovered() {
                        ui.painter().rect_filled(
                            行,
                            4.0,
                            ui.visuals().widgets.hovered.bg_fill,
                        );
                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                    if 选 {

                        ui.painter().rect_filled(
                            行,
                            4.0,
                            if self.dark {
                                egui::Color32::from_rgb(0x2E, 0x2E, 0x2E)
                            } else {
                                egui::Color32::from_rgb(0xE2, 0xE2, 0xE2)
                            },
                        );
                    }
                    ui.painter().text(
                        egui::pos2(行.left() + 9.0, 行.center().y),
                        egui::Align2::LEFT_CENTER,
                        &显示,
                        egui::FontId::proportional(13.0),
                        ui.visuals().text_color(),
                    );
                    if 回.clicked() {
                        self.当前工作区 = ws.clone();
                    }

                    if 选 {
                        let mut 清单: Vec<(String, u64)> = 全部
                            .iter()
                            .filter(|e| e.工作区 == ws)
                            .map(|e| (e.名.clone(), e.最后操作))
                            .collect();
                        清单.sort_by(|a, b| b.1.cmp(&a.1));
                        for (名, 时) in 清单 {

                            let (回, r) = crate::theme::列表行(ui, 26.0);
                            {
                                let p = ui.painter();
                                p.text(
                                    egui::pos2(r.left() + 16.0, r.center().y),
                                    egui::Align2::LEFT_CENTER,
                                    &名,
                                    egui::FontId::proportional(12.0),
                                    ui.visuals().text_color(),
                                );
                                p.text(
                                    egui::pos2(r.right() - 8.0, r.center().y),
                                    egui::Align2::RIGHT_CENTER,
                                    相对时间(时),
                                    egui::FontId::proportional(10.0),
                                    弱,
                                );
                            }
                            ui.add_space(6.0);
                            if 回.clicked() {
                                self.打开存档(&名);
                            }
                        }
                    }
                }

                ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| {
                    ui.add_space(10.0);
                    if ui
                        .add_sized(
                            [ui.available_width(), 30.0],
                            egui::Button::new(egui::RichText::new(T::开始_新建工作区).size(12.0))
                                .frame(false),
                        )
                        .clicked()
                    {

                    }
                });
            });

        egui::Panel::left("开始_分隔带")
            .exact_size(40.0)
            .resizable(false)
            .show_separator_line(false)

            .frame(
                egui::Frame::NONE
                    .fill(crate::theme::页底(self.dark)),
            )
            .show(ui, |_ui| {});

        egui::CentralPanel::default_margins()
            .frame(
                egui::Frame::NONE
                    .fill(crate::theme::页底(self.dark))
                    .inner_margin(egui::Margin::symmetric(20, 0)),
            )
            .show(ui, |ui| {
            ui.add_space(108.0);
            ui.vertical_centered(|ui| {

                ui.label(egui::RichText::new(T::开始_欢迎).size(24.0).color(强));
            });
            ui.add_space(96.0);
            ui.horizontal(|ui| {

                ui.label(egui::RichText::new(T::开始_最近使用).size(16.0).strong());

            });

            ui.add_space(8.0);

            ui.horizontal(|ui| {
                ui.label(egui::RichText::new(T::开始_列_名称).size(12.0).color(弱));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {

                    ui.label(egui::RichText::new(T::开始_列_最后操作).size(12.0).color(弱));
                });
            });

            ui.add_space(4.0);
            crate::theme::内部分隔线(ui);
            ui.add_space(4.0);
            if self.存档列表.is_empty() {
                ui.add_space(24.0);
                ui.vertical_centered(|ui| {
                    ui.label(egui::RichText::new(T::开始_空_没有存档).size(12.0).color(弱));
                });
            } else {
                let mut 行: Vec<crate::save::索引条> = self
                    .存档列表
                    .iter()
                    .filter(|e| e.工作区 == self.当前工作区)
                    .cloned()
                    .collect();
                行.sort_by(|a, b| b.最后操作.cmp(&a.最后操作));
                for e in 行 {

                    let (回, r) = crate::theme::列表行(ui, 68.0);
                    {
                        let p = ui.painter();
                        p.text(
                            egui::pos2(r.left() + 8.0, r.center().y),
                            egui::Align2::LEFT_CENTER,
                            &e.名,
                            egui::FontId::proportional(14.0),
                            ui.visuals().text_color(),
                        );
                        p.text(
                            egui::pos2(r.right() - 8.0, r.center().y),
                            egui::Align2::RIGHT_CENTER,
                            相对时间(e.最后操作),
                            egui::FontId::proportional(11.0),
                            弱,
                        );
                    }

                    crate::theme::内部分隔线(ui);
                    if 回.clicked() {
                        self.打开存档(&e.名);
                    }
                }
            }
        });
    }
}
