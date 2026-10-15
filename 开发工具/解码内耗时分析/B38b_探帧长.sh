#!/bin/bash
cd /d/work/MeowZanting/PauseMeow || exit 1
CAT=/d/work/MeowZanting/cat-ffmpeg/ffmpeg.exe
"$CAT" -hide_banner -loglevel error -nostdin -threads 16 -i "测试集/通用-1.mp4" -frames:v 5 -vf "format=yuv420p,scale=400:225:flags=area" -f rawvideo -pix_fmt yuv420p 开发工具/解码内耗时分析/run/s5.yuv
ls -la 开发工具/解码内耗时分析/run/s5.yuv
/d/ProgramData/py3.12.10/python.exe -c "
import numpy as np
x = np.fromfile(r'D:/work/MeowZanting/PauseMeow/开发工具/解码内耗时分析/run/s5.yuv', np.uint8)
print('总字节', x.size, ' 单帧 =', x.size / 5)
print('前 8 字节:', x[:8].tolist())
"
