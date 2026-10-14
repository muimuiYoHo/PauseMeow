# FFmpeg 精简与分发方案

> **2026-10-14 更新**：导出功能（重编码 / 音频复制流 / 关键帧直通）已全部上线，
> 旧版「编码器一个都不用带」的结论**已失效**。本次对 `cat-ffmpeg/ffmpeg.exe`
> （gyan.dev 7.1-essentials，87,638,016 B = 83.58 MiB）做了完整能力盘点与体积实测，
> 更新了「用到什么 / 装了什么 / 能裁多少」。

结论先行：

- **①「蹭 Edge」走不通**（已实测：Edge 的 ffmpeg.dll 只导出 53 个符号，无 `avformat_open_input`/`avcodec_*`）。
- **②「Gitee 白嫖 CDN」走不通**（私有仓 403 / jsDelivr 不支持 Gitee / 公开要实名）。唯一活路是**分片源**（已落地，见 `ffmpeg_setup.rs`）。
- **③ 第一刀「别要 ffprobe」已完成** —— 直接省掉一个 87 MB 的二进制。
- **④ 本程序对 ffmpeg 的真实用量 ≈ 2–3%**（10 个解码器 / 6 个编码器 / 16 个滤镜 / 6 个解复用器 / 3 个协议 / 1 个硬解），
  其余 97% 是死重。**重编可到 15–20 MB（裁 76–82%），只留 x264 可到 7–10 MB（裁 88%+）。**
- **⑤ UPX 只能当过渡**：实测整包 zlib-9 可压到 29.7 MB（.text 压缩率 64.9%），UPX 现实区间 ~25–28 MB，
  **仍超 jsDelivr 的 20 MB 单文件线**，且有杀软误报。要进 jsDelivr / 单文件分发，必须重编。

---

## 一、这个程序到底用了 ffmpeg 的什么（2026-10-14 全量重抓）

源码里所有 `Command::new(ffmpeg)` 调用点（`decode.rs` / `export.rs` / `preview.rs` / `hw.rs` / `ffmpeg_setup.rs`）：

| # | 用途 | 命令形态 | 位置 |
|---|---|---|---|
| 1 | 探测时长/fps/源编码/码率 | `-hide_banner -nostdin -i <视频>`（不给输出，读 stderr） | `decode.rs` |
| 2 | 第 1 遍帧差 | `-i -vf scale=400:225:flags=area,format=gray -f rawvideo -pix_fmt gray -` | `decode.rs` |
| 3 | 第 2 遍 HUD | `-i -vf crop=360:150:1560:0,format=gray -f rawvideo -pix_fmt gray -` | `decode.rs` |
| 4 | 合并链（单管道双输出） | `-i -vf split[a][b];[a]format=yuv420p,scale=…,format=gray[a1];[b]format=yuv420p,crop=…,format=gray[b1];[b1]pad=400:150:0:0[b2];[a1][b2]vstack -f rawvideo …` | `decode.rs` |
| 5 | 段版（N 段并行） | ④ + `-ss`（`-i` 前）+ `-frames:v N`（`-i` 后） | `decode.rs` |
| 6 | 预览取帧 | `-ss t -i -frames:v 1 -vf scale…,format=gray -f rawvideo -pix_fmt gray -` | `preview.rs` |
| 7 | 关键帧扫描（切点吸附） | `-skip_frame nokey -i -vf showinfo -f null -` | `export.rs` |
| 8 | 音频轨探测 | `-i -map 0:a:0 -frames:a 1 -f null -` | `export.rs` |
| 9 | 导出·重编码 | `-i -filter_complex_script <脚本> -map [outv] -c:v <libx264\|libx265\|h264_nvenc\|hevc_nvenc> … -pix_fmt yuv420p -an -progress pipe:1 [-movflags +faststart] <out>` | `export.rs` |
| 10 | 音频·复制流剪接 | `-ss t1 -i -ss t2 -t d -vn -map 0:a:0 -c:a copy <seg.mka>`，再 `-f concat -safe 0 -i list -c copy <all.mka>` | `export.rs` |
| 11 | 音频·回退重编 | `-i -filter_complex_script <atrim/asetpts/concat> -map [outa] -c:a aac -b:a 192k <aud.m4a>` | `export.rs` |
| 12 | 关键帧无损直通 | `-ss -to -i -c copy -an <seg.mkv>` + concat 拼接（零重编码） | `export.rs` |
| 13 | 混流 | `-i 视频 -i 音频 -map 0:v -map 1:a? -c copy <out>` | `export.rs` |

