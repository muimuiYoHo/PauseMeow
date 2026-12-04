# AGENTS.md · 暂停喵（PauseMeow）工程入口

> 给 AI 编程工具的项目入口。读完本文件后按链接读细则，本文件不重复细则内容。
> 项目：Windows 桌面工具「暂停喵」，自动剪掉游戏录屏里的暂停段。
> 当前主线：PauseMeow（Tauri v2 + Vue 3 + Vite + TypeScript，仅 Windows）。
> Rust 原生 egui 版已冻结（分支 archive/rust-native-0.4.0，tag rust-0.4.0），不再开发。
> 仓库根就是这个工程。本文件在 docs/工程规范/。规范写应该怎样长期做。现有代码可以暂时不符合；改的时候一次改完定义和全部引用。

## 1. 修改前必读（按顺序）

| 顺序 | 文件 | 读它来解决什么 |
|---|---|---|
| 1 | [AGENTS.md](AGENTS.md) | 入口、硬约束、验证命令（本文件） |
| 2 | [建筑.md](建筑.md) | 分层、目录边界、前后端边界、插件边界、新增模块/依赖 |
| 3 | [插件.md](插件.md) | 核心/框架外边界、清单、插槽、权限、安装、测试 |
| 4 | [外观.md](外观.md) | 主题与材质、中文语义变量、插件外观 |
| 5 | [编码.md](编码.md) | Rust/TS 命名、错误、类型、日志、注释、禁止项 |
| 6 | [测试.md](测试.md) | 后端单测、前端 Vitest、集成与缺陷复现 |
| 7 | [安全.md](安全.md) | Tauri 权限、CSP、IPC、插件威胁、文件访问、密钥 |
| 8 | [贡献.md](贡献.md) | 分支、提交信息、自检清单、审查、发布 |
| 9 | ../工程指南/ | 规则背后的原始资料（只查不背） |

## 2. 不可违反的硬约束（违反即打回）

1. **依赖只向下**。本应用的组件和页面直接用 services、platform、shared。`api` 只给外部，并且只转调这三处，不直接调用 Rust。Rust：commands → application → domain；infrastructure 与 platform 只由 application 调用。domain 禁止依赖 tauri、Vue、文件系统和 Windows API。
2. **业务逻辑不进 UI**。Vue 组件、Tauri 命令、插件里不得写算法、导出策略、文件扫描或 ffmpeg 参数。命令只做校验和转发，不超过 30 行。
3. **application / domain 不 panic**。禁止新增 unwrap、expect、panic!（启动期不可恢复必须写注释）。新增公共接口禁止 `Result<_, String>`。
4. **文件系统收口**。路径只走 paths，读写走服务层。前端不直接读文件。业务代码禁止直接调 Windows API。
5. **外观只有两轴**。`theme` 为 light、dark 或 auto，默认 light。`material` 为 acrylic 或 mica，默认 acrylic。一个语义名必须在浅色和深色里都有定义。旧名字在所有引用改完之前继续有效。细则见 [外观.md](外观.md) §4。插件不得自带配色。
6. **api 只给外部**。`src/api` 不实现功能，只转发到 shared、services 或 platform。不直接 import `@tauri-apps`，不直接 invoke。没有 `agent tools` 这一层。
7. **新增依赖或模块前先读 [建筑.md](建筑.md) §5 和 §6**。默认不加。要加必须写清必要性、许可证、CVE 和体积。
8. **安全红线**。密钥只放环境变量。`.dbaserc.json`、`.tcbkey`、`.env` 绝不提交。capability 最小化，CSP 严格，IPC 输入必须校验。细则见 [安全.md](安全.md)。
9. **不再改 egui 代码**。main 上不新增 egui 或 eframe。0.4.x 紧急修复只走归档分支。

## 3. 代码地图（改哪、别碰哪）

