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
