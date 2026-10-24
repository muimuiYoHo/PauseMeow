// 前端入口喵 先恢复外观（IPC 读回持久化三轴，避免首帧闪默认外观）再挂载 #app
import { createApp } from "vue";
import App from "./App.vue";
import "./styles/appearance/index.css";
import "./styles/shell.css";
import { 恢复外观, 跟随外观变化 } from "./app/appearance";

async function 启动(): Promise<void> {
  try {
    await 恢复外观();
    await 跟随外观变化();
  } catch {
    // IPC 不可用（纯 vite 调试）→ 沿用 index.html 的默认三轴 light/mui/none，壳照常挂载
  }
  createApp(App).mount("#app");
}

void 启动();
