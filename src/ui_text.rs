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
pub const 应用标题: &str = "暂停喵 — beta1-功能性测试";

// ══════════════════════════ 面板与布局 ══════════════════════════

pub const 面板名_参数: &str = "属性";
pub const 面板名_预览: &str = "节目";
pub const 面板名_操作: &str = "操作";
pub const 面板名_时间: &str = "时间线";

pub const 菜单_面板布局: &str = "面板布局";
// ⚠️ 拖拽改停靠位暂时停用（2026-10-10，见 `app.rs::ui` 里的说明）：
//    菜单上的说明与抓手提示都改成"用菜单切换"，不再承诺拖动。
pub const 布局_说明: &str = "用这个菜单切换每个面板的停靠位（拖拽改位暂时停用）";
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

pub const 文件_打开_系统对话框: &str = "打开视频(Windows)";
pub const 文件_打开_内置选择器: &str = "打开视频(rust)";
pub const 文件_模拟分析: &str = "模拟分析";
pub const 文件_模拟分析_提示: &str = "只用来验证ui形态";
pub const 文件_退出: &str = "退出";

pub const 编辑_重置参数: &str = "重置参数";
pub const 编辑_清空日志: &str = "清空日志";

pub const 视图_自检面板: &str = "应用自检";
pub const 视图_叠加匹配分: &str = "时间轴叠加匹配分";
pub const 视图_叠加帧差: &str = "时间轴叠加帧差";
pub const 视图_深色主题: &str = "深色主题";

pub const 帮助_关于: &str = "关于本喵";
pub const 帮助_模态示例: &str = "对话框";

/// 菜单栏右侧的自检进度
pub fn 自检进度(已通过: usize, 总数: usize) -> String {
    format!("自检 {}/{}", 已通过, 总数)
}

// ══════════════════════════ 侧栏：参数 ══════════════════════════

pub const 参数_标题: &str = "参数";
/// 「性能」组 —— 放在「检测暂停」**上面**：先定"用谁算"，再调"怎么判"
pub const 参数_性能分组: &str = "分析性能";
pub const 参数_分析硬件行: &str = "分析硬件";
pub const 参数_判据分组: &str = "分析设置";
pub const 参数_导出分组: &str = "导出";
pub const 参数_回退分组: &str = "备用导出方案";
pub const 参数_输出名默认: &str = "1.mp4";

/// 「分析硬件」这一行的浮层说明（选项各自的长说明挂在每个选项上）
pub const 参数_性能_提示: &str = "\
分析阶段用谁解码画面。
· CPU：软件解码 —— **默认，也是实测最快的**（保持默认就好）
· CUDA：我没做，现在选它等于按 CPU 跑
· 混合：第 1 遍 CPU、第 2 遍 GPU 两条管道并行 —— 实测反而更慢

⚠️ 实测（半长片 955s / 28657 帧）：CPU 44.1 s / 混合 56.3 s（+28%）/ GPU 86.4 s（+96%），
   三档判定结果完全一致。GPU 档已因此**从界面移除**：
   解码丢给显卡后，缩放/灰度仍是软件滤镜，帧要从显存拷回内存，省的解码不够这次往返。
   真想快，用「跳帧间隔」（它减少总工作量，是唯一有效的杠杆）。

改完要**重新分析**才会生效（已经在跑的不会中途换）。";

pub const 参数_CPU线程行: &str = "CPU 线程";

/// 「CPU 线程」这一行的浮层说明。上限与当前值都是**运行时**算出来的，所以是函数。
pub fn 参数_CPU线程_提示(上限: usize, 本机: usize) -> String {
    format!(
        "\
分析时喂给 ffmpeg 软解的线程数（`-threads`）。
· 本机逻辑线程 {本机} → 可填 1~{上限}，**默认就是 {上限}（一个核不留）**
· 只作用于**软解那一路**：硬解的解码在显卡上，`-threads` 管不到它
· ⚠️ **解码很吃线程**：实测 28 → 16 → 4 线程，墙钟 69.4 → 85.7 → 153.7 s。
  别贪省核 —— 调小会让分析成倍变慢
· 调小留给游戏用可以，但代价很大（不是 5%，可能翻倍）；
  想留核就把值调到「逻辑线程 − 4」—— 限制规则仍在 `hw::线程上限()`，只是不再当默认"
    )
}

// ══════════════════════════ 判定精度：逐帧 / 分段 / 跳帧 ══════════════════════════

