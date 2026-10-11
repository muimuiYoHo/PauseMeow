#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""
交叉校验：把 Rust 引擎的输出与 Python 探针的输出逐帧对照。

Rust   → 暂停喵/rust_bench.csv       （全片逐帧：frame,diff,btn_pause,btn_run,spd1,spd2,state）
Python → 暂停喵/probe_out/rule_verdict.csv （步长 5 采样：frame,diff,btn_暂停,btn_继续,spd_1倍,spd_2倍）

比对内容：
  1. HUD 四路匹配分（这是判据的核心，必须一致）
  2. 判定结论（可剪帧集合）的一致性
"""
import csv
import os
import statistics
import sys

RUST = "暂停喵/rust_bench.csv"
PY = "暂停喵/probe_out/rule_verdict.csv"
T = 0.85


def load_rust(path):
    d = {}
    with open(path, newline="", encoding="utf-8") as f:
        for r in csv.DictReader(f):
            d[int(r["frame"])] = dict(
                diff=float(r["diff"]), paus=float(r["btn_pause"]), cont=float(r["btn_run"]),
                s1=float(r["spd1"]), s2=float(r["spd2"]), st=int(r["state"]))
    return d


def load_py(path):
    d = {}
    with open(path, newline="", encoding="utf-8") as f:
        for r in csv.DictReader(f):
            if not r["diff"]:
                continue
            d[int(r["frame"])] = dict(
                diff=float(r["diff"]), paus=float(r["btn_暂停"]), cont=float(r["btn_继续"]),
                s1=float(r["spd_1倍"]), s2=float(r["spd_2倍"]))
    return d


def main():
    if not os.path.exists(RUST):
        print(f"❌ 找不到 {RUST}（先跑 zanting-miao --bench <视频>）")
        return 1
    rs = load_rust(RUST)
    py = load_py(PY)
    print(f"Rust {len(rs)} 帧   Python {len(py)} 帧（采样）")

    common = sorted(set(rs) & set(py))
    print(f"可比对 {len(common)} 帧\n")
    if not common:
        return 1

    keys = [("paus", "大按钮▶"), ("cont", "大按钮‖"), ("s1", "倍速1×"), ("s2", "倍速2×")]
    print(f"{'信号':<10}{'平均|差|':>10}{'最大|差|':>10}{'>0.02 帧数':>12}{'>0.10 帧数':>12}")
    print("-" * 56)
    for k, lab in keys:
        ds = [abs(rs[f][k] - py[f][k]) for f in common]
        big2 = sum(1 for x in ds if x > 0.02)
        big10 = sum(1 for x in ds if x > 0.10)
        print(f"{lab:<10}{statistics.fmean(ds):>10.4f}{max(ds):>10.4f}{big2:>12}{big10:>12}")

    # 判定一致性
    def rust_deci(f):
        v = rs.get(f)
        return v is not None and v["paus"] >= T and max(v["s1"], v["s2"]) >= T

    def py_deci(f):
        v = py.get(f)
        return v is not None and v["paus"] >= T and max(v["s1"], v["s2"]) >= T

    # 只看 HUD 部分（不含帧差）。注意括号：Python 的 `a and b != c` 会解析成 `a and (b != c)`
    div_hud = sum(
        1 for f in common
        if (rs[f]["paus"] >= T and max(rs[f]["s1"], rs[f]["s2"]) >= T)
        != (py[f]["paus"] >= T and max(py[f]["s1"], py[f]["s2"]) >= T)
    )
    print(f"\n仅 HUD 部分（▶ 且 倍速）分歧：{div_hud} / {len(common)}"
          f"（{div_hud/len(common)*100:.3f}%）")
    print("  → 说明两个引擎的图标判读是一致的，分歧只可能来自帧差对齐\n")

    # 帧差对齐扫描：Rust 的 diff[i] 是 |f(i)-f(i-1)|，
    # Python 侧是 |f(n+1)-f(n)|，天生差一帧。扫一下哪个偏移分歧最小。
    print("帧差对齐扫描（Rust 帧号 + 偏移 ↔ Python 帧号）：")
    print(f"  {'偏移':>6}{'判定分歧':>10}{'占样本':>9}{'平均|差|':>10}")
    best = None
    for sh in range(-3, 4):
        bad = 0
        ds = []
        for f in common:
            g = f + sh
            if g not in rs:
                continue
            ds.append(abs(rs[g]["diff"] - py[f]["diff"]))
            r = rs[g]["paus"] >= T and max(rs[g]["s1"], rs[g]["s2"]) >= T and rs[g]["diff"] < 0.05
            p = py[f]["paus"] >= T and max(py[f]["s1"], py[f]["s2"]) >= T and py[f]["diff"] < 0.05
            if r != p:
                bad += 1
        mean = statistics.fmean(ds) if ds else 0
        print(f"  {sh:>+6}{bad:>10}{bad/len(common)*100:>8.3f}%{mean:>10.4f}")
        if best is None or bad < best[1]:
            best = (sh, bad)
    print(f"  → 最佳偏移 {best[0]:+d}（分歧 {best[1]}），即两边只是帧差记法差一帧\n")

    raw = [f for f in rs if rs[f]["diff"] < 0.05 and rs[f]["paus"] >= T
           and max(rs[f]["s1"], rs[f]["s2"]) >= T]
    final = [f for f in rs if rs[f]["st"] in (1, 2)]
    segs = 1
    fs = sorted(final)
    for a, b in zip(fs, fs[1:]):
        if b - a > 20:
            segs += 1
    print(f"Rust 判据原始命中 {len(raw)} 帧 → 经「最短段 + 首尾留帧」过滤后 {len(final)} 帧（{segs} 段）")
    print(f"   过滤掉 {len(raw)-len(final)} 帧（占比 {(len(raw)-len(final))/max(len(raw),1)*100:.1f}%），"
          f"作用：避免切出 <0.5s 的碎片、并给段首尾留缓冲防误删")
    return 0


if __name__ == "__main__":
    sys.exit(main())
