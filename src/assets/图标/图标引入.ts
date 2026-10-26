import 打开文件夹 from "./FolderOpen.svg";
import 打开左面板 from "./LeftPanelOpen.svg";
import 打开右面板 from "./RightPanelOpen.svg";
import 添加圆圈 from "./AddCircle.svg";

export {
  打开文件夹,
  打开右面板,
  打开左面板,
  添加圆圈,
};

export const 页面图标 = {
  "打开文件夹": 打开文件夹,
  "展开侧边栏": 打开左面板,
  "收回侧边栏": 打开右面板,
  "新建项目": 添加圆圈,
} as const;

export type 页面图标名称 = keyof typeof 页面图标;

export default 页面图标;