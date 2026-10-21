//! 信息采集（2026-10-20）。
//!
//! # 是什么
//!
//! **首次启动**问一次「要不要把设备信息发给我们」，用户的选择写进
//! `依赖/信息采集.ini`（独立文件，删掉就会重新问）。同意的话附带可选邮箱，
//! 内容用**喵加密**处理后再交给上传（开发云）。
//!
//! # 现在的进度
//!
//! * ✅ 前端：询问窗口（原生 + Acrylic）、ini 读写、喵加密、拼装待上传内容组装
//! * ⏳ 后端：`上报采集信息()` 目前只把密文落到日志 / 返回文本 ——
//!   等开发云的接口定了再接（`上报采集信息()` 里那一处 `TODO`）。
//!
//! # 喵加密
//!
//! **不是真加密**，只是"别让包里的明文直接被人读"的轻量混淆：
//! 每个字节 `+密钥` → `循环左移 3` → `^ 密钥>>1` → `^ 0x5A`，
//! 最后用**四进制编码**成只由 `喵 / M / u / i` 组成的字符串。
//!
//! 密钥流 = 固定种子 + 位置扰动，所以开发端能用 [`喵解密`] 原样解回来。

use crate::log_codes as 码;
use std::path::PathBuf;

/// `依赖/信息采集.ini`
pub fn 读取采集配置路径() -> PathBuf {
    crate::engine::ffmpeg_setup::依赖目录().join("信息采集.ini")
}

/// 用户的选择。
#[derive(Clone, Default)]
pub struct 采集设置 {
    /// 0 = 还没问过；1 = 同意；2 = 拒绝
    pub 同意: u8,
    pub 邮箱: String,
    /// 已经成功上报过（避免重复上传）
    pub 已上传: bool,
}

/// ini 不存在 = 还没问过 → 要弹窗。
pub fn 检查是否需要询问() -> bool {
    !读取采集配置路径().exists()
}

/// 读（文件不在 / 读坏了都返回默认值）。
pub fn 读取采集设置() -> 采集设置 {
    let 配置路径 = 读取采集配置路径();
    let Ok(t) = std::fs::read_to_string(&配置路径) else {
        码::记日志(
            码::采集配置读取失败,
            format!("{} 读不出来，按默认值（未询问）处理", 配置路径.display()),
        );
        return 采集设置::default();
    };
    let mut 设 = 采集设置::default();
    for 行 in t.lines() {
        let 行 = 行.trim();
        if 行.is_empty() || 行.starts_with(';') || 行.starts_with("//") {
            continue;
        }
        let Some((k, v)) = 行.split_once('=') else {
            continue;
        };
        let v = v.trim();
        match k.trim() {
            "同意" => 设.同意 = v.parse().unwrap_or(0),
            "邮箱" => 设.邮箱 = v.to_string(),
            "已上传" => 设.已上传 = v == "1" || v.eq_ignore_ascii_case("true"),
            _ => {}
        }
    }
    设
}

/// 写（原子替换，失败只返回错误，不 panic）。
pub fn 写入采集设置(设: &采集设置) -> std::io::Result<()> {
    let 文 = format!(
        "; 暂停喵 · 信息采集（删掉这个ini下次启动会重新询问）\n\
         ; 同意：0 未选择 / 1 同意 / 2 拒绝\n\
         同意 = {}\n\
         邮箱 = {}\n\
         已上传 = {}\n",
        设.同意,
        设.邮箱,
        if 设.已上传 { 1 } else { 0 }
    );
    let 路 = 读取采集配置路径();
    let 临 = 路.with_extension("ini.tmp");
    std::fs::write(&临, 文)?;
    std::fs::rename(&临, &路)?;
    码::记日志(
        码::采集配置写入,
        format!(
            "{} · 同意={} · 邮箱={} · 已上传={}",
            路.display(),
            设.同意,
            if 设.邮箱.trim().is_empty() { "未填" } else { "已填" },
            设.已上传 as u8,
        ),
    );
    Ok(())
}

/// 组装"要上传的内容"（明文，交给 [`喵加密`] 之前的样子）。
pub fn 拼装待上传内容(邮箱: &str) -> String {
    let 设 = crate::device::采集设备信息();
    let 行 = crate::device::拼装设备信息行(设);
    format!(
        "版本={}\n时间={}\n邮箱={}\n设备={}\n",
        env!("CARGO_PKG_VERSION"),
        {
            let (yy, mm, dd, hh, mi, ss) = crate::log::时间::读取本地时间();
            format!("{yy:04}-{mm:02}-{dd:02} {hh:02}:{mi:02}:{ss:02}")
        },
        邮箱.trim(),
        行
    )
}

