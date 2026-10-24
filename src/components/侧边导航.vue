<template>
  <!-- 左侧导航喵 六个占位入口；选中态来自轻量路由（app/router.ts），aria-current 标当前页 -->
  <nav class="侧导航" aria-label="主导航">
    <button
      v-for="项 in 导航项们"
      :key="项.键"
      type="button"
      class="导航项"
      :class="{ '选中': 项.键 === 当前页 }"
      :aria-current="项.键 === 当前页 ? 'page' : undefined"
      @click="切换页面(项.键)"
    >
      {{ 文案(项.文案键) }}
    </button>
  </nav>
</template>

<script setup lang="ts">
import 文案 from "../app/i18n";
import { 导航项们, 取当前页, 切换页面 } from "../app/router";

const 当前页 = 取当前页();
</script>

<style scoped>
.侧导航 {
  display: flex;
  flex-direction: column;
  gap: var(--sp-1);
  width: 180px;
  flex-shrink: 0;
  padding: var(--sp-4) var(--sp-2);
  user-select: none;
}
.导航项 {
  display: block;
  width: 100%;
  padding: var(--sp-4) var(--sp-5);
  border: none;
  border-radius: var(--r-sm);
  background: transparent;
  color: var(--c-text-secondary);
  font-size: var(--fs-body);
  text-align: left;
  cursor: pointer;
  transition: background-color 0.12s, color 0.12s;
}
.导航项:hover {
  background-color: var(--c-hover);
  color: var(--c-text-primary);
}
.导航项:focus-visible {
  outline: var(--bw-thin) solid var(--c-accent);
  outline-offset: -2px;
}
.导航项.选中 {
  background-color: var(--c-hover-strong);
  color: var(--c-text-primary);
}
</style>
