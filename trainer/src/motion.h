/* SPDX-License-Identifier: GPL-3.0-only -- part of core.c: running faster, jumping higher, and people and cars that fly when they are hit.
 * The game moves a character once a frame. Shortly before that it writes the speed it wants; what is written over it then counts, and walls
 * still stop the character. Nothing here has to be put back: the game writes its own speed again in the next frame. Layouts were
 * measured on the PS5 for this trainer; the idea of shaping the game's own jump is ACDevkit/Kerosene's (MIT). */
#ifndef SAY /* test/trace.h has other ones */
#define SAY(...) ((void)0)
#define FOLLOW(what, at) ((void)0)
#define FOLLOWED() ((void)0)
#define NEAR(car, rec, far) ((void)0)
#endif
#define RUN_X 5.f
#define RUN_TOP 38.f
#define RUN_FROM 3.f /* slower is walking */
#define RUN_OWN 9.5f /* faster is not the game's own running */
#define JUMP_IS 6.25f /* the speed the game's super jump starts with */
#define JUMP_UP 12.5f /* this one makes it 8 m high */
#define JUMP_ALONG 18.f
#define FALL_MAX 8.f
#define GRAV 9.8f
#define AIM_US 12000u /* an address looked up at the start of the wait holds until the step */
#define BLOCK 0xD0u /* speed at +0xD0, a copy at +0x150, the place at +0x210 */
#define BLOCK_N 0x14Cu
#define B_COPY 0x80u
#define B_PLACE 0x140u
static struct {
    uint64_t ped, o, g, step, aimed, spot[2], tried; /* the character's speed block; when it moved last; where to write */
    float p[3], mine[3], go[2], up, own, every, t, all, z0, v0; int ok, set, air, touch, head, rest;
} g_mo;
static uint64_t g_shotwas, g_beat, g_liftat; /* g_beat: when the game last moved anybody */
static void carry_all(void);

static float len2(float x, float y) { return __builtin_sqrtf(x * x + y * y); }
static float chance(float lo, float hi) { return lo + (hi - lo) * (float)roll(10001) / 10000.f; }
static void anyway(float *d) { float l; do { d[0] = chance(-1.f, 1.f); d[1] = chance(-1.f, 1.f); l = len2(d[0], d[1]); } while (!(l > 0.1f && l <= 1.f)); d[0] /= l; d[1] /= l; } /* a random direction */

static int mover(void) { /* on foot, and the block is the one for a character who stands, walks or jumps */
    uint64_t o, g, q[2]; float m; if (my_car() || rd(g_p.ped + 0x38, &o, 8) || !heap(o, 0x100) || rd(o + 0x20, &g, 8) || (g & 15) || !heap(g, 0x260) || rd(g, q, 16)) return 0;
    if (q[0] != g_base + VT_SOLV2 || q[1] != o || rd(g + 0x28, &m, 4) || !(m > 30.f && m < 300.f)) return 0;
    if (!g_mo.ok || g_mo.g != g || g_mo.ped != g_p.ped) {
        const float e = g_mo.every; memset(&g_mo, 0, sizeof g_mo); g_mo.every = e > 0.f ? e : 1.f / 30; if (rd(g + BLOCK + B_PLACE, g_mo.p, 12)) return 0;
        g_mo.ok = 1; g_mo.ped = g_p.ped; g_mo.o = o; g_mo.g = g; g_mo.step = plat_us();
    }
    return 1;
}
static int aim_at(void) { /* where the speed and its copy lie, looked up again every few milliseconds */
    uint8_t l[64]; for (unsigned i = 0; i < 2; i++) {
        const uint64_t a = g_mo.g + BLOCK + i * B_COPY; int r = 9; for (int k = 0; k < 4 && r == 9; k++) { if (rd(a & ~63ull, l, 64)) return -1; r = plat_aim(g_pid, a, 12, l, &g_mo.spot[i]); }
        if (r) { g_rc = r; return -1; }
    }
    g_mo.aimed = plat_us(); return 0;
}
static float arc(float t) { return g_mo.z0 + g_mo.v0 * t - GRAV / 2 * t * t; }
static float rise(void) { const float d = g_mo.every; return (arc(g_mo.t + d) - arc(g_mo.t)) / d; } /* the speed upwards of the next step */
static void take_off(float z) {
    const float l = len2(g_mo.go[0], g_mo.go[1]), k = l > JUMP_ALONG ? JUMP_ALONG / l : 1.f; g_mo.go[0] *= k; g_mo.go[1] *= k;
    g_mo.air = 1; g_mo.t = g_mo.all = 0.f; g_mo.z0 = z; g_mo.v0 = JUMP_UP; g_mo.touch = g_mo.head = 0; SAY("JUMP at %.2f m, %.1f along\n", (double)z, (double)len2(g_mo.go[0], g_mo.go[1]));
}
/* v: what the game wants now; 1: w is to be written instead. The game always wins when it wants to go less far down, or up: then there is
 * ground, or it is getting the character out of something. */
