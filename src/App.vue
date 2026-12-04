<template>
    <TitleBar />
    <div class="应用舞台">
        <Sidebar />
        <div class="内容区">
            <main class="main">
                <PageStart />
                <!-- <Grid /> -->
            </main>
        </div>
    </div>
</template>

<script setup lang="ts">
import TitleBar from "./components/标题栏.vue";
import Sidebar from "./components/侧边栏.vue";
import PageStart from "./components/舞台/分页_开始.vue";
</script>

<style lang="scss">
.应用舞台 {
    position: absolute;
    bottom: 0;
    left: 0;
    display: flex;
    gap: var(--应用舞台-边距);
    padding: 0 var(--应用舞台-边距) var(--应用舞台-边距);
    width: 100vw;
    height: var(--应用舞台-高);
}
.内容区 {
    position: relative;
  display: flex;
  flex-direction: column;
  height: 100%;
  width: 100%;
  transition: all .4s;
//   border-radius: var(--圆角-浮岛);
//   corner-shape: squircle;
}

.main {
  width: 100%;
  height: 100%;
  flex: 1;
  min-height: 0;
}

</style>