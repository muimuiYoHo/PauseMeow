//! 工作页布局喵 面板摆哪都在这

use super::*;

impl App {
    pub(super) fn 绘制布局(&mut self, ui: &mut egui::Ui) {

        self.本帧面板区 = [None; 面板::全部.len()];

        if !self.设备已记 && self.frames_drawn >= 1 {
            self.设备已记 = true;
            let 行 = crate::device::拼装设备信息行(crate::device::采集设备信息());
            码::静默记日志(码::设备信息, format!("{行}"));
        }

        ui.painter()
            .rect_filled(ui.max_rect(), 0.0, crate::theme::背景(self.dark));
        let ctx = ui.ctx().clone();

        if std::env::var("ZT_FOCUS").is_ok() {
            let (ac, ip, lp) = ctx.input(|i| {
                (i.pointer.any_click(), i.pointer.interact_pos(), i.pointer.latest_pos())
            });
            if ac {
                码::记日志(
                    码::调试帧,
                    format!("any_click={ac} interact_pos={ip:?} latest_pos={lp:?}"),
                );
            }
        }

        if !self.自检已跑过 && self.frames_drawn > 90 {
            self.自检已跑过 = true;
            let 失败 = self.selftest.失败项();
            let (已通过, 总项) = self.selftest.count();
            码::记日志(
                码::自检完成,
                format!(
                    "{已通过}/{总项} 项通过 · {} 项不通过 · 无弹窗模式 {}",
                    失败.len(),
                    std::env::var("ZT_NOSELFTEST").is_ok(),
                ),
            );
            if !失败.is_empty() && std::env::var("ZT_NOSELFTEST").is_err() {
                self.自检已因失败弹出 = true;

                let 名单: Vec<&str> = 失败.iter().map(|i| i.name).collect();
                码::记日志(
                    码::自检失败,
                    format!("自检：{} 项不通过：{}（已自动打开自检面板）", 名单.len(), 名单.join("、")),
                );
            }
        }

        let 期望 = if self.dark {
            egui::Theme::Dark
        } else {
            egui::Theme::Light
        };
        if ctx.theme() != 期望 {
            crate::theme::应用(&ctx, self.dark);
        }

        self.tick(&ctx);
        self.dump_drive(&ctx);
        self.handle_dropped(&ctx);
        self.hotkeys(&ctx);
        self.轮询导出(&ctx);

        self.menu(ui);
        self.页面导航(ui);

        self.windows(&ctx);

        match self.当前页 {
            页面::开始 => {
                self.绘制开始页(ui);
                return;
            }
            页面::导出 => {
                self.绘制导出页(ui);
                return;
            }
            页面::工作 => {

                match self.当前区 {
                    区::编辑 => {}
                }
            }
        }
        self.绘制状态栏(ui);

        for 位 in 停靠位::顺序 {
            let 列表 = self.该位的面板(位);
            for p in 列表 {
                self.绘制单面板(ui, p, 位);
            }
        }
        self.绘制中央区(ui);

        if let Some((层, 区)) = self.焦点框.take() {

            const 环内缩: f32 = crate::theme::焦点粗细 + 2.0;
            // egui 的中央面板有时没把右边面板扣掉喵 焦点环得自己夹一下 不然会框到隔壁
        let 聚焦 = self.焦点面板;
            let 区 = 夹到邻板(区, 聚焦, &self.本帧面板区);
            ctx.layer_painter(层).rect_stroke(
                区.shrink(环内缩),
                3.0,
                egui::Stroke::new(crate::theme::焦点粗细, crate::theme::焦点),
                egui::StrokeKind::Inside,
            );
        }

    }

