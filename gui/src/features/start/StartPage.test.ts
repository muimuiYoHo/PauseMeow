// 开始页测试喵 版本显示 + ping 自检三态（逻辑承接自 ContentPlaceholder，T0-05 路由化）
import { describe, expect, it, vi } from "vitest";
import { mount } from "@vue/test-utils";

// services 层整个 mock；Ipc错误必须是真 class（组件里 instanceof 收窄）
vi.mock("../../services", () => {
  class Ipc错误 extends Error {
    constructor(
      public code: string,
      message: string,
      public detail?: string,
    ) {
      super(message);
    }
  }
  return {
    Ipc错误,
    连通测试: vi.fn(),
    查应用信息: vi.fn(),
  };
});

import { Ipc错误, 连通测试, 查应用信息 } from "../../services";
import StartPage from "./StartPage.vue";

describe("StartPage", () => {
  it("挂载后走 app.info 并显示版本", async () => {
    vi.mocked(查应用信息).mockResolvedValueOnce({
      name: "PauseMeow",
      version: "0.5.0",
      build: "release",
      theme: "light",
    });
    const 包装 = mount(StartPage);
    await vi.waitFor(() => expect(包装.find('[data-testid="版本行"]').text()).toContain("0.5.0"));
    expect(包装.find('[data-testid="版本行"]').text()).toContain("release");
  });

  it("app.info 失败时显示版本错误态", async () => {
    vi.mocked(查应用信息).mockRejectedValueOnce(new Error("IPC 未就绪"));
    const 包装 = mount(StartPage);
    await vi.waitFor(() =>
      expect(包装.find('[data-testid="版本行"]').text()).toContain("版本获取失败"),
    );
  });

  it("ping 成功 → 往返正常", async () => {
    vi.mocked(连通测试).mockResolvedValueOnce("pong");
    const 包装 = mount(StartPage);
    await 包装.find("button").trigger("click");
    await vi.waitFor(() => expect(包装.text()).toContain("往返正常"));
  });

  it("ping 失败 → 自检失败 + code，按钮恢复可点", async () => {
    vi.mocked(连通测试).mockRejectedValueOnce(new Ipc错误("ipc.unexpected", "", "炸了"));
    const 包装 = mount(StartPage);
    await 包装.find("button").trigger("click");
    await vi.waitFor(() => expect(包装.text()).toContain("自检失败"));
    expect(包装.text()).toContain("ipc.unexpected");
    expect(包装.find("button").attributes("disabled")).toBeUndefined();
  });

  it("自检中按钮禁用（loading 态）", async () => {
    let 放行: (值: "pong") => void = () => {};
    vi.mocked(连通测试).mockReturnValueOnce(new Promise((r) => (放行 = r)));
    const 包装 = mount(StartPage);
    const 点击 = 包装.find("button").trigger("click");
    await 包装.vm.$nextTick();
    expect(包装.find("button").attributes("disabled")).toBeDefined();
    放行("pong");
    await 点击;
  });

  it("页头渲染页面标题", () => {
    const 包装 = mount(StartPage);
    expect(包装.find("h2").text()).toBe("开始");
  });
});
