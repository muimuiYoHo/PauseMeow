//! 外观配置服务喵 主题/风格/效果三轴的类型、归一规则与配置文件读写（T0-04）
//!
//! 三轴语义见 docs/工程规范/外观.md §1，默认 light + mui + none（透明）：
//! - mui 风格强制生效效果=透明（背景全由前端 scrim 画）；windows 风格用 acrylic/mica；
//! - 「效果」持久化字段存的是 windows 风格下的选择：切到 mui 不覆盖（记住原选择），切回恢复；
//! - 配置落 配置/外观.json，schema = wire schema（theme/style/effect，camelCase 值为小写英文）。
//! 本模块不依赖 tauri；错误类型化（编码.md §2），调用方（commands/lib.rs）映射 wire code 与日志。

use serde::{Deserialize, Serialize};
use std::fmt;
use std::path::PathBuf;

/// 主题轴（data-theme）。wire/配置值 = light | dark。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum 主题轴 {
    #[serde(rename = "light")]
    浅色,
    #[serde(rename = "dark")]
    深色,
}

/// 风格轴（data-style）。wire/配置值 = mui | windows。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum 风格轴 {
    #[serde(rename = "mui")]
    Mui,
    #[serde(rename = "windows")]
    Windows,
}

/// 效果轴（data-effect）。wire/配置值 = none | acrylic | mica。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum 效果轴 {
    #[serde(rename = "none")]
    透明,
    #[serde(rename = "acrylic")]
    Acrylic,
    #[serde(rename = "mica")]
    Mica,
}

impl 主题轴 {
    /// wire 字面量（与 serde rename 一致，命令层拼事件负载用）。
    pub fn wire值(self) -> &'static str {
        match self {
            Self::浅色 => "light",
            Self::深色 => "dark",
        }
    }

    /// 解析 wire 字符串；非法返回 None（命令层映射 appearance.invalidTheme）。
    pub fn 解析(值: &str) -> Option<Self> {
        match 值 {
            "light" => Some(Self::浅色),
            "dark" => Some(Self::深色),
            _ => None,
        }
    }
}

impl 风格轴 {
    pub fn wire值(self) -> &'static str {
        match self {
            Self::Mui => "mui",
            Self::Windows => "windows",
        }
    }

    pub fn 解析(值: &str) -> Option<Self> {
        match 值 {
            "mui" => Some(Self::Mui),
            "windows" => Some(Self::Windows),
            _ => None,
        }
    }
}

impl 效果轴 {
    pub fn wire值(self) -> &'static str {
        match self {
            Self::透明 => "none",
            Self::Acrylic => "acrylic",
            Self::Mica => "mica",
        }
    }

    pub fn 解析(值: &str) -> Option<Self> {
        match 值 {
            "none" => Some(Self::透明),
            "acrylic" => Some(Self::Acrylic),
            "mica" => Some(Self::Mica),
            _ => None,
        }
    }
}

/// 一次外观修改（appearance.set 入参解析结果）：None = 该轴不动。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct 外观修改 {
    pub 主题: Option<主题轴>,
    pub 风格: Option<风格轴>,
    pub 效果: Option<效果轴>,
}

impl 外观修改 {
    /// 解析 set 命令的三个可选 wire 字符串。
    ///
    /// # 错误
    /// 非法值 → [`外观输入错误`]（带轴名与原值，命令层映射 code）。
    pub fn 解析(
        主题: Option<&str>,
        风格: Option<&str>,
        效果: Option<&str>,
    ) -> Result<Self, 外观输入错误> {
        Ok(Self {
            主题: 解析轴(主题, 主题轴::解析, 外观输入错误::主题非法)?,
            风格: 解析轴(风格, 风格轴::解析, 外观输入错误::风格非法)?,
            效果: 解析轴(效果, 效果轴::解析, 外观输入错误::效果非法)?,
        })
    }
}

/// 单轴解析喵 None = 该轴不动；Some(非法值) → 对应轴的非法错误（原值进 detail）。
fn 解析轴<T>(
    输入: Option<&str>,
    解析器: fn(&str) -> Option<T>,
    非法: fn(String) -> 外观输入错误,
) -> Result<Option<T>, 外观输入错误> {
    match 输入 {
        None => Ok(None),
        Some(值) => 解析器(值).map(Some).ok_or_else(|| 非法(值.to_owned())),
    }
}

/// 非法外观输入（wire code 的依据；detail 带原值进日志）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum 外观输入错误 {
    主题非法(String),
    风格非法(String),
    效果非法(String),
}

impl 外观输入错误 {
    /// 命令层映射的 wire code（契约 §3.3：域.原因）。
    pub fn wire码(&self) -> &'static str {
        match self {
            Self::主题非法(_) => "appearance.invalidTheme",
            Self::风格非法(_) => "appearance.invalidStyle",
            Self::效果非法(_) => "appearance.invalidEffect",
        }
    }
}

