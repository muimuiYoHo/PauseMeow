//! 直通和滤镜能力探测喵

use super::*;
use crate::domain::analysis::Shared;
use crate::domain::log_codes as 日志;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

pub(super) fn 判断编码器是否可用(ffmpeg: &str, 名: &str) -> bool {
    static 记: std::sync::OnceLock<Mutex<std::collections::HashSet<String>>> =
        std::sync::OnceLock::new();
    let 缓存 = 记.get_or_init(|| Mutex::new(std::collections::HashSet::new()));

    let 键 = format!("{ffmpeg}|{名}");
    if let Ok(g) = 缓存.lock() {
        if g.contains(&键) {
            return true;
        }
    }
    let out = Command::new(ffmpeg)
        .args(["-hide_banner", "-loglevel", "error", "-nostdin", "-encoders"])
        .output();
    let 有 = match out {
        Ok(o) => {
            let s = String::from_utf8_lossy(&o.stdout);

            s.lines().any(|l| {
                let l = l.trim();
                l.len() > 7 && (l.starts_with('V') || l.starts_with('A')) && {
                    let mut it = l.split_whitespace();
                    it.next();
                    it.next() == Some(名)
                }
            })
        }
        Err(_) => false,
    };
    if 有 {
        if let Ok(mut g) = 缓存.lock() {
            g.insert(键);
        }
    }
    有
}

pub(super) fn 选编码器(ffmpeg: &str, 期望名: &'static str) -> (String, &'static str) {
    let 链: Vec<&'static str> = std::iter::once(期望名)
        .chain(取回退链(期望名).iter().copied())
        .collect();
    if let Some(n) = 链.iter().copied().find(|n| 判断编码器是否可用(ffmpeg, n)) {
        return (ffmpeg.to_string(), n);
    }

    for c in crate::infrastructure::ffmpeg_setup::收集候选("") {
        if c == "ffmpeg" || c == ffmpeg || !std::path::Path::new(&c).exists() {
            continue;
        }
        if let Some(n) = 链.iter().copied().find(|n| 判断编码器是否可用(&c, n)) {
            日志::记("Warn-Export-005", format!("所选编码器（{期望名}）当前引擎没有 —— 已切换引擎：{c}"));
            return (c, n);
        }
    }
    (ffmpeg.to_string(), "libx264")
}

pub(super) fn 有导出滤镜能力(ffmpeg: &str) -> bool {
    static 记: std::sync::OnceLock<Mutex<std::collections::HashMap<String, bool>>> =
        std::sync::OnceLock::new();
    let 缓存 = 记.get_or_init(|| Mutex::new(std::collections::HashMap::new()));
    if let Ok(g) = 缓存.lock() {
        if let Some(v) = g.get(ffmpeg) {
            return *v;
        }
    }

    let 清单 = match Command::new(ffmpeg)
        .args(["-hide_banner", "-loglevel", "error", "-nostdin", "-filters"])
        .output()
    {
        Ok(o) => String::from_utf8_lossy(&o.stdout).into_owned(),
        Err(_) => String::new(),
    };
    let 有词 = |目标: &str| {
        清单.lines().any(|l| {
            let mut it = l.split_whitespace();
            it.next();
            it.next() == Some(目标)
        })
    };
    let 有 = ["setpts", "fps", "trim", "concat", "atrim"]
        .iter()
        .all(|f| 有词(f));
    if let Ok(mut g) = 缓存.lock() {
        g.insert(ffmpeg.to_owned(), 有);
    }
    有
}

pub(super) fn 有直通能力(ffmpeg: &str) -> bool {
    static 记: std::sync::OnceLock<Mutex<std::collections::HashMap<String, bool>>> =
        std::sync::OnceLock::new();
    let 缓存 = 记.get_or_init(|| Mutex::new(std::collections::HashMap::new()));
    if let Ok(g) = 缓存.lock() {
        if let Some(v) = g.get(ffmpeg) {
            return *v;
        }
    }

    let 查 = |参数: &str, 目标: &str| -> bool {
        match Command::new(ffmpeg)
            .args(["-hide_banner", "-loglevel", "error", "-nostdin", 参数])
            .output()
        {
            Ok(o) => String::from_utf8_lossy(&o.stdout).lines().any(|l| {
                let mut it = l.split_whitespace();
                it.next();
                it.next() == Some(目标)
            }),
            Err(_) => false,
        }
    };
    let 有 = 查("-filters", "showinfo") && 查("-demuxers", "concat");
    if let Ok(mut g) = 缓存.lock() {
        g.insert(ffmpeg.to_owned(), 有);
    }
    有
}

