/* SPDX-License-Identifier: GPL-3.0-only -- part of core.c: stamina, focus, cars, money, time, relationship.
 * Ported from dikeckaan/gta6-trainer (GPL-3.0). Car layouts: letilav0/VISE (MIT); clock, cash and relationship: ACDevkit/Kerosene
 * and oakboat/gta6master (MIT). */
#define K_STAMINA 0x44u
#define VT_STAMINA 0xA0AA4E0ull
#define K_FOCUS 0x41u
#define VT_FOCUS 0xA0AA3B0ull
#define VT_FOC0 0xA2C4CA0ull
#define VT_FOC1 0xA2C5420ull
#define FOC_BIT 0x20
#define CAR_PTR 0xDC08030ull
#define CAR_POOLS 0xE68C4F8ull
#define CAR_VT 0x9F3B780ull
#define CAR_ROW 0x8B0u
#define CAR_DMG 0x68u
#define V_KINDS 63u
#define VEHS 700u
#define VA_COUNT 0xDBF7FB0ull
#define VA_CAP 0xDBF7FC0ull
#define VA_ROWS 0xDBF7FD0ull
#define VA_POOLS 0xDBF7FE0ull
#define VA_KINDS 51u
#define VT_K32 0xA1DF660ull
#define VT_SHELL 0xA2E6738ull
#define BODY_DENTS 0x274u /* how deep dents get, f32 */
#define VT_ENGINE 0xA1DED60ull
#define VT_LOCK 0x9F409A0ull
#define K_LOCK 7u
#define LOCK_AT 0xF4Cu
#define LOCK_FAR 15.f
#define VT_ITEM 0xA2EF990ull
#define WAL_MAX 20000
#define IT_BAG 0xC83AE766u
#define IT_BOX 0x58DD14DAu
#define VA_CLOCK 0xDC08A20ull
#define VA_MSMIN 0xAF0C4C0ull
#define STOPPED 2000000000u
#define RL_POINTS 0x17Cu
#define RL_HIGH 0x188u
#define RL_LOCK 0x190u
#define RL_GRADE 0x194u

/* ---- stamina and the focus meter: filled up, nothing to put back ---- */
static int stamina(void) {
    Attr a; if (player()) return -1;
    const uint64_t c = component(g_p.ped, g_p.id, K_STAMINA, VT_STAMINA, 0x70);
    return !c || attr_read(c + 0x18, &a) || !(a.max > 0.f) || attr_fill(&a, 1) ? -1 : 0;
}
static int focus(void) {
    Attr a; uint64_t f[2], v, w; if (player()) return -1;
    const uint64_t c = component(g_p.ped, g_p.id, K_FOCUS, VT_FOCUS, 0x80);
    if (!c || rd(c + 0x70, f, 16) || !heap(f[0], 0xC0) || !heap(f[1], 0xC0) || rd(f[0], &v, 8) || v != g_base + VT_FOC0 || rd(f[1], &w, 8) || w != g_base + VT_FOC1) return -1;
    if (bit(f[0] + 0xBC, FOC_BIT, 0) < 0 || bit(f[1] + 0xBC, FOC_BIT, 0) < 0) return -1; /* with this bit it would not start */
    return attr_read(f[0] + 8, &a) || !(a.max > 0.f) || attr_fill(&a, 1) ? -1 : 0;
}

