<template>
  <!-- 渲染正常走插槽；捕获到后代渲染/钩子异常 → 就地换回退占位（宿主壳照常，插件.md §4.5） -->
  <template v-if="!错误">
    <slot />
  </template>
  <div v-else class="隔离" data-testid="插件错误边界">
    <PanelHeader :标题="文案('plugins.boundary.title')" />
    <EmptyState
      class="空态"
      :标题="文案('plugins.boundary.title')"
      :提示="`${隔离名}：${文案('plugins.boundary.hint')}`"
    />
    <div class="操作">
      <Button @click="重试">{{ 文案("plugins.boundary.retry") }}</Button>
    </div>
  </div>
</template>

<script setup lang="ts">
// ErrorBoundary喵 插件渲染异常隔离（T0-07；插件.md §4.5、安全.md §5）
// errorCaptured 返回 false = 就地处理、不再向全局 errorHandler 传播 → 宿主不崩。
// 重试 = 清掉错误让插槽内容重新挂载（新实例重新 setup，不保留出错现场）。
import { onErrorCaptured, ref } from "vue";
import 文案 from "../../app/i18n";
import PanelHeader from "../../components/PanelHeader.vue";
import EmptyState from "../../components/EmptyState.vue";
import Button from "../../components/Button.vue";

defineProps<{ 隔离名: string }>();

const 错误 = ref<unknown>(null);

onErrorCaptured((错误值) => {
  错误.value = 错误值;
  return false;
});

function 重试(): void {
  错误.value = null;
}
</script>

<style scoped>
.隔离 {
  display: flex;
  flex-direction: column;
  flex: 1;
  min-width: 0;
  min-height: 0;
}
.空态 {
  flex: 1;
}
.操作 {
  display: flex;
  justify-content: center;
  padding: 0 16px 16px;
}
</style>
