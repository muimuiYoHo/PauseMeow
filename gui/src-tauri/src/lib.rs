//! gui_shell 库喵 Tauri 壳与 cli 共用的 Rust 五层入口
//!
//! 分层与依赖方向见 docs/工程规范/建筑.md §1：
//! commands → application → domain；infrastructure/platform 在下位被调用。

#![allow(non_snake_case, non_upper_case_globals)]

pub mod application;
pub mod commands;
pub mod domain;
pub mod infrastructure;
pub mod platform;
