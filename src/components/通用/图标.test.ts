// 图标组件测试喵 锁住「名字 → data URI」查表：返回名字会让 mask 请求相对路径 404，图标空白
import { describe, expect, it } from "vitest";
import { mount } from "@vue/test-utils";
import Icon from "./图标.vue";

describe("通用/图标", () => {
  it("已注册名字落到 --图标 的是 data URI，不是名字本身", () => {
    const 包装 = mount(Icon, { props: { 图标名称: "新建项目", 尺寸: "Terra" } });
    const 图标 = 包装.find(".图标").element as HTMLElement;
    const 值 = 图标.style.getPropertyValue("--图标");
    expect(值.startsWith('url("data:image/svg+xml,')).toBe(true);
    expect(值).not.toContain("新建项目");
  });

  it("未注册名字走占位分支，不产出 --图标", () => {
    const 包装 = mount(Icon, { props: { 图标名称: "不存在的图标" } });
    expect(包装.find(".占位").exists()).toBe(true);
    const 占位 = 包装.find(".占位").element as HTMLElement;
    expect(占位.style.getPropertyValue("--图标")).toBe("");
  });
});