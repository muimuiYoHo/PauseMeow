// IPC 契约喵 命令/事件/错误类型唯一真源（Tauri迁移计划 §3，v1 冻结，改契约须 Lead 裁决）
//
// 与 Rust 侧（src-tauri/src/commands/mod.rs）的命名映射规则：
// - 命令名：wire 为 §3.1 的点分小写串（app.info）。Rust 命令函数用 动宾中文名，
//   经 `#[tauri::command(rename = "app.info")]` 注册成契约名；前端 invoke 同名字符串。
// - 字段名：Rust 结构体 `#[serde(rename_all = "camelCase")]` → wire 一律 camelCase，
//   TS 字段与之同名；Rust 内部标识符（中文/蛇形）不经 wire，无需转换。
// - Option：Rust `Option::None` 配 `skip_serializing_if` → 字段整体缺省，对应 TS `?:`。
// - 事件：仅 Rust → 前端下行（§3.2），负载带版本字段 v:1；前端按 projectId/taskId 去重。
// 字段对照两端各有快照测试：contracts.test.ts（本侧）+ commands/mod.rs tests（Rust 侧）。

/** §3.1 命令名全集（v1 冻结）。键 = 前端引用名，值 = wire 名（invoke 的第一个参数）。 */
export const 命令 = {
  /** 启动：取版本/构建/默认主题 → 应用信息（已接入） */
  appInfo: "app.info",
  /** 自检：往返 → "pong"（已接入） */
  ping: "ping",
  /** 外观：读三轴生效值 → 外观状态（T0-04；P0任务卡授权新增） */
  appearanceGet: "appearance.get",
  /** 外观：改一轴或多轴（可缺省）→ 归一后生效值；持久化 + 广播 appearance.changed（T0-04） */
  appearanceSet: "appearance.set",
  /** 打开视频/存档：path → 项目摘要（待接入） */
  projectOpen: "project.open",
  /** 新建：path/name → 项目摘要（待接入） */
  projectCreate: "project.create",
  /** 开始页：最近列表（待接入） */
  projectRecent: "project.recent",
  /** 分析：项目 id/参数 → 进度走事件（待接入） */
  analysisStart: "analysis.start",
  /** 分析取消：项目 id（待接入） */
  analysisCancel: "analysis.cancel",
  /** 断线重连：项目 id → 阶段/进度/帧率（待接入） */
  analysisStatus: "analysis.status",
  /** 工作页：项目 id → 段列表（待接入） */
  segmentsList: "segments.list",
  /** 人工修正：项目 id/段 id/状态 → 段列表（待接入） */
  segmentsUpdate: "segments.update",
  /** 预览跳帧：项目 id/帧号 → 帧元数据（帧本体走协议；待接入） */
  previewSeek: "preview.seek",
  /** 播放控制：播放/暂停/帧号 → 播放状态（待接入） */
  playbackSet: "playback.set",
  /** 导出页：项目 id → 选项表（待接入） */
  exportOptions: "export.options",
  /** 导出：项目 id/选项 → 任务 id（待接入） */
  exportStart: "export.start",
  /** 导出取消：任务 id（待接入） */
  exportCancel: "export.cancel",
  /** 轮询兜底：任务 id → 进度/结果（待接入） */
  exportStatus: "export.status",
  /** 文件/目录选择：类型 → 路径（待接入） */
  dialogPick: "dialog.pick",
  /** 日志面板：条数 → 日志行（待接入） */
  logRecent: "log.recent",
  /** 插件管理：内置插件清单 × 启用状态（已接入 T0-07） */
  pluginList: "plugin.list",
  /** 插件启用：id/enabled → 最新清单（仅内置；已接入 T0-07） */
  pluginSetEnabled: "plugin.setEnabled",
} as const;

/** 契约命令名（wire 串）类型。 */
export type 命令名 = (typeof 命令)[keyof typeof 命令];

/** app.info 应答（Rust commands::应用信息，serde camelCase）。 */
export interface 应用信息 {
  /** 产品名，恒为 PauseMeow */
  name: string;
  /** 版本串，如 0.5.0 */
  version: string;
  /** 构建形态：debug / release */
  build: string;
  /** 默认主题（v1 契约字段；外观实际状态 T0-04 起走 appearance.get） */
  theme: string;
}

/** ping 应答：固定字面量。 */
export type 连通应答 = "pong";

