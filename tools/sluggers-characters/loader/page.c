/* The second page of the team screen, and the names, pictures, stats and chemistry of the new characters.
 * Called from the hooks in page_hooks.txt through glue.s.
 *
 * The game compares character IDs in dozens of places ("is this the captain?", "is he taken?"). So while one of the game's
 * own menu functions runs, a new character wears a STAND-IN: the ID of an original character whom nobody has picked and no
 * cursor is on. That character's row in the table of numbers is swapped for ours for the same moment. When the function
 * returns, the pick goes back to its base ID plus our mark, and the table is put back. Outside these functions (Rio, the
 * match, the statistics) nobody ever sees a stand-in.
 *
 * Words: a "custom" is a new character. His "base" is the original character whose place he takes. His "mark" is his number
 * in this mod, from 1 up to 32. "Stock" means as in the original game. A "scope" is the time in which stand-ins are in
 * place. "Rio" is the emulator Project Rio.
 *
 * Rules for this file: the code runs from an address that is not known when it is compiled. So no static variables, no
 * string or float constants, no switch. */
typedef unsigned char u8;
typedef signed char s8;
typedef unsigned short u16;
typedef short s16;
typedef unsigned int u32;
typedef int s32;
#define U8(a)      (*(volatile u8*)(a))
#define S8(a)      (*(volatile s8*)(a))
#define U16(a)     (*(volatile u16*)(a))
#define S16(a)     (*(volatile s16*)(a))
#define U32(a)     (*(volatile u32*)(a))
#define MAXC       33 /* 32 and one, because the marks begin with 1 */
#define MAXG       8 /* colour groups: several customs on one square, L changes the colour */
#define STATE_SIZE 0x1E00
typedef struct {
    u32 magic, n, glue, lib, state, def, art, pages;
} Tab;
/* One per new character, 0xD0 bytes, written by the program (app/src/pack.rs). */
typedef struct {
    u8 base, cell, page, npatch;
    u8 cap;                                      /* chemistry taken from the base is at most this */
    u8 group;                                    /* 0 = a square of his own */
    u8 order;                                    /* his place among the colours, 0 first */
    u8 rule;                                     /* 1 = "each": every colour can be picked once */
    u32 art;                                     /* offset of his pictures: 0 head, 1 name, 2 face */
    u16 tHead, tName, tGrid, tHud, tSmall, pad2; /* numbers of the base's pictures in the game's picture files */
    u8 kin;                                      /* like group, but only colours that are variants: not the Miis. loader/menu reads it */
    u8 pad3[7];
    u8 patch[80]; /* pairs: offset in the row of numbers, value */
    u8 chem[54];  /* with the original characters. 255 = as the base */
    u8 pair[32];  /* with the new ones. 255 = as the base */
    u8 pad4[10];
} Def;
typedef struct {
    u8 init, depth, active, page;
    u8 applied; /* the page that is drawn. NONE asks grid() to draw it again; only when nothing else waits to be drawn */
    u8 kind, iconMark, pad;
    u8 gridMark[2], prevMark[2];
    s16 home[4];
    u32 item, scene;
    u8 want, player, avoid, pad2;
    u8 stock[36], locked[36]; /* the game's own squares */
    u8 sid[MAXC], taken[MAXC], star[MAXC], team[MAXC],
        held[MAXC]; /* sid: his stand-in; the rest is what the stand-in's own values were */
    u8 col[MAXC][54];
    u8 row[MAXC][0xA0];
    u8 gsel[MAXG + 1]; /* the colour that each group shows, as a mark. One for both players, as the game's own groups */
    u8 lpress, zero;
    u8 picked; /* who has just been picked, for sound.c */
    /* Practice Mode. prac: the new character who is under the cursor or chosen there, a mark. pnew: it has just changed. prowOf, prow: his
     * base's row of numbers, while his own are in the table. voice, load: see sound_practice() */
    u8 prac, pnew, prowOf, voice[2], load;
    u8 prow[0xA0];
} State;
/* Places in the game's memory. */
#define NONE            0xFF
#define STATIC          0x8034E9A0
#define ROW(id)         (STATIC + (id) * 0xA0)
#define TAKEN           (STATIC + 0x4757)
#define CAPTAIN(t)      S32_(STATIC + 0x46E0 + (t) * 4)
#define S32_(a)         (*(volatile s32*)(a))
#define HIGHCHEM        (STATIC + 0x47F9)
#define STARRED         0x80361B20
#define PICK(t, i)      (0x803C6726 + (t) * 9 + (i))
#define MARK(t, i)      (0x803C675C + (t) * 9 + (i))
#define SPOT(t, i)      (0x803C6738 + (t) * 9 + (i))
#define ROSTER(t, i)    (0x80353BE0 + (t) * 0x5A0 + (i) * 0xA0)
#define CSS             0x803C6028
#define CURSORPOS(p)    (CSS + 0x18 + (p) * 2)
#define SLOTTEAM(c)     (CSS + 0x28 + (c))
#define ICONS           0x800FDE84
#define GRA(h)          U32(0x80371C30 + (h) * 8)
#define MENUS_LOADED    (U16(0x800E877C) == 4)
#define RUNNER(i)       (0x8088EE18 + (i) * 0x154)
#define MATCHPICK(t, i) (0x803C5EA4 + 0x12 + (t) * 18 + (i) * 2) /* MenuMatchInfo.rosterCharID */

