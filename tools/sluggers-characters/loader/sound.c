/* Own voices for new characters. The numbers are named in sound.json; number n is d[n + 1].
 *   0 to 3    his sound file for a match, as an entry of the game's list of sound files
 *   4 to 7    the sound file of the menus with the voices of all new characters, the same in every row
 *   8         his first voice (FX number). The other voices have the game's own distances to it, 0 to 11
 *   9         his voice when he is picked on the team screen
 *   10        the first of three sounds of an iron bat (bunt, normal, perfect), 0 = none
 *
 * The game knows a voice by character ID: table[ID] + number of the moment. Our characters share the ID of their base, so for
 * every call we have to find out WHO speaks: the caller has his record in a register, or it is the batter or the pitcher.
 * If a voice is not in memory, the game's own number stays. All of this only looks at the game's memory, so two computers in
 * an online game always decide the same. */
#include "module.h"
void sound_group(u32* r, Tab* tab);
void sound_menu(u32* r, Tab* tab);
void sound_file(u32* r, Tab* tab);
void sound_start(u32* r, Tab* tab);
void sound_contact(u32* r, Tab* tab);
void sound_voice(u32* r, Tab* tab);
void sound_practice(u32* r, Tab* tab);

#define SD_GAME          0x8063F094 /* where game.rel begins */
#define SD_PUSH          0x806CFFDC /* soundBank_pushCharacterGroup */
#define SD_TABLE()       hiLo(0x806CF2C0, 0x806CF2CC) /* characterSoundArray, u16 per character ID */
#define SD_LOADED(fx)    ((int (*)(int))0x800CAE90)(fx) /* dataGetFX */
#define SD_LOAD_SLOT     U8(0x800EFBA2) /* audioFileDescriptors + 0x39A: whose voices are being loaded, 0 to 17 */
#define SD_BATTER        0x80890970 /* roster slot, then character ID */
#define SD_PITCHER       0x80890AD8
#define SD_FILES         0x800EF508 /* the game's list of sound files, 16 bytes each */
#define SD_MENU          37 /* the sound file of the menus */
#define SD_FIRST_GROUP   0x100

#define SD_UNLOAD(id)    ((void (*)(int))0x806CFB44)(id) /* soundBank_unloadCharacter */
#define SD_PRACTICE(i)   S16(PRACTICE + 0x15A + (i) * 2) /* the two characters whose voices Practice has loaded, -1 = nobody */
#define SD_FAMILY(id)    U8(0x800E8558 + (id) * 6 + 2)

/* Is this voice there? In Practice only those of the pick are, and somebody whose voice is not stays silent, as the game has it. So there our
 * number is right in any case: with the one of his base, a Mii would speak like Mario, whose voices are always loaded. */
static int sd_there(u32 fx) { return practice() || SD_LOADED(fx); }
/* The numbers of the man in this slot, 0 if he is an original character. */
static const u32* sd_row(Tab* tab, u32 team, int slot, int id) {
    int k = hb_mark(tab, team, slot);
    if (!k || def(tab, k)->base != id) return 0;
    return MODULE_DATA(tab, sound, k);
}
static const u32* sd_of(Tab* tab, u32 team, u32 man) { return sd_row(tab, team, S16(man), S16(man + 2)); }
/* An index with which the game reads our number out of its own table: index * 2 + table = address of the number. */
static u32 sd_index(const u32* d) { return ((u32)&d[9] + 2 - SD_TABLE()) >> 1; }

/* requestAudioGroupLoad, which reads the menu's file when the game starts: r0 = the list (our entry code used r0), r3 = 16 * number. */
void sound_menu(u32* r, Tab* tab) {
    const u32* d = r[3] == SD_MENU * 16 ? MODULE_DATA(tab, sound, 1) : 0;
    r[0] = d ? (u32)&d[5] - r[3] : SD_FILES;
}
/* audioFileLoaderTask is about to read a file: r3 = its entry in the list, r31 = the task. */
void sound_file(u32* r, Tab* tab) {
    const u32* d = 0;
    int k, slot = SD_LOAD_SLOT;
    if (U8(r[31] + 25) == SD_MENU) {
        d = MODULE_DATA(tab, sound, 1);
        if (d) r[3] = (u32)&d[5];
    } else if (U32(r[31] + 20) == SD_PUSH && practice()) {
        k = st(tab)->load;
        if (!k) st(tab)->voice[1] = 0; /* Free Fielding reads the voices of the next batter */
        st(tab)->load = 0;
        d = MODULE_DATA(tab, sound, k & 0x7F);
        if (d) r[3] = (u32)&d[1];
    } else if (U32(r[31] + 20) == SD_PUSH && HB_MODE == 0) {
        k = rowMark(tab, slot >= 9, slot >= 9 ? slot - 9 : slot);
        d = MODULE_DATA(tab, sound, k);
        if (d) r[3] = (u32)&d[1];
    }
}
/* A sound file is in memory and its group gets registered under the number of the base's group. Ours have their own. */
void sound_group(u32* r, Tab* tab) {
    int id = U16(U32(r[4]) + 4);
    if (id >= SD_FIRST_GROUP) r[3] = id;
}

/* practice_loadCharacterVoices(): in the first frame it looks whether somebody of the same family is loaded, and else reads the voices of the
 * pick, in the second place if the first is taken. A new character has the family of his base, so the game would take the one for the other. We
 * keep who is in the two places (`voice`, a mark or 0) and throw out the wrong one before the game looks. The sounds lie on a stack: whoever
 * is in the first place can only go after the second. `load`: who will be read, a mark + 0x80. Mario's family (0) is there from the start. */
