//! 属性面板的「参数」列绘制（从 app.rs 拆出，2026-10-21）。

use super::*;

impl App {
    /// 属性子页：**参数**（内容独立滚动 —— 2026-10-17）
    pub(super) fn 属性_参数列(&mut self, ui: &mut egui::Ui) {
                ui.add_space(2.0);

                // ── 组 0：ffmpeg（独立分组 —— 2026-10-15 用户要求）──
                //
                // 管「用哪个 ffmpeg / 缺了怎么办」：状态条（就绪/缺失 + 云端下载）、
                // 重新检测、自定义位置、自动补下载。与性能组分开 —— 这些是**环境依赖**
                // 的设置；放最上 = 打开面板先确认执行者就绪。
                //
                // 「ffmpeg 优先使用 mui」：存在 ffmpeg_mui 时自动优先
                // （见 `ffmpeg_setup::候选`）；导出缺编码器时会自动换完整版（export.rs）。
                let (切f, 重f) =
                    crate::theme::属性组头(ui, T::参数_ffmpeg分组, self.参数组展开[0]);
                if 切f {
                    self.参数组展开[0] = !self.参数组展开[0];
                }
                if 重f {
                    // 重置：自动补下载回默认关（其它行各有自己的按钮/入口，无可复位值）
                    self.自动补下载 = false;
                    self.存性能设置();
                    self.selftest
                        .mark("属性面板重置按钮", "ffmpeg 组已复位");
                }
                if self.参数组展开[0] {
                    self.ffmpeg_状态条(ui);
                }

                // ══════════════════════════════════════════════════
                // PR「属性」面板布局
                //
                // 和 PR 真截图对齐的四条规则：
                //   ① **没有卡片框** —— 组与组之间靠"组名 + 一条灰线"分节，
                //      不再有底色块和描边（那是我们之前的做法，跟 PR 不像）
                //   ② 组头 = `⌄ 组名`，右端一个**重置圆形箭头**
                //   ③ 参数行 = `标签 … 蓝紫数值 … ◇`，三列对齐，行高 26px
                //   ④ 行悬停整行微亮
                // ══════════════════════════════════════════════════

                // ── 组 1：性能（分析管线）──
                //
                // ⚠️ 行序 = 真实分析管线的顺序（2026-10-15 重排，用户要求「设置项
                //    反映工作流程」）：① 硬件（解码 → 计算缩放，含 CUDA 联动）
                //    ② 解码微调（线程 → 跳过块滤波）③ 扫描组织（分段数 → GPU 混合
                //    → GPU 段位置）④ 采样（跳帧间隔）⑤ 段内池化（工作池 → NCC 硬件）
                //    ⑥（历史）两遍流水线。从上往下读 = 数据从解码到判定的流经顺序。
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
                    self.gpu混合 = true; // 历史最优默认（2026-10-17）
                    self.gpu段位置 = 1;  // 中后段
                    self.跳过去块滤波 = true;
                    self.流水线 = true;
                    self.ncc硬件 = 0;
                    self.自动补下载 = false;
                    // 跳帧间隔的 UI 已移入性能组（2026-10-15），重置也跟过来
                    self.skip = engine::Cfg::default().skip;
                    self.存性能设置(); // 复位即落盘（否则重启后旧值复活）
                    self.selftest.mark("属性面板重置按钮", "性能组已复位");
                }
                if self.参数组展开[1] {
                    // ── 分析侧**解码**硬件：{CPU, CUDA} ──
                    //
                    // 2026-10-12 按用户要求把原来的「冻结计算硬件」拆成两个独立下拉 ——
                    // 那一个下拉实际管的是**解码**，名字却叫「计算」。
                    //
                    // 这一行只管「谁把画面解出来」；缩放/灰度是下面「计算」那一行的事。
                    // `CUDA` 档实测比 CPU 慢 32%（NVDEC 只有单个固定功能单元，
                    // 而 32 核 CPU 能同时解多帧），保留是为了换显卡后能一键对比。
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

                    // ── 冻结前帧缩放硬件（**计算**）：{CPU, CUDA} ──
                    //
                    // 「计算」= 第 1 遍除解码之外唯一的活：把 1080p 缩到 400×225。
                    // （帧差本身极便宜。）CPU 的 `flags=area+accurate_rnd` 只要 0.81 s / 600 秒素材。
                    //
                    // ⚠️ 选 CUDA 会**自动把解码也切成 CUDA**（`scale_cuda` 要求帧留在显存），
                    // 协同结果会写进日志，不让用户莫名其妙。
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

                    // ── CPU 线程：1 ..= 逻辑线程−4，默认就是上限 ──
                    //
                    // 上限与"本机有多少线程"都是**运行时**算的（换台机器就变），
                    // 所以提示文案也得动态拼（`参数_CPU线程_提示`）。
                    {
                        // 上限 = 全部逻辑线程（不留核）；「留 4 个」的建议值仍在
                        // `hw::线程上限()` 里，只是不再强制（见该函数注释）。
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

                    // ── 跳过去块滤波：解码提速 9.5%，代价是约 0.6% 的帧判定翻转 ──
                    //
                    // 2026-10-15 上移至此（管线序：解码微调紧跟解码硬件；原在组尾）。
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

                    // ── 并行分段数：关 / 2 / 3 / 4 / 6 / 8 —— 段版（多段合并链）──
                    //
                    // 段版 = 把单管道拆成 N 段（每段一个 ffmpeg）并行扫描：
                    // 3 段实测最快（10.28s；输出与单管道逐字节等价，任一段失败自动回退）。
                    // 结构性依赖：CPU 解码（合并链路径）+ HUD + 池化 —— 不满足就
                    // 整行置灰 + 浮层解释原因，且显示**实际生效值**（关）。
                    {
                        // 下标 0 = CPU（`hw::解码硬件表` 的顺序即契约）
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
                                .unwrap_or(3) // 值不在表内 → 显示「4 段」档（新表下标 3）
                        } else {
                            0 // 显示实际生效值：关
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

                    // ── GPU 混合：一段交给显卡（NVDEC + canvasgrab）—— 2026-10-15 落地 ──
                    //
                    // 实测（通用-1，3C+1G）8.9s / 3182 帧/秒（比纯 CPU 快 ~0.9s），
                    // 输出逐字节等价（B59 全片 md5）。依赖：段版可用 + ffmpeg_mui。
                    // 缺 ffmpeg 时**不置灰**：点「开」= 从云端下载（约 22MB 单文件，完成自动开）。
                    {
                        let 硬卡因 = 判断段版是否可用(self.use_hud, self.工作池, self.冻结解码 == 0);
                        let 缺ffmpeg = self.ffmpeg_mui.is_none();
                        let 下载中 = self.mui下载.is_some();
                        let 浮层 = if let Some(因) = 硬卡因 {
                            format!("【当前不可用】{因}\n\n{}", T::说明_GPU混合)
                        } else if let Some((已, 总)) = self.mui下载 {
                            // 传输量是**压缩后**的，与「约 22MB（解压后）」对不上口径 —— 用百分比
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
                                    // 用户意图明确（点开）→ 触发下载；完成回调里自动开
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
                        // 下载进行中：行下方挂一条进度（点「开」触发的云端下载；
                        // 断点续传时进度从断点起跳）。缩进 26px 与属性行标签对齐。
                        if let Some((已, 总)) = self.mui下载 {
                            ui.horizontal(|ui| {
                                ui.add_space(26.0);
                                crate::theme::下载进度条(ui, 已, 总);
                            });
                        }
                    }

                    // ── GPU 段位置：末尾段（通用）/ 中后段（抹平内容慢段，实测更快）──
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

                    // ── 跳帧间隔（0~3，0 = 不跳）—— 2026-10-15 从「判据」组移入 ──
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

                    // ── 抽样步长 k：已定稿锁定 —— 只读展示（2026-10-15 用户要求）──
                    //
                    // 与「跳帧判据」一同定稿（2026-10-11）：显示实际值、不允许改。
                    crate::theme::属性只读行(ui, T::参数_跳帧K行, "1", T::说明_跳帧K);

                    // ── 工作池线程：0 = 关，2~上限 = 第 2 遍 NCC 的并行度 ──
                    //    NCC 是整条链最重且单线程的一段，默认开着（实测 1.25~1.34×）。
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

                    // ── NCC 计算硬件：CPU（AVX2 自动分派）/ CUDA（预留，未启用）──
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

                    // ── 两遍流水线：帧差与 HUD 重叠运行（历史机制，合并链下已无意义）──
                    //
                    // ⚠️ **不是想开就能开** —— 合并链（默认开）已把两遍并成一遍，
                    // 没有可重叠的对象；HUD 关着也没有第 2 遍（见 `流水线可用`）。
                    // 不满足就整行置灰 + 浮层解释原因，且显示**实际生效值**（关）——
                    // 别让用户以为设了没生效。引擎侧也有一层兜底 + 留痕（CLI 用）。
                    // 2026-10-15 管线重排：置底（它不在主路径上）。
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

                // ── 组 2：暂停检测（判据）──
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
                    // 跳帧间隔的重置随 UI 移入性能组（2026-10-15），不在这里动
                    self.selftest.mark("属性面板重置按钮", "判据组已复位");
                }
                if self.参数组展开[2] {
                    // ── 提示一律走浮层 tooltip（用户要求：不在面板上铺文本）──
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
                    // ── 删除无效暂停（2026-10-18）：短于「缓冲帧×2」的暂停 ──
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
                    // ── 跳跃暂停（2026-10-18）：边界大跳 + 暂停按钮位移 ──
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
                    // 两个开关行 —— PR 里是"填充/适合"那种胶囊按钮组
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
                    // ── 判定方式：逐帧 / 分段（区别说明挂在行提示浮层上）──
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

                    // ── 跳帧间隔已移入「分析性能」组（2026-10-15 按工作流重排）──
                    //
                    // 「跳帧间隔」（可改）与「抽样步长 k」（只读展示）现在都在性能组；
                    // 本组只留「判定方式」（逐帧/分段）这个真正的判据开关。

                    // ── 判据与抽样步长**不开放修改**（2026-10-11 定稿；2026-10-15 起
                    //    「抽样步长 k」在性能组以**只读行**展示：看得见、改不了）──
                    //
                    // · 判据固定「帧状态」：同窗口下比旧的「定长」少算 13% 帧、漏删少 24%。
                    // · 步长固定 k=1（窗口内逐帧）：k>1 只省 1~4% 实算帧，却开始出误删
                    //   —— 而 P0 的底线是**误删必须为 0**。
                    // 两者仍留在 `Cfg` 里，供 `--bench --rule 0|1 --k N` 做同机 A/B 复现。
                    // 「跳帧间隔」仍是可改的（0~3）—— 已移到上面的「分析性能」组。
                    self.selftest.mark("属性面板参数行", "判据组（判据/k 已定稿隐藏）");
                }

                    // 注（2026-10-19）：本组（编码格式/硬件/效率/容器/音频/输出名/
                    // CPU 分段 + 导出按钮）已整体搬到「导出」页 —— 编辑页只做剪辑。

    }

    /// 属性子页：**元数据**（内容独立滚动 —— 2026-10-17）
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
                                // 文件名**换行**显示（2026-10-17 用户反馈：名称过长
                                // 会把面板撑大）——`wrap()` 让它按面板宽折行，
                                // 一长条最多占几行，不再把横向尺寸顶出去。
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

                    // 进度条已移到底部状态栏（2026-10-17 用户要求：放信息栏中间、
                    // 基本吃满剩余长度）—— 此面板不再重复显示。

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
