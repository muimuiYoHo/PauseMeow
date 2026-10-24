// 插件注册表喵 内置插件静态装配与清单校验（T0-07；迁移计划 §3.5）
//
// 边界（插件.md §1.1、安全.md §5、AGENTS.md 硬约束 6）：
// - 只加载编译期 import.meta.glob 扫到的 builtin/*/plugin.json + index.ts；
//   不读外部插件目录、无动态路径 import、无 iframe/eval/new Function；
// - 清单启动时全量校验（schema/id/插槽/commands/events/capabilities/apiVersion），
//   任何一条不过 → 该插件整体拒绝（入口代码不进注册表），错误逐条可读，宿主照常启动；
// - 启用状态来自 Rust plugin.list（配置/插件.ini 的持久化结果，缺省启用）；
//   本模块只负责装配与解析，不持有启停状态。
// 与 Rust 侧的分工：application::plugin_host 嵌入同一份 plugin.json 校结构 + apiVersion，
// 插槽/能力/命令全集表只在本文件维护（避免 Rust 再养一份全集表漂移）。
import type { Component } from "vue";
// 命令/事件全集取自契约真源（纯数据模块，不经 services/index——后者带 IPC 副作用，
// 且会被各测试整模块 mock，直连 contracts 保证校验行为在任何 mock 下都确定）。
import { 命令, 事件 } from "../../services/contracts";
import type { PagePlugin, PanelPlugin, 插件清单, 清单校验结果 } from "./types";

/** 宿主插件 API 版本（插件.md §9：起始 1；清单 apiVersion 超过即拒绝）。 */
export const 宿主API版本 = 1;

/** 合法插件形态（迁移计划 §3.5：page|panel|tool|settings|component）。 */
const 已知形态: ReadonlySet<string> = new Set(["page", "panel", "tool", "settings", "component"]);

/** 宿主插槽全集（P0 六个页面槽；panel:* 随 P1 面板插件化扩充，声明之外一律未知）。 */
const 已知插槽: ReadonlySet<string> = new Set([
  "page:start",
  "page:work",
  "page:export",
  "page:settings",
  "page:plugins",
  "page:logs",
]);

/** 宿主能力全集（插件.md §6.1 facade 能力；声明之外的调用一律拒绝并记日志）。 */
const 已知能力: ReadonlySet<string> = new Set([
  "project.read",
  "project.write",
  "analysis.read",
  "export.run",
  "component.manage",
  "dialog.open",
  "notification.show",
  "window.open",
  "fs.pluginData",
  "network.fetch",
  "clipboard",
  "shell.open",
]);

/** 宿主命令全集 = 契约 §3.1（commands 只能声明宿主 facade 已存在的命令）。 */
const 已知命令: ReadonlySet<string> = new Set(Object.values(命令));
/** 宿主事件全集 = 契约 §3.2（events 只能订阅已声明事件）。 */
const 已知事件: ReadonlySet<string> = new Set(Object.values(事件));

/** 清单字段全集（迁移计划 §3.5 v1；未知字段拒绝，防拼写漂移进运行时）。 */
const 清单字段: ReadonlySet<string> = new Set([
  "id",
  "name",
  "version",
  "apiVersion",
  "kind",
  "entry",
  "slots",
  "commands",
  "events",
  "capabilities",
  "dependencies",
]);

/** 反向域名 id：≥2 段，每段小写字母开头，只含小写字母/数字/连字符。 */
const ID格式 = /^[a-z][a-z0-9-]*(\.[a-z][a-z0-9-]*)+$/;

/** 内置入口约定：编译期静态打包只认 index.ts（无动态路径加载）。 */
const 入口约定名 = "index.ts";

// ---------- 字段级校验小工具（全部往 错误们 里追加可读消息） ----------

function 必填字符串(对象: Record<string, unknown>, 字段: string, 错误们: string[]): string | undefined {
  const 值 = 对象[字段];
  if (值 === undefined) {
    错误们.push(`缺字段 "${字段}"`);
    return undefined;
  }
  if (typeof 值 !== "string" || 值.trim() === "") {
    错误们.push(`字段 "${字段}" 必须是非空字符串，收到 ${JSON.stringify(值)}`);
    return undefined;
  }
  return 值;
}

