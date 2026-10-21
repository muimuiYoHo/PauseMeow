//! 各种子窗口喵 原生窗口和详情窗

use super::*;

impl App {

    pub(super) fn windows(&mut self, ctx: &egui::Context) {

        let 原样 = ctx.global_style();
        ctx.global_style_mut(|st| {
            st.text_styles
                .insert(egui::TextStyle::Heading, egui::FontId::proportional(13.0));
            st.spacing.item_spacing = egui::vec2(6.0, 6.0);
            st.spacing.button_padding = egui::vec2(12.0, 6.0);
            st.spacing.interact_size.y = 26.0;
            let 圆 = egui::CornerRadius::same(6);
            for w in [
                &mut st.visuals.widgets.inactive,
                &mut st.visuals.widgets.hovered,
                &mut st.visuals.widgets.active,
                &mut st.visuals.widgets.open,
            ] {
                w.corner_radius = 圆;
            }

            let (控, 悬, 激) = if self.dark {
                (
                    egui::Color32::from_rgb(0x2A, 0x2A, 0x2A),
                    egui::Color32::from_rgb(0x38, 0x38, 0x38),
                    egui::Color32::from_rgb(0x44, 0x44, 0x44),
                )
            } else {
                (
                    egui::Color32::from_rgb(0xEC, 0xEC, 0xEC),
                    egui::Color32::from_rgb(0xE2, 0xE2, 0xE2),
                    egui::Color32::from_rgb(0xD6, 0xD6, 0xD6),
                )
            };
            st.visuals.widgets.inactive.bg_fill = 控;
            st.visuals.widgets.inactive.weak_bg_fill = 控;
            st.visuals.widgets.hovered.bg_fill = 悬;
            st.visuals.widgets.hovered.weak_bg_fill = 悬;
            st.visuals.widgets.active.bg_fill = 激;
            st.visuals.widgets.active.weak_bg_fill = 激;
        });

        for i in 0..T::帮助_条目.len() {

            let 关id = egui::Id::new(("关于关闭", i));
            let 视口 = egui::ViewportId::from_hash_of(("关于", i));
            if ctx.data(|d| d.get_temp::<bool>(关id)).unwrap_or(false) {
                ctx.data_mut(|d| d.remove::<bool>(关id));
                self.show_about[i] = false;
                ctx.send_viewport_cmd_to(视口, egui::ViewportCommand::Close);
            }
            if !self.show_about[i] {
                continue;
            }
            let 关于标 = egui::Id::new(("关于首次", i));
            if ctx.data(|d| d.get_temp::<bool>(关于标)).is_none() {
                ctx.data_mut(|d| d.insert_temp(关于标, true));
                码::记日志(码::打开关于页, format!("{}", T::帮助_条目[i]));
            }

            let 构 = egui::ViewportBuilder::default()
                .with_title(T::帮助_条目[i])
                .with_inner_size([560.0, 540.0])
                .with_min_inner_size([420.0, 300.0])
                .with_resizable(true)
                .with_minimize_button(true)

                .with_transparent(true);
            ctx.show_viewport_deferred(视口, 构, move |ui, _类| {

                if ui.ctx().input(|i| i.viewport().close_requested()) {
                    ui.ctx().data_mut(|d| d.insert_temp(关id, true));
                }

                子窗开亚克力(ui, T::帮助_条目[i], ui.visuals().dark_mode);

                let 遮罩 = if ui.visuals().dark_mode {
                    egui::Color32::from_rgba_unmultiplied(0x1A, 0x1A, 0x1A, 178)
                } else {
                    egui::Color32::from_rgba_unmultiplied(0xF2, 0xF2, 0xF2, 178)
                };
                egui::CentralPanel::default()
                    .frame(
                        egui::Frame::NONE
                            .inner_margin(egui::Margin::same(14))
                            .fill(遮罩),
                    )
                    .show(ui, |ui| {
                        egui::ScrollArea::vertical()
                            .auto_shrink([false, false])
                            .show(ui, |ui| match i {
                                0 => 关于_本喵页(ui),
                                1 => 关于_字体页(ui),
                                _ => 关于_许可页(ui),
                            });
                    });
            });
        }

        if self.采集窗 {
            let 标记已关 = ctx
                .data(|d| d.get_temp::<bool>(egui::Id::new("采集已关")))
                .unwrap_or(false);

            let 动作已关 = {
                let g = self.采集态.lock().unwrap_or_else(|e| e.into_inner());
                g.动作 == 2
            };
            if 标记已关 || 动作已关 {
                ctx.data_mut(|d| d.remove::<bool>(egui::Id::new("采集已关")));
                self.采集态
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .动作 = 0;
                self.采集窗 = false;
                ctx.send_viewport_cmd_to(
                    egui::ViewportId::from_hash_of("信息采集"),
                    egui::ViewportCommand::Close,
                );
            }
        }
        if self.采集窗 {
            let 视口 = egui::ViewportId::from_hash_of("信息采集");
            let 关id = egui::Id::new("采集关闭");
            let 态 = self.采集态.clone();
            let 要显示 = true;
            if 要显示 {
                let 构 = egui::ViewportBuilder::default()
                    .with_title("信息采集")
                    .with_inner_size([620.0, 400.0])
                    .with_min_inner_size([560.0, 200.0])
                    .with_resizable(true)
                    .with_minimize_button(true)

                    .with_transparent(true);
                ctx.show_viewport_deferred(视口, 构, move |ui, _类| {
                    if ui.ctx().input(|i| i.viewport().close_requested()) {

                        ui.ctx().data_mut(|d| {
                            d.insert_temp(egui::Id::new("采集已关"), true);
                            d.insert_temp(关id, true);
                        });
                    }
                    if ui
                        .ctx()
                        .data(|d| d.get_temp::<bool>(关id))
                        .unwrap_or(false)
                    {

                        let mut g = 态.lock().unwrap_or_else(|e| e.into_inner());
                        if g.动作 != 2 {
                            码::记日志(码::采集窗口关闭, "用户点 X 关闭（视为暂不上传）");
                        }
                        g.动作 = 2;
                        ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                        return;
                    }

                    子窗开亚克力(ui, "信息采集", ui.visuals().dark_mode);
                    let 遮 = if ui.visuals().dark_mode {
                        egui::Color32::from_rgba_unmultiplied(0x1A, 0x1A, 0x1A, 178)
                    } else {
                        egui::Color32::from_rgba_unmultiplied(0xF2, 0xF2, 0xF2, 178)
                    };

                    ui.ctx().request_repaint();
                    ui.ctx().request_repaint_of(egui::ViewportId::ROOT);

                    ui.painter().rect_filled(ui.max_rect(), 0.0, 遮);

                    {
                        let 键 = egui::Id::new(("自适应高度", ui.ctx().viewport_id()));
                        let 高 = ui.ctx().data(|d| d.get_temp::<f32>(键)).unwrap_or(0.0);
                        let 偏移 = ((ui.available_height() - 高) / 2.0).max(0.0);
                        if 偏移 > 4.0 {
                            ui.add_space(偏移);
                        }
                    }
                    let 内容 = egui::Frame::NONE
                        .inner_margin(egui::Margin::symmetric(24, 20))
                        .show(ui, |ui| {

                            let 宽 = ui.available_width().min(760.0);
                            ui.set_min_width(宽);
                            ui.set_max_width(宽);
                            let mut g = 态.lock().unwrap_or_else(|e| e.into_inner());
                            match g.阶段 {

                                0 => {
                                    ui.label(
                                        egui::RichText::new("能让本喵看看你的设备喵？")
                                            .size(24.0)
                                            .strong(),
                                    );
                                    ui.add_space(10.0);
                                    ui.label(
                                        "喵将采集：CPU信息 · 显卡信息 · 内存信息 · 屏幕分辨率 · 系统版本信息 · 程序版本信息",
                                    );
                                    ui.add_space(6.0);
                                    ui.label("不会偷偷拿你的任何个人文件/隐私信息/浏览器记录喵");
                                    ui.add_space(22.0);
                                    ui.label("邮箱（可选）");
                                    ui.add_space(8.0);

                                    ui.add(
                                        egui::TextEdit::singleline(&mut g.邮箱)
                                            .hint_text("you@example.com")
                                            .margin(egui::Margin::symmetric(10, 10))
                                            .vertical_align(egui::Align::Center)
                                            .desired_width(f32::INFINITY),
                                    );
                                    ui.add_space(22.0);
                                    绘制底部栏(ui, "取消之后就不会再触发了，可以在 ini 中修改采集状态以再次触发", 112.0 * 2.0 + 12.0, |ui| {
                                        if 绘制主按钮(ui, "同意并上传") {

                                            g.阶段 = 1;
                                            g.结果.clear();
                                            码::记日志(
                                                码::采集窗口阶段,
                                                format!(
                                                    "询问 → 上传中（邮箱{}）",
                                                    if g.邮箱.trim().is_empty() { "未填" } else { "已填" },
                                                ),
                                            );
                                            let 态2 = 态.clone();
                                            let 邮箱 = g.邮箱.clone();
                                            std::thread::spawn(move || {
                                                let 服务 = crate::collect::service::信息采集服务::default();
                                                let 设 = crate::collect::model::采集设置 {
                                                    同意: 1,
                                                    邮箱: 邮箱.clone(),
                                                    已上传: false,
                                                };
                                                保存采集选择并记日志(&服务, &设);
                                                码::记日志(码::采集选择, "同意");
                                                let (阶段, 结果) = match 服务.上报(&邮箱) {
                                                    Ok(回执) => {
                                                        let 摘要 = 回执.摘要();
                                                        码::记日志(码::采集上报, 摘要.clone());
                                                        (2u8, 摘要)
                                                    }
                                                    Err(错误) => {
                                                        let 文 = 错误.to_string();
                                                        码::记日志(码::信息采集失败, 文.clone());
                                                        (3u8, 文)
                                                    }
                                                };
                                                码::记日志(
                                                    码::采集窗口阶段,
                                                    if 阶段 == 2 {
                                                        "上传中 → 成功"
                                                    } else {
                                                        "上传中 → 失败"
                                                    },
                                                );
                                                let mut g2 = 态2
                                                    .lock()
                                                    .unwrap_or_else(|e| e.into_inner());
                                                g2.阶段 = 阶段;
                                                g2.结果 = 结果;
                                            });
                                        }
                                        ui.add_space(12.0);
                                        if 绘制次按钮(ui, "暂不上传") {
                                            let 服务 = crate::collect::service::信息采集服务::default();
                                            let 设 = crate::collect::model::采集设置 {
                                                同意: 2,
                                                邮箱: g.邮箱.clone(),
                                                已上传: false,
                                            };
                                            保存采集选择并记日志(&服务, &设);
                                            码::记日志(码::采集选择, "暂不上传");
                                            码::记日志(码::采集窗口关闭, "用户选择：暂不上传");
                                            ui.ctx().data_mut(|d| {
                                                d.insert_temp(egui::Id::new("采集已关"), true)
                                            });
                                            ui.ctx().send_viewport_cmd(
                                                egui::ViewportCommand::Close,
                                            );
                                        }
                                    });
                                }

                                1 => {
                                    ui.label(
                                        egui::RichText::new("正在上传…").size(24.0).strong(),
                                    );
                                    ui.add_space(16.0);
                                    ui.horizontal(|ui| {
                                        ui.add(egui::Spinner::new());
                                        ui.add_space(8.0);
                                        ui.label("稍等一下喵");
                                    });
                                    ui.add_space(12.0);
                                    ui.add(
                                        egui::ProgressBar::new(0.0)
                                            .animate(true)
                                            .desired_width(f32::INFINITY)
                                            .desired_height(6.0),
                                    );
                                    ui.add_space(10.0);
                                    ui.weak("不想等关掉窗口也可以喵，记录已经存进日志了喵");
                                }

                                2 => {

                                    ui.label(
                                        egui::RichText::new("上传好了，谢谢喵").size(24.0).strong(),
                                    );
                                    ui.add_space(14.0);
                                    ui.label("收到你的设备信息了，谢谢喵 o(〃＾▽＾〃)o");
                                    ui.add_space(22.0);
                                    绘制底部栏(ui, "这条已经存进数据库了", 112.0, |ui| {
                                        if 绘制主按钮(ui, "完成") {
                                            码::记日志(码::采集窗口关闭, "成功页点「完成」");
                                            ui.ctx().data_mut(|d| {
                                                d.insert_temp(egui::Id::new("采集已关"), true)
                                            });
                                            ui.ctx().send_viewport_cmd(
                                                egui::ViewportCommand::Close,
                                            );
                                        }
                                    });
                                }

                                _ => {

                                    ui.label(
                                        egui::RichText::new("没传上去").size(24.0).strong(),
                                    );
                                    ui.add_space(14.0);
                                    ui.label("怪了喵，以后再试也可以喵~");
                                    ui.add_space(10.0);
                                    ui.weak(
                                        "不影响使用。想再试可以在喵工作的依赖/信息采集.ini中修改值以重新触发",
                                    );
                                    ui.add_space(22.0);
                                    绘制底部栏(ui, "记录已写进日志", 112.0, |ui| {
                                        if 绘制次按钮(ui, "关闭") {
                                            码::记日志(码::采集窗口关闭, "失败页点「关闭」");
                                            ui.ctx().data_mut(|d| {
                                                d.insert_temp(egui::Id::new("采集已关"), true)
                                            });
                                            ui.ctx().send_viewport_cmd(
                                                egui::ViewportCommand::Close,
                                            );
                                        }
                                    });
                                }
                            }
                        });
                    crate::theme::自适应高度(ui, 内容.response.rect.height(), 200.0);
                });
            }
        }

        if self.show_components {

            if ctx.data(|d| d.get_temp::<bool>(egui::Id::new("插件窗首次"))).is_none() {
                ctx.data_mut(|d| d.insert_temp(egui::Id::new("插件窗首次"), true));
                码::记日志(码::打开插件窗, "");
            }
            let 视口 = egui::ViewportId::from_hash_of("插件");

            if let Some(动作) = ctx.data(|d| d.get_temp::<u8>(egui::Id::new("插件待办"))) {
                ctx.data_mut(|d| d.remove::<u8>(egui::Id::new("插件待办")));
                self.show_components = false;
                match 动作 {
                    1 => self.刷新组件快照(),
                    2 => self.开始下载mui(),
                    3 => self.开始下载插件(engine::dlss::CUDA插件组成),
                    4 => self.开始下载插件(engine::dlss::DLSS插件组成),
                    10..=13 => self.插件详情[(动作 - 10) as usize] = true,
                    _ => {}
                }
            }
            let 关id = egui::Id::new("插件关闭");
            let 态 = self.插件态.clone();
            let mut 要显示 = true;
            let mut 要关 = false;
            {
                let mut g = 态.lock().unwrap_or_else(|e| e.into_inner());
                if g.动作 == 9 {
                    g.动作 = 0;
                    self.show_components = false;
                    要关 = true;
                    要显示 = false;
                } else {
                    let 动作 = g.动作;
                    g.动作 = 0;
                    match 动作 {
                        1 => self.刷新组件快照(),
                        2 => self.开始下载mui(),
                        3 => self.开始下载插件(engine::dlss::CUDA插件组成),
                        4 => self.开始下载插件(engine::dlss::DLSS插件组成),
                        10..=13 => {
                            self.插件详情[(动作 - 10) as usize] = true;
                        }
                        _ => {}
                    }
                    self.同步插件态(&mut g);
                }
            }
            if 要关 {
                ctx.send_viewport_cmd_to(视口, egui::ViewportCommand::Close);
            }
            if 要显示 {
                let 构 = egui::ViewportBuilder::default()
                    .with_title(T::插件_窗口标题)
                    .with_inner_size([600.0, 520.0])
                    .with_min_inner_size([420.0, 300.0])
                    .with_resizable(true)
                    .with_minimize_button(true)
                    .with_transparent(true);
                ctx.show_viewport_deferred(视口, 构, move |ui, _类| {
                    if ui.ctx().input(|i| i.viewport().close_requested()) {
                        ui.ctx().data_mut(|d| d.insert_temp(关id, true));
                    }
                    if ui
                        .ctx()
                        .data(|d| d.get_temp::<bool>(关id))
                        .unwrap_or(false)
                    {
                        let mut g = 态.lock().unwrap_or_else(|e| e.into_inner());
                        g.动作 = 9;
                        return;
                    }

                    子窗开亚克力(ui, T::插件_窗口标题, ui.visuals().dark_mode);
                    let 遮 = if ui.visuals().dark_mode {
                        egui::Color32::from_rgba_unmultiplied(0x1A, 0x1A, 0x1A, 178)
                    } else {
                        egui::Color32::from_rgba_unmultiplied(0xF2, 0xF2, 0xF2, 178)
                    };

                    ui.painter().rect_filled(ui.max_rect(), 0.0, 遮);
                    let 内容 = egui::Frame::NONE
                        .inner_margin(egui::Margin::same(14))
                        .show(ui, |ui| {

                            let 宽 = ui.available_width().min(760.0);
                            ui.set_min_width(宽);
                            ui.set_max_width(宽);
                            let g = 态.lock().unwrap_or_else(|e| e.into_inner());

                            ui.horizontal(|ui| {
                                ui.set_min_height(30.0);
                                ui.label(
                                    egui::RichText::new(T::插件_说明)
                                        .size(12.5)
                                        .color(crate::theme::弱文字色(ui)),
                                );
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        if ui
                                            .add(
                                                egui::Button::new(
                                                    egui::RichText::new(T::组件_刷新).size(14.0),
                                                )
                                                .min_size(egui::vec2(92.0, 30.0)),
                                            )
                                            .clicked()
                                        {
                                            ui.ctx().data_mut(|d| {
                                                d.insert_temp(egui::Id::new("插件待办"), 1u8)
                                            });
                                            ui.ctx().data_mut(|d| d.insert_temp(关id, true));
                                            ui.ctx()
                                                .send_viewport_cmd(egui::ViewportCommand::Close);
                                        }
                                    },
                                );
                            });
                            ui.add_space(10.0);
                            crate::theme::内部分隔线(ui);

                            for i in 0..4usize {
                                let (当前, 按钮) = match g.态[i] {
                                    0 => (插件态::就绪, None),
                                    1 => (
                                        插件态::缺失,
                                        Some(if i == 0 {
                                            T::组件_下载
                                        } else {
                                            T::插件_下载缺失
                                        }),
                                    ),
                                    2 => (插件态::下载中(g.进度[i]), None),
                                    _ => (插件态::筹备中, None),
                                };
                                ui.add_space(8.0);
                                let (点名, 点钮) = 插件行(ui, T::插件_项名(i), 当前, 按钮);

                                if 点名 {
                                    码::记日志(码::插件详情, format!("{}", T::插件_项名(i)));
                                    ui.ctx().data_mut(|d| {
                                        d.insert_temp(egui::Id::new("插件待办"), 10 + i as u8)
                                    });
                                    ui.ctx().data_mut(|d| d.insert_temp(关id, true));
                                    ui.ctx()
                                        .send_viewport_cmd(egui::ViewportCommand::Close);
                                }
                                if 点钮 {

                                    let 编号 = if i == 0 { 2u8 } else { 2 + i as u8 };
                                    ui.ctx().data_mut(|d| {
                                        d.insert_temp(egui::Id::new("插件待办"), 编号)
                                    });
                                    ui.ctx().data_mut(|d| d.insert_temp(关id, true));
                                    ui.ctx()
                                        .send_viewport_cmd(egui::ViewportCommand::Close);
                                }
                                ui.add_space(8.0);
                                if i < 3 {
                                    crate::theme::内部分隔线(ui);
                                }
                            }
                            ui.add_space(8.0);
                            crate::theme::内部分隔线(ui);
                            ui.add_space(10.0);
                            组件子行(ui, "NGX 核心（驱动自带，无需下载）", g.核心, "");
                        });
                    crate::theme::自适应高度(ui, 内容.response.rect.height(), 260.0);
                });
            }
        }

        for i in 0..4usize {
            if self.插件详情[i] {
                self.插件详情窗(ctx, i);
            }
        }

        if self.export_report.is_some() {

            let 视口 = egui::ViewportId::from_hash_of("导出结果");
            let 关id = egui::Id::new("导出结果关闭");
            if ctx.data(|d| d.get_temp::<bool>(关id)).unwrap_or(false) {
                ctx.data_mut(|d| d.remove::<bool>(关id));
                self.export_report = None;
                ctx.send_viewport_cmd_to(视口, egui::ViewportCommand::Close);
            }
            let 导出成功 = self.export_ok;
            if let Some(报告) = self.export_report.clone() {
                if ctx
                    .data(|d| d.get_temp::<bool>(egui::Id::new("导出结果首次")))
                    .is_none()
                {
                    ctx.data_mut(|d| d.insert_temp(egui::Id::new("导出结果首次"), true));
                    码::记日志(码::导出结果弹窗, "");
                }
                let 构 = egui::ViewportBuilder::default()
                    .with_title(T::导出结果_窗口标题)
                    .with_inner_size([520.0, 320.0])
                    .with_min_inner_size([380.0, 200.0])
                    .with_resizable(true)
                    .with_minimize_button(true)
                    .with_transparent(true);
                ctx.show_viewport_deferred(视口, 构, move |ui, _类| {
                    if ui.ctx().input(|i| i.viewport().close_requested()) {
                        ui.ctx().data_mut(|d| d.insert_temp(关id, true));
                    }

                    子窗开亚克力(ui, T::导出结果_窗口标题, ui.visuals().dark_mode);
                    let 遮 = if ui.visuals().dark_mode {
                        egui::Color32::from_rgba_unmultiplied(0x1A, 0x1A, 0x1A, 178)
                    } else {
                        egui::Color32::from_rgba_unmultiplied(0xF2, 0xF2, 0xF2, 178)
                    };

                    ui.painter().rect_filled(ui.max_rect(), 0.0, 遮);
                    let 内容 = egui::Frame::NONE
                        .inner_margin(egui::Margin::symmetric(24, 20))
                        .show(ui, |ui| {

                            let 宽 = ui.available_width().min(760.0);
                            ui.set_min_width(宽);
                            ui.set_max_width(宽);

                            let mut 段 = 报告.split("\n\n");
                            let 标 = 段.next().unwrap_or_default();
                            let 正文 = 段.next().unwrap_or_default();
                            let 细节: Vec<&str> = 段.collect();

                            let 色 = if 导出成功 {
                                egui::Color32::from_rgb(80, 190, 110)
                            } else {
                                egui::Color32::from_rgb(230, 110, 90)
                            };
                            ui.label(
                                egui::RichText::new(标)
                                    .size(24.0)
                                    .strong()
                                    .color(色),
                            );
                            ui.add_space(12.0);
                            if !正文.is_empty() {
                                ui.label(egui::RichText::new(正文).size(13.5));
                                ui.add_space(10.0);
                            }
                            for 块 in 细节 {
                                for 行 in 块.lines() {
                                    ui.label(
                                        egui::RichText::new(行)
                                            .size(12.0)
                                            .color(crate::theme::弱文字色(ui)),
                                    );
                                }
                            }
                            ui.add_space(22.0);
                            绘制底部栏(ui, "", 112.0, |ui| {
                                if 绘制主按钮(ui, T::导出结果_确定) {

                                    ui.ctx().data_mut(|d| d.insert_temp(关id, true));
                                    ui.ctx().send_viewport_cmd(
                                        egui::ViewportCommand::Close,
                                    );
                                }
                            });
                        });
                    crate::theme::自适应高度(ui, 内容.response.rect.height(), 150.0);
                });
            }
        }

        ctx.set_global_style(原样);
    }

    pub(super) fn 插件详情窗(&mut self, ctx: &egui::Context, i: usize) {
        let 视口 = egui::ViewportId::from_hash_of(("插件详情", i));
        let 态 = self.插件详情态[i].clone();

        {
            let mut 动作 = 态.lock().unwrap_or_else(|e| e.into_inner());
            match *动作 {
                1 => {
                    *动作 = 0;
                    match i {
                        0 => self.开始下载mui(),
                        1 => self.开始下载插件(engine::dlss::CUDA插件组成),
                        2 => self.开始下载插件(engine::dlss::DLSS插件组成),
                        _ => {}
                    }
                }
                2 => {
                    *动作 = 0;
                    self.插件详情[i] = false;
                    ctx.send_viewport_cmd_to(视口, egui::ViewportCommand::Close);
                    return;
                }
                _ => {}
            }
        }

        let 快照 = self.组件快照.clone();
        let 说明: &'static str = match i {
            0 => crate::ui_text::插件_mui说明,
            1 => crate::ui_text::插件_cuda说明,
            2 => crate::ui_text::插件_dlss说明,
            _ => crate::ui_text::插件_提纯说明,
        };
        let mut 行们: Vec<(String, bool, String)> = Vec::new();
        let mut 组成缺 = false;
        let mut 进度: Option<(u64, u64)> = None;
        match i {
            0 => {
                组成缺 = !快照.mui;
                进度 = self.mui下载;
            }
            1 | 2 => {
                if i == 1 {
                    行们.push((
                        format!("超分工具 {}", engine::dlss::工具名),
                        快照.工具超分,
                        String::new(),
                    ));
                    行们.push((
                        format!("DLISR 引擎 {}", engine::dlss::引擎名),
                        快照.dlisr,
                        String::new(),
                    ));
                } else {
                    行们.push((
                        format!("帧生成工具 {}", engine::dlss::帧生成工具名),
                        快照.工具zt,
                        String::new(),
                    ));
                    行们.push((
                        format!("帧生成引擎 {}", engine::dlss::帧生成引擎名),
                        快照.帧生成.is_some(),
                        快照.帧生成.clone().unwrap_or_default(),
                    ));
                    行们.push((
                        format!("DLAA 引擎 {}", engine::dlss::DLAA引擎名),
                        快照.dlaa.is_some(),
                        快照.dlaa.clone().unwrap_or_default(),
                    ));
                }
                let 组成 = if i == 1 {
                    engine::dlss::CUDA插件组成
                } else {
                    engine::dlss::DLSS插件组成
                };
                组成缺 = !engine::dlss::插件缺失项(组成).is_empty();
                进度 = self
                    .dlss下载
                    .as_ref()
                    .filter(|(名, _, _)| 组成.iter().any(|(_, f)| f == 名))
                    .map(|(_, 已, 总)| (*已, *总));
            }
            _ => {}
        }
        let 标题 = crate::ui_text::插件_项名(i);
        let 深色 = self.dark;
        let 构 = egui::ViewportBuilder::default()
            .with_title(标题)
            .with_inner_size([520.0, 240.0])
            .with_min_inner_size([380.0, 150.0])
            .with_resizable(true)
            .with_minimize_button(true)
            .with_transparent(true);
        ctx.show_viewport_deferred(视口, 构, move |ui, _类| {

            crate::theme::应用(ui.ctx(), 深色);
            if ui.ctx().input(|i2| i2.viewport().close_requested()) {
                *态.lock().unwrap_or_else(|e| e.into_inner()) = 2;
            }

            子窗开亚克力(ui, 标题, 深色);
            let 遮 = if ui.visuals().dark_mode {
                egui::Color32::from_rgba_unmultiplied(0x1A, 0x1A, 0x1A, 178)
            } else {
                egui::Color32::from_rgba_unmultiplied(0xF2, 0xF2, 0xF2, 178)
            };
            ui.painter().rect_filled(ui.max_rect(), 0.0, 遮);

            {
                let 键 = egui::Id::new(("自适应高度", ui.ctx().viewport_id()));
                let 高 = ui.ctx().data(|d| d.get_temp::<f32>(键)).unwrap_or(0.0);
                let 偏移 = ((ui.available_height() - 高) / 2.0).max(0.0);
                if 偏移 > 4.0 {
                    ui.add_space(偏移);
                }
            }

            let 内容 = egui::Frame::NONE
                .inner_margin(egui::Margin::same(14))
                .show(ui, |ui| {
                    let 宽 = ui.available_width().min(560.0);
                    ui.set_min_width(宽);
                    ui.set_max_width(宽);
                    ui.label(说明);
                    ui.add_space(6.0);
                    crate::theme::内部分隔线(ui);
                    ui.add_space(6.0);
                    for (名, 就绪, 版本) in &行们 {
                        组件子行(ui, 名, *就绪, 版本);
                    }
                    ui.add_space(8.0);
                    if i == 3 {
                        ui.label(
                            egui::RichText::new(crate::ui_text::插件_筹备中)
                                .color(crate::theme::弱文字色(ui)),
                        );
                    } else if let Some((已, 总)) = 进度 {
                        ui.horizontal(|ui| {
                            ui.spinner();
                            if 总 > 0 {
                                crate::theme::下载进度条(ui, 已, 总);
                            } else {
                                ui.label(crate::ui_text::组件_下载中);
                            }
                        });
                    } else if 组成缺 {
                        ui.horizontal(|ui| {
                            ui.colored_label(
                                egui::Color32::from_rgb(230, 170, 70),
                                crate::ui_text::组件_缺失,
                            );
                            if ui.button(crate::ui_text::组件_下载).clicked() {
                                *态.lock().unwrap_or_else(|e| e.into_inner()) = 1;
                            }
                        });
                    } else {
                        ui.colored_label(
                            egui::Color32::from_rgb(80, 190, 110),
                            crate::ui_text::组件_就绪,
                        );
                    }
                });
            crate::theme::自适应高度(ui, 内容.response.rect.height(), 150.0);
        });
    }
}
