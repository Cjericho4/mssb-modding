"""bones: the game's bone forward matrices in a capture against two independent predictions
(EMUTEST_DESIGN.md §3.4), against the golden, and the animation's timing:

  bones.bank    from the bank and body on the disc under test (animations.parse_bank +
                export_gltf.sample_track + the matched composition in pose.py)
  bones.source  from the source of the edit: a glTF (--source-gltf), by default export_gltf's
                export of the reference disc, evaluated with its own samplers at the time the
                game sampled (exact everywhere for STEP/LINEAR/CUBICSPLINE channels; resampled
                channels only on their grid)
  bones.golden  the game's matrices equal the golden run's, frame by frame
  anim_timing   every bound pipe advances by the expected speed per retrace, wraps (or clamps)
                at its track's duration, the source action has the bank's duration, and every
                key segment is sampled once the window covers the whole action

Classes: a bone the bank keys but the game plays at rest is ANIM_TRACK_DROPPED (either link);
bones.source failing otherwise is SOURCE_MISMATCH (the importer wrote something other than the
glTF); bones.bank failing while bones.source passes is ORACLE_INCONSISTENT; both failing is
ANIM_MISMATCH; timing errors are WRONG_ANIM_TIMING. A link that judged fewer frames or bone
samples than thresholds.json requires FAILs as INCONCLUSIVE: an oracle never passes vacuously.
A scenario may declare `lead_blend_frames` N for a window that opens on an animation's first
frame: up to N leading frames that blend from the previous animation are timed, not judged, and
are left out of the bone links' required count (every other frame must still be judged).
"""
from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(HERE))
sys.path.insert(0, str(HERE.parent / "datamap"))
import pose  # noqa: E402
import animations  # noqa: E402
import export_gltf as eg  # noqa: E402
import mssb_files  # noqa: E402

BODY_TABLE = 0x800F73B8  # lbl_800F73B8[charID] = {u8 master body, s8 overlay}


def body_file(cat, kind, character):
    """The body a slot loads: master_body (ARAM, lbl_800F73B8), subfile_hi / subfile_lo."""
    if kind == "master_body":
        dol = cat.disc.image("dol")
        return "master.%d" % dol.data[dol.ram_off(BODY_TABLE) + 2 * character]
    return "subfile.%d" % (character * 19 + {"subfile_hi": 0, "subfile_lo": 1}[kind])


def bank_file(kind, character, track):
    """master: the ARAM copy (only track 15 has one, master[432+c]); subfile: c*19+track."""
    if kind == "master":
        if track != 15:
            raise ValueError("only track 15 has an ARAM master copy")
        return "master.%d" % (432 + character)
    return "subfile.%d" % (character * 19 + track)


def disc_files(path, character, body_kind, bank_kind, track):
    _, cat = mssb_files.open_catalog(str(path))
    return (cat.data(cat.find(body_file(cat, body_kind, character))),
            cat.data(cat.find(bank_file(bank_kind, character, track))))


def export_source(path, character, body_kind, bank_kind, track, sequences):
    """export_gltf's glTF of the character's files on `path` (by default the hi body subfile
    and the bank subfile: what a user exports), one Action per sequence."""
    body, bank_data = disc_files(path, character, body_kind, bank_kind, track)
    bank = animations.parse_bank(bank_data, keyframes=True)
    layout = animations.parse_layout(body)
    axes = eg.scale_axis_bones(layout, [bank["sequences"][s]["tracks"] for s in sequences])
    doc, buf, layout, handles, poses = eg.skeleton(body, character, axes, markers=False)
    for s in sequences:
        eg.add_animation(doc, buf, bank, s, layout, handles, poses, eg.animation_name(track, s))
    buf.finish(doc)
    return doc


def within(game, predicted, t):
    flat = [x for row in predicted[:3] for x in row]
    excess = max(abs(a - b) - max(t["abs"], t["rel"] * abs(b)) for a, b in zip(game, flat))
    return excess <= 0, max(abs(a - b) for a, b in zip(game, flat))


