//! 颜色管理（2026-10-21 重构；对齐 MeowNovels 的 颜色管理.android.css 思路）。
//!
//! # 三层结构（和 CSS 那套一一对应）
//!
//!   ① 原子色  原子色::深_750 / 原子色::主题青 …      —— 只定义「有哪些颜色」
//!   ② 语义色  深色::面板底 / 浅色::文本主色 …         —— 只定义「这个颜色用在哪」
//!   ③ 主题    palette::配色(深色) 合并 ini 覆盖      —— 运行时唯一取色入口
//!
//! * 语义色只引用原子色或派生::混合，不写裸 #RRGGBB（对照一眼能看出层次）；
//! * 深浅两套语义色同名同义，UI 代码不再到处 if 深 { PR_x } else { LT_x }；
//! * ini（依赖/颜色.ini）覆盖语义键，改完 1 秒热更新（Ctrl+Shift+R 立即刷）；
//! * 旧键（深.面板 / 深.文字 / 深.强调 …）继续可用 —— 映射到新语义键，不破坏老配置。
//!
//! # 加一个新颜色的姿势
//!
//! 1. 先在原子色里确认有没有现成的中性/主题色（没有就加一个）；
//! 2. 在深色和浅色两个模块里各加一行语义色（语义名两边必须同名）；
//! 3. 把它加进配色结构体 + 深色默认/浅色默认表 + 生成模板；
//! 4. 有单测兜底：模板与默认配色一致、深浅两套键集合相同、混合数学正确。
//!
//! 注意：面板透明度不走颜色表（透明度.面板 / 透明度.页底 单独两项，单位 0..255）。

use eframe::egui::Color32;
use std::collections::HashMap;
use std::sync::{OnceLock, RwLock};

// ═══════════════════════ ① 原子色（只给语义色引用，别在 UI 里直接用）═══════════════════════

/// 原子色板：中性色阶 + 主题/状态色。
///
/// 深色主题用「越小编号越暗」的深色阶；浅色主题单独一套浅色阶（不复用深色号，
/// 避免浅色代码里出现 中性_900 这种看起来像「最深」的困惑）。
pub mod 原子色 {
    use eframe::egui::Color32;

    #[cfg_attr(not(test), allow(dead_code))] // 派生工具用（提亮/压暗）
    pub const 白: Color32 = Color32::from_rgb(0xFF, 0xFF, 0xFF);
    #[cfg_attr(not(test), allow(dead_code))] // 派生工具用（提亮/压暗）
    pub const 黑: Color32 = Color32::from_rgb(0x00, 0x00, 0x00);

    // ── 主题 / 状态（深浅主题共用；个别在浅色里压深一档，见语义层）──
    pub const 主题青: Color32 = Color32::from_rgb(0x00, 0xA1, 0xD6);
    pub const 主题青_浅色: Color32 = Color32::from_rgb(0x00, 0x7C, 0xA6);
    pub const 选中蓝: Color32 = Color32::from_rgb(0x2D, 0x8C, 0xEB);
    pub const 危险红: Color32 = Color32::from_rgb(0xE0, 0x5A, 0x5A);
    pub const 危险红_浅色: Color32 = Color32::from_rgb(0xC0, 0x30, 0x30);

    // ── 深色中性色阶：950 最暗 → 25 最亮 ──
    pub const 深_950: Color32 = Color32::from_rgb(0x12, 0x12, 0x12);
    pub const 深_900: Color32 = Color32::from_rgb(0x16, 0x16, 0x18);
    pub const 深_850: Color32 = Color32::from_rgb(0x1A, 0x1A, 0x1A);
    pub const 深_800: Color32 = Color32::from_rgb(0x1E, 0x1E, 0x1E);
    pub const 深_750: Color32 = Color32::from_rgb(0x23, 0x23, 0x23);
    pub const 深_700: Color32 = Color32::from_rgb(0x26, 0x26, 0x26);
    pub const 深_650: Color32 = Color32::from_rgb(0x2A, 0x2A, 0x2A);
    pub const 深_600: Color32 = Color32::from_rgb(0x2D, 0x2D, 0x2D);
    pub const 深_550: Color32 = Color32::from_rgb(0x2E, 0x2E, 0x2E);
    pub const 深_500: Color32 = Color32::from_rgb(0x33, 0x33, 0x33);
    pub const 深_450: Color32 = Color32::from_rgb(0x38, 0x38, 0x38);
    pub const 深_400: Color32 = Color32::from_rgb(0x3A, 0x3A, 0x3A);
    pub const 深_300: Color32 = Color32::from_rgb(0x45, 0x45, 0x45);
    pub const 深_200: Color32 = Color32::from_rgb(0x4A, 0x4A, 0x4A);
    pub const 深_100: Color32 = Color32::from_rgb(0x8A, 0x8A, 0x8A);
    pub const 深_50: Color32 = Color32::from_rgb(0xD4, 0xD4, 0xD4);
    pub const 深_25: Color32 = Color32::from_rgb(0xDC, 0xDC, 0xDC);

    // ── 浅色中性色阶：0 最亮 → 850 最暗 ──
    pub const 浅_25: Color32 = Color32::from_rgb(0xFA, 0xFA, 0xFA);
    pub const 浅_50: Color32 = Color32::from_rgb(0xF6, 0xF6, 0xF7);
    pub const 浅_100: Color32 = Color32::from_rgb(0xEC, 0xEC, 0xEE);
    pub const 浅_150: Color32 = Color32::from_rgb(0xE9, 0xE9, 0xEB);
    pub const 浅_200: Color32 = Color32::from_rgb(0xE4, 0xE4, 0xE6);
    pub const 浅_250: Color32 = Color32::from_rgb(0xDC, 0xDC, 0xDF);
    pub const 浅_300: Color32 = Color32::from_rgb(0xCE, 0xCE, 0xD3);
    pub const 浅_400: Color32 = Color32::from_rgb(0xB8, 0xB8, 0xBE);
    pub const 浅_500: Color32 = Color32::from_rgb(0xA9, 0xA9, 0xB0);
    pub const 浅_600: Color32 = Color32::from_rgb(0x9A, 0x9A, 0xA0);
    pub const 浅_700: Color32 = Color32::from_rgb(0x6B, 0x6B, 0x70);
    pub const 浅_800: Color32 = Color32::from_rgb(0x25, 0x25, 0x28);
    pub const 浅_850: Color32 = Color32::from_rgb(0x33, 0x33, 0x38);
    pub const 浅_窗口背景: Color32 = Color32::from_rgb(0xF2, 0xF2, 0xF4);
}

