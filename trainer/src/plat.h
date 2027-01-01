/* SPDX-License-Identifier: GPL-3.0-only
 * Everything that needs a PS5. plat_ps5.c is the real one, test/fake.c a pretend game on a PC. */
#pragma once
#include <stddef.h>
#include <stdint.h>
struct region { uint64_t s, e; int prot, pool; }; /* prot: 1 read, 2 write, 4 run; pool: one of the game's own memory pools */
int plat_find_game(int *pid, uint64_t *base);
int plat_alive(int pid);
int plat_maps(int pid, struct region **r, unsigned *n); /* *r is replaced, the old one freed */
int plat_read(int pid, uint64_t a, void *o, size_t n);
int plat_write(int pid, uint64_t a, const void *v, size_t n, const uint8_t line[64]); /* 0 done, 9 the line changed meanwhile, other: refused */
/* the same checks once, then several quick writes to that spot within the next few milliseconds */
int plat_aim(int pid, uint64_t a, size_t n, const uint8_t line[64], uint64_t *spot);
int plat_poke(uint64_t spot, const void *v, size_t n);
unsigned plat_ms(void);
uint64_t plat_us(void);
void plat_nap(unsigned us);
void plat_notify(const char *m);
