# emutest on Windows

Two ways to use the emulator tests on Windows: run the harness itself (Docker Desktop), or play
the same input movie in your own Dolphin and look at the screen.

## Running the harness (Docker Desktop)

Install Docker Desktop (Linux containers) and Python 3.8+. In PowerShell, from the repository:

```powershell
$retail = "D:\Games\Mario Superstar Baseball (US).iso"   # or the extracted folder
py tools\emutest\emutest.py run --disc D:\Games\mssb_mod.iso --reference $retail
```

The first run builds the `mssb-emutest` image (Debian's Dolphin 2503, a few minutes) and the
golden (two runs of the retail disc, about 3 minutes); after that a run takes about 90 seconds and
prints PASS, FAIL, INCONCLUSIVE (a check could not judge), INVALID, UNLOCKED, UNGUARDED or
HARNESS_ERROR. The report, the captured frames and the logs
are in `.scratch\emutest\runs\<run id>\` (`report.md` first). They are pictures and memory of your
own game: don't share them.

Other commands:

```powershell
py tools\emutest\emutest.py goto char_preview --disc D:\Games\mssb_mod.iso   # play to a screen, save frames + memory
py tools\emutest\emutest.py audit --disc D:\Games\mssb_mod.iso --reference $retail   # Tier 0, no emulator
py tools\emutest\emutest.py runs                     # every run so far
py tools\emutest\emutest.py compare                  # the last run against the one before
py tools\emutest\emutest.py replay <run id>          # play a past run again, check it reproduces
```

## M1 by hand: the character preview in your own Dolphin

What the Tier 1 scenario does, so you can watch it: boot, main menu, Minigames, Bob-omb Derby,
character select. The select screen's 3D figure is the character built from the ARAM body with
the track-15 animation bank, which is what an imported model or animation changes.

1. Use Dolphin **2503** (the version the harness pins). Other versions may play the movie
   differently.
2. Write the movie (the same one the harness plays):
   `py tools\emutest\dtm.py build tools\emutest\scenarios\tier1_preview.json tier1_preview.dtm`
3. In Dolphin, select the disc in the game list (do not start it), then **Movie > Play Input
   Recording...** and pick `tier1_preview.dtm`. The movie forces single core, DSP HLE, fast disc
   and a fresh memory card (it creates a save file: that is part of the path).
4. About 45 seconds after the movie starts (frame 2184 counted from the game's own video init;
   `report.md` lists it as `checkpoint.preview_ready`) the character select shows **Bowser Jr.**
   in the left panel. The harness captures the next 90 frames (`target\frames\S1\` in the run
   folder); the same pose should be on your screen. The movie's last press comes about a second
   before that; then Dolphin gives the controller back to you.
5. Optional, with Dolphin Memory Engine: the preview slot is `slotPtrs[0]` at `0x80371198`
   (`g_hugeAnimStruct 0x8036E548 + 0x2C50`); follow the pointer, then `+0x252` (s8) is the
   charID (19) and `+0x62` (s16) the animation ID (105 = sequence 0 of track 15). The menu
   scene state is `*(0x803CBBCC) + 2` / `+4` (u16), the load state `0x803712BF` (0 = loaded).
   More addresses: `tools\emutest\addr.py`.

On Windows the pixels can differ from the Linux golden (another GPU driver): the harness's frame
check is Linux-only; the screen should only look the same.

## Changing what the test checks

The files that define the checks (scenarios, routes, oracles, thresholds.json, expected.json,
the Dockerfile and the datamap decoders the predictions use) are pinned by
`tools\emutest\LOCK.json`. If any differs, every verdict is marked UNLOCKED and the run can
never PASS. To change a check on purpose: edit, run, then `py tools\emutest\emutest.py lock` and
commit LOCK.json in its own commit whose message starts with "relock:" and says why. The
canaries (deliberately broken inputs in `expected.json`) run next to every full run; if one of
them stops failing the way it should, the run is INVALID: the suite has been weakened.
