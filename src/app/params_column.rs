//! 属性面板两列喵 元数据和参数

use super::*;

impl App {

    pub(super) fn 属性_参数列(&mut self, ui: &mut egui::Ui) {
                ui.add_space(2.0);

                let (切f, 重f) =
                    crate::theme::属性组头(ui, T::参数_ffmpeg分组, self.参数组展开[0]);
                if 切f {
                    self.参数组展开[0] = !self.参数组展开[0];
                }
                if 重f {

                    self.自动补下载 = false;
                    self.存性能设置();
                    self.selftest
                        .mark("属性面板重置按钮", "ffmpeg 组已复位");
                }
                if self.参数组展开[0] {
                    self.ffmpeg_状态条(ui);
                }

                let (切性, 重性) = crate::theme::属性组头(
                    ui,
                    T::参数_性能分组,
                    self.参数组展开[1],
                );
                if 切性 {
                    self.参数组展开[1] = !self.参数组展开[1];
                }
                if 重性 {
                    self.冻结解码 = 0;
                    self.冻结计算 = 0;
                    self.cpu线程 = engine::hw::默认线程();
                    self.工作池 = engine::hw::默认池();
                    self.分段数 = 4;
                    self.gpu混合 = true;
                    self.gpu段位置 = 1;
                    self.跳过去块滤波 = true;
                    self.流水线 = true;
                    self.ncc硬件 = 0;
                    self.自动补下载 = false;

                    self.skip = engine::Cfg::default().skip;
                    self.存性能设置();
                    self.selftest.mark("属性面板重置按钮", "性能组已复位");
                }
                if self.参数组展开[1] {

                    {
                        let 名: Vec<String> = engine::hw::解码硬件表
                            .iter()
                            .map(|h| h.取显示名())
                            .collect();
                        let 名: Vec<&str> = 名.iter().map(String::as_str).collect();
                        let 说: Vec<String> = engine::hw::解码硬件表
                            .iter()
                            .map(|h| h.取说明())
                            .collect();
                        let 说: Vec<&str> = 说.iter().map(String::as_str).collect();
                        if let Some(i) = crate::theme::属性下拉(
                            ui,
                            T::参数_冻结解码行,
                            &名,
                            self.冻结解码.min(engine::hw::解码硬件表.len() - 1),
                            &说,
                            T::参数_冻结解码_提示,
                            false,
                            &[],
                        ) {
                            let (解, 算) = 联动硬件(true, i, self.冻结计算);
                            let 连累了计算 = 算 != self.冻结计算;
                            self.冻结解码 = 解;
                            self.冻结计算 = 算;
                            self.selftest
                                .mark("冻结解码硬件下拉", engine::hw::解码硬件表[解].取短名());
                            if 连累了计算 {
                                self.selftest.mark(
                                    "联动",
                                    "解码回 CPU ⇒ 计算也回 CPU（GPU 缩放要显存帧）",
                                );
                            }
                            self.存性能设置();
                        }
                    }

                    {
                        let 名: Vec<String> = engine::hw::计算硬件表
                            .iter()
                            .map(|h| h.取显示名())
                            .collect();
                        let 名: Vec<&str> = 名.iter().map(String::as_str).collect();
                        let 说: Vec<String> = engine::hw::计算硬件表
                            .iter()
                            .map(|h| h.取说明())
                            .collect();
                        let 说: Vec<&str> = 说.iter().map(String::as_str).collect();
                        if let Some(i) = crate::theme::属性下拉(
                            ui,
                            T::参数_冻结计算行,
                            &名,
                            self.冻结计算.min(engine::hw::计算硬件表.len() - 1),
                            &说,
                            T::参数_冻结计算_提示,
                            false,
                            &[],
                        ) {
                            let (解, 算) = 联动硬件(false, i, self.冻结解码);
                            let 带上了解码 = 解 != self.冻结解码;
                            self.冻结解码 = 解;
                            self.冻结计算 = 算;
                            self.selftest
                                .mark("冻结计算硬件下拉", engine::hw::计算硬件表[算].取短名());
                            if 带上了解码 {
                                self.selftest.mark(
                                    "联动",
                                    "计算切 CUDA ⇒ 解码也切 CUDA（GPU 缩放要显存帧）",
                                );
                            }
                            self.存性能设置();
                        }
                    }

                    {

                        let 上限 = engine::hw::全部线程();
                        let mut v = self.cpu线程.min(上限).max(1) as f32;
                        if crate::theme::属性行(
                            ui,
                            T::参数_CPU线程行,
                            &mut v,
                            1.0..=上限 as f32,
                            "",
                            0,
                            true,
                            &T::参数_CPU线程_提示(上限, engine::hw::逻辑线程数()),
                        ) {
                            self.cpu线程 = (v.round() as usize).clamp(1, 上限);
                            self.selftest.mark("CPU线程", &self.cpu线程.to_string());
                            self.存性能设置();
                        }
                    }

                    if let Some(i) = crate::theme::属性开关(
                        ui,
                        T::参数_跳过去块滤波行,
                        &[T::通用_开, T::通用_关],
                        if self.跳过去块滤波 { 0 } else { 1 },
                        T::说明_跳过去块滤波,
                        false,
                    ) {
                        self.跳过去块滤波 = i == 0;
                        self.selftest.mark(
                            "跳过去块滤波",
                            if self.跳过去块滤波 { "开" } else { "关" },
                        );
                        self.存性能设置();
                    }

                    {

                        let 解码是cpu = self.冻结解码 == 0;
                        let 卡因 = 判断段版是否可用(self.use_hud, self.工作池, 解码是cpu);
                        let 浮层 = match 卡因 {
                            Some(因) => format!("【当前不可用】{因}\n\n{}", T::说明_分段数),
                            None => T::说明_分段数.to_owned(),
                        };
                        let 当前 = if 卡因.is_none() {
                            T::参数_分段数_值
                                .iter()
                                .position(|&n| n == self.分段数)
                                .unwrap_or(3)
                        } else {
                            0
                        };
                        if let Some(i) = crate::theme::属性下拉(
                            ui,
                            T::参数_分段数行,
                            &T::参数_分段数_选项,
                            当前,
                            &T::参数_分段数_选项说明,
                            &浮层,
                            卡因.is_some(),
                            &[],
                        ) {
                            self.分段数 = T::参数_分段数_值[i];
                            self.selftest
                                .mark("并行分段数", T::参数_分段数_选项[i]);
                            self.存性能设置();
                        }
                    }

                    {
                        let 硬卡因 = 判断段版是否可用(self.use_hud, self.工作池, self.冻结解码 == 0);
                        let 缺ffmpeg = self.ffmpeg_mui.is_none();
                        let 下载中 = self.mui下载.is_some();
                        let 浮层 = if let Some(因) = 硬卡因 {
                            format!("【当前不可用】{因}\n\n{}", T::说明_GPU混合)
                        } else if let Some((已, 总)) = self.mui下载 {

                            let 百分比 = if 总 > 0 { (已 * 100 / 总).min(100) } else { 0 };
                            format!("正在从云端下载 ffmpeg_mui：{百分比}%……")
                        } else if 缺ffmpeg {
                            format!(
                                "{}\n\n· 尚缺 ffmpeg_mui —— 点「开」从云端下载（约 22MB，一次就好）",
                                T::说明_GPU混合
                            )
                        } else {
                            T::说明_GPU混合.to_owned()
                        };
                        if let Some(i) = crate::theme::属性开关(
                            ui,
                            T::参数_GPU混合行,
                            &[T::通用_开, T::通用_关],
                            if self.gpu混合 && 硬卡因.is_none() && !缺ffmpeg { 0 } else { 1 },
                            &浮层,
                            硬卡因.is_some(),
                        ) {
                            if i == 0 {
                                if 缺ffmpeg {

                                    if !下载中 {
                                        self.开始下载mui();
                                    }
                                } else {
                                    self.gpu混合 = true;
                                    self.selftest.mark("GPU混合", "开");
                                    self.存性能设置();
                                }
                            } else {
                                self.gpu混合 = false;
                                self.selftest.mark("GPU混合", "关");
                                self.存性能设置();
                            }
                        }

                        if let Some((已, 总)) = self.mui下载 {
                            ui.horizontal(|ui| {
                                ui.add_space(26.0);
                                crate::theme::下载进度条(ui, 已, 总);
                            });
                        }
                    }

                    {
                        let 混合卡因 = 判断GPU混合是否可用(
                            self.use_hud,
                            self.工作池,
                            self.冻结解码 == 0,
                            self.ffmpeg_mui.is_some(),
                        );
                        let 卡因 = if 混合卡因.is_some() {
                            混合卡因
                        } else if !self.gpu混合 {
                            Some(T::GPU段位置_禁用于_混合关)
                        } else {
                            None
                        };
                        let 浮层 = match 卡因 {
                            Some(因) => format!("【当前不可用】{因}\n\n{}", T::说明_GPU段位置),
                            None => T::说明_GPU段位置.to_owned(),
                        };
                        if let Some(i) = crate::theme::属性开关(
                            ui,
                            T::参数_GPU段位置行,
                            &["末尾段", "中后段"],
                            if self.gpu段位置 == 1 && 卡因.is_none() { 1 } else { 0 },
                            &浮层,
                            卡因.is_some(),
                        ) {
                            self.gpu段位置 = i;
                            self.selftest.mark(
                                "GPU段位置",
                                if i == 1 { "中后段" } else { "末尾段" },
                            );
                            self.存性能设置();
                        }
                    }

                    {
                        let mut v = self.skip as f32;
                        if crate::theme::属性行(
                            ui,
                            T::参数_跳帧,
                            &mut v,
                            0.0..=3.0,
                            "",
                            0,
                            true,
                            T::说明_跳帧,
                        ) {
                            self.skip = v.round() as usize;
                            self.selftest.mark("属性行拖拽改值", "跳帧间隔");
                            self.存性能设置();
                        }
                    }

                    crate::theme::属性只读行(ui, T::参数_跳帧K行, "1", T::说明_跳帧K);

                    {
                        let 上限 = engine::hw::全部线程();
                        let mut v = self.工作池.min(上限) as f32;
                        if crate::theme::属性行(
                            ui,
                            T::参数_工作池行,
                            &mut v,
                            0.0..=上限 as f32,
                            "",
                            0,
                            true,
                            &T::参数_工作池_提示(engine::hw::默认池(), engine::hw::逻辑线程数()),
                        ) {
                            self.工作池 = (v.round() as usize).clamp(0, 上限);
                            self.selftest.mark("工作池线程", &self.工作池.to_string());
                            self.存性能设置();
                        }
                    }

                    {
                        let 名: Vec<String> = engine::hud::计算硬件::表
                            .iter()
                            .map(|c| c.取显示名())
                            .collect();
                        let 名: Vec<&str> = 名.iter().map(String::as_str).collect();
                        let 说: Vec<String> = engine::hud::计算硬件::表
                            .iter()
                            .map(|c| c.取说明())
                            .collect();
                        let 说: Vec<&str> = 说.iter().map(String::as_str).collect();
                        if let Some(i) = crate::theme::属性下拉(
                            ui,
                            T::参数_NCC硬件行,
                            &名,
                            self.ncc硬件.min(engine::hud::计算硬件::表.len() - 1),
                            &说,
                            T::参数_NCC硬件_提示,
                            false,
                            &[],
                        ) {
                            self.ncc硬件 = i;
                            self.selftest
                                .mark("NCC计算硬件", engine::hud::计算硬件::表[i].取短名());
                            self.存性能设置();
                        }
                    }

                    let 流水线卡因 = 判断流水线是否可用(self.use_hud, self.冻结解码 == 0);
                    let 流水线浮层 = match 流水线卡因 {
                        Some(因) => format!("【当前不可用】{因}\n\n{}", T::说明_流水线),
                        None => T::说明_流水线.to_owned(),
                    };
                    if let Some(i) = crate::theme::属性开关(
                        ui,
                        T::参数_流水线行,
                        &[T::通用_开, T::通用_关],
                        if self.流水线 && 流水线卡因.is_none() { 0 } else { 1 },
                        &流水线浮层,
                        流水线卡因.is_some(),
                    ) {
                        self.流水线 = i == 0;
                        self.selftest.mark(
                            "两遍流水线",
                            if self.流水线 { "开" } else { "关" },
                        );
                        self.存性能设置();
                    }
                }

                ui.add_space(4.0);
                let (切判, 重判) = crate::theme::属性组头(
                    ui,
                    T::参数_判据分组,
                    self.参数组展开[2],
                );
                if 切判 {
                    self.参数组展开[2] = !self.参数组展开[2];
                }
                if 重判 {
                    let d = engine::Cfg::default();
                    self.freeze_diff = d.freeze_diff;
                    self.hud_thresh = d.hud_thresh;
                    self.最短段 = d.min_seg as u32;
                    self.keep_frames = d.keep_head as u32;
                    self.删除无效暂停 = d.删除无效暂停;
                    self.跳跃暂停反向缓冲 = d.跳跃暂停反向缓冲;
                    self.use_hud = d.use_hud;
                    self.per_frame = d.per_frame;

                    self.selftest.mark("属性面板重置按钮", "判据组已复位");
                }
                if self.参数组展开[2] {

                    let a = crate::theme::属性行对数(
                        ui,
                        "冻结帧判定阈值",
                        &mut self.freeze_diff,
                        0.005..=0.5,
                        "",
                        3,
                        true,
                        T::参数_冻结阈值_提示,
                    );
                    if a {
                        self.selftest.mark("属性行拖拽改值", "冻结阈值");
                    }
                    let b = crate::theme::属性行(
                        ui,
                        "HUD图标相似度阈值",
                        &mut self.hud_thresh,
                        0.50..=0.99,
                        "",
                        2,
                        true,
                        T::参数_HUD阈值_提示,
                    );
                    let _ = b;
                    let mut 最短 = self.最短段 as f32;
                    if crate::theme::属性行(
                        ui,
                        "最短段长",
                        &mut 最短,
                        1.0..=60.0,
                        " 帧",
                        0,
                        true,
                        T::参数_最短时长_提示,
                    ) {
                        self.最短段 = 最短.round().max(1.0) as u32;
                    }
                    let mut 留帧 = self.keep_frames as f32;
                    if crate::theme::属性行(
                        ui,
                        "缓冲帧",
                        &mut 留帧,
                        0.0..=60.0,
                        " 帧",
                        0,
                        true,
                        T::参数_缓冲帧_提示,
                    ) {
                        self.keep_frames = 留帧.round() as u32;
                    }

                    if let Some(i) = crate::theme::属性开关(
                        ui,
                        "删除无效暂停",
                        &["启用", "关闭"],
                        if self.删除无效暂停 { 0 } else { 1 },
                        "短于「缓冲帧×2」的短暂停视为无效暂停；启用=整段剪掉（不施缓冲帧）",
                        false,
                    ) {
                        self.删除无效暂停 = i == 0;
                    }

                    if let Some(i) = crate::theme::属性开关(
                        ui,
                        "跳跃暂停·只留缓冲帧",
                        &["启用", "关闭"],
                        if self.跳跃暂停反向缓冲 { 0 } else { 1 },
                        "「跳跃暂停」＝进出边界各一次大跳、且暂停按钮发生位移（普通判据抓不到那种）；启用=段首尾只保留缓冲帧，其余剪掉",
                        false,
                    ) {
                        self.跳跃暂停反向缓冲 = i == 0;
                    }

                    if let Some(i) = crate::theme::属性开关(
                        ui,
                        "依据 HUD 判断暂停",
                        &["启用", "关闭"],
                        if self.use_hud { 0 } else { 1 },
                        T::参数_HUD判据_提示,
                        false,
                    ) {
                        self.use_hud = i == 0;
                    }

                    if let Some(i) = crate::theme::属性开关(
                        ui,
                        T::参数_逐帧分段,
                        &["逐帧", "分段"],
                        if self.per_frame { 0 } else { 1 },
                        T::说明_逐帧分段,
                        false,
                    ) {
                        self.per_frame = i == 0;
                        self.selftest.mark("属性面板参数行", "判定方式切换");
                    }

                    self.selftest.mark("属性面板参数行", "判据组（判据/k 已定稿隐藏）");
                }

    }

