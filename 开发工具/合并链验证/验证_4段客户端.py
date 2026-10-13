# -*- coding: utf-8 -*-
"""4 段并行（合并链）客户端读取模拟：4 进程 × 8T + 4 读线程。

给出「含客户端定长读」的端到端吞吐——方案 β 的骨架预演。
"""
import os as _os
from pathlib import Path as _Path
_os.chdir(_Path(__file__).resolve().parents[2])  # 切到项目根（测试集/ 所在处）
import subprocess
import threading
import time

FF = r"D:/work/MeowZanting/cat-ffmpeg/ffmpeg.exe"
V = "测试集/通用-1.mp4"
VFM = ("split[a][b];[a]scale=400:225:flags=area,format=gray[a1];"
       "[b]crop=360:150:1560:0,format=gray[b1];[b1]pad=400:150:0:0[b2];[a1][b2]vstack")
C = ["-hide_banner", "-loglevel", "error", "-nostdin", "-skip_loop_filter", "all", "-threads", "8"]

段们 = [
    (None, 7108),
    (236.933333, 7108),
    (473.866667, 7108),
    (710.8, 7108),
]


def 起(seg):
    ss, fr = seg
    args = [FF] + C
    if ss is not None:
        args += ["-ss", f"{ss:.6f}"]
    args += ["-i", V, "-frames:v", str(fr), "-vf", VFM,
             "-f", "rawvideo", "-pix_fmt", "gray", "-"]
    return subprocess.Popen(args, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL)


总 = []


def 读(p, idx):
    n = 0
    while True:
        d = p.stdout.read(150000)
        if not d or len(d) < 150000:
            break
        n += len(d)
    总.append((idx, n))


t0 = time.time()
进程 = [起(s) for s in 段们]
线程 = [threading.Thread(target=读, args=(p, i)) for i, p in enumerate(进程)]
for t in 线程:
    t.start()
for t in 线程:
    t.join()
for p in 进程:
    p.wait()
dt = time.time() - t0
字节 = sum(n for _, n in 总)
帧 = 字节 // 150000
print(f"总字节 {字节}（= {帧} 帧，预期 28432）")
print(f"耗时 {dt:.2f}s · 吞吐 {帧/dt:.0f} fps")
for i, n in sorted(总):
    print(f"  段{i+1}: {n//150000} 帧")
