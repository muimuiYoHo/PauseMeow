// NCC point-wise matching: CPU scalar vs CUDA kernel benchmark.
//
// Goal: answer "is it better to put frame-diff / NCC on the GPU?".
// On the CPU side the project uses an AVX2 ncc_simd (measured 2.14 ms/frame single-thread).
// This implements the SAME math on GPU and measures kernel time + transfer cost.
//
// Same decision semantics as hud.rs:
//   NCC = [Sum(I*T) - Sum(I)*Tbar] / [ sqrt(Sum(I^2) - Sum(I)*Ibar) * ||T - Tbar|| ]
// Each anchor does a +-SEARCH_R micro search, taking the max.
//
// NOTE: all identifiers AND comments are ASCII on purpose. nvcc's front end
// mis-parses UTF-8 Chinese here (identifiers -> "unrecognized token",
// comments -> "expected a declaration"), so keep this file pure ASCII.

#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <cmath>
#include <vector>
#include <string>
#include <chrono>
#include <algorithm>
#include <cuda_runtime.h>

#define CK(x) do { cudaError_t e = (x); if (e != cudaSuccess) { \
    printf("  [CUDA error] %s @ %s:%d\n", cudaGetErrorString(e), __FILE__, __LINE__); exit(1);} } while(0)

// Constants kept identical to hud.rs
static const int W = 360, H = 150, PX = W * H;
static const int R = 4, SPAN = 2 * R + 1, NPOS = SPAN * SPAN;   // 9 x 9 = 81
static const int NA = 4;
static const int MAX_TPL = 104 * 87;                            // largest template pixel count

struct Tpl {
    const char *name;
    int w, h, ax, ay;
    std::vector<float> d;   // grayscale (0..255 as float)
    float mean, norm;
};

static Tpl g_tpls[NA];

// nvcc rejects aggregate initializers for structs holding std::vector
// ("too many initializer values"), so fill at runtime instead.
static void init_tpls() {
    const char *names[NA] = {"pause", "resume", "spd1", "spd2"};
    int ws[NA]  = {104, 67, 29, 40};
    int hs[NA]  = { 87, 53, 46, 51};
    int axs[NA] = {201, 220, 49, 45};
    int ays[NA] = { 37, 54, 40, 39};
    for (int a = 0; a < NA; ++a) {
        g_tpls[a].name = names[a];
        g_tpls[a].w = ws[a];   g_tpls[a].h = hs[a];
        g_tpls[a].ax = axs[a]; g_tpls[a].ay = ays[a];
        g_tpls[a].mean = 0.0f; g_tpls[a].norm = 1.0f;
    }
}

static std::vector<unsigned char> read_file(const char *p) {
    FILE *f = fopen(p, "rb");
    if (!f) { printf("  cannot open %s\n", p); exit(1); }
    fseek(f, 0, SEEK_END); long n = ftell(f); fseek(f, 0, SEEK_SET);
    std::vector<unsigned char> v(n);
    if (fread(v.data(), 1, n, f) != (size_t)n) { printf("  short read %s\n", p); exit(1); }
    fclose(f);
    return v;
}

static double now_s() {
    using namespace std::chrono;
    return duration<double>(steady_clock::now().time_since_epoch()).count();
}

// CPU scalar reference (same algorithm as Rust ncc_scalar).
static inline float ncc_at(const unsigned char *img, const Tpl &t, int x, int y) {
    if (x < 0 || y < 0 || x + t.w > W || y + t.h > H) return 0.0f;
    float s1 = 0, s2 = 0, sc = 0;
    for (int yy = 0; yy < t.h; ++yy) {
        const unsigned char *row = img + (size_t)(y + yy) * W + x;
        const float *trow = &t.d[(size_t)yy * t.w];
        for (int xx = 0; xx < t.w; ++xx) {
            float I = (float)row[xx], T = trow[xx];
            s1 += I; s2 += I * I; sc += I * T;
        }
    }
    int n = t.w * t.h;
    float mean = s1 / (float)n;
    float num = sc - s1 * t.mean;
    float var = fmaxf(0.0f, s2 - s1 * mean);
    float den = t.norm * sqrtf(var);
    if (den <= 1e-6f) return 0.0f;
    return fminf(1.0f, fmaxf(-1.0f, num / den));
}

