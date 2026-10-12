# -*- coding: utf-8 -*-
"""菜单 / 关于浮窗自检：点开每个菜单抓图，用来看「弹层宽度」和「焦点框压没压住菜单」。

用法：
    py -3.12 tools/菜单自检.py [标签]

只截**窗口左上角 1000×620**：菜单 bug 全在那一块，整屏 2560×1600 缩到 1280 宽后
细节全糊了，看不出"这条线到底压在谁上面"。

⚠️ `SetForegroundWindow` 在"调用进程不是前台"时会静默失败（截到的是浏览器），
   所以先 `SetWindowPos(HWND_TOP)`。
"""
import ctypes
import ctypes.wintypes as wt
import os
import subprocess
import sys
import time
from pathlib import Path

_ROOT = Path(__file__).resolve().parent.parent
EXE = Path(os.environ.get("ZT_SHOT_EXE") or str(_ROOT / "target" / "release" / "zanting-miao.exe"))
OUT = _ROOT / "probe_out"

u32 = ctypes.WinDLL("user32", use_last_error=True)
u32.FindWindowW.restype = wt.HWND
u32.GetWindowRect.argtypes = [wt.HWND, ctypes.POINTER(wt.RECT)]
u32.ClientToScreen.argtypes = [wt.HWND, ctypes.POINTER(wt.POINT)]
u32.GetClientRect.argtypes = [wt.HWND, ctypes.POINTER(wt.RECT)]
u32.MoveWindow.argtypes = [wt.HWND, ctypes.c_int, ctypes.c_int,
                           ctypes.c_int, ctypes.c_int, wt.BOOL]
u32.SetWindowPos.argtypes = [wt.HWND, wt.HWND, ctypes.c_int, ctypes.c_int,
                             ctypes.c_int, ctypes.c_int, wt.UINT]
u32.ShowWindow.argtypes = [wt.HWND, ctypes.c_int]
u32.SetCursorPos.argtypes = [ctypes.c_int, ctypes.c_int]
u32.mouse_event.argtypes = [wt.DWORD, wt.DWORD, wt.DWORD, wt.DWORD, ctypes.c_void_p]
u32.keybd_event.argtypes = [wt.BYTE, wt.BYTE, wt.DWORD, ctypes.c_void_p]
LDOWN, LUP, KEYUP, VK_ESC = 0x0002, 0x0004, 0x0002, 0x1B

try:
    ctypes.WinDLL("shcore").SetProcessDpiAwareness(1)
except Exception:
    ctypes.windll.user32.SetProcessDPIAware()

from PIL import ImageGrab


def 找窗口(片段="暂停喵", 超时=30):
    t0 = time.time()
    while time.time() - t0 < 超时:
        hits = []

        @ctypes.WINFUNCTYPE(wt.BOOL, wt.HWND, wt.LPARAM)
        def 回调(h, _):
            n = u32.GetWindowTextLengthW(h)
            if n:
                buf = ctypes.create_unicode_buffer(n + 1)
                u32.GetWindowTextW(h, buf, n + 1)
                if 片段 in buf.value or "zanting" in buf.value.lower():
                    hits.append((h, buf.value))
            return True

        u32.EnumWindows(回调, 0)
        if hits:
            return hits[0]
        time.sleep(0.3)
    raise RuntimeError("找不到窗口")


def 点(x, y, 停=1.0):
    u32.SetCursorPos(x, y)
    time.sleep(0.35)
    u32.mouse_event(LDOWN, 0, 0, 0, None)
    time.sleep(0.09)
    u32.mouse_event(LUP, 0, 0, 0, None)
    time.sleep(停)


def 按Esc():
    u32.keybd_event(VK_ESC, 0, 0, None)
    time.sleep(0.06)
    u32.keybd_event(VK_ESC, 0, KEYUP, None)
    time.sleep(0.7)


