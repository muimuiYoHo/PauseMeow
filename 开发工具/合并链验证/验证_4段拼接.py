# -*- coding: utf-8 -*-
"""
β（多段合并链）机制离线验证：4 段独立解码 → 对齐 → 拼接 → 与单片比对。

## 段切分（S_k ≡ 1 mod 3：段起点 = 全局采样帧 ⇒ HUD 无跨段依赖）
    段1 [0,7108)  无 -ss，多解 6 帧尾窗
    段2 [7108,14215) 段3 [14215,21322) 段4 [21322,28432)
    段 2-4：-ss ≈ (S−15)/30（宽裕前缀），-frames:v = 15+段长+10

## 对齐（落点未知的处理）
- 锚 = 前段产出末帧（全局 S_k−1）的 p1 原始像素；
- 在「本段前 40 帧」里用**缩略图 MAD 最近邻**找位置（-ss 像素有 ±4 灰阶
  噪声，精确哈希不可用）；双重校验用前段倒数第 2 帧；
- S 位置 L = pos+1；段内时钟从管道第 d=(L−1)%3 帧起喂（相位自适应）。

## 产出
- 产出 = 差[L−d .. L−d+段长)；拼接 4 段 = 28432 帧，与单片逐位比对。
"""
import os as _os
from pathlib import Path as _Path
_os.chdir(_Path(__file__).resolve().parents[2])  # 切到项目根
import subprocess
import numpy as np

FF = r"D:/work/MeowZanting/cat-ffmpeg/ffmpeg.exe"
V = "测试集/通用-1.mp4"
VFM = ("split[a][b];[a]scale=400:225:flags=area,format=gray[a1];"
       "[b]crop=360:150:1560:0,format=gray[b1];[b1]pad=400:150:0:0[b2];[a1][b2]vstack")
PX1 = 400 * 225
合并帧 = 150000

S = [0, 7108, 14215, 21322]
段长 = [7108, 7107, 7107, 7110]
TOTAL = 28432
assert sum(段长) == TOTAL
assert all(s % 3 == 1 for s in S[1:]), [s % 3 for s in S[1:]]

尾窗 = 6
前缀 = 15
缓冲帧 = 40


def 起管道(段号):
    args = [FF, "-hide_banner", "-loglevel", "error", "-nostdin", "-skip_loop_filter", "all"]
    if 段号 == 0:
        帧数 = 段长[0] + 尾窗
        args += ["-threads", "32", "-i", V, "-frames:v", str(帧数)]
    else:
        帧数 = 前缀 + 段长[段号] + 尾窗 + 4
        t = (S[段号] - 前缀) / 30.0
        args += ["-threads", "8", "-ss", f"{t:.6f}", "-i", V, "-frames:v", str(帧数)]
    args += ["-vf", VFM, "-f", "rawvideo", "-pix_fmt", "gray", "-"]
    return subprocess.Popen(args, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL)


def 缩略(a):
    m = a.reshape(225, 400)[:220, :].reshape(22, 10, 40, 10).mean(axis=(1, 3))
    return m


def 帧差(a, b):
    s = int(np.abs(a.astype(np.int32) - b.astype(np.int32)).sum())
    return np.float32(s) / np.float32(PX1)


def 状态机(帧流, d, 收集=None):
    """Rust scan_small 同构时钟。帧流第 d 帧起喂；收集=时钟下标集合（存像素）。
    返回 (差数组 f32, 收集字典)。"""
    skip = 2
    冻结阈值 = np.float32(0.05)
    环容 = skip + 2
    环 = []
    基准 = None
    上一状态 = None
    基准差 = np.float32(0.0)
    差 = []
    待补 = []
    跳过剩余 = 0
    收集到 = {}
    it = iter(帧流)
    for _ in range(d):
        next(it, None)
    for buf in it:
        i = len(差)
        if 收集 and i in 收集:
            收集到[i] = buf
        环.append((i, buf))
        if len(环) > 环容:
            环.pop(0)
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
            差.append(cur)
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
            else:
                for j in 中间:
                    差[j] = 上一差
            基准差 = cur
        else:
            差.append(np.float32(255.0))
    return np.array(差, dtype=np.float32), 收集到


def 读帧流(管道, 预读=0):
    """返回 (缓冲list, 后续生成器)。预读=先读 N 帧进缓冲。"""
    流 = 管道.stdout
    缓冲 = []
    for _ in range(预读):
        d = 流.read(合并帧)
        if not d or len(d) < 合并帧:
            break
        缓冲.append(np.frombuffer(d, np.uint8)[:PX1])

    def 后续():
        while True:
            d = 流.read(合并帧)
            if not d or len(d) < 合并帧:
                break
            yield np.frombuffer(d, np.uint8)[:PX1]

    return 缓冲, 后续


def 找锚(锚像素, 缓冲):
    缩锚 = 缩略(锚像素)
    best = None
    for j, fr in enumerate(缓冲):
        v = float(np.abs(缩锚 - 缩略(fr)).mean())
        if best is None or v < best[1]:
            best = (j, v)
    return best


