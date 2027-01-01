/* SPDX-License-Identifier: GPL-3.0-only */
#pragma once
#include <stddef.h>
enum { SW_GOD, SW_AMMO, SW_WANTED, SW_PROFILE, SW_STAMINA, SW_FOCUS, SW_CAR, SW_FUEL, SW_NITRO, SW_UNLOCK, SW_CLOCK, SW_RELATION,
    SW_IGNORE, SW_ONEHIT, SW_FAST, SW_JUMP, SW_AIM, SW_RECOIL, SW_RAPID, SW_FLING, SW_LAUNCH, SW_COUNT };
int core_switch(const char *name, int on);  /* 0 done, -1 not possible now, -2 no such switch */
int core_heal(void);
int core_cash(void);
int core_time(int hour);
unsigned core_notes(void); /* goes up with every message, so that a refusal with a reason can be told from one without */
int core_spawn(void);                       /* a random parked car, in front of the player */
int core_go(int place);                     /* 0 to 9 a place, 10 any of them, 11 back */
int core_busy(void);                        /* a car is being moved */
int core_pause(void);                       /* how many ms core_tick can wait for its next turn */
void core_tick(void);
void core_all_off(const char *why);
int core_any_on(void);
int core_state(char *o, size_t cap);        /* JSON, returns its length */
unsigned core_writes(void);
