/* SPDX-License-Identifier: GPL-3.0-only -- part of core.c: police ignore you, one-hit kill, running, jumping, aiming, recoil,
 * rapid fire, a random car, places to go. Only data is changed, and all of it is put back when the switch goes off.
 * Moving cars is ported from dikeckaan/gta6-trainer (GPL-3.0). Layouts: letilav0/VISE and ACDevkit/Kerosene
 * with Gamen0ut's recoil notes (MIT); names: shyncf-source/gta6-runtime-hashes; places on the PS5 build were measured for this trainer. */
#include "cars.h"
#define K_GUN 0x19u
#define VT_GUN 0xA0A65A0ull
#define VT_GITEM 0xA074A10ull
#define VT_GINFO 0xA074970ull
#define VT_GSPEC 0xA074910ull
#define VT_AIM 0xA07E550ull
#define K_DMG 0x20u
#define VT_DMG 0xA0A70A0ull
#define DMG_N 19
#define K_RUN 0x2Cu
#define VT_RUN 0xA0A7B70ull
#define K_TRICK 0x33u
#define VT_TRICK 0xA0A7D20ull
#define VT_TREC 0xA0A5810ull
#define K_SHOT 0x4Bu
#define VT_SHOT 0xA0AA6F0ull
#define SHOT_WAIT 0x15A8u
#define VT_RLIST 0xA28A0C0ull
#define VT_RREC 0xA0745A0ull
#define VT_BOX 0xA2E94A8ull
#define VT_K38 0xA0AA1A0ull
#define VT_CAR 0xA2E9948ull
#define VT_BODY 0xA1E0140ull
#define VT_INST 0xA311010ull
#define VT_SOLV 0xA302858ull
#define VT_SOLV2 0xA3029B8ull

/* ---- values that are put back: what the game had is noted before the first change ---- */
#define KEEP 128
typedef struct { int sw, seen; uint64_t obj, vt, own, sub; uint32_t via; uint64_t at; uint32_t old, ours; } Keep;
static Keep g_keep[KEEP];
static int keep_ok(const Keep *k) { /* still the same object of the same owner */
    uint64_t q[2], s;
    if (rd(k->obj, q, 16) || q[0] != g_base + k->vt || (k->own && (q[1] & ~15ull) != k->own)) return 0;
    return !k->via || (!rd(k->obj + k->via, &s, 8) && s == k->sub);
}
static Keep *kept(int sw, uint64_t at) { for (int i = 0; i < KEEP; i++) if (g_keep[i].at == at && g_keep[i].sw == sw) return &g_keep[i]; return NULL; }
static void unseen(int sw) { for (int i = 0; i < KEEP; i++) if (g_keep[i].sw == sw) g_keep[i].seen = 0; }
static int hold(const Keep *w, uint32_t cur) { /* w: switch, object, place and our value; cur: what is there now */
    Keep *k = kept(w->sw, w->at);
    if (k && (k->obj != w->obj || k->own != w->own || k->sub != w->sub)) { k->at = 0; k = NULL; }
    if (k) { k->seen = 1; if (cur == w->ours && k->ours == w->ours) return 0; if (cur != k->ours) k->old = cur; k->ours = w->ours; return wr(w->at, &w->ours, 4) < 0 ? -1 : 0; }
    if (cur == w->ours) return 0;
    for (int i = 0; i < KEEP && !k; i++) if (!g_keep[i].at) k = &g_keep[i];
    if (!k) return -1; /* what cannot be noted is not changed */
    *k = *w; k->old = cur; k->seen = 1; if (wr(w->at, &w->ours, 4) >= 0) return 0;
    k->at = 0; return -1;
}
static int give_back(int sw, int all) { /* all, or only what was not seen in the last round: another gun, another character */
    int r = 0;
    for (int i = 0; i < KEEP; i++) {
        Keep *k = &g_keep[i]; uint32_t v; if (!k->at || k->sw != sw || (!all && k->seen)) continue;
        if (keep_ok(k) && !rd(k->at, &v, 4) && v == k->ours && wr(k->at, &k->old, 4) < 0) { r = -1; continue; }
        k->at = 0;
    }
    return r;
}

