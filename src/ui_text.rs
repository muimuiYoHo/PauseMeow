//! ─────────────────────────────────────────────────────────────────
//!  界面文案集中地 —— **想改产品里的任何描述，改这个文件就够了。**
//!
//!  约定：
//!    · 静态文案 = `const`，直接改值即可
//!    · 带参数的 = 小函数，可以自由重排 `{}` 的位置
//!    · 命名用中文，方便 Ctrl+F 搜
//!    · `egui` 能力自检的条目名在 `selftest.rs`（那些同时是查找用的 key，改动要同步）
//!    · CLI 控制台输出（`--bench` / `--grab` / `--dump`）在 `main.rs`，属开发工具输出，未纳入
//! ─────────────────────────────────────────────────────────────────

// 中文天然不满足 Rust 的 snake_case / UPPER_CASE 约定所以整个模块关掉这两个 lint 看不见心不烦（￣︶￣）↗　
#![allow(non_snake_case, non_upper_case_globals)]

// ══════════════════════════ 窗口 / 应用 ══════════════════════════

/// 窗口标题（也用于任务栏）
pub const 应用标题: &str = "暂停喵 — beta2-功能性测试";

// ══════════════════════════ 面板与布局 ══════════════════════════

pub const 面板名_参数: &str = "属性";
pub const 面板名_预览: &str = "节目";
pub const 面板名_操作: &str = "操作";
pub const 面板名_时间: &str = "时间线";

pub const 菜单_面板布局: &str = "面板布局";
// ⚠️ 拖拽改停靠位暂时停用（2026-10-10，见 `app.rs::ui` 里的说明）：
//    菜单上的说明与抓手提示都改成"用菜单切换"，不再承诺拖动。
pub const 布局_说明: &str = "用这个菜单切换每个面板的停靠位（停用）";
/// 拖到窗口外时覆盖层中央显示的提示 —— 对应 PR 的 DragLeave
#[allow(dead_code)]
pub const 布局_取消停靠: &str = "松手取消";
// ── 崩溃提示（见 main.rs 的 安装崩溃钩子）──
pub const 崩溃_标题: &str = "暂停喵 遇到了一个错误";
pub const 崩溃_建议: &str = "程序即将退出，把上面这条信息/panic 日志给我喵";
pub const 布局_恢复默认: &str = "恢复默认布局";
pub const 布局_拖动提示: &str = "拖拽改停靠位暂时停用（抓手判定还没修好）";
pub const 布局_双击重置: &str = "双击标题栏把本面板尺寸恢复默认";

pub const 停靠_左: &str = "左侧";
pub const 停靠_右: &str = "右侧";
pub const 停靠_上: &str = "顶部";
pub const 停靠_下: &str = "底部";
pub const 停靠_中: &str = "中央";

/// 拖动时覆盖层中央的"面板 → 位置"文案（拖拽改位停用期间无人调用）
#[allow(dead_code)]
pub fn 布局_面板在某位(面板: &str, 位: &str) -> String {
    format!("{} → {}", 面板, 位)
}

// ══════════════════════════ 菜单栏 ══════════════════════════

pub const 菜单_文件: &str = "文件";
pub const 菜单_编辑: &str = "编辑";
pub const 菜单_视图: &str = "视图";
pub const 菜单_帮助: &str = "帮助";

// ══════════════════════════ 插件（2026-10-17 由「额外组件」改造）══════════════════════════

/// 菜单项（「帮助」前面）——插件管理（按能力打包的组件，按需下载）
pub const 菜单_插件: &str = "插件";
/// 「插件」菜单的第一项（固定）：打开插件管理窗口（2026-10-17 用户定案）
pub const 插件_管理: &str = "插件管理";
/// 「视图 → 面板焦点」（2026-10-17 用户新增：指定面板获得焦点）
pub const 菜单_面板焦点: &str = "面板焦点";
pub const 焦点_说明: &str = "选一个面板名 → 它获得焦点（青色边框；与鼠标点击同一套机制）";

pub const 插件_窗口标题: &str = "插件";

pub const 插件_说明: &str = "\
插件按能力打包，只在用到时下载（支持断点续传）。**点插件名称**看各自详情。

· mui —— 视频引擎：分析加速 / GPU 混合 / 导出全链
· CUDA —— 超分链：dlisr_upscale 工具 + DLISR 引擎（×2/×4/×8 超分）
· DLSS —— DLAA 画质增强 + 帧生成：zt_dlssg 工具 + DLSS 引擎
· 音频提纯 —— 底噪 / 环境音清理（筹备中，暂未开放）
  引擎 / 工具优先从本机借用（驱动 / NVIDIA App / 已装游戏），借不到才云端下载";

pub const 插件_mui名: &str = "插件 · mui";
pub const 插件_mui说明: &str = "视频引擎 ffmpeg_mui（约 23MB）：分析链 / GPU 混合 / 导出链共用。缺失时点「下载」，完成后自动可用。";
pub const 插件_cuda名: &str = "插件 · CUDA";
pub const 插件_cuda说明: &str = "超分链组件：dlisr_upscale 工具（云端下载）+ DLISR 引擎（从本机 NVIDIA App 复制）。×2 / ×4 / ×8 超分导出用。";
pub const 插件_dlss名: &str = "插件 · DLSS";
pub const 插件_提纯名: &str = "插件 · 音频提纯";
pub const 插件_筹备中: &str = "筹备中";
/// 列表里项名的悬停提示
pub const 插件_点名字提示: &str = "点开 = 该项详情（独立子窗，标题就是项名）";
/// 「音频提纯」条目说明（预增：规划中，暂未开放 —— 2026-10-17 用户要求）
pub const 插件_提纯说明: &str = "音频提纯（筹备中）：清理底噪 / 环境杂音、突出人声 —— \
试听更干净、暂停判据的音频侧也更稳。尚未开放下载，上线后这里会出现模型选择与下载入口。";

/// 插件列表第 i 项的**名称**（子窗标题 = 它；索引：0=mui / 1=CUDA / 2=DLSS / 3=音频提纯）
pub fn 插件_项名(i: usize) -> &'static str {
    match i {
        0 => 插件_mui名,
        1 => 插件_cuda名,
        2 => 插件_dlss名,
        _ => 插件_提纯名,
    }
}
pub const 插件_dlss说明: &str = "DLSS 组件：zt_dlssg 工具（云端下载）+ 帧生成 / DLAA 引擎。引擎优先借用本机（驱动 / 已装游戏自带副本），借不到才云端下载。";
pub const 插件_下载缺失: &str = "下载缺失";

pub const 组件_就绪: &str = "就绪";
pub const 组件_缺失: &str = "缺失";
pub const 组件_下载: &str = "下载";
pub const 组件_刷新: &str = "刷新状态";
pub const 组件_下载中: &str = "下载中…";

/// 「就绪 · v310.6.0」样式的版本后缀（版本为空则只有「就绪」）

pub const 文件_打开_系统对话框: &str = "打开视频(Windows)";
pub const 文件_打开_内置选择器: &str = "打开视频(Rust)";
pub const 文件_退出: &str = "退出";

pub const 编辑_重置参数: &str = "重置参数";
pub const 编辑_清空日志: &str = "清空日志";

pub const 视图_自检面板: &str = "应用自检";
pub const 视图_叠加匹配分: &str = "时间轴叠加匹配分";
pub const 视图_叠加帧差: &str = "时间轴叠加帧差";
pub const 视图_深色主题: &str = "深色主题";

// ── 帮助：三个入口开同一个浮窗的三页 ──
//
// 曾经删过一次（那时候里面是「关于本喵 + 对话框演示」），现在按用户要求加回来，
// 内容换成真有用的三页：本喵 / 字体 / 许可证。
pub const 帮助_关于本喵: &str = "关于本喵";
pub const 帮助_关于字体: &str = "关于字体";
pub const 帮助_关于许可: &str = "关于LICENSE";
/// 菜单里的条目顺序。**同时当三个浮窗的标题**（一一对应，改一处两边一起变）。
pub const 帮助_条目: [&str; 3] = [帮助_关于本喵, 帮助_关于字体, 帮助_关于许可];

/// 菜单栏右侧的自检进度
pub fn 自检进度(已通过: usize, 总数: usize) -> String {
    format!("自检 {}/{}", 已通过, 总数)
}

// ══════════════════════════ 侧栏：参数 ══════════════════════════

/// 属性面板的两个子面板（2026-10-17 用户要求）
pub const 子面板_元数据: &str = "元数据";
pub const 子面板_参数: &str = "参数";
/// 「ffmpeg」独立组（2026-10-15 用户要求）—— 管「用哪个 ffmpeg / 缺了怎么办」：
/// 状态条（就绪/缺失 + 云端下载）、重新检测、自定义位置、自动补下载。
pub const 参数_ffmpeg分组: &str = "ffmpeg";
/// 「性能」组 —— 放在「检测暂停」**上面**：先定"用谁算"，再调"怎么判"
pub const 参数_性能分组: &str = "分析性能";
/// 「性能」组的**解码**行 —— 2026-10-12 从「冻结计算硬件」里**独立出来**。
///
/// 拆分前一个下拉同时管「解码参数」和「滤镜链」，名字却叫「计算」——名不副实。
/// 现在：**解码**管「谁把画面解出来」，**计算**（下一行）管「谁做缩放」。
/// 2026-10-13 用户定名：解码行 =「分析侧解码硬件」，计算行 =「冻结分析硬件」。
pub const 参数_冻结解码行: &str = "分析侧解码硬件";
/// 「性能」组的**计算**行（就是原来的「冻结计算硬件」改名）
pub const 参数_冻结计算行: &str = "冻结分析硬件";
pub const 参数_判据分组: &str = "分析设置";
pub const 参数_导出分组: &str = "导出";
pub const 参数_输出名默认: &str = "1.mp4";

/// 「解码硬件」这一行的浮层说明（选项各自的长说明挂在每个选项上）
pub const 参数_冻结解码_提示: &str = "\
分析侧用谁把画面解出来

· CPU：软件解码 —— **实测最快**（1204 帧/秒）
· CUDA：显卡 NVDEC —— 实测**比 CPU 慢 32%**（912 帧/秒），
  而且解码单元已经 99% 满负荷。留着是为了换显卡 / 换 ffmpeg 后能一键对比

⚠️ 与下一行的联动（界面上是硬约束）：
· 下面「冻结分析硬件」切到 CUDA 时，这一行会**自动跟着切到 CUDA**
· 这一行切回 CPU 时，下面「冻结分析硬件」也会自动跟着回 CPU

⚠️ 合并链与「并行分段数」只在 **CPU 解码**路径可用：
· 选 CUDA 会退回旧两遍结构（更慢），且「并行分段数」失效

分析中不会生效";

/// 「计算硬件」这一行的浮层说明
pub const 参数_冻结计算_提示: &str = "\
分析侧用谁做缩放（1080p → 400×225 的帧差图）

· CPU：`scale=400:225:flags=area+accurate_rnd` —— 几乎免费（600 秒素材仅 0.81 s）
· CUDA：`scale_cuda` —— **要求帧留在显存**，所以选它时上面的解码会**一起切到 CUDA**
  （这个组合是硬约束，界面已联动，不会让你选出「CPU 解码 + CUDA 计算」）

