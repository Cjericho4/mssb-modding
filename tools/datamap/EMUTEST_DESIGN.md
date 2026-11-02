# Emulator test suite for the GYQE01 model/animation importer — design

## Changelog

* **r2 (2026-10-31, after coordinator review):** bone oracle split into two independent links
  (source glTF ↔ game, written bank ↔ game) so an importer convention bug cannot pass by being both
  input and oracle (§3.4); fixtures that go through `export_gltf` → Blender-style edit → importer
  added (G0–G3, §4.2); Tier 1 now contains an animation fixture on the bank the preview actually
  plays (§2.2, §6); milestone plan M1–M3 tied to the importer phases, driver mode deferred (§6.1);
  `tools/emutest` declared the replacement of `tools/dolphin_check`, Windows hand-steps per
  milestone (§9.1); S3's pitch dependency and §8 numbering fixed. Preview bank selection read from
  `fn_80016710`/`loadFielderAnimBank` (track 16 if slot ≥ 9, else track 15 via ARAM
  `master[432+c]`; the menus pass `slot = lha 0x16(r28)`, a menu-struct field, so the value is a
  one-breakpoint read in P2) and the preview also loads bat + hands (`fn_80012B90`).
* r1: initial design.

Status: M1 built (see "M1 findings" at the end). Design written 2026-10-31 against
`mssb-modding-import` (branch `model-import`, Phase 1 done) and the `mssb-dtk/.agent` docs.
Everything marked **verified** was run on this machine with the existing `mssb-dolphin-check`
image (Debian trixie, `dolphin-emu 2503+dfsg-1+deb13u1`) and `orig/GYQE01`; everything marked
**unverified** is a reading of the Dolphin 2503 source or of the decomp docs, not a run.

## 0. Summary of the verified facts the design stands on

| Fact | Status |
|---|---|
| `dolphin-emu-nogui` parses `-m/--movie` but never plays it: `MainNoGUI.cpp` (2503) has no movie code. A .dtm with Start held for the whole movie did not clear the health screen under nogui (it auto-cleared somewhere between frame 3400 and 4600, the same as with no input at all); the same .dtm under `dolphin-emu --batch` (the Qt binary, present in the image) cleared it before frame 300. | verified |
| A **synthesized** .dtm (256-byte header + 8-byte pad records, no recording) is accepted by Dolphin 2503. Game-ID mismatch aborts playback (PanicAlert), MD5 = 0 skips the checksum, nonzero MD5 mismatch is an OSD message only. `tickCount` must be large: `CheckInputEnd` ends the movie once `ticks > header.tickCount` (my first attempt with 0 ended at once). | verified (header layout and checks from `Movie.h/.cpp` 2503; acceptance by run) |
| During a movie the RTC is `header.recordingStartTime + emulated ticks` (`EXI_DeviceIPL.cpp`); `CustomRTC` is irrelevant. With `bSaveConfig=1` the header forces dual core, DSP HLE, fast disc, CPU core, EFB/XFB hacks, backend; `bClearSave=1` + `memcards` bit 0 gives a fresh memory card every playback. | source reading, unverified by run |
| GDB stub: `[General] GDBPort=N` makes the CPU thread block in `accept()` **before the first instruction** (initial stop at PC 0x80003154 with `GYQE01` already at 0x80000000). `?`, `m` (≤ ~4998 bytes per packet), `p`, `c`, `s`, Ctrl-C (0x03; the stop packet arrives twice, drain it), `Z0/z0` work. `M` exists (untested). `vCont`/`D` unsupported. | verified |
| Breakpoints need `[Interface] DebugModeEnabled = True`; without it `Z0` on the VI retrace callback `fn_800A84C4` never fired in 15 s and `s` hung. With it, it fires every retrace at ~40 ms per stop/continue cycle (so ~25 fps while a per-frame breakpoint is armed). | verified |
| `MemoryWatcher`: `User/MemoryWatcher/Locations.txt` (hex addresses, pointer chains space-separated) + a datagram socket `User/MemoryWatcher/MemoryWatcher` that the harness binds; Dolphin sends `"<line>\n<hex value>\n"` for each changed value (observed `80000000\n47595145`). | verified |
| Speed, OpenGL on llvmpipe, IR 1, PNG dumps (608×452): nogui ≈ 46 fps on the health screen; the existing 274 s wall-clock run yields ~5700 frames (≈ 21 fps averaged over menus + match). Qt `--batch` ≈ 20–23 fps on the health screen. | verified |
| All four together (Qt batch + movie + GDB stub + frame dumps) work in one process. | verified |
| Loader facts used below (which file each scene draws, where charID/animID/bone matrices live) come from `.agent/character_modding_report.md` §1, `roster_flow.md` §1/§5, `animations.md` §1/§5, `include/Unknown/gap_8001196C.h`, `include/C3/actor.h`, `include/C3/anim.h`. | docs, matched/decompiled code; not re-derived here |

## 1. Determinism

### 1.1 Principle

Every run is a pure function of (disc bytes, Dolphin build, config, input stream). Wall-clock
sleeps and `xdotool` timing are removed from the control path. Two input mechanisms are used, both
frame-exact:

* **Movie mode** (default, fastest): a `.dtm` synthesized from a scenario file and played with
  `dolphin-emu --batch -m scenario.dtm -e <disc>` under Xvfb. No breakpoints during playback;
  the GDB stub is used only as an observer (interrupt → read → continue) at checkpoints.
* **Driver mode** (deferred to M3, §6.1; recorder and fallback): the harness holds the CPU at a breakpoint, decides
  from memory what the game is doing, presses a key with `xdotool`, continues for exactly N
  retraces (breakpoint on `fn_800A84C4`, the VI pre-retrace callback), pauses, releases. Inputs are
  triggered by **game state**, not by frame numbers, so this mode survives load-time changes. It
  logs `(frame, buttons)` and writes the equivalent `.dtm`, which is then validated by one
  playback (same checkpoints must hit). Frame-exactness of a key held across pause/continue is
  the first thing to prototype (§8).

Why not a hand-recorded movie: a recording made in the Qt GUI works too (same format), but it
bakes in frame indices chosen by a human; the synthesized movie keeps the *scenario* (a short JSON
of steps) as the source of truth, regenerable after any re-timing, and reviewable in a diff.

### 1.2 Movie file

`tools/emutest/dtm.py` writes the 256-byte header (layout = `DTMHeader` in Dolphin 2503 `Movie.h`,
`#pragma pack(1)`, little-endian):

| offset | field | value |
|---|---|---|
| 0 | `"DTM\x1a"` | |
| 4 | gameID | `GYQE01` (checked; mismatch aborts) |
| 11 | controllers | 1 (GC pad in port 1) |
| 12 | bFromSaveState | 0 (never 1, see §1.4) |
| 13/21/29 | frameCount/inputCount/lagCount | inputCount = number of records; the others informational |
| 81/97 | videoBackend / audioEmulator | `OGL` / `HLE` (applied because bSaveConfig) |
| 113 | md5 | 16 zero bytes → no checksum, so the same movie plays on retail and modified discs |
| 129 | recordingStartTime | fixed, e.g. 946684800 (2000-01-01); this *is* the RTC |
| 137.. | bSaveConfig=1, bSkipIdle=1, bDualCore=0, bProgressive=0, bDSPHLE=1, **bFastDiscSpeed=1**, CPUCore=1 (JIT64), EFB access 1, EFB copy 1, skip EFB→RAM 0, EFB cache 0, format changes 0, immediate XFB 0, skip XFB→RAM 0 | single-core + HLE + fast disc = Dolphin's deterministic configuration; fast disc shrinks (not removes) the load-time dependence on file placement |
| 151/152 | memcards=1, bClearSave=1 | fresh card each run; the "create save file" prompt is then part of every scenario |
| 160 | bUseFMA=1 | match the recorder's host; see §7 |
| 237 | tickCount | 2^62 (never end on ticks; the movie ends when records run out) |

Records: one `ControllerState` (8 bytes: 16-bit button field `Start,A,B,X,Y,Z,Up,Down,Left,Right,L,R,disc,reset,is_connected,get_origin` LSB-first; L, R, stickX, stickY, cX, cY) **per SI poll**. The generator emits one record per poll from a step list `[{at: <poll>, hold: <polls>, buttons: [...], stick: [x,y]}]`. Polls per frame is assumed 1 and is **measured once** (unverified): record a 10 s movie in the Qt GUI on Windows or with the driver mode's PADRead-count, and read `inputCount/frameCount`. After the movie ends Dolphin reverts to the live pad (nothing pressed), so a movie may simply stop after the last input.

### 1.3 What a disc change does to a movie

The .dtm carries no disc hash the harness has to maintain (MD5 zero). What *can* desync:

