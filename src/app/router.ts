// 路由喵 页面键定义与当前页单例；页面映射由 App.vue 组装（UI 已清空，待你重写）。
// 取舍：Tauri 无边框壳没有 URL/前进后退诉求，自研 ref 单例即可，
// 不引 vue-router（编码.md 禁止项 9：不为一次性需求新增依赖）。
import { ref, type Ref } from "vue";

export type 页面键 = "start" | "work" | "export" | "settings" | "plugins" | "logs";

/** 当前页（模块级单例；App 与导航共享同一份） */
const 当前页 = ref<页面键>("start");

/** 当前页（只读访问；改页走 切换页面） */
export function 取当前页(): Ref<页面键> {
  return 当前页;
}

/** 切页；同值重复切换幂等 */
export function 切换页面(键: 页面键): void {
  当前页.value = 键;
}
