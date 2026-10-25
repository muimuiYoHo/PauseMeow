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
  theme: "auto",
  resolvedTheme: "dark",
  material: "mica",
};

describe("应用外观（挂 data-*）", () => {
  beforeEach(() => {
    document.documentElement.dataset.theme = "";
    document.documentElement.dataset.material = "";
  });

  it("写生效主题而不是用户选择：auto 不能落进 DOM", () => {
    应用外观(样例);
    const 根 = document.documentElement;
    // theme 是 auto，但 CSS 只认具体明暗，必须写 resolvedTheme
    expect(根.dataset.theme).toBe("dark");
    expect(根.dataset.material).toBe("mica");
  });

  it("不再有 data-mode（高级模式已并入材质）", () => {
    应用外观(样例);
    expect(document.documentElement.dataset.mode).toBeUndefined();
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

  it("跟随外观变化：事件到达即重应用", async () => {
    let 回调: ((状态: 外观状态) => void) | undefined;
    vi.mocked(订阅外观变化).mockImplementationOnce(async (处理) => {
      回调 = 处理;
      return () => {};
    });
    await 跟随外观变化();
    回调?.(样例);
    expect(document.documentElement.dataset.theme).toBe("dark");
  });

  it("改外观：set → 应用 → 返回新状态", async () => {
    vi.mocked(设外观设置).mockResolvedValueOnce({ theme: "light", resolvedTheme: "light", material: "acrylic" });
    const 状态 = await 改外观({ theme: "light" });
    expect(状态.resolvedTheme).toBe("light");
    expect(document.documentElement.dataset.theme).toBe("light");
  });
});