* **Load duration.** Dolphin's DVD model times reads by disc offset and length (from memory of
  `DVDInterface`/`DVDMath`, not re-read for 2503; the direction of the effect is what matters); moving a file to the end of `ZZZZ.dat` or a bigger LZSS stream shifts the frame on which a load completes. Inputs placed during a load are swallowed; inputs placed in an idle screen are robust to a shift as long as the screen is reached before the press. Rule: every press sits ≥ 60 polls after the *earliest* arrival of its screen observed in the reference, and the scenario's checkpoints (§3.3) assert the screen is actually up when the press lands. Then a shift changes *which frame* a scene starts on, never *whether* it happens — and scene frames are located by memory events, not by index (§4).
* **RNG.** `RandomInt_Game` (game.rel 0x9EEB8) and `randRange_FUN_80042bf0` are deterministic under a movie unless the number of RNG calls before a decision depends on load timing. The CPU team auto-pick (`fn_80067F70`) is the visible risk: the roster is a checkpoint (`inMemRoster` CharIDs, both teams); if it differs from the reference the run is reported as `ROSTER_DRIFT`, not as a model failure. Scenarios prefer modes with no CPU picks (§2.4).
* **Rebuilt RELs / DOL.** `mssb_files.py replace` rewrites descriptor rows in `main.dol`/`*.rel`; code addresses do not move, so every breakpoint/memory address below stays valid. If a future importer patches code, the suite reads addresses from `config/GYQE01/symbols.txt` by name at startup (`tools/emutest/addr.py`), not from literals.

### 1.4 Savestates: forbidden for test entry

The suite never boots from a `.sav`/`.s0N`:

* The 4.9 MB "section 2" blob (every ARAM body `master.0..32`, overlays `33..53`, sub-items `54..431`, track-15 banks `432..485`, scripts) is streamed into ARAM at boot (`fn_800227E4`). A state taken after that carries the *old* blob, so an imported body/hand/glove/track-15 bank would never be tested.
* `main.dol`/`*.rel` descriptor tables are in the state too, so the moved-file case is bypassed.
* `fn_80018024` sizes the body buffers from the largest track-0/1 descriptor at allocation; a state hides a grown descriptor.

Boot time (health screen ≈ 1200 frames, intro skippable) is paid on every run; it is the price of testing the loader. Savestates are allowed only as debugging aids after a failure (§5).

## 2. Scenes

### 2.1 Which file each scene draws (from the load chain)

| Scene | Slot / variant | Body source | Banks | Sub-items |
|---|---|---|---|---|
| Captain/roster select 3D preview (`fn_2_481F4 → fn_80016710(charID, slot)`) | variant 1 | **ARAM** body via `lbl_800F73B8[charID]` = master body + overlay | `loadFielderAnimBank(slot)`: track **16** (disc subfile) if `slot ≥ 9`, else track **15** through `fn_80021BBC` (ARAM `master[432+c]`). The menus pass `slot = lha 0x16(r28)` (menu struct field; not a constant) — P2 reads it at a `Z0` on `fn_80016710` (r4) | bat + hands via `fn_80012B90` (non-practice path) — so the preview exercises sub-items too |
| Batter (slotKind 9) | variant 1 | ARAM hi body (cached by `fn_80014E50`) | track 2 (batting, 30 seq: 0 = stance/idle ID 75, 2 = swing ID 77, 27+ entrance/recovery), track 12 | bat + hands: master `54+c*7+{0,1}` (bones 19/25), hand morphs |
| Runners (10..12) | variant 0 | **disc** low-detail body, subfile `c*19+1` | track 3 running (ID 45..60) | hands |
| Fielders (0..8) | variant 0 | disc low-detail body | track 4 fielding (ID 0..44), pitcher: track 5 (windup ID 63..74) + 6 (idle 61/62) | glove: master `54+c*7+{2,3}` on the non-throwing hand, bare throwing hand |

So the **menu preview and the batter prove the ARAM hi-detail body**, **fielders/runners prove the
disc low-detail body**, and only the match proves hands, glove and the batting/pitching/fielding
banks. Phase 2 must put a body in three places (subfile tracks 0 and 1, master body); a scene set
that covers all three is required for a PASS on a body import.

### 2.2 The scene list

| id | What is on screen | Exercises | Capture window (located by events, §3.3) |
|---|---|---|---|
| `S0 boot` | health screen, logos, title | nothing model-related; proves the disc boots (`fst.bin`, `main.dol` descriptor rows, ARAM blob size) | none; checkpoint only |
| `S1 preview` | target character standing in the select scene, extra-bank pose | ARAM body + overlay, skeleton, the preview bank (track 15 or 16, see §2.1; whichever it is, the **animation fixtures of Tier 1 edit that bank**, and if it is 15 both the disc subfile and the ARAM master copy must be written — itself a useful test), bat + hands, scale table `charSizeMultipliers[c].menu` | 90 frames after `slot.animID` becomes valid for the preview slot (sequence = `animID − 105`) |
| `S2 stance` | batter in stance, close camera | ARAM body, track 2 seq 0 (ID 75), bat + hand sub-items, hand morph of the stance | first 60 frames with `slots[9].animID == 75` |
| `S3 swing` | batter swings | track 2 seq 2 (ID 77, 6 raw frames = 12 updates) + contact/recovery | all frames with `animID == 77`, plus 30 after. **Depends on a pitch being thrown**: in exhibition that is CPU AI + RNG (deterministic under the movie only while `ROSTER_DRIFT` does not occur) and the human batter must press A at a calibrated poll; in practice mode (P4) the drill supplies the pitch. Until P4 is settled, S3 is Tier 2 only and its A-press poll comes from the golden's event log (pitch-release animation on slot 1 → +N polls) |
| `S4 windup` | pitcher windup, pitcher-only camera | disc lo body of the pitcher, track 5, glove sub-item | frames with `slots[1].animID ∈ 63..74` (slot 1 = pitcher position; confirm in pilot) |
| `S5 field` | a fielder catching/throwing | track 4, glove, lo body | first `animID ∈ 0..44` transitions ≠ ready on the fielder slots |
| `S6 run` | runner on base / running | track 3, lo body | `animID ∈ 45..60` on slots 10..12 |
| `S7 morph` | batter's hand shape changes (grip ↔ open) | sub-item morph work buffers | frames where the morph index byte changes (address to find: `Gap8001196CSubItemEntry`; open) |

`S1` + `S2` are the fast tier; `S3`–`S6` need a match. `S7` is optional until the morph index is located.

### 2.3 Forcing a character into the scenes

Three ways, in order of preference:

1. **Navigate** (no disc change): the scenario generator computes D-pad moves on the captain grid
   (`lbl_800FE5D4` = `{0,1,4,6,2,9,5,17,11,3,10,19}`, 12 captains) or the teammate grid
   (`lbl_800FDE84`, 36 cells, base charIDs). The grid geometry (cells per row, cursor start cell)
   is read once from a pilot run and stored in `scenarios/grids.json`. Covers the 12 captains
   directly and every base character as a teammate. Which lineup position bats first is **not
   assumed**: the harness reads `inMemRoster[team][k].stats.CharID` and `lbl_80354720[team][k].unk2`
   (batting order) at the roster checkpoint and derives which at-bat shows the target; the lineup
   screen can be used to move the target to the first spot (one more step group).
2. **Practice mode** (`EnumGameType` 2): the practice roster is built by game.rel
   `fn_3_B4124(team, slot, charId, hand)`, with its own banks (tracks 10/11/18). If the practice
   menu lets P1 pick any character and gives a batting/pitching/fielding drill with no CPU picks,
   it is the ideal full-tier scene set: short path, no roster RNG, isolated character. **Unverified**;
   pilot item (§8).
3. **Fixture patch** (last resort): write the target charID into `lbl_800FE5D4[0]` (one byte in
   `main.dol`) in both the reference and the modified disc so "accept defaults" picks it. Cheap and
   character-independent, but a non-captain in a captain cell may hit `isCaptain`/star-skill paths;
   try it only if (1) is too slow to author.

Colour variants (Toads, Piantas, …) are picked by family order; the suite tests a variant's body
through its *base* (same model + overlay mechanism), and tests the variant's overlay only in the
texture tests (§4.3), where the preview of the base with the *variant's* overlay index patched in
`lbl_800F73B8` is an acceptable fixture.

### 2.4 Capturing only what is needed

Dolphin cannot start/stop frame dumping from outside the process (no GDB/CLI hook; the Qt
screenshot hotkey while the CPU is held by the stub is a deadlock risk — prototype item). Two
options, both acceptable:

* dump every frame as PNG (≈ 50 KB each at IR 1; 9000 frames ≈ 450 MB) and delete everything
  outside the capture windows as soon as the run ends (default), or
* dump FFV1 AVI (`GFX.Settings.DumpFramesAsImages=False`, `FrameDumpsUseFFV1=True`) and extract
  the windows with `ffmpeg` (add it to the image) — cheaper per frame than PNG encoding; to measure.

