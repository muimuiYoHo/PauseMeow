// 图标样式测试喵 锁住对外 API 形状：变量对象、无下标键、未注册 null
import { describe, expect, it } from "vitest";
import { 获取图标 } from "./获取图标";

describe("获取图标", () => {
  it("已注册名字返回变量对象，--图标 是 data URI 而非名字", () => {
    const 样式 = 获取图标("新建项目");
    expect(样式 && 样式["--图标"].startsWith('url("data:image/svg+xml,')).toBe(true);
  });

  it("与基础样式合并后只有变量名键，没有下标键", () => {
    const 合并 = Object.assign(
      { "--本图标-尺寸": "var(--图标-2)" },
      获取图标("新建项目"),
    );
    expect(Object.keys(合并)).toEqual(["--本图标-尺寸", "--图标"]);
  });

  it("激活图标未注册时使用普通图标", () => {
    expect(获取图标("展开侧边栏_激活")).toEqual(获取图标("展开侧边栏"));
  });

  it("未注册名字返回 null", () => {
    expect(获取图标("不存在的图标")).toBeNull();
  });
});