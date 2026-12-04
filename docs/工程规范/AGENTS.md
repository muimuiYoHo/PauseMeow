# AGENTS.md · 暂停喵（PauseMeow）工程入口

> 给 AI 编程工具的项目入口。**读完本文件后按链接读细则，本文件不重复细则内容**。
> 项目：Windows 桌面工具「暂停喵」，自动剪掉游戏录屏里的暂停段。
> **当前主线：PauseMeow（Tauri v2 + Vue 3 + Vite + TypeScript，仅 Windows）；Rust 原生 egui 版已冻结归档（分支 archive/rust-native-0.4.0，tag rust-0.4.0），不再开发。**
> 代码仓库根目录 = 本文件所在目录 PauseMeow/（唯一进 git 的目录）；规则手册在 ../。

## 1. 修改前必读（按顺序）

| 顺序 | 文件 | 读它来解决什么 |
|---|---|---|
| 1 | [AGENTS.md](AGENTS.md) | 入口、硬约束、验证命令（本文件） |
| 2 | [建筑.md](建筑.md) | 分层、crate/目录边界、前后端边界、插件边界、新增模块/依赖 |
| 3 | [插件.md](插件.md) | 核心/框架外边界、插件形态面、manifest、provider/扩展点、权限、安装、测试 |
| 4 | [外观.md](外观.md) | 主题(含跟随系统)/高级材质两项、配色与 token、材质与主题的绑定关系、插件外观规则 |
| 5 | [编码.md](编码.md) | Rust/TS 命名、错误、类型、日志、注释、禁止项 |
| 6 | [测试.md](测试.md) | 后端单测 + 前端 Vitest + 集成/截图回归 + 缺陷复现 |
| 7 | [安全.md](安全.md) | Tauri 权限/CSP/IPC/插件威胁模型/文件访问/密钥 |
| 8 | [贡献.md](贡献.md) | 分支、提交信息、自检清单、审查、发布 |
| 9 | 文档/Tauri迁移计划-2026-10-23.md | 阶段、契约、验收（做迁移任务时必读） |
| 10 | 文档/插件化架构设计-2026-10-23.md | 插件边界与取舍（改插件/架构时） |
| 11 | ../工程指南/、../代码规范.txt | 规则背后的原始大厂资料（只查不背） |

## 2. 不可违反的硬约束（违反即打回）

1. **依赖只向下**：入口/展示 → 服务 → 领域 → 基础设施；core 禁止依赖 tauri/eframe/egui/Vue；领域层禁止 import 展示/通知模块。
2. **业务逻辑不进 UI**：Vue 组件、Tauri 命令、插件里不得出现算法/导出策略/文件扫描/ffmpeg 参数；命令只做校验+转发，≤30 行。
3. **服务/领域不 panic**：禁止新增 unwrap/expect/panic!（启动期不可恢复需注释）；服务错误必须类型化枚举，禁止新增 Result<_, String> 公共接口。
4. **文件系统收口**：路径只走 paths，读写走服务层；前端不直接读文件；业务代码禁止直接调 Windows API。
5. **外观只走 2 次引用 token**：颜色三层引用（原始 → 浅色/深色.css → var），组件禁止裸值/禁止引用原始色；插件不得自带配色；默认 light + acrylic。材质明暗必须与生效主题同源（否则浅色材质叠深色配色），颜色一律前端画（CSS 背景模糊在透明窗口上无效）。
6. **内外部插件同构**：插件一律走宿主 facade，不得直接 invoke 原生命令；内置与外部没有本质区别（同一套 manifest/生命周期/权限模型），同步开发，不搞两套实现。v1 无 iframe 沙箱（同源即完全信任，靠用户知情 + 审计）。
7. **新增依赖/模块前先读 [建筑.md](建筑.md) §5/§6**：默认答案是「不加」；加必须写清必要性、许可证、CVE、体积。
8. **安全红线**：密钥只放环境变量（MUI_API_KEY）；cloudbaserc.json/.tcbkey/.env 绝不提交；Tauri capability 最小化、CSP 严格、IPC 输入必须校验（细则见安全.md）。
9. **不再改 egui 代码**：main 上不新增 egui/eframe 依赖；0.4.x 紧急修复只走归档分支。

## 3. 代码地图（改哪、别碰哪）

