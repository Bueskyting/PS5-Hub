/* Dry run: the real program against the real game, but every change is only written down. The code that writes is not linked in. */
#include "../src/core.c"
#include <signal.h>
#include <unistd.h>
static FILE *R; static unsigned nlog, shown;
#define P(...) do { fprintf(R, __VA_ARGS__); fflush(R); } while (0)
int ptwalk_write_checked(uint32_t p, uint64_t a, const void *s, uint64_t n, const uint8_t *r) {
    (void)p; nlog++; if (shown++ >= 44) return 0;
    const uint8_t *v = s, *o = r + (a & 63); P("   %llx n%llu", (unsigned long long)a, (unsigned long long)n);
    if (n == 4 || n == 8) { float x[2] = {0}, y[2] = {0}; memcpy(x, o, n); memcpy(y, v, n); P("  %g %g -> %g %g ", (double)x[0], (double)x[1], (double)y[0], (double)y[1]); }
    P(" ["); for (unsigned i = 0; i < n; i++) P("%02x", o[i]); P(" -> "); for (unsigned i = 0; i < n; i++) P("%02x", v[i]); P("]\n"); return 0;
}
static unsigned worst; static void turn(int ms) { const unsigned t = plat_ms(); while (plat_ms() - t < (unsigned)ms) { const unsigned a = plat_ms(); core_tick(); if (plat_ms() - a > worst) worst = plat_ms() - a; usleep(25000); } }
int main(void) {
    static char s[4096]; signal(13, SIG_IGN); R = fopen("/data/probe-dry.tmp", "w"); if (!R) return 1;
    core_state(s, sizeof s); usleep(300000); core_state(s, sizeof s); P("%s\nplayer %llx base %llx regions %u\n", s, (unsigned long long)g_p.ped, (unsigned long long)g_base, g_nr);
    static const char *const N[] = {"ignore", "onehit", "fast", "jump", "aim", "rapid", "recoil"};
    for (int i = 0; i < 7; i++) {
        nlog = shown = worst = 0; g_note[0] = 0; const unsigned t = plat_ms(); const int r = core_switch(N[i], 1); P("== %s on: %d (code %d)\n", N[i], r, g_rc);
        if (i == 6) { while (!g_rl.list && !g_rl.lost && core_any_on() && plat_ms() - t < 50000) turn(100); P("recoil list %llx after %u ms, window %d, longest step %u ms\n", (unsigned long long)g_rl.list, plat_ms() - t, g_rl.next, worst); turn(600); }
        else turn(700);
        P("   changes %u, longest step %u ms, still on %d, note: %s\n", nlog, worst, core_any_on(), g_note); shown = 0; P("-- off: %d\n", core_switch(N[i], 0)); memset(g_undo, 0, sizeof g_undo); memset(g_on, 0, sizeof g_on); more_forget();
    }
    for (int k = 0; k < 3; k++) { nlog = 0; shown = k ? 44 : 0; const int r = core_spawn(); P("== car %d: %s (code %d), changes %u, at %g %g %g\n", r, g_note, g_rc, nlog, (double)g_mv.w[0], (double)g_mv.w[1], (double)g_mv.w[2]); const uint64_t c = g_mv.car; memset(&g_mv, 0, sizeof g_mv); if (c) P("   car %llx body %llx\n", (unsigned long long)c, (unsigned long long)body(c)); usleep(70000); }
    nlog = shown = 0; { const int r = core_go(0); P("== go %d: %s (code %d) changes %u, from %g %g %g, hold %u ms\n", r, g_note, g_rc, nlog, (double)g_mv.from[0], (double)g_mv.from[1], (double)g_mv.from[2], g_mv.hold); }
    fclose(R); rename("/data/probe-dry.tmp", "/data/probe-dry.txt"); return 0;
}
