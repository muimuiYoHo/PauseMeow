//! 窗口外观喵 标题栏几何 + DWM 深色标记。
//!
//! ## 结论：标题栏自绘，按钮也自绘（Chromium 的 HTMAXBUTTON 路子在这里不成立）
//!
//! 本来想照搬 Chromium 在 Windows 的做法：按钮视觉自己画，但把按钮矩形在
//! `WM_NCHITTEST` 里报成 `HTMAXBUTTON`，让 Windows 认为那是非客户区的标题栏按钮 ——
//! 这样能白拿 **Snap Layouts**（Win11 悬停最大化键弹出的分屏菜单）与系统点击动画。
//!
//! 本机实测这条路在 Tauri 上走不通，证据链：
//!
//! 1. `decorations:true` + 子类改 `WM_NCCALCSIZE`：tao 在窗口带 `MARKER_DECORATIONS` 时
//!    把该消息直接交 `DefSubclassProc`（tao event_loop.rs:2128），系统已按有标题栏布局完，
//!    我们再改只会把标题栏连按钮一起裁掉。
//! 2. `decorations:false` + 补 `WS_CAPTION` 等样式位：实测样式已是 `0x14CF0000`（五个位全置），
//!    但 tao 的无边框分支让 `WM_NCCALCSIZE` 返回 0（客户区铺满整窗），DWM 因此不再绘制按钮。
//! 3. 把规则装到顶层窗口：拿不到命中测试。Tauri 在客户区上盖了全窗口子窗口
//!    `TAURI_DRAG_RESIZE_BORDERS`（实测对其发 `WM_NCHITTEST` 可拿到自定义返回值），
//!    但真实光标位置下最顶层的窗口是 **WebView2 的 `Chrome_RenderWidgetHostHWND`**：
//!    `Tauri Window → WRY_WEBVIEW → Chrome_WidgetWin_0 → Chrome_WidgetWin_1 →
//!    Chrome_RenderWidgetHostHWND`。命中测试由这层 Chromium 窗口接收，返回 `HTCLIENT`，
//!    鼠标事件照常进 WebView（所以 CSS hover、按钮点击都正常），我们的子类过程根本收不到。
//!
//! 要让 `HTMAXBUTTON` 生效，只能去子类化 WebView2 内部的 `Chrome_RenderWidgetHostHWND`。
//! 那层窗口属于 WebView2 运行时，跨版本行为不保证，等于给自己的程序挂一个会在
//! WebView2 升级后炸掉的补丁 —— 不做。Chromium 能做是因为那些窗口本来就是它自己创建的。
//!
//! ## 因此：接受「没有 Snap Layouts」
//!
//! 自绘按钮的实际能力边界：
//! - ✅ 最小化/最大化/还原动画：调 `ShowWindow(SW_MINIMIZE/SW_MAXIMIZE/SW_RESTORE)`，
//!   与点系统按钮是同一套动画（`窗口.minimize()` / `toggleMaximize()` 底层就是它）；
//! - ✅ 悬停/按下视觉、无障碍名称：自己画，完全可控；
//! - ❌ Snap Layouts：拿不到（原因见上）；
//! - ✅ 拖动窗口 / 双击最大化 / 边缘拉伸：仍是系统行为。
//!
//! ## 本文件提供
//!
//! - `标题栏高` / `按钮宽` / `按钮区宽`：与前端 token `--标题栏高` / `--按钮宽` 共享；
//! - `应用自绘标题栏`：按当前主题设 DWM 沉浸式深色标记（影响系统菜单/提示的明暗）。
//!
//! ## 层归属
//!
//! 直接调 Windows API，按 建筑.md §1 只能放平台层。

#![cfg(windows)]

use tauri::WebviewWindow;

/// 标题栏高度（逻辑像素）。与前端 token `--标题栏高` 对齐。
pub const 标题栏高: f64 = 32.0;

/// 单个窗口按钮宽度（逻辑像素，Win11 为 46px）。与前端 token `--按钮宽` 对齐。
pub const 按钮宽: f64 = 46.0;

/// 三个按钮占的总宽度（逻辑像素）：最小化 + 最大化 + 关闭。
pub const 按钮区宽: f64 = 按钮宽 * 3.0;

/// 窗口创建后调用一次：按当前主题设 DWM 深色标记。
///
/// 失败不阻塞启动（旧系统没有这个属性），由调用方决定是否记日志。
pub fn 应用自绘标题栏(窗口: &WebviewWindow, 深色: bool) -> Result<(), String> {
    同步标题栏配色(窗口, 深色)
}

/// 深浅色切换时更新 DWM 沉浸式深色标记（影响系统菜单、提示浮层的明暗）。
pub fn 同步标题栏配色(窗口: &WebviewWindow, 深色: bool) -> Result<(), String> {
    let hwnd = 窗口.hwnd().map_err(|e| format!("取窗口句柄失败：{e}"))?;
    unsafe { 设沉浸式深色(hwnd, 深色) }
}

/// DWM 沉浸式深色标记。
unsafe fn 设沉浸式深色(hwnd: windows::Win32::Foundation::HWND, 深色: bool) -> Result<(), String> {
    use windows::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_USE_IMMERSIVE_DARK_MODE};

    let 值: i32 = if 深色 { 1 } else { 0 };
    unsafe {
        DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE,
            &值 as *const i32 as *const core::ffi::c_void,
            core::mem::size_of::<i32>() as u32,
        )
    }
    .map_err(|e| format!("DWMWA_USE_IMMERSIVE_DARK_MODE 失败：{e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 三个按钮总宽 = 3 个按钮宽（前端按这个留白）
    #[test]
    fn 按钮区宽_等于三倍按钮宽() {
        assert_eq!(按钮区宽, 按钮宽 * 3.0);
    }

    /// 标题栏高是前后端共享常量
    #[test]
    fn 标题栏高_在合理区间() {
        assert!(标题栏高 >= 24.0, "别低于系统最小标题栏高度");
        assert!(标题栏高 <= 48.0, "太高的标题栏会吃掉内容区");
    }
}
