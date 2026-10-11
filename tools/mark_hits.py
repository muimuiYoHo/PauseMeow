#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""在真实帧上框出 4 个模板的命中位置，并单独导出各自覆盖的像素，人工核对身份。"""
import subprocess
import numpy as np
from PIL import Image, ImageDraw

FFMPEG = r"D:\ツンデレ\工具\ffmpeg-7.1-essentials_build\bin\ffmpeg.exe"
VIDEO = "明日方舟(282).mp4"
ROI = (1560, 0, 360, 140)          # 扫描用的 ROI
TPL = {"暂停": (55, 46), "继续": (67, 53), "2倍": (40, 51), "1倍": (29, 46)}
# 扫描得到的稳定命中位置（ROI 内坐标）
HIT = {"暂停": (66, 81), "继续": (220, 54), "2倍": (45, 39), "1倍": (49, 40)}
COLORS = {"暂停": (255, 60, 60), "继续": (60, 255, 60), "2倍": (80, 160, 255), "1倍": (255, 200, 0)}


def frame_gray(frame):
    t = f"{frame / 30.0:.6f}"
    raw = subprocess.run(
        [FFMPEG, "-v", "error", "-ss", t, "-i", VIDEO, "-frames:v", "1",
         "-vf", "format=gray", "-f", "rawvideo", "-pix_fmt", "gray", "-"],
        capture_output=True).stdout
    return np.frombuffer(raw[:1920 * 1080], dtype=np.uint8).reshape(1080, 1920)


Z = 4
x0, y0, w0, h0 = ROI
blocks = []
for fr, tag in [(41834, "frozen 冻结(疑暂停)"), (56399, "active 运行")]:
    g = frame_gray(fr)
    roi = g[y0:y0 + h0, x0:x0 + w0]
    rgb = np.stack([roi] * 3, -1).astype(np.uint8)
    im = Image.fromarray(rgb).resize((w0 * Z, h0 * Z), Image.NEAREST)
    d = ImageDraw.Draw(im)
    for n, (tw, th) in TPL.items():
        hx, hy = HIT[n]
        d.rectangle([hx * Z, hy * Z, (hx + tw) * Z - 1, (hy + th) * Z - 1],
                    outline=COLORS[n], width=2)
        d.text((hx * Z + 2, hy * Z + 2), n, fill=COLORS[n])
    head = Image.new("RGB", (im.width, 22), (255, 255, 255))
    ImageDraw.Draw(head).text((4, 5), f"{tag}  frame {fr}  ROI={ROI}  ×{Z}", fill=(0, 0, 0))
    blocks.append(head)
    blocks.append(im)

W = max(b.width for b in blocks)
Hh = sum(b.height + 8 for b in blocks)
out = Image.new("RGB", (W, Hh), (255, 255, 255))
y = 0
for b in blocks:
    out.paste(b, (0, y))
    y += b.height + 8
out.save("暂停喵/probe_out/marks.png")
print("已生成 暂停喵/probe_out/marks.png", out.size)