function 必填整数(对象: Record<string, unknown>, 字段: string, 错误们: string[]): number | undefined {
  const 值 = 对象[字段];
  if (值 === undefined) {
    错误们.push(`缺字段 "${字段}"`);
    return undefined;
  }
  if (typeof 值 !== "number" || !Number.isInteger(值)) {
    错误们.push(`字段 "${字段}" 必须是整数，收到 ${JSON.stringify(值)}`);
    return undefined;
  }
  return 值;
}

function 必填字符串数组(
  对象: Record<string, unknown>,
  字段: string,
  错误们: string[],
): readonly string[] | undefined {
  const 值 = 对象[字段];
  if (值 === undefined) {
    错误们.push(`缺字段 "${字段}"`);
    return undefined;
  }
  if (!Array.isArray(值) || !值.every((项) => typeof 项 === "string")) {
    错误们.push(`字段 "${字段}" 必须是字符串数组，收到 ${JSON.stringify(值)}`);
    return undefined;
  }
  return 值 as readonly string[];
}

/** 数组成员必须在已知集合内，越界即报可读错误（附全集，便于改清单）。 */
function 校验枚举数组(值们: readonly string[], 字段: string, 全集: ReadonlySet<string>, 提示: string, 错误们: string[]): void {
  for (const 值 of 值们) {
    if (!全集.has(值)) {
      错误们.push(`${字段} 含未知的 "${值}"（${提示}：${[...全集].join(", ")}）`);
    }
  }
}

function 像组件(值: unknown): 值 is Component {
  if (typeof 值 === "function") return true;
  if (typeof 值 !== "object" || 值 === null) return false;
  const 候选 = 值 as Record<string, unknown>;
  return "render" in 候选 || "setup" in 候选;
}

// ---------- 清单校验 ----------

/**
 * 校验单份清单（形状/字段/取值/全集归属）。
 * 跨清单规则（id 唯一、id=目录名、entry 存在、dependencies 已登记）由 装配注册表 查。
 */
export function 校验清单(原始: unknown): 清单校验结果 {
  if (typeof 原始 !== "object" || 原始 === null || Array.isArray(原始)) {
    return { 通过: false, 错误们: ["清单必须是 JSON 对象"] };
  }
  const 对象 = 原始 as Record<string, unknown>;
  const 错误们: string[] = [];
  for (const 键 of Object.keys(对象)) {
    if (!清单字段.has(键)) {
      错误们.push(`未知字段 "${键}"（清单字段全集：${[...清单字段].join(", ")}）`);
    }
  }

  const id = 必填字符串(对象, "id", 错误们);
  if (id !== undefined && !ID格式.test(id)) {
    错误们.push(`字段 "id" 不是合法的反向域名："${id}"（示例：com.pausemeow.start）`);
  }
  必填字符串(对象, "name", 错误们);
  const version = 必填字符串(对象, "version", 错误们);
  if (version !== undefined && !/^\d+\.\d+\.\d+$/.test(version)) {
    错误们.push(`字段 "version" 必须是语义化版本（x.y.z），收到 "${version}"`);
  }
  const apiVersion = 必填整数(对象, "apiVersion", 错误们);
  if (apiVersion !== undefined) {
    if (apiVersion < 1) {
      错误们.push(`字段 "apiVersion" 必须 ≥ 1，收到 ${apiVersion}`);
    } else if (apiVersion > 宿主API版本) {
      错误们.push(`apiVersion 过高：清单要求 ${apiVersion}，宿主只支持 ${宿主API版本}（插件.md §9）`);
    }
  }
  const kind = 必填字符串(对象, "kind", 错误们);
  if (kind !== undefined && !已知形态.has(kind)) {
    错误们.push(`字段 "kind" 含未知形态 "${kind}"（合法形态：${[...已知形态].join(", ")}）`);
  }
  必填字符串(对象, "entry", 错误们);

  const slots = 必填字符串数组(对象, "slots", 错误们);
  if (slots !== undefined) 校验枚举数组(slots, "slots", 已知插槽, "宿主插槽全集", 错误们);
  const commands = 必填字符串数组(对象, "commands", 错误们);
  if (commands !== undefined) {
    校验枚举数组(commands, "commands", 已知命令, "只能声明宿主 facade 已有的命令（services/contracts.ts）", 错误们);
  }
  const events = 必填字符串数组(对象, "events", 错误们);
  if (events !== undefined) {
    校验枚举数组(events, "events", 已知事件, "只能订阅宿主已声明的事件（services/contracts.ts）", 错误们);
  }
  const capabilities = 必填字符串数组(对象, "capabilities", 错误们);
  if (capabilities !== undefined) 校验枚举数组(capabilities, "capabilities", 已知能力, "宿主能力全集", 错误们);
  const dependencies = 必填字符串数组(对象, "dependencies", 错误们);
  if (dependencies !== undefined && id !== undefined && dependencies.includes(id)) {
    错误们.push(`dependencies 不能依赖自己："${id}"`);
  }

  if (错误们.length > 0) return { 通过: false, 错误们 };
  return {
    通过: true,
    清单: {
      id: id!,
      name: 对象.name as string,
      version: version!,
      apiVersion: apiVersion!,
      kind: kind!,
      entry: 对象.entry as string,
      slots: slots!,
      commands: commands!,
      events: events!,
      capabilities: capabilities!,
      dependencies: dependencies!,
    },
  };
}

