// 路由测试喵 默认页 + 切页幂等（纯前端状态，无 IPC）
import { describe, expect, it } from "vitest";
import { 取当前页, 切换页面 } from "./router";

describe("轻量路由", () => {
  it("默认页 start，切页后当前页跟随（同值重复切换幂等）", () => {
    expect(取当前页().value).toBe("start");
    切换页面("work");
    expect(取当前页().value).toBe("work");
    切换页面("work");
    expect(取当前页().value).toBe("work");
  });
});
