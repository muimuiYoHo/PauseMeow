//! 路径喵 exe 旁边和依赖目录（便携布局的唯一真源）
//!
//! 目录只在此拼装（安全.md §6 收口）；业务代码禁止自己 join 目录名。
//! 布局定义见 文档/依赖目录与安装布局-2026-10-24.md §2：
//! 喵干活的依赖/{程序,资源,配置,数据,插件,缓存,日志}。

use std::path::PathBuf;

pub fn exe旁() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.to_path_buf()))
        .unwrap_or_else(|| std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")))
}

pub const 依赖目录名: &str = "喵干活的依赖";

pub fn 依赖目录() -> PathBuf {
    exe旁().join(依赖目录名)
}

/// 依赖目录的七个固定子目录（创建骨架与校验共用；顺序即 文档布局顺序）。
pub const 依赖子目录名: &[&str] = &["程序", "资源", "配置", "数据", "插件", "缓存", "日志"];

pub fn 程序目录() -> PathBuf {
    依赖目录().join("程序")
}

pub fn 资源目录() -> PathBuf {
    依赖目录().join("资源")
}

pub fn 配置目录() -> PathBuf {
    依赖目录().join("配置")
}

pub fn 数据目录() -> PathBuf {
    依赖目录().join("数据")
}

pub fn 插件目录() -> PathBuf {
    依赖目录().join("插件")
}

pub fn 缓存目录() -> PathBuf {
    依赖目录().join("缓存")
}

pub fn 日志目录() -> PathBuf {
    依赖目录().join("日志")
}

/// WebView2 用户数据目录（安全.md §6：WebView2 缓存固定在 缓存/WebView2）。
///
/// ⚠️ 变量名是微软文档定的 `WEBVIEW2_USER_DATA_FOLDER`（WebView2 加载器识别）；
/// 参考项目 喵番 用的 `WEBVIEW2_DEFAULT_FOLDER` 并不是加载器认的变量，
/// 那样 WebView2 会静默落到 exe 旁默认位置，这里按官方文档纠正。
pub fn WebView2缓存目录() -> PathBuf {
    缓存目录().join("WebView2")
}

/// 启动建目录骨架：喵干活的依赖/ + 七个子目录 + 缓存/WebView2。
///
/// 只建目录不写文件（清单.json 由打包/安装阶段生成，T0-01b 定义 schema）；
/// 失败不静默——把第一个失败目录报回去，由调用方记日志。
pub fn 建目录骨架() -> Result<(), (PathBuf, std::io::Error)> {
    let mut 目录们: Vec<PathBuf> = 依赖子目录名.iter().map(|名| 依赖目录().join(名)).collect();
    目录们.push(WebView2缓存目录());
    for 目录 in 目录们 {
        if let Err(e) = std::fs::create_dir_all(&目录) {
            return Err((目录, e));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 依赖目录名_固定() {
        assert_eq!(依赖目录名, "喵干活的依赖");
    }

    #[test]
    fn 依赖目录_是exe旁的子目录() {
        let 依赖 = 依赖目录();
        assert!(依赖.ends_with(依赖目录名), "{依赖:?}");
        assert_eq!(依赖.parent(), Some(exe旁().as_path()), "{依赖:?}");
    }

    #[test]
    fn exe旁_是存在的目录() {
        let 旁 = exe旁();
        assert!(!旁.as_os_str().is_empty());
        assert!(旁.is_dir(), "exe 所在目录应存在：{旁:?}");
    }

    #[test]
    fn 七个子目录_都挂在依赖目录下() {
        let 依赖 = 依赖目录();
        for 函数 in [
            程序目录,
            资源目录,
            配置目录,
            数据目录,
            插件目录,
            缓存目录,
            日志目录,
        ] {
            let 目录 = 函数();
            assert_eq!(目录.parent(), Some(依赖.as_path()), "{目录:?}");
        }
    }

    #[test]
    fn 子目录名_与文档布局一致() {
        assert_eq!(
            依赖子目录名,
            &["程序", "资源", "配置", "数据", "插件", "缓存", "日志"],
            "目录清单变化须同步 文档/依赖目录与安装布局-2026-10-24.md §2"
        );
    }

    #[test]
    fn WebView2缓存_在缓存目录下() {
        let 目录 = WebView2缓存目录();
        assert_eq!(目录.parent(), Some(缓存目录().as_path()), "{目录:?}");
        assert!(目录.ends_with("WebView2"), "{目录:?}");
    }

    /// 在临时目录里验证骨架创建（不污染仓库）：
    /// 临时 exe 旁不存在依赖目录 → 建骨架 → 目录都出现。
    #[test]
    fn 建目录骨架_可重复调用不报错() {
        // 直接在真实 exe 旁建（cargo test 的 exe 在 target/ 下）：
        // 依赖目录本来就是运行时要建的东西，重复 create_dir_all 幂等。
        assert!(建目录骨架().is_ok(), "建骨架应幂等成功");
        assert!(日志目录().is_dir(), "骨架应包含 日志/");
        assert!(WebView2缓存目录().is_dir(), "骨架应包含 缓存/WebView2");
    }
}
