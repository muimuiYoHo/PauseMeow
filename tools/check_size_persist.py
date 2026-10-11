# -*- coding: utf-8 -*-
"""验证「拖分界线改尺寸后不回弹」：同一窗口内，拖动预览面板底边 → 松手 → 再等 2 秒，
对比两次测量到的分界线 y 坐标是否一致（若回弹，第二次会变回去）。

用法： python check_size_persist.py
"""
import ctypes
import ctypes.wintypes as wt
import os
import subprocess
import sys
import time
from PIL import ImageGrab
from pathlib import Path

# ── 路径全部相对本文件推导 ──
# 工程目录搬过家（自动处理暂停 → MeowZanting），这批硬编码绝对路径一次性全废。
# 现在用 __file__ 推导，工程再挪位置也不用改脚本。
_ROOT = Path(__file__).resolve().parent.parent

EXE = str(_ROOT / "target" / "debug" / "zanting-miao.exe")
OUT = str(_ROOT / "probe_out")

u32 = ctypes.WinDLL("user32", use_last_error=True)
u32.GetWindowRect.argtypes = [wt.HWND, ctypes.POINTER(wt.RECT)]
u32.SetForegroundWindow.argtypes = [wt.HWND]
u32.SetCursorPos.argtypes = [ctypes.c_int, ctypes.c_int]
u32.ClientToScreen.argtypes = [wt.HWND, ctypes.POINTER(wt.POINT)]
u32.GetClientRect.argtypes = [wt.HWND, ctypes.POINTER(wt.RECT)]
u32.MoveWindow.argtypes = [wt.HWND, ctypes.c_int, ctypes.c_int, ctypes.c_int, ctypes.c_int, wt.BOOL]
u32.mouse_event.argtypes = [wt.DWORD, wt.DWORD, wt.DWORD, wt.DWORD, ctypes.c_void_p]
MOUSEEVENTF_LEFTDOWN = 0x0002
MOUSEEVENTF_LEFTUP = 0x0004


def 找窗口(片段="暂停喵", 超时=20):
    t0 = time.time()
    while time.time() - t0 < 超时:
        found = []
        @ctypes.WINFUNCTYPE(wt.BOOL, wt.HWND, wt.LPARAM)
        def cb(h, _):
            if not u32.IsWindowVisible(h):
                return True
            n = u32.GetWindowTextLengthW(h)
            if n:
                b = ctypes.create_unicode_buffer(n + 1)
                u32.GetWindowTextW(h, b, n + 1)
                if 片段 in b.value:
                    found.append(h)
            return True
        u32.EnumWindows(cb, 0)
        if found:
            return found[0]
        time.sleep(0.3)
    raise RuntimeError("找不到窗口")


def 客户区(hwnd):
    rc = wt.RECT()
    u32.GetClientRect(hwnd, ctypes.byref(rc))
    pt = wt.POINT(0, 0)
    u32.ClientToScreen(hwnd, ctypes.byref(pt))
    return pt.x, pt.y, rc.right, rc.bottom


def 找预览底边分界(png, cx, cy, w, h):
    """在预览面板所在列（x 约 cx+w*0.55）从上往下扫，找第一条"很暗的横线"。
    预览面板底的黑色分割条 ≈ rgb(18,18,18)。返回屏幕 y（整屏坐标）。"""
    im = png.convert("RGB")
    x = cx + int(w * 0.55)
    ys = []
    prev = None
    for y in range(cy + 40, cy + h - 40):
        px = im.getpixel((x, y))
        r, g, b = px
        # 黑色分割条：三通道都很低
        if r < 40 and g < 40 and b < 40:
            if prev is None or y - prev > 2:
                ys.append(y)
            prev = y
    return ys


def main():
    subprocess.run(["taskkill", "/F", "/IM", "zanting-miao.exe"], capture_output=True)
    time.sleep(0.5)
    env = dict(os.environ, ZT_NOSELFTEST="1", ZT_WIN="1600x1000")
    subprocess.Popen([EXE], env=env)
    hwnd = 找窗口()
    time.sleep(4)
    rc = wt.RECT()
    u32.GetWindowRect(hwnd, ctypes.byref(rc))
    u32.MoveWindow(hwnd, 0, 0, rc.right - rc.left, rc.bottom - rc.top, True)
    u32.SetForegroundWindow(hwnd)
    time.sleep(1)

    cx, cy, w, h = 客户区(hwnd)
    print(f"客户区: {cx},{cy} {w}x{h}")

    # 预览面板底的黑色分割条：先扫一遍定位
    base = ImageGrab.grab()
    ys0 = 找预览底边分界(base, cx, cy, w, h)
    print("初始黑色横条 y:", ys0)
    if not ys0:
        print("没扫到分割条，退出")
        return
    分界线y = ys0[0]

    # 拖动这条分界线往下 120px
    起x = cx + int(w * 0.55)
    u32.SetCursorPos(起x, 分界线y)
    time.sleep(0.4)
    u32.mouse_event(MOUSEEVENTF_LEFTDOWN, 0, 0, 0, None)
    time.sleep(0.3)
    for i in range(1, 13):
        u32.SetCursorPos(起x, 分界线y + 120 * i // 12)
        time.sleep(0.05)
    time.sleep(0.4)
    u32.mouse_event(MOUSEEVENTF_LEFTUP, 0, 0, 0, None)

    # 松手后立刻测一次
    time.sleep(0.8)
    p1 = ImageGrab.grab()
    y1 = 找预览底边分界(p1, cx, cy, w, h)
    p1.save(os.path.join(OUT, "验尺寸_松手后.png"))

    # 再等 2.5 秒测一次（若每帧缩水，这里会明显不同）
    time.sleep(2.5)
    p2 = ImageGrab.grab()
    y2 = 找预览底边分界(p2, cx, cy, w, h)
    p2.save(os.path.join(OUT, "验尺寸_2秒后.png"))

    print("松手后 y:", y1[:4])
    print("2.5秒后 y:", y2[:4])
    if y1 and y2:
        d = abs(y1[0] - y2[0])
        print(f"分界线位移 = {d}px  →  {'✅ 稳定（不回弹）' if d <= 2 else '❌ 仍在回弹'}")
    subprocess.run(["taskkill", "/F", "/IM", "zanting-miao.exe"], capture_output=True)


if __name__ == "__main__":
    main()
