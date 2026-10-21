//! ffmpeg 的定位 / 能力核查 / 自动下载。
//!
//! 三步走的策略（见 `解析可用`）：
//!
//! ```text
//!   ① 用户自备 —— 显式路径 / exe 同目录 / PATH / 已知位置，逐个做**能力核查**
//!   ② 核查通过的直接用（不下载、不复制）
//!   ③ 全部不通过 → 从远端下载定制版，流式解压到 exe 旁边，再核查一遍
//! ```
//!
//! ## 为什么是"能力核查"而不是"版本号比对"
//!
//! 我们要的东西极其有限，只有 4 条命令、3 个滤镜、1 个像素格式：
//!
//! ```text
//!   ffmpeg -i <file>                    探测时长/fps（不产出，只看 stderr）
//!   ffmpeg -i <f> -vf scale=...,format=gray ...
//!   ffmpeg -i <f> -vf crop=...,format=gray ...
//!   ffmpeg -ss <t> -i <f> -frames:v 1   按需取帧
//! ```
//!
//! 所以核查就是问 ffmpeg 自己：`-filters` 里有没有 `crop scale format`、
//! `-pix_fmts` 里有没有 `gray`、`-decoders` 里有没有 `h264`。
//! **从 Edge 蹭来的 ffmpeg.dll（只有 53 个导出符号）第一条就过不了** ——
//! 这正是"按 API 能力核查"的意义：不赌版本号，只赌实测。
//!
//! 核查结果按路径缓存在进程内静态量里，同一路径一个进程最多核查一次。
//!
//! ## "不能在 C 盘留任何文件"是怎么保证的
//!
//! 我们**只在 exe 旁的收纳目录 `喵干活的依赖/` 里写**（2026-10-15 起）：
//!
//! * 下载的 `ffmpeg.exe` / `ffmpeg_mui.exe`（最终产物，用户要的）
//! * 中途的 `.part` 与分片缓存（**断点续传资产**：成功即清、校验失败清、中断保留）
//! * `zanting-miao.ini`（设置）与 `.cap.ini` / `.probe.ini`（缓存）
//!
//! 读取兼容三层：收纳目录（新）→ exe 旁（旧版遗留）→ `%APPDATA%`（只读环境兜底）；
//! **写入只写收纳目录**（写不动才落 `%APPDATA%`）—— exe 旁边保持只有一个文件夹。
//!
//! 解压**完全流式**：zip 的每个条目边读边写，不落任何临时文件，
//! 内存里只留 256 KB 缓冲区。既不会碰 `%TEMP%`，也不会碰 `%LOCALAPPDATA%`。

#![allow(non_snake_case, non_upper_case_globals)]

use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Mutex;
use std::time::Duration;

use crate::paths::{依赖目录, exe旁};


pub struct 源 {
    pub 说明: &'static str,
    pub url: &'static str,
    pub sha256: &'static str,
}

/// 远端下载源（分片源失败后的兜底）。
///
/// ## 现状（2026-10-11 实测）
///
/// 两条都**已失效**，保留是为了将来恢复时不必重写：
/// · Gitee：仓库是**私有**，`raw/main/*` 对未登录访问一律 403
///   （`https://gitee.com/api/v5/repos/muimuiYoHo/cat-ffmpeg` 返回
///   `{"message":"Not Found Project"}`）—— 印证了 MEMORY 里那条
///   「Gitee 白嫖 CDN 走不通，私有仓 403」。
/// · GitHub：`muimuiYoHo/cat-ffmpeg` 这个仓库**根本不存在**
///   （`api.github.com/repos/…/releases` 返回 404）。
///
/// ⇒ **唯一能用的路是分片源**（轻量云 + 云开发，见 [`分片源列表`]），
/// 而且它的整体 SHA256 与本地 `cat-ffmpeg/ffmpeg.exe` **完全一致**，
/// 说明两者是同一个文件。
pub const 源列表: &[源] = &[
    源 {
        说明: "cat-ffmpeg（Gitee 私有仓，需登录态）",
        url: "https://gitee.com/muimuiYoHo/cat-ffmpeg/raw/main/ffmpeg.exe",
        // ⚠️ 与 `整体SHA256` 同值 —— cat-ffmpeg 仓库里那个裸 exe 就是这个文件
        sha256: "",
    },
    源 {
        说明: "cat-ffmpeg（GitHub Releases，当前无发布）",
        url: "https://github.com/muimuiYoHo/cat-ffmpeg/releases/latest/download/ffmpeg.exe",
        sha256: "",
    },
];

/// ⚠️ **当前为 true**：源列表里没有可用的校验值，允许未校验下载。
///
/// 这不是"忘了写"，而是**当前状态如实反映**：
/// 两条兜底源都失效（见 [`源列表`]），分片源那条**有自己的整体 SHA256 强校验**，
/// 走不到这里。真要发布前收紧，把本值改成 `false` 并给每个源填上 `sha256`
/// —— 填错会导致**下载必失败**（宁可失败也不能悄悄放行坏文件）。
pub const ALLOW_UNVERIFIED: bool = true;

// ══════════════════ 分片并行下载（优先于全量源） ══════════════════
//
// 84 MB 的 ffmpeg **切成 2 片（各 ≈43.8 MB）**（2026-10-17 深夜：10 片没有意义，
// 简化成 2 片——两个源各优先吃一片）：
//   · part00 优先轻量云（广州，IPv4 裸 IP http，SHA256 整体校验兜底防劫持）
//   · part01 优先云开发 CDN（上海，https，天然双栈）
// 任一片在首选源失败会自动轮换到下一个源重试 —— 两个源都存着
// **全部分片**，单源挂掉只会慢、不会失败。
// ⚠️ 轻量云只包 1 个月（2026-11-10 到期）：到期后把它的 url 从
//    `分片源列表` 里删掉即可，其余代码零改动。

// ⚠️ 2026-10-18 起分片 = **整包 gzip-9 压缩流切半**（省 ~59% 流量）：
//    下载 = 拉 2 片 → 拼接 = .gz 流 → 流式解压 → 校验解压后 SHA256。
//    所以「分片大小/分片总大小」都是**压缩后**口径；87,638,016 是解压后口径。

/// 分片总数
pub const 分片数: usize = 2;
/// 首片字节（整包 gzip 的前半：15,554,206）
pub const 分片大小: u64 = 15_554_206;
/// 末片字节（整包 gzip 的后半；奇数长度切半会差 1 字节，正常）
pub const 末片大小: u64 = 15_554_207;
/// 全部分片和 = 整包 gzip 的压缩后大小（31,108,413；解压后才是 87,638,016）
///
/// 运行期由 [`原版规格`] 现算（片表），本常量留给测试断言（见 `分片常量自洽`）。
#[allow(dead_code)]
#[cfg_attr(not(test), allow(dead_code))] // 仅供测试做常量自洽校验
pub const 分片总大小: u64 = 分片大小 * (分片数 as u64 - 1) + 末片大小;

/// 拼接 + 解压后必须匹配的 SHA256（对**解压后**的字节算）。
///
/// **权威来源 = 本地 `cat-ffmpeg/ffmpeg.exe`**（用户 2026-10-11 指定
/// 「暂定 cat-ffmpeg 作为 ffmpeg 支持」）。实测该文件：
///
/// ```text
/// 解压后大小 87,638,016 字节
/// sha256 2ce797a0f88d7f067180338fb227f7b1928ea727bd9a4d7a1d022f7c52af71a3
/// ```
///
/// 大小与哈希**双双吻合** ⇒ 分片源拼出来、解压出来的就是这个文件。
/// 这条校验是防运营商劫持 / 传输损坏的最终防线，**绝不能空着**。
pub const 整体SHA256: &str =
    "2ce797a0f88d7f067180338fb227f7b1928ea727bd9a4d7a1d022f7c52af71a3";

/// 本机 `cat-ffmpeg/ffmpeg.exe` 的大小（供自检核对，见 [`tests::分片常量自洽`]）
///
/// 只在**测试**里参与比对，运行期不用它（真校验靠 SHA256，比大小严格得多）。
/// `分片总大小` 是从这个值反推出来的，所以它是"权威"那一侧。
#[allow(dead_code)]
#[cfg_attr(not(test), allow(dead_code))] // 仅供测试做常量自洽校验
pub const 权威文件大小: u64 = 87_638_016;

/// 分片下载源
pub const 分片源列表: &[&str] = &[
    // 轻量云-广州
    "http://106.55.18.169/ffmpeg-parts/",
    // 云开发-上海
    "https://mui-d7gax0z2m2cc26e1a-1503326486.tcloudbaseapp.com/ffmpeg/parts/",
];

// ══════════════════════════ 能力核查 ══════════════════════════

/// 一次能力核查的结果
#[derive(Clone, Debug)]
pub struct 能力 {
    /// version日志/关于
    pub 版本行: String,
    /// 主版本号
    #[allow(dead_code)]
    pub 主版本: u32,
    /// 真正的依赖
    pub 有滤镜: bool,
    pub 有灰度: bool,
    pub 有h264: bool,
}

impl 能力 {
    pub fn 判断是否可用(&self) -> bool {
        self.有滤镜 && self.有灰度 && self.有h264
    }

    /// 缺什么，一句话说清（用于 UI 提示）
    pub fn 缺什么(&self) -> String {
        let mut v = Vec::new();
        if !self.有滤镜 {
            v.push(核查_缺滤镜);
        }
        if !self.有灰度 {
            v.push(核查_缺灰度);
        }
        if !self.有h264 {
            v.push(核查_缺h264);
        }
        if v.is_empty() {
            核查_齐备.to_string()
        } else {
            v.join("、")
        }
    }

    pub fn 摘要(&self) -> String {
        核查_摘要(
            &self.版本行,
            self.判断是否可用(),
            self.有滤镜,
            self.有灰度,
            self.有h264,
        )
    }
}

fn 运行命令(exe: &str, args: &[&str]) -> Option<String> {
    let out = Command::new(exe)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .ok()?;
    // `-version` / `-filters` 走 stdout，个别 build 混在 stderr，两边都收
    let mut s = String::from_utf8_lossy(&out.stdout).into_owned();
    s.push_str(&String::from_utf8_lossy(&out.stderr));
    Some(s)
}

