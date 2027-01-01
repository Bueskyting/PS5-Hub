/* SPDX-License-Identifier: GPL-3.0-only
 * Data-only trainer for one exact game: PPSA01547 01.003.001.
 * It never reads or writes the game's program code. Every write is 1 to 8 bytes, goes to the game's own
 * memory pools, and is made only after the object was reached through the game's own tables and checked.
 *
 * Addresses, layouts and the health scheme come from dikeckaan/gta6-trainer (GPL-3.0), which credits
 * GronedWaffel/Caminos-GTA-6-Mod-Menu (GPL-3.0-or-later), firmanjml/gta6-web-menu and
 * ACDevkit/Kerosene (MIT). ptwalk.c is from ps5debug-NG (GPL-3.0). */
#include "core.h"
#include "plat.h"
#include <stdarg.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

/* two function pointers in the game's data tell the version */
#define A_FP1 0xA2A8638ull
#define V_FP1 0x61F9980ull
#define A_FP2 0xA2A8598ull
#define V_FP2 0x61F5780ull
/* the table of people */
#define A_PED 0xDBF8000ull
#define A_KINDS 0xDC0927Cull
#define A_TABLE 0xDC09288ull
#define A_COMPS 0xDC09298ull
#define A_POOL 0xDC092B0ull
#define KINDS 77u
#define PEDS 600u
#define PED_SIZE 0x100u
#define K_FLAGS 0x40u
#define VT_FLAGS 0xA0AA370ull
#define HERO_WORD 0x1Cu
#define HERO_BITS 0x03000000u
/* damage mark: what SET_ENTITY_INVINCIBLE sets */
#define GROUP_PED 0xE68C4DCull
#define VT_DFLAG 0x9F3B810ull
#define DFLAG_BIT 0x10u
/* ammo */
#define K_INV 0x26u
#define VT_INVC 0xA0A72F0ull
#define VT_INV 0xA07D4D0ull
#define INV_AMMO 0x44Eu
#define K_PEDC 0x0Fu
#define VT_PEDC 0xA0A6770ull
#define PEDC_AMMO 0x15D5u
/* wanted level: u32 points, u32 stars */
#define K_WANTED 0x4Au
#define VT_WANTED 0xA0AA680ull
#define WANTED 0x5EF8u
/* police events */
#define VA_LAW 0xCC90020ull
#define VT_LAW 0xA2D2A90ull
#define LAW_SIZE 0xB2B0u
#define LAW_MAX 42u
/* health */
#define B_CAP 0xE68C4D8ull
#define B_TABLE 0xE68C4E8ull
#define B_COMPS 0xE68C4F8ull
#define B_KINDS 61u
#define K_HEALTH 24u
#define VT_HOLDER 0x9F3B780ull
#define VT_HEALTH 0xA263AA0ull
#define AT_TOTAL 0x44u
#define REC 0x44u
#define R_CUR 0x04u
#define R_BASE 0x0Cu
#define R_CAP 0x14u
#define R_SCALE 0x1Cu
/* criminal profile */
#define VA_TEMPER 0xC282B30ull
#define VT_TEMPER 0xA270FC8ull
#define TP_SLOT 0x170u
#define TP_BEST 10.f

#define REFUSED_MAX 40 /* refused writes in a row before a switch gives up */

typedef struct { uint64_t ped; uint32_t id; uint64_t flags, wanted, health, dflag; } Char;
static struct region *g_r; static unsigned g_nr;
static int g_pid, g_seen_pid; static uint64_t g_base;
static Char g_p, g_q; /* the one being played; the other main character, when near */
static const char *g_state = "closed"; static char g_note[160];
static int g_on[SW_COUNT]; static unsigned g_bad[SW_COUNT];
static int g_undo[SW_COUNT]; /* could not be put back yet, for example while a save loads: tried again */
static const char *const NAME[SW_COUNT] = {"god", "ammo", "wanted", "profile", "stamina", "focus", "car", "fuel", "nitro", "unlock", "clock", "relation",
    "ignore", "onehit", "fast", "jump", "aim", "recoil", "rapid", "fling", "launch"};
static const char *const TITLE[SW_COUNT] = {"No damage", "Unlimited ammo", "Never wanted", "Best criminal profile", "Endless stamina", "Dead Eye always full", "No car damage", "Fuel never runs out", "Bigger nitro", "Unlock nearby cars", "Stop the clock", "Best relationship",
    "Police ignore you", "One-hit kill", "Run 5 times faster", "Super jump", "Super accuracy", "No recoil", "Rapid fire", "People fly", "Cars fly"};
static unsigned g_writes, g_refused; static int g_rc;
static float g_score[2]; static int g_scored[2];

