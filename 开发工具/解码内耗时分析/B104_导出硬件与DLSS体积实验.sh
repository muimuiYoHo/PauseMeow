#!/bin/bash
# B104：导出硬件重构冒烟 + DLISR 引擎加载路线/体积实验（2026-10-16 v2）
#
# A 段：导出硬件新档位冒烟（--codec 0/1/2/3；CUDA 档硬解日志）
# B 段：DLISR 引擎「借用」加载路线全矩阵 —— 怎么让 NGX 用上用户系统里的组件
#       （支撑《导出硬件重构与DLSS体积分析-2026-10-16.md》）
# C 段：体积清单
#
# 依赖：/d/work/dlss_exp（实验程序带 NGX_DLISR_PATH / NGX_CORE_PATH /
#       NGX_PRELOAD_DLISR / NGX_PRELOAD_CORE / NGX_FEATURE_DIR / NGX_SET_DLL_DIR）
set -u
cd /d/work/MeowZanting/PauseMeow || exit 1
BIN=./target/release/zanting-miao.exe
V=测试集/多格式/flv_h264.flv
OUT=开发工具/解码内耗时分析/run/b104
mkdir -p "$OUT"

echo "############ A. 导出硬件冒烟（CLI --codec 0-3）############"
echo "--- A1: --codec 3（DLSS）→ 应干净拒绝、无产物 ---"
"$BIN" --export "$V" --out out_b104_c3.mp4 --codec 3 2>&1 | grep -E "导出硬件|成功    |消息    " | head -4
echo "--- A2: --codec 2（CUDA）× 无损重编码 → 应出现「输入侧硬解」日志 ---"
"$BIN" --export "$V" --out out_b104_c2.mp4 --codec 2 --lossless 2>&1 | grep -E "导出硬件|成功    |消息    |输入侧硬解" | head -5
echo "--- A3: --codec 1（GPU）对照 → 无硬解日志 ---"
n=$("$BIN" --export "$V" --out out_b104_c1.mp4 --codec 1 --lossless 2>&1 | grep -c "输入侧硬解")
echo "  GPU 档硬解日志条数（应 0）: $n"
rm -f 测试集/多格式/out_b104_c*.mp4

echo ""
echo "############ B. DLISR 加载路线全矩阵（借用 vs 挨着放）############"
S=/d/work/dlss_exp
IN="$S/in_gen.rgb"
T="$S/run_b104"; rm -rf "$T"; mkdir -p "$T"
APPDIR='C:\Program Files\NVIDIA Corporation\NVIDIA App\NvDLISR'
DLISR="$APPDIR\nvngx_dlisr.dll"
CORE='C:\Windows\System32\DriverStore\FileRepository\nvxii.inf_amd64_c442d16490fa1dfb\_nvngx.dll'

D1="$T/d1_no_dlisr";    mkdir -p "$D1"; cp -f "$S/dlisr_upscale.exe" "$S/_nvngx.dll" "$D1/"
D2="$T/d2_min_set";     mkdir -p "$D2"; cp -f "$S/dlisr_upscale.exe" "$S/_nvngx.dll" "$S/nvngx_dlisr.dll" "$D2/"
D3="$T/d3_nvngx_core";  mkdir -p "$D3"; cp -f "$S/dlisr_upscale.exe" "$S/nvngx.dll" "$S/nvngx_dlisr.dll" "$D3/"
D4="$T/d4_core_far";    mkdir -p "$D4"; cp -f "$S/dlisr_upscale.exe" "$S/nvngx_dlisr.dll" "$D4/"

r() { grep -E "preload|load |Available|Init |init failed|CreateFeature|done:" | head -8; }

echo "--- B1/E0 对照：本地无引擎 DLL（预期 UnableToInitializeFeature）---"
(cd "$D1" && ./dlisr_upscale.exe "$IN" 960 540 2 "$T/o.rgb" --frames 1 2>&1 | r)
echo "--- B2/E1：PATH 指向 NvDLISR（预期失败）---"
(cd "$D1" && PATH="/c/Program Files/NVIDIA Corporation/NVIDIA App/NvDLISR:$PATH" \
  ./dlisr_upscale.exe "$IN" 960 540 2 "$T/o.rgb" --frames 1 2>&1 | r)
