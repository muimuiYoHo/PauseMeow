//! 区间规划喵 吸附关键帧 切段 快进锚定

use crate::domain::analysis::{FRAME_AUTO_DEL, FRAME_MANUAL_DEL};
use crate::domain::log_codes as 日志;
use std::process::Command;

pub(crate) fn 关键帧时刻(ffmpeg: &str, 视频: &str) -> Vec<f32> {
    let out = match Command::new(ffmpeg)
        .args(["-hide_banner", "-loglevel", "info", "-nostdin"])
        .args(["-skip_frame", "nokey", "-i", 视频, "-vf", "showinfo"])
        .args(["-f", "null", "-"])
        .output()
    {
        Ok(o) => o,
        Err(_) => return Vec::new(),
    };
    let s = String::from_utf8_lossy(&out.stderr);
    let mut v: Vec<f32> = s
        .lines()
        .filter_map(|l| {

            let i = l.find("pts_time:")?;
            l[i + 9..]
                .split(|c: char| !c.is_ascii_digit() && c != '.')
                .next()?
                .parse::<f32>()
                .ok()
        })
        .collect();
    v.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    v
}

pub(crate) fn 区间全在关键帧上(区间: &[(usize, usize)], fps: f32, 关键帧: &[f32]) -> bool {
    if 关键帧.is_empty() || fps <= 0.0 {
        return false;
    }
    let 容差 = 1.0 / fps;
    区间.iter().all(|(s, _)| {
        let t = *s as f32 / fps;
        关键帧.iter().any(|k| (k - t).abs() <= 容差)
    })
}

pub(crate) fn 吸附到关键帧(
    区间: &[(usize, usize)],
    fps: f32,
    关键帧: &[f32],
) -> (Vec<(usize, usize)>, usize, usize) {
    if 关键帧.is_empty() || fps <= 0.0 {
        return (区间.to_vec(), 0, 0);
    }
    let 容差 = 1.0 / fps;

    let 前一个关键帧 = |s: usize| -> Option<usize> {
        let t = s as f32 / fps;
        let k = 关键帧
            .iter()
            .copied()
            .filter(|k| *k <= t + 容差)
            .fold(f32::NEG_INFINITY, f32::max);
        if k.is_finite() {
            Some((k * fps).round() as usize)
        } else {
            None
        }
    };

    let mut 出: Vec<(usize, usize)> = Vec::with_capacity(区间.len());
    let mut 多留 = 0usize;
    let mut 合并 = 0usize;

    for &(s, e) in 区间.iter() {
        match 出.last_mut() {

            None => {
                let 新起 = 前一个关键帧(s).filter(|k| *k < s).unwrap_or(s);
                多留 += s - 新起;
                出.push((新起, e));
            }
            Some(上一段) => {
                match 前一个关键帧(s) {

                    Some(k) if k > 上一段.1 && k < s => {
                        多留 += s - k;
                        出.push((k, e));
                    }

                    _ if s > 上一段.1 && 关键帧.iter().any(|k| (k - s as f32 / fps).abs() <= 容差) => {
                        出.push((s, e));
                    }

                    _ => {
                        多留 += s - 上一段.1;
                        上一段.1 = e;
                        合并 += 1;
                    }
                }
            }
        }
    }
    (出, 多留, 合并)
}

