# -*- coding: utf-8 -*-
"""点一下窗口内某个位置，前后各抓一张图 —— 用来验证「单击能不能进编辑」。

用法：click_shot.py <x物理像素> <y物理像素> <标签> [ENV=V ...]
     坐标以**窗口客户区左上角为原点**，单位是物理像素。

⚠️ 客户区 ≠ 窗口矩形。`GetWindowRect` 含标题栏与隐形边框（实测差 ~41px 高、
   ~8px 宽），而 winit/egui 收到的指针坐标是**客户区**坐标。
   早先版本直接拿窗口矩形当原点，结果每次都要靠肉眼试偏移，点错一行是常事。
   现在统一用 `ClientToScreen(hwnd, {0,0})` 取客户区原点，坐标所见即所得。

输出：probe_out/点击前_<标签>.png / 点击后_<标签>.png，并打印差异 bbox。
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
HWND_TOPMOST, SWP_SHOWWINDOW, SW_RESTORE = -1, 0x0040, 9
MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP = 0x0002, 0x0004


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
    rx, ry = int(sys.argv[1]), int(sys.argv[2])
    tag = sys.argv[3]
    env_extra = {}
    for a in sys.argv[4:]:
        k, _, v = a.partition("=")
        env_extra[k] = v

    subprocess.run(["taskkill", "/F", "/IM", "zanting-miao.exe"], capture_output=True)
    time.sleep(0.8)
    subprocess.Popen([str(EXE)], env=dict(os.environ, ZT_NOSELFTEST="1", **env_extra))
    hwnd = 找窗口()
    time.sleep(5.0)
    u32.ShowWindow(hwnd, SW_RESTORE)
    time.sleep(0.4)
    rc = wt.RECT()
    u32.GetWindowRect(hwnd, ctypes.byref(rc))
    W, H = rc.right - rc.left, rc.bottom - rc.top
    u32.SetWindowPos(hwnd, HWND_TOPMOST, 40, 40, W, H, SWP_SHOWWINDOW)
    time.sleep(2.0)
    rc = wt.RECT()
    u32.GetWindowRect(hwnd, ctypes.byref(rc))
    W, H = rc.right - rc.left, rc.bottom - rc.top

    # ⚠️ 窗口只是 TOPMOST 并不等于「有前台焦点」——头一次点击会被系统拿去激活窗口，
    #    应用收不到这次 click，于是「点了没反应」。先把窗口顶到前台，
    #    再在一个**中性位置**（属性面板标题条）点一下把键盘焦点坐实。
    u32.SetForegroundWindow(hwnd)
    u32.BringWindowToTop(hwnd)
    time.sleep(0.4)
    # 客户区原点（屏幕坐标）—— 传入的 (rx, ry) 就是相对它的偏移
    原点 = wt.POINT(0, 0)
    u32.ClientToScreen(hwnd, ctypes.byref(原点))
    print(f"客户区原点 {原点.x},{原点.y}  窗口矩形 {rc.left},{rc.top}  "
          f"非客户区偏移 {原点.x - rc.left}x{原点.y - rc.top}")
    u32.SetCursorPos(原点.x + 200, 原点.y + 40)
    time.sleep(0.3)
    u32.mouse_event(MOUSEEVENTF_LEFTDOWN, 0, 0, 0, 0)
    time.sleep(0.08)
    u32.mouse_event(MOUSEEVENTF_LEFTUP, 0, 0, 0, 0)
    time.sleep(0.8)

    # 基准
    u32.SetCursorPos(rc.right + 300, rc.bottom + 300)
    time.sleep(1.0)
    前 = 抓(rc)
    Image.fromarray(前.astype(np.uint8)).save(OUT / f"点击前_{tag}.png")

    # 客户区原点 + 偏移 = 屏幕坐标（不再靠窗口矩形猜标题栏高度）
    x, y = 原点.x + rx, 原点.y + ry
    u32.SetCursorPos(x, y)
    time.sleep(0.5)
    u32.mouse_event(MOUSEEVENTF_LEFTDOWN, 0, 0, 0, 0)
    time.sleep(0.08)
    u32.mouse_event(MOUSEEVENTF_LEFTUP, 0, 0, 0, 0)
    time.sleep(1.2)
    后 = 抓(rc)
    Image.fromarray(后.astype(np.uint8)).save(OUT / f"点击后_{tag}.png")

    d = np.abs(后 - 前).max(axis=2)
    m = d > 20
    if m.sum():
        ys, xs = np.where(m)
        print(f"窗口 {W}x{H}  点击@窗口内({rx},{ry})  屏幕({x},{y})")
        print(f"差异像素 {int(m.sum())}  bbox x[{xs.min()}..{xs.max()}] y[{ys.min()}..{ys.max()}]")
    else:
        print(f"窗口 {W}x{H}  点击@({rx},{ry})  **没有任何变化**")
    subprocess.run(["taskkill", "/F", "/IM", "zanting-miao.exe"], capture_output=True)


if __name__ == "__main__":
    main()
