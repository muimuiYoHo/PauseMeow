# -*- coding: utf-8 -*-
"""定位底部白线到底是谁画的：把候选颜色染成不同扎眼色，一次跑完对比。

染色方案（都在 theme.rs 的局部变量里，用环境变量开关）：
  无染色     —— 基线
  ZT_NOSEP=1        —— 关掉状态栏 Panel 的分隔线
"""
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
u32 = ctypes.WinDLL("user32", use_last_error=True)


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


def 跑(标签, env_extra):
    subprocess.run(["taskkill", "/F", "/IM", "zanting-miao.exe"], capture_output=True)
    time.sleep(0.6)
    env = dict(os.environ, ZT_NOSELFTEST="1", ZT_WIN="900x640", **env_extra)
    subprocess.Popen([str(EXE)], env=env)
    hwnd = 找窗口(); time.sleep(3.5)
    u32.SetForegroundWindow(hwnd); time.sleep(0.4)
    rc = wt.RECT(); u32.GetWindowRect(hwnd, ctypes.byref(rc))
    W, H = rc.right - rc.left, rc.bottom - rc.top
    u32.MoveWindow(hwnd, 0, 0, W, H, True); time.sleep(0.7)
    img = ImageGrab.grab(bbox=(0, 0, W, H)).convert("RGB")
    px = img.load()
    print(f"\n=== {标签} ===")
    # 找最后 40 行里的异常亮/彩色行
    for y in range(H - 40, H):
        r, g, b = px[300, y]
        if max(r, g, b) > 90:
            print(f"  y={y:4d} RGB=({r},{g},{b})")


跑("基线", {})
跑("洋红缝色", {"ZT_NOSEP_COLOR": "1"})
跑("关状态栏分隔线", {"ZT_NOSEP": "1"})
subprocess.run(["taskkill", "/F", "/IM", "zanting-miao.exe"], capture_output=True)
