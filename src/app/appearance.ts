// 外观应用喵 把外观状态落到 <html> data-*（迁移计划 §2.1：app/ 管外观属性挂载）
// 启动恢复（main.ts 先于 mount 调用，避免首帧闪默认外观）+ 订阅 appearance.changed 跟随远端变化。

import {
  查外观设置,
  设外观设置,
  订阅外观变化,
  type 外观修改,
  type 外观状态,
} from "../services";

/** 把外观状态写到 <html> data-*；幂等（同值重写不触发变化，changed 事件重放无副作用）。
 *
 * 只挂三样：主题、材质、模式 —— 三者都是 CSS 选择器的依据。
 * keepOnBlur 不落 data-*：它是窗口行为（Rust 侧材质实现二选一），CSS 不关心。 */
export function 应用外观(状态: 外观状态): void {
  const 根 = document.documentElement;
  根.dataset.theme = 状态.theme;
  根.dataset.material = 状态.material;
  根.dataset.mode = 状态.mode;

  // 窗口材质由 Rust 侧落（appearance.set 命令内部应用，启动时也应用一次）：
  // 从前端调 setEffects 会走 DWM 系统背景，那条路失焦就退化成实色，已弃用。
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