/* Own hitboxes for new characters. The numbers are named in hitbox.json; number n is d[n + 1].
 *   0 to 8    the nine catching numbers of a fielder's record (+ 0xE8), final, with the game's size factor already in
 *   9         his body height for collisions (+ 0x16C), the same
 *   10 to 18  one row of the batting table (0x807B84F8 + 36 x character ID). The last one, blunt, is a float: 0.0 or 1.0
 *   19 to 21  one row of the table for being hit by a pitch (0x807B8CFC + 3 x family), in cm
 *
 * Fielders: the game fills its own record per fielder, so ours are written there, once.
 * Batter: the game reads the two rows of his character ID during the whole at-bat. Only one man bats, so the rows of his
 * base are his while he is up, and stock again before the next man is read. Everything works on the 32 bits of the numbers.
 */
#include "module.h"
void hitbox_fielder(u32* r, Tab* tab);
void hitbox_batter(u32* r, Tab* tab);

#define HB_MODE        U8(0x800E8703) /* 0 = a normal match, and practice() is one for us, too. Minigames, Toy Field and challenge stay stock */
#define HB_BAT_TEAM    U32(0x80892990)
#define HB_FIELD_TEAM  U32(0x80892994)
#define HB_BAT_ROW(id) (0x807B84F8 + (id) * 36)
#define HB_HBP_ROW(id) (0x807B8CFC + U8(0x800E8558 + (id) * 6 + 2) * 3)

/* id: the base's ID + 1 while his rows are ours. Then the stock numbers, then what we put there. */
typedef struct {
    u32 id, bat[9], hbp[3], ours[9], oursHbp[3];
} HbKept;

static int hb_mark(Tab* tab, u32 team, int slot) {
    if ((HB_MODE != 0 && !practice()) || team > 1 || slot < 0 || slot > 8) return 0;
    return rowMark(tab, (int)team, slot);
}

void hitbox_fielder(u32* r, Tab* tab) {
    u32 f = r[28];
    u32 team = HB_FIELD_TEAM;
    int slot = S16(f + 0x178), k = hb_mark(tab, team, slot), i;
    const u32* d;
    if (!k || S16(f + 0x17A) != S16(0x80353BE0 + team * 0x5A0 + slot * 0xA0 + 0x24))
        return; /* the record must be this very man */
    d = MODULE_DATA(tab, hitbox, k);
    if (!d) return;
    for (i = 0; i < 9; i++)
        if (GIVEN(d, i)) U32(f + 0xE8 + i * 4) = d[i + 1];
    if (GIVEN(d, 9)) U32(f + 0x16C) = d[10];
}

static void hb_put_back(HbKept* s) {
    u32 b, h;
    int i;
    if (!s->id) return;
    b = HB_BAT_ROW(s->id - 1);
    h = HB_HBP_ROW(s->id - 1);
    s->id = 0;
    for (i = 0; i < 9; i++)
        if (U32(b + i * 4) != s->ours[i])
            return; /* not what we wrote: the game's code was loaded again and its table is stock */
    for (i = 0; i < 3; i++)
        if (U8(h + i) != s->oursHbp[i]) return;
    for (i = 0; i < 9; i++) U32(b + i * 4) = s->bat[i];
    for (i = 0; i < 3; i++) U8(h + i) = (u8)s->hbp[i];
}

void hitbox_batter(u32* r, Tab* tab) {
    HbKept* s = (HbKept*)MODULE_STATE(tab, hitbox);
    u32 team = HB_BAT_TEAM, b, h;
    int slot = (int)r[3], k, i, id;
    const u32* d;
    hb_put_back(s);
    k = hb_mark(tab, team, slot);
    if (!k) return;
    d = MODULE_DATA(tab, hitbox, k);
    if (!d) return;
    id = S16(0x80353BE0 + team * 0x5A0 + slot * 0xA0 + 0x24); /* his base's ID: rowMark has checked it */
    b = HB_BAT_ROW(id);
    h = HB_HBP_ROW(id);
    for (i = 0; i < 9; i++) {
        s->bat[i] = U32(b + i * 4);
        s->ours[i] = GIVEN(d, 10 + i) ? d[11 + i] : s->bat[i];
    }
    for (i = 0; i < 3; i++) {
        s->hbp[i] = U8(h + i);
        s->oursHbp[i] = GIVEN(d, 19 + i) ? d[20 + i] & 0xFF : s->hbp[i];
    }
    for (i = 0; i < 9; i++) U32(b + i * 4) = s->ours[i];
    for (i = 0; i < 3; i++) U8(h + i) = (u8)s->oursHbp[i];
    s->id = (u32)id + 1;
}