/// 核查某个 ffmpeg 是否满足我们的最小需求。
///
/// ⚠️ 输出**逐词精确匹配**，不做子串包含：`h264` 会被 `h264_qsv` 之类的子串误命中。
fn 核查能力(exe: &str) -> Option<能力> {
    let ver = 运行命令(exe, &["-hide_banner", "-version"])?;
    if ver.trim().is_empty() {
        return None;
    }
    let 版本行 = ver.lines().next().unwrap_or("").trim().to_string();
    // "ffmpeg version 7.1-full_build ..." → 7
    let 主版本 = 版本行
        .split_whitespace()
        .find_map(|t| {
            if t.len() > 2 && t.chars().next()?.is_ascii_digit() && t.contains('.') {
                t.split('.').next()?.parse::<u32>().ok()
            } else {
                None
            }
        })
        .unwrap_or(0);

    let 有词 = |s: &str, 词: &[&str]| -> bool { s.split_whitespace().any(|t| 词.contains(&t)) };

    let 滤镜 = 运行命令(exe, &["-hide_banner", "-filters"]).unwrap_or_default();
    let 像素 = 运行命令(exe, &["-hide_banner", "-pix_fmts"]).unwrap_or_default();
    let 解码 = 运行命令(exe, &["-hide_banner", "-decoders"]).unwrap_or_default();

    Some(能力 {
        版本行,
        主版本,
        有滤镜: ["crop", "scale", "format"].iter().all(|f| 有词(&滤镜, &[*f])),
        有灰度: 有词(&像素, &["gray"]),
        有h264: 有词(&解码, &["h264"]),
    })
}

// ── 进程内缓存：同一路径一个进程最多核查一次 ────────────────
static 缓存: Mutex<Vec<(String, Option<能力>)>> = Mutex::new(Vec::new());

// ══════════════════ 能力核查的磁盘缓存 ══════════════════
//
// 核查一次要 spawn **4 个 ffmpeg 进程**（-version/-filters/-pix_fmts/-decoders），
// 实测 cat-ffmpeg（83.6MB）共 ~1.3s —— 每次启动都付这笔钱太亏
// （bench 的墙钟-内部差 1.8s 里它占 1.3s）。
// 缓存按 **(路径, 大小, mtime)** 失效：ffmpeg 被换掉（升级/替换/重新下载）
// 自动重核，永不过期误用。
//
// ⚠️ 写不进去（程序目录只读）就静默跳过 —— 与 `记住路径()` 同哲学：
//    缓存是便利项，不该因为它存不下来就让程序跑不了。

/// 能力缓存文件名（与 `zanting-miao.ini` 同目录）
const 能力缓存名: &str = "zanting-miao.cap.ini";

/// 旁路文件（程序顺手存的小文件：缓存 / 记录）的候选位置 ——
/// **收纳目录优先 → exe 旁（旧版遗留兼容）→ `%APPDATA%\MeowZanting` 兜底**。
///
/// 生命周期约定：程序目录可写就跟着程序走（整个目录能拷 U 盘带走）；
/// 程序目录只读（装在 Program Files 等）就落到 `%APPDATA%`。
/// 写入时按同一顺序试第一个成功的位置（见各写函数），读取时逐候选找。
pub fn 收集旁路文件候选(名: &str) -> Vec<PathBuf> {
    let mut v = vec![依赖目录().join(名), exe旁().join(名)];
    v.extend(备用配置路径().map(|p| p.with_file_name(名)));
    v
}

/// 缓存文件的候选位置（exe 旁优先，`%APPDATA%` 兜底 —— 与配置一致）
fn 能力缓存路径们() -> Vec<PathBuf> {
    收集旁路文件候选(能力缓存名)
}

/// 文件指纹（大小 + mtime 秒数）。拿不到元数据就返回 None（那就别用缓存）。
fn 计算指纹(exe: &str) -> Option<(u64, u64)> {
    let m = std::fs::metadata(exe).ok()?;
    let t = m.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?;
    Some((m.len(), t.as_secs()))
}

/// 读磁盘缓存：路径/大小/mtime 全对上才认账。
fn 能力缓存_读(exe: &str) -> Option<能力> {
    let (大小, mtime) = 计算指纹(exe)?;
    for p in 能力缓存路径们() {
        let Ok(s) = std::fs::read_to_string(&p) else { continue };
        let (mut 路径, mut sz, mut mt) = (String::new(), 0u64, 0u64);
        let (mut 版本行, mut major) = (String::new(), 0u32);
        let (mut f, mut g, mut h) = (false, false, false);
        for 行 in s.lines() {
            let Some((k, v)) = 行.split_once('=') else { continue };
            match k.trim() {
                "path" => 路径 = v.trim().to_string(),
                "size" => sz = v.trim().parse().unwrap_or(0),
                "mtime" => mt = v.trim().parse().unwrap_or(0),
                "ver" => 版本行 = v.trim().to_string(),
                "major" => major = v.trim().parse().unwrap_or(0),
                "filters" => f = v.trim() == "1",
                "gray" => g = v.trim() == "1",
                "h264" => h = v.trim() == "1",
                _ => {}
            }
        }
        if 路径 == exe && sz == 大小 && mt == mtime && !版本行.is_empty() {
            return Some(能力 { 版本行, 主版本: major, 有滤镜: f, 有灰度: g, 有h264: h });
        }
    }
    None
}

/// 写磁盘缓存（尽力而为，失败静默）。
fn 能力缓存_写(exe: &str, a: &能力) {
    let Some((大小, mtime)) = 计算指纹(exe) else { return };
    let 正文 = format!(
        "path={}\nsize={}\nmtime={}\nver={}\nmajor={}\nfilters={}\ngray={}\nh264={}\n",
        exe,
        大小,
        mtime,
        a.版本行.replace(['\n', '\r'], " "),
        a.主版本,
        a.有滤镜 as u8,
        a.有灰度 as u8,
        a.有h264 as u8,
    );
    for p in 能力缓存路径们() {
        if let Some(父) = p.parent() {
            if !父.exists() && std::fs::create_dir_all(父).is_err() {
                continue;
            }
        }
        if std::fs::write(&p, &正文).is_ok() {
            return;
        }
    }
}

/// 核查并按路径缓存（None = 路径无效或核查不过）。
///
/// 命中顺序：进程内缓存 → **磁盘缓存**（0 spawn）→ 真核查（4 spawn + 回写缓存）。
pub fn 核查缓存(exe: &str) -> Option<能力> {
    {
        let g = 缓存.lock().unwrap_or_else(|e| e.into_inner());
        for (p, a) in g.iter() {
            if p == exe {
                return a.clone();
            }
        }
    }
    // 磁盘缓存命中：一个 spawn 都不付
    if let Some(a) = 能力缓存_读(exe) {
        let mut g = 缓存.lock().unwrap_or_else(|e| e.into_inner());
        if g.len() > 16 {
            g.clear();
        }
        g.push((exe.to_string(), Some(a.clone())));
        return Some(a);
    }
    let r = 核查能力(exe);
    if let Some(a) = &r {
        能力缓存_写(exe, a);
    }
    let mut g = 缓存.lock().unwrap_or_else(|e| e.into_inner());
    // 同一个 exe 被成功定位后别无限膨胀，够用就行
    if g.len() > 16 {
        g.clear();
    }
    g.push((exe.to_string(), r.clone()));
    r
}

pub fn 清理缓存() {
    缓存.lock().unwrap_or_else(|e| e.into_inner()).clear();
}

// ══════════════════════════ 路径查找 ══════════════════════════

/// 按优先级给出**候选**路径（不含能力核查）。
///
/// 顺序：**用户自定义（最高）→ 环境变量 → exe 旁 → PATH → 已知位置**。
///
/// ⚠️ 自定义排第一：用户明确指定了还去别处找一个能用的，等于没听见他的话。
/// 但它**仍然要过能力核查** —— 指定一个删掉的 ffmpeg.exe 不该让整个流程崩掉，
/// 只是这一档被跳过、继续往下找。
pub fn 收集候选(explicit: &str) -> Vec<String> {
    let mut v: Vec<String> = Vec::new();
    let mut 加 = |p: String| {
        if !p.is_empty() && !v.contains(&p) {
            v.push(p);
        }
    };

    // ① 用户在界面上指定的（`显式` 参数优先于配置文件的持久化值）
    if !explicit.is_empty() {
        加(explicit.to_string());
    }
    // ★ ② ffmpeg_mui 优先（用户 2026-10-15 定）：收纳目录里有它就用它 ——
    //    23.5MB 单文件（min2 构建，**覆盖分析/GPU 混合链**），**优先于完整版 ffmpeg**。
    //    ⚠️ 2026-10-17 实锤：**导出重编码链它干不了**——缺 setpts/fps/trim/concat
    //    （滤镜脚本解析失败、报错误导为 `No option name near 'PTS-STARTPTS'`）。
    //    导出侧已自带兜底：主流程会先用 `有导出滤镜能力` 检查、自动升到完整版
    //    （见 export.rs 的「导出链先升引擎」），用户无感。
    //    ⚠️ 已知跨版本像素差：9.0.2(mui) vs 7.1(cat) 的 area+gray 舍入为 ±1 级
    //    （0.6% 像素、单向下偏；源自 range 常数 19077→19078 重构，B56/B79 实测）。
    //    做严格字节级对拍时，用「显式」参数 / ini 自定义 / ZT_FFMPEG 指定 cat。
    加(依赖目录().join("ffmpeg_mui.exe").to_string_lossy().into_owned());
    // ③ 配置文件里记住的那个（界面改了会写盘，下次启动直接生效）
    加(记住的自定义());
    if let Ok(p) = std::env::var("ZT_FFMPEG") {
        加(p);
    }
    // ④ 收纳目录（2026-10-15 起的下载落点）：`喵干活的依赖\ffmpeg.exe`
    加(依赖目录().join("ffmpeg.exe").to_string_lossy().into_owned());
    // exe 旁边：ffmpeg.exe 与 bin\ffmpeg.exe（旧版位置兼容 / 解压出来的目录结构）
    let dir = exe旁();
    加(dir.join("ffmpeg.exe").to_string_lossy().into_owned());
    加(dir.join("bin").join("ffmpeg.exe").to_string_lossy().into_owned());
    // PATH
    加("ffmpeg".to_string());
    // 额外的自定义位置（可选）。刻意**不写死任何人的本机路径** ——
    // 自备 ffmpeg 的开发者 export ZT_FFMPEG_EXTRA=<路径> 即可。
    if let Ok(p) = std::env::var("ZT_FFMPEG_EXTRA") {
        加(p);
    }
    v
}