/* ---- police ignore you: the game's own list of who asked for it, and the marks in the character's law record ---- */
#define LOCKS_POLICE 0x80 /* in the story record: u32 groups, u32 entries, groups of 16 marks and 16 names */
#define LOCK_NAME 0x52454E4941525436ull /* our own entry */
#define LAW_FORCE 0x5DB0 /* u8 */
static const uint8_t LAW_MARK[4] = {0x10, 0x08, 0xD4, 0x0F}; /* +0x10: the law, the police and the army do not react, look for, or hear of the character */
static struct { uint64_t ped, rec; uint32_t had; uint8_t force; } g_ign[2];
static int law_ok(uint64_t rec, uint64_t ped) { uint64_t q[2]; return rec && !rd(rec, q, 16) && q[0] == g_base + VT_WANTED && (q[1] & ~15ull) == ped; }
static int lock_police(int who, int want) {
    const uint64_t s = temper(who); uint64_t g, k, name = LOCK_NAME, spot = 0, mine = 0; uint32_t h[2], n, full = 0; uint8_t c[16], v;
    if (!s || rd(s + LOCKS_POLICE, h, 8) || rd(s + LOCKS_POLICE + 8, &g, 8)) return -1;
    if (!h[0] && !h[1]) return want ? -1 : 0; /* the game has not made the list yet */
    if (h[0] > 64 || (h[0] & (h[0] - 1)) || h[1] > h[0] * 14 || (g & 7) || !heap(g, h[0] * 0x90ull)) return -1;
    for (uint32_t i = 0; i < h[0]; i++) {
        const uint64_t b = g + i * 0x90ull; if (rd(b, c, 16)) return -1;
        for (unsigned j = 0; j < 16; j++) {
            if (c[j] == 0x80 && !spot) spot = b + j;
            if (c[j] & 0x80) continue;
            full++; if (rd(b + 0x10 + j * 8, &k, 8)) return -1;
            if (k == LOCK_NAME) mine = b + j;
        }
    }
    if (full != h[1]) return -1; /* not such a list, or the game is at it */
    if (!want == !mine) return 0;
    if (want) {
        if (!spot || h[1] + 1 > h[0] * 14) return -1;
        v = 0x2A; n = h[1] + 1; const uint64_t b = g + (spot - g) / 0x90 * 0x90;
        if (wr(b + 0x10 + (spot - b) * 8, &name, 8) < 0 || wr(spot, &v, 1) < 0) return -1;
        if (wr(s + LOCKS_POLICE + 4, &n, 4) < 0) { v = 0x80; wr(spot, &v, 1); return -1; }
        return 0;
    }
    if (!h[1]) return -1;
    v = 0x80; n = h[1] - 1; return wr(mine, &v, 1) < 0 || wr(s + LOCKS_POLICE + 4, &n, 4) < 0 ? -1 : 0;
}
static int ignore_one(const Char *c) {
    uint32_t v; uint8_t f; int k, r = 0; if (!law_ok(c->wanted, c->ped) || rd(c->wanted + 0x10, &v, 4) || v >> 28 || rd(c->wanted + LAW_FORCE, &f, 1) || f > 1) return -1;
    for (k = 0; k < 2 && !(g_ign[k].ped == c->ped && g_ign[k].rec == c->wanted); k++) {}
    if (k == 2) {
        for (k = 0; k < 2 && law_ok(g_ign[k].rec, g_ign[k].ped); k++) {}
        if (k == 2) return -1;
        g_ign[k].ped = c->ped; g_ign[k].rec = c->wanted; g_ign[k].had = v; g_ign[k].force = f;
    }
    for (int i = 0; i < 4; i++) if (bit(c->wanted + 0x10 + (unsigned)i, LAW_MARK[i], 1) < 0) r = -1;
    return bit(c->wanted + LAW_FORCE, 1, 1) < 0 ? -1 : r;
}
static int ignore(int want) {
    int r = 0, l = 0; if (player()) return -1;
    if (!want) {
        for (int k = 0; k < 2; k++) {
            int bad = 0; if (lock_police(k, 0) < 0 && temper(k)) bad = 1;
            if (law_ok(g_ign[k].rec, g_ign[k].ped)) {
                for (int i = 0; i < 4; i++) bad |= bit(g_ign[k].rec + 0x10 + (unsigned)i, (uint8_t)(LAW_MARK[i] & ~(g_ign[k].had >> (8 * i))), 0) < 0;
                if (!g_ign[k].force) bad |= bit(g_ign[k].rec + LAW_FORCE, 1, 0) < 0;
            }
            if (bad) r = -1; else memset(&g_ign[k], 0, sizeof g_ign[k]);
        }
        return r;
    }
    if (ignore_one(&g_p)) return -1;
    for (int k = 0; k < 2; k++) l += !lock_police(k, 1);
    if (!l) return -1;
    other(); if (same_other()) ignore_one(&g_q);
    events_off(); return r;
}

/* ---- one-hit kill: how much the damage done counts, one number for each kind of damage ---- */
static int onehit(int want) {
    uint64_t c, r, own; float t[DMG_N * 3]; const float much = 100.f; int bad = 0; if (player()) return -1;
    if (!want) return give_back(SW_ONEHIT, 1);
    if (!(c = component(g_p.ped, g_p.id, K_DMG, VT_DMG, 0x118)) || rd(c + 0x110, &r, 8) || !heap(r, 0xE0 + sizeof t) || rd(r + 0x38, &own, 8) || (own & ~15ull) != g_p.ped || rd(r + 0xE0, t, sizeof t)) return -1;
    for (int i = 0; i < DMG_N; i++) if (!(t[i * 3] >= 0.f && t[i * 3] <= 1000.f) || !(t[i * 3 + 1] >= 0.f && t[i * 3 + 1] <= 1000.f)) return -1;
    unseen(SW_ONEHIT);
    for (int i = 0; i < DMG_N; i++) { const Keep k = {.sw = SW_ONEHIT, .obj = c, .vt = VT_DMG, .own = g_p.ped, .sub = r, .via = 0x110, .at = r + 0xE0 + 12ull * (unsigned)i, .ours = bits(much)}; bad |= hold(&k, bits(t[i * 3])); }
    return give_back(SW_ONEHIT, 0) | bad;
}

/* ---- running: the third and fourth of four speeds, in two sets. The game writes its own again with every change of pose ---- */
#define RUN_MAX 20.f
static int fast(int want) {
    static const uint32_t SET[2] = {0x1424, 0x1438}; uint64_t c; int bad = 0; if (player()) return -1;
    if (!want) return give_back(SW_FAST, 1);
    if (!(c = component(g_p.ped, g_p.id, K_RUN, VT_RUN, 0x1450))) return -1;
    unseen(SW_FAST);
    for (int s = 0; s < 2; s++) {
        float v[4]; uint32_t n; if (rd(c + SET[s], v, 16) || rd(c + SET[s] + 16, &n, 4) || n != 4) return -1;
        for (int i = 2; i < 4; i++) {
            const uint64_t at = c + SET[s] + 4u * (unsigned)i; Keep *o = kept(SW_FAST, at); if (o && o->obj == c && o->own == g_p.ped && o->ours == bits(v[i])) { o->seen = 1; continue; }
            if (!(v[i] >= 0.3f && v[i] <= 12.f)) { bad = -1; continue; }
            const float to = v[i] * 3.f > RUN_MAX ? RUN_MAX : v[i] * 3.f; const Keep k = {.sw = SW_FAST, .obj = c, .vt = VT_RUN, .own = g_p.ped, .at = at, .ours = bits(to)}; bad |= hold(&k, bits(v[i]));
        }
    }
    return give_back(SW_FAST, 0) | bad;
}