static void cpu_all(const unsigned char *frames, int nframes, float *out) {
    for (int f = 0; f < nframes; ++f) {
        const unsigned char *img = frames + (size_t)f * PX;
        for (int a = 0; a < NA; ++a) {
            const Tpl &t = g_tpls[a];
            float best = -1.0f;
            for (int dy = -R; dy <= R; ++dy)
                for (int dx = -R; dx <= R; ++dx) {
                    float v = ncc_at(img, t, t.ax + dx, t.ay + dy);
                    if (v > best) best = v;
                }
            out[f * NA + a] = best > 0 ? best : 0;
        }
    }
}

// GPU kernel: one thread per (frame, anchor, position). Emits 81 scores;
// a second kernel reduces them to the max.
__global__ void ncc_kernel(const unsigned char *__restrict__ frames,
                           const float *__restrict__ tpl,      // flattened [a * MAX_TPL + i]
                           const float *__restrict__ tmean,
                           const float *__restrict__ tnorm,
                           const int *__restrict__ tw,
                           const int *__restrict__ th,
                           const int *__restrict__ ax,
                           const int *__restrict__ ay,
                           float *__restrict__ scores,          // nframes x NA x NPOS
                           int total) {
    int idx = blockIdx.x * blockDim.x + threadIdx.x;
    if (idx >= total) return;

    int pos = idx % NPOS;
    int a   = (idx / NPOS) % NA;
    int f   = idx / (NPOS * NA);

    int dx = pos % SPAN - R;
    int dy = pos / SPAN - R;
    int x0 = ax[a] + dx, y0 = ay[a] + dy;
    int w = tw[a], h = th[a];

    if (x0 < 0 || y0 < 0 || x0 + w > W || y0 + h > H) { scores[idx] = 0.0f; return; }

    const unsigned char *img = frames + (size_t)f * PX;
    const float *T = tpl + (size_t)a * MAX_TPL;

    float s1 = 0, s2 = 0, sc = 0;
    for (int yy = 0; yy < h; ++yy) {
        const unsigned char *row = img + (size_t)(y0 + yy) * W + x0;
        const float *trow = T + (size_t)yy * w;
        for (int xx = 0; xx < w; ++xx) {
            float I = (float)row[xx], TT = trow[xx];
            s1 += I; s2 += I * I; sc += I * TT;
        }
    }
    int n = w * h;
    float mean = s1 / (float)n;
    float num = sc - s1 * tmean[a];
    float var = fmaxf(0.0f, s2 - s1 * mean);
    float den = tnorm[a] * sqrtf(var);
    float v = (den <= 1e-6f) ? 0.0f : fminf(1.0f, fmaxf(-1.0f, num / den));
    scores[idx] = v > 0 ? v : 0;
}

__global__ void reduce_max(const float *__restrict__ scores, float *__restrict__ out, int nframes) {
    int idx = blockIdx.x * blockDim.x + threadIdx.x;
    if (idx >= nframes * NA) return;
    const float *p = scores + (size_t)idx * NPOS;
    float best = -1.0f;
    #pragma unroll
    for (int i = 0; i < NPOS; ++i) if (p[i] > best) best = p[i];
    out[idx] = best > 0 ? best : 0;
}

