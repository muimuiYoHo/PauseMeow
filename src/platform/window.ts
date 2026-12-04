// 窗口控制喵 前端平台适配（建筑.md §2.1：platform/ 管窗口控制，组件不直接碰 Tauri）
//
// 标题栏与三个窗口按钮都自绘（为什么拿不到 Snap Layouts 见
// src-tauri/src/platform/window_frame.rs 的模块文档，有实测证据链）。
// 这里只做窗口控制与状态同步：最小化/最大化/关闭都是系统动画对应的原生调用。
import { getCurrentWindow } from "@tauri-apps/api/window";
import { type UnlistenFn } from "@tauri-apps/api/event";

// 句柄惰性取：顶层调用在无 Tauri 运行时的浏览器里会抛，整棵模块图中断、页面白屏
let 窗口: ReturnType<typeof getCurrentWindow> | undefined;
const 取窗口 = () => (窗口 ??= getCurrentWindow());

/** 取消订阅句柄（组件卸载时调） */
export type 取消订阅 = UnlistenFn;

/** 最小化窗口（系统动画由 ShowWindow(SW_MINIMIZE) 提供） */
export async function 最小化(): Promise<void> {
  await 取窗口().minimize();
}

/** 最大化/还原切换 */
export async function 切换最大化(): Promise<void> {
  await 取窗口().toggleMaximize();
}

/** 关闭窗口 */
export async function 关闭(): Promise<void> {
  await 取窗口().close();
}

/** 查当前是否已最大化 */
export async function 查已最大化(): Promise<boolean> {
  return 取窗口().isMaximized();
}

/** 订阅窗口最大化状态变化（点击系统按钮、双击标题栏、拖到屏幕顶部都会触发）。 */
export async function 订阅最大化变化(回调: (已最大化: boolean) => void): Promise<取消订阅> {
  // 尺寸变化后重新问一次状态：Tauri 没有直接的 maximized 事件，resized 覆盖所有情况
  return 取窗口().onResized(async () => {
    回调(await 取窗口().isMaximized());
  });
}
