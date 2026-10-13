# -*- coding: utf-8 -*-
"""
合并链「双源同一状态机」验证。

目的：证明「单解码双输出（合并链）」的 p1 数据流，喂进与 `decode::scan_small`
逐行等价的 python 仿真器后，产出的**帧差序列**与产品单链完全一致。

方法：
  · 源 A（产品单链）：  -vf "scale=400:225:flags=area,format=gray"        帧=90000B
  · 源 B（合并链）：    -vf "split…vstack"                                帧=150000B，拆前 90000B
  · 两个源分别流式喂同一状态机（skip=2 / 状态窗口判据 / 子步长=1 / 阈值=0.05）
  · 逐帧比对两个帧差数组（f32 位级）与「已分析掩码」

Rust 侧逐行对照（src/engine/decode.rs `scan_small`，2026-10-13 回退后版本）：
  · 差: f32 = u32 整数累加 / 90000f32   （整数→f32 IEEE 舍入、f32 除法）
  · 未知帧差 = 255.0；非采样帧 push 255
  · 时钟：i==0 → 采样；否则 跳过剩余>0 → 跳过-1、待补.push；否则 跳过剩余=skip、采样
  · 采样帧：d = 0.0（首帧）或 MAD(帧, 基准)；基准 = 本帧
  · 本状态 = d < 0.05；中间 = 待补（取走）
  · 要查 = 上一状态 is None 或 上一状态 != 本状态
  · 要查 → 中间帧逐帧（子步长1）：差[j] = MAD(环[j], 环[j-1])（两者都在环里才写）
  · 不查 → 中间帧：差[j] = 上一差（上一采样帧的 d）
  · 基准差 = d（每采样帧末）
"""
import os as _os
from pathlib import Path as _Path
_os.chdir(_Path(__file__).resolve().parents[2])  # 切到项目根（测试集/ 所在处）
import subprocess
import sys
import numpy as np

FF = r"D:/work/MeowZanting/cat-ffmpeg/ffmpeg.exe"
V = "测试集/通用-1.mp4"
PX1 = 400 * 225
VFM = ("split[a][b];[a]scale=400:225:flags=area,format=gray[a1];"
       "[b]crop=360:150:1560:0,format=gray[b1];[b1]pad=400:150:0:0[b2];[a1][b2]vstack")


def 帧差(a, b):
    """整数累加 / 90000 —— 与 Rust `帧差()` 完全同序。"""
    s = int(np.abs(a.astype(np.int32) - b.astype(np.int32)).sum())
    return np.float32(s) / np.float32(PX1)


def 仿真(滤镜, 帧字节, 取p1, 标签):
    args = [FF, "-hide_banner", "-loglevel", "error", "-nostdin", "-skip_loop_filter",
            "all", "-threads", "32", "-i", V, "-vf", 滤镜,
            "-f", "rawvideo", "-pix_fmt", "gray", "-"]
    p = subprocess.Popen(args, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL)
    流 = p.stdout

    skip = 2
    冻结阈值 = np.float32(0.05)
    环容 = skip + 2
    环 = []
    基准 = None
    上一状态 = None
    基准差 = np.float32(0.0)
    差 = []
    掩码 = []
    待补 = []
    跳过剩余 = 0
    i = 0
    读帧 = 0
    while True:
        d = 流.read(帧字节)
        if d is None or len(d) < 帧字节:
            break
        buf = 取p1(d)
        读帧 += 1
        环.append((i, buf))
        if len(环) > 环容:
            环.pop(0)

        # ── 跳帧器::喂 ──
        if i == 0:
            采样 = True
        elif 跳过剩余 > 0:
            跳过剩余 -= 1
            待补.append(i)
            采样 = False
        else:
            跳过剩余 = skip
            采样 = True

        if 采样:
            cur = np.float32(0.0) if 基准 is None else 帧差(buf, 基准[1])
            差.append(cur)          # ★ 先 push 本帧（与 Rust 同序）
            掩码.append(True)
            基准 = (i, buf)
            本状态 = bool(cur < 冻结阈值)
            中间 = 待补
            待补 = []
            上一差 = 基准差
            要查 = (上一状态 is None) or (上一状态 != 本状态)
            上一状态 = 本状态
            if 要查:
                for j in 中间:
                    a = next((q for k, q in 环 if k == j), None)
                    b = next((q for k, q in 环 if k == j - 1), None)
                    if a is not None and b is not None:
                        差[j] = 帧差(a, b)
                        掩码[j] = True
            else:
                for j in 中间:
                    差[j] = 上一差
            基准差 = cur
        else:
            差.append(np.float32(255.0))
            掩码.append(False)

        i += 1
        if i % 5000 == 0:
            print(f"  [{标签}] {i} 帧…", file=sys.stderr)

    p.wait()
    print(f"[{标签}] 完成：{读帧} 帧", file=sys.stderr)
    return np.array(差, dtype=np.float32), np.array(掩码, dtype=bool)


def 主():
    print("=== 源 A：产品单链（scale=400:225:area） ===", file=sys.stderr)
    甲_差, 甲_掩码 = 仿真("scale=400:225:flags=area,format=gray", PX1,
                        lambda d: np.frombuffer(d, np.uint8), "单链")
    print("=== 源 B：合并链（split…vstack，拆前 90000B） ===", file=sys.stderr)
    乙_差, 乙_掩码 = 仿真(VFM, PX1 + 54000 + 6000,
                      lambda d: np.frombuffer(d, np.uint8)[:PX1], "合并链")

    n = min(len(甲_差), len(乙_差))
    print(f"\n=== 比对（帧数 单链={len(甲_差)} 合并={len(乙_差)}，比 {n} 帧） ===")
    同 = 甲_差[:n] == 乙_差[:n]
    掩码同 = 甲_掩码[:n] == 乙_掩码[:n]
    不一致 = np.nonzero(~同)[0]
    掩码不一致 = np.nonzero(~掩码同)[0]
    print(f"帧差逐位相同: {同.sum()}/{n}")
    print(f"掩码相同:     {掩码同.sum()}/{n}")
    if len(不一致):
        print(f"帧差不一致 {len(不一致)} 帧，前 20 个：")
        for k in 不一致[:20]:
            print(f"  帧{k}: 单链={甲_差[k]!r} 合并={乙_差[k]!r}")
    if len(掩码不一致):
        print(f"掩码不一致 {len(掩码不一致)} 帧，前 20 个：{掩码不一致[:20]}")
    if len(不一致) == 0 and len(掩码不一致) == 0:
        print("★★★ 双源帧差序列逐位完全一致（f32 位级）★★★")


if __name__ == "__main__":
    主()
