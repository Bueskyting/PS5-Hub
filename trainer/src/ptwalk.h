/* SPDX-License-Identifier: GPL-3.0-only -- see ptwalk.c */
#pragma once
#include <stdint.h>
#define PTWALK_OK 0
#define PTWALK_RESOLVE_FAILED 1
#define PTWALK_COPY_FAILED 2
#define PTWALK_VERIFY_FAILED 3
int ptwalk_write(uint32_t pid, uint64_t va, const void *src, uint64_t len);
/* 1..16 bytes inside one 64-byte line, only when the page is a writable user page and the line in
 * physical memory still equals `ref`, the bytes a normal read returned. 0 done, >0 refused, <0 failed. */
int ptwalk_write_checked(uint32_t pid, uint64_t va, const void *src, uint64_t len, const uint8_t *ref);
/* the same checks without writing: where those bytes lie now. Good for a few milliseconds of ptwalk_poke. */
int ptwalk_aim(uint32_t pid, uint64_t va, uint64_t len, const uint8_t *ref, uint64_t *spot);
int ptwalk_poke(uint64_t spot, const void *src, uint64_t len);
