//! 日志系统（2026-10-18 建立）—— **全项目日志的唯一出口**。
//!
//! # 行为约定（用户定案）
//! * **无论是否在界面上显示，每条都落盘**：`喵干活的依赖/日志/{yymmddhh}.log`；
//! * 文件**只增加** —— 同一小时跨运行/跨进程直接**追加**，从不重建、从不清空；
//! * `显` 参数 = 该条是否进「显示端」（UI 日志面板 / CLI 的最终打印）；
//! * **文案集中在 [`码表`]**（信息码 → 固定文本），调用方只传码 —— 改文案只改一处。
//!
//! # 用法（2026-10-21 重构后的形状）
//! 本文档只做三件事：**查码表拿固定文本 → 拼附加文本 → 写出**。
//!
//! ```ignore
//! 记("Info-UI-007", "", true);                    // 只有固定文本
//! 记("Info-Data-001", &path, true);               // 固定文本 + 附加文本
//! 记("", "纯附加文本", false);                     // 码表允许空文本
//! ```
//!
//! * [`码表`]：`(码, 固定文本)`，**按域分组**，是日志文本的唯一来源；
//!   **固定文本允许为空** —— 那就只输出附加文本。
//! * [`记`]：推荐入口，`(码, 附加, 显)`，附加非空就拼在固定文本后面。
//! * [`记日志`]：**兼容层**（老调用点用 `(码, &[参], 显)`）。码表里有的走
//!   「固定文本 + 参数」，没登记的才落到 [`文案_特例`] 做数值换算/条件分支。
//!   老调用点会逐步迁到 [`记`]，迁完 [`文案_特例`] 就能整个删掉。
//!
//! # 信息码标准（2026-10-18 用户定案第二版：`<类型>-<域>-<序号>`）
//! 形如 `Info-Data-001`。三段含义：
//! * **类型** = `Info` / `Warn` / `Error`（严重度，一眼可辨）；
//! * **域**   = 模块领域：`Data`（分析/数据链）/ `Export`（导出链）/
//!   `Plugin`（组件与下载）/ `UI`（界面设置）/ `Core`（通用）/ `Notify`（通知投递本身）；
//! * **序号** = 3 位数字，域内从 `001` 起顺延；**只增不改、不复用**（删掉的码永久作废）。
//!
//! 例：`Info-Data-001` = 「开始真实分析」；`Warn-Notify-001` = 「系统通知发送失败」。
//! 主要好处：日志里直接能 grep 出域与严重度，debug 对照系统通知用的也是同一批码。
//!
//! 行格式：`[yy-mm-dd hh:mm:ss][码] 文案`（本地时区；自由文本没有 `[码]` 段）。
//!
//! # 用法
//! ```ignore
//! use crate::log::{记, 记文本, 码};
//! 记(码::分析_开始, &[&视频], true);                  // 带码：文案从 文案() 取
//! 记文本(format!("…临时自由文本…"), true);            // 过渡：自由文本也全量落盘
//! crate::notify::通知(码::分析_完成, &[…]);           // ★ 通知点：同码同文案 + 系统通知
//! ```
//! **迁移期约定**：老代码里的 `engine::push_log(sh, 文本)` 已统一走本模块（落盘 + 显示），
//! 逐组搬家到 `记(码, …)` 时：① 在 [`码`] 加常量；② 在 [`文案`] 加分支；③ 调用点换掉。
//!
//! # 时间来源
//! 本地时间不走任何依赖：按本项目惯例手搓 `GetLocalTime`（kernel32，见 [`时间`]）。

// 信息码常量/分支用中文名（项目惯例）——关掉「非全大写常量」的命名 lint。
#![allow(non_upper_case_globals)]

use std::io::Write;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

/// 显示端：装一次（UI：推进日志面板；CLI：不装，最后整段打印）。
/// 未安装 = 日志只落盘（启动早期/纯后台场景）。
static 显示端: Mutex<Option<Box<dyn Fn(&str) + Send>>> = Mutex::new(None);