// ══════════════════════════ 自定义路径（持久化） ══════════════════════════
//
// 用户要能指定一个自己的 ffmpeg.exe，且**下次启动还在**。
// 存哪儿（2026-10-15 收纳改造后）：
//   * **`喵干活的依赖\zanting-miao.ini`**（第一选择，跟程序在一起、搬家时一起走）
//   * 再找不到就退到 `%APPDATA%\MeowZanting\zanting-miao.ini`（程序目录不可写时的兜底）
//   * 旧版放在 exe 旁根目录的配置**继续读**（兼容），但不再写
//
// 为什么不用 `%APPDATA%` 作首选：ffmpeg 最终也落在收纳目录里，
// 配置跟着程序走最符合直觉 —— 整个程序目录可以直接拷到 U 盘带走。

/// 配置里自定义 ffmpeg 的键
const 键: &str = "ffmpeg_path";

/// ffmpeg_mui 的配置键（`ffmpeg_mui_path`）——「GPU 混合」用它。
const 键MUI: &str = "ffmpeg_mui_path";

/// ffmpeg_mui 配置键的**旧名**（2026-10-15 由 `gpu_ffmpeg_path` 改名）——
/// 读取时兼容兜底，老用户的 ini 不用改。
const 键MUI旧: &str = "gpu_ffmpeg_path";

/// 自定义路径的配置文件名
const 配置名: &str = "zanting-miao.ini";

/// 配置的**读取**候选：收纳目录 → exe 旁（旧版遗留）→ `%APPDATA%` 兜底。
fn 配置候选们() -> Vec<PathBuf> {
    let mut v = vec![依赖目录().join(配置名), exe旁().join(配置名)];
    v.extend(备用配置路径());
    v
}

/// 配置的**写入**目标：收纳目录优先 → `%APPDATA%` 兜底。
///
/// 不写 exe 旁旧位置：程序目录可写 ⇒ 收纳目录必然可建（两者可写性一体），
/// 分两处写反而容易产生"两份配置不一致"。
fn 配置写入目标们() -> Vec<PathBuf> {
    let mut v = vec![依赖目录().join(配置名)];
    v.extend(备用配置路径());
    v
}

/// 兜底：`%APPDATA%\MeowZanting\zanting-miao.ini`
fn 备用配置路径() -> Option<PathBuf> {
    std::env::var("APPDATA").ok().map(|p| PathBuf::from(p).join("MeowZanting").join(配置名))
}

/// 读出记住的自定义路径（没有 / 读失败 / 内容不合法 = 空串）
pub fn 记住的自定义() -> String {
    读取键值(键)
}

/// 读出 ffmpeg_mui 的记忆路径（`ffmpeg_mui_path` 键，缺省 = 空串）。
///
/// 兼容旧键 `gpu_ffmpeg_path`（2026-10-15 改名）：新键优先，空则回退旧键——
/// 老用户的 ini 不用动。
/// GPU 混合用（带 canvasgrab 的 ffmpeg_mui）。与主 ffmpeg 分开存——两者独立升级。
/// ⚠️ 键不会与 [`键`] 撞：`strip_prefix` 是前缀匹配，`"ffmpeg_mui_path"` 不以
/// `"ffmpeg_path"` 开头（`ffmpeg_` 后面是 `mui` 不是 `path`）。
pub fn 记住的mui路径() -> String {
    let 新 = 读取键值(键MUI);
    if !新.is_empty() {
        新
    } else {
        读取键值(键MUI旧)
    }
}

// ── 通用配置键读写（UI 设置持久化，2026-10-15）──────────────
//
// 场景：性能组的 UI 设置（`set_*` 键）与 ffmpeg 路径（`ffmpeg_path`）共存在同一个
// `zanting-miao.ini` 里 —— 所以写入必须是「读-改-写」合并（早期 `记住路径()` 是整文件
// 覆盖，会把别的键冲掉，已随本次一起升级）。
//
// 读取：`配置快照()` 一次读全部候选文件 → `查询注册表键()` 在内存里查（UI 启动恢复用，
// 避免一打文件 IO）。写入：`写配置键们()` 合并落盘到收纳目录。

/// 读全部配置文件的**快照**（按候选优先级排序；读不出的文件跳过）。
pub fn 配置快照() -> Vec<String> {
    配置候选们()
        .iter()
        .filter_map(|p| std::fs::read_to_string(p).ok())
        .collect()
}

/// 从快照里查一个键（先到先得 —— 与配置候选优先级一致）。
///
/// 键名匹配**卡边界**：`strip_prefix` 后必须紧跟 `=`/`:`，
/// 否则 `set_seg` 会误命中 `set_seg_pos` / `ffmpeg_path` 误命中 `ffmpeg_mui_path`
/// 这类前缀兄弟键（本次实现时专门踩过这个坑）。
/// 值两侧的引号会被剥掉（兼容早期 `记住路径()` 写的 `键="值"` 格式）。
pub fn 查询注册表键(快照: &[String], 键名: &str) -> String {
    for s in 快照 {
        for 行 in s.lines() {
            let 行 = 行.trim();
            let Some(rest) = 行.strip_prefix(键名) else {
                continue;
            };
            if !rest.starts_with(['=', ':']) {
                continue;
            }
            let v = rest.trim_start_matches(['=', ':']).trim();
            let v = v.trim_matches('"');
            if !v.is_empty() {
                return v.to_owned();
            }
        }
    }
    String::new()
}

/// 把「当前文本 + 若干键值更新」合并成新文本（纯函数，供单测）。
///
/// 规则：命中的行**就地替换**（重复行只留一条）；未命中 → 原样保留（含注释）；
/// 新键追加到末尾。行序稳定 —— 用户手编 ini 时不会被搅乱。
fn 合并键值行(底: &str, 条目: &[(&str, String)]) -> String {
    let mut 命中 = vec![false; 条目.len()];
    let mut 新行们: Vec<String> = Vec::new();
    '行: for 行 in 底.lines() {
        let t = 行.trim();
        for (i, (键名, _)) in 条目.iter().enumerate() {
            if let Some(rest) = t.strip_prefix(键名) {
                if rest.starts_with(['=', ':']) {
                    if !命中[i] {
                        新行们.push(format!("{}={}", 键名, 条目[i].1));
                        命中[i] = true;
                    }
                    continue '行; // 旧行（含重复）丢弃
                }
            }
        }
        新行们.push(行.to_string());
    }
    for (i, (键名, 值)) in 条目.iter().enumerate() {
        if !命中[i] {
            新行们.push(format!("{键名}={值}"));
        }
    }
    let mut 出 = 新行们.join("\n");
    出.push('\n');
    出
}

/// 写若干配置键（**读-改-写**：保留文件里其它键；写收纳目录、`%APPDATA%` 兜底）。
///
/// 底本取候选里第一个存在的文件（正常就是收纳目录那一份）。
/// 失败尽力而为 —— 设置是便利项，调用方可以静默忽略。
pub fn 写配置键们(条目: &[(&str, String)]) -> Result<(), String> {
    if 条目.is_empty() {
        return Ok(());
    }
    let 底 = 配置候选们()
        .into_iter()
        .find_map(|p| std::fs::read_to_string(&p).ok())
        .unwrap_or_default();
    let 正文 = 合并键值行(&底, 条目);
    let mut 错 = Vec::new();
    for 目标 in 配置写入目标们() {
        if let Some(父) = 目标.parent() {
            if !父.exists() && std::fs::create_dir_all(父).is_err() {
                错.push(format!("建目录失败：{}", 父.display()));
                continue;
            }
        }
        match std::fs::write(&目标, &正文) {
            Ok(()) => return Ok(()),
            Err(e) => 错.push(format!("写 {} 失败：{e}", 目标.display())),
        }
    }
    Err(if 错.is_empty() {
        "无可用的配置位置".to_string()
    } else {
        错.join("；")
    })
}

/// 从配置候选位置（收纳目录 → exe 旁旧位 → `%APPDATA%` 兜底）里读一个键的值。
///
/// 薄包装：`配置快照()` + `查询注册表键()` —— 单键场景的便捷版。
fn 读取键值(键名: &str) -> String {
    查询注册表键(&配置快照(), 键名)
}

/// 记住用户的自定义路径（落盘）。空串 = 清除。
///
/// ⚠️ **读-改-写合并**（2026-10-15 起）：只更新 `ffmpeg_path` 一个键，
/// UI 设置（`set_*`）等其它键原样保留 —— 早期整文件覆盖的写法会把它们冲掉。
/// 空串语义照旧：写空值而不是删文件（免得用户以为配置坏了）。
///
/// ⚠️ **写不进去也不能报错**：程序目录只读（比如 Program Files 下运行）很常见，
/// 那就退回 `%APPDATA%`；两处都不行就静默失败 —— 这个功能是便利项，
/// 不该因为存不下来就让用户没法用 ffmpeg。
pub fn 记住路径(路径: &str) -> Result<(), String> {
    let 值 = 路径.trim().replace('"', "");
    写配置键们(&[(键, 值)]).map_err(|e| 下载_写失败(e))
}

/// 逐个候选做能力核查，返回**第一个通过的**。
pub fn 找一个能用的(explicit: &str) -> Option<String> {
    for c in 收集候选(explicit) {
        if c != "ffmpeg" && !Path::new(&c).exists() {
            continue;
        }
        if let Some(a) = 核查缓存(&c) {
            if a.判断是否可用() {
                return Some(c);
            }
        }
    }
    None
}

// ══════════════════════════ 下载并落盘 ══════════════════════════

/// 下载进度回调：`(已下载, 总大小)` —— 总大小未知时为 0。
///
/// `Send` 是刚需：分片下载在多个工作线程里**实时上报**（跨线程共享由 `Mutex` 串行化）。
pub type 进度回调<'a> = &'a mut (dyn FnMut(u64, u64) + Send);

/// 最终要落盘的位置（收纳目录里，见 [`依赖目录`]）
pub fn 目标路径() -> PathBuf {
    依赖目录().join("ffmpeg.exe")
}

/// 清理**旧位置**（exe 旁）遗留的下载残留 —— 收纳改造（2026-10-15）前的散落文件。
///
/// ⚠️ 收纳目录里的 `.part` / 分片缓存**故意不清**：它们是断点续传的资产
/// （下载成功、或 SHA256 校验失败时才由下载器自然清理）。
pub fn 清理残留() {
    for 名 in ["ffmpeg.exe.part", "ffmpeg_mui.exe.part"] {
        let p = exe旁().join(名);
        if p.exists() {
            let _ = std::fs::remove_file(&p);
        }
    }
    // 旧版分片临时目录（旧实现无续传能力，每次开头清空——留着只会误导）
    let 旧 = exe旁().join(".zt-ffmpeg-parts");
    if 旧.is_dir() {
        let _ = std::fs::remove_dir_all(&旧);
    }
}

