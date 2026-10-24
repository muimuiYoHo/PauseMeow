// 外观菜单测试喵 三轴切换入口（T0-04：mui 下效果禁用；选择走 app/appearance 服务）
import { describe, expect, it, vi } from "vitest";
import { mount } from "@vue/test-utils";

vi.mock("../services", () => ({
  订阅外观变化: vi.fn(async () => () => {}),
  查外观设置: vi.fn(),
  Ipc错误: class Ipc错误 extends Error {},
}));
vi.mock("../app/appearance", () => ({
  改外观: vi.fn(),
}));

import { 查外观设置 } from "../services";
import { 改外观 } from "../app/appearance";
import AppearanceMenu from "./AppearanceMenu.vue";

describe("AppearanceMenu", () => {
  it("入口按钮保留「外观」可访问名（TitleBar 契约）", () => {
    vi.mocked(查外观设置).mockResolvedValueOnce({ theme: "light", style: "mui", effect: "none" });
    const 包装 = mount(AppearanceMenu);
    expect(包装.find("button").attributes("aria-label")).toBe("外观");
  });

  it("打开菜单：三组选项齐全且选中态来自外观状态", async () => {
    vi.mocked(查外观设置).mockResolvedValueOnce({ theme: "dark", style: "windows", effect: "mica" });
    const 包装 = mount(AppearanceMenu);
    await vi.waitFor(() => expect(查外观设置).toHaveBeenCalled());
    await 包装.find("button").trigger("click");

    const 选项们 = 包装.findAll('[role="menuitemradio"]');
    expect(选项们.map((o) => o.text())).toEqual(["浅色", "深色", "mui", "Windows", "透明", "亚克力", "云母"]);
    const 选中的 = 选项们.filter((o) => o.attributes("aria-checked") === "true");
    expect(选中的.map((o) => o.text())).toEqual(["深色", "Windows", "云母"]);
  });

  it("mui 风格下效果三选项禁用（外观.md：mui 固定透明）", async () => {
    vi.mocked(查外观设置).mockResolvedValueOnce({ theme: "light", style: "mui", effect: "none" });
    const 包装 = mount(AppearanceMenu);
    await vi.waitFor(() => expect(查外观设置).toHaveBeenCalled());
    await 包装.find("button").trigger("click");

    const 效果选项 = 包装.findAll('[role="menuitemradio"]').slice(4);
    expect(效果选项.map((o) => o.attributes("disabled"))).toEqual(["", "", ""]);
  });

  it("windows 风格下选 acrylic → 改外观带 effect 参数", async () => {
    vi.mocked(查外观设置).mockResolvedValueOnce({ theme: "light", style: "windows", effect: "mica" });
    vi.mocked(改外观).mockResolvedValueOnce({ theme: "light", style: "windows", effect: "acrylic" });
    const 包装 = mount(AppearanceMenu);
    await vi.waitFor(() => expect(查外观设置).toHaveBeenCalled());
    await 包装.find("button").trigger("click");

    await 包装.findAll('[role="menuitemradio"]')[5].trigger("click");
    expect(改外观).toHaveBeenCalledWith({ effect: "acrylic" });
  });

  it("选深色主题 → 改外观带 theme 参数；返回值更新选中态", async () => {
    vi.mocked(查外观设置).mockResolvedValueOnce({ theme: "light", style: "mui", effect: "none" });
    vi.mocked(改外观).mockResolvedValueOnce({ theme: "dark", style: "mui", effect: "none" });
    const 包装 = mount(AppearanceMenu);
    await vi.waitFor(() => expect(查外观设置).toHaveBeenCalled());
    await 包装.find("button").trigger("click");

    await 包装.findAll('[role="menuitemradio"]')[1].trigger("click");
    expect(改外观).toHaveBeenCalledWith({ theme: "dark" });
    await vi.waitFor(() =>
      expect(
        包装
          .findAll('[role="menuitemradio"]')
          .filter((o) => o.attributes("aria-checked") === "true")
          .map((o) => o.text()),
      ).toEqual(["深色", "mui", "透明"]),
    );
  });
});
