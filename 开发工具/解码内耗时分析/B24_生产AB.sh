#!/bin/bash
# B24: 生产 A/B —— cat-ffmpeg (7.1) vs mui build_min (9.0.2)
# 临时切换 target/release/zanting-miao.ini，跑完恢复；捕获 时间线/耗时/CSV
cd /d/work/MeowZanting/PauseMeow || exit 1
INI=target/release/zanting-miao.ini
MINWIN='D:\ProgramData\ffmpeg_mui\build_min\ffmpeg.exe'
CATWIN='D:\work\MeowZanting\cat-ffmpeg\ffmpeg.exe'
OUT=开发工具/解码内耗时分析/run
mkdir -p "$OUT"
cp "$INI" "$OUT/ini.backup"

set_ff() { printf 'ffmpeg_path="%s"\n' "$1" > "$INI"; }

run_one() { # $1 tag
  echo "########## $1 ##########"
  ZT_TIMELINE=1 ./target/release/zanting-miao.exe --bench 测试集/通用-1.mp4 --cthreads 32 --seg 4 > "$OUT/ab_$1.out" 2>&1
  grep -E "段S=|bench:|耗时  :|吞吐|暂停段|拟删除|确定误删" "$OUT/ab_$1.out" | sed 's/^/  /'
  cp rust_bench.csv "$OUT/ab_$1.csv"
  sleep 5
}

echo "== 预热 min（写 cap 缓存，不计入）=="
set_ff "$MINWIN"
./target/release/zanting-miao.exe --bench 测试集/通用-1.mp4 --cthreads 32 --seg 4 > "$OUT/ab_minwarm.out" 2>&1
grep -E "耗时  :|暂停段|确定误删" "$OUT/ab_minwarm.out" | sed 's/^/  /'
sleep 5

for r in 1 2; do
  set_ff "$CATWIN"; run_one "cat$r"
  set_ff "$MINWIN"; run_one "min$r"
done

set_ff "$CATWIN"
echo "== ini 已恢复 =="
cat "$INI"
echo "== CSV 对拍 =="
for f in ab_cat2 ab_min1 ab_min2; do
  if cmp -s "$OUT/ab_cat1.csv" "$OUT/$f.csv"; then
    echo "  cat1 vs $f : 完全相同"
  else
    echo "  cat1 vs $f : 有差异（$(cmp -l "$OUT/ab_cat1.csv" "$OUT/$f.csv" 2>/dev/null | wc -l) 行/列级差异）"
  fi
done
