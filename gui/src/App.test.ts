// 应用壳测试喵 启动流程显示版本（开始页承接）+ 左导航切页（T0-05 轻量路由）
import { describe, expect, it, vi, beforeEach } from "vitest";
import { mount } from "@vue/test-utils";

// services mock：开始页用 查应用信息/连通测试，TitleBar 的外观菜单用 订阅外观变化，
// 插件页槽（T0-07）用 查插件清单（默认：内置开始页插件，启用）
vi.mock("./services", () => ({
  查应用信息: vi.fn(),
  连通测试: vi.fn(),
  订阅外观变化: vi.fn(async () => () => {}),
  查插件清单: vi.fn(async () => [
    {
      id: "com.pausemeow.start",
      name: "开始",
      version: "0.1.0",
      apiVersion: 1,
      kind: "page",
      enabled: true,
      builtin: true,
      slots: ["page:start"],
      commands: [],
      events: [],
      capabilities: [],
    },
  ]),
  Ipc错误: class Ipc错误 extends Error {},
}));
// 外观菜单（T0-04）：读改走 app/appearance
vi.mock("./app/appearance", () => ({
  查外观设置: vi.fn(async () => ({ theme: "light", style: "mui", effect: "none" })),
  改外观: vi.fn(async () => ({ theme: "light", style: "mui", effect: "none" })),
}));
// 平台窗口层 mock（TitleBar 挂载会调；同 TitleBar.test.ts）
vi.mock("./platform/window", () => ({
  最小化: vi.fn(async () => {}),
  切换最大化: vi.fn(async () => {}),
  关闭: vi.fn(async () => {}),
  查已最大化: vi.fn(async () => false),
  订阅窗口变化: vi.fn(async () => () => {}),
  应用窗口效果: vi.fn(async () => {}),
}));

import { 查应用信息, 查插件清单, type 插件条目 } from "./services";
import { 切换页面 } from "./app/router";
import App from "./App.vue";

// 路由是模块级单例，跨用例残留；走公共 API 把每个用例归位到默认页
beforeEach(() => {
  切换页面("start");
});

describe("App 启动流程", () => {
  it("挂载后默认页为开始页，走 app.info 并显示版本", async () => {
    vi.mocked(查应用信息).mockResolvedValue({
      name: "PauseMeow",
      version: "0.5.0",
      build: "release",
      theme: "light",
    });
    const 包装 = mount(App);
    await vi.waitFor(() => expect(包装.text()).toContain("0.5.0"));
    expect(查应用信息).toHaveBeenCalledTimes(1);
  });

  it("app.info 失败 → 显示版本错误态，壳照常渲染", async () => {
    vi.mocked(查应用信息).mockRejectedValueOnce(new Error("IPC 未就绪"));
    const 包装 = mount(App);
    await vi.waitFor(() => expect(包装.text()).toContain("版本获取失败"));
    expect(包装.find("nav").exists()).toBe(true);
  });
});

describe("App 路由（T0-05）", () => {
  it("左导航点击切换占位页（工作 → 空态）", async () => {
    const 包装 = mount(App);
    const 导航钮 = 包装.findAll("nav button");
    expect(导航钮).toHaveLength(6);
    await 导航钮[1]!.trigger("click"); // 工作
    expect(包装.text()).toContain("功能占位");
    expect(包装.find("h2").text()).toBe("工作");
  });

  it("当前导航项标 aria-current=page", async () => {
    const 包装 = mount(App);
    const 导航钮 = 包装.findAll("nav button");
    expect(导航钮[0]!.attributes("aria-current")).toBe("page");
    await 导航钮[2]!.trigger("click"); // 导出
    expect(导航钮[0]!.attributes("aria-current")).toBeUndefined();
    expect(导航钮[2]!.attributes("aria-current")).toBe("page");
  });
});

describe("App 插件页槽（T0-07）", () => {
  /** 覆写 plugin.list 的启用状态（默认 mock 为启用）。 */
  function 覆写清单(enabled: boolean): 插件条目[] {
    return [
      {
        id: "com.pausemeow.start",
        name: "开始",
        version: "0.1.0",
        apiVersion: 1,
        kind: "page",
        enabled,
        builtin: true,
        slots: ["page:start"],
        commands: [],
        events: [],
        capabilities: [],
      },
    ];
  }

  it("开始页插件禁用 → 页面不可达：插件页不渲染，壳照常", async () => {
    vi.mocked(查插件清单).mockResolvedValueOnce(覆写清单(false));
    const 包装 = mount(App);
    await vi.waitFor(() => expect(包装.text()).toContain("页面不可用"));
    expect(包装.find('[data-testid="版本行"]').exists()).toBe(false);
    expect(包装.find("nav").exists()).toBe(true);
  });

  it("plugin.list 失败 → 按默认启用降级，开始页照常渲染", async () => {
    vi.mocked(查应用信息).mockResolvedValue({
      name: "PauseMeow",
      version: "0.5.0",
      build: "release",
      theme: "light",
    });
    vi.mocked(查插件清单).mockRejectedValueOnce(new Error("IPC 未就绪"));
    const 包装 = mount(App);
    await vi.waitFor(() => expect(包装.text()).toContain("0.5.0"));
    expect(包装.text()).not.toContain("页面不可用");
  });
});
