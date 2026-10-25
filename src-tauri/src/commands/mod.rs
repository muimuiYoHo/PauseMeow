//! IPC 命令层喵 校验 + 转发（T0-06：app.info / ping 接入 tauri 宏与统一错误结构）
//!
//! 命令只做校验 + 转发，单命令 ≤30 行（建筑.md §1.4），不写业务。
//! 契约 = 文档/Tauri迁移计划-2026-10-23.md §3，与 src/services/contracts.ts 对照：
//! - 命令名 wire 为 §3.1 点分小写（app.info）；Rust 函数名用 动宾中文，经
//!   `#[tauri::command(rename = "...")]` 注册成契约名，前端 invoke 同名字符串；
//! - 字段 wire 一律 camelCase（serde rename_all），TS 侧同名字段；
//! - 错误统一 { code, message, detail? }；detail 为 None 时字段整个省略（对应 TS `detail?`）。
//! 字段对照各有快照测试：本文件 tests（Rust serde 形状）+ services/contracts.test.ts（前端）。

use serde::Serialize;
use std::sync::Mutex;

use crate::application::{appearance, plugin_host};

/// 统一错误结构（§3.3）：code = 域.原因（如 analysis.busy）；message 给用户（Rust 不拼
/// UI 文案，来源文本表）；detail 只进日志。serde 形状即 wire 契约。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct 命令错误 {
    pub code: String,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
}

impl 命令错误 {
    /// 由域/应用层错误信息构造；域枚举 → code 的映射随各命令任务落地。
    pub fn 新(code: &str, message: &str, detail: Option<String>) -> Self {
        Self {
            code: code.to_owned(),
            message: message.to_owned(),
            detail,
        }
    }
}

impl std::fmt::Display for 命令错误 {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // 日志用单行形式；不在这里拼界面文案（编码.md §2）
        match &self.detail {
            Some(细节) => write!(f, "{}: {}（{细节}）", self.code, self.message),
            None => write!(f, "{}: {}", self.code, self.message),
        }
    }
}

impl std::error::Error for 命令错误 {}

/// app.info 应答（§3.1：version/build/theme，另含产品名做身份自检）。
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct 应用信息 {
    /// 产品名，恒为 PauseMeow（T0-02 身份统一）
    pub name: &'static str,
    /// 版本串（Cargo.toml，与 tauri.conf 一致），如 0.5.0
    pub version: &'static str,
    /// 构建形态：debug / release
    pub build: &'static str,
    /// 默认主题；外观实际状态 T0-04 接管后再接
    pub theme: &'static str,
}

/// app.info：启动时前端取版本与构建信息（只读常量，无失败路径）。
#[tauri::command(rename = "app.info")]
pub fn 查应用信息() -> Result<应用信息, 命令错误> {
    Ok(应用信息 {
        name: "PauseMeow",
        version: env!("CARGO_PKG_VERSION"),
        build: 构建形态(),
        theme: "light",
    })
}

/// ping：前端自检往返用（无状态，无失败路径）；wire 名固定 ping。
#[tauri::command(rename = "ping")]
pub fn 连通测试() -> Result<&'static str, 命令错误> {
    Ok("pong")
}

/// appearance.get/set 应答与 appearance.changed 负载的 wire 形状。
///
/// 同时下发两个明暗字段：theme 是**用户选择**（可能是 auto），resolvedTheme 是**生效值**
/// （只有 light/dark）。为什么都发：设置界面要显示「跟随系统」被选中，而 CSS 只认生效值；
/// 只发生效值会让用户选的 auto 在界面上跳成具体明暗，像被改了设置。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct 外观状态 {
    pub theme: String,
    pub resolved_theme: String,
    pub material: String,
}

/// appearance.changed 事件负载（§3.2：带版本字段 v:1；Rust → 前端下行）。
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct 外观变化事件 {
    pub v: u8,
    pub theme: String,
    pub resolved_theme: String,
    pub material: String,
}

