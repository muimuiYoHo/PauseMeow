//! 判定规则：把「帧差 + HUD 状态」变成四态掩码，再切成暂停段。
//!
//! ```text
//!   可剪 = ① 帧差冻结  AND  ② 大按钮=▶（暂停态）  AND  ③ 倍速图标存在
//! ```
//!
//! ③ 的含义（用户提供的领域规则，已在全片实证）：暂停状态下玩家仍可操作，
//! 倍速图标在 = 没在操作 = 纯暂停；图标消失 = 正在操作 → 不能剪。
//!
//! 两种切法：
//!   · `per_frame = true`（默认，用户选定）—— 只看逐帧条件，暂停片段里"纯暂停"的那部分才剪
//!   · `per_frame = false` —— 段级最保守：整个暂停片段里只要出现过"操作中"，整段不剪

use crate::engine::{hud::HudState, Cfg, Segment, FRAME_AUTO_DEL, FRAME_NORMAL};

/// 逐帧判定，返回四态掩码（只有 NORMAL / AUTO_DEL 两种）
pub fn classify(diffs: &[f32], hud: &[HudState], cfg: &Cfg) -> Vec<u8> {
    let n = diffs.len();
    let mut out = vec![FRAME_NORMAL; n];
    if n == 0 {
        return out;
    }
    let hud_ok = hud.len() == n;

    // 逐帧三条件
    let cond: Vec<bool> = (0..n)
        .map(|i| {
            if diffs[i] >= cfg.freeze_diff {
                return false;
            }
            if !cfg.use_hud {
                return true; // 没有 HUD 的素材：只能退回「只冻结」
            }
            if !hud_ok {
                return false;
            }
            let h = &hud[i];
            h.paused(cfg.hud_thresh) && h.has_speed(cfg.hud_thresh)
        })
        .collect();

    if cfg.per_frame {
        for i in 0..n {
            if cond[i] {
                out[i] = FRAME_AUTO_DEL;
            }
        }
        return out;
    }

    // 段级最保守：先按「冻结 + 暂停态」圈出暂停片段，片段内必须每一帧都满足倍速条件
    let episode: Vec<bool> = (0..n)
        .map(|i| {
            if diffs[i] >= cfg.freeze_diff {
                return false;
            }
            if !cfg.use_hud {
                return true;
            }
            hud_ok && hud[i].paused(cfg.hud_thresh)
        })
        .collect();

    let mut i = 0;
    while i < n {
        if !episode[i] {
            i += 1;
            continue;
        }
        let s = i;
        while i < n && episode[i] {
            i += 1;
        }
        let e = i;
        if (s..e).all(|k| cond[k]) {
            for k in s..e {
                out[k] = FRAME_AUTO_DEL;
            }
        }
    }
    out
}

// ── 跳跃暂停（2026-10-18，按「漏删率」样本校准：测试集/漏删率/无效-*.mp4）──
//
// 样本实测（1080p60 战斗录制，「PAUSE—暂停中--」闪现块）：
//   · 战斗态：btn_pause ≈ 0.53、btn_run ≈ 0.64（两模板互为镜像）
//   · 暂停屏：btn_pause ≈ 0.80~0.83（**暗化叠层压低匹配分，过不了 0.85 绝对线**）、
//             btn_run ≈ 0.20、倍速图标 ≈ 0（该素材根本没有倍速图标）
//   · 边界：进/出暂停屏各一次 diff ≈ 33 的大跳；段内 diff ≤ 0.3
// ⇒ 跳跃暂停判据 = **按钮分值相对位移**（不靠绝对阈值、不要求倍速）
//   + **进出双边界大跳**（「暂停段前后 1 帧帧差大」）。效果（反向缓冲开关，默认开）：
//   段内只保留缓冲帧部分（头尾各 keep 帧），其余删除。
/// 跳跃暂停：暂停屏态 `btn_pause` 下限（战斗 0.53 / 暂停屏 0.80+，取 0.70 分开）
const 跳跃_按钮线: f32 = 0.70;
/// 跳跃暂停：战斗态 `btn_run`（‖）上限（战斗 0.64 / 暂停屏 0.20，取 0.45 分开）
const 跳跃_运行线: f32 = 0.45;
/// 跳跃暂停：边界帧帧差门槛（样本进出各 ≈33；战斗内部 ≤2.6）
const 跳跃_边界差: f32 = 10.0;
/// 跳跃暂停：候选块最短帧数（防单帧噪声成段）
const 跳跃_最短: usize = 3;