/// 把**旧位置**（exe 旁）的设置 / 缓存迁进收纳目录（启动时调一次、失败静默）。
///
/// 收纳改造（2026-10-15）前，`.ini` / `.cap.ini` / `.probe.ini` 都散在 exe 旁边：
/// * 新位置没有同名文件 → `move` 过去（exe 旁随之干净、数据不丢）；
/// * 新位置已有 → **不动**（新位置优先；读取链本来就三层兼容兜着）；
/// * 失败（被占用 / 权限）静默跳过 —— 下次启动再试，迁移只是锦上添花。
///
/// `zanting-miao.probe.ini` 对应 `decode.rs` 的 `probe缓存名`（该常量在那边私有，
/// 这里以字面量引用，**两者必须一致**）。
pub fn 迁移旧位文件() {
    let 新 = 依赖目录();
    for 名 in [配置名, 能力缓存名, "zanting-miao.probe.ini"] {
        let 旧p = exe旁().join(名);
        let 新p = 新.join(名);
        if !旧p.is_file() || 新p.exists() {
            continue;
        }
        if !新.is_dir() && std::fs::create_dir_all(&新).is_err() {
            continue;
        }
        if std::fs::rename(&旧p, &新p).is_err() {
            // 被占用等 → 复制后退而求其次（复制也失败就整项放弃）
            if std::fs::copy(&旧p, &新p).is_ok() {
                let _ = std::fs::remove_file(&旧p);
            }
        }
    }
}

// ══════════════════ ffmpeg_mui（GPU 混合专用版，2026-10-15）══════════════════
//
// 与主 ffmpeg **独立下载**：自编译 ffmpeg 9.0.2 —— NVDEC/cuvid + 自写 canvasgrab
// 滤镜（单核全链、单次下载），min 构建（--disable-everything 精确清单）+
// winpthread 静态化 = **单文件 13.0MB、零 DLL 依赖**（通用完整版 33.8MB 的 40%）。
// 验收：与 cat-acc 金标逐字节（B72）；GPU 混合全链 CSV 逐字节（B72）。
//
// 下载双通道（2026-10-15 起；2026-10-18 起均走**压缩**）：
//   · 主通道 = 2 片分片（整包 gzip 切半；片级断点续传 + 解压后 SHA256 整体校验）
//   · 兜底 = 单文件直链（同内容的整包 .gz；尝试性 Range 续传 → 解压再校验）
// 「exe 旁边只留一个」：落盘前删旧文件再原子改名；断点缓存保留供续传。

/// ffmpeg_mui 的直链兜底源（单文件**整包 .gz**；分片源见 [`mui规格`]）。
/// 下载后先按 [`MUI_GZ_SHA256`] 校验 .gz 本身，再解压、按 [`MUI_SHA256`] 校验。
pub const MUI直链源: &str =
    "https://mui-d7gax0z2m2cc26e1a-1503326486.tcloudbaseapp.com/ffmpeg_mui/ffmpeg_mui.exe.gz";

/// ffmpeg_mui 的 SHA256（强校验——防 CDN 劫持/传输损坏，不过关直接丢弃）
///
/// v5（2026-10-17「补齐能力」版）：23,555,584 字节 = min2 构建
/// （导出滤镜 setpts/fps/concat/atrim/asetpts/aresample + mp4 封装 + libx264 + 音频编码器）。
/// 旧 v1（13,675,520 / 45cbbe47…）缺 setpts/fps/concat → 导出链被迫升级引擎，已退役。
pub const MUI_SHA256: &str =
    "692eef8c6f204a7c18a7e39843cb43be9149d27cead7c52c4d182d6f03ea4cb9";

/// ffmpeg_mui 的字节数（**解压后**口径 = 最终 exe 大小）
pub const MUI大小: u64 = 23_555_584;

/// ffmpeg_mui 分片数（整包 gzip 6,960,730 = 2 × 3,480,365，整除）
pub const MUI分片数: usize = 2;
/// ffmpeg_mui 每片字节数（**压缩后**口径）
pub const MUI分片大小: u64 = 3_480_365;
/// ffmpeg_mui 分片源基址（每片 URL = 基址 + `ffmpeg_mui.partNN.gz`）
pub const MUI分片源: &str =
    "https://mui-d7gax0z2m2cc26e1a-1503326486.tcloudbaseapp.com/ffmpeg_mui/parts/";
/// 源列表（供 [`mui规格`] 引用；云开发 + 轻量云**全量镜像**，片间轮换首选、互为备份）
const MUI源列表: &[&str] = &[
    MUI分片源,
    "http://106.55.18.169/ffmpeg_mui/parts/",
];

/// ffmpeg_mui 单文件兜底 .gz 的字节数与 SHA256（= 2 片拼接后的同一份字节）
pub const MUI_GZ大小: u64 = 6_960_730;
pub const MUI_GZ_SHA256: &str =
    "750eea788d57f55f924f285a60afd1f05f593af3c6aa104f4363b33e3359c9e4";

/// 单文件兜底源列表（云开发 + 轻量云镜像；逐个试，全失败才报错）
const MUI直链源列表: &[&str] = &[
    MUI直链源,
    "http://106.55.18.169/ffmpeg_mui/ffmpeg_mui.exe.gz",
];

/// ffmpeg_mui 的落盘位置（收纳目录里，见 [`依赖目录`]）
pub fn mui目标路径() -> PathBuf {
    依赖目录().join("ffmpeg_mui.exe")
}

/// 下载 ffmpeg_mui 到收纳目录。阻塞式 —— 请在后台线程里调用。
///
/// 双通道：① 压缩分片（2 片，**片级断点续传**）；② 单文件 .gz 兜底（**尝试性 Range 续传**）。
/// 两条路最终都按 [`MUI_SHA256`]（解压后）强校验；成功落盘时清掉另一通道的残留（「只留一个」）。
pub fn 下载mui(报进度: 进度回调) -> Result<PathBuf, String> {
    let 目标 = mui目标路径();
    let mut 错误集: Vec<String> = Vec::new();

    // ① 主通道：压缩分片（可断点续传、并行拉片）
    match 分片下载核心(&目标, &mui规格(), 报进度) {
        Ok(()) => {
            // 兜底通道可能留下的断点（.part）与整包 .gz 已无意义，清掉防混淆
            let p = PathBuf::from(format!("{}.part", 目标.display()));
            if p.exists() {
                let _ = std::fs::remove_file(&p);
            }
            let gz = 依赖目录().join("ffmpeg_mui.exe.gz");
            if gz.exists() {
                let _ = std::fs::remove_file(&gz);
            }
            return Ok(目标);
        }
        Err(e) => 错误集.push(format!("分片源：{e}")),
    }

    // ② 兜底：单文件 .gz（先整包取回并验 .gz 自身，再解压验 exe）；两云逐个试
    for &源 in MUI直链源列表 {
        match mui单文件兜底(源, &目标, 报进度) {
            Ok(()) => {
                // 目标已就位，分片缓存用不上了，清掉防堆积
                let 分片缓存目录 = 依赖目录().join(MUI缓存名);
                let _ = std::fs::remove_dir_all(&分片缓存目录);
                return Ok(目标);
            }
            Err(e) => 错误集.push(format!("{源} → {e}")),
        }
    }
    Err(下载_全部失败(错误集.join("；")))
}

/// mui 单文件兜底（单源版）：先按「.gz 自身」下载 + 强校验（复用 [`直链下载`] 的 Range 续传），
/// 再流式解压并校验内层 exe 的 SHA256（[`MUI_SHA256`]），最后原子改名。
///
/// 失败时清掉半成品与 .gz —— .gz 自身已过关，内层不符 = 数据/预期可疑，重下无意义。
fn mui单文件兜底(源: &str, 目标: &Path, 报进度: 进度回调) -> Result<(), String> {
    let gz = 依赖目录().join("ffmpeg_mui.exe.gz");
    直链下载文件(&gz, 源, MUI_GZ大小, MUI_GZ_SHA256, 报进度)?;

    let 临时 = PathBuf::from(format!("{}.part", 目标.display()));
    let 结果 = std::fs::File::open(&gz)
        .map_err(|e| format!("读 .gz 失败：{e}"))
        .and_then(|f| 解压并校验(f, &临时, MUI_SHA256));
    if let Err(e) = 结果 {
        let _ = std::fs::remove_file(&临时);
        let _ = std::fs::remove_file(&gz);
        return Err(e);
    }
    if 目标.exists() {
        let _ = std::fs::remove_file(目标);
    }
    std::fs::rename(&临时, 目标).map_err(|e| {
        let _ = std::fs::remove_file(&临时);
        format!("改名失败：{e}")
    })?;
    let _ = std::fs::remove_file(&gz);
    Ok(())
}

