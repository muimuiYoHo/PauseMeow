# -*- coding: utf-8 -*-
"""从 exe 的 PE 资源节里提取 RT_ICON，证明图标真的嵌进去了。

为什么需要这个脚本
------------------
图标嵌入**失败时不报错**：build.rs 里失败只打 `cargo:warning`，
exe 照样生成、照样能跑，只是没有图标 —— 肉眼看「好像又没生效」，
很容易误判成"改了没用"。所以要有一个**独立于 cargo 的客观证据**。

做法：手工解析 PE 头 → 资源目录 → 找到 type=3(RT_ICON) 的数据块，
与 `assets/icon.ico` 的字节逐字节比对。

跑法：py -3.12 tools/验图标.py

─── 解析（节表与资源目录）三处踩过的坑 ──────────────────────

1. **PE 节头字段顺序**是 `VirtualSize, VirtualAddress, SizeOfRawData,
   PointerToRawData` —— VA 在**第二个**。读反会得到 `va=0x6d5762` 这种
   一眼就不可能的值，后续所有映射全错（表现为顶层目录读出 3909 个条目）。

2. **资源目录项的子节点偏移**是从**资源节开头**算起的 RVA，不是文件偏移。
   递归时必须再过一次 r2o；当节内偏移传下去会让 r2o 返回 None，
   随后解引用直接 TypeError。

3. **资源目录头是 16 字节**：`Characteristics(4) + Major(2) + Minor(2)
   + NumberOfNamedEntries(2) + NumberOfIdEntries(2) + 4 字节对齐填充`
   ⇒ 条目数在偏移 **12/14**，条目数组从偏移 **16** 开始。
   （曾误以为是 12 字节头、读到 10/12，只遍历到 1 条而实际有 4 条。）
"""
import struct
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
EXE = ROOT / "target" / "release" / "zanting-miao.exe"
SRC = ROOT / "assets" / "icon.ico"

RT_ICON = 3
RT_GROUP_ICON = 14


def 节表(d: bytes):
    pe = struct.unpack("<I", d[0x3C:0x40])[0]
    assert d[pe:pe + 4] == b"PE\x00\x00", "不是 PE 文件"
    nsec = struct.unpack("<H", d[pe + 6:pe + 8])[0]
    optsz = struct.unpack("<H", d[pe + 20:pe + 22])[0]
    secs = []
    off = pe + 24 + optsz
    for _ in range(nsec):
        s = d[off:off + 40]
        # ⚠️ PE 节头的字段顺序是 **VirtualSize, VirtualAddress,
        #    SizeOfRawData, PointerToRawData** —— 不是 VA 在前。
        #    读反了会得到"va=0x6d5762"这种一眼就不可能的值，
        #    而后续所有 r2o 映射全错（实测踩过：顶层目录读出 3909 个条目）。
        vs, va, rs, pr = struct.unpack("<IIII", s[8:24])
        secs.append((va, vs, pr, rs, s[:8].rstrip(b"\x00").decode()))
        off += 40
    return secs


def 造解析器(d: bytes, secs):
    def r2o(rva):
        for va, vs, pr, rs, name in secs:
            # ⚠️ 上界取 **min(虚拟大小, 原始大小)**：节末尾常有
            #    "虚拟大小 > 原始大小"的补齐空洞，算进范围会让 r2o 返回 None。
            if va <= rva < va + (min(vs, rs) if rs else vs):
                return pr + (rva - va)
        return None
    return r2o


def 遍历(d: bytes, r2o, 树rva, off, 路径, 出, 深度=0):
    """走一层资源目录。

    ⚠️ 三处都踩过坑，都写在这里免得再踩：

    1. **子节点偏移是「相对资源树起点」的节内偏移，不是 RVA。**
       目录项里的 `OffsetToData` 高位是目录标志位，低 31 位是
       「相对整棵资源树开头（DataDirectory[2].VirtualAddress）的偏移」。
       把它当 RVA 直接过 r2o → 返回 None → 后续 TypeError。
       正确做法：`子rva = 树rva + (sub & 0x7FFFFFFF)`。
       （只有**叶子**节点的数据 RVA 才是真正的 RVA。）

    2. **目录头共 16 字节**：`Characteristics(4) Major(2) Minor(2)
       NumberOfNamedEntries(2) NumberOfIdEntries(2) + 4 字节对齐填充`
       ⇒ named/ids 在偏移 **12/14**，条目数组从偏移 **16** 开始。
       （曾误以为是 12 字节头、读到 10/12，只遍历到 1 条而实际有 4 条。）

    3. 目录项的 **id 高位** 才是命名项（值 = 0x80000000 | 名字偏移）。
       按数值比较时会看到 type=2147484218 这种数 —— 那是名字而非类型 ID。
    """
    named, ids = struct.unpack("<HH", d[off + 12:off + 16])
    n = named + ids
    for i in range(n):
        e = off + 16 + i * 8
        nid, sub = struct.unpack("<II", d[e:e + 8])
        是目录 = sub >> 31
        偏移 = sub & 0x7FFFFFFF
        if 是目录:
            子 = r2o(树rva + 偏移)          # ← 相对树起点，不是 RVA
            if 子 is None:
                continue
            遍历(d, r2o, 树rva, 子, 路径 + [nid], 出, 深度 + 1)
        else:
            叶 = r2o(树rva + 偏移)          # 叶子同理
            if 叶 is None:
                continue
            # 叶子节点（IMAGE_RESOURCE_DATA_ENTRY）4 个 u32，顺序是
            #   **OffsetToData(RVA) 在前**、Size 次之、CodePage、Reserved。
            # ⚠️ 曾写成 `sz, cp = unpack(...)`（把 Size 当 RVA），
            #    结果每个条目都报出 1300 万字节这种明显离谱的大小 ——
            #    一旦看到 size 远大于文件本身，就该怀疑字段顺序反了。
            叶rva, size, _codepage, _reserved = struct.unpack("<IIII", d[叶:叶 + 16])
            数据 = r2o(叶rva)
            if 数据 is not None:
                出.append((路径 + [nid], 数据, size))


