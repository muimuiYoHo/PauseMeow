<template>
  <!-- 开始页喵 P0 占位：版本显示（app.info）+ ping 自检（壳自检项，业务后续阶段接入） -->
  <div class="页面">
    <PanelHeader :标题="文案('start.page.title')" />
    <ScrollArea class="滚动">
      <section class="自检面板">
        <p class="版本" data-testid="版本行">
          <template v-if="信息">
            {{ 文案("app.shell.versionLabel") }} v{{ 信息.version }}（{{ 信息.build }}）
          </template>
          <template v-else-if="版本失败">{{ 文案("app.shell.versionError") }}</template>
        </p>
        <div class="自检">
          <span class="自检标题">{{ 文案("app.selfcheck.pingTitle") }}</span>
          <Button :disabled="自检中" @click="跑自检">
            {{ 自检中 ? 文案("app.selfcheck.pingRunning") : 文案("app.selfcheck.pingRun") }}
          </Button>
          <span v-if="自检成功" class="结果">{{ 文案("app.selfcheck.pingOk") }}</span>
          <span
            v-else-if="自检错误"
            class="结果 失败"
            :title="自检错误.message || 自检错误.detail"
          >
            {{ 文案("app.selfcheck.pingFail") }}（{{ 自检错误.code }}）
          </span>
        </div>
      </section>
      <EmptyState :标题="文案('app.empty.title')" :提示="文案('app.empty.hint')" />
    </ScrollArea>
  </div>
</template>

<script setup lang="ts">
// 开始页喵 版本/自检逻辑承接自 ContentPlaceholder（T0-05 路由化后落位到默认页）；
// IPC 一律走 services 唯一入口，组件不直接 invoke
import { onMounted, ref } from "vue";
import 文案 from "../../app/i18n";
import PanelHeader from "../../components/面板标题.vue";
import Button from "../../components/按钮.vue";
import EmptyState from "../../components/空状态.vue";
import ScrollArea from "../../components/滚动区域.vue";
import { 查应用信息, 连通测试, Ipc错误, type 应用信息 } from "../../services";

const 信息 = ref<应用信息 | null>(null);
const 版本失败 = ref(false);

onMounted(async () => {
  try {
    信息.value = await 查应用信息();
  } catch {
    // app.info 失败（IPC 未就绪等）→ 版本行显示错误态；页内其余照常，编码.md：catch 必须处理
    版本失败.value = true;
  }
});

// 自检三态：进行中 / 成功 / 失败（编码.md §2 前端：异步操作必须有 loading/error 态）
const 自检中 = ref(false);
const 自检成功 = ref(false);
const 自检错误 = ref<Ipc错误 | null>(null);

/** ping 自检：走 services 唯一入口；失败只展示 code，原始细节进 title（日志位）。 */
async function 跑自检(): Promise<void> {
  自检中.value = true;
  自检成功.value = false;
  自检错误.value = null;
  try {
    await 连通测试();
    自检成功.value = true;
  } catch (错误: unknown) {
    自检错误.value =
      错误 instanceof Ipc错误 ? 错误 : new Ipc错误("ipc.unexpected", "", String(错误));
  } finally {
    自检中.value = false;
  }
}
</script>

<style scoped>
.页面 {
  display: flex;
  flex-direction: column;
  flex: 1;
  min-width: 0;
  min-height: 0;
}
.滚动 {
  flex: 1;
  min-height: 0;
}
.自检面板 {
  display: flex;
  flex-direction: column;
  gap: var(--sp-4);
  align-items: flex-start;
  padding: var(--sp-6);
}
.版本 {
  color: var(--c-text-primary);
  font-size: var(--fs-body);
  line-height: var(--lh-body);
}
.自检 {
  display: flex;
  align-items: center;
  gap: var(--sp-4);
  padding: var(--sp-4) var(--sp-5);
  border: var(--bw-thin) solid var(--c-group-border);
  border-radius: var(--r-sm);
  background-color: var(--c-group-bg);
}
.自检标题 {
  color: var(--c-text-secondary);
  font-size: var(--fs-caption);
  line-height: var(--lh-caption);
}
.结果 {
  color: var(--c-text-primary);
  font-size: var(--fs-caption);
  line-height: var(--lh-caption);
}
.结果.失败 {
  color: var(--c-danger);
}
</style>
