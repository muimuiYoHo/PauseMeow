//! 滤镜脚本和编码参数喵 纯拼装

use std::path::Path;

pub(crate) fn 写滤镜脚本(
    路径: &Path,
    区间: &[(usize, usize)],
    fps: f32,
    带音频: bool,
    音频输入序号: usize,
    音频落地: bool,
) -> std::io::Result<()> {
    写滤镜脚本_模式(路径, 区间, fps, 带音频, 音频输入序号, 音频落地, false)
}

pub(crate) fn 写滤镜脚本_只音频(
    路径: &Path,
    区间: &[(usize, usize)],
    fps: f32,
    音频输入序号: usize,
) -> std::io::Result<()> {
    写滤镜脚本_模式(路径, 区间, fps, true, 音频输入序号, true, true)
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn 写滤镜脚本_模式(
    路径: &Path,
    区间: &[(usize, usize)],
    fps: f32,
    带音频: bool,
    音频输入序号: usize,
    音频落地: bool,
    只音频: bool,
) -> std::io::Result<()> {
    let mut 行: Vec<String> = Vec::with_capacity(区间.len() * 2 + 2);
    let mut 标: Vec<String> = Vec::with_capacity(区间.len() * 2);
    for (i, (s, e)) in 区间.iter().enumerate() {

        if !只音频 {

            行.push(format!(
                "[0:v]trim=start_frame={s}:end_frame={e},setpts=PTS-STARTPTS,fps={fps}[v{i}]"
            ));
            标.push(format!("[v{i}]"));
        }
        if 带音频 {

            行.push(format!(
                "[{音频输入序号}:a]atrim=start={:.9}:end={:.9},asetpts=PTS-STARTPTS[a{i}]",
                *s as f64 / fps as f64,
                *e as f64 / fps as f64
            ));
            标.push(format!("[a{i}]"));
        }
    }

    let v = usize::from(!只音频);
    let a = usize::from(带音频);
    let 出口 = match (v, a) {
        (1, 1) => "[outv][outa]",
        (1, 0) => "[outv]",
        (0, 1) => "[outa]",
        _ => "",
    };
    行.push(format!(
        "{}concat=n={}:v={v}:a={a}{出口}",
        标.concat(),
        区间.len(),
    ));
    if 带音频 && !音频落地 {

        行.push("[outa]anullsink".to_owned());
    }
    std::fs::write(路径, 行.join(";\n"))
}

pub(crate) fn 编码参数(编名: &str, 线程: usize) -> Vec<String> {

    let mut v: Vec<String> = Vec::new();
    let 名 = 编名;
    if 名.ends_with("_nvenc") {

        v.extend(
            ["-c:v", 名, "-preset", "p1", "-tune", "hq", "-rc", "vbr", "-cq", "17"]
                .map(String::from),
        );
    } else if 名 == "libx265" {

        v.extend(
            ["-c:v", "libx265", "-preset", "faster", "-crf", "16"].map(String::from),
        );
    } else {

        v.extend(["-c:v", "libx264", "-preset", "faster", "-crf", "14"].map(String::from));
    }

    if 名 == "libx265" || 名.starts_with("hevc") {
        v.extend(["-tag:v", "hvc1"].map(String::from));
    }

    if 线程 > 0 {
        v.push("-threads".to_owned());
        v.push(线程.to_string());
    }

    v.extend(["-pix_fmt", "yuv420p"].map(String::from));
    v
}

pub(crate) fn dlss编码参数(编名: &str, 线程: usize) -> Vec<String> {
    let mut v: Vec<String> = Vec::new();
    if 编名.ends_with("_nvenc") {

        v.extend(
            ["-c:v", 编名, "-preset", "p5", "-tune", "hq", "-rc", "vbr", "-cq", "17"]
                .map(String::from),
        );
        v.extend(
            ["-profile:v", if 编名.starts_with("hevc") { "main" } else { "high" }]
                .map(String::from),
        );
    } else if 编名 == "libx265" {
        v.extend(["-c:v", "libx265", "-preset", "medium", "-crf", "16"].map(String::from));
    } else {
        v.extend(
            ["-c:v", "libx264", "-preset", "medium", "-crf", "14", "-profile:v", "high"]
                .map(String::from),
        );
    }

    if 编名 == "libx265" || 编名.starts_with("hevc") {
        v.extend(["-tag:v", "hvc1"].map(String::from));
    }
    if 线程 > 0 {
        v.push("-threads".to_owned());
        v.push(线程.to_string());
    }
    v.extend(["-pix_fmt", "yuv420p"].map(String::from));
    v
}

pub(crate) fn 输入硬解参数(开: bool) -> Vec<String> {
    if 开 {
        vec![
            "-hwaccel".to_owned(),
            "cuda".to_owned(),
            "-hwaccel_output_format".to_owned(),
            "cuda".to_owned(),
        ]
    } else {
        Vec::new()
    }
}
