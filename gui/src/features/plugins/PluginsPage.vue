<template>
  <!-- 插件页喵 P0 空占位（业务：插件列表/启停/安装，T0-07 接 registry 后接入） -->
  <div class="页面">
    <PanelHeader :标题="文案('plugins.page.title')" />
    <EmptyState class="空态" :标题="文案('app.empty.title')" :提示="文案('app.empty.hint')" />
  </div>
</template>

<script setup lang="ts">
import 文案 from "../../app/i18n";
import PanelHeader from "../../components/PanelHeader.vue";
import EmptyState from "../../components/EmptyState.vue";
</script>

<style scoped>
.页面 {
  display: flex;
  flex-direction: column;
  flex: 1;
  min-width: 0;
  min-height: 0;
}
.空态 {
  flex: 1;
}
</style>