#[cfg(test)]
mod 吸附测试 {
    use super::*;

    fn 键() -> Vec<f32> {
        (0..10).map(|i| i as f32 * 2.0).collect()
    }

    #[test]
    fn 已在关键帧上则不动() {

        let (出, 多留, 合并) = 吸附到关键帧(&[(60, 200)], 30.0, &键());
        assert_eq!(出, vec![(60, 200)]);
        assert_eq!((多留, 合并), (0, 0));
    }

    #[test]
    fn 往前吸到最近的关键帧() {

        let (出, 多留, 合并) = 吸附到关键帧(&[(75, 200)], 30.0, &键());
        assert_eq!(出, vec![(60, 200)]);
        assert_eq!((多留, 合并), (15, 0));
    }

    #[test]
    fn 空档太短没有关键帧就合并() {

        let (出, 多留, 合并) = 吸附到关键帧(&[(10, 65), (75, 200)], 30.0, &键());
        assert_eq!(出, vec![(0, 200)]);
        assert_eq!(合并, 1);
        assert_eq!(多留, 10 + 10);
    }

    #[test]
    fn 短空档合并但长空档照样吸() {

        let 区间 = vec![(0, 100), (108, 200), (400, 500)];
        let (出, 多留, 合并) = 吸附到关键帧(&区间, 30.0, &键());

        assert_eq!(出, vec![(0, 200), (360, 500)]);
        assert_eq!(合并, 1);
        assert_eq!(多留, 8 + 40);
    }

    #[test]
    fn 吸附后每个起点都在关键帧上() {

        let 区间 = vec![(7, 100), (108, 260), (300, 500), (505, 900)];
        let 键 = 键();
        let (出, _, _) = 吸附到关键帧(&区间, 30.0, &键);
        for (s, _) in &出 {
            let t = *s as f32 / 30.0;
            assert!(
                键.iter().any(|k| (k - t).abs() <= 1.0 / 30.0),
                "起点 {s}（{t}s）不在关键帧上"
            );
        }
    }

    #[test]
    fn 绝不把区间往后推() {

        for s in 1..200usize {
            let (出, _, _) = 吸附到关键帧(&[(s, s + 50)], 30.0, &键());
            assert!(出[0].0 <= s, "起点被往后推了：{s} → {}", 出[0].0);
            assert!(出[0].1 >= s + 50, "终点被往前拉了：{} → {}", s + 50, 出[0].1);
        }
    }

    #[test]
    fn 没有关键帧时原样返回() {
        let (出, 多留, 合并) = 吸附到关键帧(&[(75, 200)], 30.0, &[]);
        assert_eq!(出, vec![(75, 200)]);
        assert_eq!((多留, 合并), (0, 0));
    }
}

pub(crate) fn 平移区间(区间: &[(usize, usize)], f0: usize) -> Vec<(usize, usize)> {
    区间
        .iter()
        .map(|(s, e)| (s.saturating_sub(f0), e.saturating_sub(f0)))
        .collect()
}

pub(crate) const V2快进提前帧: usize = 75;

pub(crate) const V2指纹帧数: usize = 20;