def 拖(起, 止, 步=14, 停=0.05):
    u32.SetCursorPos(起[0], 起[1])
    time.sleep(0.35)
    u32.mouse_event(LDOWN, 0, 0, 0, None)
    time.sleep(0.25)
    for i in range(1, 步 + 1):
        u32.SetCursorPos(起[0] + (止[0] - 起[0]) * i // 步,
                         起[1] + (止[1] - 起[1]) * i // 步)
        time.sleep(停)
    time.sleep(0.45)
    u32.mouse_event(LUP, 0, 0, 0, None)
    time.sleep(0.9)


def 焦点列(图):
    """焦点框（#00A1D6）的**竖线在哪些 x 列**上 —— 用来判断焦点跑到哪个面板去了。

    比肉眼看图靠谱：边框被浮窗挡住时是断的，但列位置不变。
    """
    import numpy as np
    a = np.asarray(图.convert("RGB")).astype(int)
    # ⚠️ 别锁死 #00A1D6 三个通道各自 ±24：2pt 的线经抗锯齿后端点像素会偏不少。
    #    改用**色彩特征**（蓝比红高一大截、绿蓝都高），稳得多。
    b, g, r = a[:, :, 2], a[:, :, 1], a[:, :, 0]
    m = (b >= 150) & (g >= 120) & (r <= 110) & (b - r >= 60)
    每列 = m.sum(axis=0)
    列 = [int(x) for x in np.where(每列 >= 40)[0]]
    # 合并相邻列（线有 3px 宽）
    组 = []
    for x in 列:
        if 组 and x - 组[-1][-1] <= 2:
            组[-1].append(x)
        else:
            组.append([x])
    return [g[0] for g in 组]


def 抓(名, 框=(0, 0, 1000, 620)):
    OUT.mkdir(parents=True, exist_ok=True)
    img = ImageGrab.grab()
    img.crop(框).save(OUT / f"菜单_{名}.png")
    return img          # ⚠️ 返回的是**整屏**：焦点列要扫整屏（框可能在最右缘）


# 「关于」三个窗默认摆在对角（170,110 / 390,230 / 610,350 pt），150% DPI 下
# 物理大致覆盖 x∈[250,1450] y∈[150,950]，取个能框住三个窗的裁剪框
三框 = (230, 130, 1500, 980)


def main():
    标 = sys.argv[1] if len(sys.argv) > 1 else "默认"
    subprocess.run(["taskkill", "/F", "/IM", "zanting-miao.exe"], capture_output=True)
    time.sleep(0.6)
    env = dict(os.environ, ZT_NOSELFTEST="1", ZT_WIN="1440x920")
    subprocess.Popen([str(EXE)], env=env)
    hwnd, 标题 = 找窗口()
    rc = wt.RECT()
    u32.GetWindowRect(hwnd, ctypes.byref(rc))
    宽, 高 = rc.right - rc.left, rc.bottom - rc.top
    # ⚠️ **必须 HWND_TOPMOST(-1)，不能 HWND_TOP(0)**：这台机器上浏览器（Edge）
    #    常年占着前台，`SetForegroundWindow` 会被 Windows 的前台锁挡掉，
    #    `HWND_TOP` 又只排"非置顶组"的第一 —— 结果抓屏抓到的是浏览器。
    #    TOPMOST 压过一切；脚本最后会把进程杀掉，不会留下置顶窗口。
    TOPMOST = wt.HWND(-1)
    u32.ShowWindow(hwnd, 9)
    u32.SetWindowPos(hwnd, TOPMOST, 0, 0, 宽, 高, 0x0040)
    u32.MoveWindow(hwnd, 0, 0, 宽, 高, True)
    time.sleep(0.8)
    u32.SetForegroundWindow(hwnd)
    u32.SetWindowPos(hwnd, TOPMOST, 0, 0, 宽, 高, 0x0040)
    time.sleep(3.0)
    pt = wt.POINT(0, 0)
    u32.ClientToScreen(hwnd, ctypes.byref(pt))
    cx, cy = pt.x, pt.y
    # ⚠️ 比例**别猜 1.5**：用「客户区物理宽 ÷ 逻辑宽」现算。
    #    eframe 的 `ZT_WIN=1440x920` 是**逻辑点**。
    cr = wt.RECT()
    u32.GetClientRect(hwnd, ctypes.byref(cr))
    比例 = (cr.right - cr.left) / 1440.0
    print(f"窗口 {标题}  客户区原点 ({cx},{cy})  客户区 {cr.right-cr.left}x{cr.bottom-cr.top}  比例 {比例:.3f}")

    # ⚠️ 这些坐标是**实测**出来的（150% DPI 下，菜单栏文字中心在客户区顶部往下约 20 px），
    #    别凭"看着差不多"估：第一版把 帮助 估成 cx+140，实际打到了 视图 上。
    乙 = cy + 20
    文件x = cx + 24
    帮助x = cx + 197
    首项dy = 33      # 弹层第一项相对菜单栏中心的偏移
    项距 = 34        # 相邻两项的间距

    def 开关于(i):
        点(帮助x, 乙)
        点(帮助x + 40, 乙 + 首项dy + 项距 * i, 1.4)

    print("① 点「文件」—— 看弹层宽度（曾经被撑成整屏宽）")
    点(文件x, 乙)
    抓(f"{标}_1文件菜单")
    按Esc()

    print("② 点右侧「操作」面板 —— 焦点框应该跑到最右边")
    点(cx + int((1440 - 150) * 比例), cy + 500, 1.2)
    f1 = 抓(f"{标}_2焦点_操作面板")       # 存的是左上角小图，但返回整屏
    列2 = 焦点列(f1)
    print(f"   焦点框竖线 x = {列2}（期望在最右缘 ≈ {cx + cr.right - cr.left - 10} 附近）")

    print("③ 点「帮助」—— 三项各开一个独立窗")
    点(帮助x, 乙)
    抓(f"{标}_3帮助菜单")
    按Esc()

    print("④ ★ 焦点穿透：开「关于本喵」（它盖住左侧参数面板），再点窗内")
    开关于(0)
    点(cx + 380, cy + 500, 1.2)          # 点浮窗内部
    f2 = 抓(f"{标}_4焦点_点浮窗后")
    列4 = 焦点列(f2)
    print(f"   焦点框竖线 x = {列4}")
    if 列2 and 列4:
        抢走 = any(x < cx + int(400 * 比例) for x in 列4)
        print(f"   → {'✗ 穿透了！焦点跑回左侧面板' if 抢走 else '✓ 没被穿透（焦点仍在右侧）'}")

    print("⑤ 依次再开另外两个窗（三个独立窗并存）")
    for i in (1, 2):
        开关于(i)
    抓(f"{标}_5关于三窗", 三框)

    print("⑥ 拖第 2 个窗（关于字体）的标题栏 (+320, +220) —— 子窗口必须能拖")
    起x = cx + int(390 * 比例) + 200
    起y = cy + int(230 * 比例) + 15
    print(f"   起点 ({起x},{起y})")
    拖((起x, 起y), (起x + 320, 起y + 220))
    抓(f"{标}_6拖过之后", 三框)

    subprocess.run(["taskkill", "/F", "/IM", "zanting-miao.exe"], capture_output=True)
    print("完成")
    return 0


if __name__ == "__main__":
    sys.exit(main())
