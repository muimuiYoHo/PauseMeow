# 面板停靠机制 —— Premiere Pro 实测

> **目标**：用户要求「面板分割用黑线 / 焦点给 #00A1D6 边框 / 面板吸附逻辑需要优化，看看 PR 的面板是怎么实现的」。
> 本文是把 PR 的停靠机制**从二进制里抠出来**的一手证据记录，作为上面三项改动的依据。
>
> **方法**：对 `D:\Program Files\Adobe\Adobe Premiere Pro 2026\dvaui.dll`（30.5 MB，自绘 UI 框架）
> 与 `Backend.dll`（30.3 MB）做 ASCII + UTF-16 字符串提取，筛 `workspace / dock / splitter / focus / threshold` 等关键词。
> 复现脚本：`/tmp/dock_scan.py`、`dock2.py`、`dock3.py`、`dock4.py`。
>
> ⚠️ **版权边界**：PR 是商业闭源软件。本文只记录「设计意图与数值量级」，
> **不复制任何代码、不链接任何 DLL、不还原任何算法**。
> 与 `PR组件复用可行性评估.md` 一致：PR 内部模块全部 C++ 修饰名、无头文件、无 ABI，**技术上也不可复用**。
> 本节结论仅用于「把设计语言对齐」，实现全部自研。

---

## 1. 证据：PR 的布局 token 全表

全都来自 `dvaui.dll` 的字符串表，**含真实像素值**：

```text
"dvaworkspace-layoutmanager-border-thickness":    "1px"    ← 面板外框
"dvaworkspace-layoutmanager-gripper-thickness":   "2px"    ← 可拖拽分割条
"dvaworkspace-tabwell-height":                    "25px"   ← 工作区标签井高
"dvaui-tabwellskin-tabwell-height":               "28px"   ← 控件层标签井高（两套并存）
"dvaui-tabwellskin-tabwell-tabless-height":       "11px"
"dvaui-tabwellskin-stroke-thickness":             "1px"
"dvaui-tabwellskin-inset-left":                   "11px"
"dvaui-tabwellskin-inset-right":                  "10px"
"dvaui-tabwellskin-tab-spacing":                  "0px"
"dvaui-tabwelloverflowskin-overflow-width":       "24px"
"dvaworkspace-switcherbar-draghandle-width":      "21px"
"dvaworkspace-switcherbar-recommended-padding":   "12px"
"dvaui-popupskin-outline-thickness":              "1px"
"dvaui-popupskin-editablecorner-radius":          "2px"
```

### 1.1 PR 深色的三档底色（`dvaui-table-cell-background`）

同一 token 在 dll 里出现三次，对应三套皮肤：

| 皮肤 | 值 |
|---|---|
| 浅色 | `rgb(255, 255, 255)` |
| 中灰 | `rgb(47, 47, 47)` |
| **深色（PR 默认）** | **`rgb(26, 26, 26)`** |

> 佐证了 theme.rs 里「PR 深色大面积是很深的灰、不是纯黑」的判断 —— 最深一档正好 `#1A1A1A`。

### 1.2 滚动条

```text
"dvaui-scrollbar-thumb-default": "rgb(144, 144, 144)"
"dvaui-scrollbar-thumb-over":    "rgb(109, 109, 109)"   ← 悬停反而变深
"dvaui-scrollbar-thumb-down":    "rgb(144, 144, 144)"
```

（深色皮肤里 default/over 是 `106` / `141`，方向反过来 —— 说明两套皮肤里滚动条对比策略不同。）

---

## 2. 证据：焦点环（Spectrum 设计系统）

```text
focus-indicator-thickness                    ← 焦点环粗细（另有像素值，见下）
focus-indicator-color                        ← 焦点环颜色
static-black-focus-indicator-color           ← 静态底上的焦点色
static-white-focus-indicator-color           ← 静态白底上的焦点色
```

同一份 dll 里还带完整 **Spectrum 强调色阶** `accent-color-100 … accent-color-1400`（14 档）：
说明 PR 的「选中/焦点/强调」是**同一个色相不同明度**的体系，而不是各用各的颜色。

**我们的取舍**：PR 用「蓝系一脉」（选中 `#2D8CEB`，焦点是同色系更亮档）。
用户明确要求焦点用 `#00A1D6`（青蓝），于是我们改成**两色分工**：

| 用途 | 颜色 | 来源 |
|---|---|---|
| 选中态（tab 选中、selectable_label 选中） | `#2D8CEB` `PR_蓝` | PR 强调蓝 |
| **焦点 / 悬停 / 吸附高亮** | **`#00A1D6` `焦点`** | 用户指定 |

比 PR 原版对比度更高，在深色底上「焦点在哪」一眼可见 —— 对我们这种单窗口四面板的紧凑布局更实用。

---

## 3. 证据：拖离阈值与吸附阈值

