/* The part of the loader that decides whether anything is hooked at all, and that notices when somebody else takes a hook
 * away. See README.md. Same rules as page.c: no statics, no constants outside the code, no switch. */
typedef struct {
    u8 magic[8];
    u32 iface, base, size, sum, zsize, state, reason, where, nchar, nmod; /* +0 .. +0x2F */
    u32 install, link, poke, quiet, dol, rel, font, text;                 /* +0x30 addresses */
    u32 mods, pad[11];                                                    /* +0x50 */
} Root;
typedef struct {
    u32 at, stock, now;
} DolSite;
/* id: 2 = menus.rel, 3 = game.rel. stock 1 = any call (bl). */
typedef struct {
    u32 id, guard, word, at, stock, now;
} RelSite;
#define ROOT       ((Root*)0x817FD9C0)
#define POKE(a, w) ((void (*)(u32, u32))ROOT->poke)(a, w)
/* 5 x 7 dots, each 2 x 2. */
static void letter(u32 fb, int x, int y, int c) {
    u32 g = ROOT->font + (c - 32) * 7;
    int i, j, k;
    if (c < 33 || c > 90) return;
    for (i = 0; i < 7; i++)
        for (j = 0; j < 5; j++)
            if (U8(g + i) >> (4 - j) & 1)
                for (k = 0; k < 2; k++) U32(fb + (y + i * 2 + k) * 1280 + (x + j) * 4) = 0xEB80EB80;
}
static void refuse(u32 reason, u32 where) {
    Root* r = ROOT;
    u32 fb, a, t = r->text;
    int x, y = 120, i;
    r->state = 2;
    r->reason = reason;
    r->where = where;
    ((void (*)(void))r->quiet)();
    fb = U32(0xCC00201C);
    fb = fb & 0x10000000 ? (fb & 0xFFFFFF) << 5 : fb & 0xFFFFFF;
    a = U32(0xCC002024);
    a = a & 0x10000000 ? (a & 0xFFFFFF) << 5 : a & 0xFFFFFF;
    if (a < fb) fb = a;
    fb |= 0xC0000000;
    for (i = 0; i < 448 * 320; i++) U32(fb + i * 4) = 0x28902870;
    for (x = 14; U8(t); t++) { /* 10 = new line, 1 = the address */
        if (U8(t) == 10) {
            x = 14;
            y += 22;
            continue;
        }
        if (U8(t) == 1) {
            for (i = 28; i >= 0; i -= 4) {
                a = where >> i & 15;
                letter(fb, x, y, a < 10 ? 48 + a : 55 + a);
                x += 6;
            }
            continue;
        }
        letter(fb, x, y, U8(t));
        x += 6;
    }
    for (;;) U32(0xCC00201C);
}
/* 0, or the first address where our branch is gone. */
static u32 mine(void) {
    DolSite* d;
    for (d = (DolSite*)ROOT->dol; d->at; d++)
        if (U32(d->at) != d->now) return d->at;
    return 0;
}
/* The game's own list of the parts of the game that are linked now. */
static int loaded(u32 id) {
    u32 m = U32(0x800030C8);
    int i;
    for (i = 0; i < 16 && m >= 0x80003100 && m < 0x81800000; i++, m = U32(m + 4))
        if (U32(m) == id) return 1;
    return 0;
}
/* All hooks in menus.rel and game.rel. write = 1, right after a part was linked: put in what is still stock. write = 0,
 * every frame: all must be ours. */
static void later(int write) {
    RelSite* s;
    u32 w;
    for (s = (RelSite*)ROOT->rel; s->at; s++) {
        if (!loaded(s->id)) continue;
        if (U32(s->guard) != s->word) refuse(4, s->guard);
        w = U32(s->at);
        if (w == s->now) continue;
        if (!write || (s->stock == 1 ? (w & 0xFC000003) != 0x48000001 : w != s->stock)) refuse(4, s->at);
        POKE(s->at, s->now);
    }
}
static void guard_all(int write) {
    u32 a = mine();
    if (a) refuse(4, a);
    later(write);
}
void guard_link(void) { guard_all(1); }
/* From two places in the main loop. If another code takes one of them, the other one sees it in the same frame. */
static void guard_frame(void) { guard_all(0); }
void guard_install(void) {
    Root* r = ROOT;
    DolSite* d;
    u32 a, s = 0, n, f;
    if (r->state) return;
    n = r->sum;
    r->sum = 0;
    for (a = r->base; a < r->base + r->size; a += 4) s = (s << 5 | s >> 27) + U32(a);
    r->sum = n;
    r->state = 2;
    if (s != n) {
        r->reason = 1;
        return;
    }
    f = U32(0x80000038);
    r->reason = 2; /* the disc's list of files */
    if (f < 0x80003100 || f >= 0x81800000) return;
    n = U32(f + 8);
    for (a = 1; a < n; a++)
        if (U8(f + a * 12) == 0 && U32(f + a * 12 + 8) == r->zsize) break;
    if (a >= n) return;
    r->reason = 3;
    for (d = (DolSite*)r->dol; d->at; d++)
        if (U32(d->at) != d->stock) {
            r->where = d->at;
            return;
        }
    for (d = (DolSite*)r->dol; d->at; d++) POKE(d->at, d->now);
    r->reason = 0;
    r->state = 1;
}
