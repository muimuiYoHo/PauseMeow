#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""把 4 个模板与它们在真实帧里的命中区域并排拼一张图，人工确认形状对应关系。"""
import subprocess
import sys
import numpy as np
from PIL import Image

FFMPEG = r"D:\ツンデレ\工具\ffmpeg-7.1-essentials_build\bin\ffmpeg.exe"
VIDEO = "明日方舟(282).mp4"
TPL_DIR = "暂停喵/assets"
OUT = "暂停喵/probe_out/montage.png"

# HUD 区域（1920x1080 坐标）
ROI = (1560, 0, 340, 140)
Z = 3  # 放大倍数


def frame_gray(frame: int) -> Image.Image:
    t = f"{frame / 30.0:.6f}"
    raw = subprocess.run(
        [FFMPEG, "-v", "error", "-ss", t, "-i", VIDEO, "-frames:v", "1",
         "-vf", "format=gray", "-f", "rawvideo", "-pix_fmt", "gray", "-"],
        capture_output=True).stdout
    return Image.fromarray(np.frombuffer(raw[:1920 * 1080], dtype=np.uint8).reshape(1080, 1920))


def crop_zoom(img: Image.Image, box, z):
    x, y, w, h = box
    c = img.crop((x, y, x + w, y + h))
    return c.resize((w * z, h * z), Image.NEAREST)


rows = []

# 行 1：四个模板（各自放大到统一高度）
names = ["暂停", "继续", "2倍", "1倍"]
th = 130
tpl_imgs = []
for n in names:
    im = Image.open(f"{TPL_DIR}/{n}.png").convert("L")
    s = th / im.height
    im = im.resize((max(1, int(im.width * s)), th), Image.NEAREST)
    tpl_imgs.append(im)

w = sum(i.width + 12 for i in tpl_imgs)
row1 = Image.new("L", (w, th + 24), 255)
x = 0
from PIL import ImageDraw
d = ImageDraw.Draw(row1)
for i, im in enumerate(tpl_imgs):
    row1.paste(im, (x, 22))
    d.text((x + 2, 4), names[i], fill=0)
    d.rectangle([x, 22, x + im.width - 1, th + 21], outline=128)
    x += im.width + 12
rows.append(row1)

# 行 2/3：两帧的 HUD 区域
for fr, tag in [(41834, "frozen 冻结/暂停"), (56399, "active 运行")]:
    g = frame_gray(fr)
    z = crop_zoom(g, ROI, Z)
    band = Image.new("L", (max(w, z.width), z.height + 24), 255)
    d = ImageDraw.Draw(band)
    d.text((4, 5), f"{tag}  frame {fr}  ROI={ROI}", fill=0)
    band.paste(z, (0, 22))
    rows.append(band)

W = max(r.width for r in rows)
H = sum(r.height + 10 for r in rows)
out = Image.new("L", (W, H), 255)
y = 0
for r in rows:
    out.paste(r, (0, y))
    y += r.height + 10
out.save(OUT)
print("已生成", OUT, out.size)