The frame index of a memory event is obtained without a game-side frame counter: when the CPU is
stopped at a breakpoint in single-core mode, the number of files in `Dump/Frames` approximates the
current frame. **Unverified**: Dolphin encodes PNGs on a worker thread, so the count can lag the
emulated frame by more than one under load; prototype item P7 (§8) calibrates the lag (stop at a
known retrace count N and compare). If the lag is loose, windows are anchored on event-log *order*
(the k-th `anim_dispatch` of slot 9) plus the retrace count since that event, not on absolute file
counts. The harness records `(event, frame_index, retrace_count)` triples either way.

## 3. Observability beyond pixels

### 3.1 Channels (this Dolphin build)

| Channel | Use | Cost | Verified |
|---|---|---|---|
| GDB stub `m` reads at a stop | read any struct (≤ 4998 B per packet, chunked). After a Ctrl-C the CPU is not necessarily settled: in the combined run the two stop packets reported different PCs (`800df170`, then `800df544`), so `gdb.py` reads `p40` twice and requires equality before any `m` read; structured reads (matrices) happen only at `Z0` hits | ~1 ms per packet; interrupt+continue ≈ 40 ms | yes (settling rule: observed, not yet handled) |
| GDB `Z0` on a function | event log with exact ordering: who loaded what, which animation was requested | 40 ms per hit; arm only inside windows | yes (needs `DebugModeEnabled`) |
| GDB `p` registers at a `Z0` hit | function arguments (r3..r10) at entry, e.g. `fn_8001758C(state, slot, charID, team, player, …)` | free at a hit | `p40` (PC) yes; GPR numbering per Dolphin stub (0..31) unverified |
| MemoryWatcher socket | continuous "value changed" stream for ≤ ~50 addresses without stopping the CPU; pointer chains supported | free; no frame index in the message | yes |
| Dolphin log file with `OSREPORT_HLE` enabled (`Logger.ini: [Options] WriteToFile=True, [Logs] OSREPORT_HLE=True`) | the game's own `OSReport` text, e.g. the "skinFileID ≥ numDescriptors" complaint before the 0x800233A0 crash | free | unverified (log file exists but is empty with defaults) |
| GDB stop packet after a crash | `T05` with PC inside `__OSUnhandledException` (0x8006FBA4, size 0x2E8) / `OSPanic` (0x8006F860): arm `Z0` on both for the whole run | free | addresses from symbols.txt; not exercised |

MemoryWatcher is the cheap always-on channel; the GDB stub is the precise one. Both are set up by
the same `tools/emutest/dolphin_session.py`, which also owns the Xvfb and the process.

### 3.2 Addresses the oracles read

All from `g_hugeAnimStruct = 0x8036E548` unless noted (docs: `roster_flow.md` §1, `gap_8001196C.h`, `C3/actor.h`, `C3/anim.h`):

| What | Where |
|---|---|
| slot pointers | `+0x2C50`: 13 × `Gap8001196CAnim*` (`slotPtrs`); slot 9 = batter, 1 = pitcher position, 10..12 runners, 0..8 fielders |
| per slot: charID / slotKind / variant | slot `+0x252` (s8) / `+0x254` / `+0x259` |
| per slot: animation | `+0x62` current gameplay animation ID (s16), `+0x64` pending, `+0x60` previous |
| per slot: actor | slot `+0x00` → `GameActor`: `+0x06` totalBones, `+0x18` boneArray (`ActBone**`), `+0x60` forwardMtxArray (one 3×4 f32 per bone, boneArray order), `+0x64` skinMtxArray, `+0x88` boneRemap (NULL unless flipped/remapped) |
| per bone | `ActBone`: `+0x000` boneID, `+0x0E8` animPipe → `ANIMPipe{+0 time, +4 previousTime, +8 speed, +0xC currentTrack}`, `+0x0EC` forwardMtx, `+0x0F0` skinMtx |
| load state / loaded charIDs | `+0x2D77`, `+0x2D7F[13]`, cached batter/runner charID `+0x2D5C` / `+0x2D44` |
| roster | `inMemRoster[2][9]` at `0x80353BE0`, stride 0xA0, `CharID` s16 at `+0x24`; menu picks `lbl_803C6724.teams[2][9]` (+0x02) |
| game mode | `EnumGameType` byte in game settings (address to confirm; `settings+0x11` is the minigame flag) |

