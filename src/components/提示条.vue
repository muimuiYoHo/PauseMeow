<template>
  <!-- 提示条喵 轻量非阻塞提示（纯呈现，显隐与位置由使用方控制）；role=status 供读屏播报 -->
  <div class="提示条" :class="色调" role="status">
    <span class="点" aria-hidden="true"></span>
    <span class="文字">{{ 消息 }}</span>
  </div>
</template>

<script setup lang="ts">
withDefaults(
  defineProps<{
    /** 提示内容 */
    消息: string;
    /** 色调：info 主题青点 / error 危险红点+红字 */
    色调?: "info" | "error";
  }>(),
  { 色调: "info" },
);
</script>

<style scoped>
.提示条 {
  display: inline-flex;
  align-items: center;
  gap: var(--sp-4);
  padding: var(--sp-4) var(--sp-5);
  border: var(--bw-thin) solid var(--c-border);
  border-radius: var(--r-md);
  background-color: var(--c-panel-bg);
}
.点 {
  width: 8px;
  height: 8px;
  border-radius: var(--r-sm);
  background-color: var(--c-accent);
}
.文字 {
  color: var(--c-text-primary);
  font-size: var(--fs-body);
  line-height: var(--lh-body);
}
.提示条.error .点 {
  background-color: var(--c-danger);
}
.提示条.error .文字 {
  color: var(--c-danger);
}
</style>
