// 表格测试喵 表头/单元格按列定义渲染（P0 呈现层最小集）
import { describe, expect, it } from "vitest";
import { mount } from "@vue/test-utils";
import Table from "./Table.vue";

const 列样例 = [
  { 键: "name", 标签: "名称" },
  { 键: "size", 标签: "大小" },
];
const 行样例 = [
  { name: "片段A", size: 12 },
  { name: "片段B", size: 30 },
];

describe("Table", () => {
  it("表头按列定义渲染（scope=col）", () => {
    const 包装 = mount(Table, { props: { 列们: 列样例, 行们: [] } });
    const 头们 = 包装.findAll("th");
    expect(头们.map((头) => 头.text())).toEqual(["名称", "大小"]);
    expect(头们[0]!.attributes("scope")).toBe("col");
  });

  it("单元格按列取行数据渲染；空行列表只留表头", () => {
    const 包装 = mount(Table, { props: { 列们: 列样例, 行们: 行样例 } });
    expect(包装.findAll("tbody tr")).toHaveLength(2);
    expect(包装.findAll("td").map((格) => 格.text())).toEqual([
      "片段A",
      "12",
      "片段B",
      "30",
    ]);
    expect(mount(Table, { props: { 列们: 列样例, 行们: [] } }).findAll("tbody tr")).toHaveLength(0);
  });
});
