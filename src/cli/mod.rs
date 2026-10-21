//! 命令行分发喵 调试命令要 ZT_DEV=1 才给用

mod bench;
mod export;
mod ffmpeg;
mod grab;

use crate::collect;
use crate::engine;
use crate::log_codes as 码;
use crate::notify;
use crate::计算启动以来秒数;

use self::bench::{run_bench, run_hudbench, run_matrix};
use self::export::run_export;
use self::ffmpeg::{run_ffcheck, run_ffget, run_ffget_mui};
use self::grab::run_grab;

pub(crate) fn 退出错误(文: impl std::fmt::Display) -> ! {
    eprintln!("✗ {文}");
    std::process::exit(1);
}

pub(crate) fn 跑无头模式(args: &[String]) -> Option<eframe::Result<()>> {

    if args.iter().any(|a| a == "--collect-test") {
        let 邮 = args
            .iter()
            .skip_while(|a| *a != "--collect-test")
            .nth(1)
            .cloned()
            .unwrap_or_else(|| "test@example.com".to_string());
        let 服务 = collect::service::信息采集服务::default();
        println!("读取上报地址：{}", 服务.上报地址());
        match 服务.上报(&邮) {
            Ok(回执) => println!("✓ {}", 回执.摘要()),
            Err(错误) => println!("✗ {错误}"),
        }
        return Some(Ok(()));
    }

    if args.iter().any(|a| a == "--notify-test") {
        notify::发送系统通知(
            码::分析完成,
            "600 帧 / 1028 ms · 1.0s · 19.5× 实时（自检）",
        );
        return Some(Ok(()));
    }

    if let Some(i) = args.iter().position(|a| a == "--bench" || a == "--analyze") {
        if let Some(p) = args.get(i + 1) {

            if args.iter().any(|a| a == "--matrix") {
                return Some(run_matrix(p));
            }
            let r = run_bench(p);
            码::记日志(码::启动计时, format!("启动→run_bench返回: {:.3}s", 计算启动以来秒数()));
            return Some(r);
        }
        码::记日志(码::用法提示, "--bench <视频路径> [--matrix] [--skip N] [--rule 0|1] [--k N] [--dhw N] [--chw N] [--pool N] [--cthreads N]");
        std::process::exit(2);
    }

    if let Some(i) = args.iter().position(|a| a == "--grab") {
        let p = args.get(i + 1);
        let f: usize = args.get(i + 2).and_then(|s| s.parse().ok()).unwrap_or(0);
        if let Some(p) = p {
            return Some(run_grab(p, f));
        }
        码::记日志(码::用法提示, "--grab <视频路径> <帧号>");
        std::process::exit(2);
    }

    if args.iter().any(|a| a == "--ffcheck") {
        return Some(run_ffcheck());
    }

    if let Some(i) = args.iter().position(|a| a == "--hudbench") {
        let p = args.get(i + 1);
        if let Some(p) = p {
            return Some(run_hudbench(p));
        }
        码::记日志(码::用法提示, "--hudbench <视频路径> [--帧数 N]");
        std::process::exit(2);
    }

    if args.iter().any(|a| a == "--hw") {
        engine::hw::打印方案();
        return Some(Ok(()));
    }

    if let Some(i) = args.iter().position(|a| a == "--export") {
        let Some(p) = args.get(i + 1) else {
            码::记日志(码::用法提示, "--export <视频> [选项]");
            std::process::exit(2);
        };
        let 后 = &args[i + 2..];
        let 数值 = |键: &str, 缺: usize| -> usize {
            后.iter()
                .position(|a| a == 键)
                .and_then(|j| 后.get(j + 1))
                .and_then(|s| s.parse().ok())
                .unwrap_or(缺)
        };
        let r = run_export(
            p,
            后.windows(2)
                .find(|w| w[0] == "--out")
                .map(|w| w[1].clone())
                .unwrap_or_else(|| "导出测试.mp4".to_owned()),
            数值("--codec", 0),
            数值("--format", 0),
            数值("--dhw", 0),
            数值("--chw", 0),
            数值("--cthreads", engine::hw::默认线程()),
            数值("--container", 0),
            !后.iter().any(|a| a == "--no-audio"),

            后.iter().any(|a| a == "--audio-full"),

            数值("--audio-format", 0),

            后.iter()
                .any(|a| a == "--lossless" || a == "--no-copy")
                .then_some(1usize)
                .unwrap_or(0),

            数值("--sr", 0),
            数值("--interp", 0),

            数值("--cpu-seg", 2),
            后.iter()
                .position(|a| a == "--fps")
                .and_then(|j| 后.get(j + 1))
                .and_then(|s| s.parse::<f32>().ok())
                .unwrap_or(30.0),
        );
        return Some(r);
    }

    if args.iter().any(|a| a == "--ffget") {
        return Some(run_ffget());
    }

    if args.iter().any(|a| a == "--ffget-mui") {
        return Some(run_ffget_mui());
    }

    None
}
