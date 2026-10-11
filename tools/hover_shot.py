# -*- coding: utf-8 -*-
"""把鼠标移到窗口内某个**相对位置**上，抓一张图 —— 用来验证「浮层提示」。

用法：
    hover_shot.py <x比例> <y比例> [标签] [ENV=V ...]

例：
    hover_shot.py 0.10 0.50 编码器行

输出：probe_out/悬停_<标签>.png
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

from PIL import Image, ImageGrab

EXE = _ROOT / "target" / "debug" / "zanting-miao.exe"
OUT = _ROOT / "probe_out"
u32 = ctypes.WinDLL("user32", use_last_error=True)

HWND_TOPMOST = -1
SWP_SHOWWINDOW = 0x0040
SW_RESTORE = 9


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


def main():
    xf, yf = float(sys.argv[1]), float(sys.argv[2])
    tag = sys.argv[3] if len(sys.argv) > 3 else "h"
    env_extra = {}
    for a in sys.argv[4:]:
        k, _, v = a.partition("=")
        env_extra[k] = v

    subprocess.run(["taskkill", "/F", "/IM", "zanting-miao.exe"], capture_output=True)
    time.sleep(0.8)
    env = dict(os.environ, ZT_NOSELFTEST="1", **env_extra)
    subprocess.Popen([str(EXE)], env=env)
    hwnd = 找窗口()
    time.sleep(4.5)

    u32.ShowWindow(hwnd, SW_RESTORE)
    time.sleep(0.4)
    rc = wt.RECT()
    u32.GetWindowRect(hwnd, ctypes.byref(rc))
    W, H = rc.right - rc.left, rc.bottom - rc.top
    屏W, 屏H = u32.GetSystemMetrics(0), u32.GetSystemMetrics(1)
    W, H = min(W, 屏W - 80), min(H, 屏H - 80)
    u32.SetWindowPos(hwnd, HWND_TOPMOST, 40, 40, W, H, SWP_SHOWWINDOW)
    time.sleep(1.6)

    rc = wt.RECT()
    u32.GetWindowRect(hwnd, ctypes.byref(rc))
    W, H = rc.right - rc.left, rc.bottom - rc.top

    # 先把鼠标挪到窗口外，让 egui 忘记上一次 hover
    u32.SetCursorPos(rc.right + 200, rc.bottom + 200)
    time.sleep(0.5)
    x, y = rc.left + int(W * xf), rc.top + int(H * yf)
    u32.SetCursorPos(x, y)
    # tooltip_delay 已清零，但给一点余量让 egui 重绘两帧
    time.sleep(1.2)

    img = ImageGrab.grab(bbox=(rc.left, rc.top, rc.right, rc.bottom)).convert("RGB")
    p = OUT / f"悬停_{tag}.png"
    img.save(p)
    print(f"{p}   {W}x{H}   hover@({x},{y})  frac=({xf},{yf})")
    subprocess.run(["taskkill", "/F", "/IM", "zanting-miao.exe"], capture_output=True)


if __name__ == "__main__":
    main()
