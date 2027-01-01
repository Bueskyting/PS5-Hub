#pragma once
#include <stddef.h>
#include <stdint.h>
#define BASE 0x400000ull
#define IMG 0xE700000ull
#define HEAP 0x1010000000ull
#define HEAPN (48ull << 20)
extern int f_run, f_pid, f_refuse; extern unsigned f_writes, f_clock, f_bad; extern int f_realclock;
void f_build(void);
uint8_t *f_at(uint64_t a); /* a place in the pretend game */
extern uint64_t f_ped[2], f_flags[2], f_wanted[2], f_attr[2], f_rec[2], f_dflag[2], f_inv[2], f_pedc[2], f_score[2], f_law;
float f_hp(int i); void f_sethp(int i, float v); void f_play(int i);
extern uint64_t f_log[4096]; extern unsigned f_nlog;
/* cars: 0 near, locked; 1 near, open; 2 out of traffic, no record; 3 and 4 far away with an empty record; 5 marked by the game itself */
#define CARS 6
extern uint64_t f_car[CARS], f_cflag[CARS], f_eng[CARS], f_lock[CARS], f_ctab, f_cpool, f_rows, f_money[2], f_box[2], f_foc[2], f_star[2], f_strec[2], f_forec[2], f_mgr;
uint64_t f_tabat(int car); /* its entry in the table of marks */
extern uint64_t f_body[CARS], f_k32[CARS], f_locks[2]; /* dents; tyres; who asked the police to ignore a character */
void f_drive(int car); /* -1: on foot */
extern int f_failone; /* the write with this number is refused, once; -1 none */
/* guns: 0 and 1 for the two characters, 2 a spare one; each has an accuracy block and two recoil entries with two patterns of two ranges */
#define GUNS 3
#define RANGES 8
extern uint64_t f_gunc[2], f_item[GUNS], f_aim[GUNS], f_range[GUNS][RANGES], f_dmg[2], f_dmgc[2], f_run4[2], f_trick[2], f_shot[2], f_rlist, f_inst[CARS], f_solv[CARS], f_pinst[2];
void f_holds(int who, int gun); /* -1: nothing in the hand */
/* cars without a body: 0 and 1 parked, 2 with a driver of the game's, 3 only noted down and not there yet */
#define BARES 4
extern uint64_t f_bare[BARES], f_binst[BARES];
void f_give(int i); /* the game gives it a body where it stands */
float f_get(uint64_t rec); void f_put(uint64_t at, uint64_t rec, float v);
