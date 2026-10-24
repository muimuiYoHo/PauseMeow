// 插件契约类型喵 宿主与插件之间的稳定面（T0-07；插件.md §1.1、迁移计划 §3.5）
//
// 命名沿用 P0任务卡 T0-07：PluginContext / PagePlugin / PanelPlugin。
// 这些类型是插件 API 的公开契约：扩字段只加不改（插件.md §9 的 apiVersion 兼容承诺）。
import type { Component } from "vue";

/**
 * 插件运行上下文：宿主交给插件实例的受控面（插件.md §6：一切经宿主 facade，不给系统能力）。
 * v1 空壳：只有身份与版本；命令调用/事件订阅/数据目录随宿主 facade 任务扩充。
 * 实例由宿主在装载插件后构造并回填（pluginId 经清单校验，插件不可伪造他人 id）。
 */
export interface PluginContext {
  /** 插件 id（反向域名，与清单一致） */
  readonly pluginId: string;
  /** 宿主插件 API 版本；清单 apiVersion 必须 ≤ 此值才被加载 */
  readonly apiVersion: number;
}

/** 页面插件：为 page:* 插槽提供整页实现；宿主渲染时包 ErrorBoundary（渲染异常不崩宿主）。 */
export interface PagePlugin {
  /** 宿主插槽，如 "page:start"（必须在宿主已声明插槽表内，registry 校验） */
  readonly slot: string;
  /** 页面根组件（入口模块的 default 导出） */
  readonly component: Component;
}

/** 面板插件：为 panel:* 插槽提供面板实现（P1 面板插件化时接入宿主渲染点）。 */
export interface PanelPlugin {
  /** 宿主插槽，如 "panel:properties" */
  readonly slot: string;
  /** 面板根组件（入口模块的 default 导出） */
  readonly component: Component;
}

/** 内置插件清单（plugin.json v1）。字段全集 = 迁移计划 §3.5，多字段/缺字段都拒（registry 校验）。 */
export interface 插件清单 {
  /** 反向域名，全局唯一；内置插件还必须与目录名 builtin/<id>/ 一致 */
  readonly id: string;
  /** 显示名（内置插件随宿主文案表；外部插件自带文案） */
  readonly name: string;
  /** 插件自身版本（语义化 x.y.z） */
  readonly version: string;
  /** 所需宿主 API 版本；> 宿主API版本 即拒绝 */
  readonly apiVersion: number;
  /** 插件形态：page | panel | tool | settings | component */
  readonly kind: string;
  /** 入口文件；内置插件编译期静态打包，只允许 "index.ts" */
  readonly entry: string;
  /** 声明填充的宿主插槽（page:* 与 panel:*，必须在宿主插槽表内） */
  readonly slots: readonly string[];
  /** 声明调用的宿主命令（只能声明 facade 已存在的命令） */
  readonly commands: readonly string[];
  /** 声明订阅的宿主事件（只能订阅已声明事件） */
  readonly events: readonly string[];
  /** 声明的能力（插件.md §6.1；未声明调用一律拒绝并记日志） */
  readonly capabilities: readonly string[];
  /** 依赖的其他插件 id（必须指向已登记插件） */
  readonly dependencies: readonly string[];
}

/** 单份清单校验结果：错误们一次列全（可读性：一次修完，不挤牙膏）。 */
export type 清单校验结果 =
  | { readonly 通过: true; readonly 清单: 插件清单 }
  | { readonly 通过: false; readonly 错误们: readonly string[] };