/* ---- cars ---- */
static float place2(const uint8_t *a, const uint8_t *b) { /* a place is x, y inside a 32 m square, z, and the square's two numbers */
    float p[4], q[4], d[3]; int16_t s[2], t[2]; memcpy(p, a, 16); memcpy(q, b, 16); memcpy(s, p + 3, 4); memcpy(t, q + 3, 4);
    d[0] = (float)(s[0] - t[0]) * 32.f + p[0] - q[0]; d[1] = (float)(s[1] - t[1]) * 32.f + p[1] - q[1]; d[2] = p[2] - q[2];
    return d[0] * d[0] + d[1] * d[1] + d[2] * d[2];
}
static int veh_index(uint64_t v, uint32_t *n) {
    uint32_t id; if (!heap(v, 0x100) || rd(v + 0x9C, &id, 4) || (id & 0x3E0000) != 0x40000 || (id & 0x1FFFF) >= VEHS) return -1;
    *n = id & 0x1FFFF; return 0;
}
/* how far a car is from the place me, squared; -1 when there is no car at that address */
static float car_dist2(uint64_t car, const uint8_t *me) {
    uint8_t b[0x30]; uint32_t id; if (!heap(car, 0x100) || rd(car + 0x70, b, sizeof b)) return -1.f;
    memcpy(&id, b + 0x2C, 4); if ((id & 0x3E0000) != 0x40000 || (id & 0x1FFFF) >= VEHS) return -1.f;
    const float x = place2(b, me); return x >= 0.f ? x : -1.f;
}
static uint64_t my_car(void) { uint64_t c; uint32_t n; return rd(g_base + CAR_PTR, &c, 8) || !c || veh_index(c, &n) ? 0 : c; }
static uint64_t vcomp(uint64_t car, uint32_t kind, uint64_t vt, uint32_t min) {
    uint32_t n, k, cap; uint64_t rows, pools, h[2], q[2]; uint16_t x;
    if (veh_index(car, &n) || rd(g_base + VA_COUNT, &k, 4) || rd(g_base + VA_CAP, &cap, 4) || k != VA_KINDS || cap != VEHS) return 0;
    if (rd(g_base + VA_ROWS, &rows, 8) || rd(g_base + VA_POOLS, &pools, 8) || rd(rows + ((uint64_t)n * k + kind) * 2, &x, 2) || x == 0xFFFF || rd(pools + 16 * kind, h, 16)) return 0;
    const uint64_t c = h[0] + (uint64_t)x * (uint32_t)h[1];
    return (uint32_t)h[1] < min || (uint32_t)h[1] > 0x20000 || !heap(c, min) || rd(c, q, 16) || q[0] != g_base + vt || (q[1] & ~15ull) != car ? 0 : c;
}
/* No damage: the same mark as for people. Parked cars within 25 m get it before the player gets in. A car taken out of traffic has no
 * record for it; then the empty record of a parked car far away is handed over, table entry and owner together, or not at all. */
#define GUARD 48
static struct { uint64_t rec, own; } g_guard[GUARD]; static int g_carsafe;
static uint64_t g_tried; static unsigned g_tries; /* the car a record was handed over for, and how often that was tried */
static int rec_ok(uint64_t rec, uint64_t own) { uint64_t q[2]; return !rd(rec, q, 16) && q[0] == g_base + VT_DFLAG && (q[1] & ~15ull) == own; }
static int room(void) { for (int k = 0; k < GUARD; k++) if (!g_guard[k].rec) return k; return -1; } /* what cannot be noted is not marked either */
static int lend(uint64_t car, uint64_t donor, uint64_t rec, uint32_t slot, const uint8_t *g) {
    uint32_t kinds, ci, di, v; const uint32_t on = DFLAG_BIT; uint64_t tab, q[2]; uint16_t a, d; const uint16_t none = 0xFFFF, s16 = (uint16_t)slot;
    memcpy(&kinds, g, 4); memcpy(&tab, g + 0x0C, 8);
    if (kinds != V_KINDS || g[0x3B] >= V_KINDS || slot >= 0xFFFF || car == donor || veh_index(car, &ci) || veh_index(donor, &di) || car - ci * 0x100ull != donor - di * 0x100ull) return -1;
    const uint64_t ta = tab + ((uint64_t)ci * kinds + g[0x3B]) * 2, td = tab + ((uint64_t)di * kinds + g[0x3B]) * 2;
    if (!heap(ta, 2) || !heap(td, 2) || rd(ta, &a, 2) || rd(td, &d, 2) || a != none || d != s16) return -1;
    if (rd(rec, q, 16) || q[0] != g_base + VT_DFLAG || q[1] != donor || rd(rec + 0x10, &v, 4) || (v & ~4u)) return -1;
    if (wr(td, &none, 2)) { wr(td, &s16, 2); return -1; }
    if (wr(rec + 8, &car, 8)) { wr(rec + 8, &donor, 8); wr(td, &s16, 2); return -1; }
    if (wr(rec + 0x10, &on, 4) || wr(ta, &s16, 2)) { wr(ta, &none, 2); wr(rec + 0x10, &v, 4); wr(rec + 8, &donor, 8); wr(td, &s16, 2); return -1; }
    return 0;
}
static uint64_t g_row; /* the damage record of the car being driven */
static void dents(uint64_t car) { /* the damage shown for the car, back to none */
    static uint64_t was; static unsigned last; uint64_t pools, h[2], q[2]; float d[3]; const float z = 0.f; const unsigned t = plat_ms();
    if (car != was) { was = car; g_row = 0; last = 0; }
    if (g_row && (rd(g_row, q, 16) || q[0] != g_base + CAR_VT || q[1] != car)) g_row = 0;
    if (!g_row) { /* the record comes with the first hit */
        if (last && t - last < 1000) return;
        last = t ? t : 1; if (rd(g_base + CAR_POOLS, &pools, 8) || rd(pools + 16 * 24, h, 16) || (uint32_t)h[1] != CAR_ROW) return;
        for (unsigned i = 0; i < 600 && !g_row; i++) { const uint64_t a = h[0] + (uint64_t)i * CAR_ROW; if (!heap(a, CAR_ROW) || rd(a, q, 16)) break; if (q[0] == g_base + CAR_VT && q[1] == car) g_row = a; }
        if (!g_row) return;
    }
    if (rd(g_row + CAR_DMG, d, 12)) return;
    for (unsigned i = 0; i < 3; i += 2) if (d[i] > 0.f && d[i] < 1.f) wr(g_row + CAR_DMG + 4 * i, &z, 4); /* the middle one is the game's own count of burst tyres */
}
/* The mark stops a car from being destroyed, not from being bent. These are the game's own settings for that, for the car being driven:
 * dents a thousandth as deep, tyres that do not burst, wheels that do not break off or bend, lights that do not break, a strong body. */