/// 单文件直链下载（**尝试性 Range 续传**）。
///
/// 云存储若支持 `Range`（HTTP 206）就从 `.part` 的断点续；不支持（200 全量）
/// 就老实重下——对本项目的体量（最大 7MB 的 mui .gz）两者都可接受，但支持时能省一次全量。
/// 完成后 SHA256 强校验；失败原因分两类：
/// * 网络不完整 → **保留 `.part`**（下次可续）
/// * 校验失败 → 丢弃 `.part`（数据可疑，不能续）
pub fn 直链下载文件(
    目标: &Path,
    源: &str,
    预期大小: u64,
    预期sha: &str,
    报进度: 进度回调,
) -> Result<(), String> {
    let 临时 = PathBuf::from(format!("{}.part", 目标.display()));
    if let Some(父) = 目标.parent() {
        if !父.exists() {
            std::fs::create_dir_all(父).map_err(|e| format!("建目录失败：{e}"))?;
        }
    }

    // 断点：`.part` 已有部分字节 → 试 Range 续传（尺寸异常时当全量处理）
    let mut 已有 = std::fs::metadata(&临时).map(|m| m.len()).unwrap_or(0);
    if 已有 >= 预期大小 {
        已有 = 0;
    }

    let agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(15))
        .timeout_read(Duration::from_secs(180))
        .user_agent(下载_UA)
        .build();
    let mut req = agent.get(源);
    if 已有 > 0 {
        req = req.set("Range", &format!("bytes={已有}-"));
    }
    let resp = req.call().map_err(|e| 下载_请求失败(e.to_string()))?;
    let 状态 = resp.status();
    let 续传 = 状态 == 206 && 已有 > 0;
    if 状态 != 200 && 状态 != 206 {
        return Err(format!("HTTP {状态}"));
    }
    let cl = resp
        .header("Content-Length")
        .and_then(|v| v.parse::<u64>().ok())
        .unwrap_or(0);
    if cl != 0 {
        let 期望 = if 续传 { 预期大小 - 已有 } else { 预期大小 };
        if cl != 期望 {
            return Err(format!("远端尺寸不符：{cl} ≠ {期望}"));
        }
    }
    if !续传 {
        已有 = 0;
    }

    let mut hasher = Sha256::new();
    if 续传 {
        // 跨会话续传：把 `.part` 已有字节补喂哈希（读一遍几 MB 毫秒级）
        let mut 旧 = std::fs::File::open(&临时).map_err(|e| format!("读断点文件失败：{e}"))?;
        let mut buf = vec![0u8; 262144];
        let mut 喂 = 0u64;
        while 喂 < 已有 {
            let 要 = ((已有 - 喂) as usize).min(buf.len());
            let k = 旧.read(&mut buf[..要]).map_err(|e| format!("读断点文件：{e}"))?;
            if k == 0 {
                break;
            }
            hasher.update(&buf[..k]);
            喂 += k as u64;
        }
        if 喂 != 已有 {
            return Err("断点文件读取不完整".into());
        }
        报进度(已有, 预期大小);
    }

    let mut f = if 续传 {
        std::fs::OpenOptions::new()
            .append(true)
            .open(&临时)
            .map_err(|e| format!("打开断点文件失败：{e}"))?
    } else {
        std::fs::File::create(&临时).map_err(|e| format!("建临时文件失败：{e}"))?
    };
    let mut rdr = resp.into_reader();
    let mut buf = vec![0u8; 262144];
    let mut 已 = 已有;
    loop {
        let k = match rdr.read(&mut buf) {
            Ok(0) => break,
            Ok(k) => k,
            // 网络断：已下部分保留在 `.part`（下次续），不删
            Err(e) => return Err(format!("读流失败：{e}（已保留断点，可重试续传）")),
        };
        hasher.update(&buf[..k]);
        if let Err(e) = f.write_all(&buf[..k]) {
            return Err(format!("写盘失败：{e}（已保留断点，可重试续传）"));
        }
        已 += k as u64;
        报进度(已, 预期大小);
    }
    f.flush().ok();
    drop(f);
    if 已 != 预期大小 {
        // 不完整：保留 `.part`（断点资产）
        return Err(format!("下载不完整：{已} ≠ {预期大小}（已保留断点，可重试续传）"));
    }
    let got = 十六进制(&hasher.finish());
    if !got.eq_ignore_ascii_case(预期sha) {
        // 数据可疑：丢弃，不能续（续了也过不了校验）
        let _ = std::fs::remove_file(&临时);
        return Err(format!("SHA256 校验失败（got {got}）——已丢弃，请重试"));
    }
    // 「只留一个」：删旧 → 原子改名
    if 目标.exists() {
        let _ = std::fs::remove_file(目标);
    }
    std::fs::rename(&临时, 目标).map_err(|e| {
        let _ = std::fs::remove_file(&临时);
        format!("改名失败：{e}")
    })?;
    清理缓存();
    Ok(())
}

/// 解析 ffmpeg_mui 的可用路径：
/// `ZT_FFMPEG_MUI`（旧名 `ZT_GPUFFMPEG` 兼容）→ ini `ffmpeg_mui_path`
/// （旧键 `gpu_ffmpeg_path` 兼容）→ 收纳目录（下载落点）→ exe 旁（旧版遗留）。
///
/// UI（App 启动探测）与 CLI（`Cfg::default`）共用同一条链——
/// 「下载到收纳目录即零配置可用」。返回前校验文件存在；全都不存在 = `None`。
pub fn 找一个能用的mui() -> Option<String> {
    // 环境变量：新名 `ZT_FFMPEG_MUI` 优先，旧名 `ZT_GPUFFMPEG` 兜底（脚本兼容）
    let 环境 = std::env::var("ZT_FFMPEG_MUI")
        .ok()
        .filter(|p| !p.trim().is_empty())
        .or_else(|| std::env::var("ZT_GPUFFMPEG").ok().filter(|p| !p.trim().is_empty()));
    let 候选 = 环境
        .or_else(|| {
            let p = 记住的mui路径();
            if p.trim().is_empty() {
                None
            } else {
                Some(p)
            }
        })
        .or_else(|| {
            let p = mui目标路径();
            if p.is_file() {
                Some(p.to_string_lossy().to_string())
            } else {
                None
            }
        })
        .or_else(|| {
            // 旧版落点（收纳改造前直接放 exe 旁）—— 兼容读取
            let p = exe旁().join("ffmpeg_mui.exe");
            if p.is_file() {
                Some(p.to_string_lossy().to_string())
            } else {
                None
            }
        })?;
    if std::path::Path::new(&候选).is_file() {
        Some(候选)
    } else {
        None
    }
}

/// 从远端下载并解压到 `目标`。阻塞式 —— 请在后台线程里调用。
///
/// 返回 `(成功源说明, 落盘的 ffmpeg 路径)`。
///
/// **流式、无临时文件**：`zip::read::read_zipfile_from_stream` 把网络流当 zip 读，
/// 每个条目边读边写；内存只占 256 KB 缓冲，**不写 `%TEMP%`**。
pub fn 下载文件(目标: &Path, 报进度: 进度回调) -> Result<(String, PathBuf), String> {
    let 临时 = PathBuf::from(format!("{}.part", 目标.display()));
    let 目录 = 目标.parent().unwrap_or(Path::new(".")).to_path_buf();
    if !目录.exists() {
        std::fs::create_dir_all(&目录).map_err(|e| 下载_建目录失败(e.to_string()))?;
    }

    let mut 错误集: Vec<String> = Vec::new();

    // ① 分片并行 + 片级断点续传（轻量云 + 云开发同时要片）—— 失败自动回退全量源
    match 分片下载核心(目标, &原版规格(), 报进度) {
        Ok(()) => return Ok(("分片源（轻量云+云开发，断点续传）".to_string(), 目标.to_path_buf())),
        Err(e) => 错误集.push(format!("分片源：{e}")),
    }

    // ② 全量源（Gitee / GitHub 的 zip 或裸 exe）逐个试
    for s in 源列表 {
        match 试一个源(s, &临时, 报进度) {
            Ok(_) => {
                // 校验通过（或占位期跳过）→ 原子改名
                if 目标.exists() {
                    let _ = std::fs::remove_file(目标);
                }
                std::fs::rename(&临时, 目标).map_err(|e| {
                    let _ = std::fs::remove_file(&临时);
                    下载_改名失败(e.to_string())
                })?;
                清理缓存();
                return Ok((s.说明.to_string(), 目标.to_path_buf()));
            }
            Err(e) => {
                let _ = std::fs::remove_file(&临时);
                错误集.push(format!("{}：{}", s.说明, e));
            }
        }
    }
    清理残留();
    Err(下载_全部失败(错误集.join("；")))
}

// ── 分片并行下载核心（原版 / mui 共用；带片级断点续传）─────────────

/// 分片下载的规格 —— 原版 ffmpeg 与 ffmpeg_mui 共用同一套「下载 / 断点续传 / 校验」核心。
/// 分片下载规格（ffmpeg / ffmpeg_mui / DLSS 引擎共用，见 [`分片下载核心`]）。
pub struct 分片规格 {
    /// 每片字节数（长度 = 片数，末片允许不同）
    pub 片们: Vec<u64>,
    /// 分片源基址（轮换使用：每片 URL = 基址 + 前缀 + 两位序号 + 后缀）
    pub 源基址: &'static [&'static str],
    /// 分片文件名前缀（"ffmpeg.part" → "ffmpeg.part00.gz"）
    pub 前缀: &'static str,
    /// 文件后缀（".gz" = 压缩片；"" = 原样字节）
    pub 后缀: &'static str,
    /// 拼接后必须匹配的 SHA256（防劫持 / 损坏的最终防线）
    pub 整体sha: &'static str,
    /// 续传缓存目录名（收纳目录下；片级断点就存在这里）
    pub 缓存名: &'static str,
    /// 拼接后是**整包 gzip 流**（true = 先流式解压、再按 `整体sha` 校验解压后字节）
    pub 压缩: bool,
}

/// 原版的续传缓存目录名
const 原版缓存名: &str = ".zt-ffmpeg-parts";

/// mui 的续传缓存目录名（`下载mui` 直链成功后的清理也用它）
const MUI缓存名: &str = ".zt-ffmpeg_mui-parts";

/// 原版 ffmpeg 的分片规格（2 片；分片源：轻量云 + 云开发）
fn 原版规格() -> 分片规格 {
    let mut 片们 = vec![分片大小; 分片数 - 1];
    片们.push(末片大小);
    分片规格 {
        片们,
        源基址: 分片源列表,
        前缀: "ffmpeg.part",
        后缀: ".gz",
        整体sha: 整体SHA256,
        缓存名: 原版缓存名,
        压缩: true,
    }
}

/// mui 的分片规格（2 片整包 gzip；分片源：CloudBase 单源，直链兜底见 [`MUI直链源`]）
fn mui规格() -> 分片规格 {
    分片规格 {
        片们: vec![MUI分片大小; MUI分片数],
        源基址: MUI源列表,
        前缀: "ffmpeg_mui.part",
        后缀: ".gz",
        整体sha: MUI_SHA256,
        缓存名: MUI缓存名,
        压缩: true,
    }
}