static Def* def(Tab* t, int k) { return (Def*)((u8*)t + t->def) + (k - 1); }
static State* st(Tab* t) { return (State*)((u8*)t + t->state); }
static int screen(void) {
    u32 p = U32(0x803CBBCC);
    if (!MENUS_LOADED || p < 0x80003100 || p >= 0x81800000) return -1;
    return U16(p + 2);
}
/* The address that two instructions (lis, addi) of the loaded menus.rel form. */
static u32 hiLo(u32 a, u32 b) { return (U16(a + 2) << 16) + S16(b + 2); }
static u32 cssWork(void) { return hiLo(0x8064F6C4, 0x8064F6C8); }
static u32 menuCursors(void) { return hiLo(0x8064D448, 0x8064D450); }
/* Practice Mode. Free Play has a grid of characters too, drawn and moved by the same functions as the team screen, but it belongs to game.rel
 * and nobody wears a stand-in there: there is one pick, and `prac` says who it is. */
#define PRACTICE    0x80895FD4                     /* g_Practice */
#define PSLOT(p)    (0x8089809C + (p) * 9)         /* g_Minigame.selectSlots: +0 who is wanted, +2 who is loaded */
#define PHAND(p)    (0x808980CB + (p))             /* glove * 2 + bat, 0 = right */
#define PWAIT(p)    (0x80898086 + (p) * 2)         /* frames since the pick changed */
#define PLOADING    S8(0x808980C0)                 /* -1 = no character is being loaded */
#define PAGE_BUTTON (practice() ? 0x10 : 0x400)    /* Z, because X is the hand there. X on the team screen */
static int practice(void) { return U16(0x800E877C) == 5 && U8(0x800E8703) == 2; }
static int practiceGrid(void) { return practice() && U8(PRACTICE + 0x198) == 6 && U8(PRACTICE + 0x195) - 1u < 3u && U8(0x80892AAD) == 10; }
static int onGrid(void) { return screen() == 10 || practiceGrid(); }
static void copy(u32 d, u32 s, int n) {
    while (n-- > 0) {
        U8(d) = U8(s);
        d++;
        s++;
    }
}
static void sound(int id, int bank) { ((void (*)(int, int, int, int))0x800C836C)(id, U8(0x800EFBA4 + bank), 0x3F, 0); }

static int pickMark(Tab* tab, int t, int i) {
    int k = U8(MARK(t, i));
    if (k == 0 || k > (int)tab->n || S8(PICK(t, i)) != def(tab, k)->base) return 0;
    return k;
}
static int rowMark(Tab* tab, int t, int i) {
    int k;
    if (t < 0 || t > 1 || i < 0 || i > 8) return 0;
    k = U8(ROSTER(t, i) + 6);
    if (k == 0 || k > (int)tab->n || S16(ROSTER(t, i) + 0x24) != def(tab, k)->base) return 0;
    return k;
}
/* Stand-in ID -> mark, only inside a scope. */
static int markOf(Tab* tab, int id) {
    State* s = st(tab);
    int k;
    if (s->active)
        for (k = 1; k <= (int)tab->n; k++)
            if (s->sid[k] == id) return k;
    return 0;
}
/* Chemistry between custom k and stock character id. */
static int chemOf(Tab* tab, int k, int id) {
    Def* d = def(tab, k);
    int v = d->chem[id];
    if (v == NONE) {
        v = U8(ROW(d->base) + 0x3B + id);
        if (v > d->cap) v = d->cap;
    }
    return v;
}
static int chemPair(Tab* tab, int a, int b) {
    Def* d = def(tab, a);
    if (d->pair[b - 1] != NONE) return d->pair[b - 1];
    if (def(tab, b)->pair[a - 1] != NONE) return def(tab, b)->pair[a - 1];
    return chemOf(tab, a, def(tab, b)->base);
}

/* ---- colour groups ---- */
static int duplicates(void);
/* The custom at this place of a group. */
static int member(Tab* tab, int g, int o) {
    int k;
    for (k = 1; k <= (int)tab->n; k++)
        if (def(tab, k)->group == g && def(tab, k)->order == o) return k;
    return 0;
}
/* The colour the group's square shows now. */
static int shown(Tab* tab, int g) {
    int k = st(tab)->gsel[g];
    if (k == 0 || k > (int)tab->n || def(tab, k)->group != g) k = member(tab, g, 0);
    return k;
}
/* Which team has picked custom k, -1 nobody. Only outside a scope or after swapOut. */
static int held(Tab* tab, int k) {
    int t, i;
    for (t = 0; t < 2; t++)
        for (i = 0; i < 9; i++)
            if (pickMark(tab, t, i) == k) return t;
    return -1;
}
/* The colour after k, round and round; skip: not one that is picked. 0 = there is no other. */
static int nextColour(Tab* tab, int k, int skip) {
    Def* d = def(tab, k);
    int o = d->order, i, m;
    for (i = 0; i < MAXC; i++) {
        m = member(tab, d->group, ++o);
        if (!m) {
            o = 0;
            m = member(tab, d->group, 0);
        }
        if (m == k || !m) return 0;
        if (!skip || held(tab, m) < 0) return m;
    }
    return 0;
}

