"""bones: the game's bone forward matrices in a capture against two independent predictions
(EMUTEST_DESIGN.md §3.4) and against the golden:

  bones.bank    from the bank and body on the disc under test (animations.parse_bank +
                export_gltf.sample_track + the matched composition in pose.py)
  bones.source  from the source of the edit: a glTF (--source-gltf), by default export_gltf's
                own export of the reference disc, read back by pose.gltf_controls
  bones.golden  the game's matrices equal the golden run's, frame by frame

Classes: a bone the bank keys but the game plays at rest is ANIM_TRACK_DROPPED (either link);
bones.source failing otherwise is SOURCE_MISMATCH (the importer wrote something other than the
glTF); bones.bank failing while bones.source passes is ORACLE_INCONSISTENT; both failing is
ANIM_MISMATCH (decoder, composition or the game-side read).
"""
import json
from pathlib import Path
import struct
import sys

HERE = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(HERE))
sys.path.insert(0, str(HERE.parent / "datamap"))
import pose  # noqa: E402
import animations  # noqa: E402
import export_gltf as eg  # noqa: E402
import mssb_files  # noqa: E402

BODY_TABLE = 0x800F73B8  # lbl_800F73B8[charID] = {u8 master body, s8 overlay}


def disc_files(path, character, track):
    """(ARAM body, track bank) of a character as the game loads them for the preview:
    master[lbl_800F73B8[c].body] and master[432+c] (track 15) or subfile c*19+track."""
    _, cat = mssb_files.open_catalog(str(path))
    dol = cat.disc.image("dol")
    body_index = dol.data[dol.ram_off(BODY_TABLE) + 2 * character]
    body = cat.data(cat.find("master.%d" % body_index))
    name = "master.%d" % (432 + character) if track == 15 else "subfile.%d" % (character * 19 + track)
    return body, cat.data(cat.find(name))


def export_source(path, character, track, sequences):
    """export_gltf's glTF of the character's disc files (hi body subfile c*19, bank subfile
    c*19+track), one Action per sequence, named as the exporter names them."""
    _, cat = mssb_files.open_catalog(str(path))
    body = cat.data(cat.find("subfile.%d" % (character * 19)))
    bank = animations.parse_bank(cat.data(cat.find("subfile.%d" % (character * 19 + track))),
                                 keyframes=True)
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


def check(spec, run, golden, ctx):
    from . import verdict
    cid = spec["capture"]
    cap = run["session"]["bones"].get(cid)
    names = ["bones.bank.%s" % cid, "bones.source.%s" % cid, "bones.golden.%s" % cid]
    if not cap or not cap.get("frames"):
        return [verdict(n, False, "MISSING_CAPTURE", "no bone frames for %s" % cid) for n in names]
    t = ctx["thresholds"]["bones"]
    lay = cap["layout"]
    if lay["remap_callback"] or any(f.get("weight", 1) != 1 for f in cap["frames"]):
        return [verdict(n, True, skip=True, detail="remap callback or blending: outside the "
                        "oracle's scope") for n in names]
    character = ctx["params"]["character"] if spec["character"] == "$character" else spec["character"]
    track = spec["bank"]["track"]
    body, bank_data = disc_files(ctx["disc"], character, track)
    bank = animations.parse_bank(bank_data, keyframes=True)
    layout = animations.parse_layout(body)
    order = eg.runtime_bone_order(layout)
    if [layout["bones"][i]["bone_id"] for i in order] != lay["ids"]:
        return [verdict(names[0], False, "WRONG_SKELETON",
                        "the game's bone order differs from the disc body's layout")] + \
            [verdict(n, True, skip=True) for n in names[1:]]
    _, rest = pose.rest_controls(body)
    remap = {"source": lay["remap_source"], "axis": lay["axis137"]} if lay["remap"] else None
    frames = [f for f in cap["frames"] if "bones" in f]
    sequences = sorted({f["anim"][1] - spec["sequence_base"] for f in frames})
    if ctx.get("source_gltf"):
        doc = json.loads(Path(ctx["source_gltf"]).read_text())
    else:
        doc = export_source(ctx["reference"], character, track, sequences)
    world_of = {}
    worst = {"bank": (0.0, None), "source": (0.0, None), "between": 0.0}
    first_bad = {"bank": None, "source": None}
    cls = {"bank": None, "source": None}
    judged_source = 0
    for f in frames:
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
        src = pose.gltf_controls(doc, action, layout,
                                 {layout["bones"][i]["bone_id"]: (T or 0.0) / 30 for i in order})
        fwd_src = pose.forward_matrices(layout, pose.local_matrices(layout, rest, src, remap),
                                        world, bool(remap))
        on_grid = not t["source_on_key_grid_only"] or T is None or float(T).is_integer()
        judged_source += on_grid
        for k, i in enumerate(order):
            bid = layout["bones"][i]["bone_id"]
            game = f["bones"][k]["m"]
            ok, r = within(game, fwd_bank[i], t)
            if bid in tracks and not f["bones"][k].get("track"):
                ok, why = False, "ANIM_TRACK_DROPPED"
            else:
                why = None
            if r > worst["bank"][0]:
                worst["bank"] = (r, (f["retrace"], bid))
            if not ok and first_bad["bank"] is None:
                first_bad["bank"] = (f["retrace"], bid, r)
                cls["bank"] = why
            ok_s, r_s = within(game, fwd_src[i], t)
            if not on_grid:
                worst["between"] = max(worst["between"], r_s)
                continue
            if r_s > worst["source"][0]:
                worst["source"] = (r_s, (f["retrace"], bid))
            if not ok_s and first_bad["source"] is None:
                first_bad["source"] = (f["retrace"], bid, r_s)
                # the game shows this bone as if it had no track while the source keys it
                at_rest = pose.local_matrices(layout, rest,
                                              {j: v for j, v in src.items() if j != i}, remap)
                rest_ok, _ = within(game, pose.forward_matrices(layout, at_rest, world,
                                                                 bool(remap))[i], t)
                cls["source"] = "ANIM_TRACK_DROPPED" if rest_ok and i in src else "SOURCE_MISMATCH"
    bank_ok, source_ok = first_bad["bank"] is None, first_bad["source"] is None
    if not bank_ok and cls["bank"] is None:
        cls["bank"] = "ORACLE_INCONSISTENT" if source_ok else "ANIM_MISMATCH"

    def detail(link):
        bad = first_bad[link]
        text = "max residual %.2e over %d frames x %d bones" % (worst[link][0], len(frames),
                                                                 len(order))
        if link == "source":
            text += " (%d frames on the glTF key grid judged; between keys max %.2e)" % (
                judged_source, worst["between"])
        if bad:
            text += "; first bad: retrace %d bone %d residual %.3g" % bad
        return text
    out = [verdict(names[0], bank_ok, cls["bank"], detail("bank"),
                   first_bad["bank"] and first_bad["bank"][0],
                   metrics={"max_residual": worst["bank"][0]}),
           verdict(names[1], source_ok, cls["source"], detail("source"),
                   first_bad["source"] and first_bad["source"][0],
                   metrics={"max_residual": worst["source"][0],
                            "between_keys_residual": worst["between"]})]
    if golden is None or not golden["session"]["bones"].get(cid):
        out.append(verdict(names[2], True, skip=True, detail="no golden"))
    else:
        ref = [f for f in golden["session"]["bones"][cid]["frames"] if "bones" in f]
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
    return out