    pub(super) fn 绘制面板头(&mut self, ui: &mut egui::Ui, p: 面板) {
        let 高 = ui.spacing().interact_size.y.max(20.0);
        ui.horizontal(|ui| {

            let (grip_rect, grip) =
                ui.allocate_exact_size(egui::vec2(24.0, 高), egui::Sense::click_and_drag());
            {
                let 色 = if grip.dragged() {
                    crate::theme::焦点
                } else if grip.hovered() {
                    ui.visuals().widgets.hovered.fg_stroke.color
                } else {
                    ui.visuals().weak_text_color()
                };
                ui.painter_at(grip_rect).text(
                    egui::pos2(grip_rect.left() + 5.0, grip_rect.center().y),
                    egui::Align2::LEFT_CENTER,
                    "⠿",
                    egui::FontId::proportional(14.0),
                    色,
                );
            }

            if grip.double_clicked() {

                self.面板尺寸[p.序号()] = p.默认尺寸();
                self.尺寸需重置[p.序号()] = true;
            }

            if grip.hovered() && !grip.dragged() {
                grip.on_hover_text(format!("{}\n{}", T::布局_拖动提示, T::布局_双击重置));
            }

            let (名, _) = ui.allocate_exact_size(
                egui::vec2(ui.available_width().max(20.0), 高),
                egui::Sense::hover(),
            );
            ui.painter_at(名).text(
                egui::pos2(名.left() + 2.0, 名.center().y),
                egui::Align2::LEFT_CENTER,
                p.取名称(),
                egui::FontId::proportional(14.0),
                ui.visuals().strong_text_color(),
            );
        });

        crate::theme::内部分隔线(ui);
    }

    #[allow(dead_code)]
    pub(super) fn 绘制吸附层(&mut self, ctx: &egui::Context) {
        let Some(拖动面板) = self.拖动中 else {
            self.吸附目标 = None;
            self.吸附候选 = None;
            return;
        };
        let 区域 = ctx.content_rect();

        const 脱离阈值: f32 = 12.0;

        const 边: f32 = 0.18;

        const 停留帧数: u32 = 3;

        let pos = ctx.pointer_latest_pos();

        let 位移 = ctx
            .input(|i| i.pointer.press_origin().zip(pos).map(|(a, b)| a.distance(b)))
            .unwrap_or(0.0);
        if 位移 < 脱离阈值 {
            self.吸附目标 = None;
            self.吸附候选 = None;
            ctx.request_repaint();
            return;
        }

        let (目标, 在窗口内) = match pos {
            Some(p) if 区域.contains(p) => (停靠位::判断命中(区域, 边, p), true),

            _ => (停靠位::中, false),
        };

        if self.吸附候选 != Some(目标) {
            self.吸附候选 = Some(目标);
            self.吸附停留 = 0;
        } else if 在窗口内 {
            self.吸附停留 = self.吸附停留.saturating_add(1);
        }
        if 在窗口内 && self.吸附停留 >= 停留帧数 {
            self.吸附目标 = Some(目标);
        } else if !在窗口内 {
            self.吸附目标 = None;
        }

        ctx.set_cursor_icon(if 在窗口内 {
            egui::CursorIcon::Grabbing
        } else {
            egui::CursorIcon::NotAllowed
        });

        let painter = ctx.layer_painter(egui::LayerId::new(
            egui::Order::Foreground,
            egui::Id::new("吸附层"),
        ));

        painter.rect_filled(区域, 0.0, egui::Color32::from_black_alpha(110));

        match (在窗口内, self.吸附目标) {

            (false, _) => {
                painter.text(
                    区域.center(),
                    egui::Align2::CENTER_CENTER,
                    T::布局_取消停靠,
                    egui::FontId::proportional(18.0),
                    crate::theme::焦点,
                );
            }

            (true, Some(位)) => {
                let 高亮 = 位.取区域(区域, 边);

                painter.rect_filled(高亮, 4.0, crate::theme::焦点.linear_multiply(0.28));
                painter.rect_stroke(
                    高亮,
                    4.0,
                    egui::Stroke::new(crate::theme::焦点粗细, crate::theme::焦点),
                    egui::StrokeKind::Inside,
                );
                painter.text(
                    高亮.center(),
                    egui::Align2::CENTER_CENTER,
                    T::布局_面板在某位(拖动面板.取名称(), 位.取名称()),
                    egui::FontId::proportional(18.0),
                    egui::Color32::WHITE,
                );
            }

            (true, None) => {}
        }

        if ctx.input(|i| i.pointer.any_released()) {

            if 在窗口内 {
                if let Some(位) = self.吸附目标 {
                    self.停靠面板到(拖动面板, 位);
                }
            }
            self.拖动中 = None;
            self.吸附目标 = None;
            self.吸附候选 = None;
            self.吸附停留 = 0;
        }
        ctx.request_repaint();
    }
}

