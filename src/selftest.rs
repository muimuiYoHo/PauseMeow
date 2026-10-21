//! 自检清单：把「egui 能不能覆盖工具所需 UI 形态」变成一张可勾选的验收表。
//! 每一项都在真实使用到的那一刻被标为通过 —— 不是静态写死的清单。

use eframe::egui;
use std::sync::atomic::{AtomicU32, Ordering};

static SHAPES: AtomicU32 = AtomicU32::new(0);

pub fn note_shapes(n: usize) {
    SHAPES.store(n as u32, Ordering::Relaxed);
}
pub fn shapes() -> u32 {
    SHAPES.load(Ordering::Relaxed)
}

#[derive(Clone)]
pub struct Item {
    pub cat: &'static str,
    pub name: &'static str,
    /// None = 尚未触发；Some(true) = 已通过
    pub ok: Option<bool>,
    pub note: String,
}

pub struct SelfTest {
    pub items: Vec<Item>,
    pub fps: f32,
    /// 纹理上传次数 —— 用来证明预览确实在刷新（而不是卡在第一帧）
    pub tex_uploads: u32,
}

impl SelfTest {
    pub fn new() -> Self {
        use Item as I;
        let mk = |cat: &'static str, name: &'static str| I {
            cat,
            name,
            ok: None,
            note: String::new(),
        };
        let mut items = Vec::new();

        for (c, n) in [
            ("输入控件", "按钮 Button"),
            ("输入控件", "滑块 Slider"),
            ("输入控件", "数值框 DragValue"),
            ("输入控件", "复选框 Checkbox"),
            ("输入控件", "下拉框 ComboBox"),
            ("输入控件", "文本输入 TextEdit"),
            ("输入控件", "进度条 ProgressBar"),
            ("输入控件", "折叠面板 CollapsingHeader"),
            ("输入控件", "标签页选择 SelectableLabel"),
            ("布局", "菜单栏 MenuBar"),
            ("布局", "左侧面板 SidePanel"),
            ("布局", "底部面板 TopBottomPanel"),
            ("布局", "中央面板 CentralPanel"),
            ("布局", "浮窗 Window"),
            ("布局", "网格 Grid"),
            ("布局", "滚动区 ScrollArea"),
            ("自绘交互", "时间轴色块绘制"),
            ("自绘交互", "播放头拖动定位"),
            ("自绘交互", "滚轮缩放"),
            ("自绘交互", "右键上下文菜单"),
            ("自绘交互", "悬停提示 on_hover_text"),
            ("自绘交互", "分数/帧差曲线叠加"),
            ("系统集成", "中文字体嵌入"),
            ("系统集成", "浅色/深色主题切换"),
            ("系统集成", "后台线程 + 进度回传"),
            ("系统集成", "文件拖放"),
            ("系统集成", "快捷键"),
            ("系统集成", "剪贴板读写"),
            ("系统集成", "系统文件对话框 rfd"),
            ("数据与纹理", "灰度帧纹理上传"),
            ("数据与纹理", "大列表虚拟滚动"),
            ("数据与纹理", "日志滚动区"),
        ] {
            let mut it = mk(c, n);
            // 启动即成立的项直接标通过
            if matches!(
                n,
                "中文字体嵌入"
                    | "左侧面板 SidePanel"
                    | "底部面板 TopBottomPanel"
                    | "中央面板 CentralPanel"
                    | "浮窗 Window"
            ) {
                it.ok = Some(true);
                it.note = "启动时已建立".into();
            }
            items.push(it);
        }
        Self {
            items,
            fps: 0.0,
            tex_uploads: 0,
        }
    }

    /// 标记某项通过
    pub fn mark(&mut self, name: &str, note: impl Into<String>) {
        if let Some(it) = self.items.iter_mut().find(|i| i.name == name) {
            it.ok = Some(true);
            let s = note.into();
            if !s.is_empty() {
                it.note = s;
            }
        }
    }

    pub fn count(&self) -> (usize, usize) {
        let done = self.items.iter().filter(|i| i.ok == Some(true)).count();
        (done, self.items.len())
    }

    /// 明确**不通过**的项（`Some(false)`）。
    ///
    /// ⚠️ `None` 不算失败 —— 那是"需要真实鼠标/键盘才能验证"的项，
    /// 无头环境或用户没操作过时它就一直空着，不能因此判定功能坏了。
    pub fn 失败项(&self) -> Vec<&Item> {
        self.items.iter().filter(|i| i.ok == Some(false)).collect()
    }

