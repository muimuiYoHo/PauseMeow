# -*- coding: utf-8 -*-
"""抓「暂停喵」窗口截图。用法：
    shot.py 静态                  -> 只抓默认布局
    shot.py 吸附 <x比例> <y比例>   -> 把指针移到内容区相对位置并按住拖动，再抓
"""
import ctypes
import ctypes.wintypes as wt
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
u32.FindWindowW.argtypes = [wt.LPCWSTR, wt.LPCWSTR]
u32.GetWindowRect.argtypes = [wt.HWND, ctypes.POINTER(wt.RECT)]
u32.SetForegroundWindow.argtypes = [wt.HWND]
u32.SetCursorPos.argtypes = [ctypes.c_int, ctypes.c_int]
u32.ClientToScreen.argtypes = [wt.HWND, ctypes.POINTER(wt.POINT)]
u32.GetClientRect.argtypes = [wt.HWND, ctypes.POINTER(wt.RECT)]
u32.mouse_event.argtypes = [wt.DWORD, wt.DWORD, wt.DWORD, wt.DWORD, ctypes.c_void_p]

MOUSEEVENTF_LEFTDOWN = 0x0002
MOUSEEVENTF_LEFTUP = 0x0004


def 找窗口(标题片段="暂停喵", 超时=20):
    t0 = time.time()
    while time.time() - t0 < 超时:
        hwnds = []
        @ctypes.WINFUNCTYPE(wt.BOOL, wt.HWND, wt.LPARAM)
        def 回调(h, _):
            n = u32.GetWindowTextLengthW(h)
            if n:
                buf = ctypes.create_unicode_buffer(n + 1)
                u32.GetWindowTextW(h, buf, n + 1)
                if 标题片段 in buf.value or "zanting" in buf.value.lower():
                    hwnds.append((h, buf.value))
            return True
        u32.EnumWindows(回调, 0)
        if hwnds:
            return hwnds[0]
        time.sleep(0.3)
    raise RuntimeError("找不到窗口")


def 客户区屏幕矩形(hwnd):
    rc = wt.RECT()
    u32.GetClientRect(hwnd, ctypes.byref(rc))
    pt = wt.POINT(0, 0)
    u32.ClientToScreen(hwnd, ctypes.byref(pt))
    return pt.x, pt.y, rc.right - rc.left, rc.bottom - rc.top


def main():
    mode = sys.argv[1] if len(sys.argv) > 1 else "静态"
    subprocess.run(["taskkill", "/F", "/IM", "zanting-miao.exe"],
                   capture_output=True)
    time.sleep(0.5)
    import os
    env = dict(os.environ, ZT_NOSELFTEST="1", ZT_WIN="1000x900")
    subprocess.Popen([str(EXE)], env=env)
    hwnd, 标题 = 找窗口()
    print(f"窗口: {标题}  hwnd={hwnd}")
    time.sleep(3.5)
    u32.SetForegroundWindow(hwnd)
    time.sleep(0.5)

    if mode in ("静态", "吸附"):
        # 把**整个窗口**（含边框）挪到屏幕左上角，方便整窗截图
        rc = wt.RECT()
        u32.GetWindowRect(hwnd, ctypes.byref(rc))
        u32.MoveWindow.argtypes = [wt.HWND, ctypes.c_int, ctypes.c_int,
                                   ctypes.c_int, ctypes.c_int, wt.BOOL]
        u32.MoveWindow(hwnd, 0, 0, rc.right - rc.left, rc.bottom - rc.top, True)
        time.sleep(0.6)

    if mode == "吸附":
        rx = float(sys.argv[2]) if len(sys.argv) > 2 else 0.08
        ry = float(sys.argv[3]) if len(sys.argv) > 3 else 0.5
        cx, cy, w, h = 客户区屏幕矩形(hwnd)
        # 参数面板标题栏的抓手 ⠿：客户区左上角再往内一点
        # 菜单栏约 22px 高，面板标题栏是下面一行，抓手在标题栏最左
        起x = int(sys.argv[4]) if len(sys.argv) > 4 else cx + 26
        起y = int(sys.argv[5]) if len(sys.argv) > 5 else cy + 48
        u32.SetCursorPos(起x, 起y)
        time.sleep(0.4)
        u32.mouse_event(MOUSEEVENTF_LEFTDOWN, 0, 0, 0, None)
        time.sleep(0.3)
        # 分多步移动，产生真实的指针位移轨迹
        目x = cx + int(w * rx)
        目y = cy + int(h * ry)
        for i in range(1, 13):
            u32.SetCursorPos(起x + (目x - 起x) * i // 12,
                             起y + (目y - 起y) * i // 12)
            time.sleep(0.05)
        time.sleep(0.8)  # 等防抖（3 帧）生效
        img = ImageGrab.grab()
        u32.mouse_event(MOUSEEVENTF_LEFTUP, 0, 0, 0, None)
        name = f"吸附_rx{rx:.2f}_ry{ry:.2f}.png"
    else:
        img = ImageGrab.grab()
        name = "布局_静态_黑分割线_焦点色.png"

    OUT.mkdir(parents=True, exist_ok=True)
    p = OUT / name
    img.save(p)
    print(f"已保存 {p}  ({img.width}x{img.height})")
    subprocess.run(["taskkill", "/F", "/IM", "zanting-miao.exe"],
                   capture_output=True)


if __name__ == "__main__":
    main()