/* ---- super jump: the game's own, one bit of a scrambled byte that is 0 when on. The upper half of that byte must stay all ones ---- */
static uint8_t turn8(uint8_t v, unsigned n) { n &= 7; return (uint8_t)(v << n | v >> ((8 - n) & 7)); }
static uint8_t trick_dec(const uint8_t *p) { const uint8_t k = turn8(p[1], 7); return turn8(turn8((uint8_t)(p[0] ^ k), 4), (k & 3) + 1u); }
static uint8_t trick_enc(uint8_t v, uint8_t key) { const uint8_t k = turn8(key, 7); return turn8(turn8(v, 7 - (k & 3)), 4) ^ k; }
static struct { uint64_t ped, part, rec; uint8_t had; } g_jump[2];
static int trick_ok(uint64_t part, uint64_t rec, uint64_t ped) {
    uint64_t q[2], r; return part && !rd(part, q, 16) && q[0] == g_base + VT_TRICK && (q[1] & ~15ull) == ped && !rd(part + 0x1050, &r, 8) && r == rec
        && heap(r, 0x110) && !rd(r, q, 16) && q[0] == g_base + VT_TREC && (q[1] & ~15ull) == ped;
}
static int trick(uint64_t rec, int on) {
    uint8_t p[4], to[2]; if (rd(rec + 0x108, p, 4) || trick_dec(p) < 0xF0 || trick_dec(p + 2) < 0xF0) return -1;
    const uint8_t is = trick_dec(p + 2), v = on ? is & (uint8_t)~8 : is | 8; if (v == is) return 0;
    to[1] = p[3]; to[0] = trick_enc(v, p[3]); if (trick_dec(to) != v) return -1;
    return wr(rec + 0x10A, to, 2) < 0 ? -1 : 0; /* value and key together */
}
static int jump(int want) {
    uint64_t c, rec; uint8_t p[4]; int k, r = 0; if (player()) return -1;
    if (!want) {
        for (k = 0; k < 2; k++) { if (trick_ok(g_jump[k].part, g_jump[k].rec, g_jump[k].ped) && !g_jump[k].had && trick(g_jump[k].rec, 0)) { r = -1; continue; } memset(&g_jump[k], 0, sizeof g_jump[k]); }
        return r;
    }
    if (!(c = component(g_p.ped, g_p.id, K_TRICK, VT_TRICK, 0x1058)) || rd(c + 0x1050, &rec, 8) || !trick_ok(c, rec, g_p.ped) || rd(rec + 0x108, p, 4)) return -1;
    for (k = 0; k < 2 && !(g_jump[k].ped == g_p.ped && g_jump[k].rec == rec); k++) {}
    if (k == 2) {
        for (k = 0; k < 2 && trick_ok(g_jump[k].part, g_jump[k].rec, g_jump[k].ped); k++) {}
        if (k == 2) return -1;
        g_jump[k].ped = g_p.ped; g_jump[k].part = c; g_jump[k].rec = rec; g_jump[k].had = !(trick_dec(p + 2) & 8);
    }
    return trick(rec, 1);
}

/* ---- the gun in the hand ---- */
static int gun(uint64_t *info, uint64_t *spec) { /* 1 found, 0 no gun, -1 not as expected */
    uint64_t c, it, q[6], i[3], v; *info = *spec = 0;
    if (!(c = component(g_p.ped, g_p.id, K_GUN, VT_GUN, 0x1C0)) || rd(c + 0x1B0, &it, 8)) return -1;
    if (!it) return 0;
    if (!heap(it, 0x30) || rd(it, q, 0x30) || q[0] != g_base + VT_GITEM || !heap(q[5], 0x70) || rd(q[5], i, 24) || i[0] != g_base + VT_GINFO || !heap(i[2], 0x1A0) || rd(i[2], &v, 8) || v != g_base + VT_GSPEC) return -1;
    *info = q[5]; *spec = i[2]; return 1;
}
/* Super accuracy: no spread, and none added by firing. Every gun of that kind shares the numbers, so they go back when it is put away. */
static int aim(int want) {
    static const uint32_t AT[2] = {0x20, 0x4C}; uint64_t info, spec, b[2], v; int bad = 0, g; if (player()) return -1;
    if (!want) return give_back(SW_AIM, 1);
    if ((g = gun(&info, &spec)) < 0) return -1;
    unseen(SW_AIM);
    if (g && !rd(info + 0x60, b, 16)) for (int i = 0; i < 2; i++) {
        if (!heap(b[i], 0x90) || rd(b[i], &v, 8) || v != g_base + VT_AIM) continue;
        for (int j = 0; j < 2; j++) { float f; if (rd(b[i] + AT[j], &f, 4) || !(f >= 0.f && f <= 90.f)) continue; const Keep k = {.sw = SW_AIM, .obj = b[i], .vt = VT_AIM, .at = b[i] + AT[j], .ours = 0}; bad |= hold(&k, bits(f)); }
    }
    return give_back(SW_AIM, 0) | bad;
}
/* Rapid fire: after a shot the game counts down to the next one, from 0.44 s with a pistol. Only for the gun in the hand. */
static int rapid(void) {
    uint64_t c; float v; const float none = 0.f; if (player() || !(c = component(g_p.ped, g_p.id, K_SHOT, VT_SHOT, SHOT_WAIT + 4)) || rd(c + SHOT_WAIT, &v, 4)) return -1;
    return v > 0.005f && v <= 20.f && wr(c + SHOT_WAIT, &none, 4) < 0 ? -1 : 0;
}

