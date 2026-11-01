#!/usr/bin/env python3
"""Inspect unrelocated GYQE01 charPipeline banks and body actor layouts.

Stdlib only. Extract with mssb_files.py first. JSON output is intended for local
analysis; it can contain game animation data and must not be redistributed.
See .agent/animations.md for the retail code evidence and export limitations.
"""
import argparse
import json
import math
from pathlib import Path
import struct

VERSION = 0x007B7960
QUANT_FORMATS = {0: "B", 1: "b", 2: "H", 3: "h", 4: "f"}


class Reader:
    """Read bounded, big-endian records relative to one file section."""

    def __init__(self, data):
        self.data = data

    def check(self, offset, size):
        if offset < 0 or size < 0 or offset + size > len(self.data):
            raise ValueError("out-of-range span 0x%X + 0x%X" % (offset, size))

    def unpack(self, fmt, offset):
        self.check(offset, struct.calcsize(">" + fmt))
        values = struct.unpack_from(">" + fmt, self.data, offset)
        if any(isinstance(x, float) and not math.isfinite(x) for x in values):
            raise ValueError("non-finite number at 0x%X" % offset)
        return values

    def string(self, offset):
        self.check(offset, 1)
        end = self.data.find(b"\0", offset)
        if end < 0:
            raise ValueError("unterminated sequence name at 0x%X" % offset)
        return self.data[offset:end].decode("ascii", errors="backslashreplace")

    def numbers(self, offset, count, quantization):
        kind, shift = quantization >> 4, quantization & 15
        if kind not in QUANT_FORMATS:
            raise ValueError("unsupported quantization 0x%02X" % quantization)
        values = self.unpack(str(count) + QUANT_FORMATS[kind], offset)
        # GetData (0x800B5CF0) copies f32 as stored; integer formats are multiplied by 2**-shift.
        return [float(x) if kind == 4 else x / (1 << shift) for x in values]


def _settings(reader, offset, quantization, anim_type):
    """Decode setting channels in the order used by Do*Animation."""
    if anim_type & ~0x3F:
        raise ValueError("unsupported animation type 0x%02X" % anim_type)
    if quantization >> 4 not in QUANT_FORMATS:
        raise ValueError("unsupported quantization 0x%02X" % quantization)
    width = struct.calcsize(QUANT_FORMATS[quantization >> 4])
    result = {}
    if anim_type & 0x10:
        # ANIMTick's matrix branch reads twelve floats, independent of kind.
        return {"matrix": [x / (1 << (quantization & 15))
                           for x in reader.unpack("12f", offset)]}
    if anim_type & 2:
        result["scale"] = reader.numbers(offset, 3, quantization)
        offset += 3 * width
        if anim_type & 0x20:
            result["scale_quaternion"] = reader.numbers(offset, 4, quantization)
            offset += 4 * width
    if anim_type & 8:
        # Retail DoQuatAnimation uses fixed s16 / 16384, not quantizeInfo.
        result["quaternion"] = reader.numbers(offset, 4, 0x3E)
        offset += 8
    elif anim_type & 4:
        result["euler"] = reader.numbers(offset, 3, quantization)
        offset += 3 * width
    if anim_type & 1:
        result["translation"] = reader.numbers(offset, 3, quantization)
    return result


def _auxiliary(reader, offset, quantization, anim_type, interpolation):
    """Decode key +8 in scale, rotation, translation order.

    in/out are Bezier offsets, Hermite tangents or Squad control quaternions.
    A segment reads the current key's ease[1] and the next key's ease[0].
    """
    result = {}
    width = struct.calcsize(QUANT_FORMATS[quantization >> 4])

    def vectors(name, count, quant, element_width, eased=False):
        nonlocal offset
        if offset == 0:
            raise ValueError("missing interpolation payload for %s" % name)
        result[name] = {"in": reader.numbers(offset, count, quant),
                        "out": reader.numbers(offset + count * element_width, count, quant)}
        offset += 2 * count * element_width
        if eased:
            result[name]["ease"] = reader.numbers(offset, 2, 0x3E)
            offset += 4

    if anim_type & 0x10:
        return result
    scale_mode = (interpolation >> 2) & 3
    if anim_type & 2 and scale_mode in (2, 3):
        vectors("scale", 3, quantization, width, scale_mode == 3)
    rotation_mode = (interpolation >> 4) & 7
    if anim_type & 8 and rotation_mode in (4, 5):
        # Quaternion controls are always s16/16384.
        vectors("quaternion", 4, 0x3E, 2, rotation_mode == 5)
    elif anim_type & 4 and rotation_mode in (2, 3):
        if rotation_mode == 3:
            # Reserved by offset arithmetic; DoEulerAnimation panics instead.
            reader.check(offset, 6 * width + 4)
            offset += 6 * width + 4
        else:
            vectors("euler", 3, quantization, width)
    translation_mode = interpolation & 3
    if anim_type & 1 and translation_mode in (2, 3):
        vectors("translation", 3, quantization, width, translation_mode == 3)
    return result