· ⚠️ 端到端实测：走 CUDA 反而慢 22%（两遍并行抢 CPU + 显存往返）
· ⚠️ 切到 CUDA 会连带失去合并链与「并行分段数」（它们只在纯 CPU 路径可用）
· 反过来：把上面解码切回 CPU 时，这里会自动跟着回 CPU

下面「NCC 计算硬件」管的是图标匹配（另一类计算），与这里无关

分析中不会生效";

pub const 参数_CPU线程行: &str = "CPU 线程";

/// 「CPU 线程」这一行的浮层说明。上限与当前值都是**运行时**算出来的，所以是函数。
pub fn 参数_CPU线程_提示(上限: usize, 本机: usize) -> String {
    format!(
        "\
分析时喂给 ffmpeg 的cpu线程数(-threads)

· 本机逻辑线程是 {本机} → 可填 1~{上限}，默认 {上限} (压榨)
· 仅对Cpu相关过程生效"
    )
}

// ══════════════════════════ 判定精度：逐帧 / 分段 / 跳帧 ══════════════════════════

pub const 说明_逐帧分段: &str = "\
逐帧 = 按帧判断
· 代价：可能残留「按了暂停但其实在操作」的静止画面

分段 = 按段判断，只要有操作帧就整段保留
· 代价：冗余帧过多";

pub const 说明_跳帧: &str = "\
从第1帧开始每分析 1 帧后跳过 N 帧分析下一帧
N ∈(0,3)
0 = 逐帧

不是不能＞3，是我不给
";

pub const 参数_跳帧: &str = "跳帧间隔";
pub const 参数_逐帧分段: &str = "判定方式";

/// 「抽样步长 k」只读行（2026-10-11 定稿锁定，恒为 1 —— 只读展示）
pub const 参数_跳帧K行: &str = "抽样步长 k";

/// 「抽样步长 k」的锁定说明（只读行的浮层 tooltip）
pub const 说明_跳帧K: &str = "\
已定稿锁定（2026-10-11）：k 恒为 1（窗口内逐帧）—— 显示实际值，不开放修改

· k > 1 只省 1~4% 实算帧，却开始出误删 —— 误删必须为 0
·「跳帧判据」同样定稿锁定（帧状态）：比旧的定长少算 13% 帧、漏删少 24%
· 两者仍留在引擎配置里，供 `--bench --rule 0|1 --k N` 做同机 A/B 复现";


// ── 判据组的行提示（浮层 tooltip 用，不在面板上铺文本）──

pub const 参数_冻结阈值_提示: &str = "\
相邻2个采样帧画面变化低于此值则视为「冻结帧」，画面完全静止时帧差≈0
";

pub const 参数_HUD阈值_提示: &str = "\
游戏 HUD 图标相似度
";

pub const 参数_最短时长_提示: &str = "\
比这更短的暂停段会直接丢弃不视为删除帧
";

pub const 参数_缓冲帧_提示: &str = "\
每个暂停段的头尾各保留帧数";

pub const 参数_HUD判据_提示: &str = "\
用游戏图标判断暂停态，识别失败会退回冻结识别，可能会被误判，记得人工检查";

/// 「导出硬件」这一行的浮层说明（2026-10-16 改名自「编码器」+ 扩为四档）——
/// 逐档的细节挂在每个选项自己的浮层上（见 `导出硬件::说明`）。
pub const 说明_导出硬件: &str = "\
用哪套硬件跑导出

· CPU：软解 + 软编（兼容性最好）
· GPU：软解 + NVENC 硬编
· CUDA：NVDEC 硬解 + NVENC 硬编（全显卡链；原「CUDA 硬解」开关并入此档）
· DLSS：AI 超分导出（RTX VSR 引擎）—— 集成准备中，尚未接入（已置灰）";

pub const 说明_编码格式: &str = "\
输出的编码格式
";

pub const 参数_编码格式行: &str = "编码格式";

/// 「编码效率选择」下拉（2026-10-16 用户设计，2026-10-17 修订）——取代此前的
/// 「保留原关键帧」「切点吸附关键帧」两个开关：
/// 关键帧直通 = 直通优先（吸附切点）；视觉无损 = 全程 crf14/cq17、切点帧精确。
/// 直通不可行时自动转视觉无损（用户定案：绝不退回普通有损）。
pub const 参数_编码效率行: &str = "编码效率选择";

/// 「超分分辨率」行（DLSS 链专属，2026-10-16）
pub const 参数_超分分辨率行: &str = "超分辨率";

pub const 说明_超分分辨率: &str = "\
AI 超分（DLSS 档专属）：输出 = 源分辨率 × 倍数

DLAA = 不变分辨率（1×）的画面增强：DLSS 抗锯齿引擎去锯齿/微锐化/颗粒收敛。
×2 / ×4 / ×8 = 引擎原生倍数**零缩放直达**，不做重采样对齐：
540p×2=1080p、1080p×2=4K、480p×8≈4K 级。";

/// 「插帧帧率」行（DLSS 链专属，2026-10-16）
pub const 参数_插帧帧率行: &str = "帧生成";

pub const 说明_插帧帧率: &str = "\
DLSS 帧生成（DLSS 档专属）：在相邻帧之间 AI 生成中间帧

×2 = 帧数翻倍（30→60fps）；×4 = 两级连乘（30→120fps）。
内置场景切换检测（auto-reset）：镜头切换/菜单弹出处自动用干净帧替代插值伪影。
插帧会让超分帧数成倍增加——耗时也成倍增加。";

/// 超分/插帧两行在非 DLSS 档位的置灰原因（浮层用）。
pub const 超分插帧_禁用于: &str = "仅在「导出硬件 = DLSS」时可用——AI 超分/插帧是 DLSS 链的能力";

/// 「AI 引擎」行（DLSS 链专属，2026-10-16 深夜）：帧生成/DLAA 引擎的借用状态
pub const 参数_AI引擎行: &str = "AI 引擎";

/// 引擎状态文本（帧生成 / DLAA）
pub fn AI引擎_状态(帧生成: bool, dlaa: bool) -> String {
    match (帧生成, dlaa) {
        (true, true) => "帧生成 ✓ · DLAA ✓".to_owned(),
        (true, false) => "帧生成 ✓ · DLAA 缺失".to_owned(),
        (false, true) => "帧生成 缺失 · DLAA ✓".to_owned(),
        (false, false) => "缺失（帧生成 + DLAA）".to_owned(),
    }
}

pub const AI引擎_下载按钮: &str = "下载";

/// 引擎行悬停说明（借用来源清单 + 下载大小提示）
pub fn AI引擎_提示(帧生成: bool, dlaa: bool) -> String {
    let mut s = String::from("AI 引擎（借用 NVIDIA 组件，不随本包分发）：\n\n");
    s += "需要时自动借用：驱动 / NVIDIA App / 已安装游戏（绝区零、星穹铁道、原神等自带副本）\n";
    s += "都找不到 → 点「下载」从云端获取\n\n";
    s += match (帧生成, dlaa) {
        (true, true) => "· 帧生成 nvngx_dlssg.dll 已就位\n· DLAA nvngx_dlss.dll 已就位",
        (true, false) => "· 帧生成 nvngx_dlssg.dll 已就位\n· DLAA nvngx_dlss.dll 缺失（约 56MB）",
        (false, true) => "· 帧生成 nvngx_dlssg.dll 缺失（约 7.2MB）\n· DLAA nvngx_dlss.dll 已就位",
        (false, false) => {
            "· 帧生成 nvngx_dlssg.dll 缺失（约 7.2MB）\n· DLAA nvngx_dlss.dll 缺失（约 56MB）"
        }
    };
    s
}

pub const 说明_编码效率: &str = "\
两条路都不丢画质，区别在效率与切点精度：

关键帧直通 = 不重新编码，直接把原片的片段原样拼起来。
切点会自动吸到关键帧；导出快数十倍、体积几乎不变、逐字节与原片一致。
代价：每个暂停段的「尾部」最多多留 1 个关键帧间隔（属漏删，不会误删）。
直通不可行时自动转「视觉无损」——不会退回普通有损。

视觉无损 = 每个片段都重新压缩（crf14/cq17，≈48dB 肉眼不可辨）。
切点帧精确（不吸附）；体积约 1/3.6、全生态可播。
（原「无损重编码」（qp=0）因 4:4:4 播放兼容问题已退役——真无损需求用「关键帧直通」。）

⚠️ 不会出现「以为无损其实有损」：两条路都不可能丢画质。";

// ── CPU 分段（2026-10-17 用户设计）——CPU 编码时的并行分段数 1~4 ──

/// 「CPU 分段」行：导出按帧数均分 N 段并行（每段独立解码+编码，最后按序拼接）
pub const 参数_CPU分段行: &str = "CPU 分段";

pub const 说明_CPU分段: &str = "\
CPU 编码时的并行路数（1~4）。

导出会按帧数把任务均分成 N 段，每段独立跑「解码 → 压缩」，最后按序拼起来。
· 段多：压缩算力铺得更开，但每段都要从源重复读取更多内容；
· 实测 2 段是甜点（默认）；换了机器/想比速度时可自己试 3~4 段。
仅 CPU 档生效：GPU / CUDA（硬件编码）与 DLSS 档固定单路。";


pub const 说明_容器: &str = "\
· MP4：通用性Max
· MKV：如果你不知道这是什么就不要管
";

pub const 说明_音频: &str = "\
开启后会剪出对应的音频片段再拼回去，不开会抛弃所有音轨
没有音频会自动补一条等长静音轨";

// ── 音频处理方式（2026-10-15 用户设计）——仅当「保留音频」开时有效 ──

/// 「音频处理方式」下拉的行名
pub const 参数_音频处理行: &str = "音频处理方式";
/// 下拉选项（下标与 UI 字段一一对应：0 = 跟随剪切 / 1 = 完整导出）
pub const 参数_音频处理_选项: [&str; 2] = ["跟随剪切", "完整导出 MP3"];
/// 浮层说明——两种模式的行为与代价说清楚
pub const 说明_音频处理: &str = "\
音频的两种去向（「保留音频」关着时本行不生效）

· 跟随剪切（默认）：音频跟着保留区间一起剪（复制流优先、不重压），
  拼好后混入成片——成片带音频
· 完整导出：音频不剪，**整条**导出为独立 MP3 文件
  （成片同目录、同主文件名；**成片不含音频**）
  格式允许选择、现在固定 MP3（LAME VBR）

多音轨素材：跟随剪切保留全部音轨；完整导出取第一条音轨";
/// 「保留音频」关着时本行置灰的原因
pub const 音频处理_禁用于_音频关: &str =
    "「保留音频」关着时不生效 —— 先决定要不要音频，再选处理方式";

// ── 导出格式（完整导出的音频格式，2026-10-15）──

/// 「导出格式」下拉的行名
pub const 参数_音频格式行: &str = "导出格式";
/// 浮层说明——格式取舍 + PR 兼容性
pub const 说明_音频格式: &str = "\
完整导出的音频格式（PR 支持的格式 + FLAC）