/// 外观 wire code（契约 §3.3 域.原因；详见 application::appearance::外观输入错误::wire码）。
pub mod 外观错误码 {
    pub const 持久化失败: &str = "appearance.persist";
    pub const 状态不可用: &str = "appearance.locked";
}

/// 外观托管喵 Tauri 托管的壳内状态：内存当前值 + 配置文件读写器（lib.rs 启动装配）。
pub struct 外观托管 {
    pub 设置: Mutex<appearance::外观设置>,
    pub 存储: appearance::外观存储,
}

/// 由服务层设置生成 wire 状态（生效主题现读系统偏好）。
fn 生成外观状态(设置: &appearance::外观设置) -> 外观状态 {
    let 生效 = 设置.生效主题(crate::platform::系统主题::系统是深色());
    外观状态 {
        theme: 设置.主题.wire值().to_owned(),
        resolved_theme: 生效.wire值().to_owned(),
        material: 设置.材质.wire值().to_owned(),
    }
}

/// 把外观落到窗口材质并广播 appearance.changed。
///
/// 为什么收成一个函数：启动装配、appearance.set、跟随系统的轮询线程三条路径都要
/// 「读系统明暗 → 选材质 → 落窗口 → 广播」，各写一份必然漂移。
pub fn 应用并广播外观(应用: &tauri::AppHandle, 设置: &appearance::外观设置) {
    use tauri::{Emitter, Manager};

    let 状态 = 生成外观状态(设置);
    if let Some(窗口) = 应用.get_webview_window("main") {
        let 材质 = crate::platform::标题栏::选材质(设置.材质.是丙烯());
        let 深色 = 状态.resolved_theme == "dark";
        if let Err(错误) = crate::platform::标题栏::应用材质(&窗口, 材质, 深色) {
            crate::domain::log_codes::记("Warn-UI-004", format!("{错误}"));
        }
    }
    // 事件发给前端（含本窗口）：前端据此改 data-theme / data-material；
    // 跟随系统引起的变化只能靠这条事件让前端跟上。emit 失败不阻塞设置。
    let _ = 应用.emit(
        "appearance.changed",
        外观变化事件 {
            v: 1,
            theme: 状态.theme,
            resolved_theme: 状态.resolved_theme,
            material: 状态.material,
        },
    );
}

/// appearance.get：读外观当前值（内存快照 + 系统明暗，无磁盘 IO）。
#[tauri::command(rename = "appearance.get")]
pub fn 查外观设置(托管: tauri::State<'_, 外观托管>) -> Result<外观状态, 命令错误> {
    let 守卫 = 托管
        .设置
        .lock()
        .map_err(|_| 命令错误::新(外观错误码::状态不可用, "外观状态不可用", None))?;
    Ok(生成外观状态(&守卫))
}

/// appearance.set：改一轴或多轴（缺省轴不动）→ 归一 → 持久化 → 落材质 → 广播。
///
/// 落盘成功才更新内存（写失败时内存与磁盘保持一致，重启不会出现隐性漂移）。
#[tauri::command(rename = "appearance.set")]
pub fn 设外观设置(
    theme: Option<String>,
    material: Option<String>,
    托管: tauri::State<'_, 外观托管>,
    应用: tauri::AppHandle,
) -> Result<外观状态, 命令错误> {
    let 修改 = appearance::外观修改::解析(theme.as_deref(), material.as_deref())
        .map_err(|错误| 命令错误::新(错误.wire码(), "外观值不合法", Some(错误.to_string())))?;
    let 新设置 = {
        let mut 守卫 = 托管
            .设置
            .lock()
            .map_err(|_| 命令错误::新(外观错误码::状态不可用, "外观状态不可用", None))?;
        let 新 = 守卫.应用修改(&修改);
        托管.存储.写入(&新).map_err(|错误| {
            命令错误::新(外观错误码::持久化失败, "外观设置保存失败", Some(错误.to_string()))
        })?;
        *守卫 = 新;
        新
    };
    // 材质与深色属性归 Rust 管，前端不重复调 API
    应用并广播外观(&应用, &新设置);
    Ok(生成外观状态(&新设置))
}

