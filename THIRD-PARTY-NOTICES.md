# 第三方素材与依赖声明

本文件说明「暂停喵」二进制与源码中包含的**第三方素材**及其授权。
软件本体采用 [MIT](LICENSE) 授权。

---

## 1. HUD 识别模板（`assets/*.png`）—— 来自上游开源项目

暂停喵的暂停识别靠比对游戏 HUD 图标。这些模板图**取自**同为 MIT 授权的
开源项目 **`arknight-auto-editing`**（*明日方舟可视化剪暂停与变速工具*）：

| 本仓库文件 | 上游对应文件 | 关系 |
|---|---|---|
| `assets/1倍.png` | `templates_1x/Screenshot_20251103-024931.png` | **逐字节相同** |
| `assets/2倍.png` | `templates_2x/Screenshot_20251103-024858.png` | **逐字节相同** |
| `assets/继续.png` | `templates_play/Screenshot_20251103-024858.png` | **逐字节相同** |
| `assets/暂停.png` | —（由上游截图裁出的倍速小箭头放大 ×1.9） | 衍生自上游素材 |

> 上游：`https://github.com/liemark/arknight-auto-editing`（MIT，Copyright (c) 2026 liemark）

按 MIT 条款，以上素材在此**保留其原始版权声明与许可**：

```
MIT License
Copyright (c) 2026 liemark
（完整文本见上游仓库；本仓库的 LICENSE 同为 MIT）
```

其余暂停识别相关的实现（定点 NCC 匹配、判据、跳帧与继承、段构建）均为本项目
**独立重写**，详见 `docs/算法说明.md`。

## 2. 内嵌字体（`assets/cjk.ttf`）

中文字形子集，来自 **Noto Sans SC / Noto Sans Symbols 2 / Noto Emoji**，
授权为 **SIL Open Font License 1.1**。

- 完整许可文本：`assets/OFL.txt`
- 处理方式：从上游字体**裁剪子集**（10.07 MB → 2.37 MB），只保留界面实际用到的字形，
  未修改字形本身（OFL 允许）。
- 目的：**零系统字体依赖** —— 不依赖 Windows 的微软雅黑等系统字体。

## 3. Rust 依赖（构建期，不随二进制分发源码）

| crate | 用途 | 授权 |
|---|---|---|
| `eframe` / `egui` / `winit` / `glow` | 界面与窗口 | MIT / Apache-2.0 |
| `png` | 解 HUD 模板 PNG | MIT / Apache-2.0 |
| `rfd` | 原生文件对话框 / 崩溃弹窗 | MIT / Apache-2.0 |
| `ureq`（rustls） | 下载定制 ffmpeg（TLS） | MIT / Apache-2.0 |
| `zip` | 流式解压 ffmpeg 包 | MIT |

依赖树与精确版本见 `Cargo.lock`。

## 4. 外部程序（不随本项目分发）

**FFmpeg** —— 本工具通过命令行调用外部 `ffmpeg.exe` 完成解码与编码，
**不包含任何 FFmpeg 代码或二进制**。用户自备，或由应用按
`docs/FFmpeg精简与分发方案.md` 描述的流程从第三方镜像下载
（LGPL/GPL 取决于用户选择的构建；本项目不修改、不静态链接 FFmpeg）。

## 5. 字体/图标的生成工具说明

`tools/make_font_subset.py` 用于从 Noto 原始字体生成 `assets/cjk.ttf` 子集；
运行它需要自行下载 Noto 字体（OFL 1.1），本仓库不分发未裁剪的原始字体。