// ═══════════════════════ ② 派生（CSS color-mix / 提亮 的 Rust 版）═══════════════════════

/// 颜色派生工具。语义层里需要「半透明感/层次差」时用它，别手写新的 hex。
///
/// 当前语义表以直接引用原子色为主；派生留给后续「层次/透明叠加」用（测试已覆盖）。
#[cfg_attr(not(test), allow(dead_code))]
pub mod 派生 {
    use eframe::egui::Color32;

    /// 按比例混合前景/背景（0 = 全背景，100 = 全前景）—— 等价 CSS 的 color-mix。
    pub const fn 混合(前景: Color32, 背景: Color32, 前景百分比: u8) -> Color32 {
        let p = if 前景百分比 > 100 { 100 } else { 前景百分比 } as u32;
        let q = 100 - p;
        Color32::from_rgb(
            ((前景.r() as u32 * p + 背景.r() as u32 * q + 50) / 100) as u8,
            ((前景.g() as u32 * p + 背景.g() as u32 * q + 50) / 100) as u8,
            ((前景.b() as u32 * p + 背景.b() as u32 * q + 50) / 100) as u8,
        )
    }

    /// 往白色方向提亮（0..=100）。
    pub const fn 提亮(c: Color32, 百分比: u8) -> Color32 {
        混合(Color32::WHITE, c, 百分比)
    }

    /// 往黑色方向压暗（0..=100）。
    pub const fn 压暗(c: Color32, 百分比: u8) -> Color32 {
        混合(Color32::BLACK, c, 百分比)
    }
}

// ═══════════════════════ ③ 语义色（唯一真源：UI 只该用这些名字）═══════════════════════