/// 会话横幅只写一次（每进程）。
static 已开过场: AtomicBool = AtomicBool::new(false);

/// 安装显示端。UI 在创建 `Shared` 后立刻调（见 `engine::安装日志显示端`）。
pub fn 安装显示端(f: impl Fn(&str) + Send + 'static) {
    if let Ok(mut g) = 显示端.lock() {
        *g = Some(Box::new(f));
    }
}

/// 记一条**带信息码**的日志。文案由 [`文案`] 统一管理。
pub fn 记日志(码: &str, 参: &[&str], 显: bool) {
    let 文本 = 文案(码, 参);
    输出(&文本, 码, 显);
}

/// 过渡用：既有自由文本（(file))。**仍然走完整出口**（落盘 + 显示）。
pub fn 记文本(文本: String, 显: bool) {
    // **所有消息都必须带码**（用户 2026-10-20）。
    //
    // 两种写法都支持：
    // 1. 文本**已经带码**：`"[Info-UI-007] 打开插件窗"` → 直接把码抽出来当信息码，
    //    正文去掉 `[码] ` 前缀后再拼行（不然会出现 `[兜底码] [Info-…]` 双码）；
    // 2. 文本不带码 → 统一兜底 `???-???-???`，以后逐条补。
    if let Some(rest) = 文本.strip_prefix('[') {
        if let Some((码, 正文)) = rest.split_once("] ") {
            // 形如 `Info-UI-007` / `Warn-Core-001`（三段、带横杠）
            if 码.len() <= 24 && 码.matches('-').count() == 2 {
                输出(正文, 码, 显);
                return;
            }
        }
    }
    输出(&文本, self::码::自由文本, 显);
}

/// 日志宏：`crate::日志!("xxx {}", y)` → `记文本(format!("xxx {}", y), true)`。
///
/// 给"临时调试输出"用 —— 至少能进日志文件、带兜底码。
/// **正经事件**还是应该去 `码` 里加常量 + `文案` 里加分支。
#[macro_export]
macro_rules! 日志 {
    ($($t:tt)*) => {
        crate::log::记文本(format!($($t)*), true)
    };
}

// ═══════════════════════ 信息码 ═══════════════════════

