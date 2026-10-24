<template>
  <!-- 对话框喵 Teleport 到 body 的模态：遮罩 + 面板；Esc/遮罩空白点击/关闭按钮发 关闭 事件，
       开关状态由使用方持有（组件不做业务判断）；遮罩用 --c-mask（与窗口底 scrim 分开，
       任何风格下都能压暗背景），面板自身不透明保可读。 -->
  <Teleport to="body">
    <div v-if="打开" class="遮罩" @click.self="关闭">
      <section class="对话框" role="dialog" aria-modal="true" :aria-label="标题">
        <header class="头">
          <h3 class="标题">{{ 标题 }}</h3>
          <IconButton :标签="文案('app.ui.dialogClose')" @click="关闭">
            <IconClose />
          </IconButton>
        </header>
        <div class="体">
          <slot />
        </div>
        <footer v-if="$slots.底部" class="底">
          <slot name="底部" />
        </footer>
      </section>
    </div>
  </Teleport>
</template>

<script setup lang="ts">
// 对话框喵 Esc 监听挂 document（焦点可落在面板任意位置）；开关打开时挂、其余时机摘
import { onMounted, onUnmounted, watch } from "vue";
import 文案 from "../app/i18n";
import IconButton from "./图标按钮.vue";
import IconClose from "./图标/关闭.vue";

const props = defineProps<{
  /** 是否显示（受控） */
  打开: boolean;
  /** 标题（兼作 role=dialog 的可访问名） */
  标题: string;
}>();

const 发 = defineEmits<{ 关闭: [] }>();

function 关闭(): void {
  发("关闭");
}

function 处理按键(事件: KeyboardEvent): void {
  if (事件.key === "Escape") 关闭();
}

watch(
  () => props.打开,
  (开) => {
    if (开) document.addEventListener("keydown", 处理按键);
    else document.removeEventListener("keydown", 处理按键);
  },
);
onMounted(() => {
  if (props.打开) document.addEventListener("keydown", 处理按键);
});
onUnmounted(() => {
  document.removeEventListener("keydown", 处理按键);
});
</script>

<style scoped>
.遮罩 {
  position: fixed;
  inset: 0;
  z-index: 100;
  display: grid;
  place-items: center;
  background-color: var(--c-mask);
}
.对话框 {
  display: flex;
  flex-direction: column;
  min-width: 320px;
  max-width: 80vw;
  border: var(--bw-thin) solid var(--c-border);
  border-radius: var(--r-lg);
  background-color: var(--c-panel-bg);
}
.头 {
  display: flex;
  align-items: center;
  gap: var(--sp-5);
  padding: var(--sp-4) var(--sp-5) var(--sp-4) var(--sp-6);
  border-bottom: var(--bw-thin) solid var(--c-line);
}
.标题 {
  margin: 0 auto 0 0; /* 标题占左，关闭钮推到右侧 */
  color: var(--c-text-primary);
  font-size: var(--fs-body-lg);
  line-height: var(--lh-body-lg);
  font-weight: var(--fw-semibold);
}
.体 {
  padding: var(--sp-6);
  color: var(--c-text-primary);
  font-size: var(--fs-body);
  line-height: var(--lh-body);
}
.底 {
  display: flex;
  justify-content: flex-end;
  gap: var(--sp-4);
  padding: var(--sp-5) var(--sp-6);
  border-top: var(--bw-thin) solid var(--c-line);
}
</style>