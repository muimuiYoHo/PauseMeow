//! 日志落盘喵 本模块只管写 不拼业务文案

use crate::domain::log_codes as 日志;

use std::io::Write;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

const 未分类信息码: &str = "???-???-???";

const 日志扩展名: &str = "log";

static 日志目录: OnceLock<PathBuf> = OnceLock::new();

static 显示端: Mutex<Option<Arc<dyn Fn(&str) + Send + Sync>>> = Mutex::new(None);

static 已写过会话横幅: AtomicBool = AtomicBool::new(false);

static 已提示未初始化: AtomicBool = AtomicBool::new(false);

static 当前日志文件: Mutex<Option<(String, std::fs::File)>> = Mutex::new(None);

pub fn 初始化日志目录(日志目录路径: PathBuf) {
    let _ = 日志目录.set(日志目录路径);
}

pub fn 安装日志显示端(显示回调: impl Fn(&str) + Send + Sync + 'static) {
    if let Ok(mut 槽位) = 显示端.lock() {
        *槽位 = Some(Arc::new(显示回调));
    }
}

pub fn 记日志(信息码: &str, 日志文本: impl Into<String>) {
    let 日志文本: String = 日志文本.into();
    写出日志(信息码, &日志文本, true);
}

pub fn 静默记日志(信息码: &str, 日志文本: impl Into<String>) {
    let 日志文本: String = 日志文本.into();
    写出日志(信息码, &日志文本, false);
}

#[macro_export]
macro_rules! 日志 {
    ($信息码:expr, $($格式与参数:tt)+) => {
        $crate::infrastructure::log::记日志($信息码, format!($($格式与参数)+))
    };
}

#[macro_export]
macro_rules! 静默日志 {
    ($信息码:expr, $($格式与参数:tt)+) => {
        $crate::infrastructure::log::静默记日志($信息码, format!($($格式与参数)+))
    };
}

fn 写出日志(信息码: &str, 日志文本: &str, 显示: bool) {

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

fn 当前日志文件名(年: u16, 月: u16, 日: u16, 时: u16) -> String {
    format!("{:02}{:02}{:02}{:02}.{日志扩展名}", 年 % 100, 月, 日, 时)
}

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
            .append(true)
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

        let _ = 文件.write_all(format!("{日志行}\n").as_bytes());
    }
}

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

fn 推送显示端(显示文本: &str) {
    let 回调 = match 显示端.lock() {
        Ok(守卫) => 守卫.clone(),
        Err(中毒锁) => 中毒锁.into_inner().clone(),
    };
    if let Some(回调) = 回调 {
        回调(显示文本);
    }
}

fn 写入会话横幅() {
    if 已写过会话横幅.swap(true, Ordering::Relaxed) {
        return;
    }
    let (年, 月, 日, 时, 分, 秒) = 时间::读取本地时间();
    let 日志行 = format!(
        "[{年:02}-{月:02}-{日:02} {时:02}:{分:02}:{秒:02}][{}] —— 会话开始（pid {}）——",
        "Info-Core-001",
        std::process::id()
    );
    追加落盘(&日志行, &当前日志文件名(年, 月, 日, 时));
}

/// 安装崩溃钩子喵 panic 先落日志再写临时文件（原 main.rs 的崩溃钩子迁移）。
///
/// egui 期的 rfd 弹窗随 egui 冻结一并移除；T0-03 起由壳层决定要不要再提示用户。
pub fn 安装崩溃钩子() {
    std::panic::set_hook(Box::new(|info| {
        let mut msg = format!("[panic] {info}
");
        if let Some(loc) = info.location() {
            msg += &format!("  位置: {}:{}:{}
", loc.file(), loc.line(), loc.column());
        }
        msg += "--- backtrace ---
";
        msg += &std::backtrace::Backtrace::force_capture().to_string();
        日志::记("Error-Core-003", format!("{msg}"));

        let 路径 = std::env::temp_dir().join("pause-meow-panic.log");
        let _ = std::fs::write(&路径, &msg);
    }));
}

pub mod 时间 {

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

#[cfg(test)]
mod tests {
    use super::*;

    fn 准备测试日志目录() -> &'static PathBuf {
        static 测试目录: OnceLock<PathBuf> = OnceLock::new();
        测试目录.get_or_init(|| {
            let 路径 = std::env::temp_dir().join(format!(
                "pause-meow-日志测试-{}",
                std::process::id()
            ));
            let _ = std::fs::create_dir_all(&路径);
            初始化日志目录(路径.clone());
            路径
        })
    }

    fn 读取当前小时日志(目录: &PathBuf) -> String {
        let (年, 月, 日, 时, _, _) = 时间::读取本地时间();
        std::fs::read_to_string(目录.join(当前日志文件名(年, 月, 日, 时))).unwrap_or_default()
    }

    #[test]
    fn 落盘_带码与未分类都追加() {
        let 目录 = 准备测试日志目录();
        记日志("Info-Data-001", "测试_落盘_带码");
        记日志("", "测试_落盘_未分类");
        let 内容 = 读取当前小时日志(目录);
        assert!(内容.contains("[Info-Data-001] 测试_落盘_带码"), "带码行没落盘：{内容}");
        assert!(
            内容.contains("[???-???-???] 测试_落盘_未分类"),
            "未分类行应补占位码：{内容}"
        );
    }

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
        静默记日志("Info-Core-007", "测试_静默不上界面");
        记日志("Info-UI-007", "测试_显示上界面");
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
