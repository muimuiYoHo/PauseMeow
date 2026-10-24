<template>
  <!-- 页签喵 一排切换签（role=tablist/tab）；选中态与侧导航同语言（hover-strong 底） -->
  <div class="页签组" role="tablist">
    <button
      v-for="项 in 页签"
      :key="项.键"
      type="button"
      role="tab"
      class="页签"
      :class="{ '选中': 项.键 === 值 }"
      :aria-selected="项.键 === 值"
      @click="值 = 项.键"
    >
      {{ 项.标签 }}
    </button>
  </div>
</template>

<script setup lang="ts">
const 值 = defineModel<string>({ required: true });

defineProps<{
  /** 页签表：键 = 选中值，标签 = 展示文字 */
  页签: { 键: string; 标签: string }[];
}>();
</script>

<style scoped>
.页签组 {
  display: flex;
  align-items: center;
  gap: var(--sp-1);
  border-bottom: var(--bw-thin) solid var(--c-line);
}
.页签 {
  padding: var(--sp-3) var(--sp-5);
  border: none;
  border-radius: var(--r-sm);
  background: transparent;
  color: var(--c-text-secondary);
  font-family: inherit;
  font-size: var(--fs-body);
  line-height: var(--lh-body);
  cursor: pointer;
  transition: background-color 0.12s, color 0.12s;
}
.页签:hover {
  background-color: var(--c-hover);
  color: var(--c-text-primary);
}
.页签:focus-visible {
  outline: var(--bw-thin) solid var(--c-accent);
  outline-offset: -2px;
}
.页签.选中 {
  background-color: var(--c-hover-strong);
  color: var(--c-text-primary);
  font-weight: var(--fw-semibold);
}
</style>
