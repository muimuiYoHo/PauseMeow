// 外观应用测试喵 三轴挂 html data-* + 窗口材质联动（T0-04；测试.md §3：IPC 用 mock）
import { describe, expect, it, vi, beforeEach } from "vitest";

vi.mock("../services", () => ({
  查外观设置: vi.fn(),
  设外观设置: vi.fn(),
  订阅外观变化: vi.fn(),
}));
vi.mock("../platform/window", () => ({
  应用窗口效果: vi.fn(async () => {}),
}));

import { 查外观设置, 设外观设置, 订阅外观变化 } from "../services";
import { 应用窗口效果 } from "../platform/window";
import { 应用外观, 恢复外观, 跟随外观变化, 改外观 } from "./appearance";

describe("应用外观（挂 data-* 与窗口材质）", () => {
  beforeEach(() => {
    document.documentElement.dataset.theme = "";
    document.documentElement.dataset.style = "";
    document.documentElement.dataset.effect = "";
  });

  it("三轴写到 html data-theme/data-style/data-effect", () => {
    应用外观({ theme: "dark", style: "windows", effect: "mica" });
    const 根 = document.documentElement;
    expect(根.dataset.theme).toBe("dark");
    expect(根.dataset.style).toBe("windows");
    expect(根.dataset.effect).toBe("mica");
  });

  it("mui（effect=none）→ 窗口清材质；windows+acrylic → 系统材质", () => {
    应用外观({ theme: "light", style: "mui", effect: "none" });
    expect(应用窗口效果).toHaveBeenCalledWith("none");
    应用外观({ theme: "dark", style: "windows", effect: "acrylic" });
    expect(应用窗口效果).toHaveBeenCalledWith("acrylic");
  });
});

describe("启动恢复与跟随", () => {
  it("恢复外观：get → 应用 → 返回生效状态", async () => {
    vi.mocked(查外观设置).mockResolvedValueOnce({ theme: "dark", style: "mui", effect: "none" });
    const 状态 = await 恢复外观();
    expect(状态).toEqual({ theme: "dark", style: "mui", effect: "none" });
    expect(document.documentElement.dataset.theme).toBe("dark");
  });

  it("恢复外观失败向上抛（main.ts catch 回退 index.html 默认三轴）", async () => {
    vi.mocked(查外观设置).mockRejectedValueOnce(new Error("IPC 未就绪"));
    await expect(恢复外观()).rejects.toThrow("IPC 未就绪");
  });

  it("跟随外观变化：把应用外观挂到 changed 订阅上", async () => {
    const 取消 = vi.fn();
    vi.mocked(订阅外观变化).mockResolvedValueOnce(取消);
    const 返回 = await 跟随外观变化();
    expect(订阅外观变化).toHaveBeenCalledTimes(1);
    返回();
    expect(取消).toHaveBeenCalledTimes(1);
  });
});

describe("改外观", () => {
  it("set 返回归一生效值 → 立即应用（不等 changed 事件）", async () => {
    vi.mocked(设外观设置).mockResolvedValueOnce({ theme: "light", style: "mui", effect: "none" });
    const 状态 = await 改外观({ theme: "dark" });
    expect(设外观设置).toHaveBeenCalledWith({ theme: "dark" });
    expect(状态).toEqual({ theme: "light", style: "mui", effect: "none" });
    expect(document.documentElement.dataset.theme).toBe("light");
  });
});
