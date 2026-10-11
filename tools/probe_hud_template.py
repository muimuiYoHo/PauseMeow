#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""
HUD 图标探针 —— 用真实素材实测 4 个模板（暂停/继续/2倍/1倍）在画面里的位置、尺度与出现条件。

目的：搞清「暂停状态可操作」这条领域规则的**像素级依据**，而不是靠猜。
输出：每个测试帧 × 每个模板的 NCC 最高分与命中坐标。

用法：
  python probe_hud_template.py <视频> [--csv 分析结果.csv]
"""
import argparse
import csv
import os
import subprocess
import sys

import numpy as np
from PIL import Image

FFMPEG = r"D:\ツンデレ\工具\ffmpeg-7.1-essentials_build\bin\ffmpeg.exe"
W, H = 1920, 1080
PROC_W, PROC_H = 400, 225


# ── 帧提取 ────────────────────────────────────────────────
def grab_gray(video: str, frame: int, fps: float, size=None) -> np.ndarray:
    """精确取第 frame 帧（1-based 对齐 CSV 的 index），返回灰度 uint8 数组。"""
    t = max(0.0, frame / fps)
    vf = f"scale={size[0]}:{size[1]}:flags=area,format=gray" if size else "format=gray"
    out = subprocess.run(
        [FFMPEG, "-v", "error", "-ss", f"{t:.6f}", "-i", video,
         "-frames:v", "1", "-vf", vf, "-f", "rawvideo", "-pix_fmt", "gray", "-"],
        capture_output=True,
    ).stdout
    w, h = size if size else (W, H)
    need = w * h
    if len(out) < need:
        raise RuntimeError(f"取帧失败 frame={frame} 只有 {len(out)} 字节")
    return np.frombuffer(out[:need], dtype=np.uint8).reshape(h, w)


def load_template(path: str) -> np.ndarray:
    return np.asarray(Image.open(path).convert("L"), dtype=np.float64)


def resize_nearest(a: np.ndarray, scale: float) -> np.ndarray:
    """模板按整数/浮点比例缩放到目标尺度（面积平均，够用）。"""
    if abs(scale - 1.0) < 1e-6:
        return a
    img = Image.fromarray(a.astype(np.uint8))
    nw = max(2, int(round(img.width * scale)))
    nh = max(2, int(round(img.height * scale)))
    return np.asarray(img.resize((nw, nh), Image.BILINEAR), dtype=np.float64)


# ── 归一化互相关（FFT + 积分图，纯 numpy）──────────────────
def win_sum(a: np.ndarray, th: int, tw: int) -> np.ndarray:
    ih, iw = a.shape
    c = np.zeros((ih + 1, iw + 1), dtype=np.float64)
    c[1:, 1:] = np.cumsum(np.cumsum(a, axis=0), axis=1)
    return c[th:, tw:] - c[:-th, tw:] - c[th:, :-tw] + c[:-th, :-tw]


def ncc_map(img: np.ndarray, tpl: np.ndarray) -> np.ndarray:
    """返回 valid 区域的 NCC 图，形状 (ih-th+1, iw-tw+1)。"""
    ih, iw = img.shape
    th, tw = tpl.shape
    if th > ih or tw > iw:
        raise ValueError("模板比画面还大")

    f = np.fft.rfft2(img)
    g = np.fft.rfft2(tpl, s=(ih, iw))
    cross = np.fft.irfft2(f * np.conj(g), s=(ih, iw))[: ih - th + 1, : iw - tw + 1]

    n = float(th * tw)
    s1 = win_sum(img, th, tw)
    s2 = win_sum(img * img, th, tw)
    mi = s1 / n
    var = np.maximum(s2 - s1 * mi, 0.0)

    tm = tpl.mean()
    tn = np.sqrt(max(float(((tpl - tm) ** 2).sum()), 1e-9))
    num = cross - s1 * tm
    den = np.sqrt(var) * tn
    return np.where(den > 1e-9, num / np.maximum(den, 1e-9), 0.0)


def top_peak(m: np.ndarray, k: int = 3):
    """取前 k 个互不重叠的峰值。"""
    flat = m.ravel()
    idx = np.argpartition(-flat, min(len(flat) - 1, 400))[:400]
    order = idx[np.argsort(-flat[idx])]
    out = []
    for i in order:
        y, x = divmod(int(i), m.shape[1])
        if all(abs(x - ox) > 20 or abs(y - oy) > 20 for _, ox, oy in out):
            out.append((float(flat[i]), int(x), int(y)))
        if len(out) >= k:
            break
    return out


# ── 选帧 ──────────────────────────────────────────────────
def pick_frames(csv_path: str, fps: float):
    rows = []
    with open(csv_path, newline="") as fh:
        for r in csv.DictReader(fh):
            rows.append((int(r["frame"]), float(r["diff"]), float(r["score"])))
    rows.sort()

    # 最长的一段 diff<0.02 连续区间 —— 最可能是真暂停
    best = (0, 0, 0)
    s = None
    for i, (fr, d, _) in enumerate(rows):
        if d < 0.02:
            if s is None:
                s = i
        else:
            if s is not None and i - s > best[0]:
                best = (i - s, s, i - 1)
            s = None
    runs = []
    if best[0] > 0:
        mid = (best[1] + best[2]) // 2
        runs.append(("最长冻结段中点", rows[mid][0]))
        runs.append(("最长冻结段起点", rows[best[1]][0]))

    zero = [r[0] for r in rows if r[1] == 0.0][:2]
    for i, fr in enumerate(zero):
        runs.append((f"diff==0 #{i + 1}", fr))

    hi = sorted(rows, key=lambda r: -r[1])[:3]
    for i, (fr, d, _) in enumerate(hi):
        runs.append((f"高运动 #{i + 1} (diff {d:.1f})", fr))

    return runs, best[0]


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("video")
    ap.add_argument("--csv", default="分析结果.csv")
    ap.add_argument("--tpl-dir", default="assets")
    args = ap.parse_args()

    fps = 30.0
    names = ["暂停", "继续", "2倍", "1倍"]
    tpls = {}
    for n in names:
        p = os.path.join(args.tpl_dir, f"{n}.png")
        tpls[n] = load_template(p)
        print(f"模板 {n:4s} {tpls[n].shape[1]}x{tpls[n].shape[0]}")

    picks, run_len = pick_frames(args.csv, fps)
    print(f"\n最长冻结段长度: {run_len} 帧\n")
    print(f"{'测试帧':>22} | 尺度 | " + " | ".join(f"{n:>16s}" for n in names))
    print("-" * 110)

    scales = [("native 1:1 (1920x1080)", None, 1.0),
              ("分析尺度 1/4.8 (400x225)", (PROC_W, PROC_H), PROC_W / W)]

    for label, fr in picks:
        for sname, size, sc in scales:
            try:
                img = grab_gray(args.video, fr, fps, size).astype(np.float64)
            except RuntimeError as e:
                print(f"{label:>22} | {sname}: {e}")
                continue
            cells = []
            for n in names:
                t = resize_nearest(tpls[n], sc)
                try:
                    m = ncc_map(img, t)
                except ValueError:
                    cells.append("   模板过大   ")
                    continue
                pk = top_peak(m, 1)
                if pk:
                    v, x, y = pk[0]
                    cells.append(f"{v:+.3f}@({x:4d},{y:4d})")
                else:
                    cells.append("     -      ")
            print(f"{label + ' f' + str(fr):>22} | {sname[:6]:>6} | " + " | ".join(f"{c:>16s}" for c in cells))
        print()


if __name__ == "__main__":
    sys.exit(main())
