// 暂停喵 NCC 加速模块（C++20 / MSVC）
//
// 为什么在 C++ 里做：纯算力活，需要手写 AVX2 + 多帧批处理把 36.5KB 模板摊薄；
// Rust 侧同算法已到 0.11ms/帧，这里靠「一次喂 N 帧、模板只读一遍」再吃 1.4×。
//
// 不依赖 C++26：MSVC STL 没有 std::simd（P1922），intrinsics 才是能落地的写法。
//
// 标识符一律 ASCII：MSVC 在 936 代码页下会把 UTF-8 中文标识符解析碎（实测 C3872/C2143），
// 加 /utf-8 能救，但没必要给自己留坑。注释是中文（编译器不解析）。
//
// 接口契约（与 Rust 侧 hud.rs 对齐）：
//   - 输入帧是 iw×ih u8 灰度，行主序、无 padding；
//   - 模板是 f32 灰度，按探针顺序整块传进来；
//   - 输出 frame-major：out[frame * nprobe + probe] = 最大 NCC（0..1）。
#pragma once
#include <cstdint>

#ifdef __cplusplus
extern "C" {
#endif

typedef struct HmNcc HmNcc;

// ax/ay：模板在图里的锚点；r：搜索半径（每轴 2r+1 个位置）；
// tpl_flat：所有探针模板像素顺序拼接（长度 = Σ w[i]*h[i]）。
HmNcc* hm_ncc_new(int nprobe, const int* ax, const int* ay, const int* w, const int* h,
                  const int* r, const float* tpl_flat);

void hm_ncc_free(HmNcc* inst);

// imgs：n 个帧指针（n = 1..4）；out：n × nprobe 个 f32。
void hm_ncc_detect(HmNcc* inst, const uint8_t* const* imgs, int n, int iw, int ih, float* out);

#ifdef __cplusplus
}
#endif
