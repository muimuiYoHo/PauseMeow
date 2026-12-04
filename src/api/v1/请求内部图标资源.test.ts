// 图标 API 测试喵 锁住门面契约：已注册给变量对象、未注册 null
import { describe, expect, it } from "vitest";
import { 获取内部图标资源 } from "./请求内部图标资源";

describe("获取内部图标资源", () => {
  it("已注册名字返回 --图标 data URI 变量对象", () => {
    const 样式 = 获取内部图标资源("新建项目");
    expect(样式 && 样式["--图标"].startsWith('url("data:image/svg+xml,')).toBe(true);
  });

  it("未注册名字返回 null", () => {
    expect(获取内部图标资源("不存在的图标")).toBeNull();
  });
});