· 跟随原格式（默认）：能直接复制就复制——原汁原味、零损失、最快
  （aac→m4a / mp3 / flac / pcm→wav）；复制不了的（opus 等）自动转 FLAC
· FLAC / WAV：无损转码（WAV 兼容性最广、体积最大；FLAC 体积约 60%）
· MP3 / AAC：有损、体积小（通用分享档）

全部格式均可在 Premiere Pro 中直接导入";
/// 「音频处理方式」未选完整导出时本行置灰的原因
pub const 音频格式_禁用于_非完整导出: &str =
    "仅「音频处理方式 = 完整导出」时生效 —— 跟随剪切请用「保留音频」开关";

pub const 参数_导出按钮: &str = "▶ 开始导出";
pub const 参数_导出按钮_提示: &str = "按下面的区间把删掉暂停段后的成片写出来";
pub const 参数_取消导出: &str = "⏹ 取消导出";

pub const 参数_打开视频: &str = "📂 打开视频";
pub const 参数_重新分析: &str = "⭮ 重新分析";
pub const 参数_重新分析_提示: &str = "用当前参数重跑一遍";
pub const 参数_重置: &str = "⭯ 重置";
pub const 参数_未打开视频: &str = "未打开视频";

// ── 统计表 ──
pub const 统计_总帧数: &str = "总帧数";
pub const 统计_总时长: &str = "总时长";
pub const 统计_暂停段: &str = "暂停段";
pub const 统计_拟删除: &str = "拟删除";
pub const 统计_确定误删: &str = "误删";
pub const 统计_判据: &str = "依据";
pub const 统计_手动抢救: &str = "抢救";
pub const 统计_分析耗时: &str = "分析耗时";

pub const 判据_全量: &str = "冻结 + ▶ + 倍速";
pub const 判据_仅冻结: &str = "仅冻结";

pub fn 统计_帧(n: usize) -> String {
    format!("{} 帧", n)
}
pub fn 统计_段(n: usize) -> String {
    format!("{} 段", n)
}
pub fn 统计_时长秒(s: f32) -> String {
    format!("{:.1} s", s)
}
pub fn 统计_帧与时长(帧: usize, 秒: f32) -> String {
    format!("{} 帧 / {:.1} s", 帧, 秒)
}
pub fn 统计_耗时(毫秒: f64, 帧数: usize) -> String {
    format!("{:.0} ms（{:.2} ms/帧）", 毫秒, 毫秒 / 帧数.max(1) as f64)
}

// ══════════════════════════ 底部：状态栏 ══════════════════════════

pub const 状态_就绪: &str = "就绪";
pub const 状态_尚未分析: &str = "尚未分析";

pub fn 状态_帧进度(当前: usize, 总数: usize) -> String {
    format!("帧 {}/{}", 当前, 总数)
}
/// 状态栏里的 HUD 状态（例：`HUD 暂停（未操作）· 1×`）
pub fn 状态_HUD(描述: &str, 倍速: &str) -> String {
    // 「无倍速」不再挂尾巴——「HUD 非战斗ui· 无」这类读着奇怪（2026-10-17 用户反馈）；
    // 只有真的识别到 1×/2× 才附在后面。
    if 倍速 == HUD_倍速无 {
        format!("HUD {描述}")
    } else {
        format!("HUD {描述} · {倍速}")
    }
}
/// 播放头时间码
/// 播放头时间。⚠️ 口径 = **素材真帧率**（调用方按 `Analysis::fps` 换算；
/// 旧版硬编码 60fps，30fps 素材会显示成一半时间——2026-10-17 修正）。
/// 精度到毫秒（用户要求）。
pub fn 状态_播放头(分: usize, 秒: usize, 毫秒: usize) -> String {
    format!("播放头 {:02}:{:02}.{:03}", 分, 秒, 毫秒)
}
pub fn 状态_帧率(fps: f32) -> String {
    format!("{:.0} fps", fps)
}

/// 处理帧/s（分析 / 导出的平滑吞吐，2026-10-17 用户要求加在底部信息栏）
pub fn 状态_帧s(v: f32) -> String {
    // 用户要求：数字在前、「帧/s」在数字右边
    format!("{:.0} 帧/s", v)
}

// ══════════════════════════ 底部：时间轴工具栏 ══════════════════════════

pub const 时间轴_标题: &str = "时间轴";
pub const 时间轴_回开头: &str = "回到开头 (Home)";
pub const 时间轴_上一帧: &str = "上一帧 (←)";
pub const 时间轴_播放暂停: &str = "播放 / 暂停 (空格)";
pub const 时间轴_下一帧: &str = "下一帧 (→)";
pub const 时间轴_到末尾: &str = "跳到末尾 (End)";
pub const 时间轴_显示匹配分: &str = "HUD相似度";
pub const 时间轴_显示帧差: &str = "帧差";

/// 「匹配分」是什么 —— 曲线说明（挂在勾选框的悬停提示上）
///
/// 它是 **HUD 图标定点 NCC 的相似度**：把画面右上角那块（暂停大按钮 / 倍速小图标）
/// 抠成灰度，跟模板图做归一化互相关，取值 0~1。
///   · 越接近 1 → 当前帧右上角长得越像"暂停中"的那套图标
///   · 越接近 0 → 越不像（游戏在跑，图标是另一种形态）
/// 它只回答"图标像不像"，**不回答"画面动不动"**，所以单看它判不出暂停。
pub const 说明_匹配分: &str = "\
HUD 图标定点 NCC 相似度(0~1)，把暂停/倍速图标与模板做归一化互相关";

/// 「帧差」是什么 —— 曲线说明
///
/// 相邻两帧灰度图的**平均绝对差**（0~255，0 = 画面完全冻结）。
/// 它回答"画面动不动"，但不回答"是不是暂停"—— 游戏挂机时也会长时间接近 0。
/// 两条线要一起看：帧差≈0 **且** 匹配分高，才是暂停。
pub const 说明_帧差: &str = "\
相邻两帧的平均绝对差(0~255)，0 即画面完全冻结";

// ── 说明一律走**浮层 tooltip**（用户要求：不在面板上铺常驻文本）──
//
// 曾经因为「时间轴贴着窗口底边，tooltip 会落到可视区外」改成面板内就地画一行；
// 现在 `theme::应用` 把 tooltip_delay 清零、浮层跟着鼠标即时弹出并自动避让
// 屏幕边缘，所以全部改回浮层：`说明_匹配分` / `说明_帧差` 挂在勾选框上，
// `时间轴_操作提示` 挂在面板标题上。
pub const 时间轴_缩放: &str = "缩放";
/// 时间轴的操作手势 —— 挂在面板标题的浮层上。
///
/// ⚠️ **三种滚轮分工必须写清楚**，否则用户滚半天不知道自己在滚什么：
///    · 光滚轮 = 时间轴前进/后退（横向滚屏）
///    · Ctrl+滚轮 = 时间面板整体上下滚（让外层 ScrollArea 接）
///    · Alt+滚轮 = 缩放（以指针为锚点）
pub const 时间轴_操作提示: &str =
    "滚轮 前后滚屏 · Ctrl+滚轮 面板上下滚 · Alt+滚轮 缩放 · 拖动定位 · 右键改写段 · 底边滚动条同滚轮";
/// 时间轴底边水平滚动条的浮层。样式与其它面板的滚动条一致（闲置透明、悬停浮现）。
pub const 时间轴_滚动条提示: &str =
    "水平滚动条：只移动视图，不改播放头（拖柄 / 单击轨道 / 在这上面滚滚轮）";
pub const 时间轴_空态: &str = "还没有数据 —— 把视频拖进应用 /「文件 → 打开视频」";

// ══════════════════════════ 中央：预览区 ══════════════════════════

pub const 预览_标题: &str = "预览";
pub const 预览_无数据: &str = "没有喵";
pub const 预览_占位_拖入: &str = "拖入视频后这里会显示处理后的画面";
pub const 预览_占位_取帧中: &str = "正在取帧…";

pub fn 预览_来源(来源: &str) -> String {
    format!("来源：{}", 来源)
}

// ══════════════════════════ 中央：标签页 ══════════════════════════

pub const 标签_暂停段列表: &str = "暂停段列表";
pub const 标签_事件日志: &str = "事件日志";
pub const 标签_自检清单: &str = "自检清单";

// ══════════════════════════ 暂停段列表 ══════════════════════════

pub const 段表_空态: &str = "分析完成后这里会列出所有暂停段";
pub const 段表_表头: [&str; 6] = ["#", "帧范围", "时长", "边界", "状态", "操作"];
pub const 段表_定位: &str = "定位";
pub const 段表_翻转: &str = "翻转";
pub const 段表_渐变: &str = " 渐变";
pub const 段表_硬切: &str = " 硬切";

pub fn 段表_帧范围(起: usize, 止: usize) -> String {
    format!("{}–{}", 起, 止)
}
pub fn 段表_时长(秒: f32) -> String {
    format!("{:.1}s", 秒)
}
pub fn 段表_边界(值: f32, 类型: &str) -> String {
    format!("{:.1}{}", 值, 类型)
}

// ══════════════════════════ 事件日志 ══════════════════════════

pub const 日志_过滤: &str = "过滤";
pub const 日志_复制全部: &str = "复制全部";

// ══════════════════════════ 时间轴：悬停与右键菜单 ══════════════════════════

pub fn 悬停_帧信息(帧: usize, 分: usize, 秒: usize, 毫秒: usize, 匹配分: f32, 帧差: f32, 状态: &str) -> String {
    format!(
        "帧 {}　第 {:02}:{:02}.{:03}\n匹配分 {:.3}　帧差 {:.2}\n状态：{}",
        帧, 分, 秒, 毫秒, 匹配分, 帧差, 状态
    )
}
/// 时间轴：分段条上的悬停（段号 + 帧范围 + 时间段 + 状态）
pub fn 悬停_段条(序号: usize, 起: usize, 止: usize, fps: f32, 状态: &str) -> String {
    let f = fps.max(1.0);
    format!(
        "段 #{}　帧 {}–{}（{} 帧）\n{:.2}s – {:.2}s · {}\n（右键可翻转处置）",
        序号 + 1,
        起,
        止,
        止.saturating_sub(起),
        起 as f32 / f,
        止 as f32 / f,
        状态
    )
}

/// 时间轴：音频序列行的悬停（响度数据未来接入）
pub fn 悬停_音频行(帧: usize, 秒: f32, 响度: Option<f32>) -> String {
    // 用户要求：时间**精确到毫秒**；响度已真算（0..1 映射回 dB：−50 → −8）
    let db = match 响度 {
        Some(v) if v > 0.001 => {
            let 底 = crate::engine::decode::响度底dB;
            let 顶 = crate::engine::decode::响度顶dB;
            format!("{:.1} dB", v * (顶 - 底) + 底)
        }
        Some(_) => format!("≤ {} dB（近似静音）", crate::engine::decode::响度底dB as i32),
        None => "—".to_string(),
    };
    format!("音频序列 · 帧 {} · {:.3}s\n响度 {}", 帧, 秒, db)
}

pub fn 悬停_HUD行(描述: &str, 暂停: f32, 运行: f32, 倍速1: f32, 倍速2: f32) -> String {
    format!(
        "\nHUD：{}（暂停{:.2} 运行{:.2} 倍速{:.2}/{:.2}）",
        描述, 暂停, 运行, 倍速1, 倍速2
    )
}

