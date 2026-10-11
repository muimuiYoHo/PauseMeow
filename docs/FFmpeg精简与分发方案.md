# FFmpeg 精简与分发方案

> 结论先行：
> **①「蹭 Edge」走不通**（已实测，Edge 的 ffmpeg.dll 只导出 53 个符号，没有任何高层 API）。
> **②「Gitee 白嫖 CDN」也走不通**（你已实测：私有仓 403、jsDelivr 不支持 Gitee、公开要实名且 TOS 禁止）。
> **③ 真正能省的第一刀不是精简，是「别要 ffprobe」** —— 代码里已经砍掉，**直接省掉一个 87 MB 的二进制**。
> **④ 而「精简」的真正意义不是省流量，是把「能不能白嫖 CDN」变成「可以」** ——
> 压到 10 MB 以内就能进 **jsDelivr（GitHub 源，20 MB 限制）**，国内加速白嫖就成立了。

---

## 一、这个程序到底用了 ffmpeg 的什么

把源码里所有调用点抓出来，一共就 4 条命令（第 5 条是还没做的导出）：

| # | 用途 | 命令形态 |
|---|---|---|
| 1 | 探测时长/帧率 | `ffmpeg -hide_banner -nostdin -i <视频>`（只跑不输出，读 stderr） |
| 2 | 帧差扫描 | `ffmpeg ... -i <视频> -vf scale=400:225:flags=area,format=gray -f rawvideo -pix_fmt gray -` |
| 3 | HUD 扫描 | `ffmpeg ... -i <视频> -vf crop=360:150:1560:0,format=gray -f rawvideo -pix_fmt gray -` |
| 4 | 按需取帧 | `ffmpeg -ss <秒> -i <视频> -frames:v 1 -vf <同上> -f rawvideo -pix_fmt gray -` |
| 5 | （未实现）导出 | `-c copy` 或重编码 |

**由此推出来的「最小能力集」：**

| 类别 | 需要 | 不需要 |
|---|---|---|
| **解封装** | mov/mp4、matroska、flv、avi、mpegts | 其余 360 个 |
| **解码** | h264、hevc、vp8/vp9、av1、mpeg4、mjpeg | **所有音频解码器**、所有图片解码器 |
| **滤镜** | scale、crop、format | 其余 510 个（含 libass/libfreetype/libfribidi/libharfbuzz 整套字幕栈） |
| **封装** | rawvideo | 其余所有 |
| **协议** | file、pipe | 所有网络协议（rtmp/rtsp/srt/http/ssh…） |
| **编码** | 无（rawvideo 是内置未压缩） | **libx264 / libx265 / NVENC / AMF / QSV / libaom / libvpx…** |

> ⚠️ **两个反直觉的点**：
> 1. **音频一个都用不上**。我们只出 `-f rawvideo -pix_fmt gray`，音频流从头到尾没被解码。
>    而当前这份 build 塞了 opus/vorbis/flac/mp3lame/libgme/libopenmpt/libspeex/librubberband/libgsm…（光 `librubberband` 就是个几百 KB 的音频时间拉伸库）。
> 2. **导出如果只用 `-c copy`，连编码器都不需要**。要用 libx264 重编码的话，那是另一个话题（见 §4 GPL）。

---

## 二、第一刀：干掉 ffprobe（已完成，省 87 MB）

原代码用 `ffprobe.exe -count_packets` 拿总帧数，**那要求分发第二个 87 MB 的二进制**。

现在改成从 `ffmpeg -i <文件>` 的 stderr 里抠 `Duration:` 和 `<N> fps` 相乘：

```
Duration: 00:31:51.36  ×  30 fps  =  57341 帧
```

| 来源 | 帧数 | 误差 |
|---|---:|---:|
| ffprobe（旧） | 57323 | — |
| 我们现在算的 | 57341 | **+0.03%** |
| 逐帧实测 | 57327 | +0.02% |

**进度条完全够用，且一个 exe 全搞定。** 文件：`src/engine/decode.rs::probe_frames`。

---

## 三、「蹭 Edge」为什么不行（实测数据）

```
Edge 154.0.4258.62\ffmpeg.dll   3.1 MB
  导出函数总数 53，有名字的 53
  样例: av_buffer_create, av_dict_get, av_frame_alloc, av_malloc,
        av_packet_alloc, av_read_frame, av_seek_frame, av_rescale_q ...
  avformat_open_input / avcodec_find_decoder / avcodec_send_packet
  / avformat_alloc_context / sws_scale / avcodec_receive_frame   → 【全部没有】
```

Chromium 用的是**自己魔改过的 ffmpeg**（`--disable-everything` + 内部私有头文件），
静态链进 dll 后**只导出它自己需要的那几十个符号**，而且：