    /// 生成纯文本报告（用于 --dump 自检模式）
    pub fn report(&self) -> String {
        let (done, total) = self.count();
        let mut s = format!("egui 能力自检：{}/{} 项通过\n", done, total);
        let mut cat = "";
        for it in &self.items {
            if it.cat != cat {
                cat = it.cat;
                s.push_str(&format!("\n【{}】\n", cat));
            }
            let m = match it.ok {
                Some(true) => "✔",
                _ => "○",
            };
            s.push_str(&format!(
                "  {} {}{}\n",
                m,
                it.name,
                if it.note.is_empty() {
                    String::new()
                } else {
                    format!("  — {}", it.note)
                }
            ));
        }
        s.push_str(&format!(
            "\n【运行时指标】\n  纹理上传 {} 次（每次 400×225 灰度 = 90 KB）\n",
            self.tex_uploads
        ));
        s
    }

    pub fn show(&mut self, ui: &mut egui::Ui) {
        let (done, total) = self.count();
        let ratio = if total > 0 { done as f32 / total as f32 } else { 0.0 };
        ui.horizontal(|ui| {
            ui.add(
                egui::ProgressBar::new(ratio)
                    .desired_width(220.0)
                    .text(format!("{}/{}", done, total)),
            );
            if done == total {
                ui.colored_label(egui::Color32::from_rgb(40, 140, 80), "全部通过");
            } else {
                ui.label("拖动时间轴 / 改参数 / 按快捷键可继续点亮");
            }
        });
        ui.separator();

        egui::ScrollArea::vertical()
            .max_height(420.0)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let mut cat = "";
                for it in self.items.iter_mut() {
                    if it.cat != cat {
                        cat = it.cat;
                        ui.add_space(4.0);
                        ui.label(egui::RichText::new(cat).strong());
                    }
                    ui.horizontal(|ui| {
                        let (icon, col) = match it.ok {
                            Some(true) => ("✔", egui::Color32::from_rgb(40, 140, 80)),
                            _ => ("○", ui.visuals().weak_text_color()),
                        };
                        ui.colored_label(col, icon);
                        ui.label(it.name);
                        if !it.note.is_empty() {
                            ui.weak(format!("— {}", it.note));
                        }
                    });
                }
            });
        self.mark("滚动区 ScrollArea", "自检面板自身");

        ui.separator();
        ui.label(egui::RichText::new("运行时指标").strong());
        egui::Grid::new("metrics").num_columns(2).striped(true).show(ui, |ui| {
            ui.label("界面帧率");
            ui.label(format!("{:.0} fps", self.fps));
            ui.end_row();
            ui.label("时间轴图元/帧");
            ui.label(format!("{} 个", shapes()));
            ui.end_row();
            ui.label("纹理上传次数");
            ui.label(format!("{} 次（每次 90 KB）", self.tex_uploads));
            ui.end_row();
        });
    }
}

impl Default for SelfTest {
    fn default() -> Self {
        Self::new()
    }
}

/// 自检清单状态测试（纯内存，不依赖 egui）。
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_启动即通过项与总数() {
        let st = SelfTest::new();
        let (done, total) = st.count();
        assert_eq!((done, total), (5, 32), "5 项启动即成立 / 共 32 项");
        assert!(!st.items.is_empty());
        assert_eq!(st.fps, 0.0);
        assert_eq!(st.tex_uploads, 0);
    }

    #[test]
    fn mark_命中项置通过并记备注() {
        let mut st = SelfTest::new();
        st.mark("按钮 Button", "自检点了");
        let it = st.items.iter().find(|i| i.name == "按钮 Button").expect("项存在");
        assert_eq!(it.ok, Some(true));
        assert_eq!(it.note, "自检点了");
        assert_eq!(st.count().0, 6);
    }

    #[test]
    fn mark_未知项不崩溃() {
        let mut st = SelfTest::new();
        st.mark("不存在的项", "x");
        assert_eq!(st.count(), (5, 32));
    }

    #[test]
    fn 失败项_只统计明确失败() {
        let mut st = SelfTest::new();
        st.items[0].ok = Some(false);
        let 失败 = st.失败项();
        assert_eq!(失败.len(), 1);
        assert_eq!(失败[0].name, st.items[0].name);
        st.items[1].ok = None;
        assert_eq!(st.失败项().len(), 1, "None 不算失败");
    }

    #[test]
    fn 图形计数_note_shapes累加() {
        let 前 = shapes();
        note_shapes(3);
        assert!(shapes() >= 前 + 3);
    }
}

