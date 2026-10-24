// 空态测试喵 标题/提示渲染与操作 slot（P0 呈现层最小集）
import { describe, expect, it } from "vitest";
import { mount } from "@vue/test-utils";
import EmptyState from "./EmptyState.vue";

describe("EmptyState", () => {
  it("渲染标题与提示", () => {
    const 包装 = mount(EmptyState, { props: { 标题: "暂无数据", 提示: "先打开一段视频" } });
    expect(包装.text()).toContain("暂无数据");
    expect(包装.text()).toContain("先打开一段视频");
  });

  it("提示可省略；操作 slot 只在传入时渲染", () => {
    expect(mount(EmptyState, { props: { 标题: "空" } }).find(".提示").exists()).toBe(false);
    const 有操作 = mount(EmptyState, {
      props: { 标题: "空" },
      slots: { default: "<button type='button'>去打开</button>" },
    });
    expect(有操作.find(".操作 button").text()).toBe("去打开");
  });
});