static unsigned g_notes; unsigned core_notes(void) { return g_notes; }
static void note(const char *f, ...) { va_list a; g_notes++; va_start(a, f); vsnprintf(g_note, sizeof g_note, f, a); va_end(a); }
unsigned core_writes(void) { return g_writes; }
int core_any_on(void) { for (int i = 0; i < SW_COUNT; i++) if (g_on[i]) return 1; return 0; }

/* ---- memory ---- */
static const struct region *region(uint64_t a, uint64_t n) {
    for (unsigned i = 0; i < g_nr; i++) if (a >= g_r[i].s && a + n > a && a + n <= g_r[i].e) return &g_r[i];
    return NULL;
}
static int rd(uint64_t a, void *o, size_t n) {
    const struct region *r = region(a, n);
    if (!r || !(r->prot & 1) || (r->prot & 4)) return -1; /* nothing that can run is read */
    return plat_read(g_pid, a, o, n) ? -1 : 0;
}
static int heap(uint64_t a, uint64_t n) {
    const struct region *r = region(a, n);
    return r && r->prot == 3 && r->pool && r->e - r->s >= (16u << 20) && a >= 0x1000000000ull && a + n <= 0x1200000000ull;
}
static int same_player(void) {
    uint64_t p; uint32_t id;
    return g_p.ped && !rd(g_base + A_PED, &p, 8) && p == g_p.ped && !rd(p + 0x9C, &id, 4) && id == g_p.id;
}
static int same_other(void) { uint32_t id; return g_q.ped && !rd(g_q.ped + 0x9C, &id, 4) && id == g_q.id; }
/* 0 written, 1 written but the game changed it at once, -1 refused */
static int wr(uint64_t a, const void *v, size_t n) {
    uint8_t back[16], line[64]; const uint64_t at = a & ~63ull; const size_t in = 64 - (size_t)(a & 63);
    if (!n || n > sizeof back || !heap(at, 64) || (n > in && !heap(at + 64, 64)) || !same_player()) { g_rc = 100; g_refused++; return -1; }
    if (n > in) {
        int x = wr(a, v, in); if (x < 0) return -1;
        int y = wr(a + in, (const uint8_t *)v + in, n - in); return y < 0 ? -1 : x | y;
    }
    for (int i = 0; i < 4; i++) { /* the line can change between the two reads: try again */
        if (rd(at, line, 64)) { g_rc = 101; break; }
        if ((g_rc = plat_write(g_pid, a, v, n, line)) != 9) break;
    }
    if (g_rc) { g_refused++; return -1; }
    g_writes++;
    return rd(a, back, n) || memcmp(back, v, n) ? 1 : 0;
}
static int bit(uint64_t a, uint8_t m, int want) {
    uint8_t v, n; if (rd(a, &v, 1)) return -1;
    n = want ? (uint8_t)(v | m) : (uint8_t)(v & ~m); return n == v ? 0 : wr(a, &n, 1);
}

