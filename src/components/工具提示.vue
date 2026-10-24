<template>
  <!-- 气泡提示喵 纯 CSS 悬停/聚焦显示（无 JS 定位，P0 用途：控件旁补充说明）；
       气泡常驻 DOM、只切可见性，测试可直接断言内容 -->
  <span class="锚点">
    <span class="触发">
      <slot />
    </span>
    <span class="气泡" role="tooltip">{{ 内容 }}</span>
  </span>
</template>

<script setup lang="ts">
defineProps<{
  /** 气泡内容（纯文本） */
  内容: string;
}>();
</script>

<style scoped>
.锚点 {
  position: relative;
  display: inline-flex;
}
.气泡 {
  position: absolute;
  bottom: calc(100% + 6px);
  left: 50%;
  z-index: 20;
  padding: var(--sp-2) var(--sp-4);
  border: var(--bw-thin) solid var(--c-border);
  border-radius: var(--r-sm);
  background-color: var(--c-panel-bg);
  color: var(--c-text-primary);
  font-size: var(--fs-caption);
  line-height: var(--lh-caption);
  white-space: nowrap;
  opacity: 0;
  visibility: hidden;
  transform: translateX(-50%);
  pointer-events: none;
  transition: opacity 0.12s;
}
.触发:hover + .气泡,
.触发:focus-within + .气泡 {
  opacity: 1;
  visibility: visible;
}
</style>