/* ---- no recoil. A gun's record names two recoil entries by number. All entries are in one list that nothing lasting points to, so it
 * is looked for once after each start of the game, from the gun's record outwards, a few megabytes at a time. An entry has patterns,
 * a pattern has steps, a step has ranges the kick is drawn from: these become zero. ---- */
#define BOXES 400
#define WIN (1ull << 20)
#define WINS 8192
static struct { uint64_t at; float was[8]; } g_box[BOXES]; static int g_nbox;
static struct { uint64_t list, mid; uint32_t n; int next, lost; } g_rl;
static struct { uint32_t h; uint64_t rec; } g_rc_of[64]; static int g_nrc;
static const char LOOKING[] = "Looking for the recoil data. This can take half a minute, once after each start of the game.";
static int list_ok(uint64_t a, int full) {
    uint64_t q[7], *p, v; static uint64_t m[4096]; if (!heap(a, 0x38) || rd(a, q, 0x38) || q[0] != g_base + VT_RLIST) return 0;
    const uint32_t n = (uint32_t)q[5]; uint32_t good = 0; if (n < 8 || n > 4096 || !heap(q[6], 8ull * n)) return 0;
    if (!full) return 1;
    if (rd(q[6], p = m, 8ull * n)) return 0;
    for (uint32_t i = 0; i < n; i++) good += heap(p[i], 0x30) && !rd(p[i], &v, 8) && v == g_base + VT_RREC;
    return good >= 8 && good >= n / 2;
}
static int list_find(uint64_t from) { /* 1 found, 0 still looking, -1 it is not there */
    static uint64_t b[WIN / 8]; unsigned t = plat_ms(); int seen = 0;
    if (g_rl.list && list_ok(g_rl.list, 0)) return 1;
    if (g_rl.list) { memset(&g_rl, 0, sizeof g_rl); g_nrc = 0; }
    if (g_rl.lost) return -1;
    if (!g_rl.mid) g_rl.mid = from & ~(WIN - 1);
    for (; g_rl.next < 2 * WINS && seen < 4 && plat_ms() - t < 60; g_rl.next++) {
        const int64_t k = g_rl.next & 1 ? (g_rl.next + 1) / 2 : -(g_rl.next / 2); const uint64_t lo = g_rl.mid + (uint64_t)(k * (int64_t)WIN), hi = lo + WIN;
        if (lo < 0x1000000000ull || hi > 0x1200000000ull) continue;
        for (unsigned i = 0; i < g_nr; i++) {
            const uint64_t s = g_r[i].s > lo ? g_r[i].s : lo, e = g_r[i].e < hi ? g_r[i].e : hi; if (s >= e || e - s < 0x40 || (s & 15) || !heap(s, e - s) || rd(s, b, e - s)) continue;
            seen++; for (uint64_t x = 0; x < (e - s) / 8; x += 2) if (b[x] == g_base + VT_RLIST && list_ok(s + x * 8, 1)) { g_rl.list = s + x * 8; if (!strcmp(g_note, LOOKING)) g_note[0] = 0; return 1; }
        }
    }
    if (g_rl.next < 2 * WINS) return 0;
    g_rl.lost = 1; return -1;
}
static uint64_t recoil_rec(uint32_t h) {
    uint64_t q[7], p; uint32_t x[4]; if (!h) return 0;
    for (int i = 0; i < g_nrc; i++) if (g_rc_of[i].h == h) { if (!g_rc_of[i].rec || (!rd(g_rc_of[i].rec, x, 16) && x[2] == h)) return g_rc_of[i].rec; g_nrc = 0; }
    if (rd(g_rl.list, q, 0x38)) return 0;
    uint64_t got = 0; const uint32_t n = (uint32_t)q[5];
    for (uint32_t i = 0; i < n && n <= 4096 && !got; i++) { uint64_t v; if (rd(q[6] + 8ull * i, &p, 8) || !heap(p, 0x30) || rd(p, x, 16)) continue; memcpy(&v, x, 8); if (v == g_base + VT_RREC && x[2] == h) got = p; }
    if (g_nrc == 64) g_nrc = 0;
    g_rc_of[g_nrc].h = h; g_rc_of[g_nrc++].rec = got; return got;
}
static int box_off(uint64_t b) {
    uint64_t v; float f[8]; const uint64_t zero = 0; int k, r = 0, some = 0; if (!heap(b, 0x30) || (b & 15) || rd(b, &v, 8) || v != g_base + VT_BOX || rd(b + 0x10, f, 32)) return 0;
    for (k = 0; k < 8; k++) { if (!(f[k] > -1000.f && f[k] < 1000.f)) return 0; some |= f[k] != 0.f; }
    if (!some) return 0;
    for (k = 0; k < g_nbox && g_box[k].at != b; k++) {}
    if (k == g_nbox) { if (g_nbox == BOXES) return -1; g_box[k].at = b; memcpy(g_box[k].was, f, 32); g_nbox++; }
    for (unsigned i = 0; i < 4; i++) if (f[2 * i] != 0.f || f[2 * i + 1] != 0.f) r |= wr(b + 0x10 + 8 * i, &zero, 8) < 0 ? -1 : 0;
    return r;
}
static int recoil_off(uint64_t rec) {
    uint64_t q[6], p[8], s[8], e[3], l[16], v; int r = 0; if (!rec || rd(rec, q, 0x30) || q[0] != g_base + VT_RREC) return 0;
    const uint32_t n = (uint32_t)q[5] & 0xFFFF; if (!n || n > 8 || !heap(q[4], 8 * n) || rd(q[4], p, 8 * n)) return 0;
    for (uint32_t i = 0; i < n; i++) {
        if (!heap(p[i], 0x40) || rd(p[i], s, 0x40) || !heap(s[1], 0x30) || rd(s[1], &v, 8) || v != g_base + VT_BOX) continue; /* s[1]: the limits of the whole kick */
        const uint32_t m = (uint32_t)s[7] & 0xFFFF; if (!m || m > 16 || !heap(s[6], 0x18 * m)) continue;
        for (uint32_t j = 0; j < m; j++) {
            if (rd(s[6] + 0x18ull * j, e, 0x18)) continue;
            const uint32_t c = (uint32_t)e[2] & 0xFFFF; if (!c || c > 16 || !heap(e[1], 8 * c) || rd(e[1], l, 8 * c)) continue;
            for (uint32_t x = 0; x < c; x++) r |= box_off(l[x]);
        }
    }
    return r;
}
static int recoil(int want) {
    static unsigned last; uint64_t info, spec, v; uint32_t h[2]; int g, r = 0; if (player()) return -1;
    if (!want) {
        for (int k = g_nbox - 1; k >= 0; k--) { /* only where it is still ours */
            float f[8]; int bad = 0, mine = heap(g_box[k].at, 0x30) && !rd(g_box[k].at, &v, 8) && v == g_base + VT_BOX && !rd(g_box[k].at + 0x10, f, 32);
            for (unsigned i = 0; mine && i < 4; i++) if (f[2 * i] == 0.f && f[2 * i + 1] == 0.f && (g_box[k].was[2 * i] != 0.f || g_box[k].was[2 * i + 1] != 0.f)) bad |= wr(g_box[k].at + 0x10 + 8 * i, &g_box[k].was[2 * i], 8) < 0;
            if (bad) r = -1; else g_box[k] = g_box[--g_nbox];
        }
        if (!strcmp(g_note, LOOKING)) g_note[0] = 0;
        return r;
    }
    const unsigned t = plat_ms(); if (g_rl.list && g_on[SW_RECOIL] && t - last < 200) return 0;
    last = t; if ((g = gun(&info, &spec)) < 0) return -1;
    if (!g) return 0;
    if (!(g = list_find(spec))) { if (!g_note[0]) note("%s", LOOKING); return 0; }
    if (g < 0) { memset(&g_rl, 0, sizeof g_rl); g_on[SW_RECOIL] = 0; note("The recoil data was not found, so \"No recoil\" was switched off. Switch it on again to look once more."); return -1; }
    return rd(spec + 0x98, h, 8) ? -1 : recoil_off(recoil_rec(h[0])) | (h[1] != h[0] ? recoil_off(recoil_rec(h[1])) : 0);
}