导出滤镜脚本内容（`写滤镜脚本_模式`）：
`[0:v]trim=start_frame=s:end_frame=e,setpts=PTS-STARTPTS,fps=<fps>[vN]` → `concat=n=N:v=1:a=0`
（`fps=` **不能少**，见 MEMORY「NVENC 码率被 setpts 坑掉一个数量级」）。

### 由此推出的最小能力集（白名单）

| 类别 | 需要 | 现在装了多少 |
|---|---|---|
| **解码器** | h264（能力核查硬要求）、hevc、mpeg4、aac、opus、mp3、ac3、flac、vorbis、pcm_s16le、alac | **525**（用 10，占 1.9%） |
| **编码器** | libx264、libx265、h264_nvenc、hevc_nvenc、aac（音频回退）、wrapped_avframe（null 探测用） | **222**（用 6，占 2.7%） |
| **滤镜** | scale、format、crop、pad、split、vstack、trim、setpts、fps、atrim、asetpts、concat、showinfo、aresample（CUDA 档另需 scale_cuda、hwdownload） | **514**（用 16，占 3.1%） |
| **解复用器** | mov/mp4/m4a、matroska、flv、mpegts、avi、concat（列表） | **363** |
| **复用器** | mp4、matroska（mkv/mka）、rawvideo、null | **179** |
| **协议** | pipe、file、concat | **69** |
| **bsf** | aac_adtstoasc（mp4→mka 音频复制必须）、h264_mp4toannexb、hevc_mp4toannexb | ~100 |
| **硬解** | cuda（`-hwaccel cuda` + nvdec/cuvid） | **7**（cuda/vaapi/dxva2/qsv/d3d11va/d3d12va） |
| **像素格式** | gray、yuv420p、nv12 | **183** |

> 两个和旧版不同的点：
> 1. **音频解码器现在用得上** —— 音频轨探测（`-frames:a 1 -f null`）要真解一帧；
>    复制流路径不需要解码器，但回退重编需要 `aac` 编码器 + `aresample`。
> 2. **编码器是刚需** —— 导出四张正交表（CPU/GPU × 跟随源/H.264/H.265）全落在
>    libx264 / libx265 / h264_nvenc / hevc_nvenc 上。

---

## 二、当前二进制里装了什么（2026-10-14 实测）

`cat-ffmpeg/ffmpeg.exe` = gyan.dev **7.1-essentials_build**，`--enable-gpl --enable-version3 --enable-static`，
静态链了 **40+ 个第三方库**。

### PE 节区实测（python 解析节表）

| 节 | 文件内 | 说明 |
|---|---:|---|
| `.text` | **68.08 MB** | 全部机器码 |
| `.rdata` | 11.77 MB | 编解码器描述符表 / 滤镜表 / 字符串 |
| `.pdata`+`.xdata`+`.reloc` | 2.51 MB | 异常表 / 重定位 |
| 其余 | ~1.2 MB | data / idata / edata |
| **合计** | **83.58 MB** | = 87,638,016 B |

### 整包压缩率实测（zlib-9）

| 节 | 原始 | zlib-9 后 | 可压缩率 |
|---|---:|---:|---:|
| `.text` | 68.08 MB | 23.91 MB | **64.9%** |
| `.rdata` | 11.77 MB | 4.77 MB | 59.5% |
| **整包** | 83.58 MB | **29.66 MB** | 64.5% |

UPX 对 x64 代码通常比 zlib 再好 10–20% ⇒ 现实区间 **~25–28 MB**。
**结论：不重编只靠压缩，压不进 jsDelivr 的 20 MB 单文件线。**

### 本机可用的「量级锚点」

| 参照物 | 大小 | 含义 |
|---|---:|---|
| gyan.dev essentials（现状） | 83.58 MB | 全家桶静态构建 |
| Steam `libavcodec-62.dll` | 7.18 MB | 少量视频解码器的 avcodec（动态库） |
| VLC `libavcodec_plugin.dll` | 3.14 MB | 静态链 avcodec 的极简插件 |
| imageio_ffmpeg 自带 ffmpeg.exe | 87,638,016 B | **与 cat-ffmpeg 逐字节相同**（sha256 一致），同一份 gyan 构建 |

---

## 三、第一刀：干掉 ffprobe（已完成，省 87 MB）

原代码用 `ffprobe.exe -count_packets` 拿总帧数，那要求分发**第二个** 87 MB 的二进制。
改成从 `ffmpeg -i <文件>` 的 stderr 抠 `Duration:` × `<N> fps`：

| 来源 | 帧数 | 误差 |
|---|---:|---:|
| ffprobe（旧） | 57323 | — |
| 现在（`probe_frames`） | 57341 | +0.03% |
| 逐帧实测 | 57327 | +0.02% |

