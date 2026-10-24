<template>
  <!-- 下拉选择喵 原生 select 保键盘/读屏行为，只换皮肤；v-model 协议名保留 -->
  <select v-model="值" class="下拉框" :disabled="禁用">
    <option v-for="项 in 选项" :key="项.值" :value="项.值">{{ 项.标签 }}</option>
  </select>
</template>

<script setup lang="ts">
const 值 = defineModel<string>({ default: "" });

withDefaults(
  defineProps<{
    /** 选项表（原生 option） */
    选项: { 值: string; 标签: string }[];
    禁用?: boolean;
  }>(),
  { 禁用: false },
);
</script>

<style scoped>
.下拉框 {
  min-width: 0;
  padding: var(--sp-2) var(--sp-4);
  border: var(--bw-thin) solid var(--c-border);
  border-radius: var(--r-sm);
  background-color: var(--c-control-bg);
  color: var(--c-text-primary);
  font-family: inherit;
  font-size: var(--fs-body);
  line-height: var(--lh-body);
  cursor: pointer;
  transition: border-color 0.12s, background-color 0.12s;
}
.下拉框:hover:not(:disabled) {
  border-color: var(--c-group-border);
}
.下拉框:focus {
  outline: none;
  border-color: var(--c-accent);
}
.下拉框:disabled {
  opacity: 0.5;
  cursor: default;
}
</style>