/* ---- moving cars ---- */
static float dot3(const float *a, const float *b) { return a[0] * b[0] + a[1] * b[1] + a[2] * b[2]; }
static int put3(uint64_t a, const float *v) { return wr(a, v, 8) | wr(a + 8, v + 2, 4); }
static int put_place(uint64_t at, const float *p) { return wr(at, p, 8) | wr(at + 8, p + 2, 8); }
static void square(float *p, const float *w) { /* metres on the map to a place */
    int16_t s[2]; for (int i = 0; i < 2; i++) { s[i] = (int16_t)__builtin_floorf(w[i] / 32.f + 0.5f); p[i] = w[i] - 32.f * (float)s[i]; }
    p[2] = w[2]; memcpy(p + 3, s, 4);
}
static int world(uint64_t at, float *w) {
    float p[4]; int16_t s[2]; if (rd(at, p, 16)) return -1;
    memcpy(s, p + 3, 4); w[0] = p[0] + 32.f * (float)s[0]; w[1] = p[1] + 32.f * (float)s[1]; w[2] = p[2];
    return w[0] > -20000.f && w[0] < 20000.f && w[1] > -20000.f && w[1] < 20000.f && w[2] > -2000.f && w[2] < 5000.f ? 0 : -1;
}
static uint64_t body(uint64_t car) { /* the moving part of a car; a parked one may have none */
    uint64_t c = vcomp(car, 0x32, VT_K32, 0xC8), b, q[3];
    return !c || rd(c + 0xC0, &b, 8) || !heap(b, 0x220) || (b & 15) || rd(b, q, 24) || q[0] != g_base + VT_BODY || q[2] != car ? 0 : b;
}
static uint64_t inst_ok(uint64_t e, uint64_t whose) { uint64_t q[10]; return !heap(e, 0x100) || (e & 15) || rd(e, q, sizeof q) || q[0] != g_base + VT_INST || q[9] != whose ? 0 : e; }
static uint64_t inst_car(uint64_t car) { uint64_t e; return rd(car + 0x38, &e, 8) ? 0 : inst_ok(e, car); }
static uint64_t inst_mine(uint64_t car) { /* of the car the player is in, else of the character */
    uint64_t c, e; if (car) return !(c = body(car)) || rd(c + 0x40, &e, 8) ? 0 : inst_ok(e, car);
    return !(c = component(g_p.ped, g_p.id, 0x38, VT_K38, 0x30)) || rd(c + 0x28, &e, 8) ? 0 : inst_ok(e, g_p.ped);
}
static uint64_t solver(uint64_t car, uint64_t b) { /* where the game keeps the speed it works with */
    uint64_t e, g, q[2]; float m, gm; if (rd(b + 0x88, &m, 4) || rd(b + 0x40, &e, 8) || !inst_ok(e, car)) return 0;
    if (rd(e + 0x20, &g, 8) || !heap(g, 0x260) || (g & 15) || rd(g, q, 16) || (q[0] != g_base + VT_SOLV && q[0] != g_base + VT_SOLV2) || q[1] != e || rd(g + 0x28, &gm, 4)) return 0;
    return m > 10.f && gm > m * 0.9f && gm < m * 1.1f ? g : 0;
}
static void stand(uint64_t car, uint64_t b) { /* no speed, no spin */
    const float z[3] = {0, 0, 0}; uint32_t o; const uint64_t g = solver(car, b); if (!g) return;
    if (!rd(g + 0x10, &o, 4) && o && o <= 1000) { o = 0; wr(g + 0x10, &o, 4); } /* how long it has been at rest */
    for (unsigned i = 0; i < 6; i++) { static const uint16_t AT[6] = {0xD0, 0x150, 0x170, 0xE0, 0x160, 0x180}; put3(g + AT[i], z); }
}
static unsigned g_dice; static unsigned roll(unsigned n) { g_dice ^= plat_ms() * 2654435761u + 0x9E3779B9u; g_dice ^= g_dice << 13; g_dice ^= g_dice >> 17; g_dice ^= g_dice << 5; return n ? (g_dice >> 4) % n : 0; }
#define PLACES 10
static const struct { const char *n; float w[3]; } PLACE[PLACES] = { /* each one is a spot where the game itself parks a car */
    {"Ocean Beach", {1819.2f, 919.1f, 3.3f}}, {"Waxman Island", {154.1f, 298.5f, 2.5f}}, {"Vice City Airport", {-2345.7f, -531.6f, 4.5f}}, {"Grassrivers Center", {-2693.5f, -4738.7f, 2.8f}},
    {"Mile Zero Air Station, Keys", {-7218.7f, -7007.3f, 3.5f}}, {"Abismo Key State Park", {-4817.8f, -7315.0f, 3.3f}}, {"H. J. Edwards Airport", {-5897.7f, -2457.9f, 3.0f}},
    {"Emerald Springs swamp", {-3950.3f, 1936.4f, 4.2f}}, {"Kelly County", {-5780.6f, 1204.3f, 41.6f}}, {"Starlet Motel, north-west", {-5167.1f, 2795.0f, 37.1f}}};
