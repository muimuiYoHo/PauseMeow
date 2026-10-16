# B106 负样本：引擎缺失 → 干净拒绝
# 用 Python 精确控制子进程环境变量（bash 的 ProgramFiles 注入在 MSYS2 下不可靠）
import os
import subprocess
import sys

ROOT = r"D:\work\MeowZanting\PauseMeow"
BIN = os.path.join(ROOT, "target", "release", "zanting-miao.exe")
VIDEO = os.path.join(ROOT, "开发工具", "解码内耗时分析", "run", "b106", "小样540.mp4")
OUT = "out_none.mp4"

env = dict(os.environ)
# ⚠️ 先把所有大小写变体的 ProgramFiles 键清掉再设（Windows 环境块里键名
#    可能是 PROGRAMFILES / ProgramFiles / programfiles——只覆盖一个变体，
#    Rust 侧 std::env::var("ProgramFiles") 仍会命中另一个 → 注入失败）。
for k in [k for k in env if k.lower() == "programfiles"]:
    del env[k]
env["ProgramFiles"] = r"C:\NoSuchDirectory"  # 假 ProgramFiles → 系统引擎路径找不到
print("注入后 ProgramFiles =", env["ProgramFiles"])
print("残留变体 =", [k for k in env if k.lower() == "programfiles"])

r = subprocess.run(
    [BIN, "--export", VIDEO, "--out", OUT, "--codec", "3", "--sr", "0"],
    cwd=ROOT, env=env, capture_output=True, text=True,
    encoding="utf-8", errors="replace", timeout=120,
)
print("EXIT =", r.returncode, "（期望非 0）")
# 提取关键行
for line in (r.stdout or "").splitlines():
    if ("未检测到" in line) or ("消息" in line and ":" in line) or ("成功" in line):
        print("  ", line.strip())
# 产物检查
out_path = os.path.join(ROOT, "开发工具", "解码内耗时分析", "run", "b106", OUT)
if os.path.exists(out_path):
    print("  !! 不该有产物:", out_path)
else:
    print("  ✓ 无产物（干净拒绝）")