static struct { uint64_t car, row; uint32_t deep; uint8_t body, tyre, wheel, soft, hard; } g_skin;
#define SOFT 0x0A /* damage record +0x10: can be bent, wheels can be bent */
#define HARD 0x30 /* damage record +0x12: strong, lights */
static int skin_row(uint64_t row, uint64_t car) { uint64_t q[2]; return row && !rd(row, q, 16) && q[0] == g_base + CAR_VT && (q[1] & ~15ull) == car; }
static int skin_off(void) {
    const uint64_t car = g_skin.car, c = vcomp(car, 1, VT_SHELL, 0x278), w = vcomp(car, 0x32, VT_K32, 0x14); const float ours = .001f; uint32_t v; int bad = 0;
    if (c && g_skin.body) { if (!rd(c + BODY_DENTS, &v, 4) && v == bits(ours)) bad |= wr(c + BODY_DENTS, &g_skin.deep, 4) < 0; }
    if (w) { bad |= bit(w + 0x10, g_skin.tyre, 0) < 0; bad |= bit(w + 0x11, g_skin.wheel, 0) < 0; }
    if (skin_row(g_skin.row, car)) { bad |= bit(g_skin.row + 0x10, g_skin.soft, 1) < 0; bad |= bit(g_skin.row + 0x12, g_skin.hard, 0) < 0; }
    if (!bad) memset(&g_skin, 0, sizeof g_skin);
    return bad ? -1 : 0;
}
static void skin(uint64_t car, const uint8_t *me) {
    const float ours = .001f; float deep; uint8_t b[2];
    if (g_skin.car && (car ? car != g_skin.car : !(car_dist2(g_skin.car, me) >= 0.f && car_dist2(g_skin.car, me) < 80.f * 80.f)) && skin_off()) return;
    if (!car) return;
    const uint64_t c = vcomp(car, 1, VT_SHELL, 0x278), w = vcomp(car, 0x32, VT_K32, 0x14); const int first = !g_skin.car; g_skin.car = car;
    if (w && !rd(w + 0x10, b, 2)) { if (first) { g_skin.tyre = 0x20 & ~b[0]; g_skin.wheel = 0x04 & ~b[1]; } bit(w + 0x10, 0x20, 1); bit(w + 0x11, 0x04, 1); }
    if (c && !rd(c + BODY_DENTS, &deep, 4) && deep >= 0.f && deep <= 100.f) {
        if (!g_skin.body) { g_skin.body = 1; g_skin.deep = bits(deep); }
        if (deep != ours) wr(c + BODY_DENTS, &ours, 4);
    }
    if (skin_row(g_row, car)) {
        if (g_skin.row != g_row) { if (rd(g_row + 0x10, b, 1) || rd(g_row + 0x12, b + 1, 1)) return; g_skin.row = g_row; g_skin.soft = SOFT & b[0]; g_skin.hard = HARD & ~b[1]; }
        bit(g_row + 0x10, SOFT, 0); bit(g_row + 0x12, HARD, 1);
    }
}
static int carsafe(int want) {
    static uint8_t buf[0x28 * 100]; uint8_t g[0x40], me[16]; uint64_t pools, h[2], drec = 0, down = 0; uint32_t dslot = 0, kinds; float best = 60.f * 60.f;
    int free_; const unsigned before = g_refused; g_carsafe = 0; if (player() || rd(g_p.ped + 0x70, me, 16)) return -1;
    const uint64_t car = my_car();
    for (int k = 0; k < GUARD; k++) if (g_guard[k].rec) {
        if (!rec_ok(g_guard[k].rec, g_guard[k].own)) { g_guard[k].rec = 0; continue; }
        const float x = g_guard[k].own == car ? 0.f : car_dist2(g_guard[k].own, me);
        if (!want || x > 80.f * 80.f) { if (bit(g_guard[k].rec + 0x10, DFLAG_BIT, 0) >= 0) g_guard[k].rec = 0; }
    }
    if (!want) { if (g_skin.car) skin_off(); return g_refused != before ? -1 : 0; }
    if (rd(g_base + GROUP_PED - 0x238, g, sizeof g)) return -1;
    memcpy(&kinds, g, 4); memcpy(&pools, g + 0x1C, 8);
    if (kinds != V_KINDS || g[0x3B] >= V_KINDS || rd(pools + 16ull * g[0x3B], h, 16) || (uint32_t)h[1] != 0x28) return -1;
    for (unsigned i = 0; i < 12; i++) {
        const uint64_t at = h[0] + (uint64_t)i * sizeof buf; if (!heap(at, sizeof buf) || rd(at, buf, sizeof buf)) break;
        for (unsigned j = 0; j < 100; j++) {
            uint64_t q[2]; uint32_t all; memcpy(q, buf + j * 0x28u, 16); memcpy(&all, buf + j * 0x28u + 0x10, 4);
            if (q[0] != g_base + VT_DFLAG) { if (q[0]) goto scanned; continue; }
            const uint64_t own = q[1] & ~15ull, rec = at + j * 0x28u; if (!own) continue;
            if (all & DFLAG_BIT) { if (own == car) g_carsafe = 1; continue; }
            const float x = car_dist2(own, me); if (x < 0.f) continue;
            if (!(all & ~4u) && own != car && q[1] == own && x > best && x < 1e11f) { best = x; drec = rec; down = own; dslot = i * 100 + j; }
            if ((own == car || x <= 25.f * 25.f) && (free_ = room()) >= 0 && rec_ok(rec, own) && bit(rec + 0x10, DFLAG_BIT, 1) >= 0) { g_guard[free_].rec = rec; g_guard[free_].own = own; if (own == car) g_carsafe = 1; }
        }
    }
scanned:
    if (car != g_tried) { g_tried = car; g_tries = 0; }
    if (!g_carsafe && car && drec && g_tries < 4 && (free_ = room()) >= 0) {
        const float x = car_dist2(car, me); /* the player is really in it */
        if (x >= 0.f && x < 12.f * 12.f) { g_tries++; if (!lend(car, down, drec, dslot, g)) { g_guard[free_].rec = drec; g_guard[free_].own = car; g_carsafe = 1; } }
    }
    if (car) dents(car);
    skin(car, me);
    return g_refused != before ? -1 : 0;
}
static float g_tank = -1.f, g_nitro = -1.f; /* 0 to 1, -1 none */
static int fuel(int fill) {
    uint64_t car, c, at; uint32_t n; float v[2], all = 0.f, in = 0.f; int r = 0; g_tank = -1.f; if (player()) return -1;
    if (!(car = my_car()) || !(c = vcomp(car, 0x12, VT_ENGINE, 0xE4)) || rd(c + 0xC4, &n, 4) || rd(c + 0xC8, &at, 8) || !n || n > 4 || at != c + 0xD0 || !heap(at, 0x14 * n)) return 0; /* not in a car, or one without a tank */
    for (uint32_t i = 0; i < n; i++) {
        if (rd(at + 0x14 * i, v, 8) || !(v[0] > 0.f && v[0] <= 5000.f) || !(v[1] >= 0.f && v[1] <= v[0] * 1.01f)) return 0;
        if (fill && v[1] < v[0] * 0.995f) { const int x = wr(at + 0x14 * i + 4, &v[0], 4); if (x < 0) r = -1; else v[1] = v[0]; }
        all += v[0]; in += v[1];
    }
    g_tank = in / all; return r;
}
/* Nitro, only where the car has it: while it burns nine tenths of every fall are put back, and it fills four times as fast */
static uint64_t nitro_at(uint64_t *car, float *v, int *burns) {
    uint64_t c; uint32_t q[4]; *v = -1.f; *burns = 0; if (!(*car = my_car()) || !(c = vcomp(*car, 0x12, VT_ENGINE, 0xB0)) || rd(c + 0xA0, q, 16) || !(fl(q[2]) > 0.f)) return 0;
    const float f = fl(q[1]); if (!(f >= 0.f && f <= 1.f)) return 0;
    *v = f; *burns = (q[3] & 0xFF) == 1; return c + 0xA4;
}
static int nitro(int help) {
    static uint64_t was; static float old = -1.f; uint64_t car, a; float v, n; int burns; if (player()) return -1;
    if (!(a = nitro_at(&car, &v, &burns))) { old = g_nitro = -1.f; return 0; }
    if (help && car == was && old >= 0.f) {
        n = v;
        if (burns && v > 0.f && old > v && old - v < 0.25f) n = v + (old - v) * 0.9f;
        else if (!burns && v > old && v < 1.f && v - old < 0.1f) n = v + (v - old) * 3.f;
        if (n > 1.f) n = 1.f;
        if (n != v) { const int x = wr(a, &n, 4); if (x < 0) return -1; v = x ? -1.f : n; }
    }
    was = car; old = v; if (v >= 0.f) g_nitro = v;
    return 0;
}
static uint64_t car_pool(void) { /* the cars lie one after the other: number 0, worked out from any car there is */
    static uint64_t at; static int pid; uint64_t rows, pools, h[2], q[2]; uint16_t x; uint32_t n; if (at && pid == g_pid) return at;
    at = 0; if (rd(g_base + VA_ROWS, &rows, 8) || rd(g_base + VA_POOLS, &pools, 8) || rd(pools + 16 * 0x32, h, 16)) return 0;
    for (uint32_t i = 0; i < VEHS && !at; i++) {
        if (rd(rows + ((uint64_t)i * VA_KINDS + 0x32) * 2, &x, 2) || x == 0xFFFF || rd(h[0] + (uint64_t)x * (uint32_t)h[1], q, 16) || q[0] != g_base + VT_K32 || veh_index(q[1] & ~15ull, &n) || n != i) continue;
        at = (q[1] & ~15ull) - i * 0x100ull;
    }
    if (at && !heap(at, VEHS * 0x100)) at = 0;
    pid = g_pid; return at;
}
static uint64_t lock_rec(uint64_t car, uint32_t n) {
    uint8_t g[0x40]; uint64_t tab, pools, h[2], q[2]; uint32_t k; uint16_t x; if (rd(g_base + GROUP_PED - 0x238, g, sizeof g)) return 0;
    memcpy(&k, g, 4); memcpy(&tab, g + 0x0C, 8); memcpy(&pools, g + 0x1C, 8);
    if (k != V_KINDS || rd(tab + ((uint64_t)n * k + K_LOCK) * 2, &x, 2) || x == 0xFFFF || rd(pools + 16 * K_LOCK, h, 16) || (uint32_t)h[1] < LOCK_AT + 4 || (uint32_t)h[1] > 0x20000) return 0;
    const uint64_t c = h[0] + (uint64_t)x * (uint32_t)h[1]; return !heap(c, LOCK_AT + 4) || rd(c, q, 16) || q[0] != g_base + VT_LOCK || (q[1] & ~15ull) != car ? 0 : c;
}
static int unlock(void) { /* parked cars within 15 m: the doors, and the engine that will not start without its key */
    static uint8_t v[VEHS * 0x100]; uint8_t me[16], f; const uint32_t open = 1; uint32_t id, lock; int bad = 0; uint64_t at, r, e;
    if (player() || !(at = car_pool()) || rd(at, v, sizeof v) || rd(g_p.ped + 0x70, me, 16)) return -1;
    const uint64_t car = my_car();
    for (uint32_t i = 0; i < VEHS; i++) {
        const uint64_t o = at + i * 0x100ull; memcpy(&id, v + i * 0x100 + 0x9C, 4);
        if ((id & 0x3E0000) != 0x40000 || (id & 0x1FFFF) != i || o == car || !(place2(v + i * 0x100 + 0x70, me) < LOCK_FAR * LOCK_FAR)) continue;
        if (!(r = lock_rec(o, i)) || rd(r + LOCK_AT, &lock, 4) || lock > 20) continue;
        if (lock > 1 && wr(r + LOCK_AT, &open, 4) < 0) { bad = 1; continue; }
        if ((e = vcomp(o, 0x12, VT_ENGINE, 0x14)) && !rd(e + 0x11, &f, 1) && (f & 0x30) && bit(e + 0x11, 0x30, 0) < 0) bad = 1;
    }
    return bad ? -1 : 0;
}

