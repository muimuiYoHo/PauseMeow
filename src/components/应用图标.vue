<template>
  <!-- 应用图标喵 内联 SVG（不用 <img src>：assets 里的小 svg 会被 vite 转成 data: URI，
       而 CSP default-src 'self' 会拦它；内联进 DOM 不受 img-src 约束，也不必为图标放宽 CSP）。
       P0 占位：圆角方块 + 暂停双竖条（正式图标由 assets/icon.ico 转换，P5 收口）。 -->
  <svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" class="图标" aria-hidden="true">
    <rect x="1" y="1" width="22" height="22" rx="6" fill="rgb(0, 120, 212)" />
    <rect x="8" y="6" width="2.6" height="12" rx="1.3" fill="rgb(255, 255, 255)" />
    <rect x="13.4" y="6" width="2.6" height="12" rx="1.3" fill="rgb(255, 255, 255)" />
  </svg>
</template>

<script setup lang="ts">
// 纯展示组件，无 props
</script>

<style scoped>
.图标 {
  display: block;
}
</style>