#[allow(clippy::too_many_arguments)]
pub fn 快进锚定(
    ffmpeg: &str,
    video: &str,
    表: &[u32],
    解码参数: &[String],
    s0: usize,
    fps: f32,
    路: usize,
) -> Option<(f64, usize)> {
    快进锚定_带门槛(ffmpeg, video, 表, 解码参数, s0, fps, 路, 100.0)
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn 快进锚定_带门槛(
    ffmpeg: &str,
    video: &str,
    表: &[u32],
    解码参数: &[String],
    s0: usize,
    fps: f32,
    路: usize,
    最少秒: f64,
) -> Option<(f64, usize)> {
    let 未果 = |原因: &str| {
        日志::记("Warn-Export-003", crate::domain::log_text::拼装日志_v2锚定未果(路, 原因));
        None::<(f64, usize)>
    };
    if fps <= 0.0 || 表.len() < V2指纹帧数 * 2 {
        return None;
    }
    if s0 as f64 / fps as f64 > 0.0 && (s0 as f64 / fps as f64) < 最少秒 {
        return None;
    }
    let Some(req) = s0.checked_sub(V2快进提前帧) else {
        return None;
    };
    if req < 10 {
        return None;
    }
    let t0 = req as f64 / fps as f64;
    let t0s = format!("{t0:.6}");

    let out = match Command::new(ffmpeg)
        .args(["-hide_banner", "-loglevel", "error", "-nostdin"])
        .args(解码参数)
        .args(["-ss", &t0s, "-i", video])
        .args(["-frames:v", "22", "-map", "0:v:0"])
        .args(["-vf", &crate::domain::decode::vf_合并()])
        .args(["-f", "rawvideo", "-pix_fmt", "gray", "-"])
        .output()
    {
        Ok(o) => o,
        Err(_) => return 未果("探测进程启动失败"),
    };
    if !out.status.success() {
        return 未果("探测进程退出非零");
    }
    let 帧长 = crate::domain::decode::合并帧字节;
    let 数 = out.stdout.len() / 帧长;
    if 数 < V2指纹帧数 {
        return 未果("探测帧数不足");
    }
    let 探: Vec<u32> = (0..V2指纹帧数)
        .map(|k| crate::domain::decode::采样哈希(&out.stdout[k * 帧长..(k + 1) * 帧长]))
        .collect();

    let 低 = req.saturating_sub(3);
    let 高 = req + 7;
    let mut 命中: Option<usize> = None;
    for x in 低..=高 {
        if x + V2指纹帧数 > 表.len() {
            break;
        }
        if 表[x..x + V2指纹帧数] == 探[..] {
            if 命中.is_some() {
                return 未果("对位多命中（周期性内容）");
            }
            命中 = Some(x);
        }
    }
    let Some(f0) = 命中 else {
        return 未果("窗内对位未命中");
    };
    if f0 > s0 {
        return 未果("落点异常（超过区间起点）");
    }
    if f0 == 0 {
        return None;
    }
    日志::记("Info-Export-008", crate::domain::log_text::拼装日志_v2锚定成功(路, t0, f0));
    Some((t0, f0))
}

pub(crate) fn 切分为k段(区间: &[(usize, usize)], k: usize) -> Vec<Vec<(usize, usize)>> {
    let 总: usize = 区间.iter().map(|(s, e)| e - s).sum();
    if k <= 1 || 总 == 0 || 区间.is_empty() {
        return vec![区间.to_vec()];
    }
    let k = k.min(总);

    let mut 切点: Vec<usize> = (1..k).map(|i| 总 * i / k).rev().collect();
    let mut 组们: Vec<Vec<(usize, usize)>> = Vec::new();
    let mut 当前: Vec<(usize, usize)> = Vec::new();
    let mut 已过 = 0usize;
    for &(s, e) in 区间 {
        let mut s = s;
        while s < e {

            while 切点.last().is_some_and(|&c| 已过 >= c) {
                切点.pop();
                if !当前.is_empty() {
                    组们.push(std::mem::take(&mut 当前));
                }
            }
            let 到这界 = 切点.last().map(|&c| c - 已过).unwrap_or(usize::MAX);
            let take = (e - s).min(到这界.max(1));
            当前.push((s, s + take));
            已过 += take;
            s += take;
        }
    }
    if !当前.is_empty() {
        组们.push(当前);
    }
    if 组们.is_empty() {
        组们.push(区间.to_vec());
    }
    组们
}

pub(crate) fn 帧率文本(fps: f32) -> String {
    let s = format!("{fps:.6}");
    s.trim_end_matches('0').trim_end_matches('.').to_owned()
}

pub fn 保留区间(states: &[u8], frames: usize) -> Vec<(usize, usize)> {
    let mut v: Vec<(usize, usize)> = Vec::new();
    let mut i = 0usize;
    let n = frames.min(states.len());
    while i < n {
        let 删 = matches!(states[i], FRAME_AUTO_DEL | FRAME_MANUAL_DEL);
        if 删 {
            i += 1;
            continue;
        }
        let s = i;
        while i < n && !matches!(states[i], FRAME_AUTO_DEL | FRAME_MANUAL_DEL) {
            i += 1;
        }
        v.push((s, i));
    }
    v
}