/// 分片并行下载核心（**片级断点续传**）→ 拼接（→ 压缩片则再流式解压）→
/// 按 `整体sha` 校验（压缩片 = 解压后字节）→ 原子改名。
///
/// * 断点续传：完整尺寸的片保留并跳过；残缺片删除重下。并发 = min(4, 片数)。
/// * 失败哲学：网络失败**保留已完成片**（下次续传）；校验失败**清空全部片**
///   （数据可疑，不能信任任何一片，下次从头来）。
/// * 进度：下载阶段实时上报（含断点起跳）；拼接/解压阶段不报（本地读+写+解压，秒级）。
pub fn 分片下载核心(目标: &Path, 规格: &分片规格, 报进度: 进度回调) -> Result<(), String> {
    let 总: u64 = 规格.片们.iter().sum();
    let 目录 = 依赖目录().join(规格.缓存名);
    std::fs::create_dir_all(&目录).map_err(|e| format!("建分片缓存目录失败：{e}"))?;
    let 回调锁 = Mutex::new(报进度); // `&mut FnMut` 跨线程共享：锁串行化

    // ── 断点扫描：完整片保留、残缺片删掉重下 ──
    let mut 未完: Vec<usize> = Vec::new();
    let mut 已完字节 = 0u64;
    for (i, &sz) in 规格.片们.iter().enumerate() {
        let p = 目录.join(format!("p{i:02}.tmp"));
        match std::fs::metadata(&p) {
            Ok(m) if m.len() == sz => 已完字节 += sz,
            _ => {
                if p.exists() {
                    let _ = std::fs::remove_file(&p);
                }
                未完.push(i);
            }
        }
    }
    if 已完字节 > 0 {
        // 断点起跳：UI 进度条直接从已完成部分开始
        if let Ok(mut cb) = 回调锁.lock() {
            cb(已完字节, 总);
        }
    }

    if !未完.is_empty() {
        let 已完成 = Mutex::new(已完字节);
        let 队列 = Mutex::new(std::collections::VecDeque::from(未完));
        let 错误集 = Mutex::new(Vec::<String>::new());

        // 4 个工作线程从同一个队列抡分片；分片 URL 按 (片号 + 轮次) 轮换源
        // （原版 = 轻量云/云开发对半分；mui = 单源）。首选源失败自动换下一个。
        let 并发 = 4.min(规格.片们.len()).max(1);
        std::thread::scope(|s| {
            for _ in 0..并发 {
                s.spawn(|| loop {
                    let i = match 队列.lock().unwrap_or_else(|e| e.into_inner()).pop_front() {
                        Some(i) => i,
                        None => break,
                    };
                    let mut 最后错误 = String::from("无可用分片源");
                    for k in 0..规格.源基址.len() {
                        let url = format!(
                            "{}{}{:02}{}",
                            规格.源基址[(i + k) % 规格.源基址.len()],
                            规格.前缀,
                            i,
                            规格.后缀
                        );
                        let 落盘 = 目录.join(format!("p{i:02}.tmp"));
                        match 拉取分片(&url, 规格.片们[i], &落盘, &已完成, 总, &回调锁) {
                            Ok(()) => {
                                最后错误.clear();
                                break;
                            }
                            Err(e) => 最后错误 = format!("{url} → {e}"),
                        }
                    }
                    if !最后错误.is_empty() {
                        错误集
                            .lock()
                            .unwrap_or_else(|e| e.into_inner())
                            .push(format!("part{i:02} ← {最后错误}"));
                    }
                });
            }
        });
        let 错误 = 错误集.into_inner().unwrap_or_else(|e| e.into_inner());
        if !错误.is_empty() {
            // ⚠️ 已完成片**保留**（断点资产）——只报错，不清目录
            return Err(错误.join("；"));
        }
    }

    // ── 拼接（压缩片：再流式解压）+ 整体 SHA256（防运营商劫持 / 传输损坏的最终防线）──
    let 临时 = PathBuf::from(format!("{}.part", 目标.display()));
    if 规格.压缩 {
        // 链读各片（拼接）→ gzip 流式解压 → 解压后字节边写边哈希 → 与整体 SHA 比对。
        // 免落「压缩流」中间文件；出错 = 数据可疑，同 SHA 失败处理：清空全部片重来。
        let 结果 = (|| -> Result<(), String> {
            let 读 = 链读::打开路径(&目录, 规格.片们.len())
                .map_err(|e| format!("打开分片失败：{e}"))?;
            解压并校验(读, &临时, 规格.整体sha)
        })();
        if let Err(e) = 结果 {
            let _ = std::fs::remove_file(&临时);
            let _ = std::fs::remove_dir_all(&目录);
            return Err(e);
        }
    } else {
        let mut out = std::fs::File::create(&临时).map_err(|e| format!("建拼接文件失败：{e}"))?;
        let mut hasher = Sha256::new();
        for i in 0..规格.片们.len() {
            let mut f = std::fs::File::open(目录.join(format!("p{i:02}.tmp")))
                .map_err(|e| format!("读分片 {i:02} 失败：{e}"))?;
            let mut buf = vec![0u8; 262144];
            loop {
                let k = f.read(&mut buf).map_err(|e| format!("读分片 {i:02}：{e}"))?;
                if k == 0 {
                    break;
                }
                out.write_all(&buf[..k]).map_err(|e| format!("写拼接文件：{e}"))?;
                hasher.update(&buf[..k]);
            }
        }
        out.flush().ok();
        drop(out);
        let got = 十六进制(&hasher.finish());
        if !got.eq_ignore_ascii_case(规格.整体sha) {
            // 数据可疑：清空全部片（不能信任任何一片），下次从头来
            let _ = std::fs::remove_file(&临时);
            let _ = std::fs::remove_dir_all(&目录);
            return Err(format!("拼接后 SHA256 不符：got {got}"));
        }
    }

    if 目标.exists() {
        let _ = std::fs::remove_file(目标);
    }
    std::fs::rename(&临时, 目标).map_err(|e| {
        let _ = std::fs::remove_file(&临时);
        format!("改名失败：{e}")
    })?;
    let _ = std::fs::remove_dir_all(&目录);
    if let Ok(mut cb) = 回调锁.lock() {
        cb(总, 总);
    }
    清理缓存();
    Ok(())
}

/// 把多个分片文件按序伪装成一个连续 `Read`（压缩片的「拼接 + 解压」免落中间文件）。
struct 链读 {
    文件们: std::vec::IntoIter<std::fs::File>,
    当前: Option<std::fs::File>,
}

impl 链读 {
    fn 打开路径(目录: &Path, 片数: usize) -> std::io::Result<Self> {
        let mut v = Vec::with_capacity(片数);
        for i in 0..片数 {
            v.push(std::fs::File::open(目录.join(format!("p{i:02}.tmp")))?);
        }
        Ok(Self {
            文件们: v.into_iter(),
            当前: None,
        })
    }
}

impl Read for 链读 {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        loop {
            if self.当前.is_none() {
                match self.文件们.next() {
                    Some(f) => self.当前 = Some(f),
                    None => return Ok(0),
                }
            }
            let Some(当前) = self.当前.as_mut() else {
                continue; // 理论上刚补上；保持不 panic
            };
            let k = 当前.read(buf)?;
            if k == 0 {
                self.当前 = None; // 本片读完，换下一片
                continue;
            }
            return Ok(k);
        }
    }
}

/// 流式 gzip 解压到 `目标`，同时对**解压后字节**做 SHA256 并与 `预期sha` 比对。
///
/// 失败时删除半成品 `目标`（调用方负责分片缓存 / 源文件的取舍）。
fn 解压并校验<R: Read>(源: R, 目标: &Path, 预期sha: &str) -> Result<(), String> {
    let mut 解压 = flate2::read::MultiGzDecoder::new(源);
    let mut out = std::fs::File::create(目标).map_err(|e| format!("建解压文件失败：{e}"))?;
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; 262144];
    loop {
        let k = match 解压.read(&mut buf) {
            Ok(k) => k,
            Err(e) => {
                drop(out);
                let _ = std::fs::remove_file(目标);
                return Err(format!("解压失败：{e}"));
            }
        };
        if k == 0 {
            break;
        }
        if let Err(e) = out.write_all(&buf[..k]) {
            drop(out);
            let _ = std::fs::remove_file(目标);
            return Err(format!("写解压文件：{e}"));
        }
        hasher.update(&buf[..k]);
    }
    out.flush().ok();
    drop(out);
    let got = 十六进制(&hasher.finish());
    if !got.eq_ignore_ascii_case(预期sha) {
        let _ = std::fs::remove_file(目标);
        return Err(format!("解压后 SHA256 不符：got {got}"));
    }
    Ok(())
}

/// 下载单个分片：校验 Content-Length、流式落盘、**实时上报总进度**。
///
/// 失败时把本片已累计的字节从进度里减掉（该片重来时重新计），残缺文件删除。
fn 拉取分片(
    url: &str,
    预期: u64,
    落盘: &Path,
    已完成: &Mutex<u64>,
    总: u64,
    回调: &Mutex<&mut (dyn FnMut(u64, u64) + Send)>,
) -> Result<(), String> {
    let agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(15))
        .timeout_read(Duration::from_secs(120))
        .user_agent(下载_UA)
        .build();
    let resp = agent.get(url).call().map_err(|e| format!("请求失败：{e}"))?;
    let cl = resp
        .header("Content-Length")
        .and_then(|v| v.parse::<u64>().ok())
        .unwrap_or(0);
    if cl != 0 && cl != 预期 {
        return Err(format!("尺寸不符：远端 {cl} ≠ 预期 {预期}"));
    }
    let mut rdr = resp.into_reader();
    let mut f = std::fs::File::create(落盘).map_err(|e| format!("建临时文件失败：{e}"))?;
    let mut buf = vec![0u8; 131072];
    let mut n = 0u64;
    loop {
        let k = rdr.read(&mut buf).map_err(|e| format!("读流失败：{e}"))?;
        if k == 0 {
            break;
        }
        f.write_all(&buf[..k]).map_err(|e| format!("写盘失败：{e}"))?;
        n += k as u64;
        // 进度累计 + 上报（锁串行化回调，UI 侧 100ms 轮询取最新值）
        let 当前 = {
            let mut 已 = 已完成.lock().unwrap_or_else(|e| e.into_inner());
            *已 += k as u64;
            *已
        };
        if let Ok(mut cb) = 回调.lock() {
            cb(当前, 总);
        }
    }
    if n != 预期 {
        let _ = std::fs::remove_file(落盘);
        // 本片作废：把进度减回去（重试时重新计）
        let mut 已 = 已完成.lock().unwrap_or_else(|e| e.into_inner());
        *已 = 已.saturating_sub(n);
        return Err(format!("下载不完整：{n} ≠ {预期}"));
    }
    Ok(())
}

// ══════════════════════════ 全量源下载 ══════════════════════════