/* ---- cash in the pocket: an inventory item, character > bag > box > money ---- */
static int item(uint64_t a, uint64_t *q) { return !heap(a, 0x48) || rd(a, q, 0x48) || q[4] != 1ull << 63 ? -1 : 0; }
static uint64_t item_in(const uint64_t *q, uint32_t kind) {
    uint64_t c[64], x[9]; const uint32_t n = (uint32_t)q[2] & 0xFFFF; if (!n || n > 64 || !heap(q[1], 8ull * n) || rd(q[1], c, 8ull * n)) return 0;
    for (uint32_t i = 0; i < n; i++) if (!item(c[i], x) && (!kind || (uint32_t)x[8] == kind)) return c[i];
    return 0;
}
/* where the amount is, 0 not found; *empty: there is a pocket with nothing in it */
static uint64_t cash_at(int64_t *n, int *empty) {
    uint64_t c, inv, v, s[16], q[9], b, x; uint32_t key; *empty = 0;
    if (!(c = component(g_p.ped, g_p.id, K_INV, VT_INVC, 0x20)) || rd(c + 0x18, &inv, 8) || !heap(inv, 0x450) || rd(inv, &v, 8) || v != g_base + VT_INV || rd(inv + 0xC, &key, 4) || !key || rd(inv + 0x80, s, sizeof s)) return 0;
    for (int i = 0; i < 16; i++) {
        uint64_t a = s[i]; if (!heap(a, 0x48)) continue;
        for (int k = 0; k < 6 && !item(a, q); k++, a = q[6]) if ((uint32_t)q[8] == key) {
            if (!(b = item_in(q, IT_BAG)) || item(b, q) || !(b = item_in(q, IT_BOX)) || item(b, q)) return 0;
            if (!((uint32_t)q[2] & 0xFFFF)) { *empty = 1; return 0; }
            if (!(x = item_in(q, 0)) || item(x, q) || q[0] != g_base + VT_ITEM || q[6] != b || q[3] > 2000000000ull) return 0;
            *n = (int64_t)q[3]; return x + 0x18;
        }
    }
    return 0;
}
int core_cash(void) {
    int64_t n; const int64_t to = WAL_MAX; int empty; uint64_t a; g_note[0] = 0; if (player()) return -1;
    if (!(a = cash_at(&n, &empty))) { if (empty) note("Your pocket is empty, so there is nothing to fill yet. Earn a few dollars and try again."); return -1; }
    return n >= to ? 0 : wr(a, &to, 8) < 0 ? -1 : 0; /* more than that can break shops, and more is never taken away */
}

