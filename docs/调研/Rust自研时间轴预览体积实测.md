# Rust 自研时间轴 + 预览需要多少体积（实测）

评估时间：2026-10-09
方法：**本机直接构建测量**（不是查表）——
工具链 rustc/cargo 1.97.1（x86_64-pc-windows-msvc），演示工程在 `rustsize/`，
可用 `cargo build --release` 复现。

---

## 0. 结论

**时间轴 + 预览的 UI 本身极小：实测 2.73 MB（英文界面）/ 4.69 MB（含 6763 个汉字子集）。**

体积的大头不在"自研 UI"，而在**解码怎么带**：

| 组成 | 体积 | 说明 |
|---|---|---|
| Rust 基线（空程序） | **123.5 KB** | 实测 |
| egui + eframe(glow)：时间轴 + 预览面 | **2.73 MB** | **实测**，含 winit / glutin / egui / epaint |
| 中文字体（一级+二级 6763 字子集） | **+1.96 MB** | **实测**，字体原样嵌入，exe 从 2.73 → **4.69 MB** |
| GPU 渲染 | **0** | glow 走系统 `opengl32.dll`；换 wgpu 走系统 D3D12/Vulkan |
| 时间轴绘制代码 | ≈0 | 就是画矩形/线段/文本，几十 KB |
| 音频播放（可选） | +0.2–1 MB | cpal/rodio 走系统 WASAPI |
| **UI 层小计** | **≈3–5 MB** | 不含解码 |
| **解码（唯一的大变量）** | **0 ~ 200 MB** | Windows Media Foundation = **0**；自带 ffmpeg sidecar = **+30–200 MB** |

---

## 1. 实测数据（本机构建）

### 1.1 构建配置

```toml
[dependencies]
eframe = { version = "0.29", default-features = false, features = ["glow", "default_fonts"] }

[profile.release]
opt-level = "z"      # 优化体积
lto = true
codegen-units = 1
panic = "abort"
strip = true
```

演示程序做的事（`rustsize/src/main.rs`，67 行）：
一条自绘时间轴（120 个色块 + 播放头拖动）+ 一个预览面（黑底 + 文本）+ 帧号显示。

### 1.2 测量结果

| 构建 | 字节 | 体积 |
|---|---:|---:|
| `rustc -O -C strip=symbols` 空程序 | 126,464 | **123.5 KB** |
| egui 时间轴 + 预览（无中文） | 2,861,568 | **2.73 MB** |
| egui + 中文字体子集（6763 字） | 4,914,176 | **4.69 MB** |
| ↑ 增量 | +2,052,608 | **+1.96 MB**（＝字体文件大小，无额外开销） |

试运行 3 秒无任何报错输出（OpenGL 后端正常起窗口）。

### 1.3 中文字体的体积（实测，用 fontTools 子集）

| 字体 | 全量 | 一级汉字 3755 字子集 | 一级+二级 6763 字子集 |
|---|---:|---:|---:|
| 黑体 simhei.ttf | 9.29 MB | **1.03 MB** | **1.96 MB** |
| 等线 Deng.ttf | 15.57 MB | **1.35 MB** | — |
| 微软雅黑 msyh.ttc | 19.74 MB | — | — |

> 关键：**egui 默认字体不含汉字**，必须自带；**做子集能省 5–10 倍**。
> 直接嵌全量黑体 ≈ 2.73 + 9.29 ≈ **12 MB**；嵌全量雅黑 ≈ **22 MB**。
> Tauri 路线则用系统字体 → 字体成本 **0**。

---

## 2. 和其他路线对比

| 方案 | UI 体积 | 备注 |
|---|---:|---|
| **egui/eframe（本机实测）** | **2.7 MB**（英文）/ 4.7 MB（含中文子集） | 即时模式，时间轴用 painter 自绘 |
| winit + wgpu 全自绘 | ≈2–4 MB | 更小，但控件/文本全自己写 |
| Tauri（WebView） | 3–10 MB | UI 由系统 WebView 渲染，**字体 0 成本** |
| iced（wgpu，Elm 架构） | ≈5–10 MB | 公开数据 |
| slint | ≈5–9 MB | 公开数据；⚠️ **GPLv3 / 商业授权** |
| FLTK-rs | ≈1 MB | 公开数据；界面是 1990 年代风格 |

**和 PR 对照**：PR 的 `dvaui.dll` 31.9 MB + `DisplaySurface.dll` 11.5 MB + `GPUFoundation.dll` 2.2 MB ≈ **45 MB**
——但那是**完整 UI 框架 + 频谱控件库 + 多后端 GPU 抽象**（20 年积累）。
你的时间轴只需要其中很小一块，**2.7 MB 就够了**。

---

## 3. 真正决定体积的是解码（不是 UI）

| 解码方案 | 额外体积 | 损失的能力 |
|---|---:|---|
| **Windows Media Foundation**（系统内置 H.264/HEVC/AV1 解码器 + DXVA 硬解） | **0** | 失去 ffmpeg 的精确控制：`scale_cuda` 零拷贝缩放、逐段 `-c copy` 无损直通、NVENC 参数、任意容器/编码支持 |
| 自带 **精简** ffmpeg（h264/hevc 解 + NVENC + mp4） | +10–40 MB | 长尾格式缺失 |
| 自带 **官方 full** ffmpeg（ffmpeg+ffprobe） | +150–200 MB | 无（与现状等价） |
| 链接 ffmpeg 库 | 类似 | 需要自己配 DLL 分发 |

**所以三种落点：**

| 目标 | 总体积 | 前提 |
|---|---|---|
| **极限小**：UI 自研 + 系统解码 | **≈5–8 MB**（含中文） | 接受解码能力回退到"够用" |
| **务实**：UI 自研 + 精简 ffmpeg | **≈15–45 MB** | 与现有功能基本对齐 |
| **保功能**：UI 自研 + full ffmpeg | **≈155–205 MB** | 与现状（91 MB 发布包 + 全包 217 MB）同量级 |

---

## 4. 结论与建议

1. **"自研时间轴/预览"这件事本身不花钱**：实测 2.7 MB，加了中文字体也才 4.7 MB。
   UI 从来不是这个项目体积问题的所在（现状 86 MB 里 OpenCV 就占 45 MB）。
2. **自研 Rust UI 相比 Tauri 在体积上并不占优**（2.7 vs 3–10 MB，Tauri 还白送系统字体）。
   选它的理由应该是**性能、延迟确定性、无 WebView 怪癖**，而不是省体积。
3. **真正要拍板的是解码路线**：如果哪天决定"预览用系统 Media Foundation、只有导出时才带 ffmpeg"，
   整个应用可以做到 **8 MB 级别**——这才是体积上的质变。
4. 若走自研路线，建议栈：
   `winit + egui(或 wgpu 自绘) + Media Foundation（预览解码）+ 可选 ffmpeg sidecar（分析/导出）`
   预算：UI 3–5 MB + 字体 1–2 MB + 解码 0–200 MB。

---

## 附录：复现命令

```bash
cd D:/work/MeowZanting/rustsize
cargo build --release                 # 需要 rsproxy 镜像（.cargo/config.toml 已配好）
ls -la target/release/rui.exe         # → 4,914,176 B（含中文字体子集）

# 生成中文字体子集（一级+二级 6763 字）
python -m fontTools.subset C:/Windows/Fonts/simhei.ttf \
       --text-file=chars_l12.txt --output-file=assets/cjk.ttf --no-hinting --desubroutinize

./rui-demo-cjk.exe                    # 已编译好的演示（4.69 MB，含中文界面）
```