static int wish(const float *v, float *w) {
    const float h = len2(v[0], v[1]); int r = 0; memcpy(w, v, 12);
    if (!(h < 200.f) || !(v[2] > -200.f && v[2] < 200.f)) return 0;
    if (!g_mo.air) {
        if (!g_on[SW_FAST] || g_mo.rest || h <= RUN_FROM || h >= RUN_OWN || v[2] <= -3.f || v[2] >= 10.f) return 0;
        const float k = h * RUN_X > RUN_TOP ? RUN_TOP / h : RUN_X; w[0] *= k; w[1] *= k; return 1;
    }
    if (g_on[SW_FAST]) { /* the speed of the last step is kept, in the direction the game wants */
        const float go = len2(g_mo.go[0], g_mo.go[1]); if (h > 0.5f && h < go * 0.95f) { w[0] *= go / h; w[1] *= go / h; r = 1; }
    }
    const float want = rise(); float miss = (arc(g_mo.t) - g_mo.p[2]) / g_mo.every * 0.35f;
    if (miss > 5.f) miss = 5.f;
    if (miss < 0.f) miss = 0.f;
    float up = want < -FALL_MAX ? -FALL_MAX : want + miss; if (up > v[2]) { w[2] = up; r = 1; }
    return r;
}
static void moved(uint64_t t, const float *v, const float *p) { /* the game has made a step */
    const float dt = (float)(t - g_mo.step) / 1e6f; if (dt > 0.012f && dt < 0.045f) g_mo.every += (dt - g_mo.every) / 8;
    const float x = (p[0] - g_mo.p[0]) / g_mo.every, y = (p[1] - g_mo.p[1]) / g_mo.every, real = (p[2] - g_mo.p[2]) / g_mo.every, along = len2(x, y), asked = g_mo.set ? len2(g_mo.mine[0], g_mo.mine[1]) : 0.f;
    const int stopped = asked > 10.f && along < asked * 0.6f; /* a wall */
    if (g_mo.air) {
        const float want = rise(), own = JUMP_IS - GRAV * g_mo.all, up = g_mo.set ? g_mo.mine[2] : 0.f; const int lost = real > own - 1.f && real < own + 1.f; /* the game's own jump came through */
        SAY(" %.2f s height %.2f want %.1f asked %.1f real %.1f own %.2f along %.1f\n", (double)g_mo.t, (double)(p[2] - g_mo.z0), (double)want, (double)up, (double)real, (double)g_mo.own, (double)along);
        g_mo.touch = want < -3.f && g_mo.own > (want < -FALL_MAX ? -FALL_MAX : want) * 0.5f ? g_mo.touch + 1 : 0;
        g_mo.head = up > 3.f && real < up * 0.3f && !lost ? g_mo.head + 1 : 0; g_mo.t += g_mo.every; g_mo.all += g_mo.every;
        if (g_mo.head >= 2) { g_mo.z0 = p[2]; g_mo.v0 = 0.f; g_mo.t = 0.f; g_mo.head = 0; }
        if (stopped || along < 100.f) { const float go = len2(g_mo.go[0], g_mo.go[1]); if (stopped || along < go * 0.6f) { if (stopped || !lost) { g_mo.go[0] = x; g_mo.go[1] = y; } } }
        if (g_mo.touch >= 2 || g_mo.own > 20.f || g_mo.all > 10.f || p[2] < g_mo.z0 - 12.f) { SAY("DOWN touch %d, own %.1f\n", g_mo.touch, (double)g_mo.own); g_mo.air = 0; g_mo.rest = 3; }
    } else {
        if (stopped) g_mo.rest = 6; else if (g_mo.rest) g_mo.rest--;
        if (along < 100.f) { g_mo.go[0] = x; g_mo.go[1] = y; }
        if (g_mo.set && g_on[SW_FAST]) SAY(" run asked %.1f real %.1f, up %.2f\n", (double)asked, (double)along, (double)real);
        if (g_on[SW_JUMP] && v[2] > JUMP_IS - 0.03f && v[2] < JUMP_IS + 0.03f && g_mo.up < 2.5f) take_off(g_mo.p[2]);
    }
    g_mo.step = g_beat = t; g_mo.up = v[2]; g_mo.set = 0; memcpy(g_mo.p, p, 12);
}
static int motion(void) { /* 1: the character is running or in the air, so this has to be called again at once */
    float b[BLOCK_N / 4], w[3]; const float *copy = b + B_COPY / 4, *place = b + B_PLACE / 4; uint64_t t = plat_us();
    if (!g_on[SW_FAST] && !g_on[SW_JUMP]) { g_mo.ok = 0; return 0; }
    if (!g_mo.ok && t - g_mo.tried < 200000) return 0;
    if (player() || g_mv.what || !mover()) { g_mo.ok = g_mo.air = 0; g_mo.tried = t; return 0; }
    if (rd(g_mo.g + BLOCK, b, sizeof b)) { g_mo.ok = 0; return 0; }
    if (memcmp(place, g_mo.p, 12)) moved(t = plat_us(), b, place);
    const int run = g_on[SW_FAST] && len2(b[0], b[1]) > RUN_FROM * 0.8f && len2(b[0], b[1]) < 200.f;
    if ((!run && !g_mo.air && !(g_on[SW_JUMP] && b[2] > 2.5f)) || t - g_mo.step > 300000) return 0; /* stands, walks, or the game is paused */
    const uint64_t from = g_mo.step + (uint64_t)(g_mo.every * 0.68e6f), to = g_mo.step + (uint64_t)(g_mo.every * 2.2e6f);
    if (t < from) { if (from - t > 4000) return 1; plat_nap((unsigned)(from - t)); } /* there is time for everything else */
    g_mo.aimed = 0;
    while ((t = plat_us()) < to) {
        if (!g_mo.aimed || t - g_mo.aimed > AIM_US) { if (!same_player() || aim_at()) { g_refused++; return 0; } }
        carry_all(); if (rd(g_mo.g + BLOCK, b, sizeof b)) { g_mo.ok = 0; return 0; }
        if (memcmp(place, g_mo.p, 12)) { moved(plat_us(), b, place); return 1; }
        if (g_mo.set && !memcmp(b, g_mo.mine, 12) && !memcmp(copy, g_mo.mine, 12)) continue; /* ours is still there */
        if (!g_mo.air && g_on[SW_JUMP] && b[2] > JUMP_IS - 0.03f && b[2] < JUMP_IS + 0.03f && g_mo.up < 2.5f) take_off(g_mo.p[2]);
        g_mo.own = b[2]; if (!wish(b, w)) continue;
        if (plat_poke(g_mo.spot[0], w, 12) || plat_poke(g_mo.spot[1], w, 12)) { g_refused++; return 0; }
        memcpy(g_mo.mine, w, 12); if (!g_mo.set) g_writes++;
        g_mo.set = 1;
    }
    return 1;
}

