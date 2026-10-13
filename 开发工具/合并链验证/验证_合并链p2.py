# -*- coding: utf-8 -*-
"""合并链 p2（HUD 区 360×150）全片逐字节一致性验证。

产品 p2 链：crop=360:150:1560:0,format=gray（54000B/帧）
合并链 p2：vstack 下半区 150 行 × 前 360 列
"""
import os as _os
from pathlib import Path as _Path
_os.chdir(_Path(__file__).resolve().parents[2])  # 切到项目根（测试集/ 所在处）
import subprocess
import numpy as np

FF = r"D:/work/MeowZanting/cat-ffmpeg/ffmpeg.exe"
V = "测试集/通用-1.mp4"
P2 = 360 * 150
VFM = ("split[a][b];[a]scale=400:225:flags=area,format=gray[a1];"
       "[b]crop=360:150:1560:0,format=gray[b1];[b1]pad=400:150:0:0[b2];[a1][b2]vstack")


def 流(滤镜, 帧字节):
    args = [FF, "-hide_banner", "-loglevel", "error", "-nostdin", "-skip_loop_filter",
            "all", "-threads", "32", "-i", V, "-vf", 滤镜,
            "-f", "rawvideo", "-pix_fmt", "gray", "-"]
    return subprocess.Popen(args, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL)


pa = 流("crop=360:150:1560:0,format=gray", P2)
pb = 流(VFM, 150000)
n = 0
bad = 0
首错 = None
while True:
    a = pa.stdout.read(P2)
    b = pb.stdout.read(150000)
    if not a or len(a) < P2 or not b or len(b) < 150000:
        break
    aa = np.frombuffer(a, np.uint8).reshape(150, 360)
    bb = np.frombuffer(b, np.uint8).reshape(375, 400)[225:, :360]
    if not np.array_equal(aa, bb):
        bad += 1
        if 首错 is None:
            首错 = n
    n += 1
pa.wait()
pb.wait()
msg = f"p2 全片比对：{n} 帧，不一致 {bad} 帧"
if 首错 is not None:
    msg += f"，首错帧 {首错}"
else:
    msg += "，★★★ 全片逐字节一致（合并链拆出的 HUD 区 = 产品链）"
print(msg)
