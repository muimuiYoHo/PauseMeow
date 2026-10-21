//! ffmpeg 探测和下载喵

use crate::engine;

pub(crate) fn run_ffcheck() -> eframe::Result<()> {
    use engine::ffmpeg_setup as F;
    println!("候选顺序：");
    for c in F::收集候选("") {
        let 存在 = c == "ffmpeg" || std::path::Path::new(&c).exists();
        match F::核查缓存(&c) {
            Some(a) => println!(
                "  {} [{}]  {}\n      {}",
                if a.判断是否可用() { "✓ 可用" } else { "✗ 不可用" },
                if 存在 { "在" } else { "缺" },
                c,
                a.摘要()
            ),
            None => println!("  - 跳过 {}（跑不起来）", c),
        }
    }
    match F::找一个能用的("") {
        Some(p) => {
            println!("\n最终采用：{p}");

            let dir = crate::paths::exe旁();
            println!("程序目录：{}", dir.display());
            println!("目标路径：{}", F::目标路径().display());
        }
        None => {
            println!("\n没有可用 ffmpeg —— 按当前配置会从远端下载到 {}", F::目标路径().display());
        }
    }
    Ok(())
}

pub(crate) fn run_ffget() -> eframe::Result<()> {
    use engine::ffmpeg_setup as F;
    let 目标 = F::目标路径();
    println!("下载目标：{}", 目标.display());
    println!("（分片并行 + 断点续传；不写 %TEMP%，不写 C 盘）");
    let mut 上次 = 0u64;
    let mut 报 = |已: u64, 总: u64| {

        if 已 / 1048576 != 上次 / 1048576 || 已 == 总 {
            println!("  {} / {}", 已 / 1048576, if 总 > 0 { (总 / 1048576).to_string() } else { "?".into() } );
            上次 = 已;
        }
    };
    match F::下载文件(&目标, &mut 报) {
        Ok((源, 路径)) => {
            println!("\n✓ 来源：{源}");
            println!("✓ 落盘：{}", 路径.display());
            match F::核查缓存(&路径.to_string_lossy()) {
                Some(a) => println!("✓ 核查：{}", a.摘要()),
                None => println!("✗ 核查失败：文件跑不起来"),
            }
        }
        Err(e) => {
            println!("\n✗ 失败：{e}");
            std::process::exit(1);
        }
    }
    Ok(())
}

pub(crate) fn run_ffget_mui() -> eframe::Result<()> {
    use engine::ffmpeg_setup as F;
    let 目标 = F::mui目标路径();
    println!("ffmpeg_mui 下载目标：{}", 目标.display());
    println!(
        "（约 {} MB；分片主通道 + 断点续传，直链兜底；SHA256 强校验，失败自动丢弃）",
        F::MUI大小 / 1048576
    );
    let mut 上次 = 0u64;
    let mut 报 = |已: u64, 总: u64| {
        if 已 / 1048576 != 上次 / 1048576 || 已 == 总 {
            println!("  {} / {} MB", 已 / 1048576, 总 / 1048576);
            上次 = 已;
        }
    };
    match F::下载mui(&mut 报) {
        Ok(路径) => {
            println!("\n✓ 落盘：{}", 路径.display());
            match std::process::Command::new(&路径).arg("-version").output() {
                Ok(o) if o.status.success() => println!("✓ 可执行"),
                _ => {
                    println!("✗ 文件跑不起来（可能被安全软件拦截）");
                    std::process::exit(1);
                }
            }
        }
        Err(e) => {
            println!("\n✗ 失败：{e}");
            std::process::exit(1);
        }
    }
    Ok(())
}