Breakpoints for the event log: `fn_8001758C` (slot fill; args give slot, charID, team, player,
slotKind, variant → "model load requested"), `fn_80017814` (relocate + build actor → "model
built"), `fn_8001C234` (pending animation dispatched → "slot k now plays ID n"), `ANIMGet`
(bank bound), `fn_80021BBC` (track-15 bank), `fn_80012B90`/`fn_80013680` (bat/glove),
`__OSUnhandledException`/`OSPanic` (crash). Each hit is logged with the frame index (§2.4).

### 3.3 Checkpoints

A scenario step may carry an `expect` predicate: `{"addr": "...", "size": 1, "eq": 9}` or a named
predicate (`roster == [...]`, `slot(9).charID == X`). What causes the stop at which it is evaluated:

* **Driver mode:** the harness is already stopped at the retrace breakpoint when it decides to
  press; the predicate is evaluated right there (exact).
* **Movie mode:** the stub only observes. For each checkpoint the harness arms a `Z0` on the
  function that *enters* the expected screen where one is known (menu state machines in
  `menus.rel`, e.g. `fn_2_DFAC` confirm-pick, `fn_2_3204` roster finalisation; `fn_8001758C` for
  loads), evaluates the predicate at the hit, disarms, continues. Where no entry function is
  known, it polls: MemoryWatcher reports the watched state byte changing → Ctrl-C → settle
  (`p40` twice) → read → continue, accepting that the stop lands a few frames after the change.
  Checkpoint predicates in movie mode are therefore "reached by poll N", not "exactly at poll N".
* `addr.py` adds the REL load base to `fn_2_*`/`fn_3_*`/`fn_1_*` symbols (section-relative in
  `config/GYQE01/<rel>/symbols.txt`); the bases are read from the loaded REL headers at the first
  stop after the RELs are linked (or taken from the known fixed load addresses once confirmed).

A failed predicate aborts the run with `DESYNC` and the artifacts of §5, so a wrong-input run is
never scored as a model failure.

### 3.4 Predicting bone matrices: two independent links

The game's matrices are compared against **two** predictions, reported as separate checks, because
each one can only catch what the other cannot:

* `bones.bank` — predicted from the **bank as written on the disc under test** (re-read with
  `animations.parse_bank`, sampled with `export_gltf.sample_track`). Proves *bank → game*: the game
  plays what the file says, the decoder reads the file the way the game does, and the Python
  composition below is right. It cannot see an importer bug, because the importer's output is both
  its input and its expectation (axis convention, bone roll, quaternion sign/handedness, 30 vs 60 Hz
  time scaling, a wrong glTF-name → bone-ID map would all pass).
* `bones.source` — predicted from the **source of the edit**: the glTF (or the fixture's edit
  spec) the user/fixture produced, sampled on the glTF's own timeline and converted with the
  exporter's conventions run backwards (`pose.py` owns one function `gltf_pose(gltf, action,
  t_seconds) → {bone_id: local TRS in game space}`: undo the 180° root turn, the scale-axis node
  chains, the folded leaf rest scales, and the 30 fps ↔ raw-time factor documented in the README).
  Proves *source → game*. A failure here with `bones.bank` passing means the **importer** wrote a
  bank that is self-consistent but not what the artist asked for; a failure in both means the
  decoder/composition or the game-side read is wrong; `bones.bank` failing alone is impossible if
  the importer is deterministic and is reported as `ORACLE_INCONSISTENT`.

For retail (no edit) the "source" is `export_gltf`'s own output of the retail bank, so
`bones.source` on retail (P5) is the exporter's conventions test, and G0 (§4.2) is the
exporter → importer no-op round trip.

`export_gltf.sample_track(track, time)` returns the channels of one bone track at a raw ANIM time;
the matched C gives the composition: `local = CTRLBuildMatrix(anim)` =
`(T·R)·Qs·S·Qs⁻¹`, `local = Rest·Anim` when `replaceHierarchyCtrl == 0`, `forward = parent.forward
· local` with `inheritanceFlag`, actorWorld from the slot's world control, FlipX/FlipY and the
`+0x137` π rotation only on the remap path (`animations.md` §5.1). The oracle (same steps for
both links; only the sampled source differs):

1. At a `Z0` hit on `fn_800A84C4` (the retrace callback) inside the window — never at an arbitrary
   Ctrl-C, which can land mid pose-build and read torn matrices — read slot k: animID, actor, every bone's `boneID`,
   `animPipe.previousTime` (the time the current matrices were sampled at: the renderer samples,
   then advances), `forwardMtx`.
2. Sample the link's source at `previousTime` — for `bones.bank` the bank re-read from the disc
   under test with `animations.parse_bank`; for `bones.source` the edited glTF via `gltf_pose()` — sample each track at `previousTime`, build local and forward matrices
   in Python (`tools/emutest/pose.py`, reusing `export_gltf.rest_worlds`/`matmul` helpers), apply
   actorWorld read from memory (`worldControl` at actor `+0x1C`), and compare.
3. Tolerance: elements within `max(2e-3, 1e-4·|value|)`. Justification: quaternions are s16/16384,
   fixed-point channels have ≤ 2^-4..2^-8 steps, matrices are built in f32 paired singles; a wrong
   key, wrong bone or wrong interpolation mode moves elements by ≥ 1e-2. The tolerance is tightened
   after the first golden run shows the real residual.
4. Scope for the first version: slots with `boneRemap == NULL` (right-handed batter: no flips) and
   banks with quaternion/translation tracks. Left-handed flips and the Euler quirk are extensions.

This oracle is the only one that says *"the game is playing the keys we wrote, on the bones we
meant"* independent of rendering, and it is what turns an animation import failure from "the
picture differs" into "bone 12 at t=3.0 differs by 0.8 in translation Z".

## 4. Oracles per phase

Each oracle is a named check with (expected result, failure meaning). The reference ("golden") run is
the retail disc through the same scenario, cached by key `(disc sha256, scenario id, Dolphin
package version, image digest, harness version)`.

### 4.1 Phase 1 — identical round trip

| check | expected | failure means |
|---|---|---|
| `boot` | `S0` reaches the title; no crash breakpoint | packing/placement broke the disc (fst, descriptor rows, ARAM size) |
| `events_identical` | the event log (load/anim breakpoint hits with their frame indices) equals the golden's **modulo frame offset per load phase** (each load may shift by ≤ 8 frames; order and arguments must be identical) | a file is read from the wrong place or has the wrong size |
| `frames_identical` | in every capture window, each frame is byte-identical to the golden frame with the same event-relative index | the rebuilt file decodes differently in the game than on the host (encoder bug not caught by byte comparison: can't happen for Phase 1, which is byte-identical; so a failure here is a harness/determinism bug — see `self_determinism`) |
| `self_determinism` | golden vs a second golden run: 100% identical frames in windows, identical events | the suite's premise is broken (host nondeterminism, FMA, backend); nothing else may be reported until this passes |

Exact equality (`mean_abs == 0`) replaces today's 90% because the inputs are now frame-exact; the
baseline run is kept only as `self_determinism`.

### 4.2 Phase 2 — controlled edits with known effects

Two fixture families, generated by `tools/emutest/fixtures.py` (never committed; the user's data)
and put back with `mssb_files.py` logic. Each fixture also runs the **host-side** Tier 0 checks (§6).

**G — through glTF, the user's real path** (`export_gltf.py` → scripted edit of the glTF, the way
a Blender user would → importer → disc). These are the go/no-go fixtures for animation import:

| fixture | edit | expected observable | failure means |
|---|---|---|---|
| `G0 gltf_noop` | export the character with the preview bank and track 2, import unchanged | disc bank bytes may differ from retail (repacked), but `bones.source`, `bones.bank` and the golden's bone tables agree within tolerance in `S1` (Tier 1) and `S2`/`S3` (Tier 2); `WRONG_ANIM_TIMING` clean | lossy resampling, requantization, key dropping/merging, time-scale drift in exporter↔importer |
| `G1 gltf_rotate_bone` | in the glTF, add +30° about the bone's local X to every key of one bone (right upper arm) in **one** Action: the preview pose (Tier 1) and, in Tier 2, `t2_s02_id77_BatterSwingBat` | `bones.source` matches the edited glTF during that sequence only; `bones.bank` matches the written bank; all other sequences and bones equal golden; `S1` pixel diff confined to the arm region | `bones.source` fails, `bones.bank` passes → importer convention (axis/sign/roll/mapping); both fail → decoder/composition; diff in other sequences → wrong pool/sequence written |
| `G2 gltf_retime` | stretch one Action to 2× its length (keys at 2× time, duration doubled) | the game plays it at half speed: `animID` window twice as many retraces as golden (±1), `previousTime` advances 0.5 raw units per update as before, matrices at each retrace match the retimed source | `WRONG_ANIM_TIMING`: 30/60 Hz factor, duration field, key-time quantization |
| `G3 gltf_new_action` | import a sequence with a different key count (resampled at every frame) | as G1 for the resampled sequence; pool/segment layout different from retail but valid | key-count handling, pool segmenting |

**F — direct decode edits** (model side, generated from `gpc.decode`; they bypass glTF on purpose
to isolate the writer from the mesh importer):

| fixture | edit | expected observable | failure means |
|---|---|---|---|
| `F1 head_scale` | scale the head **geometry** (the vertices of the head's display piece and any body vertices weighted to the head bone, about the bone origin) by 1.5 in tracks 0, 1 and the master body. Not the bone's rest control: that would change `local = Rest·Anim` and so the bone oracle | `S1`/`S2`: pixels differ only inside `region.head ∪ region.shadow` (dilated 8 px); ≥ 1% of `region.head` pixels change by > 8/255; outside: zero changed pixels. Bone oracle: identical to golden (skeleton and animation untouched) | diff outside region = other data shifted (offset/relocation bug, wrong geometry descriptor); no diff = file not loaded (wrong placement) or wrong body (ARAM vs disc); bone diff = the importer rewrote the layout it should have left alone |
| `F2 rotate_bone_in_one_anim` | same edit as G1 but applied to the decoded bank directly (`animations.write_bank`), Tier 1 on the preview bank's current sequence, Tier 2 on track 2 sequence 2 | `bones.bank` shows the +30° on that bone during that sequence only; other sequences identical to golden | diff in other sequences = wrong sequence/pool written; no diff = bank not loaded or bone ID mismatch (track dropped); diff on other bones = quaternion packing/ordering bug. F2 passing while G1 fails isolates the glTF importer from the bank writer |
| `F3 add_vertices` | add a visible tetrahedron (4 vertices, 4 triangles, skinned to the head bone, SK1 list) to the hi and lo bodies | `S1`/`S2`: changed pixels form one new blob inside `region.head` dilated 24 px; `S5`/`S6` same on the lo body; vertex/triangle counts read back from the disc match the request | missing blob = display list or skin list not updated; exploded blob = wrong quantization/stride; crash = `fn_80018024` buffer too small (grown descriptor not honoured) |
| `F4 new_body_on_skeleton` | replace the mesh with a re-triangulated copy (different vertex count, same bones, from `export_gltf` → importer) | `S1`–`S6`: bone oracle identical to golden; pixel diff ≤ small (re-triangulation changes shading slightly): `mean_abs < 1.0` inside the character region, zero outside | bone diff = skeleton rewritten wrong; large pixel diff = skin weights/inverse bind wrong |
| `F5 grow_and_move` | grow the hi body by 64 KB of unused **geometry** data (a padding vertex array nothing references) so it no longer fits in place (file appended / blob moved) and bump the descriptors. Not the texture archive: a family base's overlay (`lbl_800F73B8[c][1]`) must stay exactly the archive's size, so growing the archive would break every colour variant; the fixture is also run on a character with no overlay (Mario) and on a family base (Toad 13) to cover both | `boot` passes; `events_identical` modulo offsets; `frames_identical` in all windows; for the family base, the variant's preview also identical | any failure = descriptor copy missed (DOL/REL rows), ARAM allocation size, blob move, overlay offset |
| `F6 texture_palette` | recolour the hat texture (palette swap) in the body archive; separately in the overlay of a variant | `S1`: diff confined to the hat; hue of the hat region changes as predicted (mean R/G/B shift sign) | wrong region = texture header offsets; no change = overlay not applied (`fn_8002254C`) |
| `F7 other_chars_unchanged` | any of the above | every slot whose charID ≠ target: bone oracle identical, and in windows where only that other character is isolated, frames identical | cross-contamination: shared bank/body written, wrong charID slot |
| `F8 no_crash_hang` | any | no `__OSUnhandledException`/`OSPanic` hit; every checkpoint reached within its frame budget (`timeout_frames`, 3× golden duration) | see §5 |

`region.*` per scene come from the golden run: `scenarios/<id>/regions.json` holds screen rectangles
(`head`, `body`, `shadow`, `bat`, `glove`) in the dump's pixel space for the capture window's frames.
First version: drawn by hand on the golden frames (one-time, per scene, per camera). Later: computed
from the bone forward matrices once the camera (view/projection) location in RAM is found (open, §8).
Scenes with a moving camera (`S5`, `S6`) use only the bone oracle and "one connected blob" checks.

### 4.3 Negative controls (must FAIL, in the named class)

| control | edit | must produce |
|---|---|---|
| `N1 bad_skin_id` | set `skinFileID` ≥ `numDescriptors` in the hi body | `CRASH` at PC 0x800233A0 region (via `__OSUnhandledException` hit or the OSReport line), on the first `fn_80017814` for the target |
| `N2 misplaced_file` | write the body to the disc but leave one descriptor copy (e.g. `game.rel`'s) stale | `WRONG_FILE` (events show a size mismatch at `fn_8001758C`, or `MISSING_MESH`/garbage pixels) |
| `N3 bone_id_typo` | change one track's `bone_id` to an ID absent from the layout | `WRONG_SKINNING`/`ANIM_TRACK_DROPPED`: bone oracle shows that bone at rest while the key says otherwise |
| `N4 quant_overflow` | key value outside the s16 fixed-point range (encoder must refuse; if forced through) | `EXPLODED_VERTICES` class on the bone oracle (|Δ| ≫ tolerance) |
| `N5 desync_control` | drop 1 record from the movie | `DESYNC` at a checkpoint, never a model-class verdict |
| `N6 wrong_dolphin` | run with `CPUThread=True` (dual core) | `self_determinism` fails → suite refuses to score |

The negative controls run in CI for the harness itself; they define what each failure class looks
like, which is what "know what we're looking for" needs.

## 5. Failure taxonomy

| class | detector | distinct signature | artifacts saved |
|---|---|---|---|
| `CRASH` | `Z0` on `__OSUnhandledException`, `OSPanic`; PanicAlert text in stderr (`UsePanicHandlers=False` keeps Qt from blocking — unverified) | stop packet PC, SRR0 read from `0x80003xxx` OS context or GPRs; OSReport tail | last 60 frames, GPR dump (`g`), 64 KB around the faulting address, `g_hugeAnimStruct` dump (0x3154 B), event log |
| `HANG` | checkpoint not reached within `timeout_frames` while retraces continue | frames keep coming, state frozen | last 60 frames, memory dump as above, the predicate that timed out |
| `DESYNC` | a checkpoint predicate false at its poll index (movie mode) | screen/state mismatch at a *menu* checkpoint, before any scene | frames around the checkpoint, diff vs golden frame at same index, the generated .dtm, the step id; the suite then re-runs in driver mode to re-derive timing (§7) |
| `ROSTER_DRIFT` | roster checkpoint ≠ golden | load-timing dependent RNG | both rosters, event log offsets |
| `WRONG_CHARACTER` | `slot.charID` or `fn_8001758C` args ≠ expected | the game loaded another charID: fixture patch/navigation wrong, or clone tables | event log, `lbl_803C6724`, `inMemRoster` |
| `WRONG_FILE` / `FILE_MOVED_WRONG` | `fn_8001758C` → ARAMTransfer descriptor size/offset read from `lbl_803CB790[track]`/master rows ≠ what the importer wrote; or Tier 0 descriptor audit | size/offset mismatch per copy | the descriptor rows from RAM vs from disc tables |
| `MISSING_MESH` | pixel check: `region.body` has < 20% of the golden's non-background pixels; event log shows the model built | character absent/partly absent | window frames, mask heatmap |
| `EXPLODED_VERTICES` | bone oracle |Δ| ≫ tol on many bones, or pixel blob far outside `region.body` (connected component beyond 2× bbox) | | heatmap, bone table |
| `WRONG_SKINNING` | bone oracle OK but pixels differ inside the region beyond the fixture's expectation (vertices follow wrong bones) | matrices right, picture wrong | heatmap, skin list dump from the disc file |
| `ANIM_TRACK_DROPPED` | bone at rest pose while the bank keys it | | bone table with the offending ID |
| `WRONG_ANIM_TIMING` | `animID` transitions at the right order but `previousTime`/duration differ from golden by > 1 update; or the swing lasts the wrong number of frames | | event log with frame indices, both runs |
| `TEXTURE_GARBAGE` | pixel: region hue histogram far from golden and from the fixture's prediction; high local entropy | | window frames, region crops |
| `NONDETERMINISTIC` | `self_determinism` fails | | both goldens' first differing frames |
| `ORACLE_INCONSISTENT` | `bones.bank` fails while `bones.source` passes (the game agrees with the artist but not with our reading of the file the importer wrote) | decoder/parse_bank or the written bank's pool layout, not the importer's intent | both predictions and the game table for the first bad bone |

Every verdict carries `class`, `scene`, `evidence` (paths) and `first_bad_frame`. The report is
`out/<run>/report.json` + `report.md` with thumbnails; failures of different classes are never
collapsed into one "FAIL".

## 6. Tiers and runtime

Measured: ≈ 46 fps on cheap scenes (nogui), ≈ 21 fps averaged over menus+match, Qt batch ≈ 20–23 fps
on cheap scenes. Movie mode requires the Qt binary, so budget with **20 fps** until the Qt overhead
is measured (§8).

| tier | content | emulated frames | wall time at 20 fps | when |
|---|---|---|---|---|
| **Tier 0** (no emulator) | existing codec tests; `fixtures.py` self-checks; **loader audit**: all descriptor copies agree, packed size fits or was moved consistently, grown body ≤ heap rule of `fn_80018024`, sub-item ≤ largest on the roster (`fn_800145F8`), ARAM blob ≤ 16 MB, overlay size unchanged, every ANIM `bone_id` present in the layout, key values representable | 0 | 10–60 s | every importer change |
| **Tier 1 fast** | `S0` + `S1`: boot, menus, preview of the target, 90 captured frames; checks `boot`, `events`, `bones.bank` + `bones.source` on the preview slot, region pixel checks. **Animation coverage:** the preview plays one sequence of track 15 or 16 (§2.1); G0/G1/G2/F2 in Tier 1 edit *that* sequence, so an animation import is provable in one Tier 1 run. Track 2 (batting) and the match-only banks need Tier 2; `S2` joins Tier 1 only if P4 shows a practice drill reachable in < 1500 frames | ≈ 2200 (boot ~1300, menus ~600, capture ~300) | **~2 min** (1 min if nogui learns movies or the Qt overhead is removed) | per edit, interactively |
| **Tier 2 full** | `S0`–`S6` in one match (or practice drills), both bodies, hands/glove, 4 banks; all fixtures F1–F8 as separate discs (each its own run, parallelisable: one container per fixture, ~2 GB shm each) | ≈ 6000–9000 per disc | 5–8 min per disc; fixture set F1–F8 ≈ 8 runs ≈ 25 min on 3 parallel containers | before merging, nightly |
| Golden refresh | retail disc through every scenario, twice (`self_determinism`) | 2× tier 2 | once per (disc, Dolphin, harness) key | on cache miss |

Tier 1 reports in ≤ 2 min only if the golden is cached; the first ever run costs one golden.

### 6.1 Milestones (smallest useful slice first)

| milestone | when | built | proves | cannot prove |
|---|---|---|---|---|
| **M1 — harness + retail baseline** | before animation import starts | `Dockerfile`, `dolphin_session.py` (Xvfb + `dolphin-emu --batch` + GDB observer + MemoryWatcher), `gdb.py`, `dtm.py` + `scenarios/tier1_preview.json` with menu checkpoints, `oracles/boot.py`, `events.py`, `frames.py` (exact identity), `bones.py` with **both** links on retail (P5), Tier 0 loader audit, `self_determinism`, N5 desync control, golden cache, `report.json/md`. Scenario timings come from a pilot run observed with MemoryWatcher/frame dumps and edited by hand into the JSON (no driver mode) | the disc boots, the movie reaches the preview repeatably (two goldens identical), the preview's bank/slot/sub-items are known (P2 reads), the exporter's conventions reproduce the game's matrices on retail, a Phase 1 rebuilt disc is frame- and bone-identical, a dropped input is reported as DESYNC | anything about edited data; match scenes; pixels on Windows |
| **M2 — animation import** | with the animation importer | `fixtures.py` G0–G3 + F2 + N3 + N4, `WRONG_ANIM_TIMING`, F7 (other characters unchanged), `scenarios/tier2_match.json` (or practice, per P4) for track 2/5/4/3; Tier 1 runs G0–G2 on the preview bank | an animation edited in Blender-equivalent glTF plays on the right bones at the right time, importer conventions are right (source link), the bank writer is right (bank link), no cross-contamination | mesh changes; moved files beyond what a bank growth triggers |
| **M3 — mesh import** | with the mesh importer | `regions.json` per scene, F1/F3/F4/F5/F6, N1/N2, `MISSING_MESH`/`EXPLODED_VERTICES`/`WRONG_SKINNING`/`TEXTURE_GARBAGE`, `crash.py` (P6), P7 frame-index calibration, **driver mode** only if movies have proved brittle to file moves by then (F5 is the test that tells) | body/hand/glove edits, grown and moved files, overlays, crash signatures | left-handed flips, morphs (S7), automatic regions (camera) until those open items are done |

Driver mode (GDB-held `xdotool`, P1) is deferred: M1 needs only synthesized movies plus checkpoints,
and a re-timing is an edit of the scenario JSON followed by one validation run. The one reason to
pull it forward would be P2 showing that menu arrival frames move by more than the idle margins
between retail and a rebuilt disc; F5 in M3 is the planned detector.

## 7. Repeatability and robustness

* **Host speed independence.** Nothing waits on the wall clock: inputs are polls (movie) or
  retrace counts (driver); timeouts are in frames with a wall-clock watchdog of 3× the golden's
  duration at 10 fps. A slow laptop produces identical frames and events, just later.
* **Dolphin pinning.** `FROM debian:trixie@sha256:<digest>`; the harness asserts
  `dpkg -s dolphin-emu` = `2503+dfsg-1+deb13u1` and refuses other versions unless `--allow-dolphin`;
  the golden key includes it. The movie header's `revision` is informational. `bUseFMA` is pinned
  in the header; a host without FMA would change float results — the self-determinism check
  catches it, and the report says so.
* **Config pinning.** The container writes every INI from the harness (no inherited user
  config): single core, OGL, llvmpipe (`LIBGL_ALWAYS_SOFTWARE=1`), IR 1, no audio device, analytics
  off, `DebugModeEnabled=True`, `GDBPort`, `UsePanicHandlers=False`, Logger OSREPORT to file.
* **When the movie desyncs** (`DESYNC`): M1/M2 — the report names the failed checkpoint step and
  the frame the expected screen actually arrived on (from MemoryWatcher/event log), the scenario
  JSON is edited (poll of that step and later ones shifted), regenerated with `dtm.py`, and
  validated by one run against the golden's checkpoints; the golden itself does not change. M3 —
  if F5 shows that file moves shift menus beyond the idle margins, driver mode (`emutest.py record
  <scenario>`) re-derives the steps by state and writes the new `.dtm`. If the scene is never
  reached even with correct timing, the verdict is the game-side class
  (`HANG`/`CRASH`/`WRONG_CHARACTER`), not `DESYNC`. A GUI-recorded .dtm is accepted as a scenario
  input for users on Windows (`dtm.py` converts it to steps).
* **Windows parity.** The same `.dtm` plays in the user's Dolphin 2503 on Windows (same format;
  header forces the deterministic settings). Pixel goldens are per renderer, so on Windows only the
  movie + the Qt debugger/memory oracles apply (Dolphin's GDB stub is Windows-capable on the TCP
  path; the user's Dolphin Memory Engine can read the same addresses by hand from `addresses.md`).
  A one-page `WINDOWS.md` lists: load the .dtm, which frame/scene to look at, which addresses to
  watch.
* **Artifacts never leave the machine.** Frames, memory dumps and fixtures are game data; the
  output folder is gitignored and the report embeds only diff heatmaps and numbers.

## 8. Open questions, risks, what to prototype first

Ordered by how much of the design they de-risk:

(M1 needs P2, P3 and P5 first, plus P7 if its capture windows use absolute frame indices; P1 is only for driver mode, deferred to M3.)

1. **P1 (M3 only) — Frame-exact key hold across pause/continue (driver mode).** Hypothesis: with the CPU
   stopped at the retrace breakpoint, `xdotool keydown`, `c` × N hits, `xdotool keyup` → the game
   sees exactly N polls pressed (XInput2 events are consumed on the CPU thread's `UpdateInput`). Test:
   health screen, N = 1; then title → menu. If it fails, driver mode becomes "press at a state, hold
   ≥ 10 frames" (still state-triggered, ±1 frame), and the synthesized `.dtm` is the only exact path.
2. **P2 — Polls per frame and the synthesized movie through the menus.** Generate the existing
   `to_match.keys` path as a `.dtm` (steps at generous poll spacing), add menu checkpoints, confirm
   the roster is reproducible run-to-run and whether `FastDiscSpeed` makes it independent of a
   moved file (compare a retail run with a `F5 grow_and_move` run). Measure polls/frame with a
   `Z0` on `PADRead` (0x8007E188) for 100 retraces.
3. **P3 — Qt batch overhead.** 20 vs 46 fps. Try: Xvfb with a smaller screen, `Display.RenderToMain`
   off, `Qt.ini` to hide the game list, `QT_QPA_PLATFORM=offscreen` (likely breaks GLX), AVI dump
   instead of PNG. Alternative: a 15-line patch to `MainNoGUI.cpp` calling `Movie::PlayInput`
   (needs our own build — avoid unless the gap is > 2×). Decides whether Tier 1 is 1 or 2 minutes.
4. **P4 — Practice mode as the full-tier scene set.** Record the menu path; confirm P1 can choose
   the character and that batting/pitching/fielding drills exist without CPU picks; map which
   slot/variant/track each drill uses by reading the event log. If yes, replace the exhibition match
   for `S2`–`S6`.
5. **P5 — Bone-matrix oracle on retail, both links.** Before any fixture: read the preview slot's
   matrices in `S1` (and the batter's in `S2` once Tier 2 exists) and compare with (a) the bank
   sampled by `sample_track` + the §5.1 composition and (b) `export_gltf`'s own glTF of the same
   bank converted back by `gltf_pose`. Residual must be < 2e-3 on both; otherwise the composition
   (scale-quaternion order, rest·anim order, actorWorld) or the exporter's conventions are wrong on
   the Python side and must be fixed before either can judge imports.
6. **P6 — PanicAlert behaviour in Qt batch** (`UsePanicHandlers=False`), OSReport to file, crash
   breakpoints hit on `N1`. Needed for the `CRASH` class to be distinct from `HANG`.
7. **P7 — Frame-index calibration.** Stop at retrace N (count `Z0` hits from boot) and compare with
   the `Dump/Frames` file count; repeat under load (match scene). Decides whether absolute frame
   indices or event-order anchoring (§2.4) is used.
8. **Camera matrices in RAM** (projection of bones → automatic regions) — nice to have; hand-drawn
   regions first.
9. **Morph index address** for `S7`; **left-handed flips** in the bone oracle; the **preview's slot
   value** (`lha 0x16(r28)` in `fn_2_481F4`, decides track 15 vs 16) — read r4 at a `Z0` on
   `fn_80016710` in P2.
10. **Risk:** Dolphin's DVD timing model may make a *bigger* file (longer decompress on the emulated
    CPU) shift frames even with fast disc; the design tolerates shifts between phases, but a shift
    *inside* a capture window would change the pitch timing and so `S3`. Mitigation already in the
    design: windows are event-anchored; if `animID == 77` starts on a different absolute frame that
    is not a failure.
11. **Risk:** the Debian package is built from `2503+dfsg` with Debian patches; the `.dtm` header
    `revision` differs from upstream — harmless (not checked), but documented.

## 9. File layout and commands

`tools/emutest/` **replaces `tools/dolphin_check/`** (Dockerfile, run.sh, to_match.keys,
compare.py, dolphin_check.py): the image is reused with additions, the wall-clock key script and
the nearest-frame matcher are retired when M1 lands, and the README section "Checking a rebuilt
disc in Dolphin" is rewritten to point at `emutest.py`.

### 9.1 What the user does by hand on Windows (`tools/emutest/WINDOWS.md`)

| milestone | by hand on Windows Dolphin 2503 |
|---|---|
| M1 | Load the retail disc with `scenarios/tier1_preview.dtm` (Play Input Recording). Watch that the same character appears in the preview at the same point; the harness's `report.md` lists the expected frame and a thumbnail. Optional: Dolphin Memory Engine on `0x8036E548+0x2C50` → slot → `+0x252/+0x62` to confirm charID/animID (addresses tabulated in the file). |
| M2 | Export → edit in Blender → import with the tools; then run the same .dtm on the modified ISO and look at the preview (Tier 1) or play the match/practice path (Tier 2 .dtm) and watch the edited animation at the frame `report.md` names. The report's bone table says which bone/time to look at if the picture is off. |
| M3 | Same, plus the region thumbnails for the mesh fixtures; a crash on Windows should match the `CRASH` signature (PC/OSReport) the Linux run reports. |

```
tools/emutest/
  Dockerfile              debian:trixie@sha256:…, dolphin-emu, xvfb, xdotool, python3-numpy, python3-pil, ffmpeg
  emutest.py              CLI: run | golden | record | fixtures | report   (host side, stdlib)
  dolphin_session.py      Xvfb + dolphin-emu --batch + GDB client + MemoryWatcher listener (in-container)
  gdb.py                  minimal GDB remote client (m/M/p/Z0/z0/c/s/0x03, stop-packet drain, chunked reads)
  dtm.py                  scenario steps -> .dtm; .dtm -> steps (for GUI-recorded movies)
  driver.py               state-triggered input (P1), writes steps + .dtm
  addr.py                 names -> addresses from config/GYQE01/**/symbols.txt + a small table of struct offsets (§3.2)
  pose.py                 bone-matrix prediction: from a written bank (bones.bank) and from a glTF/edit spec via gltf_pose() (bones.source)
  oracles/                boot.py events.py frames.py regions.py bones.py texture.py crash.py
  fixtures.py             G0..G3 (via export_gltf -> edit -> importer), F1..F8, N1..N6 -> disc folders (never committed)
  scenarios/
    tier1_preview.json    steps + checkpoints + capture windows + regions
    tier2_match.json
    grids.json            cursor geometry read from the pilot
  golden/                 cache (gitignored): <key>/events.json, frames/<scene>/*.png, bones/<scene>.json, regions.json
  out/<run>/              report.json, report.md, artifacts/
```

```
py tools/emutest/emutest.py golden   --disc D:\mssb.iso --scenario tier1_preview --character mario
py tools/emutest/emutest.py run      --disc D:\mssb.iso --modified D:\mod.iso --scenario tier1_preview --character mario
py tools/emutest/emutest.py fixtures --disc D:\mssb.iso --out D:\fx --character mario F1 F2 F5 N1
py tools/emutest/emutest.py run      --disc D:\mssb.iso --modified D:\fx\F1 --scenario tier2_match --expect F1
py tools/emutest/emutest.py record   --disc D:\mssb.iso --scenario tier2_match        # driver mode -> .dtm (M3, deferred)
```

Scenario step example (`tier1_preview.json`):

```json
{"id": "tier1_preview", "steps": [
  {"at": 1500, "hold": 4, "buttons": ["A"], "expect": {"screen": "title"}},
  {"at": 1900, "hold": 4, "buttons": ["Start"]},
  {"at": 2300, "hold": 4, "buttons": ["A"], "expect": {"save_prompt": true}},
  {"grid": "captain", "target": "$character", "then": {"hold": 4, "buttons": []}},
  {"capture": "S1", "anchor": {"event": "anim_dispatch", "slot": "$preview_slot"}, "frames": 90,
   "oracles": ["bones", "regions:F*", "frames_identical:P1"]}
], "timeout_frames": 6000}
```

Report entry example:

```json
{"check": "F2.bones.S3", "status": "FAIL", "class": "ANIM_TRACK_DROPPED", "scene": "S3",
 "first_bad_frame": 5123, "detail": "bone 12 at previousTime 3.0: game=rest, predicted rotX=+30.0deg",
 "evidence": ["artifacts/S3/bones_5123.json", "artifacts/S3/frame_5123.png"]}
```

## 10. What this gives the Phase 2 loop

Each importer change gets, in ~2 min: *did the disc boot, did the game load the file I wrote from
where I put it, is my character on screen, are the bones where my keys say, did only the thing I
edited change*. The fixtures encode the edits the importer must support (vertex count change, bone
rotation, growth and move, texture), each with one predicted effect, and the negative controls pin
each failure class to a signature so that a red result names the subsystem, not just "different".

## M1 findings (2026-11-01, built and run)

M1 is built in `tools/emutest` (see its `emutest.py` docstring and `WINDOWS.md`). Everything
below was measured on this machine with the pinned image (`debian:trixie@sha256:2dc419c6…`,
`dolphin-emu 2503+dfsg-1+deb13u1`) and `orig/GYQE01`. Where it contradicts the design above, this
section wins.

### Corrections to the design

1. **S1 is the Minigames character select, not the exhibition captain select.** On the whole
   exhibition path (captain select, teammates, batting order, park, into the match) `fn_80016710`
   is never called: the captain/teammate screens draw the separate `menu_char_a` scenes. The 3D
   figure of **Main menu → Minigames → Bob-omb Derby → character select** is the one
   `fn_80016710` builds. Its caller is game.rel `fn_3_10C81C` (LR = game .text+0x10CACC, matched
   by code bytes; game.rel .text was at 0x8063F094), not menus `fn_2_481F4` (§2.1 row 1 is wrong
   about the caller and the screen). Arguments: `charID` 19 (the screen's default cursor,
   Bowser Jr.), `slot` 0 → `loadFielderAnimBank(0)` → **track 15** through `fn_80021BBC` (ARAM
   `master[432+19]`), `fn_8001758C` variant 1 / slotKind 0 (ARAM hi body `master[19]`, 43 bones),
   `fn_80012B90` sub-items, animation ID 105 = sequence 0. So S1 still proves what §2.2 wanted
   (ARAM body + track-15 bank + sub-items). Other characters need a cursor route (M2).
2. **The preview actor is remapped (mirrored).** `boneRemap != NULL`: left/right limb indices are
   swapped, every animated bone is conjugated by FlipY (FlipX for the root) and actorWorld is
   post-multiplied by diag(−1,1,−1). §3.4 step 4 ("first version: boneRemap == NULL") is
   impossible here; `pose.py` implements the remap path from the matched `fn_800B313C`
   (`boneRemap[i]` is indexed by **array index**, not by a bone-ID lookup as animations.md §5.1
   says; `+0x137` is 0 on every bone; no remap callback; blend weight 1 throughout S1).
3. **2 SI polls per retrace.** The game sees poll *p* on retrace *p*/2 − 2. Routes are written in
   frames and `scenario.py` converts. **A single dropped record is absorbed** (presses are held 4
   polls and the game samples one of each pair), so N5 drops the polls of one whole frame
   (2 records): every later press lands one frame early and the first input checkpoint
   (`minigames_chosen`, tolerance 0) reports DESYNC. Verified both ways by runs.
