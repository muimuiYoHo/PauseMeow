//! 领域层喵 业务规则与模型（解码/分类/HUD/导出计划/存档/日志码）
//!
//! 不依赖界面框架与壳层；基础设施只在下位被引用。

pub mod analysis;
pub mod audio;
pub mod classify;
pub mod collect;
pub mod decode;
pub mod export;
pub mod hud;
pub mod log_codes;
pub mod log_text;
pub mod preview;
pub mod save;
