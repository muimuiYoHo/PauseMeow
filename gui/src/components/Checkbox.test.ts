// 复选框测试喵 勾选 v-model/标签文字/禁用（测试.md §3.4：可访问性要点）
import { describe, expect, it, vi } from "vitest";
import { mount } from "@vue/test-utils";
import Checkbox from "./Checkbox.vue";

describe("Checkbox", () => {
  it("原生 checkbox 勾选经 v-model 回写布尔", async () => {
    const 回写 = vi.fn();
    const 包装 = mount(Checkbox, {
      props: { modelValue: false, "onUpdate:modelValue": 回写, 标签: "启用悬浮窗" },
    });
    expect(包装.text()).toContain("启用悬浮窗");
    await 包装.find("input[type='checkbox']").setValue(true);
    expect(回写).toHaveBeenCalledWith(true);
  });

  it("modelValue=true 反映为原生 checked", () => {
    const 包装 = mount(Checkbox, { props: { modelValue: true } });
    expect((包装.find("input").element as HTMLInputElement).checked).toBe(true);
  });

  it("禁用态落到原生 disabled", () => {
    const 包装 = mount(Checkbox, { props: { modelValue: false, 禁用: true } });
    expect(包装.find("input").attributes("disabled")).toBeDefined();
    expect(包装.find("label").classes()).toContain("禁用态");
  });
});