/* ---- finding the characters ---- */
static uint64_t component(uint64_t ped, uint32_t id, uint32_t kind, uint64_t vt, uint32_t min) {
    uint64_t tab, comps, h[2], c[2]; uint16_t i; const uint32_t slot = id & 0x1FFFF;
    if (slot >= PEDS || rd(g_base + A_TABLE, &tab, 8) || rd(g_base + A_COMPS, &comps, 8)) return 0;
    if (rd(tab + (uint64_t)(slot * KINDS + kind) * 2, &i, 2) || i == 0xFFFF || rd(comps + 16ull * kind, h, 16)) return 0;
    const uint32_t st = (uint32_t)h[1]; if (st < min || st > 0x20000) return 0;
    const uint64_t a = h[0] + (uint64_t)i * st;
    if (!heap(a, min) || rd(a, c, 16) || c[0] != g_base + vt || (c[1] & ~15ull) != ped) return 0;
    return a;
}
static uint64_t health(uint64_t ped, uint32_t id) {
    uint32_t n[2]; uint64_t tab, comps, h[2], c[2], y, x, v; uint16_t i; const uint32_t slot = id & 0x1FFFF;
    if (slot >= PEDS || rd(g_base + B_CAP, n, 8) || n[0] != PEDS || n[1] != B_KINDS || rd(g_base + B_TABLE, &tab, 8) || rd(g_base + B_COMPS, &comps, 8)) return 0;
    if (rd(tab + (uint64_t)(slot * B_KINDS + K_HEALTH) * 2, &i, 2) || i == 0xFFFF || rd(comps + 16ull * K_HEALTH, h, 16)) return 0;
    const uint32_t st = (uint32_t)h[1]; if (st < 0x28 || st > 0x20000) return 0;
    const uint64_t a = h[0] + (uint64_t)i * st;
    if (!heap(a, 0x28) || rd(a, c, 16) || c[0] != g_base + VT_HOLDER || (c[1] & ~15ull) != ped) return 0;
    if (rd(a + 0x20, &y, 8) || !heap(y, 0x70) || rd(y, &v, 8) || v != g_base + VT_HEALTH) return 0;
    if (rd(y + 0x68, &x, 8) || !heap(x, 0x60) || rd(x + 0x10, &v, 8) || v != y) return 0;
    return x;
}
static uint64_t dflag(Char *c) {
    uint8_t g[0x40]; uint32_t kinds; uint64_t q[2], tab, pools, h[2]; uint16_t i; uint8_t t;
    if (c->dflag && !rd(c->dflag, q, 16) && q[0] == g_base + VT_DFLAG && (q[1] & ~15ull) == c->ped) return c->dflag;
    c->dflag = 0;
    if (!c->ped || rd(g_base + GROUP_PED, g, sizeof g)) return 0;
    memcpy(&kinds, g, 4); memcpy(&tab, g + 0x0C, 8); memcpy(&pools, g + 0x1C, 8); t = g[0x3B];
    if (kinds != B_KINDS || t >= B_KINDS || rd(tab + (uint64_t)((c->id & 0x1FFFF) * kinds + t) * 2, &i, 2) || i == 0xFFFF
        || rd(pools + 16ull * t, h, 16) || (uint32_t)h[1] != 0x28) return 0;
    const uint64_t a = h[0] + (uint64_t)i * 0x28;
    if (!heap(a, 0x28) || rd(a, q, 16) || q[0] != g_base + VT_DFLAG || (q[1] & ~15ull) != c->ped) return 0;
    return c->dflag = a;
}
static void extra_forget(void);
static void more_forget(void);
static void motion_forget(void);
static int clock_stopped(void);
static void forget(void) { memset(&g_p, 0, sizeof g_p); memset(&g_q, 0, sizeof g_q); }
static void off_quietly(void) { memset(g_on, 0, sizeof g_on); memset(g_bad, 0, sizeof g_bad); memset(g_undo, 0, sizeof g_undo); }
static int attach(void) {
    static int known; uint64_t a, b;
    if (g_pid && plat_alive(g_pid) && g_nr) return 0;
    forget(); g_pid = 0; g_nr = 0; g_state = "closed";
    if (plat_find_game(&g_pid, &g_base)) { g_pid = 0; return -1; }
    if (g_pid != g_seen_pid) { /* a new start of the game: nothing stays on */
        if (core_any_on()) note("The game was started again, so everything was switched off.");
        off_quietly(); extra_forget(); more_forget(); motion_forget(); g_seen_pid = g_pid;
    }
    g_state = "loading";
    if (plat_maps(g_pid, &g_r, &g_nr) || rd(g_base + A_FP1, &a, 8) || rd(g_base + A_FP2, &b, 8)) { g_pid = 0; return -1; }
    if (a != g_base + V_FP1 || b != g_base + V_FP2) { g_pid = 0; if (a || b) g_state = "version"; return -1; }
    if (known != g_pid) { known = g_pid; if (clock_stopped()) g_on[SW_CLOCK] = 1; } /* left that way by a trainer before this one: shown as on, so that it can be switched off */
    return 0;
}
static int look(void) {
    uint64_t pool, obj, ped; uint32_t n[2], id, kinds;
    if (attach()) return -1;
    if (same_player() && g_p.flags) {
        if (!g_p.wanted) g_p.wanted = component(g_p.ped, g_p.id, K_WANTED, VT_WANTED, WANTED + 8);
        if (!g_p.health) g_p.health = health(g_p.ped, g_p.id);
        return 0;
    }
    forget(); g_state = "waiting";
    if (plat_maps(g_pid, &g_r, &g_nr)) { g_nr = 0; return -1; }
    if (rd(g_base + A_PED, &ped, 8) || !ped || !heap(ped, PED_SIZE) || rd(ped + 0x9C, &id, 4)) return -1;
    if ((id & 0x3E0000) != 0x60000 || (id & 0x1FFFF) >= PEDS) return -1;
    if (rd(g_base + A_KINDS, &kinds, 4) || kinds != KINDS || rd(g_base + A_POOL, &pool, 8) || rd(pool, &obj, 8) || rd(pool + 8, n, 8)) return -1;
    if (n[0] != PED_SIZE || n[1] != PEDS || obj + (uint64_t)(id & 0x1FFFF) * PED_SIZE != ped) return -1;
    Char c = {ped, id, component(ped, id, K_FLAGS, VT_FLAGS, 0x128), component(ped, id, K_WANTED, VT_WANTED, WANTED + 8), health(ped, id), 0};
    if (!c.flags) return -1;
    g_p = c; g_state = "ready";
    return 0;
}
static int player(void) { /* while the game loads: one look in 300 ms */
    static unsigned miss; const unsigned t = plat_ms(); if (miss && t - miss < 300) return -1;
    const int r = look(); miss = r ? (t ? t : 1) : 0; return r;
}
static void other(void) {
    static unsigned miss; static uint16_t t[PEDS * KINDS]; const unsigned now = plat_ms();
    uint64_t tab, comps, pool, obj, h[2], own; uint32_t w, id;
    if (!g_p.flags || (same_other() && g_q.health) || (miss && now - miss < 2000)) return;
    memset(&g_q, 0, sizeof g_q); miss = now ? now : 1;
    if (rd(g_base + A_TABLE, &tab, 8) || rd(tab, t, sizeof t) || rd(g_base + A_COMPS, &comps, 8) || rd(comps + 16ull * K_FLAGS, h, 16)
        || rd(g_base + A_POOL, &pool, 8) || rd(pool, &obj, 8)) return;
    for (unsigned i = 0; i < PEDS; i++) {
        const uint16_t x = t[i * KINDS + K_FLAGS]; if (x == 0xFFFF) continue;
        const uint64_t c = h[0] + (uint64_t)x * (uint32_t)h[1], ped = obj + (uint64_t)i * PED_SIZE;
        if (ped == g_p.ped || !heap(c, 0x20) || rd(c + 8, &own, 8) || (own & ~15ull) != ped || rd(c + HERO_WORD, &w, 4) || !(w & HERO_BITS)) continue;
        if (!heap(ped, PED_SIZE) || rd(ped + 0x9C, &id, 4) || (id & 0x3E0000) != 0x60000 || (id & 0x1FFFF) != i) continue;
        Char q = {ped, id, component(ped, id, K_FLAGS, VT_FLAGS, 0x128), component(ped, id, K_WANTED, VT_WANTED, WANTED + 8), health(ped, id), 0};
        if (q.flags && q.health) { g_q = q; miss = 0; return; }
    }
}

