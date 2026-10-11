# -*- coding: utf-8 -*-
"""沿一条水平线扫一遍鼠标位置，用「与无悬停基准图的像素差」自动判定
哪些位置**真的弹出了浮层**（或高亮了控件）。

用法：hover_scan.py <y比例> <x起> <x止> <步长> [ENV=V ...]
输出：probe_out/扫描_<y比例>.txt + 每点一张小图（可选）
"""
import ctypes
import ctypes.wintypes as wt
import os
import subprocess
import sys
import time
from pathlib import Path

# ── 路径全部相对本文件推导 ──
# 工程目录搬过家（自动处理暂停 → MeowZanting），这批硬编码绝对路径一次性全废。
# 现在用 __file__ 推导，工程再挪位置也不用改脚本。
_ROOT = Path(__file__).resolve().parent.parent

import numpy as np
from PIL import Image, ImageGrab

# ⚠️ 必须**先**声明本进程 DPI 感知，否则本机 150% 缩放下
#    `GetWindowRect` / `SetCursorPos` 走的是虚拟化的逻辑坐标，
#    抓出来的图和光标位置会对不上，悬停测试全是假阴性。
try:
    ctypes.WinDLL("shcore").SetProcessDpiAwareness(1)
except Exception:
    ctypes.windll.user32.SetProcessDPIAware()

EXE = _ROOT / "target" / "debug" / "zanting-miao.exe"
OUT = _ROOT / "probe_out"
u32 = ctypes.WinDLL("user32", use_last_error=True)
HWND_TOPMOST, SWP_SHOWWINDOW, SW_RESTORE = -1, 0x0040, 9


def 找窗口(超时=25):
    t0 = time.time()
    while time.time() - t0 < 超时:
        hits = []

        @ctypes.WINFUNCTYPE(wt.BOOL, wt.HWND, wt.LPARAM)
        def 回调(h, _):
            n = u32.GetWindowTextLengthW(h)
            if n:
                b = ctypes.create_unicode_buffer(n + 1)
                u32.GetWindowTextW(h, b, n + 1)
                if "暂停喵" in b.value or "zanting" in b.value.lower():
                    rc = wt.RECT()
                    u32.GetWindowRect(h, ctypes.byref(rc))
                    if rc.right - rc.left > 400 and rc.bottom - rc.top > 300:
                        hits.append(h)
            return True

        u32.EnumWindows(回调, 0)
        if hits:
            return hits[-1]
        time.sleep(0.3)
    raise RuntimeError("找不到窗口")


def 抓(rc):
    return np.asarray(ImageGrab.grab(bbox=(rc.left, rc.top, rc.right, rc.bottom))
                      .convert("RGB"), dtype=np.int16)


def main():
    yf = float(sys.argv[1])
    x0, x1, step = float(sys.argv[2]), float(sys.argv[3]), float(sys.argv[4])
    env_extra = {}
    for a in sys.argv[5:]:
        k, _, v = a.partition("=")
        env_extra[k] = v

    subprocess.run(["taskkill", "/F", "/IM", "zanting-miao.exe"], capture_output=True)
    time.sleep(0.8)
    subprocess.Popen([str(EXE)], env=dict(os.environ, ZT_NOSELFTEST="1", **env_extra))
    hwnd = 找窗口()
    time.sleep(4.5)
    u32.ShowWindow(hwnd, SW_RESTORE)
    time.sleep(0.4)
    rc = wt.RECT()
    u32.GetWindowRect(hwnd, ctypes.byref(rc))
    W, H = rc.right - rc.left, rc.bottom - rc.top
    u32.SetWindowPos(hwnd, HWND_TOPMOST, 40, 40, W, H, SWP_SHOWWINDOW)
    time.sleep(1.8)
    rc = wt.RECT()
    u32.GetWindowRect(hwnd, ctypes.byref(rc))
    W, H = rc.right - rc.left, rc.bottom - rc.top

    # 基准：鼠标停在窗口外
    u32.SetCursorPos(rc.right + 300, rc.bottom + 300)
    time.sleep(1.0)
    基准 = 抓(rc)

    y = rc.top + int(H * yf)
    行 = []
    xf = x0
    while xf <= x1 + 1e-9:
        x = rc.left + int(W * xf)
        u32.SetCursorPos(rc.right + 300, rc.bottom + 300)
        time.sleep(0.25)
        u32.SetCursorPos(x, y)
        time.sleep(0.6)
        图 = 抓(rc)
        d = np.abs(图 - 基准).max(axis=2)
        亮 = d > 12
        n = int(亮.sum())
        if n > 200:
            ys, xs = np.where(亮)
            box = f"x[{xs.min()}..{xs.max()}] y[{ys.min()}..{ys.max()}]"
        else:
            box = "-"
        行.append((xf, x - rc.left, n, box))
        xf += step
    subprocess.run(["taskkill", "/F", "/IM", "zanting-miao.exe"], capture_output=True)

    p = OUT / f"扫描_y{yf:.3f}.txt"
    with open(p, "w", encoding="utf-8") as f:
        f.write(f"window {W}x{H}  y_rel={y - rc.top}\n")
        for xf, xrel, n, box in 行:
            f.write(f"xf={xf:.3f} x_rel={xrel:4d}  差异像素={n:6d}  {box}\n")
    for xf, xrel, n, box in 行:
        print(f"xf={xf:.3f} x_rel={xrel:4d}  差异={n:6d}  {box}")
    print("->", p)


if __name__ == "__main__":
    main()