pub const 说明_逐帧分段: &str = "\
逐帧 = 按帧判断
· 代价：可能残留「按了暂停但其实在操作」的静止画面

分段 = 按段判断，只要有操作帧就整段保留
· 代价：冗余帧过多";

pub const 说明_跳帧: &str = "\
每分析 1 帧后跳过 N 帧分析下一帧（0~3，0 = 逐帧全算）
**默认 2**（实测甜点）：比逐帧全算少算 63% 的帧，漏删仍在两位数
第 2 遍那笔定点匹配只跑「采样帧 + 边界窗里的帧」，所以跳得越多越快

被跳过的帧由**「帧状态」判据**处理（已定稿，不再开放修改）：
· 窗口两端**状态相同**（冻结↔冻结 / 运动↔运动）→ 中间 N 帧状态没变，
  **不检查**，直接照抄左端采样帧的判定（帧差 + HUD 一起抄）
· 窗口两端**状态不同** → 中间一定发生了反转，把中间 N 帧逐帧查一遍
  （连「暂停结束」那一侧边界也会细看，这是它比旧判据准的地方）

⚠️ 藏在一个窗口里、两端恰好又同态的短暂反转会漏掉 —— 代价是漏删（该删的没删），
   方向上是安全的。跳帧间隔越大越容易漏。
   实测（57327 帧）：n=2 实算 36.7%、漏删 44、**误删 0**；
   n=3 只再省 8% 却让漏删涨到 71 —— 不划算。";

pub const 参数_跳帧: &str = "跳帧间隔";
pub const 参数_逐帧分段: &str = "判定方式";

// ── 判据组的行提示（浮层 tooltip 用，不在面板上铺文本）──

pub const 参数_冻结阈值_提示: &str = "\
相邻2帧画面变化低于此值则视为「冻结帧」，画面完全静止时帧差≈0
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

pub const 说明_编码器: &str = "\
用什么硬件压缩视频 —— **只管「用谁压」，不管压成什么格式**。
格式由上面那行「编码格式」决定（两者自由组合）。
型号是本喵从注册表里读出来的本机真货，不是写死的文案。";

pub const 说明_编码格式: &str = "\
输出的编码格式。默认「跟随源视频」——
源是 H.264 就出 H.264、源是 H.265 就出 H.265，不动片子原本的编码家族。";

pub const 参数_编码格式行: &str = "编码格式";

pub const 说明_保留原关键帧: &str = "\
开 = 不重新编码，直接把原片的片段原样拼起来
";

pub const 说明_CUDA硬解: &str = "\
让 NVIDIA 显卡处理解码（仅在「编码器」选了 GPU 档时生效）
· 两端都硬才有意义：滤镜是软件滤镜，帧终归要回内存
· 解码硬、编码软 = 白多一次显存往返，所以这时候这开关不参与";

pub const 说明_容器: &str = "\
· MP4：通用性Max
· MKV：如果你不知道这是什么就不要管
";

pub const 说明_音频: &str = "\
开启后会剪出对应的音频片段再拼回去，不开会抛弃所有音轨
没有音频会自动补一条等长静音轨";

pub const 参数_导出按钮: &str = "▶ 开始导出";
pub const 参数_导出按钮_提示: &str = "按下面的区间把删掉暂停段后的成片写出来";
pub const 参数_取消导出: &str = "⏹ 取消导出";