/// 深色语义色（PR 风格）。
pub mod 深色 {
    use eframe::egui::Color32;

    use super::原子色;

    // ── 全局 ──
    /// 窗口最外层兜底背景（面板之外露出的那层）
    pub const 窗口背景: Color32 = 原子色::深_900;
    /// 页面底（开始页/导出页整页底；也是面板之间黑缝的「露出色」参照）
    pub const 页面底: Color32 = 原子色::深_800;
    pub const 面板底: Color32 = 原子色::深_750;
    pub const 标题栏底: Color32 = 原子色::深_600;
    pub const 控件底: Color32 = 原子色::深_850;
    pub const 交替底: Color32 = 原子色::深_700;
    pub const 悬停底: Color32 = 原子色::深_450;
    pub const 选中底: Color32 = 原子色::深_300;

    // ── 分隔线 / 描边 ──
    /// 面板之间的黑缝
    pub const 分割条: Color32 = 原子色::深_950;
    /// 面板内部的分节线（浅灰白）
    pub const 分内线: Color32 = 原子色::深_500;
    pub const 描边: Color32 = 原子色::深_200;
    pub const 分组底: Color32 = 原子色::深_650;
    pub const 分组边: Color32 = 原子色::深_500;
    /// 预览画布底（当前不用；保留语义位，说明「预览不铺底」）
    pub const 预览底: Color32 = 原子色::深_700;

    // ── 文字 ──
    pub const 文本主色: Color32 = 原子色::深_50;
    pub const 文本次色: Color32 = 原子色::深_100;
    pub const 组名: Color32 = 原子色::深_25;
    pub const 数值: Color32 = Color32::from_rgb(0x6E, 0x96, 0xD8);
    pub const 菱形: Color32 = Color32::from_rgb(0x6A, 0x6A, 0x6A);
    pub const 行悬停: Color32 = 原子色::深_550;
    pub const 组线: Color32 = 原子色::深_400;

    // ── 主题 / 状态 ──
    pub const 主题青: Color32 = 原子色::主题青;
    pub const 选中蓝: Color32 = 原子色::选中蓝;
    pub const 危险红: Color32 = 原子色::危险红;
}

/// 浅色语义色（与深色同名；不直接复用深色号）。
pub mod 浅色 {
    use eframe::egui::Color32;

    use super::原子色;

    // ── 全局 ──
    pub const 窗口背景: Color32 = 原子色::浅_窗口背景;
    pub const 页面底: Color32 = 原子色::浅_25;
    pub const 面板底: Color32 = 原子色::浅_200;
    pub const 标题栏底: Color32 = 原子色::浅_100;
    pub const 控件底: Color32 = 原子色::浅_50;
    pub const 交替底: Color32 = 原子色::浅_150;
    pub const 悬停底: Color32 = 原子色::浅_250;
    pub const 选中底: Color32 = 原子色::浅_300;

    // ── 分隔线 / 描边 ──
    pub const 分割条: Color32 = 原子色::深_850;
    pub const 分内线: Color32 = 原子色::浅_600;
    pub const 描边: Color32 = 原子色::浅_500;
    pub const 分组底: Color32 = 原子色::浅_150;
    pub const 分组边: Color32 = 原子色::浅_400;
    pub const 预览底: Color32 = 原子色::浅_150;

    // ── 文字 ──
    pub const 文本主色: Color32 = 原子色::浅_800;
    pub const 文本次色: Color32 = 原子色::浅_700;
    pub const 组名: Color32 = 原子色::浅_850;
    pub const 数值: Color32 = Color32::from_rgb(0x2C, 0x54, 0x9E);
    pub const 菱形: Color32 = Color32::from_rgb(0x9A, 0x9A, 0xA2);
    pub const 行悬停: Color32 = 原子色::浅_250;
    pub const 组线: Color32 = 原子色::浅_400;

    // ── 主题 / 状态 ──
    pub const 主题青: Color32 = 原子色::主题青_浅色;
    pub const 选中蓝: Color32 = 原子色::选中蓝;
    pub const 危险红: Color32 = 原子色::危险红_浅色;
}

