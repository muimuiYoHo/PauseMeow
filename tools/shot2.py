# -*- coding: utf-8 -*-
"""抓「暂停喵」整窗截图（按 GetWindowRect 的自然位置，不做 MoveWindow）。
用法：shot2.py [ZT_WIN=1100x760] [更多ENV=...]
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
u32.ShowWindow.argtypes = [wt.HWND, ctypes.c_int]
u32.MoveWindow.argtypes = [wt.HWND, ctypes.c_int, ctypes.c_int,
                           ctypes.c_int, ctypes.c_int, wt.BOOL]


def 找窗口(超时=20):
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
                    hits.append(h)
            return True
        u32.EnumWindows(回调, 0)
        if hits:
            return hits[0]
        time.sleep(0.3)
    raise RuntimeError("找不到窗口")


def main():
    env_extra = {}
    for a in sys.argv[1:]:
        k, _, v = a.partition("=")
        env_extra[k] = v
    subprocess.run(["taskkill", "/F", "/IM", "zanting-miao.exe"], capture_output=True)
    time.sleep(0.6)
    env = dict(os.environ, ZT_NOSELFTEST="1", **env_extra)
    subprocess.Popen([str(EXE)], env=env)
    hwnd = 找窗口()
    time.sleep(4.5)
    # 窗口可能被 eframe 以"最小化"状态创建（坐标 -21333）—— 显式恢复
    u32.ShowWindow(hwnd, 9)  # SW_RESTORE
    u32.SetForegroundWindow(hwnd)
    time.sleep(1.5)

    rc = wt.RECT()
    u32.GetWindowRect(hwnd, ctypes.byref(rc))
    W, H = rc.right - rc.left, rc.bottom - rc.top
    if W < 200 or H < 200 or rc.left < -10000:
        # 还是没恢复 —— 直接搬到 (0,0) 并给个确定尺寸
        u32.MoveWindow(hwnd, 0, 0, 1400, 900, True)
        time.sleep(1.0)
        u32.GetWindowRect(hwnd, ctypes.byref(rc))
        W, H = rc.right - rc.left, rc.bottom - rc.top
        img = None
    else:
        img = None
    img = ImageGrab.grab(bbox=(rc.left, rc.top, rc.right, rc.bottom)).convert("RGB")
    tag = "_".join(f"{k}{v}" for k, v in env_extra.items()) or "默认"
    p = OUT / f"拍照_{tag}.png"
    img.save(p)
    print(f"{p}   {W}x{H}   @({rc.left},{rc.top})")

    # 顺便裁一份左面板放大图（参数面板在这一列）
    lw = int(W * 0.28)
    img.crop((0, 0, lw, H)).resize((int(lw * 1.7), int(H * 1.7)), Image.LANCZOS).save(
        OUT / f"拍照_{tag}_左面板.png"
    )
    subprocess.run(["taskkill", "/F", "/IM", "zanting-miao.exe"], capture_output=True)


if __name__ == "__main__":
    main()
