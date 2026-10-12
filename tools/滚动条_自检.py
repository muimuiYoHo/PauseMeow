# -*- coding: utf-8 -*-
"""时间轴水平滚动条 + 滚轮手势自检。

用法：
    滚动条_自检.py [标签]

环境变量：
    ZT_SHOT_EXE   要抓的 exe（默认 target/release/zanting-miao.exe）
    ZT_SHOT_VID   启动时 --open 的素材（默认仓库根「_滚动条素材.mp4」小样本）
    ZT_SHOT_WAIT  等分析完成的秒数（默认 25）

## 怎么找画布（不靠硬编码坐标）
① **刻度尺**（`ruler_bg` #353535，22 *点* 高、横贯整条画布）——
   每行它的像素数远多于别处。它的**实测像素高 ÷ 22** 就是 DPI 比例：
   屏幕是 2560×1600、窗口只有 1440×920（150% 缩放），不去量这个比例，
   后面所有 y 坐标都会差 1.5 倍 —— 第一版就是这么误判"没画出来"的。
② 画布底边 = 尺带顶 + 185×比例；再用边框色 `grid` #4C4C4C 的长横线校一遍。

## 怎么找滚动条的柄
悬停画布底边那 10 点后，柄变**纯白**（`widgets.hovered.fg_stroke` = WHITE，
`interact_handle_opacity` = 1.0）—— 在条区那几行里找最长的一段白即是。

## 要验证的四件事
1. 光滚轮 = 时间轴前进/后退，**且松手后不会弹回去**（曾经每帧 `reveal` 把它拉回 0）
2. 拖柄 / 单击轨道 = 滚屏，不改播放头
3. Ctrl+滚轮 不吃掉、交给外层（不该引起时间轴平移）
"""
import ctypes
import ctypes.wintypes as wt
import os
import subprocess
import sys
import time
from pathlib import Path

_ROOT = Path(__file__).resolve().parent.parent
_仓库根 = _ROOT.parent

import numpy as np
from PIL import Image, ImageGrab

EXE = Path(os.environ.get("ZT_SHOT_EXE") or str(_ROOT / "target" / "release" / "zanting-miao.exe"))
VID = os.environ.get("ZT_SHOT_VID") or str(_仓库根 / "_滚动条素材.mp4")
等待 = float(os.environ.get("ZT_SHOT_WAIT") or 25)
OUT = _ROOT / "probe_out"

u32 = ctypes.WinDLL("user32", use_last_error=True)
u32.FindWindowW.restype = wt.HWND
u32.GetWindowRect.argtypes = [wt.HWND, ctypes.POINTER(wt.RECT)]
u32.SetForegroundWindow.argtypes = [wt.HWND]
u32.SetCursorPos.argtypes = [ctypes.c_int, ctypes.c_int]
u32.ClientToScreen.argtypes = [wt.HWND, ctypes.POINTER(wt.POINT)]
u32.MoveWindow.argtypes = [wt.HWND, ctypes.c_int, ctypes.c_int,
                           ctypes.c_int, ctypes.c_int, wt.BOOL]
u32.SetWindowPos.argtypes = [wt.HWND, wt.HWND, ctypes.c_int, ctypes.c_int,
                             ctypes.c_int, ctypes.c_int, wt.UINT]
u32.ShowWindow.argtypes = [wt.HWND, ctypes.c_int]
u32.mouse_event.argtypes = [wt.DWORD, wt.DWORD, wt.DWORD, wt.DWORD, ctypes.c_void_p]
u32.keybd_event.argtypes = [wt.BYTE, wt.BYTE, wt.DWORD, ctypes.c_void_p]
LDOWN, LUP, WHEEL = 0x0002, 0x0004, 0x0800
VK_CONTROL, KEYUP = 0x11, 0x0002
NOTCH = 120

try:
    ctypes.WinDLL("shcore").SetProcessDpiAwareness(1)
except Exception:
    ctypes.windll.user32.SetProcessDPIAware()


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


def 抓(名):
    img = ImageGrab.grab()
    OUT.mkdir(parents=True, exist_ok=True)
    img.save(OUT / f"滚动条_{名}.png")
    return img


def 掩码(图, 色, 容差=3):
    a = 图.astype(np.int16)
    return (np.abs(a[:, :, 0] - 色[0]) <= 容差) & \
           (np.abs(a[:, :, 1] - 色[1]) <= 容差) & \
           (np.abs(a[:, :, 2] - 色[2]) <= 容差)