void sound_practice(u32* r, Tab* tab) {
    State* s = st(tab);
    int type = U8(PRACTICE + 0x193), id, k = 0, i;
    if (!practice() || U8(PRACTICE + 0x1D9)) return;
    s->load = 0;
    if (type == 4) {
        k = s->prac;
        id = S8(PSLOT(U8(PRACTICE + 0x192)));
        if (k && def(tab, k)->base != id) k = 0;
    } else if (type == 1 || type == 2)
        id = 1;
    else
        return;
    for (i = 0; i < 2; i++)
        if (SD_PRACTICE(i) < 0) s->voice[i] = 0;
    if (id <= 0) return;
    for (i = 0; i < 2; i++)
        if (SD_PRACTICE(i) >= 0 && SD_FAMILY(SD_PRACTICE(i)) == SD_FAMILY(id)) {
            if (s->voice[i] == k) return;
            break;
        }
    if (i < 2) {
        SD_UNLOAD(SD_PRACTICE(1));
        SD_PRACTICE(1) = -1;
        if (i == 0) {
            SD_UNLOAD(SD_PRACTICE(0));
            SD_PRACTICE(0) = -1;
        }
    }
    s->voice[SD_PRACTICE(0) >= 0] = k;
    s->load = k | 0x80;
}

/* playCharacterSound(character ID, moment). r11 = return address. */
void sound_voice(u32* r, Tab* tab) {
    u32 at = r[11] - 4 - SD_GAME, man = 0, team = HB_FIELD_TEAM;
    const u32* d = 0;
    int k, slot;
    /* fielders: animations, throws, collisions */
    if (at == 0x60FBC) man = r[6];
    if (at == 0x61C88 || at == 0x61DF8 || at == 0x61E80 || at == 0x61FB4) man = r[24];
    if (at == 0xAC9AC || at == 0xAC9C8 || at == 0xAC9D8) man = r[28];
    if (at == 0x4E160 || at == 0x4E17C) man = r[29];
    if (at == 0x254D8) man = r[30];
    if (at == 0x262A8 || at == 0x2FA9C) man = r[31];
    if (man) man += 0x178;
    /* the batter: home run scenes, hit by a pitch */
    if (at == 0x240E0 || at == 0x24580 || at == 0x648D0) man = SD_BATTER;
    /* runners */
    if (at == 0x63838) man = RUNNER(r[31] - 9) + 0xE0;
    if (at == 0x7F8CC) man = r[30] + 0xE0;
    if (man == SD_BATTER || at == 0x63838 || at == 0x7F8CC) team = HB_BAT_TEAM;
    if (man) d = sd_of(tab, team, man);
    /* these have the model's record: its file ID says who it is, see files.s */
    if (at == 0x63BC4) man = r[27];
    if (at == 0x64C84 || at == 0x64CAC) man = r[28];
    if (at == 0x63BC4 || at == 0x64C84 || at == 0x64CAC) {
        k = U8(man + 0x253) - 95;
        if ((HB_MODE == 0 || practice()) && k > 0 && k <= (int)tab->n && def(tab, k)->base == r[3]) d = MODULE_DATA(tab, sound, k);
    }
    /* the most valuable player */
    if (at == 0x65EE4) {
        team = S8(0x80353B91) < 0;
        slot = S8(0x80353B91 + team);
        d = sd_row(tab, team, slot, r[3]);
    }
    if (d && sd_there(d[9] + r[4])) r[3] = sd_index(d);
}

/* The moment of the hit: a DK and a Petey have their own sound instead of everything else. Not the new characters on their places. */
void sound_contact(u32* r, Tab* tab) {
    const u32* d = sd_of(tab, HB_BAT_TEAM, SD_BATTER);
    if (d && sd_there(d[9])) r[3] = sd_index(d);
}

/* sndFXStartEx(number, ...): every sound that starts. r11 = return address. */
void sound_start(u32* r, Tab* tab) {
    u32 at = r[11] - SD_GAME;
    int fx = r[3], n;
    const u32* d;
    if (r[11] == 0x80062920) { /* playPlayerSelectedSound */
        d = MODULE_DATA(tab, sound, st(tab)->picked);
        st(tab)->picked = 0;
        if (d && SD_LOADED(d[10])) r[3] = d[10];
        return;
    }
    if (at < 0x8CD74 || at >= 0x8D9C0) return; /* handleGameSound: batter and pitcher */
    d = sd_of(tab, HB_BAT_TEAM, SD_BATTER);
    if (d) {
        n = fx - U16(SD_TABLE() + S16(SD_BATTER + 2) * 2);
        if ((n == 0 || n == 2 || n == 3) && sd_there(d[9] + n)) {
            r[3] = d[9] + n;
            return;
        }
        n = fx == 0x153 ? 0 : fx == 0x183 ? 1 : fx == 0x184 ? 2 : -1;
        if (d[11] && n >= 0 && SD_LOADED(d[11] + n)) {
            r[3] = d[11] + n;
            return;
        }
    }
    d = sd_of(tab, HB_FIELD_TEAM, SD_PITCHER);
    if (!d) return;
    n = fx - U16(SD_TABLE() + S16(SD_PITCHER + 2) * 2);
    if ((n == 5 || n == 6) && sd_there(d[9] + n)) r[3] = d[9] + n;
}
