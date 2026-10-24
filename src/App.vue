<template>
  <!-- 应用壳喵 UI 已清空（待重写）。这里只留最小可运行骨架：
       外层容器撑满窗口 + 外观底色。标题栏/导航/页面都由你重新写。 -->
  <div class="壳">
    <!-- TODO: 标题栏、导航、路由页面在这里组装 -->
  </div>
</template>

<script setup lang="ts">
// 壳逻辑占位：UI 清空后这里不引任何页面组件。
// 外观三轴由 main.ts 在挂载前恢复并写到 <html> data-*，壳不需要关心。
</script>

<style scoped>
.壳 {
  display: flex;
  flex-direction: column;
  height: 100vh;
  /* 壳层底色：mui 风格下 body 的 scrim 是半透明的，需要不透明窗底色承托；
     windows 风格下 body 的 scrim 被置 transparent，由系统材质画底，同样需要这层。 */
  background-color: var(--c-window-bg);
  color: var(--c-text-primary);
}
</style>
