#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""
全片 HUD 状态扫描 —— 逐帧识别右上角 4 个图标（暂停▶ / 继续‖ / 2倍 / 1倍），
并与帧差交叉制表，验证「暂停状态可操作」这条规则的像素依据。

只需一次 ffmpeg 解码：裁出 HUD 区域（原生分辨率）→ 纯 numpy NCC。

用法：python scan_hud_states.py <视频> [--csv 分析结果.csv] [--stride 1]
输出：probe_out/hud_states.csv
"""
import argparse
import csv
import os
import subprocess
import sys

import numpy as np
from PIL import Image

FFMPEG = r"D:\ツンデレ\工具\ffmpeg-7.1-essentials_build\bin\ffmpeg.exe"
ROI = (1560, 0, 360, 140)  # x, y, w, h  右上角 HUD
W, H = ROI[2], ROI[3]
NAMES = ["暂停", "继续", "2倍", "1倍"]


def win_sum(a, th, tw):
    ih, iw = a.shape
    c = np.zeros((ih + 1, iw + 1))
    c[1:, 1:] = np.cumsum(np.cumsum(a, 0), 1)
    return c[th:, tw:] - c[:-th, tw:] - c[th:, :-tw] + c[:-th, :-tw]


class Matcher:
    def __init__(self, tpl):
        self.tpl = tpl
        self.th, self.tw = tpl.shape
        self.n = float(self.th * self.tw)
        self.tm = tpl.mean()
        self.tn = np.sqrt(max(float(((tpl - self.tm) ** 2).sum()), 1e-9))
        # 预计算模板 FFT（整幅大小），省掉每帧 4 次正变换
        self.g = np.conj(np.fft.rfft2(tpl, s=(H, W)))

    def score(self, img):
        th, tw = self.th, self.tw
        f = np.fft.rfft2(img)
        cross = np.fft.irfft2(f * self.g, s=(H, W))[: H - th + 1, : W - tw + 1]
        s1 = win_sum(img, th, tw)
        s2 = win_sum(img * img, th, tw)
        mi = s1 / self.n
        var = np.maximum(s2 - s1 * mi, 0.0)
        num = cross - s1 * self.tm
        den = np.sqrt(var) * self.tn
        return np.where(den > 1e-9, num / np.maximum(den, 1e-9), 0.0)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("video")
    ap.add_argument("--csv", default="egui_demo/分析结果.csv")
    ap.add_argument("--tpl-dir", default="暂停喵/assets")
    ap.add_argument("--stride", type=int, default=1)
    ap.add_argument("--out", default="暂停喵/probe_out/hud_states.csv")
    args = ap.parse_args()

    ms = {}
    for n in NAMES:
        t = np.asarray(Image.open(os.path.join(args.tpl_dir, f"{n}.png")).convert("L"), dtype=np.float64)
        ms[n] = Matcher(t)
        print(f"模板 {n:4s} {t.shape[1]}x{t.shape[0]}", file=sys.stderr)

    # 帧差表（CSV 行号 i ↔ 视频帧 i+1）
    diffs = {}
    if os.path.exists(args.csv):
        with open(args.csv, newline="") as fh:
            for r in csv.DictReader(fh):
                diffs[int(r["frame"]) + 1] = float(r["diff"])

    cmd = [FFMPEG, "-v", "error", "-i", args.video,
           "-vf", f"crop={W}:{H}:{ROI[0]}:{ROI[1]},format=gray",
           "-f", "rawvideo", "-pix_fmt", "gray", "-"]
    p = subprocess.Popen(cmd, stdout=subprocess.PIPE, bufsize=1 << 24)
    need = W * H
    os.makedirs(os.path.dirname(args.out), exist_ok=True)
    fout = open(args.out, "w", newline="")
    wr = csv.writer(fout)
    wr.writerow(["frame", "diff"] + [f"s_{n}" for n in NAMES] + [f"x_{n}" for n in NAMES])

    n = 0
    kept = 0
    while True:
        chunk = p.stdout.read(need * 64)
        if not chunk:
            break
        for off in range(0, len(chunk) - need + 1, need):
            n += 1
            if (n - 1) % args.stride:
                continue
            img = np.frombuffer(chunk[off:off + need], dtype=np.uint8).reshape(H, W).astype(np.float64)
            row = [n, diffs.get(n, "")]
            pos = []
            for nm in NAMES:
                m = ms[nm].score(img)
                i = int(np.argmax(m))
                y, x = divmod(i, m.shape[1])
                row.append(round(float(m.ravel()[i]), 4))
                pos.append((x, y))
            row += [f"{x},{y}" for x, y in pos]
            wr.writerow(row)
            kept += 1
            if kept % 2000 == 0:
                print(f"  {kept} 帧...", file=sys.stderr)
    p.stdout.close()
    p.wait()
    fout.close()
    print(f"完成：扫描 {n} 帧，写出 {kept} 行 → {args.out}", file=sys.stderr)


if __name__ == "__main__":
    sys.exit(main())
