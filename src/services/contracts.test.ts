// 契约字段名快照测试喵 前端侧字段对比（测试.md §4：IPC 契约一致性，前端 + Rust 各一份）
// 对端：src-tauri/src/commands/mod.rs 的 tests（Rust serde 序列化形状）。
// 任一侧改命令名/事件名/字段名而不改另一侧，对应快照即失败 → 两边必须同步。

import { describe, expect, it } from "vitest";
import {
  命令,
  事件,
  type 命令名,
  type 应用信息,
  type 命令错误体,
  type 事件负载表,
  type 外观状态,
  type 插件条目,
} from "./contracts";

describe("契约名清单", () => {
  it("命令名与迁移计划 §3.1 + P0任务卡 T0-04 一致（快照）", () => {
    const 名单: 命令名[] = Object.values(命令);
    expect(名单).toMatchInlineSnapshot(`
      [
        "app.info",
        "ping",
        "appearance.get",
        "appearance.set",
        "project.open",
        "project.create",
        "project.recent",
        "analysis.start",
        "analysis.cancel",
        "analysis.status",
        "segments.list",
        "segments.update",
        "preview.seek",
        "playback.set",
        "export.options",
        "export.start",
        "export.cancel",
        "export.status",
        "dialog.pick",
        "log.recent",
        "plugin.list",
        "plugin.setEnabled",
      ]
    `);
  });

  it("事件名与迁移计划 §3.2 + P0任务卡 T0-04 一致（快照）", () => {
    expect(Object.values(事件)).toMatchInlineSnapshot(`
      [
        "appearance.changed",
        "analysis.progress",
        "analysis.done",
        "export.progress",
        "export.done",
        "log.append",
        "preview.frame",
        "playback.changed",
      ]
    `);
  });
});

describe("契约字段名", () => {
  it("命令错误体字段与 Rust 命令错误 serde 形状一致（快照）", () => {
    // 样例写全所有字段（含可选 detail），字段名变化即破坏快照
    const 样例: 命令错误体 = {
      code: "analysis.busy",
      message: "分析已在进行",
      detail: "projectId=1",
    };
    expect(Object.keys(样例).sort()).toMatchInlineSnapshot(`
      [
        "code",
        "detail",
        "message",
      ]
    `);
  });

  it("应用信息字段与 Rust 应用信息 serde 形状一致（快照）", () => {
    const 样例: 应用信息 = {
      name: "PauseMeow",
      version: "0.5.0",
      build: "release",
      theme: "light",
    };
    expect(Object.keys(样例).sort()).toMatchInlineSnapshot(`
      [
        "build",
        "name",
        "theme",
        "version",
      ]
    `);
  });

  it("外观状态字段与 Rust 外观状态 serde 形状一致（快照）", () => {
    const 样例: 外观状态 = {
      theme: "light",
      material: "acrylic",
      mode: "explore",
      keepOnBlur: true,
    };
    expect(Object.keys(样例).sort()).toMatchInlineSnapshot(`
      [
        "keepOnBlur",
        "material",
        "mode",
        "theme",
      ]
    `);
    expect(样例.theme).toBeTypeOf("string");
    expect(样例.material).toBeTypeOf("string");
    expect(样例.mode).toBeTypeOf("string");
    expect(样例.keepOnBlur).toBeTypeOf("boolean");
  });

  it("插件条目字段与 Rust 插件信息 serde 形状一致（快照；T0-07）", () => {
    // 对端：commands/mod.rs tests 的 插件信息_序列化_字段名与前端契约一致，两侧同步改
    const 样例: 插件条目 = {
      id: "com.pausemeow.start",
      name: "开始",
      version: "0.1.0",
      apiVersion: 1,
      kind: "page",
      enabled: true,
      builtin: true,
      slots: ["page:start"],
      commands: [],
      events: [],
      capabilities: [],
    };
    expect(Object.keys(样例).sort()).toMatchInlineSnapshot(`
      [
        "apiVersion",
        "builtin",
        "capabilities",
        "commands",
        "enabled",
        "events",
        "id",
        "kind",
        "name",
        "slots",
        "version",
      ]
    `);
    expect(样例.apiVersion).toBeTypeOf("number");
    expect(样例.enabled).toBeTypeOf("boolean");
    expect(样例.builtin).toBeTypeOf("boolean");
  });

  it("事件负载字段与 §3.2 一致（快照）", () => {
    // 每个事件的样例写全 §3.2 列出的字段（含可选 eta）
    const 样例: 事件负载表 = {
      "appearance.changed": { v: 1, theme: "light", material: "acrylic", mode: "explore", keepOnBlur: true },
      "analysis.progress": { v: 1, projectId: "p1", stage: "decode", progress: 0.5, fps: 12.5, eta: 10 },
      "analysis.done": { v: 1, projectId: "p1", ok: true, summary: {} },
      "export.progress": { v: 1, taskId: "t1", stage: "encode", progress: 0.5, fps: 30, speed: 2, eta: 10 },
      "export.done": { v: 1, taskId: "t1", ok: true, result: {} },
      "log.append": { v: 1, lines: [{ time: "2026-10-24 00:00:00", level: "INFO", code: "0x0001", text: "启动" }] },
      "preview.frame": { v: 1, projectId: "p1", seq: 0, width: 400, height: 225, format: "gray" },
      "playback.changed": { v: 1, playing: false, frame: 0 },
    };
    const 字段表 = Object.entries(样例).map(([名, 负载]) => [名, Object.keys(负载)]);
    expect(字段表).toMatchInlineSnapshot(`
      [
        [
          "appearance.changed",
          [
            "v",
            "theme",
            "material",
            "mode",
            "keepOnBlur",
          ],
        ],
        [
          "analysis.progress",
          [
            "v",
            "projectId",
            "stage",
            "progress",
            "fps",
            "eta",
          ],
        ],
        [
          "analysis.done",
          [
            "v",
            "projectId",
            "ok",
            "summary",
          ],
        ],
        [
          "export.progress",
          [
            "v",
            "taskId",
            "stage",
            "progress",
            "fps",
            "speed",
            "eta",
          ],
        ],
        [
          "export.done",
          [
            "v",
            "taskId",
            "ok",
            "result",
          ],
        ],
        [
          "log.append",
          [
            "v",
            "lines",
          ],
        ],
        [
          "preview.frame",
          [
            "v",
            "projectId",
            "seq",
            "width",
            "height",
            "format",
          ],
        ],
        [
          "playback.changed",
          [
            "v",
            "playing",
            "frame",
          ],
        ],
      ]
    `);
  });
});