<template>
  <!-- 基础按钮喵 P0 只承载变体外观与禁用态；点击走原生事件冒泡，使用方直接 @click -->
  <button type="button" class="按钮" :class="变体" :disabled="禁用">
    <slot />
  </button>
</template>

<script setup lang="ts">
// 基础按钮喵 变体缺省 secondary；样式全走 appearance 语义 token（外观.md §2）；
// v-model/modelValue 等 Vue 协议名保留英文，其余 prop 中文（编码.md §1）
withDefaults(
  defineProps<{
    /** 视觉变体：primary 品牌强调 / secondary 常规 / danger 危险 */
    变体?: "primary" | "secondary" | "danger";
    /** 禁用态（不响应点击） */
    禁用?: boolean;
  }>(),
  { 变体: "secondary", 禁用: false },
);
</script>

<style scoped>
.按钮 {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  gap: var(--sp-3);
  padding: var(--sp-2) var(--sp-5);
  border: var(--bw-thin) solid transparent;
  border-radius: var(--r-sm);
  font-family: inherit;
  font-size: var(--fs-body);
  line-height: var(--lh-body);
  font-weight: var(--fw-regular);
  cursor: pointer;
  user-select: none;
  transition: background-color 0.12s, border-color 0.12s, color 0.12s, opacity 0.12s;
}
.按钮:focus-visible {
  outline: var(--bw-thin) solid var(--c-accent);
  outline-offset: 2px;
}
.按钮:disabled {
  opacity: 0.5;
  cursor: default;
}
.按钮.secondary {
  background-color: var(--c-control-bg);
  border-color: var(--c-border);
  color: var(--c-text-primary);
}
.按钮.secondary:hover:not(:disabled) {
  background-color: var(--c-surface-hover);
  border-color: var(--c-group-border);
}
.按钮.primary {
  background-color: var(--c-accent);
  color: var(--c-on-accent);
}
.按钮.primary:hover:not(:disabled) {
  opacity: 0.9;
}
.按钮.danger {
  background-color: var(--c-danger);
  color: var(--c-on-accent);
}
.按钮.danger:hover:not(:disabled) {
  opacity: 0.9;
}
</style>
