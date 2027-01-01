/* part of test.c: running, jumping, and what flies when it is hit (motion.h) */
static void live(int ms) { const uint64_t to = f_now() + (uint64_t)ms * 1000u; while (f_now() < to) { core_tick(); const int p = core_pause(); f_pass(p > 0 ? (unsigned)(p > 25 ? 25 : p) * 1000u : 20u); } }
static float fly_high(int ms) { float top = f_pos[2]; for (int i = 0; i < ms; i += 5) { live(5); if (f_pos[2] > top) top = f_pos[2]; } return top - 5.f; }
static int thrown(int i) { int n = 0; for (int j = 0; j < 21; j++) { const float x = gf(f_limb[i][j] + 0xD0), y = gf(f_limb[i][j] + 0xD4), z = gf(f_limb[i][j] + 0xD8), l = x * x + y * y; n += l > 18.f * 18.f && l < 24.f * 24.f && z > 2.f && x == gf(f_limb[i][0] + 0xD0); } return n; }
static float way(int i) { const float x = f_opos[i][0], y = f_opos[i][1] - (i == 0 ? 2.f : i == 1 ? 3.f : 90.f); return __builtin_sqrtf(x * x + y * y); }
static int lands(int i, float *top) { *top = 0.f; for (int k = 0; k < 1600; k++) { live(5); if (f_opos[i][2] - 5.f > *top) *top = f_opos[i][2] - 5.f; if (k > 200 && f_opos[i][2] <= 5.f) return 1; } return 0; }
static int car_up(int c) { const float x = gf(f_solv[c] + 0xD0), y = gf(f_solv[c] + 0xD4), l = x * x + y * y; return gf(f_solv[c] + 0xD8) > 16.f && l > 400.f && l < 625.f; }
static void motion_test(void) {
    unsigned w; float x, top;
    /* running: five times as far, walking stays, a wall is a wall, and off is off at once */
    fresh(); f_alive(); f_run_ = 6.5f; live(1000); OK(f_writes == 0); OK(!core_switch("fast", 1)); live(300); x = f_pos[0]; w = (unsigned)f_steps; f_mine = 0; live(2000); printf("  running: %.1f m in 2 s, %d of %u steps\n", (double)(f_pos[0] - x), f_mine, (unsigned)f_steps - w); OK(f_pos[0] - x > 60.f && f_pos[0] - x < 67.f);
    f_wall = f_pos[0] + 5.f; live(1000); OK(f_pos[0] == f_wall); f_wall = 1e9f; f_run_ = 2.f; live(200); x = f_pos[0]; w = f_writes; live(1000); OK(f_writes == w); OK(f_pos[0] - x < 2.2f); f_run_ = 6.5f; live(300); OK(!core_switch("fast", 0)); live(100); x = f_pos[0]; w = f_writes; live(1000); OK(f_writes == w); OK(f_pos[0] - x < 7.f);
    fresh(); f_alive(); f_run_ = 7.8f; OK(!core_switch("fast", 1)); live(300); x = f_pos[0]; live(1000); OK(f_pos[0] - x > 34.f && f_pos[0] - x < 40.f); f_drive(0); w = f_writes; live(1000); OK(f_writes == w); f_drive(-1); s4(f_block[0] + 8, 1); live(1000); OK(f_writes == w); /* in a car, or another kind of body */
    /* jumping: 8 m, a soft landing, nothing more afterwards; only the super jump */
    fresh(); f_alive(); OK(!core_switch("jump", 1)); live(500); w = f_writes; f_jump(); top = fly_high(6000); printf("  jump: %.2f m high, %d steps written\n", (double)top, f_mine); OK(top > 7.5f && top < 8.5f); OK(!f_flying() && f_pos[2] == 5.f); OK(f_writes > w); w = f_writes; live(3000); OK(f_writes == w);
    f_jump(); top = fly_high(6000); OK(top > 7.5f && top < 8.5f); f_roof = 8.f; f_jump(); top = fly_high(6000); OK(near(top, 3.f)); OK(!f_flying()); f_roof = 1e9f; w = f_writes; live(1000); OK(f_writes == w);
    f_jump(); live(700); f_pass(5000000); top = fly_high(6000); OK(top > 7.f && top < 8.6f); OK(!f_flying()); /* paused in the air */
    fresh(); f_alive(); OK(!core_switch("jump", 1)); live(300); f_dive = 1; f_floor = 5.f; f_jump(); live(7000); w = f_writes; live(1000); OK(f_writes == w); OK(f_pos[2] > 2.f); /* into water: not pushed down to the ground */
    fresh(); f_alive(); OK(!core_switch("jump", 1) && !core_switch("fast", 1)); f_run_ = 6.5f; live(500); x = f_pos[0]; f_jump(); top = fly_high(2500); OK(top > 7.4f && top < 8.6f); OK(f_pos[0] - x > 40.f); OK(f_bad == 0);
    /* a wall in the way of a jump: no more speed along, still down to the ground and not through it */
    live(1500); f_wall = f_pos[0] + 12.f; f_jump(); { float low = 99.f; for (int i = 0; i < 1000; i++) { live(5); if (f_pos[2] < low) low = f_pos[2]; } OK(low >= 5.f); } OK(!f_flying()); OK(f_pos[0] <= f_wall);
    /* everything on: it still keeps up */
    fresh(); f_alive(); f_drive(-1); for (unsigned i = 0; i < NALL; i++) core_switch(ALL[i], 1); f_run_ = 6.5f; live(2000); x = f_pos[0]; w = (unsigned)f_steps; f_mine = 0; live(3000); printf("  with everything on: %d of %u steps\n", f_mine, (unsigned)f_steps - w); OK(f_mine * 100 > (int)((unsigned)f_steps - w) * 85);
    /* people who stand fly from the first hit: about 50 m, and then they are left alone; nobody else moves */
    fresh(); f_alive(); for (int i = 0; i < 3; i++) f_norecord(i); OK(!core_switch("fling", 1)); live(700); OK(f_writes == 0); f_hurt(0, 120.f); OK(lands(0, &top)); printf("  person: %.1f m far, %.1f m high\n", (double)way(0), (double)top); OK(way(0) > 46.f && way(0) < 54.f); OK(top > 9.f && top < 12.f);
    live(300); w = f_writes; x = way(0); live(2000); OK(f_writes == w); OK(near(way(0), x)); OK(way(1) == 0.f && way(2) == 0.f);
    /* the next one, further off, by a shot; and two at once while the player runs */
    f_hurt(2, 100.f); live(600); OK(f_writes == w); sf(f_shot[0], gf(f_shot[0]) + .4f); live(100); f_hurt(2, 50.f); OK(lands(2, &top)); OK(way(2) > 46.f && way(2) < 54.f);
    fresh(); f_alive(); OK(!core_switch("fling", 1) && !core_switch("fast", 1)); f_run_ = 2.f; live(500); f_hurt(0, 100.f); f_hurt(1, 100.f); live(60); f_run_ = 6.5f; OK(lands(0, &top)); live(600); printf("  two at once: %.1f and %.1f m, %.1f high, %u writes\n", (double)way(0), (double)way(1), (double)top, f_writes); OK(way(0) > 44.f && way(0) < 56.f); OK(way(1) > 44.f && way(1) < 56.f);
    /* a full record that appears is no hit, one who was hurt before the switch neither; the partner never */
    fresh(); f_alive(); for (int i = 0; i < 3; i++) f_norecord(i); f_hurt(1, 20.f); OK(!core_switch("fling", 1)); live(600); f_hurt(0, 150.f); live(600); f_sethp(1, 20.f); live(600); OK(f_writes == 0); f_hurt(0, 149.f); live(600); OK(way(0) > 5.f);
    /* who lies already is thrown, who falls in the air flies on, and who sits in a car is not touched */
    fresh(); f_alive(); OK(!core_switch("fling", 1)); live(400); f_hurt(0, 0.f); f_fall(0); live(300); OK(thrown(0) == 21); w = f_writes; live(1500); OK(f_writes == w); f_hurt(1, 100.f); live(900); OK(way(1) > 8.f); f_fall(1); live(200); { const float X = gf(f_limb[1][0] + 0xD0), Y = gf(f_limb[1][0] + 0xD4), h = __builtin_sqrtf(X * X + Y * Y); OK(h > 16.5f && h < 17.5f); } OK(gf(f_limb[1][20] + 0xD8) > 3.f); w = f_writes; live(1500); OK(f_writes == w);
    fresh(); f_alive(); f_osits[0] = 1; OK(!core_switch("fling", 1)); live(400); f_hurt(0, 100.f); live(2500); w = f_writes; live(1000); OK(f_writes == w && w < 40); OK(way(0) == 0.f);
    /* a wall, a ceiling, a pause in the middle, and off */
    fresh(); f_alive(); f_oroof = 9.f; OK(!core_switch("fling", 1)); live(400); f_hurt(0, 100.f); OK(lands(0, &top)); OK(top <= 4.f); live(200); w = f_writes; live(1000); OK(f_writes == w);
    fresh(); f_alive(); OK(!core_switch("fling", 1)); live(400); f_hurt(0, 100.f); live(800); f_pass(3000000); OK(lands(0, &top)); OK(way(0) > 35.f);
    fresh(); f_alive(); OK(!core_switch("fling", 1)); live(400); f_hurt(0, 100.f); live(500); OK(!core_switch("fling", 0)); w = f_writes; live(2000); OK(f_writes == w); f_hurt(0, 50.f); live(500); OK(f_writes == w);
    for (int r = 0; r < 6; r++) { fresh(); f_alive(); f_owall = 6.f; OK(!core_switch("fling", 1)); live(300 + r * 37); f_hurt(0, 100.f); OK(lands(0, &top)); OK(f_opos[0][0] <= 6.f); live(200); w = f_writes; live(600); OK(f_writes == w); }
    /* cars: a first dent and a deeper one; not by a shot, not from inside a car, not the ones further off */
    fresh(); f_alive(); OK(!core_switch("launch", 1)); live(1200); OK(f_writes == 0); f_kick(2, .01f); live(200); OK(car_up(2)); OK(gf(f_solv[2] + 0xE0) != 0.f && gf(f_solv[2] + 0xE4) != 0.f && gf(f_solv[2] + 0xE8) != 0.f && gf(f_solv[2] + 0x160) == gf(f_solv[2] + 0xE0) && gf(f_solv[2] + 0x150) == gf(f_solv[2] + 0xD0)); OK(gf(f_solv[2] + 0xD0) > 0.f); OK(!car_up(0));
    w = f_writes; live(2000); OK(f_writes == w); sf(f_solv[2] + 0xD8, 0.f); f_kick(2, .001f); live(200); OK(car_up(2));
    w = f_writes; live(1500); f_kick(3, .5f); live(300); OK(f_writes == w); f_kick(0, 0.f); live(300); OK(f_writes > w || !car_up(0)); w = f_writes; sf(f_shot[0], gf(f_shot[0]) + .4f); live(60); f_kick(2, .01f); live(300); OK(f_writes == w);
    f_drive(0); live(200); f_kick(2, .1f); live(300); OK(f_writes == w); f_drive(-1); live(100); f_kick(2, .1f); live(300); OK(f_writes == w); live(1000); f_kick(2, .1f); live(300); OK(f_writes > w); OK(!core_switch("launch", 0)); w = f_writes; f_kick(2, .1f); live(300); OK(f_writes == w);
    fresh(); f_alive(); OK(!core_switch("launch", 1)); live(1200); sf(f_cbody(2) + 0x180, 9.f); live(200); w = f_writes; f_kick(2, .1f); sf(f_cbody(2) + 0x180, 0.f); live(300); OK(f_writes == w); f_kick(2, .1f); live(300); OK(f_writes > w);
    fresh(); f_alive(); OK(!core_switch("jump", 1)); live(500); f_floor = -50.f; f_jump(); live(1900); OK(f_flying()); f_lift = 1; live(70); OK(!f_lift && f_pos[2] > f_high + .3f); w = f_writes; live(700); OK(f_writes == w); /* the game lifts the character: hands off from then on */
    /* a truck made of linked parts: the game takes the speed of the parts, not the block's; all of them get it, those further out with the turn added */
    fresh(); f_alive(); f_make(2, 8); OK(!core_switch("launch", 1)); live(1200); OK(f_writes == 0); f_kick(2, .01f); live(900); OK(f_cpos[2][2] > 5.f); OK(gf(f_link[2][7] + 0xE8) != 0.f && gf(f_link[2][7] + 0xE8) == gf(f_link[2][0] + 0xE8)); printf("  linked truck: %.1f m up after 0.9 s\n", (double)f_cpos[2][2]); w = f_writes; live(2000); OK(f_writes == w);
    fresh(); f_alive(); f_make(2, 8); sf(f_link[2][3] + 0x30, 900.f); OK(!core_switch("launch", 1)); live(1200); f_kick(2, .01f); live(900); OK(f_cpos[2][2] > 5.f && f_cpos[2][2] < 30.f); /* a part that says it is far off gets no more than the others */
    fresh(); f_alive(); f_make(2, 8); { uint64_t no = 0x1234; memcpy(f_at(f_solv[2] + 0x310 + 24), &no, 8); } OK(!core_switch("launch", 1)); live(1200); f_kick(2, .01f); live(900); OK(f_bad == 0); /* a list that makes no sense is not followed */
    /* one that never moves: the trainer gives up */
    fresh(); f_alive(); f_pinned[2] = 1; OK(!core_switch("launch", 1)); live(1200); f_kick(2, .01f); live(2500); OK(f_cpos[2][2] == 0.f); w = f_writes; live(1500); OK(f_writes == w);
    /* a long plane: its middle is 20 m away, its tail within reach; and one whose outside is too far */
    fresh(); f_alive(); f_size(2, 2.f, 1.f); OK(!core_switch("launch", 1)); live(1200); f_kick(2, .01f); live(300); OK(car_up(2)); fresh(); f_alive(); f_size(2, .5f, 1.f); OK(!core_switch("launch", 1)); live(1200); f_kick(2, .01f); live(300); OK(!car_up(2));
    OK(f_bad == 0);
}
