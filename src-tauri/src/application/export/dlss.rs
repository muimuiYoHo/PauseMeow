//! DLSS 视频链喵

use super::*;
use crate::domain::analysis::Shared;
use crate::domain::log_codes as 日志;
use std::path::Path;
use std::sync::{Arc, Mutex};

#[allow(clippy::too_many_arguments)]
pub(super) fn dlss_视频遍(
    共享状态: &Arc<Mutex<Shared>>,
    ffmpeg: &str,
    参: &选项,
    目录: &Path,
    源: &crate::domain::decode::源视频,
    暂: &str,
    无声: &Path,
    编名: &str,
) -> Result<usize, String> {
    use std::io::{BufRead, BufReader};
    use std::process::{Command, Stdio};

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

    let 插帧倍 = 参.插帧().取倍数();
    let 帧生成级数 = (插帧倍 / 2) as usize;
    let 输出fps = 参.fps * 插帧倍 as f32;

    let 超分dlaa = matches!(参.超分(), 超分倍数::DLAA);
    let 帧生成工具 = crate::infrastructure::dlss::确保帧生成工具()?;
    if 插帧倍 >= 2 && crate::infrastructure::dlss::确保帧生成引擎(crate::infrastructure::dlss::帧生成引擎名)? {
        日志::记("Info-Export-006", "");
    }
    let (超分工具, 超分参, 超分标签): (std::path::PathBuf, Vec<String>, &'static str) = if 超分dlaa {
        if crate::infrastructure::dlss::确保帧生成引擎(crate::infrastructure::dlss::DLAA引擎名)? {
            日志::记("Info-Export-007", "");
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
        if crate::infrastructure::dlss::确保引擎()? {
            日志::记("Info-Core-015", "");
        }
        (
            crate::infrastructure::dlss::确保工具()?,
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
    let 核心 = crate::infrastructure::dlss::系统核心路径()
        .ok_or_else(|| crate::domain::log_text::导出失败_引擎缺失.to_owned())?;

    let 脚本 = 目录.join(format!("{暂}.zfdlss.txt"));
    写滤镜脚本(&脚本, &参.区间, 参.fps, false, 0, false)
        .map_err(|e| format!("写滤镜脚本失败：{e}"))?;

    let 出口 = "[outv]";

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

            "pipe:1",
        ])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    let mut 超分 = Command::new(&超分工具);
    超分
        .args(&超分参)
        .env("NGX_CORE_PATH", &核心)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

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

    fn 连接管道(
        mut a: std::process::ChildStdout,
        mut b: std::process::ChildStdin,
    ) -> std::thread::JoinHandle<()> {
        std::thread::spawn(move || {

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

        })
    }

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
                            g.stage = crate::domain::log_text::阶段_AI超分(n, 期望);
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

    let 实产 = 实产帧.load(std::sync::atomic::Ordering::Relaxed);
    if 期望帧 > 0 && 实产 < 期望帧 * 9 / 10 {
        return Err(format!(
            "AI 超分帧数异常：期望约 {期望帧} 帧、实际 {实产} 帧（引擎可能失败）"
        ));
    }
    Ok(实产.max(期望帧))
}
