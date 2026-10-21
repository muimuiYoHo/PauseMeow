//! App 的运行时循环（从 app/mod.rs 拆出，2026-10-21）。
//!
//! 包含：tick（首帧/窗口状态/关闭请求/心跳/结果回收/文件对话框）、
//! ffmpeg 与 mui 的进度轮询、导出轮询、首帧居中、自检截图、热键、播放步进、日志视图。
//!
//! 约定：本文件允许碰 ctx / 时间 / 线程状态；**纯计算**抽成自由函数并加单测。

use super::*;

/// 窗口状态 → 日志文案（纯函数，便于单测）。
///
/// 用"有/无"描述焦点（不是"是/否"——焦点是"有没有"而不是"是不是"）。
fn 窗口态文案(焦点: bool, 最小化: bool, 最大化: bool) -> String {
    format!(
        "焦点 {} · 最小化 {} · 最大化 {}",
        if 焦点 { "有" } else { "无" },
        if 最小化 { "是" } else { "否" },
        if 最大化 { "是" } else { "否" },
    )
}

impl App {
    /// 每帧的公共逻辑（轮询结果、fps、dump）
    pub(super) fn tick(&mut self, ctx: &egui::Context) {
        self.frames_drawn += 1;
        if self.tick刻.is_none() {
            self.tick刻 = Some(std::time::Instant::now());
        }
        self.首帧居中(ctx);
        self.调试截图(ctx);
        let dt = ctx.input(|i| i.stable_dt);
        self.selftest.fps = if dt > 0.0 { 1.0 / dt } else { 0.0 };

        // ── Core：首帧 / 窗口状态 / 关闭请求 / 30s 心跳（2026-10-26 加量）──
        if !self.已记首帧 {
            self.已记首帧 = true;
            let (宽, 高) = ctx.input(|i| {
                i.viewport()
                    .inner_rect
                    .map(|矩形| (矩形.width(), 矩形.height()))
                    .unwrap_or((0.0, 0.0))
            });
            码::记日志(
                码::首帧已绘制,
                format!(
                    "启动→首帧 {:.0} ms · 窗口 {:.0}×{:.0} · 缩放 {:.2} · 页面 {} · {}",
                    self.启动时刻.elapsed().as_secs_f64() * 1000.0,
                    宽,
                    高,
                    ctx.pixels_per_point(),
                    self.当前页.取名称(),
                    if self.dark { "深色" } else { "浅色" },
                ),
            );
        }
        // 窗口状态（焦点/最小化/最大化）：只在变化时留痕
        let 窗口态 = ctx.input(|i| {
            let v = i.viewport();
            (
                v.focused.unwrap_or(false),
                v.minimized.unwrap_or(false),
                v.maximized.unwrap_or(false),
            )
        });
        if let Some(旧态) = self.上次窗口态 {
            if 旧态 != 窗口态 {
                码::记日志(码::窗口状态变化, 窗口态文案(窗口态.0, 窗口态.1, 窗口态.2));
            }
        }
        self.上次窗口态 = Some(窗口态);
        // 关闭请求：只记一次（随后由 eframe / on_exit 走退出链）
        if ctx.input(|i| i.viewport().close_requested()) && !self.已记关闭请求 {
            self.已记关闭请求 = true;
            码::记日志(
                码::关闭请求,
                format!(
                    "主窗口收到关闭请求 · 已运行 {:.0}s · 设置待落盘 {}",
                    self.启动时刻.elapsed().as_secs_f64(),
                    self.设置待落盘,
                ),
            );
        }
        // 30s 状态心跳：长时间运行时也能看出「当时在干什么」
        if self.上次心跳.elapsed() >= std::time::Duration::from_secs(30) {
            self.上次心跳 = std::time::Instant::now();
            let (运行, 进度, 阶段, 总帧) = {
                let g = self.shared.lock().unwrap_or_else(|e| e.into_inner());
                (g.running, g.progress, g.stage.clone(), g.总帧)
            };
            let (宽, 高) = ctx.input(|i| {
                i.viewport()
                    .inner_rect
                    .map(|矩形| (矩形.width(), 矩形.height()))
                    .unwrap_or((0.0, 0.0))
            });
            码::记日志(
                码::状态心跳,
                format!(
                    "已运行 {:.0}s · 页面 {} · 分析 {} {:.0}% · 阶段 {} · 播放 {} 帧 {}/{} · 窗口 {:.0}×{:.0} · 子窗 {} · 吞吐 {:.0} 帧/s",
                    self.启动时刻.elapsed().as_secs_f64(),
                    self.当前页.取名称(),
                    if 运行 { "进行中" } else { "空闲" },
                    进度 * 100.0,
                    if 阶段.is_empty() { "无" } else { 阶段.as_str() },
                    if self.playing { "播放" } else { "暂停" },
                    self.cur,
                    总帧,
                    宽,
                    高,
                    if self.判断有子窗() { "有" } else { "无" },
                    self.吞吐,
                ),
            );
        }

        // ── UI：子窗口开/关留痕（集中对比，只在这一个地方判断）──
        let 子窗 = self.子窗名单();
        if 子窗 != self.上次子窗 {
            for 名 in 子窗.iter().filter(|名| !self.上次子窗.contains(名)) {
                码::记日志(码::子窗口打开, *名);
            }
            for 名 in self.上次子窗.iter().filter(|名| !子窗.contains(名)) {
                码::记日志(码::子窗口关闭, *名);
            }
            self.上次子窗 = 子窗;
        }

        // 首帧：先探测本机 ffmpeg（后台线程，不阻塞首帧）
        if !self.ff_已检测 && self.frames_drawn >= 1 {
            self.ff_已检测 = true;
            self.检测ffmpeg();
        }
        self.ffmpeg_tick(ctx);
        self.mui_tick(ctx);
        self.dlss_tick(ctx);
        // 性能设置落盘（变更安静 220ms 后合并写一次，见 设置落盘_tick）
        self.设置落盘_tick(ctx);

        // 开箱**不自动加载任何素材**：要么用户拖文件 / 用菜单打开，要么是显式的 `--open`。
        //
        // ⚠️ `--dump` 单独出现（没跟 `--open`）现在**什么都不会发生** —— 以前它会去跑
        //    模拟数据。要看时间轴/曲线那几项自检，得写全：`--dump --open <视频>`。
        if self.frames_drawn == 1
            && self.analysis.is_none()
            && !self.shared.lock().unwrap_or_else(|e| e.into_inner()).running
        {
            if let Some(p) = self.open_path.clone() {
                if crate::save::是存档路径(&p) {
                    self.打开存档(&文件名主干(&p));
                } else {
                    self.start_real(&p);
                }
            }
        }

        // ── 处理帧/s（状态栏「帧/s」；2026-10-17）──
        // 由 progress 增量 + 总帧数推算（段版/并行/单管道/导出口径统一：
        // progress 是全局单调量）；EMA 平滑；收尾/停顿阶段保持最后一次值。
        {
            let (running, prog, 总帧, 阶段) = {
                let g = self.shared.lock().unwrap_or_else(|e| e.into_inner());
                (g.running, g.progress, g.总帧, g.stage.clone())
            };
            // ── Core：阶段切换 + 每 10% 进度里程碑（分析/导出/段版都走这里）──
            if !阶段.is_empty() && 阶段 != self.上次阶段 {
                self.上次阶段 = 阶段.clone();
                码::记日志(码::阶段切换, 阶段);
            }
            if running && 总帧 > 0 {
                let 档 = ((prog.clamp(0.0, 1.0) * 10.0).floor() as u8).min(10);
                if 档 != self.上次进度档 {
                    self.上次进度档 = 档;
                    码::记日志(
                        码::进度里程碑,
                        format!(
                            "{}% · 约 {}/{} 帧",
                            档 * 10,
                            (prog.clamp(0.0, 1.0) * 总帧 as f32) as usize,
                            总帧,
                        ),
                    );
                }
            } else if !running {
                self.上次进度档 = 0;
            }
            if running && 总帧 > 0 {
                let now = std::time::Instant::now();
                let dt = now.duration_since(self.吞吐基准.1).as_secs_f32();
                if dt >= 0.4 {
                    let dp = (prog - self.吞吐基准.0).max(0.0);
                    let inst = dp * 总帧 as f32 / dt;
                    if inst > 0.0 {
                        self.吞吐 = if self.吞吐 <= 0.0 {
                            inst
                        } else {
                            self.吞吐 * 0.55 + inst * 0.45
                        };
                    }
                    self.吞吐基准 = (prog, now);
                }
            }
        }

        // ── 保活重绘（2026-10-17 修「第一次分析完界面没有结果/预览」）──
        //
        // 根因：egui 只在有事件/被请求时重绘。分析进行中靠进度条那段
        // `request_repaint` 续命；**分析刚结束的那一瞬**若没有任何重绘被排上，
        // 主循环静止 → 下面「结果回传」永远等不到下一次 tick——界面看起来
        // 「跑了一遍却什么都没出」。这里加一道与界面布局无关的保命绳：
        // 只要「分析/导出在转」或「引擎已有结果但界面还没取走」→ 80ms 保活。
        {
            let (running, 有待取) = {
                let g = self.shared.lock().unwrap_or_else(|e| e.into_inner());
                (g.running, g.result.is_some() && self.analysis.is_none())
            };
            if running || 有待取 {
                ctx.request_repaint_after(std::time::Duration::from_millis(80));
            }
        }

        if self.analysis.is_none() {
            let mut 取了 = false;
            if let Ok(g) = self.shared.lock() {
                if let Some(r) = &g.result {
                    self.analysis = Some(Arc::new(r.clone()));
                    // 预览器帧率校准（2026-10-17）：预览 seek 的「帧→秒」换算
                    // 要用素材真帧率（打开时的占位 30 对非 30fps 素材会偏 25%）。
                    if let Some(p) = self.previewer.as_ref() {
                        p.设帧率(r.fps);
                    }
                    取了 = true;
                }
            }
            if 取了 {
                码::记日志(码::分析结果已回传, "");
                if self.待通知分析完成 {
                    self.待通知分析完成 = false;
                    if let Some(r) = &self.analysis {
                        let 指标 = crate::log_text::指标行(
                            r.frames,
                            (r.elapsed_ms / 1000.0) as f32,
                            r.fps,
                            engine::decode::读解码地板(&r.source),
                        );
                        crate::notify::发送系统通知(
                            码::分析完成,
                            format!("{} 帧 / {:.0} ms · {指标}", r.frames, r.elapsed_ms),
                        );
                    }
                }
                // 分析完成即存盘（用户定）；刚打开存档的那一次跳过
                self.分析后存盘();
            }
        }

        // 分析完成后：让预览跟着时间轴指针走
        if self.analysis.is_some() && !self.shared.lock().unwrap_or_else(|e| e.into_inner()).running {
            if let Some(pv) = self.previewer.as_mut() {
                pv.request(self.cur);
                if let Some(f) = pv.poll() {
                    self.live = Some(f);
                }
                // 还没拿到目标帧 → 过一会儿再看（egui 不自动重绘）
                if pv.last_got != Some(self.cur) {
                    ctx.request_repaint_after(std::time::Duration::from_millis(60));
                }
            }
        }

        // 系统文件对话框的结果（在独立线程里跑的，见 open_system_dialog / 选ffmpeg）
        //
        // ⚠️ 这个 channel 被**两个用途**共用（选视频 / 选 ffmpeg.exe），
        //    靠 `file_rx_是ffmpeg` 区分回传意图 —— 否则选完 ffmpeg 会去
        //    `start_real("…ffmpeg.exe")` 拿它当视频分析。
        let mut picked = None;
        let mut clear_rx = false;
        if let Some(rx) = &self.file_rx {
            match rx.try_recv() {
                Ok(r) => {
                    picked = r;
                    clear_rx = true;
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => clear_rx = true,
                Err(std::sync::mpsc::TryRecvError::Empty) => {}
            }
        }
        if clear_rx {
            self.file_rx = None;
        }
        if let Some(p) = picked {
            let 是ffmpeg = self.file_rx_是ffmpeg;
            self.file_rx_是ffmpeg = false;
            let s = p.to_string_lossy().to_string();
            if 是ffmpeg {
                // 记住 + 立刻重新检测，让状态条当场反映结果
                match engine::ffmpeg_setup::记住路径(&s) {
                    Ok(()) => 码::记日志(码::自定义FFmpeg路径, T::ffmpeg_自定义已存(&s)),
                    Err(e) => 码::记日志(码::自定义FFmpeg路径保存失败, T::ffmpeg_自定义存不下(&e)),
                }
                engine::ffmpeg_setup::清理缓存();
                self.ff = None;
                self.ff_已检测 = false;
                self.ff_不可用原因.clear();
                self.selftest.mark("ffmpeg 自定义位置", &s);
            } else {
                self.selftest.mark("系统文件对话框 rfd", "已选择文件");
                self.start_real(&s);
            }
        }
        if self.analysis.is_some() {
            self.analysis_frames += 1;
            self.selftest.mark("后台线程 + 进度回传", "结果已回传主线程");
            self.selftest.mark("时间轴色块绘制", "2400 帧 / 段级聚合");
            self.selftest.mark("大列表虚拟滚动", "");
        }
    }

    /// 轮询 ffmpeg 检测 / 下载的线程回传
    pub(super) fn ffmpeg_tick(&mut self, ctx: &egui::Context) {
        // ── 检测结果 ──
        let mut 检测结果 = None;
        let mut 关掉 = false;
        if let Some(rx) = &self.ff_rx {
            match rx.try_recv() {
                Ok(r) => {
                    检测结果 = Some(r);
                    关掉 = true;
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => 关掉 = true,
                Err(std::sync::mpsc::TryRecvError::Empty) => {}
            }
        }
        if 关掉 {
            self.ff_rx = None;
        }
        if let Some(r) = 检测结果 {
            self.ff_探测中 = false;
            match r {
                Some(p) => {
                    let 摘要 = engine::ffmpeg_setup::核查缓存(&p)
                        .map(|a| a.摘要())
                        .unwrap_or_default();
                    码::记日志(码::ffmpeg候选核查, T::拼装日志_ffmpeg通过(&p, &摘要));
                    self.ff = Some(p);
                    self.ff_不可用原因.clear();
                    // 找到可用 ffmpeg → 如果之前只是想看视频，现在可以真的分析了
                    if let Some(v) = self.open_path.clone() {
                        if self.analysis.is_none()
                            && !self.shared.lock().unwrap_or_else(|e| e.into_inner()).running
                        {
                            self.start_real(&v);
                        }
                    }
                }
                None => {
                    // 说明"为什么不能用"：把第一个存在的候选的缺失项报出来
                    let mut 原因 = String::new();
                    for c in engine::ffmpeg_setup::收集候选("") {
                        if c == "ffmpeg" || !std::path::Path::new(&c).exists() {
                            continue;
                        }
                        if let Some(a) = engine::ffmpeg_setup::核查缓存(&c) {
                            码::记日志(码::ffmpeg候选不可用, T::拼装日志_ffmpeg不通过(&c, &a.缺什么()));
                            原因 = a.缺什么();
                        }
                    }
                    self.ff_不可用原因 = 原因;
                    self.ff = None;
                }
            }
        }

        // ── 下载进度 ──
        let mut 消息集 = Vec::new();
        let mut 清 = false;
        if let Some(rx) = &self.下载_rx {
            loop {
                match rx.try_recv() {
                    Ok(m) => 消息集.push(m),
                    Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                        清 = true;
                        break;
                    }
                    Err(std::sync::mpsc::TryRecvError::Empty) => break,
                }
            }
        }
        for m in 消息集 {
            match m {
                T::下载消息::进度(已, 总) => {
                    self.记下载进度("ffmpeg", 已, 总);
                    let t = self
                        .下载
                        .as_ref()
                        .map(|(_, _, t)| t.clone())
                        .unwrap_or_else(|| T::ffmpeg_检测中.to_string());
                    self.下载 = Some((已, 总, t));
                    ctx.request_repaint_after(std::time::Duration::from_millis(80));
                }
                T::下载消息::完成(源, 摘要) => {
                    self.上次下载档.remove("ffmpeg");
                    码::记日志(码::插件下载完成, format!("{源}（{摘要}）"));
                    码::记日志(码::组件下载进度, T::拼装日志_下载开始(&源));
                    码::记日志(码::组件下载进度, T::拼装日志_下载完成(
                            &源,
                            &engine::ffmpeg_setup::目标路径().display().to_string(),
                        ));
                    码::记日志(码::组件下载进度, format!("能力核查：{摘要}"));
                    self.下载 = None;
                    清 = true;
                    // 重新做一次核查，把状态条点亮
                    self.ff_已检测 = false;
                    self.检测ffmpeg();
                    if self.show_components {
                        self.刷新组件快照();
                    }
                }
                T::下载消息::失败(e) => {
                    码::记日志(码::插件下载失败, format!("{e}"));
                    码::记日志(码::组件下载失败, format!("下载失败：{e}"));
                    self.下载 = None;
                    self.ff_不可用原因 = e;
                    清 = true;
                }
            }
        }
        if 清 {
            self.下载_rx = None;
        }

        // 探测中有线程在跑 → 保持重绘，好让"检测中"能变成结果
        if self.ff_探测中 || self.下载.is_some() {
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
        }
    }

    /// 轮询 GPU 下载线程的回传（每帧调）。
    pub(super) fn mui_tick(&mut self, ctx: &egui::Context) {
        let mut 消息集 = Vec::new();
        let mut 清 = false;
        if let Some(rx) = &self.mui下载_rx {
            loop {
                match rx.try_recv() {
                    Ok(m) => 消息集.push(m),
                    Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                        清 = true;
                        break;
                    }
                    Err(std::sync::mpsc::TryRecvError::Empty) => break,
                }
            }
        }
        for m in 消息集 {
            match m {
                T::MUI下载消息::进度(已, 总) => {
                    self.记下载进度("ffmpeg_mui", 已, 总);
                    self.mui下载 = Some((已, 总));
                    ctx.request_repaint_after(std::time::Duration::from_millis(80));
                }
                T::MUI下载消息::完成(p) => {
                    self.上次下载档.remove("ffmpeg_mui");
                    码::记日志(码::组件下载进度, format!(
                            "ffmpeg_mui 下载完成：{}（已自动开启 GPU 混合）",
                            p.display()
                        ));
                    self.ffmpeg_mui = Some(p.to_string_lossy().to_string());
                    self.gpu混合 = true; // 用户点开时才触发下载 → 完成即开
                    self.存性能设置();
                    self.mui下载 = None;
                    清 = true;
                    if self.show_components {
                        self.刷新组件快照();
                    }
                }
                T::MUI下载消息::失败(e) => {
                    码::记日志(码::组件下载失败, format!("ffmpeg_mui 下载失败：{e}"));
                    self.mui下载 = None;
                    清 = true;
                }
            }
        }
        if 清 {
            self.mui下载_rx = None;
        }
        if self.mui下载.is_some() {
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
        }
    }

