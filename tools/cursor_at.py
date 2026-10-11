# -*- coding: utf-8 -*-
"""把鼠标停到窗口客户区某个点上，报告当前光标形状。

用法：cursor_at.py <客户区x> <客户区y> [ENV=V ...]
用途：验证「数字参数行不再改变鼠标样式」
      （egui 的 ResizeHorizontal 在 Windows 上是 IDC_SIZEWE = 32646）。

原理：GetCursorInfo 拿到当前 hCursor，跟 LoadCursorW(NULL, IDC_*) 逐个比对。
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

try:
    ctypes.WinDLL("shcore").SetProcessDpiAwareness(1)
except Exception:
    ctypes.windll.user32.SetProcessDPIAware()

EXE = (os.environ.get("ZT_SHOT_EXE")
       or str(_ROOT / "target" / "release" / "zanting-miao.exe"))
u32 = ctypes.WinDLL("user32", use_last_error=True)
SW_RESTORE = 9
HWND_TOPMOST, SWP_SHOWWINDOW = -1, 0x0040

# 标准光标 ID → 可读名（IDC_*）
名 = {
    32512: "ARROW(默认箭头)",
    32513: "IBEAM(文本竖线)",
    32514: "WAIT(等待)",
    32642: "SIZENWSE",
    32643: "SIZENESW",
    32645: "SIZENS(上下调整)",
    32646: "SIZEWE(左右调整) ← 数字行以前会设成这个",
    32649: "HAND(手型)",
}
句柄 = {i: u32.LoadCursorW(None, wt.LPCWSTR(i)) for i in 名}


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
    raise RuntimeError("找不到暂停喵窗口")


WM_SETCURSOR = 0x0020


def 当前光标(屏幕x, 屏幕y):
    """问窗口"这个位置该显示什么光标"。

    ⚠️ 不用 GetCursorInfo：它要求**调用进程是前台进程**，
    而此时前台是应用本身（我们把窗口置顶抢了前台），所以必然失败。
    改用 WM_SETCURSOR —— 返回值就是窗口过程刚设的光标句柄，
    语义正是"egui 认为这里该显示什么"。
    """
    h = u32.WindowFromPoint(wt.POINT(屏幕x, 屏幕y))
    if not h:
        return "WindowFromPoint 没命中窗口"
    # 取该窗口的客户区坐标（截图工具的坑：窗口矩形 ≠ 客户区）
    p = wt.POINT(0, 0)
    u32.ClientToScreen(h, ctypes.byref(p))
    lparam = ((屏幕y - p.y) << 16) | ((屏幕x - p.x) & 0xFFFF)
    cur = u32.SendMessageW(h, WM_SETCURSOR, h, lparam)
    if not cur:
        return "窗口过程没改光标（保持默认）"
    for i, hh in 句柄.items():
        if cur == hh:
            return 名[i]
    return f"其它句柄 0x{int(cur):X}"


def main():
    x, y = int(sys.argv[1]), int(sys.argv[2])
    env_extra = {}
    for a in sys.argv[3:]:
        k, _, v = a.partition("=")
        env_extra[k] = v

    subprocess.run(["taskkill", "/F", "/IM", "zanting-miao.exe"], capture_output=True)
    time.sleep(0.8)
    subprocess.Popen([EXE], env=dict(os.environ, ZT_NOSELFTEST="1", **env_extra))
    hwnd = 找窗口()
    time.sleep(4.5)
    u32.ShowWindow(hwnd, SW_RESTORE)
    u32.SetWindowPos(hwnd, HWND_TOPMOST, 40, 40, 0, 0, SWP_SHOWWINDOW | 0x0001 | 0x0002)
    u32.SetForegroundWindow(hwnd)
    u32.BringWindowToTop(hwnd)
    time.sleep(1.0)

    # 客户区坐标 → 屏幕坐标（别用 GetWindowRect，含标题栏差 11×45 物理像素）
    原点 = wt.POINT(x, y)
    u32.ClientToScreen(hwnd, ctypes.byref(原点))
    u32.SetCursorPos(原点.x, 原点.y)
    time.sleep(1.4)
    print(f"客户区({x},{y}) → 屏幕({原点.x},{原点.y})")
    print(f"该位置光标 = {当前光标(原点.x, 原点.y)}")

    subprocess.run(["taskkill", "/F", "/IM", "zanting-miao.exe"], capture_output=True)


if __name__ == "__main__":
    main()