/* ---- health: scrambled records, the totals are worked out from them ---- */
static uint32_t rol(uint32_t x, unsigned c) { c &= 31; return c ? (x << c) | (x >> (32 - c)) : x; }
static uint32_t ror(uint32_t x, unsigned c) { return rol(x, 32 - (c & 31)); }
static uint32_t word(const uint8_t *r, unsigned o) { uint32_t v; memcpy(&v, r + o, 4); return v; }
static float fl(uint32_t b) { float f; memcpy(&f, &b, 4); return f; }
static uint32_t bits(float f) { uint32_t b; memcpy(&b, &f, 4); return b; }
static float dec_cur(const uint8_t *r) { uint32_t k = ror(word(r, 0x08), 18); return fl(~rol(ror(word(r, R_CUR) ^ k, 16), (k & 15) + 2)); }
static float dec_base(const uint8_t *r) { uint32_t k = ror(word(r, 0x10), 18); return fl(~ror(rol(word(r, R_BASE) ^ k, (k & 15) + 3), 16)); }
static float dec_cap(const uint8_t *r) { uint32_t k = ror(word(r, 0x18), 17); return fl(~rol(ror(word(r, R_CAP) ^ k, 16), (k & 15) + 4)); }
static float dec_scale(const uint8_t *r) { uint32_t k = ror(word(r, 0x20), 17); return fl(~ror(rol(word(r, R_SCALE) ^ k, (k & 15) + 5), 16)); }
static uint32_t enc_cur(const uint8_t *r, float v) { uint32_t k = ror(word(r, 0x08), 18); return rol(ror(~bits(v), (k & 15) + 2), 16) ^ k; }
static float full(const uint8_t *r) { float v = dec_base(r) * dec_scale(r), c = dec_cap(r); return v > c ? c : v; }
typedef struct { uint64_t at, arr; unsigned n; uint8_t r[8][REC]; float t[4], cur, max; } Attr;
static int attr_read(uint64_t at, Attr *a) {
    uint32_t n[2]; memset(a, 0, sizeof *a); a->at = at;
    if (!at || !heap(at, 0x54) || rd(at, n, 8) || n[1] < 1 || n[1] > 8 || n[0] < n[1] || n[0] > 64 || rd(at + 8, &a->arr, 8) || !heap(a->arr, n[1] * REC)) return -1;
    a->n = n[1];
    if (rd(a->arr, a->r, a->n * REC) || rd(at + AT_TOTAL, a->t, 16)) return -1;
    for (unsigned i = 0; i < a->n; i++) {
        float c = dec_cur(a->r[i]), b = dec_base(a->r[i]), k = dec_cap(a->r[i]), s = dec_scale(a->r[i]);
        if (!(c >= 0.f && c < 1e7f) || !(b >= 0.f && b < 1e6f) || !(k >= 0.f && k < 1e6f) || !(s >= 0.f && s <= 10.f)) return -1;
        a->cur += c; a->max += full(a->r[i]);
    }
    return 0;
}
static int attr_fill(Attr *a, int from_zero) {
    int r = 0; if (!(a->cur > 0.f) && !from_zero) return -1; /* health: never on a dead character */
    for (unsigned i = 0; i < a->n; i++) if (dec_cur(a->r[i]) < full(a->r[i]) * 0.99f) {
        const uint32_t v = enc_cur(a->r[i], full(a->r[i])); r |= wr(a->arr + i * REC + R_CUR, &v, 4);
    }
    if (a->t[3] < a->max * 0.99f || a->t[3] > a->max * 1.01f) r |= wr(a->at + AT_TOTAL + 12, &a->max, 4);
    return r < 0 ? -1 : 0;
}
int core_heal(void) {
    Attr a; if (player() || attr_read(g_p.health, &a) || attr_fill(&a, 0)) return -1;
    other(); if (same_other() && !attr_read(g_q.health, &a)) attr_fill(&a, 0);
    return 0;
}

