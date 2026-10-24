//! 插件宿主喵 内置插件清单读取/校验 + 启用状态持久化（T0-07 空壳：无安装/无外部插件）
//!
//! 边界（插件.md §1.1、安全.md §5、AGENTS.md 硬约束 6）：
//! - v1 只内置插件；清单编译期嵌入（迁移计划 §3.5），不读外部插件目录、不动态加载；
//! - 嵌入的是前端同一份 plugin.json（include_str! 指向 gui/src/features/plugins/builtin/，
//!   单一真源，双端各校验一次）；插槽/命令/事件/能力全集校验在前端 registry（避免 Rust
//!   再养一份全集表漂移），本模块只校结构（serde）+ apiVersion + id 形状 + 插槽非空；
//! - 启用状态落 配置/插件.ini（collect.ini 同款手写格式，原子写 = 临时文件 + rename），
//!   内置插件默认启用，缺失的 id 视为启用；
//! - 失败不 panic 不阻塞启动：被拒清单/读失败走警告返回，由壳层（lib.rs）记日志。
//! 本模块不依赖 tauri；wire 形状（插件信息）与前端 contracts.ts 插件条目对照，commands 层转发。

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fmt;
use std::path::PathBuf;

/// 宿主插件 API 版本（插件.md §9：起始 1，宿主对 1.x 向后兼容；清单声明更高版本即拒绝）。
pub const 宿主API版本: u32 = 1;

/// 内置清单（迁移计划 §3.5 v1 字段；serde camelCase = plugin.json 字段名）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct 内置清单 {
    pub id: String,
    pub name: String,
    pub version: String,
    pub api_version: u32,
    pub kind: String,
    pub entry: String,
    pub slots: Vec<String>,
    pub commands: Vec<String>,
    pub events: Vec<String>,
    pub capabilities: Vec<String>,
    pub dependencies: Vec<String>,
}

/// 清单校验喵 serde 保证结构，这里补语义：apiVersion ∈ 1..=宿主API版本、id 反向域名、插槽非空。
fn 校验清单(清单: &内置清单) -> Result<(), 插件宿主错误> {
    if 清单.api_version == 0 || 清单.api_version > 宿主API版本 {
        return Err(插件宿主错误::API版本过高 {
            id: 清单.id.clone(),
            声明: 清单.api_version,
            宿主: 宿主API版本,
        });
    }
    if !是合法插件ID(&清单.id) {
        return Err(插件宿主错误::ID非法(清单.id.clone()));
    }
    if 清单.slots.is_empty() {
        return Err(插件宿主错误::清单缺插槽(清单.id.clone()));
    }
    Ok(())
}

/// 反向域名 id：≥2 段，每段小写字母开头，只含小写字母/数字/连字符（与前端 registry 同规则）。
fn 是合法插件ID(id: &str) -> bool {
    let 段们: Vec<&str> = id.split('.').collect();
    段们.len() >= 2
        && 段们.iter().all(|段| {
            let mut 字符们 = 段.chars();
            matches!(字符们.next(), Some(头) if 头.is_ascii_lowercase())
                && 字符们.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
        })
}

/// 插件宿主错误（编码.md §2：类型化枚举，Display + Error；命令层映射 wire code）。
#[derive(Debug)]
pub enum 插件宿主错误 {
    清单解析 { 来源: serde_json::Error },
    API版本过高 { id: String, 声明: u32, 宿主: u32 },
    ID非法(String),
    清单缺插槽(String),
    启用读取 { 路径: PathBuf, 来源: std::io::Error },
    启用写入 { 路径: PathBuf, 原因: String },
    未知插件(String),
}

impl fmt::Display for 插件宿主错误 {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::清单解析 { 来源 } => write!(f, "内置清单不是合法 JSON：{来源}"),
            Self::API版本过高 { id, 声明, 宿主 } => {
                write!(f, "插件 {id} 的 apiVersion 过高：清单要求 {声明}，宿主只支持 {宿主}")
            }
            Self::ID非法(id) => write!(f, "插件 id 不是合法的反向域名：\"{id}\"（示例：com.pausemeow.start）"),
            Self::清单缺插槽(id) => write!(f, "插件 {id} 未声明任何插槽"),
            Self::启用读取 { 路径, 来源 } => {
                write!(f, "插件启用状态读取失败 {}：{来源}", 路径.display())
            }
            Self::启用写入 { 路径, 原因 } => {
                write!(f, "插件启用状态写入失败 {}：{原因}", 路径.display())
            }
            Self::未知插件(id) => write!(f, "未登记的插件：\"{id}\""),
        }
    }
}

