// 图标图标样式喵 只供 api/图标.ts 调用，查表与拼变量是模块私有
import { 页面图标, 检查是不是谷歌图标 } from '../../assets/图标/谷歌图标库';

/** 开发期同名只警告一次 */
const 已警告 = new Set<string>();

function 查图标变量声明(图标名称: string): Record<string, string> | null {
  const 图标库中实际名称 = 检查是不是谷歌图标(图标名称)
    ? 图标名称 : 图标名称.endsWith('_激活')
      ? 图标名称.slice(0, -'_激活'.length) : 图标名称;
  if (!检查是不是谷歌图标(图标库中实际名称)) return null;
  // 名字会被 url() 当相对路径请求，mask 404 后图标空白，必须用查表后的 URI
  return { '--图标': `url("${页面图标[图标库中实际名称]}")` };
}

/** 名字 → CSS 变量对象；未注册 null，调用方据此走占位 */
export function 获取图标(图标名称: string): Record<string, string> | null {
  const 图标样式 = 查图标变量声明(图标名称);
  if (!图标样式 && import.meta.env.DEV && !已警告.has(图标名称)) {
    已警告.add(图标名称);
    console.warn(`[图标] 未注册：${图标名称}`);
  }
  return 图标样式;
}