/* ---- scopes ---- */
static int customAt(Tab* tab, int page, int cell) {
    int k;
    if (page)
        for (k = 1; k <= (int)tab->n; k++)
            if (def(tab, k)->page == page - 1 && def(tab, k)->cell == cell)
                return def(tab, k)->group ? shown(tab, def(tab, k)->group) : k;
    return 0;
}
static int isUsed(Tab* tab, int id, int css) {
    int t, i;
    for (t = 0; t < 2; t++) {
        if (CAPTAIN(t) == id) return 1;
        for (i = 0; i < 9; i++)
            if (S8(PICK(t, i)) == id || S16(ROSTER(t, i) + 0x24) == id) return 1;
        if (css && (S32_(menuCursors() + 0x20 + t * 4) == id || S32_(cssWork() + 0x20 + t * 4) == id)) return 1;
        if (css && S8(cssWork() + 0x4D + t) == id) return 1;
    }
    if (css && (U8(TAKEN + id) || st(tab)->avoid == id + 1)) return 1;
    return markOf(tab, id) != 0;
}
/* Is LittleCoaks' Gecko code "Duplicate Characters" on? It changes this instruction. Nobody is ever taken then */
static int duplicates(void) { return U32(0x80067BAC) != 0x98A34757; }
/* The i-th choice for a stand-in: first those who are no captains and no colour variants, then anybody. turn: in the select
 * screen the choice rotates, because a random team cannot draw the stand-in. */
