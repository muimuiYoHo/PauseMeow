//! 暂停喵壳入口喵 P0 落位阶段的占位入口
//!
//! Tauri 壳在 T0-03 接入（出窗/能力/前端加载）；当前只起日志并退出。

use gui_shell::domain::log_codes as 码;
use gui_shell::infrastructure::{log, paths};

fn main() {
    let 日志目录路径 = paths::依赖目录().join("日志");
    log::初始化日志目录(日志目录路径.clone());
    log::安装崩溃钩子();
    let 程序路径 = std::env::current_exe()
        .map(|p| p.display().to_string())
        .unwrap_or_else(|_| "?".to_owned());
    码::记日志(
        码::启动环境快照,
        format!(
            "PauseMeow（暂停喵）版本 {} · pid {} · 程序 {程序路径} · 参数 {:?}",
            env!("CARGO_PKG_VERSION"),
            std::process::id(),
            std::env::args().collect::<Vec<_>>(),
        ),
    );
    码::记日志(码::命令行模式, "GUI");
    码::记日志(码::程序退出, "P0 落位阶段占位入口：Tauri 壳在 T0-03 接入");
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
    fn ping_往返() {
        assert_eq!(gui_shell::commands::ping().expect("ping 不应失败"), "pong");
    }
}
