<template>
  <!-- 侧栏开关图标喵 行内 SVG：继承 currentColor，且不经过 CSS url()，
       避免 vite 把 svg 内联成 data URI 后 `#` 被当成 fragment 截断（图标变空白的根因）。 -->
  <svg xmlns="http://www.w3.org/2000/svg" viewBox="0 -960 960 960" class="图标" aria-hidden="true">
    <path d="M460-320v-320L300-480l160 160ZM200-120q-33 0-56.5-23.5T120-200v-560q0-33 23.5-56.5T200-840h560q33 0 56.5 23.5T840-760v560q0 33-23.5 56.5T760-120H200Zm440-80h120v-560H640v560Zm-80 0v-560H200v560h360Zm80 0h120-120Z" fill="currentColor" />
  </svg>
</template>

<script setup lang="ts"></script>

<style scoped>
.图标 {
  display: block;
  width: 100%;
  height: 100%;
}
</style>
