//! 音频：复制流剪接、兜底重编、完整音频导出、混流（从 export.rs 拆出）。
//! 原则：能复制就复制（-c:a copy），装不进目标容器才重编并说明原因。

use super::*;
use crate::engine::Shared;
use crate::log_codes as 码;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

/// 音频中间容器。**必须挑一个什么编解码都能装的**：源音频可能是
/// aac / opus / ac3 / flac / pcm…，`.mka`（Matroska 音频）全都能装，
/// 而 `.m4a` 只认 AAC 一族 —— 用错了会在抽第一段时就报错。
pub(super) const 音频中间容器: &str = "mka";

/// 源里有没有音频轨。
///
/// 照抄 Python 版 `_has_audio_stream`：`-map 0:a:0 -frames:a 1 -f null -`，
/// 能跑通就有音频。**不解析 `Stream #0:1: Audio` 那种文本** —— 不同 ffmpeg
/// 版本的措辞不一样（`Audio:` / `Audio: aac`），实测踩过。
///
/// ⚠️ **必须带 `-c:a copy`**（2026-10-15 B86 踩坑）：不带时 null 输出端会
/// 给音频配 `pcm_s16le` 编码器 —— mui（min 构建）没有 pcm 链，**源明明有音轨
/// 也退出码非 0** → 误判「源无音频」→ 导出静默丢音轨换静音。加 `-c:a copy`
/// 后流复制绕过编解码器，mui/完整版三案（有音频×2 / 无音频）实测全对。
pub fn 有音频(ffmpeg: &str, 视频: &str) -> bool {
    Command::new(ffmpeg)
        .args(["-hide_banner", "-loglevel", "error", "-nostdin"])
        .args([
            // `0:a`（全部音频轨）——只要任意一轨存在就能跑通；无任何音频轨时
            // map 匹配不到流 → 非 0 退出 → false。「多音轨是视频内容」（用户定）。
            "-i", 视频, "-map", "0:a", "-frames:a", "1", "-c:a", "copy", "-f", "null", "-",
        ])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

/// 音频**复制流**剪接：逐区间 `-c:a copy` 抽片段 → `concat -c copy` 拼成整条。
///
/// 这是「除了工具改的视频，其他东西一律复制流」的落地点。
///
/// ⚠️ 三条要点：
/// 1. **`-ss` 要放两次**：`-ss (目标−预跑)` 在 `-i` **之前**（输入 seek，便宜），
///    再补一个 `-ss 预跑` 在 `-i` **之后**（输出 seek，精确）。
///
///    只放输入 seek 是**错的**：实测每段会多带约 **2.09 s** —— 因为 `-c:a copy`
///    的输入 seek 只能落到解复用器给的最近 seek 点上（本素材的粒度就是 ~2.1 s），
///    到达目标之前那一段**不会**被丢掉，于是 16 段累计多出 24 s 音频，
///    成品容器时长比视频长 24 s（实测 30:50.5 vs 30:26.7）。
///    只放输出 seek 是准的（实测 8.000 s 分毫不差），但它必须从文件头读起
///    逐包丢弃，实测每段 0.22 s —— 区间一多就顶不住。
///    两个一起用：输入 seek 负责「便宜」，输出 seek 负责「把多带的丢掉」。
///    实测 `-ss 1500 -t 8` 组合后 **8.000 s / 0.07 s**，两边都拿满。
/// 2. 用 `-t <时长>` 而**不是** `-to <绝对秒>`：`-ss` 已经把时间轴挪过了，
///    `-to` 的语义跟着变，`-t` 没有歧义。
/// 3. **`-map 0:a`（全部音频轨）**：多音轨是视频内容的一部分，必须保留
///    （2026-10-15 用户定）。每条片段都带同样多的轨 → concat 流数一致；
///    混流端对应 `-map 1:a`。完整导出模式（音频独立成文件）不走这里。
///
/// 收尾还有一道**自检**（见 `容器时长秒`）：拼好的音频时长与「保留区间应有总长」
/// 差超过 0.5 s 就报错退回重编 —— 静音轨听不出来，只能靠量。
///
/// 返回 `Err(原因)` 表示复制流这条路走不通（编码器/容器不兼容等），
/// 由 `剪音频` 回退到 AAC 重编 —— **能复制就复制，不能才压**。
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
            g.stage = crate::log_text::阶段_导出剪音频(i + 1, 共);
        }
        let 时长 = (*e - *s) as f64 / 参.fps as f64;
        if 时长 <= 0.0 {
            continue;
        }
        let 起 = *s as f64 / 参.fps as f64;
        // 输入 seek 提前量：要盖过解复用器的 seek 粒度（本素材实测 ~2.1 s）。
        // 提前量本身不花钱（输入 seek 是常数开销），给足一点更稳。
        let 预跑 = 起.min(10.0);
        let 输入起 = 起 - 预跑;
        let p = 目录.join(format!("{暂}.zca{i:04}.{音频中间容器}"));
        let mut a: Vec<String> = Vec::new();
        // `-ss 0` 省略不写（同抽片段：0 不需要 seek；flv 等容器对输入 seek 的
        // 落点不可预测，无谓的 seek 反而可能丢内容）。
        if 输入起 > 1e-9 {
            a.push("-ss".into());
            a.push(format!("{输入起:.6}"));
        }
        a.push("-i".into());
        a.push(参.视频.clone());
        if 预跑 > 1e-9 {
            // ★ 输出 seek：把输入 seek 多带进来的那段丢掉。少了这一行，
            //   每段会多出约 2.1 s（见函数头第 1 条）。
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
    // 期望总长 = 保留区间应有的音频秒数（自检基准）
    let 期望时长: f64 = 参.区间.iter().map(|(s, e)| (*e - *s) as f64 / 参.fps as f64).sum();
    // 只有一段就不用 concat 了（常见于短素材）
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

/// 探一个媒体文件的**容器时长**（秒）。只读头部、不解码 —— 一次约 50 ms。
///
/// ffmpeg 在「没有指定输出」时会返回非 0 退出码，但信息都在 stderr 里，
/// 所以这里不看退出码，只看 `Duration: HH:MM:SS.ss` 那一行。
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

/// 复制流剪接的**自检**：音频总长跟「保留区间应有的总长」对不上就报错。
///
/// 为什么非要有这一步：音轨可能是**纯静音**（本仓库的测试素材就是），
/// 时长错了耳朵听不出来、波形也看不出来，只能靠量。
/// 对不上就返回 Err，让 `剪音频` 退回 AAC 重编（那条路是采样精确的）。
pub(super) fn 核对时长(ffmpeg: &str, p: &Path, 期望: f64) -> Result<(), String> {
    let Some(实) = 容器时长秒(ffmpeg, p) else {
        return Ok(()); // 探不到就别拦着，宁可放过
    };
    if (实 - 期望).abs() > 0.5 {
        return Err(format!(
            "复制流剪接后音频 {实:.2}s，与保留区间应有的 {期望:.2}s 差 {:.2}s（>0.5s）",
            实 - 期望
        ));
    }
    Ok(())
}

/// 音频**重编**剪接（**只用作出错兜底**）：`atrim` 逐区间切 → concat → AAC 192k。
///
/// 这就是改造前的默认行为，现在只在 `音频复制流剪接` 失败时才走。
/// 保留它是为了「宁可压一下也别导不出来」—— 但那不该是常态，所以调用方会打日志。
pub(super) fn 剪音频_重编(
    共享状态: &Arc<Mutex<Shared>>,
    ffmpeg: &str,
    参: &选项,
    目录: &Path,
    暂: &str,
) -> Result<PathBuf, String> {
    let 脚本 = 目录.join(format!("{暂}.zaud.txt"));
    // ⚠️ 必须用「只音频」脚本：这一步只 `-map [outa]`，
    //    若脚本里还画了视频分支，`concat` 的 `[outv]` 没人接 →
    //    `Filter concat has an unconnected output`（实测踩过，整段直通白跑）。
    写滤镜脚本_只音频(&脚本, &参.区间, 参.fps, 0)
        .map_err(|e| format!("写音频脚本失败：{e}"))?;
    let 音频 = 目录.join(format!("{暂}.zaud.m4a"));
    let r = 运行命令(
        ffmpeg,
        &[
            "-i".into(),
            参.视频.clone(),
            // 同 `导出一块`：9.0 删除了 -filter_complex_script，统一 `-/filter_complex`。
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

/// 剪出整条音频：**先试复制流，不行才重编**。
///
/// 返回 `(音频文件, 是否走了复制流)`；`是否复制流` 只用来写日志与结果说明。
pub(super) fn 剪切音频(
    共享状态: &Arc<Mutex<Shared>>,
    ffmpeg: &str,
    参: &选项,
    目录: &Path,
    暂: &str,
) -> Result<(PathBuf, bool), String> {
    match 音频复制流剪接(共享状态, ffmpeg, 参, 目录, 暂) {
        Ok(p) => {
            码::记日志(码::音频链快照, crate::log_text::日志_音频复制流);
            Ok((p, true))
        }
        Err(e) => {
            码::记日志(码::音频链降级, crate::log_text::拼装日志_音频复制流回退(e));
            // 复制流会在半路留下残片，重编前先扫干净（同一个 `暂` 前缀）
            for i in 0..参.区间.len() {
                let _ = std::fs::remove_file(目录.join(format!("{暂}.zca{i:04}.{音频中间容器}")));
            }
            let _ = std::fs::remove_file(目录.join(format!("{暂}.zca.{音频中间容器}")));
            剪音频_重编(共享状态, ffmpeg, 参, 目录, 暂).map(|p| (p, false))
        }
    }
}

/// 把「视频（无声） + 音频」合成最终产物。**两端都是 `-c copy`。**
///
/// `音频 = None`（源本来就没音频，或用户关了「保留音频」）时直接把视频搬过去，
/// 同样**不重编**。跨盘时 `rename` 会失败，退化成复制。
/// 最终封装：把「无声」中间视频（与可选音频）写成 `参.输出`。
///
/// # 容器 / 标签纪律（2026-10-18「PR 报压缩类型不支持」反馈修复）
///
/// ① **任何链的「无声」中间体都是 MKV**（直通 `.znov.mkv`；重编码与 DLSS `.zv.mkv`）——
///    目标为 mp4 时**必须真封装**，绝不能改名充数：把 .mkv 改名 .mp4 会产出
///    「内容 Matroska、名字 mp4」的假 mp4，Premiere 直接拒收（实测复现）。
/// ② 目标 mp4 且片子是 **HEVC** 时必须显式 `-tag:v hvc1`：ffmpeg 从 MKV 重封装
///    到 mp4 时默认写 `hev1`，Premiere / QuickTime / Apple 生态只认 `hvc1`。
///    ⚠️ H.264 **绝不能加**（ffmpeg 报 `Tag hvc1 incompatible with output codec id`）
///    ——所以这里的判定基于**实际流的编码探测**；`编码参数` 里的 hvc1 只对直写
///    mp4 的编码器生效，对 mkv 中间体是空操作，最终标签必须在这里补齐。
pub(super) fn 混流封装(
    共享状态: &Arc<Mutex<Shared>>,
    ffmpeg: &str,
    参: &选项,
    视频: &Path,
    音频: Option<&Path>,
) -> Result<(), String> {
    let 目标mp4 = 参.容器().扩展名 == "mp4";
    let 要hvc1 = 目标mp4
        && crate::engine::decode::probe_source_video(ffmpeg, &视频.to_string_lossy())
            .编码
            .as_deref()
            == Some("hevc");

    let Some(音) = 音频 else {
        if 视频 == 参.输出 {
            return Ok(());
        }
        if 视频.extension() == 参.输出.extension() {
            // 容器一致：直接搬（老行为；内容与扩展名匹配，安全）
            if std::fs::rename(视频, &参.输出).is_err() {
                std::fs::copy(视频, &参.输出).map_err(|e| format!("搬运视频失败：{e}"))?;
            }
            return Ok(());
        }
        // 容器不一致（MKV 中间体 → MP4 目标）→ 真封装（单输入全复制 + 条件 hvc1）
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
        g.stage = crate::log_text::阶段_导出混流.into();
    }
    let mut a: Vec<String> = vec![
        "-i".into(),
        视频.to_string_lossy().into_owned(),
        "-i".into(),
        音.to_string_lossy().into_owned(),
        "-map".into(),
        "0:v:0".into(),
        "-map".into(),
        // `1:a`（音频文件的全部轨道）——多音轨保留（2026-10-15 用户定）；
        // 与剪接端的 `-map 0:a` 对应。
        "1:a".into(),
        // ★ 视频在编码那一步已经压完了、音频从头到尾没动过 —— 这里只做封装。
        // ⚠️ 结论 ③：**不加 `-shortest`**，否则尾帧会被音频长度吃掉。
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

/// 源音频**不剪**，整条转成独立 MP3 文件（「音频处理方式 = 完整导出」）。
///
/// * 输出 = 成片**同目录、同主文件名、`.mp3` 扩展**；
/// * 多音轨取**第一条**（`0:a:0`）——「完整导出」没有剪辑语义，音轨扩展留后续；
/// * 引擎：找有 libmp3lame 的（一般是完整版；缺失时退回内置 mp3）；
/// * 质量 `-q:a 2`（LAME VBR 约 190kbps）——先固定；「格式可选、现在固定 mp3」
///   （用户定）——将来扩展格式表时再加参数；
/// * 源音频本身就是 mp3 时可优化为直接复制（暂未做——统一重编，代码简单）。
///
/// 这一步失败**不算导出失败**（视频已成功产出）——由 [`完整音频收尾`] 降级为日志。
pub fn 导出完整音频(共享状态: &Arc<Mutex<Shared>>, ffmpeg: &str, 参: &选项) -> Result<PathBuf, String> {
    let 档 = 音频格式表
        .get(参.音频导出格式)
        .unwrap_or(&音频格式表[0]);

    if let Some(编) = 档.编码 {
        // ── 显式格式：转码（引擎找有该编码器的，一般完整版）──
        let 引擎 = 寻找引擎(ffmpeg, |f| 判断编码器是否可用(f, 编)).ok_or_else(|| {
            format!("所有可用 ffmpeg 都没有「{}」编码器", 档.名称)
        })?;
        let 目标 = 参.输出.with_extension(档.扩展);
        转码音轨(共享状态, &引擎, 参, 编, &目标)?;
        return Ok(目标);
    }

    // ── 跟随原格式：复制优先，FLAC 兜底（无损 + PR 能用）──
    let 源编 = crate::engine::decode::probe_source_audio(ffmpeg, &参.视频);
    let (扩展, 可复制) = match 源编.as_deref() {
        Some("aac") | Some("alac") => ("m4a", true),
        Some("mp3") => ("mp3", true),
        Some("flac") => ("flac", true),
        Some(c) if c.starts_with("pcm") => ("wav", true),
        _ => ("flac", false), // opus/vorbis/ac3… → 自动转无损 FLAC
    };
    let 目标 = 参.输出.with_extension(扩展);

    if 可复制 {
        // 复制不挑编码器、只挑 muxer —— 直接用当前引擎试一把，失败再换/兜底。
        match 复制音轨(共享状态, ffmpeg, 参, &目标) {
            Ok(()) => {
                码::记日志(码::音频链快照, crate::log_text::拼装日志_完整音频复制(源编.as_deref().unwrap_or("?")));
                return Ok(目标);
            }
            Err(e) => {
                码::记日志(码::音频链降级, crate::log_text::拼装日志_完整音频复制回退(e));
            }
        }
    } else if let Some(c) = &源编 {
        码::记日志(码::音频链快照, crate::log_text::拼装日志_完整音频转flac(c));
    }

    // FLAC 兜底（无损、PR 能用）
    let 目标 = 参.输出.with_extension("flac");
    let 引擎 = 寻找引擎(ffmpeg, |f| 判断编码器是否可用(f, "flac"))
        .ok_or_else(|| "所有可用 ffmpeg 都没有 FLAC 编码器".to_string())?;
    转码音轨(共享状态, &引擎, 参, "flac", &目标)?;
    Ok(目标)
}

/// 音轨**复制**为独立文件（`-c:a copy`，不重编）——「跟随原格式」用。
///
/// ⚠️ 音频参数用 `-q:a`/`-c:a` 会与 copy 冲突——这里只有 copy。
/// aac（含 ADTS/ts 源）→ m4a 的 ADTS→ASC 转换由 mov muxer 自动处理（实测 ts 源 OK）。
pub(super) fn 复制音轨(
    共享状态: &Arc<Mutex<Shared>>,
    ffmpeg: &str,
    参: &选项,
    目标: &Path,
) -> Result<(), String> {
    if let Ok(mut g) = 共享状态.lock() {
        g.stage = crate::log_text::阶段_导出完整音频.into();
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

/// 音轨**转码**为独立文件（指定编码器；lossless 档加小参数）。
pub(super) fn 转码音轨(
    共享状态: &Arc<Mutex<Shared>>,
    ffmpeg: &str,
    参: &选项,
    编: &str,
    目标: &Path,
) -> Result<(), String> {
    if let Ok(mut g) = 共享状态.lock() {
        g.stage = crate::log_text::阶段_导出完整音频.into();
    }
    let mut a: Vec<String> = vec![
        "-i".into(),
        参.视频.clone(),
        "-map".into(),
        "0:a:0".into(),
        "-c:a".into(),
        编.to_owned(),
    ];
    // 有损档给质量参数；无损档（flac/pcm）不设。
    match 编 {
        "libmp3lame" | "mp3" => a.extend(["-q:a", "2"].map(String::from)),
        "aac" => a.extend(["-b:a", "192k"].map(String::from)),
        _ => {}
    }
    a.push(目标.to_string_lossy().into_owned());
    运行命令(ffmpeg, &a, 共享状态, 1)
}

/// 完整导出模式的统一收尾（直通 / 重编码两条路径成功后都调）：导出 MP3 + 留日志。
/// 不满足条件（没开 / 源无音频）返回 None；失败降级为日志（不连坐视频）。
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
            码::记日志(码::音频链快照, crate::log_text::拼装日志_完整音频已导出(&p.to_string_lossy()));
            Some(p)
        }
        Err(e) => {
            码::记日志(码::音频链降级, crate::log_text::拼装日志_完整音频失败(e));
            None
        }
    }
}
