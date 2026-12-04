# UXP 能否复刻《剪暂停》的基本功能

评估时间：2026-10-09
证据来源：① 本机 `Adobe Premiere Pro 2026` 安装目录实测（UXP 插件清单、宿主模块）
② Adobe 官方 Premiere UXP API 文档与 2026 年的社区实测记录

---

## 0. 结论

**UXP 能复刻"控制层"，复刻不了"分析层"。**

| 层面 | 能否用 UXP 复刻 | 说明 |
|---|---|---|
| 面板 UI（列表、参数、进度、时间轴可视化） | ✅ **能** | HTML/CSS/JS + Spectrum UXP 组件 |
| 时间轴操作（切分、删除、ripple、移动、裁剪、标记） | ✅ **能** | `SequenceEditor.timeline.*`、`trackItem.update`、markers CRUD |
| 帧精确定位 | ✅ **能** | tick 计时（1 tick = 1/254,016,000,000 秒） |
| 调用导出（AME） | ✅ **能** | `Encoder` API（preflight / sequence / projectItem / file） |
| 预览播放 | ✅ **白赚** | 直接用 PR 自己的播放器 |
| **逐帧解码 + 模板匹配（工具的核心）** | ❌ **完全不行** | UXP **拿不到任何帧像素**，也没有解码器 |
| 读素材元数据（时长/分辨率/帧率） | ❌ **不行** | `ClipProjectItem` 只给 path/proxy/offline，需外部 ffprobe |
| 无损直通导出（`-c copy` + concat） | ❌ **不行** | PR 的导出必经它的编码管线，拿不到逐段 copy |
| 新增轨道 | ❌ **平台硬限制** | 2026-07 社区实测确认：API 里根本没有 addTrack |

**一句话**：纯 UXP 只能做一个"遥控器"，**必须配一个外部分析进程**才能复刻完整功能；但"UXP 面板 + 外部进程"确实是**比 Tauri 重写更省力的 PR 内一体化方案**。

---

## 1. UXP 在 PR 里到底是什么（本机实测）

`D:\Program Files\Adobe\Adobe Premiere Pro 2026\UXP\plugins\` 下有 **11 个 Adobe 自带的 UXP 面板**，说明 UXP 已经是 PR 的主力面板技术：

```
com.adobe.dva.quick.export        快速导出面板      ← 有签名（META-INF/signatures.xml）
com.adobe.dva.export.queue        导出队列
com.adobe.dva.export.settings     导出设置
com.adobe.dva.importer            导入面板
com.adobe.dva.preset.manager      预设管理器
com.adobe.dva.text                文本面板
com.adobe.dva.creative-copilot    AI 助手
com.adobe.dva.progress            进度面板
com.adobe.ccx.start               起始页
com.adobe.frameio.uxp             Frame.io
com.adobe.stock.unified.content.panel
```

一个典型 manifest（`com.adobe.dva.quick.export`）：

```json
{
  "manifestVersion": 5,
  "host": {
    "app": "premierepro",
    "minVersion": "22.3",
    "dependencies": { "dvascripting": "", "ExportSettings": "", "UIF": "",
                      "dvauxpui": "", "MediaCore.Backend": "", "MZ.Scripting": "", "sDMEvent": "" }
  },
  "entrypoints": [ { "type": "panel", "label": "DVA Quick Export", ... } ]
}
```

⚠️ **注意 `dependencies` 这一栏**：Adobe 自家的面板能挂着 `MediaCore.Backend`、`dvascripting`、`ExportSettings`
这些**内部 C++ 模块**（宿主依赖）。**第三方插件用不了这些**——这就是"Adobe 能写、你不能写"的差别。

宿主侧由 `dvauxphost.dll` + `dvauxpui.dll` 承载；`Settings/premierepro-26.jsx` 说明 ExtendScript 仍然保留（老脚本兼容）。

---

## 2. 逐功能映射表

| 《剪暂停》的功能 | UXP 能否 | 替代路径 |
|---|---|---|
| 1. 加载模板图（templates_*/source_images_*） | 🔶 半 | UXP 能 fs 读文件，但**无法做灰度/缩放/掩码裁剪**（需 OpenCV 级图像处理）→ 外部进程 |
| 2. **分析每帧状态**（暂停 / 1x / 2x / 0.2x） | ❌ | **必须外部**：ffmpeg 解码 + 模板匹配（现有 Python 工具或 Rust 版） |
| 3. 判定暂停是否保留（边界差分） | ❌ | 同 2（依赖帧像素） |
| 4. 暂停段内找"有操作"的片段（帧差） | ❌ | 同 2 |
| 5. 时间轴可视化 + 手动调整（四态掩码/裁剪区） | ✅ | UXP 面板里用 HTML canvas 自己画；或**直接在 PR 时间轴上打 marker** 表示区间 |
| 6. 把结果落到时间线（切分、删除、ripple） | ✅ | `SequenceEditor` 的 `timeline.removeSelection`（带 ripple）、`timeline.overwrite`、`trackItem.update` |
| 7. 变速（1x/2x/0.2x 段） | ⚠️ 不确定 | 官方 API 未见速度/时间重映射接口，需实测；退路是"删帧"或外部导出 |
| 8. 导出（无损直通 / 分块并行 / NVENC） | ❌ | PR 只能走自己的编码器（AME）；**逐段 `-c copy` 那种无损拼接 PR 给不了** → 仍建议外部 ffmpeg 出片 |
| 9. 预览播放 | ✅ | 用 PR 自带播放器，白赚音频与 scrub |

**合计**：控制层（5/6/7/9）≈ 可复刻；**分析层（1~4）与导出层（8）= 复刻不了**。

---

## 3. 可行的架构：三层"遥控器 + 大脑"

这也正是目前社区做 PR+LLM 工具（如 `premiere-pro-mcp`、`adobe-mcp`）验证过的模式：

```
┌─────────────────────────────────────────────┐
│ ① UXP 面板（PR 内）                          │
│    HTML/CSS/Spectrum UI + premierepro API    │
│    - 选素材、显示分析结果、一键落时间线       │
│    - SequenceEditor 切分/删除/marker         │
└───────────────┬─────────────────────────────┘
                │ 结果通道（二选一）
                │ A. 共享 JSON 文件（fs，最稳）
                │ B. 本地 HTTP（fetch 到 127.0.0.1，需 network 权限）