4. **The VI retrace counter restarts at the game's VIInit** (about 556 retraces after power-on,
   after the IPL/apploader). All frame numbers in routes and reports count from that restart;
   events before it are kept but marked epoch 0.
5. **Qt `--batch` is not the bottleneck; PNG frame dumping is.** Tier 1 with 3 containers in
   parallel: 29.9 fps with PNG dumps, 47.2 fps without dumping (≈ nogui's 46), 29.8 fps with a
   320×240 Xvfb screen (no effect). The design's "Qt 20 vs nogui 46 fps" was the dump cost. A
   video dump (`DumpFramesAsImages=False`) ran at 49.9 fps but its output was not checked (needs
   ffmpeg in the image and decoded-frame identity): the obvious next reduction (~85 s → ~50 s).
6. **MemoryWatcher is not free**: Dolphin sends its datagrams with blocking sends from the CPU
   thread, so an undrained socket stalls the emulator (seen as a hang after 11 bone frames).
   `dolphin_session.py` drains it at every stop and in every wait.
7. **GDB stub facts:** each request costs one turn of a ~40 ms loop, but all requests already
   queued are answered in that turn (10 × 4992-byte reads in 41 ms), so reads are pipelined
   (`gdb.read_batch`); bone reads for 90 frames × 43 bones take 7.9 s instead of 74 s. `m`
   answers 4992 bytes, refuses 8192. Ctrl-C yields *stop, empty packet, stop*; a breakpoint hit
   yields one stop. Registers: 0–31 GPR, 64 PC, 67 LR.
8. **Checkpoints need no stops.** Arrivals are evaluated after the run from the MemoryWatcher
   event stream (`*(lbl_803CBBCC)+2` selection and `+4` state, gameMode, loadState, slot 0
   charID/animID) and breakpoint hits; only captures anchor in real time. Input checkpoints must
   land on the golden's frame exactly, load checkpoints within 8 frames (thresholds.json).
9. **P7 (frame index):** once video runs there is exactly one dumped frame per retrace; the file
   count at a stop is stable after waiting for the PNG writer; the retrace − file-index offset is
   constant (23) over a run. A capture is measured at retrace-callback stops at both ends (an
   interrupt stop at the start gave 89 files for 90 retraces). Windows stay event-anchored.
10. **addr.py is a table, not a symbols.txt reader**: mssb-modding users have no decomp checkout.
    The table is checked against `config/GYQE01/symbols.txt` by `addr.verify` / `test_emutest.py`
    when mssb-dtk sits next to the repo. REL symbols are not used yet.
11. **The movie's last press is ~1 s before S1**; Dolphin then reverts to the idle live pad, and
    the run continues deterministically (no pad = no input).

### Prototype results

* **P2:** the synthesized movie reaches the preview through 5 checkpoints (main menu 1658,
  minigames chosen 1923, minigame list 1936, preview requested 2161, preview ready 2184), the
  same frames on every run; the phase-1 rebuilt disc (`gpc.py rebuild-disc`, every character file
  re-encoded and repacked with tighter LZSS) lands on the **same** frames: no load shift at all
  in Tier 1. The preview has no CPU picks, so `ROSTER_DRIFT` cannot occur in Tier 1. Not tested:
  a moved/grown file (F5, M3).
* **P3:** see correction 5. Tier 1 session 84–87 s; a full `run` with a cached golden 90 s wall
  (Tier 0 and the two canaries run in parallel with the target).
* **P5:** on retail S1, 90 frames × 43 bones: `bones.bank` max residual **1.05e-6**,
  `bones.source` **1.07e-6** on frames whose sampled time is on the glTF's 30 fps key grid and
  **8.8e-3** between keys. The between-keys residual is the glTF's LINEAR/slerp resampling of the
  bank's squad/Hermite interpolation, not a convention error, so `bones.source` is judged on the
  key grid and reports the rest (thresholds.json says why). The source glTF is built from the
  disc subfiles (what a user exports) and matches the game's ARAM master copies. `export_gltf`
  now records a folded leaf rest scale in node extras (`folded_scale`), which the source link
  needs to undo the fold from the glTF alone.
* **P7:** see correction 9.

### Acceptance runs (M1)

* `self_determinism`: golden runs a/b identical (fingerprint over all game-proper events,
  checkpoint frames, 90 capture frames and the bone tables), and a later `replay` of a full run
  reproduced all three sessions bit-for-bit.
* Phase-1 rebuilt disc: boot, 5 checkpoints, 5 breakpoint events, 90/90 frames, bones.bank,
  bones.source, bones.golden, memory: all PASS against the retail golden; Tier 0 audit PASS.
* Canaries on every run: N5 (one frame of polls dropped) → `checkpoint.minigames_chosen` FAIL
  **DESYNC**; N3 (track of bone 5 renamed to 250 in Bowser Jr.'s track-15 bank, subfile and ARAM
  copies) → `bones.source.S1` FAIL **ANIM_TRACK_DROPPED** while `bones.bank.S1` passes, and Tier 0
  `audit.bank_bones` FAIL ANIM_TRACK_DROPPED.

### Structure (for all mssb-modding features, not only the importer)

* **Routes** (`scenarios/routes.json`): named screen-to-screen step lists with arrival
  checkpoints, composed by scenarios; `emutest.py goto <route> --disc …` plays to a screen and
  saves frames and named structs for interactive feature work. Discs come from any tool.
* **Generic oracle kinds** (`oracles/`): boot, checkpoints, events (breakpoint log), frames,
  bones, memory; a pixel-region kind is the planned M3 addition. Scenarios declare them in JSON.
* **Tamper evidence**: `LOCK.json` (UNLOCKED, never PASS), `expected.json` with canaries
  (INVALID when a canary passes or fails in another class), golden key + hash in every report,
  `golden --refresh` recorded in `history.jsonl`; `test_lock.py` proves both rules.
* **Validates / replayable / transcripts / benchmarks**: every command writes a never-reused
  run folder (inputs, Dolphin INIs and logs, event log, memory, frames, report, metrics) and a
  line in `runs/index.jsonl`; `replay <id>` re-runs it from its folder and checks the
  fingerprint; `compare` diffs metrics (times, fps, checkpoint frames, residuals, verdicts) and
  flags regressions per thresholds.json.

### Not done in M1

Driver mode (P1), S2–S7 and Tier 2, regions and the pixel kinds, cursor routes for other
characters, fixtures beyond the two canaries (G0–G3, F1–F8, N1, N2, N4, N6), left-handed batter
flips outside the preview's remap, morphs, the video dump, and a run of the harness on Windows
(WINDOWS.md is written from the Linux runs).

### Review fixes (2026-11-01, after the independent M1 review)

* **No vacuous passes.** Each bone link must judge `min_judged_fraction` (1.0) of all bone
  samples in the capture, the capture must have bone data on every frame, and frames that blend
  (weight ≠ 1) are not judged; short of that the link FAILs as INCONCLUSIVE. A declared oracle
  that SKIPs makes the run INCONCLUSIVE (never PASS) unless the scenario sets `allow_skip`.
  bones.bank failing is called ORACLE_INCONSISTENT only when bones.source passed with full
  judgement.
* **bones.source is judged on every frame.** `export_gltf` now keys each Action at the bank's own
  key times with the game's interpolation where glTF has it: STEP, LINEAR (rotations: slerp
  without a shortest-path flip, as the game), CUBICSPLINE for Hermite (no ease) and Bezier
  channels (tangents per second). Squad rotations, eased Hermite and Euler channels are resampled
  every 0.5 raw units (the game's step at the default speed) and listed in the Action's extras
  `dense_samplers`; a bone using one is judged only on that grid. On retail S1 every channel is
  exact (all slerp rotations, one Hermite translation): bones.source max residual 8.6e-6 over
  all 3,870 bone samples (was: 45 of 90 frames judged). The old key-grid rule is gone. Retail
  bank survey: 266k slerp, 12.4k squad, 15k Hermite translation, 2.7k linear scale tracks.
* **anim_timing**: every bound pipe's previousTime advances by the expected speed (0.5) per
  retrace and wraps at its track duration (28 for Bowser Jr.'s sequence 0, seen twice in the
  window); the source action's duration equals the bank's; every key segment at least one game
  step wide is sampled once the window covers the action (310 segments on retail).
* The reviewer's discs: tangent ×15 (keys untouched) now fails bones.source SOURCE_MISMATCH with
  bones.bank passing; keyedit/aramonly fail bones.source SOURCE_MISMATCH (aramonly also Tier 0
  audit.track15); doctored sessions (pt + 0.25, all frames "actor changed", one blended frame)
  FAIL or are INCONCLUSIVE instead of passing.
* **The golden is re-fingerprinted on every use** (events, frame PNG bytes, bones); a changed
  golden file gives self_determinism FAIL GOLDEN_ALTERED, so the run is INVALID. The golden key
  holds the image ID and the cache records the lock hash it was made under.
* **Transcripts never go missing**: every command (audit included) runs inside a run folder that
  is closed in all cases (verdict HARNESS_ERROR and traceback.txt on an exception), indexed, and
  its containers are stopped. `--source-gltf` (with separate .bin buffers) is copied into the run
  folder and hashed. Replay checks every disc hash before starting anything. Capture frames of
  runs older than the last 20 are pruned (goldens in use excepted; `--keep-all` disables).
* `runs` shows the lock state and disc hash; `compare` reports git/lock/image/disc changes and by
  default pairs the last run with the previous run of the same scenario **on the same disc**.
* **The lock follows imports** (modulefinder over emutest.py and dolphin_session.py): it now
  covers tools/modding/clone_character.py (ISO and LZSS code), datamap formats.py, stats.py,
  sound.py besides the decoders. The image is rebuilt when the Dockerfile changes (label), every
  package version is listed in /etc/emutest-packages.txt and its hash recorded per session, and
  the harness runs Python with -B.
* `expected.json` targets take per-check expectations ("FAIL/<class>") for M2 fixtures whose
  frames and golden bones legitimately differ; reports say whether the overall matched.

## P4 findings: practice mode (2026-11-01, pilot + proposal)

Details, run ids and the harness patch: `tools/datamap/emutest_proposal/practice/README.md`.
Corrections to the sections above:

* **§2.3 option 2 works and replaces the exhibition match for S2/S3/S4.** Main menu → Practice
  → Free Play → *Free Batting* or *Free Pitching* opens a character select on the exhibition
  roster grid (`lbl_800FDE84`, cursor on Mario); any character unlocked on a fresh card is
  reachable by D-pad (the cursor stops on locked cells). The Batting/Pitching *lessons* always
  use Mario vs Luigi. No CPU picks, no RNG on screen before the first pitch (Free Batting: a
  pitching machine throws every 313 frames; Free Pitching: no batter, the pitcher waits for A).
* **§2.1/§2.2 rows for practice:** the batter is slot 9, team 1, variant 1 (ARAM hi body),
  remapped (boneRemap set), and plays **track 10** (not 2; identical data for sequences 0–5 on
  retail, so only an edit distinguishes them); the pitcher is **slot 0**, variant 0 (disc lo
  body), not remapped, and plays **track 18** (not 5). Swing = 77 (12 updates, first frame
  blended) → 80 (16 updates); the regular throw = 66 (100 updates, 4 blended lead frames). The
  stance re-dispatches 75 with a 10-frame blend every 60 raw units instead of wrapping.
* **§1.3 / M1 finding 11:** the movie's header settings (fast disc) apply only while the movie
  plays; a load after its last record takes longer (9 frames for the batter). Scenarios keep the
  movie running to the end (`movie_to_end`).
* **§2.4 / §3.3:** watch-triggered captures start 3–4 frames after the change; captures that must
  include an animation's first frame are armed by a breakpoint/watch and then polled at retrace
  callbacks with the CPU held (exact). Windows that open on an animation's first frame begin
  with a blend from the previous one; such leading frames are declared (`lead_blend_frames`) and
  only timed.
* **§6 Tier 2 cost:** one practice scene ≈ 3,650 emulated frames, a full `run` ≈ 190 s wall
  (session ≈ 177 s at 22 fps incl. ≈ 18 s of bone reads); the importer's G1 on the swing is
  provable in one such run.