pub const 右键_标题: &str = "暂停段操作";
pub const 右键_翻转: &str = "↔ 翻转保留 / 删除";
pub const 右键_非段: &str = "此处不是暂停段";
pub const 右键_定位: &str = "定位到此处";

pub fn 右键_段信息(序号: usize, 起: usize, 止: usize, 帧数: usize) -> String {
    format!("段 #{}　帧 {}–{}（{} 帧）", 序号, 起, 止, 帧数)
}
pub fn 右键_当前状态(状态: &str) -> String {
    format!("当前：{}", 状态)
}

// ══════════════════════════ 浮窗：关于（三个独立窗） ══════════════════════════
//
// ⚠️ **一页一个窗**（用户要求：不要共用）。共用那版还有个硬伤：窗口用
//    `Anchor` 定位时 egui **每帧都按锚点重设位置**，用户根本拖不动
//    （`Area::show` 里 `if let Some((anchor, offset)) = anchor { set_left_top_pos(...) }`）。
//    三页共用一个窗，拖开之后再开另一页还得回到同一个位置，怎么都不对。
//    窗标题直接复用菜单名（`帮助_条目`），一一对应，改一处两边一起变。

pub const 关于_本喵_标题: &str = "暂停喵";
pub const 关于_本喵_副标题: &str = "自动剪掉游戏录屏里的暂停段";
/// 本喵页的正文行（`{上游}` 那一行在 `app.rs` 里单独画成超链接）。
pub const 关于_本喵_要点: &[&str] = &[
    "判据不是「画面不动」——游戏挂机时画面也长时间静止。",
    "真正的暂停 = 帧差冻结 AND 右上角大按钮是 ▶ AND 倍速图标在，三样都要。",
    "同一批素材上误删必须为 0，这是底线。",
];
pub const 关于_本喵_署名: &str = "由「缪缪」基于上游 MIT 项目重写为原生 Rust：";

pub fn 关于_版本(egui: &str, eframe: &str) -> String {
    format!("egui {egui} · eframe {eframe}")
}

/// 字体页的正文行（第一行是**运行时探测**到的实际字体，见 `theme::字体来源`）。
pub const 关于_字体_要点: &[&str] = &[
    "界面文字优先用系统里的中文字体；找不到就退到内嵌的 Noto Sans SC 子集（约 2.4 MB，打进 exe）。",
    "图标与 emoji 由内嵌的 Noto Sans Symbols 2 + Noto Emoji 兜底 —— 换台机器也不会变成方框。",
    "本程序**不依赖任何微软字体**（不用雅黑、不用 Segoe UI Symbol）。",
    "上面这些字体全部是 OFL 授权，可以随 exe 自由分发。",
];

/// 许可证原文：**直接写在代码里**，不再 `include_str!` 仓库文件 ——
/// 编译期不再依赖 `LICENSE` 是否存在（曾经因为它被移走，整个工程编不过）。
///
/// ⚠️ 代价：界面里显示的不再自动等于仓库根目录那份 `LICENSE`，
///    改许可证时**两处都要改**（仓库文件 + 这里的字面量）。
pub const LICENSE_原文: &str = r#"MIT License

Copyright (c) 2026 muimuiYoHo

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
"#;

/// SIL Open Font License 1.1 原文 —— 内嵌字体（Noto Sans SC / Symbols 2 / Emoji）的授权。
/// 同样内联，不依赖 `assets/OFL.txt` 是否还在。
pub const OFL_原文: &str = r#"Copyright 2014-2021 Adobe (http://www.adobe.com/), with Reserved Font Name 'Source'

This Font Software is licensed under the SIL Open Font License, Version 1.1.
This license is copied below, and is also available with a FAQ at:
https://openfontlicense.org


-----------------------------------------------------------
SIL OPEN FONT LICENSE Version 1.1 - 26 February 2007
-----------------------------------------------------------

PREAMBLE
The goals of the Open Font License (OFL) are to stimulate worldwide
development of collaborative font projects, to support the font creation
efforts of academic and linguistic communities, and to provide a free and
open framework in which fonts may be shared and improved in partnership
with others.

The OFL allows the licensed fonts to be used, studied, modified and
redistributed freely as long as they are not sold by themselves. The
fonts, including any derivative works, can be bundled, embedded, 
redistributed and/or sold with any software provided that any reserved
names are not used by derivative works. The fonts and derivatives,
however, cannot be released under any other type of license. The
requirement for fonts to remain under this license does not apply
to any document created using the fonts or their derivatives.

DEFINITIONS
"Font Software" refers to the set of files released by the Copyright
Holder(s) under this license and clearly marked as such. This may
include source files, build scripts and documentation.

"Reserved Font Name" refers to any names specified as such after the
copyright statement(s).

"Original Version" refers to the collection of Font Software components as
distributed by the Copyright Holder(s).

"Modified Version" refers to any derivative made by adding to, deleting,
or substituting -- in part or in whole -- any of the components of the
Original Version, by changing formats or by porting the Font Software to a
new environment.

"Author" refers to any designer, engineer, programmer, technical
writer or other person who contributed to the Font Software.

PERMISSION & CONDITIONS
Permission is hereby granted, free of charge, to any person obtaining
a copy of the Font Software, to use, study, copy, merge, embed, modify,
redistribute, and sell modified and unmodified copies of the Font
Software, subject to the following conditions:

1) Neither the Font Software nor any of its individual components,
in Original or Modified Versions, may be sold by itself.

2) Original or Modified Versions of the Font Software may be bundled,
redistributed and/or sold with any software, provided that each copy
contains the above copyright notice and this license. These can be
included either as stand-alone text files, human-readable headers or
in the appropriate machine-readable metadata fields within text or
binary files as long as those fields can be easily viewed by the user.

3) No Modified Version of the Font Software may use the Reserved Font
Name(s) unless explicit written permission is granted by the corresponding
Copyright Holder. This restriction only applies to the primary font name as
presented to the users.

4) The name(s) of the Copyright Holder(s) or the Author(s) of the Font
Software shall not be used to promote, endorse or advertise any
Modified Version, except to acknowledge the contribution(s) of the
Copyright Holder(s) and the Author(s) or with their explicit written
permission.

5) The Font Software, modified or unmodified, in part or in whole,
must be distributed entirely under this license, and must not be
distributed under any other license. The requirement for fonts to
remain under this license does not apply to any document created
using the Font Software.

TERMINATION
This license becomes null and void if any of the above conditions are
not met.

DISCLAIMER
THE FONT SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND,
EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO ANY WARRANTIES OF
MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT
OF COPYRIGHT, PATENT, TRADEMARK, OR OTHER RIGHT. IN NO EVENT SHALL THE
COPYRIGHT HOLDER BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY,
INCLUDING ANY GENERAL, SPECIAL, INDIRECT, INCIDENTAL, OR CONSEQUENTIAL
DAMAGES, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING
FROM, OUT OF THE USE OR INABILITY TO USE THE FONT SOFTWARE OR FROM
OTHER DEALINGS IN THE FONT SOFTWARE.
"#;

/// 字体页里引出 OFL 原文的那一句
pub const 关于_字体_OFL: &str = "内嵌字体的授权原文（SIL Open Font License 1.1）：";

/// 第三方素材与依赖声明 —— 同样**内联**，编译期不依赖任何仓库文件。
///
/// ⚠️ 现在有**两份**：仓库里的 `第三方素材与依赖声明.md`（发行包要放）与这里的字面量。
///    改内容要**两处一起改**。
pub const 第三方声明_原文: &str = r#"# 第三方素材与依赖声明

本文件说明「暂停喵」二进制与源码中包含的**第三方素材**及其授权。
软件本体采用 [MIT](LICENSE) 授权。

---

## 1. HUD 识别模板（`assets/*.png`）—— 来自上游开源项目

暂停喵的暂停识别靠比对游戏 HUD 图标。这些模板图**取自**同为 MIT 授权的
开源项目 **`arknight-auto-editing`**（*明日方舟可视化剪暂停与变速工具*）：

| 本仓库文件 | 上游对应文件 | 关系 |
|---|---|---|
| `assets/1倍.png` | `templates_1x/Screenshot_20251103-024931.png` | **逐字节相同** |
| `assets/2倍.png` | `templates_2x/Screenshot_20251103-024858.png` | **逐字节相同** |
| `assets/继续.png` | `templates_play/Screenshot_20251103-024858.png` | **逐字节相同** |
| `assets/暂停.png` | —（由上游截图裁出的倍速小箭头放大 ×1.9） | 衍生自上游素材 |

> 上游：`https://github.com/liemark/arknight-auto-editing`（MIT，Copyright (c) 2026 liemark）

按 MIT 条款，以上素材在此**保留其原始版权声明与许可**：

```
MIT License
Copyright (c) 2026 liemark
（完整文本见上游仓库；本仓库的 LICENSE 同为 MIT）
```

其余暂停识别相关的实现（定点 NCC 匹配、判据、跳帧与继承、段构建）均为本项目
**独立重写**，详见 `文档/算法说明.md`。

## 2. 内嵌字体（`assets/cjk.ttf`）

中文字形子集，来自 **Noto Sans SC / Noto Sans Symbols 2 / Noto Emoji**，
授权为 **SIL Open Font License 1.1**。

- 完整许可文本：**已内联进程序**（界面「帮助 → 关于字体」页可直接看到；源码见 `src/ui_text.rs` 的 `OFL_原文`）
- 处理方式：从上游字体**裁剪子集**（10.07 MB → 2.37 MB），只保留界面实际用到的字形，
  未修改字形本身（OFL 允许）。
- 目的：**零系统字体依赖** —— 不依赖 Windows 的微软雅黑等系统字体。

## 3. Rust 依赖（构建期，不随二进制分发源码）

| crate | 用途 | 授权 |
|---|---|---|
| `eframe` / `egui` / `winit` / `glow` | 界面与窗口 | MIT / Apache-2.0 |
| `png` | 解 HUD 模板 PNG | MIT / Apache-2.0 |
| `rfd` | 原生文件对话框 / 崩溃弹窗 | MIT / Apache-2.0 |
| `ureq`（rustls） | 下载定制 ffmpeg（TLS） | MIT / Apache-2.0 |
| `zip` | 流式解压 ffmpeg 包 | MIT |

依赖树与精确版本见 `Cargo.lock`。

## 4. 外部程序（不随本项目分发）

**FFmpeg** —— 本工具通过命令行调用外部 `ffmpeg.exe` 完成解码与编码，
**不包含任何 FFmpeg 代码或二进制**。用户自备，或由应用按
`文档/FFmpeg精简与分发方案.md` 描述的流程从第三方镜像下载
（LGPL/GPL 取决于用户选择的构建；本项目不修改、不静态链接 FFmpeg）。

## 5. 字体/图标的生成工具说明

`开发工具/make_font_subset.py` 用于从 Noto 原始字体生成 `assets/cjk.ttf` 子集；
运行它需要自行下载 Noto 字体（OFL 1.1），本仓库不分发未裁剪的原始字体。
"#;
pub const 关于_许可_开头: &str = "本程序采用 MIT 许可证（原文如下，可直接选中复制）：";
pub const 关于_许可_第三方: &str = "第三方素材与依赖（HUD 模板来自上游项目，必须署名）：";

