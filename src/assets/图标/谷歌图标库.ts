import 打开文件夹 from "./folder_open_24dp_000000_FILL0_wght400_GRAD0_opsz24.svg";
import 打开文件夹_激活 from "./folder_open_24dp_000000_FILL1_wght400_GRAD0_opsz24.svg";
import 打开左面板 from "./left_panel_open_24dp_000000_FILL0_wght400_GRAD0_opsz24.svg";
import 打开右面板 from "./right_panel_open_24dp_000000_FILL0_wght400_GRAD0_opsz24.svg";
import 添加圆圈 from "./add_circle_24dp_000000_FILL0_wght400_GRAD0_opsz24.svg";
import 添加圆圈_激活 from "./add_circle_24dp_000000_FILL1_wght400_GRAD0_opsz24.svg";
import 扩展 from "./extension_24dp_000000_FILL0_wght400_GRAD0_opsz24.svg";
import 扩展_激活 from "./extension_24dp_000000_FILL0_wght400_GRAD0_opsz24.svg";
import 小工具 from "./widgets_24dp_000000_FILL0_wght400_GRAD0_opsz24.svg";
import 小工具_激活 from "./widgets_24dp_000000_FILL1_wght400_GRAD0_opsz24.svg";
import 家 from "./home_24dp_000000_FILL0_wght400_GRAD0_opsz24.svg";
import 家_激活 from "./home_24dp_000000_FILL1_wght400_GRAD0_opsz24.svg";
import 电脑 from "./computer_24dp_000000_FILL0_wght400_GRAD0_opsz24.svg";
import 电脑_激活 from "./computer_24dp_000000_FILL1_wght400_GRAD0_opsz24.svg";
import 保存视频帧 from "./video_frame_save_24dp_000000_FILL0_wght400_GRAD0_opsz24.svg";
import 已部署代码_激活 from "./deployed_code_24dp_1F1F1F_FILL1_wght400_GRAD0_opsz24.svg";
import 已部署代码 from "./deployed_code_24dp_1F1F1F_FILL0_wght400_GRAD0_opsz24.svg";
import 添加框 from "./add_box_24dp_1F1F1F_FILL0_wght400_GRAD0_opsz24.svg";
import 文件夹 from "./folder_24dp_1F1F1F_FILL0_wght400_GRAD0_opsz24.svg";
import 向下箭头 from "./arrow_downward_24dp_1F1F1F_FILL0_wght400_GRAD0_opsz24.svg";

export {
  打开文件夹,
  打开文件夹_激活,
  打开右面板,
  打开左面板,
  添加圆圈,
  添加圆圈_激活,
  扩展,
  扩展_激活,
  小工具,
  小工具_激活,
  家,
  家_激活,
  保存视频帧,
  电脑,
  电脑_激活,
  已部署代码,
  已部署代码_激活,
  添加框,
  文件夹,
  向下箭头,
};

export const 页面图标 = {
  打开文件夹: 打开文件夹,
  打开文件夹_激活: 打开文件夹_激活,
  展开侧边栏: 打开左面板,
  收回侧边栏: 打开右面板,
  新建项目: 添加圆圈,
  新建项目_激活: 添加圆圈_激活,
  插件: 扩展,
  插件_激活: 扩展_激活,
  设置: 小工具,
  设置_激活: 小工具_激活,
  开始: 家,
  开始_激活: 家_激活,
  工作: 电脑,
  工作_激活: 电脑_激活,
  导出: 保存视频帧,
  项目: 已部署代码,
  项目_激活: 已部署代码_激活,
  定向新建项目: 添加框,
  文件夹: 文件夹,
  向下箭头: 向下箭头,
} as const;

export type 页面图标名称 = keyof typeof 页面图标;

export default 页面图标;

/** 名字是否属于谷歌图标（渲染入口合并两库时用） */
export function 检查是不是谷歌图标(名: string): 名 is 页面图标名称 {
  return Object.prototype.hasOwnProperty.call(页面图标, 名);
}