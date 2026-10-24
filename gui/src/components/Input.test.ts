// 文本输入测试喵 v-model 回写/占位/禁用/无效态（测试.md §3.4：禁用态要点）
import { describe, expect, it, vi } from "vitest";
import { mount } from "@vue/test-utils";
import Input from "./Input.vue";

describe("Input", () => {
  it("输入经 v-model 回写；占位落到 placeholder", async () => {
    const 回写 = vi.fn();
    const 包装 = mount(Input, {
      props: { modelValue: "", "onUpdate:modelValue": 回写, 占位: "输入名称" },
    });
    expect(包装.find("input").attributes("placeholder")).toBe("输入名称");
    await 包装.find("input").setValue("暂停喵");
    expect(回写).toHaveBeenCalledWith("暂停喵");
  });

  it("modelValue 变化反映到输入框值", async () => {
    const 包装 = mount(Input, { props: { modelValue: "初始" } });
    expect((包装.find("input").element as HTMLInputElement).value).toBe("初始");
  });

  it("禁用态落到原生 disabled；无效态加类并标 aria-invalid", () => {
    const 包装 = mount(Input, { props: { modelValue: "", 禁用: true, 无效: true } });
    const 输入框 = 包装.find("input");
    expect(输入框.attributes("disabled")).toBeDefined();
    expect(输入框.classes()).toContain("无效");
    expect(输入框.attributes("aria-invalid")).toBe("true");
  });
});