/* ---- who was hit: somebody near loses health, or somebody further off just after a shot. Most people have no health record at all until
 * they are hurt for the first time, so one that turns up with less than it can hold is a hit too ---- */
#define SHOT_MS 900u
#define FOLK 64
#define FLYERS 8
#define FAR_BY_SHOT 200.f
#define ARMS 3.5f
#define PARTS 0x30Cu /* in the block of somebody who lies or falls: how many parts the body has, and where they are */
typedef struct { uint64_t ped, x; uint32_t id; float hp, d2; int none; unsigned t; } Folk; /* x: where the health is, 0 without a record; none: was seen without one */
static Folk g_folk[FOLK]; static unsigned g_nfolk, g_turn, g_folkat, g_recat;
#define FLY_ALONG 17.f /* somebody who stands is carried through the air, step by step like the player's own jump: about 50 m */
#define FLY_UP 14.5f
#define FLY_DOWN 13.f
#define FLY_LOOSE 1.38f /* a loose body on the ground loses much of its speed at once; in the air it keeps it */
static struct { uint64_t ped, k, g, o, spot[2], aimed, seen; uint32_t id; unsigned t; float d[2], p[3], up, at; int steps, set, low, high, side, carried; } g_fly[FLYERS];
static void shots(void) { /* the wait after a shot goes up with every shot */
    static float was; uint64_t c; float v; if (!(c = component(g_p.ped, g_p.id, K_SHOT, VT_SHOT, SHOT_WAIT + 4)) || rd(c + SHOT_WAIT, &v, 4)) return;
    if (c == g_shotwas && v > was + 0.02f) { g_shotat = plat_ms(); g_shotseen = 1; }
    was = v; g_shotwas = c;
}
static int just_shot(unsigned ms) { return g_shotseen && plat_ms() - g_shotat < ms; }
static uint64_t limp(uint64_t ped, uint32_t id, uint64_t *l, uint32_t *n) { /* the body of somebody who falls; none while they stand */
    uint64_t c, e, k, q[2]; if (!(c = component(ped, id, 0x38, VT_K38, 0x30)) || rd(c + 0x28, &e, 8) || !inst_ok(e, ped) || rd(e + 0x20, &k, 8) || (k & 15) || !heap(k, 0x480)) return 0;
    if (rd(k, q, 16) || q[0] != g_base + VT_SOLV || q[1] != e || rd(k + PARTS, n, 4) || *n < 2 || *n > 40 || rd(k + PARTS + 4, l, *n * 8ull)) return 0;
    for (uint32_t i = 0; i < *n; i++) if ((l[i] & 15) || !heap(l[i], 0x1E0)) return 0;
    return k;
}
static void folk_look(const uint8_t *me) {
    static uint8_t v[PEDS * PED_SIZE]; static Folk old[FOLK]; uint64_t pool, obj; const unsigned was = g_nfolk;
    if (rd(g_base + A_POOL, &pool, 8) || rd(pool, &obj, 8) || !heap(obj, sizeof v) || rd(obj, v, sizeof v)) return;
    memcpy(old, g_folk, sizeof old); g_nfolk = 0;
    for (unsigned i = 0; i < PEDS; i++) {
        const uint8_t *o = v + i * PED_SIZE; const uint64_t p = obj + (uint64_t)i * PED_SIZE; uint32_t id; memcpy(&id, o + 0x9C, 4);
        if ((id & 0x3E0000) != 0x60000 || (id & 0x1FFFF) != i || p == g_p.ped || p == g_q.ped) continue;
        const float d = place2(o + 0x70, me); if (!(d < FAR_BY_SHOT * FAR_BY_SHOT)) continue;
        unsigned at = g_nfolk; if (at == FOLK) { at = 0; for (unsigned k = 1; k < FOLK; k++) if (g_folk[k].d2 > g_folk[at].d2) at = k; if (g_folk[at].d2 <= d) continue; } else g_nfolk++;
        g_folk[at].ped = p; g_folk[at].id = id; g_folk[at].d2 = d; g_folk[at].x = 0; g_folk[at].hp = -1.f; g_folk[at].none = 0; g_folk[at].t = 0;
    }
    for (unsigned i = 0; i < g_nfolk; i++) for (unsigned k = 0; k < was; k++) if (old[k].ped == g_folk[i].ped && old[k].id == g_folk[i].id) { g_folk[i].x = old[k].x; g_folk[i].hp = old[k].hp; g_folk[i].none = old[k].none; g_folk[i].t = old[k].t; }
}
static void hit(unsigned i, unsigned t) { /* this one will fly as soon as the body is loose */
    for (int k = 0; k < FLYERS; k++) if (g_fly[k].ped == g_folk[i].ped) return;
    for (int k = 0; k < FLYERS; k++) if (!g_fly[k].ped) { memset(&g_fly[k], 0, sizeof g_fly[k]); g_fly[k].ped = g_folk[i].ped; g_fly[k].id = g_folk[i].id; g_fly[k].t = t; g_fly[k].up = FLY_UP; anyway(g_fly[k].d); return; }
}
static void fly_speed(int i, float *s) { /* of the next step */
    s[0] = g_fly[i].d[0] * FLY_ALONG; s[1] = g_fly[i].d[1] * FLY_ALONG; s[2] = g_fly[i].up - GRAV * (g_fly[i].at + g_mo.every / 2); if (s[2] < -FLY_DOWN) s[2] = -FLY_DOWN;
}
static void lift(int i) { /* somebody who stands or walks: from now on the next steps are ours */
    uint64_t o, g, q[2]; float m; if (rd(g_fly[i].ped + 0x38, &o, 8) || !heap(o, 0x100) || rd(o + 0x20, &g, 8) || (g & 15) || !heap(g, 0x260) || rd(g, q, 16)) return;
    if (q[0] != g_base + VT_SOLV2 || q[1] != o || rd(g + 0x28, &m, 4) || !(m > 20.f && m < 400.f) || rd(g + BLOCK + B_PLACE, g_fly[i].p, 12)) return;
    g_fly[i].o = o; g_fly[i].g = g; g_fly[i].seen = g_liftat = plat_us(); g_fly[i].carried = 1; if (!(g_mo.every > 0.f)) g_mo.every = 1.f / 30;
}
static void set_down(int i, const char *why) { (void)why; SAY("LANDED (%s) after %d steps, %.1f s\n", why, g_fly[i].steps, (double)g_fly[i].at); g_fly[i].g = 0; g_fly[i].ped = 0; }
static void carry_one(int i) {
    float b[(BLOCK + BLOCK_N) / 4], s[3]; uint64_t q[2]; const float *v = b + BLOCK / 4, *copy = v + B_COPY / 4, *p = v + B_PLACE / 4; const uint64_t g = g_fly[i].g, t = plat_us();
    if (rd(g, b, sizeof b)) { g_fly[i].g = 0; return; }
    memcpy(q, b, 16); if (q[0] != g_base + VT_SOLV2 || q[1] != g_fly[i].o) { g_fly[i].g = 0; return; } /* the body came loose: fling() goes on with it */
    if (memcmp(p, g_fly[i].p, 12)) { /* the game has made a step */
        if ((t - g_fly[i].seen < 3000 && t - g_beat > 12000) || t - g_beat > 300000) g_beat = t;
        fly_speed(i, s); const float up = (p[2] - g_fly[i].p[2]) / g_mo.every, along = len2(p[0] - g_fly[i].p[0], p[1] - g_fly[i].p[1]) / g_mo.every, asked = len2(s[0], s[1]);
        memcpy(g_fly[i].p, p, 12); g_fly[i].aimed = 0; g_fly[i].seen = t;
        if (g_fly[i].set) {
            g_fly[i].steps++; g_fly[i].at += g_mo.every; g_fly[i].low = s[2] < -3.f && up > s[2] * 0.5f ? g_fly[i].low + 1 : 0; g_fly[i].high = s[2] > 4.f && up < s[2] * 0.3f ? g_fly[i].high + 1 : 0; g_fly[i].side = asked > 5.f && along < asked * 0.3f ? g_fly[i].side + 1 : 0;
            if (g_fly[i].high >= 2) { g_fly[i].up = 0.f; g_fly[i].at = 0.f; g_fly[i].high = 0; } /* a ceiling: down from here */
            if (g_fly[i].side >= 3) { g_fly[i].d[0] = g_fly[i].d[1] = 0.f; g_fly[i].side = 0; } /* a wall */
        }
        g_fly[i].set = 0; if (g_fly[i].low >= 2 || g_fly[i].at > 7.f) set_down(i, g_fly[i].low >= 2 ? "ground" : "too long");
        return;
    }
    if (!g_fly[i].steps && plat_ms() - g_fly[i].t > 400) { g_fly[i].g = 0; return; } /* doesn't move at all, sits in a car for example */
    g_fly[i].seen = t; if (t - g_beat < (uint64_t)(g_mo.every * 0.6e6f)) return; /* what is written now would not last until the next step */
    if (v[2] > 20.f) { set_down(i, "the game lifts them"); return; }
    if (!g_fly[i].aimed || t - g_fly[i].aimed > AIM_US) { /* before it is needed: the game writes only a moment before the step */
        uint8_t l[64]; if (!same_player()) return;
        for (unsigned n = 0; n < 2; n++) { const uint64_t a = g + BLOCK + n * B_COPY; int r = 9; for (int k = 0; k < 4 && r == 9; k++) { if (rd(a & ~63ull, l, 64)) return; r = plat_aim(g_pid, a, 12, l, &g_fly[i].spot[n]); } if (r) { g_rc = r; g_refused++; g_fly[i].g = 0; return; } }
        g_fly[i].aimed = plat_us(); return; /* look again first */
    }
    fly_speed(i, s); if (!memcmp(v, s, 12) && !memcmp(copy, s, 12)) { g_fly[i].set = 1; return; }
    if (plat_poke(g_fly[i].spot[0], s, 12) || plat_poke(g_fly[i].spot[1], s, 12)) { g_refused++; g_fly[i].g = 0; return; }
    if (!g_fly[i].set) g_writes++;
    g_fly[i].set = 1;
}
static void carry_all(void) { for (int i = 0; i < FLYERS; i++) if (g_fly[i].ped && g_fly[i].g) carry_one(i); }
static int carry(void) { /* 1: somebody is in the air, so this has to be called again at once */
    int n = 0; for (int i = 0; i < FLYERS; i++) n += g_fly[i].ped && g_fly[i].g; if (!n) return 0;
    if (!g_on[SW_FLING] || player()) { for (int i = 0; i < FLYERS; i++) g_fly[i].g = 0; return 0; }
    carry_all(); const uint64_t was = g_beat, from = was + (uint64_t)(g_mo.every * 0.68e6f), to = was + (uint64_t)(g_mo.every * 1.5e6f); uint64_t t = plat_us();
    if (t < from) { if (from - t > 4000) return 1; plat_nap((unsigned)(from - t)); }
    while ((t = plat_us()) < to && g_beat == was) carry_all();
    return t - g_beat < 300000 || t - g_liftat < 300000; /* else the game is paused */
}
static void lost(unsigned i, unsigned t, float from, float to, int foot, int shot) {
    const int arm = foot && g_folk[i].d2 < ARMS * ARMS; (void)from; (void)to; SAY("HIT %.0f -> %.0f, %.1f m, arm %d shot %d\n", (double)from, (double)to, (double)__builtin_sqrtf(g_folk[i].d2), arm, shot); if (arm || shot) hit(i, t);
}
static void folk_check(unsigned i, unsigned t, int foot, int shot) {
    float v; if (!g_folk[i].x) return;
    if (!heap(g_folk[i].x, 0x60) || rd(g_folk[i].x + AT_TOTAL + 12, &v, 4) || !(v >= 0.f && v < 1e6f)) { g_folk[i].x = 0; g_folk[i].hp = -1.f; g_folk[i].none = 0; return; }
    if (g_folk[i].hp >= 0.f && v < g_folk[i].hp - 0.5f) lost(i, t, g_folk[i].hp, v, foot, shot);
    g_folk[i].hp = v;
}
static void folk_records(unsigned t, int foot, int shot) { /* who has a health record by now: one look at everybody's numbers */
    static uint16_t v[PEDS * B_KINDS]; uint32_t n[2]; uint64_t tab; Attr a;
    if (rd(g_base + B_CAP, n, 8) || n[0] != PEDS || n[1] != B_KINDS || rd(g_base + B_TABLE, &tab, 8) || !heap(tab, sizeof v) || rd(tab, v, sizeof v)) return;
    for (unsigned i = 0; i < g_nfolk; i++) {
        if (g_folk[i].x) continue;
        if (v[(g_folk[i].id & 0x1FFFF) * B_KINDS + K_HEALTH] == 0xFFFF) { g_folk[i].none = 1; g_folk[i].t = 0; continue; }
        if (g_folk[i].t && t - g_folk[i].t < 400) continue; /* has something else there */
        const uint64_t x = health(g_folk[i].ped, g_folk[i].id); if (!x || attr_read(x, &a)) { g_folk[i].t = t ? t : 1; continue; }
        g_folk[i].x = x; g_folk[i].hp = a.cur; if (g_folk[i].none && a.cur < a.max - 0.5f) lost(i, t, a.max, a.cur, foot, shot);
    }
}
static int fling(int want) {
    uint8_t me[16], now[16]; if (player()) return -1;
    if (!want) { memset(g_fly, 0, sizeof g_fly); g_nfolk = 0; return 0; }
    const unsigned t = plat_ms(), before = g_refused; const int foot = !my_car(); shots(); const int shot = just_shot(SHOT_MS);
    if (rd(g_p.ped + 0x70, me, 16)) return -1;
    if (!g_nfolk || t - g_folkat >= 500) { g_folkat = t; folk_look(me); }
    unsigned n = 0; for (unsigned i = 0; i < g_nfolk && n < 6; i++) if (g_folk[i].d2 < 8.f * 8.f) { /* those within reach every time */
        uint32_t id; if (rd(g_folk[i].ped + 0x9C, &id, 4) || id != g_folk[i].id || rd(g_folk[i].ped + 0x70, now, 16)) { g_folk[i].x = 0; g_folk[i].none = 0; continue; }
        g_folk[i].d2 = place2(now, me); folk_check(i, t, foot, shot); n++;
    }
    if (t - g_recat >= 60) { g_recat = t; folk_records(t, foot, shot); }
    for (unsigned k = 0; k < 10 && g_nfolk; k++) { g_turn = (g_turn + 1) % g_nfolk; if (g_folk[g_turn].d2 >= 8.f * 8.f) folk_check(g_turn, t, foot, shot); } /* the others take turns */
    for (int i = 0, done = 0; i < FLYERS && done < 3; i++) {
        uint64_t l[40]; uint32_t id, parts; if (!g_fly[i].ped) continue;
        if (t - g_fly[i].t > (g_fly[i].carried ? 9000u : 3000u) || rd(g_fly[i].ped + 0x9C, &id, 4) || id != g_fly[i].id) { SAY("no loose body\n"); g_fly[i].ped = 0; continue; }
        if (g_fly[i].g && g_fly[i].steps < 2) continue;
        done++; const uint64_t k = limp(g_fly[i].ped, id, l, &parts);
        if (!k) { if (!g_fly[i].carried) { lift(i); if (g_fly[i].g) { FOLLOW("person", g_fly[i].ped); SAY("LIFTED\n"); } } continue; }
        g_fly[i].g = 0; if (g_fly[i].k != k) { g_fly[i].k = k; continue; } /* let it make a step of its own first */
        float s[3]; fly_speed(i, s); for (int j = 0; j < 3; j++) s[j] *= g_fly[i].steps ? 1.f : FLY_LOOSE; for (uint32_t j = 0; j < parts; j++) put3(l[j] + BLOCK, s);
        put3(k + BLOCK, s); if (!g_fly[i].carried) FOLLOW("person", g_fly[i].ped); SAY("THROWN, %u parts, %.1f s after the start\n", parts, (double)g_fly[i].at); g_fly[i].ped = 0;
    }
    return g_refused != before ? -1 : 0;
}

