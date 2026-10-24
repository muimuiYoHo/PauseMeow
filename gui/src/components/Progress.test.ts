// 进度条测试喵 progressbar 语义（valuenow/范围）与确定/不确定两态
import { describe, expect, it } from "vitest";
import { mount } from "@vue/test-utils";
import Progress from "./Progress.vue";

describe("Progress", () => {
  it("确定态：aria-valuenow 收窄到 0-100，填充宽度随值", () => {
    const 包装 = mount(Progress, { props: { 数值: 40, 标签: "分析进度" } });
    const 条 = 包装.find("[role='progressbar']");
    expect(条.attributes("aria-label")).toBe("分析进度");
    expect(条.attributes("aria-valuemin")).toBe("0");
    expect(条.attributes("aria-valuemax")).toBe("100");
    expect(条.attributes("aria-valuenow")).toBe("40");
    expect(包装.find(".填充").attributes("style")).toContain("width: 40%");
  });

  it("越界值收窄（150 → 100）", () => {
    const 包装 = mount(Progress, { props: { 数值: 150, 标签: "进度" } });
    expect(包装.find("[role='progressbar']").attributes("aria-valuenow")).toBe("100");
  });

  it("不确定态：无 valuenow，填充走动画类", () => {
    const 包装 = mount(Progress, { props: { 标签: "等待中" } });
    expect(包装.find("[role='progressbar']").attributes("aria-valuenow")).toBeUndefined();
    expect(包装.find(".填充").classes()).toContain("不确定");
  });
});