def timing(frames, order, layout, bank, spec, source_duration, t):
    """(ok, class, detail, metrics) for anim_timing."""
    speed, eps = spec["speed"], t["timing_eps"]
    problems, pairs = [], 0
    for prev, cur in zip(frames, frames[1:]):
        if prev["anim"][1] != cur["anim"][1]:
            continue
        seq = prev["anim"][1] - spec["sequence_base"]
        tracks = {tr["bone_id"]: tr for tr in bank["sequences"][seq]["tracks"]}
        pairs += 1
        for k, i in enumerate(order):
            a, b = prev["bones"][k], cur["bones"][k]
            if not a.get("track") or not b.get("track"):
                continue
            bid = layout["bones"][i]["bone_id"]
            if abs(a.get("sp", speed) - speed) > eps:
                problems.append("retrace %d bone %d pipe speed %g, expected %g" % (
                    cur["retrace"], bid, a["sp"], speed))
                continue
            duration = tracks[bid]["duration"] if bid in tracks else None
            want = a["pt"] + speed
            ok = [want]
            if duration is not None and want >= duration - eps:
                ok = [want - duration, duration] if a.get("loop", 1) else [duration]
                if abs(want - duration) <= eps:
                    ok += [0.0]
            if not any(abs(b["pt"] - w) <= eps for w in ok):
                problems.append("retrace %d bone %d previousTime %g after %g, expected %s" % (
                    cur["retrace"], bid, b["pt"], a["pt"], "/".join("%g" % w for w in ok)))
    first_seq = frames[0]["anim"][1] - spec["sequence_base"]
    tracks = {tr["bone_id"]: tr for tr in bank["sequences"][first_seq]["tracks"]}
    bank_duration = max(tr["duration"] for tr in tracks.values())
    if source_duration is not None and abs(source_duration - bank_duration) > eps:
        problems.insert(0, "source action lasts %g raw units, the bank %g" % (
            source_duration, bank_duration))
    covered, uncovered, short = 0, [], False
    for k, i in enumerate(order):
        bid = layout["bones"][i]["bone_id"]
        if bid not in tracks or not frames[0]["bones"][k].get("track"):
            continue
        tr = tracks[bid]
        pts = [f["bones"][k]["pt"] for f in frames if f["anim"][1] - spec["sequence_base"] ==
               first_seq and f["bones"][k].get("track")]
        if len(pts) * speed < tr["duration"]:
            short = True
            continue
        times = [key["time"] for key in tr["keyframes"]]
        for x, y in zip(times, times[1:]):
            if y - x < speed:
                continue  # narrower than one game step: may legitimately be skipped
            if any(x - eps <= p < y - eps for p in pts):
                covered += 1
            else:
                uncovered.append("bone %d [%g,%g)" % (bid, x, y))
    if uncovered:
        problems.append("key segments never sampled: " + ", ".join(uncovered[:5]))
    metrics = {"frame_pairs": pairs, "key_segments_sampled": covered}
    if problems:
        return False, "WRONG_ANIM_TIMING", "; ".join(problems[:4]), metrics
    if pairs < len(frames) - 1 - t["max_sequence_changes"] or short or not covered:
        return False, "INCONCLUSIVE", ("the window is shorter than the action: key coverage "
                                       "not judged" if short else
                                       "only %d frame pairs judged" % pairs), metrics
    return True, None, "%d frame pairs advance by %g and wrap at %g; %d key segments sampled" % (
        pairs, speed, bank_duration, covered), metrics