/// 扫描「跳跃暂停」块（只认当前**全部 NORMAL** 的块——严格判据已抓到的跳过，
/// 不重复处理）。返回 `[开始, 结束)` 列表。
fn 找跳跃暂停(states: &[u8], diffs: &[f32], hud: &[HudState]) -> Vec<(usize, usize)> {
    let n = states.len();
    if hud.len() != n {
        return Vec::new();
    }
    let 候选 = |i: usize| hud[i].btn_pause >= 跳跃_按钮线 && hud[i].btn_run <= 跳跃_运行线;
    let mut 出 = Vec::new();
    let mut i = 0;
    while i < n {
        if !候选(i) {
            i += 1;
            continue;
        }
        let s = i;
        while i < n && 候选(i) {
            i += 1;
        }
        let e = i;
        if e - s < 跳跃_最短 {
            continue;
        }
        if (s..e).any(|k| states[k] != FRAME_NORMAL) {
            continue;
        }
        // 进出双边界大跳：入场 = 段第 1 帧自身的帧差；出场 = 段后第 1 帧的帧差
        let 入场 = diffs.get(s).copied().unwrap_or(0.0);
        let 出场 = diffs.get(e).copied().unwrap_or(0.0);
        if 入场 >= 跳跃_边界差 && 出场 >= 跳跃_边界差 {
            出.push((s, e));
        }
    }
    出
}

/// 把连续 AUTO_DEL 切成暂停段，并施加「宁留勿删」（段首尾各留几帧）。
///
/// 2026-10-18 漏删率优化（两个「分析设置」开关，见 [`Cfg`]）：
/// * `cfg.删除无效暂停`：段长 ≤ 缓冲帧×2 → **整段删除**（不施缓冲）；
/// * `cfg.跳跃暂停反向缓冲`：严格判据漏掉的「跳跃暂停」（按钮位移 + 双边界大跳）
///   → **只保留缓冲帧部分**（其余删除）。
pub fn build_segments(
    states: &mut [u8],
    diffs: &[f32],
    hud: &[HudState],
    cfg: &Cfg,
) -> Vec<Segment> {
    // 校准口（2026-10-18）：`ZT_NO_INVALID=1` / `ZT_NO_JUMP=1` 分别关掉两条新规则，
    // 跑对照用（同机 A/B 量新旧删除差异；生产不受影响）。
    let 删无效 = cfg.删除无效暂停 && std::env::var_os("ZT_NO_INVALID").is_none();
    let 跳暂停 = cfg.跳跃暂停反向缓冲 && std::env::var_os("ZT_NO_JUMP").is_none();
    let mut segs = Vec::new();
    let n = states.len();
    let 缓冲合计 = cfg.keep_head + cfg.keep_tail;
    let mut i = 0;
    while i < n {
        if states[i] != FRAME_AUTO_DEL {
            i += 1;
            continue;
        }
        let s = i;
        while i < n && states[i] == FRAME_AUTO_DEL {
            i += 1;
        }
        let e = i;
        let bd = diffs.get(e).copied().unwrap_or(0.0);
        if e - s < cfg.min_seg {
            if 删无效 && e - s <= 缓冲合计 {
                // 「无效暂停」：整段删除、不施缓冲（留 Segment 记录，keep=0）。
                // 这类段天然短于 min_seg；开关开时放行，关时走下面的老行为。
                segs.push(Segment {
                    index: segs.len(),
                    start: s,
                    end: e,
                    boundary_diff: bd,
                    gradient: false,
                    keep_head: 0,
                    keep_tail: 0,
                });
                continue;
            }
            // 太短，不算暂停段（老行为）
            for k in s..e {
                states[k] = FRAME_NORMAL;
            }
            continue;
        }
        for f in s..(s + cfg.keep_head).min(e) {
            states[f] = FRAME_NORMAL;
        }
        for f in e.saturating_sub(cfg.keep_tail).max(s)..e {
            states[f] = FRAME_NORMAL;
        }
        segs.push(Segment {
            index: segs.len(),
            start: s,
            end: e,
            boundary_diff: bd,
            gradient: bd < cfg.freeze_diff * 5.0,
            keep_head: cfg.keep_head,
            keep_tail: cfg.keep_tail,
        });
    }
    // ── 跳跃暂停（对严格判据漏掉的块）——「反向使用缓冲帧」= 只保留缓冲帧部分 ──
    if 跳暂停 {
        for (s, e) in 找跳跃暂停(states, diffs, hud) {
            let 中起 = (s + cfg.keep_head).min(e);
            let 中终 = e.saturating_sub(cfg.keep_tail).max(中起);
            for k in 中起..中终 {
                states[k] = FRAME_AUTO_DEL;
            }
            segs.push(Segment {
                index: segs.len(),
                start: s,
                end: e,
                boundary_diff: diffs.get(e).copied().unwrap_or(0.0),
                gradient: false,
                keep_head: cfg.keep_head,
                keep_tail: cfg.keep_tail,
            });
        }
    }
    segs
}

/// 统计摘要（--bench 用）
pub struct Stats {
    pub frames: usize,
    pub segments: usize,
    pub deleted: usize,
    pub deleted_ratio: f32,
    pub misdelete: usize,
    pub misdelete_ratio: f32,
    pub frozen: usize,
    pub paused: usize,
    pub paused_free: usize,
    pub paused_busy: usize,
}