/// 构建形态标识：cargo cfg 判定，零运行时成本。
fn 构建形态() -> &'static str {
    if cfg!(debug_assertions) {
        "debug"
    } else {
        "release"
    }
}

/// 插件 wire code（契约 §3.3 域.原因；详见 application::plugin_host::插件宿主错误）。
pub mod 插件错误码 {
    pub const 未知插件: &str = "plugin.notFound";
    pub const 持久化失败: &str = "plugin.persist";
    pub const 状态不可用: &str = "plugin.locked";
}

/// 插件宿主托管喵 Tauri 托管的壳内状态：内存清单/启用表 + ini 存储器（lib.rs 启动装配）。
pub struct 插件托管 {
    pub 宿主: Mutex<plugin_host::插件宿主>,
}

/// plugin.list：内置插件清单 × 启用状态（T0-07；只读内存，无磁盘 IO）。
#[tauri::command(rename = "plugin.list")]
pub fn 查插件清单(托管: tauri::State<'_, 插件托管>) -> Result<Vec<plugin_host::插件信息>, 命令错误> {
    let 守卫 = 托管
        .宿主
        .lock()
        .map_err(|_| 命令错误::新(插件错误码::状态不可用, "插件状态不可用", None))?;
    Ok(守卫.清单信息们())
}

