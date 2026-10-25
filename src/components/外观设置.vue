<template>
  <!-- 外观设置喵 标题栏右上角的两个设置：主题（含跟随系统）与高级材质。
       为什么只留两项：材质明暗跟随主题（否则浅色材质叠深色配色会发灰），
       「保持焦点透明」「探索/简洁」不是在用户侧该做的选择。 -->
  <div class="外观设置" ref="容器">
    <button
      type="button"
      class="入口"
      :class="{ 打开: 展开 }"
      title="外观设置"
      aria-label="外观设置"
      :aria-expanded="展开"
      @click="展开 = !展开"
    >
      外观
    </button>

    <div v-if="展开" class="面板" role="dialog" aria-label="外观设置">
      <div class="组">
        <span class="组名">主题</span>
        <div class="选项组">
          <button
            v-for="项 in 主题选项"
            :key="项.值"
            type="button"
            class="选项"
            :class="{ 选中: 状态.theme === 项.值 }"
            @click="设({ theme: 项.值 })"
          >{{ 项.名 }}</button>
        </div>
      </div>

      <div class="组">
        <span class="组名">高级材质</span>
        <div class="选项组">
          <button
            v-for="项 in 材质选项"
            :key="项.值"
            type="button"
            class="选项"
            :class="{ 选中: 状态.material === 项.值 }"
            @click="设({ material: 项.值 })"
          >{{ 项.名 }}</button>
        </div>
      </div>
    </div>
  </div>
</template>

<script setup lang="ts">
import { onMounted, onUnmounted, ref } from "vue";
import { 恢复外观, 改外观 } from "../app/appearance";
import type { 外观修改, 外观状态, 主题值, 材质值 } from "../services";

/** 当前外观：theme 是用户选择（可能是 auto），resolvedTheme 是 Rust 给的生效值 */
const 状态 = ref<外观状态>({ theme: "light", resolvedTheme: "light", material: "acrylic" });
const 展开 = ref(false);
const 容器 = ref<HTMLElement | null>(null);

const 主题选项: { 值: 主题值; 名: string }[] = [
  { 值: "light", 名: "浅色" },
  { 值: "dark", 名: "深色" },
  { 值: "auto", 名: "跟随系统" },
];
/** 材质对外只露两个名字：acrylic=探索（材质更明显）、mica=简洁（取自壁纸，更安静） */
const 材质选项: { 值: 材质值; 名: string }[] = [
  { 值: "acrylic", 名: "探索" },
  { 值: "mica", 名: "简洁" },
];

/** 改一项：Rust 侧持久化 + 落材质 + 广播，应答即归一后的状态 */
async function 设(修改: 外观修改): Promise<void> {
  try {
    状态.value = await 改外观(修改);
  } catch (错误) {
    console.warn("外观设置失败", 错误);
  }
}

function 点外面(事件: MouseEvent) {
  if (!展开.value) return;
  if (容器.value && !容器.value.contains(事件.target as Node)) 展开.value = false;
}
function 按键盘(事件: KeyboardEvent) {
  if (事件.key === "Escape") 展开.value = false;
}

onMounted(async () => {
  try {
    状态.value = await 恢复外观();
  } catch (错误) {
    console.warn("读取外观失败", 错误);
  }
  document.addEventListener("mousedown", 点外面);
  document.addEventListener("keydown", 按键盘);
});

onUnmounted(() => {
  document.removeEventListener("mousedown", 点外面);
  document.removeEventListener("keydown", 按键盘);
});
</script>

<style scoped>
.外观设置 {
  position: relative;
  display: flex;
  align-items: center;
  height: 100%;
}

.入口 {
  height: 100%;
  padding: 0 var(--间距-小);
  border: none;
  background: transparent;
  color: var(--文字-主);
  font-size: var(--字号-小);
  cursor: default;
  -webkit-app-region: no-drag;
  app-region: no-drag;
}
.入口:hover,
.入口.打开 {
  background-color: var(--标题栏-窗口控件-悬停);
}

.面板 {
  position: absolute;
  top: 100%;
  right: 0;
  z-index: 20;
  display: flex;
  flex-direction: column;
  gap: var(--间距-小);
  min-width: 208px;
  padding: var(--间距-小);
  background-color: var(--面板-背景);
  border: 1px solid var(--面板-描边);
  border-radius: 6px;
  color: var(--文字-主);
  font-size: var(--字号-小);
  -webkit-app-region: no-drag;
  app-region: no-drag;
}

.组 {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: var(--间距-小);
}

.组名 {
  opacity: 0.7;
}

.选项组 {
  display: flex;
  gap: 2px;
}

.选项 {
  padding: 2px 6px;
  border: none;
  border-radius: 4px;
  background: transparent;
  color: inherit;
  font-size: inherit;
  cursor: default;
}
.选项:hover {
  background-color: var(--条目-悬停);
}
.选项.选中 {
  background-color: var(--条目-悬停);
  font-weight: 600;
}
</style>
