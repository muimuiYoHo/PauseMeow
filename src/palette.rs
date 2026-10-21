//! 独立颜色管理（2026-10-20）：所有**可调颜色**集中在这里，支持**热更新**。
//!
//! # 用法
//!
//! 改 `喵干活的依赖/颜色.ini`（首次运行会自动生成带注释的模板）：
//!
//! ```ini
//! ; 颜色都是 #RRGGBB
//! 深.面板   = #232323
//! 深.页底   = #1E1E1E
//! 深.文字   = #E8E8E8
//! 深.弱文字 = #8A8A8A
//! 深.强调   = #2D8CFF
//! 深.边框   = #3A3A3A   ; 也支持 8 位：#RRGGBBAA（AA=00 等于"不画"）
//! 浅.面板   = #E4E4E6
//! 浅.页底   = #FAFAFA
//! 浅.文字   = #252528
//! 浅.弱文字 = #6B6B70
//! 浅.强调   = #1E6FD9
//! 浅.边框   = #A9A9B0
//! ```
//!
//! **改完 1 秒内自动生效**（`App` 每帧节流比 mtime），也可以 `Ctrl+Shift+R` 手动刷。
//! 面板透明度不走这里（它是 `ZT_ALPHA` / `theme::面板透明度()` 管的）。
//!
//! # 为什么单独一个模块
//!
//! `theme.rs` 里的 `PR_*` / `LT_*` 是**默认值**（编译期常量，别处还在引用）；
//! 这个模块只在 `theme::应用()` 组装 `Visuals` 时**覆盖**其中几个关键色。
//! 这样改色不用重新编译，也不会把几十处常量引用全搅乱。

use std::collections::HashMap;
use std::sync::{OnceLock, RwLock};

type 表 = HashMap<String, [u8; 4]>;
/// 透明度（0..255，255 = 不透明）单独一张表 —— 值是纯数字，不走颜色解析
type 透表 = HashMap<String, u8>;

fn 透缓存() -> &'static RwLock<Option<透表>> {
    static 透缓存: OnceLock<RwLock<Option<透表>>> = OnceLock::new();
    透缓存.get_or_init(|| RwLock::new(None))
}

fn 缓存() -> &'static RwLock<Option<表>> {
    static 缓存: OnceLock<RwLock<Option<表>>> = OnceLock::new();
    缓存.get_or_init(|| RwLock::new(None))
}

/// `依赖/颜色.ini`
fn 文件() -> std::path::PathBuf {
    crate::engine::ffmpeg_setup::依赖目录().join("颜色.ini")
}

/// 没有时先写一份模板（带注释）—— 用户照着改就行。
fn 写模板() {
    let 模板 = "; 暂停喵 · 颜色（改完 1 秒内自动生效，Ctrl+Shift+R 立即刷）\n\
; 格式：键 = #RRGGBB 。不写的键用内置默认值。\n\
; 面板透明度不在这里（`ZT_ALPHA` 环境变量 / theme::面板透明度()）\n\
\n\
深.面板   = #232323\n\
深.页底   = #1E1E1E\n\
深.文字   = #E8E8E8\n\
深.弱文字 = #8A8A8A\n\
深.强调   = #2D8CFF\n\
深.边框   = #3A3A3A\n\
\n\
浅.面板   = #E4E4E6\n\
浅.页底   = #FAFAFA\n\
浅.文字   = #252528\n\
浅.弱文字 = #6B6B70\n\
浅.强调   = #1E6FD9\n\
浅.边框   = #A9A9B0\n";
    // 透明度那几行**外拼**进来（不动上面的字符串字面量，省得转义踩坑）
    let 模板 = 模板.to_string()
        + "
; 透明度（0..255，255 = 不透明）—— 各层分开调\n"
        + "; 值越大越实，越小越能看到后面 Acrylic 的模糊桌面\n"
        + "; 背景层 = 窗口与面板之间那层底（面板按它预混，调透明度就是向它靠拢）\n"
        + "深.背景 = #1A1A1A\n"
        + "浅.背景 = #F5F5F5\n"
        + "; 基准色 = 模拟 Acrylic 的底色（面板半透明时按它预混）\n"
        + "深.基准 = #141414\n"
        + "浅.基准 = #F0F0F0\n"
        + "; 悬停/选中是叠在面板上的层 —— 这俩的 alpha 真生效\n"
        + "深.悬停 = #3A3A3A\n"
        + "深.选中 = #444444\n"
        + "浅.悬停 = #DCDCDD\n"
        + "浅.选中 = #CECED3\n"
        + "透明度.面板 = 232\n"
        + "透明度.页底 = 240\n";
    let _ = std::fs::write(文件(), 模板);
}

fn 解析方案(文本: &str) -> (表, 透表) {
    let mut 透 = 透表::new();
    let mut m = 表::new();
    for 行 in 文本.lines() {
        let 行 = 行.trim();
        // `;` 和 `//` 是注释（颜色值本身以 `#` 开头，不能拿 `#` 当注释）
        if 行.is_empty() || 行.starts_with(';') || 行.starts_with("//") {
            continue;
        }
        let Some((k, v)) = 行.split_once('=') else {
            continue;
        };
        let v = v.trim().trim_start_matches('#');
        let k = k.trim().to_string();
        // 纯数字 → 透明度；#RRGGBB → 颜色
        if let Ok(a) = v.trim().parse::<u8>() {
            透.insert(k, a);
            continue;
        }
        // `#RRGGBB` 或 `#RRGGBBAA`（用户 2026-10-20：颜色也用透明度）
        if v.len() < 6 {
            continue;
        }
        let 取 = |i: usize| u8::from_str_radix(&v[i..i + 2], 16).ok();
        let a = if v.len() >= 8 {
            u8::from_str_radix(&v[6..8], 16).unwrap_or(255)
        } else {
            255
        };
        if let (Some(r), Some(g), Some(b)) = (取(0), 取(2), 取(4)) {
            m.insert(k, [r, g, b, a]);
        }
    }
    (m, 透)
}