/// 信息码常量表（标准见模块头注：`<类型>-<域>-<序号>`）。**只增不改**：码不删除、不复用。
#[allow(dead_code)]
pub mod 码 {
    // ── Info-Data（分析/数据链）──
    pub const 分析_开始: &str = "Info-Data-001";
    pub const 分析_视频帧数: &str = "Info-Data-002";
    pub const 分析_硬件: &str = "Info-Data-003";
    pub const 分析_CPU线程: &str = "Info-Data-004";
    pub const 分析_跳帧策略: &str = "Info-Data-005";
    pub const 段版_GPU行: &str = "Info-Data-006";
    pub const 段版_确认行: &str = "Info-Data-007";
    pub const 段版_拼接行: &str = "Info-Data-008";
    pub const 段版_细分行: &str = "Info-Data-009";
    pub const GPU混合_10bit: &str = "Info-Data-010";
    pub const GPU混合_基线: &str = "Info-Data-011";
    /// ★ 通知点：分析完成（走 `notify::通知`）
    pub const 分析_完成: &str = "Info-Data-012";
    /// 新建项目（数据 = 项目名, 源路径）
    pub const 新建项目: &str = "Info-Data-014";
    /// 分析参数（数据 = 段数, 线程, GPU 混合）
    pub const 分析参数: &str = "Info-Data-015";
    /// 分析失败（数据 = 原因）
    pub const 分析失败: &str = "Info-Data-016";
    /// 存档已保存（数据 = 路径）
    pub const 存档已保存: &str = "Info-Data-017";
    /// 存档保存失败（数据 = 原因）
    pub const 存档保存失败: &str = "Info-Data-018";
    /// 打开存档（数据 = 名）
    pub const 打开存档: &str = "Info-Data-019";
    /// 切页（数据 = 目标）
    pub const 播放状态: &str = "Info-Data-020";
    /// 分析参数快照（分段/线程/池/GPU 混合/NCC）
    pub const 分析参数快照: &str = "Info-Data-021";

    /// 关闭窗口超时
    pub const 关闭超时: &str = "Warn-Core-001";
    /// 信息采集：写 ini / 上报失败
    pub const 采集失败: &str = "Warn-Core-002";

    // ── Error-Core ──
    pub const 未找到ffmpeg: &str = "Error-Core-001";
    pub const 没取到帧: &str = "Error-Core-002";

    // ── Info-UI（窗口 / 主题 / 亚克力 / 颜色 / 截图）──
    /// 窗口亚克力开启成功
    pub const 亚克力成功: &str = "Info-UI-001";
    /// `颜色.ini` 热更新
    pub const 颜色热更新: &str = "Info-UI-002";
    /// 调试截图（已请求 / 已存）
    pub const 截图: &str = "Info-UI-003";
    pub const 窗口风格: &str = "Info-UI-004";
    /// 切页（数据 = 目标页名）
    pub const 切页: &str = "Info-UI-005";
    /// 主题切换（数据 = 深色/浅色）
    pub const 主题切换: &str = "Info-UI-006";
    pub const 打开插件窗: &str = "Info-UI-007";
    pub const 打开选择器: &str = "Info-UI-008";
    /// 打开插件详情（数据 = 项名）
    pub const 插件详情: &str = "Info-UI-009";
    /// 打开关于页（数据 = 页名）
    pub const 打开关于: &str = "Info-UI-010";
    pub const 系统对话框: &str = "Info-UI-011";

    // ── Warn-UI ──
    /// 亚克力开启失败
    pub const 亚克力失败: &str = "Warn-UI-001";
    /// 截图存盘失败
    pub const 截图失败: &str = "Warn-UI-002";
    /// 子窗口风格切换失败
    pub const 窗口风格失败: &str = "Warn-UI-003";

    // ── Warn-Data ──
    pub const 分析_跳过去块滤波: &str = "Warn-Data-001";
    pub const 段版_失败行: &str = "Warn-Data-002";
    pub const 段版_缺段行: &str = "Warn-Data-003";
    pub const GPU混合_无mui: &str = "Warn-Data-004";
    /// ★ 通知点：打开存档时源视频不在了（走 `notify::通知`）
    pub const 存档_源丢失: &str = "Warn-Data-005";

    // ── Info-Plugin ──
    pub const 下载mui: &str = "Info-Plugin-001";
    /// 下载插件（数据 = 插件名）
    pub const 下载插件: &str = "Info-Plugin-002";
    pub const 刷新快照: &str = "Info-Plugin-003";
    /// 下载插件（数据 = 组成名）
    pub const 下载插件开始: &str = "Info-Plugin-004";
    /// 下载完成（数据 = 文件/摘要）
    pub const 下载完成: &str = "Info-Plugin-005";
    /// 下载失败（数据 = 原因）
    pub const 下载失败: &str = "Info-Plugin-006";

    // ── Info-Export ──
    /// ★ 通知点：导出完成（走 `notify::通知`）
    pub const 导出_完成: &str = "Info-Export-001";
    pub const 导出结果弹窗: &str = "Info-Export-002";
    /// 开始导出（数据 = 格式/硬件/范围）
    pub const 开始导出: &str = "Info-Export-003";
    /// 导出失败（数据 = 原因）
    pub const 导出失败: &str = "Info-Export-004";
    /// 导出参数快照（格式/硬件/容器/音频/缩放）
    pub const 导出参数快照: &str = "Info-Export-005";

    // ── Info-Core ──（启动/计时等通用）
    pub const 会话开始: &str = "Info-Core-001";
    pub const 启动计时: &str = "Info-Core-002";
    /// 命令行用法提示
    pub const 用法提示: &str = "Info-Core-003";
    pub const 调试帧: &str = "Info-Core-004";
    pub const 截图请求: &str = "Info-Core-005";
    pub const 截图已存: &str = "Info-Core-006";
    /// 设备信息（CPU / 内存 / GPU / 系统 build）
    pub const 设备信息: &str = "Info-Core-007";
    /// 信息采集：用户选择（同意/拒绝）
    pub const 采集选择: &str = "Info-Core-011";
    /// 信息采集：上报成功（摘要）
    pub const 采集上报: &str = "Info-Core-012";
    /// 兜底码：**尚未细分的自由文本**（保证每条日志都有码）。
/// 用 `???-???-???` 是为了**一眼就能 grep 出还没分类的地方**，补完就换成真码。
    pub const 自由文本: &str = "???-???-???";

    // ── Info/Warn-Notify（通知投递自身）──
    pub const 通知_已抑制: &str = "Info-Notify-001";
    pub const 通知_发送失败: &str = "Warn-Notify-001";
}