static int nextFree(int i, int turn) {
    if (i < 11) i = (i + turn) % 11;
    if (i == 0) return 38;
    if (i == 1) return 37;
    if (i == 2) return 28;
    if (i == 3) return 18;
    if (i == 4) return 15;
    if (i == 5) return 14;
    if (i == 6) return 41;
    if (i == 7) return 40;
    if (i == 8) return 8;
    if (i == 9) return 7;
    if (i == 10) return 39;
    return i - 11;
}
static void panes(Tab* tab, int in);
static void swapIn(Tab* tab) {
    State* s = st(tab);
    int css = screen() == 10, t, i, k, id, n = tab->n, any = 0;
    u32 w = 0, c = 0;
    if (css) {
        w = cssWork();
        c = menuCursors();
    }
    for (k = 0; k < MAXC; k++) s->sid[k] = NONE;
    s->active = 1;
    for (k = 1; k <= n; k++) {
        int need = s->want == k;
        for (t = 0; t < 2; t++)
            for (i = 0; i < 9; i++)
                if (pickMark(tab, t, i) == k || rowMark(tab, t, i) == k) need = 1;
        if (css)
            for (t = 0; t < 2; t++)
                if (s->gridMark[t] == k || s->prevMark[t] == k || U8(w + 0x4D + t) == 64 + k) need = 1;
        if (!need) continue;
        for (i = 0; i < 65; i++) {
            id = nextFree(i, css && s->kind == 0 ? (U32(0x803CBEEC) >> 4) % 11 : 0);
            if (!isUsed(tab, id, css)) break;
        }
        if (i == 65) continue;
        s->sid[k] = id;
        any = 1;
    }
    if (!any) {
        s->active = 0;
        return;
    }
    for (k = 1; k <= n; k++) { /* his stat row, and what the others think of him */
        Def* d = def(tab, k);
        id = s->sid[k];
        if (id == NONE) continue;
        copy((u32)s->row[k], ROW(id), 0xA0);
        for (i = 0; i < 54; i++) s->col[k][i] = U8(ROW(i) + 0x3B + id);
        s->taken[k] = U8(TAKEN + id);
        s->star[k] = U8(STARRED + id);
    }
    for (k = 1; k <= n; k++) {
        Def* d = def(tab, k);
        id = s->sid[k];
        if (id == NONE) continue;
        copy(ROW(id), ROW(d->base), 0xA0);
        for (i = 0; i < d->npatch; i++) U8(ROW(id) + d->patch[i * 2]) = d->patch[i * 2 + 1];
        S16(ROW(id) + 0x24) = id;
        for (i = 0; i < 54; i++) {
            int m = markOf(tab, i), v = m ? chemPair(tab, k, m) : chemOf(tab, k, i);
            U8(ROW(id) + 0x3B + i) = v;
            if (!m) U8(ROW(i) + 0x3B + id) = v;
        }
        U8(STARRED + id) = U8(STARRED + d->base);
    }
    for (t = 0; t < 2; t++)
        for (i = 0; i < 9; i++) {
            k = pickMark(tab, t, i);
            if (k && s->sid[k] != NONE) {
                S8(PICK(t, i)) = s->sid[k];
                if (!duplicates()) U8(TAKEN + s->sid[k]) = 1;
            }
            k = rowMark(tab, t, i);
            if (k && s->sid[k] != NONE) S16(ROSTER(t, i) + 0x24) = s->sid[k];
        }
    for (i = 0; i < 162; i++) {
        k = S8(HIGHCHEM + i) - 64;
        if (k > 0 && k <= n && s->sid[k] != NONE) S8(HIGHCHEM + i) = s->sid[k];
    }
    if (css) {
        for (t = 0; t < 2; t++) {
            k = s->gridMark[t];
            if (k && s->sid[k] != NONE) S32_(c + 0x20 + t * 4) = s->sid[k];
            k = s->prevMark[t];
            if (k && s->sid[k] != NONE) S32_(w + 0x20 + t * 4) = s->sid[k];
            k = U8(w + 0x4D + t) - 64;
            if (k > 0 && k <= n && s->sid[k] != NONE) S8(w + 0x4D + t) = s->sid[k];
        }
        for (k = 1; k <= n; k++) {
            Def* d = def(tab, k);
            id = s->sid[k];
            s->team[k] = NONE;
            if (id == NONE) continue;
            for (i = 0; i < 36; i++)
                if (U8(ICONS + i) == id) s->team[k] = U8(SLOTTEAM(i));
        }
    }
    panes(tab, 1);
}
/* The player badge on a taken square: the same as his captain has. */
static int badge(Tab* tab, int t) {
    State* s = st(tab);
    int j;
    for (j = 0; j < 36; j++)
        if (s->stock[j] == CAPTAIN(t) && !customAt(tab, s->page, j) && S8(SLOTTEAM(j)) >= 0) return S8(SLOTTEAM(j));
    return t;
}
/* Who holds each custom square. Picks must be base ID and mark here. */
static void holders(Tab* tab) {
    State* s = st(tab);
    int k, t, m;
    for (k = 1; k <= (int)tab->n; k++)
        if (s->page && def(tab, k)->page == s->page - 1) U8(SLOTTEAM(def(tab, k)->cell)) = NONE;
    if (duplicates() || practice()) return;
    for (k = 1; k <= (int)tab->n; k++) {
        Def* d = def(tab, k);
        t = held(tab, k);
        if (d->group &&
            d->rule == 1) { /* "each": the square shows a colour that is still free, and is taken when none is left */
            if (k != shown(tab, d->group)) continue;
            if (t >= 0 && (m = nextColour(tab, k, 1)) != 0) {
                s->gsel[d->group] = m;
                if (s->applied == s->page) s->applied = NONE;
                continue;
            }
        }
        if (t >= 0 && s->page && d->page == s->page - 1)
            U8(SLOTTEAM(d->cell)) =
                badge(tab, t); /* a group without that rule: one colour picked takes the square, as in the game */
    }
}
static void swapOut(Tab* tab) {
    State* s = st(tab);
    int css = screen() == 10, t, i, k, id, n = tab->n;
    u32 w, c;
    if (!s->active) return;
    panes(tab, 0);
    for (t = 0; t < 2; t++)
        for (i = 0; i < 9; i++) {
            k = markOf(tab, S8(PICK(t, i)));
            U8(MARK(t, i)) = k;
            if (k) S8(PICK(t, i)) = def(tab, k)->base;
            k = markOf(tab, S16(ROSTER(t, i) + 0x24));
            U8(ROSTER(t, i) + 6) = k;
            if (k) S16(ROSTER(t, i) + 0x24) = def(tab, k)->base;
            k = markOf(tab, S16(MATCHPICK(t, i)));
            if (k) S16(MATCHPICK(t, i)) = def(tab, k)->base;
        }
    for (i = 0; i < 162; i++) {
        k = markOf(tab, S8(HIGHCHEM + i));
        if (k) S8(HIGHCHEM + i) = 64 + k;
    }
    if (css) {
        w = cssWork();
        c = menuCursors();
        for (t = 0; t < 2; t++) {
            k = markOf(tab, S32_(c + 0x20 + t * 4));
            s->gridMark[t] = k;
            if (k) S32_(c + 0x20 + t * 4) = def(tab, k)->base;
            k = markOf(tab, S32_(w + 0x20 + t * 4));
            s->prevMark[t] = k;
            if (k) S32_(w + 0x20 + t * 4) = def(tab, k)->base;
            k = markOf(tab, S8(w + 0x4D + t));
            if (k) U8(w + 0x4D + t) = 64 + k;
        }
        for (k = 1; k <= n; k++) {
            Def* d = def(tab, k);
            id = s->sid[k];
            if (id == NONE) continue;
            for (i = 0; i < 36; i++)
                if (U8(ICONS + i) == id) U8(SLOTTEAM(i)) = s->team[k];
        }
        holders(tab);
    }
    for (k = 1; k <= n; k++)
        if (s->sid[k] != NONE) {
            id = s->sid[k];
            copy(ROW(id), (u32)s->row[k], 0xA0);
            U8(TAKEN + id) = s->taken[k];
            U8(STARRED + id) = s->star[k];
        }
    for (k = 1; k <= n; k++)
        if (s->sid[k] != NONE)
            for (i = 0; i < 54; i++)
                if (!markOf(tab, i)) U8(ROW(i) + 0x3B + s->sid[k]) = s->col[k][i];
    s->active = 0;
}
static void enter(Tab* tab, int kind) {
    State* s = st(tab);
    if (s->depth++) return;
    s->kind = kind;
    s->scene = kind == 1 ? U32(STATIC + 0x474C) : U32(0x803CC1B8);
    swapIn(tab);
}
static void leave(Tab* tab) {
    State* s = st(tab);
    if (s->depth == 0) return; /* the hooks appeared in the middle of the function */
    if (--s->depth) return;
    swapOut(tab);
}

