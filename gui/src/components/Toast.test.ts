// 提示条测试喵 role=status 播报位/色调类切换（P0 呈现层最小集）
import { describe, expect, it } from "vitest";
import { mount } from "@vue/test-utils";
import Toast from "./Toast.vue";

describe("Toast", () => {
  it("消息渲染在 role=status（读屏播报），缺省 info 色调", () => {
    const 包装 = mount(Toast, { props: { 消息: "已保存" } });
    expect(包装.find("[role='status']").exists()).toBe(true);
    expect(包装.text()).toContain("已保存");
    expect(包装.find(".提示条").classes()).toContain("info");
  });

  it("error 色调切换类（样式端转危险红）", () => {
    const 包装 = mount(Toast, { props: { 消息: "导出失败", 色调: "error" } });
    expect(包装.find(".提示条").classes()).toContain("error");
  });
});
