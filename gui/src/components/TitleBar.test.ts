// 标题栏组件测试喵 P0 最小集（测试.md §3：断言可访问性要点）
import { describe, expect, it, vi } from "vitest";
import { mount } from "@vue/test-utils";
import TitleBar from "./TitleBar.vue";

// 组件内不真调 Tauri：平台窗口层整个 mock（测试.md §3：网络/IPC 用注入或 mock）
vi.mock("../platform/window", () => ({
  最小化: vi.fn(async () => {}),
  切换最大化: vi.fn(async () => {}),
  关闭: vi.fn(async () => {}),
  查已最大化: vi.fn(async () => false),
  订阅窗口变化: vi.fn(async () => () => {}),
  应用窗口效果: vi.fn(async () => {}),
}));
// 外观菜单（T0-04 嵌入标题栏）：appearance 读改走 app/appearance，事件订阅走 services
vi.mock("../app/appearance", () => ({
  查外观设置: vi.fn(async () => ({ theme: "light", style: "mui", effect: "none" })),
  改外观: vi.fn(async () => ({ theme: "light", style: "mui", effect: "none" })),
}));
vi.mock("../services", () => ({
  订阅外观变化: vi.fn(async () => () => {}),
  Ipc错误: class Ipc错误 extends Error {},
}));

describe("TitleBar", () => {
  it("渲染最小化/最大化/关闭三个可点击按钮", () => {
    const 包装 = mount(TitleBar);
    const 名字们 = 包装.findAll("button").map((b) => b.attributes("aria-label"));
    expect(名字们).toContain("外观");
    expect(名字们).toContain("最小化");
    expect(名字们).toContain("最大化");
    expect(名字们).toContain("关闭");
  });

  it("拖拽区域存在（start-dragging 能力的落点）", () => {
    const 包装 = mount(TitleBar);
    expect(包装.find(".拖拽区域").exists()).toBe(true);
  });
});
