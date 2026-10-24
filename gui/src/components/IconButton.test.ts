// 图标按钮测试喵 可访问名（标签 → aria-label/title）/禁用/点击（测试.md §3.4）
import { describe, expect, it, vi } from "vitest";
import { mount } from "@vue/test-utils";
import IconButton from "./IconButton.vue";

describe("IconButton", () => {
  it("标签落到 aria-label 与 title（图标无文字，这是唯一可访问名）", () => {
    const 包装 = mount(IconButton, {
      props: { 标签: "关闭" },
      slots: { default: "<svg />" },
    });
    expect(包装.find("button").attributes("aria-label")).toBe("关闭");
    expect(包装.find("button").attributes("title")).toBe("关闭");
    expect(包装.find("svg").exists()).toBe(true);
  });

  it("禁用态落到原生 disabled（jsdom 按规范不给禁用钮派发 click）", () => {
    const 包装 = mount(IconButton, { props: { 标签: "关闭", 禁用: true } });
    expect(包装.find("button").attributes("disabled")).toBeDefined();
  });

  it("点击触发使用方处理器（原生冒泡，无需重发事件）", async () => {
    const 处理 = vi.fn();
    const 包装 = mount(IconButton, {
      props: { 标签: "关闭" },
      attrs: { onClick: 处理 },
    });
    await 包装.find("button").trigger("click");
    expect(处理).toHaveBeenCalledTimes(1);
  });
});
