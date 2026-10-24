<template>
  <!-- 应用壳喵 标题栏 + 左导航 + 路由页（T0-05 轻量路由；T0-07 起 start 页走插件槽 page:start） -->
  <div class="壳">
    <TitleBar />
    <div class="主体">
      <SideNav />
      <PluginPageSlot v-if="插件槽位" :槽名="插件槽位" />
      <component v-else :is="页面组件" />
    </div>
  </div>
</template>

<script setup lang="ts">
// 页面组装喵 已插件化的页走 插件页槽位（registry 解析 + ErrorBoundary 隔离），
// 其余页保持静态 import（无需异步分包）；P1 页面插件化时逐页迁入槽位表（迁移计划 §3.5）。
import { computed, type Component } from "vue";
import TitleBar from "./components/标题栏.vue";
import SideNav from "./components/侧边导航.vue";
import WorkPage from "./features/工作页/工作标签页.vue";
import ExportPage from "./features/导出页/导出标签页.vue";
import SettingsPage from "./features/设置/设置页.vue";
import PluginsPage from "./features/插件/插件页面.vue";
import LogsPage from "./features/日志系统/日志页.vue";
import PluginPageSlot from "./features/插件/插件页面槽.vue";
import { 取当前页, type 页面键 } from "./app/router";

/** 已插件化页面：页面键 → 宿主插槽（T0-07 只接 start；禁用后该页内容不可达，见 PluginPageSlot） */
const 插件页槽位: Partial<Record<页面键, string>> = { start: "page:start" };

/** 未插件化页面的键 → 组件映射（P1 全部页面插件化后整表删除） */
const 页面映射: Partial<Record<页面键, Component>> = {
  work: WorkPage,
  export: ExportPage,
  settings: SettingsPage,
  plugins: PluginsPage,
  logs: LogsPage,
};

const 当前页 = 取当前页();
const 插件槽位 = computed(() => 插件页槽位[当前页.value]);
const 页面组件 = computed(() => 页面映射[当前页.value]);
</script>

<style scoped>
.壳 {
  display: flex;
  flex-direction: column;
  height: 100vh;
  /* 壳层底色：mui 风格下 scrim 由 body 铺，这里用不透明窗底色承托内容；
     windows 风格下 body 的 scrim 被置 transparent，由系统材质画底，这里同样用窗底色。
     两者都需要——否则窗口在未加载完/材质不可用时是透的。 */
  background-color: var(--c-window-bg);
  color: var(--c-text-primary);
}
.主体 {
  display: flex;
  flex: 1;
  min-height: 0;
}
</style>