// ═══════════════════════ 消息码表 ═══════════════════════
//
// **这里是日志文本的唯一来源**（2026-10-21 重构）：
// 外部只传「码」，固定文本由本表决定；需要带数据时另传「附加文本」拼在后面。
//
// 约定：
// * **固定文本允许为空** —— 那就只输出附加文本（`(码::自由文本, "")` 就是例子）；
// * 码**只增不改**（不复用），新码先在这里登记一行；
// * 需要复杂格式化（数值单位换算、条件分支）的码，暂放在 [`文案`] 的 match 里 ——
//   条目在这儿登记了就不再重复；没登记的才走 match。

/// 消息码表：`(码, 固定文本)`，按域分组。
pub const 码表: &[(&str, &str)] = &[
    // ── 兜底 ──
    (码::自由文本, ""),
    // ── Info-Core ──
    (码::会话开始, "—— 会话开始（pid "),
    (码::设备信息, "设备："),
    // ── Info-Data ──
    (
        码::GPU混合_10bit,
        "GPU 混合：高位深源（10bit+）——canvasgrab 不支持 p010，本会话段版全 CPU 跑",
    ),
    (
        码::GPU混合_基线,
        "GPU 混合：像素基线统一为「不跳去块滤波」（NVDEC 无法 skip_lf；与软解全滤波逐字节一致）",
    ),
    // ── Info-Export ──
    (码::导出结果弹窗, "弹出导出结果窗"),
    // ── Info-Plugin ──
    (码::下载mui, "开始下载 mui"),
    (码::刷新快照, "刷新组件快照"),
    // ── Info-UI ──
    (码::颜色热更新, "颜色.ini 变了，已热更新"),
    (码::打开插件窗, "打开插件窗"),
    (码::打开选择器, "打开文件选择器"),
    // ── Warn-Data ──
    (
        码::分析_跳过去块滤波,
        "已启用跳过去块滤波,像素值可能会变，约 0.6% 的帧可能会翻转，问题不大\n· 但还是尽量人工复核 （＞人＜；）",
    ),
    (
        码::GPU混合_无mui,
        "GPU 混合：设了 --gpu-seg 但没找到 ffmpeg_mui ——本会话按全 CPU 跑",
    ),
    // ── Error-Core ──
    (码::未找到ffmpeg, "未找到 ffmpeg"),
    (码::没取到帧, "一帧都没取到"),
];

/// 查码表：码 → 固定文本（没登记返回 `None`）。
pub fn 查码(码: &str) -> Option<&'static str> {
    码表.iter().find(|(k, _)| *k == 码).map(|(_, v)| *v)
}

