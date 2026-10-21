//! 工作页布局：停靠面板装配 + 面板标题栏 + 拖拽吸附层（从 app.rs 拆出）。

use super::*;

impl App {
    pub(super) fn 绘制布局(&mut self, ui: &mut egui::Ui) {
        // 每帧重新记录面板矩形（切页/换布局后不会残留上一帧的旧值）
        self.本帧面板区 = [None; 面板::全部.len()];
        // 设备信息：**启动首帧**就记一次（诊断/复现问题时要看硬件）
        if !self.设备已记 && self.frames_drawn >= 1 {
            self.设备已记 = true;
            let 行 = crate::device::拼装设备信息行(crate::device::采集设备信息());
            码::静默记日志(码::设备信息, format!("{行}"));
        }

        // 颜色热更新（2026-10-20）：`依赖/颜色.ini` 改过就重载 + 重设主题。
        // 1 秒节流 —— 每帧 stat 一次文件不贵，但没必要。
        if self.上次查颜色.elapsed().as_secs_f32() > 1.0 {
            self.上次查颜色 = std::time::Instant::now();
            if crate::palette::变了() {
                crate::palette::重载配色();
                let c = ui.ctx().clone();
                crate::theme::应用(&c, self.dark);
                码::静默记日志(码::颜色热更新, "");
            }
        }

        // 不透明兜底底色（2026-10-19）：`clear_color` 已改成全透明
        // （给新建项目窗的原生亚克力让路），主窗口必须自己铺一层 ——
        // 否则窗口边缘那 1~2px 会露出桌面（老 bug：底边一条灰白横线）。
        // 兜底底色**交给 `页底()`** —— 它已经按"预混管线"处理好了三档：
        // `透明度.页底 = 0` 时返回透明（不画，露出 Acrylic）/ 中间值预混 / 255 实色。
        // 以前这里写死 `#1E1E1E`，所以把透明度调成 0 也看不到透明（被这层顶着）。
        // 底色**由面板自己渲染**（用户 2026-10-20：不需要中间磨砂层 ——
        // 那层只是给"不透明窗口"垫底用的，现在面板 `panel_fill` / `页底()`
        // 已经自己铺满；这里只留一层极简纯色兜边，防止 1~2px 边缘露黑）。
        ui.painter()
            .rect_filled(ui.max_rect(), 0.0, crate::theme::背景(self.dark));
        let ctx = ui.ctx().clone();
        // 调试入口：ZT_FOCUS=1 时每帧打印指针的点击/位置（只读，不改行为）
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

        // ── 自检：**只在有项不通过时**才自动弹窗 ──
        //
        // 跑一小会儿（让启动即成立的项都 mark 完）之后检查一次：
        //   · 有 `Some(false)` → 弹窗告知（只弹一次，不反复打扰）
        //   · 全通过 / 只有 `None` → 静默，什么都不做
        // `ZT_NOSELFTEST=1` 时连弹都不弹（抓屏/自动化）。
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
                // 自检窗口已删（2026-10-20）：不弹窗，日志记一笔就够
                let 名单: Vec<&str> = 失败.iter().map(|i| i.name).collect();
                码::记日志(
                    码::自检失败,
                    format!("自检：{} 项不通过：{}（已自动打开自检面板）", 名单.len(), 名单.join("、")),
                );
            }
        }

        // ⚠️ eframe 的 theme_preference 默认是 `System`，**窗口/系统主题一变化就会把
        //    我们设的深色顶掉**（表现：启动是深色，动一下就变浅色）。
        //    每帧对一次，成本只是一次比较。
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
        // 页面路由：开始 / 导出独占整页（不要状态栏与 4 面板），编辑页走原布局
        // ⚠️ 子窗口必须在**页面分发之前**画（2026-10-20 修的 bug）：
        //    以前它在 `match` 之后，而「开始 / 导出」两个分支都是 `x; return;`，
        //    于是「关于 / 插件 / 自检」这些窗口**只在工作页才显示**。
        //    窗口是 Area（浮在最上层），提前画不影响层级。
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
                // 工作页可以挂多个「区」，但**同一时刻只显示一个**（用户定 2026-10-19）。
                // 切区 = 直接刷新（区不自带 UI 状态）；重数据全在 App 上（analysis /
                // previewer / live / 纹理 / 存档）→ 切区不丢、也不重算。
                // 将来加区：在这里画区标签条 + match 分发即可，别把数据塞进区里。
                match self.当前区 {
                    区::编辑 => {} // 编辑区 = 下面那套 4 面板
                }
            }
        }
        self.绘制状态栏(ui);

        // 侧边与上下：上 → 下 → 左 → 右（顺序决定嵌套层级）
        for 位 in 停靠位::顺序 {
            let 列表 = self.该位的面板(位);
            for p in 列表 {
                self.绘制单面板(ui, p, 位);
            }
        }
        self.绘制中央区(ui);
        // ── 拖拽改变停靠位：**暂时停用**（2026-10-10）──
        //
        // 用户实测反馈：面板**任意位置**一拽就会触发位置移动，而按设计应该只有
        // 标题栏那个 `⠿` 抓手能触发。也就是说"谁在吃这个拖动"还没查清 ——
        // 与其先改判定，不如**先把整个功能关掉**（用户原话：这个功能先不要）。
        //
        // 现在只有一条路能改停靠位：菜单栏 → 面板布局 → 选位（那条路走
        // `停靠到`，与本函数无关）。`吸附层` / `拖动中` 这套代码**完整保留**，
        // 等抓手判定查清后把这一行取消注释即可恢复。
        //
        // ── 焦点环：**所有面板画完之后**统一描一遍 ──
        //
        // 2026-10-17 修「节目和操作的面板焦点边框会融合」：旧版在面板自己画完
        // 之后立刻描边，后画的面板背景会盖掉它一截（环断开、与邻板黑缝粘连）。
        // 这里统一补画：向内收 2px + 圆角 3 —— 环明确待在聚焦面板内部。
        if let Some((层, 区)) = self.焦点框.take() {
            // 内缩 = 焦点环粗细 + 2px：面板之间的黑缝只有 ~2pt，旧版只缩 2px 时
            // 环的外沿会贴到分隔条/相邻面板的边上，看起来像两块面板共用一条边框
            // （用户 2026-10-21 报「节目和操作面板的焦点边框融合」）。
            // 多留 2px 内边距后，环明确待在被聚焦面板内部，和邻板有可见间隙。
            const 环内缩: f32 = crate::theme::焦点粗细 + 2.0;
            let 聚焦 = self.焦点面板;
            let 区 = 夹到邻板(区, 聚焦, &self.本帧面板区);
            ctx.layer_painter(层).rect_stroke(
                区.shrink(环内缩),
                3.0,
                egui::Stroke::new(crate::theme::焦点粗细, crate::theme::焦点),
                egui::StrokeKind::Inside,
            );
        }
        // self.绘制吸附层(&ctx);
    }

    // ── 面板标题栏：**只有抓手**能拖动面板 ──
    //
    // ## 为什么又收回小把手（曾经的两种做法都不对）
    //
    //   · 15×15 小方块 → 指针稍偏就落到 label 上，`drag_started()` 永不触发，
    //     表现为「抓手无效」。
    //   · 整条标题栏都能拖 → 面板里随手一拽就把面板拖走了（用户实测后要求收回）。
    //
    // 现在的折中：**抓手 = `⠿` 图标本身**，但把它的命中区放大到 24×标题栏高，
    // 并且**标题栏其余部分完全不注册拖动**（连 `Sense::click` 都不给）。
    // 也就是说想拖面板必须按住那个六点抓手，误触概率大幅下降。
    //
    // 另外「浮窗不该触发」= 拖动过程中**不要弹悬停提示**（那个 tooltip 会在
    // 拖面板时跟着指针乱飘，非常挡视线）。所以提示只在 `hovered && !dragged` 时挂。
    pub(super) fn 绘制面板头(&mut self, ui: &mut egui::Ui, p: 面板) {
        let 高 = ui.spacing().interact_size.y.max(20.0);
        ui.horizontal(|ui| {
            // ── 抓手：24px 宽的命中区，里面画 `⠿` ──
            //    注意这里**不**用 `allocate_exact_size` 铺满剩余宽度，
            //    只占 24px；剩下的标题名交给下面的 `Sense::hover`（无拖动）。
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
            // 抓手已不能拖动面板（见上）→ 别再给"可以抓住拖走"的手型光标
            // if grip.hovered() && !grip.dragged() {
            //     ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
            // }
            // ⚠️ 拖拽改停靠位**暂时停用**（见 `ui()` 里 `self.吸附层` 那一段注释）：
            //    这里不再把面板标成"拖动中"，于是没有吸附层、也不会落地。
            //    抓手本身仍然可拖（`Sense::click_and_drag` 没动），
            //    这样恢复时只要把下面这行和 `吸附层` 那行一起取消注释。
            // if grip.drag_started() {
            //     self.拖动中 = Some(p);
            // }
            if grip.double_clicked() {
                // 恢复默认尺寸：写意图 + 标脏，下一帧 egui 丢掉记住的尺寸
                self.面板尺寸[p.序号()] = p.默认尺寸();
                self.尺寸需重置[p.序号()] = true;
            }
            // ⚠️ 只在**没在拖**的时候挂提示 —— 拖动中弹 tooltip 会跟着指针乱飘
            if grip.hovered() && !grip.dragged() {
                grip.on_hover_text(format!("{}\n{}", T::布局_拖动提示, T::布局_双击重置));
            }

            // ── 面板名：纯展示，不吃拖动 ──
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
        // 标题栏下面这条是**面板内部**的分隔线 → 浅灰白细线（不是面板之间的黑粗缝）
        crate::theme::内部分隔线(ui);
    }

    // ── 拖动吸附覆盖层 ──
    //
    // 对齐 PR 的三条机制（证据见 `文档/面板停靠机制-PR实测.md`）：
    //
    //   ① `TabUndockThreshold{Left,Right,Up,Down}` —— 有明确"拖离阈值"，
    //      不是一按下就脱离。这里：位移不超过 `脱离阈值` 时**不显示覆盖层**，
    //      原面板仍按原样画（等价于"还没脱离"）；超过才进入停靠模式。
    //   ② `OS_DropTarget::{DragEnter,DragOver,Drop,DragLeave}` —— 悬停目标有明确的
    //      "进入/离开"生命周期。这里用它做**目标防抖**：切换目标必须稳定 `停留帧数`
    //      帧才生效，避免指针划过高亮区边界时到处闪。
    //   ③ `UI_FreeformView::GetSnapThresholds` —— 吸附判定有明确阈值矩形。
    //      这里：命中判定完全走 `停靠位::命中`，与 `停靠位::区域` 的视觉逐像素一致。
    //
    // 另外补 PR 没有但用户会期望的一条：**指针移出窗口 = 取消停靠**（DragLeave），
    // 面板落回原位，而不是被强行吸到最近的边。
    // 暂时没人调用它（拖拽改位已停用）—— 代码整段保留，等抓手判定查清后恢复。
    #[allow(dead_code)]
    pub(super) fn 绘制吸附层(&mut self, ctx: &egui::Context) {
        let Some(拖动面板) = self.拖动中 else {
            self.吸附目标 = None;
            self.吸附候选 = None;
            return;
        };
        let 区域 = ctx.content_rect();

        // 脱离阈值（PR 的 TabUndockThreshold 是像素值，这里按位移算，更抗抖动）
        const 脱离阈值: f32 = 12.0;
        // 命中边带的占比。0.18 是视觉与手感折中：既能一眼看清四条带，中央也够大好点。
        // 原先是 0.22，中央只剩 56% → 极易误吸附；现在四条带各 18%，中央是 64%。
        const 边: f32 = 0.18;
        // 目标防抖：切换目标要连续稳定这么多帧才生效（≈ 60 fps 下 3 帧 = 50 ms）
        const 停留帧数: u32 = 3;

        let pos = ctx.pointer_latest_pos();

        // ── ② 拖离阈值：还没离原点够远 → 视为"还没脱离"，不显示覆盖层 ──
        // 这时也不该吞掉输入，直接返回（松开手什么都不会发生）。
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
            // ③ 指针移出窗口 / 无指针数据 → DragLeave：取消停靠
            _ => (停靠位::中, false),
        };

        // ── ② 目标防抖：候选变化就重新计时，稳定 `停留帧数` 帧才真正生效 ──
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
        // 在窗口内但还没稳定：沿用上一次已生效的目标（首次拖动时两者都为空）

        ctx.set_cursor_icon(if 在窗口内 {
            egui::CursorIcon::Grabbing
        } else {
            egui::CursorIcon::NotAllowed
        });

        let painter = ctx.layer_painter(egui::LayerId::new(
            egui::Order::Foreground,
            egui::Id::new("吸附层"),
        ));
        // 压暗底
        painter.rect_filled(区域, 0.0, egui::Color32::from_black_alpha(110));

        match (在窗口内, self.吸附目标) {
            // 移出窗口：只显示"取消"提示，不画任何高亮区
            (false, _) => {
                painter.text(
                    区域.center(),
                    egui::Align2::CENTER_CENTER,
                    T::布局_取消停靠,
                    egui::FontId::proportional(18.0),
                    crate::theme::焦点,
                );
            }
            // 在窗口内 + 已有稳定目标：高亮该区（**用焦点色 #00A1D6**）
            (true, Some(位)) => {
                let 高亮 = 位.取区域(区域, 边);
                // 底：焦点色低透明度铺一层，边缘比中央亮，暗示"这块会被占用"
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
            // 在窗口内但目标尚未稳定（刚开始拖 / 正在跨区）：不画高亮，避免闪
            (true, None) => {}
        }

        if ctx.input(|i| i.pointer.any_released()) {
            // 只有"在窗口内且目标已稳定"才真正停靠；否则视为取消，面板落回原位。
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

/// 把焦点环矩形夹到「不与其它面板重叠」。
///
/// 为什么需要：egui 0.36 的 `CentralPanel` 在从开始页切进工作页的第一帧，
/// `response.rect` 可能没扣掉右侧停靠面板（实测 预览 区右边界 1507 > 窗口 1450），
/// 直接拿去描环会画到邻板上去（用户 2026-10-21 报「节目和操作面板边框融合」）。
/// 这里只做**几何保险**：不改变布局，只保证焦点环不越出自己那一格。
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
        // 邻板在右边：把右边界收到它的左边界
        if qr.min.x > r.min.x + 0.5 && qr.min.x < r.max.x {
            r.max.x = r.max.x.min(qr.min.x);
        }
        // 邻板在左边：把左边界抬到它的右边界
        if qr.max.x < r.max.x - 0.5 && qr.max.x > r.min.x {
            r.min.x = r.min.x.max(qr.max.x);
        }
        // 邻板在下面/上面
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
        // 预览区（错误地）伸到 1507，操作面板从 1150 开始 → 收回到 1150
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
        // 预览自身矩形被错误地画成从 0 开始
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
        // 聚焦面板未知 / 邻板缺失 → 原样
        assert_eq!(夹到邻板(r0, None, &各区), r0);
        assert_eq!(夹到邻板(r0, Some(面板::预览), &[None; 4]), r0);
    }
}