/// 读取上报地址：`ZT_COLLECT_URL` 覆盖；默认指向开发云（云函数 HTTP 触发）。
///
/// 没配地址 / 请求失败都**只返回错误**，绝不阻塞启动（调用方记一条 Warn 就完事）。
pub fn 读取上报地址() -> String {
    std::env::var("ZT_COLLECT_URL").unwrap_or_else(|_| {
        "https://mui-d7gax0z2m2cc26e1a-1503326486.ap-shanghai.app.tcloudbase.com/collect".to_string()
    })
}

/// 「上报」—— 把喵加密后的内容 POST 给开发云。
///
/// 约定：`application/x-www-form-urlencoded`，字段
/// * `blob` = [`喵加密`] 的结果
/// * `v`    = 程序版本（方便服务端分桶）
pub fn 上报采集信息(邮箱: &str) -> Result<String, String> {
    let 起 = std::time::Instant::now();
    let 明文 = 拼装待上传内容(邮箱);
    let 密 = 喵加密(明文.as_bytes());
    码::记日志(
        码::采集加密,
        format!("明文 {} 字节 → 密文 {} 字符（不落明文）", 明文.len(), 密.chars().count()),
    );
    let 体 = format!("v={}&blob={}", 读取程序版本(), 编码URL参数(&密));
    let 址 = 读取上报地址();
    码::记日志(
        码::采集请求,
        format!(
            "POST {址} · 请求体 {} 字符 · 连接超时 8s / 总超时 20s",
            体.chars().count()
        ),
    );

    let agent = ureq::AgentBuilder::new()
        .timeout_connect(std::time::Duration::from_secs(8))
        .timeout(std::time::Duration::from_secs(20))
        .build();

    let 回 = agent
        .post(&址)
        .set("Content-Type", "application/x-www-form-urlencoded")
        .set("User-Agent", concat!("ZantingMiao/", env!("CARGO_PKG_VERSION")))
        .send_string(&体)
        .map_err(|e| format!("POST {址}：{e}"))?;

    let 状态码 = 回.status();
    let 文 = 回
        .into_string()
        .map_err(|e| format!("读响应：{e}"))?
        .trim()
        .to_string();
    码::记日志(
        码::采集响应,
        format!(
            "HTTP {状态码} · 响应 {} 字节 · 耗时 {} ms",
            文.len(),
            起.elapsed().as_millis()
        ),
    );
    Ok(format!(
        "{} 字符 → {} 回复：{}",
        密.chars().count(),
        址,
        if 文.is_empty() { "(空)" } else { &文 }
    ))
}

/// 程序版本（`0.3.0`）。
pub fn 读取程序版本() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

/// 最小 URL 编码：字母数字 `-_.~` 原样，其余 `%XX`（按 UTF-8 字节）。
///
/// 喵密文里有中文，**必须编码**，否则 form body 会被服务端按别的编码解出乱码。
pub fn 编码URL参数(s: &str) -> String {
    let mut 出 = String::with_capacity(s.len() * 3);
    for b in s.as_bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                出.push(*b as char)
            }
            _ => 出.push_str(&format!("%{b:02X}")),
        }
    }
    出
}

// ══════════════════════ 喵加密 ══════════════════════

/// 密钥流：固定种子 + 位置扰动（开发端 `喵解密` 用同一份）。
fn 密钥字节(i: usize) -> u8 {
    let x = (i as u32)
        .wrapping_mul(2_654_435_761)
        .wrapping_add(0x9E37_79B9);
    (x >> 13) as u8
}

/// 喵加密：见模块头注。
pub fn 喵加密(明文: &[u8]) -> String {
    let 密: Vec<u8> = 明文
        .iter()
        .enumerate()
        .map(|(i, &b)| {
            let k = 密钥字节(i);
            b.wrapping_add(k).rotate_left(3) ^ (k >> 1) ^ 0x5A
        })
        .collect();
    喵字编码(&密)
}

/// 喵解密（开发端 / 自测用）。
pub fn 喵解密(密文: &str) -> Vec<u8> {
    let 密 = 喵字解码(密文);
    密.iter()
        .enumerate()
        .map(|(i, &c)| {
            let k = 密钥字节(i);
            (c ^ 0x5A ^ (k >> 1)).rotate_right(3).wrapping_sub(k)
        })
        .collect()
}

/// 喵字母表：**只有这四个字符**（4 个符号 = 2 bit，一个字节正好 4 个字符）。
pub const 喵表: [char; 4] = ['喵', 'M', 'u', 'i'];

/// 字节 → 喵字（每个字节固定 4 个字符，高位在前）。
pub fn 喵字编码(数据: &[u8]) -> String {
    let mut s = String::with_capacity(数据.len() * 4);
    for &b in 数据 {
        for 移 in [6u8, 4, 2, 0] {
            s.push(喵表[((b >> 移) & 0b11) as usize]);
        }
    }
    s
}

