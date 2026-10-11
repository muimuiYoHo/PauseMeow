# -*- coding: utf-8 -*-
"""A/B 诊断底部白线：对比 ZT_NOSEP=1（关状态栏分隔线）前后的底部竖扫。"""
import ctypes
import ctypes.wintypes as wt
import os
import subprocess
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


def 跑(标签, 额外env):
    subprocess.run(["taskkill", "/F", "/IM", "zanting-miao.exe"], capture_output=True)
    time.sleep(0.6)
    env = dict(os.environ, ZT_NOSELFTEST="1", ZT_WIN="900x640", **额外env)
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
    cbottom = pt.y + (cr.bottom - cr.top)
    img = ImageGrab.grab(bbox=(0, 0, W, H)).convert("RGB")
    p = OUT / f"AB_{标签}.png"; img.save(p)
    px = img.load()
    print(f"\n{标签}  客户区底={cbottom}")
    for y in range(max(0, cbottom - 34), min(H, cbottom + 2)):
        print(f"  y={y:4d} {px[300, y]}")
    return p


跑("开分隔线", {})
跑("关分隔线", {"ZT_NOSEP": "1"})
subprocess.run(["taskkill", "/F", "/IM", "zanting-miao.exe"], capture_output=True)