- **没有 `avformat_open_input`** → 连一个文件都打不开
- **没有任何 `avcodec_*` 高层 API** → 拿不到解码器
- **没有任何编码器** → 浏览器不需要编码
- ABI 跟上游 ffmpeg 不兼容 → 就算强行 `GetProcAddress` 也拼不起来

**结论：这条路不用试了。**（这也和之前 `借DLL与自研可行性评估.md` 的实测一致。）

### 那「蹭系统」呢？—— 这个倒是真的可以

| 能蹭的 | 说明 |
|---|---|
| **Media Foundation** | Windows 8+ **系统自带** H.264/H.265 编解码 MFT。<br>用 `--enable-mediafoundation` 编出来的 ffmpeg 可以调 `h264_mf` 解码器和编码器。<br>**省掉 libx264（GPL）+ h264 软解，体积和授权都干净。** |
| **Direct3D / DXVA2 / D3D11VA** | 硬解路径，同样是系统组件。但我们要的是灰度缩略图，硬解搬回内存反而更慢，**不划算**。 |

MF 的代价：Win7 没有（但 Win10/11 都有），且 `h264_mf` 的兼容性不如 libx264 稳。

---

## 四、真要瘦身：自己编一次

### 目标配置（只保留 §1 那点能力）

```bash
./configure \
  --disable-everything --disable-autodetect \
  --disable-doc --disable-debug --disable-network \
  --disable-avdevice --disable-postproc \
  --enable-static --disable-shared \
  --enable-protocol=file,pipe \
  --enable-demuxer=mov,matroska,flv,avi,mpegts,mjpeg \
  --enable-parser=h264,hevc,av1,vp9,mpeg4video \
  --enable-decoder=h264,hevc,vp8,vp9,av1,mpeg4,mjpeg \
  --enable-decoder=rawvideo \
  --enable-encoder=rawvideo \
  --enable-muxer=rawvideo \
  --enable-filter=scale,crop,format,null \
  --enable-swscale --enable-avfilter \
  --enable-mediafoundation \        # 导出要用 MF 编码时加
  --enable-muxer=mp4,matroska       # 导出要用时加
```

### 体积预估

| 方案 | 预计 | 依据 |
|---|---:|---|
| 现在这份（gyan.dev essentials，静态全量） | **87.6 MB** | 实测 |
| `--disable-everything` + 上面那套 | **约 8–14 MB** | 主要剩下 libavformat 的 mov/mkv 解封装 + h264/hevc 解码 + swscale |
| 再去掉 hevc/av1/vp9，只留 h264 | **约 6–8 MB** | 素材确定是 H.264 时可以这么干 |
| 上面再 UPX 压缩 | **约 3–5 MB** | ⚠️ 杀软误报率大幅上升，不推荐 |

> ⚠️ 这几个数字是**按模块估算**，不是实测 —— 本机没有任何编译工具链
> （`gcc/g++/clang/cl/make/nasm` 全部没有，也没有 MSYS2）。要拿到真数字必须编一次。

### 怎么编（两条路）

1. **装 MSYS2 + 编译**（约 2 GB 工具链，首次编译 20–40 分钟）
   参考 <https://trac.ffmpeg.org/wiki/CompilationGuide/MSVC> 或 MSYS2 的 `mingw-w64-x86_64-ffmpeg` 打包脚本。
2. **找现成的 minimal/shared build** 先量一下量级（BtbN、gyan 都有 shared 版），
   确认数字再决定值不值得自己编。

---

## 五、分发：Gitee 到底能不能白嫖

### 官方配额（社区版 / 免费）

| 项 | 限额 |
|---|---|
| 单仓库容量 | **500 MB** |
| **仓库内单文件** | **50 MB** ← 83.6 MB 的 ffmpeg.exe **放不进 git 仓库** |
| **附件 / Release 资产单文件** | **100 MB** ← 87.6 MB 的 ffmpeg **塞得进这里** |
| 用户总容量 | 5 GB |

所以：**把 ffmpeg.exe 作为 Release 附件挂上去是可行的**，直接 `git push` 进仓库则超限
（除非用 Gitee LFS，免费额度 1 GB 但同样受"单文件"约束）。

### ⚠️ 但有两个坑必须知道

1. **条款风险**：Gitee 用户协议里明确不欢迎把仓库/附件当"网盘 / 文件分发 / CDN"用途。
   放一个 ffmpeg.exe 作为项目的配套下载，属于常见做法；**但如果流量被判定为在用 Gitee 当 CDN，账号可能被限流**。
2. **GPL 传染性**：
   gyan.dev 的 essentials build 是 `--enable-gpl --enable-libx264`，**整个 ffmpeg.exe 是 GPLv3**。
   - 你**只是 `Command::new()` 调它**（进程隔离），**你的程序不会被传染**（这是「聚合」不是「衍生」）✅
   - 但**分发时**要随附：ffmpeg 的 LICENSE + 一份「如何获取对应源码」的说明（指向 <https://ffmpeg.org/> 或 gyan.dev 的源码页）✅
   - 别掺进你的安装包又不给许可证，那是真违规。

