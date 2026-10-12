# -*- coding: utf-8 -*-
"""抓「暂停喵」整窗截图 —— 稳妥版。
关键：用 SetWindowPos(HWND_TOPMOST) 把窗口提到最前，并**按客户区**归位到 (0,0)，
然后在窗口矩形内截图。这样不受其它前台窗口干扰。
用法：shot3.py [ENV=V ...]
输出：probe_out/拍照_<标签>.png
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

u32.ShowWindow.argtypes = [wt.HWND, ctypes.c_int]
u32.SetWindowPos.argtypes = [wt.HWND, ctypes.c_int, ctypes.c_int, ctypes.c_int,
                             ctypes.c_int, ctypes.c_int, ctypes.c_uint]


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
                    # 只要尺寸正常的（排除最小化的 158x26）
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
    env_extra = {}
    for a in sys.argv[1:]:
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
    # 置顶 + 搬到 (40,40)，并**限制尺寸**让它完整落在屏幕内
    屏幕W = u32.GetSystemMetrics(0)
    屏幕H = u32.GetSystemMetrics(1)
    W = min(W, 屏幕W - 80)
    H = min(H, 屏幕H - 80)
    u32.SetWindowPos(hwnd, HWND_TOPMOST, 40, 40, W, H, SWP_SHOWWINDOW)
    time.sleep(1.6)

    rc = wt.RECT()
    u32.GetWindowRect(hwnd, ctypes.byref(rc))
    W, H = rc.right - rc.left, rc.bottom - rc.top
    img = ImageGrab.grab(bbox=(rc.left, rc.top, rc.right, rc.bottom)).convert("RGB")
    tag = "_".join(f"{k}{v}" for k, v in env_extra.items()) or "默认"
    p = OUT / f"拍照_{tag}.png"
    img.save(p)
    print(f"{p}   {W}x{H}   @({rc.left},{rc.top})")

    lw = int(W * 0.30)
    img.crop((0, 0, lw, H)).resize((int(lw * 1.7), int(H * 1.7)), Image.LANCZOS).save(
        OUT / f"拍照_{tag}_左.png"
    )
    rw = int(W * 0.30)
    img.crop((W - rw, 0, W, H)).resize((int(rw * 1.7), int(H * 1.7)), Image.LANCZOS).save(
        OUT / f"拍照_{tag}_右.png"
    )
    subprocess.run(["taskkill", "/F", "/IM", "zanting-miao.exe"], capture_output=True)


if __name__ == "__main__":
    main()
