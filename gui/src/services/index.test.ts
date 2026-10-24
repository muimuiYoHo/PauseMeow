// IPC 封装测试喵 错误映射与事件订阅 v:1 校验（编码.md §2 前端：IPC 失败映射为类型化错误）
// Tauri api 整个 mock（测试.md §3：网络/IPC 用注入或 mock），不发真 IPC。

import { describe, expect, it, vi } from "vitest";

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(),
}));
vi.mock("@tauri-apps/api/event", () => ({
  listen: vi.fn(),
}));

import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { Ipc错误, 连通测试, 查应用信息, 查外观设置, 设外观设置, 订阅事件, 订阅外观变化 } from "./index";

describe("命令错误映射", () => {
  it("应答原样透传（ping → pong）", async () => {
    vi.mocked(invoke).mockResolvedValueOnce("pong");
    await expect(连通测试()).resolves.toBe("pong");
  });

  it("契约形状拒绝 → Ipc错误（code/message/detail 对齐 §3.3）", async () => {
    vi.mocked(invoke).mockRejectedValueOnce({
      code: "analysis.busy",
      message: "分析已在进行",
      detail: "projectId=1",
    });
    const 错误 = await 查应用信息().catch((e: unknown) => e);
    expect(错误).toBeInstanceOf(Ipc错误);
    expect(错误).toMatchObject({
      name: "IpcError",
      code: "analysis.busy",
      message: "分析已在进行",
      detail: "projectId=1",
    });
  });

  it("detail 缺省 → Ipc错误.detail 为 undefined", async () => {
    vi.mocked(invoke).mockRejectedValueOnce({ code: "a.b", message: "文" });
    const 错误 = (await 连通测试().catch((e: unknown) => e)) as Ipc错误;
    expect(错误.code).toBe("a.b");
    expect(错误.detail).toBeUndefined();
  });

  it("非契约形状拒绝 → ipc.unexpected，原文进 detail、message 为空", async () => {
    vi.mocked(invoke).mockRejectedValueOnce("命令不存在：demo.x");
    const 错误 = (await 连通测试().catch((e: unknown) => e)) as Ipc错误;
    expect(错误).toBeInstanceOf(Ipc错误);
    expect(错误.code).toBe("ipc.unexpected");
    expect(错误.message).toBe("");
    expect(错误.detail).toBe("命令不存在：demo.x");
  });
});

describe("外观命令（T0-04）", () => {
  it("appearance.get 透传应答（生效三轴）", async () => {
    const 生效 = { theme: "dark", style: "windows", effect: "mica" } as const;
    vi.mocked(invoke).mockResolvedValueOnce(生效);
    await expect(查外观设置()).resolves.toEqual(生效);
    expect(vi.mocked(invoke)).toHaveBeenCalledWith("appearance.get", undefined);
  });

  it("appearance.set 带修改参数；Rust 拒绝时映射为 Ipc错误", async () => {
    const 生效 = { theme: "light", style: "mui", effect: "none" } as const;
    vi.mocked(invoke).mockResolvedValueOnce(生效);
    await expect(设外观设置({ theme: "dark" })).resolves.toEqual(生效);
    expect(vi.mocked(invoke)).toHaveBeenCalledWith("appearance.set", { theme: "dark" });

    // 非法值校验在 Rust 侧（application::appearance::解析）；这里验证拒绝形状 → Ipc错误
    vi.mocked(invoke).mockRejectedValueOnce({ code: "appearance.invalidEffect", message: "外观值不合法" });
    const 错误 = (await 设外观设置({ effect: "acrylic" }).catch((e: unknown) => e)) as Ipc错误;
    expect(错误).toBeInstanceOf(Ipc错误);
    expect(错误.code).toBe("appearance.invalidEffect");
  });
});

describe("事件订阅", () => {
  it("v:1 负载放行，其他整条丢弃", async () => {
    vi.mocked(listen).mockResolvedValueOnce(() => {});
    const 处理 = vi.fn();
    await 订阅事件("playback.changed", 处理);

    const 处理器 = vi.mocked(listen).mock.calls[0][1] as (e: { payload: unknown }) => void;
    处理器({ payload: { v: 1, playing: false, frame: 3 } });
    处理器({ payload: { v: 2, playing: false, frame: 3 } });
    处理器({ payload: "乱来的" });
    处理器({ payload: null });

    expect(处理).toHaveBeenCalledTimes(1);
    expect(处理).toHaveBeenCalledWith({ v: 1, playing: false, frame: 3 });
  });

  it("订阅返回取消函数（透传 UnlistenFn）", async () => {
    const 取消 = vi.fn();
    vi.mocked(listen).mockResolvedValueOnce(取消);
    const 返回 = await 订阅事件("log.append", () => {});
    返回();
    expect(取消).toHaveBeenCalledTimes(1);
  });

  it("订阅外观变化：v:1 负载剥出版本字段后回传三轴（T0-04）", async () => {
    vi.mocked(listen).mockResolvedValueOnce(() => {});
    const 处理 = vi.fn();
    await 订阅外观变化(处理);

    const 处理器 = vi.mocked(listen).mock.lastCall?.[1] as (e: { payload: unknown }) => void;
    处理器({ payload: { v: 1, theme: "dark", style: "windows", effect: "acrylic" } });
    处理器({ payload: { v: 2, theme: "dark", style: "windows", effect: "acrylic" } });

    expect(处理).toHaveBeenCalledTimes(1);
    expect(处理).toHaveBeenCalledWith({ theme: "dark", style: "windows", effect: "acrylic" });
  });
});
