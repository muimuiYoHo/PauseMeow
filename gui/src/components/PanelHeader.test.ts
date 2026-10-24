// 面板头测试喵 标题渲染 + 操作 slot（P0 呈现层最小集）
import { describe, expect, it } from "vitest";
import { mount } from "@vue/test-utils";
import PanelHeader from "./PanelHeader.vue";

describe("PanelHeader", () => {
  it("渲染标题（h2，页面内二级标题）", () => {
    const 包装 = mount(PanelHeader, { props: { 标题: "工作" } });
    expect(包装.find("h2").text()).toBe("工作");
  });

  it("操作 slot 渲染在头部（右侧动作位）", () => {
    const 包装 = mount(PanelHeader, {
      props: { 标题: "工作" },
      slots: { default: "<button type='button'>刷新</button>" },
    });
    expect(包装.find(".操作区 button").text()).toBe("刷新");
  });
});
