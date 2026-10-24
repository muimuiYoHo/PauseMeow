<template>
  <!-- 文本输入喵 单行文本框；v-model 用 Vue 协议名 modelValue，其余 prop 中文 -->
  <input
    v-model="值"
    type="text"
    class="输入框"
    :class="{ '无效': 无效 }"
    :placeholder="占位"
    :disabled="禁用"
    :aria-invalid="无效 || undefined"
  />
</template>

<script setup lang="ts">
const 值 = defineModel<string>({ default: "" });

withDefaults(
  defineProps<{
    /** 空值占位提示 */
    占位?: string;
    禁用?: boolean;
    /** 校验失败态：描边转危险红（由使用方给判定，组件不做业务校验） */
    无效?: boolean;
  }>(),
  { 占位: undefined, 禁用: false, 无效: false },
);
</script>

<style scoped>
.输入框 {
  min-width: 0;
  padding: var(--sp-2) var(--sp-4);
  border: var(--bw-thin) solid var(--c-border);
  border-radius: var(--r-sm);
  background-color: var(--c-control-bg);
  color: var(--c-text-primary);
  font-family: inherit;
  font-size: var(--fs-body);
  line-height: var(--lh-body);
  transition: border-color 0.12s, background-color 0.12s;
}
.输入框::placeholder {
  color: var(--c-text-secondary);
}
.输入框:hover:not(:disabled) {
  border-color: var(--c-group-border);
}
.输入框:focus {
  outline: none;
  border-color: var(--c-accent);
}
.输入框:disabled {
  opacity: 0.5;
  cursor: default;
}
.输入框.无效,
.输入框.无效:focus {
  border-color: var(--c-danger);
}
</style>
