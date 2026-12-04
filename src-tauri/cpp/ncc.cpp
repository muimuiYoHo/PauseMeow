// 暂停喵 NCC 加速模块实现（C++20 / MSVC / AVX2 + FMA）
#include "ncc.h"

#include <algorithm>
#include <cmath>
#include <new>
#include <vector>

#include <immintrin.h>

struct NccProbe {
    int ax, ay, w, h, r;
    std::vector<float> d;  // 模板灰度（f32）
    float mean;
    float norm;
};

struct HmNcc {
    std::vector<NccProbe> ps;
    int iw = 0, ih = 0;
    std::vector<std::vector<float>> frames;  // 最多 4 份 f32 图，按尺寸复用
};

namespace {

inline float hsum(__m256 v) {
    __m128 lo = _mm256_castps256_ps128(v);
    __m128 hi = _mm256_extractf128_ps(v, 1);
    __m128 s = _mm_add_ps(lo, hi);
    s = _mm_hadd_ps(s, s);
    s = _mm_hadd_ps(s, s);
    return _mm_cvtss_f32(s);
}

// u8 → f32（8 像素/轮）
void to_f32(const uint8_t* src, float* dst, int n) {
    int i = 0;
    for (; i + 8 <= n; i += 8) {
        __m128i b = _mm_loadl_epi64(reinterpret_cast<const __m128i*>(src + i));
        _mm256_storeu_ps(dst + i, _mm256_cvtepi32_ps(_mm256_cvtepu8_epi32(b)));
    }
    for (; i < n; ++i) dst[i] = static_cast<float>(src[i]);
}

// 在 n 帧上同时搜一个探针：模板每 8 像素只读一次（这是批处理的全部意义）
template <int N>
void search_probe(const NccProbe& p, const float* const* frames, int iw, int ih, float* out) {
    const int w = p.w, h = p.h, r = p.r;
    const float npix = static_cast<float>(w * h);

    float best[N];
    for (int k = 0; k < N; ++k) {
        best[k] = -1.0f;
        out[k] = 0.0f;
    }

    for (int dy = -r; dy <= r; ++dy) {
        for (int dx = -r; dx <= r; ++dx) {
            const int x = p.ax + dx;
            const int y = p.ay + dy;
            if (x < 0 || y < 0 || x + w > iw || y + h > ih) continue;

            __m256 vdot[N], vsum[N], vsq[N];
            for (int k = 0; k < N; ++k) {
                vdot[k] = _mm256_setzero_ps();
                vsum[k] = _mm256_setzero_ps();
                vsq[k] = _mm256_setzero_ps();
            }
            float tdot[N], tsum[N], tsq[N];
            for (int k = 0; k < N; ++k) tdot[k] = tsum[k] = tsq[k] = 0.0f;

            for (int yy = 0; yy < h; ++yy) {
                const float* tp = p.d.data() + static_cast<size_t>(yy) * w;
                const float* rows[N];
                for (int k = 0; k < N; ++k) rows[k] = frames[k] + static_cast<size_t>(y + yy) * iw + x;

                int xx = 0;
                for (; xx + 8 <= w; xx += 8) {
                    const __m256 t = _mm256_loadu_ps(tp + xx);
                    for (int k = 0; k < N; ++k) {
                        const __m256 a = _mm256_loadu_ps(rows[k] + xx);
                        vdot[k] = _mm256_fmadd_ps(a, t, vdot[k]);
                        vsum[k] = _mm256_add_ps(vsum[k], a);
                        vsq[k] = _mm256_fmadd_ps(a, a, vsq[k]);
                    }
                }
                for (; xx < w; ++xx) {
                    const float tv = tp[xx];
                    for (int k = 0; k < N; ++k) {
                        const float av = rows[k][xx];
                        tdot[k] += av * tv;
                        tsum[k] += av;
                        tsq[k] += av * av;
                    }
                }
            }

            for (int k = 0; k < N; ++k) {
                const float s = hsum(vsum[k]) + tsum[k];
                const float q = hsum(vsq[k]) + tsq[k];
                const float dot = hsum(vdot[k]) + tdot[k];
                float var = q - s * (s / npix);
                if (var <= 0.0f) continue;
                const float den = p.norm * std::sqrt(var);
                if (den <= 1e-9f) continue;
                float v = (dot - s * p.mean) / den;
                v = std::max(-1.0f, std::min(1.0f, v));
                if (v > best[k]) best[k] = v;
            }
        }
    }

    for (int k = 0; k < N; ++k) out[k] = best[k] > 0.0f ? best[k] : 0.0f;
}


// 单帧专用：4 路累加 + 32 像素/轮（N=1 时批处理没有模板摊薄收益，得靠展开压延迟）
void search_probe1(const NccProbe& p, const float* frame, int iw, int ih, float* out) {
    const int w = p.w, h = p.h, r = p.r;
    const float npix = static_cast<float>(w * h);
    float best = -1.0f;

    for (int dy = -r; dy <= r; ++dy) {
        for (int dx = -r; dx <= r; ++dx) {
            const int x = p.ax + dx;
            const int y = p.ay + dy;
            if (x < 0 || y < 0 || x + w > iw || y + h > ih) continue;

            __m256 d0 = _mm256_setzero_ps(), d1 = d0, d2 = d0, d3 = d0;
            __m256 s0 = d0, s1 = d0, q0 = d0, q1 = d0;
            float td = 0.0f, ts = 0.0f, tq = 0.0f;

            for (int yy = 0; yy < h; ++yy) {
                const float* tp = p.d.data() + static_cast<size_t>(yy) * w;
                const float* row = frame + static_cast<size_t>(y + yy) * iw + x;
                int xx = 0;
                for (; xx + 32 <= w; xx += 32) {
                    const __m256 t0 = _mm256_loadu_ps(tp + xx);
                    const __m256 t1 = _mm256_loadu_ps(tp + xx + 8);
                    const __m256 t2 = _mm256_loadu_ps(tp + xx + 16);
                    const __m256 t3 = _mm256_loadu_ps(tp + xx + 24);
                    const __m256 v0 = _mm256_loadu_ps(row + xx);
                    const __m256 v1 = _mm256_loadu_ps(row + xx + 8);
                    const __m256 v2 = _mm256_loadu_ps(row + xx + 16);
                    const __m256 v3 = _mm256_loadu_ps(row + xx + 24);
                    d0 = _mm256_fmadd_ps(v0, t0, d0);
                    d1 = _mm256_fmadd_ps(v1, t1, d1);
                    d2 = _mm256_fmadd_ps(v2, t2, d2);
                    d3 = _mm256_fmadd_ps(v3, t3, d3);
                    s0 = _mm256_add_ps(s0, v0);
                    s1 = _mm256_add_ps(s1, v1);
                    s0 = _mm256_add_ps(s0, v2);
                    s1 = _mm256_add_ps(s1, v3);
                    q0 = _mm256_fmadd_ps(v0, v0, q0);
                    q1 = _mm256_fmadd_ps(v1, v1, q1);
                    q0 = _mm256_fmadd_ps(v2, v2, q0);
                    q1 = _mm256_fmadd_ps(v3, v3, q1);
                }
                for (; xx + 8 <= w; xx += 8) {
                    const __m256 t0 = _mm256_loadu_ps(tp + xx);
                    const __m256 v0 = _mm256_loadu_ps(row + xx);
                    d0 = _mm256_fmadd_ps(v0, t0, d0);
                    s0 = _mm256_add_ps(s0, v0);
                    q0 = _mm256_fmadd_ps(v0, v0, q0);
                }
                for (; xx < w; ++xx) {
                    const float tv = tp[xx];
                    const float av = row[xx];
                    td += av * tv;
                    ts += av;
                    tq += av * av;
                }
            }

            const float s = hsum(_mm256_add_ps(s0, s1)) + ts;
            const float q = hsum(_mm256_add_ps(q0, q1)) + tq;
            const float dot = hsum(_mm256_add_ps(_mm256_add_ps(d0, d1), _mm256_add_ps(d2, d3))) + td;
            float var = q - s * (s / npix);
            if (var <= 0.0f) continue;
            const float den = p.norm * std::sqrt(var);
            if (den <= 1e-9f) continue;
            float v = (dot - s * p.mean) / den;
            v = std::max(-1.0f, std::min(1.0f, v));
            if (v > best) best = v;
        }
    }
    out[0] = best > 0.0f ? best : 0.0f;
}

}  // namespace

