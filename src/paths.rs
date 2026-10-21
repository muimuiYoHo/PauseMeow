//! 程序目录（文件系统基础设施层）。
//!
//! 为什么独立成模块（2026-10-21 架构整理）：
//! * 「exe 旁 / 喵干活的依赖」是**文件系统布局**，不属于 ffmpeg 业务；
//!   原来放在 `engine::ffmpeg_setup`，导致 `collect` / `notify` / `palette` / `save`
//!   这些服务为了拿一个路径而反向依赖引擎 —— 依赖方向反了。
//! * 现在统一从这里取路径：`业务/服务 → paths`（单向），引擎同样只用 paths。
//!
//! 约定：只做**目录/路径拼装**，不读写文件（读写由调用方或 storage 服务负责）。

use std::path::PathBuf;

/// exe 所在目录（拿不到时退化为当前目录）
pub fn exe旁() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.to_path_buf()))
        .unwrap_or_else(|| std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")))
}

/// 收纳目录名（exe 旁）—— 下载物 / 设置 / 缓存统一收进这里，exe 旁保持干净
pub const 依赖目录名: &str = "喵干活的依赖";

/// 收纳目录（`exe 旁/喵干活的依赖`）—— 所有"干活的家伙"的家。
///
/// 用户视角：exe 旁边只有一个文件夹，装什么都在里面，桌面上不散落。
pub fn 依赖目录() -> PathBuf {
    exe旁().join(依赖目录名)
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
}
