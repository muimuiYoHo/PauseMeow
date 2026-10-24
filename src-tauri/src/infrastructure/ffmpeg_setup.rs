//! ffmpeg 准备喵 探测 下载 校验都在这

#![allow(non_snake_case, non_upper_case_globals)]

use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Mutex;
use std::time::Duration;

use crate::infrastructure::paths::{依赖目录, exe旁};

pub struct 源 {
    pub 说明: &'static str,
    pub url: &'static str,
    pub sha256: &'static str,
}

pub const 源列表: &[源] = &[
    源 {
        说明: "cat-ffmpeg（Gitee 私有仓，需登录态）",
        url: "https://gitee.com/muimuiYoHo/cat-ffmpeg/raw/main/ffmpeg.exe",

        sha256: "",
    },
    源 {
        说明: "cat-ffmpeg（GitHub Releases，当前无发布）",
        url: "https://github.com/muimuiYoHo/cat-ffmpeg/releases/latest/download/ffmpeg.exe",
        sha256: "",
    },
];

pub const ALLOW_UNVERIFIED: bool = true;

pub const 分片数: usize = 2;

pub const 分片大小: u64 = 15_554_206;

pub const 末片大小: u64 = 15_554_207;

#[allow(dead_code)]
#[cfg_attr(not(test), allow(dead_code))]
pub const 分片总大小: u64 = 分片大小 * (分片数 as u64 - 1) + 末片大小;

pub const 整体SHA256: &str =
    "2ce797a0f88d7f067180338fb227f7b1928ea727bd9a4d7a1d022f7c52af71a3";

#[allow(dead_code)]
#[cfg_attr(not(test), allow(dead_code))]
pub const 权威文件大小: u64 = 87_638_016;

pub const 分片源列表: &[&str] = &[

    "http://106.55.18.169/ffmpeg-parts/",

    "https://mui-d7gax0z2m2cc26e1a-1503326486.tcloudbaseapp.com/ffmpeg/parts/",
];

#[derive(Clone, Debug)]
pub struct 能力 {

    pub 版本行: String,

    #[allow(dead_code)]
    pub 主版本: u32,

    pub 有滤镜: bool,
    pub 有灰度: bool,
    pub 有h264: bool,
}

impl 能力 {
    pub fn 判断是否可用(&self) -> bool {
        self.有滤镜 && self.有灰度 && self.有h264
    }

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

    let mut s = String::from_utf8_lossy(&out.stdout).into_owned();
    s.push_str(&String::from_utf8_lossy(&out.stderr));
    Some(s)
}

