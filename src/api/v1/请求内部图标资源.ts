// 图标 API 喵 组件获取图标的唯一入口，实现委托 shared/utils/获取图标
import { 获取图标 } from "../../shared/utils/获取图标";

/** 名字 → CSS 变量对象；未注册 null，调用方据此走占位 */
export function 获取内部图标资源(图标名称: string): Record<string, string> | null { return 获取图标(图标名称);}