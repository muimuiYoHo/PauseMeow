<template>
  <!-- 进度条喵 数值缺省 = 不确定态（滑动动画）；进度颜色走 accent，轨道走交替底 -->
  <div
    class="进度条"
    role="progressbar"
    :aria-label="标签"
    :aria-valuemin="0"
    :aria-valuemax="100"
    :aria-valuenow="数值 !== undefined ? 收窄(数值) : undefined"
  >
    <div
      class="填充"
      :class="{ '不确定': 数值 === undefined }"
      :style="数值 !== undefined ? { width: `${收窄(数值)}%` } : undefined"
    ></div>
  </div>
</template>

<script setup lang="ts">
withDefaults(
  defineProps<{
    /** 进度 0-100；缺省为不确定态 */
    数值?: number;
    /** 读屏名（progressbar 可访问名） */
    标签?: string;
  }>(),
  { 数值: undefined, 标签: undefined },
);

/** 越界收窄到 0-100（展示层防御，不做业务判断） */
function 收窄(值: number): number {
  return Math.min(100, Math.max(0, 值));
}
</script>

<style scoped>
.进度条 {
  width: 100%;
  height: 4px;
  overflow: hidden;
  border-radius: var(--r-sm);
  background-color: var(--c-alt-bg);
}
.填充 {
  height: 100%;
  border-radius: var(--r-sm);
  background-color: var(--c-accent);
  transition: width 0.2s;
}
.填充.不确定 {
  width: 30%;
  animation: 进度滑动 1.2s ease-in-out infinite;
}
@keyframes 进度滑动 {
  from {
    transform: translateX(-100%);
  }
  to {
    transform: translateX(333%);
  }
}
</style>