/* ---- pictures ---- */
static u32 rec(u32 scene, int pane) {
    u32 r;
    if (scene < 0x80003100 || scene >= 0x81800000) return 0;
    r = GRA(U16(scene + 0x14) + pane);
    return r >= 0x8039C3E0 && r < 0x803C4BE0 ? r : 0;
}
/* A picture chosen by "frame = character ID". */
static void pane(Tab* tab, int i, int in) {
    State* s = st(tab);
    u32 r = rec(s->scene, i);
    int k;
    if (!r) return;
    /* outside a scope: frame = base ID and the smallest fraction, mark | 0x80. If the game writes a plain "ID << 16" there,
     * the mark lapses. */
    if (in) {
        k = U8(r + 0xA9) - 0x80;
        if (k > 0 && k <= (int)tab->n && s->sid[k] != NONE && U32(r + 0x5C) == (def(tab, k)->base << 16) + 1) {
            U32(r + 0x5C) = s->sid[k] << 16;
            U8(r + 0xA9) = 0;
        }
    } else if ((U32(r + 0x5C) & 0xFFFF) == 0) {
        k = markOf(tab, U32(r + 0x5C) >> 16);
        if (k) {
            U32(r + 0x5C) = (def(tab, k)->base << 16) + 1;
            U8(r + 0xA9) = 0x80 + k;
        }
    }
}
static void panes(Tab* tab, int in) {
    int k = st(tab)->kind, t, i;
    if (k == 1)
        for (t = 0; t < 2; t++) {
            for (i = 0; i < 9; i++) pane(tab, 0x58 + t * 9 + i, in);
            pane(tab, 0xB0 + t, in);
            pane(tab, 0xCA + t, in);
            pane(tab, 0xDE + t, in);
        }
    if (k == 2) {
        pane(tab, 291, in);
        pane(tab, 301, in);
        for (t = 0; t < 2; t++) {
            pane(tab, 0x1B0 + t, in);
            pane(tab, 0x1C4 + t, in);
        }
    }
}
/* Match display: after the game has set "frame = character ID", put the mark on the picture of a custom player. No IDs are
 * swapped during a match: Rio's statistics read the roster at the end of a video frame, which could fall in the middle. */
static void face(Tab* tab, int i, int t, int slot) {
    u32 r = rec(U32(0x803CC1B8), i);
    int k = 0;
    if (!r) return;
    if (t >= 0 && t < 2 && slot >= 0 && slot < 9) k = rowMark(tab, t, slot);
    if (k && U32(r + 0x5C) == def(tab, k)->base << 16) {
        U32(r + 0x5C)++;
        U8(r + 0xA9) = 0x80 + k;
    } else
        U8(r + 0xA9) = 0;
}
/* Roster slot of the n-th next batter; g_GameLogic 0x8089298C. */
static int upcoming(int side, int n) {
    int q = U32(0x80892A68 + side * 4) + n;
    if (q > 9) q -= 9;
    return U32(0x808929C8 + side * 0x50 + q * 8);
}
static void matchFaces(Tab* tab, int id) {
    int i, bat = U32(0x80892990), field = U32(0x80892994);
    if (id == 6) {
        face(tab, 9, field, S16(0x80890AD8));
        face(tab, 10, bat, S16(0x80890970));
        face(tab, 6, bat, upcoming(U32(0x80892998), 1));
    }
    if (id == 7)
        for (i = 0; i < 3; i++) face(tab, 5 + i, field, upcoming(U32(0x8089299C), i));
    if (id == 8)
        for (i = 0; i < 4; i++) face(tab, 5 + i, bat, S16(RUNNER(i) + 0xE2) >= 0 ? S16(RUNNER(i) + 0xE0) : -1);
}
/* R7 = the picture about to be drawn, r29 = its file. */
static void texture(Tab* tab, u32* r) {
    u32 p = U32(0x803CBC9C), a;
    int k, i, n, pic = -1;
    Def* d;
    if (p < 0x8039C3E0 || p >= 0x803C4BE0) return;
    k = U8(p + 0xA9);
    if (k & 0x80) {
        k &= 0x7F;
        if ((U32(p + 0x5C) & 0xFFFF) != 1) return;
    }
    if (k == 0 || k > (int)tab->n) return;
    d = def(tab, k);
    i = (r[7] - 4 - r[29]) >> 5;
    n = U16(r[29]);
    if (n == 440) {
        if (i == d->tHead) pic = 0;
        if (i == d->tName) pic = 1;
    }
    if ((n == 202 && i == d->tGrid) || (n == 102 && i == d->tHud) || (n == 180 && i == d->tSmall)) pic = 2;
    if (pic < 0) return;
    a = (u32)tab + tab->art + d->art;
    a = (a + 31) & ~31;
    r[7] = a + 4 + pic * 32;
}
/* Load_Icon(scene, pane, part, sequence, frame). */
static void icon(Tab* tab, u32* r) {
    State* s = st(tab);
    u32 p = rec(r[3], r[4]);
    int q = r[6], k = 0;
    if (!p) return;
    if (s->iconMark)
        k = s->iconMark == NONE ? 0 : s->iconMark;
    else if (q == 0x83 || q == 0x82 || q == 0x19 || q == 0x0D) {
        k = markOf(tab, r[7]);
        if (k) r[7] = def(tab, k)->base;
    } else
        return;
    U8(p + 0xA9) = k;
}

