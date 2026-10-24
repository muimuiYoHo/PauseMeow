//! 四态判定喵 暂停还是没暂停看这里

use crate::domain::analysis::{Cfg, Segment, FRAME_AUTO_DEL, FRAME_NORMAL};
use crate::domain::decode::签名相邻差;
use crate::domain::hud::HudState;

pub fn classify(diffs: &[f32], hud: &[HudState], 签名: &[u8], cfg: &Cfg) -> Vec<u8> {
    let n = diffs.len();
    let mut out = vec![FRAME_NORMAL; n];
    if n == 0 {
        return out;
    }
    let hud_ok = hud.len() == n;

    let 签名可用 = 签名.len() >= n * crate::domain::decode::签名字节;
    let 冻 = |i: usize| -> bool {
        if 签名可用 {
            签名相邻差(签名, i).map_or(diffs[i] < cfg.freeze_diff, |d| d < 冻差_相邻)
        } else {
            diffs[i] < cfg.freeze_diff
        }
    };

    let cond: Vec<bool> = (0..n)
        .map(|i| {
            if !冻(i) {
                return false;
            }
            if !cfg.use_hud {
                return true;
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

    let episode: Vec<bool> = (0..n)
        .map(|i| {
            if !冻(i) {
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

const 冻结差: f32 = 0.6;

const 冻差_相邻_段: f32 = 0.3;

const 冻差_相邻: f32 = 0.12;

const 边门槛_最小: usize = 4;

const 交叉_冻结: f32 = 5.0;
const 交叉_大: f32 = 20.0;

const 状态_高: f32 = 0.6;
const 状态_低: f32 = 0.4;

const 跳跃_按钮线: f32 = 0.70;

const 跳跃_运行线: f32 = 0.45;

const 最短段_下限: usize = 1;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum 段类型 {
    无效,
    跳跃,
    行为,
    杂鱼,
    无效外壳,
    行为核心,
    跳跃核心,
}

impl 段类型 {
    pub fn 名(self) -> &'static str {
        match self {
            Self::无效 => "无效",
            Self::跳跃 => "跳跃",
            Self::行为 => "行为",
            Self::杂鱼 => "杂鱼",
            Self::无效外壳 => "无效外壳",
            Self::行为核心 => "行为核心",
            Self::跳跃核心 => "跳跃核心",
        }
    }
}

fn 置为删除(states: &mut [u8], s: usize, e: usize) {
    let e = e.min(states.len());
    if s >= e {
        return;
    }
    for st in &mut states[s..e] {
        if *st == FRAME_NORMAL || *st == FRAME_AUTO_DEL {
            *st = FRAME_AUTO_DEL;
        }
    }
}

fn 置为保留(states: &mut [u8], s: usize, e: usize) {
    let e = e.min(states.len());
    if s >= e {
        return;
    }
    for st in &mut states[s..e] {
        if *st == FRAME_AUTO_DEL {
            *st = FRAME_NORMAL;
        }
    }
}

fn 对拍统计(签名: &[u8], s: usize, e: usize) -> Option<f32> {
    if s == 0 {
        return None;
    }
    let bs = crate::domain::decode::签名字节;
    if 签名.len() < (e + 1) * bs {
        return None;
    }
    let a = &签名[(s - 1) * bs..s * bs];
    let b = &签名[e * bs..(e + 1) * bs];
    let mut acc = 0u32;
    for k in 0..bs {
        acc += (a[k] as i32 - b[k] as i32).unsigned_abs();
    }
    Some(acc as f32 / bs as f32)
}

const 跨屏跳变: f32 = 5.0;

fn 精修边界(s: usize, e: usize, 签名: &[u8], n: usize, 回看: usize, 下界: usize) -> (usize, usize) {
    let 跳 = |k: usize| -> bool { 签名相邻差(签名, k).map_or(false, |d| d >= 跨屏跳变) };
    let mut 新s = s;
    if s > 0 && !跳(s) {
        let 最远 = s.saturating_sub(回看);
        let mut k = s;
        while k > 最远 {
            k -= 1;
            if 跳(k) {
                新s = k;
                break;
            }
        }
    }
    新s = 新s.max(下界).min(e.saturating_sub(1).max(s));
    let mut 新e = e;
    if e < n && !跳(e) {
        let 最远 = (e + 回看 + 1).min(n);
        let mut k = e;
        while k < 最远 {
            k += 1;
            if k < n && 跳(k) {
                新e = k;
                break;
            }
        }
    }
    (新s, 新e.max(新s + 1))
}

fn 取状态标记(h: &HudState) -> Option<bool> {
    let v = h.spd1.max(h.spd2);
    if v >= 状态_高 {
        Some(true)
    } else if v <= 状态_低 {
        Some(false)
    } else {
        None
    }
}

fn 状态_前(hud: &[HudState], s: usize) -> Option<bool> {
    let mut run: Option<bool> = None;
    let mut len = 0usize;
    let mut i = s;
    let 底 = s.saturating_sub(25);
    while i > 底 {
        i -= 1;
        match 取状态标记(&hud[i]) {
            Some(l) => {
                if run == Some(l) {
                    len += 1;
                } else {
                    run = Some(l);
                    len = 1;
                }
                if len >= 3 {
                    return Some(l);
                }
            }
            None => {
                run = None;
                len = 0;
            }
        }
    }
    None
}

fn 状态_后(hud: &[HudState], e: usize) -> Option<bool> {
    let n = hud.len();
    let mut run: Option<bool> = None;
    let mut len = 0usize;
    let mut i = e;
    let 顶 = (e + 25).min(n);
    while i < 顶 {
        match 取状态标记(&hud[i]) {
            Some(l) => {
                if run == Some(l) {
                    len += 1;
                } else {
                    run = Some(l);
                    len = 1;
                }
                if len >= 3 {
                    return Some(l);
                }
            }
            None => {
                run = None;
                len = 0;
            }
        }
        i += 1;
    }
    None
}

pub fn build_segments(
    states: &mut [u8],
    diffs: &[f32],
    hud: &[HudState],
    签名: &[u8],
    cfg: &Cfg,
) -> Vec<Segment> {

    let 删无效 = cfg.删除无效暂停 && std::env::var_os("ZT_NO_INVALID").is_none();
    let 跳暂停 = cfg.跳跃暂停反向缓冲 && std::env::var_os("ZT_NO_JUMP").is_none();
    let n = states.len();
    let mut segs = Vec::new();
    if n == 0 {
        return segs;
    }
    let keep_h = cfg.keep_head;
    let keep_t = cfg.keep_tail;
    let 边门槛 = (keep_h + keep_t).max(边门槛_最小);
    let 碎片上限 = keep_h.max(keep_t).max(1);
    let hud_ok = hud.len() == n;

    let 签名可用 = 签名.len() >= n * crate::domain::decode::签名字节;

    if let Some(p) = std::env::var_os("ZT_SIG_DUMP") {
        use std::io::Write;
        if let Ok(mut f) = std::fs::File::create(&p) {
            let _ = writeln!(f, "frame,diff,sig");
            for k in 0..n {
                let sd = 签名相邻差(签名, k).unwrap_or(-1.0);
                let _ = writeln!(f, "{},{:.4},{:.4}", k, diffs[k], sd);
            }
        }
    }

    let 收集候选 = |states: &[u8], i: usize| -> bool {
        states[i] == FRAME_AUTO_DEL
            || (跳暂停 && hud_ok && hud[i].btn_pause >= 跳跃_按钮线 && hud[i].btn_run <= 跳跃_运行线)
    };
    let mut i = 0usize;
    let mut 上段止 = 0usize;
    while i < n {
        if !收集候选(states, i) {
            i += 1;
            continue;
        }
        let s = i;
        let mut e = i + 1;
        loop {
            while e < n && 收集候选(states, e) {
                e += 1;
            }
            let g0 = e;
            let mut g = e;
            while g < n && !收集候选(states, g) {
                g += 1;
            }
            if g < n && g - g0 < 碎片上限 {
                e = g;
            } else {
                break;
            }
        }
        i = e;

        let len = e - s;

        if len < cfg.min_seg.max(最短段_下限) {
            置为保留(states, s, e);
            continue;
        }

        let (s, e) = if cfg.skip > 0 && 签名可用 {
            精修边界(s, e, 签名, n, 4, 上段止)
        } else {
            (s, e)
        };

        let len = e - s;

        let 冻 = |k: usize| -> bool {
            if 签名可用 {
                签名相邻差(签名, k).map_or(diffs.get(k).copied().unwrap_or(0.0) < 冻结差, |d| {
                    d < 冻差_相邻_段
                })
            } else {
                diffs.get(k).copied().unwrap_or(0.0) < 冻结差
            }
        };

        let mut a = 0usize;
        let mut k = s + 1;
        let mut 连动 = 0usize;
        while k < e {
            if 冻(k) {
                连动 = 0;
                a += 1;
            } else {
                连动 += 1;
                if 连动 >= 2 {
                    break;
                }

            }
            k += 1;
        }

        let mut b = 0usize;
        let mut k = e;
        let mut 连动 = 0usize;
        while k > s + 1 {
            k -= 1;
            if 冻(k) {
                连动 = 0;
                b += 1;
            } else {
                连动 += 1;
                if 连动 >= 2 {
                    break;
                }

            }
        }
        let act = (s + 1..e).filter(|&k| !冻(k)).count();
        let cross = 对拍统计(签名, s, e);
        let (st前, st后) = if hud_ok {
            (状态_前(hud, s), 状态_后(hud, e))
        } else {
            (None, None)
        };
        let 状态变 = matches!((st前, st后), (Some(x), Some(y)) if x != y);
        let bd = diffs.get(e).copied().unwrap_or(0.0);
        let mut 缓推 = |segs: &mut Vec<Segment>, 类型: 段类型, 头: usize, 尾: usize| {

            if std::env::var_os("ZT_SEG_DEBUG").is_some() {
                eprintln!(
                    "[SEGDBG] [{}..{}) 类型={} A={} B={} act={} cross={:?} 状态前={:?} 后={:?}",
                    s,
                    e,
                    类型.名(),
                    a,
                    b,
                    act,
                    cross,
                    st前,
                    st后
                );
            }
            上段止 = e;
            segs.push(Segment {
                index: segs.len(),
                start: s,
                end: e,
                boundary_diff: bd,
                gradient: bd < cfg.freeze_diff * 5.0,
                keep_head: 头,
                keep_tail: 尾,
                类型,
            });
        };

        let 双边冻 = a >= 边门槛 && b >= 边门槛;
        if 删无效 && 双边冻 && cross.map_or(true, |c| c <= 交叉_冻结) {

            置为删除(states, s, e);
            缓推(&mut segs, if act == 0 { 段类型::无效 } else { 段类型::无效外壳 }, 0, 0);
            continue;
        }
        if 删无效 && act == 0 && cross.map_or(false, |c| c <= 交叉_冻结) {

            置为删除(states, s, e);
            缓推(&mut segs, 段类型::无效, 0, 0);
            continue;
        }
        if 删无效 && !双边冻 && (a >= 边门槛 || b >= 边门槛) {

            let 头无效 = a >= 边门槛;
            let (核心s, 核心e) = if 头无效 { (s + a, e) } else { (s, e - b) };
            置为删除(states, s, e);
            置为保留(states, 核心s, (核心s + keep_h).min(核心e));
            置为保留(states, 核心e.saturating_sub(keep_t).max(核心s), 核心e);
            let 类型 = if 状态变 || cross.map_or(false, |c| c >= 交叉_大) {
                段类型::跳跃核心
            } else {
                段类型::行为核心
            };
            缓推(&mut segs, 类型, keep_h, keep_t);
            continue;
        }

        if len <= keep_h + keep_t {
            置为保留(states, s, e);
            continue;
        }
        let 类型 = if 状态变 {
            段类型::跳跃
        } else if 双边冻 || cross.map_or(false, |c| c >= 交叉_大) {
            段类型::杂鱼
        } else {
            段类型::行为
        };
        置为删除(states, s, e);
        置为保留(states, s, (s + keep_h).min(e));
        置为保留(states, e.saturating_sub(keep_t).max(s), e);
        缓推(&mut segs, 类型, keep_h, keep_t);
    }
    segs
}

pub fn 结构性误删(diffs: &[f32], states: &[u8], segments: &[Segment], 签名: &[u8]) -> usize {
    let n = diffs.len().min(states.len());

    let 签名可用 = 签名.len() >= n * crate::domain::decode::签名字节;
    let 明显活动 = |i: usize| -> bool {
        if 签名可用 {
            签名相邻差(签名, i).map_or(diffs[i] >= 3.0, |d| d >= 1.5)
        } else {
            diffs[i] >= 3.0
        }
    };
    (0..n)
        .filter(|&i| {
            if !matches!(states[i], FRAME_AUTO_DEL | crate::domain::analysis::FRAME_MANUAL_DEL) {
                return false;
            }
            let d = diffs[i];
            match segments.iter().find(|s| i >= s.start && i < s.end) {
                None => d >= 0.5,
                Some(s) => match s.类型 {

                    段类型::无效 => i > s.start && 明显活动(i),
                    _ => false,
                },
            }
        })
        .count()
}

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

pub fn stats(
    diffs: &[f32],
    hud: &[HudState],
    states: &[u8],
    segments: &[Segment],
    签名: &[u8],
    cfg: &Cfg,
) -> Stats {
    let n = diffs.len();
    let is_del = |s: u8| s == FRAME_AUTO_DEL || s == crate::domain::analysis::FRAME_MANUAL_DEL;
    let deleted = states.iter().filter(|s| is_del(**s)).count();
    let misdelete = 结构性误删(diffs, states, segments, 签名);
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
    use crate::domain::decode::签名字节;

    fn h(bp: f32, br: f32) -> HudState {
        HudState {
            btn_pause: bp,
            btn_run: br,
            spd1: 0.0,
            spd2: 0.0,
        }
    }
    fn hs(bp: f32, br: f32, spd: f32) -> HudState {
        HudState {
            btn_pause: bp,
            btn_run: br,
            spd1: spd,
            spd2: 0.0,
        }
    }

    fn sig(v: &[u8]) -> Vec<u8> {
        let mut out = Vec::with_capacity(v.len() * 签名字节);
        for &x in v {
            out.extend(std::iter::repeat(x).take(签名字节));
        }
        out
    }

    #[test]
    fn 无效_纯冻结块_全删() {
        let mut cfg = Cfg::default();
        cfg.skip = 0;
        let n = 60;
        let mut diffs = vec![3.0f32; n];
        for k in 21..40 {
            diffs[k] = 0.08;
        }
        let hud: Vec<HudState> = (0..n).map(|_| h(0.5, 0.6)).collect();
        let sg: Vec<u8> = Vec::new();
        let mut st = vec![FRAME_NORMAL; n];
        for k in 20..40 {
            st[k] = FRAME_AUTO_DEL;
        }
        let segs = build_segments(&mut st, &diffs, &hud, &sg, &cfg);
        assert_eq!(segs.len(), 1);
        assert_eq!((segs[0].start, segs[0].end), (20, 40));
        assert_eq!(segs[0].类型, 段类型::无效);
        assert_eq!((segs[0].keep_head, segs[0].keep_tail), (0, 0));
        assert!(
            st[20..40].iter().all(|s| *s == FRAME_AUTO_DEL),
            "整段保持删除（不施缓冲）"
        );
    }

    #[test]
    fn 无效外壳_双边冻结_全删() {
        let mut cfg = Cfg::default();
        cfg.skip = 0;
        let n = 80;
        let mut diffs = vec![3.0f32; n];
        for k in 21..35 {
            diffs[k] = 0.1;
        }
        for k in 35..43 {
            diffs[k] = 2.5;
        }
        for k in 43..62 {
            diffs[k] = 0.1;
        }
        let hud: Vec<HudState> = (0..n).map(|_| h(0.5, 0.6)).collect();
        let sg: Vec<u8> = Vec::new();
        let mut st = vec![FRAME_NORMAL; n];
        for k in 20..62 {
            st[k] = FRAME_AUTO_DEL;
        }
        let segs = build_segments(&mut st, &diffs, &hud, &sg, &cfg);
        assert_eq!(segs.len(), 1);
        assert_eq!(segs[0].类型, 段类型::无效外壳);
        assert_eq!((segs[0].keep_head, segs[0].keep_tail), (0, 0));
        assert!(
            st[20..62].iter().all(|s| *s == FRAME_AUTO_DEL),
            "全删（含中间行为，不考虑）"
        );
    }

    #[test]
    fn 双边冻结但跨块大跳_归杂鱼缓冲删() {
        let mut cfg = Cfg::default();
        cfg.skip = 0;
        let n = 90;
        let mut diffs = vec![3.0f32; n];
        for k in 21..35 {
            diffs[k] = 0.1;
        }
        for k in 35..43 {
            diffs[k] = 2.5;
        }
        for k in 43..62 {
            diffs[k] = 0.1;
        }
        let hud: Vec<HudState> = (0..n).map(|_| h(0.5, 0.6)).collect();
        let mut v = vec![0u8; n];
        v[62] = 41;
        let sg = sig(&v);
        let mut st = vec![FRAME_NORMAL; n];
        for k in 20..62 {
            st[k] = FRAME_AUTO_DEL;
        }
        let segs = build_segments(&mut st, &diffs, &hud, &sg, &cfg);
        assert_eq!(segs.len(), 1);
        assert_eq!(segs[0].类型, 段类型::杂鱼, "双边冻 + cross 大 → 杂鱼");
        assert_eq!((segs[0].keep_head, segs[0].keep_tail), (4, 4));
        assert!(
            st[20..24].iter().all(|s| *s == FRAME_NORMAL),
            "头缓冲保留"
        );
        assert!(
            st[58..62].iter().all(|s| *s == FRAME_NORMAL),
            "尾缓冲保留"
        );
        assert!(
            st[24..58].iter().all(|s| *s == FRAME_AUTO_DEL),
            "中段删除（不是全删）"
        );
    }

    #[test]
    fn 行为核心_尾无效_核心留缓冲() {
        let mut cfg = Cfg::default();
        cfg.skip = 0;
        let n = 100;
        let mut diffs = vec![3.0f32; n];
        for k in 21..26 {
            diffs[k] = 0.1;
        }
        for k in 27..34 {
            diffs[k] = 2.0;
        }
        for k in 34..80 {
            diffs[k] = 0.1;
        }
        let hud: Vec<HudState> = (0..n).map(|_| h(0.5, 0.6)).collect();
        let sg: Vec<u8> = Vec::new();
        let mut st = vec![FRAME_NORMAL; n];
        for k in 20..80 {
            st[k] = FRAME_AUTO_DEL;
        }
        let segs = build_segments(&mut st, &diffs, &hud, &sg, &cfg);
        assert_eq!(segs.len(), 1);
        assert_eq!(segs[0].类型, 段类型::行为核心);

        assert!(st[20..24].iter().all(|s| *s == FRAME_NORMAL), "核心头缓冲");
        assert!(st[30..34].iter().all(|s| *s == FRAME_NORMAL), "核心尾缓冲");
        assert!(st[24..30].iter().all(|s| *s == FRAME_AUTO_DEL), "核心中段删除");
        assert!(
            st[34..80].iter().all(|s| *s == FRAME_AUTO_DEL),
            "尾无效区全删（不施缓冲）"
        );
    }

    #[test]
    fn 杂鱼_cross大_缓冲删() {
        let mut cfg = Cfg::default();
        cfg.skip = 0;
        let n = 80;
        let mut diffs = vec![3.0f32; n];
        for k in 30..50 {
            diffs[k] = 2.0;
        }
        let hud: Vec<HudState> = (0..n).map(|_| hs(0.5, 0.6, 0.2)).collect();
        let mut v = vec![0u8; n];
        v[50] = 200;
        let sg = sig(&v);
        let mut st = vec![FRAME_NORMAL; n];
        for k in 30..50 {
            st[k] = FRAME_AUTO_DEL;
        }
        let segs = build_segments(&mut st, &diffs, &hud, &sg, &cfg);
        assert_eq!(segs.len(), 1);
        assert_eq!(segs[0].类型, 段类型::杂鱼);
        assert!(st[30..34].iter().all(|s| *s == FRAME_NORMAL), "头缓冲");
        assert!(st[46..50].iter().all(|s| *s == FRAME_NORMAL), "尾缓冲");
        assert!(st[34..46].iter().all(|s| *s == FRAME_AUTO_DEL), "中段删除");
    }

    #[test]
    fn 碎片桥接_短空洞并入() {
        let mut cfg = Cfg::default();
        cfg.skip = 0;
        let n = 60;
        let mut diffs = vec![3.0f32; n];
        for k in 21..39 {
            diffs[k] = 0.1;
        }
        let hud: Vec<HudState> = (0..n).map(|_| h(0.5, 0.6)).collect();
        let sg: Vec<u8> = Vec::new();
        let mut st = vec![FRAME_NORMAL; n];
        for k in 20..30 {
            st[k] = FRAME_AUTO_DEL;
        }
        for k in 33..40 {
            st[k] = FRAME_AUTO_DEL;
        }

        let segs = build_segments(&mut st, &diffs, &hud, &sg, &cfg);
        assert_eq!(segs.len(), 1, "3 帧空洞应桥接成一段");
        assert_eq!((segs[0].start, segs[0].end), (20, 40));
        assert!(
            st[30..33].iter().all(|s| *s == FRAME_AUTO_DEL),
            "空洞帧随段删除（碎散帧不管）"
        );
    }

    #[test]
    fn 按钮候选_成段缓冲删() {
        let mut cfg = Cfg::default();
        cfg.skip = 0;
        let n = 60;
        let mut diffs = vec![3.0f32; n];
        for k in 20..27 {
            diffs[k] = 0.1;
        }
        for k in 27..35 {
            diffs[k] = 2.0;
        }
        for k in 35..40 {
            diffs[k] = 0.1;
        }
        let mut hud: Vec<HudState> = (0..n).map(|_| h(0.5, 0.6)).collect();
        for k in 20..40 {
            hud[k] = h(0.82, 0.20);
        }
        let sg: Vec<u8> = Vec::new();
        let mut st = vec![FRAME_NORMAL; n];
        let segs = build_segments(&mut st, &diffs, &hud, &sg, &cfg);
        assert_eq!(segs.len(), 1);
        assert_eq!((segs[0].start, segs[0].end), (20, 40));
        assert!(st[20..24].iter().all(|s| *s == FRAME_NORMAL), "头缓冲");
        assert!(st[36..40].iter().all(|s| *s == FRAME_NORMAL), "尾缓冲");
        assert!(st[24..36].iter().all(|s| *s == FRAME_AUTO_DEL), "中段删除");
    }

    #[test]
    fn 删除无效开关_关则缓冲() {
        let mut cfg = Cfg::default();
        cfg.删除无效暂停 = false;
        let n = 60;
        let mut diffs = vec![3.0f32; n];
        for k in 21..40 {
            diffs[k] = 0.08;
        }
        let hud: Vec<HudState> = (0..n).map(|_| h(0.5, 0.6)).collect();
        let sg: Vec<u8> = Vec::new();
        let mut st = vec![FRAME_NORMAL; n];
        for k in 20..40 {
            st[k] = FRAME_AUTO_DEL;
        }
        let segs = build_segments(&mut st, &diffs, &hud, &sg, &cfg);
        assert_eq!(segs.len(), 1);
        assert_eq!((segs[0].keep_head, segs[0].keep_tail), (4, 4));
        assert!(st[20..24].iter().all(|s| *s == FRAME_NORMAL), "头缓冲保留");
        assert!(st[36..40].iter().all(|s| *s == FRAME_NORMAL), "尾缓冲保留");
        assert!(st[24..36].iter().all(|s| *s == FRAME_AUTO_DEL));
    }
}

#[cfg(test)]
mod 空输入测试 {
    use super::*;

    #[test]
    fn classify_空输入返回空() {
        let cfg = Cfg::default();
        assert!(classify(&[], &[], &[], &cfg).is_empty());
    }

    #[test]
    fn 结构性误删_空输入为0() {
        assert_eq!(结构性误删(&[], &[], &[], &[]), 0);
    }
}
