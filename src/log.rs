//! 日志出口（全项目唯一）—— **只做三件事：拼行、落盘、送显示端**。
//!
//! # 分工（2026-10-26 重构，用户定案）
//! * **本模块不维护任何信息码/文案**：码和正文都由调用方给。
//!   - 固定文案：调用方直接写字面量；
//!   - 动态/特殊文案：调用方在外部拼好（`format!` / `ui_text` 的 `拼装日志_*`），再传进来；
//!   - 暂时没有合适码的日志：码传空串，统一记成 `???-???-???`——grep 它就能找出欠债。
//! * **本模块不联动其它模块**：日志目录由 `main` 用 [`初始化日志目录`] 注入；
//!   没注入就只送显示端 + stderr 提示一行，**不猜路径**（不反向依赖业务模块）。
//! * **显示与否是可选行为**：默认「落盘 + 送前端面板」；只想落盘用 [`静默记日志`]。
//!
//! 行格式：`[yy-mm-dd hh:mm:ss][码] 正文`（本地时区、秒级；追加写、不重建、不清空）。
//!
//! # 用法
//!
//! **带信息码的日志**走 [`crate::log_codes`]（码与固定文案都在那张表里）：
//! ```ignore
//! use crate::log_codes as 码;
//! 码::记日志(码::分析开始, format!("{视频}"));        // → 开始真实分析: xxx.mkv
//! 码::记日志(码::打开插件窗, "");                      // → 打开插件窗
//! 码::静默记日志(码::设备信息, format!("{设备行}"));    // → 设备：…（只落盘）
//! ```
//!
//! **本模块只接「最终文本」**（由 `log_codes` 或调用方拼好）：
//! ```ignore
//! crate::log::记日志("", format!("临时日志：{值}"));   // 未分类：落盘记 ???-???-???
//! crate::log::静默记日志("Warn-Data-004", 已经拼好的完整文本);
//! ```
//! 本模块**不查码表、不认业务文案**；码表见 [`crate::log_codes`]。
//!
//! # 显示端约定
//! 回调在**打日志的线程**上同步执行：不许阻塞、不许拿业务锁（拿不到就丢这一行，
//! 磁盘里仍然有）。这样日志永远不会把两个锁的获取顺序拧成死锁（2026-10-26 修）。

use crate::log_codes as 码;

use std::io::Write;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

/// 未分类日志的占位码 —— **故意显眼**：日志里出现它，说明该调用点还没领到码。
const 未分类信息码: &str = "???-???-???";
/// 打开这一行日志文件的扩展名（`{yymmddhh}.log` 的 `.log`）。
const 日志扩展名: &str = "log";

/// 日志目录（由 [`初始化日志目录`] 注入；本模块不猜路径）。
static 日志目录: OnceLock<PathBuf> = OnceLock::new();

/// 显示端（UI 日志面板）。**取出 Arc 再调用，调用期间不持锁** ——
/// 否则「回调里再拿业务锁」会与本模块的锁形成锁序倒挂（2026-10-26 修）。
static 显示端: Mutex<Option<Arc<dyn Fn(&str) + Send + Sync>>> = Mutex::new(None);

/// 会话横幅每个进程只写一次。
static 已写过会话横幅: AtomicBool = AtomicBool::new(false);

/// 「日志目录还没注入」这条提示也只打一次，避免刷屏。
static 已提示未初始化: AtomicBool = AtomicBool::new(false);

/// 当前小时文件句柄缓存：同一小时只开一次，跨小时才重开（2026-10-26 优化）。
/// `(文件名, 句柄)`；持有它写一行 = 进程内串行，行不会互相插队。
static 当前日志文件: Mutex<Option<(String, std::fs::File)>> = Mutex::new(None);

/// 注入日志目录（`main` 启动时调一次；CLI / GUI 都要）。
pub fn 初始化日志目录(日志目录路径: PathBuf) {
    let _ = 日志目录.set(日志目录路径);
}