pub(super) fn 寻找引擎<F: Fn(&str) -> bool>(ffmpeg: &str, 会: F) -> Option<String> {
    if 会(ffmpeg) {
        return Some(ffmpeg.to_string());
    }
    for c in crate::infrastructure::ffmpeg_setup::收集候选("") {
        if c == "ffmpeg" || c == ffmpeg || !std::path::Path::new(&c).exists() {
            continue;
        }
        if 会(&c) {
            return Some(c);
        }
    }
    None
}

pub(super) fn 直通引擎(ffmpeg: &str) -> Option<String> {
    寻找引擎(ffmpeg, 有直通能力)
}

pub(super) fn 直通导出(
    共享状态: &Arc<Mutex<Shared>>,
    ffmpeg: &str,
    参: &选项,
    目录: &Path,
    源有音频: bool,
    键: &[f32],
) -> Result<String, String> {
    let 暂 = 生成暂存名(&参.输出);

    let mut 片段: Vec<PathBuf> = Vec::new();
    for (i, (s, e)) in 参.区间.iter().enumerate() {
        if let Ok(mut g) = 共享状态.lock() {
            g.stage = crate::domain::log_text::阶段_导出抽片段(i + 1, 参.区间.len());
            g.progress = i as f32 / 参.区间.len() as f32 * 0.5;
        }
        let p = 目录.join(format!("{}.zcp{:04}.mkv", 暂, i));
        let 期望帧 = e - s;
        let mut a: Vec<String> = vec![
            "-hide_banner".into(),
            "-loglevel".into(),
            "error".into(),
            "-nostdin".into(),
        ];

        let 目标秒 = if *s > 0 {
            let 帧秒 = *s as f64 / 参.fps as f64;
            let 半帧 = 0.5 / 参.fps as f64;

            let 容差 = 1.0 / 参.fps as f64 + 1e-6;
            let 键秒 = 键
                .iter()
                .map(|k| *k as f64)
                .find(|k| (*k - 帧秒).abs() <= 容差)
                .unwrap_or(帧秒);

            let 余量 = 1.05f64;
            let 下一键 = 键
                .iter()
                .map(|k| *k as f64)
                .filter(|k| *k > 键秒 + 0.001)
                .fold(f64::INFINITY, f64::min);
            let 上限 = (下一键 - 键秒 - 0.1).max(半帧);
            键秒 + 余量.min(上限)
        } else {
            0.0
        };
        if *s > 0 {
            a.push("-ss".into());
            a.push(format!("{目标秒:.6}"));
        }
        a.extend([
            "-to".into(),
            format!("{:.6}", *e as f64 / 参.fps as f64),
            "-i".into(),
            参.视频.clone(),
            "-c".into(),
            "copy".into(),
            "-an".into(),

            "-progress".into(),
            "pipe:1".into(),
            p.to_string_lossy().into_owned(),
        ]);
        let 实际帧 = 跑_数帧(ffmpeg, &a, 共享状态, 期望帧)?;
        日志::记("Info-Export-013", format!(
                "抽片段 {}/{}：起 {:.4}s（帧 {s}）· 期望 {期望帧} 帧 · 实际 {实际帧} 帧",
                i + 1,
                参.区间.len(),
                目标秒,
            ));

        if 实际帧.abs_diff(期望帧) > 4 {
            let _ = std::fs::remove_file(&p);
            return Err(format!(
                "抽片段 {} 帧数校验失败：期望 {期望帧}，实际 {实际帧}（seek 落点不可信）",
                i + 1
            ));
        }
        片段.push(p);
    }

    let 无声 = 目录.join(format!("{}.znov.mkv", 暂));
    let mut 行 = String::new();
    for p in &片段 {
        行.push_str(&format!("file '{}'\n", p.to_string_lossy().replace('\'', "'\\''")));
    }
    let 列表 = 目录.join(format!("{}.zcp.txt", 暂));
    std::fs::write(&列表, 行).map_err(|e| format!("写列表失败：{e}"))?;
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
            无声.to_string_lossy().into_owned(),
        ],
        共享状态,
        1,
    );
    for p in &片段 {
        let _ = std::fs::remove_file(p);
    }
    let _ = std::fs::remove_file(&列表);
    r?;

    if !源有音频 || 参.音频完整导出 {
        let r = 混流封装(共享状态, ffmpeg, 参, &无声, None);
        let _ = std::fs::remove_file(&无声);
        r?;
        return Ok(if 源有音频 {
            "copy (视频复制 / 音频完整导出)".into()
        } else {
            "copy (无音频)".into()
        });
    }

    let (音频, 复制流) = 剪切音频(共享状态, ffmpeg, 参, 目录, &暂)?;

    let r = 混流封装(共享状态, ffmpeg, 参, &无声, Some(&音频));
    let _ = std::fs::remove_file(&无声);
    let _ = std::fs::remove_file(&音频);
    r?;
    Ok(if 复制流 {
        "copy (音视频全复制)".into()
    } else {
        "copy (视频复制 / 音频重编)".into()
    })
}
