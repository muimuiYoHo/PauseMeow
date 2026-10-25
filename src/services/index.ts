// 前端 IPC 唯一入口喵 invoke/事件订阅/错误映射都从这里走
//
// 建筑.md §2.1/§3.7：组件与 feature 一律 import 本模块，禁止直接 import
// @tauri-apps/api 或散落 invoke。错误映射见 编码.md §2 前端：
// Rust { code, message, detail? } → Ipc错误；技术细节（detail/原文）只回日志，不弹原始堆栈。

import { invoke, type InvokeArgs } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import {
  命令,
  事件,
  type 命令应答表,
  type 事件负载表,
  type 应用信息,
  type 连通应答,
  type 事件名,
  type 外观修改,
  type 外观状态,
  type 插件条目,
} from "./contracts";

// 契约类型与命令/事件名表从这里转出，调用方只 import services
export * from "./contracts";

/** 类型化 IPC 错误（§3.3）。message 是 Rust 给的用户文案；为空时界面按 code 查文案表兜底。 */
export class Ipc错误 extends Error {
  constructor(
    readonly code: string,
    message: string,
    readonly detail?: string,
  ) {
    super(message);
    this.name = "IpcError";
  }
}

/** 把 invoke 的未知拒绝值收窄为 Ipc错误；非契约形状归入 ipc.unexpected，原文进 detail 只回日志。 */
function 收窄错误(拒绝值: unknown): Ipc错误 {
  if (typeof 拒绝值 === "object" && 拒绝值 !== null) {
    const 候选 = 拒绝值 as Record<string, unknown>;
    if (typeof 候选.code === "string" && typeof 候选.message === "string") {
      const 细节 = typeof 候选.detail === "string" ? 候选.detail : undefined;
      return new Ipc错误(候选.code, 候选.message, 细节);
    }
  }
  return new Ipc错误("ipc.unexpected", "", String(拒绝值));
}

/** 通用命令调用。应答类型由 命令应答表 钉死：未接入命令不在表内，编译期挡住。 */
export async function 调用命令<K extends keyof 命令应答表>(
  命令名: K,
  参数?: InvokeArgs,
): Promise<命令应答表[K]> {
  try {
    return await invoke<命令应答表[K]>(命令名, 参数);
  } catch (拒绝值: unknown) {
    throw 收窄错误(拒绝值);
  }
}

/** app.info：启动取版本/构建/默认主题。 */
export function 查应用信息(): Promise<应用信息> {
  return 调用命令(命令.appInfo);
}

/** ping：IPC 往返自检。 */
export function 连通测试(): Promise<连通应答> {
  return 调用命令(命令.ping);
}

/** appearance.get：读外观当前值（theme 是用户选择，resolvedTheme 是生效明暗）。 */
export function 查外观设置(): Promise<外观状态> {
  return 调用命令(命令.appearanceGet);
}

/** appearance.set：改一轴或多轴；Rust 持久化、落材质并广播 appearance.changed。 */
export function 设外观设置(修改: 外观修改): Promise<外观状态> {
  return 调用命令(命令.appearanceSet, 修改);
}

/** plugin.list：内置插件清单 × 启用状态（T0-07）。 */
export function 查插件清单(): Promise<插件条目[]> {
  return 调用命令(命令.pluginList);
}

/** plugin.setEnabled：启用/禁用内置插件（仅内置）→ 落盘后返回最新清单。 */
export function 设插件启用(id: string, enabled: boolean): Promise<插件条目[]> {
  return 调用命令(命令.pluginSetEnabled, { id, enabled });
}

/** 事件订阅（Rust → 前端下行）。负载先过 v:1 校验，不合法整条丢弃（编码.md §3：payload 运行时校验）。 */
export async function 订阅事件<K extends 事件名>(
  名: K,
  处理: (负载: 事件负载表[K]) => void,
): Promise<UnlistenFn> {
  return listen(名, (事件) => {
    const 负载: unknown = 事件.payload;
    if (typeof 负载 === "object" && 负载 !== null && (负载 as { v?: unknown }).v === 1) {
      处理(负载 as 事件负载表[K]);
    }
  });
}

/** appearance.changed 订阅：外观被任意方修改（含跟随系统引起的自动变化）时收到当前状态。
 *
 * 负载里 theme 是用户选择、resolvedTheme 是生效明暗，两者都要透传：
 * 前端用 theme 渲染设置界面、用 resolvedTheme 选 CSS。 */
export async function 订阅外观变化(处理: (状态: 外观状态) => void): Promise<UnlistenFn> {
  return 订阅事件(事件.appearanceChanged, (负载) => {
    处理({
      theme: 负载.theme,
      resolvedTheme: 负载.resolvedTheme,
      material: 负载.material,
    });
  });
}