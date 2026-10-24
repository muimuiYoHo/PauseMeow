<template>
  <!-- 图标按钮喵 方形图标位；图标无文字，标签 prop 是唯一可访问名（aria-label + title） -->
  <button type="button" class="图标按钮" :disabled="禁用" :aria-label="标签" :title="标签">
    <slot />
  </button>
</template>

<script setup lang="ts">
withDefaults(
  defineProps<{
    /** 可访问名（读屏与悬停提示共用） */
    标签: string;
    禁用?: boolean;
  }>(),
  { 禁用: false },
);
</script>

<style scoped>
.图标按钮 {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 28px;
  height: 28px;
  padding: 0;
  border: none;
  border-radius: var(--r-sm);
  background: transparent;
  color: var(--c-text-secondary);
  cursor: pointer;
  transition: background-color 0.12s, color 0.12s;
}
.图标按钮:hover:not(:disabled) {
  background-color: var(--c-hover);
  color: var(--c-text-primary);
}
.图标按钮:focus-visible {
  outline: var(--bw-thin) solid var(--c-accent);
  outline-offset: 2px;
}
.图标按钮:disabled {
  opacity: 0.5;
  cursor: default;
}
</style>
