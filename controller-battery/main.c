/* SPDX-License-Identifier: GPL-3.0-only
 * Controller battery: a small homebrew program for the PS5 (tested on 14.42). It answers on port 6173 with the battery of every
 * connected controller, for PS5 Hub. It only reads, and only answers the home network the console is on.
 * How /dev/hid is asked: BlackBearRevived/ps5-hid-service. */
#include <arpa/inet.h>
#include <fcntl.h>
#include <netinet/in.h>
#include <poll.h>
#include <signal.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>
#include <sys/ioctl.h>
#include <sys/socket.h>
#include <sys/time.h>
#include <time.h>
#include <unistd.h>
#define PORT 6173
#define PADS 8

static unsigned ms(void) { struct timespec t; clock_gettime(CLOCK_MONOTONIC, &t); return (unsigned)(t.tv_sec * 1000 + t.tv_nsec / 1000000); }
struct ask { uint8_t cmd, zero[3]; uint32_t id; uint64_t none; void *out; };
static int ask(int fd, unsigned long what, uint8_t cmd, uint32_t id, uint8_t out[256]) {
    struct ask a; memset(&a, 0, sizeof a); memset(out, 0, 256); a.cmd = cmd; a.id = id; a.out = out; return ioctl(fd, what, &a);
}
#define DEVICE 0xC0184852ul
#define POWER 0xC0184853ul
static const char *pad_name(const uint8_t *b) { /* Sony's controllers; a headset or a keyboard is none */
    uint16_t v, p; memcpy(&v, b + 0x10, 2); memcpy(&p, b + 0x12, 2); if (v != 0x054C) return NULL;
    switch (p) { case 0x0CE6: return "DualSense"; case 0x0DF2: return "DualSense Edge"; case 0x0E5F: return "Access"; case 0x05C4: case 0x09CC: return "DualShock 4"; default: return NULL; }
}
/* {"pads":[{"id":..,"name":"DualSense","level":75,"state":0}]}; state 0: on battery, 1: charging, 2: full */
static int pads(char *o, size_t cap) {
    uint8_t b[256]; int n = 0; size_t l = (size_t)snprintf(o, cap, "{\"pads\":["); const int fd = open("/dev/hid", O_RDWR); if (fd < 0) return -1;
    for (uint32_t k = 0; k < 0x10000 && n < PADS; k++) { /* the numbers of devices are not listed anywhere; asking for all takes under 0.1 s */
        const uint32_t id = k << 8; uint32_t state; const char *name; if (ask(fd, DEVICE, 0, id, b) || !(name = pad_name(b)) || ask(fd, POWER, 0, id, b)) continue;
        memcpy(&state, b, 4); if (state > 2 || b[4] > 100) continue;
        l += (size_t)snprintf(o + l, cap - l, "%s{\"id\":%u,\"name\":\"%s\",\"level\":%u,\"state\":%u}", n++ ? "," : "", id, name, b[4], state);
    }
    close(fd); return (int)(l + (size_t)snprintf(o + l, cap - l, "]}"));
}

static void reply(int fd, const char *status, const char *b, size_t n) {
    char h[256]; const int l = snprintf(h, sizeof h, "HTTP/1.1 %s\r\nContent-Type: application/json\r\nContent-Length: %zu\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n", status, n);
    if (send(fd, h, (size_t)l, 0) == l) send(fd, b, n, 0);
}
static int home(int fd, uint32_t ip) { /* the console itself, or the same home network */
    struct sockaddr_in me; socklen_t l = sizeof me; ip = ntohl(ip); if (getsockname(fd, (struct sockaddr *)&me, &l)) return 0;
    return ip >> 24 == 127 || !((ip ^ ntohl(me.sin_addr.s_addr)) & 0xFFFFFF00u);
}
static int serve(int fd) { /* 1: stop the program */
    static char last[1024]; static int len; static unsigned when; char q[1024]; size_t n = 0; const struct timeval tv = {1, 0}; const unsigned t0 = ms();
    setsockopt(fd, SOL_SOCKET, SO_RCVTIMEO, &tv, sizeof tv); setsockopt(fd, SOL_SOCKET, SO_SNDTIMEO, &tv, sizeof tv);
    for (;;) {
        const ssize_t k = recv(fd, q + n, sizeof q - 1 - n, 0); if (k <= 0) return 0;
        n += (size_t)k; q[n] = 0; if (strstr(q, "\r\n\r\n")) break;
        if (n >= sizeof q - 1 || ms() - t0 > 2000) return 0;
    }
    if (!strncmp(q, "POST /quit ", 11) && strstr(q, "\r\nX-Battery: 1\r\n")) { reply(fd, "200 OK", "{}", 2); return 1; }
    if (strncmp(q, "GET / ", 6)) { reply(fd, "404 Not Found", "{}", 2); return 0; }
    if (len <= 0 || ms() - when > 5000) { len = pads(last, sizeof last); when = ms(); } /* many questions, one look */
    if (len > 0) reply(fd, "200 OK", last, (size_t)len); else reply(fd, "500 Internal Server Error", "{}", 2);
    return 0;
}
static int page_open(void) {
    const int s = socket(AF_INET, SOCK_STREAM, 0), one = 1; struct sockaddr_in a; if (s < 0) return -1;
    memset(&a, 0, sizeof a); a.sin_family = AF_INET; a.sin_port = htons(PORT); a.sin_addr.s_addr = htonl(INADDR_ANY);
    setsockopt(s, SOL_SOCKET, SO_REUSEADDR, &one, sizeof one);
    if (bind(s, (struct sockaddr *)&a, sizeof a) || listen(s, 4)) { close(s); return -1; }
    return s;
}
static void stop_old(void) { /* one that runs already makes room */
    static const char r[] = "POST /quit HTTP/1.1\r\nHost: 127.0.0.1\r\nX-Battery: 1\r\n\r\n"; char b[256]; const struct timeval tv = {3, 0};
    const int s = socket(AF_INET, SOCK_STREAM, 0); struct sockaddr_in a; if (s < 0) return;
    memset(&a, 0, sizeof a); a.sin_family = AF_INET; a.sin_port = htons(PORT); a.sin_addr.s_addr = htonl(INADDR_LOOPBACK); setsockopt(s, SOL_SOCKET, SO_RCVTIMEO, &tv, sizeof tv);
    if (!connect(s, (struct sockaddr *)&a, sizeof a) && send(s, r, sizeof r - 1, 0) > 0) { while (recv(s, b, sizeof b, 0) > 0) {} usleep(300000); }
    close(s);
}
int main(void) {
    signal(SIGPIPE, SIG_IGN); stop_old(); int s = page_open(); if (s < 0) return 1;
    unsigned last = ms();
    for (int quit = 0; !quit;) {
        struct pollfd p = {s, POLLIN, 0}; const int k = poll(&p, 1, 5000); const unsigned now = ms();
        if (now - last > 20000) { close(s); s = page_open(); last = ms(); if (s < 0) return 1; continue; } /* after rest mode the old socket is dead */
        last = now; if (k <= 0) continue;
        struct sockaddr_in c; socklen_t l = sizeof c; const int fd = accept(s, (struct sockaddr *)&c, &l);
        if (fd >= 0) { if (home(fd, c.sin_addr.s_addr)) quit = serve(fd); close(fd); }
    }
    close(s); return 0;
}
