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
    crate::paths::依赖目录().join("颜色.ini")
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

/// 颜色方案解析与透明度纯函数测试（不启动 GUI）。
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 解析方案_颜色与透明度与注释() {
        let (表, 透) = 解析方案(
            "; 注释\n// 也是注释\n深.背景 = #161618\n深.页底 = #1E1E1E80\n透明度.面板 = 200\n坏行没有等号\n# 开头不是注释（短值忽略）\n",
        );
        assert_eq!(表.get("深.背景"), Some(&[0x16, 0x16, 0x18, 255]));
        assert_eq!(表.get("深.页底"), Some(&[0x1E, 0x1E, 0x1E, 0x80]));
        assert_eq!(透.get("透明度.面板"), Some(&200));
        assert!(!表.contains_key("坏行没有等号"));
    }

    #[test]
    fn 解析方案_过短颜色值被忽略() {
        let (表, _) = 解析方案("深.坏 = #123\n");
        assert!(表.is_empty(), "不足 6 位 hex 应忽略");
    }

    #[test]
    fn 带透明_保留RGB替换alpha() {
        let c = eframe::egui::Color32::from_rgb(0x12, 0x34, 0x56);
        let t = 带透明(c, 128);
        // Color32 内部是预乘 alpha，r/g/b 会变；按"解预乘后的 sRGBA"比较原色
        let 原 = c.to_srgba_unmultiplied();
        let 新 = t.to_srgba_unmultiplied();
        assert_eq!((新[0], 新[1], 新[2], 新[3]), (原[0], 原[1], 原[2], 128));
    }

    #[test]
    fn 透明_未知层回落默认值() {
        assert_eq!(透明("绝对不存在的层", 77), 77);
    }
}

