//! 采集服务门面喵 外面只调这个

use crate::domain::collect::model::{上报回执, 采集错误, 采集设置};
use crate::infrastructure::collect::{store, upload};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug)]
pub struct 信息采集服务 {
    配置路径: PathBuf,
    上报地址: String,
}

impl Default for 信息采集服务 {
    fn default() -> Self {
        Self::使用(store::读取采集配置路径(), upload::读取上报地址())
    }
}

impl 信息采集服务 {

    pub fn 使用(配置路径: PathBuf, 上报地址: String) -> Self {
        Self {
            配置路径,
            上报地址,
        }
    }

    pub fn 配置路径(&self) -> &Path {
        &self.配置路径
    }

    pub fn 上报地址(&self) -> &str {
        &self.上报地址
    }

    pub fn 是否需要询问(&self) -> bool {
        !self.配置路径.exists()
    }

    pub fn 读取设置(&self) -> Result<采集设置, 采集错误> {
        store::读取(&self.配置路径)
    }

    pub fn 保存选择(&self, 设置: &采集设置) -> Result<(), 采集错误> {
        store::写入(&self.配置路径, 设置)
    }

    pub fn 上报(&self, 邮箱: &str) -> Result<上报回执, 采集错误> {
        upload::上报(&self.上报地址, 邮箱)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    static 序号: AtomicU64 = AtomicU64::new(0);

    fn 临时服务(标记: &str) -> (信息采集服务, PathBuf) {
        let n = 序号.fetch_add(1, Ordering::Relaxed);
        let mut 目录 = std::env::temp_dir();
        目录.push(format!(
            "pausemeow_collect_svc_{}_{}_{}",
            std::process::id(),
            n,
            标记
        ));
        let _ = std::fs::remove_dir_all(&目录);
        std::fs::create_dir_all(&目录).expect("建临时目录");
        let 服务 =
            信息采集服务::使用(目录.join("信息采集.ini"), "不是合法的 URL".into());
        (服务, 目录)
    }

    #[test]
    fn 未询问_当ini不存在() {
        let (服务, _) = 临时服务("未询问");
        assert!(服务.是否需要询问());
        assert_eq!(服务.读取设置().expect("读默认"), 采集设置::default());
    }

    #[test]
    fn 保存后读取_往返且不再需要询问() {
        let (服务, _) = 临时服务("往返");
        let 设 = 采集设置 {
            同意: 2,
            邮箱: "x@y.z".into(),
            已上传: false,
        };
        服务.保存选择(&设).expect("保存");
        assert!(!服务.是否需要询问());
        assert_eq!(服务.读取设置().expect("读取"), 设);
    }

    #[test]
    fn 保存到不存在目录_返回配置写入错误() {
        let 目录 =
            std::env::temp_dir().join(format!("pausemeow_collect_svc_写失败_{}", std::process::id()));
        let 服务 = 信息采集服务::使用(
            目录.join("没有这个目录").join("信息采集.ini"),
            "不是合法的 URL".into(),
        );
        let 错 = 服务.保存选择(&采集设置::default()).expect_err("应失败");
        assert!(matches!(错, 采集错误::配置写入 { .. }), "{错:?}");
        assert!(错.to_string().contains("信息采集.ini"), "{错}");
    }

    #[test]
    fn 上报注入非法地址_返回网络错误() {
        let (服务, _) = 临时服务("上报失败");
        let 错 = 服务.上报("x@y.z").expect_err("应网络失败");
        assert!(matches!(错, 采集错误::网络 { .. }), "{错:?}");
        assert!(错.to_string().contains("不是合法的 URL"), "{错}");
    }
}