/// **记一条日志**（推荐入口）：`码` 定固定文本，`附加` 拼在后面。
///
/// 四种组合都允许：固定+附加 / 只有固定 / 只有附加 / 都为空。
pub fn 记(码: &str, 附加: &str, 显: bool) {
    let 固 = 查码(码).unwrap_or("");
    let 文 = match (固.is_empty(), 附加.is_empty()) {
        (true, _) => 附加.to_owned(),
        (false, true) => 固.to_owned(),
        (false, false) => format!("{固}{附加}"),
    };
    输出(&文, 码, 显);
}

/// （兼容层）带参数的老写法：码表里有 → 固定文本 + 参数；没有 → 走 [`文案`]。
/// 新代码请用 [`记`]。
pub(crate) fn 文案(码: &str, 参: &[&str]) -> String {
    if let Some(固) = 查码(码) {
        if 参.is_empty() {
            return 固.to_owned();
        }
        return format!("{固}{}", 参.join(" "));
    }
    文案_特例(码, 参)
}

/// 需要复杂格式化（数值换算 / 条件分支）的码 —— 没在码表里登记的才走这里。
fn 文案_特例(码: &str, 参: &[&str]) -> String {
    use 码::*;
    // 取参（缺参不 panic —— 宁缺勿崩，日志缺个参数不该弄死进程）
    let a = |i: usize| -> &str { 参.get(i).copied().unwrap_or("?") };
    match 码 {
        // ── Core / UI / Plugin（2026-10-20 补：走码 + 集中文案）──
        启动计时 => 填文案("{}", 参),
        用法提示 => 填文案("{}", 参),
        调试帧 => 填文案("{}", 参),
        截图请求 => format!("截图已请求（{}s 到点）", a(0)),
        截图已存 => format!("截图已存: {}", a(0)),
        采集选择 => format!("信息采集：用户{}", a(0)),
        采集上报 => format!("信息采集上报：{}", a(0)),
        采集失败 => format!("信息采集失败：{}", a(0)),
        截图失败 => format!("截图存盘失败: {}", a(0)),
        关闭超时 => if a(0).is_empty() {
            "超时".to_owned()
        } else {
            format!("超时: {}", a(0))
        },
        亚克力成功 => if a(0).is_empty() {
            "亚克力已开启".to_owned()
        } else {
            format!("亚克力已开启（{}）", a(0))
        },
        亚克力失败 => format!("亚克力没开成：{}", a(0)),
        窗口风格失败 => format!("子窗口风格切换失败：{}", a(0)),
        切页 => format!("切到{}页", a(0)),
        主题切换 => format!("主题切换：{}", a(0)),
        插件详情 => format!("打开插件详情：{}", a(0)),
        打开关于 => format!("打开关于页：{}", a(0)),
        下载插件 => format!("开始下载插件：{}", a(0)),

        // ── 1xxx 分析链 ──
        分析_开始 => 填文案("开始真实分析: {}", 参),
        新建项目 => format!("新建项目：{}（源：{}）", a(0), a(1)),
        分析参数 => format!("分析参数：{}段 · {}线程 · {}混合", a(0), a(1), a(2)),
        分析失败 => format!("分析失败：{}", a(0)),
        存档已保存 => format!("存档已保存：{}", a(0)),
        存档保存失败 => format!("存档保存失败：{}", a(0)),
        打开存档 => format!("打开存档：{}", a(0)),
        播放状态 => format!("播放：{}", a(0)),
        分析参数快照 => format!("分析参数：{}", 参.join(" ")),
        导出参数快照 => format!("导出参数：{}", 参.join(" ")),
        开始导出 => if 参.is_empty() {
            "开始导出".to_owned()
        } else {
            format!("开始导出：{}", 参.join(" · "))
        },
        导出失败 => format!("导出失败：{}", a(0)),
        下载插件开始 => format!("开始下载插件：{}", a(0)),
        下载完成 => format!("下载完成：{}", a(0)),
        下载失败 => format!("下载失败：{}", a(0)),
        系统对话框 => if a(0).is_empty() {
            "打开系统文件对话框".to_owned()
        } else {
            format!("系统对话框选了：{}", a(0))
        },
        分析_视频帧数 => {
            let 帧 = a(0);
            let ms: f64 = a(1).parse().unwrap_or(f64::NAN);
            if ms.is_finite() && ms < 1000.0 {
                format!("视频共 {帧} 帧（探测用时 {ms:.0} ms）")
            } else if ms.is_finite() {
                format!("视频共 {帧} 帧（探测用时 {:.2} s）", ms / 1000.0)
            } else {
                format!("视频共 {帧} 帧（探测用时 {})", a(1))
            }
        }
        分析_硬件 => {
            if a(2).is_empty() {
                format!("分析硬件：解码 {} · 计算 {}", a(0), a(1))
            } else {
                format!("分析硬件：解码 {} · 计算 {} —— {}", a(0), a(1), a(2))
            }
        }
        分析_CPU线程 => {
            if a(0) == "auto" {
                "CPU 线程：交给 ffmpeg 自己定".to_owned()
            } else {
                format!("CPU 线程：{}", a(0))
            }
        }
        分析_跳帧策略 => {
            let 窗口: usize = a(1).parse().unwrap_or(0);
            if 窗口 == 0 {
                format!("跳帧：{} · 窗口 0（逐帧全算）", a(0))
            } else {
                format!(
                    "跳帧：{} · 窗口 {窗口}（每 {} 帧采一帧）· 窗口内抽样步长 {}",
                    a(0),
                    窗口 + 1,
                    a(2)
                )
            }
        }
        存档_源丢失 => format!("存档「{}」的源视频找不到了：{}", a(0), a(1)),
        通知_已抑制 => format!("通知被 ZT_NO_NOTIFY={} 抑制（只记了日志）", a(0)),
        段版_GPU行 => format!("段版：段{}（S={}）使用 GPU 链（canvasgrab）", a(0), a(1)),
        段版_确认行 => format!(
            "段版：段{} S={} 产出 {} 帧 · 对齐 起点={} 相位={} 首帧={} ✓",
            a(0), a(1), a(2), a(3), a(4), a(5)
        ),
        段版_失败行 => format!("段版：段{} 失败——{}（回退单管道）", a(0), a(1)),
        段版_缺段行 => format!("段版：只收到 {}/{} 段结果（回退单管道）", a(0), a(1)),
        段版_拼接行 => format!(
            "段版：{} 段拼接 · {} 帧（采样 {}）· 每段 {} 线程 / NCC 池 {} · 用时 {}s",
            a(0), a(1), a(2), a(3), a(4), a(5)
        ),
        段版_细分行 => format!(
            "段版细分（每段均值 · {} 段并行）：读帧(等解码+管道) {}s · 本地计算 {}s · 收尾(对齐+重放+切片) {}s",
            a(3), a(0), a(1), a(2)
        ),

        // ── Info-Data 完成（★ 通知点）──
        分析_完成 => {
            let 帧 = a(0);
            let ms: f64 = a(1).parse().unwrap_or(f64::NAN);
            if ms.is_finite() {
                format!("分析完成: {帧} 帧 / {ms:.0} ms · {}", a(2))
            } else {
                format!("分析完成: {帧} 帧 / {} · {}", a(1), a(2))
            }
        }

        // ── Info-Export（★ 通知点）──
        导出_完成 => {
            // 参：[输出, 编码器, 直通("1"/"0"), 指标]
            if a(2) == "1" {
                format!("导出完成（关键帧直通；{}）：{}", a(3), a(0))
            } else {
                format!("导出完成（视觉无损重编码 · {}；{}）：{}", a(1), a(3), a(0))
            }
        }

        // ── Warn-Notify ──
        通知_发送失败 => format!("系统通知发送失败（{}）——不影响主流程", a(0)),

        // ── 9xxx 通用 ──

        _ => format!("[未知信息码 {码}] {}", 参.join(" · ")),
    }
}

