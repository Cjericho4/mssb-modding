# Proposal: practice-mode scenes for emutest (P4) — batting stance + swing, pitching

For the coordinator to review and install into the locked `tools/emutest` (then relock). It
settles EMUTEST_DESIGN.md §8 P4: **practice mode isolates one P1-chosen character with no CPU
picks and no RNG on screen**, so the Tier 2 batting (S2/S3) and pitching (S4) scenes run in
~3,650 emulated frames each, with the bone oracle on both links. Developed and run from a copy
of `tools/emutest` (`.scratch/emu_practice/emutest`, made from HEAD 576a69d); every run below
says UNLOCKED only because the copy differs from LOCK.json.

## What it adds

| file | change |
|---|---|
| `scenarios/routes.json` | watches `slot1_char`, `slot9_char`, `slot9_anim`; break `slot_fills` (fn_8001758C, 40 hits); routes `practice_menu`, `practice_free_batting`, `practice_batter`, `practice_free_pitching`, `practice_pitcher` with arrival checkpoints |
| `scenarios/grids.json` (new) | the practice character grid (cells = main.dol `lbl_800FDE84`, start cell, locked cells on a fresh card) |
| `scenarios/practice_batting.json` (new) | S2 stance (120 frames) + S3 swing (28 frames) of the batter, `$character` (default Mario) |
| `scenarios/practice_pitching.json` (new) | S4 regular throw (100 frames) of the pitcher, `$character` (default Mario) |
| `scenario.py` | grid steps `{frame, grid, target: "$character", spacing}` expand to D-pad presses; `until` / `follow` capture anchors; `movie_to_end` |
| `dolphin_session.py` | exact capture starts: a capture armed by a breakpoint hit (with a `regs` filter), a watch, or the end of another capture, then polled at retrace callbacks with the CPU held until a slot field equals a value (`follow_capture`); its first frame is read at that callback |
| `oracles/bones.py` | `lead_blend_frames` N: up to N *leading* frames that blend from the previous animation are timed (anim_timing) but left out of the bone links' required count; any other blend still makes a link INCONCLUSIVE |
| `oracles/memory.py` | `where`: pick the breakpoint hit whose values match (the slot-9 fill of the batter, not of the preview) |
| `fixtures.py` | N3 takes `track` (default 15; only track 15 also writes the ARAM copy) |
| `emutest.py` | `run`/`golden --param NAME=VALUE` (e.g. `character=10`); canary specs get the same `$params`; params in report and run.json |
| `expected.json` | suites `practice_batting` and `practice_pitching`: target PASS; canaries N5 (one frame of polls dropped → `checkpoint.practice_chosen` DESYNC) and N3 (bone 5 renamed in the chosen character's track 10 seq 2 / track 18 seq 3 → `bones.source.S3`/`S4` ANIM_TRACK_DROPPED, `audit.bank_bones` ANIM_TRACK_DROPPED) |
| `test_emutest.py` | PracticeTest: grid moves (measured cases), compiled anchors, movie length |

`swing_import_test.py` (here, not for tools/emutest): step 4's export → edit → import recipe.

## Install

```
git apply tools/datamap/emutest_proposal/practice/emutest_practice.patch
python3 tools/emutest/emutest.py lock      # commit alone: "relock: practice batting/pitching scenes"
```

The patch is against `tools/emutest` at HEAD 576a69d and does not include the G0–G3 proposal
(`../emutest_fixture.patch`, `../expected.json`). Both edit `emutest.py` and `expected.json`
in different places; if the G proposal goes in first, re-apply this one with `git apply -3`
(the expected.json suites are separate keys).

## P4 findings (pilot, retail GYQE01, frames counted from the game's VIInit)

* **Menu path.** Main menu: Down ×4 → *Practice* (gameMode 2 at 1973), NOW LOADING (the practice
  field's nine fielders fill slots 0..8: charIDs 1, 21, 22, 20, 23, 43, 44, 16, 45), then
  **Select Practice**: Pitching, Batting, Fielding, Baserunning, Free Play (cursor on Pitching).
  The lessons (e.g. Batting → *Hitting / Charge Swings / Bunts / Star Swings*) always use **Mario
  batting against Luigi** with tutorial text boxes: no character choice. **Free Play** →
  *Free Batting / Free Pitching / Free Batting and Baserunning / Free Fielding* → **Select
  Character**: the exhibition roster grid (12 × 3, `lbl_800FDE84`), cursor on Mario, 3D preview
  of the hovered character in **slot 9** (team 0, variant 1, extra pose 105/106). X switches the
  batting side, L the colour, R random; none is pressed.
* **Choosing any character.** The cursor stops on every non-empty cell including locked "?"
  cells, so a route goes Down to row 1 (no empty cells), Right/Left to the column, then Up/Down.
  Measured: Down + Right ×10 → Wario (10); Down + Right ×3 + Up → Peach (4). On the fresh card
  every run gets, Dixie, Baby Luigi, Toadette, Monty, Petey and Hammer Bro are locked; colour
  variants are not on the grid (L cycles them; not routed). The preview reloads only where the
  cursor rests (~22 frames after the last press).
* **Free Batting** (`practice_batting`): the batter fills **slot 9, team 1, slotKind 9, variant
  1** (the hi-detail body from ARAM), is **remapped** (boneRemap set, like the M1 preview, no
  remap callback), and stands in (75) against a **pitching machine** (no pitcher character)
  that throws every 313 frames. Nothing random is on screen before the first pitch arrives
  (stance + 174 frames). An **A press swings at any time in the stance**, ball or not: 77
  (sequence 2, 12 updates; its first frame blends 0.5 from the stance) → 80 (sequence 5,
  follow-through, 16 updates, no blend) → 78 (blended) → 75. The stance is 60 raw units; at its
  end the game re-dispatches 75 with a 10-frame blend (it does not wrap the pipe).
* **Bank: the practice batter plays track 10, not track 2** (animations.md §1 was right).
  Tracks 2 and 10 hold byte-for-byte identical decoded data for sequences 0–5 (all but 6, 7, 27,
  28) on retail, so the bone oracle cannot tell them apart on a retail disc; edits do: N3 on
  track 10 drops the bone in the game, and the same +30° swing edit written to **track 2 only**
  leaves every frame and bone identical to the golden (run `..._6de8` below).
* **Free Pitching** (`practice_pitching`): the chosen character fills **slot 0, team 0,
  slotKind 0, variant 0 = the low-detail disc body** (subfile c*19+1; the hi body gives
  WRONG_SKELETON), no remap for a right-hander, **no batter**; it idles (63) until P1 presses A,
  then throws a regular pitch: 66 (sequence 3, 50 raw units = 100 updates, first 4 frames
  blending from the idle) → 74 → 67 → 63. The bank is **track 18** (practice pitching; N3 on
  track 18 drops the bone in the game). Nothing random before the throw. This is the S4
  windup/throw scene of §2.2 without an exhibition match.
* **Movies must last the whole run** (`movie_to_end`). Dolphin applies the movie header's
  settings (fast disc speed among them) only while the movie plays: with the movie ending at the
  last press, the batter's load (loadState 3→5) took 9 frames longer and every later event moved.
  Deterministic either way, but it depends on where the last press sits. This also applies to
  `tier1_preview` (its preview loads ~1 s after the movie ends): harmless there, worth knowing.
* **Capture starts.** A MemoryWatcher-triggered capture starts 3–4 frames after the watched
  change (consistent in every run here, but a wall-clock path), so it misses an animation's
  first frames (pt 0, 0.5, …) and anim_timing cannot see its first key segment. The new anchors
  arm on a breakpoint/watch/previous capture and then poll at retrace callbacks with the CPU
  held: S2 starts on the stance's pt 0 (retrace 3347), S3 on the swing's first frame (3499), S4
  on the throw's first frame, identical in every run.
* **Blends.** A window that starts on an animation's first frame always opens on a blend from
  the previous animation (1 frame for the swing, 4 for the throw). Their matrices mix two banks
  through `blendFromCtrl` and are not predicted; `lead_blend_frames` keeps them in anim_timing
  (they carry the pt 0 sample) and out of the bone links' denominator. This is a deliberate,
  scenario-declared relaxation of the M1 rule ("frames that blend are not judged; short of all
  samples the link is INCONCLUSIVE"); it applies only to leading blend frames. Review it.
* **One MemoryWatcher anomaly (pilot only).** In one pilot run, at retrace 4101 on the Free
  Batting select screen (idle, no stop), every watched value arrived once as if read from
  address 0 (pointer chains → `GYQE01` bytes, retraceCount 0), then returned to normal. The
  epoch rule took the 0 as a new VIInit (epoch 2), which would hide every earlier watch event
  from `final_epoch`. Not seen again in ~30 later sessions; not fixed here. If it recurs, the
  epoch bump should require the next retraceCount values to continue from the small value.

## Verification (copy of the harness, retail `orig/GYQE01`, Docker image as in M1)

Goldens (two runs each, fingerprints over events, checkpoint frames, capture PNGs and bone tables):

| golden | key | run | a / b fingerprint |
|---|---|---|---|
| practice_batting (Mario) | c1cf86ae318a791bd74a | `20261101_221440_golden_practice_batting_8328` | 6d407b11f6a7 / 6d407b11f6a7 (same as the earlier golden of the same plan) |
| practice_batting `--param character=10` (Wario) | a2733fb9a4f9921d7478 | `20261101_221440_golden_practice_batting_7099` | 23ba852b06e5 / 23ba852b06e5 |
| practice_pitching (Mario) | 45eaa353ab988a0bed33 | `20261101_215648_golden_practice_pitching_b75d` | 0305f138d9ec / 0305f138d9ec |

Checkpoint frames (Mario): main_menu 1658, practice_chosen 1973 (input), practice_field_loaded
2096, batting_select_ready 2832, batter_loaded 3332, stance 3345, swing 3497 (input); pitching:
pitcher_loaded 3332, pitcher_idle 3394, pitch 3505 (input).

Runs (`run` = Tier 0 + target + canaries N5 and N3 in parallel). Every check matched its
expectation; overall UNLOCKED = would be PASS:

| run id | disc | result |
|---|---|---|
| `20261101_221758_run_practice_batting_a56b` | retail | all PASS. S2: bones.bank 1.19e-6, bones.source 3.11e-6 (4440/4440 samples, 120 frames), anim_timing 119 pairs, 471 key segments. S3: bones.bank 1.14e-6, bones.source 1.60e-5 (999/1036: 1 declared lead blend frame), anim_timing 26 pairs, 122 segments; memory.batter_slot (charID 0, slotKind 9, variant 1); canaries N5 → DESYNC, N3 → ANIM_TRACK_DROPPED + audit. **Wall 186 s** (Tier 0 44 s on the host in parallel; Dolphin session 177 s for 3636 retraces = 22 fps with 17.6 s of bone reads) |
| `20261101_222555_run_practice_batting_0200` | retail, `--param character=10` (Wario) | all PASS (S2 source 2.35e-6, S3 source 1.41e-5); canaries ok (N3 built on Wario's bank) |
| `20261101_222555_run_practice_pitching_0f69` | retail | all PASS. S4: bones.bank 1.12e-6, bones.source 1.42e-5 (3552/3700: 4 declared lead blend frames), anim_timing 99 pairs, 866 segments; memory.pitcher_slot variant 0; canaries ok. Wall 282 s with two other runs in parallel |
| `20261101_222111_run_practice_batting_3bbe` | G0: export → import unchanged (importer: "no bank changed") with `--source-gltf` = the user's export | all PASS |
| `20261101_222111_run_practice_batting_0990` | G1: +30° bone 23 on the swing (folder) | bones.source.S3 **PASS 9.42e-5** vs the edited glTF; bones.bank.S3 PASS 1.14e-6; anim_timing.S3 PASS; S2 (stance, unedited) all PASS incl. frames and golden bones; **frames.S3 FAIL FRAME_MISMATCH (12/28: the swing's frames)**, **bones.golden.S3 FAIL BONES_DIFFER**, as expected; overall FAIL only because expected.json has no fixture entry for this edit |
| `20261101_222111_run_practice_batting_cdb2` | the same edit as the test ISO | identical verdicts and numbers to `_0990` |
| `20261101_222555_run_practice_batting_6de8` | control: the same edited swing in track 2 only | all PASS (frames and bones identical to the golden): practice does not read track 2 |

Discrimination check (offline, same G1 session): judged against the *unedited* export,
bones.source.S3 FAILs SOURCE_MISMATCH with 0.607 max residual (first bad: bone 17 at retrace
3500 — the remap puts bone 23's track on the mirrored arm), so the 9.42e-5 PASS above is not
vacuous. `test_emutest` passes in the copy (17 tests; `test_lock` fails only on the stale lock).

Reproduce (from the copy, or after install):

```
python3 tools/emutest/emutest.py run --scenario practice_batting --disc <retail>
python3 tools/emutest/emutest.py run --scenario practice_batting --param character=10 --disc <retail>
python3 tools/emutest/emutest.py run --scenario practice_pitching --disc <retail>
python3 tools/datamap/emutest_proposal/practice/swing_import_test.py --disc <retail> --out .scratch/swing
python3 tools/emutest/emutest.py run --scenario practice_batting --disc .scratch/swing/g1_t10_arm30 \
        --source-gltf .scratch/swing/mario_t10_swing_arm30.gltf
```

## Seeing it in Dolphin (the test ISO)

`mssb_practice_mario_swing_arm30.iso` (made by `swing_import_test.py`; locally at
`.scratch/emu_practice/import_test/`, sha256 4db040f9…b714): Mario's practice swing with his
upper arm (bone 23) turned +30° on every key.

1. Main menu → **Practice** → **Free Play** (5th card) → **Free Batting** → keep the cursor on
   **Mario**, A.
2. When Mario stands in, press **A** to swing (you need not wait for the pitch).
3. Watch the bat during the swing: compared with the retail disc it is held more upright at the
   start and travels higher through and after contact. The swing lasts 12 frames (0.2 s), so
   use **Frame Advance** (pause, then frame-step) on both discs; the stance before and the
   follow-through after are unchanged.
4. Exhibition games are unchanged: they read track 2, which this ISO leaves alone.

## Not done

* The G1 expectation is not in expected.json (no fixture mechanism here: the G proposal's
  `--fixture` builds single-Action sources, while S2/S3 need the stance, swing and
  follow-through Actions; extending `build_g` with a sequence list would make it a fixture).
* Left-handed batters (X on the select screen), colour variants (L), the swing at the pitch
  (contact; this scenario swings ~20 frames early, before the first pitch arrives), Free Fielding
  / Baserunning (S5/S6), the pitcher's charge pitch, and a Windows run of the movie.
* Blend frames are not predicted (see above); the MemoryWatcher anomaly is documented, not fixed.