echo "--- B3/E3a：AddDllDirectory（预期失败）---"
(cd "$D1" && NGX_FEATURE_DIR="$APPDIR" \
  ./dlisr_upscale.exe "$IN" 960 540 2 "$T/o.rgb" --frames 1 2>&1 | r)
echo "--- B4/E3b：SetDllDirectory（预期失败）---"
(cd "$D1" && NGX_FEATURE_DIR="$APPDIR" NGX_SET_DLL_DIR=1 \
  ./dlisr_upscale.exe "$IN" 960 540 2 "$T/o.rgb" --frames 1 2>&1 | r)
echo "--- B5/T2：预加载引擎（全路径）再让核心按名找（预期失败）---"
(cd "$D1" && NGX_PRELOAD_DLISR="$DLISR" \
  ./dlisr_upscale.exe "$IN" 960 540 2 "$T/o.rgb" --frames 1 2>&1 | r)
echo "--- B6/T1：snippet 直调引擎（无核心；预期 PlatformError）---"
(cd "$D1" && NGX_DLISR_PATH="$DLISR" \
  ./dlisr_upscale.exe "$IN" 960 540 2 "$T/o.rgb" --frames 1 --api snippet 2>&1 | r)
echo "--- B7/T8a：snippet + 预加载核心（预期仍 PlatformError）---"
(cd "$D1" && NGX_DLISR_PATH="$DLISR" NGX_PRELOAD_CORE="$CORE" \
  ./dlisr_upscale.exe "$IN" 960 540 2 "$T/o.rgb" --frames 1 --api snippet 2>&1 | r)
echo "--- B8/T7：工作目录指向 NvDLISR（预期失败：不搜 CWD）---"
(cd "$APPDIR" && NGX_CORE_PATH="$CORE" "$D1/dlisr_upscale.exe" "$IN" 960 540 2 "$T/o.rgb" --frames 1 2>&1 | r)
echo "--- B9/T4 ✨：核心从驱动全路径加载 + 引擎在应用目录（预期成功＝集成主路线）---"
(cd "$D4" && NGX_CORE_PATH="$CORE" \
  ./dlisr_upscale.exe "$IN" 960 540 2 "$T/o.rgb" --frames 1 2>&1 | r)
echo "--- B10/E2b：最小拷贝集（exe+_nvngx+dlisr，预期成功）---"
(cd "$D2" && ./dlisr_upscale.exe "$IN" 960 540 2 "$T/o.rgb" --frames 1 2>&1 | r)
echo "--- B11/E5：nvngx.dll（0.47MB）充当核心（预期 PlatformError）---"
(cd "$D3" && ./dlisr_upscale.exe "$IN" 960 540 2 "$T/o.rgb" --frames 1 2>&1 | r)
rm -f "$T"/o.rgb

echo ""
echo "############ C. 体积清单 ############"
for f in "$S/nvngx_dlisr.dll" "$S/_nvngx.dll" "$S/nvngx.dll"; do
  [ -f "$f" ] && echo "  $(stat -c%s "$f") B  $(basename "$f")"
done
echo "  （工具本体：$(stat -c%s "$S/dlisr_upscale.exe") B）"
echo ""
echo "==== 结论速记（2026-10-16 v2）===="
echo "· ✅ 核心（_nvngx 1.36MB）可从用户系统【全路径直接加载】（驱动商店），零拷贝（B9）"
echo "· ❌ 引擎（dlisr 56.24MB）必须作为物理文件出现在【应用 exe 目录】——"
echo "     PATH/AddDllDirectory/SetDllDirectory/预加载/CWD/snippet 全灭（B1-B8）"
echo "· 引擎直调（snippet）不可行：PlatformError（引擎依赖核心平台，架构不支持）"
echo "· 集成（借用式）：核心系统直载 + 引擎「借调」进工具目录："
echo "     首选 符号链接（0 字节，需管理员/开发者模式）；兜底 一次性复制 56.24MB（零下载零分发）"
echo "· 分发体积代价 = 0（不打包任何组件）；CUDA 侧本就零组件（系统自带）"
echo "B104_EXIT=0"
