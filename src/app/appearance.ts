// 外观应用喵 三轴落到 <html> data-* 并联动窗口材质（外观.md §1；迁移计划 §2.1 app/ 管外观属性挂载）
// 启动恢复（main.ts 先于 mount 调用，避免首帧闪默认外观）+ 订阅 appearance.changed 跟随远端变化。

import {
  查外观设置,
  设外观设置,
  订阅外观变化,
  type 外观修改,
  type 外观状态,
} from "../services";
import { 应用窗口效果 } from "../platform/window";

/** 把三轴写到 <html> data-* 并应用窗口材质；幂等（同值重写不触发变化，changed 事件重放无副作用）。 */
export function 应用外观(状态: 外观状态): void {
  const 根 = document.documentElement;
  根.dataset.theme = 状态.theme;
  根.dataset.style = 状态.style;
  根.dataset.effect = 状态.effect;

  应用窗口效果(状态.effect).catch((错误: unknown) => {
    // 材质应用失败（如旧系统不支持 acrylic）不阻塞外观切换：body 仍有不透明窗底色，可读性不受影响；
    // P0 无前端日志通道（log.append 未接），先落 console 供开发期排查。
    console.warn("窗口材质应用失败", 错误);
  });
}

/** 启动恢复：读持久化外观并立即应用（main.ts 在 mount 前 await）。 */
export async function 恢复外观(): Promise<外观状态> {
  const 状态 = await 查外观设置();
  应用外观(状态);
  return 状态;
}

/** 订阅外观变化（appearance.changed），到达即重应用；返回取消订阅函数。 */
export async function 跟随外观变化(): Promise<() => void> {
  return 订阅外观变化(应用外观);
}

/** 用户改外观：走 Rust set（持久化 + 广播）；返回归一后的生效状态并立即应用（不等事件，切换无感延迟）。 */
export async function 改外观(修改: 外观修改): Promise<外观状态> {
  const 状态 = await 设外观设置(修改);
  应用外观(状态);
  return 状态;
}