pub fn stats(diffs: &[f32], hud: &[HudState], states: &[u8], segments: &[Segment], cfg: &Cfg) -> Stats {
    let n = diffs.len();
    let is_del = |s: u8| s == FRAME_AUTO_DEL || s == crate::engine::FRAME_MANUAL_DEL;
    let deleted = states.iter().filter(|s| is_del(**s)).count();
    let misdelete = (0..n)
        .filter(|&i| is_del(states[i]) && diffs[i] >= 0.5)
        .count();
    let frozen = diffs.iter().filter(|d| **d < cfg.freeze_diff).count();
    let mut paused = 0;
    let mut paused_free = 0;
    let mut paused_busy = 0;
    if hud.len() == n {
        for h in hud {
            if h.paused(cfg.hud_thresh) {
                paused += 1;
                if h.has_speed(cfg.hud_thresh) {
                    paused_free += 1;
                } else {
                    paused_busy += 1;
                }
            }
        }
    }
    Stats {
        frames: n,
        segments: segments.len(),
        deleted,
        deleted_ratio: deleted as f32 / n.max(1) as f32,
        misdelete,
        misdelete_ratio: misdelete as f32 / n.max(1) as f32,
        frozen,
        paused,
        paused_free,
        paused_busy,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn h(bp: f32, br: f32) -> HudState {
        HudState {
            btn_pause: bp,
            btn_run: br,
            spd1: 0.0,
            spd2: 0.0,
        }
    }

    /// 无效暂停（段长 ≤ 缓冲帧×2）：开关开 → 整段删除（不施缓冲）；关 → 老行为恢复
    #[test]
    fn 无效暂停_开则删_关则留() {
        let mut cfg = Cfg::default();
        cfg.min_seg = 15;
        cfg.keep_head = 4;
        cfg.keep_tail = 4;
        let diffs = vec![0.01f32; 40];
        let hud: Vec<HudState> = (0..40).map(|_| h(0.2, 0.9)).collect();
        let 造 = || {
            let mut st = vec![FRAME_NORMAL; 40];
            for k in 10..16 {
                st[k] = FRAME_AUTO_DEL; // 6 帧 ≤ 8
            }
            st
        };

        cfg.删除无效暂停 = true;
        let mut a = 造();
        let segs = build_segments(&mut a, &diffs, &hud, &cfg);
        assert_eq!(segs.len(), 1, "无效暂停应成段");
        assert!(
            a[10..16].iter().all(|s| *s == FRAME_AUTO_DEL),
            "开关开：整段保持删除（不施缓冲）"
        );

        cfg.删除无效暂停 = false;
        let mut b = 造();
        let segs2 = build_segments(&mut b, &diffs, &hud, &cfg);
        assert!(segs2.is_empty(), "开关关：不成段");
        assert!(
            b[10..16].iter().all(|s| *s == FRAME_NORMAL),
            "开关关：老行为（恢复 NORMAL）"
        );
    }

    /// 跳跃暂停：按钮位移 + 进出双边界大跳 → 只保留缓冲帧部分；缺一不成段
    #[test]
    fn 跳跃暂停_双大跳才成段_只留缓冲帧() {
        let mut cfg = Cfg::default(); // keep 4+4、两开关默认开
        cfg.min_seg = 30;
        let n = 60;
        let mut diffs = vec![1.0f32; n];
        let mut hud: Vec<HudState> = (0..n).map(|_| h(0.53, 0.64)).collect();
        for k in 20..44 {
            hud[k] = h(0.82, 0.20); // 暂停屏态
        }
        diffs[20] = 33.0; // 入场大跳
        diffs[44] = 33.0; // 出场大跳

        let mut st = vec![FRAME_NORMAL; n];
        let segs = build_segments(&mut st, &diffs, &hud, &cfg);
        assert_eq!(segs.len(), 1);
        assert_eq!((segs[0].start, segs[0].end), (20, 44));
        assert!(
            st[20..24].iter().all(|s| *s == FRAME_NORMAL),
            "头缓冲保留"
        );
        assert!(
            st[40..44].iter().all(|s| *s == FRAME_NORMAL),
            "尾缓冲保留"
        );
        assert!(
            st[24..40].iter().all(|s| *s == FRAME_AUTO_DEL),
            "中段删除（只留缓冲帧部分）"
        );

        // 只有单侧大跳 → 不成段
        let mut diffs2 = diffs.clone();
        diffs2[44] = 2.0;
        let mut st2 = vec![FRAME_NORMAL; n];
        assert!(
            build_segments(&mut st2, &diffs2, &hud, &cfg).is_empty(),
            "单侧大跳不算跳跃暂停"
        );

        // 开关关 → 不处理（整段保留）
        cfg.跳跃暂停反向缓冲 = false;
        let mut st3 = vec![FRAME_NORMAL; n];
        assert!(build_segments(&mut st3, &diffs, &hud, &cfg).is_empty());
        assert!(st3.iter().all(|s| *s == FRAME_NORMAL), "关：不动 states");
    }
}