def segment_ease(current, following, channel):
    """Return the game's (ease-in, ease-out) pair for one key segment."""
    return (current["auxiliary"][channel]["ease"][1],
            following["auxiliary"][channel]["ease"][0])


def parse_bank(data, keyframes=False):
    """List every sequence and bone track; optionally decode each key's setting."""
    reader = Reader(data)
    version, sequences, bank_id, ns, nt, nk, user_size, user_offset = reader.unpack("IIHHHHII", 0)
    if version != VERSION:
        raise ValueError("unsupported ANIM version 0x%08X" % version)
    # ANIMGet relocates contiguous tables beginning at +0x18, regardless of +4.
    if sequences != 0x18:
        raise ValueError("sequence table must begin at 0x18 for retail ANIMGet")
    track_base = 0x18 + ns * 12
    key_base = track_base + nt * 16
    reader.check(0x18, ns * 12 + nt * 16 + nk * 12)
    if user_size:
        reader.check(user_offset, user_size)
    result = {"version": version, "bank_id": bank_id, "num_sequences": ns,
              "num_tracks": nt, "num_keyframes": nk, "user_data_size": user_size,
              "user_data_offset": user_offset, "sequences": []}
    for sequence_id in range(ns):
        name, tracks, count, pad = reader.unpack("IIHH", sequences + sequence_id * 12)
        if tracks < track_base or (tracks - track_base) % 16 or tracks + count * 16 > key_base:
            raise ValueError("sequence track span is outside track table")
        sequence = {"id": sequence_id, "name": reader.string(name), "tracks": []}
        for index in range(count):
            duration, keys, total, bone_id, quant, kind, interp, replace = reader.unpack(
                "fIHHBBBB", tracks + index * 16)
            if keys < key_base or (keys - key_base) % 12 or keys + total * 12 > key_base + nk * 12:
                raise ValueError("track keyframe span is outside keyframe table")
            track = {"bone_id": bone_id, "duration": duration, "num_keyframes": total,
                     "quantization": quant, "anim_type": kind, "interpolation": interp,
                     "translation_interpolation": interp & 3,
                     "scale_interpolation": (interp >> 2) & 3,
                     "rotation_interpolation": (interp >> 4) & 7,
                     "replace_hierarchy_control": replace}
            previous = -math.inf
            frames = []
            for k in range(total):
                time, setting, auxiliary = reader.unpack("fII", keys + 12 * k)
                if time < previous:
                    raise ValueError("keyframe times decrease")
                previous = time
                reader.check(setting, 1)
                if auxiliary:
                    reader.check(auxiliary, 1)
                if keyframes:
                    frames.append({"time": time, "setting_offset": setting,
                                   "interpolation_offset": auxiliary,
                                   "channels": _settings(reader, setting, quant, kind),
                                   "auxiliary": _auxiliary(reader, auxiliary, quant, kind, interp)})
            if keyframes:
                track["keyframes"] = frames
            sequence["tracks"].append(track)
        result["sequences"].append(sequence)
    if keyframes:
        result["pool_segments"] = _pool_segments(result["sequences"])
        # Most banks align each name to 4 bytes; one (Yoshi's track 8) packs them.
        result["names_aligned"] = all(reader.unpack("I", sequences + 12 * i)[0] % 4 == 0
                                      for i in range(ns))
    return result


