#include "fake.h"
#include "../src/core.h"
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
static int fails, checks;
#define OK(c) do { checks++; if (!(c)) { fails++; printf("FAILED line %d: %s\n", __LINE__, #c); } } while (0)
static char s[4096];
static const char *st(void) { int l = core_state(s, sizeof s); OK(l > 0 && l < (int)sizeof s && s[l - 1] == '}'); return s; }
static void run(int ms) { for (int i = 0; i < ms; i += 25) { f_clock += 25; core_tick(); } }
static uint32_t g4(uint64_t a) { uint32_t v; memcpy(&v, f_at(a), 4); return v; }
static float gf(uint64_t a) { float v; memcpy(&v, f_at(a), 4); return v; }
static void s4(uint64_t a, uint32_t v) { memcpy(f_at(a), &v, 4); }
static void sf(uint64_t a, float v) { memcpy(f_at(a), &v, 4); }
#define HAS(t) (strstr(st(), t) != NULL)
static void fresh(void) { core_all_off(NULL); f_run = 1; f_refuse = 0; f_pid++; f_build(); f_clock += 5000; st(); f_writes = f_nlog = 0; }
static int allowed(uint64_t a) { /* the only fields that may ever change */
    for (int i = 0; i < 2; i++) if (a == f_block[i] + 0xD0 || a == f_block[i] + 0x150 || a == f_dmg[i] + 0xC) return 1;
    for (int i = 0; i < OTHERS; i++) { if (a == f_oblock[i] + 0xD0 || a == f_oblock[i] + 0x150) return 1; if (f_loose[i] && a == f_loose[i] + 0xD0) return 1; for (int j = 0; j < 21 && f_loose[i]; j++) if (a == f_limb[i][j] + 0xD0) return 1; }
    for (int i = 0; i < 2; i++) {
        if (a == f_dflag[i] + 0x10 || a == f_inv[i] + 0x44E || a == f_pedc[i] + 0x15D5 || (a >= f_wanted[i] + 0x5680 && a < f_wanted[i] + 0x5F80 + 3 * 0x2290) || a == f_score[i] || a == f_score[i] + 4 || a == f_rec[i] + 4 || a == f_attr[i] + 0x50) return 1;
    }
    for (int i = 0; i < 2; i++) if (a == f_strec[i] + 4 || a == f_star[i] + 0x50 || a == f_forec[i] + 4 || a == f_foc[i] + 8 + 0x50 || a == f_foc[i] + 0xBC || a == f_money[i]) return 1;
    for (int i = 0; i < 2; i++) if ((a >= f_wanted[i] + 0x10 && a < f_wanted[i] + 0x14) || a == f_score[i] - 0x14C + 0x84 || (a >= f_locks[i] && a < f_locks[i] + 2 * 0x90) || (a >= f_dmg[i] + 0xE0 && a < f_dmg[i] + 0xE0 + 228 && (a - f_dmg[i] - 0xE0) % 12 == 0) || a == f_run4[i] + 8 || a == f_run4[i] + 12 || a == f_run4[i] + 0x1C || a == f_run4[i] + 0x20 || a == f_trick[i] + 0x10A || a == f_shot[i]) return 1;
    for (int g = 0; g < GUNS; g++) { if (a == f_aim[g] + 0x20 || a == f_aim[g] + 0x4C) return 1; for (int k = 0; k < RANGES; k++) if (a >= f_range[g][k] + 0x10 && a < f_range[g][k] + 0x30) return 1; }
    for (int i = 0; i < CARS; i++) if ((a >= f_car[i] + 0x40 && a < f_car[i] + 0x80) || (a >= f_inst[i] + 0x50 && a < f_inst[i] + 0xA0) || (f_solv[i] && (a == f_solv[i] + 0x10 || (a >= f_solv[i] + 0xD0 && a < f_solv[i] + 0xF0) || (a >= f_solv[i] + 0x150 && a < f_solv[i] + 0x190)))) return 1;
    for (int i = 0; i < 2; i++) if ((a >= f_bare[i] + 0x40 && a < f_bare[i] + 0x80) || (f_binst[i] && a >= f_binst[i] + 0x50 && a < f_binst[i] + 0xA0)) return 1;
    for (int i = 0; i < CARS; i++) if (a == f_body[i] + 0x274 || a == f_k32[i] + 0x10 || a == f_k32[i] + 0x11 || a == f_eng[i] + 0xA4 || a == f_eng[i] + 0xD4 || a == f_eng[i] + 0x11 || a == f_lock[i] + 0xF4C || a == f_tabat(i)) return 1;
    if (a >= f_cpool && a < f_cpool + 1200 * 0x28 && ((a - f_cpool) % 0x28 == 0x10 || (a - f_cpool) % 0x28 == 8)) return 1;
    if (a >= f_rows && a < f_rows + 0x8B0 * 10 && ((a - f_rows) % 0x8B0 == 0x10 || (a - f_rows) % 0x8B0 == 0x12 || (a - f_rows) % 0x8B0 == 0x68 || (a - f_rows) % 0x8B0 == 0x70)) return 1;
    return a == f_law || a == f_mgr + 0x17C || a == f_mgr + 0x194 || a == BASE + 0xAF0C4C0 || a == BASE + 0xDC08A30 || a == BASE + 0xDC08A38;
}
static const char *const ALL[] = {"god", "ammo", "wanted", "profile", "stamina", "focus", "car", "fuel", "nitro", "unlock", "clock", "relation", "ignore", "onehit", "fast", "jump", "aim", "recoil", "rapid", "fling", "launch"};
#define NALL ((unsigned)(sizeof ALL / sizeof *ALL))
static uint16_t g2(uint64_t a) { uint16_t v; memcpy(&v, f_at(a), 2); return v; }
static uint64_t g8(uint64_t a) { uint64_t v; memcpy(&v, f_at(a), 8); return v; }
#define FLAG(i) g4(f_cflag[i] + 0x10)
static void more(void) {
    unsigned w;
    /* what the page shows, on foot and in a car, without a single write */
    fresh(); OK(HAS("\"tank\":null")); OK(HAS("\"in_car\":false")); OK(HAS("\"cash\":742.0")); OK(HAS("\"time\":\"21:14\"")); OK(HAS("\"rel\":65.0")); OK(HAS("\"rel_locked\":false"));
    f_drive(0); OK(HAS("\"tank\":33.3")); OK(HAS("\"nitro_now\":50.0")); OK(HAS("\"in_car\":true")); f_drive(1); OK(HAS("\"nitro_now\":null")); f_play(1); OK(HAS("\"cash\":743.0")); OK(f_writes == 0);
    /* stamina and the focus meter */
    fresh(); f_put(f_star[0], f_strec[0], 2.f); OK(!core_switch("stamina", 1)); OK(f_get(f_strec[0]) > 25.9f); w = f_writes; run(1000); OK(f_writes == w); f_put(f_star[0], f_strec[0], 0.f); run(150); OK(f_get(f_strec[0]) > 25.9f); f_put(f_star[1], f_strec[1], 1.f); f_play(1); run(1000); OK(f_get(f_strec[1]) > 25.9f);
    OK(!core_switch("stamina", 0)); f_put(f_star[1], f_strec[1], 3.f); run(1000); OK(f_get(f_strec[1]) < 3.1f);
    fresh(); f_put(f_foc[0] + 8, f_forec[0], 0.f); OK(!core_switch("focus", 1)); OK(f_get(f_forec[0]) > 9.9f); OK(*f_at(f_foc[0] + 0xBC) == 1); s4(f_foc[0], 5); run(500); OK(core_switch("focus", 1) == -1);
    /* cars: near ones and the one that is driven, not the far ones, and not what the game marked itself */
    fresh(); OK(!core_switch("car", 1)); OK(FLAG(0) == 0x413 && FLAG(1) == 0x10 && FLAG(3) == 4 && FLAG(4) == 0 && FLAG(5) == 0x10); w = f_writes; run(2000); OK(f_writes == w); f_drive(0); run(500); OK(HAS("\"car_safe\":true"));
    sf(f_rows + 0x8B0 * 6 + 0x68, .3f); sf(f_rows + 0x8B0 * 6 + 0x6C, .25f); sf(f_rows + 0x8B0 * 6 + 0x70, .2f); run(1500); OK(gf(f_rows + 0x8B0 * 6 + 0x68) == 0.f && gf(f_rows + 0x8B0 * 6 + 0x6C) == .25f && gf(f_rows + 0x8B0 * 6 + 0x70) == 0.f);
    OK(!core_switch("car", 0)); OK(FLAG(0) == 0x403 && FLAG(1) == 0 && FLAG(3) == 4 && FLAG(4) == 0 && FLAG(5) == 0x10); OK(HAS("\"car_safe\":false"));
    /* no dents, tyres, wheels and lights: only the car being driven, and all of it as it was afterwards */
#define SKIN(i, d, m, t) (gf(f_body[i] + 0x274) == (d) && g4(f_body[i] + 0x574) == (m) && g4(f_k32[i] + 0x10) == (t))
    fresh(); OK(!core_switch("car", 1)); OK(SKIN(0, 1.f, 5, 0x40)); f_drive(0); run(1500); OK(SKIN(0, .001f, 5, 0x460)); OK(SKIN(2, 1.f, 5, 0x40)); OK(g4(f_rows + 0x8B0 * 6 + 0x10) == 0x3020F4); w = f_writes; run(2000); OK(f_writes == w);
    sf(f_body[0] + 0x274, 1.f); run(200); OK(SKIN(0, .001f, 5, 0x460)); f_drive(-1); run(500); OK(SKIN(0, .001f, 5, 0x460)); f_drive(1); run(1500); OK(SKIN(0, 1.f, 5, 0x40)); OK(g4(f_rows + 0x8B0 * 6 + 0x10) == 0x20FE); OK(SKIN(1, .001f, 2, 0x460));
    OK(!core_switch("car", 0)); OK(SKIN(1, 1.f, 2, 0x460)); f_drive(0); OK(!core_switch("car", 1)); run(1500); OK(!core_switch("car", 0)); OK(SKIN(0, 1.f, 5, 0x40)); OK(g4(f_rows + 0x8B0 * 6 + 0x10) == 0x20FE);
    /* one out of traffic gets the empty record of the farthest parked car, table and owner together */
    fresh(); f_drive(2); OK(!core_switch("car", 1)); OK(g2(f_tabat(2)) == 230 && g2(f_tabat(4)) == 0xFFFF); OK(g8(f_cflag[4] + 8) == f_car[2] && FLAG(4) == 0x10); OK(HAS("\"car_safe\":true")); w = f_writes; run(2000); OK(f_writes == w); OK(!core_switch("car", 0)); OK(FLAG(4) == 0); OK(g2(f_tabat(2)) == 230);
    fresh(); f_drive(2); f_refuse = 6; OK(core_switch("car", 1) == -1); f_refuse = 0; OK(g2(f_tabat(2)) == 0xFFFF && g2(f_tabat(4)) == 230 && g8(f_cflag[4] + 8) == f_car[4]);
    for (int n = 0; n < 8; n++) { /* one refused write anywhere in between: all of it or nothing */
        fresh(); f_drive(2); f_failone = n; core_switch("car", 1); f_failone = -1;
        const int lent = g2(f_tabat(2)) == 230 && g2(f_tabat(4)) == 0xFFFF && g8(f_cflag[4] + 8) == f_car[2], not = g2(f_tabat(2)) == 0xFFFF && g2(f_tabat(4)) == 230 && g8(f_cflag[4] + 8) == f_car[4] && !(FLAG(4) & 0x10); OK(lent || not); OK(lent == (n < 2 || n > 5)); /* the first two are the marks of parked cars */
        run(3000); core_switch("car", 0); run(3000); OK(FLAG(0) == 0x403 && FLAG(1) == 0 && FLAG(4) == 0);
    }
    /* switched off while a save loads: put back as soon as there is a character again */
    fresh(); OK(!core_switch("car", 1)); OK(!core_switch("clock", 1)); s4(BASE + 0xDBF8000, 0); s4(BASE + 0xDBF8004, 0); run(500); OK(core_switch("car", 0) == -1); OK(core_switch("clock", 0) == -1); OK(g4(BASE + 0xAF0C4C0) == 2000000000u); f_play(0); run(3000); OK(g4(BASE + 0xAF0C4C0) == 5000); OK(FLAG(0) == 0x403 && FLAG(1) == 0); w = f_writes; run(3000); OK(f_writes == w);
    /* fuel */
    fresh(); f_drive(0); OK(!core_switch("fuel", 1)); OK(gf(f_eng[0] + 0xD4) == 60.f); OK(gf(f_eng[0] + 0xD8) == 3.f); sf(f_eng[0] + 0xD4, 59.f); run(1000); OK(gf(f_eng[0] + 0xD4) == 60.f); OK(HAS("\"tank\":100.0")); OK(gf(f_eng[1] + 0xD4) == 20.f); f_drive(-1); run(1000); OK(HAS("\"tank\":null")); f_drive(1); run(1000); OK(gf(f_eng[1] + 0xD4) == 60.f);
    fresh(); f_drive(0); { const uint64_t e = f_eng[3] + 0xD0; memcpy(f_at(f_eng[0] + 0xC8), &e, 8); } OK(!core_switch("fuel", 1)); run(1000); OK(f_writes == 0); /* a tank that is not in the car itself is not touched */
    /* nitro: lasts ten times as long, fills four times as fast, never above full, nothing without a kit */
    fresh(); f_drive(0); sf(f_eng[0] + 0xA4, .8f); OK(!core_switch("nitro", 1)); s4(f_eng[0] + 0xAC, 1); for (int i = 0; i < 20; i++) { sf(f_eng[0] + 0xA4, gf(f_eng[0] + 0xA4) - .01f); run(25); } OK(gf(f_eng[0] + 0xA4) > .775f && gf(f_eng[0] + 0xA4) < .785f);
    s4(f_eng[0] + 0xAC, 0); run(25); for (int i = 0; i < 4; i++) { sf(f_eng[0] + 0xA4, gf(f_eng[0] + 0xA4) + .01f); run(25); } OK(gf(f_eng[0] + 0xA4) > .93f && gf(f_eng[0] + 0xA4) < .95f); for (int i = 0; i < 3; i++) { sf(f_eng[0] + 0xA4, gf(f_eng[0] + 0xA4) + .01f); run(25); } OK(gf(f_eng[0] + 0xA4) <= 1.02f); f_drive(1); w = f_writes; run(1000); OK(f_writes == w);
    /* locked cars: only near ones, and not the one the player is in */
    fresh(); OK(!core_switch("unlock", 1)); OK(g4(f_lock[0] + 0xF4C) == 1 && g4(f_lock[2] + 0xF4C) == 1 && g4(f_lock[3] + 0xF4C) == 3 && g4(f_lock[5] + 0xF4C) == 3); OK(*f_at(f_eng[0] + 0x11) == 0x41 && *f_at(f_eng[3] + 0x11) == 0x71); w = f_writes; run(1500); OK(f_writes == w); f_drive(0); s4(f_lock[0] + 0xF4C, 3); run(1000); OK(g4(f_lock[0] + 0xF4C) == 3);
    /* the clock */
    fresh(); OK(!core_time(6)); OK(HAS("\"time\":\"06:00\"")); OK(g4(BASE + 0xDC08A20) == 4 && g4(BASE + 0xDC08A24) == 31 && g4(BASE + 0xDC08A2C) == 2026); OK(core_time(24) == -1 && core_time(-1) == -1); s4(BASE + 0xAF0C4C0, 4000); OK(!core_switch("clock", 1)); OK(g4(BASE + 0xAF0C4C0) == 2000000000u); w = f_writes; run(3000); OK(f_writes == w); OK(!core_time(12)); OK(!core_switch("clock", 0)); OK(g4(BASE + 0xAF0C4C0) == 4000);
    fresh(); s4(BASE + 0xDC08A30, 77); OK(HAS("\"time\":null")); OK(core_time(6) == -1); OK(f_writes == 0); s4(BASE + 0xAF0C4BC, 0); OK(core_switch("clock", 1) == -1); OK(f_writes == 0);
    fresh(); f_pid++; s4(BASE + 0xAF0C4C0, 2000000000u); f_clock += 5000; OK(HAS("\"clock\":1")); OK(!core_switch("clock", 0)); OK(g4(BASE + 0xAF0C4C0) == 5000); /* left stopped by a trainer before this one */
    /* relationship */
    fresh(); OK(!core_switch("relation", 1)); OK(g4(f_mgr + 0x17C) == 100 && g4(f_mgr + 0x194) == 3); s4(f_mgr + 0x17C, 40); s4(f_mgr + 0x194, 1); run(1500); OK(g4(f_mgr + 0x17C) == 100 && g4(f_mgr + 0x194) == 3); OK(!core_switch("relation", 0));
    fresh(); *f_at(f_mgr + 0x191) = 1; OK(!core_switch("relation", 1)); OK(HAS("\"rel_locked\":true")); fresh(); s4(f_mgr + 0x188, 60); OK(!core_switch("relation", 1)); run(1500); OK(f_writes == 0); fresh(); s4(f_mgr + 0x188, 90); OK(!core_switch("relation", 1)); OK(g4(f_mgr + 0x17C) == 90 && g4(f_mgr + 0x194) == 3);
    /* cash: up to 20000, never less than there is, nothing while the pocket is empty */
    fresh(); OK(!core_cash()); OK(g8(f_money[0]) == 20000 && g8(f_money[1]) == 743); s4(f_money[0], 45000); w = f_writes; OK(!core_cash()); OK(f_writes == w && g8(f_money[0]) == 45000); s4(f_box[0] + 16, 0); OK(HAS("\"cash\":0.0")); OK(core_cash() == -1); OK(HAS("pocket is empty")); s4(f_box[0] + 0x40, 1); OK(HAS("\"cash\":null")); OK(core_cash() == -1);
}
#include "more.c"
#include "motion.c"
int main(void) {
    f_run = 0; OK(HAS("\"state\":\"closed\"")); OK(core_switch("god", 1) == -1); OK(core_heal() == -1);
    f_run = 1; f_build(); f_clock += 1000; memset(f_at(BASE + 0xA2A8638), 0, 8); memset(f_at(BASE + 0xA2A8598), 0, 8); OK(HAS("\"state\":\"loading\""));
    f_clock += 1000; s4(BASE + 0xA2A8638, 77); OK(HAS("\"state\":\"version\"")); f_clock += 1000; OK(core_switch("wanted", 1) == -1); OK(f_writes == 0);
    f_build(); f_clock += 1000; memset(f_at(BASE + 0xDBF8000), 0, 8); OK(HAS("\"state\":\"waiting\"")); OK(HAS("\"you\":null"));
    /* reading only */
    fresh(); OK(HAS("\"state\":\"ready\"")); OK(HAS("\"hp\":250.0")); OK(HAS("\"hp_max\":250.0")); OK(HAS("\"jason\":-22.2") || HAS("\"jason\":-22.3")); OK(HAS("\"lucia\":-60.0")); OK(!HAS("\"partner\":null")); OK(HAS("\"ammo_live\":false"));
    s4(f_wanted[0] + 0x5EFC, 3); s4(f_wanted[0] + 0x5EF8, 1000); OK(HAS("\"stars\":3.0")); for (int i = 0; i < 400; i++) { run(50); st(); } OK(f_writes == 0); OK(core_writes() == 0);
    /* no damage */
    fresh(); OK(!core_switch("god", 1)); OK(*f_at(f_dflag[0] + 0x10) == 0x53 && *f_at(f_dflag[1] + 0x10) == 0x53); OK(HAS("\"protected\":true")); unsigned w = f_writes; run(2000); OK(f_writes == w);
    *f_at(f_dflag[0] + 0x10) = 0x43; run(200); OK(*f_at(f_dflag[0] + 0x10) == 0x53); f_play(1); run(3000); OK(HAS("\"god\":1")); OK(!core_switch("god", 0)); OK(*f_at(f_dflag[0] + 0x10) == 0x43 && *f_at(f_dflag[1] + 0x10) == 0x43);
    /* ammo, also after changing character; what was there before stays */
    fresh(); OK(!core_switch("ammo", 1)); OK((*f_at(f_inv[0] + 0x44E) & 1) && (*f_at(f_pedc[0] + 0x15D5) & 8)); OK(!(*f_at(f_inv[1] + 0x44E) & 1)); f_play(1); run(1500); OK((*f_at(f_inv[1] + 0x44E) & 1) && (*f_at(f_pedc[1] + 0x15D5) & 8)); OK(HAS("\"ammo_live\":true"));
    OK(!core_switch("ammo", 0)); for (int i = 0; i < 2; i++) OK(!*f_at(f_inv[i] + 0x44E) && !*f_at(f_pedc[i] + 0x15D5));
    fresh(); *f_at(f_inv[0] + 0x44E) = 1; *f_at(f_pedc[0] + 0x15D5) = 0x28; OK(!core_switch("ammo", 1)); OK(!core_switch("ammo", 0)); OK(*f_at(f_inv[0] + 0x44E) == 1 && *f_at(f_pedc[0] + 0x15D5) == 0x28);
    fresh(); OK(!core_switch("ammo", 1)); f_play(1); OK(!core_switch("ammo", 0)); OK(!*f_at(f_inv[0] + 0x44E)); /* switched off right after a change of character */
    /* never wanted */
    fresh(); for (int i = 0; i < 2; i++) { s4(f_wanted[i] + 0x5EF8, 5000); s4(f_wanted[i] + 0x5EFC, 4); } s4(f_law, 0x60000 | 17); s4(f_wanted[0] + 0x56C0 + 0x1B0, 2); s4(f_wanted[0] + 0x56C0 + 0x1CC, 5000000 + 2100000); s4(f_wanted[0] + 0x5F80 + 0x10 + 0x64, 1); s4(f_wanted[0] + 0x5F80 + 0x10 + 0x38, 1); sf(f_wanted[0] + 0x5680, 11.5f); sf(f_wanted[0] + 0x5684, .7f);
    OK(!core_switch("wanted", 1)); run(1500); for (int i = 0; i < 2; i++) OK(!g4(f_wanted[i] + 0x5EF8) && !g4(f_wanted[i] + 0x5EFC)); OK(g4(f_law) == 0x1FFFF); OK(!g4(f_wanted[0] + 0x56C0 + 0x1B0) && !g4(f_wanted[0] + 0x56C0 + 0x1CC)); OK(!g4(f_wanted[0] + 0x5F80 + 0x10 + 0x64)); OK(gf(f_wanted[0] + 0x5680) == -1.f);
    w = f_writes; run(3000); OK(f_writes == w); s4(f_wanted[0] + 0x5EFC, 2); run(100); OK(!g4(f_wanted[0] + 0x5EFC)); s4(f_law, 0x60000 | 99); run(200); OK(g4(f_law) == (0x60000 | 99)); /* somebody else's event */
    OK(!core_switch("wanted", 0)); s4(f_wanted[0] + 0x5EFC, 2); run(500); OK(g4(f_wanted[0] + 0x5EFC) == 2);
    /* profiles */
    fresh(); OK(!core_switch("profile", 1)); OK(gf(f_score[0]) == 10.f && gf(f_score[1]) == 10.f); sf(f_score[1], -5.f); run(1500); OK(gf(f_score[1]) == 10.f); OK(!core_switch("profile", 0)); OK(gf(f_score[0]) == 10.f);
    /* health */
    fresh(); f_sethp(0, 40.f); f_sethp(1, 99.f); OK(HAS("\"hp\":40.0")); OK(!core_heal()); OK(f_hp(0) > 249.f && f_hp(1) > 249.f); f_sethp(0, 0.f); OK(core_heal() == -1); OK(f_hp(0) == 0.f);
    /* refused writes: switches itself off */
    fresh(); f_refuse = 6; OK(core_switch("god", 1) == -1); OK(!core_any_on()); f_refuse = 0; OK(!core_switch("profile", 1)); f_refuse = 6; sf(f_score[0], -50.f); run(60000); OK(!core_any_on()); OK(HAS("switched off (code 6)")); f_refuse = 0;
    more(); third(); motion_test();
    /* a new start of the game, and an unknown switch */
    fresh(); OK(!core_switch("god", 1)); OK(!core_switch("ammo", 1)); f_run = 0; run(500); OK(HAS("\"state\":\"closed\"")); f_run = 1; f_pid++; f_build(); f_clock += 1000; f_writes = 0; run(1500); OK(!core_any_on()); OK(HAS("started again")); OK(f_writes == 0); OK(core_switch("x", 1) == -2);
    /* every place written so far was one of the known fields; then the same on damaged memory: never a read of code, a write outside the pools, or a crash */
    fresh(); f_drive(2); for (unsigned i = 0; i < NALL; i++) OK(!core_switch(ALL[i], 1)); s4(f_wanted[0] + 0x5EFC, 5); f_sethp(0, 10.f); core_heal(); core_cash(); core_time(9); run(2000); for (unsigned i = 0; i < f_nlog && i < 4096; i++) OK(allowed(f_log[i])); OK(f_nlog > 5); OK(f_bad == 0);
    srand(7); unsigned stray = 0, all = 0;
    for (int r = 0; r < 1500; r++) {
        fresh(); f_drive(r % 7 - 1); if (r % 4 == 0) { f_alive(); f_run_ = 6.5f; f_drive(-1); if (r % 8) f_jump(); } if (r % 3 == 0) { f_fall(r % 3); f_hurt(r % 3, 10.f); f_kick(2, .1f); } for (unsigned i = 0; i < NALL; i++) if (i < 4 || r % 3) core_switch(ALL[i], 1);
        if (r % 5 == 1) core_spawn(); else if (r % 5 == 2) core_go(r % 12);
        for (int k = 0; k < 12; k++) {
            uint64_t a = rand() % 3 ? HEAP + ((unsigned)rand() % (3u << 20)) : (uint64_t[]){BASE + 0xDBF8000, BASE + 0xDC09288, BASE + 0xDC09298, BASE + 0xDC092B0, BASE + 0xE68C4DC, BASE + 0xE68C4E8, BASE + 0xE68C4F8, BASE + 0xC282B30, BASE + 0xCC90020, BASE + 0xDC08030, BASE + 0xDBF7FD0, BASE + 0xDBF7FE0, BASE + 0xE68C2B0, BASE + 0xE68C2C0, BASE + 0xE68C2A4}[rand() % 15];
            uint64_t v = rand() % 2 ? HEAP + ((unsigned)rand() % (3u << 20)) : ((uint64_t)rand() << 32 | (unsigned)rand()); memcpy(f_at(a), &v, 8);
        }
        f_nlog = 0; for (int i = 0; i < 2; i++) { s4(f_wanted[i] + 0x5EFC, 3); } run(1000); core_heal(); core_cash(); core_time(r % 24); st(); if (r % 2) core_all_off(NULL); for (unsigned i = 0; i < f_nlog && i < 4096; i++) { all++; if (!allowed(f_log[i])) stray++; }
    }
    OK(f_bad == 0); printf("damaged memory: 1500 rounds, %u writes, %u at an unexpected place, %u forbidden\n", all, stray, f_bad); OK(stray == 0);
    printf("%d checks, %d failed\n", checks, fails); return fails != 0;
}
