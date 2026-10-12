# -*- coding: utf-8 -*-
"""临时探针：DPI 感知 + **不改窗口尺寸**，把鼠标移到窗口内绝对像素位置抓图。
用法：_hover_probe.py <px> <py> <标签>
坐标系与 state_shot.py 抓出的图一致（同一窗口尺寸）。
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

from PIL import ImageGrab

try:
    ctypes.WinDLL("shcore").SetProcessDpiAwareness(1)
except Exception:
    ctypes.windll.user32.SetProcessDPIAware()

EXE = Path(os.environ.get("ZT_SHOT_EXE")
           or str(_ROOT / "target" / "release" / "zanting-miao.exe"))
OUT = _ROOT / "probe_out"
u32 = ctypes.WinDLL("user32", use_last_error=True)
HWND_TOPMOST = -1
SWP_NOSIZE = 0x0001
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
    px, py = int(sys.argv[1]), int(sys.argv[2])
    tag = sys.argv[3] if len(sys.argv) > 3 else "h"
    subprocess.run(["taskkill", "/F", "/IM", "zanting-miao.exe"], capture_output=True)
    time.sleep(0.8)
    subprocess.Popen([str(EXE)], env=dict(os.environ, ZT_NOSELFTEST="1"))
    hwnd = 找窗口()
    time.sleep(4.5)
    u32.ShowWindow(hwnd, SW_RESTORE)
    u32.SetWindowPos(hwnd, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOSIZE | SWP_SHOWWINDOW)
    u32.SetForegroundWindow(hwnd)
    time.sleep(1.2)
    rc = wt.RECT()
    u32.GetWindowRect(hwnd, ctypes.byref(rc))
    W, H = rc.right - rc.left, rc.bottom - rc.top
    # 先把鼠标挪到窗口外，让 egui 忘掉上次 hover
    u32.SetCursorPos(rc.right + 120, rc.bottom + 120)
    time.sleep(0.5)
    x, y = rc.left + px, rc.top + py
    u32.SetCursorPos(x, y)
    time.sleep(1.4)
    img = ImageGrab.grab(bbox=(rc.left, rc.top, rc.right, rc.bottom)).convert("RGB")
    p = OUT / f"悬停_{tag}.png"
    img.save(p)
    print(f"{p}   {W}x{H}   hover@{px},{py}  win@{rc.left},{rc.top}")
    subprocess.run(["taskkill", "/F", "/IM", "zanting-miao.exe"], capture_output=True)


if __name__ == "__main__":
    main()
