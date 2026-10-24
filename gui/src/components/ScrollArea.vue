<template>
  <!-- 滚动区喵 统一滚动条外观（webkit 伪元素 + 标准 scrollbar-*）；布局交给使用方 -->
  <div class="滚动区">
    <slot />
  </div>
</template>

<script setup lang="ts">
// 滚动区喵 纯容器：颜色走语义 token（轨道透明、滑块描边色），P0 不做虚拟滚动
</script>

<style scoped>
.滚动区 {
  overflow: auto;
  scrollbar-width: thin;
  scrollbar-color: var(--c-border) transparent;
}
.滚动区::-webkit-scrollbar {
  width: 10px;
  height: 10px;
}
.滚动区::-webkit-scrollbar-track {
  background: transparent;
}
.滚动区::-webkit-scrollbar-thumb {
  border-radius: var(--r-sm);
  background-color: var(--c-border);
}
.滚动区::-webkit-scrollbar-thumb:hover {
  background-color: var(--c-line);
}
.滚动区::-webkit-scrollbar-corner {
  background: transparent;
}
</style>