impl std::error::Error for 插件宿主错误 {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            // 两个分支来源类型不同（serde_json::Error / std::io::Error），不能合并成一个 or 模式
            Self::清单解析 { 来源 } => Some(来源),
            Self::启用读取 { 来源, .. } => Some(来源),
            _ => None,
        }
    }
}

/// 插件启用 ini 喵 配置/插件.ini（任务卡 T0-07 指定 ini；collect.ini 同款手写格式）。
/// 行格式 `<插件id> = 1|0`；`;//` 开头与无等号行忽略；文件不存在 = 空表（全部默认启用）。
pub struct 插件启用存储 {
    文件路径: PathBuf,
}

impl 插件启用存储 {
    pub fn 新(配置目录: PathBuf) -> Self {
        Self {
            文件路径: 配置目录.join("插件.ini"),
        }
    }

    pub fn 路径(&self) -> &PathBuf {
        &self.文件路径
    }

    /// 读取启用表；文件不存在 → 空表（首次启动/被删），损坏行忽略（不静默失败，逐行兜底）。
    pub fn 读取(&self) -> Result<BTreeMap<String, bool>, 插件宿主错误> {
        let 文 = match std::fs::read_to_string(&self.文件路径) {
            Ok(t) => t,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(BTreeMap::new()),
            Err(来源) => {
                return Err(插件宿主错误::启用读取 {
                    路径: self.文件路径.clone(),
                    来源,
                })
            }
        };
        let mut 表 = BTreeMap::new();
        for 行 in 文.lines() {
            let 行 = 行.trim();
            if 行.is_empty() || 行.starts_with(';') || 行.starts_with("//") {
                continue;
            }
            let Some((键, 值)) = 行.split_once('=') else {
                continue;
            };
            let 值 = 值.trim();
            表.insert(键.trim().to_owned(), 值 == "1" || 值.eq_ignore_ascii_case("true"));
        }
        Ok(表)
    }

    /// 原子写入：临时文件 + rename（安全.md §6：崩溃不留半截文件）。
    pub fn 写入(&self, 启用表: &BTreeMap<String, bool>) -> Result<(), 插件宿主错误> {
        let mut 文 =
            String::from("; 暂停喵 · 插件启用状态（内置插件默认启用；删掉此文件恢复全部默认启用）\n");
        for (id, 要启用) in 启用表 {
            文.push_str(&format!("{id} = {}\n", if *要启用 { 1 } else { 0 }));
        }
        let 临 = self.文件路径.with_extension("ini.tmp");
        std::fs::write(&临, 文).map_err(|e| 插件宿主错误::启用写入 {
            路径: self.文件路径.clone(),
            原因: format!("写临时文件：{e}"),
        })?;
        std::fs::rename(&临, &self.文件路径).map_err(|e| 插件宿主错误::启用写入 {
            路径: self.文件路径.clone(),
            原因: format!("替换：{e}"),
        })
    }
}

/// plugin.list / plugin.setEnabled 应答条目（wire camelCase，前端 contracts.ts 插件条目 对照）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct 插件信息 {
    pub id: String,
    pub name: String,
    pub version: String,
    pub api_version: u32,
    pub kind: String,
    pub enabled: bool,
    /// 是否内置插件（v1 恒 true；外部插件开放后区分来源）
    pub builtin: bool,
    pub slots: Vec<String>,
    pub commands: Vec<String>,
    pub events: Vec<String>,
    pub capabilities: Vec<String>,
}

/// 插件宿主喵 内置清单 + 启用状态（v1 空壳：无安装/卸载/外部插件，生命周期随任务扩展）。
pub struct 插件宿主 {
    清单们: Vec<内置清单>,
    启用表: BTreeMap<String, bool>,
    存储: 插件启用存储,
}

/// 装配结果喵 宿主 + 需要壳层记日志的降级警告（application 不直接落日志，lib.rs 统一记）。
pub struct 装配结果 {
    pub 宿主: 插件宿主,
    /// 内置清单被拒：(目录名/插件 id, 可读原因)；该插件不进 清单们
    pub 清单拒绝们: Vec<(String, String)>,
    /// 启用表读取失败（已按空表降级 = 全部默认启用）
    pub 启用警告: Option<String>,
}

impl 插件宿主 {
    /// 内置清单（编译期嵌入；新增内置插件 = 前端 builtin/<id>/ 目录 + 此处追加一行）。
    const 内置清单文本们: &[(&str, &str)] = &[(
        "com.pausemeow.start",
        include_str!("../../../src/features/plugins/builtin/com.pausemeow.start/plugin.json"),
    )];