┌───────────────▼─────────────────────────────┐
│ ② 外部分析进程（现有工具 / Rust 版）          │
│    ffmpeg 解码 + 模板匹配 + 段落判定          │
│    → 输出 {暂停区间, 删除掩码, 边界差分, ...} │
└───────────────┬─────────────────────────────┘
                │
┌───────────────▼─────────────────────────────┐
│ ③ 出片                                          │
│    A. 外部 ffmpeg（保留无损直通/硬件编码）      │
│    B. 或交给 PR/AME 编码（走 Encoder API）      │
└───────────────────────────────────────────────┘
```

要点：

- **② 直接复用现有 Python 工具**（它已经能输出 `{pauses, local_del_mask, boundary_diff}` 这些结构，
  序列化成 JSON 即可）——**这是整个方案里最省的一块**。
- **① 的落时间线操作**是 UXP 的强项，但要注意：**不能新增轨道**（平台限制），
  所以要么在既有轨道上操作，要么预先用足够轨道的预设建序列。
- **帧↔tick 换算**：PR 用 tick（254,016,000,000/秒），`clip.start.seconds * 254016000000` 即得 tick，
  保持帧精确没难度。

---

## 4. 四条路线对比

| 路线 | 分析能力 | PR 内一体化 | 工作量 | 风险 |
|---|---|---|---|---|
| **纯 UXP 插件** | ❌ 拿不到帧 | ✅ | 小 | **功能不完整，做不了核心** |
| **UXP 面板 + 外部分析进程**（推荐） | ✅ 复用现有工具 | ✅ | **中** | 通信/权限需实测；需签名 |
| **C++ `.prm` 插件**（官方 SDK） | ✅ 可从渲染管线取帧 | ✅ | **大** | 需 C++/SDK；效果插件取帧有限制 |
| **Tauri 独立应用**（前几轮评估） | ✅ | ❌ 独立 | 大 | 性能链要重建 |

> **`.prm` 才是"合法版"的深度集成**：用 Adobe 公开的 Premiere Pro SDK（`VideoSegmentSuite` / `PPix`）
> 而不是逆向链接 `MediaCore.Backend` 之类的内部模块——这也是与上一份报告"别链接内部 DLL"呼应的正解。

---

## 5. 硬约束清单（动手前必须知道）

| 约束 | 实测/文档依据 |
|---|---|
| **插件必须签名**才能在正式版加载 | 本机 `com.adobe.dva.quick.export/META-INF/signatures.xml`；开发期用 UXP Developer Tool 侧载 |
| **Adobe 内部宿主依赖不可用** | 自带面板 manifest 里的 `MediaCore.Backend` 等只对 Adobe 开放 |
| **无法新增轨道** | 官方 API 无 `addTrack`；2026-07-11 社区实测确认"任何手段都不行" |
| **拿不到素材元数据** | `ClipProjectItem` 只暴露 path/proxy/offline；官方 workaround 就是外部 ffprobe |
| **拿不到帧像素** | UXP 平台层没有解码器/图像处理；这是最致命的一条 |
| **UXP API 全异步** | 与 ExtendScript 的同步模型不同，状态读取要用 Promise |
| **导出必然重编码** | PR/AME 走自己的编码管线，做不到逐段 `-c copy` |

---

## 6. 建议

1. **不建议做"纯 UXP 插件"**——分析层做不了，做出来是个空壳。
2. 若目标是"在 PR 里一键完成剪暂停"：走 **UXP 面板 + 现有 Python 分析进程 + 结果 JSON**，
   UXP 只负责"选素材 / 显示 / 落时间线"三件事。工作量集中在 UXP 面板与时间轴操作，**分析部分零成本复用**。
3. 若目标是"完全在 PR 内、不依赖外部进程"：只有 **C++ `.prm` 插件**一条路（官方 SDK），
   但那等于把项目从 Python 变成 C++ 插件工程，工作量最大。
4. 若只是想要"更好的剪辑体验、更小的安装包"：仍然是上一轮结论——**Tauri 独立应用**更划算，
   因为工具的价值在"分析 + 无损导出"，这两块 PR 都给不了你。