文件：`src/engine/decode.rs::probe_frames`。**一个 exe 全搞定。**

---

## 四、「蹭 Edge」为什么不行（实测数据）

```
Edge 154.0.4258.62\ffmpeg.dll   3.1 MB
  导出函数总数 53
  样例: av_buffer_create, av_dict_get, av_frame_alloc, av_malloc, av_packet_alloc,
        av_read_frame, av_seek_frame, av_rescale_q ...
  avformat_open_input / avcodec_find_decoder / avcodec_send_packet / sws_scale → 全部没有
```

Chromium 用自己魔改的 ffmpeg（`--disable-everything` + 私有头），只导出自己需要的几十个符号。
**没有 `avformat_open_input` 连文件都打不开，没有 `avcodec_*` 拿不到解码器。**

（「蹭系统 Media Foundation」是另一条已评估过的路：Win10/11 自带 H.264/H.265 MFT，
但 `h264_mf` 兼容性不如 libx264，且放弃 NVENC。留作备选，不作主线。）

---

## 五、真要瘦身：自己编一次

### 目标配置（`--disable-everything` + 白名单）

```bash
./configure \
  --disable-everything --disable-autodetect --disable-doc --disable-debug \
  --disable-network --disable-avdevice --disable-postproc \
  --enable-static --disable-shared \
  --enable-gpl --enable-version3 \
  --enable-libx264 --enable-libx265 --enable-ffnvcodec \
  --enable-hwaccel=cuda \
  --enable-protocol=pipe,file,concat \
  --enable-demuxer=mov,matroska,flv,mpegts,avi,concat \
  --enable-parser=h264,hevc,aac,opus,mp3,ac3,vorbis,flac \
  --enable-decoder=h264,hevc,mpeg4,aac,opus,mp3,ac3,flac,vorbis,pcm_s16le,alac,rawvideo \
  --enable-encoder=libx264,libx265,h264_nvenc,hevc_nvenc,aac \
  --enable-muxer=mp4,matroska,rawvideo,null \
  --enable-filter=scale,format,crop,pad,split,vstack,trim,setpts,fps,atrim,asetpts,concat,showinfo,aresample \
  --enable-filter=scale_cuda,hwdownload \
  --enable-bsf=aac_adtstoasc,h264_mp4toannexb,hevc_mp4toannexb
```

⚠️ **四个容易漏的**：

1. **`--enable-parser` 别忘** —— `--disable-everything` 连 bitstream parser 一起关，
   mp4 的 avcC 轨、裸 h264 流都走 parser。
2. **`rawvideo` 编解码 + muxer** —— 分析管道的输出就是它（`-f rawvideo -pix_fmt gray -`）。
3. **`null` muxer + `wrapped_avframe`** —— 关键帧扫描与音频探测用 `-f null -`。
4. **`concat` demuxer + protocol** —— 直通导出与音频拼接靠它读列表文件。
   `--enable-cuda-llvm` **不要开**（scale_cuda 用内嵌 PTX，不开能再省一大块 LLVM）。

### 体积预估（按本机锚点 + 典型静态库体积估算，非实测）

| 方案 | 预计 | 相对 83.58 MB | 依据 |
|---|---:|---:|---|
| 现状（gyan essentials） | 83.58 MB | — | 实测 |
| **全功能最小构建**（x264+x265+NVENC+CUDA） | **15–20 MB** | 裁 76–82% | 锚点：少量解码器的 avcodec ≈ 3–7 MB；libx264 ≈ 4.5 MB、libx265 ≈ 7 MB、nvenc/cuda 封装 ≈ 2 MB |
| **CPU-only**（x264+x265） | **11–15 MB** | 裁 82–87% | 去掉 ffnvcodec + cuda hwcontext |
| **只 x264**（放弃 HEVC 导出） | **7–10 MB** | 裁 88–92% | 再去掉 libx265 |
| 现状 + UPX（不重编的过渡） | ~25–28 MB | 裁 66–70% | 实测 zlib 29.7 MB，UPX 通常再好 10–20% |

> ⚠️ 这几个数字是**估算**，不是实测 —— 本机没有任何编译工具链
> （`gcc/g++/clang/make/nasm` 全无，也没有 MSYS2）。要拿真数字必须编一次。
> jsDelivr 的 20 MB 单文件线：**全功能最小构建能进（勉强），CPU-only 宽裕。**

---

## 六、分发渠道（Gitee 走不通之后的现状）

