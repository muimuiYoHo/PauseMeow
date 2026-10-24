<template>
  <!-- 面板头喵 面板标题条：左侧标题 + 右侧操作 slot；底部发丝分线 -->
  <header class="面板头">
    <h2 class="标题">{{ 标题 }}</h2>
    <div class="操作区">
      <slot />
    </div>
  </header>
</template>

<script setup lang="ts">
defineProps<{
  /** 面板标题 */
  标题: string;
}>();
</script>

<style scoped>
.面板头 {
  display: flex;
  align-items: center;
  gap: var(--sp-5);
  padding: var(--sp-4) var(--sp-6);
  border-bottom: var(--bw-thin) solid var(--c-line);
  flex-shrink: 0;
  user-select: none;
}
.标题 {
  margin: 0;
  color: var(--c-text-primary);
  font-size: var(--fs-subtitle);
  line-height: var(--lh-subtitle);
  font-weight: var(--fw-semibold);
}
.操作区 {
  display: flex;
  align-items: center;
  gap: var(--sp-4);
  margin-left: auto;
}
</style>
