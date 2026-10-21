//! HUD 扫描：单线程 scan_hud 与工作池 scan_hud_池（从 decode.rs 拆出）。

use super::*;

// ── 第 2 遍：HUD 状态 ─────────────────────────────────────
/// 第 2 遍：HUD 状态（**按第 1 遍的掩码跳帧**）
///
/// ## 为什么必须用第 1 遍给的掩码，而不是自己再跳一次
///
/// 两遍是**两次独立的 ffmpeg 解码**，各自跳帧会选出**不同的帧集合**，
/// 于是 `hud[i]` 说的就不是 `diffs[i]` 那一帧的 HUD 了 —— 张冠李戴，
/// 判据直接失效。所以第 1 遍把「哪些帧真正分析过」记下来传给这边。
///
    // 未分析的帧填全 0（=不可能满足判据）→ `paused()` / `has_speed()` 都为false
/// → 判据第2/3 条不成立 → 不删。**保守方向，宁留勿删。**
/// 取一批**真实的**第 2 遍输入（原生分辨率裁 360×150 灰度），给并行探针用。
///
/// 与 [`scan_hud`] 走的是同一条 ffmpeg 命令（同一个 [`vf_hud`]），
/// 所以拿到的就是那笔定点匹配每天在算的图 —— 不是合成的测试数据。
/// 取够 `帧数` 就立刻把 ffmpeg 杀掉（不必把整片解完）。
pub fn 取hud帧(ffmpeg: &str, video: &str, 帧数: usize, 解码参数: &[String]) -> Vec<Vec<u8>> {
    let mut child = match spawn(ffmpeg, video, &vf_hud(), 解码参数) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("{e}");
            return Vec::new();
        }
    };
    let Some(stdout) = child.stdout.take() else {
        return Vec::new();
    };
    let mut r = BufReader::with_capacity(1 << 20, stdout);
    let mut 出: Vec<Vec<u8>> = Vec::with_capacity(帧数);
    let mut buf = vec![0u8; HUD_BYTES];
    while 出.len() < 帧数 && r.read_exact(&mut buf).is_ok() {
        出.push(buf.clone());
    }
    let _ = child.kill();
    let _ = child.wait();
    出
}

pub fn scan_hud(
    共享状态: &Arc<Mutex<Shared>>,
    ffmpeg: &str,
    video: &str,
    expect: usize,
    det: &Detector,
    out: &mut Vec<HudState>,
    掩码: &[bool],
    解码参数: &[String],
    // `继承`：掩码里为 false 的帧要不要**照抄**上一个已分析帧的 HUD？
    //   · `状态窗口` 判据下要（true）：那是"窗口两端同态 ⇒ 中间同态"的落地。
    //     帧差那边已经在 `scan_small` 里继承了左端状态，这里必须跟着一起继承 ——
    //     否则"帧差是冻结、但 HUD 全 0"会让判据第二条不成立，该删的帧全被留下。
    //   · `定长` 判据下不要（false）：未分析帧一律按"必定不满足判据"处理（保守、不删），
    //     保持旧行为原样，A/B 才有意义。
    继承: bool,
) {
    let total = if expect > 0 { Some(expect) } else { None };
    let vf = vf_hud();
    let mut child = match spawn(ffmpeg, video, &vf, 解码参数) {
        Ok(c) => c,
        Err(e) => {
            码::记日志(码::解码管道失败, e);
            return;
        }
    };
    let Some(stdout) = child.stdout.take() else {
        码::记日志(码::解码管道无输出, "");
        return;
    };
    let mut r = BufReader::with_capacity(1 << 20, stdout);
    let mut buf = vec![0u8; HUD_BYTES];
    let mut i = 0usize;
    // 上一个**已分析**帧的 HUD —— 继承模式下用它给没检查的帧"照抄"
    let mut 上次 = HudState::default();
    while r.read_exact(&mut buf).is_ok() {
        // 掩码为空 = 旧调用方式（逐帧全算）；掩码比帧数短 = 后段全当没分析
        let 要算 = 掩码.is_empty() || 掩码.get(i).copied().unwrap_or(false);
        if 要算 {
            上次 = det.detect(&buf, 360, 150);
            out.push(上次);
        } else if 继承 {
            // 状态窗口判据：这一帧落在"两端同态"的窗口里 → 照抄左端采样帧的判定
            out.push(上次);
        } else {
            out.push(HudState {
                btn_pause: 0.0,
                btn_run: 0.0,
                spd1: 0.0,
                spd2: 0.0,
            });
        }
        i += 1;
        let n = i;
        if let Ok(mut g) = 共享状态.lock() {
            g.tick += 1;
            写进度(&mut g, n, total, 0.5, 0.99, 1);
            if n % 60 == 0 && !g.并行中 {
                g.stage = crate::log_text::阶段_HUD(n, total);
            }
        }
    }
    let _ = child.wait();
}

