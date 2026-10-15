# -*- coding: utf-8 -*-
"""
B48: 脉冲响应测量 —— 用单行亮 / 单列亮合成输入，直接测量 cat 融合链的 v/h filter 实际响应
  帧结构（1920x1080 yuv420p，底色 16）
    0: 行 500 脉冲(235)   1: 行 100 脉冲   2: 行 0 脉冲   3: 行 1079 脉冲
    4: 列 960 脉冲(235)   5: 列 100 脉冲   6: 列 0 脉冲   7: 列 1919 脉冲
  输出：run/pulse_in.yuv（8 帧输入）
"""
import numpy as np

H, W = 1080, 1920
R = "D:/work/MeowZanting/PauseMeow/开发工具/解码内耗时分析/run/"
frames = []
for kind, pos in [("row", 500), ("row", 100), ("row", 0), ("row", 1079),
                  ("col", 960), ("col", 100), ("col", 0), ("col", 1919)]:
    Y = np.full((H, W), 16, np.uint8)
    if kind == "row":
        Y[pos, :] = 235
    else:
        Y[:, pos] = 235
    U = np.full((H // 2, W // 2), 128, np.uint8)
    V = np.full((H // 2, W // 2), 128, np.uint8)
    frames.append(Y.tobytes() + U.tobytes() + V.tobytes())

with open(R + "pulse_in.yuv", "wb") as f:
    for frm in frames:
        f.write(frm)
print("已写 run/pulse_in.yuv:", 8, "帧 ×", (H * W * 3 // 2), "= ", 8 * H * W * 3 // 2, "bytes")
