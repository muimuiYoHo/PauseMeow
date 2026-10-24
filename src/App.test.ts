// 应用壳测试喵 UI 清空后只验「壳能挂载」（组件细节等页面重写后再补）
import { describe, expect, it } from "vitest";
import { mount } from "@vue/test-utils";
import App from "./App.vue";

describe("App 壳", () => {
  it("能挂载并渲染根容器", () => {
    const 包装 = mount(App);
    expect(包装.find(".壳").exists()).toBe(true);
  });
});
