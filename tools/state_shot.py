# -*- coding: utf-8 -*-
"""不点击，直接启动并连续抓两张图 —— 用来判断「编辑态」是不是启动就自带的。

用法：state_shot.py <标签> [ENV=V ...]
输出：probe_out/状态_<标签>_1.png、状态_<标签>_2.png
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

try:
    ctypes.WinDLL("shcore").SetProcessDpiAwareness(1)
except Exception:
    ctypes.windll.user32.SetProcessDPIAware()

EXE = Path(os.environ.get("ZT_SHOT_EXE")
           or str(_ROOT / "target" / "debug" / "zanting-miao.exe"))
OUT = _ROOT / "probe_out"
u32 = ctypes.WinDLL("user32", use_last_error=True)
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


def 抓(rc):
    return np.asarray(ImageGrab.grab(bbox=(rc.left, rc.top, rc.right, rc.bottom))
                      .convert("RGB"), dtype=np.int16)


def main():
    tag = sys.argv[1]
    env_extra = {}
    for a in sys.argv[2:]:
        k, _, v = a.partition("=")
        env_extra[k] = v

    subprocess.run(["taskkill", "/F", "/IM", "zanting-miao.exe"], capture_output=True)
    time.sleep(0.8)
    subprocess.Popen([str(EXE)], env=dict(os.environ, ZT_NOSELFTEST="1", **env_extra))
    hwnd = 找窗口()
    time.sleep(5.0)
    u32.ShowWindow(hwnd, SW_RESTORE)
    time.sleep(0.3)
    # ⚠️ 只 ShowWindow 不够：窗口被别的程序压着时，ImageGrab 抓到的是**上层窗口**。
    #    必须置顶 + 抢前台，抓到的才是暂停喵自己。
    HWND_TOPMOST, SWP_SHOWWINDOW = -1, 0x0040
    u32.SetWindowPos(hwnd, HWND_TOPMOST, 40, 40, 0, 0, SWP_SHOWWINDOW | 0x0001 | 0x0002)
    u32.SetForegroundWindow(hwnd)
    u32.BringWindowToTop(hwnd)
    time.sleep(0.6)

    # 鼠标挪到窗口外，避免任何意外悬停
    rc = wt.RECT()
    u32.GetWindowRect(hwnd, ctypes.byref(rc))
    u32.SetCursorPos(rc.right + 400, rc.bottom + 400)
    time.sleep(1.2)

    for i in (1, 2):
        rc = wt.RECT()
        u32.GetWindowRect(hwnd, ctypes.byref(rc))
        img = 抓(rc)
        Image.fromarray(img.astype(np.uint8)).save(OUT / f"状态_{tag}_{i}.png")
        print(f"第{i}张 窗口 {rc.right-rc.left}x{rc.bottom-rc.top}")
        time.sleep(1.5)

    subprocess.run(["taskkill", "/F", "/IM", "zanting-miao.exe"], capture_output=True)


if __name__ == "__main__":
    main()
