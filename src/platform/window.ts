// 窗口控制喵 前端平台适配（建筑.md §2.1：platform/ 管窗口控制，组件不直接碰 Tauri）
import { Effect, getCurrentWindow } from "@tauri-apps/api/window";

const 窗口 = getCurrentWindow();

export async function 最小化(): Promise<void> {
  await 窗口.minimize();
}

export async function 切换最大化(): Promise<void> {
  await 窗口.toggleMaximize();
}

export async function 关闭(): Promise<void> {
  await 窗口.close();
}

export async function 查已最大化(): Promise<boolean> {
  return 窗口.isMaximized();
}

export function 订阅窗口变化(回调: () => void): Promise<() => void> {
  return 窗口.onResized(回调);
}

/** 窗口材质效果喵 外观效果轴的窗口侧落点（外观.md §1；能力 core:window:allow-set-effects）
 * - none（mui 默认）：清掉材质，窗口纯透明，底色由前端 scrim 画；
 * - acrylic/mica：仅 windows 风格使用（任务卡 T0-04 第 5 条）。
 * 失败由调用方降级处理（旧系统可能不支持 acrylic）。 */
export async function 应用窗口效果(效果: "none" | "acrylic" | "mica"): Promise<void> {
  if (效果 === "none") {
    await 窗口.clearEffects();
    return;
  }
  const 原生效果: Effect = 效果 === "acrylic" ? Effect.Acrylic : Effect.Mica;
  await 窗口.setEffects({ effects: [原生效果] });
}
