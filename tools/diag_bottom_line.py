# -*- coding: utf-8 -*-
"""诊断「底部白线」到底是谁画的。

方法：
  1. 用两个不同的 ZT_WIN 尺寸跑，把窗口挪到屏幕左上角。
  2. 记录 GetWindowRect（含边框）与 GetClientRect（客户区）两者，
     白线在屏幕上的 y 若落在客户区之内 → egui 画的；落在客户区之下 → Windows 边框。
  3. 沿 x=300 竖扫亮度 >150 的段，打印每段峰值颜色。
用法：diag_bottom_line.py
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

EXE = _ROOT / "target" / "debug" / "zanting-miao.exe"
OUT = _ROOT / "probe_out"

u32 = ctypes.WinDLL("user32", use_last_error=True)
u32.FindWindowW.restype = wt.HWND
u32.GetWindowRect.argtypes = [wt.HWND, ctypes.POINTER(wt.RECT)]
u32.GetClientRect.argtypes = [wt.HWND, ctypes.POINTER(wt.RECT)]
u32.ClientToScreen.argtypes = [wt.HWND, ctypes.POINTER(wt.POINT)]
u32.MoveWindow.argtypes = [wt.HWND, ctypes.c_int, ctypes.c_int,
                           ctypes.c_int, ctypes.c_int, wt.BOOL]
u32.SetForegroundWindow.argtypes = [wt.HWND]


def 找窗口(超时=20):
    t0 = time.time()
    while time.time() - t0 < 超时:
        hits = []
        @ctypes.WINFUNCTYPE(wt.BOOL, wt.HWND, wt.LPARAM)
        def 回调(h, _):
            n = u32.GetWindowTextLengthW(h)
            if n:
                buf = ctypes.create_unicode_buffer(n + 1)
                u32.GetWindowTextW(h, buf, n + 1)
                if "暂停喵" in buf.value or "zanting" in buf.value.lower():
                    hits.append(h)
            return True
        u32.EnumWindows(回调, 0)
        if hits:
            return hits[0]
        time.sleep(0.3)
    raise RuntimeError("找不到窗口")


def 跑一次(尺寸标签, 宽, 高):
    subprocess.run(["taskkill", "/F", "/IM", "zanting-miao.exe"], capture_output=True)
    time.sleep(0.6)
    env = dict(os.environ, ZT_NOSELFTEST="1", ZT_WIN=f"{宽}x{高}")
    subprocess.Popen([str(EXE)], env=env)
    hwnd = 找窗口()
    time.sleep(3.5)
    u32.SetForegroundWindow(hwnd)
    time.sleep(0.4)

    rc = wt.RECT(); u32.GetWindowRect(hwnd, ctypes.byref(rc))
    W, H = rc.right - rc.left, rc.bottom - rc.top
    u32.MoveWindow(hwnd, 0, 0, W, H, True)
    time.sleep(0.7)

    cr = wt.RECT(); u32.GetClientRect(hwnd, ctypes.byref(cr))
    pt = wt.POINT(0, 0); u32.ClientToScreen(hwnd, ctypes.byref(pt))
    # 客户区在屏幕上的位置（注意 MoveWindow 已把窗口移到 0,0，但边框厚度不变）
    ctop = pt.y
    cbottom = pt.y + (cr.bottom - cr.top)

    img = ImageGrab.grab(bbox=(0, 0, W, H)).convert("RGB")
    p = OUT / f"诊断_底部白线_{尺寸标签}.png"
    img.save(p)

    print(f"\n=== {尺寸标签}  ZT_WIN={宽}x{高} ===")
    print(f"  窗口矩形    : y 0 .. {H}")
    print(f"  客户区(屏幕): y {ctop} .. {cbottom}")
    x = min(300, W - 5)
    print(f"  竖扫 x={x}：亮度>150 的段")
    px = img.load()
    seg = []
    cur = None
    for y in range(H):
        r, g, b = px[x, y]
        v = max(r, g, b)
        if v > 150:
            if cur is None:
                cur = [y, y, (r, g, b)]
            else:
                cur[1] = y
                if v > max(cur[2]):
                    cur[2] = (r, g, b)
        else:
            if cur is not None:
                seg.append(tuple(cur)); cur = None
    if cur is not None:
        seg.append(tuple(cur))
    for a, b, c in seg:
        归属 = "客户区内(egui)" if a >= ctop and b <= cbottom else "窗口边框/客户区外"
        print(f"    y {a:4d}..{b:4d}  峰值{c}  → {归属}")

    # 客户区内部最后 20px 的逐行颜色
    print(f"  客户区底部最后 16 行（y {cbottom-16}..{cbottom-1}）：")
    for y in range(max(0, cbottom - 16), min(H, cbottom)):
        print(f"    y={y:4d} {px[x, y]}")
    return p


def main():
    for 标签, w, h in [("小", 900, 640), ("高", 900, 820)]:
        跑一次(标签, w, h)
    subprocess.run(["taskkill", "/F", "/IM", "zanting-miao.exe"], capture_output=True)


if __name__ == "__main__":
    main()