/* ---- the page ---- */
/* Squares of a page: ours on, or the game's own back. */
static void icons(Tab* tab, int page, int on) {
    State* s = st(tab);
    int k, t, i, c, id;
    if (page)
        for (k = 1; k <= (int)tab->n; k++)
            if (def(tab, k)->page == page - 1 && !(def(tab, k)->group && def(tab, k)->order)) { /* a group's square once */
                c = def(tab, k)->cell;
                U8(ICONS + c) = on ? 0xFE : s->stock[c]; /* 0xFE: not empty, and no character's ID */
                U8(SLOTTEAM(c)) = NONE;
                if (on) {
                    s->locked[c] = U8(CSS + 0x4C + c);
                    U8(CSS + 0x4C + c) = 0;
                    continue;
                }
                U8(CSS + 0x4C + c) = s->locked[c];
                if (s->stock[c] != NONE && !practice())
                    for (t = 0; t < 2; t++)
                        for (i = 0; i < 9; i++) {
                            id = S8(PICK(t, i));
                            if (id >= 0 && id < 54 && !duplicates() && !pickMark(tab, t, i) &&
                                U8(0x800E8558 + id * 6 + 1) == s->stock[c])
                                U8(SLOTTEAM(c)) = badge(tab, t);
                        }
            }
}
static void setPage(Tab* tab, int page) {
    State* s = st(tab);
    int was = s->active, d = s->depth;
    if (d) swapOut(tab);
    icons(tab, s->page, 0);
    s->page = page;
    icons(tab, page, 1);
    if (page) holders(tab);
    if (d) swapIn(tab);
}
/* R3 player, r4 held, r5 pressed, r6 repeat. */
static void moveCursor(Tab* tab, u32* r) {
    State* s = st(tab);
    int p = r[3], j, page, cell;
    s->player = p;
    s->lpress = 0;
    if (!onGrid() || p > 3 || U8(0x800E8703) == 5 || S8(CSS + 0x7F + p) >= 0) return;
    if (r[5] & 0x40) s->lpress = 1; /* L: cursorMoved() changes the colour of the square the cursor ends on */
    if (!(r[5] & PAGE_BUTTON)) return;
    page = s->page + 1;
    if (page > (int)tab->pages) page = 0;
    for (j = 0; j < 4; j++)
        if (j != p && U8(CSS + 0x78 + j) &&
            (customAt(tab, s->page, S16(CURSORPOS(j))) || customAt(tab, page, S16(CURSORPOS(j))))) {
            sound(0x1BA, 3);
            return;
        }
    cell = S16(CURSORPOS(p));
    if (s->page == 0) s->home[p] = cell;
    setPage(tab, page);
    if (page) {
        for (j = (int)tab->n; j > 0; j--)
            if (def(tab, j)->page == page - 1 && S8(SLOTTEAM(def(tab, j)->cell)) < 0) cell = def(tab, j)->cell;
    } else
        cell = s->home[p];
    S16(CURSORPOS(p)) = cell;
    sound(0x1B7, 0);
}
/* CharGrid_moveCursor returns the ID under the cursor. */
static void cursorMoved(Tab* tab, u32* r) {
    State* s = st(tab);
    int k = customAt(tab, s->page, S16(CURSORPOS(s->player))), m, l = s->lpress;
    s->lpress = 0;
    if (practiceGrid()) {
        if (r[3] != 0xFE) k = 0;
        if (k && l && def(tab, k)->group && (m = nextColour(tab, k, 0)) != 0) {
            s->gsel[def(tab, k)->group] = m;
            if (s->applied == s->page) s->applied = NONE;
            k = m;
            sound(0x1B7, 0);
        }
        if (k) r[3] = def(tab, k)->base;
        if (k != s->prac) {
            s->prac = k;
            s->pnew = 1;
        }
        return;
    }
    if (screen() != 10 || s->depth == 0) return;
    if (!k) { /* the cursor is on the very character who is a stand-in now: choose another */
        if (markOf(tab, r[3])) {
            s->avoid = r[3] + 1;
            swapOut(tab);
            swapIn(tab);
            s->avoid = 0;
        }
        return;
    }
    if (r[3] != 0xFE) return;
    if (l && def(tab, k)->group) { /* L on a group's square: its next colour, for both players */
        swapOut(tab);              /* picks as base ID and mark, for held() */
        m = nextColour(tab, k, def(tab, k)->rule == 1 && !duplicates());
        if (m) {
            s->gsel[def(tab, k)->group] = m;
            if (s->applied == s->page) s->applied = NONE;
            k = m;
        }
        sound(m ? 0x1B7 : 0x1BA, m ? 0 : 3);
        s->want = k;
        swapIn(tab);
        s->want = 0;
    } else if (!s->active || s->sid[k] == NONE) {
        s->want = k;
        swapOut(tab);
        swapIn(tab);
        s->want = 0;
    }
    r[3] = s->active && s->sid[k] != NONE ? s->sid[k] : 0xFFFFFFFF;
}
/* L on a picked character: the game is about to ask "was he one of my colour groups?", lbz r3, 0(r8). */
static void lineupL(Tab* tab, u32* r, int t, int slot, int id) {
    State* s = st(tab);
    u32 flag = r[8];
    int k, m = 0;
    r[0] = U8(0x800E8703); /* the game keeps the game mode in r0 here and our entry code used r0 */
    if (screen() != 10 || s->depth == 0 || t < 0 || t > 1 || slot < 0 || slot > 8) return;
    k = markOf(tab, id);
    if (!k || S8(PICK(t, slot)) != id) return;
    U8(flag) = 0;
    r[8] = (u32)&s->zero; /* a custom pick is never one of the game's own groups, whichever stand-in he wears */
    if (!def(tab, k)->group) return;
    swapOut(tab);
    if (pickMark(tab, t, slot) == k)
        m = nextColour(tab, k, !duplicates()); /* never a colour that somebody has, unless duplicates are allowed */
    if (m) {
        U8(MARK(t, slot)) = m;
        S8(PICK(t, slot)) = def(tab, m)->base;
    }
    swapIn(tab);
    if (m) {
        U8(flag) = 1;
        U8(0x803C674A + t * 9 + slot) = chemOf(tab, m, CAPTAIN(t));
    } /* the game redraws the slot; chemistry with the captain */
    sound(m ? 0x1B7 : 0x1BA, m ? 0 : 3);
}
/* Before the grid is drawn: show or hide the custom squares. */
static void grid(Tab* tab) {
    State* s = st(tab);
    u32 it = U32(0x803CC1B8), r;
    int k, i, j, c;
    if (!onGrid() || !rec(it, 47) || !rec(it, 82)) return;
    if (s->item != it) {
        s->item = it;
        s->applied = 0;
    }
    if (s->applied == s->page) return;
    for (i = 0; i < 36; i++) {
        r = rec(it, 47 + i);
        U32(r + 0x58) = (U32(r + 0x58) & 0xFF) | (s->page && !customAt(tab, s->page, i) ? 0x90909000 : 0xFFFFFF00);
    }
    for (c = 0; c < 36; c++) {
        int was = customAt(tab, s->applied, c), id, vis, star;
        k = customAt(tab, s->page, c);
        if (!k && !was) continue;
        id = k ? def(tab, k)->base : s->stock[c];
        vis = id != NONE;
        if (!k && vis && s->locked[c]) id = 0x36;
        star = vis && id < 54 && U8(STARRED + id);
        for (i = 0; i < 4; i++) { /* picture, frame, star, "taken" badge */
            r = rec(it, c + (i == 0 ? 47 : i == 1 ? 3 : i == 2 ? 83 : 119));
            if (!r) continue;
            U32(r + 0x54) = (i < 2 && vis) || (i == 2 && star) ? U32(r + 0x54) | 2 : U32(r + 0x54) & ~2;
            if (i != 2) {
                S16(r + 0x72) = U8(0x800FDE60 + c);
                U32(r + 0x5C) = i == 0 ? 5 << 16 : 0;
                U8(r + 0x68) = 0;
                continue;
            }
            for (j = 0; j < 36; j++) {
                u32 q = rec(it, 83 + j);
                if (j != c && q && (U32(q + 0x54) & 2)) {
                    U32(r + 0x5C) = U32(q + 0x5C);
                    U8(r + 0x68) = U8(q + 0x68);
                    break;
                }
            }
        }
        if (vis) {
            s->iconMark = k ? k : NONE;
            ((void (*)(u32, int, int, int, int))0x800363D8)(it, 47 + c, 1, 0x19, id);
            s->iconMark = 0;
        }
    }
    s->applied = s->page;
}

