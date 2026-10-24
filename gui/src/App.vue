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
import TitleBar from "./components/TitleBar.vue";
import SideNav from "./components/SideNav.vue";
import WorkPage from "./features/work/WorkPage.vue";
import ExportPage from "./features/export/ExportPage.vue";
import SettingsPage from "./features/settings/SettingsPage.vue";
import PluginsPage from "./features/plugins/PluginsPage.vue";
import LogsPage from "./features/logs/LogsPage.vue";
import PluginPageSlot from "./features/plugins/PluginPageSlot.vue";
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
}
.主体 {
  display: flex;
  flex: 1;
  min-height: 0;
}
</style>