// ── 第 2 遍：工作池版（生产者 ‖ 工作池）──────────────────────
/// 第 2 遍的**并行实现**：1 个生产者读帧 + N 个 worker 算 NCC。
///
/// ## 为什么重新加回来（2026-10-11 第二次尝试）
///
/// 第一次实现后我判定"无收益"就删了，理由是"分析端到端 CPU 已饱和"。
/// 后来用 `tools/cpu_watch.py` 实测**推翻了这个前提**：
    // 31 分钟素材、n=0、32 线程时 CPU 平均只有 **61%**、**≥90% 的时间为 0%**，
/// 而且分段耗时显示 **NCC 那 33 秒（约 36%）全程单线程**。
/// 也就是说：解码阶段有富余核，而最重的一段计算只有 1 个核在跑。
///
/// ## 结构
/// * 生产者：`read_exact` 顺序读帧，只把**掩码 true** 的帧塞进有界队列；
    //   进度也在这里报（= 解码位置，与串行版口径一致）。
/// * N 个 worker：各持一份 `Detector`（含 `RefCell`、**不是 Sync**，必须各自 `load()`）。
    // * 主线程：按**帧号**回填（并行乱序到达 → 先落 `Vec<Option<_>>`），
///   所以结果与串行版**逐帧一致**（已实测：15 段 / 2525 帧 / 漏删 44 / 误删 0）。
///
    // 返回实际解码到的总帧数（`0` = 启动失败，调用方应回退串行）。
