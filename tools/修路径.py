# -*- coding: utf-8 -*-
"""把 tools/ 里硬编码的绝对路径改成**基于 __file__ 的相对路径**。

为什么要改（不只是换个目录名那么简单）
--------------------------------------
原来写的是 `r"D:\\work\\自动处理暂停\\暂停喵\\probe_out"` 这种绝对路径。
工作区搬过一次家（→ `D:/work/MeowZanting`），17 个探针脚本**一次性全废**。

改成 `Path(__file__).resolve().parent.parent / "probe_out"` 之后：
路径跟着脚本自己走 —— 以后工程目录再改名、再挪盘，**一处都不用改**。

两种原始形态都要处理
--------------------
1. `EXE = Path(r"D:\\work\\...\\target\\debug\\zanting-miao.exe")`
2. `EXE = Path(os.environ.get("ZT_SHOT_EXE")\n           or r"D:\\work\\...")`

用法：py -3.12 tools/修路径.py [--dry]
"""
import re
import sys
from pathlib import Path

TOOLS = Path(__file__).resolve().parent
# tools/ 的上一级就是工程根（暂停喵/）
ROOT = TOOLS.parent

OLD_DEBUG = r'D:\work\自动处理暂停\暂停喵'
OLD_REL = r'D:/work/自动处理暂停/暂停喵'

# 需要在脚本开头插入的引导片段
引导 = '''# ── 路径全部相对本文件推导 ──
# 工程目录搬过家（自动处理暂停 → MeowZanting），这批硬编码绝对路径一次性全废。
# 现在用 __file__ 推导，工程再挪位置也不用改脚本。
_ROOT = Path(__file__).resolve().parent.parent
'''


def 替换(text: str) -> tuple[str, int]:
    """返回 (新文本, 改动处数)"""
    改 = 0
    out = text

    # ① probe_out（两种写法：Path(...) 与裸串）
    out, n = re.subn(
        r'Path\(r"[^"]*\\暂停喵\\probe_out"\)',
        '_ROOT / "probe_out"',
        out,
    )
    改 += n
    out, n = re.subn(
        r'(?<!Path\()r"[^"]*\\暂停喵\\probe_out"',
        'str(_ROOT / "probe_out")',
        out,
    )
    改 += n

    # ② exe：target\debug 与 target\release 两档。
    #    四种前缀都要覆盖：`Path(r"…")` / `or r"…"` / 裸 `r"…"` / `os.environ.get(...) or r"…"`
    #    ⚠️ 曾经漏掉 `EXE = r"…"`（裸串、无 Path 无 or）那一支，
    #    结果脚本「改了 25 处、其余都对了」，唯独 check_size_persist 的 EXE 还指着旧路径。
    for 档 in ("debug", "release"):
        相对 = '_ROOT / "target" / "' + 档 + '" / "zanting-miao.exe"'
        for 模式, 换成 in (
            (r'Path\(r"[^"]*\\暂停喵\\target\\' + 档 + r'\\zanting-miao\.exe"\)', 相对),
            # `or r"…"` —— 可能前面是 `os.environ.get("ZT_SHOT_EXE")`
            (r'or r"[^"]*\\暂停喵\\target\\' + 档 + r'\\zanting-miao\.exe"', "or str(" + 相对 + ")"),
            # 裸 `EXE = r"…"`（行首赋值，不带 Path 也不带 or）
            (
                r'(?m)^(?P<pfx>[A-Za-z_][A-Za-z_0-9]*\s*=\s*)r"[^"]*\\暂停喵\\target\\'
                + 档
                + r'\\zanting-miao\.exe"',
                r'\g<pfx>str(' + 相对 + ')',
            ),
        ):
            out, n = re.subn(模式, 换成, out)
            改 += n

    return out, 改


def main() -> int:
    dry = "--dry" in sys.argv
    总改 = 0
    for py in sorted(TOOLS.glob("*.py")):
        if py.name == Path(__file__).name:
            continue
        原 = py.read_text(encoding="utf-8")
        if "自动处理暂停" not in 原 and "_ROOT" not in 原:
            continue
        新, n = 替换(原)
        if n == 0 and "自动处理暂停" in 新:
            print(f"  ⚠ {py.name}: 仍有旧路径但没匹配上，需手工看")
            continue
        if n == 0:
            continue
        # 确保 _ROOT 定义存在，且在 Path 可用之后
        if "_ROOT = Path(__file__)" not in 新:
            m = re.search(r'^from pathlib import .*$', 新, re.M)
            if m:
                新 = 新[: m.end()] + "\n\n" + 引导 + 新[m.end():]
            else:
                # 这几个脚本**没 import pathlib**（cursor_at / check_size_persist），
                # 而它们原来的 EXE/OUT 是**裸字符串**不是 Path。
                # 办法：在最后一组 import 之后补 `from pathlib import Path`。
                imps = list(re.finditer(r'^(?:import |from )\S+.*$', 新, re.M))
                if not imps:
                    print(f"  ⚠ {py.name}: 找不到 import 段，需手工处理")
                    continue
                末 = imps[-1].end()
                新 = (
                    新[:末]
                    + "\nfrom pathlib import Path\n\n"
                    + 引导.strip()
                    + 新[末:]
                )
        总改 += n
        print(f"  ✓ {py.name}: {n} 处")
        if not dry:
            py.write_text(新, encoding="utf-8")

    print(f"\n合计 {总改} 处{'（dry-run，未写入）' if dry else ''}")
    # 复查还有没有漏的
    漏 = []
    for py in sorted(TOOLS.glob("*.py")):
        if "自动处理暂停" in py.read_text(encoding="utf-8"):
            漏.append(py.name)
    if 漏:
        print("仍含旧路径：" + ", ".join(漏))
    else:
        print("tools/ 已无旧路径 ✓")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())