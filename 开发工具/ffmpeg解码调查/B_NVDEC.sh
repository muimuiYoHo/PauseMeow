#!/bin/bash
# B spike 阶段 1：NVDEC 合并链可行性 + 速度 + 像素基线差异量化（2026-10-14）
# 背景：NVDEC 是唯一能绕「主机内存墙」的独立单元（976fps @0.13 核），
#       但硬解不支持 -skip_loop_filter，与 CPU 路像素基线可能冲突 —— 实测量化。
set -u
cd /d/work/MeowZanting/PauseMeow
FF=D:/work/MeowZanting/cat-ffmpeg/ffmpeg.exe
V="测试集/通用-1.mp4"
LOG="开发工具/ffmpeg解码调查/B_NVDEC_log.txt"
CUR='split[a][b];[a]format=yuv420p,scale=400:225:flags=area,format=gray[a1];[b]format=yuv420p,crop=360:150:1560:0,format=gray[b1];[b1]pad=400:150:0:0[b2];[a1][b2]vstack'
say() { echo "$@" | tee -a "$LOG"; }

say "======== B NVDEC spike $(date '+%m-%d %H:%M:%S') ========"

say "--- T1 NVDEC 自动下载 + 全链（-f null · 全片）---"
b=$($FF -hide_banner -nostdin -hwaccel cuda -i "$V" -vf "$CUR" -f null - -benchmark 2>&1 | grep -E "bench: utime|rror" | head -2)
say "T1 | ${b:-（失败）}"
sleep 6

say "--- T2 NVDEC 显式 hwdownload + 全链 ---"
b=$($FF -hide_banner -nostdin -hwaccel cuda -hwaccel_output_format cuda -i "$V" -vf "hwdownload,format=yuv420p,$CUR" -f null - -benchmark 2>&1 | grep -E "bench: utime|rror" | head -2)
say "T2 | ${b:-（失败）}"
sleep 6

say "--- 像素对比材料（前 300 帧 raw）---"
$FF -hide_banner -nostdin -skip_loop_filter all -threads 32 -i "$V" -frames:v 300 -vf "$CUR" -f rawvideo -pix_fmt gray /tmp/b_cpu_skiplf.raw 2>/dev/null && say "组1 软解+skip_lf 落盘 ✓"
$FF -hide_banner -nostdin -threads 32 -i "$V" -frames:v 300 -vf "$CUR" -f rawvideo -pix_fmt gray /tmp/b_cpu_full.raw 2>/dev/null && say "组2 软解+全滤波 落盘 ✓"
$FF -hide_banner -nostdin -hwaccel cuda -i "$V" -frames:v 300 -vf "$CUR" -f rawvideo -pix_fmt gray /tmp/b_nvdec.raw 2>/dev/null && say "组3 NVDEC 落盘 ✓"
say "======== 结束 $(date '+%H:%M:%S') ========"
