//! 无头取帧（从 main.rs 拆出，2026-10-21）。

use crate::engine;

use super::退出错误;

/// 无头取一帧并写成 PNG —— 用来验证「时间轴指针 → 预览」的取帧逻辑
pub(crate) fn run_grab(path: &str, frame: usize) -> eframe::Result<()> {
    let ff = match engine::decode::resolve_ffmpeg("") {
        Some(p) => p,
        None => 退出错误("未找到 ffmpeg"),
    };
    let t0 = std::time::Instant::now();
    let pf = match engine::preview::decode_one(&ff, path, frame, 30.0) {
        Some(f) => f,
        None => 退出错误(format!("取帧失败：{path} 第 {frame} 帧")),
    };
    let ms = t0.elapsed().as_secs_f64() * 1000.0;

    let out = format!("grab_{}.png", frame);
    let Ok(file) = std::fs::File::create(&out) else {
        退出错误(format!("建文件失败：{out}"));
    };
    let mut enc = png::Encoder::new(std::io::BufWriter::new(file), pf.w as u32, pf.h as u32);
    enc.set_color(png::ColorType::Rgb);
    enc.set_depth(png::BitDepth::Eight);
    let Ok(mut w) = enc.write_header() else {
        退出错误("写 PNG 头失败");
    };
    if let Err(e) = w.write_image_data(&pf.rgb) {
        退出错误(format!("写 PNG 数据失败：{e}"));
    }

    println!("帧 {} → {}  ({}×{}, 耗时 {:.0} ms)", frame, out, pf.w, pf.h, ms);
    Ok(())
}