// ══════════════════════════ 浮窗：自检 ══════════════════════════

pub const 自检_窗口标题: &str = "应用自检";

// ══════════════════════════ 浮窗：内置文件选择器 ══════════════════════════

pub const 选择器_窗口标题: &str = "选择视频";
pub const 选择器_上级: &str = "⬆ 上级目录";
pub const 选择器_分析: &str = "用这个视频";
pub const 选择器_未选择: &str = "未选择";

pub fn 选择器_目录(名: &str) -> String {
    format!("📁 {}", 名)
}
pub fn 选择器_文件(名: &str, 兆: f64) -> String {
    format!("🎬 {}　({:.1} MB)", 名, 兆)
}

// ══════════════════════════ 浮窗：导出结果 ══════════════════════════
//
// ⚠️ 「确认导出」那个模态框**已删除**（它的入口只有 帮助 → 对话框 一个演示，
//    导出按钮一直是直接开跑的，所以它根本够不到）。这里只剩**结果浮窗**：
//    成功/失败都弹一下，告诉用户写到哪了。

pub const 导出结果_窗口标题: &str = "导出结果";
pub const 导出结果_确定: &str = "确定";

// ══════════════════════════ 导出执行：阶段 / 日志 / 结果 ══════════════════════════

pub const 阶段_导出准备: &str = "准备导出…";
pub const 阶段_导出查关键帧: &str = "检查关键帧是否对齐…";
/// 重编码前要读一次源视频的编码家族（编码器选型用）与码率（展示用）。
pub const 阶段_导出读源参数: &str = "读取源视频参数…";

/// 源视频参数的日志行（读到什么就报什么，读不到也明说）。
/// 注：现在只用于**展示与编码器选型**（源编码家族决定「跟随源」落在哪）；
/// 不再照抄码率 —— 编码一律视觉无损（见 `编码参数`）。
pub fn 日志_源码参数(编码: Option<&str>, 码率_kbps: Option<u32>) -> String {
    match (编码, 码率_kbps) {
        (Some(c), Some(k)) => format!("源视频参数：{c} · {k} kb/s"),
        (Some(c), None) => format!("源视频参数：{c}（源未标码率）"),
        _ => "源视频参数没探测到（编码器按默认档走）".to_owned(),
    }
}
/// 直通阶段会逐段抽片段（`-c copy`），所以要带进度 —— 抽几十段时不给数字
/// 用户会以为卡死了。
pub fn 阶段_导出抽片段(当前: usize, 共: usize) -> String {
    format!("直通：抽取片段 {当前}/{共}")
}
/// 剪音频阶段。带进度是因为保留区间可能有几十上百段；`共 = 0` 表示不报数字。
///
/// 音频走的是**复制流**（`-c:a copy`，逐段抽取 + concat），所以文案上不写
/// 「重编码」—— 这是产品的硬口径：**除了视频本身，别的东西一律不要重压**。
pub fn 阶段_导出剪音频(当前: usize, 共: usize) -> String {
    if 共 == 0 {
        "剪音频（原样复制）…".to_owned()
    } else {
        format!("剪音频 {当前}/{共}（原样复制）")
    }
}
pub const 阶段_导出混流: &str = "音视频混流…";
/// 「完整导出」模式的音频阶段（源音频整条 → 独立 MP3）
pub const 阶段_导出完整音频: &str = "导出完整音频（MP3）…";
pub const 阶段_导出失败: &str = "导出失败";

pub fn 阶段_导出完成(秒: f32) -> String {
    format!("导出完成，用时 {秒:.1} 秒")
}

pub fn 阶段_导出编码块(当前: usize, 共: usize) -> String {
    format!("重编码 第 {当前}/{共} 块…")
}

/// 导出并行（CPU 编码 4 路）时的阶段文案 —— 用「路」而非「块」，避免误导。
pub fn 阶段_导出编码并行(路: usize) -> String {
    format!("重编码（{路} 路并行）…")
}

/// DLSS 超分链的阶段文案（帧数来自工具 stderr 的 `PROG` 行）。
pub fn 阶段_AI超分(已: usize, 共: usize) -> String {
    format!("AI 超分 {已}/{共} 帧…")
}

pub fn 日志_导出完成(输出: &str, 编码器: &str, 直通: bool, 指标: &str) -> String {
    if 直通 {
        format!("导出完成（关键帧直通；{指标}）：{输出}")
    } else {
        format!("导出完成（视觉无损重编码 · {编码器}；{指标}）：{输出}")
    }
}

pub const 日志_导出失败: &str = "导出失败：";
pub const 日志_源无音频: &str = "源视频没有音频轨，将补一条等长静音";
/// 完整导出模式下的无音频提示（没有可导出的音轨）
pub const 日志_源无音频_完整导出: &str =
    "源视频没有音频轨 —— 无法导出完整音频（视频照常输出）";
pub const 日志_直通不满足: &str = "保留区间没有全部落在关键帧上，转视觉无损重编码";
/// 「关键帧直通」档、但当前引擎与候选链都没有直通能力（showinfo/concat）。
/// mui（min 构建）两者皆缺 —— 直通/吸附会静默失效，必须留痕（2026-10-15 B86）。
pub const 日志_直通无引擎: &str =
    "当前可用 ffmpeg 都不支持 showinfo/concat —— 跳过关键帧直通与吸附（转视觉无损重编码）";

/// 开了「切点吸附关键帧」后的结果 —— 说清到底发生了什么、代价多大。
pub fn 日志_吸附结果(
    原区间数: usize,
    新区间数: usize,
    多留帧: usize,
    合并数: usize,
) -> String {
    if 合并数 == 0 {
        format!("切点吸附：{原区间数} 个区间已全部对齐到关键帧，代价是多留 {多留帧} 帧（属漏删）")
    } else {
        format!(
            "切点吸附：{原区间数} → {新区间数} 个区间；其中 {合并数} 段暂停太短、\
             夹在两个关键帧之间（无损删不掉），已整段保留。多留 {多留帧} 帧（属漏删）"
        )
    }
}

/// 音频走通了复制流（这是**默认**路径，不是特例）。
pub const 日志_音频复制流: &str = "音频按原样复制（不重编码）";
/// 音频复制流走不通时的回退说明 —— 只有编码器/容器真不兼容才会看到这条。
pub fn 日志_音频复制流回退(错: String) -> String {
    format!("音频复制流不可行（{错}），改为重编码 AAC")
}

/// 完整导出模式：独立音频成功落盘
pub fn 日志_完整音频已导出(路径: &str) -> String {
    format!("完整音频已导出：{路径}")
}

/// 完整导出「跟随原格式」：音轨直接复制成功（未重编、原汁原味）
pub fn 日志_完整音频复制(编码: &str) -> String {
    format!("音频按原格式复制（{编码}，未重编）")
}

/// 完整导出「跟随原格式」：复制失败 → 自动转 FLAC（无损兜底）
pub fn 日志_完整音频复制回退(错: String) -> String {
    format!("音频原格式复制不可行（{错}），改为无损 FLAC")
}

/// 完整导出「跟随原格式」：源编码不在复制白名单 → 自动转 FLAC
pub fn 日志_完整音频转flac(编码: &str) -> String {
    format!("源音频为 {编码}（PR 兼容性不稳定），改为无损 FLAC 导出")
}

/// 完整导出模式：MP3 导出失败（视频不受影响——已成功产出）
pub fn 日志_完整音频失败(错: String) -> String {
    format!("完整音频导出失败（{错}）—— 视频已照常输出")
}

pub fn 日志_直通失败回退(错: String) -> String {
    format!("关键帧直通失败（{错}），自动转视觉无损重编码")
}

pub fn 日志_编码器不可用(想用: &str, 退回: &str) -> String {
    format!("ffmpeg 不含 {想用}，退回 {退回}")
}

/// CUDA 档真的给了零拷贝硬解时的留痕（同「必须留痕」哲学）。
pub const 日志_输入硬解: &str = "输入侧硬解：NVDEC 零拷贝链（-hwaccel_output_format cuda）";

/// 合并链收集到帧哈希表时的留痕（v2 快进锚定用）。
pub fn 日志_帧哈希表(n: usize) -> String {
    format!("帧哈希表：{n} 帧（导出快进锚定用）")
}

/// v2：导出并行路快进锚定成功。
pub fn 日志_v2锚定成功(路: usize, t0: f64, f0: usize) -> String {
    format!("⏩ 并行路 {路} 快进锚定成功：-ss {t0:.6}（落点帧 {f0}，省 {f0} 帧解码）")
}

/// v2：导出并行路锚定尝试失败（回退全解，正确性不受影响）。
pub fn 日志_v2锚定未果(路: usize, 原因: &str) -> String {
    format!("⏩ 并行路 {路} 快进锚定未果（{原因}）——按全解导出")
}

/// 冻结分析硬件的落地结果 —— 选了谁、实际落在谁、为什么不是它。
///
/// 硬解这种事**必须留痕**：用户选了 GPU 却按 CPU 跑，不写一行日志就是"偷偷换了"。
/// 拆成两档（解码 / 计算）后要**分别**报出来 —— 两者可能因协同而与用户所选不同：
/// 比如选「计算 = CUDA」会自动把解码也切到 CUDA（`scale_cuda` 要求帧留在显存）。
///
/// ⚠️ 总称用「分析硬件」而不是「冻结分析硬件」—— 后者现在是**计算行的行名**
/// （2026-10-13 改名），日志里再用它做总称会与行名撞车。
pub fn 日志_硬件(解码: &str, 计算: &str, 备注: Option<&str>) -> String {
    match 备注 {
        Some(r) => format!("分析硬件：解码 {解码} · 计算 {计算} —— {r}"),
        None => format!("分析硬件：解码 {解码} · 计算 {计算}"),
    }
}

/// CPU 线程预算落到哪了（`并行` = 混合档，两个软解线程各拿一份）
pub fn 日志_CPU线程(线程: usize, 并行: bool) -> String {
    if 线程 == 0 {
        return "CPU 线程：交给 ffmpeg 自己定".to_owned();
    }
    if 并行 {
        format!("CPU 线程：{线程}")
    } else {
        format!("CPU 线程：{线程}")
    }
}

/// 混合档下跳帧掩码派不上用场（并行时拿不到它）—— 明说，别让人以为跳帧失效了
pub const 日志_混合档掩码失效: &str = "\
混合档下跳帧掩码没用，不是失效了";

/// 单遍（帧差 / HUD）各自的耗时 —— 分析慢的时候，先看是哪一遍在吃时间。
///
/// 并行（混合）时这两行会**互相交叠**：两遍的耗时之和会明显大于总耗时，
/// 那就是真并行了；若两者之和≈总耗时，说明它们其实在抢同一份算力。
pub fn 日志_单遍耗时(名: &str, 秒: f32) -> String {
    format!("{名} 用时 {秒:.1} s")
}