/* ---- no damage ---- */
static int god(int want) {
    if (player()) return -1;
    const uint64_t a = dflag(&g_p); int r = a ? bit(a + 0x10, DFLAG_BIT, want) : -1;
    other(); if (same_other()) { const uint64_t b = dflag(&g_q); if (b) bit(b + 0x10, DFLAG_BIT, want); }
    return r < 0 ? -1 : 0;
}
static int marked(Char *c) { const uint64_t a = dflag(c); uint8_t v; return a && !rd(a + 0x10, &v, 1) && (v & DFLAG_BIT); }

/* ---- unlimited ammo: what was there before is put back ---- */
static struct { uint64_t ped, inv, pedc; uint8_t inv0, pedc0; } g_inv[2];
static int inv_live(uint64_t *inv, uint64_t *pedc) {
    uint64_t c, v;
    if (!(c = component(g_p.ped, g_p.id, K_INV, VT_INVC, 0x20)) || !(*pedc = component(g_p.ped, g_p.id, K_PEDC, VT_PEDC, 0x15D8))) return -1;
    return rd(c + 0x18, inv, 8) || !heap(*inv, 0x450) || rd(*inv, &v, 8) || v != g_base + VT_INV ? -1 : 0;
}
static int inv_ok(int k) {
    uint64_t v, q[2];
    return g_inv[k].ped && !rd(g_inv[k].inv, &v, 8) && v == g_base + VT_INV && !rd(g_inv[k].pedc, q, 16) && q[0] == g_base + VT_PEDC && (q[1] & ~15ull) == g_inv[k].ped;
}
static int ammo(int want) {
    uint64_t inv, pc; int k, r = 0;
    if (!want) {
        if (player()) r = -1; /* also picks up a change of character, which writing needs */
        for (k = 0; k < 2; k++) if (inv_ok(k)) {
            if (!(g_inv[k].inv0 & 1)) r |= bit(g_inv[k].inv + INV_AMMO, 1, 0);
            if (!(g_inv[k].pedc0 & 8)) r |= bit(g_inv[k].pedc + PEDC_AMMO, 8, 0);
        }
        memset(g_inv, 0, sizeof g_inv); return r < 0 ? -1 : 0;
    }
    if (player() || inv_live(&inv, &pc)) return -1;
    for (k = 0; k < 2 && !(g_inv[k].ped == g_p.ped && g_inv[k].inv == inv && g_inv[k].pedc == pc); k++) {}
    if (k == 2) {
        uint8_t a, b; if (rd(inv + INV_AMMO, &a, 1) || rd(pc + PEDC_AMMO, &b, 1)) return -1;
        for (k = 0; k < 2 && inv_ok(k); k++) {}
        if (k == 2) k = 0;
        g_inv[k].ped = g_p.ped; g_inv[k].inv = inv; g_inv[k].pedc = pc; g_inv[k].inv0 = a; g_inv[k].pedc0 = b;
    }
    r = bit(inv + INV_AMMO, 1, 1) | bit(pc + PEDC_AMMO, 8, 1);
    return r < 0 ? -1 : 0;
}
static int ammo_on(void) { uint64_t i, p; uint8_t a, b; return !inv_live(&i, &p) && !rd(i + INV_AMMO, &a, 1) && !rd(p + PEDC_AMMO, &b, 1) && (a & 1) && (b & 8); }