enum { MV_NONE, MV_CAR, MV_HOLD, MV_WATCH };
static struct { int what, tries, home, to, bare; uint64_t car, kind, mark; float w[3], f[2], c[3], from[3]; uint8_t was[0x40]; uint32_t model; unsigned t0, hold; } g_mv;
static float g_before[3]; static int g_hasbefore, g_lastplace = -1;
/* A car further off has no body yet: the game gives it one when the player gets close. Those are brought too, but only after the others until
 * it has been seen to work here, and no more once it failed three times. Kinds that came up lately wait, so that the same few do not return. */
#define BARE_MS 4000
#define HAD 24
static uint32_t g_had[HAD]; static unsigned g_nhad; static int g_bare; /* 1: cars without a body work, down to -3: they do not */
static unsigned ago(uint32_t h) { for (unsigned i = 0; i < HAD && i < g_nhad; i++) if (g_had[(g_nhad - 1 - i) % HAD] == h) return i + 1; return HAD + 1; }
static unsigned rank(uint32_t h, int bare) { const unsigned a = ago(h); return (a > HAD ? 200 : a) + (!bare || g_bare == 1 ? 100 : 0); }
int core_busy(void) { return g_mv.what != MV_NONE; }
static const char *car_name(uint32_t h) { for (unsigned i = 0; i < sizeof CARNAME / sizeof *CARNAME; i++) if (CARNAME[i].h == h) return CARNAME[i].n; return NULL; }
static int has_row(uint32_t car, uint32_t group, uint32_t kind) { /* group 0: what somebody at the wheel leaves, 1: a car that was driven before */
    uint8_t g[0x40]; uint64_t tab; uint32_t k, cap; uint16_t x;
    if (!group) return rd(g_base + VA_COUNT, &k, 4) || rd(g_base + VA_CAP, &cap, 4) || k != VA_KINDS || cap != VEHS || rd(g_base + VA_ROWS, &tab, 8) || rd(tab + ((uint64_t)car * k + kind) * 2, &x, 2) ? 1 : x != 0xFFFF;
    if (rd(g_base + GROUP_PED - 0x238, g, sizeof g)) return 1;
    memcpy(&k, g, 4); memcpy(&tab, g + 0x0C, 8); return k != V_KINDS || rd(tab + ((uint64_t)car * k + kind) * 2, &x, 2) ? 1 : x != 0xFFFF;
}
static int bare_ok(uint32_t k, const uint8_t *o) { /* parked, there to be seen, without a body, and nobody has anything to do with it */
    uint64_t q; memcpy(&q, o, 8); if (q != g_base + VT_CAR) return 0;
    memcpy(&q, o + 0x38, 8); return !q && has_row(k, 0, 0x16) && has_row(k, 0, 0x17) && !has_row(k, 0, 0x11) && !has_row(k, 0, 0x08) && !has_row(k, 0, 0x2D) && !has_row(k, 1, 0x08) && !has_row(k, 1, 0x0F) && !has_row(k, 1, 0x1D);
}
static int bare_step(const float *r, const float *f, const float *up, const float *p) { /* only where the car is drawn; -1 it is another car by now */
    uint64_t q[32]; if (rd(g_mv.car, q, sizeof q) || q[0] != g_base + VT_CAR || q[4] != g_mv.kind || q[31] != g_mv.mark) return -1;
    if (q[7] || !memcmp(&q[14], p, 16)) return 0;
    return (put3(g_mv.car + 0x40, r) | put3(g_mv.car + 0x50, f) | put3(g_mv.car + 0x60, up) | put_place(g_mv.car + 0x70, p)) < 0 ? -1 : 0;
}
static int car_step(void) { /* holds the car at its place, level; -1 it is gone */
    uint64_t i, b; float p[4]; const float up[3] = {0, 0, 1}, r[3] = {g_mv.f[1], -g_mv.f[0], 0}, f[3] = {g_mv.f[0], g_mv.f[1], 0};
    square(p, g_mv.w); if (g_mv.bare) return bare_step(r, f, up, p);
    if (!(i = inst_car(g_mv.car))) return -1;
    if ((b = body(g_mv.car))) stand(g_mv.car, b);
    else { put3(g_mv.car + 0x40, r); put3(g_mv.car + 0x50, f); put3(g_mv.car + 0x60, up); put_place(g_mv.car + 0x70, p); put3(i + 0x90, g_mv.c); }
    put3(i + 0x50, r); put3(i + 0x60, f); put3(i + 0x70, up); put_place(i + 0x80, p); return 0;
}
static void middle(uint64_t i) { /* its middle is a little above its place */
    float z[3], m[3]; memcpy(g_mv.c, g_mv.w, 12); if (!world(i + 0x80, z) && !rd(i + 0x90, m, 12) && m[2] - z[2] > -3.f && m[2] - z[2] < 3.f) g_mv.c[2] += m[2] - z[2];
}
static void bare_wait(unsigned by, unsigned t) { /* has the game given it a body? */
    const uint64_t i = inst_car(g_mv.car);
    if (i) { g_mv.bare = 0; g_bare = 1; g_mv.t0 = t; middle(i); note("In front of you: %s.", car_name(g_mv.model)); return; }
    const int same = !car_step(); if (same && by <= BARE_MS) return;
    if (same) { /* no: back to where it was */
        for (unsigned k = 0; k < 4; k++) { float q[4]; memcpy(q, g_mv.was + 16 * k, 16); if (k == 3) put_place(g_mv.car + 0x70, q); else put3(g_mv.car + 0x40 + 16 * k, q); }
        if (g_bare < 1) g_bare--;
    }
    g_mv.what = MV_NONE; note("The %s did not load. Press Random car again.", car_name(g_mv.model));
}
int core_spawn(void) {
    static uint8_t v[VEHS * 0x100]; static uint16_t ok[VEHS]; static uint32_t kind[VEHS]; static uint8_t far[VEHS]; uint64_t at, i, m, b; float w[3], f[3], s[3]; uint8_t me[16]; uint32_t id, h; unsigned n = 0, top = 0, x = 0;
    if (g_mv.what) { note("One moment, the last move is not finished yet."); return -1; }
    g_note[0] = 0; if (player()) return -1;
    const uint64_t mine = my_car(); if ((!(i = inst_mine(mine)) && (!mine || !(i = inst_car(mine)))) || world(i + 0x80, w) || rd(i + 0x60, f, 12) || rd(g_p.ped + 0x70, me, 16)) return -1;
    const float len = __builtin_sqrtf(f[0] * f[0] + f[1] * f[1]); if (!(len > 0.1f && len < 1.1f)) return -1;
    if (mine && ((b = body(mine))) && !rd(b + 0x180, s, 12) && dot3(s, s) > 4.f) { note("Stop your car first, then try again."); return -1; }
    if (!(at = car_pool()) || rd(at, v, sizeof v)) return -1;
    for (uint32_t k = 0; k < VEHS; k++) {
        const uint8_t *o = v + k * 0x100; const uint64_t c = at + k * 0x100ull; memcpy(&id, o + 0x9C, 4); memcpy(&m, o + 0x20, 8);
        if ((id & 0x3E0000) != 0x40000 || (id & 0x1FFFF) != k || c == mine) continue;
        const float d = place2(o + 0x70, me); if (!(d > 8.f * 8.f && d < 500.f * 500.f) || !heap(m, 0x70) || rd(m + 0x68, &h, 4) || !car_name(h)) continue;
        if (g_bare > -3 && d > 20.f * 20.f && bare_ok(k, o)) far[n] = 1;
        else {
            if (has_row(k, 0, 0x11) || has_row(k, 1, 0x1D) || !inst_car(c)) continue; /* somebody's at the wheel, or it is the player's own */
            if ((b = body(c)) && (rd(b + 0x180, s, 12) || !(dot3(s, s) < 0.25f))) continue;
            far[n] = 0;
        }
        kind[n] = h; ok[n++] = (uint16_t)k;
    }
    if (!n) { note("No free parked car within 500 meters. Try it where cars are parked."); return -1; }
    for (unsigned k = 0; k < n; k++) if (rank(kind[k], far[k]) > top) top = rank(kind[k], far[k]);
    for (unsigned k = 0; k < n; k++) if (rank(kind[k], far[k]) == top) { kind[x] = kind[k]; far[x] = far[k]; ok[x++] = ok[k]; }
    unsigned kinds = 0, pick = 0; for (unsigned k = 0; k < x; k++) { unsigned j = 0; while (kind[j] != kind[k]) j++; if (j == k && !roll(++kinds)) pick = k; } /* each kind has the same chance, however many there are of it */
    h = kind[pick]; for (unsigned k = 0, same = 0; k < x; k++) if (kind[k] == h && !roll(++same)) pick = k;
    const uint64_t c = at + ok[pick] * 0x100ull; if (!far[pick] && !(i = inst_car(c))) return -1;
    memset(&g_mv, 0, sizeof g_mv); g_mv.f[0] = f[0] / len; g_mv.f[1] = f[1] / len; const float ahead = mine ? 9.f : 6.5f;
    g_mv.w[0] = w[0] + g_mv.f[0] * ahead; g_mv.w[1] = w[1] + g_mv.f[1] * ahead; g_mv.w[2] = w[2] + 0.7f;
    { const uint8_t *o = v + ok[pick] * 0x100; memcpy(&g_mv.kind, o + 0x20, 8); memcpy(&g_mv.mark, o + 0xF8, 8); memcpy(g_mv.was, o + 0x40, 0x40); g_mv.bare = far[pick]; g_mv.model = h; } if (!g_mv.bare) middle(i);
    g_mv.car = c; g_mv.t0 = plat_ms(); const unsigned before = g_refused; if (car_step() || g_refused != before) return -1;
    g_mv.what = MV_CAR; g_had[g_nhad++ % HAD] = h; note(g_mv.bare ? "Bringing you a %s." : "In front of you: %s.", car_name(h)); return 0;
}
/* The car is held just above the target without speed while the game loads the ground there, then let go and watched. If it sinks it is
 * held longer, three times at most, then taken back to where it started. */