/// 运行时配色（语义色 + ini 覆盖后的结果）。
///
/// UI 代码统一走 [配色] 取色；不要在业务代码里直接引用 深色::/浅色::/原子色。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct 配色 {
    pub 窗口背景: Color32,
    pub 页面底: Color32,
    pub 面板底: Color32,
    pub 标题栏底: Color32,
    pub 控件底: Color32,
    pub 交替底: Color32,
    pub 悬停底: Color32,
    pub 选中底: Color32,
    pub 分割条: Color32,
    pub 分内线: Color32,
    pub 描边: Color32,
    pub 分组底: Color32,
    pub 分组边: Color32,
    pub 预览底: Color32,
    pub 文本主色: Color32,
    pub 文本次色: Color32,
    pub 组名: Color32,
    pub 数值: Color32,
    pub 菱形: Color32,
    pub 行悬停: Color32,
    pub 组线: Color32,
    pub 主题青: Color32,
    pub 选中蓝: Color32,
    pub 危险红: Color32,
}

/// 深色默认配色（ini 未覆盖时用这套）。
pub const 深色默认: 配色 = 配色 {
    窗口背景: 深色::窗口背景,
    页面底: 深色::页面底,
    面板底: 深色::面板底,
    标题栏底: 深色::标题栏底,
    控件底: 深色::控件底,
    交替底: 深色::交替底,
    悬停底: 深色::悬停底,
    选中底: 深色::选中底,
    分割条: 深色::分割条,
    分内线: 深色::分内线,
    描边: 深色::描边,
    分组底: 深色::分组底,
    分组边: 深色::分组边,
    预览底: 深色::预览底,
    文本主色: 深色::文本主色,
    文本次色: 深色::文本次色,
    组名: 深色::组名,
    数值: 深色::数值,
    菱形: 深色::菱形,
    行悬停: 深色::行悬停,
    组线: 深色::组线,
    主题青: 深色::主题青,
    选中蓝: 深色::选中蓝,
    危险红: 深色::危险红,
};

/// 浅色默认配色。
pub const 浅色默认: 配色 = 配色 {
    窗口背景: 浅色::窗口背景,
    页面底: 浅色::页面底,
    面板底: 浅色::面板底,
    标题栏底: 浅色::标题栏底,
    控件底: 浅色::控件底,
    交替底: 浅色::交替底,
    悬停底: 浅色::悬停底,
    选中底: 浅色::选中底,
    分割条: 浅色::分割条,
    分内线: 浅色::分内线,
    描边: 浅色::描边,
    分组底: 浅色::分组底,
    分组边: 浅色::分组边,
    预览底: 浅色::预览底,
    文本主色: 浅色::文本主色,
    文本次色: 浅色::文本次色,
    组名: 浅色::组名,
    数值: 浅色::数值,
    菱形: 浅色::菱形,
    行悬停: 浅色::行悬停,
    组线: 浅色::组线,
    主题青: 浅色::主题青,
    选中蓝: 浅色::选中蓝,
    危险红: 浅色::危险红,
};

/// 语义字段名（顺序 = ini 模板里的顺序；分组只影响模板注释）。
#[cfg_attr(not(test), allow(dead_code))]
pub const 字段表: [&str; 24] = [
    "窗口背景",
    "页面底",
    "面板底",
    "标题栏底",
    "控件底",
    "交替底",
    "悬停底",
    "选中底",
    "分割条",
    "分内线",
    "描边",
    "分组底",
    "分组边",
    "预览底",
    "文本主色",
    "文本次色",
    "组名",
    "数值",
    "菱形",
    "行悬停",
    "组线",
    "主题青",
    "选中蓝",
    "危险红",
];

/// ini 模板的分组（组名, 字段们）—— 照着 CSS 的注释分组排。
const 字段分组: [(&str, &[&str]); 5] = [
    (
        "全局：窗口/页面/面板/标题栏/控件/交替/悬停/选中",
        &[
            "窗口背景",
            "页面底",
            "面板底",
            "标题栏底",
            "控件底",
            "交替底",
            "悬停底",
            "选中底",
        ],
    ),
    (
        "分隔线 / 描边",
        &["分割条", "分内线", "描边", "分组底", "分组边", "预览底"],
    ),
    (
        "文字",
        &["文本主色", "文本次色", "组名", "数值", "菱形", "行悬停", "组线"],
    ),
    ("主题 / 状态", &["主题青", "选中蓝", "危险红"]),
    ("（透明度在文件末尾，单独两项）", &[]),
];

