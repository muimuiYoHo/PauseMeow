//! App 的**原生子窗口**绘制（从 app.rs 拆出，2026-10-21）。
//!
//! 只放绘制/布局；状态变更仍走 App / 服务层。

use super::*;

impl App {
    // ── 浮窗（Window 仍用 ctx）──────────────────────────
    pub(super) fn windows(&mut self, ctx: &egui::Context) {
        // ── 子窗口统一排版语言（2026-10-20 用户："这还是 rust 的窗口"）──
        //
        // 之前只换了背景，标题还是 egui 默认的 Heading(18pt) 大标题、按钮是默认
        // 灰方块、行距 4px —— 一看就是"另一个应用的窗口"。这里统一成和
        // 「新建项目」同一套：标题 13pt、按钮圆角 6、行距 6、控件底色压深。
        // ⚠️ 只在这一帧的窗口绘制期间生效，画完立刻还原（后面还有主界面绘制）。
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
            // 控件底色：跟子窗口的底拉开一点（不然按钮和背景糊在一起）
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

        // 自检窗口**已删除**（用户 2026-10-20：日志够用，别再弹窗）
        // 自检逻辑本身还在（`selftest.mark(...)` 照旧），只是没有那个窗口了。

        // ── 关于：**三个独立窗**，都要能拖 ──
        //
        // ⚠️ 两条硬规矩：
        //   ① **不要 `anchor()`**。`Area` 每帧都会按锚点重设 `left_top_pos`
        //      （`area.rs` 里 `if let Some((anchor, offset)) = anchor { set_left_top_pos(..) }`），
        //      结果就是"拖了立刻弹回去"。要定位请用 `default_pos` ——
        //      它只在第一次生效，之后位置由 egui 记住，拖动才留得住。
        //   ② 页内容里**只能**用 `theme::内部分隔线` 画横线：`Window` 是 `Area`，
        //      第一趟是"测量趟"，`max_rect` 是整屏，照它铺线会把窗撑成整屏宽
        //      （菜单那条 bug 就是这么来的，见 `theme::内部分隔线` 的 `is_sizing_pass`）。
        for i in 0..T::帮助_条目.len() {
            // 关闭意图用 `ctx.data` 中转（回调借不到 `&mut App`）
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
            // ── **原生窗口**（2026-10-20 用户：用 Windows 原生）──
            // 应用内 `egui::Window` 是画布上的区域（没有 HWND），标题栏只能自绘；
            // 这里开真窗口，标题栏/最小化/关闭全交给系统。
            let 构 = egui::ViewportBuilder::default()
                .with_title(T::帮助_条目[i])
                .with_inner_size([560.0, 540.0])
                .with_min_inner_size([420.0, 300.0])
                .with_resizable(true)
                .with_minimize_button(true)
                // 透明 + Acrylic（2026-10-20：跟新建项目窗一致 ——
                // 之前漏了 transparent，`Frame::NONE` 不铺底 → 整个内容区纯黑）
                .with_transparent(true);
            ctx.show_viewport_deferred(视口, 构, move |ui, _类| {
                // 系统标题栏的 X
                if ui.ctx().input(|i| i.viewport().close_requested()) {
                    ui.ctx().data_mut(|d| d.insert_temp(关id, true));
                }
                // 亚克力（失败可重试；`ZT_NO_ACRYLIC` 关闭）
                子窗开亚克力(ui, T::帮助_条目[i], ui.visuals().dark_mode);
                // 半透明遮罩：亚克力透上来，文字也读得清（和新建窗同款）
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

        // ── 插件（2026-10-17 由「额外组件」改造）──
        // ── 信息采集（首次启动询问）：**原生窗口**（2026-10-20）──
        //
        // 只在 `依赖/信息采集.ini` 不存在时弹（删掉 = 重新问）。
        // 用户选择写回 ini；同意则带可选邮箱走 `collect::上报`（喵加密后）。
        // 这个窗口以后会改成「反馈」—— 结构上把"文案"和"动作"分开就是为了那一天。
        // ⚠️ **动作由子窗口自己处理**（2026-10-21 架构调整）：
        // 主 viewport 在空闲时根本不重绘（`request_repaint` 在 `App::ui` 模式下唤不醒
        // ROOT），所以"子窗口只写动作、主界面来执行"这条路**走不通** ——
        // 表现就是用户点按钮毫无反应。改成子窗口闭包里直接干活。
        if self.采集窗 {
            let 标记已关 = ctx
                .data(|d| d.get_temp::<bool>(egui::Id::new("采集已关")))
                .unwrap_or(false);
            // 兜底：子窗「点 X」会写 动作=2；两条路径任何一条到了都收尾。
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
                    // 透明窗口 + 遮罩 178 → DWM 的 Acrylic 透上来
                    .with_transparent(true);
                ctx.show_viewport_deferred(视口, 构, move |ui, _类| {
                    if ui.ctx().input(|i| i.viewport().close_requested()) {
                        // ⚠️ 主循环读的是「采集已关」（同一个 egui Context 的 data）。
                        // 老写法只写「采集关闭」，主界面不知道 → 窗口每帧被重新 show，
                        // 表现就是「信息采集窗口关不掉」。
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
                        // 点 X = 暂不上传（也算一种明确选择）
                        let mut g = 态.lock().unwrap_or_else(|e| e.into_inner());
                        if g.动作 != 2 {
                            码::记日志(码::采集窗口关闭, "用户点 X 关闭（视为暂不上传）");
                        }
                        g.动作 = 2;
                        ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                        return;
                    }
                    // 亚克力（失败可重试；`ZT_NO_ACRYLIC` 关闭）
                    子窗开亚克力(ui, "信息采集", ui.visuals().dark_mode);
                    let 遮 = if ui.visuals().dark_mode {
                        egui::Color32::from_rgba_unmultiplied(0x1A, 0x1A, 0x1A, 178)
                    } else {
                        egui::Color32::from_rgba_unmultiplied(0xF2, 0xF2, 0xF2, 178)
                    };
                    // 自己这屏要重绘（转圈/进度），也**明确请求主 viewport 重绘**
                    // —— 主界面读不到共享态的话，点了按钮也不会有人处理。
                    ui.ctx().request_repaint();
                    ui.ctx().request_repaint_of(egui::ViewportId::ROOT);
                    // **铺满整个客户区**：`Frame` 只占内容大小，窗口最大化/拉大时
                    // 下面那片没画东西 → 透明 → 直接露出桌面（2026-10-20 用户实拍）
                    ui.painter().rect_filled(ui.max_rect(), 0.0, 遮);
                    // 窗口被拉高 / 最大化时，内容**垂直居中**（不然全挤在顶上）。
                    // 高度用 `自适应高度` 上次记的目标高 —— 第一帧没有就贴顶，无感。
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
                            // 宽度上限 760：最大化时不会把输入框拉成一条
                            let 宽 = ui.available_width().min(760.0);
                            ui.set_min_width(宽);
                            ui.set_max_width(宽);
                            let mut g = 态.lock().unwrap_or_else(|e| e.into_inner());
                            match g.阶段 {
                                // ── 询问 ──
                                0 => {
                                    ui.label(
                                        egui::RichText::new("要不要让我们看看你的设备？")
                                            .size(24.0)
                                            .strong(),
                                    );
                                    ui.add_space(10.0);
                                    ui.label(
                                        "只采集：CPU 型号 · 显卡 · 内存 · 屏幕分辨率 · 系统版本 · 程序版本。",
                                    );
                                    ui.add_space(6.0);
                                    ui.label("不含任何个人文件、视频内容或使用记录。");
                                    ui.add_space(22.0);
                                    ui.label("邮箱（可选，方便我们回访）");
                                    ui.add_space(8.0);
                                    // 单行输入框拉高一倍（默认 ~24 → ~48）：`interact_size` 对
                                    // TextEdit 不生效，高度 = 字体行高 + 上下 margin，只能靠 margin 撑。
                                    ui.add(
                                        egui::TextEdit::singleline(&mut g.邮箱)
                                            .hint_text("you@example.com")
                                            .margin(egui::Margin::symmetric(10, 10))
                                            .vertical_align(egui::Align::Center)
                                            .desired_width(f32::INFINITY),
                                    );
                                    ui.add_space(22.0);
                                    绘制底部栏(ui, "以后可以在 ini 里改", 112.0 * 2.0 + 12.0, |ui| {
                                        if 绘制主按钮(ui, "同意并上传") {
                                            // **自己不阻塞**：立刻切「上传中」，HTTP 丢线程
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
                                // ── 上传中 ──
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
                                    ui.weak("最多等 20 秒；关掉窗口也不影响，记录已经存进日志了。");
                                }
                                // ── 成功 ──
                                2 => {
                                    // 用户不关心服务端回了什么（技术细节只进日志）
                                    ui.label(
                                        egui::RichText::new("上传好了，谢谢喵").size(24.0).strong(),
                                    );
                                    ui.add_space(14.0);
                                    ui.label("我们收到你的设备信息了，谢谢喵");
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
                                // ── 失败 ──
                                _ => {
                                    // 技术原因只进日志（Warn-Core-002），界面只说人话
                                    ui.label(
                                        egui::RichText::new("没传上去").size(24.0).strong(),
                                    );
                                    ui.add_space(14.0);
                                    ui.label("大概是网络不太顺，改天再试也行");
                                    ui.add_space(10.0);
                                    ui.weak(
                                        "不影响使用。想再试可以删掉「依赖/信息采集.ini」重新打开程序。",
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

        // ── 插件：**原生窗口**（2026-10-20 改造）──
        if self.show_components {
            // 只在"刚打开"那一帧记一次
            if ctx.data(|d| d.get_temp::<bool>(egui::Id::new("插件窗首次"))).is_none() {
                ctx.data_mut(|d| d.insert_temp(egui::Id::new("插件窗首次"), true));
                码::记日志(码::打开插件窗, "");
            }
            let 视口 = egui::ViewportId::from_hash_of("插件");
            // 子窗口点按钮时写的待办（它自己已经关窗，这里补执行）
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
                    // 亚克力（失败可重试；`ZT_NO_ACRYLIC` 关闭）
                    子窗开亚克力(ui, T::插件_窗口标题, ui.visuals().dark_mode);
                    let 遮 = if ui.visuals().dark_mode {
                        egui::Color32::from_rgba_unmultiplied(0x1A, 0x1A, 0x1A, 178)
                    } else {
                        egui::Color32::from_rgba_unmultiplied(0xF2, 0xF2, 0xF2, 178)
                    };
                    // **铺满整个客户区**：`Frame` 只占内容大小，窗口最大化/拉大时
                    // 下面那片没画东西 → 透明 → 直接露出桌面（2026-10-20 用户实拍）
                    ui.painter().rect_filled(ui.max_rect(), 0.0, 遮);
                    let 内容 = egui::Frame::NONE
                        .inner_margin(egui::Margin::same(14))
                        .show(ui, |ui| {
                            // 宽度上限 760：最大化时不会把输入框拉成一条
                            let 宽 = ui.available_width().min(760.0);
                            ui.set_min_width(宽);
                            ui.set_max_width(宽);
                            let g = 态.lock().unwrap_or_else(|e| e.into_inner());
                            // 顶栏：说明（小字弱色）+ 右侧「刷新」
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
                            // 列表：行之间留白，不再逐条画线（太碎）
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
                                // 自处理：写待办 + 自己关窗（主窗口重绘时执行）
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
                                    // ⚠️ 原写法 `1 + i` 在 i=1(CUDA) 时撞上 2(下载mui)，
                                    // 正确编号是 2 / 3 / 4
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


        // ── 插件详情（每项一个原生窗口；由插件窗的行点击打开）──
        for i in 0..4usize {
            if self.插件详情[i] {
                self.插件详情窗(ctx, i);
            }
        }

        // ⚠️ 「确认导出」模态框**已删除**。它的入口本来就只有 帮助 → 对话框
        //    （一个演示），导出按钮一直是直接开跑的 —— 于是它就是一块**够不到的死代码**，
        //    顺带把自检项「模态对话框 Modal」也去掉了（见 `selftest.rs`）。
        //    真要在导出前加一道确认，别复活这块，直接在按钮那里接一个弹窗。

        // 导出结果浮窗（成功/失败都弹 —— 用户需要知道写到哪了）
        //
        // ⚠️ 同样**不用 `anchor`**（那会让它拖不动，见上面「关于」那段）。用 `default_pos`
        //    给一个居中偏上的初始位置即可，之后位置由 egui 记住。
        if self.export_report.is_some() {
            // ── 导出结果：**原生窗口**（2026-10-20 改造）──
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
                    // 亚克力（失败可重试；`ZT_NO_ACRYLIC` 关闭）
                    子窗开亚克力(ui, T::导出结果_窗口标题, ui.visuals().dark_mode);
                    let 遮 = if ui.visuals().dark_mode {
                        egui::Color32::from_rgba_unmultiplied(0x1A, 0x1A, 0x1A, 178)
                    } else {
                        egui::Color32::from_rgba_unmultiplied(0xF2, 0xF2, 0xF2, 178)
                    };
                    // **铺满整个客户区**：`Frame` 只占内容大小，窗口最大化/拉大时
                    // 下面那片没画东西 → 透明 → 直接露出桌面（2026-10-20 用户实拍）
                    ui.painter().rect_filled(ui.max_rect(), 0.0, 遮);
                    let 内容 = egui::Frame::NONE
                        .inner_margin(egui::Margin::symmetric(24, 20))
                        .show(ui, |ui| {
                            // 宽度上限 760：最大化时不会把输入框拉成一条
                            let 宽 = ui.available_width().min(760.0);
                            ui.set_min_width(宽);
                            ui.set_max_width(宽);
                            // **层级**（用户 2026-10-20）：标题大字 + 成功绿/失败红，
                            // 正文路径正常字号，编码器/耗时小字弱色。报告按空行分三段。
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
                                    // 自处理：写标记 + 自己关窗。
                                    // 主窗口解除遮挡后会重绘，那时把 export_report 清掉。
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
        // 还原全局样式（别污染后面的主界面绘制）
        ctx.set_global_style(原样);
    }

    /// 插件详情子窗（原生窗口）：只读快照渲染，按钮/关闭通过 `插件详情态` 回传
    /// （`show_viewport_deferred` 借不到 `&mut App`）。
    pub(super) fn 插件详情窗(&mut self, ctx: &egui::Context, i: usize) {
        let 视口 = egui::ViewportId::from_hash_of(("插件详情", i));
        let 态 = self.插件详情态[i].clone();
        // 子窗回传：1 = 请求下载 / 2 = 关窗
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
        // 只读快照（闭包借不到 &mut self，数据在这里算好）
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
            // 子 viewport 有自己的一套 visuals —— 显式按应用主题刷一遍，避免"深色应用里蹦出白窗"
            crate::theme::应用(ui.ctx(), 深色);
            if ui.ctx().input(|i2| i2.viewport().close_requested()) {
                *态.lock().unwrap_or_else(|e| e.into_inner()) = 2;
            }
            // 亚克力：子窗口按标题找 HWND，失败可重试（窗口刚建好时可能枚举不到）
            子窗开亚克力(ui, 标题, 深色);
            let 遮 = if ui.visuals().dark_mode {
                egui::Color32::from_rgba_unmultiplied(0x1A, 0x1A, 0x1A, 178)
            } else {
                egui::Color32::from_rgba_unmultiplied(0xF2, 0xF2, 0xF2, 178)
            };
            ui.painter().rect_filled(ui.max_rect(), 0.0, 遮);
            // 窗口被拉高 / 最大化时内容**垂直居中**（同采集窗）
            {
                let 键 = egui::Id::new(("自适应高度", ui.ctx().viewport_id()));
                let 高 = ui.ctx().data(|d| d.get_temp::<f32>(键)).unwrap_or(0.0);
                let 偏移 = ((ui.available_height() - 高) / 2.0).max(0.0);
                if 偏移 > 4.0 {
                    ui.add_space(偏移);
                }
            }
            // 内容高自适应：`Frame` 只占内容大小（`CentralPanel` 会撑满窗口，取不到内容高）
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
