// 下拉选择测试喵 选项渲染/v-model 回写/禁用（测试.md §3.4）
import { describe, expect, it, vi } from "vitest";
import { mount } from "@vue/test-utils";
import Select from "./Select.vue";

const 选项样例 = [
  { 值: "a", 标签: "甲" },
  { 值: "b", 标签: "乙" },
];

describe("Select", () => {
  it("选项渲染为原生 option（值 + 标签）", () => {
    const 包装 = mount(Select, { props: { 选项: 选项样例, modelValue: "b" } });
    const 选项们 = 包装.findAll("option");
    expect(选项们).toHaveLength(2);
    expect(选项们[0]!.text()).toBe("甲");
    expect(选项们[1]!.attributes("value")).toBe("b");
    expect((包装.find("select").element as HTMLSelectElement).value).toBe("b");
  });

  it("选择经 v-model 回写选中值", async () => {
    const 回写 = vi.fn();
    const 包装 = mount(Select, {
      props: { 选项: 选项样例, modelValue: "a", "onUpdate:modelValue": 回写 },
    });
    await 包装.find("select").setValue("b");
    expect(回写).toHaveBeenCalledWith("b");
  });

  it("禁用态落到原生 disabled", () => {
    const 包装 = mount(Select, { props: { 选项: 选项样例, modelValue: "a", 禁用: true } });
    expect(包装.find("select").attributes("disabled")).toBeDefined();
  });
});