def main() -> int:
    if not EXE.exists():
        print(f"❌ exe 不存在：{EXE}")
        return 1
    d = EXE.read_bytes()
    secs = 节表(d)
    r2o = 造解析器(d, secs)

    rsrc = [s for s in secs if s[4] == ".rsrc"]
    if not rsrc:
        print("❌ exe 里没有 .rsrc 节 ⇒ 图标没嵌进去")
        return 1

    # ⚠️ 顶层目录要用**数据目录里记的那个 RVA**（OptionalHeader
    #    DataDirectory[2]），不是节的 VirtualAddress —— 两者通常相等，
    #    但语义上前者才是"资源树从哪开始"的权威答案。
    pe = struct.unpack("<I", d[0x3C:0x40])[0]
    magic = struct.unpack("<H", d[pe + 24:pe + 26])[0]
    dd = pe + 24 + (112 if magic == 0x20B else 96)
    树rva = struct.unpack("<I", d[dd + 2 * 8:dd + 2 * 8 + 4])[0]

    条目 = []
    遍历(d, r2o, 树rva, r2o(树rva), [], 条目)
    icons = [(p, off, sz) for p, off, sz in 条目 if p[0] == RT_ICON]
    groups = [(p, off, sz) for p, off, sz in 条目 if p[0] == RT_GROUP_ICON]

    print(f"exe            = {EXE}")
    print(f"exe 大小       = {len(d):,} 字节")
    print(f".rsrc 节大小   = {rsrc[0][3]:,} 字节")
    print(f"RT_ICON 条目   = {len(icons)} 个")
    print(f"RT_GROUP_ICON  = {len(groups)} 个（{groups[0][2] if groups else 0} 字节）")

    if not icons:
        print("❌ 没有 RT_ICON ⇒ 图标没嵌进去")
        return 1

    # .ico 的六档（16/24/32/48/64/256）都该各自成一条 RT_ICON
    源 = SRC.read_bytes()
    源档数 = struct.unpack("<H", 源[4:6])[0]
    print(f"源 icon.ico    = {len(源):,} 字节，{源档数} 档尺寸")
    if len(icons) != 源档数:
        print(f"⚠ 档数不一致：exe 里 {len(icons)} 条 vs 源 {源档数} 档")

    # RT_ICON 里存的是**裸图像数据**（不是完整 .ico 文件头），
    # 所以拿最大那条（通常是 256×256）跟源文件里最大的那段比
    最大 = max(icons, key=lambda t: t[2])
    裸 = d[最大[1]:最大[1] + 最大[2]]
    print(f"最大 RT_ICON   = {最大[2]:,} 字节（条目 id={最大[0][-1]}）")

    # 找源 .ico 里对应的那一段（目录项 #5 是 256×256，偏移量已知）
    偏移表 = []
    off = 6
    for _ in range(源档数):
        w, h, c, rc, pl, bc, sz, ofs = struct.unpack("<BBBBHHII", 源[off:off + 16])
        偏移表.append((w or 256, h or 256, sz, ofs))
        off += 16
    w, h, sz, ofs = max(偏移表, key=lambda t: t[2])
    源段 = 源[ofs:ofs + sz]
    一致 = 裸 == 源段
    print(f"源对应段       = {sz:,} 字节（{w}×{h}）")
    print(f"逐字节一致     = {'✓ 是' if 一致 else '✗ 否'}")
    return 0 if 一致 else 1


if __name__ == "__main__":
    raise SystemExit(main())