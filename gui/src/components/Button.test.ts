// 基础按钮测试喵 可访问名/禁用态/变体类（测试.md §3.4：断言可访问性要点与关键类）
import { describe, expect, it, vi } from "vitest";
import { mount } from "@vue/test-utils";
import Button from "./Button.vue";

describe("Button", () => {
  it("渲染插槽文字为可访问名，缺省 secondary 变体", () => {
    const 包装 = mount(Button, { slots: { default: "保存" } });
    const 按钮 = 包装.find("button");
    expect(按钮.text()).toBe("保存");
    expect(按钮.classes()).toContain("按钮");
    expect(按钮.classes()).toContain("secondary");
  });

  it("禁用态落到原生 disabled 属性，变体类随 prop 切换", () => {
    const 包装 = mount(Button, { props: { 变体: "danger", 禁用: true } });
    expect(包装.find("button").attributes("disabled")).toBeDefined();
    expect(包装.find("button").classes()).toContain("danger");
  });

  it("点击可触发使用方处理器（原生冒泡，无需重发事件）", async () => {
    const 处理 = vi.fn();
    const 包装 = mount(Button, { attrs: { onClick: 处理 }, slots: { default: "点我" } });
    await 包装.find("button").trigger("click");
    expect(处理).toHaveBeenCalledTimes(1);
  });
});
