#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""
P0 判据验证器 —— 受限 ROI + 固定尺度，逐帧判读 HUD 状态，验证「最严」规则：

    可剪 = 帧差冻结  AND  大按钮=▶（暂停态）  AND  倍速图标存在

为什么必须用受限 ROI：右上角有两个形状**完全相同**的 ▶（倍速按钮的小箭头 / 暂停大按钮），
只看形状无法区分，只能靠位置。实测它们各自的位置 100% 固定。

ROI 与尺度（全部实测标定，原生 1920×1080 坐标）：
    倍速按钮  x 1595..1660, y  32..94   ← 判「1×」/「2×」    尺度 1.0
    暂停大按钮 x 1700..1920, y  20..150  ← 判「▶(暂停)」/「‖(运行)」
        · 继续.png(‖) 尺度 1.0（原生尺寸）
        · 暂停.png(▶) 尺度 1.9 —— 用户的素材是缩小版，实测 ×1.9 才对齐大按钮

用法：python verify_rule.py <视频> [--csv 分析结果.csv] [--stride 5]
输出：probe_out/rule_verdict.csv
"""
import argparse
import csv
import os
import subprocess
import sys

import numpy as np
from PIL import Image

FFMPEG = r"D:\ツンデレ\工具\ffmpeg-7.1-essentials_build\bin\ffmpeg.exe"

# ⚠️ 裁剪窗口必须**完整落在画面内**：x+w 一旦超过 1920，ffmpeg 的 crop 会
#    悄悄把 x 左移（这里曾写成 370 宽 → 越界 10px → 所有匹配分整体塌掉）。
#    1560+360 = 1920 ✓，两个 ROI 也都塞得下。
CROP = (1560, 0, 360, 150)                    # 一次解码把两个 ROI 都覆盖住
ROI_SPEED = (1595, 32, 65, 62)                # 倍速按钮
ROI_BTN = (1700, 20, 220, 130)                # 暂停/继续 大按钮
assert CROP[0] + CROP[2] <= 1920 and CROP[1] + CROP[3] <= 1080, "crop 越界"
assert ROI_SPEED[0] >= CROP[0] and ROI_SPEED[0] + ROI_SPEED[2] <= CROP[0] + CROP[2]
assert ROI_BTN[0] >= CROP[0] and ROI_BTN[0] + ROI_BTN[2] <= CROP[0] + CROP[2]
TPL_SCALE = {"1倍": 1.0, "2倍": 1.0, "继续": 1.0, "暂停": 1.9}

T_BTN = 0.85      # 大按钮判定阈值
T_SPEED = 0.85    # 倍速图标判定阈值


def win_sum(a, th, tw):
    ih, iw = a.shape
    c = np.zeros((ih + 1, iw + 1))
    c[1:, 1:] = np.cumsum(np.cumsum(a, 0), 1)
    return c[th:, tw:] - c[:-th, tw:] - c[th:, :-tw] + c[:-th, :-tw]


class M:
    def __init__(self, tpl):
        self.t = tpl
        self.th, self.tw = tpl.shape
        self.n = float(self.th * self.tw)
        self.tm = tpl.mean()
        self.tn = np.sqrt(max(float(((tpl - self.tm) ** 2).sum()), 1e-9))

    def score(self, img):
        ih, iw = img.shape
        th, tw = self.th, self.tw
        if th > ih or tw > iw:
            return -9.0
        f = np.fft.rfft2(img)
        g = np.conj(np.fft.rfft2(self.t, s=(ih, iw)))
        cr = np.fft.irfft2(f * g, s=(ih, iw))[: ih - th + 1, : iw - tw + 1]
        s1 = win_sum(img, th, tw)
        s2 = win_sum(img * img, th, tw)
        mi = s1 / self.n
        var = np.maximum(s2 - s1 * mi, 0.0)
        den = np.sqrt(var) * self.tn
        m = np.where(den > 1e-9, (cr - s1 * self.tm) / np.maximum(den, 1e-9), 0.0)
        return float(m.max())


def resize(t, sc):
    if abs(sc - 1.0) < 1e-6:
        return t
    im = Image.fromarray(t.astype(np.uint8))
    return np.asarray(im.resize((max(2, int(round(im.width * sc))),
                                 max(2, int(round(im.height * sc)))), Image.BILINEAR),
                      dtype=np.float64)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("video")
    ap.add_argument("--csv", default="egui_demo/分析结果.csv")
    ap.add_argument("--tpl-dir", default="暂停喵/assets")
    ap.add_argument("--stride", type=int, default=5)
    ap.add_argument("--out", default="暂停喵/probe_out/rule_verdict.csv")
    args = ap.parse_args()

    ms = {}
    for n, sc in TPL_SCALE.items():
        t0 = np.asarray(Image.open(os.path.join(args.tpl_dir, f"{n}.png")).convert("L"), dtype=np.float64)
        t = resize(t0, sc)
        ms[n] = M(t)
        print(f"  模板 {n}.png {t0.shape[1]}x{t0.shape[0]} × {sc} → {t.shape[1]}x{t.shape[0]}", file=sys.stderr)

    cx, cy, cw, ch = CROP
    rs = (ROI_SPEED[0] - cx, ROI_SPEED[1] - cy, ROI_SPEED[2], ROI_SPEED[3])
    rb = (ROI_BTN[0] - cx, ROI_BTN[1] - cy, ROI_BTN[2], ROI_BTN[3])

    diffs = {}
    if os.path.exists(args.csv):
        with open(args.csv, newline="") as fh:
            for r in csv.DictReader(fh):
                diffs[int(r["frame"]) + 1] = float(r["diff"])

    p = subprocess.Popen([FFMPEG, "-v", "error", "-i", args.video,
                          "-vf", f"crop={cw}:{ch}:{cx}:{cy},format=gray",
                          "-f", "rawvideo", "-pix_fmt", "gray", "-"],
                         stdout=subprocess.PIPE, bufsize=1 << 24)
    need = cw * ch
    os.makedirs(os.path.dirname(args.out), exist_ok=True)
    fout = open(args.out, "w", newline="")
    wr = csv.writer(fout)
    wr.writerow(["frame", "diff", "btn_暂停", "btn_继续", "spd_1倍", "spd_2倍"])

    n = 0
    kept = 0
    # ⚠️ 必须用累加缓冲保证帧边界对齐：管道 read() 允许「短读」，
    # 若按 `len(chunk)-need+1` 切分，一次短读就会让后面所有帧整体错位（收到的是剪切过的图）。
    buf = bytearray()
    while True:
        data = p.stdout.read(1 << 22)
        if not data:
            break
        buf.extend(data)
        nf = len(buf) // need
        for k in range(nf):
            off = k * need
            n += 1
            if (n - 1) % args.stride:
                continue
            img = np.frombuffer(bytes(buf[off:off + need]), dtype=np.uint8).reshape(ch, cw).astype(np.float64)
            sx, sy, sw, sh = rs
            bx, by, bw, bh = rb
            sp = img[sy:sy + sh, sx:sx + sw]
            bt = img[by:by + bh, bx:bx + bw]
            wr.writerow([n, diffs.get(n, ""),
                         round(ms["暂停"].score(bt), 4), round(ms["继续"].score(bt), 4),
                         round(ms["1倍"].score(sp), 4), round(ms["2倍"].score(sp), 4)])
            kept += 1
            if kept % 2000 == 0:
                print(f"  {kept} 帧...", file=sys.stderr)
        del buf[:nf * need]
    p.stdout.close()
    p.wait()
    fout.close()
    print(f"完成：{n} 帧扫描，写出 {kept} 行 → {args.out}", file=sys.stderr)


if __name__ == "__main__":
    sys.exit(main())