/// plugin.setEnabled：启用/禁用内置插件（仅内置）→ 落盘 → 返回最新清单（契约 §3.1）。
#[tauri::command(rename = "plugin.setEnabled")]
pub fn 设插件启用(
    id: String,
    enabled: bool,
    托管: tauri::State<'_, 插件托管>,
) -> Result<Vec<plugin_host::插件信息>, 命令错误> {
    // 输入校验先行（安全.md §4：IPC 入参白名单校验，不信任前端）；id 全集在宿主内存里，逐字校验
    let id = id.trim();
    if id.is_empty() || id.len() > 128 {
        return Err(命令错误::新(
            插件错误码::未知插件,
            "插件 id 不合法",
            Some(format!("id 长度 {}", id.len())),
        ));
    }
    let mut 守卫 = 托管
        .宿主
        .lock()
        .map_err(|_| 命令错误::新(插件错误码::状态不可用, "插件状态不可用", None))?;
    守卫.设启用(id, enabled).map_err(|错误| match 错误 {
        plugin_host::插件宿主错误::未知插件(_) => {
            命令错误::新(插件错误码::未知插件, "未登记的插件", Some(错误.to_string()))
        }
        plugin_host::插件宿主错误::启用写入 { .. } => 命令错误::新(
            插件错误码::持久化失败,
            "插件启用状态保存失败",
            Some(错误.to_string()),
        ),
        其他 => 命令错误::新(插件错误码::持久化失败, "插件状态保存失败", Some(其他.to_string())),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn 命令错误_序列化_字段为契约的_code_message_detail() {
        let 错误 = 命令错误::新("analysis.busy", "分析已在进行", Some("projectId=1".into()));
        assert_eq!(
            serde_json::to_value(&错误).unwrap(),
            json!({ "code": "analysis.busy", "message": "分析已在进行", "detail": "projectId=1" })
        );
    }

    #[test]
    fn 命令错误_无细节时_序列化省略_detail_字段() {
        let 错误 = 命令错误::新("export.noEncoder", "未找到可用编码器", None);
        let 值 = serde_json::to_value(&错误).unwrap();
        assert!(值.get("detail").is_none(), "{值}");
    }

    #[test]
    fn 命令错误_展示_含码与消息且细节可选() {
        let 有细节 = 命令错误::新("a.b", "消息", Some("细节".into())).to_string();
        let 无细节 = 命令错误::新("a.b", "消息", None).to_string();
        assert_eq!(有细节, "a.b: 消息（细节）");
        assert_eq!(无细节, "a.b: 消息");
    }

    #[test]
    fn 应用信息_序列化_字段名与前端契约一致且含产品名版本() {
        let 信息 = 查应用信息().unwrap();
        let 值 = serde_json::to_value(&信息).unwrap();
        assert_eq!(值["name"], "PauseMeow");
        assert_eq!(值["version"], "0.5.0");
        let mut 字段: Vec<&str> = 值.as_object().unwrap().keys().map(String::as_str).collect();
        字段.sort_unstable();
        assert_eq!(字段, ["build", "name", "theme", "version"], "{字段:?}");
    }

    #[test]
    fn 连通测试_返回pong() {
        assert_eq!(连通测试(), Ok("pong"));
    }

    #[test]
    fn 外观状态_序列化_字段名与前端契约一致() {
        // 对照 services/contracts.test.ts 的 外观状态 字段快照，两侧同步改
        let 设置 = appearance::外观设置::默认;
        let 状态 = 生成外观状态(&设置);
        let 值 = serde_json::to_value(&状态).unwrap();
        // resolvedTheme 必须存在且是具体明暗：前端 CSS 只认它，不认 auto
        assert_eq!(值["theme"], "light");
        assert_eq!(值["resolvedTheme"], "light");
        assert_eq!(值["material"], "acrylic");
        let mut 字段: Vec<&str> = 值.as_object().unwrap().keys().map(String::as_str).collect();
        字段.sort_unstable();
        assert_eq!(字段, ["material", "resolvedTheme", "theme"], "{字段:?}");
    }

    #[test]
    fn 外观状态_跟随系统_仍回显用户选择() {
        // theme 下发用户选择（auto），resolvedTheme 下发生效值：
        // 若 theme 也换成生效值，设置界面会把「跟随系统」显示成具体明暗，像被改了设置。
        let 设置 = appearance::外观设置 {
            主题: appearance::主题轴::跟随系统,
            ..appearance::外观设置::默认
        };
        let 值 = serde_json::to_value(生成外观状态(&设置)).unwrap();
        assert_eq!(值["theme"], "auto");
        assert!(值["resolvedTheme"] == "light" || 值["resolvedTheme"] == "dark");
    }

    #[test]
    fn 外观变化事件_序列化_带版本字段且形状与契约一致() {
        let 事件 = 外观变化事件 {
            v: 1,
            theme: "dark".into(),
            resolved_theme: "dark".into(),
            material: "mica".into(),
        };
        let 值 = serde_json::to_value(&事件).unwrap();
        assert_eq!(
            值,
            json!({ "v": 1, "theme": "dark", "resolvedTheme": "dark", "material": "mica" })
        );
    }

    #[test]
    fn 外观修改解析_非法值_映射到对应wire码() {
        let 错误 = appearance::外观修改::解析(Some("light"), Some("noblur")).unwrap_err();
        assert_eq!(错误.wire码(), "appearance.invalidMaterial");
        assert!(错误.to_string().contains("noblur"), "detail 应带原值：{错误}");
        let 错误主题 = appearance::外观修改::解析(Some("sepia"), None).unwrap_err();
        assert_eq!(错误主题.wire码(), "appearance.invalidTheme");
    }

    fn 插件信息_序列化_字段名与前端契约一致() {
        // 对照 services/contracts.test.ts 的 插件条目 字段快照，两侧同步改
        let 信息 = plugin_host::插件信息 {
            id: "com.pausemeow.start".into(),
            name: "开始".into(),
            version: "0.1.0".into(),
            api_version: 1,
            kind: "page".into(),
            enabled: true,
            builtin: true,
            slots: vec!["page:start".into()],
            commands: vec![],
            events: vec![],
            capabilities: vec![],
        };
        let 值 = serde_json::to_value(&信息).unwrap();
        assert_eq!(值["apiVersion"], 1, "snake_case 应映射成 camelCase");
        assert_eq!(值["slots"], json!(["page:start"]));
        let mut 字段: Vec<&str> = 值.as_object().unwrap().keys().map(String::as_str).collect();
        字段.sort_unstable();
        assert_eq!(
            字段,
            [
                "apiVersion", "builtin", "capabilities", "commands", "enabled", "events", "id", "kind",
                "name", "slots", "version"
            ],
            "{字段:?}"
        );
    }
}