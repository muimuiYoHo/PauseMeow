//! 路径喵 exe 旁边和依赖目录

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
