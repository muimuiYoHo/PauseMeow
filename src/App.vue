<template>
    <TitleBar />
    <div class="应用舞台">
        <Sidebar />
        <div class="内容区">
            <main class="main">
            <!-- TODO: 导航 + 路由页面在这里组装 -->
            </main>
        </div>
    </div>
</template>

<script setup lang="ts">
import TitleBar from "./components/标题栏.vue";
import Sidebar from "./components/侧边栏.vue";
</script>

<style lang="scss">
.应用舞台 {
    position: absolute;
    bottom: 0;
    left: 0;
    display: flex;
    width: 100vw;
    height: calc(100vh - var(--标题栏高度));
}
.内容区 {
  display: flex;
  flex-direction: column;
  height: 100%;
  width: 100%;
  transition: all .4s;
  background-color: var(--侧边栏-背景);
}

.main {
  width: 100%;
  height: 100%;
  flex: 1;
  min-height: 0;
  border-start-start-radius: var(--内容区左圆角);
  background-color: var(--内容区-背景);
}
</style>