pub fn scan_hud_池(
    共享状态: &Arc<Mutex<Shared>>,
    ffmpeg: &str,
    video: &str,
    expect: usize,
    线程数: usize,
    out: &mut Vec<HudState>,
    掩码: &[bool],
    解码参数: &[String],
    继承: bool,
    闸门: Option<&帧号闸门>,
    // 流水线模式下的**共享掩码**（最新值，由第 1 遍实时写入）
    共享掩码: Option<&Arc<Mutex<Vec<bool>>>>,
) -> usize {
    use std::sync::mpsc::sync_channel;

    let total = if expect > 0 { Some(expect) } else { None };
    let mut child = match spawn(ffmpeg, video, &vf_hud(), 解码参数) {
        Ok(c) => c,
        Err(e) => {
            码::记日志(码::解码管道失败, e);
            return 0;
        }
    };
    let Some(stdout) = child.stdout.take() else {
        码::记日志(码::解码管道无输出, "");
        return 0;
    };

    let 线程数 = 线程数.max(2);
    // 有界队列：喂得饱 worker 又不把整片拉进内存（一帧 54 KB）。
    //
    // ⚠️ **流水线模式下要给大缓冲**：这一档是"尽量让 ffmpeg 一直往前跑"，
    // 缓冲太小 → 下游 worker 一慢，管道就被顶住 → 第 2 遍反过来拖住第 1 遍
    // （实测帧差遍 26.4 s → 52.3 s，整个流水线倒退）。2560 帧 ≈ 138 MB。
    let 容量 = if 闸门.is_some() { 2560 } else { (线程数 * 4).clamp(16, 512) };
    let (tx帧, rx帧) = sync_channel::<(usize, Vec<u8>)>(容量);
    let (tx果, rx果) = sync_channel::<(usize, HudState)>(容量);
    // Receiver 不是 Sync → 包 Arc<Mutex>；争用只在 recv() 那一瞬，计算在锁外
    let rx帧 = Arc::new(Mutex::new(rx帧));

    let (总帧, 槽) = std::thread::scope(|s| {
        let 进度 = Arc::clone(共享状态);
        // 流水线模式：掩码还没到就等 —— 但**等待发生在 read_exact 之后**，
        // 于是 ffmpeg 已经把这一帧吐出来了，管道仍在继续解码。
        // ⚠️ 若把等待放到 read_exact 之前，就退化成"两遍同步前进"= 串行。
        let 闸 = 闸门.cloned();
        let 共 = 共享掩码.cloned();
        let 生产 = s.spawn(move || {
            let mut r = BufReader::with_capacity(1 << 20, stdout);
            let mut buf = vec![0u8; HUD_BYTES];
            let mut i = 0usize;
            while r.read_exact(&mut buf).is_ok() {
                // 流水线：等第 1 遍定好第 i 帧的掩码（**在读帧之后等**）
                let 要算 = if let Some(g) = &闸 {
                    if !g.等第i帧(i) {
                        false // 第 1 遍已收尾 → 片尾，按跳过处理
                    } else {
                        // ⚠️ **按已发布的掩码决定**，不是一律送进池。
                        // 一律送 = 全帧算 NCC → 跳帧完全失效、worker 被打满
                        //   → 管道堵住 → 第 2 遍反过来拖死第 1 遍（实测倒退 2 倍）。
                        // `等第i帧` 返回后，第 1 遍已经把这帧的掩码写进共享容器了。
                        match &共 {
                            Some(v) => v
                                .lock()
                                .unwrap_or_else(|e| e.into_inner())
                                .get(i)
                                .copied()
                                .unwrap_or(false),
                            None => 掩码.get(i).copied().unwrap_or(false),
                        }
                    }
                } else {
                    掩码.is_empty() || 掩码.get(i).copied().unwrap_or(false)
                };
                if 要算 && tx帧.send((i, buf.clone())).is_err() {
                    i += 1;
                    break;
                }
                i += 1;
                if let Ok(mut g) = 进度.lock() {
                    g.tick += 1;
                    写进度(&mut g, i, total, 0.5, 0.99, 1);
                    if i % 60 == 0 && !g.并行中 {
                        g.stage = crate::log_text::阶段_HUD(i, total);
                    }
                }
            }
            i
        });

        for _ in 0..线程数 {
            let rx帧 = Arc::clone(&rx帧);
            let tx果 = tx果.clone();
            s.spawn(move || {
                let Ok(det) = Detector::load() else { return };
                loop {
                    let 活 = rx帧.lock().unwrap_or_else(|e| e.into_inner()).recv();
                    match 活 {
                        Ok((idx, buf)) => {
                            if tx果.send((idx, det.detect(&buf, 360, 150))).is_err() {
                                break;
                            }
                        }
                        Err(_) => break,
                    }
                }
            });
        }
        drop(tx果); // 主线程不留 sender，否则下面 `for … in rx果` 永远等不到断开

        let mut 槽: Vec<Option<HudState>> = Vec::new();
        for (idx, h) in rx果 {
            if 槽.len() <= idx {
                槽.resize(idx + 1, None);
            }
            槽[idx] = Some(h);
        }
        (生产.join().unwrap_or(0), 槽)
    });

    // 回填：按帧号铺平；没算的帧按 `继承` / 默认处理（与串行版逐帧一致）
    out.clear();
    out.reserve(总帧);
    let mut 上次 = HudState::default();
    for i in 0..总帧 {
        match 槽.get(i).and_then(|o| o.as_ref()) {
            Some(h) => {
                上次 = *h;
                out.push(*h);
            }
            None if 继承 => out.push(上次),
            None => out.push(HudState::default()),
        }
    }
    let _ = child.wait();
    总帧
}