/* ---- time: the only two places outside the pools that are written, both plain numbers ---- */
static int clock_read(int32_t c[8]) {
    return !g_base || rd(g_base + VA_CLOCK, c, 32) || c[0] < 0 || c[0] > 6 || c[1] < 1 || c[1] > 31 || c[2] < 0 || c[2] > 11 || c[3] < 1970 || c[3] > 2499
        || c[4] < 0 || c[4] > 23 || c[5] < 0 || c[5] > 59 || c[6] < 0 || c[6] > 59 || c[7] < 0 || c[7] > 999 ? -1 : 0;
}
static int wr_clock(uint64_t va, const void *v, size_t n) {
    uint8_t line[64], back[8]; const uint64_t a = g_base + va; int32_t c[8]; const struct region *r = region(a & ~63ull, 64);
    if (!((va == VA_CLOCK + 16 || va == VA_CLOCK + 24) && n == 8) && !(va == VA_MSMIN && n == 4)) return -1;
    if (!r || r->prot != 3 || player() || !same_player() || clock_read(c)) { g_rc = 102; g_refused++; return -1; }
    for (int i = 0; i < 4; i++) { if (rd(a & ~63ull, line, 64)) { g_rc = 101; break; } if ((g_rc = plat_write(g_pid, a, v, n, line)) != 9) break; }
    if (g_rc) { g_refused++; return -1; }
    g_writes++; return rd(a, back, n) || memcmp(back, v, n) ? 1 : 0;
}
int core_time(int h) {
    const int32_t hm[2] = {h, 0}, sm[2] = {0, 0}; if (h < 0 || h > 23 || player()) return -1;
    return wr_clock(VA_CLOCK + 16, hm, 8) < 0 || wr_clock(VA_CLOCK + 24, sm, 8) < 0 ? -1 : 0;
}
static uint32_t g_msmin; /* how long a game minute was */
static int clock_stopped(void) { uint32_t v; return !rd(g_base + VA_MSMIN, &v, 4) && v == STOPPED; }
static int stop_clock(int want) {
    uint32_t v, sp; const uint32_t stop = STOPPED; if (player() || rd(g_base + VA_MSMIN, &v, 4) || rd(g_base + VA_MSMIN - 4, &sp, 4) || sp != 0x3F800000u || !(v == STOPPED || (v >= 100 && v <= 3600000))) return -1;
    if (v != STOPPED) g_msmin = v;
    if (want) return v == STOPPED ? 0 : wr_clock(VA_MSMIN, &stop, 4) < 0 ? -1 : 0;
    const uint32_t back = g_msmin ? g_msmin : 5000u; return v != STOPPED ? 0 : wr_clock(VA_MSMIN, &back, 4) < 0 ? -1 : 0;
}