impl fmt::Display for 外观输入错误 {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::主题非法(值) => write!(f, "主题值不合法：{值}"),
            Self::风格非法(值) => write!(f, "风格值不合法：{值}"),
            Self::效果非法(值) => write!(f, "效果值不合法：{值}"),
        }
    }
}

impl std::error::Error for 外观输入错误 {}

/// 外观设置（持久化 schema = wire schema）。字段名经 serde rename 对齐前端 contracts.ts。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct 外观设置 {
    #[serde(rename = "theme")]
    pub 主题: 主题轴,
    #[serde(rename = "style")]
    pub 风格: 风格轴,
    /// windows 风格下的效果选择；生效值见 [`外观设置::生效效果`]（mui 风格恒透明）。
    #[serde(rename = "effect")]
    pub 效果: 效果轴,
}

impl 外观设置 {
    /// 默认外观：light + mui + acrylic。
    ///
    /// 生效效果由风格推导（mui → 透明），所以默认「生效」= light + mui + 透明（外观.md §1）；
    /// 效果字段存 windows 风格下的选择，给 acrylic（切 windows 的默认材质）。
    pub const 默认: Self = Self {
        主题: 主题轴::浅色,
        风格: 风格轴::Mui,
        效果: 效果轴::Acrylic,
    };

    /// 生效效果：mui 固定 Acrylic（系统常驻模糊）；windows 用记忆值（none/acrylic/mica）。
    ///
    /// mui 为什么是 Acrylic 而不是透明：透明窗口下 WebView 背后的内容不进 DOM 合成器，
    /// CSS `backdrop-filter` 在窗口级等于模糊空气，磨砂必须由系统合成器给。
    /// 而「常驻模糊」（ACCENT_ENABLE_BLURBEHIND）不随窗口焦点消失 —— 于是 mui 的
    /// 半透明泡泡感重新成立：模糊来自系统，着色来自前端半透明层。
    pub fn 生效效果(&self) -> 效果轴 {
        match self.风格 {
            风格轴::Mui => 效果轴::Acrylic,
            风格轴::Windows => self.效果,
        }
    }

    /// 应用一次修改（None = 该轴保持）；返回新设置，不改自身。
    ///
    /// 效果字段始终接受修改（即 windows 风格下的记忆选择），生效与否由 [`生效效果`] 推导。
    pub fn 应用修改(&self, 修改: &外观修改) -> Self {
        Self {
            主题: 修改.主题.unwrap_or(self.主题),
            风格: 修改.风格.unwrap_or(self.风格),
            效果: 修改.效果.unwrap_or(self.效果),
        }
    }
}

/// 外观配置读写失败（类型化错误；路径/来源带上下文）。
#[derive(Debug)]
pub enum 外观错误 {
    读取失败 { 路径: PathBuf, 来源: std::io::Error },
    解析失败 { 路径: PathBuf, 来源: serde_json::Error },
    写入失败 { 路径: PathBuf, 来源: std::io::Error },
}

impl fmt::Display for 外观错误 {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::读取失败 { 路径, 来源 } => write!(f, "外观配置读取失败 {}：{来源}", 路径.display()),
            Self::解析失败 { 路径, 来源 } => write!(f, "外观配置解析失败 {}：{来源}", 路径.display()),
            Self::写入失败 { 路径, 来源 } => write!(f, "外观配置写入失败 {}：{来源}", 路径.display()),
        }
    }
}

impl std::error::Error for 外观错误 {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::读取失败 { 来源, .. } | Self::写入失败 { 来源, .. } => Some(来源),
            Self::解析失败 { 来源, .. } => Some(来源),
        }
    }
}

/// 外观配置存储喵 配置/外观.json（外观.md §1 规则 4：启动恢复，切换立即生效）。
pub struct 外观存储 {
    文件路径: PathBuf,
}

impl 外观存储 {
    pub fn 新(配置目录: PathBuf) -> Self {
        Self {
            文件路径: 配置目录.join("外观.json"),
        }
    }

    pub fn 路径(&self) -> &PathBuf {
        &self.文件路径
    }

    /// 读取配置；文件不存在 → 默认值（首次启动），损坏 → 类型化错误（调用方回退默认并记日志）。
    pub fn 读取(&self) -> Result<外观设置, 外观错误> {
        let 文本 = match std::fs::read_to_string(&self.文件路径) {
            Ok(文本) => 文本,
            Err(来源) if 来源.kind() == std::io::ErrorKind::NotFound => return Ok(外观设置::默认),
            Err(来源) => {
                return Err(外观错误::读取失败 {
                    路径: self.文件路径.clone(),
                    来源,
                })
            }
        };
        serde_json::from_str(&文本).map_err(|来源| 外观错误::解析失败 {
            路径: self.文件路径.clone(),
            来源,
        })
    }