fn 字段值(p: &配色, 字段: &str) -> Option<Color32> {
    Some(match 字段 {
        "窗口背景" => p.窗口背景,
        "页面底" => p.页面底,
        "面板底" => p.面板底,
        "标题栏底" => p.标题栏底,
        "控件底" => p.控件底,
        "交替底" => p.交替底,
        "悬停底" => p.悬停底,
        "选中底" => p.选中底,
        "分割条" => p.分割条,
        "分内线" => p.分内线,
        "描边" => p.描边,
        "分组底" => p.分组底,
        "分组边" => p.分组边,
        "预览底" => p.预览底,
        "文本主色" => p.文本主色,
        "文本次色" => p.文本次色,
        "组名" => p.组名,
        "数值" => p.数值,
        "菱形" => p.菱形,
        "行悬停" => p.行悬停,
        "组线" => p.组线,
        "主题青" => p.主题青,
        "选中蓝" => p.选中蓝,
        "危险红" => p.危险红,
        _ => return None,
    })
}

fn 设字段(p: &mut 配色, 字段: &str, 值: Color32) -> bool {
    match 字段 {
        "窗口背景" => p.窗口背景 = 值,
        "页面底" => p.页面底 = 值,
        "面板底" => p.面板底 = 值,
        "标题栏底" => p.标题栏底 = 值,
        "控件底" => p.控件底 = 值,
        "交替底" => p.交替底 = 值,
        "悬停底" => p.悬停底 = 值,
        "选中底" => p.选中底 = 值,
        "分割条" => p.分割条 = 值,
        "分内线" => p.分内线 = 值,
        "描边" => p.描边 = 值,
        "分组底" => p.分组底 = 值,
        "分组边" => p.分组边 = 值,
        "预览底" => p.预览底 = 值,
        "文本主色" => p.文本主色 = 值,
        "文本次色" => p.文本次色 = 值,
        "组名" => p.组名 = 值,
        "数值" => p.数值 = 值,
        "菱形" => p.菱形 = 值,
        "行悬停" => p.行悬停 = 值,
        "组线" => p.组线 = 值,
        "主题青" => p.主题青 = 值,
        "选中蓝" => p.选中蓝 = 值,
        "危险红" => p.危险红 = 值,
        _ => return false,
    }
    true
}

/// 旧 ini 键 → 新语义字段（兼容 2026-10-20 的模板）。
fn 旧键映射(名: &str) -> Option<&'static str> {
    Some(match 名 {
        "面板" => "面板底",
        "页底" => "页面底",
        "文字" => "文本主色",
        "弱文字" => "文本次色",
        "强调" => "选中蓝",
        "边框" => "描边",
        "标题栏" => "标题栏底",
        "悬停" => "悬停底",
        "选中" => "选中底",
        "背景" => "窗口背景",
        _ => return None,
    })
}

// ═══════════════════════ ④ ini 覆盖 + 热更新（运行时层）═══════════════════════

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

fn 配色缓存() -> &'static RwLock<Option<(配色, 配色)>> {
    static 配色缓存: OnceLock<RwLock<Option<(配色, 配色)>>> = OnceLock::new();
    配色缓存.get_or_init(|| RwLock::new(None))
}

/// 依赖/颜色.ini
fn 文件() -> std::path::PathBuf {
    crate::paths::依赖目录().join("颜色.ini")
}

fn 色文(c: Color32) -> String {
    format!("#{:02X}{:02X}{:02X}", c.r(), c.g(), c.b())
}

/// 生成 ini 模板（默认值直接来自 深色默认/浅色默认 —— 单一真源，改色自动同步）。
pub fn 生成模板() -> String {
    let mut s = String::from(
        "; 暂停喵 · 颜色管理（改完 1 秒内自动生效，Ctrl+Shift+R 立即刷）\n\
         ; 结构：原子色（内置）→ 语义色（下面这些，可覆盖）→ 主题\n\
         ; 格式：键 = #RRGGBB（也支持 #RRGGBBAA）。不写的键用内置默认值。\n\
         ; 旧键（深.面板 / 深.文字 / 深.强调 …）仍然可用，会自动映射到新语义键。\n",
    );
    for (深, 前缀, 默认) in [
        (true, "深", &深色默认),
        (false, "浅", &浅色默认),
    ] {
        s.push_str(&format!(
            "\n; ── {}色主题 ──\n",
            if 深 { "深" } else { "浅" }
        ));
        for (组名, 字段们) in 字段分组 {
            if 字段们.is_empty() {
                continue;
            }
            s.push_str(&format!("; {组名}\n"));
            for 字段 in 字段们 {
                if let Some(v) = 字段值(默认, 字段) {
                    s.push_str(&format!("{前缀}.{字段} = {}\n", 色文(v)));
                }
            }
        }
    }
    s.push_str(
        "\n; ── 透明度（0..255，255 = 不透明）──\n\
         ; 值越大越实，越小越能看到后面 Acrylic 的模糊桌面\n\
         透明度.面板 = 232\n\
         透明度.页底 = 240\n",
    );
    s
}

