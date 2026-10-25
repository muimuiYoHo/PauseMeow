// 外观应用测试喵 data-* 挂载与恢复/跟随链路（测试.md §3：IPC 用 mock）
import { describe, expect, it, vi, beforeEach } from "vitest";

vi.mock("../services", () => ({
  查外观设置: vi.fn(),
  设外观设置: vi.fn(),
  订阅外观变化: vi.fn(),
}));

import { 查外观设置, 设外观设置, 订阅外观变化 } from "../services";
import { 应用外观, 恢复外观, 跟随外观变化, 改外观 } from "./appearance";
import type { 外观状态 } from "../services";

const 样例: 外观状态 = {
  theme: "dark",
  material: "mica",
  mode: "concise",
  keepOnBlur: false,
};

describe("应用外观（挂 data-*）", () => {
  beforeEach(() => {
    document.documentElement.dataset.theme = "";
    document.documentElement.dataset.material = "";
    document.documentElement.dataset.mode = "";
  });

  it("三样写到 html data-theme/data-material/data-mode", () => {
    应用外观(样例);
    const 根 = document.documentElement;
    expect(根.dataset.theme).toBe("dark");
    expect(根.dataset.material).toBe("mica");
    expect(根.dataset.mode).toBe("concise");
  });

  it("keepOnBlur 不落 data-*（它是窗口行为，不是 CSS 依据）", () => {
    应用外观({ ...样例, keepOnBlur: true });
    expect(document.documentElement.dataset.keepOnBlur).toBeUndefined();
  });

  it("重复应用同值不抛错（changed 事件重放）", () => {
    应用外观(样例);
    应用外观(样例);
    expect(document.documentElement.dataset.material).toBe("mica");
  });
});

describe("启动恢复与跟随", () => {
  it("恢复外观：get → 应用 → 返回状态", async () => {
    vi.mocked(查外观设置).mockResolvedValueOnce(样例);
    const 状态 = await 恢复外观();
    expect(状态).toEqual(样例);
    expect(document.documentElement.dataset.theme).toBe("dark");
  });

  it("恢复外观失败向上抛（main.ts catch 回退 index.html 默认值）", async () => {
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
  it("set 返回值立即应用（不等 changed 事件）", async () => {
    vi.mocked(设外观设置).mockResolvedValueOnce({ theme: "light", material: "acrylic", mode: "explore", keepOnBlur: true });
    const 状态 = await 改外观({ theme: "dark" });
    expect(设外观设置).toHaveBeenCalledWith({ theme: "dark" });
    expect(状态.material).toBe("acrylic");
    expect(document.documentElement.dataset.theme).toBe("light");
  });
});