def check(spec, run, golden, ctx):
    from . import verdict
    cid = spec["capture"]
    cap = run["session"]["bones"].get(cid)
    names = ["bones.bank.%s" % cid, "bones.source.%s" % cid, "bones.golden.%s" % cid,
             "anim_timing.%s" % cid]
    expected_frames = run["session"]["captures"].get(cid, {}).get("frames", 0)
    frames = [f for f in (cap or {}).get("frames", []) if "bones" in f]
    t = ctx["thresholds"]["bones"]
    if not frames or len(frames) < max(expected_frames, 1):
        return [verdict(n, False, "INCONCLUSIVE", "%d of %d capture frames have bone data" % (
            len(frames), expected_frames)) for n in names]
    lay = cap["layout"]
    if lay["remap_callback"]:
        return [verdict(n, False, skip=True, detail="the actor has a remap callback: outside "
                        "the oracle's scope") for n in names]
    blended = {f["retrace"] for f in frames if abs(f.get("weight", 1) - 1) > 1e-6}
    # lead_blend_frames (declared by the scenario): a window that starts on an animation's
    # first frame begins with the game blending from the previous animation (weight < 1). Those
    # leading frames are timed (anim_timing needs their previousTime) but their matrices are not
    # predictable from one bank, so the bone links leave them out of the count they must judge.
    # Only blending frames at the very start qualify; any other blend still makes a link
    # INCONCLUSIVE.
    lead = []
    for f in frames[:spec.get("lead_blend_frames", 0)]:
        if f["retrace"] not in blended:
            break
        lead.append(f["retrace"])
    character = spec["character"]
    track = spec["bank"]["track"]
    body, bank_data = disc_files(ctx["disc"], character, spec["body"]["file"],
                                 spec["bank"]["file"], track)
    bank = animations.parse_bank(bank_data, keyframes=True)
    layout = animations.parse_layout(body)
    order = eg.runtime_bone_order(layout)
    if [layout["bones"][i]["bone_id"] for i in order] != lay["ids"]:
        return [verdict(names[0], False, "WRONG_SKELETON",
                        "the game's bone order differs from the disc body's layout")] + \
            [verdict(n, False, "WRONG_SKELETON", "see %s" % names[0]) for n in names[1:]]
    _, rest = pose.rest_controls(body)
    remap = {"source": lay["remap_source"], "axis": lay["axis137"]} if lay["remap"] else None
    sequences = sorted({f["anim"][1] - spec["sequence_base"] for f in frames})
    src = spec.get("source", {})
    if ctx.get("source_gltf"):
        doc = pose.load_gltf(ctx["source_gltf"])
    else:
        doc = export_source(ctx["reference"], character, src.get("body", "subfile_hi"),
                            src.get("bank", "subfile"), track, sequences)
    world_of = {}
    worst = {"bank": (0.0, None), "source": (0.0, None)}
    first_bad = {"bank": None, "source": None}
    cls = {"bank": None, "source": None}
    judged = {"bank": 0, "source": 0}
    for f in frames:
        if f["retrace"] in blended:
            continue
        seq = f["anim"][1] - spec["sequence_base"]
        tracks = {tr["bone_id"] for tr in bank["sequences"][seq]["tracks"]}
        times, T = {}, None
        for k, i in enumerate(order):
            row = f["bones"][k]
            if row.get("track"):
                times[layout["bones"][i]["bone_id"]] = row["pt"]
                T = row["pt"] if T is None else T
        world = world_of.setdefault(f["world"], pose.world_control(bytes.fromhex(f["world"])))
        _, _, anim_bank = pose.bank_controls(body, bank, seq, times)
        fwd_bank = pose.forward_matrices(layout, pose.local_matrices(layout, rest, anim_bank, remap),
                                         world, bool(remap))
        action = eg.animation_name(track, seq)
        seconds = {layout["bones"][i]["bone_id"]: times.get(layout["bones"][i]["bone_id"],
                                                            T or 0.0) / 30 for i in order}
        anim_src, inexact = pose.gltf_controls(doc, action, layout, seconds)
        fwd_src = pose.forward_matrices(layout, pose.local_matrices(layout, rest, anim_src, remap),
                                        world, bool(remap))
        # a bone is judged by the source link only if it and its ancestors are exact
        unsure = set()
        for i in order:
            p = layout["bones"][i]["parent_index"]
            if i in inexact or (p is not None and p in unsure):
                unsure.add(i)
        for k, i in enumerate(order):
            bid = layout["bones"][i]["bone_id"]
            game = f["bones"][k]["m"]
            ok, r = within(game, fwd_bank[i], t)
            judged["bank"] += 1
            why = None
            if bid in tracks and not f["bones"][k].get("track"):
                ok, why = False, "ANIM_TRACK_DROPPED"
            if r > worst["bank"][0]:
                worst["bank"] = (r, (f["retrace"], bid))
            if not ok and first_bad["bank"] is None:
                first_bad["bank"] = (f["retrace"], bid, r)
                cls["bank"] = why
            if i in unsure:
                continue
            judged["source"] += 1
            ok_s, r_s = within(game, fwd_src[i], t)
            if r_s > worst["source"][0]:
                worst["source"] = (r_s, (f["retrace"], bid))
            if not ok_s and first_bad["source"] is None:
                first_bad["source"] = (f["retrace"], bid, r_s)
                # the game shows this bone as if it had no track while the source keys it
                at_rest = pose.local_matrices(layout, rest,
                                              {j: v for j, v in anim_src.items() if j != i}, remap)
                rest_ok, _ = within(game, pose.forward_matrices(layout, at_rest, world,
                                                                 bool(remap))[i], t)
                cls["source"] = ("ANIM_TRACK_DROPPED" if rest_ok and i in anim_src
                                 else "SOURCE_MISMATCH")
    need = t["min_judged_fraction"] * (len(frames) - len(lead)) * len(order)
    status = {}
    for link in ("bank", "source"):
        if first_bad[link]:
            status[link] = (False, cls[link])
        elif judged[link] < need:
            status[link] = (False, "INCONCLUSIVE")
        else:
            status[link] = (True, None)
    if not status["bank"][0] and status["bank"][1] is None:
        status["bank"] = (False, "ORACLE_INCONSISTENT" if status["source"][0] else "ANIM_MISMATCH")

    def detail(link):
        text = "max residual %.2e; %d of %d bone samples judged over %d frames" % (
            worst[link][0], judged[link], len(frames) * len(order), len(frames))
        if lead:
            text += "; %d leading blend frame(s) declared, timed only" % len(lead)
        if len(blended) > len(lead):
            text += "; %d frames blending (weight != 1) not judged" % (len(blended) - len(lead))
        if first_bad[link]:
            text += "; first bad: retrace %d bone %d residual %.3g" % first_bad[link]
        return text
    out = [verdict(names[0], status["bank"][0], status["bank"][1], detail("bank"),
                   first_bad["bank"] and first_bad["bank"][0],
                   metrics={"max_residual": worst["bank"][0], "judged": judged["bank"]}),
           verdict(names[1], status["source"][0], status["source"][1], detail("source"),
                   first_bad["source"] and first_bad["source"][0],
                   metrics={"max_residual": worst["source"][0], "judged": judged["source"]})]
    ref = [f for f in (golden or {}).get("session", {}).get("bones", {}).get(cid, {})
           .get("frames", []) if "bones" in f]
    if golden is None:
        out.append(verdict(names[2], False, skip=True, detail="no golden"))
    elif len(ref) < expected_frames:
        out.append(verdict(names[2], False, "INCONCLUSIVE", "the golden has %d of %d bone "
                           "frames" % (len(ref), expected_frames)))
    else:
        diff = next((k for k, (a, b) in enumerate(zip(frames, ref))
                     if [r["m"] for r in a["bones"]] != [r["m"] for r in b["bones"]]
                     or a["anim"] != b["anim"]), None)
        if diff is None and len(frames) != len(ref):
            diff = min(len(frames), len(ref))
        cls_g = "NONDETERMINISTIC" if ctx["mode"] == "determinism" else "BONES_DIFFER"
        out.append(verdict(names[2], diff is None, cls_g,
                           "%d frames identical" % len(frames) if diff is None else
                           "window frame %d differs from the golden" % diff,
                           frames[diff]["retrace"] if diff is not None and diff < len(frames)
                           else None))
    source_duration = pose.action_duration(doc, eg.animation_name(track, sequences[0]))
    ok, c, text, m = timing(frames, order, layout, bank, spec, source_duration, t)
    out.append(verdict(names[3], ok, c, text, metrics=m))
    return out
