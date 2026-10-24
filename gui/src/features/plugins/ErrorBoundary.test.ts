// ErrorBoundary 测试喵 插件渲染异常隔离：回退占位 + 宿主不崩 + 重试（T0-07；插件.md §4.5）
import { describe, expect, it } from "vitest";
import { defineComponent, h, nextTick } from "vue";
import { mount } from "@vue/test-utils";
import ErrorBoundary from "./ErrorBoundary.vue";

/** 一挂载就炸的假插件页面（setup 抛错）。 */
const 会炸的页面 = defineComponent({
  name: "会炸的页面",
  setup(): never {
    throw new Error("插件炸了");
  },
  render: () => null,
});

describe("ErrorBoundary", () => {
  it("子组件正常 → 原样渲染插槽内容", () => {
    const 包装 = mount(ErrorBoundary, {
      props: { 隔离名: "page:test" },
      slots: { default: () => h("p", { "data-testid": "正常内容" }, "页面内容") },
    });
    expect(包装.find('[data-testid="正常内容"]').exists()).toBe(true);
    expect(包装.find('[data-testid="插件错误边界"]').exists()).toBe(false);
  });

  it("子组件渲染抛错 → 显示回退占位，不向宿主传播", async () => {
    const 包装 = mount(ErrorBoundary, {
      props: { 隔离名: "page:test" },
      slots: { default: () => h(会炸的页面) },
    });
    await nextTick();
    await nextTick();
    expect(包装.find('[data-testid="插件错误边界"]').exists()).toBe(true);
    expect(包装.text()).toContain("插件页面出错");
    expect(包装.text()).toContain("page:test");
  });

  it("异常只隔离在边界内，边界外的宿主内容照常（宿主不崩）", async () => {
    // 用 h() 组树而非 template：运行时编译器不认中文组件标签（会被当普通元素渲染），
    // SFC 生产代码由 @vitejs/plugin-vue 预编译，无此限制
    const 宿主 = defineComponent({
      setup() {
        return () =>
          h("div", [
            h("p", { "data-testid": "宿主部分" }, "宿主还在"),
            h(ErrorBoundary, { 隔离名: "page:test" }, { default: () => h(会炸的页面) }),
            h("p", { "data-testid": "宿主尾部" }, "宿主尾部"),
          ]);
      },
    });
    const 包装 = mount(宿主);
    await nextTick();
    await nextTick();
    expect(包装.find('[data-testid="宿主部分"]').text()).toBe("宿主还在");
    expect(包装.find('[data-testid="宿主尾部"]').exists()).toBe(true);
    expect(包装.find('[data-testid="插件错误边界"]').exists()).toBe(true);
  });

  it("重试 → 清错误重新挂载子组件（仍炸则继续兜住）", async () => {
    const 包装 = mount(ErrorBoundary, {
      props: { 隔离名: "page:test" },
      slots: { default: () => h(会炸的页面) },
    });
    await nextTick();
    await nextTick();
    expect(包装.find('[data-testid="插件错误边界"]').exists()).toBe(true);

    await 包装.find("button").trigger("click");
    await nextTick();
    await nextTick();
    // 子组件重新挂载后再次抛错 → 边界再次接住（不崩、不外泄）
    expect(包装.find('[data-testid="插件错误边界"]').exists()).toBe(true);
  });
});