### ❗ 现实是：你已经试过了，这条路被堵死

（本节来自上一次的实操记录）

你在 Gitee 建了 `muimuiYoHo/cat-ffmpeg`，把 83.6 MiB 的 `ffmpeg.exe` 推上去了（commit `373482a`，主线 `main`）。
结果：

| 想做的事 | 实际结果 |
|---|---|
| 匿名拉 `raw/main/ffmpeg.exe` | **403** —— 仓库是**私有**的 |
| 走 jsDelivr 加速 | **403**，而且 **jsDelivr 早已不支持 Gitee**（只支持 GitHub / npm） |
| 改成公开仓库 | 需要**实名认证**；且 TOS 禁止当文件分发用（封号风险） |

**结论：Gitee 这条"白嫖 CDN"的路，无论公开还是私有都走不通。**

### 真能走的路

| 途径 | 单文件上限 | 备注 |
|---|---:|---|
| **GitHub Releases** | **2 GB** | 公开无需实名，最宽松。国内下载慢（1–4 MB/s 也常有） |
| **GitHub Raw + jsDelivr** | **20 MB/文件** | jsDelivr 支持 GitHub ✅ → 国内 CDN 加速。<br>**这正是"精简到 10 MB"的最大价值：能进 jsDelivr** |
| **对象存储默认域直链** | — | 腾讯云 COS 默认域可直接外链（**阿里云 OSS 默认域强制下载，不可用**）。有免费额度 |
| **免费域名 + Cloudflare R2** | — | `eu.org` / `us.kg` + CF R2（**出口流量免费**），走境外但稳定 |
| **买域名 + ICP 备案 + 国内 CDN** | — | 唯一"又快又正规"的路，但要钱要备案 |
| **让用户自备** | — | 现状；`resolve_ffmpeg()` 已会探测同目录 / PATH / 已知路径 |

### 💡 所以「精简」的真正意义不只是省空间

如果 ffmpeg 能压到 **10 MB 以内**：

1. **能进 jsDelivr**（20 MB 限制内）→ 国内 CDN 免费加速就成立了；
2. 甚至可以**整包塞进 GitHub Raw**，不需要 Release；
3. exe 本体 10.9 MB + ffmpeg 10 MB ≈ 21 MB，**"先下载 ffmpeg 再启动"的体验成本变得可接受**。

**换句话说：精简不是为了省流量，是为了把"能不能白嫖 CDN"这道选择题变成"可以"。**

---

## 六、建议的落地顺序

1. **✅ 已完成** —— 干掉 `ffprobe` 依赖（`probe_frames` 改用 `ffmpeg -i`）。**175 MB → 87.6 MB**。
2. **下一步（半小时）** —— 在 `resolve_ffmpeg()` 旁边加「首次启动引导」：
   找不到 ffmpeg 时给一个下载地址 + **放到 exe 同目录即自动识别**的说明。
   地址先用 GitHub Releases（公开、无大小烦恼），不折腾 Gitee 了。
3. **要真瘦身再做的事** —— 装 MSYS2，按 §4 的 configure 编一份 **≈10 MB** 的版本：
   - 实测在《明日方舟》素材上跑通 `--bench`（判据结果要和现在**完全一致**）与 `--grab`；
   - 然后传到 **GitHub Release**，再挂 jsDelivr；
   - 客户端加个「下载 + SHA256 校验 + 缓存到 `%LOCALAPPDATA%`」的小逻辑。
4. **导出功能（P1）** —— 如果只做 `-c copy`（无损直切），编码器一个都不用带；
   若要重编码，优先 `h264_mf`（系统自带，免 GPL），libx264 作为可选回退。

### 一句话取舍

| 你想要 | 代价 |
|---|---|
| 现在就分发 | 87.6 MB，只能走 GitHub Release / 对象存储（国内慢） |
| 精简后分发 | 装一次 MSYS2 + 编一次；换来 10 MB + 能进 jsDelivr |
| 完全不分发 | 让用户自备（现状），代码已经会自动探测 |

---

## 附：本次核查用到的命令

```bash
# Edge 的 ffmpeg.dll 导出了什么（自写 PE 导出表解析）
python -c "..."      # 见会话记录；结果：53 个符号，无 avformat_/avcodec_

# 当前 build 的能力盘点
ffmpeg -decoders   # 533 个
ffmpeg -encoders   # 230 个
ffmpeg -demuxers   # 365 个
ffmpeg -filters    # 514 个

# 新旧帧数探测对比
ffprobe -v error -select_streams v:0 -count_packets \
        -show_entries stream=nb_read_packets -of csv=p=0 "明日方舟(282).mp4"   # 57323
ffmpeg -hide_banner -nostdin -i "明日方舟(282).mp4" 2>&1 | grep -E "Duration| fps"  # → 57341
```
