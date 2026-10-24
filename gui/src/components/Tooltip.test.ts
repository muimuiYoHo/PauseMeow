// 气泡提示测试喵 role=tooltip 常驻 DOM + 内容（显隐是纯 CSS，jsdom 不算样式，只断结构）
import { describe, expect, it } from "vitest";
import { mount } from "@vue/test-utils";
import Tooltip from "./Tooltip.vue";

describe("Tooltip", () => {
  it("气泡渲染 role=tooltip 与内容，触发区渲染插槽", () => {
    const 包装 = mount(Tooltip, {
      props: { 内容: "导出前会先分析整段视频" },
      slots: { default: "<button type='button'>导出</button>" },
    });
    const 气泡 = 包装.find("[role='tooltip']");
    expect(气泡.exists()).toBe(true);
    expect(气泡.text()).toBe("导出前会先分析整段视频");
    expect(包装.find("button").text()).toBe("导出");
  });
});