/// 这次跑的是哪套跳帧判据（算法验证时先看这一行，别把配置搞混）
pub fn 日志_跳帧策略(判据: &str, 窗口: usize, 子步长: usize) -> String {
    if 窗口 == 0 {
        return format!("跳帧：{判据} · 窗口 0（逐帧全算）");
    }
    format!("跳帧：{判据} · 窗口 {窗口}（每 {n} 帧采一帧）· 窗口内抽样步长 {子步长}", n = 窗口 + 1)
}

/// 两遍帧数对不上 → 整份 HUD 作废（退回"只看冻结"判据）
pub fn 日志_HUD帧数不符(得到: usize, 期望: usize) -> String {
    format!("HUD 帧数 {得到} 与帧差帧数 {期望} 对不上，整份 HUD 作废，本次只按「冻结」判定")
}

pub const 导出失败_无保留区间: &str = "没有可保留的区间（整段都被判成删除了？）";
pub const 导出失败_无产出: &str = "ffmpeg 跑完了但没有产出文件";
/// DLSS 档（AI 超分）尚未接入 —— 下拉里已置灰，这里兜旧设置 / CLI。
/// DLSS 档但系统没有超分引擎（未装 NVIDIA App、也未就位）—— 干净拒绝。
pub const 导出失败_引擎缺失: &str =
    "未检测到 AI 超分引擎（需要安装 NVIDIA App；引擎是硬件自带能力，借用系统组件、不随本工具分发）；或改用 CPU / GPU / CUDA 档";

/// 超分引擎**首次启用**时的复制提示（仅日志；用户定案：不要确认弹窗）。
pub const 日志_超分引擎已复制: &str =
    "AI 超分引擎已从 NVIDIA App 复制到本地（56MB，仅首次；借用系统组件，不随本工具分发）";

/// 插帧目标 ≤ 源帧率时跳过（留痕，不静默）。
#[allow(dead_code)]
pub fn 日志_插帧跳过(源fps: f32, 目标: f32) -> String {
    format!("源帧率 {源fps:.0}fps 已达到插帧目标 {目标:.0}fps，跳过插帧")
}

/// AI 插帧需要 `minterpolate` 滤镜、当前引擎没有 → 已自动切换（用户定案：
/// 「开发中先用原版」；mui 是精简构建，没编这个滤镜）。
#[allow(dead_code)]
pub fn 日志_插帧换引擎(实际: &str) -> String {
    format!("AI 插帧需要 minterpolate 滤镜（当前引擎不支持），已切换到：{实际}")
}

/// 高位深（10bit+）源：**静默降 8bit** 编码（用户定案——不拒绝、不报错）。
pub fn 日志_高位深降位(位深: u8) -> String {
    let 称呼 = if 位深 <= 16 {
        format!("{位深}bit")
    } else {
        "高位深".to_owned()
    };
    format!("源视频为 {称呼}，已静默降为 8bit 编码（直通不受影响）")
}

/// 性能指标行（2026-10-15）——**跨视频直接对比**的两个口径：
///
/// * `×实时` = 内容秒数 ÷ 处理耗时 —— 消除**帧率口径**（30fps 与 60fps 视频的
///   f/s 天然差 2 倍，但从"每秒内容"看可比）；
/// * `帧效率` = 实际帧率 ÷ **纯解码地板帧率** —— 分母随视频难度（分辨率/码率/内容）
///   自动缩放，消除**难度口径**（不同视频之间可以直接对比）；
///   地板 = 该视频全片纯解码的帧率（`decode::读解码地板`，首次分析后后台测得并缓存）。
pub fn 指标行(帧数: usize, 用时秒: f32, 素材fps: f32, 地板: Option<f64>) -> String {
    let 秒 = (用时秒 as f64).max(1e-9);
    let 实时 = if 素材fps > 0.0 {
        (帧数 as f64 / 素材fps as f64) / 秒
    } else {
        0.0
    };
    let mut s = format!("{用时秒:.1}s · {实时:.1}× 实时");
    if let Some(地) = 地板.filter(|v| v.is_finite() && *v > 0.0) {
        let 实际 = 帧数 as f64 / 秒;
        s.push_str(&format!(
            " · 帧效率 {:.1}%（纯解码 {:.0} 帧/秒）",
            实际 / 地 * 100.0,
            地
        ));
    }
    s
}

pub fn 导出成功_直通(帧: usize, 用时秒: f32, 素材fps: f32, 地板: Option<f64>) -> String {
    format!(
        "关键帧无损直通完成，共 {帧} 帧（零重编码、零画质损失）\n{}",
        指标行(帧, 用时秒, 素材fps, 地板)
    )
}

pub fn 导出成功_重编码(
    帧: usize,
    编码器: &str,
    用时秒: f32,
    素材fps: f32,
    地板: Option<f64>,
) -> String {
    format!(
        "视觉无损重编码完成，共 {帧} 帧（crf14/cq17 视觉无损），编码器 {编码器}\n{}",
        指标行(帧, 用时秒, 素材fps, 地板)
    )
}

pub fn 导出结果_标题(成功: bool) -> &'static str {
    if 成功 { "导出成功" } else { "导出失败" }
}


// ══════════════════════════ 四态状态名（引擎与 UI 共用）══════════════════════════

pub const 状态名_正常: &str = "正常播放";
pub const 状态名_自动删除: &str = "拟删除";
pub const 状态名_手动作废: &str = "作废";
pub const 状态名_手动抢救: &str = "抢救";

// ══════════════════════════ HUD 状态描述 ══════════════════════════

pub const HUD_暂停未操作: &str = "暂停（冻结）";
pub const HUD_暂停操作中: &str = "暂停（操作中）";
pub const HUD_运行中: &str = "运行中";
/// 既不是暂停界面、也不是运行图标 —— 就是普通画面/其它界面
/// （2026-10-17 从「非战斗ui」改名：旧名混排大小写、读着奇怪，用户点名）
pub const HUD_非战斗: &str = "非暂停界面";
pub const HUD_倍速1: &str = "1×";
pub const HUD_倍速2: &str = "2×";
pub const HUD_倍速无: &str = "无";

// ══════════════════════════ 引擎：日志与阶段 ══════════════════════════

pub const 自检_说明: &str = "\n说明：○ 需要真实鼠标/键盘输入才能验证（拖动、滚轮、右键、悬停、快捷键、拖放、剪贴板）";

pub const 日志_开始真实分析: &str = "开始真实分析:";
pub const 日志_未找到ffmpeg: &str = "未找到 ffmpeg";
pub const 日志_模板加载失败: &str = "游戏 HUD 模板加载失败";
pub const 日志_拖入文件: &str = "拖入文件:";
pub const 日志_真实完成: &str = "分析完成:";

pub fn 日志_视频帧数(帧: usize, 毫秒: f64) -> String {
    if 毫秒 < 1000.0 {
        format!("视频共 {} 帧（探测用时 {:.0} ms）", 帧, 毫秒)
    } else {
        format!("视频共 {} 帧（探测用时 {:.2} s）", 帧, 毫秒 / 1000.0)
    }
}

/// 音频推进不可用时改为静默时钟（预览不卡，留痕可查）
pub fn 日志_音频降级(因: &str) -> String {
    format!("音频播放不可用（{因}），预览改用静默时钟推进")
}

/// 播放中、音频还没起播（等首块数据）——状态栏小提示
pub const 状态_缓冲音频: &str = "音频缓冲…";
pub fn 日志_ffmpeg路径(路径: &str) -> String {
    format!("ffmpeg = {}", 路径)
}
pub fn 日志_模板清单(清单: &str) -> String {
    format!("模板 = {}", 清单)
}
pub fn 日志_判据参数(冻结: f32, 阈值: f32, 模式: &str) -> String {
    format!(
        "判据: 帧差<{:.3} AND 大按钮=▶ AND 倍速图标在（阈值 {:.2}，{}）",
        冻结, 阈值, 模式
    )
}
pub fn 日志_帧差完成(帧: usize) -> String {
    format!("帧差完成：{} 帧", 帧)
}
pub fn 日志_HUD完成(帧: usize) -> String {
    format!("HUD 识别完成：{} 帧", 帧)
}

/// 跳帧统计 —— 让用户看到「省了多少」，不然调大跳帧心里没底
pub fn 日志_跳帧统计(skip: usize, 总帧: usize, 实算: usize) -> String {
    let 省 = if 总帧 > 0 {
        100.0 - (实算 as f32 / 总帧 as f32) * 100.0
    } else {
        0.0
    };
    format!(
        "跳帧 x{skip}：实际分析 {实算} / {总帧} 帧（省 {:.0}%）",
        省.max(0.0)
    )
}
pub fn 日志_毫秒耗时(毫秒: f64) -> String {
    format!("{:.0} ms", 毫秒)
}
pub fn 日志_真实完成行(帧数: usize, 毫秒: f64, 素材fps: f32, 地板: Option<f64>) -> String {
    let mut s = format!("{} {} 帧 / {}", 日志_真实完成, 帧数, 日志_毫秒耗时(毫秒));
    // 指标追加在完成行上（口径见 [`指标行`]）——秒数由毫秒换算，帧率用素材 fps。
    s.push_str(" · ");
    s.push_str(&指标行(
        帧数,
        (毫秒 / 1000.0) as f32,
        素材fps,
        地板,
    ));
    s
}
pub fn 日志_模板失败退回顾(错误: String) -> String {
    format!("{}（{}），退回纯帧差判据", 日志_模板加载失败, 错误)
}

/// 帧效率基准（纯解码地板）首测完成的留痕 —— 之后分析/导出直接显示帧效率。
pub fn 日志_地板已测(fps: f64) -> String {
    format!(
        "帧效率基准：本视频纯解码 {fps:.0} 帧/秒（已记住——此后分析/导出的完成信息将带帧效率）"
    )
}

pub const 模板名_暂停: &str = "暂停▶";
pub const 模板名_继续: &str = "继续‖";
pub const 模板名_1倍: &str = "1×";
pub const 模板名_2倍: &str = "2×";

pub const 模式_逐帧: &str = "逐帧";
pub const 模式_段级: &str = "段级最保守";

pub const 阶段_探测视频: &str = "探测视频";
/// 准备阶段（硬件解析 / 模板加载）——探测完成后、重活开始前（2026-10-17
/// 用户反馈「探测视频好慢 在做什么」：从前整段分析都挂在「探测视频」名下）
pub const 阶段_准备分析: &str = "准备分析…";
/// 真正的解码/分析流程（段版合并链 / 单管道）
pub const 阶段_解码分析: &str = "解码分析…";
/// 音频响度分析（时间轴音频轨；2026-10-17 用户报「音频序列没有响度」）
pub const 阶段_响度: &str = "音频响度分析…";

/// 响度表收集完成的留痕
pub fn 日志_响度(n: usize) -> String {
    format!("音频响度：{n} 帧点（时间轴音频轨）")
}

pub fn 阶段_帧差(当前: usize, 总数: Option<usize>) -> String {
    match 总数 {
        Some(t) => format!("① 帧差 {} / {} 帧", 当前, t),
        None => format!("① 帧差 {} 帧", 当前),
    }
}
pub fn 阶段_HUD(当前: usize, 总数: Option<usize>) -> String {
    match 总数 {
        Some(t) => format!("② HUD 识别 {} / {} 帧", 当前, t),
        None => format!("② HUD 识别 {} 帧", 当前),
    }
}
/// 混合档并行分析时的阶段文案 —— 两遍同时在跑，写不了"第几遍"，
/// 只说清"在并行"；进度条取两遍的平均（见 `decode::写进度`）。
pub const 阶段_并行分析: &str = "喵正在努力分析喵 o(*^▽^*)┛";

