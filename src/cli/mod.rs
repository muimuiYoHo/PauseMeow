//! 命令行（无头模式）分发。
//!
//! main 只做：日志/崩溃钩子启动、启动快照、cli::跑无头模式(&args)，
//! 返回 None 才继续开 GUI。这样加一个新开关 = 这里加一段 + 一个 worker，
//! 不用改 main 的主干。
//!
//! 约定：无头模式不依赖 egui 状态；退出码语义：
//! * std::process::exit(2) = 用法错误（缺参数）
//! * 返回 Ok(()) = 正常完成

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

/// 无头模式致命错误：打印 + 退出码 1（不 panic，输出干净）。
pub(crate) fn 退出错误(文: impl std::fmt::Display) -> ! {
    eprintln!("✗ {文}");
    std::process::exit(1);
}

/// 尝试无头模式：处理了返回 Some(结果)，否则 None（继续 GUI）。
pub(crate) fn 跑无头模式(args: &[String]) -> Option<eframe::Result<()>> {
    // `--collect-test [邮箱]`：信息采集上报自检（真发一次 HTTP，打印服务端回复）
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

    // `--notify-test`：系统通知自检（真弹一条，走完整的"共用信息码"链路）
    if args.iter().any(|a| a == "--notify-test") {
        notify::发送系统通知(
            码::分析完成,
            "600 帧 / 1028 ms · 1.0s · 19.5× 实时（自检）",
        );
        return Some(Ok(()));
    }

    if let Some(i) = args.iter().position(|a| a == "--bench" || a == "--analyze") {
        if let Some(p) = args.get(i + 1) {
            // `--matrix` = 把「跳帧判据 × 窗口 × 抽样步长」整张表跑完，
            // 拿逐帧全算当基准，量出「省了多少时间 / 少删了哪些帧」。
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

    // 无头取帧：验证「时间轴指针 → 预览」这条链路（不受 GUI 影响）
    if let Some(i) = args.iter().position(|a| a == "--grab") {
        let p = args.get(i + 1);
        let f: usize = args.get(i + 2).and_then(|s| s.parse().ok()).unwrap_or(0);
        if let Some(p) = p {
            return Some(run_grab(p, f));
        }
        码::记日志(码::用法提示, "--grab <视频路径> <帧号>");
        std::process::exit(2);
    }

    // 无头核查 ffmpeg（含候选逐条结论）—— 验证「能力核查」这条链路
    if args.iter().any(|a| a == "--ffcheck") {
        return Some(run_ffcheck());
    }

    // 并行探针：量第 2 遍那笔定点匹配（NCC）的**并行加速比**。
    // ⚠️ 结论已经写进 README：NCC 本身能并行到 5.56×（16 线程），但**端到端没用** ——
    //    本机分析已 CPU 饱和，真正的工作池实现过、量过，逐项平局后**已删除**。
    //    这个探针留着是为了以后换机器/换素材时能重跑一遍。
    if let Some(i) = args.iter().position(|a| a == "--hudbench") {
        let p = args.get(i + 1);
        if let Some(p) = p {
            return Some(run_hudbench(p));
        }
        码::记日志(码::用法提示, "--hudbench <视频路径> [--帧数 N]");
        std::process::exit(2);
    }

    // 无头打印本机硬件（CPU/GPU 型号）—— 验证注册表读取这条链路。
    // 不起图形界面，所以可以在没有显示器/远程桌面里跑。
    if args.iter().any(|a| a == "--hw") {
        engine::hw::打印方案();
        return Some(Ok(()));
    }

    // 无头导出：跑完整判据 → 直接调engine::export → 打印结果。
    // GUI 里的导出按钮不好自动点，而导出是**最容易出错的一段**
    // （滤镜图拼接 / 音频分支 / 参数拼装），所以必须有一条无头通路。
    //
    //   --export <视频> [--out名] [--codec N] [--format N] [--dhw N] [--chw N] [--pool N] [--cthreads N]
    //          [--seg N] [--gpu-seg N] [--gpu-seg-idx K] [--skip N] [--noskip] [--skiplf]
    //          （GPU 混合：`--gpu-seg 1 --seg 4 --cthreads 32` + `ZT_FFMPEG_MUI` → 分析提速近 2×）
    //          [--container N] [--no-audio] [--lossless] [--fps N] [--sr N] [--interp N] [--cpu-seg N]
    //          （`--lossless` = 视觉无损档；默认 = 关键帧直通。旧旗标 `--no-copy` 等价于 --lossless）
    //          （`--codec 3` = DLSS 档；`--sr 0|1|2|3` = 超分 DLAA/×2/×4/×8；`--interp 0|1|2` = 帧生成 1×/2×/4×）
    //          （`--codec` = 导出硬件档：0=CPU 1=GPU 2=CUDA〔硬解+硬编〕3=DLSS〔未接入，会拒绝〕）
    //
    // ⚠️ 原来的 `--preset` / `--quality` 两个开关**已删除**：
    //    视频参数不再有可调档位 —— 编码一律无损（「编码效率选择」两档都零损失）。
    //    这两个参数现在传了也无效（不再解析），保留删除痕迹是为了让人知道
    //    「不是忘了实现」，而是产品决策上砍掉了。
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
            // `--audio-full`：音频完整导出（源音频不剪，整条导出为独立音频文件）
            后.iter().any(|a| a == "--audio-full"),
            // `--audio-format N`：完整导出格式（0=跟随原格式 1=FLAC 2=WAV 3=MP3 4=AAC）
            数值("--audio-format", 0),
            // 编码效率：默认 0 = 关键帧直通（吸附内建，直通失败自动转视觉无损）；
            // `--lossless`（或其前身 `--no-copy`）→ 1 = 视觉无损（不直通、切点帧精确）。
            后.iter()
                .any(|a| a == "--lossless" || a == "--no-copy")
                .then_some(1usize)
                .unwrap_or(0),
            // DLSS 链（`--codec 3` 时生效）：
            // `--sr 0|1|2` = 超分倍数 ×2/×4/×8（默认 0）；`--interp 0|1|2` = 插帧 关/60/120（默认 0）
            数值("--sr", 0),
            数值("--interp", 0),
            // `--cpu-seg N`：CPU 档并行分段数 1~4（默认 2；仅 CPU 编码路径生效）
            数值("--cpu-seg", 2),
            后.iter()
                .position(|a| a == "--fps")
                .and_then(|j| 后.get(j + 1))
                .and_then(|s| s.parse::<f32>().ok())
                .unwrap_or(30.0),
        );
        return Some(r);
    }

    // 无头下载定制 ffmpeg 到「喵干活的依赖」—— 验证「下载 + 校验 + 解压」这条链路
    if args.iter().any(|a| a == "--ffget") {
        return Some(run_ffget());
    }
    // 无头下载 ffmpeg_mui（分片+断点续传，直链兜底）
    if args.iter().any(|a| a == "--ffget-mui") {
        return Some(run_ffget_mui());
    }

    None
}
