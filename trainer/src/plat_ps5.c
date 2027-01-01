/* SPDX-License-Identifier: GPL-3.0-only -- the PS5 side; process and memory map code after dikeckaan/gta6-trainer */
#include "plat.h"
#include "ptwalk.h"
#include <signal.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/types.h>
#include <sys/sysctl.h>
#include <sys/user.h>
#include <time.h>
#include <unistd.h>
#include <ps5/kernel.h>
#include <ps5/mdbg.h>

typedef struct { char u[45]; char message[3075]; } notify_t;
int sceKernelSendNotificationRequest(int, notify_t *, size_t, int);
int sceKernelGetAppInfo(pid_t, void *);

void plat_notify(const char *m) { notify_t n; memset(&n, 0, sizeof n); snprintf(n.message, sizeof n.message, "%s", m); sceKernelSendNotificationRequest(0, &n, sizeof n, 0); }
unsigned plat_ms(void) { struct timespec t; clock_gettime(CLOCK_MONOTONIC, &t); return (unsigned)(t.tv_sec * 1000 + t.tv_nsec / 1000000); }
uint64_t plat_us(void) { struct timespec t; clock_gettime(CLOCK_MONOTONIC, &t); return (uint64_t)t.tv_sec * 1000000u + (uint64_t)t.tv_nsec / 1000u; }
void plat_nap(unsigned us) { usleep(us); }
int plat_alive(int pid) { return !kill(pid, 0); }
static uint8_t *list(int *mib, size_t *sz) { /* the list can grow between the two calls */
    uint8_t *b; *sz = 0; if (sysctl(mib, 4, NULL, sz, NULL, 0) || !*sz) return NULL;
    *sz += *sz / 4 + 4096; if (!(b = malloc(*sz))) return NULL;
    if (sysctl(mib, 4, b, sz, NULL, 0)) { free(b); return NULL; }
    return b;
}
int plat_find_game(int *pid, uint64_t *base) {
    int mib[4] = {CTL_KERN, KERN_PROC, KERN_PROC_PROC, 0}; size_t sz; uint32_t h; *pid = 0;
    uint8_t *b = list(mib, &sz); if (!b) return -1;
    for (uint8_t *p = b; p < b + sz;) {
        struct kinfo_proc *k = (struct kinfo_proc *)p; if (k->ki_structsize <= 0) break; p += k->ki_structsize;
        if (strncmp(k->ki_comm, "eboot.bin", 9) || k->ki_pid <= 0) continue;
        uint8_t info[0x100]; memset(info, 0, sizeof info); if (sceKernelGetAppInfo(k->ki_pid, info)) continue;
        for (size_t i = 0; i + 9 <= sizeof info; i++) if (!memcmp(info + i, "PPSA01547", 9)) *pid = k->ki_pid;
    }
    free(b); if (!*pid || kernel_dynlib_handle(*pid, "eboot.bin", &h)) return -1;
    const intptr_t a = kernel_dynlib_mapbase_addr(*pid, h); if (a <= 0) return -1;
    *base = (uint64_t)a; return 0;
}
int plat_maps(int pid, struct region **r, unsigned *n) {
    int mib[4] = {CTL_KERN, KERN_PROC, KERN_PROC_VMMAP, pid}; size_t sz; unsigned cap = 0;
    free(*r); *r = NULL; *n = 0;
    uint8_t *b = list(mib, &sz); if (!b) return -1;
    for (uint8_t *p = b; p + offsetof(struct kinfo_vmentry, kve_path) <= b + sz;) {
        struct kinfo_vmentry *k = (struct kinfo_vmentry *)p; if (k->kve_structsize <= 0 || p + k->kve_structsize > b + sz) break; p += k->kve_structsize;
        if (*n == cap) { cap = cap ? cap * 2 : 512; struct region *x = realloc(*r, cap * sizeof *x); if (!x) break; *r = x; }
        (*r)[(*n)++] = (struct region){k->kve_start, k->kve_end, k->kve_protection & 7, k->kve_type == KVME_TYPE_DEVICE};
    }
    free(b); return *n ? 0 : -1;
}
int plat_read(int pid, uint64_t a, void *o, size_t n) { return mdbg_copyout(pid, (intptr_t)a, o, n); }
int plat_write(int pid, uint64_t a, const void *v, size_t n, const uint8_t line[64]) { return ptwalk_write_checked((uint32_t)pid, a, v, n, line); }
int plat_aim(int pid, uint64_t a, size_t n, const uint8_t line[64], uint64_t *spot) { return ptwalk_aim((uint32_t)pid, a, n, line, spot); }
int plat_poke(uint64_t spot, const void *v, size_t n) { return ptwalk_poke(spot, v, n); }
