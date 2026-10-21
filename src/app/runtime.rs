//! 运行时循环喵 tick 轮询 热键 播放都在这

use super::*;

fn 窗口态文案(焦点: bool, 最小化: bool, 最大化: bool) -> String {
    format!(
        "焦点 {} · 最小化 {} · 最大化 {}",
        if 焦点 { "有" } else { "无" },
        if 最小化 { "是" } else { "否" },
        if 最大化 { "是" } else { "否" },
    )
}

impl App {

    pub(super) fn tick(&mut self, ctx: &egui::Context) {
        self.frames_drawn += 1;
        if self.tick刻.is_none() {
            self.tick刻 = Some(std::time::Instant::now());
        }
        self.首帧居中(ctx);
        self.调试截图(ctx);
        let dt = ctx.input(|i| i.stable_dt);
        self.selftest.fps = if dt > 0.0 { 1.0 / dt } else { 0.0 };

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

        if !self.ff_已检测 && self.frames_drawn >= 1 {
            self.ff_已检测 = true;
            self.检测ffmpeg();
        }
        self.ffmpeg_tick(ctx);
        self.mui_tick(ctx);
        self.dlss_tick(ctx);

        self.设置落盘_tick(ctx);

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

        {
            let (running, prog, 总帧, 阶段) = {
                let g = self.shared.lock().unwrap_or_else(|e| e.into_inner());
                (g.running, g.progress, g.总帧, g.stage.clone())
            };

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

                self.分析后存盘();
            }
        }

        if self.analysis.is_some() && !self.shared.lock().unwrap_or_else(|e| e.into_inner()).running {
            if let Some(pv) = self.previewer.as_mut() {
                pv.request(self.cur);
                if let Some(f) = pv.poll() {
                    self.live = Some(f);
                }

                if pv.last_got != Some(self.cur) {
                    ctx.request_repaint_after(std::time::Duration::from_millis(60));
                }
            }
        }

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

    pub(super) fn ffmpeg_tick(&mut self, ctx: &egui::Context) {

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

                    if let Some(v) = self.open_path.clone() {
                        if self.analysis.is_none()
                            && !self.shared.lock().unwrap_or_else(|e| e.into_inner()).running
                        {
                            self.start_real(&v);
                        }
                    }
                }
                None => {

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

        if self.ff_探测中 || self.下载.is_some() {
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
        }
    }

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
                    self.gpu混合 = true;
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

    pub(super) fn 调试截图(&mut self, ctx: &egui::Context) {
        if let Some(idx) = self.焦点预置 {

            if self.frames_drawn >= 15 {
                self.焦点面板 = 面板::全部.get(idx.min(3)).copied();
            }
        }
        let Some((路径, 延迟, 已发)) = &mut self.调试截图 else {
            return;
        };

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

        let n = self.analysis.as_ref().map(|a| a.frames).unwrap_or(1).max(1);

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

            self.播放步进();
            跟随 = true;
            ctx.request_repaint();
        }
        if 跟随 {
            timeline::reveal(&mut self.timeline, self.cur);
        }
    }

    pub(super) fn 播放步进(&mut self) {
        let Some(a) = self.analysis.as_ref() else {
            self.playing = false;
            return;
        };
        let fps = if a.fps > 0.0 { a.fps } else { 60.0 };
        let n = a.frames.max(1);

        if let Some((f, ts)) = self.音频追帧 {
            if ts.elapsed() < std::time::Duration::from_millis(250) {
                return;
            }
            self.音频追帧 = None;
            self.启动播音(f);
            return;
        }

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