def _pack_numbers(values, quantization):
    """Inverse of Reader.numbers: quantize `values` exactly or raise."""
    kind, shift = quantization >> 4, quantization & 15
    if kind not in QUANT_FORMATS:
        raise ValueError("unsupported quantization 0x%02X" % quantization)
    if kind == 4:
        return struct.pack(">%df" % len(values), *values)
    raw = [value * (1 << shift) for value in values]
    lo, hi = {0: (0, 255), 1: (-128, 127), 2: (0, 65535), 3: (-32768, 32767)}[kind]
    for value, x in zip(values, raw):
        if x != int(x):
            raise ValueError("%r is not on the grid of quantization 0x%02X (multiples of 1/%d); "
                             "round it first" % (value, quantization, 1 << shift))
        if not lo <= x <= hi:
            raise ValueError("%r is out of range for quantization 0x%02X (%s / %d covers %g to "
                             "%g)" % (value, quantization, QUANT_FORMATS[kind], 1 << shift,
                                      lo / (1 << shift), hi / (1 << shift)))
    return struct.pack(">%d%s" % (len(raw), QUANT_FORMATS[kind]), *(int(x) for x in raw))


def _pack_settings(channels, quantization, anim_type):
    """Inverse of _settings."""
    if anim_type & 0x10:
        return struct.pack(">12f", *(x * (1 << (quantization & 15)) for x in channels["matrix"]))
    out = b""
    if anim_type & 2:
        out += _pack_numbers(channels["scale"], quantization)
        if anim_type & 0x20:
            out += _pack_numbers(channels["scale_quaternion"], quantization)
    if anim_type & 8:
        out += _pack_numbers(channels["quaternion"], 0x3E)
    elif anim_type & 4:
        out += _pack_numbers(channels["euler"], quantization)
    if anim_type & 1:
        out += _pack_numbers(channels["translation"], quantization)
    return out


def _pack_auxiliary(auxiliary, quantization, anim_type, interpolation):
    """Inverse of _auxiliary; b"" when the track has no interpolation payload."""
    out = b""

    def vectors(name, quant, eased=False):
        nonlocal out
        out += _pack_numbers(auxiliary[name]["in"], quant) + _pack_numbers(auxiliary[name]["out"], quant)
        if eased:
            out += _pack_numbers(auxiliary[name]["ease"], 0x3E)

    if anim_type & 0x10:
        return out
    scale_mode = (interpolation >> 2) & 3
    if anim_type & 2 and scale_mode in (2, 3):
        vectors("scale", quantization, scale_mode == 3)
    rotation_mode = (interpolation >> 4) & 7
    if anim_type & 8 and rotation_mode in (4, 5):
        vectors("quaternion", 0x3E, rotation_mode == 5)
    elif anim_type & 4 and rotation_mode in (2, 3):
        if rotation_mode == 3:
            raise ValueError("Euler Hermite payloads are not decoded")
        vectors("euler", quantization)
    translation_mode = interpolation & 3
    if anim_type & 1 and translation_mode in (2, 3):
        vectors("translation", quantization, translation_mode == 3)
    return out


def _setting_format(track):
    return [track["anim_type"], track["quantization"]]


def _interpolation_format(track):
    return [track["interpolation"], track["anim_type"], track["quantization"]]


def _pool_segments(sequences):
    """Recover how the converter pooled payloads (write_bank), from the stored offsets.
    Segments list sequences by position in the bank."""
    # Sequences sharing a payload, or whose payload spans overlap, were pooled together.
    spans = []  # per sequence: (offsets, [(first, last) per section])
    for sequence in sequences:
        sections = []
        offsets = set()
        for name in ("setting_offset", "interpolation_offset"):
            values = [frame[name] for track in sequence["tracks"]
                      for frame in track["keyframes"] if frame[name]]
            offsets.update(values)
            if values:
                sections.append((min(values), max(values)))
        spans.append((offsets, sections))

    def pooled(a, b):
        return bool(a[0] & b[0]) or any(x[0] < y[1] and y[0] < x[1]
                                        for x in a[1] for y in b[1])

    result = []
    for position, span in enumerate(spans):
        if result and (not span[0] or any(pooled(spans[i], span)
                                          for i in result[-1]["sequences"])):
            result[-1]["sequences"].append(position)
        else:
            result.append({"sequences": [position]})
    for segment in result:
        # Unshared: every key's payload in key order. Shared: one pool per track format,
        # identical payloads once, sorted by bytes; record the formats' order.
        tracks = [t for i in segment["sequences"] for t in sequences[i]["tracks"]]
        seen = {}
        shared = False
        for name, fmt in (("setting_offset", _setting_format),
                          ("interpolation_offset", _interpolation_format)):
            last = -1
            for track in tracks:
                for frame in track["keyframes"]:
                    offset = frame[name]
                    if offset:
                        if offset <= last:
                            shared = True
                        last = offset
                        seen.setdefault(name, {}).setdefault(tuple(fmt(track)), offset)
                        seen[name][tuple(fmt(track))] = min(seen[name][tuple(fmt(track))], offset)
        segment["shared"] = shared
        if shared:
            for name, key in (("setting_offset", "setting_formats"),
                              ("interpolation_offset", "interpolation_formats")):
                formats = seen.get(name, {})
                segment[key] = [list(f) for f in sorted(formats, key=formats.get)]
    return result


