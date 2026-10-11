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

/// 把连续 AUTO_DEL 切成暂停段，并施加「宁留勿删」（段首尾各留几帧）
pub fn build_segments(states: &mut [u8], diffs: &[f32], cfg: &Cfg) -> Vec<Segment> {
    let mut segs = Vec::new();
    let n = states.len();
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
        if e - s < cfg.min_seg {
            // 太短，不算暂停段
            for k in s..e {
                states[k] = FRAME_NORMAL;
            }
            continue;
        }
        let bd = diffs.get(e).copied().unwrap_or(0.0);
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