/* ---- never wanted: stars and points, the search that would follow, and the open police events ---- */
static int stars(uint64_t rec, uint32_t w[2]) { return !rec || rd(rec + WANTED, w, 8) || w[1] > 6 ? -1 : 0; }
static int stars_off(uint64_t rec) { uint32_t w[2]; static const uint32_t z[2]; return stars(rec, w) ? -1 : w[0] | w[1] ? wr(rec + WANTED, z, 8) : 0; }
static const uint16_t AREA_F[] = {0x1B0, 0x1CC, 0x118, 0x11C, 0x168, 0x78, 0xD8, 0x104, 0x10C, 0x1B4, 0x1B8, 0x1C4, 0x1C8};
static uint32_t at32(const uint8_t *p, unsigned o) { uint32_t v; memcpy(&v, p + o, 4); return v; }
static void search_off(uint64_t rec) {
    static uint8_t a[3][0x1E0]; uint32_t w[2], now, t, n; int c = -1; float f[2]; static const float none[2] = {-1.f, -1.f};
    if (stars(rec, w) || w[0] || w[1] || rd(rec + 0x56B0, &now, 4) || !now || now > 0x7F000000u || rd(rec + 0x56C0, a, sizeof a)) return;
    for (int i = 0; i < 3; i++) { /* the end of a search brought forward to a second from now */
        const uint32_t e = at32(a[i], 0x1CC); if (e > now + 1000 && e < now + 7200000u) { t = now + 1000; wr(rec + 0x56C0 + 0x1E0ull * (unsigned)i + 0x1CC, &t, 4); memcpy(a[i] + 0x1CC, &t, 4); }
    }
    for (int i = 2; i >= 0 && c < 0; i--) { /* an area nothing is searched in */
        const uint32_t z = at32(a[i], 0x78); int ok = z != 0;
        for (unsigned k = 0; k < 5; k++) ok &= !at32(a[i], AREA_F[k]);
        for (unsigned k = 6; k < sizeof AREA_F / sizeof *AREA_F; k++) ok &= at32(a[i], AREA_F[k]) == z;
        if (ok) c = i;
    }
    if (c >= 0) for (int i = 0; i < 3; i++) for (unsigned k = 0; k < sizeof AREA_F / sizeof *AREA_F; k++) {
        n = at32(a[c], AREA_F[k]); if (at32(a[i], AREA_F[k]) != n) wr(rec + 0x56C0 + 0x1E0ull * (unsigned)i + AREA_F[k], &n, 4);
    }
    for (int k = 0; k < 3; k++) { /* marks of old crimes */
        const uint64_t b = rec + 0x5F80 + 0x2290ull * (unsigned)k; const uint32_t zero = 0; if (rd(b, &n, 4) || (n & 0xFF) != 24) continue;
        for (int i = 0; i < 24; i++) {
            const uint64_t e = b + 0x10 + 0x170ull * (unsigned)i; if (!heap(e, 0x170) || rd(e + 0x64, &t, 4)) return;
            if (t && !(t & ~0x10001u)) { wr(e + 0x64, &zero, 4); wr(e + 0x38, &zero, 4); }
        }
    }
    if (!rd(rec + 0x5680, f, 8) && !(f[0] == -1.f && f[1] == -1.f) && f[0] >= -1.f && f[0] < 1e5f && f[1] >= -1.f && f[1] < 1e5f) wr(rec + 0x5680, none, 8);
}
static void events_off(void) {
    uint64_t pool, base, gens, vt; uint32_t h[2], mask, g[LAW_MAX], who; const uint32_t nobody = 0x1FFFF; const int q = same_other();
    if (rd(g_base + VA_LAW, &pool, 8) || !heap(pool, 0x40) || rd(pool, &base, 8) || rd(pool + 8, h, 8) || h[0] != LAW_SIZE || h[1] != LAW_MAX || !heap(base, (uint64_t)LAW_SIZE * LAW_MAX)
        || rd(pool + 0x20, &gens, 8) || !heap(gens, sizeof g) || rd(pool + 0x28, &mask, 4) || !mask || rd(gens, g, sizeof g)) return;
    for (uint32_t i = 0; i < LAW_MAX; i++) {
        const uint64_t e = base + (uint64_t)i * LAW_SIZE; if (~g[i] & mask) continue;
        if (rd(e, &vt, 8) || vt != g_base + VT_LAW || rd(e + 0x2A78, &who, 4) || (who != g_p.id && !(q && who == g_q.id))) continue;
        wr(e + 0x2A78, &nobody, 4);
    }
}
static int wanted(void) {
    static unsigned last; const unsigned t = plat_ms();
    if (player()) return -1;
    const int r = stars_off(g_p.wanted); other(); const int q = same_other() && g_q.wanted;
    if (q) stars_off(g_q.wanted);
    events_off();
    if (t - last >= 500) { last = t; search_off(g_p.wanted); if (q) search_off(g_q.wanted); }
    return r < 0 ? -1 : 0;
}