fn 核查能力(exe: &str) -> Option<能力> {
    let ver = 运行命令(exe, &["-hide_banner", "-version"])?;
    if ver.trim().is_empty() {
        return None;
    }
    let 版本行 = ver.lines().next().unwrap_or("").trim().to_string();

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

static 缓存: Mutex<Vec<(String, Option<能力>)>> = Mutex::new(Vec::new());

const 能力缓存名: &str = "pause-meow.cap.ini";

pub fn 收集旁路文件候选(名: &str) -> Vec<PathBuf> {
    let mut v = vec![依赖目录().join(名), exe旁().join(名)];
    v.extend(备用配置路径().map(|p| p.with_file_name(名)));
    v
}

fn 能力缓存路径们() -> Vec<PathBuf> {
    收集旁路文件候选(能力缓存名)
}

fn 计算指纹(exe: &str) -> Option<(u64, u64)> {
    let m = std::fs::metadata(exe).ok()?;
    let t = m.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?;
    Some((m.len(), t.as_secs()))
}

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

pub fn 核查缓存(exe: &str) -> Option<能力> {
    {
        let g = 缓存.lock().unwrap_or_else(|e| e.into_inner());
        for (p, a) in g.iter() {
            if p == exe {
                return a.clone();
            }
        }
    }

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

    if g.len() > 16 {
        g.clear();
    }
    g.push((exe.to_string(), r.clone()));
    r
}

pub fn 清理缓存() {
    缓存.lock().unwrap_or_else(|e| e.into_inner()).clear();
}

pub fn 收集候选(explicit: &str) -> Vec<String> {
    let mut v: Vec<String> = Vec::new();
    let mut 加 = |p: String| {
        if !p.is_empty() && !v.contains(&p) {
            v.push(p);
        }
    };

    if !explicit.is_empty() {
        加(explicit.to_string());
    }

    加(依赖目录().join("ffmpeg_mui.exe").to_string_lossy().into_owned());

    加(记住的自定义());
    if let Ok(p) = std::env::var("ZT_FFMPEG") {
        加(p);
    }

    加(依赖目录().join("ffmpeg.exe").to_string_lossy().into_owned());

    let dir = exe旁();
    加(dir.join("ffmpeg.exe").to_string_lossy().into_owned());
    加(dir.join("bin").join("ffmpeg.exe").to_string_lossy().into_owned());

    加("ffmpeg".to_string());

    if let Ok(p) = std::env::var("ZT_FFMPEG_EXTRA") {
        加(p);
    }
    v
}

const 键: &str = "ffmpeg_path";

const 键MUI: &str = "ffmpeg_mui_path";

const 键MUI旧: &str = "gpu_ffmpeg_path";

const 配置名: &str = "pause-meow.ini";

fn 配置候选们() -> Vec<PathBuf> {
    let mut v = vec![依赖目录().join(配置名), exe旁().join(配置名)];
    v.extend(备用配置路径());
    v
}

fn 配置写入目标们() -> Vec<PathBuf> {
    let mut v = vec![依赖目录().join(配置名)];
    v.extend(备用配置路径());
    v
}

fn 备用配置路径() -> Option<PathBuf> {
    std::env::var("APPDATA").ok().map(|p| PathBuf::from(p).join("PauseMeow").join(配置名))
}

pub fn 记住的自定义() -> String {
    读取键值(键)
}

pub fn 记住的mui路径() -> String {
    let 新 = 读取键值(键MUI);
    if !新.is_empty() {
        新
    } else {
        读取键值(键MUI旧)
    }
}

pub fn 配置快照() -> Vec<String> {
    配置候选们()
        .iter()
        .filter_map(|p| std::fs::read_to_string(p).ok())
        .collect()
}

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
                    continue '行;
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

fn 读取键值(键名: &str) -> String {
    查询注册表键(&配置快照(), 键名)
}

pub fn 记住路径(路径: &str) -> Result<(), String> {
    let 值 = 路径.trim().replace('"', "");
    写配置键们(&[(键, 值)]).map_err(|e| 下载_写失败(e))
}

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

pub type 进度回调<'a> = &'a mut (dyn FnMut(u64, u64) + Send);

pub fn 目标路径() -> PathBuf {
    依赖目录().join("ffmpeg.exe")
}

pub fn 清理残留() {
    for 名 in ["ffmpeg.exe.part", "ffmpeg_mui.exe.part"] {
        let p = exe旁().join(名);
        if p.exists() {
            let _ = std::fs::remove_file(&p);
        }
    }

    let 旧 = exe旁().join(".zt-ffmpeg-parts");
    if 旧.is_dir() {
        let _ = std::fs::remove_dir_all(&旧);
    }
}

pub fn 迁移旧位文件() {
    let 新 = 依赖目录();
    for 名 in [配置名, 能力缓存名, "pause-meow.probe.ini"] {
        let 旧p = exe旁().join(名);
        let 新p = 新.join(名);
        if !旧p.is_file() || 新p.exists() {
            continue;
        }
        if !新.is_dir() && std::fs::create_dir_all(&新).is_err() {
            continue;
        }
        if std::fs::rename(&旧p, &新p).is_err() {

            if std::fs::copy(&旧p, &新p).is_ok() {
                let _ = std::fs::remove_file(&旧p);
            }
        }
    }
}

pub const MUI直链源: &str =
    "https://mui-d7gax0z2m2cc26e1a-1503326486.tcloudbaseapp.com/ffmpeg_mui/ffmpeg_mui.exe.gz";

pub const MUI_SHA256: &str =
    "692eef8c6f204a7c18a7e39843cb43be9149d27cead7c52c4d182d6f03ea4cb9";

pub const MUI大小: u64 = 23_555_584;

pub const MUI分片数: usize = 2;

pub const MUI分片大小: u64 = 3_480_365;

pub const MUI分片源: &str =
    "https://mui-d7gax0z2m2cc26e1a-1503326486.tcloudbaseapp.com/ffmpeg_mui/parts/";

const MUI源列表: &[&str] = &[
    MUI分片源,
    "http://106.55.18.169/ffmpeg_mui/parts/",
];

pub const MUI_GZ大小: u64 = 6_960_730;
pub const MUI_GZ_SHA256: &str =
    "750eea788d57f55f924f285a60afd1f05f593af3c6aa104f4363b33e3359c9e4";

const MUI直链源列表: &[&str] = &[
    MUI直链源,
    "http://106.55.18.169/ffmpeg_mui/ffmpeg_mui.exe.gz",
];

pub fn mui目标路径() -> PathBuf {
    依赖目录().join("ffmpeg_mui.exe")
}

pub fn 下载mui(报进度: 进度回调) -> Result<PathBuf, String> {
    let 目标 = mui目标路径();
    let mut 错误集: Vec<String> = Vec::new();

    match 分片下载核心(&目标, &mui规格(), 报进度) {
        Ok(()) => {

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

    for &源 in MUI直链源列表 {
        match mui单文件兜底(源, &目标, 报进度) {
            Ok(()) => {

                let 分片缓存目录 = 依赖目录().join(MUI缓存名);
                let _ = std::fs::remove_dir_all(&分片缓存目录);
                return Ok(目标);
            }
            Err(e) => 错误集.push(format!("{源} → {e}")),
        }
    }
    Err(下载_全部失败(错误集.join("；")))
}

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

        return Err(format!("下载不完整：{已} ≠ {预期大小}（已保留断点，可重试续传）"));
    }
    let got = 十六进制(&hasher.finish());
    if !got.eq_ignore_ascii_case(预期sha) {

        let _ = std::fs::remove_file(&临时);
        return Err(format!("SHA256 校验失败（got {got}）——已丢弃，请重试"));
    }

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

pub fn 找一个能用的mui() -> Option<String> {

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

pub fn 下载文件(目标: &Path, 报进度: 进度回调) -> Result<(String, PathBuf), String> {
    let 临时 = PathBuf::from(format!("{}.part", 目标.display()));
    let 目录 = 目标.parent().unwrap_or(Path::new(".")).to_path_buf();
    if !目录.exists() {
        std::fs::create_dir_all(&目录).map_err(|e| 下载_建目录失败(e.to_string()))?;
    }

    let mut 错误集: Vec<String> = Vec::new();

    match 分片下载核心(目标, &原版规格(), 报进度) {
        Ok(()) => return Ok(("分片源（轻量云+云开发，断点续传）".to_string(), 目标.to_path_buf())),
        Err(e) => 错误集.push(format!("分片源：{e}")),
    }

    for s in 源列表 {
        match 试一个源(s, &临时, 报进度) {
            Ok(_) => {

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

pub struct 分片规格 {

    pub 片们: Vec<u64>,

    pub 源基址: &'static [&'static str],

    pub 前缀: &'static str,

    pub 后缀: &'static str,

    pub 整体sha: &'static str,

    pub 缓存名: &'static str,

    pub 压缩: bool,
}

const 原版缓存名: &str = ".zt-ffmpeg-parts";

const MUI缓存名: &str = ".zt-ffmpeg_mui-parts";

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

pub fn 分片下载核心(目标: &Path, 规格: &分片规格, 报进度: 进度回调) -> Result<(), String> {
    let 总: u64 = 规格.片们.iter().sum();
    let 目录 = 依赖目录().join(规格.缓存名);
    std::fs::create_dir_all(&目录).map_err(|e| format!("建分片缓存目录失败：{e}"))?;
    let 回调锁 = Mutex::new(报进度);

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

        if let Ok(mut cb) = 回调锁.lock() {
            cb(已完字节, 总);
        }
    }

    if !未完.is_empty() {
        let 已完成 = Mutex::new(已完字节);
        let 队列 = Mutex::new(std::collections::VecDeque::from(未完));
        let 错误集 = Mutex::new(Vec::<String>::new());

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

            return Err(错误.join("；"));
        }
    }

    let 临时 = PathBuf::from(format!("{}.part", 目标.display()));
    if 规格.压缩 {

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
                continue;
            };
            let k = 当前.read(buf)?;
            if k == 0 {
                self.当前 = None;
                continue;
            }
            return Ok(k);
        }
    }
}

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

        let mut 已 = 已完成.lock().unwrap_or_else(|e| e.into_inner());
        *已 = 已.saturating_sub(n);
        return Err(format!("下载不完整：{n} ≠ {预期}"));
    }
    Ok(())
}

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

    let mut 头 = [0u8; 4];
    let n = 读满缓冲(&mut rdr, &mut 头).map_err(|e| 下载_读流失败(e.to_string()))?;
    if n < 4 {
        return Err(下载_流太短.into());
    }
    let 是zip = 头[0] == b'P' && 头[1] == b'K';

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
        true
    })?;

    f.flush().map_err(|e| 下载_写失败(e.to_string()))?;
    let 大小 = f.metadata().map(|m| m.len()).unwrap_or(0);
    if !找到 || 大小 < 1_048_576 {
        return Err(下载_压缩包里没有ffmpeg.into());
    }
    Ok((大小, hasher.finish()))
}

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

    }
}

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

        let mut h = Sha256::new();
        for c in b"abc".chunks(1) {
            h.update(c);
        }
        assert_eq!(
            十六进制(&h.finish()),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    #[allow(clippy::assertions_on_constants)]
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

    #[test]
    #[allow(clippy::assertions_on_constants)]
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

        assert_eq!(
            MUI大小, 23_555_584,
            "MUI大小必须等于 dist 里定稿的 ffmpeg_mui.exe 实测大小"
        );
        assert_eq!(MUI_SHA256.len(), 64, "SHA256 应为 64 hex");
        assert_eq!(MUI_GZ_SHA256.len(), 64, "GZ SHA256 应为 64 hex");
        assert!(MUI源列表.len() >= 2, "mui 分片应两云互备");
        assert!(MUI直链源列表.len() >= 2, "mui 单文件兜底应两云互备");
    }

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
        let mut buf = [0u8; 4];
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

    #[test]
    fn 解压并校验_往返与拒错() {
        use flate2::write::GzEncoder;
        use std::io::Write as _;
        let 原始 = b"pause-meow gzip roundtrip 1234567890".repeat(100);
        let mut 编码 = GzEncoder::new(Vec::new(), flate2::Compression::new(9));
        编码.write_all(&原始).unwrap();
        let gz = 编码.finish().unwrap();
        let 目录 = std::env::temp_dir().join("zt_解压_测试");
        let _ = std::fs::remove_dir_all(&目录);
        std::fs::create_dir_all(&目录).unwrap();
        let 出 = 目录.join("out.bin");

        let mut h = Sha256::new();
        h.update(&原始);
        let 好sha = 十六进制(&h.finish());
        解压并校验(std::io::Cursor::new(&gz), &出, &好sha).unwrap();
        assert_eq!(std::fs::read(&出).unwrap(), 原始);

        let 坏sha = "0".repeat(64);
        assert!(解压并校验(std::io::Cursor::new(&gz), &出, &坏sha).is_err());
        assert!(!出.exists(), "失败后不应留下半成品");

        assert!(解压并校验(std::io::Cursor::new(b"not gzip".to_vec()), &出, &好sha).is_err());
        assert!(!出.exists());
        let _ = std::fs::remove_dir_all(&目录);
    }

    #[test]
    #[ignore]
    fn 真包_压缩件可解且校验通过() {
        use crate::infrastructure::dlss;
        let 基 = std::path::PathBuf::from(r"D:\work\dlss_exp\cloud_dlss_upload");
        let 单 = 基.join("ffmpeg_mui/ffmpeg_mui.exe.gz");
        if !单.is_file() {
            return;
        }
        let 临时 = std::env::temp_dir().join("zt_真包_抽查.bin");

        let f = std::fs::File::open(&单).unwrap();
        解压并校验(f, &临时, MUI_SHA256).unwrap();
        assert_eq!(std::fs::metadata(&临时).unwrap().len(), MUI大小);
        let _ = std::fs::remove_file(&临时);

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

    #[test]
    fn 合并键值行_行为() {
        let 底 = "ffmpeg_path=D:/cat.exe\nset_seg=4\nset_seg_pos=1\n# 注释保留\n";
        let 出 = 合并键值行(底, &[("set_seg", "6".into())]);
        assert!(出.contains("set_seg=6"), "值必须更新");
        assert!(!出.contains("set_seg=4"), "旧行必须替换");
        assert!(出.contains("set_seg_pos=1"), "set_seg 不得误伤 set_seg_pos");
        assert!(出.contains("ffmpeg_path=D:/cat.exe"), "无关键必须保留");
        assert!(出.contains("# 注释保留"), "注释必须保留");

        let 出2 = 合并键值行(底, &[("set_gpu_mix", "1".into())]);
        assert!(出2.contains("set_gpu_mix=1"));

        let 出3 = 合并键值行("set_skip=1\nset_skip=2\n", &[("set_skip", "3".into())]);
        assert_eq!(出3.matches("set_skip").count(), 1);

        let 出4 = 合并键值行(底, &[("set_dec_hw", "1".into()), ("set_calc_hw", "0".into())]);
        assert!(出4.contains("set_dec_hw=1") && 出4.contains("set_calc_hw=0"));
    }

    #[test]
    fn 查键_边界与引号() {
        let 快照 = vec!["set_seg_pos=1\nffmpeg_path=\"D:/a b/ffmpeg.exe\"\n".to_string()];
        assert_eq!(查询注册表键(&快照, "set_seg"), "", "set_seg 不得命中 set_seg_pos");
        assert_eq!(查询注册表键(&快照, "set_seg_pos"), "1");
        assert_eq!(查询注册表键(&快照, "ffmpeg_path"), "D:/a b/ffmpeg.exe", "引号须剥离");
        assert_eq!(查询注册表键(&快照, "ffmpeg_mui_path"), "", "不得命中无关键");

        let 双 = vec![
            "set_seg=4\n".to_string(),
            "ffmpeg_mui_path=C:/m.exe\nset_seg=8\n".to_string(),
        ];
        assert_eq!(查询注册表键(&双, "set_seg"), "4", "第一个文件优先");
        assert_eq!(查询注册表键(&双, "ffmpeg_mui_path"), "C:/m.exe", "第二个文件兜底");
    }

    #[test]
    fn 整体哈希非空且格式正确() {
        assert_eq!(整体SHA256.len(), 64, "SHA256 必须是 64 位十六进制");
        assert!(
            整体SHA256.chars().all(|c| c.is_ascii_hexdigit()),
            "SHA256 只能含十六进制字符：{整体SHA256}"
        );
        assert!(!整体SHA256.is_empty());
    }

    #[test]
    fn 自定义路径往返() {

        assert_eq!(记住的自定义(), 记住的自定义(), "重复读应稳定");

        assert_eq!(键, "ffmpeg_path");
        assert!(!配置名.is_empty());
    }
}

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

pub const 下载_UA: &str = concat!("PauseMeow/", env!("CARGO_PKG_VERSION"), " (ffmpeg bootstrap)");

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
