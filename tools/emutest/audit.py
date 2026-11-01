"""Tier 0: loader audit of a disc against its reference, no emulator (seconds).

Checks what the loader would trip over before Dolphin ever runs:
  audit.catalog        every descriptor table still parses (no new implausible rows)
  audit.copies         descriptor rows that named one file in the reference still name one file
                       (a stale copy in main.dol / game.rel / challenge.rel is a WRONG_FILE)
  audit.aram_blob      the ARAM blob fits the allocation fn_800227E4 makes (lis/addi immediates
                       at 0x800227EC/F4, 0x4D6600 in retail)
  audit.overlays       texture overlays (master 33..53) keep their size: a family base's
                       overlay is decompressed over the body's texture archive
  audit.track15        each character's track-15 bank: disc subfile and ARAM master copy equal
                       where they are equal in the reference
  audit.bank_bones     every ANIM track's bone ID exists in the character's hi body layout,
                       unless it was already absent in the reference (aux tracks)
"""
from pathlib import Path
import struct
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "datamap"))
import animations  # noqa: E402
import mssb_files  # noqa: E402

NUM_CHARS = 54


def open_cat(path):
    return mssb_files.open_catalog(str(path))[1]


def blob_alloc(cat):
    dol = cat.disc.image("dol")
    hi, = struct.unpack_from(">I", dol.data, dol.ram_off(0x800227EC))
    lo, = struct.unpack_from(">I", dol.data, dol.ram_off(0x800227F4))
    return ((hi & 0xFFFF) << 16) + struct.unpack(">h", struct.pack(">H", lo & 0xFFFF))[0]


def absent_bones(cat):
    """{(file id, sequence, bone id)} of bank tracks whose bone the hi body does not have."""
    out = set()
    for c in range(NUM_CHARS):
        body = cat.data(cat.find("subfile.%d" % (c * 19)))
        ids = {b["bone_id"] for b in animations.parse_layout(body)["bones"]}
        names = ["subfile.%d" % (c * 19 + t) for t in range(2, 19)] + ["master.%d" % (432 + c)]
        seen = set()
        for name in names:
            f = cat.find(name)
            if f.id in seen:
                continue
            seen.add(f.id)
            bank = animations.parse_bank(cat.data(f))
            for s in bank["sequences"]:
                for t in s["tracks"]:
                    if t["bone_id"] not in ids:
                        out.add((name, s["id"], t["bone_id"]))
    return out


def audit(disc, reference):
    from oracles import verdict
    out = []
    try:
        cat = open_cat(disc)
    except Exception as e:  # noqa: BLE001 - any parse failure is the finding
        return [verdict("audit.catalog", False, "WRONG_FILE", "the disc does not parse: %s" % e)]
    ref = open_cat(reference)
    new = sorted(set(cat.problems) - set(ref.problems))
    out.append(verdict("audit.catalog", not new, "WRONG_FILE", "; ".join(new[:5]) or
                       "%d files catalogued" % len(cat.files)))
    split = []
    for f in ref.files.values():
        names = [r.name for r in f.refs]
        homes = {cat.by_id[n].offset if n in cat.by_id else None for n in names}
        if len(homes) > 1:
            split.append("%s (%d copies)" % (f.id, len(names)))
    out.append(verdict("audit.copies", not split, "WRONG_FILE",
                       "copies disagree: " + ", ".join(split[:8]) if split else
                       "every descriptor copy agrees"))
    size, alloc = cat.disc.blob_desc()[1] & 0x00FFFFFF, blob_alloc(cat)
    out.append(verdict("audit.aram_blob", size <= alloc, "WRONG_FILE",
                       "blob 0x%X bytes, ARAM allocation 0x%X" % (size, alloc)))
    changed = [i for i in range(33, 54)
               if cat.find("master.%d" % i).size != ref.find("master.%d" % i).size]
    out.append(verdict("audit.overlays", not changed, "WRONG_FILE",
                       "overlay size changed: master %s" % changed if changed else
                       "21 overlays keep their size"))
    differ = []
    for c in range(NUM_CHARS):
        a, b = "subfile.%d" % (c * 19 + 15), "master.%d" % (432 + c)
        if ref.data(ref.find(a)) == ref.data(ref.find(b)) and cat.data(cat.find(a)) != cat.data(cat.find(b)):
            differ.append(c)
    out.append(verdict("audit.track15", not differ, "WRONG_FILE",
                       "subfile and ARAM copies differ for characters %s" % differ if differ else
                       "subfile and ARAM copies agree"))
    added = sorted(absent_bones(cat) - absent_bones(ref))
    out.append(verdict("audit.bank_bones", not added, "ANIM_TRACK_DROPPED",
                       "tracks for bones the body lacks: " + ", ".join(
                           "%s seq %d bone %d" % a for a in added[:8]) if added else
                       "every new track names a bone of its body"))
    return out
