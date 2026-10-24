//! 基础设施喵 文件/路径/网络/进程/日志落盘
//!
//! 只被 application/domain 调用，不依赖 commands/application。

pub mod collect;
pub mod device;
pub mod dlss;
pub mod ffmpeg_setup;
pub mod hw;
pub mod log;
pub mod notify;
pub mod paths;
