//! 应用层喵 用例编排：分析流程、导出执行、存档服务、采集门面
//!
//! 不依赖 tauri 句柄；OS 差异走 infrastructure/platform。

pub mod collect;
pub mod engine;
pub mod export;
pub mod save;

/// 插件宿主喵 P0 只占位，T0-07 落地内置清单与启用状态。
pub mod plugin_host;

/// 外观配置喵 P0 只占位，T0-04 起由前端 token 与壳层接管。
pub mod appearance;