fn 写模板() {
    let _ = std::fs::write(文件(), 生成模板());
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
        // #RRGGBB 或 #RRGGBBAA（用户 2026-10-20：颜色也用透明度）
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
    *配色缓存().write().unwrap_or_else(|e| e.into_inner()) = None;
}

/// 丢掉缓存，下次取色重新读文件。
pub fn 重载配色() {
    *缓存().write().unwrap_or_else(|e| e.into_inner()) = None;
    *透缓存().write().unwrap_or_else(|e| e.into_inner()) = None;
    *配色缓存().write().unwrap_or_else(|e| e.into_inner()) = None;
}

/// 文件改过没有（mtime 变了就算）。给 App 每帧节流调用。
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

/// 把 ini 覆盖叠到默认配色上（纯函数，便于单测）。
fn 叠加覆盖(基: 配色, 表: &表, 前缀: &str) -> 配色 {
    let mut p = 基;
    let 目标前缀 = format!("{前缀}.");
    for (键, [r, g, b, a]) in 表 {
        let Some(字段) = 键.strip_prefix(目标前缀.as_str()) else {
            continue;
        };
        let 字段 = 旧键映射(字段).unwrap_or(字段);
        let _ = 设字段(&mut p, 字段, Color32::from_rgba_unmultiplied(*r, *g, *b, *a));
    }
    p
}

fn 合并配色() -> (配色, 配色) {
    确保载入();
    {
        let g = 配色缓存().read().unwrap_or_else(|e| e.into_inner());
        if let Some(v) = *g {
            return v;
        }
    }
    let 表 = 缓存()
        .read()
        .unwrap_or_else(|e| e.into_inner())
        .clone()
        .unwrap_or_default();
    let 深 = 叠加覆盖(深色默认, &表, "深");
    let 浅 = 叠加覆盖(浅色默认, &表, "浅");
    *配色缓存().write().unwrap_or_else(|e| e.into_inner()) = Some((深, 浅));
    (深, 浅)
}

/// 运行时唯一取色入口：返回当前主题（含 ini 覆盖）的语义配色。
#[inline]
pub fn 配色(深色: bool) -> 配色 {
    let (深, 浅) = 合并配色();
    if 深色 {
        深
    } else {
        浅
    }
}

/// 取色 + 指定透明度（给面板底这种要跟 面板透明度() 走的场合）。
pub fn 带透明(c: Color32, a: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), a)
}

/// 某一层的透明度（透明度.面板 / 透明度.页底；0..255，255 = 不透明）。
pub fn 透明(层: &str, 默认: u8) -> u8 {
    确保载入();
    let g = 透缓存().read().unwrap_or_else(|e| e.into_inner());
    g.as_ref()
        .and_then(|m| m.get(&format!("透明度.{层}")))
        .copied()
        .unwrap_or(默认)
}