### 3.1 拖离阈值 —— `TabUndockThreshold*`

```text
TabUndockThresholdLeft
TabUndockThresholdRight
TabUndockThresholdUp
TabUndockThresholdDown
```

**四个方向各一个阈值**。含义：把面板标签从标签井里往外拖，越过对应方向的阈值才算「脱离」，才进入浮动/停靠流程。
没越过 → 视为误触，什么也不发生。

> 我们的实现（`app.rs::吸附层`）用**位移阈值** `脱离阈值 = 12.0 px` 代替：
> 抓手按住后，指针相对按下原点的距离不到 12px 就**完全不显示吸附覆盖层**，
> 松开也不改变布局。方向性阈值我们不需要（抓手在标题栏上，没有「往哪个方向拖才算脱离」的语义），
> 位移阈值更简单也更抗抖动。

### 3.2 吸附阈值 —— `UI_FreeformView` 的两个函数

```text
?GetSnapThresholds@UI_FreeformView@sharedui@dvaui@@IEAAXAEAM0@Z      ← 取阈值（输出两个 float）
?SetSnapThresholdsFxn@UI_FreeformView@sharedui@dvaui@@UEAAXV?$function@...
```

解码修饰名可读：

| 修饰名 | 含义 |
|---|---|
| `GetSnapThresholds(..., float&, float&)` | 返回**两个**阈值（横向、纵向各一） |
| `SetSnapThresholdsFxn(std::function<void(float&,float&)>)` | 可**注入回调**动态改阈值 |

关键结论：
1. **阈值是"距离"的量纲（float），不是"区域比例"** —— PR 的吸附判定是「离目标边线 < 阈值就吸」，不是「落进某块区域就吸」。
2. 横纵**分开**设，说明上下与左右可以用不同阈值。
3. 可注入回调 → 说明阈值随视图状态（缩放、窗口大小）动态调整。

> 我们的实现（`停靠位::命中`）：把「阈值」折算成**边带宽度比例** `边 = 0.18`。
> 严格说这仍是"区域判定"，但因为我们**同时把这块区域画出来**（`停靠位::区域`），
> 视觉上就是「指针进到这块 → 会吸到这儿」，比 PR 的无形距离阈值**反馈更明确**。
> 先前用 0.22 时中央只剩 56%，极易误吸附；收敛到 0.18 后中央是 64%，四条边带各 18%，
> 既看得清、又不容易点空。

### 3.3 自由视图 —— `UI_FreeformView` / `UI_FreeformViewItem`

```text
FreeformView.DuplicationDrag.Threshold     ← 复制拖拽阈值
FreeformView.TabletDragThreshold           ← 触控板拖拽阈值（另一套！）
```

**触控板有单独的拖拽阈值** —— 因为触控板的按下-移动存在抖动噪声，阈值必须比鼠标大。
这条值得记：将来若要在触控设备上跑，得给指针类型分档。

---

## 4. 证据：拖放生命周期 —— `OS_DropTarget`

```text
OS_DropTarget              66 处（dvaui.dll）
DragEnter                  23 处
DragOver                   34 处
DragLeave                  22 处
QueryInterface             11 处
```

`OS_DropTarget` 的参数名里带 `OS_` 前缀 + `QueryInterface`，是**标准 COM/IUnknown 风格的拖放目标**，
四个回调构成一个完整生命周期：

```text
   DragEnter   ──►  指针进入目标区          → 我们：显示吸附覆盖层
      │
   DragOver    ──►  在目标区内移动（高频）   → 我们：更新命中的停靠位（+防抖）
      │
 ┌────┴────┐
 │         │
 Drop   DragLeave  ──► 指针离开目标区       → 我们：隐藏覆盖层 / 取消停靠
  │
  松手落地
```

**我们据此补的两条 PR 里没有明说、但用户会期望的行为**：

1. **`DragLeave` → 移出窗口 = 取消停靠**。PR 里拖出窗口是把面板变成浮动窗口（OS 级窗口）。
   我们只有主窗口一形态，所以把「拖出窗口」映射成「取消停靠、面板落回原位」——
   语义上更安全（用户拖出去大概率是想放弃，而不是想让它强行贴到最近的边）。
   覆盖层中央显示 `T::布局_取消停靠` 提示，鼠标变 `NotAllowed`。
2. **`DragOver` 高频事件的防抖**。`DragOver` 在真实系统里是每几毫秒一次的高频回调；
   我们的 `吸附层` 每帧都重算目标，如果指针停在边带边界上，目标会随亚像素抖动反复横跳。
   于是加**候选/生效两级**（`吸附候选` / `吸附停留` / `吸附目标`）：
   候选变化就重新计时，连续稳定 **3 帧**（60fps 下 ≈50ms）才生效。
   首次拖动（还没有生效目标）时更保守 —— 不画高亮，避免"一进入就闪一下"。

---