# ── 单片基准 ──
print("=== 单片（基准，32T，全片）===", flush=True)
单片参数 = [FF, "-hide_banner", "-loglevel", "error", "-nostdin", "-skip_loop_filter",
            "all", "-threads", "32", "-i", V, "-vf", VFM,
            "-f", "rawvideo", "-pix_fmt", "gray", "-"]
p = subprocess.Popen(单片参数, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL)
_, 后 = 读帧流(p, 0)
单片差, _ = 状态机(后(), 0)
p.wait()
print(f"单片：{len(单片差)} 帧", flush=True)

# ── 4 段 ──
段产出们 = []
锚1 = 锚2 = None  # 前段产出末帧 / 倒数第 2 帧 的像素
for k in range(4):
    p = 起管道(k)
    if k == 0:
        _, 后 = 读帧流(p, 0)
        差, 收 = 状态机(后(), 0, 收集={7106, 7107})
        产出 = 差[: 段长[0]]
        锚1, 锚2 = 收[7107], 收[7106]
        print(f"段1：产出 {len(产出)} 帧（无对齐）", flush=True)
    else:
        缓冲, 后 = 读帧流(p, 缓冲帧)

        pos, mad = 找锚(锚1, 缓冲)
        pos2, mad2 = 找锚(锚2, 缓冲)
        L = pos + 1
        d = (L - 1) % 3
        校验 = "✓" if pos2 == pos - 1 else f"✗(倒数2在{pos2})"
        print(
            f"段{k+1}：对齐 锚@管道{pos}（MAD {mad:.3f}，噪声下限≈0.12）"
            f"· 双重校验{校验}({mad2:.3f}) · L={L} d={d} → 产出起点=管道{L}",
            flush=True,
        )
        # 残帧截断：-ss 路径的 EOF 会多吐一个与末帧相同的重复残帧
        # （failed/seg 时代的已知现象）；按「预期可解帧数」截尾。
        预期 = min(前缀 + 段长[k] + 尾窗 + 4, TOTAL - (S[k] - L))

        def 全流(b=缓冲, g=后, 限=预期):
            n = 0
            for x in b:
                if n >= 限:
                    return
                n += 1
                yield x
            for x in g():
                if n >= 限:
                    return
                n += 1
                yield x

        末 = (L - d) + 段长[k] - 1
        差, 收 = 状态机(全流(), d, 收集={末, 末 - 1})
        产出 = 差[L - d : L - d + 段长[k]]
        锚1, 锚2 = 收[末], 收[末 - 1]
        print(f"  产出 {len(产出)} 帧（预期可解 {预期}）", flush=True)
    p.wait()
    段产出们.append(产出)

拼接 = np.concatenate(段产出们)
assert len(拼接) == TOTAL, len(拼接)
print(f"\n=== 比对（拼接 {len(拼接)} 帧 vs 单片 {len(单片差)} 帧）===")
同 = 拼接 == 单片差
不一致 = np.nonzero(~同)[0]
print(f"逐位相同: {int(同.sum())}/{TOTAL}")
if len(不一致):
    # 分类：噪声残差 vs 大差异（机制性问题）
    Δ = np.abs(拼接[不一致].astype(np.float64) - 单片差[不一致].astype(np.float64))
    大 = 不一致[Δ > 0.01]
    小 = 不一致[Δ <= 0.01]
    print(f"差异分类：噪声级（Δ≤0.01）{len(小)} 帧 · 大差异（Δ>0.01）{len(大)} 帧")
    print(f"噪声级最大 Δ = {Δ[Δ<=0.01].max() if len(小) else 0:.6f}")
    if len(大):
        print("大差异帧（前 20）:")
        for k in 大[:20]:
            print(f"  {k}: 单片={float(单片差[k])!r} 拼接={float(拼接[k])!r}")
        # 段边界分布
        边界 = [0, 7108, 14215, 21322, TOTAL]
        for i in range(4):
            数 = int(((大 >= 边界[i]) & (大 < 边界[i + 1])).sum())
            if 数:
                print(f"    段{i+1} 内大差异: {数} 帧")
    # 冻结判定口径（真正的验收线）
    冻结a = 单片差 < np.float32(0.05)
    冻结b = 拼接 < np.float32(0.05)
    翻转 = np.nonzero(冻结a != 冻结b)[0]
    print(f"\n冻结判定翻转（差<0.05）：{len(翻转)} 帧")
    for k in 翻转[:10]:
        print(f"  {k}: 单片={float(单片差[k]):.6f} 拼接={float(拼接[k]):.6f}")
    if len(翻转) == 0:
        print("★★★ 判定口径零翻转（0.0005 级残差对冻结判定无影响）★★★")
else:
    print("★★★ 4 段拼接与单片逐位完全一致（β 机制全通）★★★")