fn 夹到邻板(区: egui::Rect, 聚焦: Option<面板>, 各区: &[Option<egui::Rect>]) -> egui::Rect {
    let mut r = 区;
    let Some(聚焦) = 聚焦 else {
        return r;
    };
    for (i, q) in 面板::全部.iter().enumerate() {
        if *q == 聚焦 {
            continue;
        }
        let Some(qr) = 各区.get(i).and_then(|v| *v) else {
            continue;
        };

        if qr.min.x > r.min.x + 0.5 && qr.min.x < r.max.x {
            r.max.x = r.max.x.min(qr.min.x);
        }

        if qr.max.x < r.max.x - 0.5 && qr.max.x > r.min.x {
            r.min.x = r.min.x.max(qr.max.x);
        }

        if qr.min.y > r.min.y + 0.5 && qr.min.y < r.max.y {
            r.max.y = r.max.y.min(qr.min.y);
        }
        if qr.max.y < r.max.y - 0.5 && qr.max.y > r.min.y {
            r.min.y = r.min.y.max(qr.max.y);
        }
    }
    r
}

#[cfg(test)]
mod tests {
    use super::*;

    fn 区(x0: f32, y0: f32, x1: f32, y1: f32) -> egui::Rect {
        egui::Rect::from_min_max(egui::pos2(x0, y0), egui::pos2(x1, y1))
    }

    #[test]
    fn 夹到邻板_右邻超宽时收回右边界() {

        let 预览 = 区(320.0, 74.0, 1507.1, 670.7);
        let 操作 = 区(1150.7, 74.0, 1450.7, 670.7);
        let mut 各区: [Option<egui::Rect>; 4] = [None; 4];
        各区[面板::操作.序号()] = Some(操作);
        let r = 夹到邻板(预览, Some(面板::预览), &各区);
        assert_eq!(r.max.x, 1150.7);
        assert_eq!((r.min.x, r.min.y, r.max.y), (320.0, 74.0, 670.7));
    }

    #[test]
    fn 夹到邻板_左右邻时收两边() {
        let 属性 = 区(0.0, 74.0, 320.0, 670.7);
        let 操作 = 区(1150.7, 74.0, 1450.7, 670.7);
        let mut 各区: [Option<egui::Rect>; 4] = [None; 4];
        各区[面板::参数.序号()] = Some(属性);
        各区[面板::操作.序号()] = Some(操作);

        let r = 夹到邻板(区(0.0, 74.0, 1450.7, 670.7), Some(面板::预览), &各区);
        assert_eq!(r.min.x, 320.0);
        assert_eq!(r.max.x, 1150.7);
    }

    #[test]
    fn 夹到邻板_不重叠时原样返回_未知邻板安全() {
        let r0 = 区(320.0, 74.0, 1150.7, 670.7);
        let mut 各区: [Option<egui::Rect>; 4] = [None; 4];
        各区[面板::参数.序号()] = Some(区(0.0, 74.0, 320.0, 670.7));
        assert_eq!(夹到邻板(r0, Some(面板::预览), &各区), r0);

        assert_eq!(夹到邻板(r0, None, &各区), r0);
        assert_eq!(夹到邻板(r0, Some(面板::预览), &[None; 4]), r0);
    }
}
