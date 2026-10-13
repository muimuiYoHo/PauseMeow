# -*- coding: utf-8 -*-
"""
PyNvVideoCodec (NVDEC/GPU) vs CPU 软解 —— 对照 benchmark
视频: D:\\nv1.mp4  (通用-1.mp4, 1920x1080@30, 948s, 28432 帧)

三路对比（都只做「解码出帧」，不做后处理，保证同口径）：
  A. NVDEC  —— PyNvVideoCodec CreateDecoder（RTX 4060 硬解）
  B. ffmpeg —— h264 软件解码，输出 null
  C. cv2    —— VideoCapture 软件解码，逐帧取

每路测: 帧数 / 耗时 / fps / 进程 CPU 时间(核·秒) / 平均占核数
"""
import os, sys, time, subprocess, argparse, json, re

VIDEO = r"D:\nv1.mp4"
FFMPEG = r"D:\work\MeowZanting\cat-ffmpeg\ffmpeg.exe"


def cpu_now():
    import psutil
    t = psutil.Process().cpu_times()
    return t.user + t.system, time.perf_counter()


# ---------------- A. NVDEC ----------------
def bench_nvdec(limit=None, gpu_id=0):
    import PyNvVideoCodec as nvc

    c0, _ = cpu_now()

    nv_dmx = nvc.CreateDemuxer(filename=VIDEO)
    nv_dec = nvc.CreateDecoder(
        gpuid=gpu_id,
        codec=nv_dmx.GetNvCodecId(),
        usedevicememory=True,
        bWaitForSessionWarmUp=True,
    )

    init_ms = nv_dec.GetSessionInitTime() / 1000.0
    caps = nvc.GetDecoderCaps()
    nvenc_eng = caps.get("num_decoder_engines", "?") if isinstance(caps, dict) else "?"

    n = 0
    t0 = time.perf_counter()
    for packet in nv_dmx:
        for _frame in nv_dec.Decode(packet):
            n += 1
            if limit and n >= limit:
                break
        if limit and n >= limit:
            break
        if n % 4000 < 100:
            el = time.perf_counter() - t0
            print(f"  [nvdec] {n} frames  {n/max(el,1e-9):.1f} fps", flush=True)

    wall = time.perf_counter() - t0
    init_ms = nv_dec.GetSessionInitTime() / 1000.0
    wall -= init_ms                      # 官方口径：扣掉 session 初始化
    wall = max(wall, 1e-9)
    cpu, _ = cpu_now()
    del nv_dec, nv_dmx

    return dict(name="NVDEC (PyNvVideoCodec)", frames=n, wall=wall, cpu=cpu - c0,
                fps=n / wall, cores=(cpu - c0) / wall, engines=nvenc_eng)


# ---------------- B. ffmpeg 软解 ----------------
def bench_ffmpeg(limit=None, threads=0, sw=None):
    cmd = [FFMPEG, "-hide_banner", "-benchmark"]
    if sw:
        cmd += ["-hwaccel", sw]
    if threads:
        cmd += ["-threads", str(threads)]
    cmd += ["-i", VIDEO]
    if limit:
        cmd += ["-frames:v", str(limit)]
    cmd += ["-an", "-f", "null", "-"]

    c0, w0 = cpu_now()
    pr = subprocess.Popen(cmd, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
    _, err = pr.communicate()
    wall = time.perf_counter() - w0
    cpu, _ = cpu_now()

    txt = err.decode("utf-8", "ignore")
    fps = 0.0
    frames = 0
    for line in txt.splitlines():
        s = line.strip()
        if s.startswith("bench:") and "fps" in s:
            m = re.search(r"(\d+\.?\d*) fps", s)
            if m:
                fps = float(m.group(1))
        m2 = re.search(r"frame=\s*(\d+)", s)
        if m2:
            frames = int(m2.group(1))

    label = "ffmpeg 软解" + (f" t={threads}" if threads else " t=auto")
    if sw == "cuda":
        label = "ffmpeg cuvid(NVDEC)"
    elif sw:
        label = f"ffmpeg {sw}"
    return dict(name=label, frames=frames, wall=wall, cpu=cpu - c0,
                fps=fps, cores=(cpu - c0) / wall)


# ---------------- C. cv2 软解 ----------------
def bench_cv2(limit=None):
    import cv2
    c0, w0 = cpu_now()
    cap = cv2.VideoCapture(VIDEO)
    n = 0
    while True:
        ok, img = cap.read()
        if not ok:
            break
        n += 1
        if limit and n >= limit:
            break
    wall = time.perf_counter() - w0
    cpu, _ = cpu_now()
    cap.release()
    return dict(name="cv2 软解", frames=n, wall=wall, cpu=cpu - c0,
                fps=n / wall, cores=(cpu - c0) / wall)


if __name__ == "__main__":
    ap = argparse.ArgumentParser()
    ap.add_argument("--mode", default="all")
    ap.add_argument("--limit", type=int, default=0, help="帧数上限, 0=全片")
    args = ap.parse_args()
    limit = args.limit or None

    plan = []
    if args.mode in ("all", "nvdec"):
        plan.append(("NVDEC (PyNvVideoCodec)", lambda: bench_nvdec(limit)))
    if args.mode in ("all", "ffmpeg"):
        plan.append(("ffmpeg cuvid(NVDEC)", lambda: bench_ffmpeg(limit, sw="cuda")))
        plan.append(("ffmpeg 软解 t=auto", lambda: bench_ffmpeg(limit)))
        plan.append(("ffmpeg 软解 t=1", lambda: bench_ffmpeg(limit, threads=1)))
        plan.append(("ffmpeg 软解 t=4", lambda: bench_ffmpeg(limit, threads=4)))
        plan.append(("ffmpeg 软解 t=8", lambda: bench_ffmpeg(limit, threads=8)))
    if args.mode in ("all", "cv2"):
        plan.append(("cv2 软解", lambda: bench_cv2(limit)))

    results = []
    for label, fn in plan:
        print(f">>> {label}", flush=True)
        try:
            results.append(fn())
        except Exception as e:
            print(f"    !! 失败: {type(e).__name__}: {e}", flush=True)

    print("\n" + "=" * 100)
    print(f"{'路径':<26}{'帧数':>8}{'耗时s':>9}{'fps':>10}{'核·s':>9}{'平均占核':>10}")
    print("-" * 100)
    for r in results:
        print(f"{r['name']:<26}{r['frames']:>8}{r['wall']:>9.2f}{r['fps']:>10.1f}"
              f"{r['cpu']:>9.1f}{r['cores']:>10.2f}")
    print("=" * 100)
    if results:
        base = results[0]
        print(f"\n以 {base['name']} 为基准:")
        for r in results[1:]:
            print(f"  {r['name']:<26} fps {base['fps']/max(r['fps'],1e-9):.2f}×   "
                  f"耗时 {r['wall']/base['wall']:.2f}×   占核 {r['cores']/max(base['cores'],1e-9):.2f}×")

    os.makedirs("开发工具/nvdec_py", exist_ok=True)
    out = "开发工具/nvdec_py/result_%s.json" % (args.mode if args.mode != "all" else "all")
    with open(out, "w", encoding="utf-8") as f:
        json.dump(results, f, ensure_ascii=False, indent=2)
    print("\n结果已写入:", out)