int main(int argc, char **argv) {
    init_tpls();
    int nframes = (argc > 1) ? atoi(argv[1]) : 2000;

    // Load templates
    std::vector<float> tpl_flat(NA * MAX_TPL, 0.0f);
    float tmean[NA], tnorm[NA]; int tw[NA], th[NA], tax[NA], tay[NA];
    for (int a = 0; a < NA; ++a) {
        std::string fn = std::string("tpl_") + g_tpls[a].name + ".gray";
        auto raw = read_file(fn.c_str());
        int w = g_tpls[a].w, h = g_tpls[a].h;
        if ((int)raw.size() != w * h) { printf("  tpl size mismatch %s\n", fn.c_str()); return 1; }
        std::vector<float> d(w * h);
        for (int i = 0; i < w * h; ++i) d[i] = (float)raw[i];
        double s = 0; for (float v : d) s += v;
        float mean = (float)(s / (w * h));
        double ss = 0; for (float v : d) { double dd = v - mean; ss += dd * dd; }
        float norm = (float)sqrt(ss); if (norm < 1e-6f) norm = 1e-6f;
        g_tpls[a].d = d; g_tpls[a].mean = mean; g_tpls[a].norm = norm;
        memcpy(&tpl_flat[(size_t)a * MAX_TPL], d.data(), sizeof(float) * w * h);
        tmean[a] = mean; tnorm[a] = norm; tw[a] = w; th[a] = h;
        tax[a] = g_tpls[a].ax; tay[a] = g_tpls[a].ay;
    }

    // Load frames
    auto frames = read_file("frames.gray");
    int avail = (int)(frames.size() / PX);
    if (nframes > avail) nframes = avail;

    printf("\n===== NCC bench: CPU scalar vs CUDA kernel =====\n");
    printf("  frames = %d (%dx%d gray)   anchors = %d  +-%d search = %d pos\n",
           nframes, W, H, NA, R, NPOS);
    printf("  NCC tasks per frame = %d, total = %d\n", NA * NPOS, nframes * NA * NPOS);

    // CPU baseline (single thread, scalar)
    std::vector<float> cpu_out(nframes * NA, 0.0f);
    double t0 = now_s();
    cpu_all(frames.data(), nframes, cpu_out.data());
    double cpu_s = now_s() - t0;
    printf("\n  -- CPU scalar (single thread) --\n");
    printf("    total %.3f s    %.3f ms/frame\n", cpu_s, cpu_s * 1000.0 / nframes);

    // GPU
    unsigned char *d_frames = nullptr;
    float *d_tpl = nullptr, *d_scores = nullptr, *d_out = nullptr;
    float *d_tmean = nullptr, *d_tnorm = nullptr;
    int *d_tw = nullptr, *d_th = nullptr, *d_ax = nullptr, *d_ay = nullptr;

    CK(cudaMalloc(&d_frames, (size_t)nframes * PX));
    CK(cudaMalloc(&d_tpl, sizeof(float) * tpl_flat.size()));
    CK(cudaMalloc(&d_scores, sizeof(float) * (size_t)nframes * NA * NPOS));
    CK(cudaMalloc(&d_out, sizeof(float) * nframes * NA));
    CK(cudaMalloc(&d_tmean, sizeof(float) * NA));
    CK(cudaMalloc(&d_tnorm, sizeof(float) * NA));
    CK(cudaMalloc(&d_tw, sizeof(int) * NA));
    CK(cudaMalloc(&d_th, sizeof(int) * NA));
    CK(cudaMalloc(&d_ax, sizeof(int) * NA));
    CK(cudaMalloc(&d_ay, sizeof(int) * NA));

    CK(cudaMemcpy(d_tpl, tpl_flat.data(), sizeof(float) * tpl_flat.size(), cudaMemcpyHostToDevice));
    CK(cudaMemcpy(d_tmean, tmean, sizeof(float) * NA, cudaMemcpyHostToDevice));
    CK(cudaMemcpy(d_tnorm, tnorm, sizeof(float) * NA, cudaMemcpyHostToDevice));
    CK(cudaMemcpy(d_tw, tw, sizeof(int) * NA, cudaMemcpyHostToDevice));
    CK(cudaMemcpy(d_th, th, sizeof(int) * NA, cudaMemcpyHostToDevice));
    CK(cudaMemcpy(d_ax, tax, sizeof(int) * NA, cudaMemcpyHostToDevice));
    CK(cudaMemcpy(d_ay, tay, sizeof(int) * NA, cudaMemcpyHostToDevice));

    printf("\n  -- GPU (batched, includes H2D) --\n");
    printf("    %-10s %-12s %-12s %-12s %s\n", "batch", "Kernel(ms)", "H2D(ms)", "total(ms)", "vs CPU 1-thread");

    unsigned char *h_pin = nullptr;
    CK(cudaMallocHost(&h_pin, (size_t)PX * 2048));

    for (int batch : {1, 8, 32, 128, 512, 2048}) {
        if (batch > nframes) continue;
        int nthreads = 256;
        double tk = 0, tt = 0;
        for (int rep = 0; rep < 3; ++rep) {
            tk = 0; tt = 0;
            for (int start = 0; start < nframes; start += batch) {
                int nthis = std::min(batch, nframes - start);

                double a0 = now_s();
                memcpy(h_pin, frames.data() + (size_t)start * PX, (size_t)nthis * PX);
                CK(cudaMemcpyAsync(d_frames + (size_t)start * PX, h_pin, (size_t)nthis * PX,
                                   cudaMemcpyHostToDevice, 0));
                CK(cudaDeviceSynchronize());
                double a1 = now_s();
                tt += a1 - a0;

                int ntask = nthis * NA * NPOS;
                ncc_kernel<<<(ntask + nthreads - 1) / nthreads, nthreads>>>(
                    d_frames + (size_t)start * PX, d_tpl, d_tmean, d_tnorm,
                    d_tw, d_th, d_ax, d_ay, d_scores, ntask);
                CK(cudaDeviceSynchronize());
                double a2 = now_s();
                tk += a2 - a1;
            }
        }
        printf("    %-10d %-12.1f %-12.1f %-12.1f %.2fx\n",
               batch, tk * 1000, tt * 1000, (tk + tt) * 1000, cpu_s / (tk + tt));
    }

    // All-at-once (ideal case: whole clip resident in VRAM)
    {
        int nthreads = 256;
        int total = nframes * NA * NPOS;
        double t1 = now_s();
        CK(cudaMemcpy(d_frames, frames.data(), (size_t)nframes * PX, cudaMemcpyHostToDevice));
        double t2 = now_s();
        ncc_kernel<<<(total + nthreads - 1) / nthreads, nthreads>>>(
            d_frames, d_tpl, d_tmean, d_tnorm, d_tw, d_th, d_ax, d_ay, d_scores, total);
        CK(cudaDeviceSynchronize());
        double t3 = now_s();
        printf("\n  -- all-in-VRAM (%d frames) --\n", nframes);
        printf("    H2D  %.1f ms (%.2f GB/s)\n", (t2 - t1) * 1000,
               (double)(nframes * PX) / (t2 - t1) / 1e9);
        printf("    kernel %.1f ms\n", (t3 - t2) * 1000);
        printf("    total  %.1f ms  => vs CPU 1-thread %.1fx\n", (t3 - t1) * 1000, cpu_s / (t3 - t1));
    }

    // Correctness check
    CK(cudaMemcpy(d_frames, frames.data(), (size_t)nframes * PX, cudaMemcpyHostToDevice));
    int nthreads = 256, total = nframes * NA * NPOS;
    ncc_kernel<<<(total + nthreads - 1) / nthreads, nthreads>>>(
        d_frames, d_tpl, d_tmean, d_tnorm, d_tw, d_th, d_ax, d_ay, d_scores, total);
    CK(cudaDeviceSynchronize());
    reduce_max<<<(nframes * NA + nthreads - 1) / nthreads, nthreads>>>(d_scores, d_out, nframes);
    CK(cudaDeviceSynchronize());

    std::vector<float> gpu_out(nframes * NA);
    CK(cudaMemcpy(gpu_out.data(), d_out, sizeof(float) * nframes * NA, cudaMemcpyDeviceToHost));

    double maxd = 0; int nbad = 0;
    for (size_t i = 0; i < gpu_out.size(); ++i) {
        double d = fabs(gpu_out[i] - cpu_out[i]);
        if (d > maxd) maxd = d;
        if (d > 1e-3) ++nbad;
    }
    printf("\n  -- correctness (GPU vs CPU, per frame per anchor) --\n");
    printf("    max diff %.2e   over 1e-3: %d / %zu\n", maxd, nbad, gpu_out.size());
    printf("    => %s\n", nbad == 0 ? "MATCH (float order differs, 1e-3 tolerance is expected)"
                                    : "MISMATCH");

    cudaFreeHost(h_pin);
    cudaFree(d_frames); cudaFree(d_tpl); cudaFree(d_scores); cudaFree(d_out);
    cudaFree(d_tmean); cudaFree(d_tnorm); cudaFree(d_tw); cudaFree(d_th);
    cudaFree(d_ax); cudaFree(d_ay);
    printf("\n");
    return 0;
}
