//! 喵加密 / 喵字编码 / URL 编码 —— 纯函数，无副作用（单测主战场）。

/// 喵字母表：**只有这四个字符**（4 个符号 = 2 bit，一个字节正好 4 个字符）。
const 喵表: [char; 4] = ['喵', 'M', 'u', 'i'];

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

/// 喵解密（开发端 / 自测用；bin 构建没有调用点，测试里验回环）。
#[cfg_attr(not(test), allow(dead_code))]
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
#[cfg_attr(not(test), allow(dead_code))]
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
        let 密 = 喵加密("版本=0.3.1 设备=i9-14900HX + RTX 4060".as_bytes());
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

    #[test]
    fn url编码_保留安全字符并转义中文与标点() {
        assert_eq!(编码URL参数("abc-_.~123"), "abc-_.~123");
        assert_eq!(编码URL参数("a b&c=d"), "a%20b%26c%3Dd");
        // 中文按 UTF-8 逐字节 %XX
        assert_eq!(编码URL参数("喵"), "%E5%96%B5");
        // 编码结果应全是 ASCII（form body 安全）
        assert!(编码URL参数("暂停喵 Mui").is_ascii());
    }
}