fn 确保载入() {
    {
        let g = 缓存().read().unwrap_or_else(|e| e.into_inner());
        if g.is_some() {
            return;
        }
    }
    if !文件().exists() {
        写模板();
    }
    let t = std::fs::read_to_string(文件()).unwrap_or_default();
    let (m, 透) = 解析方案(&t);
    *缓存().write().unwrap_or_else(|e| e.into_inner()) = Some(m);
    *透缓存().write().unwrap_or_else(|e| e.into_inner()) = Some(透);
}

/// 丢掉缓存，下次 `取` 重新读文件。
pub fn 重载配色() {
    *缓存().write().unwrap_or_else(|e| e.into_inner()) = None;
    *透缓存().write().unwrap_or_else(|e| e.into_inner()) = None;
}

/// 文件改过没有（mtime 变了就算）。给 `App` 每帧节流调用。
pub fn 变了() -> bool {
    static 记录: OnceLock<RwLock<Option<std::time::SystemTime>>> = OnceLock::new();
    let 上次 = 记录.get_or_init(|| RwLock::new(None));
    let Ok(m) = std::fs::metadata(文件()).and_then(|m| m.modified()) else {
        return false;
    };
    let mut g = 上次.write().unwrap_or_else(|e| e.into_inner());
    if *g == Some(m) {
        return false;
    }
    *g = Some(m);
    true
}

/// 取一个颜色（没有就用 `默认`）。
pub fn 取(键: &str, 默认: eframe::egui::Color32) -> eframe::egui::Color32 {
    确保载入();
    let g = 缓存().read().unwrap_or_else(|e| e.into_inner());
    match g.as_ref().and_then(|m| m.get(键)) {
        // ⚠️ alpha 一般无效（glow 后端没 alpha 通道），但 **0** 很有用：
        // egui 遇到 alpha=0 会**跳过绘制** → 等于"把这层藏起来"。
        Some([r, g, b, a]) => eframe::egui::Color32::from_rgba_unmultiplied(*r, *g, *b, *a),
        None => 默认,
    }
}

/// 取色 + 指定透明度（给面板底这种要跟 `面板透明度()` 走的场合）。
pub fn 带透明(c: eframe::egui::Color32, a: u8) -> eframe::egui::Color32 {
    eframe::egui::Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), a)
}

/// 某一层的透明度（`透明度.面板` / `透明度.页底`；0..255，255 = 不透明）。
///
/// 面板透明度是 Acrylic 观感的关键：太大看不出模糊、太小字发飘。
/// 改 ini 里 `透明度.面板` 1 秒内生效。
pub fn 透明(层: &str, 默认: u8) -> u8 {
    确保载入();
    let g = 透缓存().read().unwrap_or_else(|e| e.into_inner());
    g.as_ref()
        .and_then(|m| m.get(&format!("透明度.{层}")))
        .copied()
        .unwrap_or(默认)
}

/// **面板底管线**（2026-10-20）：把带 alpha 的颜色**预混**到基准色上，得到一个实色。
///
/// 为什么要这一步：glow 后端的帧缓冲没有 alpha 通道，半透明画不出来。
/// 但"面板叠在某个已知底色上"这件事是确定的 —— 只要拿基准色算一遍，
/// 结果和真半透明**视觉等价**（差别只在看不到窗口背后的 Acrylic）。
///
/// 基准色由 `深.基准` / `浅.基准` 给（默认 `#141414` / `#F0F0F0`，模拟 Acrylic 的暗化底）。
///
/// 三档语义：
/// * **alpha = 0** → 返回 `TRANSPARENT`（真不画，露出 Acrylic）；
/// * **alpha = 255** → 原色；
/// * **中间值** → 和基准色预混成实色（视觉等价半透明）。
/// ⚠️ **已废弃**（2026-10-20）：主窗口不透明后不需要预混了，面板直接给实色。
#[allow(dead_code)]
pub fn 预混(前景: eframe::egui::Color32, 基准: eframe::egui::Color32) -> eframe::egui::Color32 {
    let a = 前景.a() as u32;
    // **alpha = 0 → 真透明（不画）**，露出 Acrylic 的模糊。
    // 注意不能按基准色混 —— 那会变成一块**近黑的板子**（用户 2026-10-20 实测踩到）。
    if a == 0 {
        return eframe::egui::Color32::TRANSPARENT;
    }
    if a >= 255 {
        return 前景;
    }
    let 混 = |f: u8, b: u8| ((f as u32 * a + b as u32 * (255 - a)) / 255) as u8;
    eframe::egui::Color32::from_rgb(
        混(前景.r(), 基准.r()),
        混(前景.g(), 基准.g()),
        混(前景.b(), 基准.b()),
    )
}