    pub(super) fn 属性_元数据列(&mut self, ui: &mut egui::Ui) {
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        if ui.button(T::参数_打开视频).clicked() {
                            self.open_system_dialog();
                        }
                        if ui
                            .add_enabled(self.video.is_some(), egui::Button::new(T::参数_重新分析))
                            .on_hover_text(T::参数_重新分析_提示)
                            .clicked()
                        {
                            if let Some(v) = self.video.clone() {
                                self.start_real(&v);
                            }
                        }
                    });
                    ui.horizontal(|ui| {
                        if ui.button(T::参数_重置).clicked() {
                            self.analysis = None;
                            self.live = None;
                            self.cur = 0;
                            self.previewer = None;
                        }
                        match &self.video {
                            Some(v) => {
                                let name = std::path::Path::new(v)
                                    .file_name()
                                    .map(|s| s.to_string_lossy().to_string())
                                    .unwrap_or_else(|| v.clone());

                                ui.add(
                                    egui::Label::new(egui::RichText::new(name).weak()).wrap(),
                                );
                            }
                            None => {
                                ui.weak(T::参数_未打开视频);
                            }
                        }
                    });
                    self.selftest.mark("按钮 Button", "");

                    if let Some(a) = self.analysis.clone() {
                        crate::theme::内部分隔线(ui);
                        egui::Grid::new("stats").num_columns(2).striped(true).show(ui, |ui| {
                            ui.label(T::统计_总帧数);
                            ui.label(format!("{}", a.frames));
                            ui.end_row();
                            ui.label(T::统计_总时长);
                            ui.label(T::统计_时长秒(a.duration()));
                            ui.end_row();
                            ui.label(T::统计_暂停段);
                            ui.label(T::统计_段(a.segments.len()));
                            ui.end_row();
                            ui.label(T::统计_拟删除);
                            ui.label(T::统计_帧与时长(a.deleted_frames(), a.seconds_saved()));
                            ui.end_row();
                            ui.label(T::统计_确定误删);
                            ui.label(T::统计_帧(a.certain_misdelete()));
                            ui.end_row();
                            ui.label(T::统计_判据);
                            ui.label(if a.used_hud { T::判据_全量 } else { T::判据_仅冻结 });
                            ui.end_row();
                            ui.label(T::统计_手动抢救);
                            ui.label(T::统计_帧(a.kept_frames()));
                            ui.end_row();
                            ui.label(T::统计_分析耗时);
                            ui.label(T::统计_耗时(a.elapsed_ms, a.frames));
                            ui.end_row();
                        });
                        self.selftest.mark("网格 Grid", "统计表 + 段列表");
                    }

    }
}
