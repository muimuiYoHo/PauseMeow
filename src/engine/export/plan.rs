//! 导出规划：关键帧吸附、区间平移/切段、快进锚定、保留区间（从 export.rs 拆出）。
//! 纯区间/帧号运算，正常路径不进 ffmpeg。

use super::*;

/// 读出视频所有关键帧的时间（秒）。
///
/// 用 `-skip_frame nokey` 让 ffmpeg 只吐关键帧，再从 `showinfo` 的
/// `pts_time:` 里取值 —— **不需要 ffprobe**（我们不分发第二个二进制）。
pub(super) fn 关键帧时刻(ffmpeg: &str, 视频: &str) -> Vec<f32> {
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
            //   ... pts_time:12.345 ...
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

/// 帧号 → 时间。关键帧判定留 1 帧容差（浮点 + VFR 都会带来亚帧误差）。
pub(super) fn 区间全在关键帧上(区间: &[(usize, usize)], fps: f32, 关键帧: &[f32]) -> bool {
    if 关键帧.is_empty() || fps <= 0.0 {
        return false;
    }
    let 容差 = 1.0 / fps;
    区间.iter().all(|(s, _)| {
        let t = *s as f32 / fps;
        关键帧.iter().any(|k| (k - t).abs() <= 容差)
    })
}

/// 把每个保留区间的**起点**向前吸到最近的关键帧 —— 由「编码效率选择」的
/// [`编码效率::关键帧直通`] 档内建调用（见块顶注释与 [`编码效率`]）。
///
/// 返回 `(吸附后的区间, 多留帧数, 被合并掉的空档数)`。
///
/// ## 为什么只需动「起点」，而且只能往前
///
/// `-c copy` 只要求区间**起点**落在关键帧上（终点随便，帧边界即可）。
/// 向前吸 = 把原本要删的那一小段改成保留 ⇒ **只会少删（漏删），不会多删（误删）**。
/// 向后吸则相反：等于把删除区间推进游戏画面里 —— 那是**误删**，碰 P0 底线，禁止。
///
/// 另一层原因：`-ss <非关键帧> -c copy` 时 ffmpeg 会**从上一个关键帧开始拷**，
/// 也就是它会自作主张地多带一段。与其让它猜，不如我们把起点算准 ——
/// 这样每一段拷出来的帧与预期**分毫不差**。
///
/// ## ★ 吸不动就「合并」，而不是放弃
///
/// 若 `s` 前面最近的关键帧落在上一个区间之内（`k <= 上一段的终点`），
/// 说明这一小段空档**比关键帧间隔还短**（实测素材里 15 个空档有 12 个只有 7~38 帧，
/// 而 GOP 是 60 帧）—— 它里面**根本没有关键帧**，所以**无损删不掉**。
///
/// 这时把**上一个区间延长到本区间的终点**（等于整段空档保留）。
/// 好处：其余区间仍然全部对齐 ⇒ 直通照样生效。
/// 代价：这一小段暂停留在成片里（**漏删**，安全方向）。
///
/// > 早期版本在这里选择「整体放弃吸附」，实测结果是在本素材上 12/15 空档吸不动，
/// > 整片退回重编码，功能等于没生效。改成合并后才真正跑通。
pub(super) fn 吸附到关键帧(
    区间: &[(usize, usize)],
    fps: f32,
    关键帧: &[f32],
) -> (Vec<(usize, usize)>, usize, usize) {
    if 关键帧.is_empty() || fps <= 0.0 {
        return (区间.to_vec(), 0, 0);
    }
    let 容差 = 1.0 / fps;
    // 距离 s 最近的、**不大于** s 的关键帧（帧号）。`None` = 前面一个都没有。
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
            // 第一个区间：没有「上一段」可撞，能吸就吸
            None => {
                let 新起 = 前一个关键帧(s).filter(|k| *k < s).unwrap_or(s);
                多留 += s - 新起;
                出.push((新起, e));
            }
            Some(上一段) => {
                match 前一个关键帧(s) {
                    // 能吸：关键帧落在上一段之后、本段起点之前
                    Some(k) if k > 上一段.1 && k < s => {
                        多留 += s - k;
                        出.push((k, e));
                    }
                    // 已经对齐（s 本身就是关键帧）—— 但同样不能撞上一段
                    _ if s > 上一段.1 && 关键帧.iter().any(|k| (k - s as f32 / fps).abs() <= 容差) => {
                        出.push((s, e));
                    }
                    // 吸不动：这一小段空档里没有关键帧 ⇒ 无损删不掉，合并掉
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

    /// 关键帧在 0 / 2 / 4 / … / 18 秒（即每 60 帧一个，与实测素材同构）
    fn 键() -> Vec<f32> {
        (0..10).map(|i| i as f32 * 2.0).collect()
    }

    #[test]
    fn 已在关键帧上则不动() {
        // 60 帧 = 2.0 s，正好是关键帧
        let (出, 多留, 合并) = 吸附到关键帧(&[(60, 200)], 30.0, &键());
        assert_eq!(出, vec![(60, 200)]);
        assert_eq!((多留, 合并), (0, 0));
    }

    #[test]
    fn 往前吸到最近的关键帧() {
        // 75 帧 = 2.5 s → 前一个关键帧是 2.0 s = 60 帧 ⇒ 多留 15 帧
        let (出, 多留, 合并) = 吸附到关键帧(&[(75, 200)], 30.0, &键());
        assert_eq!(出, vec![(60, 200)]);
        assert_eq!((多留, 合并), (15, 0));
    }

    #[test]
    fn 空档太短没有关键帧就合并() {
        // 区间 A 到 65 帧止，B 从 75 起 —— 空档只有 10 帧、里面没有关键帧
        // （GOP = 60 帧）⇒ 无损删不掉 ⇒ 合并成一段（整段空档保留）
        let (出, 多留, 合并) = 吸附到关键帧(&[(10, 65), (75, 200)], 30.0, &键());
        assert_eq!(出, vec![(0, 200)]); // 第一段前吸到 0；第二段被并进来
        assert_eq!(合并, 1);
        assert_eq!(多留, 10 + 10); // 第一段前吸 10 帧 + 空档 10 帧
    }

    #[test]
    fn 短空档合并但长空档照样吸() {
        // 关键帧在 0/60/120/… 帧（每 2 s）
        let 区间 = vec![(0, 100), (108, 200), (400, 500)];
        let (出, 多留, 合并) = 吸附到关键帧(&区间, 30.0, &键());
        // A 起点 0 已是关键帧；B 的空档 100..108 太短（8 帧）→ 合并；
        // C 的空档 200..400 够长，最近的前一个关键帧是 360 → 吸过去
        assert_eq!(出, vec![(0, 200), (360, 500)]);
        assert_eq!(合并, 1);
        assert_eq!(多留, 8 + 40);
    }

    #[test]
    fn 吸附后每个起点都在关键帧上() {
        // 任意输入下，输出区间的起点都必须能对上某个关键帧 —— 否则直通就是假的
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
        // 起点都不得**大于**原起点（否则就是多删），终点不得变小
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

/// v2：把绝对帧号区间整体平移 `-f0`（快进链用；`saturating` 保险不越界）。
pub(super) fn 平移区间(区间: &[(usize, usize)], f0: usize) -> Vec<(usize, usize)> {
    区间
        .iter()
        .map(|(s, e)| (s.saturating_sub(f0), e.saturating_sub(f0)))
        .collect()
}

/// v2：快进点 = 路首区间起点前多少帧（2.5 秒）。落点漂移（观测 +0~+3）后
/// 仍远在 s0 之前——平移后区间起点至少留 68 帧缓冲。
pub(super) const V2快进提前帧: usize = 75;

/// v2：对位指纹长度（连续 20 帧采样哈希全等——判别强度足够）。
pub(super) const V2指纹帧数: usize = 20;

/// v2 快进锚定（生产入口）：最少省下 100 秒解码才值得锚定。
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

/// v2 快进锚定核心（门槛参数化，测试用）。成功返回 `(t0, f0)`：
/// 导出命令用 `-ss {t0:.6}`，滤镜区间平移 `-f0`。
///
/// `解码参数` = 分析链第 1 遍的最终解码参数（`Shared::分析解码参数`）——
/// 探测必须**同口径**（尤其 `-skip_loop_filter` 会改像素，2026-10-17 踩坑：
/// 不带它则哈希全不对位）。
#[allow(clippy::too_many_arguments)]
pub(super) fn 快进锚定_带门槛(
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
        码::记日志(码::快进锚定未果, crate::log_text::拼装日志_v2锚定未果(路, 原因));
        None::<(f64, usize)>
    };
    if fps <= 0.0 || 表.len() < V2指纹帧数 * 2 {
        return None; // 静默跳过（不值得/表不可用）
    }
    if s0 as f64 / fps as f64 > 0.0 && (s0 as f64 / fps as f64) < 最少秒 {
        return None; // 静默跳过（收益太小）
    }
    let Some(req) = s0.checked_sub(V2快进提前帧) else {
        return None;
    };
    if req < 10 {
        return None;
    }
    let t0 = req as f64 / fps as f64;
    let t0s = format!("{t0:.6}");
    // 探测：与导出同 -ss、同滤镜、**同解码参数**（分析口径）；
    // rawvideo 给 rust 算采样哈希（不依赖 showinfo）。
    let out = match Command::new(ffmpeg)
        .args(["-hide_banner", "-loglevel", "error", "-nostdin"])
        .args(解码参数)
        .args(["-ss", &t0s, "-i", video])
        .args(["-frames:v", "22", "-map", "0:v:0"])
        .args(["-vf", &crate::engine::decode::vf_合并()])
        .args(["-f", "rawvideo", "-pix_fmt", "gray", "-"])
        .output()
    {
        Ok(o) => o,
        Err(_) => return 未果("探测进程启动失败"),
    };
    if !out.status.success() {
        return 未果("探测进程退出非零");
    }
    let 帧长 = crate::engine::decode::合并帧字节;
    let 数 = out.stdout.len() / 帧长;
    if 数 < V2指纹帧数 {
        return 未果("探测帧数不足");
    }
    let 探: Vec<u32> = (0..V2指纹帧数)
        .map(|k| crate::engine::decode::采样哈希(&out.stdout[k * 帧长..(k + 1) * 帧长]))
        .collect();
    // 枚举对位：F0 期望 ∈ [req, req+3]（漂移观测）；窗放宽到 [req-3, req+7]。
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
    码::记日志(码::快进锚定成功, crate::log_text::拼装日志_v2锚定成功(路, t0, f0));
    Some((t0, f0))
}

/// 把保留区间按**帧数**均衡切成 K 组（顺序保持）。
///
/// 单条长区间会被从**帧中间**劈开——重编码路径按帧 `trim`，劈开无副作用
/// （每路解码时从各自前一个关键帧解起再丢帧，帧号精确）；直通（`-c copy`）
/// 不走这里，不受影响。
///
/// 导出并行（2026-10-16 B98）的切分器：K 组 → K 个并行 ffmpeg，完成后按序
/// `concat -c copy`。返回的组数可能小于 K（总帧太少时兜底合并为 1 组）。
pub(super) fn 切分为k段(区间: &[(usize, usize)], k: usize) -> Vec<Vec<(usize, usize)>> {
    let 总: usize = 区间.iter().map(|(s, e)| e - s).sum();
    if k <= 1 || 总 == 0 || 区间.is_empty() {
        return vec![区间.to_vec()];
    }
    let k = k.min(总); // 至少每组 1 帧
    // 切点（全局帧序号口径）——`rev` 后从尾部 pop，即按**从小到大**依次触发
    let mut 切点: Vec<usize> = (1..k).map(|i| 总 * i / k).rev().collect();
    let mut 组们: Vec<Vec<(usize, usize)>> = Vec::new();
    let mut 当前: Vec<(usize, usize)> = Vec::new();
    let mut 已过 = 0usize;
    for &(s, e) in 区间 {
        let mut s = s;
        while s < e {
            // 到达下一个切点 → 结组（可能一次跨多个切点）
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

/// 帧率文本（去多余 0：60.0 → "60"，29.97 → "29.97"）——给滤镜/命令行用。
pub(super) fn 帧率文本(fps: f32) -> String {
    let s = format!("{fps:.6}");
    s.trim_end_matches('0').trim_end_matches('.').to_owned()
}

/// 逐帧状态 → 保留区间（左闭右开）。
///
/// `FRAME_MANUAL_KEEP`（手动抢救）算保留；两种删除态算删。
/// 与 Python 版 `_kept_frame_ranges` 语义一致。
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
