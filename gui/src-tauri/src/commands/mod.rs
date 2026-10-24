//! IPC 命令层喵 校验 + 转发（本阶段只有 app.info / ping 空壳）
//!
//! T0-03/T0-06 接入 tauri 宏与 serde；命令只做校验转发，≤30 行，不写业务。
//! 错误契约见 文档/Tauri迁移计划-2026-10-23.md §3.3：{ code, message, detail? }。

/// 统一错误结构：code = 域.原因；message 给用户；detail 只进日志。
#[derive(Debug, Clone)]
pub struct 命令错误 {
    pub code: String,
    pub message: String,
    pub detail: Option<String>,
}

impl 命令错误 {
    pub fn 新(code: &str, message: &str, detail: Option<String>) -> Self {
        Self {
            code: code.to_owned(),
            message: message.to_owned(),
            detail,
        }
    }
}

/// app.info 的返回：版本与构建信息（T0-06 补 build/theme 字段）。
#[derive(Debug, Clone)]
pub struct 应用信息 {
    pub name: &'static str,
    pub version: &'static str,
}

/// app.info：启动时前端取版本用。
pub fn 查应用信息() -> Result<应用信息, 命令错误> {
    Ok(应用信息 {
        name: "PauseMeow",
        version: env!("CARGO_PKG_VERSION"),
    })
}

/// ping：前端自检往返用。
pub fn ping() -> Result<&'static str, 命令错误> {
    Ok("pong")
}
