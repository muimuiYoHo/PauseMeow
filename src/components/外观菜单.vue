<template>
  <!-- 外观菜单喵 标题栏外观入口：三轴切换（浅/深 × mui/windows × 透明/acrylic/mica，外观.md §1）
       mui 风格固定透明（效果组禁用，Rust 侧也强制归一）；走 app/appearance 服务，组件不碰 IPC 细节 -->
  <div class="外观菜单">
    <button
      type="button"
      class="入口"
      :title="文案('app.shell.appearanceEntryTip')"
      :aria-label="文案('app.shell.appearanceEntry')"
      :aria-expanded="开"
      @click="开 = !开"
    >
      <IconAppearance />
      <span>{{ 文案("app.shell.appearanceEntry") }}</span>
    </button>
    <div v-if="开" class="菜单" role="menu" @keydown.esc="开 = false">
      <p class="组名">{{ 文案("app.appearance.theme") }}</p>
      <div class="选项行">
        <button
          v-for="项 in 主题选项"
          :key="项.值"
          type="button"
          role="menuitemradio"
          class="选项"
          :class="{ '选中': 项.值 === 当前?.theme }"
          :aria-checked="项.值 === 当前?.theme"
          @click="选主题(项.值)"
        >
          {{ 文案(项.文案键) }}
        </button>
      </div>

      <p class="组名">{{ 文案("app.appearance.style") }}</p>
      <div class="选项行">
        <button
          v-for="项 in 风格选项"
          :key="项.值"
          type="button"
          role="menuitemradio"
          class="选项"
          :class="{ '选中': 项.值 === 当前?.style }"
          :aria-checked="项.值 === 当前?.style"
          @click="选风格(项.值)"
        >
          {{ 文案(项.文案键) }}
        </button>
      </div>

      <p class="组名">{{ 文案("app.appearance.effect") }}</p>
      <div class="选项行">
        <button
          v-for="项 in 效果选项"
          :key="项.值"
          type="button"
          role="menuitemradio"
          class="选项"
          :class="{ '选中': 项.值 === 当前?.effect }"
          :aria-checked="项.值 === 当前?.effect"
          :disabled="当前?.style !== 'windows'"
          :title="当前?.style !== 'windows' ? 文案('app.appearance.effectFixedTip') : undefined"
          @click="选效果(项.值)"
        >
          {{ 文案(项.文案键) }}
        </button>
      </div>

      <p v-if="失败" class="错误" data-testid="外观错误">{{ 文案("app.appearance.changeFail") }}（{{ 失败.code }}）</p>
    </div>
  </div>
</template>

<script setup lang="ts">
// 外观菜单逻辑喵 状态来自 appearance.get/changed；修改走 set（Rust 归一后返回生效值）
import { onMounted, onUnmounted, ref } from "vue";
import 文案 from "../app/i18n";
import {
  Ipc错误,
  查外观设置,
  订阅外观变化,
  type 主题值,
  type 风格值,
  type 效果值,
  type 外观修改,
  type 外观状态,
} from "../services";
import { 改外观 } from "../app/appearance";
import IconAppearance from "./图标/外观.vue";

const 主题选项: { 值: 主题值; 文案键: string }[] = [
  { 值: "light", 文案键: "app.appearance.themeLight" },
  { 值: "dark", 文案键: "app.appearance.themeDark" },
];
const 风格选项: { 值: 风格值; 文案键: string }[] = [
  { 值: "mui", 文案键: "app.appearance.styleMui" },
  { 值: "windows", 文案键: "app.appearance.styleWindows" },
];
// mui 固定透明 → none/acrylic/mica 三选一只在 windows 风格下可选（外观.md：6 组合）
const 效果选项: { 值: 效果值; 文案键: string }[] = [
  { 值: "none", 文案键: "app.appearance.effectNone" },
  { 值: "acrylic", 文案键: "app.appearance.effectAcrylic" },
  { 值: "mica", 文案键: "app.appearance.effectMica" },
];

const 开 = ref(false);
const 当前 = ref<外观状态 | null>(null);
const 失败 = ref<Ipc错误 | null>(null);
let 取消跟随: (() => void) | null = null;

onMounted(async () => {
  try {
    当前.value = await 查外观设置();
    取消跟随 = await 订阅外观变化((状态: 外观状态) => {
      当前.value = 状态;
    });
  } catch (错误: unknown) {
    // 外观读不到（IPC 未就绪）→ 菜单保持空态；界面仍用 html 默认三轴
    失败.value = 错误 instanceof Ipc错误 ? 错误 : new Ipc错误("ipc.unexpected", "", String(错误));
  }
});
onUnmounted(() => {
  取消跟随?.();
});

/** 提交一次修改：Rust 归一（mui 强制透明）后返回生效状态；changed 事件随后重放（幂等）。 */
async function 提交(修改: 外观修改): Promise<void> {
  失败.value = null;
  try {
    当前.value = await 改外观(修改);
  } catch (错误: unknown) {
    失败.value = 错误 instanceof Ipc错误 ? 错误 : new Ipc错误("ipc.unexpected", "", String(错误));
  }
}

function 选主题(值: 主题值): void {
  void 提交({ theme: 值 });
}
function 选风格(值: 风格值): void {
  void 提交({ style: 值 });
}
function 选效果(值: 效果值): void {
  void 提交({ effect: 值 });
}
</script>

<style scoped>
.外观菜单 {
  position: relative;
  display: flex;
  height: 100%;
}
.入口 {
  display: flex;
  justify-content: center;
  align-items: center;
  gap: var(--sp-2);
  min-width: 46px;
  height: 100%;
  padding: 0 var(--sp-4);
  border: none;
  background: transparent;
  color: var(--c-text-secondary);
  font-size: var(--fs-caption);
  cursor: pointer;
  transition: background-color 0.12s, color 0.12s;
}
.入口:hover {
  background-color: var(--c-hover);
  color: var(--c-text-primary);
}
.菜单 {
  position: absolute;
  top: 100%;
  right: 0;
  z-index: 10;
  display: flex;
  flex-direction: column;
  gap: var(--sp-2);
  min-width: 200px;
  padding: var(--sp-5);
  border: var(--bw-thin) solid var(--c-border);
  border-radius: var(--r-md);
  background-color: var(--c-panel-bg);
}
.组名 {
  color: var(--c-text-secondary);
  font-size: var(--fs-caption);
}
.选项行 {
  display: flex;
  gap: var(--sp-2);
}
.选项 {
  padding: var(--sp-2) var(--sp-4);
  border: none;
  border-radius: var(--r-sm);
  background: transparent;
  color: var(--c-text-secondary);
  font-size: var(--fs-caption);
  cursor: pointer;
}
.选项:hover {
  background-color: var(--c-hover);
  color: var(--c-text-primary);
}
.选项.选中 {
  background-color: var(--c-hover-strong);
  color: var(--c-text-primary);
}
.选项:disabled {
  opacity: 0.4;
  cursor: default;
}
.选项:disabled:hover {
  background: transparent;
  color: var(--c-text-secondary);
}
.错误 {
  color: var(--c-danger);
  font-size: var(--fs-caption);
}
</style>