/** 外观轴取值（与 Rust application::appearance 枚举的 serde 值一致）。
 *
 * 为什么没有「不模糊」：模糊只能由系统合成器给（CSS backdrop-filter 在透明窗口上等于模糊空气），
 * 所以材质只能在 acrylic / mica 之间选；keepOnBlur 决定 acrylic 走哪条系统实现。 */
export type 主题值 = "light" | "dark";
export type 材质值 = "acrylic" | "mica";
export type 模式值 = "explore" | "concise";

/** 外观状态（appearance.get 应答 / appearance.changed 负载）。
 *
 * keepOnBlur 是**用户选择**不是生效值：云母下它被强制忽略，但字段如实回显，
 * 否则前端开关会在用户勾选后自己跳回 false。 */
export interface 外观状态 {
  theme: 主题值;
  material: 材质值;
  mode: 模式值;
  keepOnBlur: boolean;
}

/** appearance.set 入参：改一轴或多轴，缺省轴保持不变。
 *  用 type alias（非 interface）：invoke 参数需满足 InvokeArgs 的隐式索引签名，interface 不行。 */
export type 外观修改 = {
  theme?: 主题值;
  material?: 材质值;
  mode?: 模式值;
  keepOnBlur?: boolean;
};

/** 插件条目（plugin.list / plugin.setEnabled 应答元素；Rust application::plugin_host::插件信息，serde camelCase）。 */
export interface 插件条目 {
  /** 反向域名插件 id */
  id: string;
  /** 显示名 */
  name: string;
  /** 插件版本（语义化 x.y.z） */
  version: string;
  /** 清单声明的宿主 API 版本 */
  apiVersion: number;
  /** 插件形态：page | panel | tool | settings | component */
  kind: string;
  /** 当前启用状态（配置/插件.ini；缺省启用） */
  enabled: boolean;
  /** 是否内置插件（v1 恒 true；外部插件开放后用于区分来源） */
  builtin: boolean;
  /** 声明填充的宿主插槽 */
  slots: string[];
  /** 声明调用的宿主命令 */
  commands: string[];
  /** 声明订阅的宿主事件 */
  events: string[];
  /** 声明的能力 */
  capabilities: string[];
}

/** 已接入命令的应答类型表。未在表内的命令未接入，不许 invoke（services/index.ts 编译期挡住）。 */
export interface 命令应答表 {
  "app.info": 应用信息;
  ping: 连通应答;
  "appearance.get": 外观状态;
  "appearance.set": 外观状态;
  "plugin.list": 插件条目[];
  "plugin.setEnabled": 插件条目[];
}

/** §3.3 统一错误结构（Rust commands::命令错误，serde camelCase；None 时 detail 缺省）。 */
export interface 命令错误体 {
  /** 域.原因，如 analysis.busy、export.noEncoder、plugin.denied */
  code: string;
  /** 给用户的中文文案（Rust 侧来自文本表）；为空时界面按 code 查文案表兜底 */
  message: string;
  /** 仅供日志的技术细节；Rust None 时字段缺省 */
  detail?: string;
}

/** §3.2 事件名（仅 Rust → 前端下行）。键 = 前端引用名，值 = wire 名。 */
export const 事件 = {
  /** 外观变化：Rust set 后广播（多窗口/设置页同步；T0-04） */
  appearanceChanged: "appearance.changed",
  analysisProgress: "analysis.progress",
  analysisDone: "analysis.done",
  exportProgress: "export.progress",
  exportDone: "export.done",
  logAppend: "log.append",
  previewFrame: "preview.frame",
  playbackChanged: "playback.changed",
} as const;

/** 契约事件名（wire 串）类型。 */
export type 事件名 = (typeof 事件)[keyof typeof 事件];

/** §3.2 事件负载表：每条带 v:1 版本字段；summary/result 形状待后续任务定，先 unknown。 */
export interface 事件负载表 {
  "appearance.changed": 外观状态 & { v: 1 };
  "analysis.progress": { v: 1; projectId: string; stage: string; progress: number; fps: number; eta?: number };
  "analysis.done": { v: 1; projectId: string; ok: boolean; summary: unknown };
  "export.progress": { v: 1; taskId: string; stage: string; progress: number; fps: number; speed: number; eta?: number };
  "export.done": { v: 1; taskId: string; ok: boolean; result: unknown };
  "log.append": { v: 1; lines: { time: string; level: string; code: string; text: string }[] };
  "preview.frame": { v: 1; projectId: string; seq: number; width: number; height: number; format: string };
  "playback.changed": { v: 1; playing: boolean; frame: number };
}