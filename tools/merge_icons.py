#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""
图标字形合并工具 —— 从**开源**符号字体里「抠」出指定字符的字形，合并进我们的中文字体子集。

为什么需要它：
    汉字字体（Noto Sans SC / 雅黑 / 黑体 / 等线 / 宋体）**普遍不带符号** ——
    ⏮⏭⏸✔⠿📂 这类符号在它们里全是缺的，界面会显示成 □。
    与其换成难看的文字替代，不如把符号字体里现成的字形抠出来并进子集，
    这样**一个字体文件搞定全部字符**，界面不用改文案。

用哪两个源（都是**开源可再分发**的，OFL 许可）：
    · Noto Sans Symbols 2  →  ⠿ ⬛ ⏮ ⏭ ⏸ ✔ ⭮ ⭯ 等各类符号
    · Noto Emoji（单色）    →  📂 📁 🎬 这类 emoji 码位
    （微软的 Segoe UI Symbol 虽然也有这些字形，但它**不允许再分发字形**，已弃用。）

关键处理：
    · 不同字体 unitsPerEm 不同（Noto Sans SC=1000，Noto Emoji=2048）
      → 必须把抠出来的轮廓**等比缩放**，否则图标会大得离谱或小成一点
    · 复合字形（组件引用）会被**展平成简单字形**，避免组件名冲突
    · 码位 >0xFFFF 的（emoji）需要另外建一张 format-12 cmap 子表，
      而且这张表必须是**完整映射**，否则中文会整片变方框（见下方注释）

用法：
    python tools/merge_icons.py "NotoSansSymbols2.ttf" "NotoEmoji.ttf" --into assets/cjk.ttf
"""
import argparse
import os
import sys

from fontTools.ttLib import TTFont
from fontTools.pens.ttGlyphPen import TTGlyphPen
from fontTools.pens.transformPen import TransformPen
from fontTools.misc.transform import Transform
from fontTools.ttLib.tables._c_m_a_p import CmapSubtable

# 默认要抠的图标：界面用到的、而 Noto Sans SC 没有的
默认字符 = "⠿⬛📂📁🎬⏮⏭⏸✔⭮⭯"


def 抠字形(源列表, dst, 字符集, 前缀="icon"):
    dst_glyf = dst["glyf"]
    dst_hmtx = dst["hmtx"]
    dst_upem = dst["head"].unitsPerEm

    # 每个源先取一次 cmap，避免逐字符重复解析
    源_cmap = [(src, src.getBestCmap()) for src in 源列表]

    报告 = []
    非BMP = []
    for c in 字符集:
        cp = ord(c)
        命中 = None
        for src, cm in 源_cmap:
            if cm.get(cp):
                命中 = (src, cm[cp])
                break
        if 命中 is None:
            报告.append((c, cp, None, "所有源都没有这个码位"))
            continue

        src, 源名 = 命中
        k = dst_upem / src["head"].unitsPerEm

        # 展平复合字形 + 等比缩放到目标 upem
        pen = TTGlyphPen(src["glyf"])
        src["glyf"][源名].draw(TransformPen(pen, Transform(k, 0, 0, k, 0, 0)), src["glyf"])
        g = pen.glyph()

        name = f"{前缀}{cp:05X}"
        adv = int(round(src["hmtx"][源名][0] * k))
        g.width = adv
        dst_glyf[name] = g
        g.recalcBounds(dst_glyf)
        dst_hmtx[name] = (adv, getattr(g, "xMin", 0))

        if cp <= 0xFFFF:
            for t in dst["cmap"].tables:
                if t.format == 4:
                    t.cmap[cp] = name
        else:
            非BMP.append((cp, name))

        upem标签 = f"upem {src['head'].unitsPerEm}→{dst_upem} 缩放 {k:.3f}"
        报告.append((c, cp, name, upem标签))

    if 非BMP:
        # ⚠️ 关键：format-12 子表必须是**完整映射**（所有 BMP + 非 BMP）。
        #    很多文本引擎一旦发现有 (3,10) format-12，就**只**查它；
        #    要是这里只放那几个 emoji，中文会整片变方框。
        完整 = {}
        for t in dst["cmap"].tables:
            if t.format in (4, 12):
                完整.update(t.cmap)
        for cp, name in 非BMP:
            完整[cp] = name

        t12 = CmapSubtable.newSubtable(12)
        t12.platformID, t12.platEncID, t12.language = 3, 10, 0
        t12.cmap = 完整
        dst["cmap"].tables.append(t12)
        报告.append(
            ("", 0, "", f"新建 format-12 子表（{len(完整)} 条完整映射，含 {len(非BMP)} 个非 BMP）")
        )

    # ⚠️ 不要调 dst.setGlyphOrder()：它会换成一个新 list，
    #    而 glyf.glyphOrder 仍指向旧的那个 → 保存时 maxp 校验 len 不等直接炸。
    #    glyf.__setitem__ 本身就会把新名字**原地追加**到 glyphOrder，天然同步。
    return 报告


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("源字体", nargs="+", help="一个或多个**开源**符号字体（按顺序找，先找到的先用）")
    ap.add_argument("--into", default="assets/cjk.ttf")
    ap.add_argument("--chars", default=默认字符)
    ap.add_argument("--out", default=None, help="默认原地覆盖 --into")
    args = ap.parse_args()

    out = args.out or args.into
    源列表 = []
    for p in args.源字体:
        if not os.path.exists(p):
            print(f"⚠️ 跳过的源（不存在）：{p}")
            continue
        src = TTFont(p, fontNumber=0)
        print(f"源 {os.path.basename(p):<28} upem={src['head'].unitsPerEm}")
        源列表.append(src)
    if not 源列表:
        print("没有可用的源字体")
        return 2

    dst = TTFont(args.into, fontNumber=0)
    print(f"目标 {args.into}  upem={dst['head'].unitsPerEm}  字形数={len(dst.getGlyphOrder())}")
    print()

    报告 = 抠字形(源列表, dst, args.chars)
    for c, cp, name, note in 报告:
        if name is None:
            print(f"  ⚠️ U+{cp:04X} {c}  {note}")
        else:
            print(f"  ✓ U+{cp:04X} {c}  → {name or '(表)'}  {note}")

    前 = os.path.getsize(args.into) if out != args.into else 0
    dst.save(out)
    后 = os.path.getsize(out)
    print(f"\n写出 {out}  {后/1048576:.2f} MB")
    if 前:
        print(f"  （原 {前/1048576:.2f} MB → {(后-前)/1024:+.0f} KB）")
    return 0


if __name__ == "__main__":
    sys.exit(main())