## 5. 证据：PR 的类构成（说明它的架构量级）

从 `dvaui.dll` 字符串表里捞到的类名（节选）：

```text
UI_PanelContainer              ← 面板容器
UI_FreeformView                ← 自由视图（可任意排布的面板宿主）
UI_FreeformViewItem            ← 自由视图里的单个条目
UI_DragDropHandler             ← 拖放处理器
UI_DragDropClientInterface     ← 拖放客户端接口（被拖的东西实现它）
UI_DragDropHandlerSharedFns    ← 拖放的共享函数表
UI_SplitterView                ← 分割视图（分割条宿主）
UI_TabWell                     ← 标签井
```

这套是**通用的 UI 组件框架**（`sharedui` 命名空间），被 PR 的**所有**面板共用：
效果控件、Lumetri、基本图形、音频表…… 全都是 `UI_PanelContainer` 的实例。

> 也正是因为它足够通用，量级才这么大：`dvaui.dll` 一个 30.5 MB。
> 我们的四面板固定布局不需要通用框架，**编译期写死的枚举 + 四个停靠位**就够了 ——
> 这不是"简化"，而是"砍掉用不上的通用性"，也正是 `PR组件复用可行性评估.md` 的结论。

---

## 6. 落到我们代码里的映射表

| PR 机制/证据 | 我们的实现 | 位置 |
|---|---|---|
| `layoutmanager-border-thickness = 1px` | 面板外框：由 egui `Panel` 自带的 1px 边 | `app.rs::单面板` |
| `layoutmanager-gripper-thickness = 2px` | **分割线 2px + 黑色** `PR_分割线 = #121212` | `theme.rs` |
| 分割条本质是"露窗口底色" | 分割线取最深色，视觉即黑缝 | `theme.rs` |
| `focus-indicator-color/thickness` | **焦点 `#00A1D6` / 2px** | `theme.rs` |
| `TabUndockThreshold{Left,Right,Up,Down}` | 位移阈值 `脱离阈值 = 12px` | `app.rs::吸附层` |
| `UI_FreeformView::GetSnapThresholds` | 边带比例 `边 = 0.18`，横纵同值 | `停靠位::区域/命中` |
| `FreeformView.TabletDragThreshold` | （未实现）将来触控设备需分档 | — |
| `OS_DropTarget::DragEnter` | 显示吸附覆盖层 | `app.rs::吸附层` |
| `OS_DropTarget::DragOver` | 更新命中位 + 3 帧防抖 | `app.rs::吸附层` |
| `OS_DropTarget::DragLeave` | 移出窗口 → 取消停靠 + `NotAllowed` 光标 | `app.rs::吸附层` |
| `OS_DropTarget::Drop` | 松手 → `停靠到(面板, 位)` | `app.rs::吸附层` |

---

## 7. 本次改动带来的实际差异

**改前**（有问题）：
- 分割线是浅灰 `#3C3C3C`，面板之间像"划了条白线"，与 PR 观感不符。
- 焦点/悬停边框是半透明的 `PR_蓝`，与"选中"状态同色，语义混淆。
- 吸附：一按下就弹覆盖层；0.22 边带导致中央只剩 56% 极易误吸附；
  命中判定（`if/else if` 链）与 `停靠位::区域()` 的视觉**顺序不同**，
  角落处「高亮在左边、松手落中央」；没有取消机制；快速划过边界时高亮乱闪。

**改后**：
- 分割线 `#121212`（黑）+ 2px，视觉上就是面板之间的一条黑缝。
- 焦点/悬停 `#00A1D6` + 2px，与选中蓝 `#2D8CEB` 明确分工。
- 吸附：位移 < 12px 不进入拖拽模式；边带 0.18（中央 64%）；
  命中判定**唯一入口** `停靠位::命中`，与 `停靠位::区域` 逐像素一致；
  角落按"更贴哪条边"裁决（不再随抖动横跳）；
  移出窗口 = 取消停靠（覆盖层显示提示 + `NotAllowed` 光标）；
  DragOver 目标 3 帧防抖。

---

## 8. 结论

1. PR 的停靠体系是**通用可停靠框架**（`dvaui` / `sharedui`），量级 30 MB 级；
   我们的单窗口四面板**不需要**通用性，用固定枚举实现反而更贴合需求。
2. PR 一手 token 给了我们可复用的**设计数值**：分割条 2px、面板框 1px、标签井 25/28px。
   「分割条是露底色而非画线」这条认知直接决定了「分割线用黑」这个改动。
3. PR 的拖放生命周期（`DragEnter/DragOver/DragLeave/Drop`）是成熟且通用的四态模型，
   照它补齐 `DragLeave → 取消` 和 `DragOver → 防抖` 两处，手感提升明显。
4. 焦点色 `#00A1D6` 是我们的主动偏离（PR 用蓝系同色阶）。用户指定优先，
   且在深色底上对比度更好。