// ---------- 装配（纯函数，测试可直接喂合成清单） ----------

/** 待装配条目：目录名（约定 = 插件 id）+ 原始清单 JSON。 */
export interface 清单条目 {
  readonly 目录: string;
  readonly 原始: unknown;
}

/** 入口模块命名空间（import.meta.glob 装入的 index.ts）。 */
export type 入口模块 = Record<string, unknown>;

/** 被拒清单记录（插件 = 目录名或 id；错误们逐条可读，诊断/插件管理页用）。 */
export interface 清单拒绝 {
  readonly 插件: string;
  readonly 错误们: readonly string[];
}

/** 注册表：合法内置插件的清单与插槽实现 + 被拒记录。 */
export interface 插件注册表 {
  readonly 清单们: readonly 插件清单[];
  readonly 页面们: readonly PagePlugin[];
  readonly 面板们: readonly PanelPlugin[];
  readonly 拒绝们: readonly 清单拒绝[];
}

/**
 * 装配注册表：逐份校验 → 查跨清单规则（id 唯一/目录一致/入口存在/依赖已登记）
 * → 由插槽生成页面/面板实现。任何一步不过该插件整体拒绝，不影响其他插件。
 * 同槽多提供者按目录序取第一个（P1 接提供者选择器，插件.md §5.2）。
 */
export function 装配注册表(
  条目们: readonly 清单条目[],
  入口们: ReadonlyMap<string, 入口模块>,
): 插件注册表 {
  const 拒绝们: 清单拒绝[] = [];

  // 第一遍：单清单校验，合法者带目录进入下一遍（dependencies 可指向任意已登记插件，与顺序无关）
  const 候选们: { 目录: string; 清单: 插件清单 }[] = [];
  const 全部ID = new Set<string>();
  for (const 条目 of 条目们) {
    const 结果 = 校验清单(条目.原始);
    if (!结果.通过) {
      拒绝们.push({ 插件: 条目.目录, 错误们: 结果.错误们 });
      continue;
    }
    候选们.push({ 目录: 条目.目录, 清单: 结果.清单 });
    全部ID.add(结果.清单.id);
  }

  // 第二遍：跨清单规则，按目录序处理（同槽多提供者时解析确定，P1 接提供者选择器，插件.md §5.2）
  const 幸存者们: { 清单: 插件清单; 模块: 入口模块 }[] = [];
  const 已见ID = new Set<string>();
  for (const { 目录, 清单 } of [...候选们].sort((a, b) => a.目录.localeCompare(b.目录))) {
    const 错误们: string[] = [];
    if (清单.id !== 目录) {
      错误们.push(`id 与目录不一致："${清单.id}" 必须放在 builtin/${清单.id}/（当前 builtin/${目录}/）`);
    }
    if (已见ID.has(清单.id)) {
      错误们.push(`id 重复："${清单.id}" 已由更早的清单登记（id 全局唯一，插件.md §3）`);
    }
    for (const 依赖 of 清单.dependencies) {
      if (!全部ID.has(依赖)) {
        错误们.push(`dependencies 指向未登记插件："${依赖}"`);
      }
    }
    let 模块: 入口模块 | undefined;
    if (清单.entry !== 入口约定名) {
      错误们.push(`entry 必须是 "${入口约定名}"（内置插件编译期静态打包，收到 "${清单.entry}"）`);
    } else {
      模块 = 入口们.get(目录);
      if (模块 === undefined) {
        错误们.push(`入口文件缺失：builtin/${目录}/${清单.entry} 不存在`);
      } else if (!像组件(模块.default)) {
        错误们.push(`入口缺默认导出组件：builtin/${目录}/${清单.entry} 必须 export default 组件`);
      }
    }
    if (错误们.length > 0) {
      拒绝们.push({ 插件: 清单.id, 错误们 });
      全部ID.delete(清单.id);
      continue;
    }
    已见ID.add(清单.id);
    幸存者们.push({ 清单, 模块: 模块! });
  }

  const 页面们: PagePlugin[] = [];
  const 面板们: PanelPlugin[] = [];
  for (const { 清单, 模块 } of 幸存者们) {
    const 组件 = 模块.default as Component;
    for (const slot of 清单.slots) {
      if (slot.startsWith("page:")) 页面们.push({ slot, component: 组件 });
      else 面板们.push({ slot, component: 组件 });
    }
  }
  const 清单们 = 幸存者们.map(({ 清单 }) => 清单);
  return { 清单们, 页面们, 面板们, 拒绝们 };
}

