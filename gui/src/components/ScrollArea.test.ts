// 滚动区测试喵 容器渲染 + slot 内容（滚动条外观是 CSS，jsdom 只断结构）
import { describe, expect, it } from "vitest";
import { mount } from "@vue/test-utils";
import ScrollArea from "./ScrollArea.vue";

describe("ScrollArea", () => {
  it("渲染 slot 内容在滚动容器内", () => {
    const 包装 = mount(ScrollArea, {
      slots: { default: "<p>长列表内容</p>" },
    });
    expect(包装.find(".滚动区").exists()).toBe(true);
    expect(包装.find("p").text()).toBe("长列表内容");
  });
});
