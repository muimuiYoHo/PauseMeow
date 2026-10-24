// 插件页面槽测试喵 解析三态 + 禁用不可达 + IPC 失败降级（T0-07）
import { describe, expect, it, vi } from "vitest";
import { mount } from "@vue/test-utils";

// services 层整个 mock（PluginPageSlot 与它渲染的 StartPage 都从这里取依赖）
// 注意：vi.mock 工厂先于本模块求值，不能引用下方 helper，条目对象只能内联。
vi.mock("../../services", () => ({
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
  查应用信息: vi.fn(async () => ({ name: "PauseMeow", version: "0.5.0", build: "release", theme: "light" })),
}));

import { 查插件清单 } from "../../services";
import PluginPageSlot from "./PluginPageSlot.vue";
import type { 插件条目 } from "../../services";

/** 内置开始页插件条目（wire 形状，enabled 按用例给）。 */
function 开始插件条目(enabled: boolean): 插件条目 {
  return {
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
  };
}

describe("PluginPageSlot", () => {
  it("插件启用 → 渲染插件页面（开始页：版本行出现）", async () => {
    const 包装 = mount(PluginPageSlot, { props: { 槽名: "page:start" } });
    await vi.waitFor(() => expect(包装.find('[data-testid="版本行"]').exists()).toBe(true));
  });

  it("插件禁用 → 页面不可达：插件页不渲染，显示禁用空态", async () => {
    vi.mocked(查插件清单).mockResolvedValueOnce([开始插件条目(false)]);
    const 包装 = mount(PluginPageSlot, { props: { 槽名: "page:start" } });
    await vi.waitFor(() => expect(包装.text()).toContain("页面不可用"));
    expect(包装.find('[data-testid="版本行"]').exists()).toBe(false);
    expect(包装.text()).toContain("提供此页面的插件已被禁用");
  });

  it("plugin.list 失败 → 按默认启用降级，页面照常渲染", async () => {
    vi.mocked(查插件清单).mockRejectedValueOnce(new Error("IPC 未就绪"));
    const 包装 = mount(PluginPageSlot, { props: { 槽名: "page:start" } });
    await vi.waitFor(() => expect(包装.find('[data-testid="版本行"]').exists()).toBe(true));
    expect(包装.text()).not.toContain("页面不可用");
  });

  it("槽无提供者 → 显示未提供空态（清单被拒/未登记的槽）", async () => {
    const 包装 = mount(PluginPageSlot, { props: { 槽名: "page:home" } });
    await vi.waitFor(() => expect(包装.text()).toContain("页面未提供"));
  });
});