def write_bank(bank):
    """Encode a parse_bank(..., keyframes=True) result back into an unrelocated ANIM bank.

    Tables follow the header in sequence, track and key order, then every settings payload,
    then every interpolation payload, then the sequence names (4-byte aligned unless bank["names_aligned"] is false). Payloads are
    pooled by segment (bank["pool_segments"]; one segment for a bank converted in one go, one
    per sequence in banks assembled from separately converted sequences). An unshared segment
    stores every key's payload in key order, 4-byte aligned. A shared segment has one pool per
    track format (setting_formats / interpolation_formats give their order; new formats go
    last), holding each distinct payload once, sorted by bytes."""
    sequences = bank["sequences"]
    if bank["user_data_size"]:
        raise ValueError("bank user data is not supported")
    num_tracks = sum(len(s["tracks"]) for s in sequences)
    num_keys = sum(len(t["keyframes"]) for s in sequences for t in s["tracks"])
    track_base = 0x18 + 12 * len(sequences)
    key_base = track_base + 16 * num_tracks
    # pool_segments name sequences by their position in bank["sequences"]; a sequence that no
    # segment lists gets a shared segment of its own
    segments = [dict(segment) for segment in bank.get("pool_segments") or []]
    listed = [i for segment in segments for i in segment["sequences"]]
    if len(set(listed)) != len(listed) or any(not 0 <= i < len(sequences) for i in listed):
        raise ValueError("pool_segments must list each sequence position at most once")
    segments += [{"sequences": [i], "shared": True}
                 for i in range(len(sequences)) if i not in set(listed)]
    payloads = bytearray()
    cursor = key_base + 12 * num_keys
    references = {}  # (sequence, track, key, section) -> offset
    for section, formatter, key in ((0, _setting_format, "setting_formats"),
                                    (1, _interpolation_format, "interpolation_formats")):
        for segment in segments:
            entries = []  # (format, payload, reference)
            for sequence_id in segment["sequences"]:
                for t, track in enumerate(sequences[sequence_id]["tracks"]):
                    quant, kind, interp = (track["quantization"], track["anim_type"],
                                           track["interpolation"])
                    for k, frame in enumerate(track["keyframes"]):
                        payload = (_pack_auxiliary(frame["auxiliary"], quant, kind, interp)
                                   if section else
                                   _pack_settings(frame["channels"], quant, kind))
                        if not payload and not section:
                            raise ValueError("sequence %d track %d: animType 0x%02X has no "
                                             "channels to store" % (sequence_id, t, kind))
                        if payload:
                            entries.append((formatter(track), payload, (sequence_id, t, k, section)))
            if not segment["shared"]:
                while (cursor + len(payloads)) % 4:
                    payloads.append(0)
                for _, payload, reference in entries:
                    references[reference] = cursor + len(payloads)
                    payloads += payload
                continue
            order = [list(f) for f in segment.get(key, [])]
            for fmt, _, _ in entries:
                if fmt not in order:
                    order.append(fmt)
            for fmt in order:
                pool = {}
                for payload in sorted(set(p for f, p, _ in entries if f == fmt)):
                    pool[payload] = cursor + len(payloads)
                    payloads += payload
                for f, payload, reference in entries:
                    if f == fmt:
                        references[reference] = pool[payload]
    cursor += len(payloads)
    names = bytearray()
    name_offsets = []
    align = 4 if bank.get("names_aligned", True) else 1
    for sequence in sequences:
        if not sequence["name"]:
            name_offsets.append(0)
            continue
        while (cursor + len(names)) % align:
            names.append(0)
        name_offsets.append(cursor + len(names))
        names += sequence["name"].encode("ascii") + b"\0"
    while (cursor + len(names)) % align and names:
        names.append(0)
    out = bytearray(struct.pack(">IIHHHHII", VERSION, 0x18, bank["bank_id"], len(sequences),
                                num_tracks, num_keys, 0, bank["user_data_offset"]))
    track_index = 0
    for sequence, name in zip(sequences, name_offsets):
        out += struct.pack(">IIHH", name, track_base + 16 * track_index, len(sequence["tracks"]), 0)
        track_index += len(sequence["tracks"])
    key_index = 0
    for sequence in sequences:
        for track in sequence["tracks"]:
            out += struct.pack(">fIHHBBBB", track["duration"], key_base + 12 * key_index,
                               len(track["keyframes"]), track["bone_id"], track["quantization"],
                               track["anim_type"], track["interpolation"],
                               track["replace_hierarchy_control"])
            key_index += len(track["keyframes"])
    for s, sequence in enumerate(sequences):
        for t, track in enumerate(sequence["tracks"]):
            for k, frame in enumerate(track["keyframes"]):
                out += struct.pack(">fII", frame["time"], references[(s, t, k, 0)],
                                   references.get((s, t, k, 1), 0))
    return bytes(out + payloads + names)


