# Extra park pages

Up or Down on Select Ball Park shows another page of parks. Each extra park is a second look for a stock park. USA disc, Project Rio 2.3.0.

- `menu.s` and `park.s` contain the page code. Use `sh build.sh 3` to regenerate the three-page file used in the
  [offline tests](../docs/WORKSHOP.md). A one-page build omits the hazard choices.
- `make_pages.py DISC OUT PAGE PACK...`: renames ordinary park packs so they apply only to that page.

**How it works:** the code changes byte 7 of each park picture by the page number, in the menu file and again when the park loads. Rio names
textures from their bytes, so the extra page gets its own names. The first extra page keeps stock hazards. The page is kept in
`g_d_GameSettings + 0x57`.

**Tested 2026-12-22**, offline, from the title screen with a stock disc: NNL Stadium (also at night), Waluigi Stadium, Birdo Park, Sunset
Jungle and stock Mario Stadium. NNL and stock Mario each finished one inning. The tester zip was installed by hand in a clean Rio.

**Known:** picture 9 of Mario Stadium is redrawn by the game and never stays marked. Stats name the stock park. Not tested: online play,
Windows, Mac, starting from a HUD file after choosing an extra page.

Runs are in `mssb-league-evidence` (`tools/slots_*.py`, `runs/slots_*`, `runs/kit1`).

## Hazard pages (2026-12-22)

`sh build.sh 3` adds two more pages. `hazards.py` lists every change and writes `hazards.inc`.

- **Page 2, no hazards:** the patch sites of "Hazardless Stadiums" (LittleCoaks, PeacockSlayer, DannyBoy, `ProjectRio/gecko`), for this page only.
- **Page 3, more hazards:** fills the empty entries of the game's placement lists: 10 plants, 10 Thwomps, 10 fireball spots, 5 tornado
  machines, 5 barrel cannons. Not Klaptraps: a 4th reads past the 3 entries of `lbl_3_data_1B824`.
- **Tested:** every park and page above finished a 3-inning game with no emulator errors, and every added hazard reacted to a placed ball
  (`runs/fast_*`, `runs/haz_*`). `mssb-hazards-test-1.zip` has the three-page build (hand-installed in a clean Rio, one full game: `runs/kit2`); the extra parks zip still has the one-page build.
  In one sitting Birdo Park went 10 plants, then 6 on the normal page, then 0 (`runs/carry1`, `tools/haz_carry.py`).

**Night sign:** Mario Stadium's round scoreboard sign is mirrored by day and not at night, so packs show it backwards at night. The code
gives the night one (picture 110) its own name and `make_pages.py` writes a flipped copy.
