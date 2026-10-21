//! 菜单和页面导航喵

use super::*;

impl App {

    pub(super) fn menu(&mut self, ui: &mut egui::Ui) {
        egui::Panel::top("menubar").show(ui, |ui| {
            egui::MenuBar::new().ui(ui, |ui| {
                ui.menu_button(T::菜单_文件, |ui| {
                    if ui.button(T::文件_打开_系统对话框).clicked() {
                        self.open_system_dialog();
                        ui.close();
                    }

                    crate::theme::内部分隔线(ui);
                    if ui.button(T::文件_退出).clicked() {
                        ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                });
                ui.menu_button(T::菜单_编辑, |ui| {
                    if ui.button(T::编辑_重置参数).clicked() {
                        let d = engine::Cfg::default();
                        self.freeze_diff = d.freeze_diff;
                        self.hud_thresh = d.hud_thresh;
                        self.最短段 = d.min_seg as u32;
                        self.keep_frames = d.keep_head as u32;
                        self.删除无效暂停 = d.删除无效暂停;
                        self.跳跃暂停反向缓冲 = d.跳跃暂停反向缓冲;
                        self.use_hud = d.use_hud;
                        self.per_frame = d.per_frame;
                        ui.close();
                    }
                    if ui.button(T::编辑_清空日志).clicked() {
                        let 原行数 = {
                            let g = self.shared.lock().unwrap_or_else(|e| e.into_inner());
                            g.日志行.len()
                        };
                        self.shared.lock().unwrap_or_else(|e| e.into_inner()).日志行.clear();
                        码::记日志(码::日志面板动作, format!("清空面板（{原行数} 行；磁盘日志保留）"));
                        ui.close();
                    }
                });
                ui.menu_button(T::菜单_视图, |ui| {
                    ui.checkbox(&mut self.show_selftest, T::视图_自检面板);
                    ui.checkbox(&mut self.show_scores, T::视图_叠加匹配分)
                        .on_hover_text(T::说明_匹配分);
                    ui.checkbox(&mut self.show_diffs, T::视图_叠加帧差)
                        .on_hover_text(T::说明_帧差);
                    crate::theme::内部分隔线(ui);
                    if ui.checkbox(&mut self.dark, T::视图_深色主题).changed() {
                        码::记日志(码::切换主题, format!("{}", if self.dark { "深色" } else { "浅色" }), );
                        let ctx = ui.ctx().clone();
                        crate::theme::应用(&ctx, self.dark);
                        self.selftest.mark("浅色/深色主题切换", "已切换");
                    }

                    ui.menu_button("子窗口风格", |ui| {
                        let 风格 = ["自动（按系统）", "Win11 亚克力", "Win10 高斯", "关闭"];
                        for (i, 名) in 风格.iter().enumerate() {
                            if ui
                                .selectable_label(self.窗口风格 == i as u8, *名)
                                .clicked()
                            {
                                self.窗口风格 = i as u8;
                                if i == 3 {
                                    let _ = crate::acrylic::取消亚克力(T::新建_标题);
                                } else if let Err(e) = crate::acrylic::设亚克力(
                                    T::新建_标题,
                                    self.dark,
                                    false,
                                    self.窗口风格,
                                ) {
                                    码::记日志(码::窗口风格切换失败, format!("{e}（下次开窗生效）"));
                                }
                                ui.close();
                            }
                        }
                    });

                    crate::theme::内部分隔线(ui);

                    ui.menu_button(T::菜单_面板焦点, |ui| {
                        for p in 面板::全部 {
                            if ui
                                .selectable_label(self.焦点面板 == Some(p), p.取名称())
                                .clicked()
                            {
                                self.焦点面板 = Some(p);
                                ui.close();
                            }
                        }
                    })
                    .response
                    .on_hover_text(T::焦点_说明);
                });

                ui.menu_button(T::菜单_插件, |ui| {
                    if ui.button(T::插件_管理).clicked() {
                        self.show_components = true;
                        self.刷新组件快照();
                        ui.close();
                    }
                    crate::theme::内部分隔线(ui);
                    for i in 0..4usize {
                        if ui.button(T::插件_项名(i)).clicked() {
                            self.插件详情[i] = true;
                            ui.close();
                        }
                    }
                })
                .response
                .on_hover_text("插件列表：第一项固定「插件管理」，其余点开 = 各自详情");

                ui.menu_button(T::菜单_帮助, |ui| {
                    for (i, 名) in T::帮助_条目.iter().enumerate() {
                        if ui.button(*名).clicked() {
                            self.show_about[i] = true;
                            ui.close();
                        }
                    }
                });
            });
            self.selftest.mark("菜单栏 MenuBar", "5 个菜单");
        });
    }

    pub(super) fn 页面导航(&mut self, ui: &mut egui::Ui) {
        let 蓝 = egui::Color32::from_rgb(0x2D, 0x8C, 0xFF);

        let 开始页 = self.当前页 == 页面::开始;

        egui::Panel::top("页面导航")
            .exact_size(40.0)
            .resizable(false)
            .show_separator_line(!开始页)
            .show(ui, |ui| {
                if 开始页 {
                    ui.painter().rect_filled(
                        ui.max_rect(),
                        0.0,
                        if self.dark {
                            egui::Color32::from_rgb(0x32, 0x32, 0x32)
                        } else {
                            egui::Color32::from_rgb(0xE9, 0xE9, 0xE9)
                        },
                    );
                }

                ui.spacing_mut().button_padding = egui::vec2(12.0, 7.0);
                ui.horizontal_centered(|ui| {
                    ui.add_space(10.0);
                    let (r, _) =
                        ui.allocate_exact_size(egui::vec2(26.0, 26.0), egui::Sense::hover());

                    if self.应用图标.is_none() && !self.图标已试 {
                        self.图标已试 = true;
                        if let Some(ic) = crate::load_icon() {
                        let img = egui::ColorImage::from_rgba_unmultiplied(
                            [ic.width as usize, ic.height as usize],
                            &ic.rgba,
                        );
                            self.应用图标 = Some(ui.ctx().load_texture(
                                "应用图标",
                                img,
                                egui::TextureOptions::LINEAR,
                            ));
                        }
                    }
                    match &self.应用图标 {
                        Some(t) => {
                            ui.painter().image(
                                t.id(),
                                r,
                                egui::Rect::from_min_max(
                                    egui::pos2(0.0, 0.0),
                                    egui::pos2(1.0, 1.0),
                                ),
                                egui::Color32::WHITE,
                            );
                        }
                        None => {

                            ui.painter()
                                .rect_filled(r, egui::CornerRadius::same(5), 蓝);
                            ui.painter().text(
                                r.center(),
                                egui::Align2::CENTER_CENTER,
                                "喵",
                                egui::FontId::proportional(15.0),
                                egui::Color32::WHITE,
                            );
                        }
                    }
                    if self.当前页 == 页面::开始 {
                        return;
                    }
                    ui.add_space(16.0);
                    for p in 页面::全部 {
                        let 选 = self.当前页 == p;
                        let mut t = egui::RichText::new(p.取名称()).size(14.0);
                        if 选 {
                            t = t.strong();
                        }
                        let 按 = ui.add(
                            egui::Button::new(t)
                                .frame(false)
                                .min_size(egui::vec2(56.0, 0.0)),
                        );
                        if 按.clicked() {
                            self.当前页 = p;
                            码::记日志(码::切换页面, format!("{}页", p.取名称()));
                        }
                        if 选 {
                            let rr = 按.rect;
                            ui.painter().line_segment(
                                [
                                    egui::pos2(rr.left() + 8.0, rr.bottom() + 1.0),
                                    egui::pos2(rr.right() - 8.0, rr.bottom() + 1.0),
                                ],
                                egui::Stroke::new(2.0, 蓝),
                            );
                        }
                    }
                });
            });
    }
}