/* ---- chemistry in a match ---- */
/* Replaces a call: r3 team, r4 and r5 character IDs; sa and sb roster slots. */
static void chem(Tab* tab, u32* r, int sa, int sb) {
    int t = r[3], a = (sa >= 0 && sa < 9) ? rowMark(tab, t, sa) : 0, b = (sb >= 0 && sb < 9) ? rowMark(tab, t, sb) : 0;
    if (a && def(tab, a)->base != r[4]) a = 0;
    if (b && def(tab, b)->base != r[5]) b = 0;
    if (a && b)
        r[3] = chemPair(tab, a, b);
    else if (a)
        r[3] = chemOf(tab, a, r[5]);
    else if (b)
        r[3] = chemOf(tab, b, r[4]);
    else
        r[3] = ((int (*)(int, int, int))0x806AC6EC)(t, r[4], r[5]);
}

/* ---- every frame, main loop ---- */
static void frame(Tab* tab) {
    State* s = st(tab);
    int sc, t, i, k;
    if (!s->init) { /* pictures must start on a multiple of 32: slide each one up */
        for (k = tab->n; k > 0; k--) {
            u32 a = (u32)tab + tab->art + def(tab, k)->art, b = (a + 31) & ~31, n = 0x2400;
            while (n) {
                n -= 4;
                U32(b + n) = U32(a + n);
            }
            ((void (*)(u32))0x800C0770)(b);
            ((void (*)(u32, u32))0x8006E894)(b, 0x2400);
        }
        copy((u32)s->stock, ICONS, 36);
        s->init = 1;
    }
    if (s->depth) {
        s->depth = 1;
        leave(tab);
    }
    if (practice()) {
        int p = U8(PRACTICE + 0x192);
        if (!practiceGrid()) {
            if (s->page) icons(tab, s->page, 0);
            s->page = 0;
            s->item = 0;
            s->applied = 0;
        } else if (s->pnew && PLOADING < 0) { /* the same base: the game sees no change and must load again */
            s->pnew = 0;
            U8(PSLOT(p) + 2) = 0xFF;
            U16(PWAIT(p)) = 0;
            i = s->prac ? def(tab, s->prac)->base : S8(PSLOT(p));
            t = i >= 0 ? U8(ROW(i) + 0x26) * 2 + U8(ROW(i) + 0x27) : 0;
            if (s->prac) {
                Def* d = def(tab, s->prac);
                int a = U8(ROW(i) + 0x26), b = U8(ROW(i) + 0x27);
                for (k = 0; k < d->npatch; k++) {
                    if (d->patch[k * 2] == 0x26) a = d->patch[k * 2 + 1];
                    if (d->patch[k * 2] == 0x27) b = d->patch[k * 2 + 1];
                }
                t = a * 2 + b;
            }
            U8(PHAND(p)) = t;
        }
        return;
    }
    s->prac = 0;
    if (!MENUS_LOADED) {
        s->page = 0;
        s->item = 0;
        s->applied = 0;
        for (k = 0; k <= MAXG; k++) s->gsel[k] = 0;
        return;
    }
    sc = screen();
    if (sc != 10) {
        if (s->page) {
            icons(tab, s->page, 0);
            s->page = 0;
        }
        s->item = 0;
        s->applied = 0;
        for (t = 0; t < 2; t++) s->gridMark[t] = s->prevMark[t] = 0;
        if (sc >= 1 && sc <= 9)
            for (t = 0; t < 2; t++)
                for (i = 0; i < 9; i++) {
                    U8(MARK(t, i)) = 0;
                    if (sc < 9) U8(ROSTER(t, i) + 6) = 0;
                }
        if (sc >= 1 && sc <= 9)
            for (k = 0; k <= MAXG; k++) s->gsel[k] = 0; /* a new team select starts with each group's first colour */
    }
}