/// 喵字 → 字节（不认识的字符按 `喵` 处理，绝不 panic）。
pub fn 喵字解码(文本: &str) -> Vec<u8> {
    fn 值(c: char) -> u8 {
        match c {
            'M' => 1,
            'u' => 2,
            'i' => 3,
            _ => 0, // 「喵」和任何杂字符
        }
    }
    let 值列: Vec<u8> = 文本.chars().map(值).collect();
    let mut 出 = Vec::with_capacity(值列.len() / 4);
    for c in 值列.chunks(4) {
        let mut b = 0u8;
        for (i, &v) in c.iter().enumerate() {
            b |= v << (6 - i * 2);
        }
        出.push(b);
    }
    出
}

/// 旧的 base64（**已不用**，留着给别的场景备查）。
#[allow(dead_code)]
const B64: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

#[allow(dead_code)]
fn b64(v: &[u8]) -> String {
    let mut s = String::with_capacity((v.len() + 2) / 3 * 4);
    for c in v.chunks(3) {
        let b1 = *c.get(1).unwrap_or(&0);
        let b2 = *c.get(2).unwrap_or(&0);
        let n = ((c[0] as u32) << 16) | ((b1 as u32) << 8) | b2 as u32;
        s.push(B64[(n >> 18) as usize & 63] as char);
        s.push(B64[(n >> 12) as usize & 63] as char);
        s.push(if c.len() > 1 {
            B64[(n >> 6) as usize & 63] as char
        } else {
            '='
        });
        s.push(if c.len() > 2 {
            B64[n as usize & 63] as char
        } else {
            '='
        });
    }
    s
}

#[allow(dead_code)]
fn b64解(s: &str) -> Vec<u8> {
    let 值 = |b: u8| -> u8 {
        match b {
            b'A'..=b'Z' => b - b'A',
            b'a'..=b'z' => b - b'a' + 26,
            b'0'..=b'9' => b - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => 0,
        }
    };
    let 字: Vec<u8> = s.bytes().filter(|b| *b != b'=').collect();
    let mut 出 = Vec::with_capacity(字.len() / 4 * 3);
    for c in 字.chunks(4) {
        if c.len() < 2 {
            break;
        }
        let n = ((值(c[0]) as u32) << 18)
            | ((值(c[1]) as u32) << 12)
            | ((c.get(2).map(|b| 值(*b)).unwrap_or(0) as u32) << 6)
            | c.get(3).map(|b| 值(*b)).unwrap_or(0) as u32;
        出.push((n >> 16) as u8);
        if c.len() > 2 {
            出.push((n >> 8) as u8);
        }
        if c.len() > 3 {
            出.push(n as u8);
        }
    }
    出
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 喵加密_往返() {
        for 原 in [
            "".to_string(),
            "abc".to_string(),
            "暂停喵 · 设备信息".to_string(),
            "x".repeat(200),
        ] {
            let 密 = 喵加密(原.as_bytes());
            assert_eq!(喵解密(&密), 原.as_bytes(), "原文 {原:?} 往返失败");
        }
    }

    #[test]
    fn 喵加密_不是明文() {
        let 密 = 喵加密("邮箱=someone@example.com".as_bytes());
        assert!(!密.contains("someone"), "加密后不该出现明文片段");
        assert!(!密.contains('@'), "不该残留明文标点");
    }

    /// 给后端互通验证用：把固定明文的密文写到 `target/collect_cipher.txt`，
    /// 再用 `node -e` 读它解密比对。
    #[test]
    fn 喵加密_给后端验证() {
        let 原 = "暂停喵 test 123 · email=a@b.c";
        let 密 = 喵加密(原.as_bytes());
        let _ = std::fs::write("collect_cipher.txt", format!("{原}\n{密}"));
        println!("{原} | {} 字符", 密.chars().count());
    }

    /// 肉眼看一下输出长什么样：`cargo test 喵加密_示例 -- --nocapture`
    #[test]
    fn 喵加密_示例() {
        let 密 = 喵加密("版本=0.3.0 设备=i9-14900HX + RTX 4060".as_bytes());
        println!("喵加密示例（{} 字符）：{密}", 密.chars().count());
    }

    #[test]
    fn 喵字_往返() {
        for n in 0..9usize {
            let v: Vec<u8> = (0..n as u8).map(|x| x.wrapping_mul(37)).collect();
            assert_eq!(喵字解码(&喵字编码(&v)), v, "长度 {n}");
        }
    }

    #[test]
    fn 喵字_只含四字符() {
        let 密 = 喵加密("邮箱=someone@example.com".as_bytes());
        for c in 密.chars() {
            assert!(
                c == '喵' || c == 'M' || c == 'u' || c == 'i',
                "出现非法字符 {c:?}"
            );
        }
        assert_eq!(密.chars().count() % 4, 0, "应当是 4 的整数倍");
    }
}
