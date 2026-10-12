#!/usr/bin/env python3
"""生成 ncc_poc 需要的两样数据：4 个模板的 raw 灰度 + 一批 HUD 裁图的 raw 灰度。

用法（需要 Pillow：`py -3.12 -m pip install pillow`）：
    py -3.12 make_data.py [帧数=2000] [输出目录=.]

为什么用 Pillow 而不是 ffmpeg 读那 4 个 PNG：
    它们带**非标准 sBIT chunk**（大小 3，规范是 4），ffmpeg 会直接拒绝：
        [png] Invalid sBIT size: 3, expected: 4
    项目自己用 `decode_png_gray` 解，所以没受影响 —— 但外部工具读不了。
"""
import subprocess
import sys
from pathlib import Path

try:
    from PIL import Image
except ImportError:
    sys.exit("缺少 Pillow：py -3.12 -m pip install pillow")

项目根 = Path(__file__).resolve().parent.parent.parent      # PauseMeow/
素材 = Path(r"D:/work/MeowZanting/明日方舟(282).mp4")
FFMPEG = Path(r"D:/work/MeowZanting/cat-ffmpeg/ffmpeg.exe")

帧数 = int(sys.argv[1]) if len(sys.argv) > 1 else 2000
输出 = Path(sys.argv[2]) if len(sys.argv) > 2 else Path(".")
输出.mkdir(parents=True, exist_ok=True)

# 与 hud.rs 的常量保持一致
缩放表 = [("暂停", "pause", 1.9), ("继续", "resume", 1.0),
          ("1倍", "spd1", 1.0), ("2倍", "spd2", 1.0)]
锚点表 = {"pause": (201, 37), "resume": (220, 54), "spd1": (49, 40), "spd2": (45, 39)}

print("── 模板 ──")
for 中文, 名, 倍 in 缩放表:
    im = Image.open(项目根 / "assets" / f"{中文}.png").convert("L")
    w0, h0 = im.size
    if 倍 != 1.0:
        w, h = round(w0 * 倍), round(h0 * 倍)
        im = im.resize((w, h), Image.BILINEAR)
    w, h = im.size
    (输出 / f"tpl_{名}.gray").write_bytes(im.tobytes())
    ax, ay = 锚点表[名]
    print(f"  {中文}.png {w0}×{h0} → tpl_{名}.gray {w}×{h}  锚点({ax},{ay})")

print(f"\n── 抽 {帧数} 帧 HUD 区域（360×150 灰度）──")
# ⚠️ 不把中文路径直接交给 ffmpeg（Windows ANSI 会截断），所以先 cd 到输出目录、只用相对名
r = subprocess.run(
    [str(FFMPEG), "-y", "-hide_banner", "-loglevel", "error",
     "-i", str(素材), "-frames:v", str(帧数), "-an",
     "-vf", "crop=360:150:1560:0,format=gray",
     "-f", "rawvideo", "-pix_fmt", "gray", "frames.gray"],
    cwd=输出, capture_output=True)
p = 输出 / "frames.gray"
if r.returncode != 0 or not p.exists():
    sys.exit(f"抽帧失败：{r.stderr.decode('utf-8', 'replace')[:300]}")
print(f"  frames.gray = {p.stat().st_size:,} 字节 = {p.stat().st_size // 54000} 帧")
