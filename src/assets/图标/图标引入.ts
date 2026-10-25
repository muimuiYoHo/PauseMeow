import 打开文件夹 from "./Folder Open.svg";
import 打开右面板 from "./Left Panel Open.svg";
import 打开左面板 from "./Right Panel Open.svg";

export {
  打开文件夹,
  打开右面板,
  打开左面板,
};

export const 页面图标 = {
  "打开文件夹": 打开文件夹,
  "收回侧边栏": 打开右面板,
  "展开侧边栏": 打开左面板,
} as const;

export type 页面图标名称 = keyof typeof 页面图标;

export default 页面图标;