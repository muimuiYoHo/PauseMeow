// 页签测试喵 tablist/tab 角色与 aria-selected/切换回写（测试.md §3.4：可访问性要点）
import { describe, expect, it, vi } from "vitest";
import { mount } from "@vue/test-utils";
import Tabs from "./Tabs.vue";

const 页签样例 = [
  { 键: "all", 标签: "全部" },
  { 键: "done", 标签: "已完成" },
];

describe("Tabs", () => {
  it("渲染 role=tablist/tab，选中签标 aria-selected", () => {
    const 包装 = mount(Tabs, { props: { 页签: 页签样例, modelValue: "done" } });
    expect(包装.find("[role='tablist']").exists()).toBe(true);
    const 签们 = 包装.findAll("[role='tab']");
    expect(签们.map((签) => 签.text())).toEqual(["全部", "已完成"]);
    expect(签们[0]!.attributes("aria-selected")).toBe("false");
    expect(签们[1]!.attributes("aria-selected")).toBe("true");
    expect(签们[1]!.classes()).toContain("选中");
  });

  it("点击页签经 v-model 回写键", async () => {
    const 回写 = vi.fn();
    const 包装 = mount(Tabs, {
      props: { 页签: 页签样例, modelValue: "all", "onUpdate:modelValue": 回写 },
    });
    await 包装.findAll("[role='tab']")[1]!.trigger("click");
    expect(回写).toHaveBeenCalledWith("done");
  });
});
