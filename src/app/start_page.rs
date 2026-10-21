//! 开始页（整页）绘制（从 app.rs 拆出，2026-10-21）。

use super::*;

impl App {
    /// 开始页（抄 PR 首页）：左栏项目导航 + 中间欢迎语 / 最近使用。
    pub(super) fn 绘制开始页(&mut self, ui: &mut egui::Ui) {
        let 蓝 = egui::Color32::from_rgb(0x2D, 0x8C, 0xFF);
        let 弱 = ui.visuals().weak_text_color();
        let 强 = ui.visuals().strong_text_color();
        // 左栏：项目操作 + 工作区列表 + 当前工作区的存档
        egui::Panel::left("开始_左栏")
            .exact_size(220.0)
            .resizable(false)
            // 用户定（2026-10-19）：左栏与主区之间的分割**不用线**，改用 40px #232323 色带
            .show_separator_line(false)
            // 开始页**统一底色 #1E1E1E**（用户定；默认面板色是 #232323，会跟色带撞色）
            .frame(
                egui::Frame::NONE
                    .fill(crate::theme::页底(self.dark))
                    .inner_margin(egui::Margin::symmetric(10, 8)),
            )
            .show(ui, |ui| {
                let 全部 = self.存档列表.clone();
                ui.add_space(18.0);
                ui.spacing_mut().button_padding = egui::vec2(14.0, 9.0);
                // 用户定：按钮宽度**由文本决定**、靠左（不撑满 —— 撑满太长）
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
                // 用户定：**透明的 padding** —— 用透明填充而不是 `frame(false)`，
                // 这样内边距与「新建项目」一致，两行文字左边缘对齐（frame(false)
                // 会把 padding 一起丢掉，文字就贴到最左了）。
                if ui
                    .add(
                        egui::Button::new(egui::RichText::new("打开项目").size(13.0))
                            .fill(egui::Color32::TRANSPARENT)
                            // 边框也必须去掉：`fill(透明)` 只去掉底，描边还在（会变成
                            // 一个"空心胶囊"，用户要的是纯文字 + 同样的内边距）
                            .stroke(egui::Stroke::NONE)
                            .corner_radius(egui::CornerRadius::same(17)),
                    )
                    .clicked()
                {
                    // TODO(占位)：外部存档读取 —— 用户定「先不开发，仅占位」
                }
                ui.add_space(12.0);
                crate::theme::内部分隔线(ui);
                ui.add_space(8.0);

                // ── 工作区列表 ──
                // 主页 = 空工作区；索引里出现过的非空工作区都列出来。
                // **没有工作区归属的存档一律算主页**（用户定）。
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
                    // 文字**靠左**、不要边框 —— add_sized/Button 都会把文字居中，
                    // 所以这一行手绘：整行可点 + 文字左对齐 + 焦点环同「面板焦点」。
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
                        // 工作区「焦点」= 当前选择的工作区，**用背景色体现，不要边框**
                        //（用户 2026-10-19 定；底色比 #1E1E1E 深一档，选中一眼可见）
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
                    // 当前工作区下的存档（缩进一格；主页收留所有无归属存档）
                    if 选 {
                        let mut 清单: Vec<(String, u64)> = 全部
                            .iter()
                            .filter(|e| e.工作区 == ws)
                            .map(|e| (e.名.clone(), e.最后操作))
                            .collect();
                        清单.sort_by(|a, b| b.1.cmp(&a.1));
                        for (名, 时) in 清单 {
                            // 整行可点 + 悬停变色（2026-10-20）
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
                            ui.add_space(6.0); // 子项之间的呼吸感
                            if 回.clicked() {
                                self.打开存档(&名);
                            }
                        }
                    }
                }

                // 底部：新建工作区（PR 的「新建团队项目」位）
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
                        // TODO(工作区)：新建工作区（先占位，索引已留 `工作区` 字段）
                    }
                });
            });
        // 40px 分隔带：#232323（用户 2026-10-19 定：两个面板之间直接一条色带，不要线）
        // ⚠️ 用 `Frame` 填色而不是 `painter().rect_filled(clip_rect())` ——
        //    panel 的 `clip_rect` 是**整块剩余屏幕**，那么画会把中央区一起糊掉。
        egui::Panel::left("开始_分隔带")
            .exact_size(40.0)
            .resizable(false)
            .show_separator_line(false)
            // 用户定（2026-10-19 晚）：色带也用 **#1E1E1E** —— 开始页整页统一底色，
            // 这 40px 就是纯留白（不再是一条"深色分隔条"）
            .frame(
                egui::Frame::NONE
                    .fill(crate::theme::页底(self.dark)),
            )
            .show(ui, |_ui| {});
        // 中央区底色比面板深一档（PR_底 #1E1E1E）—— 左侧 40px #232323 色带才看得出来
        egui::CentralPanel::default_margins()
            .frame(
                egui::Frame::NONE
                    .fill(crate::theme::页底(self.dark))
                    .inner_margin(egui::Margin::symmetric(20, 0)),
            )
            .show(ui, |ui| {
            ui.add_space(108.0);
            ui.vertical_centered(|ui| {
                // 用户定（2026-10-19 晚）：**欢迎语这一带上下要高一点**（不是字号变大）
                // —— 字号保持 24，靠上下留白把这一块撑高
                ui.label(egui::RichText::new(T::开始_欢迎).size(24.0).color(强));
            });
            ui.add_space(96.0);
            ui.horizontal(|ui| {
                // 用户定（2026-10-19 三改）：标题**小一点** 19 → 16
                ui.label(egui::RichText::new(T::开始_最近使用).size(16.0).strong());
                // 用户定（2026-10-19 三改）：这里原来有个「最后操作 ↓」（和表头那列
                // 重名，两个"最后操作"看着莫名其妙）—— **先隐藏**，位置留给搜索框。
                // 标题右侧先空着；TODO(搜索)：在这里放一个搜索框
                // （`ui.with_layout(right_to_left, |ui| ui.add(TextEdit::singleline(...)))`）
            });
            // 用户定（2026-10-19）：标题下面**不放白线**
            ui.add_space(8.0);
            // 表头
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new(T::开始_列_名称).size(12.0).color(弱));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    // 用户定（2026-10-19 三改）：**删除帧 / 帧数两列先去掉**
                    ui.label(egui::RichText::new(T::开始_列_最后操作).size(12.0).color(弱));
                });
            });
            // 用户定：**表头（类型栏）下面也给一条分隔线**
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
                    // 行高 68；**整行可点 + 悬停变色**（2026-10-20 修：
                    // 原来用 `ui.label`，压根点不动）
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
                    // 每行底部分隔细线
                    crate::theme::内部分隔线(ui);
                    if 回.clicked() {
                        self.打开存档(&e.名);
                    }
                }
            }
        });
    }
}
