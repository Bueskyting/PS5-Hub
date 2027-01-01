/* A pretend game: the same tables and objects at the same offsets, in this PC's memory. */
#ifndef _GNU_SOURCE
#define _GNU_SOURCE
#endif
#include "fake.h"
#include "../src/plat.h"
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/mman.h>
#include <time.h>
int f_run = 1, f_pid = 100, f_refuse, f_realclock; unsigned f_writes, f_clock = 1000, f_bad, f_nlog; uint64_t f_log[4096];
uint64_t f_ped[2], f_flags[2], f_wanted[2], f_attr[2], f_rec[2], f_dflag[2], f_inv[2], f_pedc[2], f_score[2], f_law;
uint64_t f_body[CARS], f_k32[CARS], f_locks[2];
uint64_t f_car[CARS], f_cflag[CARS], f_eng[CARS], f_lock[CARS], f_ctab, f_cpool, f_rows, f_money[2], f_box[2], f_foc[2], f_star[2], f_strec[2], f_forec[2], f_mgr;
uint64_t f_gunc[2], f_item[GUNS], f_aim[GUNS], f_range[GUNS][RANGES], f_dmg[2], f_dmgc[2], f_run4[2], f_trick[2], f_shot[2], f_rlist, f_inst[CARS], f_solv[CARS], f_pinst[2];
static uint8_t *img, *hp; static uint64_t top; static void f_step(void); static void later(unsigned us);
uint8_t *f_at(uint64_t a) { return a >= HEAP && a < HEAP + HEAPN ? hp + (a - HEAP) : a >= BASE && a < BASE + IMG ? img + (a - BASE) : NULL; }
static void p8(uint64_t a, uint64_t v) { memcpy(f_at(a), &v, 8); }
static void p4(uint64_t a, uint32_t v) { memcpy(f_at(a), &v, 4); }
static void p2(uint64_t a, uint16_t v) { memcpy(f_at(a), &v, 2); }
static void pf(uint64_t a, float v) { memcpy(f_at(a), &v, 4); }
static uint64_t take(uint64_t n) { uint64_t a = HEAP + top; top += (n + 63) & ~63ull; if (top > HEAPN) abort(); return a; }
static uint32_t rol(uint32_t x, unsigned c) { c &= 31; return c ? (x << c) | (x >> (32 - c)) : x; }
static uint32_t ror(uint32_t x, unsigned c) { return rol(x, 32 - (c & 31)); }
static uint32_t b(float f) { uint32_t v; memcpy(&v, &f, 4); return v; }
static float fl(uint32_t v) { float f; memcpy(&f, &v, 4); return f; }
void f_sethp(int i, float v) { uint32_t k; memcpy(&k, f_at(f_rec[i] + 8), 4); k = ror(k, 18); p4(f_rec[i] + 4, rol(ror(~b(v), (k & 15) + 2), 16) ^ k); pf(f_attr[i] + 0x44 + 12, v); }
float f_hp(int i) { uint32_t k, c; memcpy(&k, f_at(f_rec[i] + 8), 4); memcpy(&c, f_at(f_rec[i] + 4), 4); k = ror(k, 18); return fl(~rol(ror(c ^ k, 16), (k & 15) + 2)); }
float f_get(uint64_t rec) { uint32_t k, c; memcpy(&k, f_at(rec + 8), 4); memcpy(&c, f_at(rec + 4), 4); k = ror(k, 18); return fl(~rol(ror(c ^ k, 16), (k & 15) + 2)); }
void f_put(uint64_t at, uint64_t rec, float v) { uint32_t k; memcpy(&k, f_at(rec + 8), 4); k = ror(k, 18); p4(rec + 4, rol(ror(~b(v), (k & 15) + 2), 16) ^ k); pf(at + 0x44 + 12, v); }
static uint64_t attr(uint64_t x, float base, float cap, uint32_t seed) { /* a counter as the game keeps it, one record */
    const uint64_t r = take(0x44); const uint32_t w[4] = {0x1357ACE1u * seed, 0x9E3779B9u, 0x7F4A7C15u, 0xBF58476Du}; p4(x, 4); p4(x + 4, 1); p8(x + 8, r);
    for (unsigned j = 0; j < 4; j++) p4(r + 8 + 8 * j, w[j]);
    uint32_t k = ror(w[1], 18); p4(r + 0xC, ror(rol(~b(base), 16), (k & 15) + 3) ^ k); k = ror(w[2], 17); p4(r + 0x14, rol(ror(~b(cap), (k & 15) + 4), 16) ^ k);
    k = ror(w[3], 17); p4(r + 0x1C, ror(rol(~b(1.f), 16), (k & 15) + 5) ^ k); pf(x + 0x44, base); pf(x + 0x48, base); pf(x + 0x4C, cap); f_put(x, r, base); return r;
}
static void place(uint64_t a, float x, float y, float z) { int16_t q[2] = {(int16_t)(int)(x / 32.f), (int16_t)(int)(y / 32.f)}; pf(a + 0x70, x - 32.f * q[0]); pf(a + 0x74, y - 32.f * q[1]); pf(a + 0x78, z); memcpy(f_at(a + 0x7C), q, 4); }
static const unsigned CS[CARS] = {50, 51, 52, 300, 301, 10};
uint64_t f_tabat(int car) { return f_ctab + (CS[car] * 63ull + 30) * 2; }
void f_drive(int car) { p8(BASE + 0xDC08030, car < 0 ? 0 : f_car[car]); }
static void build_third(uint64_t comps, uint64_t tab, const unsigned *slot, const uint64_t *k32);
static void build_more(uint64_t comps, uint64_t tab, uint64_t hold, const unsigned *slot) {
    const uint64_t B = BASE, st = take(0x80 * 5), fo = take(0x90 * 5); p8(comps + 16 * 0x44, st); p8(comps + 16 * 0x44 + 8, 0x80); p8(comps + 16 * 0x41, fo); p8(comps + 16 * 0x41 + 8, 0x90);
    for (int i = 0; i < 2; i++) {
        const uint64_t c = st + 0x80ull * (1 + (unsigned)i), d = fo + 0x90ull * (3 - (unsigned)i), f0 = take(0xC0), f1 = take(0xC0); const uint32_t key = 0xA0A0A000u + (unsigned)i;
        p2(tab + (slot[i] * 77 + 0x44) * 2, (uint16_t)(1 + i)); p8(c, B + 0xA0AA4E0); p8(c + 8, f_ped[i] | 1); f_star[i] = c + 0x18; f_strec[i] = attr(c + 0x18, 26.f, 52.f, 5 + (unsigned)i);
        p2(tab + (slot[i] * 77 + 0x41) * 2, (uint16_t)(3 - i)); p8(d, B + 0xA0AA3B0); p8(d + 8, f_ped[i] | 1); p8(d + 0x70, f0); p8(d + 0x78, f1); p8(f0, B + 0xA2C4CA0); p8(f1, B + 0xA2C5420); f_foc[i] = f0; f_forec[i] = attr(f0 + 8, 10.f, 15.f, 9 + (unsigned)i); *f_at(f0 + 0xBC) = 0x21;
        place(f_ped[i], 3000.f + (float)i, -2000.f, 5.f);
        /* a gun in the first slot, then up to the character's own item and down to the money */
        uint64_t it[6]; static const uint32_t kind[6] = {0, 0xC83AE766u, 0x58DD14DAu, 0x11112222u, 0x33334444u, 0x55556666u}; for (int k = 0; k < 6; k++) it[k] = take(0x48);
        static const int up[6] = {-1, 0, 1, 2, 0, 4}; for (int k = 0; k < 6; k++) { p8(it[k], B + 0xA2EF990); p8(it[k] + 0x20, 1ull << 63); p8(it[k] + 0x30, up[k] < 0 ? 0 : it[up[k]]); p4(it[k] + 0x40, k ? kind[k] : key); }
        const uint64_t l0 = take(16), l1 = take(8), l2 = take(8); p8(l0, it[4]); p8(l0 + 8, it[1]); p8(l1, it[2]); p8(l2, it[3]); p8(it[0] + 8, l0); p4(it[0] + 16, 2); p8(it[1] + 8, l1); p4(it[1] + 16, 1); p8(it[2] + 8, l2); p4(it[2] + 16, 1);
        p8(it[3] + 0x18, 742 + (unsigned)i); f_money[i] = it[3] + 0x18; f_box[i] = it[2]; p4(f_inv[i] + 0xC, key); p8(f_inv[i] + 0x80 + 24, it[5]);
    }
    const uint64_t cars = take(700 * 0x100), rows = take(700 * 51 * 2), pools = take(51 * 16), k32 = take(0x100 * 20), en = take(0x120 * 20), G = B + 0xE68C4DC - 0x238, gp = take(63 * 16), lk = take(0xFA0 * 20);
    p4(B + 0xDBF7FB0, 51); p4(B + 0xDBF7FC0, 700); p8(B + 0xDBF7FD0, rows); p8(B + 0xDBF7FE0, pools); memset(f_at(rows), 0xFF, 700 * 51 * 2);
    p8(pools + 16 * 0x32, k32); p8(pools + 16 * 0x32 + 8, 0x100); p8(pools + 16 * 0x12, en); p8(pools + 16 * 0x12 + 8, 0x120);
    f_ctab = take(700 * 63 * 2); memset(f_at(f_ctab), 0xFF, 700 * 63 * 2); f_cpool = take(1200 * 0x28); p4(G, 63); p8(G + 0xC, f_ctab); p8(G + 0x1C, gp); *f_at(G + 0x3B) = 30;
    const uint64_t bd = take(0x5D0 * 10); p8(pools + 16, bd); p8(pools + 16 + 8, 0x5D0);
    p8(gp + 16 * 30, f_cpool); p8(gp + 16 * 30 + 8, 0x28); p8(gp + 16 * 7, lk); p8(gp + 16 * 7 + 8, 0xFA0);
    static const float far[CARS] = {5.f, 12.f, 3.f, 100.f, 200.f, 40.f}; static const int rec[CARS] = {150, 2, -1, 7, 230, 9};
    for (int i = 0; i < CARS; i++) {
        const uint64_t c = f_car[i] = cars + CS[i] * 0x100ull, k = k32 + 0x100ull * (2 + (unsigned)i), e = f_eng[i] = en + 0x120ull * (4 + (unsigned)i), l = f_lock[i] = lk + 0xFA0ull * (1 + (unsigned)i);
        p4(c + 0x9C, 0x40000 | CS[i]); place(c, 3000.f + far[i], -2000.f, 5.f); p2(rows + (CS[i] * 51 + 0x32) * 2, (uint16_t)(2 + i)); p8(k, B + 0xA1DF660); p8(k + 8, c); f_k32[i] = k; p4(k + 0x10, i == 1 ? 0x460 : 0x40);
        const uint64_t y = f_body[i] = bd + 0x5D0ull * (1 + (unsigned)i); p2(rows + (CS[i] * 51 + 1) * 2, (uint16_t)(1 + i)); p8(y, B + 0xA2E6738); p8(y + 8, c | 1); pf(y + 0x274, 1.f); p4(y + 0x574, i == 1 ? 2 : 5);
        p2(rows + (CS[i] * 51 + 0x12) * 2, (uint16_t)(4 + i)); p8(e, B + 0xA1DED60); p8(e + 8, c | 1); *f_at(e + 0x11) = 0x71; pf(e + 0xA4, .5f); pf(e + 0xA8, i == 1 ? 0.f : 1.f); p4(e + 0xC4, 1); p8(e + 0xC8, e + 0xD0); pf(e + 0xD0, 60.f); pf(e + 0xD4, 20.f); pf(e + 0xD8, 3.f);
        p2(f_ctab + (CS[i] * 63 + 7) * 2, (uint16_t)(1 + i)); p8(l, B + 0x9F409A0); p8(l + 8, c | 1); p4(l + 0xF4C, i == 1 ? 1 : 3);
        f_cflag[i] = 0; if (rec[i] < 0) continue;
        f_cflag[i] = f_cpool + 0x28ull * (unsigned)rec[i]; p8(f_cflag[i], B + 0x9F3B810); p8(f_cflag[i] + 8, c); p4(f_cflag[i] + 0x10, i == 5 ? 0x10 : i == 0 ? 0x403 : i == 3 ? 4 : 0); p2(f_tabat(i), (uint16_t)rec[i]);
    }
    { uint64_t kk[CARS]; for (unsigned i = 0; i < CARS; i++) kk[i] = k32 + 0x100ull * (2 + i); build_third(comps, tab, slot, kk); }
    f_rows = hold; for (int i = 0; i < 2; i++) { const uint64_t r = hold + 0x8B0ull * (6 + (unsigned)i); p8(r, B + 0x9F3B780); p8(r + 8, f_car[i * 2]); p4(r + 0x10, 0x20FE); }
    static const uint32_t ck[8] = {4, 31, 11, 2026, 21, 14, 33, 250}; for (unsigned i = 0; i < 8; i++) p4(B + 0xDC08A20 + 4 * i, ck[i]);
    pf(B + 0xAF0C4BC, 1.f); p4(B + 0xAF0C4C0, 5000);
    p4(f_mgr + 0x17C, 65); p4(f_mgr + 0x188, 100); p4(f_mgr + 0x18C, 0); p4(f_mgr + 0x194, 2); f_drive(-1);
}
static uint64_t part(uint64_t comps, uint64_t tab, const unsigned *slot, unsigned kind, unsigned size, uint64_t vt, int i) { /* one part of a character */
    uint64_t a; memcpy(&a, f_at(comps + 16 * kind), 8); if (!a) { a = take(size * 12ull); p8(comps + 16 * kind, a); p8(comps + 16 * kind + 8, size); }
    const uint64_t c = a + size * (1ull + 2 * (unsigned)i); p2(tab + (slot[i] * 77 + kind) * 2, (uint16_t)(1 + 2 * i)); p8(c, BASE + vt); p8(c + 8, f_ped[i] | 1); return c;
}
static uint64_t instance(uint64_t whose, uint64_t from) { /* the thing that is moved: directions, place, middle */
    const uint64_t e = take(0x100); p8(e, BASE + 0xA311010); p8(e + 0x48, whose); pf(e + 0x50, 1.f); pf(e + 0x64, 1.f); pf(e + 0x78, 1.f); memcpy(f_at(e + 0x80), f_at(from + 0x70), 16); pf(e + 0x98, 5.6f); return e;
}
void f_holds(int who, int gun) { p8(f_gunc[who] + 0x1B0, gun < 0 ? 0 : f_item[gun]); }
float f_cpos[CARS][3]; int f_pinned[CARS]; /* as far as they have moved; it never moves, whatever anybody does */ uint32_t f_links[CARS]; uint64_t f_link[CARS][8];
void f_size(int car, float x, float y) { const uint64_t e = f_inst[car]; static const float far[CARS] = {5.f, 12.f, 3.f, 100.f, 200.f, 40.f}; pf(e + 0x90, 3000.f + far[car]); pf(e + 0x94, -2000.f); pf(e + 0x98, 5.6f); pf(e + 0xA0, x); pf(e + 0xA4, y); pf(e + 0xA8, .8f); }
void f_make(int car, uint32_t n) { const uint64_t g = f_solv[car]; f_links[car] = n; p4(g + 0x30C, n); for (uint32_t j = 0; j < n; j++) { const uint64_t l = f_link[car][j] = take(0x1E0); p8(g + 0x310 + 8 * j, l); if (j) { pf(l + 0x30, j & 1 ? 2.f : -2.f); pf(l + 0x34, j & 2 ? 1.f : -1.f); } } }
static void build_third(uint64_t comps, uint64_t tab, const unsigned *slot, const uint64_t *k32) {
    const uint64_t B = BASE; uint64_t rec[GUNS * 2];
    for (int g = 0; g < GUNS; g++) {
        const uint64_t it = f_item[g] = take(0x80), in = take(0x140), sp = take(0x440), am = f_aim[g] = take(0x90), a2 = take(0x90); int n = 0;
        p8(it, B + 0xA074A10); p8(it + 0x28, in); p8(in, B + 0xA074970); p8(in + 0x10, sp); p8(in + 0x60, am); p8(in + 0x68, a2); p8(sp, B + 0xA074910);
        p8(am, B + 0xA07E550); pf(am + 0x20, 2.5f); pf(am + 0x4C, 1.f); pf(am + 0x54, 1.f); pf(am + 0x64, 7.f); p8(a2, B + 0xA07E550);
        for (int h = 0; h < 2; h++) {
            const uint64_t r = rec[g * 2 + h] = take(0x40), pl = take(16); const uint32_t name = 0xABC00000u + (unsigned)(g * 2 + h); p4(sp + 0x98 + 4 * (unsigned)h, name); p8(r, B + 0xA0745A0); p4(r + 8, name); p8(r + 0x20, pl); p4(r + 0x28, 0x20002);
            for (int k = 0; k < 2; k++) {
                const uint64_t pt = take(0x40), cl = take(0x30), st = take(0x30); p8(pl + 8 * (unsigned)k, pt); p8(pt + 8, cl); p8(cl, B + 0xA2E94A8); pf(cl + 0x10, -10.f); pf(cl + 0x24, 20.f); p8(pt + 0x30, st); p2(pt + 0x38, 2);
                for (int s = 0; s < 2; s++) { const uint64_t l = take(8), b = take(0x30); p4(st + 0x18 * (unsigned)s, (unsigned)s); p8(st + 0x18 * (unsigned)s + 8, l); p2(st + 0x18 * (unsigned)s + 16, 1); p8(l, b); p8(b, B + 0xA2E94A8);
                    static const float R[8] = {-1.f, 0.f, -1.f, -1.f, 1.f, 2.f, 1.f, 1.f}; for (unsigned x = 0; x < 8; x++) pf(b + 0x10 + 4 * x, R[x]); f_range[g][n++] = b; }
            }
        }
    }
    top += 3ull << 20; /* the list is some way off */
    const uint64_t L = f_rlist = take(0x40), la = take(8 * 10); p8(L, B + 0xA28A0C0); p4(L + 0x28, 10); p4(L + 0x2C, 10); p8(L + 0x30, la); for (unsigned i = 0; i < 10; i++) { uint64_t r = i < 6 ? rec[i] : take(0x40); if (i >= 6) { p8(r, B + 0xA0745A0); p4(r + 8, 0x77770000u + i); } p8(la + 8 * (9 - i), r); }
    for (int i = 0; i < 2; i++) {
        f_gunc[i] = part(comps, tab, slot, 0x19, 0x1D8, 0xA0A65A0, i); f_holds(i, i);
        const uint64_t d = f_dmgc[i] = part(comps, tab, slot, 0x20, 0x3C0, 0xA0A70A0, i), r = f_dmg[i] = take(0x200); p8(d + 0x110, r); p8(r + 0x38, f_ped[i]); pf(r + 0xC, 1.f); for (unsigned k = 0; k < 19; k++) { pf(r + 0xE0 + 12 * k, 1.f); pf(r + 0xE4 + 12 * k, 1.f); }
        static const float S[2][4] = {{.65f, 1.81f, 2.4f, 5.8f}, {1.66f, 2.26f, 5.56f, 7.06f}}; f_run4[i] = part(comps, tab, slot, 0x2C, 0x6D60, 0xA0A7B70, i) + 0x1424; for (unsigned k = 0; k < 2; k++) { for (unsigned x = 0; x < 4; x++) pf(f_run4[i] + 0x14 * k + 4 * x, S[k][x]); p4(f_run4[i] + 0x14 * k + 16, 4); }
        const uint64_t t = part(comps, tab, slot, 0x33, 0x33A0, 0xA0A7D20, i), q = f_trick[i] = take(0x120); p8(t + 0x1050, q); p8(q, B + 0xA0A5810); p8(q + 8, f_ped[i] | 1); static const uint8_t K[2][2] = {{0x5B, 0x37}, {0xC2, 0x08}}; /* keys; the value is all ones, scrambled */
        for (unsigned k = 0; k < 2; k++) { const uint8_t y = (uint8_t)(K[i][k] >> 1 | K[i][k] << 7); *f_at(q + 0x109 + 2 * k) = K[i][k]; *f_at(q + 0x108 + 2 * k) = 0xFF ^ y; }
        f_shot[i] = part(comps, tab, slot, 0x4B, 0x1960, 0xA0AA6F0, i) + 0x15A8;
        f_pinst[i] = instance(f_ped[i], f_ped[i]); p8(part(comps, tab, slot, 0x38, 0x40, 0xA0AA1A0, i) + 0x28, f_pinst[i]);
    }
    static const uint32_t model[CARS] = {0x00ABB0C0, 0x00E83C17, 0x015E402D, 0x00E83C17, 0x12345678, 0x00ABB0C0}; /* 4 is nothing one can drive */
    for (int i = 0; i < CARS; i++) {
        const uint64_t c = f_car[i], m = take(0x80); p8(c + 0x20, m); p4(m + 0x68, model[i]); f_inst[i] = instance(c, c); p8(c + 0x38, f_inst[i]); f_solv[i] = 0; f_pinned[i] = 0; f_links[i] = 0; f_cpos[i][0] = f_cpos[i][1] = f_cpos[i][2] = 0.f; f_size(i, 2.2f, 1.f); if (i != 0 && i != 2) continue;
        const uint64_t b2 = take(0x220), g = f_solv[i] = take(0x480); p8(k32[i] + 0xC0, b2); p8(b2, B + 0xA1E0140); p8(b2 + 0x10, c); p8(b2 + 0x40, f_inst[i]); pf(b2 + 0x88, 1500.f); p8(f_inst[i] + 0x20, g); p8(g, B + 0xA302858); p8(g + 8, f_inst[i]); pf(g + 0x28, 1500.f); p4(g + 0x10, 400); pf(g + 0xD0, 12.f);
    }
}
uint64_t f_bare[BARES], f_binst[BARES];
void f_give(int i) { f_binst[i] = instance(f_bare[i], f_bare[i]); p8(f_bare[i] + 0x38, f_binst[i]); }
/* ---- a character who moves: 30 steps a second, and just before each the game writes the speed it wants ---- */
int f_life, f_steps, f_mine; uint64_t f_block[2]; float f_run_, f_wall, f_roof, f_floor, f_pos[3]; int f_dive; static uint64_t next_, n_at; static int wrote, inair; static float ovz[OTHERS]; static float vz, lastz, lastx, age; int f_hard, f_lift; float f_high;
uint64_t f_cbody(int car) { uint64_t b; memcpy(&b, f_at(f_k32[car] + 0xC0), 8); return b; }
static uint64_t rows_k26;
static uint64_t us_(void) { return plat_us(); }
uint64_t f_now(void) { return plat_us(); }
void f_pass(unsigned us) { later(us); f_step(); }
void f_alive(void) { f_life = 1; next_ = us_() + 33000; wrote = inair = f_steps = f_mine = 0; vz = lastz = 0.f; f_run_ = 0.f; f_wall = 1e9f; f_roof = 1e9f; f_floor = 5.f; f_dive = 0; f_pos[0] = f_pos[1] = 0.f; f_pos[2] = 5.f; n_at = 0; }
void f_jump(void) { inair = 1; vz = 6.25f; lastz = 6.25f + 9.8f / 30; age = -1.f / 30; f_steps += f_steps % 29 == 0; f_hard = 0; }
int f_flying(void) { return inair; }
static void f_step(void) {
    static int in; if (in || !f_life) return;
    in = 1; const uint64_t t = us_(), g = f_block[0];
    if (t > next_ + 2000000) next_ = t; /* the test let time pass */
    while (1) {
        if (!wrote && t + 2500 >= next_) { if (inair) { age += 1.f / 30; vz = f_steps % 29 == 0 ? 6.25f - 9.8f * age : lastz - 9.8f / 30; if (f_pos[2] < f_floor - .2f && !f_dive) vz = 30.f; if (f_dive && f_pos[2] < f_floor) vz = 0.f; if (f_lift) { vz = 30.f; f_lift = 0; f_high = f_pos[2]; } }
            const float w[3] = {inair && lastx < f_run_ ? lastx : f_run_, 0.f, inair ? vz : 0.f}; memcpy(f_at(g + 0xD0), w, 12); memcpy(f_at(g + 0x150), w, 12); wrote = 1; n_at++;
            for (int i = 0; i < OTHERS; i++) { uint64_t q; memcpy(&q, f_at(f_oblock[i]), 8); if (q != BASE + 0xA3029B8) continue; const float s[3] = {0.f, 0.f, f_opos[i][2] > 5.01f ? ovz[i] : 0.f}; memcpy(f_at(f_oblock[i] + 0xD0), s, 12); memcpy(f_at(f_oblock[i] + 0x150), s, 12); } }
        if (t < next_) break;
        float v[3]; memcpy(v, f_at(g + 0xD0), 12); if (v[0] != f_run_ || v[2] != (inair ? vz : 0.f)) f_mine++;
        if (v[2] < -8.5f && inair) f_hard++;
        float x = f_pos[0] + v[0] / 30.f, z = f_pos[2] + v[2] / 30.f; if (x > f_wall) x = f_wall; if (z > f_roof) z = f_roof;
        if (!f_dive && z <= f_floor && v[2] <= 0.f) { z = f_floor; inair = 0; }
        v[0] = (x - f_pos[0]) * 30.f; v[2] = (z - f_pos[2]) * 30.f; f_pos[0] = x; f_pos[2] = z; lastz = v[2]; lastx = v[0]; memcpy(f_at(g + 0xD0), v, 12); memcpy(f_at(g + 0x150), v, 12); memcpy(f_at(g + 0x170), v, 12);
        for (int i = 0; i < OTHERS; i++) { uint64_t q; const uint64_t h = f_oblock[i]; memcpy(&q, f_at(h), 8); if (q != BASE + 0xA3029B8 || f_osits[i]) continue;
            float s[3], *o = f_opos[i]; memcpy(s, f_at(h + 0xD0), 12); const float was[3] = {o[0], o[1], o[2]}; for (int k = 0; k < 3; k++) o[k] += s[k] / 30.f; if (o[0] > f_owall) o[0] = f_owall; if (o[2] > f_oroof) o[2] = f_oroof; if (o[2] <= 5.f) o[2] = 5.f;
            ovz[i] = (o[2] - was[2]) * 30.f - 9.8f / 30.f; for (int k = 0; k < 3; k++) s[k] = (o[k] - was[k]) * 30.f; memcpy(f_at(h + 0xD0), s, 12); memcpy(f_at(h + 0x150), s, 12); const float pl[3] = {o[0], o[1], o[2] + (float)(f_steps & 1) * 1e-4f}; memcpy(f_at(h + 0x210), pl, 12); }
        for (int i = 0; i < CARS; i++) { const uint64_t h = f_solv[i]; if (!h) continue;
            float s[3], *o = f_cpos[i]; memcpy(s, f_at(h + 0xD0), 12); const uint32_t np = f_links[i]; if (np) { s[0] = s[1] = s[2] = 0.f; for (uint32_t j = 0; j < np; j++) for (int q = 0; q < 3; q++) { float y; memcpy(&y, f_at(f_link[i][j] + 0xD0 + 4ull * (unsigned)q), 4); s[q] += y / (float)np; } memcpy(f_at(h + 0xD0), s, 12); } if (!(s[2] > 1.f) && !(o[2] > 0.f)) continue;
            if (f_pinned[i]) { uint32_t r; memcpy(&r, f_at(h + 0x10), 4); p4(h + 0x10, r + 33); for (int k = 0; k < 3; k++) s[k] = 0.f; }
            for (int k = 0; k < 3; k++) o[k] += s[k] / 30.f;
            s[2] -= 9.8f / 30.f; if (o[2] <= 0.f) { o[2] = 0.f; s[0] = s[1] = s[2] = 0.f; } memcpy(f_at(h + 0xD0), s, 12); memcpy(f_at(h + 0x150), s, 12); memcpy(f_at(h + 0x170), s, 12); memcpy(f_at(h + 0x210), o, 12); for (uint32_t j = 0; j < np; j++) memcpy(f_at(f_link[i][j] + 0xD0), s, 12); }
        const float p[3] = {x, f_pos[1], z + (float)(f_steps & 1) * 1e-4f}; memcpy(f_at(g + 0x210), p, 12); f_steps++; next_ += 33333; wrote = 0;
    }
    in = 0;
}
/* somebody else: 0 near, 1 near, 2 far off; a loose body comes when they fall */
uint64_t f_other[OTHERS], f_oattr[OTHERS], f_orec[OTHERS], f_loose[OTHERS], f_limb[OTHERS][21], f_dent[CARS]; static uint64_t k38[OTHERS];
uint64_t f_oblock[OTHERS]; float f_opos[OTHERS][3], f_owall, f_oroof; int f_osits[OTHERS], f_opaused; 
void f_fall(int i) {
    p8(f_oblock[i], 0x1234); /* the block for somebody who stands is gone */
    const uint64_t e = instance(f_other[i], f_other[i]), k = take(0x480); p8(k38[i] + 0x28, e); p8(e + 0x20, k); p8(k, BASE + 0xA302858); p8(k + 8, e); p4(k + 0x30C, 21); f_loose[i] = k;
    for (unsigned j = 0; j < 21; j++) { const uint64_t l = f_limb[i][j] = take(0x1E0); p8(k + 0x310 + 8 * j, l); pf(l + 0xD0, 1.f); }
}
static uint64_t f_oidx[OTHERS]; static uint16_t f_onum[OTHERS];
void f_norecord(int i) { p2(f_oidx[i], 0xFFFF); }
void f_hurt(int i, float hp) { f_put(f_oattr[i], f_orec[i], hp); p2(f_oidx[i], f_onum[i]); }
void f_kick(int car, float much) { /* the first dent makes the record */
    uint64_t t; memcpy(&t, f_at(BASE + 0xE68C4DC - 0x238 + 0xC), 8);
    if (!f_dent[car]) { const uint64_t r = f_dent[car] = rows_k26 + 0x8B0ull * (20 + (unsigned)car); memset(f_at(r), 0, 0x8B0); p8(r, BASE + 0x9F3B780); p8(r + 8, f_car[car]); p2(t + (CS[car] * 63 + 26) * 2, (uint16_t)(20 + car)); }
    float v; memcpy(&v, f_at(f_dent[car] + 0x68), 4); pf(f_dent[car] + 0x68, v + much);
}
static void build_life(uint64_t comps, uint64_t tab, uint64_t tabB, uint64_t compB, const unsigned *slot, uint64_t hold) {
    f_life = 0; rows_k26 = hold; uint64_t gp, peds = f_ped[0] - slot[0] * 0x100ull; memcpy(&gp, f_at(BASE + 0xE68C4DC - 0x238 + 0x1C), 8); p8(gp + 16 * 26, hold); p8(gp + 16 * 26 + 8, 0x8B0); (void)compB;
    for (int i = 0; i < 2; i++) { const uint64_t o = instance(f_ped[i], f_ped[i]), g = f_block[i] = take(0x260); p8(f_ped[i] + 0x38, o); p8(o + 0x20, g); p8(g, BASE + 0xA3029B8); p8(g + 8, o); pf(g + 0x28, 97.f); pf(g + 0x218, 5.f); }
    static const unsigned os[OTHERS] = {30, 31, 500}; static const float far[OTHERS] = {2.f, 3.f, 90.f}; uint64_t c38; memcpy(&c38, f_at(comps + 16 * 0x38), 8);
    for (int i = 0; i < OTHERS; i++) {
        const uint64_t p = f_other[i] = peds + os[i] * 0x100ull, c = hold + 0x8B0ull * (10 + (unsigned)i), y = take(0x80), x = f_oattr[i] = take(0x80); p4(p + 0x9C, 0x60000 | os[i]); place(p, 3000.f, -2000.f + far[i], 5.f);
        f_oidx[i] = tabB + (os[i] * 61 + 24) * 2; f_onum[i] = (uint16_t)(10 + i); p2(f_oidx[i], f_onum[i]); p8(c, BASE + 0x9F3B780); p8(c + 8, p); p8(c + 0x20, y); p8(y, BASE + 0xA263AA0); p8(y + 0x68, x); p8(x + 0x10, y); const uint64_t r = attr(x, 150.f, 150.f, 21 + (unsigned)i); f_orec[i] = r;
        const uint64_t so = instance(p, p), sg = f_oblock[i] = take(0x260); p8(p + 0x38, so); p8(so + 0x20, sg); p8(sg, BASE + 0xA3029B8); p8(sg + 8, so); pf(sg + 0x28, 80.f); f_opos[i][0] = 0.f; f_opos[i][1] = far[i]; f_opos[i][2] = 5.f; memcpy(f_at(sg + 0x210), f_opos[i], 12); f_osits[i] = 0; ovz[i] = 0.f; f_owall = f_oroof = 1e9f;
        k38[i] = c38 + 0x40ull * (4 + 2 * (unsigned)i); p2(tab + (os[i] * 77 + 0x38) * 2, (uint16_t)(4 + 2 * i)); p8(k38[i], BASE + 0xA0AA1A0); p8(k38[i] + 8, p | 1); p8(k38[i] + 0x28, 0); f_loose[i] = 0;
    }
    memset(f_dent, 0, sizeof f_dent);
}
static void build_bare(void) {
    static const uint32_t model[BARES] = {0x04CE68AC, 0x070DA056, 0x0443B4F4, 0x0535315E}; static const float far[BARES] = {100.f, 250.f, 120.f, 90.f};
    uint64_t rows; memcpy(&rows, f_at(BASE + 0xDBF7FD0), 8);
    for (unsigned i = 0; i < BARES; i++) {
        const unsigned n = 400 + i; const uint64_t c = f_bare[i] = f_car[0] + (n - CS[0]) * 0x100ull, m = take(0x80); f_binst[i] = 0; p8(c, BASE + (i == 3 ? 0xA22AEA0 : 0xA2E9948)); p4(c + 0x9C, 0x40000 | n); p8(c + 0xF8, 0x1000 + i);
        p8(c + 0x20, m); p4(m + 0x68, model[i]); pf(c + 0x40, 1.f); pf(c + 0x54, 1.f); pf(c + 0x68, 1.f); place(c, 3000.f + far[i], -2000.f, 5.f); if (i < 3) { p2(rows + (n * 51 + 0x16) * 2, 1); p2(rows + (n * 51 + 0x17) * 2, 1); } if (i == 2) p2(rows + (n * 51 + 8) * 2, 1);
    }
}
int f_failone = -1;
void f_play(int i) { p8(BASE + 0xDBF8000, f_ped[i]); }
void f_build(void) {
    if (!img) { img = mmap(0, IMG, 3, MAP_PRIVATE | MAP_ANONYMOUS | MAP_NORESERVE, -1, 0); hp = mmap(0, HEAPN, 3, MAP_PRIVATE | MAP_ANONYMOUS | MAP_NORESERVE, -1, 0); if (img == MAP_FAILED || hp == MAP_FAILED) abort(); }
    else { madvise(img, IMG, MADV_DONTNEED); madvise(hp, HEAPN, MADV_DONTNEED); }
    top = 64; const uint64_t B = BASE;
    p8(B + 0xA2A8638, B + 0x61F9980); p8(B + 0xA2A8598, B + 0x61F5780);
    const uint64_t peds = take(600 * 0x100), pool = take(64), tab = take(600 * 77 * 2), comps = take(77 * 16), tabB = take(600 * 61 * 2), compB = take(61 * 16);
    p8(B + 0xDC092B0, pool); p8(pool, peds); p4(pool + 8, 0x100); p4(pool + 12, 600); p4(B + 0xDC0927C, 77); p8(B + 0xDC09288, tab); p8(B + 0xDC09298, comps);
    memset(f_at(tab), 0xFF, 600 * 77 * 2); memset(f_at(tabB), 0xFF, 600 * 61 * 2);
    p4(B + 0xE68C4D8, 600); p4(B + 0xE68C4DC, 61); p8(B + 0xE68C4E8, tabB); p8(B + 0xE68C4F8, compB); *f_at(B + 0xE68C4DC + 0x3B) = 7;
    static const struct { unsigned k, st; uint64_t vt; } K[] = {{0x40, 0x130, 0xA0AA370}, {0x26, 0x20, 0xA0A72F0}, {0x0F, 0x1600, 0xA0A6770}, {0x4A, 0xCC00, 0xA0AA680}};
    static const unsigned slot[2] = {17, 402};
    for (int i = 0; i < 2; i++) { f_ped[i] = peds + slot[i] * 0x100; p4(f_ped[i] + 0x9C, 0x60000 | slot[i]); }
    for (unsigned k = 0; k < 4; k++) {
        const uint64_t a = take(K[k].st * 5ull); p8(comps + 16 * K[k].k, a); p8(comps + 16 * K[k].k + 8, K[k].st);
        for (int i = 0; i < 2; i++) {
            const uint64_t c = a + K[k].st * (1ull + 2 * (unsigned)i); p2(tab + (slot[i] * 77 + K[k].k) * 2, (uint16_t)(1 + 2 * i)); p8(c, B + K[k].vt); p8(c + 8, f_ped[i] | 1);
            if (k == 0) { f_flags[i] = c; p4(c + 0x1C, i ? 0x02000000 : 0x01000000); }
            if (k == 1) { f_inv[i] = take(0x500); p8(f_inv[i], B + 0xA07D4D0); p8(c + 0x18, f_inv[i]); }
            if (k == 2) f_pedc[i] = c;
            if (k == 3) { f_wanted[i] = c; p4(c + 0x56B0, 5000000);
                for (unsigned j = 0; j < 3; j++) { static const uint16_t T[] = {0x78, 0xD8, 0x104, 0x10C, 0x1B4, 0x1B8, 0x1C4, 0x1C8}; for (unsigned m = 0; m < 8; m++) p4(c + 0x56C0 + 0x1E0 * j + T[m], 1234); p4(c + 0x5F80 + 0x2290 * j, 0x118); }
                pf(c + 0x5680, -1.f); pf(c + 0x5684, -1.f); }
        }
    }
    const uint64_t hold = take(0x8B0 * 30), df = take(0x28 * 8);
    p8(compB + 16 * 24, hold); p8(compB + 16 * 24 + 8, 0x8B0); p8(compB + 16 * 7, df); p8(compB + 16 * 7 + 8, 0x28);
    for (int i = 0; i < 2; i++) {
        const uint64_t c = hold + 0x8B0ull * (2 + (unsigned)i), y = take(0x80), x = take(0x80), r = take(0x44);
        p2(tabB + (slot[i] * 61 + 24) * 2, (uint16_t)(2 + i)); p8(c, B + 0x9F3B780); p8(c + 8, f_ped[i]); p8(c + 0x20, y); p8(y, B + 0xA263AA0); p8(y + 0x68, x); p8(x + 0x10, y);
        p4(x, 4); p4(x + 4, 1); p8(x + 8, r); f_attr[i] = x; f_rec[i] = r;
        const uint32_t w[4] = {0x1357ACE1u * (unsigned)(i + 1), 0x9E3779B9u, 0x7F4A7C15u, 0xBF58476Du}; for (unsigned j = 0; j < 4; j++) p4(r + 8 + 8 * j, w[j]);
        const float base = 250.f, cap = 250.f, sc = 1.f; uint32_t k = ror(w[1], 18); p4(r + 0xC, ror(rol(~b(base), 16), (k & 15) + 3) ^ k); k = ror(w[2], 17); p4(r + 0x14, rol(ror(~b(cap), (k & 15) + 4), 16) ^ k);
        k = ror(w[3], 17); p4(r + 0x1C, ror(rol(~b(sc), 16), (k & 15) + 5) ^ k); pf(x + 0x44, base); pf(x + 0x48, base); pf(x + 0x4C, cap); f_sethp(i, 250.f);
        f_dflag[i] = df + 0x28ull * (3 + (unsigned)i); p2(tabB + (slot[i] * 61 + 7) * 2, (uint16_t)(3 + i)); p8(f_dflag[i], B + 0x9F3B810); p8(f_dflag[i] + 8, f_ped[i] | 1); *f_at(f_dflag[i] + 0x10) = 0x43;
    }
    const uint64_t m = take(0x1A0), lim = take(0x40), g = take(2 * (16 + 16 * 0x170)); static const uint32_t key[2] = {0x257E5BAC, 0x2FE5AF54}, ch[2] = {0x072B3FF4, 0xD058819F};
    p8(B + 0xC282B30, m); p8(m, B + 0xA270FC8); p8(m + 0x140, lim); pf(lim + 0x20, -100.f); pf(lim + 0x24, 10.f); p4(m + 0x148, 2); p8(m + 0x150, g); memset(f_at(g), 0x80, 16); memset(f_at(g + 16 + 16 * 0x170), 0x80, 16);
    for (int i = 0; i < 2; i++) { const uint64_t s = g + (uint64_t)i * (16 + 16 * 0x170) + 16 + 5 * 0x170; *f_at(g + (uint64_t)i * (16 + 16 * 0x170) + 5) = 9; p4(s, key[i]); p4(s + 0x14, ch[i]); pf(s + 0x14C, i ? -60.f : -22.25f); f_score[i] = s + 0x14C;
        const uint64_t lk = f_locks[i] = take(2 * 0x90); p4(s + 0x80, 2); p8(s + 0x88, lk); memset(f_at(lk), 0x80, 16); memset(f_at(lk + 0x90), 0x80, 16); if (i) { *f_at(lk) = 0x11; p8(lk + 0x10, 77); p4(s + 0x84, 1); } }
    const uint64_t lp = take(64), le = take(0xB2B0 * 42ull), lg = take(42 * 4); p8(B + 0xCC90020, lp); p8(lp, le); p4(lp + 8, 0xB2B0); p4(lp + 12, 42); p8(lp + 0x20, lg); p4(lp + 0x28, 0x80000000);
    p4(lg + 4 * 9, 0x80000001); p8(le + 9 * 0xB2B0ull, B + 0xA2D2A90); f_law = le + 9 * 0xB2B0ull + 0x2A78; p4(f_law, 0x1FFFF);
    f_mgr = m; build_more(comps, tab, hold, slot); f_play(0);
    build_bare(); build_life(comps, tab, tabB, compB, slot, hold);
}
/* ---- plat ---- */
int plat_find_game(int *pid, uint64_t *base) { *pid = f_pid; *base = BASE; return f_run ? 0 : -1; }
int plat_alive(int pid) { return f_run && pid == f_pid; }
int plat_maps(int pid, struct region **r, unsigned *n) {
    (void)pid; free(*r); *r = malloc(3 * sizeof **r); *n = 3;
    (*r)[0] = (struct region){BASE, BASE + 0x9000000, 5, 0}; (*r)[1] = (struct region){BASE + 0x9000000, BASE + IMG, 3, 0}; (*r)[2] = (struct region){HEAP, HEAP + HEAPN, 3, 1}; return 0;
}
static int inside(uint64_t a, size_t n) { return (a >= HEAP && a + n <= HEAP + HEAPN) || (a >= BASE && a + n <= BASE + IMG); }
static uint64_t g_sub; /* parts of a millisecond, on top of f_clock */
static void later(unsigned us) { g_sub += us; f_clock += (unsigned)(g_sub / 1000); g_sub %= 1000; }
uint64_t plat_us(void) { if (f_realclock) { struct timespec t; clock_gettime(CLOCK_MONOTONIC, &t); return (uint64_t)t.tv_sec * 1000000u + (uint64_t)t.tv_nsec / 1000u; } return f_clock * 1000ull + g_sub; }
void plat_nap(unsigned us) { if (f_realclock) { const struct timespec t = {us / 1000000, (us % 1000000) * 1000l}; nanosleep(&t, NULL); } else later(us); }
int plat_read(int pid, uint64_t a, void *o, size_t n) {
    if (f_life) { if (!f_realclock) later(110); f_step(); }
    if (pid != f_pid || !f_run || !inside(a, n)) return -1;
    if (a < BASE + 0x9000000 && a >= BASE) f_bad++;
    memcpy(o, f_at(a), n); return 0;
}
static int may(int pid, uint64_t a, size_t n) { return pid == f_pid && f_run && n >= 1 && n <= 16 && ((a >= HEAP && a + n <= HEAP + HEAPN) || (a >= BASE + 0xDC08A30 && a + n <= BASE + 0xDC08A40) || (a == BASE + 0xAF0C4C0 && n == 4)) && (a & ~63ull) == ((a + n - 1) & ~63ull); }
int plat_aim(int pid, uint64_t a, size_t n, const uint8_t line[64], uint64_t *spot) {
    if (f_life) { if (!f_realclock) later(400); f_step(); }
    if (f_refuse) return f_refuse;
    if (f_failone >= 0 && !f_failone--) return 6;
    if (!may(pid, a, n)) { f_bad++; return 1; }
    if (memcmp(f_at(a & ~63ull), line, 64)) return 9;
    *spot = a; return 0;
}
int plat_poke(uint64_t a, const void *v, size_t n) { if (!may(f_pid, a, n)) { f_bad++; return 1; } if (f_life) { if (!f_realclock) later(40); f_step(); } memcpy(f_at(a), v, n); f_log[f_nlog++ % 4096] = a; f_writes++; return 0; }
int plat_write(int pid, uint64_t a, const void *v, size_t n, const uint8_t line[64]) { uint64_t s; const int r = plat_aim(pid, a, n, line, &s); return r ? r : plat_poke(s, v, n); }
unsigned plat_ms(void) { struct timespec t; if (!f_realclock) return f_clock; clock_gettime(CLOCK_MONOTONIC, &t); return (unsigned)(t.tv_sec * 1000 + t.tv_nsec / 1000000); }
void plat_notify(const char *m) { fprintf(stderr, "notify: %s\n", m); }
