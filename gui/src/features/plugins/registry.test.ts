// 插件注册表测试喵 清单校验 + 装配 + 插槽解析（插件.md §10 清单行：合法/缺字段/id 重复/未知 slot/未知 capability/apiVersion 过高）
import { describe, expect, it } from "vitest";
import {
  宿主API版本,
  内置注册表,
  装配注册表,
  校验清单,
  解析页面,
  type 清单条目,
  type 入口模块,
} from "./registry";

/** 桩组件（像组件判定：函数即组件）。 */
const 桩组件 = () => null;

/** 合法基线清单（字段全集照迁移计划 §3.5），测试按需覆写。 */
function 合法清单(覆写: Record<string, unknown> = {}): Record<string, unknown> {
  return {
    id: "com.test.demo",
    name: "演示",
    version: "0.1.0",
    apiVersion: 1,
    kind: "page",
    entry: "index.ts",
    slots: ["page:start"],
    commands: [],
    events: [],
    capabilities: [],
    dependencies: [],
    ...覆写,
  };
}

/** 装配辅助：清单对象 → 目录条目（目录默认 = id）+ 按目录补人造入口模块。 */
function 装配(清单们: Record<string, unknown>[], 覆写入口?: Map<string, 入口模块>) {
  const 条目们: 清单条目[] = 清单们.map((清) => ({
    目录: (清["id"] as string) ?? "无id目录",
    原始: 清,
  }));
  const 入口们 = 覆写入口 ?? new Map(条目们.map((条) => [条.目录, { default: 桩组件 }]));
  return 装配注册表(条目们, 入口们);
}

describe("校验清单 · 合法清单", () => {
  it("全字段合法 → 通过，字段原样回收", () => {
    const 结果 = 校验清单(合法清单({ commands: ["ping"], capabilities: ["dialog.open"] }));
    expect(结果.通过).toBe(true);
    if (结果.通过) {
      expect(结果.清单.id).toBe("com.test.demo");
      expect(结果.清单.commands).toEqual(["ping"]);
      expect(结果.清单.capabilities).toEqual(["dialog.open"]);
    }
  });

  it("空数组字段（无命令/无能力）合法", () => {
    const 结果 = 校验清单(合法清单());
    expect(结果.通过).toBe(true);
  });
});

describe("校验清单 · 非法清单全部拒绝且报错可读", () => {
  it("缺字段 → 报缺哪个字段", () => {
    const { id: _id, ...无id } = 合法清单();
    const 结果 = 校验清单(无id);
    expect(结果.通过).toBe(false);
    if (!结果.通过) expect(结果.错误们.join("\n")).toContain('缺字段 "id"');

    const { apiVersion: _v, ...无版本 } = 合法清单();
    const 结果2 = 校验清单(无版本);
    expect(结果2.通过).toBe(false);
    if (!结果2.通过) expect(结果2.错误们.join("\n")).toContain('缺字段 "apiVersion"');

    const { slots: _s, ...无插槽 } = 合法清单();
    const 结果3 = 校验清单(无插槽);
    expect(结果3.通过).toBe(false);
    if (!结果3.通过) expect(结果3.错误们.join("\n")).toContain('缺字段 "slots"');
  });

  it("字段类型不对 → 报类型要求", () => {
    const 结果 = 校验清单(合法清单({ apiVersion: "1" }));
    expect(结果.通过).toBe(false);
    if (!结果.通过) expect(结果.错误们.join("\n")).toContain('"apiVersion" 必须是整数');
  });

  it("id 不是反向域名 → 拒绝并给示例", () => {
    const 结果 = 校验清单(合法清单({ id: "StartPage" }));
    expect(结果.通过).toBe(false);
    if (!结果.通过) {
      expect(结果.错误们.join("\n")).toContain("反向域名");
      expect(结果.错误们.join("\n")).toContain("com.pausemeow.start");
    }
  });

  it("重复 id → 装配时后者拒绝，报 id 全局唯一（校验单清单放行，唯一性是跨清单规则）", () => {
    const 表 = 装配([合法清单(), 合法清单({ name: "第二个" })]);
    expect(表.清单们).toHaveLength(1);
    expect(表.拒绝们).toHaveLength(1);
    expect(表.拒绝们[0]!.错误们.join("\n")).toContain('id 重复："com.test.demo"');
  });

  it("未知 slot → 拒绝并列宿主插槽全集", () => {
    const 结果 = 校验清单(合法清单({ slots: ["page:home"] }));
    expect(结果.通过).toBe(false);
    if (!结果.通过) {
      expect(结果.错误们.join("\n")).toContain('未知的 "page:home"');
      expect(结果.错误们.join("\n")).toContain("page:start");
    }
  });

  it("未知 capability → 拒绝并列宿主能力全集", () => {
    const 结果 = 校验清单(合法清单({ capabilities: ["fs.anything"] }));
    expect(结果.通过).toBe(false);
    if (!结果.通过) {
      expect(结果.错误们.join("\n")).toContain('未知的 "fs.anything"');
      expect(结果.错误们.join("\n")).toContain("project.read");
    }
  });

  it("未知 command / event → 拒绝（只能声明 facade 已有的）", () => {
    const 结果 = 校验清单(合法清单({ commands: ["foo.bar"], events: ["foo.happened"] }));
    expect(结果.通过).toBe(false);
    if (!结果.通过) {
      expect(结果.错误们.join("\n")).toContain('未知的 "foo.bar"');
      expect(结果.错误们.join("\n")).toContain('未知的 "foo.happened"');
    }
  });

  it("apiVersion 过高 → 拒绝并写清两边版本", () => {
    const 结果 = 校验清单(合法清单({ apiVersion: 宿主API版本 + 1 }));
    expect(结果.通过).toBe(false);
    if (!结果.通过) {
      expect(结果.错误们.join("\n")).toContain(`apiVersion 过高：清单要求 ${宿主API版本 + 1}，宿主只支持 ${宿主API版本}`);
    }
    expect(校验清单(合法清单({ apiVersion: 0 })).通过).toBe(false);
    expect(校验清单(合法清单({ apiVersion: 1.5 })).通过).toBe(false);
  });

  it("未知字段 → 拒绝（防拼写漂移进运行时）", () => {
    const 结果 = 校验清单(合法清单({ apiVesion: 1 }));
    expect(结果.通过).toBe(false);
    if (!结果.通过) expect(结果.错误们.join("\n")).toContain('未知字段 "apiVesion"');
  });

  it("清单不是对象 → 拒绝", () => {
    expect(校验清单("不是对象").通过).toBe(false);
    expect(校验清单(null).通过).toBe(false);
    expect(校验清单([合法清单()]).通过).toBe(false);
  });
});