/// 两遍的短名（日志里用，比 `阶段_帧差` 那串带帧号的短）
pub const 阶段名_帧差: &str = "帧差";
pub const 阶段名_HUD: &str = "HUD";
pub fn 阶段_完成耗时(毫秒每帧: f64) -> String {
    format!("完成 · {:.2} ms/帧", 毫秒每帧)
}

/// 合并链（单解码双输出）的阶段文案 —— 帧差与 HUD 在**一遍**里同时算，
/// 不分「第几遍」，直接报总进度。
pub fn 阶段_合并分析(当前: usize, 总数: Option<usize>) -> String {
    match 总数 {
        Some(t) => format!("合并分析 {} / {} 帧", 当前, t),
        None => format!("合并分析 {} 帧", 当前),
    }
}

/// 单遍/单链的用时分拆（读帧 vs 本地计算）—— 定位瓶颈用。
///
/// 「读帧」= `read_exact` 的阻塞时间（等 ffmpeg 解码 + 管道传输）；
/// 「本地计算」= 拆帧 + 帧差 / NCC 的耗时。
pub fn 日志_耗时分解(遍: &str, 读秒: f64, 算秒: f64, 帧: usize) -> String {
    format!("{遍}用时分解：读帧(解码+管道) {读秒:.1}s · 本地计算 {算秒:.1}s · {帧} 帧")
}

/// 合并链的**细分**分解（定位次瓶颈）：帧差状态机 / 拆帧 / NCC 各占多少。
///
/// 为什么要拆开：总账只说「本地计算 14s」，但优化方向完全取决于它是
/// 帧差状态机（内存拷贝为主）还是 NCC（计算为主）——两者对策不同。
pub fn 日志_合并细分(差秒: f64, 拆秒: f64, ncc秒: f64, ncc次: usize) -> String {
    let 每次 = if ncc次 > 0 {
        ncc秒 * 1000.0 / ncc次 as f64
    } else {
        0.0
    };
    format!(
        "合并链细分：帧差状态机 {差秒:.1}s · 拆帧 {拆秒:.1}s · NCC {ncc秒:.1}s（{ncc次} 次 · {每次:.2} ms/次）"
    )
}

/// 合并链细分·**池化版**：NCC 走多线程池后的分解。
///
/// 口径与串行版不同：`ncc秒` 是各 worker 的 **detect 累计 CPU 时长**（并行时大于
/// 墙钟）；`池等秒` = 主循环发送任务的背压等待（越大说明池子越跟不上）；
/// `池尾秒` = 收尾等待（算完全部剩余任务）。三者都小 ⇒ NCC 已被完全隐藏。
pub fn 日志_合并细分池(
    差秒: f64,
    拆秒: f64,
    ncc秒: f64,
    ncc次: usize,
    池线程: usize,
    池等秒: f64,
    池尾秒: f64,
) -> String {
    let 每次 = if ncc次 > 0 {
        ncc秒 * 1000.0 / ncc次 as f64
    } else {
        0.0
    };
    format!(
        "合并链细分：帧差状态机 {差秒:.1}s · 拆帧 {拆秒:.1}s · NCC {ncc秒:.1}s CPU（{ncc次} 次 · {每次:.2} ms/次 · {池线程} 线程池 · 背压 {池等秒:.1}s · 收尾 {池尾秒:.1}s）"
    )
}

/// 段版（多段合并链）失败 → 回退单管道。
///
/// 失败原因已由段版逐条留痕（对齐/锚/产出不足等）；这条是总纲，
/// 让用户明白「为什么最后还是单管道在跑」。
pub const 日志_段版回退单片: &str =
"段版失败，本次回退单管道合并链（宁慢勿错，原因见上）";

/// 合并链开着却没生效（CUDA 档 / 混合档占着）—— 留痕，绝不静默降级。
pub fn 日志_合并链退两遍(因: &str) -> String {
    format!("合并链（单解码双输出）未启用（{因}），本次按两遍分析")
}

// ══════════════════════════ ffmpeg 定位 / 核查 / 下载 ══════════════════════════

pub const 核查_缺滤镜: &str = "缺少滤镜 crop/scale/format";
pub const 核查_缺灰度: &str = "缺少像素格式 gray";
pub const 核查_缺h264: &str = "缺少 h264 解码器";
pub const 核查_齐备: &str = "兵装齐备";

pub fn 核查_摘要(版本行: &str, 可用: bool, 滤镜: bool, 灰度: bool, h264: bool) -> String {
    format!(
        "{} ｜ {} ｜ 滤镜{} 灰度{} h264{}",
        版本行,
        if 可用 { "可用" } else { "不可用" },
        if 滤镜 { "✓" } else { "✗" },
        if 灰度 { "✓" } else { "✗" },
        if h264 { "✓" } else { "✗" },
    )
}

pub fn 日志_ffmpeg候选(路径: &str, 结论: &str) -> String {
    format!("候选 ffmpeg：{} → {}", 路径, 结论)
}

pub fn 日志_ffmpeg通过(路径: &str, 摘要: &str) -> String {
    format!("✓ 采用 {}（{}）", 路径, 摘要)
}

pub fn 日志_ffmpeg不通过(路径: &str, 缺什么: &str) -> String {
    format!("✗ 跳过 {}（{}）", 路径, 缺什么)
}

pub fn 日志_下载开始(源: &str) -> String {
    format!("下载源：{}", 源)
}
pub fn 日志_下载完成(源: &str, 路径: &str) -> String {
    format!("✓ 下载完成（{}）→ {}（已通过能力核查）", 源, 路径)
}

pub const 下载_UA: &str = "zanting-miao/0.1 (ffmpeg bootstrap)";
pub const 下载_流太短: &str = "响应过短，不是可识别的文件";
pub const 下载_未提供校验值: &str = "该源未提供 SHA256，拒绝使用";
pub const 下载_压缩包里没有ffmpeg: &str = "压缩包里没有 ffmpeg.exe";

pub fn 下载_建目录失败(e: String) -> String {
    format!("建目录失败：{e}")
}
pub fn 下载_建文件失败(e: String) -> String {
    format!("建文件失败：{e}")
}
pub fn 下载_写失败(e: String) -> String {
    format!("写文件失败：{e}")
}
pub fn 下载_改名失败(e: String) -> String {
    format!("改名失败：{e}")
}
pub fn 下载_请求失败(e: String) -> String {
    format!("请求失败：{e}")
}
pub fn 下载_读流失败(e: String) -> String {
    format!("读取失败：{e}")
}
pub fn 下载_解压失败(e: String) -> String {
    format!("解压失败：{e}")
}
pub fn 下载_太小(字节: u64) -> String {
    format!("文件只有 {} 字节，太小，不是 ffmpeg", 字节)
}
pub fn 下载_校验失败(实际: &str, 期望: &str) -> String {
    format!("SHA256 不匹配（期望 {}…，实际 {}…）", 短(期望), 短(实际))
}
pub fn 下载_全部失败(明细: String) -> String {
    format!("所有下载源都失败：{明细}")
}

fn 短(s: &str) -> &str {
    if s.len() > 12 {
        &s[..12]
    } else {
        s
    }
}

// ── ffmpeg 状态条（参数面板顶部）──
pub const ffmpeg_标题: &str = "ffmpeg";
pub const ffmpeg_检测中: &str = "检测中…";
pub const ffmpeg_未找到: &str = "未找到";
pub const ffmpeg_就绪: &str = "已就绪";
pub const ffmpeg_下载按钮: &str = "下载定制 ffmpeg";
pub const ffmpeg_重新检测: &str = "重新检测";
pub fn ffmpeg_路径提示(路径: &str, 摘要: &str) -> String {
    format!("{}\n{}", 路径, 摘要)
}
pub fn ffmpeg_缺失提示(缺什么: &str) -> String {
    format!("本机 ffmpeg 不可用：{}", 缺什么)
}
pub const ffmpeg_缺失说明: &str = "\
本喵可以自动下载 ffmpeg.exe 并放进「喵干活的依赖」文件夹；
也可以自己下载后把 ffmpeg.exe 放进「喵干活的依赖」文件夹。";
pub const ffmpeg_未找到说明: &str = "本机没有检测到可用的 ffmpeg，点「下载定制 ffmpeg」本喵帮你取回来~";
pub const ffmpeg_重新检测_提示: &str = "清掉缓存重新扫描一遍本机（下载完 / 自己放好 ffmpeg.exe 之后点这里）";

// ── ffmpeg 自定义位置（用户 2026-10-11 要求）──

pub const ffmpeg_自定义按钮: &str = "指定位置…";
pub const ffmpeg_自定义清空: &str = "清除";
pub const ffmpeg_自定义标题: &str = "自定义 ffmpeg 位置";

pub fn ffmpeg_自定义提示(当前: &str) -> String {
    if 当前.is_empty() {
        "\
寻找顺序
-「喵干活的依赖」里的 ffmpeg_mui.exe（优先）
-「喵干活的依赖」里的 ffmpeg.exe
-程序旁边的 ffmpeg.exe（或 bin\\ 下，旧版位置）
-系统 PATH 里的 ffmpeg
-都不可用询问下载

从「指定位置…」可以选一个你自己的 ffmpeg.exe（ffmpeg_mui 存在时会优先用它）"
            .to_owned()
    } else {
        format!(
            "当前指定：{当前}"
        )
    }
}

pub fn ffmpeg_自定义已存(路径: &str) -> String {
    format!("已记住自定义 ffmpeg：{路径}")
}

pub const ffmpeg_自定义已清: &str = "已清除自定义 ffmpeg，恢复自动查找";

pub fn ffmpeg_自定义存不下(原因: &str) -> String {
    format!("自定义位置没能保存（{原因}）——本次运行仍然有效，下次启动会丢")
}

/// 下载线程 → UI 的进度消息
#[derive(Clone, Debug)]
pub enum 下载消息 {
    进度(u64, u64),
    完成(String, String),
    失败(String),
}

/// ffmpeg_mui 下载线程 → UI 的进度消息
#[derive(Debug)]
pub enum MUI下载消息 {
    进度(u64, u64),
    完成(std::path::PathBuf),
    失败(String),
}

/// AI 引擎（帧生成/DLAA）下载线程 → UI 的进度消息
#[derive(Debug)]
pub enum DLSS下载消息 {
    /// (引擎名, 已下载, 总大小)
    进度(String, u64, u64),
    /// (引擎名, 落盘路径)
    完成(String, std::path::PathBuf),
    /// (引擎名, 错误)
    失败(String, String),
}

/// 第 2 遍走工作池时的日志（线程数 + 真正进池算过的帧数）
pub fn 日志_工作池(线程数: usize, 进池帧: usize) -> String {
    format!("HUD 走工作池：{线程数} 线程 · {进池帧} 帧进池")
}

/// 工作池启动失败 → 已自动退回串行
pub const 日志_工作池退回: &str = "工作池启动失败，本次退回串行 HUD";

