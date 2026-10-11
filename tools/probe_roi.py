#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""
受限 ROI 的图标判读 —— 用「位置」消解形状歧义。

关键：右上角有两个都是 ▶ 的元素（倍速按钮的小箭头 / 暂停大按钮），形状完全相同。
      只要把搜索范围分别限制在各自固定的 ROI 内，歧义就消失了。

ROI（原生 1920×1080 坐标）：
  倍速按钮   x 1595..1660, y 32..94    → 判 1× / 2×
  暂停大按钮 x 1795..1920, y 35..125   → 判 ▶(暂停) / ‖(运行)
"""
import subprocess
import sys

import numpy as np
from PIL import Image

FFMPEG = r"D:\ツンデレ\工具\ffmpeg-7.1-essentials_build\bin\ffmpeg.exe"
VIDEO = "明日方舟(282).mp4"

ROI_SPEED = (1595, 32, 65, 62)      # x,y,w,h
ROI_BTN = (1795, 35, 125, 90)


def frame_gray(frame):
    t = f"{frame / 30.0:.6f}"
    raw = subprocess.run(
        [FFMPEG, "-v", "error", "-ss", t, "-i", VIDEO, "-frames:v", "1",
         "-vf", "format=gray", "-f", "rawvideo", "-pix_fmt", "gray", "-"],
        capture_output=True).stdout
    return np.frombuffer(raw[:1920 * 1080], dtype=np.uint8).reshape(1080, 1920)


def win_sum(a, th, tw):
    ih, iw = a.shape
    c = np.zeros((ih + 1, iw + 1))
    c[1:, 1:] = np.cumsum(np.cumsum(a, 0), 1)
    return c[th:, tw:] - c[:-th, tw:] - c[th:, :-tw] + c[:-th, :-tw]


def ncc(img, tpl):
    ih, iw = img.shape
    th, tw = tpl.shape
    if th > ih or tw > iw:
        return -9.0, (-1, -1)
    f = np.fft.rfft2(img)
    g = np.conj(np.fft.rfft2(tpl, s=(ih, iw)))
    cross = np.fft.irfft2(f * g, s=(ih, iw))[: ih - th + 1, : iw - tw + 1]
    n = float(th * tw)
    s1 = win_sum(img, th, tw)
    s2 = win_sum(img * img, th, tw)
    mi = s1 / n
    var = np.maximum(s2 - s1 * mi, 0.0)
    tm = tpl.mean()
    tn = np.sqrt(max(float(((tpl - tm) ** 2).sum()), 1e-9))
    den = np.sqrt(var) * tn
    m = np.where(den > 1e-9, (cross - s1 * tm) / np.maximum(den, 1e-9), 0.0)
    i = int(np.argmax(m))
    y, x = divmod(i, m.shape[1])
    return float(m.ravel()[i]), (x, y)


def main():
    tpls = {n: np.asarray(Image.open(f"暂停喵/assets/{n}.png").convert("L"), dtype=np.float64)
            for n in ("暂停", "继续", "2倍", "1倍")}

    frames = [int(a) for a in sys.argv[1:]] or [41340, 41834, 41835, 56399, 57042, 6, 52]
    print(f"{'帧':>7} | {'倍速ROI: 1倍':>14} {'2倍':>14} | {'大按钮ROI: 暂停▶':>17} {'继续‖':>14}")
    print("-" * 92)
    for fr in frames:
        g = frame_gray(fr)
        x, y, w, h = ROI_SPEED
        rs = g[y:y + h, x:x + w].astype(np.float64)
        s1x, p1 = ncc(rs, tpls["1倍"])
        s2x, p2 = ncc(rs, tpls["2倍"])
        x, y, w, h = ROI_BTN
        rb = g[y:y + h, x:x + w].astype(np.float64)
        sp, pp = ncc(rb, tpls["暂停"])
        sc, pc = ncc(rb, tpls["继续"])
        print(f"{fr:>7} | {s1x:>+7.3f}@{str(p1):>5} {s2x:>+7.3f}@{str(p2):>5} |"
              f" {sp:>+8.3f}@{str(pp):>5} {sc:>+8.3f}@{str(pc):>5}")


if __name__ == "__main__":
    main()
