# -*- coding: utf-8 -*-
"""`修路径.py` 的自测：四种写法都必须被改干净。

为什么要有这个文件
------------------
第一版改写脚本漏了 `EXE = r"…"`（裸串，既没有 `Path(` 也没有 `or`）那一支，
跑出来"改了 25 处"看着挺像成了，唯独 `check_size_persist.py` 的 EXE 还指着旧路径。
⇒ 正则改写**必须有覆盖用例**，否则"改了很多处"会给人全部搞定的错觉。

⚠️ 用例里的旧路径必须用 `chr(92)` 拼，不能直接写反斜杠 ——
   这个文件会被 shell / heredoc 层层转义，写死 `D:\\work` 到运行期会变成
   `D:////work`（第一版就是这么把自己测挂的）。用 `chr(92)` 一劳永逸。

跑法：py -3.12 tools/自测_修路径.py
"""
import importlib.util
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
B = chr(92)  # 反斜杠，绕开 shell/heredoc 的转义层

spec = importlib.util.spec_from_file_location("xp", HERE / "修路径.py")
xp = importlib.util.module_from_spec(spec)
sys.modules["xp"] = xp
try:
    spec.loader.exec_module(xp)
except SystemExit:
    pass

旧 = "D:" + B + "work" + B + "自动处理暂停" + B + "暂停喵"

用例 = {
    "裸串 EXE（曾漏掉的那支）":
        'EXE = r"%s%starget%sdebug%szanting-miao.exe"\n'
        'OUT = r"%s%sprobe_out"\n' % (旧, B, B, B, 旧, B),
    "Path 包裹":
        'EXE = Path(r"%s%starget%srelease%szanting-miao.exe")\n'
        'OUT = Path(r"%s%sprobe_out")\n' % (旧, B, B, B, 旧, B),
    "env or + Path":
        'EXE = Path(os.environ.get("ZT_SHOT_EXE")\n'
        '           or r"%s%starget%srelease%szanting-miao.exe")\n'
        'OUT = Path(r"%s%sprobe_out")\n' % (旧, B, B, B, 旧, B),
    "env 裸 or":
        'EXE = (os.environ.get("ZT_SHOT_EXE")\n'
        '       or r"%s%starget%srelease%szanting-miao.exe")\n' % (旧, B, B, B),
}


def main() -> int:
    失败 = 0
    for 名, 源 in 用例.items():
        出, 处数 = xp.替换(源)
        残留 = "自动处理暂停" in 出
        if 残留 or 处数 == 0:
            失败 += 1
        print(f"{'❌' if (残留 or 处数 == 0) else '✓'} {名}（{处数} 处）")
        for 行 in 出.strip().splitlines():
            print("     ", 行)
        # 改完之后不能残留任何 `_ROOT` 之外的坏引用
        if "暂停喵" in 出:
            print("      ⚠ 仍含中文目录名 '暂停喵'")
            失败 += 1

    print()
    if 失败 == 0:
        print(f"✓ 四种写法全部覆盖，共 {len(用例)} 例")
        return 0
    print(f"❌ {失败} 处失败")
    return 1


if __name__ == "__main__":
    raise SystemExit(main())