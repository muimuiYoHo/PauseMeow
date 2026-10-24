<template>
  <!-- 标题栏喵 三个窗口按钮自绘（系统 Snap Layouts 在 Tauri 上拿不到，
       原因与实测证据见 src-tauri/src/platform/window_frame.rs 的模块文档）。
       最小化/最大化/还原的动画仍是系统的：底层走 ShowWindow。 -->
  <header class="标题栏">
    <AppIcon class="图标" />
    <span class="标题">PauseMeow</span>
    <div class="拖拽区"></div>
    <div class="按钮组">
      <button type="button" class="窗口按钮" :title="文案('app.titlebar.minimize')" :aria-label="文案('app.titlebar.minimize')" @click="最小化">
        <IconMinimize />
      </button>
      <button type="button" class="窗口按钮" :title="已最大化 ? 文案('app.titlebar.restore') : 文案('app.titlebar.maximize')" :aria-label="已最大化 ? 文案('app.titlebar.restore') : 文案('app.titlebar.maximize')" @click="切换最大化">
        <IconRestore v-if="已最大化" />
        <IconMaximize v-else />
      </button>
      <button type="button" class="窗口按钮 关闭" :title="文案('app.titlebar.close')" aria-label="关闭" @click="关闭">
        <IconClose />
      </button>
    </div>
  </header>
</template>

<script setup lang="ts">
import { onMounted, onUnmounted, ref } from "vue";
import AppIcon from "./应用图标.vue";
import IconMinimize from "./图标/最小化.vue";
import IconMaximize from "./图标/最大化.vue";
import IconRestore from "./图标/还原.vue";
import IconClose from "./图标/关闭.vue";
import 文案 from "../app/i18n";
import {
  最小化 as 最小化窗口,
  切换最大化 as 切换最大化窗口,
  关闭 as 关闭窗口,
  查已最大化,
  订阅最大化变化,
  type 取消订阅,
} from "../platform/window";

/** 是否已最大化：决定画「还原」还是「最大化」图标 */
const 已最大化 = ref(false);
let 取消们: 取消订阅[] = [];

const 最小化 = 最小化窗口;
const 切换最大化 = 切换最大化窗口;
const 关闭 = 关闭窗口;

onMounted(async () => {
  已最大化.value = await 查已最大化();
  取消们 = [await 订阅最大化变化((值) => (已最大化.value = 值))];
});

onUnmounted(() => {
  取消们.forEach((取消) => 取消());
});
</script>

<style scoped>
.标题栏 {
  display: flex;
  align-items: center;
  flex-shrink: 0;
  height: var(--标题栏高);
  padding-left: var(--sp-4);
  /* 不铺底色：整窗透明，配色由页面手动填（要恢复就写 background-color: var(--c-titlebar-bg);） */
  background-color: transparent;
  user-select: none;
}

.图标 {
  width: 16px;
  height: 16px;
  margin-right: var(--sp-3);
}

.标题 {
  font-size: var(--fs-caption);
  color: var(--c-text-primary);
  white-space: nowrap;
}

/* 空白区负责拖动窗口；-webkit-app-region 由 Tauri 转成系统拖拽 */
.拖拽区 {
  flex: 1;
  height: 100%;
  -webkit-app-region: drag;
  app-region: drag;
}

.按钮组 {
  display: flex;
  height: 100%;
  flex-shrink: 0;
}

/* 按钮宽高与 platform/window_frame.rs 的 按钮宽/标题栏高 对齐（46 x 32 逻辑像素） */
.窗口按钮 {
  display: flex;
  justify-content: center;
  align-items: center;
  width: var(--按钮宽);
  height: 100%;
  padding: 0;
  border: none;
  background: transparent;
  color: var(--c-text-primary);
  cursor: default;
  transition: background-color 0.1s;
  -webkit-app-region: no-drag;
  app-region: no-drag;
}

.窗口按钮:hover {
  background-color: var(--c-hover);
}

.窗口按钮:active {
  background-color: var(--c-hover-strong);
}

.窗口按钮.关闭:hover {
  background-color: var(--c-danger);
  color: var(--c-on-accent);
}
</style>