# ── 时间轴配色真源：src/timeline.rs::Palette（深色）──
标尺色 = (0x35, 0x35, 0x35)
边框色 = (0x4C, 0x4C, 0x4C)


def 找画布(图, 顶, 底):
    """→ (左, 上, 右, 下, 比例)"""
    m = 掩码(图, 标尺色, 2).copy()
    m[: 顶 + int((底 - 顶) * 0.5)] = False
    m[底:] = False
    每行 = m.sum(axis=1)
    行 = np.where(每行 >= 400)[0]
    if len(行) == 0:
        print(f"   （诊断：标尺色命中 {int(m.sum())} 像素，单行最多 {int(每行.max())}）")
        return None
    上 = int(行[0])
    左 = int(np.where(m[上])[0].min())
    右 = int(np.where(m[上])[0].max())

    高 = 0
    for y in range(上, 上 + 200):
        if 每行[y] < 400:
            break
        高 += 1
    比例 = (高 / 22.0) if 6 <= 高 <= 200 else 1.0

    下 = 上 + int(round(185 * 比例))
    b = 掩码(图, 边框色, 2)
    for y in range(上 + int(120 * 比例), min(下 + 20, b.shape[0])):
        if b[y, 左:右 + 1].sum() > (右 - 左) * 0.9:
            下 = y
            break
    return 左, 上, 右, 下, 比例


def 找柄(图, y0, y1, x0, x1):
    m = (图[:, :, 0] >= 228) & (图[:, :, 1] >= 228) & (图[:, :, 2] >= 228)
    m = m[y0:y1 + 1, x0:x1 + 1]
    每行 = m.sum(axis=1)
    if 每行.max() < 12:
        return None
    行 = int(每行.argmax())
    列 = np.where(m[行])[0]
    return int(列.min()) + x0, y0 + 行, int(列.max()) + x0, y0 + 行, int(每行.max())


def 掏(图):
    return np.asarray(图.convert("RGB")).astype(np.int16)


def 变化(甲, 乙, 区):
    y0, y1, x0, x1 = 区
    a = 甲[y0:y1, x0:x1]
    b = 乙[y0:y1, x0:x1]
    return float(np.abs(a - b).mean())


def 滚轮(n, 修饰=()):
    for k in 修饰:
        u32.keybd_event(k, 0, 0, None)
    time.sleep(0.15)
    for _ in range(n):
        u32.mouse_event(WHEEL, 0, 0, ctypes.c_ulong(-NOTCH).value, None)
        time.sleep(0.08)
    time.sleep(0.15)
    for k in reversed(修饰):
        u32.keybd_event(k, 0, KEYUP, None)
    time.sleep(0.9)


def 拖(起, 止, 步=14, 停=0.04):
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


