# 暂停喵（Pause Meow）

一个以**小而美**为设计理念，用于自动裁剪**游戏(明日方舟)录屏中暂停段**以减少后期工作量的 Windows 桌面工具

---

## 分支与形态

- **主线 main**：Tauri v2 + Vue 3 + Vite + TypeScript（仅 Windows），0.5.0 开发中（P1 外壳与插件机制）。
- **Rust 原生（egui）0.4.0 已冻结归档**：分支 `archive/rust-native-0.4.0`，tag `rust-0.4.0`（提交 7254a6f）。
  该分支只接受 0.4.x 紧急修复，不接新功能、不合并回 main。
- 发布形态：安装器之前只出便携包（PauseMeow.exe + 喵干活的依赖/）；单 exe 不再作为目标。

---

## 许可证

> 采用 **Apache License 2.0** 授权 —— [LICENSE](LICENSE) · [NOTICE](NOTICE)
>
> 选它（而不是 MIT）是因为多了两条：**明确的专利授权**（贡献者不能拿专利反咬使用者）
> 和**商标保护**（不能拿作者名字做背书）。

© 2026 muimuiYoHo

用到的第三方素材（HUD 图标模板、Noto 字体子集、Rust 依赖、FFmpeg）各自的授权，
见 [第三方素材与依赖声明.md](第三方素材与依赖声明.md)。