| 路径 | 职责 | 动它前注意 |
|---|---|---|
| src/app/ | 启动装配：外观挂载、路由、文案 | 不写业务，不直接 invoke |
| src/components/ | 通用组件与页面壳 | 只用语义变量，不碰 Tauri |
| src/api/ | 给仓库外部用的稳定门面，按 v1/ 分版本 | 只转调 services、platform、shared，不直接调用 Rust |
| src/services/ | IPC 唯一入口；contracts.ts 是契约 | 组件禁止直接 invoke |
| src/platform/ | 窗口与系统能力 | 已实现的从 window.ts 引用；index 仍是占位 |
| src/shared/ | 通用方法；消息码.json 是日志码唯一真源 | 不使用 app/text/Log/信息码.json |
| src/styles/外观管理/ | 原始色、浅色、深色、尺寸与圆角 | 禁止裸 hex 出现在原始色板之外 |
| src/app/text/UI/ | 界面文案 | 模板禁止写死中文 |
| src-tauri/src/ | commands、application、domain、infrastructure、platform | domain 不碰 IO 和窗口 |
| src-tauri/内置插件/ | 随包发布的插件清单 | 不是 src/features |
| cli/ | 无头入口，依赖 src-tauri lib | release 调试命令须 ZT_DEV=1 |
| tests/ | 集成测试 | 单元测试放被测文件旁边 |
| assets/ | Rust 编译期素材 | 前端素材放 src/assets/ 并 import |
| 服务端/ | 云函数（Node 20，零依赖） | 客户端不存密钥 |

## 4. 修改流程（照做即可）

1. 先确定层。放错层就停。分层见 [建筑.md](建筑.md) §1。
2. 读邻近代码和已有测试，沿用现有命名、错误和文案分层。
3. 改代码并补测试。修 bug 先写会失败的复现测试。后端测试用同文件 `#[cfg(test)]`，前端用 Vitest。
4. 跑下一节的验证，直到全绿。
5. 同步文档。用户可见的变化写更新日志。规则或架构变化改对应手册。
6. 按 [贡献.md](贡献.md) §3 写提交信息，必须包含为什么改、验证和风险。

## 5. 验证命令（完成条件）

在仓库根执行：

```bash
cargo check --release
cargo test --release
cargo build --release
npm run build
npm run test
```

发布阶段再跑 `npm run tauri build`。

测试条数以本次命令的结果为准，不在本文写死。

完成条件：改动最小且只做一件事；依赖方向正确；新行为有测试且全绿；0 警告；文档已同步；没有密钥或大文件；提交信息含原因、验证和风险。

## 6. 允许使用的环境变量

这些变量只用于调试，不要写死进代码。

- `ZT_DEV=1`：release 下开放调试命令
- `ZT_SHOW=all|export|new|...`：直接打开某个窗口
- `ZT_THEME=light`
- `ZT_NOSELFTEST=1`
- `ZT_ALPHA=200..255`：窗口透明度，过渡期使用
- `ZT_COLLECT_URL`：采集测试地址

`ZT_FOCUS` 与 `ZT_FOCUS_SET` 是 egui 时期留下的，新代码不要再读。新增变量必须先登记到这里。

## 7. 禁止清单

- 不要顺手重构无关代码，不要批量格式化，不要升级依赖。
- 行为还说不清时，不要新建文件。已有空文件不是标准，不要照着再造一批。
- 改规范或改名字之前先搜索现有引用。一次改完定义和全部引用。加载器还不读的字段，不要写进规范当成立即生效。
- 不要把业务逻辑塞进 Tauri 命令、Vue 组件或插件。
- 不要在 domain 里写界面文案。
- 不要提交密钥、`.dbaserc.json`、`.tcbkey`、日志、测试视频、`target/` 或构建产物。
- 不要为了通过检查删测试、加 `#[allow]` 或 `--no-verify`。
- 不要在没有设计说明时改分层、公共接口、插件契约或发布形态。
- 不要在 main 上改 egui。紧急修复走 archive/rust-native-0.4.0。
- 不确定需求时先问，不要猜。