// ---------- 模块级单例（启动装配一次） ----------

/** 编译期扫清单文本（?raw：手写 JSON.parse + 校验，坏清单走拒绝流程而不是炸构建）。 */
const 清单文本们 = import.meta.glob("./builtin/*/plugin.json", {
  eager: true,
  query: "?raw",
  import: "default",
}) as Record<string, string>;

/** 编译期扫入口模块（eager 静态打包；无动态 import、无远程代码）。 */
const 入口模块们 = import.meta.glob("./builtin/*/index.ts", {
  eager: true,
}) as Record<string, Record<string, unknown>>;

function 建注册表(): 插件注册表 {
  const 条目们: 清单条目[] = [];
  const 解析拒绝们: 清单拒绝[] = [];
  for (const [路径, 文本] of Object.entries(清单文本们)) {
    const 目录 = 路径.replace("./builtin/", "").replace(/\/plugin\.json$/, "");
    try {
      条目们.push({ 目录, 原始: JSON.parse(文本) });
    } catch (错误) {
      解析拒绝们.push({ 插件: 目录, 错误们: [`plugin.json 不是合法 JSON：${String(错误)}`] });
    }
  }
  const 入口们 = new Map<string, 入口模块>();
  for (const [路径, 模块] of Object.entries(入口模块们)) {
    入口们.set(路径.replace("./builtin/", "").replace(/\/index\.ts$/, ""), 模块);
  }
  const 表 = 装配注册表(条目们, 入口们);
  return { ...表, 拒绝们: [...解析拒绝们, ...表.拒绝们] };
}

/** 启动装配好的内置注册表（模块级单例；合成清单测试走 装配注册表，不经过这里）。 */
export const 内置注册表: 插件注册表 = 建注册表();

// ---------- 插槽解析（宿主渲染点用） ----------

/** 页面槽解析结果：状态区分三种空态文案（已启用渲染 / 已禁用不可达 / 无提供者）。 */
export type 页面解析 =
  | { readonly 状态: "已启用"; readonly 组件: Component }
  | { readonly 状态: "已禁用" }
  | { readonly 状态: "未提供" };

/**
 * 解析页面槽。启用表 = plugin.list 的 { id → enabled }；
 * null = 状态未知（IPC 未就绪/失败）→ 按默认全启用处理（与 Rust 缺省一致：内置插件默认启用）。
 * 禁用 → 「已禁用」：页面内容不可达（宿主渲染空态），但不影响宿主本身。
 */
export function 解析页面(
  表: 插件注册表,
  slot: string,
  启用表: Readonly<Record<string, boolean>> | null,
): 页面解析 {
  const 清单 = 表.清单们.find((清) => 清.slots.includes(slot));
  if (!清单) return { 状态: "未提供" };
  if (启用表 !== null && 启用表[清单.id] === false) return { 状态: "已禁用" };
  const 页面 = 表.页面们.find((页) => 页.slot === slot);
  return 页面 ? { 状态: "已启用", 组件: 页面.component } : { 状态: "未提供" };
}