/* ---- cars that are kicked or punched: the game notes every dent, and the first one makes a record ---- */
#define NEARCARS 12
#define V_DENTS 26u /* the vehicle table's number for that record */
static struct { uint64_t car, rec; float dent, v, far; int had, go; unsigned t, seen; } g_near[NEARCARS]; static unsigned g_nearat, g_lastcar, g_onfoot;
static uint64_t dent_rec(uint64_t car) {
    uint8_t g[0x40]; uint64_t tab, pools, h[2], q[2]; uint32_t n, k; uint16_t x; if (veh_index(car, &n) || rd(g_base + GROUP_PED - 0x238, g, sizeof g)) return 0;
    memcpy(&k, g, 4); memcpy(&tab, g + 0x0C, 8); memcpy(&pools, g + 0x1C, 8); if (k != V_KINDS || rd(tab + ((uint64_t)n * k + V_DENTS) * 2, &x, 2) || x == 0xFFFF || rd(pools + 16 * V_DENTS, h, 16) || (uint32_t)h[1] != CAR_ROW) return 0;
    const uint64_t a = h[0] + (uint64_t)x * CAR_ROW; return !heap(a, CAR_ROW) || rd(a, q, 16) || q[0] != g_base + CAR_VT || (q[1] & ~15ull) != car ? 0 : a;
}
static int dent(uint64_t rec, float *all) { float f[0x60 / 4]; if (rd(rec + 0x18, f, sizeof f)) return -1; *all = 0.f; static const uint8_t AT[3] = {0x20 - 0x18, 0x68 - 0x18, 0x70 - 0x18}; for (int i = 0; i < 3; i++) { const float x = f[AT[i] / 4]; if (x > 0.f && x < 1e6f) *all += x; } return 0; }
static struct { uint64_t car; float v[3], spin[3]; unsigned t; } g_toss[2]; /* just thrown: the push is repeated for a moment if something takes it away */
#define TOSS_MS 150u
/* Trucks, vans with things that move and the like are made of linked parts, like the body of somebody who falls. Each part has its own
 * speed and the game works with those: what the block itself says is only what came out of it. */
