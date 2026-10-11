# -*- coding: utf-8 -*-
"""跑一条命令，同时采样全机 CPU 占用 —— 回答"到底压榨出多少性能了"。

用法：cpu_watch.py <标签> -- <命令...>
输出：墙上时间 / CPU 平均占用 / 峰值 / p50 / p90

原理：GetSystemTimes 拿 idle/kernel/user 三段计数，采样期间算差值。
      idle 不涨就是"有核在干活" → 占用率 = 1 − Δidle/Δtotal。
"""
import ctypes
import subprocess
import sys
import time


class FILETIME(ctypes.Structure):
    _fields_ = [("dwLowDateTime", ctypes.c_uint32),
                ("dwHighDateTime", ctypes.c_uint32)]

    def v(self):
        return (self.dwHighDateTime << 32) | self.dwLowDateTime


def 取时刻():
    i, k, u = FILETIME(), FILETIME(), FILETIME()
    ctypes.windll.kernel32.GetSystemTimes(ctypes.byref(i), ctypes.byref(k), ctypes.byref(u))
    return i.v(), k.v(), u.v()


def main():
    if "--" not in sys.argv:
        print("用法：cpu_watch.py <标签> -- <命令...>")
        return
    分 = sys.argv.index("--")
    标签 = sys.argv[1]
    命令 = sys.argv[分 + 1:]

    采样 = []
    上次 = 取时刻()
    t0 = time.perf_counter()
    p = subprocess.Popen(命令, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    while p.poll() is None:
        time.sleep(0.25)
        现在 = 取时刻()
        总 = (现在[0] - 上次[0]) + (现在[1] - 上次[1]) + (现在[2] - 上次[2])
        if 总 > 0:
            采样.append(100.0 * (1.0 - (现在[0] - 上次[0]) / 总))
        上次 = 现在
    墙 = time.perf_counter() - t0

    if not 采样:
        print("没采到样本")
        return
    s = sorted(采样)
    print(f"[{标签}]  墙钟 {墙:.1f}s   样本 {len(采样)}")
    print(f"  CPU 占用 平均 {sum(采样)/len(采样):.1f}%  峰值 {max(采样):.1f}%")
    print(f"  p50 {s[len(s)//2]:.1f}%  p90 {s[int(len(s)*0.9)]:.1f}%")
    print(f"  ≥90% 的时间占比 {sum(1 for x in 采样 if x >= 90)/len(采样)*100:.0f}%")


if __name__ == "__main__":
    main()
