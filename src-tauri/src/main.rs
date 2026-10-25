//! 暂停喵壳入口喵 便携目录 + 日志 + 启动 Tauri 壳
//!
//! 便携布局（文档/依赖目录与安装布局-2026-10-24.md §2）：
//! exe 旁的 喵干活的依赖/{程序,资源,配置,数据,插件,缓存,日志}；
//! WebView2 用户数据固定在 缓存/WebView2，必须在 WebView 创建**之前**
//! 设置 `WEBVIEW2_USER_DATA_FOLDER`（微软文档定的加载器变量）。

// release 不起控制台窗口（Tauri 惯例，别删）
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use gui_shell::domain::log_codes as 日志;
use gui_shell::infrastructure::{log, paths};

fn main() {
    初始化便携目录();

    let 程序路径 = std::env::current_exe()
        .map(|p| p.display().to_string())
        .unwrap_or_else(|_| "?".to_owned());
    日志::记(
        "Info-Core-018",
        format!(
            "PauseMeow（暂停喵）版本 {} · pid {} · 程序 {程序路径} · 参数 {:?}",
            env!("CARGO_PKG_VERSION"),
            std::process::id(),
            std::env::args().collect::<Vec<_>>(),
        ),
    );
    日志::记("Info-Core-020", "GUI");
    // 窗口形态：透明 + 无边框（标题栏自绘）；材质与配色由外观四项决定，不写死在这里
    日志::记("Info-Core-021", "1451x907（min 960x640）transparent 无边框 自绘标题栏");

    gui_shell::运行();

    日志::记("Info-Core-033", "GUI 壳退出");
}

/// 便携目录三件事：建骨架 → 设 WebView2 数据目录 → 接日志落盘。
///
/// 顺序不能换：WebView2 目录要在任何 WebView 创建前生效；
/// 日志初始化要在第一条业务日志前完成（log 模块对未初始化只提示一次）。
fn 初始化便携目录() {
    // 建骨架失败不静默也不中断：记 Error 日志，窗口照常出（T0-01b 再升级为类型化错误）
    if let Err((目录, e)) = paths::建目录骨架() {
        日志::记("Error-Core-004", format!("{目录:?}：{e}"));
    }
    std::env::set_var(
        "WEBVIEW2_USER_DATA_FOLDER",
        paths::WebView2缓存目录().display().to_string(),
    );
    log::初始化日志目录(paths::日志目录());
    log::安装崩溃钩子();
}

#[cfg(test)]
mod tests {
    #[test]
    fn 应用信息_身份是_pausemeow() {
        let 信息 = gui_shell::commands::查应用信息().expect("app.info 不应失败");
        assert_eq!(信息.name, "PauseMeow");
        assert_eq!(信息.version, env!("CARGO_PKG_VERSION"));
    }

    #[test]
    fn 连通测试_往返() {
        assert_eq!(gui_shell::commands::连通测试().expect("ping 不应失败"), "pong");
    }
}