// ═══════════════════════ ⑤ 测试（颜色管理自身的护栏）═══════════════════════

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::Color32;

    fn 色(r: u8, g: u8, b: u8) -> Color32 {
        Color32::from_rgb(r, g, b)
    }

    #[test]
    fn 混合_端点与中点_等价color_mix() {
        assert_eq!(派生::混合(原子色::白, 原子色::黑, 0), 原子色::黑);
        assert_eq!(派生::混合(原子色::白, 原子色::黑, 100), 原子色::白);
        assert_eq!(派生::混合(原子色::白, 原子色::黑, 50), 色(128, 128, 128));
        // 超范围按 100 处理
        assert_eq!(派生::混合(原子色::白, 原子色::黑, 200), 原子色::白);
    }

    #[test]
    fn 提亮压暗_方向正确() {
        let 基 = 色(100, 100, 100);
        let 亮 = 派生::提亮(基, 50);
        let 暗 = 派生::压暗(基, 50);
        assert!(亮.r() > 基.r(), "{亮:?} 应比 {基:?} 亮");
        assert!(暗.r() < 基.r(), "{暗:?} 应比 {基:?} 暗");
        assert_eq!(派生::提亮(原子色::黑, 100), 原子色::白);
        assert_eq!(派生::压暗(原子色::白, 100), 原子色::黑);
    }

    #[test]
    fn 深浅默认_字段齐全且语义明显不同() {
        for 字段 in 字段表 {
            assert!(字段值(&深色默认, 字段).is_some(), "深色缺字段 {字段}");
            assert!(字段值(&浅色默认, 字段).is_some(), "浅色缺字段 {字段}");
        }
        // 面板/页面/文字：深浅两套必须不同（防止有人复制错表）
        for 字段 in ["窗口背景", "页面底", "面板底", "文本主色", "文本次色", "描边"] {
            assert_ne!(
                字段值(&深色默认, 字段),
                字段值(&浅色默认, 字段),
                "{字段} 深浅两套不应相同"
            );
        }
        // 分割条：两套都必须是近黑（黑缝原则）
        for p in [深色默认, 浅色默认] {
            let c = p.分割条;
            assert!(c.r() < 0x30 && c.g() < 0x30 && c.b() < 0x30, "分割条应近黑：{c:?}");
        }
    }

    #[test]
    fn 生成模板_默认值与配色表一致() {
        let 文本 = 生成模板();
        let (表, 透) = 解析方案(&文本);
        for (前缀, 默认) in [("深", &深色默认), ("浅", &浅色默认)] {
            for 字段 in 字段表 {
                let 键 = format!("{前缀}.{字段}");
                let [r, g, b, a] = *表.get(&键).unwrap_or_else(|| panic!("模板缺键 {键}"));
                assert_eq!(a, 255, "{键} 模板 alpha 应为 255");
                assert_eq!(
                    色(r, g, b),
                    字段值(默认, 字段).expect("字段存在"),
                    "{键} 模板默认值与配色表不一致"
                );
            }
        }
        assert_eq!(透.get("透明度.面板"), Some(&232));
        assert_eq!(透.get("透明度.页底"), Some(&240));
    }

    #[test]
    fn 叠加覆盖_新键与旧键都生效() {
        let mut 表 = 表::new();
        表.insert("深.面板底".into(), [1, 2, 3, 255]);
        表.insert("深.文字".into(), [4, 5, 6, 255]); // 旧键 → 文本主色
        表.insert("浅.面板".into(), [7, 8, 9, 255]); // 旧键 → 面板底
        表.insert("深.不存在的键".into(), [9, 9, 9, 255]);

        let 深 = 叠加覆盖(深色默认, &表, "深");
        assert_eq!(深.面板底, 色(1, 2, 3));
        assert_eq!(深.文本主色, 色(4, 5, 6));
        // 其它字段保持默认
        assert_eq!(深.页面底, 深色默认.页面底);

        let 浅 = 叠加覆盖(浅色默认, &表, "浅");
        assert_eq!(浅.面板底, 色(7, 8, 9));
        assert_eq!(浅.文本主色, 浅色默认.文本主色, "深色覆盖不能串到浅色");
    }

    #[test]
    fn 前缀不匹配时_覆盖不会串主题() {
        let mut 表 = 表::new();
        表.insert("深.面板底".into(), [1, 1, 1, 255]);
        let 浅 = 叠加覆盖(浅色默认, &表, "浅");
        assert_eq!(浅, 浅色默认);
    }

    #[test]
    fn 带透明_保留RGB替换alpha() {
        let c = 色(0x12, 0x34, 0x56);
        let t = 带透明(c, 128);
        let 原 = c.to_srgba_unmultiplied();
        let 新 = t.to_srgba_unmultiplied();
        assert_eq!((新[0], 新[1], 新[2], 新[3]), (原[0], 原[1], 原[2], 128));
    }

    #[test]
    fn 透明_未知层回落默认值() {
        assert_eq!(透明("绝对不存在的层", 77), 77);
    }
}
