//! 导出音频喵 能复制就复制 装不下才重编

use super::*;
use crate::domain::analysis::Shared;
use crate::domain::log_codes as 日志;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

pub(super) const 音频中间容器: &str = "mka";

pub fn 有音频(ffmpeg: &str, 视频: &str) -> bool {
    Command::new(ffmpeg)
        .args(["-hide_banner", "-loglevel", "error", "-nostdin"])
        .args([

            "-i", 视频, "-map", "0:a", "-frames:a", "1", "-c:a", "copy", "-f", "null", "-",
        ])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

pub(super) fn 音频复制流剪接(
    共享状态: &Arc<Mutex<Shared>>,
    ffmpeg: &str,
    参: &选项,
    目录: &Path,
    暂: &str,
) -> Result<PathBuf, String> {
    let 共 = 参.区间.len();
    let mut 片段: Vec<PathBuf> = Vec::with_capacity(共);
    for (i, (s, e)) in 参.区间.iter().enumerate() {
        if let Ok(mut g) = 共享状态.lock() {
            g.stage = crate::domain::log_text::阶段_导出剪音频(i + 1, 共);
        }
        let 时长 = (*e - *s) as f64 / 参.fps as f64;
        if 时长 <= 0.0 {
            continue;
        }
        let 起 = *s as f64 / 参.fps as f64;

        let 预跑 = 起.min(10.0);
        let 输入起 = 起 - 预跑;
        let p = 目录.join(format!("{暂}.zca{i:04}.{音频中间容器}"));
        let mut a: Vec<String> = Vec::new();

        if 输入起 > 1e-9 {
            a.push("-ss".into());
            a.push(format!("{输入起:.6}"));
        }
        a.push("-i".into());
        a.push(参.视频.clone());
        if 预跑 > 1e-9 {

            a.push("-ss".into());
            a.push(format!("{预跑:.6}"));
        }
        a.extend([
            "-t".into(),
            format!("{时长:.6}"),
            "-vn".into(),
            "-map".into(),
            "0:a".into(),
            "-c:a".into(),
            "copy".into(),
            p.to_string_lossy().into_owned(),
        ]);
        运行命令(ffmpeg, &a, 共享状态, 1)?;
        片段.push(p);
    }
    if 片段.is_empty() {
        return Err("没有可剪的音频区间".into());
    }

    let 期望时长: f64 = 参.区间.iter().map(|(s, e)| (*e - *s) as f64 / 参.fps as f64).sum();

    if 片段.len() == 1 {
        let 单 = 片段.remove(0);
        核对时长(ffmpeg, &单, 期望时长)?;
        return Ok(单);
    }

    let mut 行 = String::new();
    for p in &片段 {
        行.push_str(&format!(
            "file '{}'\n",
            p.to_string_lossy().replace('\'', "'\\''")
        ));
    }
    let 列表 = 目录.join(format!("{暂}.zcal.txt"));
    std::fs::write(&列表, 行).map_err(|e| format!("写音频列表失败：{e}"))?;
    let 全 = 目录.join(format!("{暂}.zca.{音频中间容器}"));
    let r = 运行命令(
        ffmpeg,
        &[
            "-f".into(),
            "concat".into(),
            "-safe".into(),
            "0".into(),
            "-i".into(),
            列表.to_string_lossy().into_owned(),
            "-c".into(),
            "copy".into(),
            全.to_string_lossy().into_owned(),
        ],
        共享状态,
        1,
    );
    let _ = std::fs::remove_file(&列表);
    for p in &片段 {
        let _ = std::fs::remove_file(p);
    }
    r?;
    核对时长(ffmpeg, &全, 期望时长)?;
    Ok(全)
}

pub(super) fn 容器时长秒(ffmpeg: &str, p: &Path) -> Option<f64> {
    let out = Command::new(ffmpeg)
        .args(["-hide_banner", "-nostdin", "-i"])
        .arg(p)
        .output()
        .ok()?;
    let s = String::from_utf8_lossy(&out.stderr);
    let i = s.find("Duration:")?;
    let 时刻 = s[i + "Duration:".len()..].split(',').next()?.trim();
    let v: Vec<f64> = 时刻
        .split(':')
        .filter_map(|x| x.trim().parse().ok())
        .collect();
    if v.len() != 3 {
        return None;
    }
    Some(v[0] * 3600.0 + v[1] * 60.0 + v[2])
}

pub(super) fn 核对时长(ffmpeg: &str, p: &Path, 期望: f64) -> Result<(), String> {
    let Some(实) = 容器时长秒(ffmpeg, p) else {
        return Ok(());
    };
    if (实 - 期望).abs() > 0.5 {
        return Err(format!(
            "复制流剪接后音频 {实:.2}s，与保留区间应有的 {期望:.2}s 差 {:.2}s（>0.5s）",
            实 - 期望
        ));
    }
    Ok(())
}

pub(super) fn 剪音频_重编(
    共享状态: &Arc<Mutex<Shared>>,
    ffmpeg: &str,
    参: &选项,
    目录: &Path,
    暂: &str,
) -> Result<PathBuf, String> {
    let 脚本 = 目录.join(format!("{暂}.zaud.txt"));

    写滤镜脚本_只音频(&脚本, &参.区间, 参.fps, 0)
        .map_err(|e| format!("写音频脚本失败：{e}"))?;
    let 音频 = 目录.join(format!("{暂}.zaud.m4a"));
    let r = 运行命令(
        ffmpeg,
        &[
            "-i".into(),
            参.视频.clone(),

            "-/filter_complex".into(),
            脚本.to_string_lossy().into_owned(),
            "-map".into(),
            "[outa]".into(),
            "-c:a".into(),
            "aac".into(),
            "-b:a".into(),
            "192k".into(),
            音频.to_string_lossy().into_owned(),
        ],
        共享状态,
        1,
    );
    let _ = std::fs::remove_file(&脚本);
    r?;
    Ok(音频)
}

pub(super) fn 剪切音频(
    共享状态: &Arc<Mutex<Shared>>,
    ffmpeg: &str,
    参: &选项,
    目录: &Path,
    暂: &str,
) -> Result<(PathBuf, bool), String> {
    match 音频复制流剪接(共享状态, ffmpeg, 参, 目录, 暂) {
        Ok(p) => {
            日志::记("Info-Export-009", crate::domain::log_text::日志_音频复制流);
            Ok((p, true))
        }
        Err(e) => {
            日志::记("Warn-Export-004", crate::domain::log_text::拼装日志_音频复制流回退(e));

            for i in 0..参.区间.len() {
                let _ = std::fs::remove_file(目录.join(format!("{暂}.zca{i:04}.{音频中间容器}")));
            }
            let _ = std::fs::remove_file(目录.join(format!("{暂}.zca.{音频中间容器}")));
            剪音频_重编(共享状态, ffmpeg, 参, 目录, 暂).map(|p| (p, false))
        }
    }
}

pub(super) fn 混流封装(
    共享状态: &Arc<Mutex<Shared>>,
    ffmpeg: &str,
    参: &选项,
    视频: &Path,
    音频: Option<&Path>,
) -> Result<(), String> {
    let 目标mp4 = 参.容器().扩展名 == "mp4";
    let 要hvc1 = 目标mp4
        && crate::domain::decode::probe_source_video(ffmpeg, &视频.to_string_lossy())
            .编码
            .as_deref()
            == Some("hevc");

    let Some(音) = 音频 else {
        if 视频 == 参.输出 {
            return Ok(());
        }
        if 视频.extension() == 参.输出.extension() {

            if std::fs::rename(视频, &参.输出).is_err() {
                std::fs::copy(视频, &参.输出).map_err(|e| format!("搬运视频失败：{e}"))?;
            }
            return Ok(());
        }

        let mut a: Vec<String> = vec![
            "-i".into(),
            视频.to_string_lossy().into_owned(),
            "-c".into(),
            "copy".into(),
        ];
        a.extend(参.容器().附加.iter().map(|s| s.to_string()));
        if 要hvc1 {
            a.extend(["-tag:v", "hvc1"].map(String::from));
        }
        a.push(参.输出.to_string_lossy().into_owned());
        return 运行命令(ffmpeg, &a, 共享状态, 1);
    };
    if let Ok(mut g) = 共享状态.lock() {
        g.stage = crate::domain::log_text::阶段_导出混流.into();
    }
    let mut a: Vec<String> = vec![
        "-i".into(),
        视频.to_string_lossy().into_owned(),
        "-i".into(),
        音.to_string_lossy().into_owned(),
        "-map".into(),
        "0:v:0".into(),
        "-map".into(),

        "1:a".into(),

        "-c".into(),
        "copy".into(),
    ];
    a.extend(参.容器().附加.iter().map(|s| s.to_string()));
    if 要hvc1 {
        a.extend(["-tag:v", "hvc1"].map(String::from));
    }
    a.push(参.输出.to_string_lossy().into_owned());
    运行命令(ffmpeg, &a, 共享状态, 1)
}

pub fn 导出完整音频(共享状态: &Arc<Mutex<Shared>>, ffmpeg: &str, 参: &选项) -> Result<PathBuf, String> {
    let 档 = 音频格式表
        .get(参.音频导出格式)
        .unwrap_or(&音频格式表[0]);

    if let Some(编) = 档.编码 {

        let 引擎 = 寻找引擎(ffmpeg, |f| 判断编码器是否可用(f, 编)).ok_or_else(|| {
            format!("所有可用 ffmpeg 都没有「{}」编码器", 档.名称)
        })?;
        let 目标 = 参.输出.with_extension(档.扩展);
        转码音轨(共享状态, &引擎, 参, 编, &目标)?;
        return Ok(目标);
    }

    let 源编 = crate::domain::decode::probe_source_audio(ffmpeg, &参.视频);
    let (扩展, 可复制) = match 源编.as_deref() {
        Some("aac") | Some("alac") => ("m4a", true),
        Some("mp3") => ("mp3", true),
        Some("flac") => ("flac", true),
        Some(c) if c.starts_with("pcm") => ("wav", true),
        _ => ("flac", false),
    };
    let 目标 = 参.输出.with_extension(扩展);

    if 可复制 {

        match 复制音轨(共享状态, ffmpeg, 参, &目标) {
            Ok(()) => {
                日志::记("Info-Export-009", crate::domain::log_text::拼装日志_完整音频复制(源编.as_deref().unwrap_or("?")));
                return Ok(目标);
            }
            Err(e) => {
                日志::记("Warn-Export-004", crate::domain::log_text::拼装日志_完整音频复制回退(e));
            }
        }
    } else if let Some(c) = &源编 {
        日志::记("Info-Export-009", crate::domain::log_text::拼装日志_完整音频转flac(c));
    }

    let 目标 = 参.输出.with_extension("flac");
    let 引擎 = 寻找引擎(ffmpeg, |f| 判断编码器是否可用(f, "flac"))
        .ok_or_else(|| "所有可用 ffmpeg 都没有 FLAC 编码器".to_string())?;
    转码音轨(共享状态, &引擎, 参, "flac", &目标)?;
    Ok(目标)
}

pub(super) fn 复制音轨(
    共享状态: &Arc<Mutex<Shared>>,
    ffmpeg: &str,
    参: &选项,
    目标: &Path,
) -> Result<(), String> {
    if let Ok(mut g) = 共享状态.lock() {
        g.stage = crate::domain::log_text::阶段_导出完整音频.into();
    }
    运行命令(
        ffmpeg,
        &[
            "-i".into(),
            参.视频.clone(),
            "-map".into(),
            "0:a:0".into(),
            "-c:a".into(),
            "copy".into(),
            目标.to_string_lossy().into_owned(),
        ],
        共享状态,
        1,
    )
}

pub(super) fn 转码音轨(
    共享状态: &Arc<Mutex<Shared>>,
    ffmpeg: &str,
    参: &选项,
    编: &str,
    目标: &Path,
) -> Result<(), String> {
    if let Ok(mut g) = 共享状态.lock() {
        g.stage = crate::domain::log_text::阶段_导出完整音频.into();
    }
    let mut a: Vec<String> = vec![
        "-i".into(),
        参.视频.clone(),
        "-map".into(),
        "0:a:0".into(),
        "-c:a".into(),
        编.to_owned(),
    ];

    match 编 {
        "libmp3lame" | "mp3" => a.extend(["-q:a", "2"].map(String::from)),
        "aac" => a.extend(["-b:a", "192k"].map(String::from)),
        _ => {}
    }
    a.push(目标.to_string_lossy().into_owned());
    运行命令(ffmpeg, &a, 共享状态, 1)
}

pub(super) fn 收尾完整音频(
    共享状态: &Arc<Mutex<Shared>>,
    ffmpeg: &str,
    参: &选项,
    源有音频: bool,
) -> Option<PathBuf> {
    if !(参.要音频 && 参.音频完整导出 && 源有音频) {
        return None;
    }
    match 导出完整音频(共享状态, ffmpeg, 参) {
        Ok(p) => {
            日志::记("Info-Export-009", crate::domain::log_text::拼装日志_完整音频已导出(&p.to_string_lossy()));
            Some(p)
        }
        Err(e) => {
            日志::记("Warn-Export-004", crate::domain::log_text::拼装日志_完整音频失败(e));
            None
        }
    }
}
