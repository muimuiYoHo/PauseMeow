<template>
    <header class="标题栏">
        <div class="拖拽区"></div>
        <div class="功能菜单区">
            <button class="侧边栏开关" @click="切换侧边栏">
                <div class="图标" :style="获取图标(侧边栏已展开 ? '收回侧边栏' : '展开侧边栏')"></div>
            </button>
            <!-- <div>应用</div>
            <div>编辑</div>
            <AppearanceSettings /> -->
            <!-- 以后再说 -->
        </div>
        <div class="窗口行为控件">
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
import { 获取图标 } from "../shared/utils/获取图标";
import { onMounted, onUnmounted, ref } from "vue";
import IconMinimize from "./图标/最小化.vue";
import IconMaximize from "./图标/最大化.vue";
import IconRestore from "./图标/还原.vue";
import IconClose from "./图标/关闭.vue";
import 文案 from "../app/i18n";
const { 侧边栏已展开 = false } = defineProps<{ 侧边栏已展开?: boolean }>();
const 发出 = defineEmits<{ 切换侧边栏: [] }>();
const 切换侧边栏 = () => 发出("切换侧边栏");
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
<style lang="scss">
.标题栏 {
  position: fixed;
  top: 0;
  left: 0;
  display: flex;
  align-items: center;
  height: var(--标题栏-高);
  width: 100%;
  padding-left: var(--标题栏-外边距);
  background-color: var(--标题栏-背景);
}
.功能菜单区 {
    display: flex;
    height: 70%;
    gap: var(--菜单间距);
    color: var(--通用UI文本);
    z-index: 2;
    > * {
        height: 100%;
        transition: .3s;
        padding: var(--菜单按钮撑大) var(--菜单按钮撑宽);
        border-radius: var(--菜单按钮);
        -webkit-app-region: no-drag;
        app-region: no-drag;
        &:hover {
            background-color: var(--标题栏-窗口控件-悬停);
        }
    }
}
.侧边栏开关 {
    border: none;
    display: flex;
    align-items: center;
    justify-content: center;
    aspect-ratio: 1;
    background-color: transparent;
    padding: var(--菜单按钮撑大);
    -webkit-app-region: no-drag;
    app-region: no-drag;
    .图标 {
        height: 90%;
        aspect-ratio: 1;
        background-color: var(--通用UI文本);
        mask: var(--图标) center / contain no-repeat;
    }
}

/* 空白区负责拖动窗口；-webkit-app-region 由 Tauri 转成系统拖拽 */
.拖拽区 {
    position: absolute;
    top: 0;
    left: 0;
    width: 100%;
    height: 100%;
    -webkit-app-region: drag;
    app-region: drag;
    z-index: -1;
}

.窗口行为控件 {
  display: flex;
  height: 100%;
  flex-shrink: 0;
  margin-left: auto;
  button {
    height: 100%;
    aspect-ratio: 1;
    &:hover {
        background-color: var(--标题栏-窗口控件-悬停);
    }
  }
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
  color: var(--文字-主);
  cursor: default;
  transition: background-color 0.1s;
  -webkit-app-region: no-drag;
  app-region: no-drag;
}

.窗口按钮:active {
  background-color: var(--标题栏-窗口控件-点击);
}

.窗口按钮.关闭:hover {
  background-color: var(--标题栏-窗口控件-悬停-关闭);
  color: var(--标题栏-窗口控件图标-悬停-关闭);
}
</style>