pub const 回退顺序: [&str; 4] = [
    "· 保留原关键帧",
    "· 分块重编码",
    "· 单遍滤镜",
    "· 逐帧管道",
];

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
pub const 判据_仅冻结: &str = "仅冻结（无 HUD）";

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
    format!("HUD {}· {}", 描述, 倍速)
}
/// 播放头时间码
pub fn 状态_播放头(分: usize, 秒: usize, 百分秒: usize) -> String {
    format!("播放头 {:02}:{:02}.{:02}", 分, 秒, 百分秒)
}
pub fn 状态_帧率(fps: f32) -> String {
    format!("{:.0} fps", fps)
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
pub const 时间轴_操作提示: &str = "滚轮缩放 · 拖动定位 · 右键改写段";
pub const 时间轴_空态: &str = "还没有数据 —— 把视频拖进应用 /「文件 → 打开视频」";

// ══════════════════════════ 中央：预览区 ══════════════════════════

pub const 预览_标题: &str = "预览";
pub const 预览_无数据: &str = "没有喵";
pub const 预览_占位_拖入: &str = "拖入视频后这里会显示处理后的画面";
pub const 预览_占位_取帧中: &str = "正在取帧…";

pub fn 预览_按需取帧帧号(帧: usize) -> String {
    format!("按需取帧 第 {} 帧", 帧)
}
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

pub fn 悬停_帧信息(帧: usize, 分: usize, 秒: usize, 百分秒: usize, 匹配分: f32, 帧差: f32, 状态: &str) -> String {
    format!(
        "帧 {}　第 {:02}:{:02}.{:02}\n匹配分 {:.3}　帧差 {:.2}\n状态：{}",
        帧, 分, 秒, 百分秒, 匹配分, 帧差, 状态
    )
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

// ══════════════════════════ 浮窗：关于 ══════════════════════════

pub const 关于_窗口标题: &str = "关于";
pub const 关于_标题: &str = "暂停喵";
pub const 关于_副标题: &str = "自动分析并处理视频中的暂停段";
pub const 关于_要点: &[&str] = &[
    " ",
    "· 算法依据：拟删除帧 = 「冻结帧 + ▶ + 倍速图标」- 缓冲帧",
    "· 本喵的ff是定制的，不能当完整版使用",
    " ",
];
/// 实际用的字体（运行时探测，见 theme.rs）
pub fn 关于_字体(来源: &str) -> String {
    format!("字体：{}", 来源)
}

pub fn 关于_版本(egui: &str, eframe: &str) -> String {
    format!("egui {} · eframe {}", egui, eframe)
}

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

// ══════════════════════════ 浮窗：确认导出 ══════════════════════════

pub const 导出确认_窗口标题: &str = "确认导出";
pub const 导出确认_正文: &str = "将按当前参数导出成片：";
pub const 导出确认_开: &str = "开";
pub const 导出确认_关: &str = "关";
pub const 导出确认_确认: &str = "确认";
pub const 导出确认_取消: &str = "取消";

/// 导出确认的摘要。**不再列「预设 / 质量」** —— 那两个旋钮已经删了，
/// 视频参数照抄源视频（码率跟着源走），所以这里只报编码器与直通状态。
pub fn 导出确认_摘要(编码器: &str, 直通: &str, 输出: &str) -> String {
    format!(
        "· 编码器 {编码器}（码率照抄源视频）\n· 保留原关键帧：{直通}\n· 输出：{输出}"
    )
}

// ══════════════════════════ 导出执行：阶段 / 日志 / 结果 ══════════════════════════

pub const 阶段_导出准备: &str = "准备导出…";
pub const 阶段_导出查关键帧: &str = "检查关键帧是否对齐…";
/// 重编码前要读一次源视频的编码家族与码率（「视频参数照抄源视频」）。
pub const 阶段_导出读源参数: &str = "读取源视频参数…";

/// 源视频参数的日志行（读到什么就报什么，读不到也明说）。
pub fn 日志_源码参数(编码: Option<&str>, 码率_kbps: Option<u32>) -> String {
    match (编码, 码率_kbps) {
        (Some(c), Some(k)) => format!("照抄源视频参数：{c} · {k} kb/s"),
        (Some(c), None) => format!("照抄源视频参数：{c}（源未标码率，用编码器默认）"),
        _ => "源视频参数没探测到，用编码器默认参数".to_owned(),
    }
}
/// 直通阶段会逐段抽片段（`-c copy`），所以要带进度 —— 抽几十段时不给数字
/// 用户会以为卡死了。
pub fn 阶段_导出抽片段(当前: usize, 共: usize) -> String {
    format!("直通：抽取片段 {当前}/{共}")
}
pub const 阶段_导出剪音频: &str = "直通：剪音频";
pub const 阶段_导出混流: &str = "直通：音视频混流";
pub const 阶段_导出失败: &str = "导出失败";

pub fn 阶段_导出完成(秒: f32) -> String {
    format!("导出完成，用时 {秒:.1} 秒")
}

pub fn 阶段_导出编码块(当前: usize, 共: usize) -> String {
    format!("重编码 第 {当前}/{共} 块…")
}

pub fn 日志_导出完成(输出: &str, 秒: f32, 编码器: &str, 直通: bool) -> String {
    if 直通 {
        format!("导出完成（{秒:.1}s，保留原关键帧）：{输出}")
    } else {
        format!("导出完成（{秒:.1}s，{编码器}）：{输出}")
    }
}

pub const 日志_导出失败: &str = "导出失败：";
pub const 日志_源无音频: &str = "源视频没有音频轨，将补一条等长静音";
pub const 日志_直通不满足: &str = "保留区间没有全部落在关键帧上，走普通重编码";

pub fn 日志_直通失败回退(错: String) -> String {
    format!("保留原关键帧失败（{错}），自动退回普通重编码")
}

pub fn 日志_编码器不可用(想用: &str, 退回: &str) -> String {
    format!("ffmpeg 不含 {想用}，退回 {退回}")
}

/// 分析硬件的落地结果 —— 选了什么、实际用了什么、为什么不是它。
///
/// 硬解这种事**必须留痕**：用户选了 GPU 却按 CPU 跑，不写一行日志就是"偷偷换了"。
pub fn 日志_分析硬件(档: &str, 备注: Option<&str>) -> String {
    match 备注 {
        Some(r) => format!("分析硬件：{档} —— {r}"),
        None => format!("分析硬件：{档}"),
    }
}

/// CPU 线程预算落到哪了（`并行` = 混合档，两个软解线程各拿一份）
pub fn 日志_CPU线程(线程: usize, 并行: bool) -> String {
    if 线程 == 0 {
        return "CPU 线程：交给 ffmpeg 自己定".to_owned();
    }
    if 并行 {
        format!("CPU 线程：{线程}（混合档，两遍并行，各自一条管道）")
    } else {
        format!("CPU 线程：{线程}")
    }
}

/// 混合档下跳帧掩码派不上用场（并行时拿不到它）—— 明说，别让人以为跳帧失效了
pub const 日志_混合档掩码失效: &str = "\
混合档：两遍并行，第 2 遍拿不到「已分析掩码」→ HUD 逐帧全算（跳帧只省第 1 遍）";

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

pub fn 导出成功_直通(帧: usize) -> String {
    format!("关键帧无损直通完成，共 {帧} 帧（零重编码、零画质损失）")
}

pub fn 导出成功_重编码(帧: usize, 编码器: &str) -> String {
    format!("重编码完成，共 {帧} 帧，编码器 {编码器}")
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
pub const HUD_非战斗: &str = "非战斗ui";
pub const HUD_倍速1: &str = "1×";
pub const HUD_倍速2: &str = "2×";
pub const HUD_倍速无: &str = "无";

// ══════════════════════════ 引擎：日志与阶段 ══════════════════════════

pub const 自检_说明: &str = "\n说明：○ 是需要真实鼠标/键盘输入才能验证的项（拖动、滚轮、右键、悬停、快捷键、拖放、剪贴板）。";

pub const 日志_开始真实分析: &str = "开始真实分析:";
pub const 日志_开始模拟分析: &str = "开始分析（模拟）:";
pub const 日志_未找到ffmpeg: &str = "未找到 ffmpeg";
pub const 日志_模板加载失败: &str = "游戏 HUD 模板加载失败";
pub const 日志_拖入文件: &str = "拖入文件:";
pub const 日志_模拟完成: &str = "模拟分析完成，用时";
pub const 日志_真实完成: &str = "分析完成:";

pub fn 日志_视频帧数(帧: usize) -> String {
    format!("视频共 {} 帧", 帧)
}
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
pub fn 日志_真实完成行(帧数: usize, 毫秒: f64) -> String {
    format!("{} {} 帧 / {}", 日志_真实完成, 帧数, 日志_毫秒耗时(毫秒))
}
pub fn 日志_模板失败退回顾(错误: String) -> String {
    format!("{}（{}），退回纯帧差判据", 日志_模板加载失败, 错误)
}

pub const 模板名_暂停: &str = "暂停▶";
pub const 模板名_继续: &str = "继续‖";
pub const 模板名_1倍: &str = "1×";
pub const 模板名_2倍: &str = "2×";

pub const 模式_逐帧: &str = "逐帧";
pub const 模式_段级: &str = "段级最保守";

pub const 阶段_探测视频: &str = "探测视频";
pub const 阶段_生成模拟数据: &str = "生成模拟数据";
pub const 阶段_完成: &str = "完成";
pub const 来源_模拟数据: &str = "模拟数据";

pub fn 日志_模拟开始(帧数: usize, 帧率: f32) -> String {
    format!("{} {} 帧 @ {:.0}fps", 日志_开始模拟分析, 帧数, 帧率)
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
pub const 阶段_并行分析: &str = "① + ② 并行分析中（CPU 帧差 ‖ GPU HUD）…";

/// 两遍的短名（日志里用，比 `阶段_帧差` 那串带帧号的短）
pub const 阶段名_帧差: &str = "① 帧差";
pub const 阶段名_HUD: &str = "② HUD";
pub fn 阶段_模拟进度(当前: usize, 总数: usize) -> String {
    format!("分析 {}/{}", 当前, 总数)
}
pub fn 阶段_完成耗时(毫秒每帧: f64) -> String {
    format!("完成 · {:.2} ms/帧", 毫秒每帧)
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
本喵可以自动下载 ffmpeg.exe 并放到本程序旁边；
也可以自己下载后把 ffmpeg.exe 放到本喵旁边。";
pub const ffmpeg_未找到说明: &str = "本机没有检测到可用的 ffmpeg，点「下载定制 ffmpeg」本喵帮你取回来~";
pub const ffmpeg_重新检测_提示: &str = "清掉缓存重新扫描一遍本机（下载完 / 自己放好 ffmpeg.exe 之后点这里）";
pub fn ffmpeg_下载中(已: u64, 总: u64) -> String {
    if 总 > 0 {
        format!("下载中 {:.1} / {:.1} MB", 已 as f64 / 1048576.0, 总 as f64 / 1048576.0)
    } else {
        format!("下载中 {:.1} MB", 已 as f64 / 1048576.0)
    }
}

// ── ffmpeg 自定义位置（用户 2026-10-11 要求）──

pub const ffmpeg_自定义按钮: &str = "指定位置…";
pub const ffmpeg_自定义清空: &str = "清除";
pub const ffmpeg_自定义标题: &str = "自定义 ffmpeg 位置";

pub fn ffmpeg_自定义提示(当前: &str) -> String {
    if 当前.is_empty() {
        "\
没指定时按这个顺序找：
① 本程序旁边的 ffmpeg.exe（或 bin\\ 下）
② 系统 PATH 里的 ffmpeg
③ 都不可用才问你要不要下载

点「指定位置…」可以选一个你自己的 ffmpeg.exe，
它会被排到**第一位**，且下次启动仍然有效。"
            .to_owned()
    } else {
        format!(
            "当前指定：{当前}\n\n\
它排在查找顺序的**第一位**。\n\
指定了不豁免能力核查 —— 万一这个 exe 缺滤镜或缺灰度，\
本喵会跳过它继续往后找，而不是直接崩掉。"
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

/// 第 2 遍走工作池时的日志（线程数 + 真正进池算过的帧数）
pub fn 日志_工作池(线程数: usize, 进池帧: usize) -> String {
    format!("HUD 走工作池：{线程数} 线程 · {进池帧} 帧进池")
}

/// 工作池启动失败 → 已自动退回串行
pub const 日志_工作池退回: &str = "工作池启动失败，本次退回串行 HUD";

pub const 参数_工作池行: &str = "工作池线程";

/// 「工作池线程」这一行的浮层说明。
///
/// 这一行是**第 2 遍（HUD 定点匹配）**的并行度 —— 也就是整条链里最重、
/// 且默认单线程跑的那一段（NCC，约占分析时间 36%）。
pub fn 参数_工作池_提示(默认: usize, 本机: usize) -> String {
    format!(
        "\
HUD部分并行线程数(生产者 ‖ 工作池)
· 0 = 关闭，回到单线程匹配
· 默认 {默认}（甜点 ≈ 逻辑线程 / 8，本机 {本机}）
· 小于 2 等于白开,只有 1 个 worker 比不开更慢"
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

pub const 参数_流水线行: &str = "流水线";

/// 「两遍流水线」这一行的浮层说明。
pub const 说明_流水线: &str = "\
把计算流程拆分为冻结帧差 + HUD比对两个流水线让它们重叠工作
会共享cpu线程
";

pub const 参数_NCC硬件行: &str = "NCC 计算硬件";

/// 「NCC 计算硬件」这一行的浮层说明（说明其���细节在每个选项上）。
pub const 参数_NCC硬件_提示: &str = "\
让NCC(图标定点匹配)在哪个硬件上计算

现在 NCC 便宜到不值得并行所以「工作池线程」默认关
";

/// 计算硬件落地的日志（选了未就绪的档时必须留痕，不能静默换档）
pub fn 日志_NCC硬件(短名: &str, 就绪: bool) -> String {
    if 就绪 {
        format!("NCC 计算硬件：{短名}")
    } else {
        format!("NCC 计算硬件：{短名} 我没做，本次按 CPU 跑")
    }
}
