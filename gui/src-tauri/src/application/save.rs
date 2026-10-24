//! 存档服务喵 MuiSave 的读写与索引登记（原 save.rs 的服务部分）
//!
//! 模型与纯编解码在 domain/save.rs；这里做文件系统落盘。

use std::path::PathBuf;

use crate::domain::analysis::Analysis;
use crate::domain::save::{
    索引条, 存档, 存档错误, 生成时间戳, 解析, 索引文件名, 扩展名, 版本, 量差, 量hud, 段编码,
    状态编码, b64编码,
};

pub fn 存档目录() -> PathBuf {
    crate::infrastructure::paths::依赖目录().join("存档")
}

pub fn 读索引() -> Vec<索引条> {
    let p = 存档目录().join(索引文件名);
    let Ok(文本) = std::fs::read_to_string(&p) else {
        return Vec::new();
    };
    let mut v = Vec::new();
    for 行 in 文本.lines() {
        let 行 = 行.trim();
        if 行.is_empty() || 行.starts_with('#') {
            continue;
        }
        计(行, &mut v);
    }
    v
}

fn 计(行: &str, 到: &mut Vec<索引条>) {
    let f: Vec<&str> = 行.split('|').collect();
    if f.len() < 6 {
        return;
    }
    到.push(索引条 {
        名: f[0].to_string(),
        源: f[1].to_string(),
        最后操作: f[2].parse().unwrap_or(0),
        工作区: f[3].to_string(),
        帧数: f[4].parse().unwrap_or(0),
        删除: f[5].parse().unwrap_or(0),
    });
}

pub fn 写索引(v: &[索引条]) -> Result<(), 存档错误> {
    let 目录 = 存档目录();
    std::fs::create_dir_all(&目录).map_err(|e| 存档错误::建目录(&目录, e))?;
    let mut s = String::from("# 暂停喵 存档索引（名|源|最后操作|工作区|帧数|删除）\n");
    for e in v {
        s.push_str(&format!(
            "{}|{}|{}|{}|{}|{}\n",
            e.名, e.源, e.最后操作, e.工作区, e.帧数, e.删除
        ));
    }
    let 路径 = 目录.join(索引文件名);
    std::fs::write(&路径, s).map_err(|e| 存档错误::读写(&路径, e))
}

pub fn 登记(e: 索引条) -> Result<(), 存档错误> {
    let mut v = 读索引();
    match v.iter_mut().find(|x| x.名 == e.名) {
        Some(x) => *x = e,
        None => v.push(e),
    }
    v.sort_by(|a, b| b.最后操作.cmp(&a.最后操作));
    写索引(&v)
}

pub fn 存(名: &str, 工作区: &str, a: &Analysis) -> Result<PathBuf, 存档错误> {
    let 名 = 名.trim();
    if 名.is_empty() {
        return Err(存档错误::名称非法("项目名为空"));
    }
    if 名.contains(['|', '\\', '/', ':', '*', '?', '"', '<', '>', '\n', '\r']) {
        return Err(存档错误::名称非法(format!("含非法字符：{名}")));
    }
    let 目录 = 存档目录();
    std::fs::create_dir_all(&目录).map_err(|e| 存档错误::建目录(&目录, e))?;

    let mut s = String::new();
    s.push_str(版本);
    s.push('\n');
    s.push_str(&format!("名={名}\n"));
    s.push_str(&format!("源={}\n", a.source));
    s.push_str(&format!("最后操作={}\n", 生成时间戳()));
    s.push_str(&format!("工作区={工作区}\n"));
    s.push_str(&format!("帧率={:.4}\n", a.fps));
    s.push_str(&format!("帧数={}\n", a.frames));
    s.push_str(&format!("状态={}\n", 状态编码(&a.states)));
    s.push_str(&format!("段={}\n", 段编码(&a.segments)));
    s.push_str(&format!("差={}\n", b64编码(&量差(&a.diffs))));
    s.push_str(&format!("hud={}\n", b64编码(&量hud(&a.hud))));

    let 路径 = 目录.join(format!("{名}.{扩展名}"));
    std::fs::write(&路径, s).map_err(|e| 存档错误::读写(&路径, e))?;

    let _ = 登记(索引条 {
        名: 名.to_string(),
        源: a.source.clone(),
        最后操作: 生成时间戳(),
        工作区: 工作区.to_string(),
        帧数: a.frames,
        删除: a.deleted_frames(),
    });
    Ok(路径)
}

pub fn 读(名: &str) -> Result<存档, 存档错误> {
    let p = 存档目录().join(format!("{名}.{扩展名}"));
    let 文本 = std::fs::read_to_string(&p).map_err(|e| 存档错误::读写(&p, e))?;
    解析(名, &文本, &p)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 读取不存在的存档_返回读写错误带路径() {
        let e = match 读("绝对不存在的存档名_单元测试") {
            Err(e) => e,
            Ok(_) => panic!("应失败"),
        };
        assert!(matches!(e, 存档错误::读写 { .. }), "{e:?}");
        assert!(e.to_string().contains(".MuiSave"), "{e}");
    }
}
