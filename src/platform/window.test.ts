// 窗口适配测试喵 锁住惰性句柄：没有 Tauri 运行时也能 import（纯浏览器 vite dev 不白屏）
import { describe, expect, it } from "vitest";

describe("platform/window", () => {
  it("无 __TAURI_INTERNALS__ 时模块求值不抛", async () => {
    await expect(import("./window")).resolves.toBeTruthy();
  });
});