extern "C" {

HmNcc* hm_ncc_new(int nprobe, const int* ax, const int* ay, const int* w, const int* h,
                  const int* r, const float* tpl_flat) {
    if (nprobe <= 0 || !ax || !ay || !w || !h || !r || !tpl_flat) return nullptr;
    auto* inst = new (std::nothrow) HmNcc();
    if (!inst) return nullptr;
    inst->ps.resize(static_cast<size_t>(nprobe));
    size_t off = 0;
    for (int i = 0; i < nprobe; ++i) {
        NccProbe& p = inst->ps[static_cast<size_t>(i)];
        p.ax = ax[i];
        p.ay = ay[i];
        p.w = w[i];
        p.h = h[i];
        p.r = r[i];
        const size_t npix = static_cast<size_t>(w[i]) * static_cast<size_t>(h[i]);
        if (npix == 0) {
            hm_ncc_free(inst);
            return nullptr;
        }
        p.d.assign(tpl_flat + off, tpl_flat + off + npix);
        off += npix;

        double s = 0.0;
        for (float v : p.d) s += v;
        p.mean = static_cast<float>(s / static_cast<double>(npix));
        double q = 0.0;
        for (float v : p.d) q += (v - p.mean) * (v - p.mean);
        p.norm = static_cast<float>(std::sqrt(q));
        if (p.norm < 1e-6f) p.norm = 1e-6f;
    }
    return inst;
}

void hm_ncc_free(HmNcc* inst) { delete inst; }

void hm_ncc_detect(HmNcc* inst, const uint8_t* const* imgs, int n, int iw, int ih, float* out) {
    if (!inst || !imgs || !out || n <= 0 || n > 4 || iw <= 0 || ih <= 0) return;

    // 缓冲按尺寸复用（池里每 worker 一份实例，不跨线程共享）
    if (inst->iw != iw || inst->ih != ih) {
        inst->iw = iw;
        inst->ih = ih;
        inst->frames.assign(4, std::vector<float>(static_cast<size_t>(iw) * static_cast<size_t>(ih), 0.0f));
    }
    if (static_cast<int>(inst->frames.size()) < n) inst->frames.resize(static_cast<size_t>(n));

    const int npix = iw * ih;
    for (int k = 0; k < n; ++k) {
        if (!imgs[k]) return;
        to_f32(imgs[k], inst->frames[static_cast<size_t>(k)].data(), npix);
    }

    const float* frames[4];
    for (int k = 0; k < n; ++k) frames[k] = inst->frames[static_cast<size_t>(k)].data();

    const int nprobe = static_cast<int>(inst->ps.size());
    for (int i = 0; i < nprobe; ++i) {
        float res[4] = {0, 0, 0, 0};
        const NccProbe& p = inst->ps[static_cast<size_t>(i)];
        switch (n) {
            case 1: search_probe1(p, frames[0], iw, ih, res); break;
            case 2: search_probe<2>(p, frames, iw, ih, res); break;
            case 3: search_probe<3>(p, frames, iw, ih, res); break;
            default: search_probe<4>(p, frames, iw, ih, res); break;
        }
        for (int k = 0; k < n; ++k) out[static_cast<size_t>(k) * nprobe + i] = res[k];
    }
}

}  // extern "C"