#define LINKS 40
static uint32_t linked(uint64_t s, uint64_t *l) {
    uint64_t q; uint32_t n; if (rd(s, &q, 8) || q != g_base + VT_SOLV || rd(s + PARTS, &n, 4) || !n || n > LINKS || rd(s + PARTS + 4, l, n * 8ull)) return 0;
    for (uint32_t i = 0; i < n; i++) if ((l[i] & 15) || !heap(l[i], 0x1E0)) return 0;
    return n;
}
static int push_car(uint64_t s, const float *v, const float *spin) {
    uint64_t l[LINKS]; const uint32_t n = linked(s, l); uint32_t o; int bad = 0; if (!rd(s + 0x10, &o, 4) && o && o <= 1000) { o = 0; wr(s + 0x10, &o, 4); }
    for (uint32_t i = 0; i < n; i++) { /* it turns as a whole: a part further out is faster */
        float r[3], w[3]; if (rd(l[i] + 0x30, r, 12)) return -1;
        if (!(dot3(r, r) < 225.f)) r[0] = r[1] = r[2] = 0.f;
        w[0] = v[0] + spin[1] * r[2] - spin[2] * r[1]; w[1] = v[1] + spin[2] * r[0] - spin[0] * r[2]; w[2] = v[2] + spin[0] * r[1] - spin[1] * r[0];
        bad |= put3(l[i] + BLOCK, w) < 0; bad |= put3(l[i] + BLOCK + 0x10, spin) < 0;
    }
    if (n) { bad |= put3(s + BLOCK, v) < 0; return bad ? -1 : 1; }
    for (unsigned i = 0; i < 3; i++) { static const uint16_t V[3] = {0xD0, 0x150, 0x170}, W[3] = {0xE0, 0x160, 0x180}; bad |= put3(s + V[i], v) < 0; bad |= put3(s + W[i], spin) < 0; }
    return bad ? -1 : 1;
}
/* How far the player is from the outside of a vehicle, whatever its size: the game keeps a box around everything that moves. */
static float box_dist(uint64_t car, const float *me) {
    const uint64_t b = body(car); uint64_t e = b && !rd(b + 0x40, &e, 8) ? inst_ok(e, car) : inst_car(car); float f[8], w[3], d[3];
    if (!e || rd(e + 0x90, f, sizeof f) || !(f[4] > 0.1f && f[4] < 80.f && f[5] > 0.1f && f[5] < 80.f && f[6] > 0.05f && f[6] < 40.f)) { if (world(car + 0x70, w)) return -1.f; const float l = len2(w[0] - me[0], w[1] - me[1]) - 2.5f; return l > 0.f ? l : 0.f; }
    for (int i = 0; i < 3; i++) { d[i] = __builtin_fabsf(f[i] - me[i]) - f[4 + i]; if (!(d[i] > 0.f)) d[i] = 0.f; }
    return d[2] > 3.f ? 99.f : len2(d[0], d[1]);
}
/* A parked vehicle is at rest: the game takes its speed away again at every step. So the push is held, right after each time the
 * game takes it, until the vehicle has really moved. */