/// 安装显示端（UI 创建 `Shared` 后立刻调一次）。重复安装以最后一次为准。
///
/// 回调在打日志的线程上**同步**执行：不要阻塞、不要拿业务锁——拿不到就丢这一行，
/// 磁盘里已经写过了。
pub fn 安装日志显示端(显示回调: impl Fn(&str) + Send + Sync + 'static) {
    if let Ok(mut 槽位) = 显示端.lock() {
        *槽位 = Some(Arc::new(显示回调));
    }
}

/// 记一条日志：**落盘 + 送显示端**。
///
/// `信息码` 传空串 = 该调用点还没领码，统一记成 `???-???-???`。
/// 正文由调用方拼好——本模块不做任何业务文案拼装。
pub fn 记日志(信息码: &str, 日志文本: impl Into<String>) {
    let 日志文本: String = 日志文本.into();
    写出日志(信息码, &日志文本, true);
}

/// 记一条**只落盘、不上界面**的日志（设备/参数快照之类的噪音用它）。
pub fn 静默记日志(信息码: &str, 日志文本: impl Into<String>) {
    let 日志文本: String = 日志文本.into();
    写出日志(信息码, &日志文本, false);
}

/// `crate::日志!(码, "格式串", 参数…)` → `记日志(码, format!(…))`。
#[macro_export]
macro_rules! 日志 {
    ($信息码:expr, $($格式与参数:tt)+) => {
        $crate::log::记日志($信息码, format!($($格式与参数)+))
    };
}

/// 静默版宏：只落盘，不上界面。
#[macro_export]
macro_rules! 静默日志 {
    ($信息码:expr, $($格式与参数:tt)+) => {
        $crate::log::静默记日志($信息码, format!($($格式与参数)+))
    };
}

// ═══════════════════════ 出口内部 ═══════════════════════

/// 拼行 → 落盘 → 视需要送显示端。
fn 写出日志(信息码: &str, 日志文本: &str, 显示: bool) {
    // 空码一律补占位码 —— 日志里不允许出现没有 `[码]` 的行（用户 2026-10-20 定案）
    let 信息码 = if 信息码.is_empty() {
        未分类信息码
    } else {
        信息码
    };
    let (年, 月, 日, 时, 分, 秒) = 时间::读取本地时间();
    写入会话横幅();
    let 日志行 = format!(
        "[{年:02}-{月:02}-{日:02} {时:02}:{分:02}:{秒:02}][{信息码}] {日志文本}"
    );
    追加落盘(&日志行, &当前日志文件名(年, 月, 日, 时));
    追加诊断旁路(&日志行);
    if 显示 {
        推送显示端(&format!("[{信息码}] {日志文本}"));
    }
}

/// 当前小时的日志文件名：`{yymmddhh}.log`。
fn 当前日志文件名(年: u16, 月: u16, 日: u16, 时: u16) -> String {
    format!("{:02}{:02}{:02}{:02}.{日志扩展名}", 年 % 100, 月, 日, 时)
}

/// 把一行追加到日志文件；目录没注入 / 建不出来 / 打不开都**不阻塞主流程**。
///
/// 同一小时只开一次句柄（跨小时才重开），一行一次 `write_all`：
/// 比"每行 open/close"快一个数量级，且行不会在进程内互相插队。
fn 追加落盘(日志行: &str, 日志文件名: &str) {
    let Some(目录) = 日志目录.get() else {
        if !已提示未初始化.swap(true, Ordering::Relaxed) {
            eprintln!("[日志] 日志目录未初始化（应先在 main 里调 初始化日志目录）——这一行没落盘");
        }
        return;
    };
    let Ok(mut 文件槽位) = 当前日志文件.lock() else {
        return;
    };
    let 需要重开 = match 文件槽位.as_ref() {
        Some((已打开文件名, _)) => 已打开文件名 != 日志文件名,
        None => true,
    };
    if 需要重开 {
        if std::fs::create_dir_all(目录).is_err() {
            文件槽位.take();
            return;
        }
        match std::fs::OpenOptions::new()
            .create(true)
            .append(true) // ★ 只增加：同小时文件跨运行接着写
            .open(目录.join(日志文件名))
        {
            Ok(新文件) => *文件槽位 = Some((日志文件名.to_owned(), 新文件)),
            Err(_) => {
                文件槽位.take();
                return;
            }
        }
    }
    if let Some((_, 文件)) = 文件槽位.as_mut() {
        // 一行一次写出（含换行）：一次 syscall，跨线程/跨进程都不容易插队
        let _ = 文件.write_all(format!("{日志行}\n").as_bytes());
    }
}