    /// 装配：解析 + 校验内置清单、读启用表。失败不 panic 不阻塞启动
    /// （插件.md §4.3：失败禁用该插件 + 日志，宿主继续启动）。
    pub fn 装配(存储: 插件启用存储) -> 装配结果 {
        let mut 清单们 = Vec::new();
        let mut 清单拒绝们 = Vec::new();
        for (目录, 文本) in Self::内置清单文本们 {
            let 清单结果: Result<内置清单, 插件宿主错误> =
                serde_json::from_str(文本).map_err(|来源| 插件宿主错误::清单解析 { 来源 });
            match 清单结果.and_then(|清单| {
                校验清单(&清单)?;
                Ok(清单)
            }) {
                Ok(清单) => 清单们.push(清单),
                Err(错误) => 清单拒绝们.push(((*目录).to_owned(), 错误.to_string())),
            }
        }
        let (启用表, 启用警告) = match 存储.读取() {
            Ok(表) => (表, None),
            Err(错误) => (BTreeMap::new(), Some(错误.to_string())),
        };
        装配结果 {
            宿主: Self {
                清单们,
                启用表,
                存储,
            },
            清单拒绝们,
            启用警告,
        }
    }

    /// plugin.list：内置清单 × 启用状态（持久化里的未知 id 忽略；缺失的 id = 默认启用）。
    pub fn 清单信息们(&self) -> Vec<插件信息> {
        self.清单们
            .iter()
            .map(|清单| 插件信息 {
                id: 清单.id.clone(),
                name: 清单.name.clone(),
                version: 清单.version.clone(),
                api_version: 清单.api_version,
                kind: 清单.kind.clone(),
                enabled: self.启用表.get(&清单.id).copied().unwrap_or(true),
                builtin: true,
                slots: 清单.slots.clone(),
                commands: 清单.commands.clone(),
                events: 清单.events.clone(),
                capabilities: 清单.capabilities.clone(),
            })
            .collect()
    }

