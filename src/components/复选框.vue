<template>
  <!-- 复选框喵 原生 checkbox + accent-color 换肤，保键盘/读屏行为；v-model 协议名保留 -->
  <label class="复选框" :class="{ '禁用态': 禁用 }">
    <input v-model="选中" type="checkbox" class="原生框" :disabled="禁用" />
    <span v-if="标签" class="文字">{{ 标签 }}</span>
  </label>
</template>

<script setup lang="ts">
const 选中 = defineModel<boolean>({ default: false });

withDefaults(
  defineProps<{
    /** 右侧说明文字（可省略，只留方块） */
    标签?: string;
    禁用?: boolean;
  }>(),
  { 标签: undefined, 禁用: false },
);
</script>

<style scoped>
.复选框 {
  display: inline-flex;
  align-items: center;
  gap: var(--sp-3);
  cursor: pointer;
  user-select: none;
}
.复选框.禁用态 {
  opacity: 0.5;
  cursor: default;
}
.原生框 {
  width: 14px;
  height: 14px;
  margin: 0;
  accent-color: var(--c-accent);
  cursor: inherit;
}
.原生框:focus-visible {
  outline: var(--bw-thin) solid var(--c-accent);
  outline-offset: 2px;
}
.文字 {
  color: var(--c-text-primary);
  font-size: var(--fs-body);
  line-height: var(--lh-body);
}
</style>
