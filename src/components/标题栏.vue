<template>
  <!-- 标题栏喵 拖拽 + 最小化/最大化/关闭 + 外观入口占位（骨架取自喵番 标题栏.vue，去业务） -->
  <div class="标题栏" :class="{ '已最大化': 已最大化 }">
    <img class="图标" src="../assets/app-icon.svg" alt="" />
    <span class="标题">PauseMeow</span>
    <div class="拖拽区域" @dblclick="切换最大化"></div>
    <div class="控件区">
      <AppearanceMenu />
      <button
        type="button"
        class="按钮"
        :title="文案('app.titlebar.minimize')"
        :aria-label="文案('app.titlebar.minimize')"
        @click="最小化"
      >
        <IconMinimize />
      </button>
      <button
        type="button"
        class="按钮"
        :title="已最大化 ? 文案('app.titlebar.restore') : 文案('app.titlebar.maximize')"
        :aria-label="已最大化 ? 文案('app.titlebar.restore') : 文案('app.titlebar.maximize')"
        @click="切换最大化"
      >
        <IconRestore v-if="已最大化" />
        <IconMaximize v-else />
      </button>
      <button type="button" class="按钮 关闭" aria-label="关闭" @click="关闭">
        <IconClose />
      </button>
    </div>
  </div>
</template>

<script setup lang="ts">
// 窗口控制走 platform/window.ts（组件不直接 import @tauri-apps/api）
import { onMounted, onUnmounted, ref } from "vue";
import 文案 from "../app/i18n";
import {
  关闭 as 关闭窗口,
  最小化 as 最小化窗口,
  切换最大化 as 切换最大化窗口,
  查已最大化,
  订阅窗口变化,
} from "../platform/window";
import IconMinimize from "./图标/最小化.vue";
import IconMaximize from "./图标/最大化.vue";
import IconRestore from "./图标/恢复.vue";
import IconClose from "./图标/关闭.vue";
import AppearanceMenu from "./外观菜单.vue";

const 已最大化 = ref(false);
let 取消订阅: (() => void) | null = null;

// 模板用名 = platform 函数重导出（模板只能见到 <script setup> 顶层绑定）
const 最小化 = 最小化窗口;
const 切换最大化 = 切换最大化窗口;
const 关闭 = 关闭窗口;

onMounted(async () => {
  已最大化.value = await 查已最大化();
  取消订阅 = await 订阅窗口变化(async () => {
    已最大化.value = await 查已最大化();
  });
});
onUnmounted(() => {
  取消订阅?.();
});
</script>

<style scoped>
.标题栏 {
  display: flex;
  align-items: center;
  height: 32px;
  width: 100%;
  flex-shrink: 0;
  user-select: none;
  background-color: var(--c-titlebar-bg);
  border-bottom: var(--bw-thin) solid var(--c-border);
}
.图标 {
  height: 20px;
  width: 20px;
  margin: 0 var(--sp-3);
}
.标题 {
  font-size: var(--fs-caption);
  color: var(--c-text-primary);
  white-space: nowrap;
}
.拖拽区域 {
  flex: 1;
  height: 100%;
  -webkit-app-region: drag;
  app-region: drag;
}
.控件区 {
  display: flex;
  align-items: stretch;
  height: 100%;
  -webkit-app-region: no-drag;
  app-region: no-drag;
}
.按钮 {
  display: flex;
  justify-content: center;
  align-items: center;
  gap: var(--sp-2);
  min-width: 46px;
  height: 100%;
  padding: 0 var(--sp-4);
  border: none;
  background: transparent;
  color: var(--c-text-secondary);
  font-size: var(--fs-caption);
  cursor: pointer;
  transition: background-color 0.12s, color 0.12s;
}
.按钮:hover {
  background-color: var(--c-hover);
  color: var(--c-text-primary);
}
.按钮.关闭:hover {
  background-color: var(--c-danger);
  color: var(--c-on-accent);
}
</style>