describe("装配注册表 · 跨清单规则", () => {
  it("id 与目录不一致 → 拒绝", () => {
    const 表 = 装配注册表(
      [{ 目录: "com.other.dir", 原始: 合法清单() }],
      new Map([["com.other.dir", { default: 桩组件 }]]),
    );
    expect(表.清单们).toHaveLength(0);
    expect(表.拒绝们[0]!.错误们.join("\n")).toContain("id 与目录不一致");
  });

  it("entry 不是 index.ts / 入口缺失 / 缺默认导出 → 都拒绝", () => {
    const 坏entry = 装配([合法清单({ entry: "main.js" })]);
    expect(坏entry.拒绝们[0]!.错误们.join("\n")).toContain('entry 必须是 "index.ts"');

    const 无入口 = 装配注册表(
      [{ 目录: "com.test.demo", 原始: 合法清单() }],
      new Map(),
    );
    expect(无入口.拒绝们[0]!.错误们.join("\n")).toContain("入口文件缺失");

    const 无导出 = 装配注册表(
      [{ 目录: "com.test.demo", 原始: 合法清单() }],
      new Map([["com.test.demo", {}]]),
    );
    expect(无导出.拒绝们[0]!.错误们.join("\n")).toContain("入口缺默认导出组件");
  });

  it("dependencies 指向未登记插件 → 拒绝；指向已登记插件 → 通过", () => {
    const 坏依赖 = 装配([合法清单({ dependencies: ["com.other.ghost"] })]);
    expect(坏依赖.拒绝们[0]!.错误们.join("\n")).toContain('指向未登记插件："com.other.ghost"');

    const 好依赖 = 装配([
      合法清单({ id: "com.test.base", slots: ["page:logs"] }),
      合法清单({ id: "com.test.demo", dependencies: ["com.test.base"] }),
    ]);
    expect(好依赖.拒绝们).toHaveLength(0);
    expect(好依赖.清单们).toHaveLength(2);
  });

  it("一个清单被拒不影响其他插件（失败隔离）", () => {
    const 表 = 装配([
      合法清单({ id: "com.test.bad", slots: ["page:home"] }),
      合法清单({ id: "com.test.good", slots: ["page:logs"] }),
    ]);
    expect(表.清单们.map((清) => 清.id)).toEqual(["com.test.good"]);
    expect(表.页面们.map((页) => 页.slot)).toEqual(["page:logs"]);
    expect(表.拒绝们).toHaveLength(1);
  });

  it("page:* 插槽 → PagePlugin；P0 插槽表没有 panel:*，声明即未知拒绝（P1 扩全集后面板分派生效）", () => {
    const 表 = 装配([合法清单({ slots: ["page:logs"] })]);
    expect(表.页面们[0]).toMatchObject({ slot: "page:logs", component: 桩组件 });
    expect(表.面板们).toHaveLength(0);
    const 面板清单 = 校验清单(合法清单({ slots: ["panel:properties"] }));
    expect(面板清单.通过).toBe(false);
    if (!面板清单.通过) expect(面板清单.错误们.join("\n")).toContain('未知的 "panel:properties"');
  });
});

describe("内置注册表 · 真实 builtin 清单", () => {
  it("真实清单合法且 page:start 由内置开始页插件提供", () => {
    expect(内置注册表.拒绝们).toEqual([]);
    expect(内置注册表.清单们.map((清) => 清.id)).toEqual(["com.pausemeow.start"]);
    const 解析 = 解析页面(内置注册表, "page:start", null);
    expect(解析.状态).toBe("已启用");
    if (解析.状态 === "已启用") expect(解析.组件).toBeTruthy();
  });

  it("禁用后 page:start 不可达（页面不可达的注册表语义）", () => {
    expect(解析页面(内置注册表, "page:start", { "com.pausemeow.start": false }).状态).toBe("已禁用");
    expect(解析页面(内置注册表, "page:start", { "com.pausemeow.start": true }).状态).toBe("已启用");
  });

  it("未登记的槽 → 未提供", () => {
    expect(解析页面(内置注册表, "page:home", null).状态).toBe("未提供");
  });
});
