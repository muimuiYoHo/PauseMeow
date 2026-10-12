# -*- coding: utf-8 -*-
"""稳定抓「暂停喵」窗口并按坐标扫描底部。不做 MoveWindow（超屏会失败），
直接 GetWindowRect 后按屏幕坐标截图，扫描时把窗口原点减掉。"""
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
    time.sleep(4.0)
    u32.SetForegroundWindow(hwnd)
    time.sleep(1.0)

    rc = wt.RECT(); u32.GetWindowRect(hwnd, ctypes.byref(rc))
    W, H = rc.right - rc.left, rc.bottom - rc.top
    cr = wt.RECT(); u32.GetClientRect(hwnd, ctypes.byref(cr))
    pt = wt.POINT(0, 0); u32.ClientToScreen(hwnd, ctypes.byref(pt))
    ctop, cbot = pt.y, pt.y + (cr.bottom - cr.top)

    img = ImageGrab.grab(bbox=(rc.left, rc.top, rc.right, rc.bottom)).convert("RGB")
    tag = "_".join(f"{k}{v}" for k, v in env_extra.items()) or "默认"
    p = OUT / f"底扫_{tag}.png"; img.save(p)
    px = img.load()

    def 局部(y):
        return y - rc.top

    print(f"\n窗口 {W}x{H} @({rc.left},{rc.top})  客户区 {ctop}..{cbot}")
    print(f"截图 {p}")
    print("窗口客户区底部 16 行（窗口内坐标 / 屏幕坐标 / RGB @x=W/2）：")
    x = W // 2
    for ys in range(cbot - 16, cbot + 3):
        ly = 局部(ys)
        if 0 <= ly < H:
            print(f"  屏 y={ys:4d}  窗内 y={ly:4d}  {px[x, ly]}")

    # 找横贯线：某一行里 >90% 的像素都 >120
    print("横贯亮线候选（该行 >80% 像素 max>120）：")
    for ly in range(max(0, H - 40), H):
        亮 = sum(1 for xx in range(0, W, 4) if max(px[xx, ly]) > 120)
        总 = len(range(0, W, 4))
        if 亮 / 总 > 0.8:
            print(f"  窗内 y={ly:4d}  亮度占 {亮}/{总}  样本色 {px[x, ly]}")

    subprocess.run(["taskkill", "/F", "/IM", "zanting-miao.exe"], capture_output=True)


if __name__ == "__main__":
    main()