static int hold_step(void) {
    uint64_t b, i; float w[3], p[4]; if (!(b = body(g_mv.car)) || !(i = inst_mine(g_mv.car))) return -1;
    memcpy(w, g_mv.w, 12); w[2] += 0.7f; square(p, w); stand(g_mv.car, b); return put_place(i + 0x80, p) < 0 ? -1 : 0;
}
int core_go(int n) { /* 0 to 9 a place, 10 any of them, 11 back to where the last trip started */
    uint64_t i; float w[3]; if (n < 0 || n > PLACES + 1) return -1;
    if (g_mv.what) { note("One moment, the last move is not finished yet."); return -1; }
    g_note[0] = 0; if (player()) return -1;
    const uint64_t car = my_car(); if (!car) { note("Get in a car first. The trainer can only move you in a car."); return -1; }
    if (n == PLACES + 1 && !g_hasbefore) { note("There is no earlier place to go back to yet."); return -1; }
    if (!(i = inst_mine(car))) { note("The game holds your car still right now (a menu, a garage or a scene). Drive a little, then press Go again."); return -1; }
    if (world(i + 0x80, w)) return -1;
    if (n == PLACES) do n = (int)roll(PLACES); while (n == g_lastplace);
    memset(&g_mv, 0, sizeof g_mv); g_mv.to = n; g_mv.car = car; memcpy(g_mv.from, w, 12); memcpy(g_mv.w, n < PLACES ? PLACE[n].w : g_before, 12);
    const float x = g_mv.w[0] - w[0], y = g_mv.w[1] - w[1], d = x * x + y * y; g_mv.hold = d > 1.5e6f ? 7000 : d > 2.5e5f ? 4000 : 2500; g_mv.t0 = plat_ms();
    if (hold_step()) return -1;
    memcpy(g_before, w, 12); g_hasbefore = 1; g_lastplace = n < PLACES ? n : -1; g_mv.what = MV_HOLD; note("On the way to: %s. Hold on for a few seconds.", n < PLACES ? PLACE[n].n : "where you were"); return 0;
}
static void move_step(void) {
    const unsigned t = plat_ms(), by = t - g_mv.t0; uint64_t i; float w[3]; if (!g_mv.what || player()) { if (by > 15000) g_mv.what = MV_NONE; return; }
    if (g_mv.what == MV_CAR && g_mv.bare) { bare_wait(by, t); return; }
    if (g_mv.what == MV_CAR) { if (by > 1200 || car_step()) { g_mv.what = MV_NONE; unlock(); } return; }
    if (my_car() != g_mv.car) { if (by > 15000) g_mv.what = MV_NONE; return; }
    if (g_mv.what == MV_HOLD) { if (by > g_mv.hold) { g_mv.what = MV_WATCH; g_mv.t0 = t; } else hold_step(); return; }
    if ((i = inst_mine(g_mv.car)) && !world(i + 0x80, w) && w[2] < g_mv.w[2] - 8.f) {
        if (g_mv.home) { g_mv.what = MV_NONE; return; }
        if (++g_mv.tries > 3) { memcpy(g_mv.w, g_mv.from, 12); g_mv.home = 1; note("The ground there did not load, so you are going back to where you were."); }
        g_mv.what = MV_HOLD; g_mv.t0 = t; g_mv.hold = 4000; return;
    }
    if (by > 5000) { g_mv.what = MV_NONE; if (!g_mv.home) note("You are at: %s.", g_mv.to < PLACES ? PLACE[g_mv.to].n : "where you were"); }
}
static void more_forget(void) {
    memset(g_keep, 0, sizeof g_keep); memset(g_ign, 0, sizeof g_ign); memset(g_jump, 0, sizeof g_jump); g_nbox = g_nrc = 0; memset(&g_rl, 0, sizeof g_rl); memset(&g_mv, 0, sizeof g_mv); g_hasbefore = 0; memset(g_had, 0, sizeof g_had); g_nhad = 0; g_bare = 0;
}