    /// 每帧轮询导出线程的结果。
    pub(super) fn 轮询导出(&mut self, ctx: &egui::Context) {
        if self.exporting {
            ctx.request_repaint();
        }
        let Some(rx) = self.export_rx.as_ref() else {
            return;
        };
        let mut done = None;
        while let Ok(r) = rx.try_recv() {
            done = Some(r);
        }
        if let Some(r) = done {
            self.exporting = false;
            self.export_rx = None;
            let 标 = if r.成功 {
                T::导出结果_标题(true)
            } else {
                T::导出结果_标题(false)
            };
            self.export_ok = r.成功;
            // 导出完成的系统通知属展示层（引擎只产完成文案）
            if r.成功 {
                crate::notify::发送系统通知(码::导出完成, r.完成文案.clone());
            }
            self.export_report = Some(format!(
                "{}\n\n{}\n\n编码器：{}\n用时：{:.1} 秒",
                标,
                r.消息,
                r.实际编码器,
                r.用时秒
            ));
        }
    }

    /// 自检模式（--dump）：自动触发那些"可无副作用地自动化"的能力项，
    /// 让报告里 ✔ 的数量真实反映"开箱可用"的覆盖面。
    /// **首帧把窗口精确居中**（2026-10-17 用户要求「打开位置默认屏幕中心」）。
    ///
    /// main.rs 的 `with_position` 只能用「内尺寸」估算位置，而窗口外框还含
    /// 标题栏/边框——实测会偏右下半个装饰（(128,80) vs 完美 (121,61)）。这里
    /// 在首帧拿到**真实外框**（`viewport().outer_rect`）与**所在显示器尺寸**
    /// （`viewport().monitor_size`）后校正一次；信息没到就不置位、下一帧再来。
    /// 只做一次，之后用户想挪就挪（不粘人）。±2px 阈值防抖。
    pub(super) fn 首帧居中(&mut self, ctx: &egui::Context) {
        if self.已居中 {
            return;
        }
        let (外框, 屏) = ctx.input(|i| {
            let vp = i.viewport();
            (vp.outer_rect, vp.monitor_size)
        });
        let (Some(外框), Some(屏)) = (外框, 屏) else {
            return;
        };
        if 屏.x <= 0.0 || 屏.y <= 0.0 {
            return;
        }
        let 目标 = egui::pos2(
            ((屏.x - 外框.width()) * 0.5).max(0.0),
            ((屏.y - 外框.height()) * 0.5).max(0.0),
        );
        if (外框.min.x - 目标.x).abs() > 2.0 || (外框.min.y - 目标.y).abs() > 2.0 {
            ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(目标));
        }
        self.已居中 = true;
    }

    /// 调试截图（`ZT_SHOT=<png 路径>` + `ZT_SHOT_AF=<秒，默认20>`）：
    /// 跑够时间抓一帧整窗画面存盘；配合 `ZT_FOCUS_SET=<0..3>` 预置焦点面板，
    /// 用于自动化复核 UI（焦点框 / 子面板 / 时间轴画法）。
    pub(super) fn 调试截图(&mut self, ctx: &egui::Context) {
        if let Some(idx) = self.焦点预置 {
            // 每帧硬置（防真实鼠标点击干扰，截图复核用）
            if self.frames_drawn >= 15 {
                self.焦点面板 = 面板::全部.get(idx.min(3)).copied();
            }
        }
        let Some((路径, 延迟, 已发)) = &mut self.调试截图 else {
            return;
        };
        // ⚠️ 截图待办期间**保活**（2026-10-17 踩坑）：egui 空闲时不重绘，时间
        //    闸门要等下一次 update 才检查——分析结束后的空闲期界面可能一直
        //    不重绘，截图就永远等不到（anime2 / anime5 两次空跑验证）。
        ctx.request_repaint_after(std::time::Duration::from_millis(100));
        let (路径, 延迟, 已发) = (路径.clone(), *延迟, *已发);
        if !已发 {
            let 已到 = self
                .tick刻
                .map(|t| t.elapsed().as_secs_f32() >= 延迟)
                .unwrap_or(false);
            if 已到 {
                ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(
                    egui::UserData::default(),
                ));
                self.调试截图 = Some((路径, 延迟, true));
                码::静默记日志(码::截图请求, format!("截图已请求（{延迟}s 到点）"));
            }
            return;
        }
        // 已请求：收图 → 存 PNG
        let 图 = ctx.input(|i| {
            i.events.iter().find_map(|e| match e {
                egui::Event::Screenshot { image, .. } => Some(image.clone()),
                _ => None,
            })
        });
        match 图 {
            Some(img) => {
                match 存png(&路径, &img) {
                    Ok(()) => 码::静默记日志(码::截图已存, format!("{路径}")),
                    Err(e) => 码::记日志(码::截图存盘失败, format!("{e}")),
                }
                self.调试截图 = None;
            }
            None => ctx.request_repaint(),
        }
    }

    pub(super) fn dump_drive(&mut self, ctx: &egui::Context) {
        if !self.dump {
            return;
        }
        // 无人操作时 egui 不会重绘，自检模式必须自己持续请求重绘
        if !self.dumped {
            ctx.request_repaint();
        }
        match self.frames_drawn {
            6 => {
                self.dark = !self.dark;
                crate::theme::应用(ctx, self.dark);
                self.selftest.mark("浅色/深色主题切换", "自检自动触发");
            }
            10 => {
                self.tab = 1;
            }
            16 => {
                self.tab = 2;
            }
            22 => {
                self.tab = 0;
            }
            _ => {}
        }
        // --open 时是真分析，必须等结果出来再 dump（不能按帧数兜底提前退出）
        let wait_real = self.open_path.is_some();
        if !self.dumped
            && (self.analysis_frames > 14 || (!wait_real && self.frames_drawn > 1500))
        {
            self.dumped = true;
            println!("{}", self.selftest.report());
            println!("{}", crate::ui_text::自检_说明);
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }

    pub(super) fn log_view(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label(T::日志_过滤);
            ui.add(egui::TextEdit::singleline(&mut self.log_filter).desired_width(200.0));
            if ui.button(T::日志_复制全部).clicked() {
                let (txt, 行数) = {
                    let g = self.shared.lock().unwrap_or_else(|e| e.into_inner());
                    (g.日志行.join("\n"), g.日志行.len())
                };
                ui.ctx().copy_text(txt);
                码::记日志(码::日志面板动作, format!("复制全部（{行数} 行）"));
                self.selftest.mark("剪贴板读写", "已复制日志");
            }
        });
        crate::theme::内部分隔线(ui);
        egui::ScrollArea::both()
            .auto_shrink([false, false])
            .stick_to_bottom(true)
            .show(ui, |ui| {
                // 日志行**不折行** —— 长了就横向滚（与段表同口径；2026-10-17）
                ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
                let logs = self.shared.lock().unwrap_or_else(|e| e.into_inner()).日志行.clone();
                let f = self.log_filter.to_lowercase();
                for l in logs.iter().filter(|l| f.is_empty() || l.to_lowercase().contains(&f)) {
                    ui.monospace(l);
                }
                self.selftest.mark("日志滚动区", "stick_to_bottom");
            });
    }

    pub(super) fn hotkeys(&mut self, ctx: &egui::Context) {
        use egui::Key;
        let (space, left, right, home, end, ctrl_o, paste) = ctx.input(|i| {
            (
                i.key_pressed(Key::Space),
                i.key_pressed(Key::ArrowLeft),
                i.key_pressed(Key::ArrowRight),
                i.key_pressed(Key::Home),
                i.key_pressed(Key::End),
                i.key_pressed(Key::O) && i.modifiers.ctrl,
                i.events.iter().any(|e| matches!(e, egui::Event::Paste(_))),
            )
        });
        // Core：快捷键触发留痕（只记按下的那几个，不做逐帧噪音）
        let 触发键 = [
            space.then_some("空格"),
            left.then_some("←"),
            right.then_some("→"),
            home.then_some("Home"),
            end.then_some("End"),
            ctrl_o.then_some("Ctrl+O"),
        ]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>();
        if !触发键.is_empty() {
            码::记日志(
                码::快捷键,
                format!("{} · 帧 {}", 触发键.join(" / "), self.cur),
            );
        }
        if paste {
            self.selftest.mark("剪贴板读写", "收到粘贴事件");
        }
        if ctrl_o {
            self.open_system_dialog();
        }
        if space {
            let 播 = !self.playing;
            self.设置播放(播);
        }
        if left || right || home || end || space || ctrl_o {
            self.selftest.mark("快捷键", "空格/←/→/Home/End/Ctrl+O");
        }
        // ⚠️ 没有分析结果时是 1 而不是"某个假帧数" —— 这里的兜底值以前是 2400，
        //    那正是模拟分析的帧数；模拟分析删掉后它就是个凭空的数字。
        let n = self.analysis.as_ref().map(|a| a.frames).unwrap_or(1).max(1);
        // 只有"播放头**被这些操作移动了**"才跟随；否则不动视图 ——
        // 每帧无条件 follow 会让手动滚屏立刻弹回去（见 timeline.rs::reveal）。
        let mut 跟随 = false;
        if left {
            self.cur = self.cur.saturating_sub(1);
            跟随 = true;
        }
        if right {
            self.cur = (self.cur + 1).min(n - 1);
            跟随 = true;
        }
        if home {
            self.cur = 0;
            self.timeline.offset = 0;
        }
        if end {
            self.cur = n - 1;
            跟随 = true;
        }
        if self.playing {
            // 播放推进：音频时钟优先、墙钟兜底（见 `播放步进`）——1:1 实速，
            // 任意刷新率都不跳帧（旧版 `dt*60` 在 30fps 素材上是 2× 速）
            self.播放步进();
            跟随 = true;
            ctx.request_repaint();
        }
        if 跟随 {
            timeline::reveal(&mut self.timeline, self.cur);
        }
    }

    /// 播放推进（hotkeys 每帧调）：音频优先、墙钟兜底；播到头循环回 0。
    pub(super) fn 播放步进(&mut self) {
        let Some(a) = self.analysis.as_ref() else {
            self.playing = false;
            return;
        };
        let fps = if a.fps > 0.0 { a.fps } else { 60.0 };
        let n = a.frames.max(1);
        // 拖动定位后的"追帧"：静 250ms 再重起音频（拖动中别反复杀/起进程）
        if let Some((f, ts)) = self.音频追帧 {
            if ts.elapsed() < std::time::Duration::from_millis(250) {
                return; // 还在拖：画面跟手，音频先冻着
            }
            self.音频追帧 = None;
            self.启动播音(f);
            return;
        }
        // 推一把音频会话（首块数据到了才开设备/起播，避免先播"假静音"）
        let mut 错: Option<String> = None;
        if let Some(bo) = self.播音.as_mut() {
            if let Err(e) = bo.步进() {
                错 = Some(e);
            }
        }
        if let Some(e) = 错 {
            码::记日志(码::音频链降级, crate::ui_text::拼装日志_音频降级(&e));
            self.播音 = None;
            self.播放起跑 = Some((std::time::Instant::now(), self.cur));
        }
        let mut 新: Option<usize> = None;
        let mut 回环 = false;
        if let Some(bo) = self.播音.as_ref() {
            if bo.已起播() {
                // ⚠️ 音频还没起播（等首块）时什么都不动：画面停在原地"缓冲"
                let 目 = bo.起帧 + (bo.位置秒() * fps as f64) as usize;
                if bo.播完() || 目 >= n {
                    回环 = true;
                } else {
                    新 = Some(目);
                }
            }
        } else if let Some((t0, 起帧)) = self.播放起跑 {
            let 目 = 起帧 + (t0.elapsed().as_secs_f64() * fps as f64) as usize;
            if 目 >= n {
                回环 = true;
            } else {
                新 = Some(目);
            }
        } else {
            // 兜底：既没音频也没起跑基准——就地建立墙钟
            self.播放起跑 = Some((std::time::Instant::now(), self.cur));
        }
        if let Some(f) = 新 {
            self.cur = f;
        }
        if 回环 {
            self.cur = 0;
            self.启动播音(0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 窗口态文案_按有无比是更好读() {
        assert_eq!(
            窗口态文案(true, false, false),
            "焦点 有 · 最小化 否 · 最大化 否"
        );
        assert_eq!(
            窗口态文案(false, true, false),
            "焦点 无 · 最小化 是 · 最大化 否"
        );
        assert_eq!(
            窗口态文案(false, false, true),
            "焦点 无 · 最小化 否 · 最大化 是"
        );
    }
}