def parse_layout(data):
    """Read a body's .gpc layout, including stable bone IDs and parent IDs."""
    body = Reader(data)
    layout_offset, = body.unpack("I", 4)
    body.check(layout_offset, 0x20)
    reader = Reader(data[layout_offset:])
    version, actor_id, count, tree_offset, root, palette, skin, pad, size, user = reader.unpack(
        "IHHIIIHHII", 0)
    if version != VERSION:
        raise ValueError("unsupported actor-layout version")
    reader.check(0x20, count * 0x1C)
    offsets = {0x20 + i * 0x1C: i for i in range(count)}

    def bone_index(pointer):
        if pointer == 0:
            return None
        if pointer not in offsets:
            raise ValueError("hierarchy pointer does not name an ActorBone")
        return offsets[pointer]

    bones = []
    for i in range(count):
        control, prev, nxt, parent, child, geo_id, bone_id, inherit, priority, pad = reader.unpack(
            "5IHHBBH", 0x20 + i * 0x1C)
        bone = {"index": i, "bone_id": bone_id, "parent_index": bone_index(parent),
                "previous_index": bone_index(prev), "next_index": bone_index(nxt),
                "child_index": bone_index(child), "geometry_id": geo_id,
                "inheritance": inherit, "priority": priority, "control_offset": control}
        if control:
            # CTRLControl is a one-byte type, three padding bytes, then floats.
            ctrl_type, = reader.unpack("B", control)
            bone["control_type"] = ctrl_type
            reader.check(control, 0x44)
        bones.append(bone)
    for bone in bones:
        parent = bone["parent_index"]
        bone["parent_bone_id"] = None if parent is None else bones[parent]["bone_id"]
    return {"layout_offset": layout_offset, "actor_id": actor_id, "num_bones": count,
            "tree_offset": tree_offset, "root_index": bone_index(root), "skin_file_id": skin,
            "bones": bones}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("file", type=Path)
    parser.add_argument("--layout", action="store_true", help="inspect a body .gpc instead of an ANIM bank")
    parser.add_argument("--keyframes", action="store_true", help="include decoded setting values (large)")
    parser.add_argument("--sequence", type=int, help="only show this zero-based sequence")
    parser.add_argument("--out", type=Path, help="write JSON here instead of stdout")
    args = parser.parse_args()
    try:
        result = parse_layout(args.file.read_bytes()) if args.layout else parse_bank(
            args.file.read_bytes(), args.keyframes)
        if args.sequence is not None:
            if args.layout or not 0 <= args.sequence < result["num_sequences"]:
                raise ValueError("sequence outside bank")
            result["sequences"] = [result["sequences"][args.sequence]]
        output = json.dumps(result, indent=2, allow_nan=False) + "\n"
        if args.out:
            args.out.write_text(output, encoding="utf-8")
        else:
            print(output, end="")
    except (ValueError, OSError) as error:
        parser.exit(2, "error: %s\n" % error)


if __name__ == "__main__":
    main()
