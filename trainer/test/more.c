/* part of test.c: the switches of more.h, the random car and the places */
#define G4(a) g4(a)
static float mult(int i, int k) { return gf(f_dmg[i] + 0xE0 + 12 * k); }
static float spd(int i, int s, int k) { return gf(f_run4[i] + 0x14 * s + 4 * k); }
static uint8_t r8(uint8_t v, unsigned n) { n &= 7; return (uint8_t)(v << n | v >> ((8 - n) & 7)); }
static uint8_t flagsof(int i, int pair) { const uint8_t *p = f_at(f_trick[i] + 0x108 + 2 * pair), k = r8(p[1], 7); return r8(r8((uint8_t)(p[0] ^ k), 4), (k & 3) + 1); }
static int near(float a, float b) { return a > b - .01f && a < b + .01f; }
static void where(uint64_t at, float *w) { float p[4]; int16_t q[2]; memcpy(p, f_at(at), 16); memcpy(q, p + 3, 4); w[0] = p[0] + 32.f * q[0]; w[1] = p[1] + 32.f * q[1]; w[2] = p[2]; }
static int range_is(int g, float y) { for (int i = 0; i < RANGES; i++) if (!near(gf(f_range[g][i] + 0x24), y) || !near(gf(f_range[g][i] + 0x10), y > 0.f ? -1.f : 0.f)) return 0; return 1; }
static void park(int keep);
static void two_used(void) { fresh(); park(1); for (int n = 0; n < 2; n++) { OK(!core_spawn()); run(1500); park(0); } } /* both kinds with a body have come up */
static void said(char *n) { const char *p = strstr(st(), "\"note\":\""); n[0] = 0; if (p) { if (strstr(p, "In front of you: ") != p + 8) printf("  note: %.90s\n", p); else sscanf(p + 25, "%63[^.\"]", n); } }
static uint8_t spot[CARS + 2][16]; static void park(int keep) { for (int i = 0; i < CARS + 2; i++) { uint8_t *p = f_at((i < CARS ? f_car[i] : f_bare[i - CARS]) + 0x70); if (keep) memcpy(spot[i], p, 16); else if (i < CARS || f_binst[i - CARS]) memcpy(p, spot[i], 16); } } /* cars that have a body go back to where they stood */
static void p_mark(uint64_t c) { s4(c + 0xF8, g4(c + 0xF8) + 0x100); }
static void third(void) {
    unsigned w; float a[3], b[3];
    /* police ignore: both characters, the other bits stay, and a bit that was there before stays as well */
    fresh(); s4(f_wanted[0] + 0x10, 0x100); s4(f_wanted[1] + 0x10, 0x40000); OK(!core_switch("ignore", 1)); OK(G4(f_wanted[0] + 0x10) == 0xFD40910 && G4(f_wanted[1] + 0x10) == 0xFD40810); OK(*f_at(f_wanted[0] + 0x5DB0) == 1);
    OK(G4(f_score[0] - 0x14C + 0x84) == 1 && *f_at(f_locks[0]) == 0x2A && G4(f_score[1] - 0x14C + 0x84) == 2 && *f_at(f_locks[1]) == 0x11 && *f_at(f_locks[1] + 1) == 0x2A && G4(f_locks[1] + 0x10) == 77); w = f_writes; run(1500); OK(f_writes == w);
    s4(f_wanted[0] + 0x10, 0x100); s4(f_law, 0x60000 | 17); run(600); OK(G4(f_wanted[0] + 0x10) == 0xFD40910); OK(G4(f_law) == 0x1FFFF); f_play(1); run(600); OK(!core_switch("ignore", 0)); OK(G4(f_wanted[0] + 0x10) == 0x100 && G4(f_wanted[1] + 0x10) == 0x40000); OK(*f_at(f_wanted[0] + 0x5DB0) == 0);
    OK(G4(f_score[0] - 0x14C + 0x84) == 0 && *f_at(f_locks[0]) == 0x80 && G4(f_score[1] - 0x14C + 0x84) == 1 && *f_at(f_locks[1]) == 0x11 && *f_at(f_locks[1] + 1) == 0x80);
    fresh(); s4(f_score[0] - 0x14C + 0x84, 9); s4(f_score[1] - 0x14C + 0x84, 9); OK(core_switch("ignore", 1) == -1); OK(*f_at(f_locks[0]) == 0x80 && *f_at(f_locks[1] + 1) == 0x80); /* a count that does not fit: hands off */
    fresh(); s4(f_wanted[0] + 0x10, 0x90000000u); OK(core_switch("ignore", 1) == -1); OK(!core_any_on()); OK(f_writes == 0);
    /* one-hit: what is done, not what is taken; the one who is not played any more gets his own back */
    fresh(); sf(f_dmg[0] + 0xE0 + 12 * 4, 1.25f); OK(!core_switch("onehit", 1)); for (int k = 0; k < 19; k++) OK(mult(0, k) == 100.f && gf(f_dmg[0] + 0xE4 + 12 * k) == 1.f); OK(mult(1, 3) == 1.f); w = f_writes; run(3000); OK(f_writes == w);
    sf(f_dmg[0] + 0xE0, 1.5f); run(1000); OK(mult(0, 0) == 100.f); f_play(1); run(3000); OK(mult(1, 0) == 100.f && mult(0, 0) == 1.5f && mult(0, 4) == 1.25f && mult(0, 5) == 1.f); OK(!core_switch("onehit", 0)); for (int k = 0; k < 19; k++) OK(mult(1, k) == 1.f);
    fresh(); s4(f_dmg[0] + 0x38, 77); OK(core_switch("onehit", 1) == -1); OK(f_writes == 0); fresh(); sf(f_dmg[0] + 0xE0 + 12 * 18, -3.f); OK(core_switch("onehit", 1) == -1); OK(f_writes == 0);
    fresh(); OK(!core_switch("onehit", 1)); f_refuse = 6; OK(core_switch("onehit", 0) == -1); f_refuse = 0; run(3000); for (int k = 0; k < 19; k++) OK(mult(0, k) == 1.f); /* could not be put back at once: later */
    fresh(); f_failone = 7; OK(core_switch("onehit", 1) == -1); for (int k = 0; k < 19; k++) OK(mult(0, k) == 1.f); /* one refused: all of it goes back */
    /* running: only the two fast speeds, never above the limit, and the game's newest numbers come back */
    fresh(); OK(!core_switch("fast", 1)); OK(near(spd(0, 0, 0), .65f) && near(spd(0, 0, 1), 1.81f) && near(spd(0, 0, 2), 7.2f) && near(spd(0, 0, 3), 17.4f) && near(spd(0, 1, 0), 1.66f) && near(spd(0, 1, 1), 2.26f) && near(spd(0, 1, 2), 16.68f) && near(spd(0, 1, 3), 20.f)); w = f_writes; run(2000); OK(f_writes == w);
    sf(f_run4[0] + 0x14 + 8, 2.66f); sf(f_run4[0] + 0x14 + 12, 5.364f); run(100); OK(near(spd(0, 1, 2), 7.98f) && near(spd(0, 1, 3), 16.092f)); OK(!core_switch("fast", 0)); OK(near(spd(0, 1, 2), 2.66f) && near(spd(0, 1, 3), 5.364f) && near(spd(0, 0, 3), 5.8f));
    fresh(); OK(!core_switch("fast", 1)); f_play(1); run(3000); OK(near(spd(0, 1, 3), 7.06f) && near(spd(1, 1, 3), 20.f)); s4(f_run4[1] + 16, 5); run(200); OK(!core_switch("fast", 0)); OK(near(spd(1, 1, 3), 7.06f));
    /* super jump: one bit, key and the other pair unchanged */
    fresh(); OK(flagsof(0, 0) == 0xFF && flagsof(0, 1) == 0xFF && flagsof(1, 1) == 0xFF); { const uint8_t k = *f_at(f_trick[0] + 0x10B); OK(!core_switch("jump", 1)); OK(flagsof(0, 1) == 0xF7 && flagsof(0, 0) == 0xFF && *f_at(f_trick[0] + 0x10B) == k); } w = f_writes; run(2000); OK(f_writes == w);
    f_play(1); run(3000); OK(flagsof(1, 1) == 0xF7); OK(!core_switch("jump", 0)); OK(flagsof(0, 1) == 0xFF && flagsof(1, 1) == 0xFF); fresh(); *f_at(f_trick[0] + 0x10A) ^= 0x81; if (flagsof(0, 1) < 0xF0) { OK(core_switch("jump", 1) == -1); OK(f_writes == 0); }
    for (unsigned v = 0; v < 256; v++) { fresh(); *f_at(f_trick[0] + 0x10A) = (uint8_t)v; const uint8_t is = flagsof(0, 1); const int r = core_switch("jump", 1); OK(r == (is < 0xF0 ? -1 : 0)); if (!r) { OK(flagsof(0, 1) == (is & 0xF7)); core_switch("jump", 0); } OK(flagsof(0, 1) == is); }
    /* accuracy: the gun in the hand, and only that one */
    fresh(); OK(!core_switch("aim", 1)); OK(gf(f_aim[0] + 0x20) == 0.f && gf(f_aim[0] + 0x4C) == 0.f && gf(f_aim[0] + 0x64) == 7.f && gf(f_aim[1] + 0x20) == 2.5f); f_holds(0, 2); run(500); OK(gf(f_aim[0] + 0x20) == 2.5f && gf(f_aim[0] + 0x4C) == 1.f && gf(f_aim[2] + 0x20) == 0.f);
    f_holds(0, -1); run(500); OK(gf(f_aim[2] + 0x20) == 2.5f); f_holds(0, 1); run(500); OK(!core_switch("aim", 0)); for (int g = 0; g < GUNS; g++) OK(gf(f_aim[g] + 0x20) == 2.5f && gf(f_aim[g] + 0x4C) == 1.f);
    /* recoil: found by looking, both entries of the gun, the limits of the kick stay */
    fresh(); OK(!core_switch("recoil", 1)); for (int i = 0; i < 400 && !range_is(0, 0.f); i++) run(25); OK(range_is(0, 0.f) && range_is(1, 2.f) && range_is(2, 2.f)); OK(HAS("\"note\":\"\"")); w = f_writes; run(2000); OK(f_writes == w); f_holds(0, 2); run(600); OK(range_is(2, 0.f)); f_play(1); run(3000); OK(range_is(1, 0.f));
    f_refuse = 6; OK(core_switch("recoil", 0) == -1); f_refuse = 0; run(3000); for (int g = 0; g < GUNS; g++) OK(range_is(g, 2.f));
    fresh(); s4(f_rlist, 5); OK(!core_switch("recoil", 1)); OK(HAS("Looking for the recoil data")); for (int i = 0; i < 20000 && core_any_on(); i++) run(25); OK(!core_any_on()); OK(HAS("was not found")); OK(f_writes == 0);
    /* rapid fire: only the wait after a shot */
    fresh(); sf(f_shot[0], .44f); OK(!core_switch("rapid", 1)); OK(gf(f_shot[0]) == 0.f); sf(f_shot[0], .3f); run(25); OK(gf(f_shot[0]) == 0.f); sf(f_shot[0], -1.f); run(100); OK(gf(f_shot[0]) == -1.f); sf(f_shot[1], .3f); run(100); OK(gf(f_shot[1]) == .3f); OK(!core_switch("rapid", 0)); sf(f_shot[0], .44f); run(100); OK(gf(f_shot[0]) == .44f);
    /* a random car: parked, drivable, from nearby; it ends up in front of the player, level, and can be opened */
    fresh(); where(f_pinst[0] + 0x80, a); OK(!core_spawn()); OK(core_busy()); OK(HAS("\"moving\":true")); OK(HAS("In front of you: ")); OK(core_spawn() == -1); int got = -1; for (int i = 0; i < CARS; i++) { where(f_inst[i] + 0x80, b); if (near(b[0], a[0]) && near(b[1], a[1] + 6.5f) && near(b[2], a[2] + .7f)) got = i; } OK(got == 1 || got == 3 || got == 5);
    if (got >= 0) { where(f_car[got] + 0x70, b); OK(near(b[1], a[1] + 6.5f)); OK(near(gf(f_inst[got] + 0x94), a[1] + 6.5f)); } run(1500); OK(!core_busy()); if (got >= 0) OK(G4(f_lock[got] + 0xF4C) == 1); w = f_writes; run(2000); OK(f_writes == w);
    { int seen = 0; for (int n = 0; n < 60; n++) { fresh(); f_clock += 37 * (unsigned)n; if (!core_spawn()) for (int i = 0; i < CARS; i++) { where(f_inst[i] + 0x80, b); if (near(b[1], a[1] + 6.5f)) seen |= 1 << i; } } OK(seen == ((1 << 1) | (1 << 3) | (1 << 5))); }
    fresh(); { uint64_t rows; memcpy(&rows, f_at(BASE + 0xDBF7FD0), 8); static const int nr[5] = {51, 300, 10, 400, 401}; const uint16_t one = 1; for (int i = 0; i < 5; i++) memcpy(f_at(rows + (nr[i] * 51 + 0x11) * 2), &one, 2); } OK(core_spawn() == -1); OK(HAS("No free parked car")); OK(f_writes == 0); /* somebody in every one of them */
    fresh(); f_drive(0); { uint64_t k; memcpy(&k, f_at(f_inst[0] + 0x20), 8); OK(k == f_solv[0]); } OK(!core_spawn()); run(2000); OK(!core_busy());
    /* cars without a body: after the others, given one by the game once they are close, else put back; three failures and they are left alone */
    { char n1[64] = "", n2[64]; int again = 0, bare = -1; fresh(); park(1); where(f_pinst[0] + 0x80, a);
      for (int n = 0; n < 2; n++) { OK(!core_spawn()); OK(HAS("In front of you: ")); said(n2); again += !strcmp(n1, n2); strcpy(n1, n2); run(1500); OK(!core_busy()); } OK(!again); /* two kinds with a body, each once */
      OK(!core_spawn()); OK(HAS("Bringing you a ")); for (int i = 0; i < BARES; i++) { where(f_bare[i] + 0x70, b); if (near(b[0], a[0]) && near(b[1], a[1] + 6.5f)) bare = i; } OK(bare == 0 || bare == 1); w = f_writes; run(1000); OK(core_busy()); OK(f_writes == w);
      f_give(bare); run(25); OK(HAS("In front of you: ")); run(1500); OK(!core_busy()); where(f_binst[bare] + 0x80, b); OK(near(b[1], a[1] + 6.5f) && near(b[2], a[2] + .7f)); w = f_writes; run(2000); OK(f_writes == w);
      /* now that it works they are mixed in, and no kind comes twice in a row */
      n1[0] = 0; f_give(!bare); park(0); for (int n = 0; n < 8; n++) { OK(!core_spawn()); said(n2); OK(strcmp(n1, n2)); strcpy(n1, n2); run(1500); OK(!core_busy()); park(0); }
      uint8_t old[2][0x40]; int asked = 0; two_used(); for (int i = 0; i < 2; i++) memcpy(old[i], f_at(f_bare[i] + 0x40), 0x40);
      for (int n = 0; n < 9; n++) { if (n == 5) { s4(g8(f_bare[0] + 0x20) + 0x68, 0x08852855); s4(g8(f_bare[1] + 0x20) + 0x68, 0x0AAA8B43); } OK(!core_spawn()); if (HAS("Bringing you a ")) { asked++; run(3900); OK(core_busy()); run(400); OK(!core_busy()); OK(HAS("did not load")); } else { run(1500); park(0); } for (int i = 0; i < 2; i++) OK(!memcmp(old[i], f_at(f_bare[i] + 0x40), 0x40)); } OK(asked == 3);
      for (int n = 0; n < 12; n++) { two_used(); OK(!core_spawn()); OK(HAS("Bringing")); int i = 0; where(f_bare[0] + 0x70, b); if (!near(b[1], a[1] + 6.5f)) i = 1; p_mark(f_bare[i]); w = f_writes; run(6000); OK(!core_busy()); OK(f_writes == w); }
      two_used(); f_refuse = 6; OK(core_spawn() == -1); OK(!core_busy()); f_refuse = 0; } /* another car by now: not touched again */
    /* places: only in a car, held, let go, and back again */
    fresh(); { const unsigned said = core_notes(); OK(core_go(0) == -1); OK(core_notes() == said + 1); OK(core_go(99) == -1); OK(core_notes() == said + 1); } OK(HAS("Get in a car first")); OK(f_writes == 0); f_drive(0); OK(core_go(11) == -1); OK(core_go(12) == -1 && core_go(-1) == -1); where(f_inst[0] + 0x80, a); OK(!core_go(0)); OK(core_go(1) == -1); run(3000); where(f_inst[0] + 0x80, b); OK(near(b[0], 1819.2f) && near(b[1], 919.1f) && near(b[2], 4.f)); OK(gf(f_solv[0] + 0xD0) == 0.f && G4(f_solv[0] + 0x10) == 0); OK(core_busy()); run(12000); OK(!core_busy()); OK(HAS("You are at: Ocean Beach")); w = f_writes; run(3000); OK(f_writes == w);
    OK(!core_go(11)); run(15000); where(f_inst[0] + 0x80, b); OK(near(b[0], a[0]) && near(b[1], a[1])); OK(HAS("where you were")); for (int n = 0; n < 10; n++) { OK(!core_go(n)); run(13000); OK(!core_busy()); } OK(!core_go(10)); run(13000); OK(HAS("You are at: "));
    fresh(); f_drive(0); where(f_inst[0] + 0x80, a); OK(!core_go(3)); for (int i = 0; i < 4000 && core_busy(); i++) { run(25); if (!HAS("did not load")) { where(f_inst[0] + 0x80, b); b[2] -= 1.f; sf(f_inst[0] + 0x88, b[2]); } } OK(!core_busy()); OK(HAS("going back")); where(f_inst[0] + 0x80, b); OK(near(b[0], a[0]) && near(b[1], a[1])); /* no ground there */
    fresh(); f_drive(0); OK(!core_go(3)); f_drive(-1); w = f_writes; run(3000); OK(f_writes == w); run(20000); OK(!core_busy()); fresh(); f_drive(0); f_refuse = 6; OK(core_go(2) == -1); OK(!core_busy()); OK(core_spawn() == -1); OK(!core_busy()); f_refuse = 0;
    fresh(); f_drive(1); OK(core_go(2) == -1); OK(HAS("holds your car still")); OK(f_writes == 0); OK(!core_spawn()); run(2000); OK(!core_busy()); /* a car without a live body cannot be moved */
}