/// 模板填充：`{}` 按顺序吃掉参数（不够就原样留 `{}`，多余参数忽略）。
fn 填文案(模板: &str, 参: &[&str]) -> String {
    let mut 出 = String::with_capacity(模板.len() + 32);
    let mut 迭代 = 参.iter();
    let mut 余 = 模板;
    while let Some(i) = 余.find("{}") {
        出.push_str(&余[..i]);
        match 迭代.next() {
            Some(v) => 出.push_str(v),
            None => 出.push_str("{}"),
        }
        余 = &余[i + 2..];
    }
    出.push_str(余);
    出
}

// ═══════════════════════ 输出出口 ═══════════════════════

fn 输出(文本: &str, 码: &str, 显: bool) {
    // 空码一律补兜底 —— 日志里不允许出现没有 `[码]` 的行（用户 2026-10-20）
    let 码 = if 码.is_empty() {
        self::码::自由文本
    } else {
        码
    };
    let (yy, mm, dd, hh, mi, ss) = 时间::现在();
    开场一次(); // 会话横幅（只第一条之前写一次）

    // ① 落盘（永远）：依赖/日志/yymmddhh.log，追加
    let 行 = if 码.is_empty() {
        format!("[{yy:02}-{mm:02}-{dd:02} {hh:02}:{mi:02}:{ss:02}] {文本}")
    } else {
        format!("[{yy:02}-{mm:02}-{dd:02} {hh:02}:{mi:02}:{ss:02}][{码}] {文本}")
    };
    落盘(&行, &format!("{:02}{:02}{:02}{:02}.log", yy % 100, mm, dd, hh));

    // ② 显示（可选）：装了显示端才给
    if 显 {
        if let Ok(g) = 显示端.lock() {
            if let Some(f) = g.as_ref() {
                if 码.is_empty() {
                    f(文本);
                } else {
                    f(&format!("[{码}] {文本}"));
                }
            }
        }
    }
}

