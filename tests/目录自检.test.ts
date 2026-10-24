// 集成测试入口自检喵 确认 tests/ 目录真的被 Vitest 收集（防止目录空着自己骗自己）
//
// 这条不是「为了凑数」：tests/ 集中目录如果没有被 include 到，
// 以后往里放真集成测试会静默不跑——那是比没有测试更糟的情况。
import { describe, expect, it } from "vitest";

describe("集成测试目录", () => {
  it("tests/ 会被 Vitest 收集（本文件被跑到即证明）", () => {
    expect(true).toBe(true);
  });
});