| 路径 | 职责 | 动它前注意 |
|---|---|---|
| src-tauri/src/ | Rust 五层：commands/ application/ domain/ infrastructure/ platform/ | 不依赖 UI；算法改动必配测试与素材验证 |
| cli/ | 无头入口：bench/export/ffmpeg/grab；依赖 src-tauri lib | release 调试命令须 ZT_DEV=1 门控 |
| src-tauri/ | Tauri 壳 + Rust 五层 + capabilities + icons + 文本/消息码.json | 薄壳；不写算法/IO 循环 |
| tests/ | 集成/端到端测试（单元测试不放这里） | 单元测试回被测文件旁 |
| src/features/、app/ | 页面/面板/外壳（内置插件实现） | 只做呈现与输入分发 |
| src/components/ | 通用组件库（自建，无 UI 框架） | 必须用 tokens，不加裸样式 |
| src/services/ | IPC 封装 + contracts.ts（唯一入口） | 组件禁止直接 invoke |
| src/features/插件/ | registry、manifest 校验、内置插件 | 见 插件.md |
| src/styles/ | 外观管理/{颜色(token+浅色/深色两份配色), ui(圆角/间距/字体)} + 全局.css | 三层引用；禁止裸值；配色不分材质 |
| src/app/text/UI/ | 中文.json 文案表 | 模板禁止中文硬编码 |
| assets/ | 编译期素材：应用清单/字体/HUD 模板/图标（Rust include_str!/include_bytes! 读，不走 Vite） | 测试集不入库；前端素材放 src/assets/ 并 import |
| 服务端/ | 云函数（Node 20，零依赖，密钥走环境变量） | 不在客户端存密钥 |

## 4. 修改流程（照做即可）

1. **定位层**：入口/展示/服务/领域/基础设施（建筑.md §1），放错层先停。
2. **读邻近代码与既有测试**：保持命名、错误与文案分层一致；不要另起风格。
3. **改代码 + 补测试**：修 bug 先写复现测试（红→绿）；纯函数优先；后端测试同文件 #[cfg(test)]，前端 Vitest。
4. **跑验证**（下一节）直到全绿。
5. **同步文档**：用户可见变化写 更新日志.md；规则/架构变化改对应手册；插件/契约变化改 插件.md/迁移计划。
6. **写提交信息**：按 贡献.md §3 模板，必须包含「为什么改 / 验证 / 风险」。

## 5. 验证命令（完成条件）

    # 后端（仓库根）
    cargo check --release      # 必须 0 警告
    cargo test --release       # 当前基线 185 项
    cargo build --release

    # 前端（仓库根）
    npm run build              # vue-tsc + vite build
    npm run test               # Vitest（src 单元 + tests 集成）

    # 发布
    npm run tauri build        # 阶段发布时

**完成条件（DoD）**：改动最小且只做一件事；依赖方向正确；测试覆盖新行为且全绿；0 警告；文档/更新日志已同步；无密钥/大文件混入；提交信息含原因/验证/风险。

## 6. 允许你看的环境变量（调试用，不要写死进代码）

ZT_DEV=1（release 开放调试命令）、ZT_SHOW=all|export|new|...（直接打开某窗口）、ZT_THEME=light、
ZT_NOSELFTEST=1、ZT_FOCUS/ZT_FOCUS_SET（egui 期遗留，迁移后移除）、ZT_ALPHA=200..255（窗口透明度过渡期）、
ZT_COLLECT_URL（采集测试地址）。迁移后新增变量必须登记到这里。

## 7. 禁止清单（AI 特别容易犯）

- 不要顺手重构无关代码、不要批量格式化、不要升级依赖。
- 不要新建抽象层/工具模块「以备将来」；不要为一次性需求加依赖。
- 不要把业务逻辑塞进 Tauri 命令/Vue 组件/插件；不要在 core 引入 UI 文案。
- 不要提交密钥、cloudbaserc.json、.tcbkey、日志、测试视频、构建产物。
- 不要为了通过检查删测试/加 #[allow]/--no-verify；不要改检查脚本门槛。
- 不要在没有设计文档的情况下改分层、公共接口、插件契约、发布形态。
- 不要在 main 上改 egui 代码；紧急修复走 archive/rust-native-0.4.0。
- 不确定需求时先问，不要猜；宁可少改。