/// 诊断旁路（2026-10-17 起保留，仅调试用）：`ZT_LOGFILE=<路径>` 时把这行再追加一份，
/// 前缀 epoch 秒.毫秒（排查黑盒时序问题用；不设这个环境变量就完全不走）。
fn 追加诊断旁路(日志行: &str) {
    let Some(路径) = std::env::var_os("ZT_LOGFILE") else {
        return;
    };
    let 秒数 = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|时长| 时长.as_secs_f64())
        .unwrap_or(0.0);
    if let Ok(mut 文件) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&路径)
    {
        let _ = writeln!(文件, "{秒数:.3} {日志行}");
    }
}

/// 送显示端：先把回调 `Arc` 取出来、**放开锁**再调（避免锁序倒挂）；
/// 回调自己吞掉异常/拿不到锁由它负责（引擎侧用 `try_lock`）。
fn 推送显示端(显示文本: &str) {
    let 回调 = match 显示端.lock() {
        Ok(守卫) => 守卫.clone(),
        Err(中毒锁) => 中毒锁.into_inner().clone(),
    };
    if let Some(回调) = 回调 {
        回调(显示文本);
    }
}

/// 会话横幅：每个进程第一条日志之前写一次（跨运行/跨进程追加到同一小时文件）。
fn 写入会话横幅() {
    if 已写过会话横幅.swap(true, Ordering::Relaxed) {
        return;
    }
    let (年, 月, 日, 时, 分, 秒) = 时间::读取本地时间();
    let 日志行 = format!(
        "[{年:02}-{月:02}-{日:02} {时:02}:{分:02}:{秒:02}][{}] —— 会话开始（pid {}）——",
        码::会话开始,
        std::process::id()
    );
    追加落盘(&日志行, &当前日志文件名(年, 月, 日, 时));
}

// ═══════════════════════ 本地时间 ═══════════════════════

/// 本地时间（零依赖：Windows 直接调 `GetLocalTime`）。
pub mod 时间 {
    /// `(年, 月, 日, 时, 分, 秒)`（本地时区）。
    pub fn 读取本地时间() -> (u16, u16, u16, u16, u16, u16) {
        平台::读取本地时间()
    }

    #[cfg(windows)]
    mod 平台 {
        #[repr(C)]
        struct SYSTEMTIME {
            w_year: u16,
            w_month: u16,
            w_day_of_week: u16,
            w_day: u16,
            w_hour: u16,
            w_minute: u16,
            w_second: u16,
            w_milliseconds: u16,
        }

        #[link(name = "kernel32")]
        extern "system" {
            fn GetLocalTime(lp_system_time: *mut SYSTEMTIME);
        }

        pub fn 读取本地时间() -> (u16, u16, u16, u16, u16, u16) {
            let mut 系统时间 = SYSTEMTIME {
                w_year: 0,
                w_month: 0,
                w_day_of_week: 0,
                w_day: 0,
                w_hour: 0,
                w_minute: 0,
                w_second: 0,
                w_milliseconds: 0,
            };
            // SAFETY: 传的是本栈帧上合法可写的 SYSTEMTIME 指针。
            unsafe { GetLocalTime(&mut 系统时间) };
            (
                系统时间.w_year,
                系统时间.w_month,
                系统时间.w_day,
                系统时间.w_hour,
                系统时间.w_minute,
                系统时间.w_second,
            )
        }
    }

    /// 非发货平台只保证可编译：用 UTC 近似（**时间和文件名都不可信**，仅测试/交叉检查用）。
    #[cfg(not(windows))]
    mod 平台 {
        pub fn 读取本地时间() -> (u16, u16, u16, u16, u16, u16) {
            let 秒数 = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|时长| 时长.as_secs())
                .unwrap_or(0);
            let 天 = 秒数 / 86_400;
            (
                (1970 + 天 / 365) as u16,
                1,
                1,
                ((秒数 / 3600) % 24) as u16,
                ((秒数 / 60) % 60) as u16,
                (秒数 % 60) as u16,
            )
        }
    }
}

