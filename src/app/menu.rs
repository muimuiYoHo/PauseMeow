//! 菜单栏与顶部页面导航（从 app.rs 拆出，2026-10-21）。

use super::*;

impl App {
    // ── 菜单栏 ──────────────────────────────────────────
    pub(super) fn menu(&mut self, ui: &mut egui::Ui) {
        egui::Panel::top("menubar").show(ui, |ui| {
            egui::MenuBar::new().ui(ui, |ui| {
                ui.menu_button(T::菜单_文件, |ui| {
                    if ui.button(T::文件_打开_系统对话框).clicked() {
                        self.open_system_dialog();
                        ui.close();
                    }
                    // ⚠️ 「模拟分析」（`engine::sim` 造的假数据）**已删除** ——
                    //    它只用来撑 UI 形态，却让人分不清"这个界面到底能不能干活"。
                    //    现在**没素材就是空的**，要看数据必须真的打开一个视频。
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
                    // 子窗口风格（2026-10-20）：主窗口放弃透明，只影响原生子窗口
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
                    // 主窗口的「窗口风格」切换**已撤**（2026-10-20）：
                    // layered 窗口上 Acrylic/Mica 都不生效，切了只会"黑屏/无变化"。
                    // 亚克力只保留给原生子窗口（新建项目 / 关于）。


                    crate::theme::内部分隔线(ui);
                    // 「按住标题栏拖动」这句操作说明走浮层，不占菜单里的版面
                    // ── 面板布局（2026-10-17 用户要求**暂时注释掉**，不占菜单版面；
                    //    要恢复：把下面整段解开即可）──
                    // ui.menu_button(T::菜单_面板布局, |ui| {
                    //     for p in 面板::全部 {
                    //         let 当前 = self.停靠[p.序号()];
                    //         ui.menu_button(
                    //             format!("{}　·　{}", p.取名称(), 当前.取名称()),
                    //             |ui| {
                    //                 for 位 in [
                    //                     停靠位::左,
                    //                     停靠位::右,
                    //                     停靠位::上,
                    //                     停靠位::下,
                    //                     停靠位::中,
                    //                 ] {
                    //                     if ui
                    //                         .selectable_label(当前 == 位, 位.取名称())
                    //                         .clicked()
                    //                     {
                    //                         self.停靠面板到(p, 位);
                    //                         ui.close();
                    //                     }
                    //                 }
                    //             },
                    //         );
                    //     }
                    //     crate::theme::内部分隔线(ui);
                    //     if ui.button(T::布局_恢复默认).clicked() {
                    //         ui.close();
                    //     }
                    // })
                    // .response
                    // .on_hover_text(T::布局_说明);
                    // ── 面板焦点（2026-10-17 用户新增：**指定面板获得焦点**）──
                    // 点一个面板名 → 它获得焦点（青色环；与鼠标点击同一套机制）。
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
                // 插件：**菜单列表**（2026-10-17 用户定案）——
                // 第一项**固定为「插件管理」**（打开管理窗口）；下面四项各开
                // 自己的详情子窗（标题 = 项名，与插件窗口里的列表一一对应）。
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
                // 帮助：三项各开**自己那一个**窗（索引与 `帮助_条目` 一一对应）。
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

    /// 顶部页面导航（菜单栏之下）：**logo + 三个无边框导航按钮**。
    /// 开始页**只显示 logo**（PR 首页没有那条导入/编辑/导出）。
    pub(super) fn 页面导航(&mut self, ui: &mut egui::Ui) {
        let 蓝 = egui::Color32::from_rgb(0x2D, 0x8C, 0xFF);
        // 开始页：导航条整条铺 #323232（用户 2026-10-19 定），**并且用背景色隐掉分割线**
        //（开始页要和下面的内容区区分开，但不能靠一条线）
        let 开始页 = self.当前页 == 页面::开始;
        // 页面导航：**固定高度不可拖**（40px 导航条，拖高度没有意义；
        // 它就是 PR 顶部那条 logo + 导入/编辑/导出，不是可调整的面板）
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
                // 导航按钮：统一 padding（2026-10-19 用户定：别用固定尺寸，太长太扁）
                ui.spacing_mut().button_padding = egui::vec2(12.0, 7.0);
                ui.horizontal_centered(|ui| {
                    ui.add_space(10.0);
                    let (r, _) =
                        ui.allocate_exact_size(egui::vec2(26.0, 26.0), egui::Sense::hover());
                    // logo = **应用图标**（用户定 2026-10-19）；纹理只解一次
                    // （⚠️ 不能每帧 decode：512×512 PNG + 重新上传纹理非常贵）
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
                            // 兜底：图标解不出来就还是蓝方块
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
