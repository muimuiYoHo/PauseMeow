// 文案表加载喵 zh-CN 唯一语言（编码.md：UI 文案不散落代码）
import zhCN from "./text/UI/中文.json";

type 文案树 = Record<string, Record<string, Record<string, string>>>;

const 表: 文案树 = zhCN as 文案树;

/** 取 页面.组件.含义 三级键；缺键返回键名本身，便于发现漏配。 */
export function 文案(键: string): string {
  const [页面, 组件, 含义] = 键.split(".");
  const 值 = 表[页面]?.[组件]?.[含义];
  return 值 ?? 键;
}

export default 文案;
