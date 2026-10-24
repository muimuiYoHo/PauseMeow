<template>
  <!-- 应用壳喵 窗口是「自绘标题栏 + 系统窗口按钮」：
       按钮视觉由 TitleBar 画，Snap Layouts / 点击动画由系统给
       （Rust 在 WM_NCHITTEST 里把最大化按钮矩形报成 HTMAXBUTTON，见 platform/window_frame.rs）。 -->
  <div class="壳">
    <TitleBar />
    <main class="内容">
      <!-- TODO: 导航 + 路由页面在这里组装 -->
    </main>
  </div>
</template>

<script setup lang="ts">
// 文件名中文、导入别名英文 PascalCase（编码.md 命名约定）：
// 模板里的标签必须是 ASCII，汉字组件名 vue-tsc 认不出是组件、会报"声明未使用"。
import TitleBar from "./components/标题栏.vue";
</script>

<style scoped>
.壳 {
  display: flex;
  flex-direction: column;
  height: 100vh;
  background-color: var(--c-window-bg);
  color: var(--c-text-primary);
}

.内容 {
  flex: 1;
  min-height: 0;
}
</style>
