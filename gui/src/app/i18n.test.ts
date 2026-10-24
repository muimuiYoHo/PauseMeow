// 文案表测试喵 键解析与漏键兜底（编码.md：文案唯一来源）
import { describe, expect, it } from "vitest";
import 文案 from "./i18n";

describe("文案", () => {
  it("三级键取值", () => {
    expect(文案("app.shell.navStart")).toBe("开始");
    expect(文案("app.titlebar.minimize")).toBe("最小化");
  });

  it("缺键回退键名（便于发现漏配）", () => {
    expect(文案("app.nope.missing")).toBe("app.nope.missing");
  });
});
