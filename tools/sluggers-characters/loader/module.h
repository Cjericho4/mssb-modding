/* What hitbox.c and sound.c use, besides the small functions of page.c. The program puts the numbers of the characters behind the code:
 * per character one word that says which numbers are given, then the numbers. */
typedef struct {
    u32 data, stride, state, active;
} ModRow;
#define MOD_hitbox 0
#define MOD_sound  1
#define MODROW(m)  ((ModRow*)ROOT->mods + MOD_##m)
static const u32* moddata(ModRow* m, Tab* tab, int k) {
    const u32* d;
    if (!m->active || k < 1 || k > (int)tab->n) return 0;
    d = (const u32*)(m->data + (k - 1) * m->stride);
    return d[0] ? d : 0;
}
#define MODULE_DATA(tab, m, k) moddata(MODROW(m), tab, k)
#define MODULE_STATE(tab, m)   (MODROW(m)->state)
#define GIVEN(d, i)            ((d)[0] >> (i) & 1)