pub const 参数_工作池行: &str = "工作池线程";

/// 「工作池线程」这一行的浮层说明。
///
/// 这一行是**HUD 定点匹配（NCC）**的并行度 —— 合并链消费侧的绝对大头
/// （实测 1.17 ms/次 × 10246 次 ≈ 12 s CPU 时间），池化后完全藏进解码等待。
pub fn 参数_工作池_提示(默认: usize, 本机: usize) -> String {
    format!(
        "\
HUD 部分(NCC 匹配)的并行线程数
· 0 = 自动（合并链按 CPU 线程数自动启池，本机 {本机} 线程）
· 1 = 关闭，回到单线程匹配
· ≥2 = 指定池大小（只有 1 个 worker 比不开更慢，别设 2 以下）
· 默认 {默认}

· 「并行分段数」依赖池化：设为 1（关）时段版不启用
· 段版内部的池按每段线程自动分配（每段线程÷2，2~4），与本值无关"
    )
}

/// 跳过去块滤波的启用提示 —— **必须留痕**：它会改变像素值。
pub const 日志_跳过去块滤波: &str =
    "已启用跳过去块滤波,像素值可能会变，约 0.6% 的帧可能会翻转，问题不大\n· 但还是尽量人工复核 （＞人＜；）";

pub const 参数_跳过去块滤波行: &str = "跳过去块滤波";

/// 「跳过去块滤波」这一行的浮层说明。
///
/// 这是**唯一实测有效的解码提速手段**（其余滤镜参数全是噪声级）：
/// 15000 帧 / 32 线程下 `-skip_loop_filter all` 提速 **9.5%**。
/// 因为滤镜只占解码的 7%，剩下的 93% 是熵解码，而去块滤波是其中一块。
pub const 说明_跳过去块滤波: &str = "\
让解码器跳过去块滤波(deblocking)";

pub const 通用_开: &str = "开";
pub const 通用_关: &str = "关";

/// 流水线启动日志 —— 说清"掩码是怎么传到第 2 遍的"
pub fn 日志_流水线启动(池: usize) -> String {
    let 池说明 = if 池 >= 2 {
        format!("，工作池 {池} 线程")
    } else {
        "（工作池已关 —— SIMD 化后实测无收益）".to_owned()
    };
    format!(
        "已启用流水线：帧差与 HUD 重叠运行{池说明}\n· 第 2 遍的解码管道提前启动、按帧号待命\n· 第 1 遍每定好一帧的掩码就通知第 2 遍（帧号天然对齐，无需预估/校验）"
    )
}

/// 流水线**开着却没生效**的留痕。
///
/// UI 侧会置灰拦住，但 CLI / 配置差异没有那道界面 —— 引擎必须自己说一声。
/// 本项目一切静默降级都要留痕，这条同理。
pub fn 日志_流水线未生效(原因: &str) -> String {
    format!("两遍流水线已开但未生效，本次按关闭运行：{原因}")
}

pub const 参数_流水线行: &str = "流水线";

/// 「两遍流水线」这一行的浮层说明。
pub const 说明_流水线: &str = "\
把计算流程拆分为冻结帧差 + HUD比对两个流水线让它们重叠工作

会共享cpu线程
";

/// 流水线被禁的原因①：HUD 检测关着 —— 没有第 2 遍，两遍无从重叠。
pub const 流水线_禁用于_HUD关: &str =
"需要先启用「依据 HUD 判断暂停」—— 流水线是让第 2 遍(HUD 匹配)和第 1 遍(帧差)重叠跑，没有第 2 遍就无从重叠";

/// 流水线被禁的原因②：**合并链**（默认开）已把两遍并成一遍，没有可重叠的对象。
/// 只有 CUDA 解码路径（退回旧两遍结构）时这条约束才解开。
pub const 流水线_禁用于_合并链: &str =
"「合并链」（单解码双输出）已把两遍并成一遍，没有可重叠的对象 —— 本开关只在 CUDA 解码（回到旧两遍结构）时生效";

// ══════════════════════════ 并行分段数（段版）══════════════════════════

pub const 参数_分段数行: &str = "并行分段数";

/// 「并行分段数」的选项名（下标与 [`参数_分段数_值`] 一一对应）
pub const 参数_分段数_选项: [&str; 6] = ["关", "2 段", "3 段", "4 段", "6 段", "8 段"];

/// 选项下标 → 实际段数（0 = 关）
pub const 参数_分段数_值: [usize; 6] = [0, 2, 3, 4, 6, 8];

/// 每个段数选项的说明（下拉弹层里逐项 hover）
pub const 参数_分段数_选项说明: [&str; 6] = [
    "单管道扫描（不拆段）—— 标准路径",
    "最保守的拆分（仅 2 段并行）",
    "实测最快（10.3 秒 · 2767 帧/秒 · 2026-10-15）—— 奇数段不亏：21×3 = 63 线程照样填满",
    "经典甜点（10.6 秒）—— 2026-10-14 前的推荐档",
    "6 段（每段线程自动分配）",
    "8 段（实测略低于 4 段）",
];

/// 「并行分段数」这一行的浮层说明。
pub const 说明_分段数: &str = "\
把分析扫描拆成 N 段并行（每段一个解码进程），
突破单进程帧级并行的扩展上限（实测单进程有效并发 ≤53%）

· 每段线程自动超订（CPU 线程 × 2 ÷ 段数）—— 奇数段同样成立（3 段 = 21×3 = 63 线程）
· 3 段最快：2026-10-15 实测 10.28s / 2767 帧/秒（2 段 10.43s · 4 段 10.60s，同窗口）
· 开「GPU 混合」时 GPU 段多分约 1.17× 帧数（引擎加权），总时 = 最慢段读完时刻
· 任一段对齐失败 → 自动整体回退单管道（输出逐字节等价）

需要：CPU 解码 + HUD 判断 + 工作池（≥2）
";

/// 段数被禁的原因①：非 CPU 解码 —— 段版挂在「合并链」路径下，CUDA 档没有该路径。
pub const 段数_禁用于_非CPU解码: &str =
"需要 CPU 解码 —— 段版走「合并链」路径，CUDA 档会退回旧两遍结构";

/// 段数被禁的原因②：HUD 关着 —— 段版依赖 NCC 池化。
pub const 段数_禁用于_HUD关: &str = "需要开启「依据 HUD 判断暂停」—— 段版依赖 NCC 池化";

/// 段数被禁的原因③：工作池关（=1）—— 池线程为 0，段版无法启动。
pub const 段数_禁用于_池关: &str = "需要「工作池线程」≥2 —— 设为 1（关）时段版无法启动";

/// 「GPU 混合」行
pub const 参数_GPU混合行: &str = "GPU 混合";

/// 「GPU 混合」的浮层说明（新机制：2026-10-15 从 CLI 上到 UI）
pub const 说明_GPU混合: &str = "\
把一段扫描交给显卡（NVDEC 解码 + canvasgrab 单下载链）：~970 帧/秒且不挑内容

· 前提：ffmpeg_mui（自编译 GPU 版，含 canvasgrab 滤镜）——
  没装时点「开」会自动从云端下载（约 13MB，放进「喵干活的依赖」文件夹）
  （高级：也可自己把 ffmpeg_mui.exe 放进去，或 ini 里用 ffmpeg_mui_path=… 指定）
· 实测（3 段 CPU + 1 段 GPU）：8.9 秒 / 3182 帧/秒 —— 比纯 CPU 快约 0.9 秒
· 混合时全链自动统一：禁「跳过去块滤波」+ 精度语义对齐（跨段像素基线一致）
· 输出与纯 CPU 逐字节等价（全片 28425 帧 md5 验证 · 2026-10-15）

需要：CPU 解码 + HUD 判断 + 工作池（≥2）+ ffmpeg_mui
";

/// GPU 混合被禁：未找到 ffmpeg_mui
pub const GPU混合_禁用于_无ffmpeg: &str =
    "未找到 ffmpeg_mui —— 打开「GPU 混合」会自动从云端下载（约 13MB）";

/// 「GPU 段位置」行
pub const 参数_GPU段位置行: &str = "GPU 段位置";

/// 「GPU 段位置」的浮层说明
pub const 说明_GPU段位置: &str = "\
GPU 放在哪一段 —— 只影响「哪一段用快引擎」，不改变总帧数

· 末尾段：不依赖内容先验，通用稳妥
· 中后段（= 倒数第二段）：把 GPU 给「可能最慢的中后段」——
  慢段只拖 CPU（762 vs 970 帧/秒），GPU 放它身上最划算（通用-1 实测又快 0.1~0.5 秒）
";

/// GPU 段位置被禁：混合未开启
pub const GPU段位置_禁用于_混合关: &str = "先开启「GPU 混合」—— 本行只在混合模式下生效";

/// 「自动补下载」行（2026-10-15）—— ffmpeg_mui 缺失时自动补齐（预留机制，默认关）
pub const 参数_自动补下载行: &str = "自动补下载";
pub const 说明_自动补下载: &str = "\
缺 ffmpeg_mui 时自动从云端补下载（约 13MB）

· 默认关 —— **首次下载必须手动同意**（点「开」触发），本喵不会背着你下大文件
· 开启后：若此前启用过 GPU 混合、但 ffmpeg_mui 缺失（新机器 / 文件被清理），
  启动后自动补下载一次
· 首次安装 / 首次开启 GPU 混合仍走手动（那不是「补」，是「首次」）
";

/// 段版设了段数、却没启用（条件不满足 / 合并链未生效）—— 必须留痕，不静默。
pub fn 日志_段版未启用(段数: usize, 因: &str) -> String {
    format!("并行分段数已设（{段数} 段）但本次未启用：{因}")
}

/// 段版（多段合并链）的**耗时细分**（每段均值，段间并行）—— 定位瓶颈用。
///
/// 与单管道的「合并链细分」对齐：
/// * 读帧 = `read_exact` 阻塞（等解码 + 管道传输）
/// * 本地计算 = 拆帧 + 差分 + NCC 送池
/// * 收尾 = EOF 回退 + 收 NCC + 对齐 + 重放 + 切片
pub fn 日志_段版细分(读帧: f64, 本地: f64, 收尾: f64, 段数: usize) -> String {
    format!(
        "段版细分（每段均值 · {} 段并行）：读帧(等解码+管道) {读帧:.2}s · 本地计算 {本地:.2}s · 收尾(对齐+重放+切片) {收尾:.2}s",
        段数
    )
}

pub const 参数_NCC硬件行: &str = "NCC 计算硬件";

/// 「NCC 计算硬件」这一行的浮层说明（各选项的细节挂在选项自身上）。
pub const 参数_NCC硬件_提示: &str = "\
让NCC(图标定点匹配)在哪个硬件上计算

现在 NCC 便宜到不值得并行所以「工作池线程」默认关
";

/// 计算硬件落地的日志（选了未就绪的档时必须留痕，不能静默换档）
pub fn 日志_NCC硬件(短名: &str, 就绪: bool) -> String {
    if 就绪 {
        format!("NCC 计算硬件：{短名}")
    } else {
        format!("NCC 计算硬件：{短名} 我没做")
    }
}
