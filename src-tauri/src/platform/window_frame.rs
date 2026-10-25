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

// ============================ 窗口材质（模糊） ============================
//
// 背景：透明窗口下，WebView 背后的桌面内容**不进 DOM 合成器**，所以 CSS `backdrop-filter`
// 在窗口级永远等于「模糊空气」——mui 风格想靠前端做磨砂是不可能的。模糊只能由系统合成器给。
//
// 实测（Windows 11 Build 26300，本机逐项截图对比）：
//
// | 做法                                   | 聚焦        | 失焦          |
// |----------------------------------------|-------------|---------------|
// | 什么都不做（纯透明）                     | 清晰见桌面   | 清晰见桌面     |
// | Tauri setEffects(Acrylic)              | 模糊好看     | **退化成实色** |
// | DwmSetWindowAttribute(SYSTEMBACKDROP,2/3) | 模糊        | **退化成实色** |
// | SetWindowCompositionAttribute(state=3) | 模糊         | **仍然模糊**   |
//
// 补充实测（用浅灰窗口压在青绿壁纸上对照）：Mica 取的是**壁纸**（采样区明显偏青），
// 失焦即回退实色，这是 DWM 的设计而非 bug；要「无视焦点」的模糊只能用 Windows 10 时代的
// 未公开 API `SetWindowCompositionAttribute` 的 ACCENT_ENABLE_BLURBEHIND（state=3）。
// 它没有着色（不像丙烯自带 tint），所以正好：模糊由系统给，上色由前端简洁层给 ——
// 这也让「手动填颜色」这件事成立。

/// 窗口材质（外观 material + keepOnBlur 的窗口侧落点）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum 材质 {
    /// 常驻模糊：`ACCENT_ENABLE_BLURBEHIND`，**失焦不退化**，不带着色（上色交给前端色层）。
    常驻模糊,
    /// 系统丙烯：`DWMWA_SYSTEMBACKDROP_TYPE=3`，DWM 优化过、带自带 tint，但**失焦退化为实色**。
    系统丙烯,
    /// 系统云母：`DWMWA_SYSTEMBACKDROP_TYPE=2`，取壁纸、最省，**失焦退化为实色**（无解，见模块文档）。
    系统云母,
}

/// 外观两轴 → 平台材质。
///
/// 为什么映射放在平台层：调用方有两个（启动装配与 appearance.set 命令），
/// 映射规则若各写一份必然漂移；而它只依赖两个 bool，不反向依赖 application 层。
pub fn 选材质(丙烯: bool, 保持焦点透明: bool) -> 材质 {
    match (丙烯, 保持焦点透明) {
        // 云母永远拿不到「保持焦点透明」： DWM 失焦回退实色，重新应用也恢复不了
        (false, _) => 材质::系统云母,
        (true, true) => 材质::常驻模糊,
        (true, false) => 材质::系统丙烯,
    }
}

/// 把材质落到窗口上。可重复调用（切换材质时直接再调一次）。
///
/// 三个变体都先清掉另一种机制，避免「上次的云母 + 这次的合成器模糊」叠加成奇怪效果。
pub fn 应用材质(窗口: &WebviewWindow, 材质值: 材质) -> Result<(), String> {
    let hwnd = 窗口.hwnd().map_err(|e| format!("取窗口句柄失败：{e}"))?;
    unsafe {
        match 材质值 {
            材质::常驻模糊 => {
                // 顺序要紧：先关系统背景再开合成器模糊，否则 DWM 背景会盖在模糊之上
                设系统背景类型(hwnd, 0)?;
                设合成器模糊(hwnd, true)?;
            }
            材质::系统丙烯 => {
                设合成器模糊(hwnd, false)?;
                设系统背景类型(hwnd, 3)?;
            }
            材质::系统云母 => {
                设合成器模糊(hwnd, false)?;
                设系统背景类型(hwnd, 2)?;
            }
        }
    }
    Ok(())
}

/// 合成器强调策略结构（与 Win32 `ACCENT_POLICY` 二进制兼容）。
#[repr(C)]
struct 强调策略 {
    状态: i32,
    标志: i32,
    颜色: u32,
    动画: i32,
}

/// `WINDOWCOMPOSITIONATTRIBDATA`。
#[repr(C)]
struct 窗口合成数据 {
    属性: i32,
    数据: *mut core::ffi::c_void,
    大小: i32,
}

/// `SetWindowCompositionAttribute` 的函数指针类型。
type 合成函数 = unsafe extern "system" fn(
    windows::Win32::Foundation::HWND,
    *mut 窗口合成数据,
) -> i32;

/// 运行时解析 `SetWindowCompositionAttribute`。
///
/// 为什么不用静态链接：它是未公开 API，user32 的导入库里没有这个符号（实测链接期 LNK2019），
/// 只能 GetModuleHandle + GetProcAddress 拿地址。解析一次后缓存；解析失败返回 None（降级不崩）。
fn 合成函数指针() -> Option<合成函数> {
    static 缓存: std::sync::OnceLock<Option<合成函数>> = std::sync::OnceLock::new();
    *缓存.get_or_init(|| unsafe {
        use windows::core::s;
        use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};

        let 模块 = GetModuleHandleW(windows::core::w!("user32.dll")).ok()?;
        let 地址 = GetProcAddress(模块, s!("SetWindowCompositionAttribute"))?;
        Some(core::mem::transmute::<_, 合成函数>(地址))
    })
}

