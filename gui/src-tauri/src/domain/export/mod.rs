//! 导出计划喵 纯规划部分（区间吸附/滤镜脚本/参数表）
//!
//! 执行编排在 application/export；这里只做可复算的规划与拼装。
//! 注意：plan.rs 的关键帧探测要起 ffmpeg 进程（原逻辑原样保留）。

pub mod filters;
pub mod format;
pub mod plan;
