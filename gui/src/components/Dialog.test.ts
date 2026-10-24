// 对话框测试喵 Teleport 到 body / role=dialog / 关闭三通道（关闭钮/Esc/遮罩空白点击）
import { describe, expect, it, afterEach } from "vitest";
import { mount } from "@vue/test-utils";
import Dialog from "./Dialog.vue";

describe("Dialog", () => {
  afterEach(() => {
    // Teleport 内容挂在 document.body，逐例卸载避免串场
    document.body.innerHTML = "";
  });

  it("打开时面板 Teleport 到 body，role=dialog + aria-modal + 标题可访问名", () => {
    mount(Dialog, {
      props: { 打开: true, 标题: "确认导出" },
      slots: { default: "正文内容" },
    });
    const 面板 = document.body.querySelector("[role='dialog']")!;
    expect(面板).not.toBeNull();
    expect(面板.getAttribute("aria-modal")).toBe("true");
    expect(面板.getAttribute("aria-label")).toBe("确认导出");
    expect(面板.textContent).toContain("正文内容");
  });

  it("关闭态不渲染任何内容", () => {
    mount(Dialog, { props: { 打开: false, 标题: "确认导出" } });
    expect(document.body.querySelector(".遮罩")).toBeNull();
  });

  it("关闭按钮（aria-label=关闭）点击发 关闭 事件", async () => {
    const 包装 = mount(Dialog, { props: { 打开: true, 标题: "确认导出" } });
    const 关闭钮 = document.body.querySelector("button[aria-label='关闭']")!;
    expect(关闭钮).not.toBeNull();
    关闭钮.dispatchEvent(new Event("click", { bubbles: true }));
    await 包装.vm.$nextTick();
    expect(包装.emitted("关闭")).toHaveLength(1);
  });

  it("Esc 发 关闭 事件（监听挂 document，焦点任意位置可用）", async () => {
    const 包装 = mount(Dialog, { props: { 打开: true, 标题: "确认导出" } });
    document.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape" }));
    await 包装.vm.$nextTick();
    expect(包装.emitted("关闭")).toHaveLength(1);
  });

  it("遮罩空白点击发 关闭 事件；底部 slot 仅在传入时渲染", async () => {
    const 包装 = mount(Dialog, {
      props: { 打开: true, 标题: "确认导出" },
      slots: { 底部: "<button type='button'>确定</button>" },
    });
    const 遮罩 = document.body.querySelector(".遮罩")!;
    遮罩.dispatchEvent(new MouseEvent("click", { bubbles: true }));
    await 包装.vm.$nextTick();
    expect(包装.emitted("关闭")).toHaveLength(1);
    expect(document.body.querySelector("footer")!.textContent).toContain("确定");
  });
});
