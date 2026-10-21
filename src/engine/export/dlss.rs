//! DLSS 链的视频遍（超分/帧生成，从 export.rs 拆出）。

use super::*;
use crate::engine::Shared;
use crate::log_codes as 码;
use std::path::Path;
use std::sync::{Arc, Mutex};

/// DLSS 超分链的「视频遍」：**解码 →〔插帧〕→ 超分 → 编码**，产出「无声」中间视频。
/// 返回成片帧数（插帧后口径）。
///
/// # 拓扑（三进程管道）
/// ```text
/// ffmpeg(解码+剪辑+〔插帧〕) ──rgb24──▶ dlisr_upscale ──rgb24──▶ ffmpeg(无损编码)
/// ```
///
/// # 设计要点
/// * **剪辑复用现有滤镜脚本**（trim/setpts/fps/concat）——音频稍后单独走复制流，
///   与普通重编码链同构：「超分链是导出组的一个选项，不是独立小工具」。
/// * **插帧接在解码侧**（低分辨率）：光流更便宜（实测 540p 15.3fps vs 1080p
///   3.7fps），且超分对插出的帧同样生效。
/// * **超分倍数 = 引擎原生 ×2/×4/×8**（零缩放直达；用户定案 2026-10-16）。
/// * 引擎/工具从收纳目录运行 —— 借用系统组件（见 `engine::dlss`）。
/// * 进度：工具 stderr 每 ~0.5s 一行 `PROG <已处理帧数>`（解析成进度条）。
///
/// # 校验（宁慢勿错）
/// 三个进程退出码全查；超分实际帧数 < 期望 90% 视为异常（防"引擎静默失败出 0 帧"）。
#[allow(clippy::too_many_arguments)]
pub(super) fn dlss_视频遍(
    共享状态: &Arc<Mutex<Shared>>,
    ffmpeg: &str,
    参: &选项,
    目录: &Path,
    源: &crate::engine::decode::源视频,
    暂: &str,
    无声: &Path,
    编名: &str,
) -> Result<usize, String> {
    use std::io::{BufRead, BufReader};
    use std::process::{Command, Stdio};

    // ── ① 尺寸：引擎原生倍数（×2/×4/×8），零缩放直达 ──
    if 源.宽 < 16 || 源.高 < 16 {
        return Err("未能识别源视频分辨率（DLSS 超分链需要它计算输出尺寸）".into());
    }
    let 倍 = 参.超分().取倍数();
    let 出宽 = 源.宽 * 倍;
    let 出高 = 源.高 * 倍;
    if 出宽 > 8192 || 出高 > 8192 {
        return Err(format!(
            "输出分辨率 {出宽}×{出高} 超过上限 8192 —— 请降低超分倍数或改用更小的源"
        ));
    }

    // （工具/引擎就位已并入 ③.5 —— 按档位精确就位）

    // ── ③ 帧率：插帧倍数（×1/×2/×4）——帧生成由 DLSSG 工具在管道中完成 ──
    let 插帧倍 = 参.插帧().取倍数();
    let 帧生成级数 = (插帧倍 / 2) as usize; // ×2 → 1 级；×4 → 2 级（连乘）
    let 输出fps = 参.fps * 插帧倍 as f32;

    // ── ③.5 工具与引擎就位（借用系统组件；缺失则干净拒绝）──
    let 超分dlaa = matches!(参.超分(), 超分倍数::DLAA);
    let 帧生成工具 = crate::engine::dlss::确保帧生成工具()?;
    if 插帧倍 >= 2 && crate::engine::dlss::确保帧生成引擎(crate::engine::dlss::帧生成引擎名)? {
        码::记日志(码::帧生成引擎就位, "");
    }
    let (超分工具, 超分参, 超分标签): (std::path::PathBuf, Vec<String>, &'static str) = if 超分dlaa {
        if crate::engine::dlss::确保帧生成引擎(crate::engine::dlss::DLAA引擎名)? {
            码::记日志(码::DLAA引擎就位, "");
        }
        (
            帧生成工具.clone(),
            vec![
                "--pipe".into(),
                "--mode".into(),
                "dlaa".into(),
                "--wh".into(),
                源.宽.to_string(),
                源.高.to_string(),
            ],
            "DLAA",
        )
    } else {
        if crate::engine::dlss::确保引擎()? {
            码::记日志(码::超分引擎已复制, "");
        }
        (
            crate::engine::dlss::确保工具()?,
            vec![
                "-".into(),
                源.宽.to_string(),
                源.高.to_string(),
                倍.to_string(),
                "-".into(),
            ],
            "超分",
        )
    };
    let 核心 = crate::engine::dlss::系统核心路径()
        .ok_or_else(|| crate::log_text::导出失败_引擎缺失.to_owned())?;

    // ── ④ 滤镜脚本：现有剪辑链 +（可选）插帧尾 ──
    let 脚本 = 目录.join(format!("{暂}.zfdlss.txt"));
    写滤镜脚本(&脚本, &参.区间, 参.fps, false, 0, false)
        .map_err(|e| format!("写滤镜脚本失败：{e}"))?;
    // 插帧不再走 minterpolate 滤镜 —— 由 zt_dlssg 工具（DLSS 帧生成）在管道中完成。
    let 出口 = "[outv]";

    // ── ⑤ 三进程管道 ──
    let 源宽s = 源.宽.to_string();
    let 源高s = 源.高.to_string();
    let 出尺寸 = format!("{出宽}x{出高}");
    let 出帧率 = 帧率文本(输出fps);

    let mut 解码 = Command::new(ffmpeg);
    解码
        .args([
            "-y",
            "-hide_banner",
            "-loglevel",
            "error",
            "-nostats",
            "-nostdin",
            "-i",
            &参.视频,
            "-/filter_complex",
            &脚本.to_string_lossy(),
            "-map",
            出口,
            "-f",
            "rawvideo",
            "-pix_fmt",
            "rgb24",
            // ⚠️ 管道输出必须写 `pipe:1` —— **不能写裸 `-`**：ffmpeg 9.x 不再把
            //    裸 `-` 映射为 stdin/stdout（报 `Protocol not found` +
            //    `Did you mean file:fd:?`；B106 实测 v4 裸 `-` 挂、`pipe:1` 通）。
            //    `pipe:1` 在 7.1（cat/gyan）与 9.0.2（mui）上都可用。
            "pipe:1",
        ])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    // 超分引擎（DLAA → zt_dlssg 1×；其余 → dlisr 工具）：stdin/stdout 全为 rawvideo rgb24。
    // 核心（驱动组件）走 `NGX_CORE_PATH` 全路径加载 —— 不进收纳目录、零拷贝。
    let mut 超分 = Command::new(&超分工具);
    超分
        .args(&超分参)
        .env("NGX_CORE_PATH", &核心)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    // 编码：视觉无损参数（「编码效率选择」在 DLSS 下自动落为重编码语义）。
    let mut 编码 = Command::new(ffmpeg);
    编码.args([
        "-y",
        "-hide_banner",
        "-loglevel",
        "error",
        "-nostats",
        "-nostdin",
        "-f",
        "rawvideo",
        "-pix_fmt",
        "rgb24",
        "-s",
        &出尺寸,
        "-r",
        &出帧率,
        // 管道输入必须写 `pipe:0`（裸 `-` 在 ffmpeg 9.x 报 Protocol not found，
        // 见上方解码输出处的注释；B106 实测）。
        "-i",
        "pipe:0",
    ]);
    编码.args(dlss编码参数(编名, 0));
    编码
        .args(["-an", &无声.to_string_lossy()])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped());

    let mut 解码子 = 解码.spawn().map_err(|e| format!("启动解码失败：{e}"))?;
    let mut 帧生成子们: Vec<std::process::Child> = Vec::new();
    for i in 0..帧生成级数 {
        let mut c = Command::new(&帧生成工具);
        c.args(["--pipe", "--mode", "interp", "--wh", &源宽s, &源高s])
            .env("NGX_CORE_PATH", &核心)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let child = c
            .spawn()
            .map_err(|e| format!("启动帧生成引擎失败（第{}级）：{e}", i + 1))?;
        帧生成子们.push(child);
    }
    let mut 超分子 = 超分
        .spawn()
        .map_err(|e| format!("启动 AI {超分标签} 引擎失败：{e}"))?;
    let mut 编码子 = 编码.spawn().map_err(|e| format!("启动编码失败：{e}"))?;

    // 管道搬运：decode.stdout → dlisr.stdin；dlisr.stdout → enc.stdin。
    // copy 返回时 drop 写端 → 下游收到 EOF（进程链自然收尾）。
    fn 连接管道(
        mut a: std::process::ChildStdout,
        mut b: std::process::ChildStdin,
    ) -> std::thread::JoinHandle<()> {
        std::thread::spawn(move || {
            // 大缓冲拷贝（2026-10-16 效率优化）：默认 `io::copy` 是 8KB 栈缓冲，
            // 每帧 6.2MB raw 要 ~775 次读写往返——细粒度咬合会把流水线退化成乒乓。
            // 4MB 缓冲下每帧只 ~2 次往返，让上下游各自成块跑满。
            use std::io::{Read, Write};
            let mut buf = vec![0u8; 4 << 20];
            loop {
                match a.read(&mut buf) {
                    Ok(0) => break,
                    Ok(n) => {
                        if b.write_all(&buf[..n]).is_err() {
                            break;
                        }
                    }
                    Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
                    Err(_) => break,
                }
            }
            // b 在此 drop → 下游收到 EOF（进程链自然收尾）
        })
    }
    // ⚠️ 三个子进程的管道句柄必须都在（谁漏了 `.stdin/.stdout(Stdio::piped())`
    //    谁就是 None）—— 用 `ok_or_else` 干净报错，**不许 unwrap panic**
    //    （2026-10-16 踩坑：编码进程漏加 `.stdin(Stdio::piped())` → take() panic）。
    let mut 前出 = 解码子
        .stdout
        .take()
        .ok_or_else(|| "解码管道未建立".to_owned())?;
    let mut 搬运们: Vec<std::thread::JoinHandle<()>> = Vec::new();
    for child in 帧生成子们.iter_mut() {
        let 入 = child
            .stdin
            .take()
            .ok_or_else(|| "帧生成输入管道未建立".to_owned())?;
        let 出 = child
            .stdout
            .take()
            .ok_or_else(|| "帧生成输出管道未建立".to_owned())?;
        搬运们.push(连接管道(前出, 入));
        前出 = 出;
    }
    let 超分入 = 超分子
        .stdin
        .take()
        .ok_or_else(|| "超分输入管道未建立".to_owned())?;
    let 超分出 = 超分子
        .stdout
        .take()
        .ok_or_else(|| "超分输出管道未建立".to_owned())?;
    let 编码入 = 编码子
        .stdin
        .take()
        .ok_or_else(|| "编码输入管道未建立".to_owned())?;
    搬运们.push(连接管道(前出, 超分入));
    搬运们.push(连接管道(超分出, 编码入));

    // stderr 收集（防管道塞满死锁；保留尾部供报错）。
    fn 收集结果(rx: impl std::io::Read + Send + 'static) -> Arc<Mutex<String>> {
        let 存 = Arc::new(Mutex::new(String::new()));
        let 存2 = 存.clone();
        std::thread::spawn(move || {
            let r = BufReader::new(rx);
            let mut s = String::new();
            for line in r.lines().map_while(Result::ok) {
                s.push_str(&line);
                s.push('\n');
                if s.len() > 32_768 {
                    let cut = s.len() - 16_384;
                    s.drain(..cut);
                }
            }
            if let Ok(mut g) = 存2.lock() {
                *g = s;
            }
        });
        存
    }
    fn 取尾部区间(存: &Arc<Mutex<String>>) -> String {
        let g = 存.lock().unwrap_or_else(|e| e.into_inner());
        let t = g.trim();
        let n = t.chars().count();
        if n > 400 {
            t.chars().skip(n - 400).collect()
        } else {
            t.to_owned()
        }
    }

    let 解码错 = 收集结果(
        解码子
            .stderr
            .take()
            .ok_or_else(|| "解码 stderr 未建立".to_owned())?,
    );
    // 帧生成级 stderr：只防管道塞满（进度以超分级 PROG 为准）；保留尾部供报错。
    let mut 帧生成错们: Vec<Arc<Mutex<String>>> = Vec::new();
    for child in 帧生成子们.iter_mut() {
        if let Some(se) = child.stderr.take() {
            帧生成错们.push(收集结果(se));
        }
    }
    let 编码错 = 收集结果(
        编码子
            .stderr
            .take()
            .ok_or_else(|| "编码 stderr 未建立".to_owned())?,
    );

    // 超分 stderr：解析 `PROG n` → 进度条；记最后的帧数（校验用）。
    let 总输入帧: usize = 参.区间.iter().map(|(s, e)| e - s).sum();
    let 倍帧 = 输出fps / 参.fps;
    let 期望帧 = (总输入帧 as f32 * 倍帧).round() as usize;
    let 超分错 = Arc::new(Mutex::new(String::new()));
    let 实产帧 = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    {
        let 共享状态副本 = 共享状态.clone();
        let 存2 = 超分错.clone();
        let 计 = 实产帧.clone();
        let 期望 = 期望帧.max(1);
        let 引擎stderr = 超分子
            .stderr
            .take()
            .ok_or_else(|| "超分 stderr 未建立".to_owned())?;
        std::thread::spawn(move || {
            let r = BufReader::new(引擎stderr);
            let mut s = String::new();
            for line in r.lines().map_while(Result::ok) {
                if let Some(v) = line.strip_prefix("PROG ") {
                    if let Ok(n) = v.trim().parse::<usize>() {
                        计.store(n, std::sync::atomic::Ordering::Relaxed);
                        if let Ok(mut g) = 共享状态副本.lock() {
                            g.stage = crate::log_text::阶段_AI超分(n, 期望);
                            g.progress = (n as f32 / 期望 as f32).min(1.0) * 0.95;
                        }
                    }
                }
                s.push_str(&line);
                s.push('\n');
                if s.len() > 32_768 {
                    let cut = s.len() - 16_384;
                    s.drain(..cut);
                }
            }
            if let Ok(mut g) = 存2.lock() {
                *g = s;
            }
        });
    }

    // ── ⑥ 等待全链收敛 + 校验 ──
    for 搬 in 搬运们 {
        let _ = 搬.join();
    }
    let 解码状 = 解码子.wait().map_err(|e| format!("等待解码失败：{e}"))?;
    let mut 帧生成状们: Vec<std::process::ExitStatus> = Vec::new();
    for child in 帧生成子们.iter_mut() {
        帧生成状们.push(child.wait().map_err(|e| format!("等待帧生成失败：{e}"))?);
    }
    let 超分状 = 超分子.wait().map_err(|e| format!("等待超分失败：{e}"))?;
    let 编码状 = 编码子.wait().map_err(|e| format!("等待编码失败：{e}"))?;
    // 滤镜脚本是纯中间产物，**无论成败都立刻删**（不留在用户目录里）。
    let _ = std::fs::remove_file(&脚本);

    if !解码状.success() {
        return Err(format!("DLSS 链·解码失败：{}", 取尾部区间(&解码错)));
    }
    if let Some((i, _)) = 帧生成状们.iter().enumerate().find(|(_, st)| !st.success()) {
        let 详 = 帧生成错们
            .get(i)
            .map(取尾部区间)
            .unwrap_or_default();
        return Err(format!("帧生成失败（第{}级）：{}", i + 1, 详));
    }
    if !超分状.success() {
        return Err(format!("AI {超分标签} 失败：{}", 取尾部区间(&超分错)));
    }
    if !编码状.success() {
        return Err(format!("DLSS 链·编码失败：{}", 取尾部区间(&编码错)));
    }
    // 帧数自检（宁慢勿错）：引擎静默失败（出 0 帧）必须在这里拦下。
    let 实产 = 实产帧.load(std::sync::atomic::Ordering::Relaxed);
    if 期望帧 > 0 && 实产 < 期望帧 * 9 / 10 {
        return Err(format!(
            "AI 超分帧数异常：期望约 {期望帧} 帧、实际 {实产} 帧（引擎可能失败）"
        ));
    }
    Ok(实产.max(期望帧))
}
