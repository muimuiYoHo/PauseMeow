<template>
  <span v-if="样式" class="图标" :style="图标大小" aria-hidden="true" />
  <span v-else class="图标 占位" :style="图标大小" :title="提示" :aria-label="提示" role="img" />
</template>

<script setup lang="ts">
import { computed } from 'vue';
import { 获取图标 } from '../../shared/utils/获取图标';

const 属性 = withDefaults(
  defineProps<{ 图标名称: string; 图标大小?: 'Luna' | 'Terra' | 'Sol' | 'Astar' | 'Space' }>(),
  {
    图标大小: 'Sol'
  }
);

const 样式 = computed(() => 获取图标(属性.图标名称));

const 提示 = computed(() => `缺少图标：${属性.图标名称}`);

const 图标大小 = computed(() => {
  const 档位 = {
    Astar: '--图标-4',
    Sol: '--图标-3',
    Terra: '--图标-2',
    Luna: '--图标-1',
    Space: '--图标-0'
  }[属性.图标大小];
  const 基础: Record<string, string> = { '--本图标-图标大小': `var(${档位})` };
  if (样式.value) Object.assign(基础, 样式.value);
  return 基础;
});
</script>

<style scoped>
.图标 {
  display: inline-block;
  flex: none;
  width: var(--本图标-图标大小);
  height: var(--本图标-图标大小);
  background-color: currentColor;
  mask: var(--图标) center / contain no-repeat;
  -webkit-mask: var(--图标) center / contain no-repeat;
  vertical-align: -0.15em;
}

.占位 {
  position: relative;
  background: none;
  border: 1px dashed color-mix(in srgb, var(--通用UI文本) 35%, transparent);
}

.占位::after {
  content: "";
  position: absolute;
  inset: 0;
  background: linear-gradient(
    to top right,
    transparent calc(50% - .5px),
    color-mix(in srgb, var(--通用UI文本) 35%, transparent) calc(50% - .5px),
    color-mix(in srgb, var(--通用UI文本) 35%, transparent) calc(50% + .5px),
    transparent calc(50% + .5px)
  );
}
</style>