def main():
    标 = sys.argv[1] if len(sys.argv) > 1 else "默认"
    subprocess.run(["taskkill", "/F", "/IM", "zanting-miao.exe"], capture_output=True)
    time.sleep(0.6)
    env = dict(os.environ, ZT_NOSELFTEST="1", ZT_WIN="1440x920")
    print(f"启动 {EXE.name} --open {Path(VID).name}，等 {等待:.0f} s…")
    subprocess.Popen([str(EXE), "--open", VID], env=env)
    hwnd, 标题 = 找窗口()
    rc = wt.RECT()
    u32.GetWindowRect(hwnd, ctypes.byref(rc))
    宽, 高 = rc.right - rc.left, rc.bottom - rc.top
    # `SetForegroundWindow` 在"调用进程不是前台"时会失败（实测抓到的整屏是浏览器），
    # 所以先用 SetWindowPos(HWND_TOP) 把窗口提到最前。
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
    time.sleep(0.4)
    pt = wt.POINT(0, 0)
    u32.ClientToScreen(hwnd, ctypes.byref(pt))
    cx, cy = pt.x, pt.y
    print(f"窗口 {标题}  客户区原点 ({cx},{cy})  窗口 0,0,{宽},{高}")
    time.sleep(等待)
    u32.SetForegroundWindow(hwnd)
    u32.SetCursorPos(cx + 700, cy + 40)
    time.sleep(1.0)

    图0 = 掏(抓(f"{标}_0静止"))
    画 = 找画布(图0, 0, 高)
    if not 画:
        print("✗ 找不到画布（刻度尺 #353535）")
        subprocess.run(["taskkill", "/F", "/IM", "zanting-miao.exe"], capture_output=True)
        return 1
    左, 上, 右, 下, 比例 = 画
    print(f"画布 x=[{左}, {右}] y=[{上}, {下}]  宽 {右-左+1} 高 {下-上+1}  DPI 比例 {比例:.2f}")
    中x, 中y = (左 + 右) // 2, (上 + 下) // 2
    区 = (上 + int(24 * 比例), 下 - int(18 * 比例), 左 + 4, 右 - 4)   # 比画布内容，排除条区
    条y1 = 下
    条y0 = 条y1 - int(round(12 * 比例))
    悬条y = 条y1 - int(round(6 * 比例))

    print("\n【1】光滚轮 = 时间轴前进/后退")
    u32.SetCursorPos(中x, 中y)
    time.sleep(1.0)
    甲 = 掏(抓(f"{标}_1悬停画布"))
    滚轮(5)
    乙 = 掏(抓(f"{标}_2滚轮后"))
    print(f"   滚轮后画布变化 {变化(甲, 乙, 区):.2f}（>1 = 真的滚了）")
    time.sleep(1.6)
    丙 = 掏(抓(f"{标}_3静置1.6秒"))
    print(f"   静置 1.6 s 后变化 {变化(乙, 丙, 区):.2f}（<1 = 没有复位）")

    print("\n【2】拖柄 / 单击轨道")
    u32.SetCursorPos(中x, 悬条y)
    time.sleep(1.2)
    丁 = 掏(抓(f"{标}_4悬停滚动条"))
    柄 = 找柄(丁, 条y0, 条y1, 左, 右)
    if not 柄:
        print("   ✗ 悬停条区后没看到白色柄")
    else:
        print(f"   柄 x=[{柄[0]}, {柄[2]}] 宽 {柄[2]-柄[0]+1}  y={柄[1]}")
        起 = ((柄[0] + 柄[2]) // 2, 悬条y)
        止 = (左 + int(30 * 比例), 悬条y)
        print(f"   拖柄 {起} → {止}")
        拖(起, 止)
        戊 = 掏(抓(f"{标}_5拖到最左"))
        柄5 = 找柄(戊, 条y0, 条y1, 左, 右)
        print(f"      柄现在 x={[柄5[0], 柄5[2]] if 柄5 else '没找到'}   画布变化 {变化(丁, 戊, 区):.2f}")
        点 = (右 - int(30 * 比例), 悬条y)
        print(f"   单击轨道 {点}")
        u32.SetCursorPos(*点)
        time.sleep(0.4)
        u32.mouse_event(LDOWN, 0, 0, 0, None)
        time.sleep(0.08)
        u32.mouse_event(LUP, 0, 0, 0, None)
        time.sleep(1.2)
        己 = 掏(抓(f"{标}_6单击轨道右端"))
        柄6 = 找柄(己, 条y0, 条y1, 左, 右)
        print(f"      柄现在 x={[柄6[0], 柄6[2]] if 柄6 else '没找到'}   画布变化 {变化(戊, 己, 区):.2f}")

    print("\n【3】Ctrl+滚轮 不该抢时间轴的横向视图")
    u32.SetCursorPos(中x, 中y)
    time.sleep(0.8)
    庚 = 掏(抓(f"{标}_7Ctrl滚轮前"))
    滚轮(5, (VK_CONTROL,))
    辛 = 掏(抓(f"{标}_8Ctrl滚轮后"))
    print(f"   画布变化 {变化(庚, 辛, 区):.2f}（接近 0 = 没抢走）")

    print("\n【4】Ctrl+滚轮 应让面板整体上下滚")
    画2 = 找画布(辛, 0, 高)
    print(f"   尺带 y：{上} → {画2[1] if 画2 else '找不到了（整条滚出可视区）'}")
    print("   （面板内容本来就没溢出时，这里不会变 —— 那是没地方可滚，不是失效。")
    print("     要看出效果：ZT_SIZE=120 跑一遍，把时间面板挤矮。）")

    subprocess.run(["taskkill", "/F", "/IM", "zanting-miao.exe"], capture_output=True)
    print("\n完成")
    return 0


if __name__ == "__main__":
    sys.exit(main())