    /// plugin.setEnabled：落盘成功才改内存（外观存储同款规则，写失败时内存与磁盘一致）。
    /// 返回最新清单（契约 §3.1：id/enabled → 清单）。
    pub fn 设启用(&mut self, id: &str, 要启用: bool) -> Result<Vec<插件信息>, 插件宿主错误> {
        if !self.清单们.iter().any(|清单| 清单.id == id) {
            return Err(插件宿主错误::未知插件(id.to_owned()));
        }
        let mut 新表 = self.启用表.clone();
        新表.insert(id.to_owned(), 要启用);
        self.存储.写入(&新表)?;
        self.启用表 = 新表;
        Ok(self.清单信息们())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 内置清单_嵌入清单解析且通过校验() {
        // 元素 = (目录名, 清单 JSON)，与 装配 的遍历顺序一致
        let (目录, 文本) = 插件宿主::内置清单文本们[0];
        let 清单: 内置清单 = serde_json::from_str(文本).expect("嵌入清单必须可解析");
        assert_eq!(清单.id, 目录, "清单 id 必须与目录名一致");
        校验清单(&清单).expect("嵌入清单必须通过校验（前端 registry 同规则）");
        assert_eq!(清单.slots, vec!["page:start"]);
        assert_eq!(清单.api_version, 宿主API版本);
        assert!(清单.capabilities.is_empty(), "开始页占位插件不声明能力");
    }

    #[test]
    fn 校验清单_api版本过高_拒绝且可读() {
        let 清单 = 内置清单 {
            id: "com.pausemeow.start".into(),
            name: "开始".into(),
            version: "0.1.0".into(),
            api_version: 宿主API版本 + 1,
            kind: "page".into(),
            entry: "index.ts".into(),
            slots: vec!["page:start".into()],
            commands: vec![],
            events: vec![],
            capabilities: vec![],
            dependencies: vec![],
        };
        let 错 = 校验清单(&清单).unwrap_err();
        assert!(matches!(错, 插件宿主错误::API版本过高 { .. }));
        assert!(错.to_string().contains("apiVersion 过高"), "{错}");
    }

    #[test]
    fn 校验清单_id非法与缺插槽_拒绝() {
        let 基础 = |id: &str, slots: Vec<String>| 内置清单 {
            id: id.into(),
            name: "x".into(),
            version: "0.1.0".into(),
            api_version: 1,
            kind: "page".into(),
            entry: "index.ts".into(),
            slots,
            commands: vec![],
            events: vec![],
            capabilities: vec![],
            dependencies: vec![],
        };
        let id错 = 校验清单(&基础("StartPage", vec!["page:start".into()])).unwrap_err();
        assert!(matches!(id错, 插件宿主错误::ID非法(_)), "{id错}");
        let 槽错 = 校验清单(&基础("com.pausemeow.start", vec![])).unwrap_err();
        assert!(matches!(槽错, 插件宿主错误::清单缺插槽(_)), "{槽错}");
    }

    #[test]
    fn 是合法插件ID_两段起_段内小写字母数字连字符() {
        assert!(是合法插件ID("com.pausemeow.start"));
        assert!(是合法插件ID("a.b"));
        assert!(!是合法插件ID("start"), "单段不行");
        assert!(!是合法插件ID("com.PauseMeow"), "段须小写");
        assert!(!是合法插件ID("com.-x"), "段须字母开头");
        assert!(!是合法插件ID("com."), "空段不行");
    }

    #[test]
    fn 启用存储_文件不存在_空表且视为默认启用() {
        let 目录 = 临时目录("启用空");
        let 存储 = 插件启用存储::新(目录);
        let 表 = 存储.读取().expect("不存在不应报错");
        assert!(表.is_empty());
    }

    #[test]
    fn 启用存储_写入后读取_往返一致且临时文件不残留() {
        let 目录 = 临时目录("启用往返");
        let 存储 = 插件启用存储::新(目录);
        let mut 表 = BTreeMap::new();
        表.insert("com.pausemeow.start".to_owned(), false);
        表.insert("com.pausemeow.other".to_owned(), true);
        存储.写入(&表).expect("写入成功");
        assert_eq!(存储.读取().expect("读取成功"), 表);
        assert!(!存储.路径().with_extension("ini.tmp").exists(), "临时文件不应残留");
    }

    #[test]
    fn 启用存储_坏行与注释_忽略不崩() {
        let 目录 = 临时目录("启用坏行");
        let 存储 = 插件启用存储::新(目录);
        std::fs::write(存储.路径(), "; 注释\n不合法行\ncom.pausemeow.start = 0\n其他 = true\n").expect("写");
        let 表 = 存储.读取().expect("读取成功");
        assert_eq!(表.get("com.pausemeow.start"), Some(&false));
        assert_eq!(表.get("其他"), Some(&true));
    }

    #[test]
    fn 启用存储_写入父目录不存在_返回启用写入错误() {
        let 目录 = 临时目录("启用写失败");
        let 存储 = 插件启用存储::新(目录.join("没有这个目录"));
        let 错 = 存储
            .写入(&BTreeMap::from([("com.pausemeow.start".to_owned(), true)]))
            .expect_err("应失败");
        assert!(matches!(错, 插件宿主错误::启用写入 { .. }), "{错}");
    }

    /// 宿主全流程：装配 → list 默认启用 → setEnabled(false) 落盘 → 重新装配仍禁用（重启保持）。
    #[test]
    fn 宿主_装配与设启用_往返且重启保持() {
        let 目录 = 临时目录("宿主往返");
        let 第一次 = 插件宿主::装配(插件启用存储::新(目录.clone()));
        assert!(第一次.清单拒绝们.is_empty(), "{:?}", 第一次.清单拒绝们);
        assert!(第一次.启用警告.is_none());
        let 信息 = 第一次.宿主.清单信息们();
        assert_eq!(信息.len(), 1, "内置插件一个：{信息:?}");
        assert_eq!(信息[0].id, "com.pausemeow.start");
        assert!(信息[0].enabled, "缺省启用");
        assert!(信息[0].builtin);

        let mut 宿主 = 第一次.宿主;
        let 更新后 = 宿主.设启用("com.pausemeow.start", false).expect("设启用成功");
        assert!(!更新后[0].enabled, "应答立即反映禁用");

        let 重启 = 插件宿主::装配(插件启用存储::新(目录));
        let 重启信息 = 重启.宿主.清单信息们();
        assert!(!重启信息[0].enabled, "重启后保持禁用（ini 持久化）");
    }

    #[test]
    fn 宿主_设启用_未知id_报未知插件() {
        let 目录 = 临时目录("宿主未知");
        let mut 宿主 = 插件宿主::装配(插件启用存储::新(目录)).宿主;
        let 错 = 宿主.设启用("com.other.nope", true).expect_err("应失败");
        assert!(matches!(错, 插件宿主错误::未知插件(_)), "{错}");
    }

    /// 临时目录：唯一子目录，不污染仓库（collect store 同款做法）。
    fn 临时目录(标记: &str) -> PathBuf {
        static 序号: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let n = 序号.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let 目录 = std::env::temp_dir().join(format!(
            "pausemeow_plugin_host_{}_{}_{}",
            std::process::id(),
            n,
            标记
        ));
        let _ = std::fs::remove_dir_all(&目录);
        std::fs::create_dir_all(&目录).expect("建临时目录");
        目录
    }
}
