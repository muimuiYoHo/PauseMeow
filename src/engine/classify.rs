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

use crate::engine::decode::签名相邻差;
use crate::engine::{hud::HudState, Cfg, Segment, FRAME_AUTO_DEL, FRAME_NORMAL};

/// 逐帧判定，返回四态掩码（只有 NORMAL / AUTO_DEL 两种）
pub fn classify(diffs: &[f32], hud: &[HudState], 签名: &[u8], cfg: &Cfg) -> Vec<u8> {
    let n = diffs.len();
    let mut out = vec![FRAME_NORMAL; n];
    if n == 0 {
        return out;
    }
    let hud_ok = hud.len() == n;
    // 跳帧时 diffs 的非采样帧是继承值 → 严格判据（帧差 < freeze_diff）会漏/错，
    // 段起点整体偏移（实测 +2 帧）。签名逐帧真值 → 用它判「这一帧是不是没动」。
    // **全路径统一**用签名判「没动」（跳帧时 diffs 不可信；skip=0 用签名也更贴语义：
    // 暂停屏的物理特征是「画面与参考帧一致」，不是「相邻两帧差值小」）
    let 签名可用 = 签名.len() >= n * crate::engine::decode::签名字节;
    let 冻 = |i: usize| -> bool {
        if 签名可用 {
            签名相邻差(签名, i).map_or(diffs[i] < cfg.freeze_diff, |d| d < 冻差_相邻)
        } else {
            diffs[i] < cfg.freeze_diff
        }
    };

    // 逐帧三条件
    let cond: Vec<bool> = (0..n)
        .map(|i| {
            if !冻(i) {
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

// ── 暂停类型学（2026-10-19 用户定稿；样本：测试集/漏删率/按类型命名）──
//
// 状态与类型（用户领域规则）：
//   · 游戏 3 状态：观察 / 操作 / 暂停；观察↔操作 = **有无倍速图标**（hud.spd1/spd2），
//     暂停可与两者共存。
//   · 理想三型：**无效**（前后冻结→全删）/ **跳跃**（前后观察·操作状态改变→缓冲）/
//     **行为**（暂停中有操作、帧差不绝对大→缓冲）。
//   · 混合四型：**无效外壳**（两边无效→全删）/ **行为核心** / **跳跃核心**（单边无效
//     →剔除无效侧 + 核心保留缓冲帧）/ **杂鱼**（无冻边→按理想处理）。
// 判定信号：段内活动（diff）、头尾冻结构造（diff）、跨帧对拍（微型签名，见
// `decode::采样签名`）、观察/操作状态（spd，块外最近 ≥3 帧稳定段——单帧读会被
// 转场污染、滑窗读会被更早段落污染，2026-10-19 实测三种读法结论可不同）。
/// 段内「冻结」阈值（相邻帧差 < 此值 = 静止；样本实测：冻结 ≤0.5 / 活动 ≥1.8）
const 冻结差: f32 = 0.6;
/// 签名域「相邻帧差」的**段级**冻结阈值：对应 diffs 域 `冻结差` 0.6（16×9 太粗会
/// 放大噪声，实测 0.3 时冻结判对 96.4% / 活动判对 89% —— 配合「单帧容错」够用）。
const 冻差_相邻_段: f32 = 0.3;
/// 签名域相邻帧差「没动」阈值：严格判据（diffs < freeze_diff 0.05）的签名对应值。
/// 实测 skip=0 金标：diff<0.05 组 sig ≤0.08（p99=0.06/max=0.08）→ 0.12 覆盖 100%。
const 冻差_相邻: f32 = 0.12;
/// 边冻结「无效」门槛下限：某边连续冻结 ≥ 此帧数才算「无效暂停」（否则视为没有）。
/// 实际门槛 = max(缓冲合计, 此值)——keep 默认 4+4=8，S2 头 7 帧因此不算边（与标注吻合）。
const 边门槛_最小: usize = 4;
/// 跨帧对拍三档（签名域；160×90 灰度金标 2.3/8.2/2.9/3.4 → 冻结 ≤5 / 大 ≥20，待实跑校准）
const 交叉_冻结: f32 = 5.0;
const 交叉_大: f32 = 20.0;
/// 观察/操作状态判读阈值：spd = max(spd1,spd2)（观察 ≈0.99 / 操作 ≈0.24）
const 状态_高: f32 = 0.6;
const 状态_低: f32 = 0.4;
/// 候选：暂停屏态 `btn_pause` 下限（战斗 0.53 / 暂停屏 0.80+，取 0.70 分开）
const 跳跃_按钮线: f32 = 0.70;
/// 候选：战斗态 `btn_run`（‖）上限（战斗 0.64 / 暂停屏 0.20，取 0.45 分开）
const 跳跃_运行线: f32 = 0.45;
/// 最短段长的兜底下限（UI 可调，见 `Cfg::min_seg`；1 = 连单帧也删，默认 3）
const 最短段_下限: usize = 1;

/// 段类型学标签（10-19）。用于段列表展示（帧序列标注）与统计。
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

/// 置删（手动标记不动）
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

/// 置留（只还原自动删除；手动标记不动）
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

/// 跨帧对拍：段前帧 s−1 vs 恢复帧 e 的**签名域 MAD**（越小越冻结）。
/// 签名缺失/越界 → None（判定降级为保守缓冲处理）。
fn 对拍统计(签名: &[u8], s: usize, e: usize) -> Option<f32> {
    if s == 0 {
        return None;
    }
    let bs = crate::engine::decode::签名字节;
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

/// 跨屏跳变的签名阈值：进/出暂停屏是**整屏级**变化（diffs 域实测 25~50，
/// 签名域（16×9 块均值）对应 ≥5）。
const 跨屏跳变: f32 = 5.0;

/// 段边界精修：把候选 `[s, e)` 吸附到「画面真正跳变」处（**只在跳帧时用**）。
///
/// 语义：段起点应落在「战斗→暂停屏」那一帧（`签名相邻差(s)` 大），
/// 终点应落在「暂停屏→战斗」那一帧（`签名相邻差(e)` 大）。
/// 跳帧分析时 HUD/帧差的跳过帧是继承值 → 候选边界会晚 1~2 帧（实测整体 +2）。
///
/// **保守规则**：本帧已经有跳变就不动；回看/前探范围内找不到跳变也不动；
/// 不回退到上一段终点之前（`下界`）。宁可不动，不要改错。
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

/// 单帧观察/操作标注：Some(true)=观察（倍速图标在）/ Some(false)=操作 / None=中间带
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

/// 段前状态：块外往回找**最近 ≥3 帧的稳定段**（10-19 口径）。搜索半径 25 帧。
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

/// 段后状态（同 [`状态_前`]，向前搜索）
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

/// 把候选暂停块切成段，按类型学处置（2026-10-19 重写，替换旧「无效 ≤2×缓冲 /
/// 跳跃双边界大跳」两规则）。
///
/// 1. **候选** = 严格判据 AUTO_DEL ∪ 按钮位移块（btn_pause≥0.70 且 btn_run≤0.45）；
/// 2. **碎片桥接**：候选之间的非暂停空洞 < 缓冲帧 时并入同一段（段内碎散帧不管）；
/// 3. **逐段判定**（信号：头/尾冻长 A/B、段内活动数、跨帧对拍 cross、前后状态）：
///    · A、B 双双 ≥ 边门槛 → **无效外壳 / 无效** → 全删（不施缓冲）；
///    · cross 冻结且段内无活动 → **无效** → 全删；
///    · 单边 ≥ 门槛 → **行为核心 / 跳跃核心** → 无效侧全删 + 核心头尾留缓冲；
///    · 其余 → 状态变 = **跳跃** / cross 大 = **杂鱼** / 否则 = **行为** → 缓冲删。
///
/// 开关语义（两个「分析设置」开关）：
/// * `删除无效暂停`：控制全部「全删」行为（无效/无效外壳/核心剔除）；关 = 一律缓冲。
/// * `跳跃暂停反向缓冲`：控制按钮候选接入与缓冲处置；关 = 仅严格块、一律缓冲。
pub fn build_segments(
    states: &mut [u8],
    diffs: &[f32],
    hud: &[HudState],
    签名: &[u8],
    cfg: &Cfg,
) -> Vec<Segment> {
    // 校准口（2026-10-18，保留）：`ZT_NO_INVALID=1` / `ZT_NO_JUMP=1`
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
    let 碎片上限 = keep_h.max(keep_t).max(1); // 「<缓冲帧」的碎散空洞桥接
    let hud_ok = hud.len() == n;
    // 签名可用 = 每帧都有一份 16×9 签名（合并链/段版/GPU 三路都会采；两遍路径为空）。
    // **全路径统一**（跳帧时 diffs 是继承值不可信；skip=0 也统一用同一口径，
    // 否则两套口径给的分类不一致——实测同一块 skip=0 判「行为核心」skip=2 判「无效」）。
    let 签名可用 = 签名.len() >= n * crate::engine::decode::签名字节;
    // 阈值标定口（`ZT_SIG_DUMP=<csv>`）：把「diffs（含继承）vs 签名相邻差」逐帧落盘，
    // 用来校准 `冻差_签名`（一次性诊断，默认不产出文件）。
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

    // ① 候选 + ② 连通/桥接 + ③ 逐段判定
    let 收集候选 = |states: &[u8], i: usize| -> bool {
        states[i] == FRAME_AUTO_DEL
            || (跳暂停 && hud_ok && hud[i].btn_pause >= 跳跃_按钮线 && hud[i].btn_run <= 跳跃_运行线)
    };
    let mut i = 0usize;
    let mut 上段止 = 0usize; // 上一段的终点（精修下界，防止边界回退吃到上一段）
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
                e = g; // 空洞 < 缓冲帧 → 桥接并入
            } else {
                break;
            }
        }
        i = e;

        // ── 报告信号 ──
        let len = e - s;
        // 最短段长（UI「最短段长」，帧数；默认 3 防单帧噪声）——比它短的候选段还原
        if len < cfg.min_seg.max(最短段_下限) {
            置为保留(states, s, e);
            continue;
        }
        // 段边界精修（2026-10-19，跳帧专用）：HUD/帧差的跳过帧是继承值 → 候选边界
        // 可能晚 1~2 帧（实测段起点整体偏 +2）。签名逐帧真值 → 把边界吸附到
        // 「画面真正跳变」的那一帧。保守规则：本帧已有跳变就不动；找不到跳变也不动。
        let (s, e) = if cfg.skip > 0 && 签名可用 {
            精修边界(s, e, 签名, n, 4, 上段止)
        } else {
            (s, e)
        };

        let len = e - s; // 精修后重算（上面的 len 是精修前）

        // 冻长/活动（2026-10-19 跳帧修正）：跳帧分析时 `diffs` 的非采样帧是继承值，
        // 拿它数会把冻结带和活动数全算错（实测默认 skip=2 时分类整体跑偏）。
        // 签名是逐帧真值 → 用「签名相邻帧差」判冻结，并**容忍单帧噪声**：
        // 16×9 太粗，实测 3.6% 的冻结帧仍会被判成活动；连续 2 帧才算断（真实活动区
        // 一定是连续多帧，单帧断裂只会是噪声）。也试过「与段首/段尾距离」——
        // 对缓慢变化太敏感（s2 尾冻从 97 掉到 52，保留位置全错）。
        let 冻 = |k: usize| -> bool {
            if 签名可用 {
                签名相邻差(签名, k).map_or(diffs.get(k).copied().unwrap_or(0.0) < 冻结差, |d| {
                    d < 冻差_相邻_段
                })
            } else {
                diffs.get(k).copied().unwrap_or(0.0) < 冻结差
            }
        };
        // A：段头往内数「连续冻结」；允许中间夹 1 帧活动（噪声），连续 2 帧活动才算断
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
                // 噪声帧只「不打断」，**不计入 A**（计入会把 s2 的头冻 7 算成 8 → 单边变双边）
            }
            k += 1;
        }
        // B：段尾往内数（同规则）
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
                // 同上：噪声帧不计入 B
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
            // 调试口（ZT_SEG_DEBUG=1）：逐段信号+判定（stderr，阈值校准用）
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

        // ── 判定树 ──
        // 「两边都冻结」还要**跨块对拍也冻结**才算无效外壳：A/B 只是段内相邻帧的
        // 静止度，若中间真发生了跳跃（cross 大），它就不是「两边都没做事」，
        // 而是混乱块 → 按杂鱼（缓冲删）处理。实测 3032（A=8 B=12 cross=41.5）、
        // 1875（A=21 B=8 cross=30.6）正是这类——旧逻辑会把它们整段删掉。
        let 双边冻 = a >= 边门槛 && b >= 边门槛;
        if 删无效 && 双边冻 && cross.map_or(true, |c| c <= 交叉_冻结) {
            // 无效外壳：两边都是没做事的冻结——不考虑中间，直接全删
            置为删除(states, s, e);
            缓推(&mut segs, if act == 0 { 段类型::无效 } else { 段类型::无效外壳 }, 0, 0);
            continue;
        }
        if 删无效 && act == 0 && cross.map_or(false, |c| c <= 交叉_冻结) {
            // 前后冻结且段内无活动 → 无效（全删）
            置为删除(states, s, e);
            缓推(&mut segs, 段类型::无效, 0, 0);
            continue;
        }
        if 删无效 && !双边冻 && (a >= 边门槛 || b >= 边门槛) {
            // 混合核心：单边无效 → 剔除无效侧（全删）+ 核心头尾保留缓冲帧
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
        // 其余（无冻边 / 双边冻但 cross 大 / 开关降级）→ 理想三型 + 杂鱼，一律缓冲删
        // ⚠️ 段长 ≤ 头尾缓冲合计时，缓冲会盖满整段 → **一帧都删不掉**。
        //    这种段不记录（否则时间轴上有个段、导出却什么都没剪，统计也虚高）。
        //    实测通用-1：11 个 ≤8 帧的段里 3 个（2 行为 + 1 跳跃）正是这种。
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

/// 结构性误删计数（唯一口径，GUI 统计与 --bench 共用）。
///
/// 2026-10-19 按类型学重定（旧口径「删除帧里帧差 ≥ 0.5」会把设计意图全报成误删）：
/// * **段外**被删（帧差 ≥ 0.5）→ 一定错；
/// * **无效类**段内出现明显活动（帧差 ≥ 3.0，远超冻结差 0.6）→ 判据错；
/// * 其余类型的删除皆属设计意图（段首入口跳变 / 中段内容 / 核心无效侧）。
pub fn 结构性误删(diffs: &[f32], states: &[u8], segments: &[Segment], 签名: &[u8]) -> usize {
    let n = diffs.len().min(states.len());
    // 「明显活动」用签名判（跳帧时 diffs 的继承值虚高，会把设计意图误报成误删：
    // 实测 skip=2 时 650 帧 diffs≥3 全是继承值，其中 16 帧被误报）
    let 签名可用 = 签名.len() >= n * crate::engine::decode::签名字节;
    let 明显活动 = |i: usize| -> bool {
        if 签名可用 {
            签名相邻差(签名, i).map_or(diffs[i] >= 3.0, |d| d >= 1.5)
        } else {
            diffs[i] >= 3.0
        }
    };
    (0..n)
        .filter(|&i| {
            if !matches!(states[i], FRAME_AUTO_DEL | crate::engine::FRAME_MANUAL_DEL) {
                return false;
            }
            let d = diffs[i];
            match segments.iter().find(|s| i >= s.start && i < s.end) {
                None => d >= 0.5,
                Some(s) => match s.类型 {
                    // 段首帧 = 「进入暂停屏」的跳变帧（实测 25~33），删它是设计意图
                    段类型::无效 => i > s.start && 明显活动(i),
                    _ => false,
                },
            }
        })
        .count()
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

pub fn stats(
    diffs: &[f32],
    hud: &[HudState],
    states: &[u8],
    segments: &[Segment],
    签名: &[u8],
    cfg: &Cfg,
) -> Stats {
    let n = diffs.len();
    let is_del = |s: u8| s == FRAME_AUTO_DEL || s == crate::engine::FRAME_MANUAL_DEL;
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
    use crate::engine::decode::签名字节;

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
    /// 造签名：第 i 帧全部填 v[i]（对拍 MAD = 两帧 v 之差的绝对值）
    fn sig(v: &[u8]) -> Vec<u8> {
        let mut out = Vec::with_capacity(v.len() * 签名字节);
        for &x in v {
            out.extend(std::iter::repeat(x).take(签名字节));
        }
        out
    }

    /// 无效·纯冻结块（理想-无效，样本 1/3 形态）：全删、keep=0、类型=无效
    #[test]
    fn 无效_纯冻结块_全删() {
        let mut cfg = Cfg::default();
        cfg.skip = 0; // 这些用例构造的是逐帧 diffs（签名域路径见「跳帧_」测试）
        let n = 60;
        let mut diffs = vec![3.0f32; n];
        for k in 21..40 {
            diffs[k] = 0.08; // 段内全冻（入口帧 20 是大跳变）
        }
        let hud: Vec<HudState> = (0..n).map(|_| h(0.5, 0.6)).collect();
        let sg: Vec<u8> = Vec::new(); // 空签名 → 判定退回 diffs 口径（这些用例只验结构）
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

    /// 无效外壳：两边冻结 ≥ 门槛、中间有行为 → 不考虑中间直接全删
    #[test]
    fn 无效外壳_双边冻结_全删() {
        let mut cfg = Cfg::default();
        cfg.skip = 0; // 这些用例构造的是逐帧 diffs（签名域路径见「跳帧_」测试）
        let n = 80;
        let mut diffs = vec![3.0f32; n];
        for k in 21..35 {
            diffs[k] = 0.1; // 头冻 14
        }
        for k in 35..43 {
            diffs[k] = 2.5; // 中间行为
        }
        for k in 43..62 {
            diffs[k] = 0.1; // 尾冻 19
        }
        let hud: Vec<HudState> = (0..n).map(|_| h(0.5, 0.6)).collect();
        let sg: Vec<u8> = Vec::new(); // 空签名 → 判定退回 diffs 口径（这些用例只验结构）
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

    /// 双边冻但 cross 大（混乱块——实测 3032 A=8/B=12/cross=41.5、1875 A=21/B=8/cross=30.6）
    /// → 不得判「无效外壳」全删，按杂鱼缓冲删（只保留头尾缓冲帧）
    #[test]
    fn 双边冻结但跨块大跳_归杂鱼缓冲删() {
        let mut cfg = Cfg::default();
        cfg.skip = 0; // 这些用例构造的是逐帧 diffs（签名域路径见「跳帧_」测试） // keep 4+4 → 边门槛 8
        let n = 90;
        let mut diffs = vec![3.0f32; n];
        for k in 21..35 {
            diffs[k] = 0.1; // 头冻 14
        }
        for k in 35..43 {
            diffs[k] = 2.5; // 中间行为
        }
        for k in 43..62 {
            diffs[k] = 0.1; // 尾冻 19
        }
        let hud: Vec<HudState> = (0..n).map(|_| h(0.5, 0.6)).collect();
        let mut v = vec![0u8; n];
        v[62] = 41; // 块后帧 → cross = |0−41| = 41（跨块大跳）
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

    /// 行为核心（样本 2 形态）：尾侧无效 → 尾无效区全删 + 核心头尾留缓冲
    #[test]
    fn 行为核心_尾无效_核心留缓冲() {
        let mut cfg = Cfg::default();
        cfg.skip = 0; // 这些用例构造的是逐帧 diffs（签名域路径见「跳帧_」测试）
        let n = 100;
        let mut diffs = vec![3.0f32; n];
        for k in 21..26 {
            diffs[k] = 0.1; // 头冻 5（< 门槛 8，不算边）
        }
        for k in 27..34 {
            diffs[k] = 2.0; // 中间行为
        }
        for k in 34..80 {
            diffs[k] = 0.1; // 尾冻 46（≥ 门槛 → 尾侧无效）
        }
        let hud: Vec<HudState> = (0..n).map(|_| h(0.5, 0.6)).collect();
        let sg: Vec<u8> = Vec::new(); // 空签名 → 判定退回 diffs 口径（这些用例只验结构）
        let mut st = vec![FRAME_NORMAL; n];
        for k in 20..80 {
            st[k] = FRAME_AUTO_DEL;
        }
        let segs = build_segments(&mut st, &diffs, &hud, &sg, &cfg);
        assert_eq!(segs.len(), 1);
        assert_eq!(segs[0].类型, 段类型::行为核心);
        // 核心 = [20, 80−46) = [20, 34)：头缓冲 [20,24)、尾缓冲 [30,34)
        assert!(st[20..24].iter().all(|s| *s == FRAME_NORMAL), "核心头缓冲");
        assert!(st[30..34].iter().all(|s| *s == FRAME_NORMAL), "核心尾缓冲");
        assert!(st[24..30].iter().all(|s| *s == FRAME_AUTO_DEL), "核心中段删除");
        assert!(
            st[34..80].iter().all(|s| *s == FRAME_AUTO_DEL),
            "尾无效区全删（不施缓冲）"
        );
    }

    /// 杂鱼：无冻边、状态不变、cross 大 → 缓冲删（保留头尾缓冲帧）
    #[test]
    fn 杂鱼_cross大_缓冲删() {
        let mut cfg = Cfg::default();
        cfg.skip = 0; // 这些用例构造的是逐帧 diffs（签名域路径见「跳帧_」测试）
        let n = 80;
        let mut diffs = vec![3.0f32; n];
        for k in 30..50 {
            diffs[k] = 2.0; // 段内首尾都活动（无冻边）
        }
        let hud: Vec<HudState> = (0..n).map(|_| hs(0.5, 0.6, 0.2)).collect(); // 前后都"操作"态
        let mut v = vec![0u8; n];
        v[50] = 200; // cross = 200 → 大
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

    /// 碎片桥接：两块之间 <缓冲帧 的非暂停空洞 → 并入同一段（10-19 用户规则）
    #[test]
    fn 碎片桥接_短空洞并入() {
        let mut cfg = Cfg::default();
        cfg.skip = 0; // 这些用例构造的是逐帧 diffs（签名域路径见「跳帧_」测试）
        let n = 60;
        let mut diffs = vec![3.0f32; n];
        for k in 21..39 {
            diffs[k] = 0.1;
        }
        let hud: Vec<HudState> = (0..n).map(|_| h(0.5, 0.6)).collect();
        let sg: Vec<u8> = Vec::new(); // 空签名 → 判定退回 diffs 口径（这些用例只验结构）
        let mut st = vec![FRAME_NORMAL; n];
        for k in 20..30 {
            st[k] = FRAME_AUTO_DEL;
        }
        for k in 33..40 {
            st[k] = FRAME_AUTO_DEL;
        }
        // 30..33 = 3 帧空洞（< 缓冲帧 4）
        let segs = build_segments(&mut st, &diffs, &hud, &sg, &cfg);
        assert_eq!(segs.len(), 1, "3 帧空洞应桥接成一段");
        assert_eq!((segs[0].start, segs[0].end), (20, 40));
        assert!(
            st[30..33].iter().all(|s| *s == FRAME_AUTO_DEL),
            "空洞帧随段删除（碎散帧不管）"
        );
    }

    /// 按钮候选：hud 位移块（states 全 NORMAL，严格判据没抓到）→ 照样成段缓冲删
    #[test]
    fn 按钮候选_成段缓冲删() {
        let mut cfg = Cfg::default();
        cfg.skip = 0; // 这些用例构造的是逐帧 diffs（签名域路径见「跳帧_」测试）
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
            hud[k] = h(0.82, 0.20); // 暂停屏态
        }
        let sg: Vec<u8> = Vec::new(); // 空签名 → 判定退回 diffs 口径（这些用例只验结构）
        let mut st = vec![FRAME_NORMAL; n]; // 严格判据没抓到（低保真素材）
        let segs = build_segments(&mut st, &diffs, &hud, &sg, &cfg);
        assert_eq!(segs.len(), 1);
        assert_eq!((segs[0].start, segs[0].end), (20, 40));
        assert!(st[20..24].iter().all(|s| *s == FRAME_NORMAL), "头缓冲");
        assert!(st[36..40].iter().all(|s| *s == FRAME_NORMAL), "尾缓冲");
        assert!(st[24..36].iter().all(|s| *s == FRAME_AUTO_DEL), "中段删除");
    }

    /// 开关：删除无效暂停=off → 无效块也不全删（回缓冲行为）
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
        let sg: Vec<u8> = Vec::new(); // 空签名 → 判定退回 diffs 口径（这些用例只验结构）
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

/// 空输入边界（真实流程永远先用帧数挡，但纯函数本身也不该崩）。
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

