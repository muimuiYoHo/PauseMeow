//! 上报喵 网络错误和服务端错误分清楚

use crate::domain::collect::codec::{喵加密, 编码URL参数};
use crate::domain::collect::model::{上报回执, 采集错误};
use crate::domain::log_codes as 日志;

pub fn 读取上报地址() -> String {
    std::env::var("ZT_COLLECT_URL").unwrap_or_else(|_| {
        "https://mui-d7gax0z2m2cc26e1a-1503326486.ap-shanghai.app.tcloudbase.com/collect".to_string()
    })
}

fn 读取程序版本() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

pub(crate) fn 拼装待上传内容(邮箱: &str) -> String {
    let 设 = crate::infrastructure::device::采集设备信息();
    let 行 = crate::infrastructure::device::拼装设备信息行(设);
    format!(
        "版本={}\n时间={}\n邮箱={}\n设备={}\n",
        读取程序版本(),
        {
            let (yy, mm, dd, hh, mi, ss) = crate::infrastructure::log::时间::读取本地时间();
            format!("{yy:04}-{mm:02}-{dd:02} {hh:02}:{mi:02}:{ss:02}")
        },
        邮箱.trim(),
        行
    )
}

pub(crate) fn 上报(地址: &str, 邮箱: &str) -> Result<上报回执, 采集错误> {
    let 起 = std::time::Instant::now();
    let 明文 = 拼装待上传内容(邮箱);
    let 密 = 喵加密(明文.as_bytes());
    日志::记(
        "Info-Core-043",
        format!(
            "明文 {} 字节 → 密文 {} 字符（不落明文）",
            明文.len(),
            密.chars().count()
        ),
    );
    let 体 = format!("v={}&blob={}", 读取程序版本(), 编码URL参数(&密));
    日志::记(
        "Info-Core-044",
        format!(
            "POST {地址} · 请求体 {} 字符 · 连接超时 8s / 总超时 20s",
            体.chars().count()
        ),
    );

    let agent = ureq::AgentBuilder::new()
        .timeout_connect(std::time::Duration::from_secs(8))
        .timeout(std::time::Duration::from_secs(20))
        .build();

    let 回 = match agent
        .post(地址)
        .set("Content-Type", "application/x-www-form-urlencoded")
        .set(
            "User-Agent",
            concat!("PauseMeow/", env!("CARGO_PKG_VERSION")),
        )
        .send_string(&体)
    {
        Ok(回) => 回,
        Err(ureq::Error::Status(状态, 回)) => {
            let 文 = 回.into_string().unwrap_or_default();
            return Err(采集错误::服务端 {
                状态,
                响应: 文.trim().to_string(),
            });
        }
        Err(e) => return Err(采集错误::网络(地址, e)),
    };

    let 状态码 = 回.status();
    let 文 = 回
        .into_string()
        .map_err(|e| 采集错误::网络(地址, format!("读响应：{e}")))?
        .trim()
        .to_string();
    日志::记(
        "Info-Core-045",
        format!(
            "HTTP {状态码} · 响应 {} 字节 · 耗时 {} ms",
            文.len(),
            起.elapsed().as_millis()
        ),
    );
    Ok(上报回执 {
        密文字符数: 密.chars().count(),
        地址: 地址.to_owned(),
        服务端回复: 文,
        耗时毫秒: 起.elapsed().as_millis(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 待上传报文_含约定字段且邮箱去空格() {
        let 文 = 拼装待上传内容("  a@b.c  ");
        assert!(文.contains("版本="), "{文}");
        assert!(文.contains("时间="), "{文}");
        assert!(文.contains("邮箱=a@b.c"), "邮箱应 trim：{文}");
        assert!(文.contains("设备="), "应包含设备摘要：{文}");
        assert!(文.lines().count() >= 4);
    }

    #[test]
    fn 上报_非法地址_返回网络错误() {

        let 地址 = "不是合法的 URL";
        let 错 = 上报(地址, "x@y.z").expect_err("应网络失败");
        match 错 {
            crate::domain::collect::model::采集错误::网络 { 地址: 出, .. } => {
                assert_eq!(出, 地址, "错误里应带上原地址");
            }
            other => panic!("错误分类不对：{other:?}"),
        }
    }
}