| 途径 | 单文件上限 | 现状 |
|---|---:|---|
| ~~Gitee raw~~ | — | ❌ 私有仓 403；jsDelivr 不支持 Gitee |
| **分片源（轻量云 + 云开发）** | 每片 8.76 MB × 10 | ✅ **当前落地路径**，客户端并行拉片 + 整体 SHA256 强校验 |
| GitHub Releases | 2 GB | 公开免实名，国内慢 |
| GitHub Raw + jsDelivr | **20 MB/文件** | 精简到 15–20 MB 后成立 |

**分片源常量与「精简」强耦合**（`ffmpeg_setup.rs`）：
`分片数 10` / `分片大小 8_763_802` / `末片大小 8_763_798` / `整体SHA256 2ce797a0…` / `权威文件大小 87_638_016`。
**换 ffmpeg 二进制 ⇒ 五个常量 + `tests::分片常量自洽` 全要改，分片要重切重传。**

### GPL 提示（无新增问题）

现状就是 `--enable-gpl --enable-libx264` 的 gyan 构建，**整个 ffmpeg.exe 是 GPLv3**。
本程序只是 `Command::new()` 调它（进程隔离 = 聚合，**不会传染**），
但分发要随附 ffmpeg LICENSE + 「如何获取对应源码」说明（`THIRD-PARTY-NOTICES.md` 已处理）。

---

## 七、建议的落地顺序

1. **✅ 已完成** —— 干掉 ffprobe（87.6 MB → 单二进制）；分片源下载 + SHA256 校验落地。
2. **下一步（要真瘦身时）** —— 装 MSYS2（~2 GB，首次编译 20–40 min），按 §5 configure 编一份。
   编完过**三道关**，缺一不可：
   1. **产品能力核查**：`-filters`/`-pix_fmts`/`-decoders` 逐词匹配必须全过（`ffmpeg_setup::核查`）；
   2. **`cargo test --release`**：`分片常量自洽` 会红 —— 改完五个常量再绿；
   3. **端到端回归**：31 分钟素材 `--bench` 判定与现状**逐位一致**（漏删可略增、**误删必须 0** —— P0 底线）。
3. **换二进制后**：重切分片、重传两个源、更新 `整体SHA256` 与 `ALLOW_UNVERIFIED` 收尾。
4. 若只想快点见到体积下降：先 UPX 顶一阵（~27 MB），但**别当成终点**。

---

## 附：本次核查用到的命令（2026-10-14）

```bash
# 能力盘点（525 解码 / 222 编码 / 514 滤镜 / 363 解复用 / 179 复用 / 69 协议 / 7 硬解）
ffmpeg -hide_banner -decoders | ...   # 逐类计数 + 与产品白名单交叉核对

# PE 节区 + 压缩率
python -c "..."      # 解析节表；zlib-9 逐节压缩

# 关键项核对（全部命中）
ffmpeg -filters | grep -E ' (scale|crop|format|pad|split|vstack|trim|setpts|fps|atrim|asetpts|concat|showinfo|aresample) '
ffmpeg -encoders | grep -E ' (libx264|libx265|h264_nvenc|hevc_nvenc|aac) '
ffmpeg -bsfs | grep -E '^(aac_adtstoasc|h264_mp4toannexb|hevc_mp4toannexb)$'
```

---

## 【实测收官 · 2026-10-14】自编译 ffmpeg_mui 已落地并超预期

- **实际尺寸 12.9 MB**（12,904 KB），比「15–20 MB」预估更优：
  - vs cat-ffmpeg 83.6 MB = **-84.6%**
  - vs 本仓库 full 功能自编译版 32.2 MB = **-60%**
  - **已进入 jsDelivr 20 MB 单文件线内 ✓**（且 12.9 MB 还有进一步压缩空间）
- 环境与全流程记录：`D:/ProgramData/ffmpeg_mui/BUILD_NOTES.md`
  （MSYS2 + CUDA 13.4 + ffmpeg 9.0.2 out-of-tree；南大镜像；sm_89 PTX）
- 配置要点：`--disable-everything` + 精确清单（解码器/滤镜/编码器白名单）
  + **`--enable-hwaccel=h264_nvdec,...` 不可忘**（否则 GPU 链静默回退软解）
- 该构建额外携带两项定制（分析侧 GPU 链所需）：
  1. `scale_cuda` 的 **`interp_algo=area`**（swscale area 核的 bit-exact CUDA 复刻）
  2. `scale_cuda` 的 **pts 传播修复**（上游缺陷：输出帧 NOPTS → 下游 framesync 错乱）
- 分发前待办：`--enable-libx264`（导出编码）按需加入评估 + 压缩（UPX/分片）进一步压线
