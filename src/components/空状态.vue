<template>
  <!-- 空态喵 占位/无数据展示：菱形符号（0.4.0 菱形母题）+ 标题 + 提示 + 操作 slot -->
  <div class="空态">
    <span class="菱形" aria-hidden="true"></span>
    <p class="标题">{{ 标题 }}</p>
    <p v-if="提示" class="提示">{{ 提示 }}</p>
    <div v-if="$slots.default" class="操作">
      <slot />
    </div>
  </div>
</template>

<script setup lang="ts">
defineProps<{
  /** 空态主文案 */
  标题: string;
  /** 补充说明（可省略） */
  提示?: string;
}>();
</script>

<style scoped>
.空态 {
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: var(--sp-4);
  padding: var(--sp-7);
  user-select: none;
}
.菱形 {
  width: 10px;
  height: 10px;
  border: var(--bw-thin) solid var(--c-diamond);
  transform: rotate(45deg);
}
.标题 {
  margin: 0;
  color: var(--c-text-primary);
  font-size: var(--fs-body-lg);
  line-height: var(--lh-body-lg);
  font-weight: var(--fw-semibold);
}
.提示 {
  margin: 0;
  color: var(--c-text-secondary);
  font-size: var(--fs-caption);
  line-height: var(--lh-caption);
}
.操作 {
  margin-top: var(--sp-4);
}
</style>