// ═══════════════════════ 测试 ═══════════════════════

#[cfg(test)]
mod tests {
    use super::*;

    /// 测试共用的日志目录：进程内只注入一次（全局 `OnceLock` 不能重复设置）。
    fn 准备测试日志目录() -> &'static PathBuf {
        static 测试目录: OnceLock<PathBuf> = OnceLock::new();
        测试目录.get_or_init(|| {
            let 路径 = std::env::temp_dir().join(format!(
                "zanting-miao-日志测试-{}",
                std::process::id()
            ));
            let _ = std::fs::create_dir_all(&路径);
            初始化日志目录(路径.clone());
            路径
        })
    }

    /// 读回当前小时的日志文件内容。
    fn 读取当前小时日志(目录: &PathBuf) -> String {
        let (年, 月, 日, 时, _, _) = 时间::读取本地时间();
        std::fs::read_to_string(目录.join(当前日志文件名(年, 月, 日, 时))).unwrap_or_default()
    }

    #[test]
    fn 落盘_带码与未分类都追加() {
        let 目录 = 准备测试日志目录();
        记日志(码::分析开始, "测试_落盘_带码");
        记日志("", "测试_落盘_未分类");
        let 内容 = 读取当前小时日志(目录);
        assert!(内容.contains("[Info-Data-001] 测试_落盘_带码"), "带码行没落盘：{内容}");
        assert!(
            内容.contains("[???-???-???] 测试_落盘_未分类"),
            "未分类行应补占位码：{内容}"
        );
    }

    /// 并发写：行不插队（同一行 `write_all` 一次 syscall）
    #[test]
    fn 并发写_行不插队() {
        let 目录 = 准备测试日志目录();
        let mut 线程们 = Vec::new();
        for 线程号 in 0..4usize {
            线程们.push(std::thread::spawn(move || {
                for 序号 in 0..25usize {
                    记日志("Info-Data-001", format!("并发校验_{线程号:02}_{序号:02}_完"));
                }
            }));
        }
        for 线程 in 线程们 {
            线程.join().expect("并发写线程不应 panic");
        }
        let 内容 = 读取当前小时日志(目录);
        for 线程号 in 0..4usize {
            for 序号 in 0..25usize {
                let 标记 = format!("并发校验_{线程号:02}_{序号:02}_完");
                let 命中数 = 内容.lines().filter(|行| 行.contains(&标记)).count();
                assert_eq!(命中数, 1, "{标记} 应恰好出现 1 次（行被插队？）：{内容}");
            }
        }
    }

    #[test]
    fn 显示端_只收非静默日志() {
        let 收集: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
        let 收集副本 = Arc::clone(&收集);
        安装日志显示端(move |显示文本| {
            if let Ok(mut 收集锁) = 收集副本.lock() {
                收集锁.push(显示文本.to_owned());
            }
        });
        静默记日志(码::设备信息, "测试_静默不上界面");
        记日志(码::打开插件窗, "测试_显示上界面");
        let 已收文本 = 收集
            .lock()
            .map(|收集锁| 收集锁.join("\n"))
            .unwrap_or_default();
        assert!(
            已收文本.contains("测试_显示上界面"),
            "显示端应收到普通日志：{已收文本}"
        );
        assert!(
            !已收文本.contains("测试_静默不上界面"),
            "静默日志不应上界面：{已收文本}"
        );
    }
}

/// 日志文件名格式测试（不写盘）。
#[cfg(test)]
mod 文件名测试 {
    use super::*;

    #[test]
    fn 当前日志文件名_按时段命名() {
        assert_eq!(当前日志文件名(2026, 10, 21, 16), "26102116.log");
        assert_eq!(当前日志文件名(2000, 1, 2, 3), "00010203.log");
        assert_eq!(当前日志文件名(2099, 12, 31, 23), "99123123.log");
    }
}

