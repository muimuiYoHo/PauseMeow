<template>
  <!-- 插件页面槽喵 page:* 槽的宿主渲染点（T0-07）：registry 解析 → ErrorBoundary 隔离渲染 -->
  <ErrorBoundary :隔离名="槽名">
    <component :is="页面组件" v-if="页面组件" />
    <div v-else class="页面">
      <PanelHeader :标题="兜底标题" />
      <EmptyState class="空态" :标题="兜底标题" :提示="兜底提示" />
    </div>
  </ErrorBoundary>
</template>

<script setup lang="ts">
// 插件页面槽喵 把 page:* 槽解析成组件并隔离渲染（T0-07）
// 启用状态来自 Rust plugin.list（配置/插件.ini 持久化结果）：
// - 未返回/IPC 失败 → null = 按全启用处理（与 Rust 缺省「内置默认启用」一致），
//   降级只丢「禁用感知」，不丢页面可用性（catch 的处理方式即此降级策略，编码.md §2）；
// - 明确禁用 → 「已禁用」空态，插件页面不可达（T0-07 验收项）。
import { computed, onMounted, ref, type Component } from "vue";
import 文案 from "../../app/i18n";
import PanelHeader from "../../components/PanelHeader.vue";
import EmptyState from "../../components/EmptyState.vue";
import { 查插件清单 } from "../../services";
import ErrorBoundary from "./ErrorBoundary.vue";
import { 解析页面, 内置注册表 } from "./registry";

const props = defineProps<{ 槽名: string }>();

/** 启用表：null = 未知（未返回/失败）→ 按全启用。 */
const 启用表 = ref<Readonly<Record<string, boolean>> | null>(null);

onMounted(async () => {
  try {
    const 清单们 = await 查插件清单();
    const 表: Record<string, boolean> = {};
    for (const 条目 of 清单们) 表[条目.id] = 条目.enabled;
    启用表.value = 表;
  } catch {
    // IPC 未就绪/失败：保持 null（按全启用），页面照常；不弹错（细节无用户价值，恢复由重进页面触发）
    启用表.value = null;
  }
});

const 解析 = computed(() => 解析页面(内置注册表, props.槽名, 启用表.value));
const 页面组件 = computed<Component | null>(() => {
  const 结果 = 解析.value;
  return 结果.状态 === "已启用" ? 结果.组件 : null;
});
const 兜底标题 = computed(() => {
  const 结果 = 解析.value;
  return 结果.状态 === "已禁用" ? 文案("plugins.slot.disabledTitle") : 文案("plugins.slot.missingTitle");
});
const 兜底提示 = computed(() => {
  const 结果 = 解析.value;
  return 结果.状态 === "已禁用" ? 文案("plugins.slot.disabledHint") : 文案("plugins.slot.missingHint");
});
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