/* ---- relationship: 0 to 100 points, level 0 to 3; left alone while the story locks it or does not allow the top level ---- */
static int g_rel = -1, g_rellock;
static int relation(int want) {
    uint64_t m, v; int32_t p, r[2], l; uint8_t b[4]; const int32_t top = 100, best = 3; g_rel = -1; g_rellock = 0;
    if (player() || rd(g_base + VA_TEMPER, &m, 8) || !heap(m, 0x198) || rd(m, &v, 8) || v != g_base + VT_TEMPER) return -1;
    if (rd(m + RL_POINTS, &p, 4) || rd(m + RL_HIGH, r, 8) || rd(m + RL_LOCK, b, 4) || rd(m + RL_GRADE, &l, 4)) return -1;
    if (p < 0 || p > 100 || l < 0 || l > 3 || r[1] < 0 || r[0] > 100 || r[1] > r[0] || b[1] > 1) return -1;
    g_rel = p; g_rellock = b[1] || r[0] < 86;
    if (!want || g_rellock || (l == best && p >= 86)) return 0;
    const int32_t to = r[0] < top ? r[0] : top;
    if (wr(m + RL_POINTS, &to, 4) < 0) return -1;
    if (wr(m + RL_GRADE, &best, 4) < 0) { wr(m + RL_POINTS, &p, 4); return -1; }
    g_rel = to; return 0;
}
static void extra_forget(void) { memset(g_guard, 0, sizeof g_guard); memset(&g_skin, 0, sizeof g_skin); g_row = 0; g_msmin = 0; g_tried = 0; }
