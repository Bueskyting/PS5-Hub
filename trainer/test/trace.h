/* for a try on the console: -include test/trace.h writes down what motion.h does */
#pragma once
#include <stdint.h>
#include <stdio.h>
#include <time.h>
static FILE *g_trace; static unsigned g_lines;
#define SAY(...) do { if (!g_trace) g_trace = fopen("/data/probe-motion.txt", "w"); if (g_trace && g_lines++ < 6000) { struct timespec q_; clock_gettime(CLOCK_MONOTONIC, &q_); fprintf(g_trace, "%u ", (unsigned)(q_.tv_sec % 10000) * 1000 + (unsigned)(q_.tv_nsec / 1000000)); fprintf(g_trace, __VA_ARGS__); fflush(g_trace); } } while (0)
/* how far something flies: place now against where it started, for six seconds */
static struct { const char *what; uint64_t at; float from[3], top, far; unsigned t, n; } g_seen[8];
#define FOLLOW(w_, a_) do { unsigned i_ = 0; for (unsigned k_ = 1; k_ < 8; k_++) if (g_seen[k_].t < g_seen[i_].t) i_ = k_; g_seen[i_].what = w_; g_seen[i_].at = a_; g_seen[i_].t = plat_ms(); g_seen[i_].top = g_seen[i_].far = 0.f; g_seen[i_].n = 0; if (world(a_ + 0x70, g_seen[i_].from)) g_seen[i_].at = 0; } while (0)
#define FOLLOWED() do { static unsigned at_; if (plat_ms() - at_ > 4000) { at_ = plat_ms(); unsigned ok_ = 0, no_ = 0, near_ = 0, low_ = 0; float d_ = 1e9f, h_ = -1.f; for (unsigned i_ = 0; i_ < g_nfolk; i_++) { ok_ += g_folk[i_].x != 0; no_ += !g_folk[i_].x; near_ += g_folk[i_].d2 < 64.f; low_ += g_folk[i_].hp == 0.f; if (g_folk[i_].d2 < d_) { d_ = g_folk[i_].d2; h_ = g_folk[i_].hp; } } SAY("PEOPLE %u: %u with health, %u without, %u dead, %u near; nearest %.1f m has %.0f\n", g_nfolk, ok_, no_, low_, near_, (double)__builtin_sqrtf(d_), (double)h_); } \
    for (unsigned i_ = 0; i_ < 8; i_++) if (g_seen[i_].at) { float w_[3]; const unsigned t_ = plat_ms() - g_seen[i_].t; \
    if (world(g_seen[i_].at + 0x70, w_)) { g_seen[i_].at = 0; continue; } const float f_ = len2(w_[0] - g_seen[i_].from[0], w_[1] - g_seen[i_].from[1]), z_ = w_[2] - g_seen[i_].from[2]; \
    if (f_ < 400.f && f_ > g_seen[i_].far) g_seen[i_].far = f_; if (z_ < 200.f && z_ > g_seen[i_].top) g_seen[i_].top = z_; \
    if (t_ < 500 && ++g_seen[i_].n) { float s_[3] = {0}; const uint64_t b_ = g_seen[i_].what[0] == 'c' ? body(g_seen[i_].at) : 0, q_s = b_ ? solver(g_seen[i_].at, b_) : 0; if (q_s) rd(q_s + 0xD0, s_, 12); SAY("  %s %u ms: %.2f m far, %.2f m up, speed %.1f %.1f %.1f\n", g_seen[i_].what, t_, (double)f_, (double)z_, (double)s_[0], (double)s_[1], (double)s_[2]); } \
    if (t_ > 6000) { SAY("FLEW %s: %.1f m far, %.1f m high, ends %.1f m away\n", g_seen[i_].what, (double)g_seen[i_].far, (double)g_seen[i_].top, (double)f_); g_seen[i_].at = 0; } } } while (0)
/* every vehicle the player comes close to */
#define NEAR(c_, r_, d_) do { uint32_t n_ = 0, h_ = 0; uint64_t m_ = 0; uint64_t l_[LINKS]; veh_index(c_, &n_); if (!rd(c_ + 0x20, &m_, 8) && heap(m_, 0x70)) rd(m_ + 0x68, &h_, 4); const uint64_t b_ = body(c_), s_ = b_ ? solver(c_, b_) : 0; SAY("NEAR car %u model %x: %.1f m, dents %d, body %d, parts %u\n", n_, h_, (double)(d_), (r_) != 0, b_ != 0, s_ ? linked(s_, l_) : 0); } while (0)
