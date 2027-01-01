/* SPDX-License-Identifier: GPL-3.0-only -- the web page and the main loop */
#include "core.h"
#include "plat.h"
#include "page.h"
#include <arpa/inet.h>
#include <netinet/in.h>
#include <poll.h>
#include <signal.h>
#include <stdio.h>
#include <string.h>
#include <strings.h>
#include <sys/socket.h>
#include <sys/time.h>
#include <unistd.h>
#ifndef PORT
#define PORT 6172
#endif

static int send_all(int fd, const char *p, size_t n) { while (n) { ssize_t k = send(fd, p, n, 0); if (k <= 0) return -1; p += k; n -= (size_t)k; } return 0; }
static void reply(int fd, const char *status, const char *type, const char *b, size_t n) {
    char h[320]; int l = snprintf(h, sizeof h, "HTTP/1.1 %s\r\nContent-Type: %s\r\nContent-Length: %zu\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\nConnection: close\r\n\r\n", status, type, n);
    if (!send_all(fd, h, (size_t)l)) send_all(fd, b, n);
}
static void refuse(int fd, const char *status) { reply(fd, status, "text/plain", status, strlen(status)); }
/* the value of a header, "" when it is not there */
static void header(const char *q, const char *name, char *o, size_t cap) {
    const size_t n = strlen(name); o[0] = 0;
    for (const char *p = strstr(q, "\r\n"); p && p[2] && p[2] != '\r'; p = strstr(p + 2, "\r\n")) {
        const char *v = p + 2; if (strncasecmp(v, name, n) || v[n] != ':') continue;
        v += n + 1; while (*v == ' ') v++;
        const size_t l = strcspn(v, "\r\n"); if (l < cap) { memcpy(o, v, l); o[l] = 0; } return;
    }
}
/* only the home network the console is on, and only by its number: a web page elsewhere cannot pretend */
static int home(int fd, uint32_t ip) {
    struct sockaddr_in me; socklen_t l = sizeof me; ip = ntohl(ip); if (getsockname(fd, (struct sockaddr *)&me, &l)) return 0;
    return ip >> 24 == 127 || !((ip ^ ntohl(me.sin_addr.s_addr)) & 0xFFFFFF00u);
}
static int serve(int fd) { /* 1: stop the program */
    char q[2048], v[96], o[4096]; size_t n = 0; const struct timeval tv = {1, 0}; const unsigned t0 = plat_ms();
    setsockopt(fd, SOL_SOCKET, SO_RCVTIMEO, &tv, sizeof tv); setsockopt(fd, SOL_SOCKET, SO_SNDTIMEO, &tv, sizeof tv);
    for (;;) {
        ssize_t k = recv(fd, q + n, sizeof q - 1 - n, 0); if (k <= 0) return 0;
        n += (size_t)k; q[n] = 0; if (strstr(q, "\r\n\r\n")) break;
        if (n >= sizeof q - 1) { refuse(fd, "431 Too Large"); return 0; }
        if (plat_ms() - t0 > 2000) return 0;
    }
    header(q, "Host", v, sizeof v); if (!v[0] || strspn(v, "0123456789.:") != strlen(v)) { refuse(fd, "403 Forbidden"); return 0; }
    if (!strncmp(q, "GET / ", 6)) { reply(fd, "200 OK", "text/html; charset=utf-8", PAGE, sizeof PAGE - 1); return 0; }
#ifdef HAS_BG
    if (!strncmp(q, "GET /bg.webp ", 13)) { reply(fd, "200 OK", "image/webp", (const char *)BG, sizeof BG); return 0; }
#endif
    if (!strncmp(q, "GET /api/state ", 15)) { int l = core_state(o, sizeof o); reply(fd, "200 OK", "application/json", o, (size_t)l); return 0; }
    if (strncmp(q, "POST /api/", 10)) { refuse(fd, "404 Not Found"); return 0; }
    header(q, "X-Trainer", v, sizeof v); if (strcmp(v, "1")) { refuse(fd, "403 Forbidden"); return 0; } /* other sites cannot send this */
    char name[16] = ""; int on = -1, r = -2; const unsigned said = core_notes();
    if (!strncmp(q + 10, "quit ", 5)) { core_all_off(NULL); reply(fd, "200 OK", "application/json", "{\"ok\":true}", 11); return 1; }
    if (!strncmp(q + 10, "heal ", 5)) r = core_heal();
    else if (!strncmp(q + 10, "cash ", 5)) r = core_cash();
    else if (sscanf(q + 10, "time/%d", &on) == 1 && on >= 0 && on <= 23) r = core_time(on);
    else if (!strncmp(q + 10, "spawn ", 6)) r = core_spawn();
    else if (sscanf(q + 10, "go/%d", &on) == 1 && on >= 0 && on <= 11) r = core_go(on);
    else if (sscanf(q + 10, "set/%15[a-z]/%d", name, &on) == 2 && (on == 0 || on == 1)) r = core_switch(name, on);
    if (r == -2) refuse(fd, "404 Not Found"); else reply(fd, "200 OK", "application/json", !r ? "{\"ok\":true}" : said == core_notes() ? "{\"ok\":false}" : "{\"ok\":false,\"said\":true}", !r ? 11 : said == core_notes() ? 12 : 24);
    return 0;
}
static int page_open(void) {
    int s = socket(AF_INET, SOCK_STREAM, 0), one = 1; struct sockaddr_in a; if (s < 0) return -1;
    memset(&a, 0, sizeof a); a.sin_family = AF_INET; a.sin_port = htons(PORT); a.sin_addr.s_addr = htonl(INADDR_ANY);
    setsockopt(s, SOL_SOCKET, SO_REUSEADDR, &one, sizeof one);
    if (bind(s, (struct sockaddr *)&a, sizeof a) || listen(s, 8)) { close(s); return -1; }
    return s;
}
static void stop_old(void) { /* one that runs already puts everything back and goes */
    static const char r[] = "POST /api/quit HTTP/1.1\r\nHost: 127.0.0.1\r\nX-Trainer: 1\r\n\r\n"; char b[256]; const struct timeval tv = {3, 0};
    int s = socket(AF_INET, SOCK_STREAM, 0); struct sockaddr_in a; if (s < 0) return;
    memset(&a, 0, sizeof a); a.sin_family = AF_INET; a.sin_port = htons(PORT); a.sin_addr.s_addr = htonl(INADDR_LOOPBACK);
    setsockopt(s, SOL_SOCKET, SO_RCVTIMEO, &tv, sizeof tv);
    if (!connect(s, (struct sockaddr *)&a, sizeof a) && send(s, r, sizeof r - 1, 0) > 0) { while (recv(s, b, sizeof b, 0) > 0) {} usleep(300000); }
    close(s);
}
int main(void) {
    signal(SIGPIPE, SIG_IGN); stop_old();
    int s = page_open(); if (s < 0) { plat_notify("GTA 6 Trainer: could not open its page"); return 1; }
    plat_notify("GTA 6 Trainer is ready\nOpen port 6172 on this PS5 in a browser");
    unsigned last = plat_ms();
    for (int quit = 0; !quit;) {
        struct pollfd p = {s, POLLIN, 0};
        const int k = poll(&p, 1, core_busy() ? 5 : core_any_on() ? 25 : 1000);
        const unsigned now = plat_ms();
        if (now - last > 15000) { core_all_off("The console was asleep, so everything was switched off."); close(s); s = page_open(); last = now; if (s < 0) return 1; continue; }
        last = now;
        if (k > 0) {
            struct sockaddr_in c; socklen_t l = sizeof c; int fd = accept(s, (struct sockaddr *)&c, &l);
            if (fd >= 0) { if (home(fd, c.sin_addr.s_addr)) quit = serve(fd); close(fd); }
        }
        core_tick();
    }
    close(s); return 0;
}
