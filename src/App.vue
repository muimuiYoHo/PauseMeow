<template>
  <TitleBar />
  <div class="应用舞台">
    <main class="内容">
      <!-- TODO: 导航 + 路由页面在这里组装 -->
    </main>
  </div>
</template>

<script setup lang="ts">
import TitleBar from "./components/标题栏.vue";
</script>

<style scoped>
.应用舞台 {
  display: flex;
  flex-direction: column;
  height: 100vh;
  width: 100vw;background-color: var(--标题栏-背景);
}

.内容 {
  width: 100%;
  height: 95%;
  flex: 1;
  min-height: 0;
}
</style>