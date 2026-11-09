# Proposal: emutest G0–G3 fixtures (animation import)

For the coordinator to review and install into the locked `tools/emutest` (then relock). They
are the go/no-go fixtures of EMUTEST_DESIGN.md §4.2: the user's real path (export_gltf → an edit
of the glTF as a Blender user would make it → `tools/datamap/import_anim.py` → disc), judged on
the Minigames character-select preview (Bowser Jr., charID 19, track 15 sequence 0 =
`t15_s00_id105`, played from the ARAM copy `master.451`).

| fixture | edit (on the exported glTF) | what it checks | expected (per check) |
|---|---|---|---|
| G0 `gltf_noop` | none | export → import is a no-op: the importer finds no changed track, the bank stays byte-identical | everything PASS, frames and golden bones included |
| G1 `gltf_rotate_bone` | +30° about bone 23's local X (upper arm) on every rotation key of the preview Action (`q' = q·rx`) | importer conventions (axes, root turn, quaternion sign, bone mapping): the game plays the edited glTF on the right bone; only that track is re-encoded | bones.source, bones.bank, anim_timing, audit PASS; `frames.S1` FAIL/FRAME_MISMATCH and `bones.golden.S1` FAIL/BONES_DIFFER (the pose changed on purpose) |
| G2 `gltf_retime` | every key of the Action at 2× its time, CUBICSPLINE tangents halved (they are per second), extras `raw_duration` doubled | the 30 Hz time scale, the duration field, key times: the game plays the Action at half speed and wraps at 56 raw units | as G1, on the new `tier1_preview_long` scenario |
| G3 `gltf_resample` | G1's edit, then every channel of the Action resampled LINEAR at every Blender frame at 30 fps (1 raw unit), as Blender's sampled export does | a different key count (29 keys on the edited track instead of 24; the Hermite translation of bone 4 becomes 29 linear keys; tracks whose motion is unchanged are kept) | as G1 |

Why G2 needs a longer capture: `anim_timing` only judges key coverage when the capture spans the
whole action (`frames × 0.5 ≥ duration`); the retimed Action lasts 56 raw units, the Tier 1
capture covers 45, so on `tier1_preview` G2's anim_timing is INCONCLUSIVE by design.
`tier1_preview_long.json` is `tier1_preview` with a 150-frame S1 (75 raw units).

## Files

* `fixtures_g.py` — the recipes (`build_g(spec, reference, out)` → disc folder, edited glTF,
  importer report) and the glTF edits (`rotate_bone`, `retime`, `resample`). Runs on its own too:
  `python3 tools/datamap/emutest_proposal/fixtures_g.py G1 --reference <retail> --out <folder>`.
* `emutest_fixture.patch` — `git apply`-able against `tools/emutest` at a51695b:
  `emutest.py run --fixture NAME` builds the scenario's fixture (via `fixtures.build_fixture`,
  cached by recipe + reference hash in `<work>/fixtures/`), uses its edited glTF as
  `--source-gltf`, and judges the run against the fixture's own `target` (overall + per-check
  expectations) instead of the suite's; `--disc` becomes optional; the report records the
  fixture. `fixtures.py` gains `build_fixture` and imports `fixtures_g`.
* `expected.json` — the full proposed file: `suites.tier1_preview.fixtures` {G0, G1, G3} and a
  new suite `tier1_preview_long` (same target and canaries as tier1_preview) with fixture G2.
* `tier1_preview_long.json` — the scenario.

## Install

```
cp tools/datamap/emutest_proposal/fixtures_g.py tools/emutest/
git apply tools/datamap/emutest_proposal/emutest_fixture.patch
cp tools/datamap/emutest_proposal/expected.json tools/emutest/expected.json
cp tools/datamap/emutest_proposal/tier1_preview_long.json tools/emutest/scenarios/
python3 tools/emutest/emutest.py lock      # commit as "relock: G0-G3 import fixtures"
```

**Decision for the coordinator:** installed like this, the lock's import scan follows
`emutest.py → fixtures → fixtures_g → import_anim` and pins `tools/datamap/import_anim.py`, so
every importer change makes every run UNLOCKED until a relock (the code under test becomes part
of the locked harness). The alternative is one line in `build_g`: call the importer as a
subprocess (`[sys.executable, "tools/datamap/import_anim.py", ...]`) instead of importing it;
fixtures_g then only imports export_gltf/animations/mssb_files, which are already locked.

```
python3 tools/emutest/emutest.py run --fixture G0
python3 tools/emutest/emutest.py run --fixture G1
python3 tools/emutest/emutest.py run --fixture G3
python3 tools/emutest/emutest.py run --fixture G2 --scenario tier1_preview_long   # new golden first time
```

## Pre-install runs

Run 2026-11-01 from a copy of tools/emutest with this proposal applied (`.scratch/ecopy`), so
the overall says UNLOCKED where it would be PASS (every check matched its expectation);
canaries N5 and N3 failed as expected in every run.

| run | bones.source max residual | bones.bank | anim_timing | frames / bones.golden |
|---|---|---|---|---|
| G0 `--fixture G0` | 8.6e-6 | 1.05e-6 | PASS (310 segments) | PASS / PASS (bank byte-identical, nothing written) |
| G1 `--fixture G1` | 9.65e-5 | 1.05e-6 | PASS | FAIL FRAME_MISMATCH (89/90) / FAIL BONES_DIFFER, as expected |
| G3 `--fixture G3` | 1.62e-4 | 1.12e-6 | PASS (315 segments) | as G1 |
| G2 `--scenario tier1_preview_long --fixture G2` | 2.02e-4 (6450 samples, 150 frames) | 1.15e-6 | PASS: wraps at 56, 310 segments | as G1 |

With the locked harness (`--disc ... --source-gltf ...`, tier1_preview) the same discs give the
same bone numbers; G2 there has anim_timing INCONCLUSIVE (window shorter than the action).

## Notes for review

* `anim_timing`'s key coverage cannot be met by a looping track keyed every 0.5 raw units: at
  speed 0.5 the game goes 27.5 → 28 → 0.5 (it wraps past 0), so the segment [0, 0.5) is never
  sampled and the check FAILs WRONG_ANIM_TIMING (seen with G3 at step 0.5, run
  20261101_010708: "bone 23 [0,0.5)"). Nothing is skipped that the game would show at the
  default speed. G3 therefore resamples at 1 raw unit (Blender's 30 fps frames). Worth a look:
  count [0, t1) as covered when the window shows the wrap.

* `bones.source` reads LINEAR rotations without a shortest-path flip (`pose._sample`), like the
  exporter declares. The importer makes consecutive keys share a hemisphere (the game's slerp
  never flips), so for a source whose own consecutive keys are > 180° apart the two readings
  differ; retail has no such pair (its 60 negative-dot pairs are non-unit garbage keys in the
  Goomba family's track 7/17), and the importer reports every such pair it re-signs.
* `pose.gltf_controls` takes a folded leaf scale from node extras `folded_scale` and the rest of
  an unanimated channel from the node; the importer takes both from the disc body (Blender may
  drop extras and moves non-leaf rest scale into the keys). Same answer for export_gltf files.

## Exhibition heap scene (`exhibition_heap.patch`)

A memory scene for the model importer: how much of the game's own arena is left during an
exhibition match, so it knows how big a body may grow. The game's model pools come from a
two-ended bump arena (`lbl_803C7898` = {gap, low cursor, high cursor}; `_OSAllocFromHeap`,
`fn_800ACF34`) that never checks exhaustion. Developed in a copy of `tools/emutest` with
`install_all.patch` applied (`.scratch/emu_heap/emutest`); runs say UNLOCKED for that reason.

**Install** (after `install_all.patch`): `git apply tools/datamap/emutest_proposal/exhibition_heap.patch`,
then `python3 tools/emutest/emutest.py lock` and commit LOCK.json alone ("relock: exhibition heap scene").

| file | change |
|---|---|
| `scenarios/routes.json` | watches `heap_gap/low/high`; breaks at the return of every arena writer (`heap_alloc_lo/hi`, `heap_resize`, `heap_free`, `heap_set`, `limit` 0, reading the three words), the pool calls `pool4`, `pool4b` (fn_80018024) and `pool_exh` (fn_80018270, r4 = 5H+10L, plus OS arena and saved scene bounds), `slot_fills_all`; routes `exhibition_setup` (12 A presses: Mario and Luigi captains, Random teams, CPU Weak, Mario Stadium, START GAME) and `exhibition_match` (A every 120 frames: P1 pitches) |
| `scenarios/exhibition_heap.json` (new) | main menu → match → first hit into play → a two-run homer, 8,000 frames, no frame dumps; oracles boot, checkpoints, events (slot fills), heap |
| `oracles/heap.py` (new) | minimum gap over the breakpoint reads and the end-of-frame watch, pool requests, largest blocks; full table in `<session>/heap.json`; FAIL `HEAP_LOW` below `thresholds.json` `heap.min_gap_bytes` (720,000), metrics tracked by `compare` |
| `scenario.py` | route breaks pass `reads`; scenario `no_dump`; scenario `disarm: {watch, eq, breaks}` |
| `dolphin_session.py`, `gdb.py` | a break's retrace, registers and reads in one pipelined stub turn (`regs_and_reads`; the arena breaks hit ~1,250 times: the pilot to the first pitch went from 633 s to 413 s, same events); `disarm`: a break stops being logged from the retrace its watch took the value (gameplay churns hundreds of small alloc/free pairs per play; after the first pitch the watch follows the gap) |
| `emutest.py` | `session_fingerprint` orders events by (epoch, retrace, kind): breaks and watches are logged from two streams whose interleaving within a frame is wall-clock (the first golden failed self-determinism on that alone; every value and retrace was equal) |
| `addr.py`, `expected.json`, `thresholds.json`, `test_emutest.py` | arena/pool symbols (verified against symbols.txt); suite `exhibition_heap` (target PASS, canary N5 → `checkpoint.captain_select` DESYNC); `heap` threshold; HeapTest |

Checkpoints (retail golden): main_menu 1658, captain_select 1742 (input), teammates 2063,
batting_order 2703, ball_park 2923, game_settings 3048, match_chosen 3151 (input), model_pool
3275 (pool_exh), fielders_loaded 3303 (slots 0..8, team 0, variant 0 = low-detail bodies),
first_pitch 3875, ball_in_play 5567 (Peach), runner_loaded 5934 (slot 9 refilled as a runner,
slotKind 10, low-detail body). Teammates are picked by the menus' RNG (fixed by the movie): P1's fielders are charIDs 0 (Mario,
pitching), 19, 9, 28, 5, 14, 6, 3, 33; COM Luigi's team bats first.

**Measured (retail GYQE01; golden `20261108_184041_golden_exhibition_heap_9cde`, run
`..._185256_run_exhibition_heap_d2af`, every check PASS):**

* Exhibition pool `fn_80018270`: r4 = **0x182540** (1,582,400) = 5 × 153,408 + 10 × 81,536, the
  aligned largest hi/lo body of **all 54 characters** (not the roster). Gap 11,893,336 before,
  10,310,904 after. The four-body pool (fn_80018024) is not called in exhibition.
* Then `fn_800145F8` 1,089,920, `fn_80023AA4` 198,912, `fn_80018DEC` **6,334,784**,
  `fn_80023B04` 448,032 (13 actor workspaces), and the match's file loads (`ARAMTransfer`, each
  with a 128 KiB high-end bounce buffer).
* **Minimum gap 1,455,000 bytes** at retrace 3388 (a 606,208-byte load plus its bounce buffer,
  during NOW LOADING); 1,570,416 at the lowest during play (first pitch to the homer, watch);
  the breakpoint and watch minima agreed in every phase of a 9,100-frame pilot with all breaks.
* Other stadiums (same route, Right × k at Select Ball Park, to the first pitch): Peach Garden
  **1,295,864** (lowest), Yoshi Park 1,506,264, Wario Palace 1,622,648, DK Jungle 1,836,600.
  Bowser Castle is locked on a fresh card.
* OS arena lo = hi = 0x817FFD80 (empty); saved scene bounds 0x8063EFA0..0x817FFD80.

**The 5·D cost, confirmed** (Mario's hi body grown with Blender's simple subdivision,
`import_model.py --lo keep`, Mario is P1's captain and pitcher):

| disc | hi body | pool r4 | minimum gap | predicted | verdict |
|---|---|---|---|---|---|
| retail | 123,084 (largest: 153,396) | 1,582,400 | 1,455,000 | | PASS |
| head subdivided | 286,976 | 2,250,240 (+5 × 133,568) | 787,224 | 787,160 | PASS |
| body subdivided | 411,212 | 2,871,520 (+5 × 257,824) | 165,944 | 165,880 | FAIL HEAP_LOW (as designed) |

(The 64 extra bytes are a smaller block before the pool.) With the 411 KB body the scene also
diverged after a one-frame load shift at 5936 (loadState; most likely the rewritten disc's read
timing): Luigi's hit stayed in the park instead of a homer, so `events` FAILed. Not a memory
fault (the gap never went below 165,944).

**For the importer:** reserve 512 KiB under the worst measured stadium: (1,295,864 − 524,288) / 5
= 154,315 → largest hi body ≤ 307,723, rounded to **300,000 bytes** (`import_model.py`
`HI_BODY_HEAP_LIMIT`). On this scene that leaves ≥ 722,040, hence the 720,000 threshold.

Notes: each session takes ~10 min (≈1,250 breakpoint stops, then 45 fps); a full `run` is
~13 min with the canary, under the 1,200 s wall timeout per session but not by a wide margin on a
loaded host. Not measured: Toy Field (the four-body pool, mode 6), Challenge, later innings,
star-swing/captain cutscenes beyond the homer celebration, night games.
