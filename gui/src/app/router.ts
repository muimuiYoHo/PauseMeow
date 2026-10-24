// 轻量路由喵 左导航 → 占位页切换（T0-05）。取舍：Tauri 无边框壳没有 URL/前进后退诉求，
// 自研 ref 单例即可，不引 vue-router（编码.md 禁止项 9：不为一次性需求新增依赖）；
// T0-07 插件页接入时在此扩「键 → 注册项」表，组件映射仍由 App.vue 组装。
import { ref, type Ref } from "vue";

export type 页面键 = "start" | "work" | "export" | "settings" | "plugins" | "logs";

/** 导航项：键 = 页面键；文案键 = zh-CN 三级键 */
export type 导航项 = { 键: 页面键; 文案键: string };

/** 侧栏顺序即此表顺序（文案沿用 app.shell.nav*，i18n 测试已钉住） */
export const 导航项们: readonly 导航项[] = [
  { 键: "start", 文案键: "app.shell.navStart" },
  { 键: "work", 文案键: "app.shell.navWork" },
  { 键: "export", 文案键: "app.shell.navExport" },
  { 键: "settings", 文案键: "app.shell.navSettings" },
  { 键: "plugins", 文案键: "app.shell.navPlugins" },
  { 键: "logs", 文案键: "app.shell.navLogs" },
] as const;

const 当前页 = ref<页面键>("start");

/** 当前页（模块级单例；App 与 SideNav 共享同一份） */
export function 取当前页(): Ref<页面键> {
  return 当前页;
}

/** 切页；同值重复切换幂等 */
export function 切换页面(键: 页面键): void {
  当前页.value = 键;
}