/* practice_loadCharacter(team, slot, character, hand): only the player's own pick comes with a hand. It copies the row of
 * the table of numbers, so the base's row is ours for that moment, mark included. */
static void practiceRow(Tab* tab, u32* r, int in) {
    State* s = st(tab);
    int k = s->prac, i;
    if (in && k && practice() && (s32)r[6] >= 0 && r[4] == 0 && r[5] == def(tab, k)->base) {
        Def* d = def(tab, k);
        copy((u32)s->prow, ROW(d->base), 0xA0);
        for (i = 0; i < d->npatch; i++) U8(ROW(d->base) + d->patch[i * 2]) = d->patch[i * 2 + 1];
        U8(ROW(d->base) + 6) = k;
        s->prowOf = d->base + 1;
    }
    if (!in && s->prowOf) {
        copy(ROW(s->prowOf - 1), (u32)s->prow, 0xA0);
        s->prowOf = 0;
    }
}
/* His name beside the grid, and whether the line below says that L changes the colour, for which the game asks his base. */
static void practiceName(Tab* tab) {
    int k = st(tab)->prac;
    u32 r = rec(U32(0x803CC1B8), 13);
    if (!r || !practiceGrid()) return;
    if (k && U32(r + 0x5C) == def(tab, k)->base << 16) {
        U32(r + 0x5C)++;
        U8(r + 0xA9) = 0x80 + k;
    } else
        U8(r + 0xA9) = 0;
    r = rec(U32(0x803CC1B8), 7);
    if (k && r && U8(PRACTICE + 0x195) == 2) U32(r + 0x54) = def(tab, k)->group ? U32(r + 0x54) | 2 : U32(r + 0x54) & ~2;
}

static void page(int id, u32* r, Tab* tab) {
    int k;
    if (id == 24 || id == 25) practiceRow(tab, r, id == 24);
    if (id == 26) practiceName(tab);
    if (id == 13) {
        texture(tab, r);
        return;
    }
    if (id == 1) frame(tab);
    if (id == 2) enter(tab, 0);
    /* characterSelectScreen. While Rio starts a match from a HUD file, Rio's own code in the middle of this function
     * (0x80066A48) writes plain IDs into the batting order; stand-ins would not match them and players would lose their
     * positions. Its phase byte 0x802EC01F is 2 when that is over. */
    if (id == 9 && (U32(0x80066A48) == 0x3AE10038 || U8(0x802EC01F) == 2)) enter(tab, 0);
    if (id == 3) leave(tab);
    if (id == 4 || id == 5) enter(tab, id - 3);
    if (id >= 6 && id <= 8) matchFaces(tab, id);
    if (id == 19 || id == 20) { /* a random team must never draw a stand-in (matters with duplicates on) */
        State* s = st(tab);
        if (s->active)
            for (k = 1; k <= (int)tab->n; k++)
                if (s->sid[k] != NONE) {
                    if (id == 19) {
                        s->held[k] = U8(TAKEN + s->sid[k]);
                        U8(TAKEN + s->sid[k]) = 1;
                    } else
                        U8(TAKEN + s->sid[k]) = s->held[k];
                }
    }
    if (id == 10) moveCursor(tab, r);
    if (id == 18) cursorMoved(tab, r);
    if (id == 11) grid(tab);
    if (id == 21) lineupL(tab, r, r[27], r[26] & 0xFF, r[6]); /* characterSelectControls */
    if (id == 22) lineupL(tab, r, r[31], r[26] & 0xFF, r[5]); /* the same while changing positions (after R) */
    if (id == 12) icon(tab, r);
    if (id == 14) {
        k = markOf(tab, r[3]);
        if (k) r[3] = def(tab, k)->base;
        if (practice()) k = st(tab)->prac;
        st(tab)->picked = k;
    }
    if (id == 15) chem(tab, r, S16(r[26] + 0x60), S16(r[31] + 0xE0));
    if (id == 16) chem(tab, r, S16(r[29] + 0x178), S16(r[24] + 0x178));
    if (id == 17) chem(tab, r, S16(r[7] + r[9] - 2), S16(r[7] - 2 + S16(r[30] + 0x1B8A) * 0x268));
}