#define SHOVE_US 260000u
static int shove(uint64_t s, const float *v, const float *spin) {
    static const uint16_t LINE[4] = {0xD0, 0x150, 0x180, 0x10}; uint64_t spot[4] = {0}, aimed = 0, q[2], was[2]; float b[0x260 / 4], from[3]; int writes = 0; const uint32_t zero = 0; const uint64_t t0 = plat_us();
    uint64_t l[LINKS]; const uint32_t n = linked(s, l); if (rd(s, b, sizeof b)) return 0;
    memcpy(was, b, 16); memcpy(from, b + 0x210 / 4, 12);
    for (uint64_t t; (t = plat_us()) - t0 < SHOVE_US;) {
        carry_all(); if (rd(s, b, sizeof b)) return -1;
        memcpy(q, b, 16); if (q[0] != was[0] || q[1] != was[1]) return -1; /* another body now */
        const float *p = b + 0x210 / 4, *a = b + 0xD0 / 4, *c = b + 0x150 / 4, *h = b + 0x170 / 4, d[3] = {p[0] - from[0], p[1] - from[1], p[2] - from[2]}; uint32_t rest; memcpy(&rest, b + 4, 4);
        if (n) {
            float c0[3]; if (rd(l[0] + BLOCK, c0, 12)) return -1;
            const int on = c0[2] > v[2] - 8.f && len2(c0[0], c0[1]) > 12.f; if (on && dot3(d, d) > 1.f) { SAY("  MOVES after %u ms, %u parts, pushed %d times\n", (unsigned)((t - t0) / 1000), n, writes); return 1; }
            if (on && (!rest || rest > 100000)) continue;
            SAY("  push %d of %u parts at %u ms: rest %u, had %.1f / %.1f, moved %.2f\n", writes, n, (unsigned)((t - t0) / 1000), rest, (double)c0[2], (double)a[2], (double)__builtin_sqrtf(dot3(d, d)));
            if (push_car(s, v, spin) < 0) return -1;
            writes++; continue;
        }
        const int has = a[2] > v[2] - 8.f && len2(a[0], a[1]) > 12.f && c[2] > v[2] - 8.f && h[2] > v[2] - 8.f;
        if (has && dot3(d, d) > 1.f) { SAY("  MOVES after %u ms, pushed %d times\n", (unsigned)((t - t0) / 1000), writes); return 1; }
        if (has && (!rest || rest > 100000)) continue;
        if (!aimed || t - aimed > AIM_US) {
            uint8_t now[64]; if (!same_player()) return -1;
            for (unsigned i = 0; i < 4; i++) { const uint64_t at = s + LINE[i]; int r = 9; for (int k = 0; k < 4 && r == 9; k++) { if (rd(at & ~63ull, now, 64)) return -1; r = plat_aim(g_pid, at, i == 3 ? 4 : 12, now, &spot[i]); } if (r) { g_rc = r; g_refused++; return -1; } }
            aimed = plat_us(); continue;
        }
        if (writes < 40) SAY("  push %d at %u ms: rest %u, had %.1f %.1f / %.1f / %.1f, moved %.2f\n", writes, (unsigned)((t - t0) / 1000), rest, (double)len2(a[0], a[1]), (double)a[2], (double)c[2], (double)h[2], (double)__builtin_sqrtf(dot3(d, d)));
        int bad = 0; if (rest && rest <= 100000) bad |= plat_poke(spot[3], &zero, 4);
        bad |= plat_poke(spot[0], v, 12) | plat_poke(spot[0] + 0x10, spin, 12) | plat_poke(spot[1], v, 12) | plat_poke(spot[1] + 0x10, spin, 12) | plat_poke(spot[1] + 0x20, v, 12) | plat_poke(spot[2], spin, 12);
        if (bad) { g_refused++; return -1; }
        if (!writes++) g_writes++;
    }
    SAY("  never moved, pushed %d times\n", writes); return 0;
}
static int throw_car(uint64_t car, const float *me) {
    const uint64_t b = body(car), s = b ? solver(car, b) : 0; float w[3], d[2], r[2]; if (!s || world(car + 0x70, w)) return 0;
    d[0] = w[0] - me[0]; d[1] = w[1] - me[1]; float l = len2(d[0], d[1]); if (!(l > 0.1f)) { d[0] = 1.f; d[1] = 0.f; l = 1.f; }
    anyway(r); d[0] = d[0] / l + r[0] * 0.5f; d[1] = d[1] / l + r[1] * 0.5f; l = len2(d[0], d[1]); /* away from the player, more or less */
    const int k = g_toss[0].car && g_toss[0].car != car; float *v = g_toss[k].v, *spin = g_toss[k].spin; g_toss[k].car = car; g_toss[k].t = plat_ms();
    v[0] = d[0] / l * 22.5f; v[1] = d[1] / l * 22.5f; v[2] = 22.5f; for (int i = 0; i < 3; i++) { spin[i] = chance(2.f, i == 2 ? 4.f : 7.f); if (roll(2)) spin[i] = -spin[i]; }
    FOLLOW("car", car); const int got = shove(s, v, spin);
    g_toss[k].t = plat_ms(); SAY("CAR THROWN, %d\n", got); return got;
}
static void toss(unsigned t) {
    for (int k = 0; k < 2; k++) {
        if (!g_toss[k].car) continue;
        if (t - g_toss[k].t > TOSS_MS) { g_toss[k].car = 0; continue; }
        const uint64_t b = body(g_toss[k].car), s = b ? solver(g_toss[k].car, b) : 0; float v[3]; if (!s || rd(s + BLOCK, v, 12)) continue;
        if (v[2] < g_toss[k].v[2] - 8.f || len2(v[0], v[1]) < 12.f) { SAY("AGAIN after %u ms: was %.1f along, %.1f up\n", t - g_toss[k].t, (double)len2(v[0], v[1]), (double)v[2]); push_car(s, g_toss[k].v, g_toss[k].spin); }
    }
}
static int launch(int want) {
    static uint8_t v[VEHS * 0x100]; uint8_t me[16]; float mine[3]; uint64_t at; if (player()) return -1;
    if (!want) { memset(g_near, 0, sizeof g_near); memset(g_toss, 0, sizeof g_toss); return 0; }
    const unsigned t = plat_ms(), before = g_refused; shots(); if (my_car()) { g_onfoot = 0; memset(g_near, 0, sizeof g_near); return 0; }
    if (!g_onfoot) g_onfoot = t ? t : 1;
    toss(t);
    if (rd(g_p.ped + 0x70, me, 16) || world(g_p.ped + 0x70, mine)) return -1;
    if (t - g_nearat >= 300 && (at = car_pool()) && !rd(at, v, sizeof v)) {
        g_nearat = t; for (uint32_t k = 0; k < VEHS; k++) {
            const uint8_t *o = v + k * 0x100; const uint64_t c = at + k * 0x100ull; uint32_t id; memcpy(&id, o + 0x9C, 4); if ((id & 0x3E0000) != 0x40000 || (id & 0x1FFFF) != k || !(place2(o + 0x70, me) < 45.f * 45.f)) continue;
            int j, e = -1; for (j = 0; j < NEARCARS && g_near[j].car != c; j++) if (!g_near[j].car && e < 0) e = j;
            if (j < NEARCARS || e < 0) continue;
            const float far = box_dist(c, mine); if (!(far >= 0.f && far < 3.f)) continue;
            memset(&g_near[e], 0, sizeof g_near[e]); g_near[e].car = c; if ((g_near[e].rec = dent_rec(c))) g_near[e].had = !dent(g_near[e].rec, &g_near[e].dent);
            NEAR(c, g_near[e].rec, far);
        }
    }
    for (int j = 0; j < NEARCARS; j++) {
        const uint64_t c = g_near[j].car; float all = 0.f; int is; if (!c) continue;
        uint32_t n; if (veh_index(c, &n)) { g_near[j].car = 0; continue; }
        if (!g_near[j].seen || t - g_near[j].seen >= 250) { g_near[j].seen = t ? t : 1; g_near[j].far = box_dist(c, mine); if (!(g_near[j].far >= 0.f && g_near[j].far < 4.f)) { g_near[j].car = 0; continue; } }
        if (g_near[j].go) { const int r = throw_car(c, mine); if (r > 0 || t - g_near[j].t > 1000) { g_near[j].go = 0; g_lastcar = t ? t : 1; g_near[j].t = t; } continue; }
        const uint64_t rec = dent_rec(c); is = rec && !dent(rec, &all); const int more_ = is && (!g_near[j].had || all > g_near[j].dent * 1.0001f + 1e-9f);
        const uint64_t b = body(c); float s[3] = {0}; if (b) rd(b + 0x180, s, 12); const float was = g_near[j].v; g_near[j].v = dot3(s, s);
        if (is) { g_near[j].had = 1; g_near[j].dent = all; } else g_near[j].had = 0;
        if (!more_) continue;
        const float d = box_dist(c, mine);
        SAY("DENT %.3g, %.1f m, shot %d, speed %.1f\n", (double)all, (double)d, just_shot(SHOT_MS), (double)__builtin_sqrtf(was)); /* not when it was a bullet, or a car that rolled into something */
        if (d >= 0.f && d < 1.8f && was < 4.f && !just_shot(SHOT_MS) && t - g_onfoot > 700 && !(g_lastcar && t - g_lastcar < 700)) { g_near[j].go = 1; g_near[j].t = t; if (throw_car(c, mine) > 0) { g_near[j].go = 0; g_lastcar = t ? t : 1; } }
    }
    FOLLOWED();
    return g_refused != before ? -1 : 0;
}
static void motion_forget(void) { memset(&g_mo, 0, sizeof g_mo); memset(g_fly, 0, sizeof g_fly); memset(g_near, 0, sizeof g_near); memset(g_toss, 0, sizeof g_toss); g_nfolk = 0; g_shotseen = 0; g_shotwas = 0; g_onfoot = g_lastcar = 0; }
