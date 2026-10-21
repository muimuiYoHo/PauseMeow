//! 编码器/直通能力探测与直通导出（从 export.rs 拆出）。
//! 只做"本机能不能直通/该选谁"的判断；真正的导出流程在 mod.rs。

use super::*;
use crate::engine::Shared;
use crate::log_codes as 码;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

/// `ffmpeg -encoders` 实测编码器在不在。
pub(super) fn 判断编码器是否可用(ffmpeg: &str, 名: &str) -> bool {
    static 记: std::sync::OnceLock<Mutex<std::collections::HashSet<String>>> =
        std::sync::OnceLock::new();
    let 缓存 = 记.get_or_init(|| Mutex::new(std::collections::HashSet::new()));
    // ⚠️ 缓存键必须带 ffmpeg 路径 —— 「ffmpeg 优先 mui」后同机可能有多个引擎
    //    （mui 有 nvenc 没 libx264；完整版有全套），按名字混存会互相污染。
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
            // 行首是 ` V..... libx264   ...` / ` V..... h264_nvenc ...`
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

/// 在「期望编码器 + 回退链」里选一个**真的存在**的编码器；
/// 若当前引擎全不可用 → 遍历其他候选 ffmpeg（完整版）换一把再试。
///
/// `(使用的 ffmpeg 路径, 选中的编码器名)`；全都不可用时维持原降级
/// (`libx264`)，让 ffmpeg 自己报「Unknown encoder」——错误信息是最清楚的。
pub(super) fn 选编码器(ffmpeg: &str, 期望名: &'static str) -> (String, &'static str) {
    let 链: Vec<&'static str> = std::iter::once(期望名)
        .chain(取回退链(期望名).iter().copied())
        .collect();
    if let Some(n) = 链.iter().copied().find(|n| 判断编码器是否可用(ffmpeg, n)) {
        return (ffmpeg.to_string(), n);
    }
    // 当前引擎连回退链都全挂 → 换其他候选（ffmpeg_setup 的候选链：mui 优先序，
    // 完整版在后面）里第一个有货的。
    for c in crate::engine::ffmpeg_setup::收集候选("") {
        if c == "ffmpeg" || c == ffmpeg || !std::path::Path::new(&c).exists() {
            continue;
        }
        if let Some(n) = 链.iter().copied().find(|n| 判断编码器是否可用(&c, n)) {
            码::记日志(码::导出引擎切换, format!("所选编码器（{期望名}）当前引擎没有 —— 已切换引擎：{c}"));
            return (c, n);
        }
    }
    (ffmpeg.to_string(), "libx264")
}

/// 引擎是否具备「重编码 / 剪辑链」必需的滤镜：`setpts` / `fps` / `trim` /
/// `concat` / `atrim`。
///
/// 2026-10-17 实锤：mui（min 构建）**一个都没有**（`-filters` 清单里只有
/// aformat/format/scale 等分析链件）——滤镜脚本在它上面解析失败、报错极其
/// 误导（`No option name near 'PTS-STARTPTS'`）。导出链因此必须在开跑前
/// 升到完整版引擎（主流程 `导出一块` 入口处接线）。
/// 缓存键带 ffmpeg 路径（同机多引擎不串味），与 [`有直通能力`] 同款模式。
pub(super) fn 有导出滤镜能力(ffmpeg: &str) -> bool {
    static 记: std::sync::OnceLock<Mutex<std::collections::HashMap<String, bool>>> =
        std::sync::OnceLock::new();
    let 缓存 = 记.get_or_init(|| Mutex::new(std::collections::HashMap::new()));
    if let Ok(g) = 缓存.lock() {
        if let Some(v) = g.get(ffmpeg) {
            return *v;
        }
    }
    // `-filters` 输出行第二列 = 名字（与 `有直通能力` 同解析口径）。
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

/// 引擎是否具备「直通链」所需的两件能力：`showinfo` 滤镜 + `concat` 解复用器。
///
/// * `showinfo` —— [`关键帧时刻`] 的关键帧核对（`-skip_frame nokey` + 解析输出）；
/// * `concat` —— [`直通导出`] 的片段拼接（`-f concat -c copy`）。
///
/// 「ffmpeg 优先 mui」后 mui（min 构建）**两者都缺** → 关键帧表恒空 → 直通与
/// 吸附静默失效（2026-10-15 B86 实锤：导出日志永远「没有全部落在关键帧上」）。
/// 缓存键带 ffmpeg 路径（同机多引擎不串味），与 [`编码器可用`] 同款模式。
pub(super) fn 有直通能力(ffmpeg: &str) -> bool {
    static 记: std::sync::OnceLock<Mutex<std::collections::HashMap<String, bool>>> =
        std::sync::OnceLock::new();
    let 缓存 = 记.get_or_init(|| Mutex::new(std::collections::HashMap::new()));
    if let Ok(g) = 缓存.lock() {
        if let Some(v) = g.get(ffmpeg) {
            return *v;
        }
    }
    // 输出行格式：`-filters` → ` ... showinfo   V->V   ...`；`-demuxers` →
    // ` D  concat   ...` —— 都是「第二列 = 名字」。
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

/// 在「当前引擎 + 候选链」（ffmpeg_setup，mui 优先序、完整版在后）里找第一个
/// 满足能力的引擎；返回 `None` = 全都没有。各能力探测自带缓存（同机多引擎不串味）。
pub(super) fn 寻找引擎<F: Fn(&str) -> bool>(ffmpeg: &str, 会: F) -> Option<String> {
    if 会(ffmpeg) {
        return Some(ffmpeg.to_string());
    }
    for c in crate::engine::ffmpeg_setup::收集候选("") {
        if c == "ffmpeg" || c == ffmpeg || !std::path::Path::new(&c).exists() {
            continue;
        }
        if 会(&c) {
            return Some(c);
        }
    }
    None
}

/// 直通路径的专用引擎：找有直通能力（showinfo + concat）的。
/// 全都没有 → `None` = 跳过直通与吸附（走重编码，宁慢勿错）。
///
/// 直通与「编码器选择」是**两个独立的引擎决策**：直通全程 `-c copy` 不碰编码器
/// （GPU 编码 nvenc 会留在 mui，直通却要完整版），各走各的互不牵连。
pub(super) fn 直通引擎(ffmpeg: &str) -> Option<String> {
    寻找引擎(ffmpeg, 有直通能力)
}

/// 逐区间 `-c copy` 抽片段 → concat → 音频复制流剪接 → 混流。**全程零重编码。**
///
/// 1. 每区间一条 `-ss/-to -c copy -an`（**不带 `-avoid_negative_ts`** ——
///    加了它每段 PTS 都从 0 起，concat 反而对不齐；Python 版实测过）
/// 2. `-f concat -c copy` 拼视频
/// 3. 音频走 `剪音频`（**先试复制流**，不行才回退 AAC 重编），最后 `-c copy` 混流
///    （**不用 `-shortest`**，见模块头结论 ③）
///
/// 旧版这一步的音频是 `atrim + concat` → 恒定重编 AAC 192k；现在默认也走复制流，
/// 于是「关键帧直通」这条路径终于是**真正意义上的无损**（视频与音频都没动过）。
pub(super) fn 直通导出(
    共享状态: &Arc<Mutex<Shared>>,
    ffmpeg: &str,
    参: &选项,
    目录: &Path,
    源有音频: bool,
    键: &[f32],
) -> Result<String, String> {
    let 暂 = 生成暂存名(&参.输出);

    // ① 逐区间抽视频
    let mut 片段: Vec<PathBuf> = Vec::new();
    for (i, (s, e)) in 参.区间.iter().enumerate() {
        if let Ok(mut g) = 共享状态.lock() {
            g.stage = crate::log_text::阶段_导出抽片段(i + 1, 参.区间.len());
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
        // `-ss 0` 省略不写：0 不需要 seek，且部分容器（flv，无关键帧索引）的
        // 输入 seek 落点不可预测 —— 实测 `-ss 0` 会落到第二个关键帧、丢头部
        // 内容（见《flv直通丢帧调查-2026-10-15.md》）。
        //
        // > 0 时用**关键帧表的精确时刻**（而不是「帧号 / fps」换算）：帧号取整
        // 会让目标落在关键帧时刻之前一点点，BACKWARD seek 于是退到**前一个
        // 关键帧**、整段多出 1 个 GOP —— B94 实测期望 4445 帧、实际 4508 帧
        // （多 2.1s），而多出的视频头会与按秒剪的音频错位。加半帧余量保证
        // 「≤ 目标的最近关键帧」就是它自己（半帧远小于任何 GOP）。
        let 目标秒 = if *s > 0 {
            let 帧秒 = *s as f64 / 参.fps as f64;
            let 半帧 = 0.5 / 参.fps as f64;
            // ① 该起点对应的关键帧精确时刻（找不到就退回帧号换算）。
            let 容差 = 1.0 / 参.fps as f64 + 1e-6;
            let 键秒 = 键
                .iter()
                .map(|k| *k as f64)
                .find(|k| (*k - 帧秒).abs() <= 容差)
                .unwrap_or(帧秒);
            // ② seek 目标要**越过**关键帧时刻一段余量：
            //    容器「样本时间轴」与「理想 N/fps 时间轴」常有漂移（edit list、
            //    错乱的 composition offset、双倍帧间隔……）——B94 实测某素材从
            //    52s 起漂移超半帧、900s 处近 1 秒；目标不足时 BACKWARD seek 会
            //    退到**前一个关键帧**（整段多 1 个 GOP、与按秒剪的音频错位）。
            //    1.05s 余量实测覆盖 4s~900s 全部落点测试；但不能越过「下一个
            //    关键帧」（否则 seek 直接跳到它），用键表封顶。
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
            // ★ 数帧（校验用）：seek 落点漂移会让片段丢帧/多帧，帧数对不上
            //   `(e - s)` 就否决直通（调用方回退重编码）。
            "-progress".into(),
            "pipe:1".into(),
            p.to_string_lossy().into_owned(),
        ]);
        let 实际帧 = 跑_数帧(ffmpeg, &a, 共享状态, 期望帧)?;
        码::记日志(码::导出进度快照, format!(
                "抽片段 {}/{}：起 {:.4}s（帧 {s}）· 期望 {期望帧} 帧 · 实际 {实际帧} 帧",
                i + 1,
                参.区间.len(),
                目标秒,
            ));
        // 容差 ±4 帧：正常「边界抖动」（-ss/-to 取整、B 帧重排、时间戳错乱素材
        // 的停止边界）可达 3~4 帧；而「seek 落错关键帧」是整 GOP 级（≥30 帧）
        // 的差异——两者量级悬殊，±4 足以区分。
        if 实际帧.abs_diff(期望帧) > 4 {
            let _ = std::fs::remove_file(&p);
            return Err(format!(
                "抽片段 {} 帧数校验失败：期望 {期望帧}，实际 {实际帧}（seek 落点不可信）",
                i + 1
            ));
        }
        片段.push(p);
    }

    // ② concat 拼视频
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

    // 源无音频 / 完整导出模式（音频独立成文件）→ 视频无声直搬，跳过剪音频与混流。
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

    // ③ 音频：**复制流**剪接（不行才回退 AAC 重编）
    let (音频, 复制流) = 剪切音频(共享状态, ffmpeg, 参, 目录, &暂)?;

    // ④ 混流（不用 -shortest；两端都是 `-c copy`）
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
