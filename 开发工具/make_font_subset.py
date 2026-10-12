#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""
字体子集化工具 —— 把系统里的大字体裁成产品能内嵌的小字体。

为什么要子集化：
    字体文件放在系统上，但**进程要渲染文字就必须把字体数据读进自己的内存**。
    微软雅黑 msyh.ttc 18.8 MB → 进程 RSS 直接 +43 MB；Noto Sans SC 10.1 MB → 也要 +20 MB。
    子集化只保留「我们真正会用到的字形」，体积/内存都降一个数量级。

字符集怎么选（关键）：
    不能只收「当前源码里出现的字」——用户改文案加个字就变 □ 了。
    所以收 **GB2312 全部（6763 汉字 + 标点）+ ASCII + 界面用到的全部符号**。

用法：
    python tools/make_font_subset.py <源字体> [-o 输出路径]
"""
import argparse
import io
import os
import re
import sys
import glob

from fontTools import subset

# 界面里用到的符号（要跟 ui_text.rs / app.rs 保持一致）
符号白名单 = (
    "①②③④⑤⑥⑦⑧⑨⑩"
    "⬅➡⬆⬇◀▶◀◀▶▶‖"
    "×·—…⋯"          # 中点/破折号/省略号
    "●○■□◆◇▪▫✓√"
    "←→↑↓"           # 箭头
    "εαβγπ"          # 希腊字母（参数名）
    "°±≈≠≤≥∞"        # 数学符号
    "⚠"              # 警告
    "　"             # 全角空格
)


def gb2312字符集():
    """GB2312 全部字符：0xA1-0xF7 × 0xA1-0xFE"""
    out = set()
    for b1 in range(0xA1, 0xF8):
        for b2 in range(0xA1, 0xFF):
            try:
                out.add(bytes([b1, b2]).decode("gb2312"))
            except UnicodeDecodeError:
                pass
    return out


def 源码字符集(根目录):
    """把所有 .rs 源码里出现过的非 ASCII 字符也收进来（保险）"""
    out = set()
    for p in glob.glob(os.path.join(根目录, "**", "*.rs"), recursive=True):
        try:
            s = io.open(p, encoding="utf-8").read()
        except Exception:
            continue
        out |= {c for c in s if ord(c) > 0x7F}
    return out


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("源字体")
    ap.add_argument("-o", "--out", default="assets/cjk.ttf")
    ap.add_argument("--src-dir", default="src")
    args = ap.parse_args()

    字符 = set(chr(c) for c in range(0x20, 0x7F))          # ASCII
    字符 |= gb2312字符集()
    字符 |= set(符号白名单)
    字符 |= 源码字符集(args.src_dir)
    # 变体选择符（U+FE0F 之类）是零宽修饰，字体里本就没有对应字形，
    # 留着只会让"缺字符"报告产生噪音
    字符 = {c for c in 字符 if not (0xFE00 <= ord(c) <= 0xFE0F)}

    # 只保留源字体真正有的
    from fontTools.ttLib import TTFont

    全部 = TTFont(args.源字体, lazy=True, fontNumber=0)
    cmap = set()
    for t in 全部["cmap"].tables:
        cmap |= set(t.cmap.keys())
    保留 = sorted({ord(c) for c in 字符 if ord(c) in cmap})

    缺 = sorted({c for c in 字符 if ord(c) not in cmap})
    if 缺:
        print(f"⚠️ 源字体缺 {len(缺)} 个字符（会被后面的符号兜底字体接管或显示为方框）：")
        print("   " + "".join(缺[:80]))

    opts = subset.Options()
    opts.name_IDs = ["*"]
    opts.name_legacy = True
    opts.name_languages = ["*"]
    opts.layout_features = ["*"]     # 保留 kern 等排版特性
    opts.glyph_names = False
    opts.notdef_outline = True
    opts.recalc_bounds = True
    opts.recalc_timestamp = False
    opts.hinting = True              # 小字号下更清晰
    opts.drop_tables += ["DSIG"]

    font = subset.load_font(args.源字体, opts)
    sub = subset.Subsetter(options=opts)
    sub.populate(unicodes=保留)
    sub.subset(font)

    os.makedirs(os.path.dirname(args.out) or ".", exist_ok=True)
    subset.save_font(font, args.out, opts)

    原 = os.path.getsize(args.源字体) / 1048576
    新 = os.path.getsize(args.out) / 1048576
    print(f"\n源字体 {os.path.basename(args.源字体)}  {原:.2f} MB")
    print(f"子集   {args.out}  {新:.2f} MB   （{新/原*100:.0f}%）")
    print(f"字符数 {len(保留)}   覆盖：ASCII + GB2312 全部 + 界面符号")


if __name__ == "__main__":
    sys.exit(main())