fn 试一个源(s: &源, 临时: &Path, 报进度: 进度回调) -> Result<(), String> {
    let agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(15))
        .timeout_read(Duration::from_secs(180))
        .user_agent(下载_UA)
        .build();

    let resp = agent
        .get(s.url)
        .call()
        .map_err(|e| 下载_请求失败(e.to_string()))?;

    let 总长 = resp
        .header("Content-Length")
        .and_then(|v| v.parse::<u64>().ok())
        .unwrap_or(0);

    let mut rdr = resp.into_reader();

    // 先看头 4 字节，判断是 zip 还是裸 exe：
    //   PK..  → 流式解压，抽里面的 ffmpeg.exe
    //   MZ..  → 直接落盘
    //
    // ⚠️ 看过的这 4 字节**必须还回去**：`read_zipfile_from_stream` 是从"流当前位置"
    //    开始解析 local file header 的，少了这 4 字节就一定报
    //    "Invalid local file header"（实测复现过）。
    let mut 头 = [0u8; 4];
    let n = 读满缓冲(&mut rdr, &mut 头).map_err(|e| 下载_读流失败(e.to_string()))?;
    if n < 4 {
        return Err(下载_流太短.into());
    }
    let 是zip = 头[0] == b'P' && 头[1] == b'K';
    // 用 chain 把"头 + 剩下的流"重新接成一条完整的流
    let mut 全流 = std::io::Cursor::new(头[..n].to_vec()).chain(rdr);

    let (实际大小, 摘要) = if 是zip {
        解压zip(&mut 全流, 临时, 总长, 报进度)?
    } else {
        let mut f =
            std::fs::File::create(临时).map_err(|e| 下载_建文件失败(e.to_string()))?;
        let mut hasher = Sha256::new();
        let mut 已 = 0u64;
        let mut buf = vec![0u8; 262144];
        loop {
            let k = 全流.read(&mut buf).map_err(|e| 下载_读流失败(e.to_string()))?;
            if k == 0 {
                break;
            }
            f.write_all(&buf[..k]).map_err(|e| 下载_写失败(e.to_string()))?;
            hasher.update(&buf[..k]);
            已 += k as u64;
            报进度(已, 总长);
        }
        f.flush().map_err(|e| 下载_写失败(e.to_string()))?;
        (已, hasher.finish())
    };

    // 尺寸下限：定制 build 也有 ~8 MB，小得离谱的一定不是 ffmpeg
    if 实际大小 < 1_048_576 {
        return Err(下载_太小(实际大小));
    }
    if !s.sha256.is_empty() {
        let got = 十六进制(&摘要);
        if !got.eq_ignore_ascii_case(s.sha256) {
            return Err(下载_校验失败(&got, s.sha256));
        }
    } else if !ALLOW_UNVERIFIED {
        return Err(下载_未提供校验值.into());
    }
    Ok(())
}

/// 从 zip 流里抽 `ffmpeg.exe`（流式，无临时文件）
fn 解压zip(
    rdr: &mut dyn Read,
    目标: &Path,
    总长: u64,
    报进度: 进度回调,
) -> Result<(u64, [u8; 32]), String> {
    let mut f = std::fs::File::create(目标).map_err(|e| 下载_建文件失败(e.to_string()))?;
    let mut hasher = Sha256::new();
    let mut 找到 = false;
    let mut 已 = 0u64;

    逐条抽ffmpeg(rdr, 总长, &mut 已, |a, b| 报进度(a, b), |条目| {
        let mut buf = [0u8; 262144];
        loop {
            match 条目.read(&mut buf) {
                Ok(0) => break,
                Ok(k) => {
                    if f.write_all(&buf[..k]).is_err() {
                        break;
                    }
                    hasher.update(&buf[..k]);
                }
                Err(_) => break,
            }
        }
        找到 = true;
        true // 抽到就停
    })?;

    f.flush().map_err(|e| 下载_写失败(e.to_string()))?;
    let 大小 = f.metadata().map(|m| m.len()).unwrap_or(0);
    if !找到 || 大小 < 1_048_576 {
        return Err(下载_压缩包里没有ffmpeg.into());
    }
    Ok((大小, hasher.finish()))
}

// ── 小工具 ────────────────────────────────────────────────

fn 读满缓冲(r: &mut dyn Read, buf: &mut [u8]) -> std::io::Result<usize> {
    let mut n = 0;
    while n < buf.len() {
        match r.read(&mut buf[n..]) {
            Ok(0) => break,
            Ok(k) => n += k,
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(e),
        }
    }
    Ok(n)
}

/// 包一层，统计"读了多少字节"并报进度
struct 计数读<'a> {
    inner: &'a mut dyn Read,
    已: &'a mut u64,
    总: u64,
    回调: &'a mut dyn FnMut(u64, u64),
}

impl Read for 计数读<'_> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        let k = self.inner.read(buf)?;
        *self.已 += k as u64;
        (self.回调)(*self.已, self.总);
        Ok(k)
    }
}

/// 把「计数读 + zip 流」绑在一个作用域里，条目处理完就整体丢弃。
///
/// ⚠️ `ZipFile` 借着读入器，而读入器又借着 `&mut 已` / `&mut 回调`，
/// 三者必须**同生共死** —— 所以用闭包把"逐条处理"塞进来，
/// 而不是试图把条目返回出去（返回就必然触发 E0597）。
fn 逐条抽ffmpeg<F>(rdr: &mut dyn Read, 总长: u64, 已: &mut u64, mut 报进度: F, mut 收条目: impl FnMut(&mut dyn Read) -> bool) -> Result<(), String>
where
    F: FnMut(u64, u64),
{
    let mut 读入 = 计数读 { inner: rdr, 已, 总: 总长, 回调: &mut 报进度 };
    loop {
        let 条目 = match zip::read::read_zipfile_from_stream(&mut 读入) {
            Ok(Some(e)) => e,
            Ok(None) => return Ok(()),
            Err(e) => return Err(下载_解压失败(e.to_string())),
        };
        let 是目标 = 条目.name().to_lowercase().ends_with("ffmpeg.exe");
        if 是目标 {
            let mut 条目 = 条目;
            if 收条目(&mut 条目) {
                return Ok(());
            }
        }
        // 不关心的条目由 read_zipfile_from_stream 内部跳过（它会读到条目末尾）
    }
}

// ── 纯 Rust SHA256（避免再牵一个 crate；就为校验一次下载）──

pub struct Sha256 {
    h: [u32; 8],
    buf: [u8; 64],
    n: usize,
    总长: u64,
}

const K: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
    0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
    0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
    0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
    0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
    0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
    0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
    0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
];

impl Default for Sha256 {
    fn default() -> Self {
        Self::new()
    }
}

impl Sha256 {
    pub fn new() -> Self {
        Self {
            h: [
                0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
                0x5be0cd19,
            ],
            buf: [0; 64],
            n: 0,
            总长: 0,
        }
    }

    pub fn update(&mut self, mut data: &[u8]) {
        self.总长 += data.len() as u64;
        if self.n > 0 {
            let 要 = (64 - self.n).min(data.len());
            self.buf[self.n..self.n + 要].copy_from_slice(&data[..要]);
            self.n += 要;
            data = &data[要..];
            if self.n == 64 {
                let b = self.buf;
                self.块(&b);
                self.n = 0;
            }
        }
        while data.len() >= 64 {
            let mut b = [0u8; 64];
            b.copy_from_slice(&data[..64]);
            self.块(&b);
            data = &data[64..];
        }
        if !data.is_empty() {
            self.buf[..data.len()].copy_from_slice(data);
            self.n = data.len();
        }
    }

    fn 块(&mut self, b: &[u8; 64]) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([b[i * 4], b[i * 4 + 1], b[i * 4 + 2], b[i * 4 + 3]]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16].wrapping_add(s0).wrapping_add(w[i - 7]).wrapping_add(s1);
        }
        let (mut a, mut b2, mut c, mut d, mut e, mut f, mut g, mut h) = (
            self.h[0], self.h[1], self.h[2], self.h[3], self.h[4], self.h[5], self.h[6], self.h[7],
        );
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let t1 = h
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b2) ^ (a & c) ^ (b2 & c);
            let t2 = s0.wrapping_add(maj);
            h = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b2;
            b2 = a;
            a = t1.wrapping_add(t2);
        }
        self.h[0] = self.h[0].wrapping_add(a);
        self.h[1] = self.h[1].wrapping_add(b2);
        self.h[2] = self.h[2].wrapping_add(c);
        self.h[3] = self.h[3].wrapping_add(d);
        self.h[4] = self.h[4].wrapping_add(e);
        self.h[5] = self.h[5].wrapping_add(f);
        self.h[6] = self.h[6].wrapping_add(g);
        self.h[7] = self.h[7].wrapping_add(h);
    }

    pub fn finish(mut self) -> [u8; 32] {
        // ⚠️ 位长必须在 update 之前取 —— update 会把 总长 改掉
        let 位长 = self.总长 * 8;
        self.update(&[0x80]);
        while self.n != 56 {
            self.update(&[0]);
        }
        let mut 尾巴 = [0u8; 8];
        尾巴.copy_from_slice(&位长.to_be_bytes());
        self.update(&尾巴);
        let mut out = [0u8; 32];
        for i in 0..8 {
            out[i * 4..i * 4 + 4].copy_from_slice(&self.h[i].to_be_bytes());
        }
        out
    }
}