fn 落盘(行: &str, 文件名: &str) {
    let 目录 = crate::engine::ffmpeg_setup::依赖目录().join("日志");
    if std::fs::create_dir_all(&目录).is_err() {
        return; // 建不出目录只能放弃落盘（不影响主流程）
    }
    if let Ok(mut f) = std::fs::OpenOptions::new()
        .create(true)
        .append(true) // ★ 只增加：同小时文件跨运行接着写
        .open(目录.join(文件名))
    {
        let _ = writeln!(f, "{行}");
    }
}

fn 开场一次() {
    if 已开过场.swap(true, Ordering::Relaxed) {
        return;
    }
    let (yy, mm, dd, hh, mi, ss) = 时间::现在();
    let 行 = format!(
        "[{yy:02}-{mm:02}-{dd:02} {hh:02}:{mi:02}:{ss:02}][{}] {}",
        码::会话开始,
        format!("—— 会话开始（pid {}）——", std::process::id())
    );
    落盘(&行, &format!("{:02}{:02}{:02}{:02}.log", yy % 100, mm, dd, hh));
}

// ═══════════════════════ 本地时间（手搓 FFI，零依赖）═══════════════════════

/// 本地时间。跟 `engine::hw` 的注册表一样的路数：直接 `extern "system"`，
/// 不为「读个时钟」牵一整个 windows-sys / chrono。
pub mod 时间 {
    /// `(年, 月, 日, 时, 分, 秒)`（本地时区）
    pub fn 现在() -> (u16, u16, u16, u16, u16, u16) {
        平台::现在()
    }

    #[cfg(windows)]
    mod 平台 {
        #[repr(C)]
        struct SYSTEMTIME {
            w_year: u16,
            w_month: u16,
            w_day_of_week: u16,
            w_day: u16,
            w_hour: u16,
            w_minute: u16,
            w_second: u16,
            w_milliseconds: u16,
        }

        #[link(name = "kernel32")]
        extern "system" {
            fn GetLocalTime(lp_system_time: *mut SYSTEMTIME);
        }

        pub fn 现在() -> (u16, u16, u16, u16, u16, u16) {
            let mut st = SYSTEMTIME {
                w_year: 0,
                w_month: 0,
                w_day_of_week: 0,
                w_day: 0,
                w_hour: 0,
                w_minute: 0,
                w_second: 0,
                w_milliseconds: 0,
            };
            // SAFETY: 传的是本栈帧上合法可写的 SYSTEMTIME 指针。
            unsafe { GetLocalTime(&mut st) };
            (st.w_year, st.w_month, st.w_day, st.w_hour, st.w_minute, st.w_second)
        }
    }

    #[cfg(not(windows))]
    mod 平台 {
        /// 非 Windows 平台本工具不发货；给个可编译的近似（UTC 直接当本地）。
        pub fn 现在() -> (u16, u16, u16, u16, u16, u16) {
            let s = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or(0);
            let 天 = s / 86400;
            (
                1970 + (天 / 365) as u16,
                1,
                1,
                ((s / 3600) % 24) as u16,
                ((s / 60) % 60) as u16,
                (s % 60) as u16,
            )
        }
    }
}

