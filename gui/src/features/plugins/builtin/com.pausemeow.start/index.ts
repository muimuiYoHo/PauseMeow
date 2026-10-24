// 开始页插件入口喵 page:start 槽的默认提供者（迁移计划 §3.5：内置插件 = plugin.json + index.ts）
//
// P0 承接既有开始页实现（版本显示 + ping 自检，T0-05/T0-06 验收项不回退）；
// P1 页面插件化时在此替换为插件自己的页面实现（清单不用动）。
// default 导出 = 插件页面根组件（registry 按 default 导出装配，见 ../registry.ts）。
export { default } from "../../../start/StartPage.vue";
