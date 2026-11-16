"""Canary and fixture builders. A canary is a deliberately broken input with a known failure
class (expected.json); every full run plays the canaries next to the disc under test, and a
canary that passes, or fails in another class, makes the whole run INVALID.

  movie edits   drop_frames: leave out the SI polls of whole frames (N5)
  disc edits    built from the reference disc into the work folder, cached by recipe + disc
                hash; the reference is never written:
                N3  rename one track's bone ID in a character's bank (`track`, default 15; track
                    15 in both the disc subfile and the ARAM master copy): the game binds no
                    track to that bone
  G fixtures    the user's path (EMUTEST_DESIGN.md §4.2), built by build_fixture into the work
                folder, cached by recipe + disc hash: export_gltf -> scripted glTF edit ->
                import_anim; they give a disc and the edited glTF (the bones.source source)
                G0  export, import unchanged          G1  +30 deg about one bone's local X
                G2  one Action retimed 2x             G3  G1, then resampled every 0.5 raw units
"""
import hashlib
import json
from pathlib import Path
import shutil
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "datamap"))
import animations  # noqa: E402
import mssb_files  # noqa: E402
import fixtures_g  # noqa: E402

import scenario  # noqa: E402


def drop_polls(spec):
    """Poll indices of a movie-edit canary: the polls of `count` frames starting at `frame`."""
    first = scenario.POLLS_PER_FRAME * (spec["frame"] + scenario.POLL_OFFSET)
    return list(range(first, first + scenario.POLLS_PER_FRAME * spec.get("frames", 1)))


def rename_bone(data, sequence, bone_id, new_id):
    bank = animations.parse_bank(data, keyframes=True)
    tracks = [t for t in bank["sequences"][sequence]["tracks"] if t["bone_id"] == bone_id]
    if not tracks:
        raise ValueError("sequence %d has no track for bone %d" % (sequence, bone_id))
    tracks[0]["bone_id"] = new_id
    return animations.write_bank(bank)


def build_disc(spec, reference, work, ref_hash):
    """Folder of a disc-edit fixture (cached)."""
    key = hashlib.sha256(json.dumps([spec, ref_hash], sort_keys=True).encode()).hexdigest()[:16]
    out = Path(work) / "fixtures" / ("%s_%s" % (spec["recipe"], key))
    if (out / "sys" / "main.dol").exists() and (out / "fixture.json").exists():
        return out
    if out.exists():
        shutil.rmtree(out)
    if Path(reference).is_file():  # an ISO: extract it, as gpc.rebuild_disc does
        mssb_files.cc.extract_iso(Path(reference), out, lambda msg: None)
    else:
        shutil.copytree(str(reference), str(out))
    w = mssb_files.Work(out)
    if spec["recipe"] == "N3":
        c, track = spec["character"], spec.get("track", 15)
        names = ["subfile.%d" % (c * 19 + track)] + (["master.%d" % (432 + c)] if track == 15
                                                      else [])
        for name in names:
            data = w.cat.data(w.cat.find(name))
            mssb_files.apply_replace(w, name, rename_bone(data, spec["sequence"], spec["bone_id"],
                                                          spec["new_id"]))
    else:
        raise ValueError("unknown fixture recipe %s" % spec["recipe"])
    w.finish()
    (out / "fixture.json").write_text(json.dumps(spec, indent=1))
    return out


def build_fixture(spec, reference, work, ref_hash):
    """(disc folder, source glTF) of a G fixture (cached by recipe + reference hash)."""
    key = hashlib.sha256(json.dumps([spec, ref_hash], sort_keys=True).encode()).hexdigest()[:16]
    out = Path(work) / "fixtures" / ("%s_%s" % (spec["recipe"], key))
    disc, source = out / "disc", out / "source.gltf"
    if not ((disc / "sys" / "main.dol").exists() and (out / "fixture.json").exists()):
        if out.exists():
            shutil.rmtree(out)
        fixtures_g.build_g(spec, reference, out)
        (out / "fixture.json").write_text(json.dumps(spec, indent=1))
    return str(disc), str(source)
