// 应用壳测试喵 UI 清空后只验「壳能挂载」（页面重写后再补细节）
import { describe, expect, it, vi } from "vitest";
import { mount } from "@vue/test-utils";

// 标题栏会引 platform/window（@tauri-apps/api），测试环境没有 Tauri 运行时，整层 mock 掉
vi.mock("./platform/window", () => ({
  最小化: vi.fn(async () => {}),
  切换最大化: vi.fn(async () => {}),
  关闭: vi.fn(async () => {}),
  查已最大化: vi.fn(async () => false),
  订阅最大化变化: vi.fn(async () => () => {}),
  应用窗口效果: vi.fn(async () => {}),
}));
import App from "./App.vue";

describe("App 壳", () => {
  it("能挂载并渲染根容器", () => {
    const 包装 = mount(App);
    expect(包装.find(".壳").exists()).toBe(true);
  });
});