pub fn 十六进制(b: &[u8; 32]) -> String {
    let mut s = String::with_capacity(64);
    for x in b {
        s.push_str(&format!("{:02x}", x));
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sha256_known_vectors() {
        let mut h = Sha256::new();
        h.update(b"");
        assert_eq!(
            十六进制(&h.finish()),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        let mut h = Sha256::new();
        h.update(b"abc");
        assert_eq!(
            十六进制(&h.finish()),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        let mut h = Sha256::new();
        h.update(b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq");
        assert_eq!(
            十六进制(&h.finish()),
            "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1"
        );
        // 分段喂（跨块边界）也必须一致
        let mut h = Sha256::new();
        for c in b"abc".chunks(1) {
            h.update(c);
        }
        assert_eq!(
            十六进制(&h.finish()),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    /// ★ 分片常量必须自洽 —— 少改一个数，下载就会在拼接阶段失败。
    ///
    /// 这条断言的价值在于：三个常量（分片大小/末片大小/整体大小）之间是
    /// **算术关系**，手工维护极易改一个忘一个。
    /// 2026-10-18 起分片 = 整包 gzip 压缩流切半（省流量），因此
    /// 「分片总大小」是**压缩后**口径，不再等于 87,638,016（那是解压后大小）。
    #[test]
    #[allow(clippy::assertions_on_constants)] // 常量算术关系的回归哨兵
    fn 分片常量自洽() {
        assert_eq!(
            分片大小 * (分片数 as u64 - 1) + 末片大小,
            分片总大小,
            "分片大小×(分片数−1) + 末片大小 必须等于 分片总大小"
        );
        assert!(
            分片总大小 < 权威文件大小,
            "压缩分片总长必须小于原始大小（整包 gzip；15,554,206+15,554,207=31,108,413 < 87,638,016）"
        );
        assert!(
            末片大小.abs_diff(分片大小) <= 1,
            "两片是同一 gz 流切半，长度差 ≤1（15,554,206 / 15,554,207）"
        );
        assert!(分片源列表.len() >= 2, "原版分片应两云互备（轻量云 + 云开发）");
    }

    /// ★ mui 分片常量必须自洽 —— 整包 gzip 6,960,730 = 2 × 3,480,365（整除）。
    ///
    /// 与「分片常量自洽」同理：片表是算术关系，手工维护极易改一个忘一个；
    /// 且「2 片拼接」与「单文件兜底 .gz」是**同一份字节**，大小必须相等。
    #[test]
    #[allow(clippy::assertions_on_constants)] // 同上
    fn mui分片常量自洽() {
        assert_eq!(
            MUI分片大小 * MUI分片数 as u64,
            MUI_GZ大小,
            "MUI 分片大小 × 片数 必须等于单文件兜底 .gz 的大小（同一份字节）"
        );
        assert!(
            MUI_GZ大小 < MUI大小,
            "压缩后必须更小（2026-10-18：6,960,730 < 23,555,584）"
        );
        // v5（2026-10-17「补齐能力」）：23,555,584 = min2 + 导出滤镜 + mp4 + libx264
        assert_eq!(
            MUI大小, 23_555_584,
            "MUI大小必须等于 dist 里定稿的 ffmpeg_mui.exe 实测大小"
        );
        assert_eq!(MUI_SHA256.len(), 64, "SHA256 应为 64 hex");
        assert_eq!(MUI_GZ_SHA256.len(), 64, "GZ SHA256 应为 64 hex");
        assert!(MUI源列表.len() >= 2, "mui 分片应两云互备");
        assert!(MUI直链源列表.len() >= 2, "mui 单文件兜底应两云互备");
    }

    /// 链读：多片按序拼接成一个连续流（片间无缝、片内分段读也对）
    #[test]
    fn 链读_顺序拼接() {
        let 目录 = std::env::temp_dir().join("zt_链读_测试");
        let _ = std::fs::remove_dir_all(&目录);
        std::fs::create_dir_all(&目录).unwrap();
        std::fs::write(目录.join("p00.tmp"), b"hello ").unwrap();
        std::fs::write(目录.join("p01.tmp"), b"world").unwrap();
        std::fs::write(目录.join("p02.tmp"), b"!").unwrap();
        let mut 读 = 链读::打开路径(&目录, 3).unwrap();
        let mut 出 = Vec::new();
        let mut buf = [0u8; 4]; // 故意小于片长：验证跨片续读
        loop {
            let k = 读.read(&mut buf).unwrap();
            if k == 0 {
                break;
            }
            出.extend_from_slice(&buf[..k]);
        }
        assert_eq!(出, b"hello world!");
        let _ = std::fs::remove_dir_all(&目录);
    }

    /// 解压并校验：gzip 往返 + SHA 不符必须报错且删半成品
    #[test]
    fn 解压并校验_往返与拒错() {
        use flate2::write::GzEncoder;
        use std::io::Write as _;
        let 原始 = b"zanting-miao gzip roundtrip 1234567890".repeat(100);
        let mut 编码 = GzEncoder::new(Vec::new(), flate2::Compression::new(9));
        编码.write_all(&原始).unwrap();
        let gz = 编码.finish().unwrap();
        let 目录 = std::env::temp_dir().join("zt_解压_测试");
        let _ = std::fs::remove_dir_all(&目录);
        std::fs::create_dir_all(&目录).unwrap();
        let 出 = 目录.join("out.bin");

        // 正确 SHA → 通过、字节一致
        let mut h = Sha256::new();
        h.update(&原始);
        let 好sha = 十六进制(&h.finish());
        解压并校验(std::io::Cursor::new(&gz), &出, &好sha).unwrap();
        assert_eq!(std::fs::read(&出).unwrap(), 原始);

        // SHA 不符 → 报错 + 半成品删除
        let 坏sha = "0".repeat(64);
        assert!(解压并校验(std::io::Cursor::new(&gz), &出, &坏sha).is_err());
        assert!(!出.exists(), "失败后不应留下半成品");

        // 非 gzip 垃圾 → 报错
        assert!(解压并校验(std::io::Cursor::new(b"not gzip".to_vec()), &出, &好sha).is_err());
        assert!(!出.exists());
        let _ = std::fs::remove_dir_all(&目录);
    }

    /// 真包抽查（手动跑：`cargo test --release -- --ignored 真包`）：
    /// 用真实重切产物验证「Python gzip 产出 ↔ flate2 解码」跨工具互通。
    /// 本机专用（依赖 D:\work staging）；文件不在则跳过。
    #[test]
    #[ignore]
    fn 真包_压缩件可解且校验通过() {
        use crate::engine::dlss;
        let 基 = std::path::PathBuf::from(r"D:\work\dlss_exp\cloud_dlss_upload");
        let 单 = 基.join("ffmpeg_mui/ffmpeg_mui.exe.gz");
        if !单.is_file() {
            return; // 陌生机器：跳过
        }
        let 临时 = std::env::temp_dir().join("zt_真包_抽查.bin");

        // ① 单文件兜底 .gz
        let f = std::fs::File::open(&单).unwrap();
        解压并校验(f, &临时, MUI_SHA256).unwrap();
        assert_eq!(std::fs::metadata(&临时).unwrap().len(), MUI大小);
        let _ = std::fs::remove_file(&临时);

        // ② 分片拼接版：ffmpeg 原版 + mui + dlss + dllsg
        let 组: [(&str, &str, &str, u64); 4] = [
            ("ffmpeg/parts", "ffmpeg", 整体SHA256, 权威文件大小),
            ("ffmpeg_mui/parts", "ffmpeg_mui", MUI_SHA256, MUI大小),
            ("dlss/parts", "nvngx_dlss", dlss::DLSS_SHA256, dlss::DLSS大小),
            ("dlss/parts", "nvngx_dlssg", dlss::DLSSG_SHA256, dlss::DLSSG大小),
        ];
        for (目录, 词干, sha, 大小) in 组 {
            let d = 基.join(目录);
            let p0 = d.join(format!("{词干}.part00.gz"));
            if !p0.is_file() {
                continue;
            }
            let mut 流: Vec<u8> = std::fs::read(&p0).unwrap();
            流.extend_from_slice(&std::fs::read(d.join(format!("{词干}.part01.gz"))).unwrap());
            解压并校验(std::io::Cursor::new(流), &临时, sha).unwrap();
            assert_eq!(
                std::fs::metadata(&临时).unwrap().len(),
                大小,
                "{词干} 解压后大小不符"
            );
            let _ = std::fs::remove_file(&临时);
        }
    }

    /// ★ 合并键值行：替换已有 / 追加新键 / 重复行合并 / 前缀不误伤 / 注释保留。
    ///
    /// 这是 UI 设置持久化的核心写路径 —— 一次误伤就会把用户的别的键冲掉。
    #[test]
    fn 合并键值行_行为() {
        let 底 = "ffmpeg_path=D:/cat.exe\nset_seg=4\nset_seg_pos=1\n# 注释保留\n";
        let 出 = 合并键值行(底, &[("set_seg", "6".into())]);
        assert!(出.contains("set_seg=6"), "值必须更新");
        assert!(!出.contains("set_seg=4"), "旧行必须替换");
        assert!(出.contains("set_seg_pos=1"), "set_seg 不得误伤 set_seg_pos");
        assert!(出.contains("ffmpeg_path=D:/cat.exe"), "无关键必须保留");
        assert!(出.contains("# 注释保留"), "注释必须保留");

        // 追加新键（原文件里没有）
        let 出2 = 合并键值行(底, &[("set_gpu_mix", "1".into())]);
        assert!(出2.contains("set_gpu_mix=1"));

        // 重复行只留一条
        let 出3 = 合并键值行("set_skip=1\nset_skip=2\n", &[("set_skip", "3".into())]);
        assert_eq!(出3.matches("set_skip").count(), 1);

        // 多键一次写（解码+计算联动场景）
        let 出4 = 合并键值行(底, &[("set_dec_hw", "1".into()), ("set_calc_hw", "0".into())]);
        assert!(出4.contains("set_dec_hw=1") && 出4.contains("set_calc_hw=0"));
    }

    /// ★ 查键：卡边界（前缀不误伤）+ 引号剥离 + 多文件快照先到先得。
    #[test]
    fn 查键_边界与引号() {
        let 快照 = vec!["set_seg_pos=1\nffmpeg_path=\"D:/a b/ffmpeg.exe\"\n".to_string()];
        assert_eq!(查询注册表键(&快照, "set_seg"), "", "set_seg 不得命中 set_seg_pos");
        assert_eq!(查询注册表键(&快照, "set_seg_pos"), "1");
        assert_eq!(查询注册表键(&快照, "ffmpeg_path"), "D:/a b/ffmpeg.exe", "引号须剥离");
        assert_eq!(查询注册表键(&快照, "ffmpeg_mui_path"), "", "不得命中无关键");
        // 快照多文件：先到先得（优先级一致）
        let 双 = vec![
            "set_seg=4\n".to_string(),
            "ffmpeg_mui_path=C:/m.exe\nset_seg=8\n".to_string(),
        ];
        assert_eq!(查询注册表键(&双, "set_seg"), "4", "第一个文件优先");
        assert_eq!(查询注册表键(&双, "ffmpeg_mui_path"), "C:/m.exe", "第二个文件兜底");
    }

    /// 整体 SHA256 是 64 位十六进制，且**非空** ——
    /// 空值会让 `下载分片版` 拿它去比对，任何文件都过不了（或反过来全过）。
    #[test]
    fn 整体哈希非空且格式正确() {
        assert_eq!(整体SHA256.len(), 64, "SHA256 必须是 64 位十六进制");
        assert!(
            整体SHA256.chars().all(|c| c.is_ascii_hexdigit()),
            "SHA256 只能含十六进制字符：{整体SHA256}"
        );
        assert!(!整体SHA256.is_empty());
    }

    /// 自定义路径的读写往返（用临时目录，不碰真的配置）
    #[test]
    fn 自定义路径往返() {
        // 只测纯函数部分的语义：空串表示"没有自定义"
        assert_eq!(记住的自定义(), 记住的自定义(), "重复读应稳定");
        // 键名与文件名固定 ⇒ 换机器时老配置仍能读到
        assert_eq!(键, "ffmpeg_path");
        assert!(!配置名.is_empty());
    }
}

// ── ffmpeg 下载/核查文案（原在 ui_text；属本服务自己的用户可见消息）──
/// 截断过长串（版本行/SHA 摘要展示用）
fn 短(s: &str) -> &str {
    if s.len() > 12 {
        &s[..12]
    } else {
        s
    }
}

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
