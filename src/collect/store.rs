
//! ini 读写（文件系统层）：原子替换、失败不 panic。**不写日志**（服务/调用方决定怎么记）。

use crate::collect::model::{采集设置, 采集错误};
use std::path::{Path, PathBuf};

/// `依赖/信息采集.ini`
pub fn 读取采集配置路径() -> PathBuf {
    crate::paths::依赖目录().join("信息采集.ini")
}

/// 读 ini：**文件不存在 = 未询问**（返回默认设置，不是错误）；读失败才是 `配置读取`。
pub fn 读取(路径: &Path) -> Result<采集设置, 采集错误> {
    let 文 = match std::fs::read_to_string(路径) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(采集设置::default()),
        Err(e) => return Err(采集错误::配置读取(路径, e)),
    };
    let mut 设 = 采集设置::default();
    for 行 in 文.lines() {
        let 行 = 行.trim();
        if 行.is_empty() || 行.starts_with(';') || 行.starts_with("//") {
            continue;
        }
        let Some((k, v)) = 行.split_once('=') else {
            continue;
        };
        let v = v.trim();
        match k.trim() {
            "同意" => 设.同意 = v.parse().unwrap_or(0),
            "邮箱" => 设.邮箱 = v.to_string(),
            "已上传" => 设.已上传 = v == "1" || v.eq_ignore_ascii_case("true"),
            _ => {}
        }
    }
    Ok(设)
}

/// 原子写：同目录临时文件 + rename。失败只返回 `配置写入`，绝不 panic。
pub fn 写入(路径: &Path, 设: &采集设置) -> Result<(), 采集错误> {
    let 文 = format!(
        "; 暂停喵 · 信息采集（删掉这个ini下次启动会重新询问）\n\
         ; 同意：0 未选择 / 1 同意 / 2 拒绝\n\
         同意 = {}\n\
         邮箱 = {}\n\
         已上传 = {}\n",
        设.同意,
        设.邮箱,
        if 设.已上传 { 1 } else { 0 }
    );
    let 临 = 路径.with_extension("ini.tmp");
    std::fs::write(&临, 文).map_err(|e| 采集错误::配置写入(路径, format!("写临时文件：{e}")))?;
    std::fs::rename(&临, 路径).map_err(|e| 采集错误::配置写入(路径, format!("替换：{e}")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    static 序号: AtomicU64 = AtomicU64::new(0);

    /// 每个测试独立的临时目录（跑完不删也无所谓，系统 temp 会清）。
    fn 临时目录(标记: &str) -> PathBuf {
        let n = 序号.fetch_add(1, Ordering::Relaxed);
        let mut p = std::env::temp_dir();
        p.push(format!(
            "zanting_collect_{}_{}_{}",
            std::process::id(),
            n,
            标记
        ));
        let _ = std::fs::remove_dir_all(&p);
        std::fs::create_dir_all(&p).expect("建临时目录");
        p
    }

    #[test]
    fn 读取_文件不存在_视为未询问() {
        let 目录 = 临时目录("未询问");
        let 路 = 目录.join("信息采集.ini");
        let 设 = 读取(&路).expect("不存在不应报错");
        assert_eq!(设, 采集设置::default(), "应返回默认（未询问）");
        assert_eq!(设.同意, 0);
    }

    #[test]
    fn 写入后读取_字段往返一致() {
        let 目录 = 临时目录("往返");
        let 路 = 目录.join("信息采集.ini");
        let 设 = 采集设置 {
            同意: 1,
            邮箱: "someone@example.com".into(),
            已上传: true,
        };
        写入(&路, &设).expect("写入成功");
        assert_eq!(读取(&路).expect("读取成功"), 设);
        assert!(!路.with_extension("ini.tmp").exists(), "临时文件不应残留");
    }

    #[test]
    fn 坏行与注释_忽略且不崩溃() {
        let 目录 = 临时目录("坏行");
        let 路 = 目录.join("信息采集.ini");
        std::fs::write(&路, "不合法行\n; 注释\n同意 = 不是数字\n已上传 = true\n").expect("写");
        let 设 = 读取(&路).expect("读取成功");
        assert_eq!(设.同意, 0, "坏数字回落 0");
        assert!(设.已上传, "true 也算已上传");
    }

    #[test]
    fn 写入父目录不存在_返回配置写入错误() {
        let 目录 = 临时目录("写失败");
        let 路 = 目录.join("没有这个目录").join("信息采集.ini");
        let 错 = 写入(&路, &采集设置::default()).expect_err("应失败");
        match 错 {
            crate::collect::model::采集错误::配置写入 { 路径, .. } => {
                assert!(路径.ends_with("信息采集.ini"), "{路径}");
            }
            other => panic!("错误分类不对：{other:?}"),
        }
    }

    #[test]
    fn 读取路径是目录_返回配置读取错误() {
        let 目录 = 临时目录("读失败");
        let 路 = 目录.join("信息采集.ini");
        std::fs::create_dir_all(&路).expect("把 ini 占成目录");
        let 错 = 读取(&路).expect_err("应失败");
        match 错 {
            crate::collect::model::采集错误::配置读取 { 路径, .. } => {
                assert!(路径.ends_with("信息采集.ini"), "{路径}");
            }
            other => panic!("错误分类不对：{other:?}"),
        }
    }
}