/// 合成器模糊开关：`ACCENT_ENABLE_BLURBEHIND`（3）= 只模糊不着色；state=0 清除。
///
/// 这条路的模糊**不随窗口焦点消失**（本机实测：聚焦/失焦两态截图像素统计一致），
/// 与 DWM 系统背景（Mica/Acrylic）相反 —— 后者是仅活动窗口，失焦回退实色。
unsafe fn 设合成器模糊(
    hwnd: windows::Win32::Foundation::HWND,
    开启: bool,
) -> Result<(), String> {
    // WCA_ACCENT_POLICY
    const 属性_强调策略: i32 = 19;
    // ACCENT_DISABLED / ACCENT_ENABLE_ACRYLICBLURBEHIND
    // 用 4（丙烯态）而不是 3（BLURBEHIND）：4 才吃 GradientColor，也才能做亮度补偿；
    // 3 会忽略颜色，观感固定偏暗（实测差 19%）。
    const 状态_关闭: i32 = 0;
    const 状态_模糊: i32 = 4;

    let 调用 = 合成函数指针()
        .ok_or_else(|| "SetWindowCompositionAttribute 不可用（系统不支持）".to_owned())?;

    let mut 策略 = 强调策略 {
        状态: if 开启 { 状态_模糊 } else { 状态_关闭 },
        标志: 0,
        // 白色补偿 0x5D（约 36%）：把亮度拉齐到系统丙烯。
        //
        // 为什么需要补：两条路的配方不同 ——
        //   系统丙烯 = 模糊 + 亮度层 + 噪点 + 轻微饱和提升（Win11 材质）
        //   本路径（丙烯态）= 模糊 + 可调 tint，没有那个亮度层，原始观感明显偏暗
        // 冷启动实测（同一张桌面、窗口同位）：
        //   tint=0x00 → 亮度 157.8（系统丙烯 210.1），暗约 25%
        //   tint=0x80 → 亮度 209.0（系统丙烯 189.5），过亮
        //   两点插值定 0x5D → 实测 194.8 vs 系统丙烯 189.4（差 2.8%），结构量 4.4 vs 3.7
        // 所以这层白是「亮度对齐」不是「着色」：颜色仍由前端画，材质只补回 DWM 少给的那层亮度。
        颜色: if 开启 { 0x5DFF_FFFF } else { 0 },
        动画: 0,
    };
    let mut 数据 = 窗口合成数据 {
        属性: 属性_强调策略,
        数据: &mut 策略 as *mut 强调策略 as *mut core::ffi::c_void,
        大小: core::mem::size_of::<强调策略>() as i32,
    };

    let 结果 = unsafe { 调用(hwnd, &mut 数据) };
    if 结果 == 0 {
        return Err("SetWindowCompositionAttribute 调用失败（合成器模糊）".to_owned());
    }
    Ok(())
}

/// 系统背景类型：0=关，2=云母(DWMSBT_MAINWINDOW)，3=丙烯(DWMSBT_TRANSIENTWINDOW)。
/// 仅 Win11 22H2+ 支持；旧系统返回错误，由调用方降级。
unsafe fn 设系统背景类型(
    hwnd: windows::Win32::Foundation::HWND,
    类型: i32,
) -> Result<(), String> {
    use windows::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWINDOWATTRIBUTE};

    // DWMWA_SYSTEMBACKDROP_TYPE 在部分 windows crate 版本里没有导出，用字面量 38。
    let 属性 = DWMWINDOWATTRIBUTE(38);
    let 值 = 类型;
    unsafe {
        DwmSetWindowAttribute(
            hwnd,
            属性,
            &值 as *const i32 as *const core::ffi::c_void,
            core::mem::size_of::<i32>() as u32,
        )
    }
    .map_err(|e| format!("DWMWA_SYSTEMBACKDROP_TYPE 失败：{e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 三个按钮总宽 = 3 个按钮宽（前端按这个留白）
    #[test]
    fn 按钮区宽_等于三倍按钮宽() {
        assert_eq!(按钮区宽, 按钮宽 * 3.0);
    }

    /// 材质映射：这是「material + keepOnBlur → 平台材质」的唯一真源，两根轴的所有组合都要钉死
    #[test]
    fn 选材质_四象限映射() {
        assert_eq!(选材质(true, true), 材质::常驻模糊, "acrylic + 保持焦点 = 合成器模糊");
        assert_eq!(选材质(true, false), 材质::系统丙烯, "acrylic + 不保持 = DWM 丙烯");
        assert_eq!(选材质(false, true), 材质::系统云母, "云母无视 keepOnBlur");
        assert_eq!(选材质(false, false), 材质::系统云母);
    }

    /// 标题栏高是前后端共享常量
    #[test]
    fn 标题栏高_在合理区间() {
        assert!(标题栏高 >= 24.0, "别低于系统最小标题栏高度");
        assert!(标题栏高 <= 48.0, "太高的标题栏会吃掉内容区");
    }
}