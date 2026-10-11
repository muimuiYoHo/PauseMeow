#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""
规则视觉验证 —— 把三类帧拼成接触表，肉眼确认最严规则判对没判对。

A 类：冻结 + 大按钮▶ + 倍速存在      → 期望：真正的暂停画面
B 类：冻结 + 大按钮▶ + 无倍速图标     → 期望：按规则算「正在操作中」
C 类：冻结 + 大按钮‖（运行中）        → 期望：游戏在跑、画面只是静止
D 类：非冻结 + 大按钮▶               → 期望：应为 0 帧（▶ 不该出现在运动中）
"""
import csv
import subprocess

import numpy as np
from PIL import Image, ImageDraw

FF = r"D:\ツンデレ\工具\ffmpeg-7.1-essentials_build\bin\ffmpeg.exe"
VIDEO = "明日方舟(282).mp4"
T = 0.85
PER = 6
Z = 3
HUD = (1560, 0, 360, 150)


def rows():
    out = []
    with open("暂停喵/probe_out/rule_verdict.csv", newline="") as f:
        for r in csv.DictReader(f):
            if not r["diff"]:
                continue
            out.append(dict(frame=int(r["frame"]), diff=float(r["diff"]),
                            paus=float(r["btn_暂停"]), cont=float(r["btn_继续"]),
                            s1=float(r["spd_1倍"]), s2=float(r["spd_2倍"])))
    out.sort(key=lambda r: r["frame"])
    return out


def cats(rs):
    frozen = lambda r: r["diff"] < 0.5
    spd = lambda r: max(r["s1"], r["s2"]) >= T
    A = [r for r in rs if frozen(r) and r["paus"] >= T and spd(r)]
    B = [r for r in rs if frozen(r) and r["paus"] >= T and not spd(r)]
    C = [r for r in rs if frozen(r) and r["cont"] >= T]
    D = [r for r in rs if not frozen(r) and r["paus"] >= T]
    return {"A 冻结+▶+倍速（判：真暂停，剪）": A,
            "B 冻结+▶+无倍速（判：操作中，不剪）": B,
            "C 冻结+‖（判：运行中画面静止，不剪）": C,
            "D 非冻结+▶（应为空）": D}


def grab(fr):
    t = f"{fr / 30.0:.6f}"
    raw = subprocess.run(
        [FF, "-v", "error", "-ss", t, "-i", VIDEO, "-frames:v", "1",
         "-vf", f"crop={HUD[2]}:{HUD[3]}:{HUD[0]}:{HUD[1]},format=gray",
         "-f", "rawvideo", "-pix_fmt", "gray", "-"], capture_output=True).stdout
    need = HUD[2] * HUD[3]
    if len(raw) < need:
        return None
    a = np.frombuffer(raw[:need], dtype=np.uint8).reshape(HUD[3], HUD[2])
    return Image.fromarray(a).convert("RGB").resize((HUD[2] * Z, HUD[3] * Z), Image.NEAREST)


rs = rows()
cs = cats(rs)
blocks = []
for name, arr in cs.items():
    idx = [0, len(arr) // 3, 2 * len(arr) // 3, max(0, len(arr) - 2), max(0, len(arr) - 1), 1]
    picks = [arr[i] for i in sorted(set(idx)) if i < len(arr)][:PER]
    ims = []
    for r in picks:
        im = grab(r["frame"])
        if im is None:
            continue
        d = ImageDraw.Draw(im)
        d.text((6, 6), f"f{r['frame']}  diff {r['diff']:.3f}  ▶{r['paus']:.2f} ‖{r['cont']:.2f} "
                       f"1x{r['s1']:.2f} 2x{r['s2']:.2f}", fill=(255, 230, 0))
        ims.append(im)
    if not ims:
        continue
    # 2 列 × N 行排布，并统一缩放到 520 宽，保证图标看得清
    CW = 520
    ims = [im.resize((CW, int(im.height * CW / im.width)), Image.LANCZOS) for im in ims]
    ih = ims[0].height
    cols = 2
    rowsn = (len(ims) + cols - 1) // cols
    band = Image.new("RGB", (CW * cols, ih * rowsn + 26), (255, 255, 255))
    ImageDraw.Draw(band).text((6, 6), f"【{name}】共 {len(arr)} 帧（采样步长5）", fill=(0, 0, 0))
    for k, im in enumerate(ims):
        band.paste(im, ((k % cols) * CW, 26 + (k // cols) * ih))
    blocks.append(band)

W = max(b.width for b in blocks if b.width)
H = sum(b.height + 12 for b in blocks)
out = Image.new("RGB", (W, H), (255, 255, 255))
y = 0
for b in blocks:
    out.paste(b, (0, y))
    y += b.height + 12
out.save("暂停喵/probe_out/rule_contact.png")
print("已生成 暂停喵/probe_out/rule_contact.png", out.size)
for k, v in cs.items():
    print(f"  {k}: {len(v)} 帧")