/* ---- criminal profile, 0 Jason, 1 Lucia ---- */
static const uint32_t TP_KEY[2] = {0x257E5BACu, 0x2FE5AF54u}, TP_CHAR[2] = {0x072B3FF4u, 0xD058819Fu};
static uint64_t temper(int who) {
    uint64_t m, c, g, v; uint32_t n, k[6]; float lim[2]; uint8_t h[16];
    if (rd(g_base + VA_TEMPER, &m, 8) || !heap(m, 0x198) || rd(m, &v, 8) || v != g_base + VT_TEMPER) return 0;
    if (rd(m + 0x140, &c, 8) || !heap(c, 0x28) || rd(c + 0x20, lim, 8) || lim[0] != -100.f || lim[1] != 10.f) return 0;
    if (rd(m + 0x148, &n, 4) || !n || n > 64 || rd(m + 0x150, &g, 8) || !heap(g, (uint64_t)n * (16 + 16 * TP_SLOT))) return 0;
    for (uint32_t i = 0; i < n; i++) {
        const uint64_t b = g + (uint64_t)i * (16 + 16 * TP_SLOT); if (rd(b, h, 16)) return 0;
        for (unsigned j = 0; j < 16; j++) {
            const uint64_t s = b + 16 + (uint64_t)j * TP_SLOT;
            if (!(h[j] & 0x80) && !rd(s, k, sizeof k) && k[0] == TP_KEY[who] && k[5] == TP_CHAR[who]) return s;
        }
    }
    return 0;
}
static int profile(int want) {
    int r = 0, seen = 0; const float best = TP_BEST; const int32_t calm = 0; if (player()) return -1;
    for (int i = 0; i < 2; i++) {
        const uint64_t s = temper(i); float v; int32_t st; g_scored[i] = 0;
        if (!s || rd(s + 0x14C, &v, 4) || rd(s + 0x150, &st, 4) || !(v >= -100.f && v <= 10.f) || st < 0 || st > 3) continue;
        seen = 1;
        if (want && st) r |= wr(s + 0x150, &calm, 4);
        if (want && v < best) { const int x = wr(s + 0x14C, &best, 4); r |= x; if (x >= 0) v = best; }
        g_score[i] = v; g_scored[i] = 1;
    }
    return !seen || r < 0 ? -1 : 0;
}

#include "extra.h"
#include "more.h"
#include "motion.h"

