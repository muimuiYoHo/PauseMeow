// Vite 配置喵 Tauri 前端构建（骨架取自喵番，改 TS）
import { defineConfig } from "vite";
import vue from "@vitejs/plugin-vue";

const host = process.env.TAURI_DEV_HOST;

// https://vitejs.dev/config/
export default defineConfig(async () => ({
  plugins: [vue()],
  clearScreen: false,
  server: {
    port: 1420,
    strictPort: true,
    host: host || false,
    hmr: host
      ? {
          protocol: "ws",
          host,
          port: 1421,
        }
      : undefined,
    watch: {
      // 必须忽略 target/：调试版 exe 会把便携目录建在 target/debug/喵干活的依赖/，
      // 其中 WebView2 缓存有被浏览器进程锁住的 .tmp 文件；
      // vite 的 fs watcher 扫到会抛 EBUSY 直接崩掉 dev server（曾经踩过）。
      ignored: [
        "**/src-tauri/**",
        "**/target/**",
        "**/喵干活的依赖/**",
        "**/node_modules/**",
        "**/dist/**",
      ],
    },
  },
}));