// ═══════════════════════ 测试 ═══════════════════════

#[cfg(test)]
mod tests {
    use super::*;

    /// 模板填充：顺序吃参 / 缺参留原样 / 多余参忽略
    #[test]
    fn 填_行为() {
        assert_eq!(填文案("a={} b={}", &["1", "2"]), "a=1 b=2");
        assert_eq!(填文案("a={} b={}", &["1"]), "a=1 b={}");
        assert_eq!(填文案("no slot", &["x"]), "no slot");
    }

    /// 信息码文案：条件分支与数值格式
    #[test]
    fn 文案_行为() {
        assert_eq!(文案(码::分析_开始, &["x.mkv"]), "开始真实分析: x.mkv");
        assert_eq!(
            文案(码::分析_视频帧数, &["600", "173"]),
            "视频共 600 帧（探测用时 173 ms）"
        );
        assert_eq!(
            文案(码::分析_视频帧数, &["600", "1730"]),
            "视频共 600 帧（探测用时 1.73 s）"
        );
        assert_eq!(
            文案(码::分析_硬件, &["CPU", "CPU", ""]),
            "分析硬件：解码 CPU · 计算 CPU"
        );
        assert_eq!(
            文案(码::分析_硬件, &["CPU", "CUDA", "备注"]),
            "分析硬件：解码 CPU · 计算 CUDA —— 备注"
        );
        assert_eq!(文案(码::分析_CPU线程, &["auto"]), "CPU 线程：交给 ffmpeg 自己定");
        assert_eq!(
            文案(码::分析_跳帧策略, &["帧状态", "2", "1"]),
            "跳帧：帧状态 · 窗口 2（每 3 帧采一帧）· 窗口内抽样步长 1"
        );
        // 未知码不 panic
        assert!(文案("Info-Nowhere-999", &["x"]).contains("未知信息码"));
    }

    /// 落盘：写到 依赖目录/日志/*.log，且**追加**不覆盖
    #[test]
    fn 落盘_只增加() {
        let (yy, mm, dd, hh, _, _) = 时间::现在();
        let 名 = format!("{:02}{:02}{:02}{:02}.log", yy % 100, mm, dd, hh);
        let 路径 = crate::engine::ffmpeg_setup::依赖目录().join("日志").join(&名);
        let 之前 = std::fs::read_to_string(&路径).map(|s| s.len()).unwrap_or(0);
        记文本("测试_只增加_第一条".into(), false);
        记文本("测试_只增加_第二条".into(), false);
        let 之后 = std::fs::read_to_string(&路径).expect("日志文件应存在");
        assert!(之后.len() > 之前);
        assert!(之后.contains("测试_只增加_第一条"));
        assert!(之后.contains("测试_只增加_第二条"));
    }
}