/* ---- switches ---- */
static int apply(int i, int want) {
    switch (i) {
    case SW_GOD: return god(want);
    case SW_AMMO: return ammo(want);
    case SW_CAR: return carsafe(want);
    case SW_CLOCK: return stop_clock(want);
    case SW_IGNORE: return ignore(want);
    case SW_ONEHIT: return onehit(want);
    case SW_JUMP: return jump(want);
    case SW_AIM: return aim(want);
    case SW_RECOIL: return recoil(want);
    case SW_FLING: return fling(want);
    case SW_LAUNCH: return launch(want);
    default: break; /* the rest has nothing to put back */
    }
    if (!want) return 0;
    switch (i) {
    case SW_WANTED: return wanted();
    case SW_PROFILE: return profile(1);
    case SW_STAMINA: return stamina();
    case SW_FOCUS: return focus();
    case SW_FUEL: return fuel(1);
    case SW_NITRO: return nitro(1);
    case SW_UNLOCK: return unlock();
    case SW_RAPID: return rapid();
    case SW_FAST: return player() ? -1 : 0; /* the work is done in motion() */
    default: return relation(1);
    }
}
static int undo(int i) { const int r = apply(i, 0); g_undo[i] = r && (i == SW_CLOCK || i == SW_CAR || (i >= SW_IGNORE && i <= SW_RECOIL)); return r; }
int core_switch(const char *name, int on) {
    for (int i = 0; i < SW_COUNT; i++) if (!strcmp(name, NAME[i])) {
        g_note[0] = 0; g_bad[i] = 0;
        if (!on) { const int was = g_on[i]; g_on[i] = 0; return was || g_undo[i] ? undo(i) : 0; }
        if (apply(i, 1)) { undo(i); return -1; }
        g_on[i] = 1; g_undo[i] = 0; return 0;
    }
    return -2;
}
void core_all_off(const char *why) {
    if (!core_any_on()) return;
    for (int i = 0; i < SW_COUNT; i++) if (g_on[i]) { g_on[i] = 0; undo(i); }
    if (why) note("%s", why);
}
static int g_hot;
int core_pause(void) { return g_hot ? g_beat + (uint64_t)(g_mo.every * 0.68e6f) > plat_us() + 3000 : core_busy() || g_on[SW_FAST] || g_on[SW_JUMP] ? 5 : core_any_on() ? 25 : 1000; }
void core_tick(void) {
    static unsigned last[SW_COUNT]; static const unsigned EVERY[SW_COUNT] = {100, 250, 50, 1000, 100, 200, 250, 500, 25, 300, 1000, 1000, 250, 500, 1000, 250, 250, 25, 1, 30, 30}; const unsigned t = plat_ms();
    move_step(); g_hot = motion(); g_hot |= carry();
    for (int i = 0; i < SW_COUNT; i++) {
        if (!g_on[i] && g_undo[i] && t - last[i] >= 1000) { last[i] = t; if (!player() && g_undo[i]) undo(i); continue; }
        if (!g_on[i] || t - last[i] < EVERY[i]) continue;
        last[i] = t; const unsigned before = g_refused; if (player() || !g_on[i]) continue; /* loading: wait; a new start of the game has just switched it off */
        if (apply(i, 1) && g_refused != before && ++g_bad[i] >= REFUSED_MAX) {
            g_on[i] = 0; undo(i); note("The PS5 refused the changes for \"%s\", so it was switched off (code %d).", TITLE[i], g_rc);
        } else if (g_refused == before) g_bad[i] = 0;
    }
}
static int num(char *o, size_t cap, const char *k, int ok, double v) { return ok ? snprintf(o, cap, ",\"%s\":%.1f", k, v) : snprintf(o, cap, ",\"%s\":null", k); }
static int person(char *o, size_t cap, const char *k, Char *c, int there) {
    Attr a; uint32_t w[2]; int l = snprintf(o, cap, ",\"%s\":", k);
    if (!there) return l + snprintf(o + l, cap - (size_t)l, "null");
    const int h = !attr_read(c->health, &a), s = !stars(c->wanted, w);
    l += snprintf(o + l, cap - (size_t)l, "{\"protected\":%s", marked(c) ? "true" : "false");
    l += num(o + l, cap - (size_t)l, "hp", h, (double)a.cur); l += num(o + l, cap - (size_t)l, "hp_max", h, (double)a.max);
    l += num(o + l, cap - (size_t)l, "stars", s, s ? w[1] : 0); l += num(o + l, cap - (size_t)l, "points", s, s ? w[0] : 0);
    return l + snprintf(o + l, cap - (size_t)l, "}");
}
int core_state(char *o, size_t cap) { /* cap: 4096 is plenty */
    const int in = !player(); int l, empty = 0; int64_t cash = 0; int32_t c[8] = {0};
    if (in) { other(); if (!g_on[SW_PROFILE]) profile(0); if (!g_on[SW_FUEL]) fuel(0); if (!g_on[SW_NITRO]) nitro(0); if (!g_on[SW_RELATION]) relation(0); }
    else { g_scored[0] = g_scored[1] = 0; g_tank = g_nitro = -1.f; g_rel = -1; g_rellock = g_carsafe = 0; }
    l = snprintf(o, cap, "{\"state\":\"%s\"", g_state);
    for (int i = 0; i < SW_COUNT; i++) l += snprintf(o + l, cap - (size_t)l, ",\"%s\":%d", NAME[i], g_on[i]);
    const int car = in && my_car(), rich = in && cash_at(&cash, &empty), day = in && !clock_read(c);
    l += num(o + l, cap - (size_t)l, "tank", g_tank >= 0.f, (double)g_tank * 100.); l += num(o + l, cap - (size_t)l, "nitro_now", g_nitro >= 0.f, (double)g_nitro * 100.);
    l += num(o + l, cap - (size_t)l, "cash", rich || empty, (double)cash); l += num(o + l, cap - (size_t)l, "rel", g_rel >= 0, g_rel);
    l += snprintf(o + l, cap - (size_t)l, ",\"rel_locked\":%s,\"in_car\":%s,\"car_safe\":%s", g_rellock ? "true" : "false", car ? "true" : "false", car && g_on[SW_CAR] && g_carsafe ? "true" : "false");
    l += day ? snprintf(o + l, cap - (size_t)l, ",\"time\":\"%02d:%02d\"", (int)c[4], (int)c[5]) : snprintf(o + l, cap - (size_t)l, ",\"time\":null");
    l += snprintf(o + l, cap - (size_t)l, ",\"moving\":%s,\"ammo_live\":%s,\"writes\":%u,\"refused\":%u,\"code\":%d,\"note\":\"", core_busy() ? "true" : "false", in && ammo_on() ? "true" : "false", g_writes, g_refused, g_rc);
    for (const char *s = g_note; *s && (size_t)l + 8 < cap; s++) { if (*s == '"' || *s == '\\') o[l++] = '\\'; o[l++] = *s; }
    l += snprintf(o + l, cap - (size_t)l, "\"");
    l += person(o + l, cap - (size_t)l, "you", &g_p, in); l += person(o + l, cap - (size_t)l, "partner", &g_q, in && same_other());
    l += num(o + l, cap - (size_t)l, "jason", g_scored[0], (double)g_score[0]); l += num(o + l, cap - (size_t)l, "lucia", g_scored[1], (double)g_score[1]);
    return l + snprintf(o + l, cap - (size_t)l, "}");
}