    /// 写入配置（pretty JSON；原子性 P0 不做——外观配置损坏可回退默认，不致命）。
    pub fn 写入(&self, 设置: &外观设置) -> Result<(), 外观错误> {
        let 文本 = serde_json::to_string_pretty(设置).map_err(|来源| 外观错误::写入失败 {
            路径: self.文件路径.clone(),
            来源: std::io::Error::other(来源.to_string()),
        })?;
        std::fs::write(&self.文件路径, 文本).map_err(|来源| 外观错误::写入失败 {
            路径: self.文件路径.clone(),
            来源,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn 默认值_是_light_mui_生效丙烯() {
        let 设置 = 外观设置::默认;
        assert_eq!(设置.主题, 主题轴::浅色);
        assert_eq!(设置.风格, 风格轴::Mui);
        assert_eq!(
            设置.生效效果(),
            效果轴::Acrylic,
            "mui 固定常驻模糊（CSS 磨砂在透明窗口上无效，只能靠系统合成器）"
        );
    }

    #[test]
    fn 生效效果_windows_用记忆值_mui_恒丙烯() {
        let mut 设置 = 外观设置::默认;
        设置.风格 = 风格轴::Windows;
        设置.效果 = 效果轴::Mica;
        assert_eq!(设置.生效效果(), 效果轴::Mica);
        设置.风格 = 风格轴::Mui;
        assert_eq!(设置.生效效果(), 效果轴::Acrylic, "切 mui 后记忆值不生效，mui 恒常驻模糊");
        assert_eq!(设置.效果, 效果轴::Mica, "切到 mui 记住原选择（外观.md §1 规则 2）");
    }

    #[test]
    fn 序列化_字段与值为wire的_theme_style_effect() {
        let 值 = serde_json::to_value(外观设置::默认).unwrap();
        assert_eq!(
            值,
            json!({ "theme": "light", "style": "mui", "effect": "acrylic" }),
            "配置 schema = wire schema（camelCase 字段 + 小写值）"
        );
    }

    #[test]
    fn 反序列化_接受wire形状_拒绝未知值() {
        let 设置: 外观设置 =
            serde_json::from_value(json!({ "theme": "dark", "style": "windows", "effect": "mica" })).unwrap();
        assert_eq!(设置.主题, 主题轴::深色);
        assert_eq!(设置.风格, 风格轴::Windows);
        assert_eq!(设置.效果, 效果轴::Mica);
        assert!(serde_json::from_value::<外观设置>(json!({ "theme": "auto", "style": "mui", "effect": "none" })).is_err());
    }

    #[test]
    fn 解析_合法值成枚举_非法值报对应轴() {
        assert_eq!(外观修改::解析(Some("dark"), Some("windows"), Some("mica")).unwrap(),
            外观修改 { 主题: Some(主题轴::深色), 风格: Some(风格轴::Windows), 效果: Some(效果轴::Mica) });
        assert_eq!(
            外观修改::解析(Some("purple"), None, None).unwrap_err().wire码(),
            "appearance.invalidTheme"
        );
        assert_eq!(
            外观修改::解析(None, Some("gtk"), None).unwrap_err().wire码(),
            "appearance.invalidStyle"
        );
        assert_eq!(
            外观修改::解析(None, None, Some("blur")).unwrap_err().wire码(),
            "appearance.invalidEffect"
        );
    }

    #[test]
    fn 应用修改_缺省轴保持_效果轴接受记忆写入() {
        let 当前 = 外观设置::默认;
        let 新 = 当前.应用修改(&外观修改 {
            主题: Some(主题轴::深色),
            ..Default::default()
        });
        assert_eq!(新.主题, 主题轴::深色);
        assert_eq!(新.风格, 风格轴::Mui);
        // mui 下写 acrylic：记忆生效（切回 windows 时恢复），当前生效仍是 mui 的常驻模糊
        let 新2 = 新.应用修改(&外观修改 { 主题: None, 风格: None, 效果: Some(效果轴::Acrylic) });
        assert_eq!(新2.效果, 效果轴::Acrylic);
        assert_eq!(新2.生效效果(), 效果轴::Acrylic);
    }

    /// 存储往返：临时目录里写 → 读回一致（副作用测试用唯一子目录，不污染仓库）。
    #[test]
    fn 存储_写入后读取_往返一致() {
        let 目录 = std::env::temp_dir().join(format!("pausemeow-外观测试-{}", std::process::id()));
        std::fs::create_dir_all(&目录).unwrap();
        let 存储 = 外观存储::新(目录.clone());
        let 设置 = 外观设置 { 主题: 主题轴::深色, 风格: 风格轴::Windows, 效果: 效果轴::Mica };
        存储.写入(&设置).unwrap();
        assert_eq!(存储.读取().unwrap(), 设置);
        std::fs::remove_dir_all(&目录).ok();
    }

    #[test]
    fn 存储_文件不存在_返回默认值() {
        let 目录 = std::env::temp_dir().join(format!("pausemeow-外观测试空-{}", std::process::id()));
        let 存储 = 外观存储::新(目录);
        assert_eq!(存储.读取().unwrap(), 外观设置::默认);
    }
}