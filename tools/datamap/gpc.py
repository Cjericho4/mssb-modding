#!/usr/bin/env python3
"""Decode and re-encode GYQE01 character models: body `.gpc` files and sub-items (hands/gloves).

Stdlib only. decode(data) turns a model file into plain JSON-compatible data (lists, dicts,
numbers, strings; byte blobs as hex); encode(model) lays that data out again the way the retail
converter did, recomputing every offset, table, copy and padding byte. For every retail
character model encode(decode(data)) == data (test_model_roundtrip.py).

    py gpc.py check  subfile.0.gpc              # decode, re-encode, compare
    py gpc.py decode subfile.0.gpc mario.json   # local game data: don't share the JSON
    py gpc.py encode mario.json mario.gpc
    py gpc.py rebuild-disc <disc> roundtrip.iso   # every character file re-encoded, put back

Files (unrelocated; offsets relative to the file unless noted):
* body (`subfile.(c*19+0/1)`, `master.0..32`): root {texture archive, actor layout, geo
  palette, skin, morph}; the texture archive holds the body's textures.
* sub-item (`subitem.N`, `master.54..`): root {actor layout, geo palette, morph, event script};
  it draws with the body's textures. ARAM copies have no script (word 3 = 0).

Kept as stored, not derived: texture pixels and palettes (Clone Maker owns those), texture
header fields, bone rest poses (controls), each descriptor's bounding box (the converter took
it from unquantized vertices), colour arrays, display-state settings, morph shapes and
event-script keys. The skin's bzero range and flush list are kept when they cover the
accumulator vertices, else recomputed (skin_cache_ranges). Everything else (offsets, the skin's per-list
vertex copies, morph work buffers, the stale converter pointers) is recomputed. See
.agent/character_modding_report.md in mssb-dtk for the runtime side.
"""
import argparse
import json
from pathlib import Path
import struct
import sys

from animations import Reader, VERSION as ACTOR_VERSION

GEO_VERSION = 0x005BBC61
QUANT = {0: "B", 1: "b", 2: "H", 3: "h", 4: "f"}
COLOR_SIZE = {0: 2, 1: 3, 2: 4, 3: 2, 4: 3, 5: 4}  # GX colour formats RGB565 .. RGBA8
CONTROL_SIZE = 0x34                                # type, 3 pad bytes, 12 floats
# The converter sized the layout name offset for 0x44-byte controls, then wrote 0x34-byte ones.
CONTROL_SIZE_ASSUMED = 0x44


def align(value, alignment):
    return (value + alignment - 1) // alignment * alignment


class Writer:
    """A growing file with alignment and later patching of offset words."""

    def __init__(self):
        self.data = bytearray()

    def tell(self):
        return len(self.data)

    def align(self, alignment):
        self.data.extend(bytes(align(len(self.data), alignment) - len(self.data)))
        return len(self.data)

    def write(self, payload):
        start = len(self.data)
        self.data.extend(payload)
        return start

    def pack(self, fmt, *values):
        return self.write(struct.pack(">" + fmt, *values))

    def patch(self, offset, fmt, *values):
        struct.pack_into(">" + fmt, self.data, offset, *values)


def cstring(reader, offset):
    """A NUL-terminated name. Latin-1 keeps every byte: some names are Shift-JIS."""
    reader.check(offset, 1)
    end = reader.data.find(b"\0", offset)
    if end < 0:
        raise ValueError("unterminated name at 0x%X" % offset)
    return reader.data[offset:end].decode("latin-1")


def element_size(quant):
    return struct.calcsize(QUANT[quant >> 4])


def read_values(reader, offset, count, comps, quant):
    """`count` elements of `comps` raw (unscaled) components."""
    fmt = QUANT[quant >> 4]
    flat = struct.unpack_from(">%d%s" % (count * comps, fmt), reader.data, offset) if count else ()
    reader.check(offset, count * comps * element_size(quant))
    return [list(flat[i * comps:(i + 1) * comps]) for i in range(count)]


def pack_values(values, quant):
    fmt = QUANT[quant >> 4]
    flat = [x for v in values for x in v]
    return struct.pack(">%d%s" % (len(flat), fmt), *flat)


# ---------------------------------------------------------------------------------------------
# GX display lists
# ---------------------------------------------------------------------------------------------
def vertex_widths(vcd):
    """Index widths (1 or 2 bytes, 0 absent) of the 16 two-bit attribute fields of a display
    state 2 vertex descriptor (matrix index, POS, NRM, CLR0, CLR1, TEX0..TEX7, ...)."""
    fields = [(vcd >> (2 * k)) & 3 for k in range(16)]
    if 1 in fields:
        raise ValueError("direct vertex attributes unsupported (descriptor 0x%X)" % vcd)
    return [{0: 0, 2: 1, 3: 2}[field] for field in fields]


def decode_display_list(data, offset, size, widths):
    """[{"op", "vertices"}, {"bp"}, {"cp"}, {"nop"}] from a GX FIFO list; trailing zero padding
    (to the 32-byte list size) is dropped."""
    end = offset + size
    commands = []
    cursor = offset
    while cursor < end:
        op = data[cursor]
        if op == 0:
            run = cursor
            while cursor < end and data[cursor] == 0:
                cursor += 1
            commands.append({"nop": cursor - run})
        elif op == 0x61:
            commands.append({"bp": struct.unpack_from(">I", data, cursor + 1)[0]})
            cursor += 5
        elif op == 0x08:
            register, value = struct.unpack_from(">BI", data, cursor + 1)
            commands.append({"cp": [register, value]})
            cursor += 6
        elif op & 0xF8 in (0x80, 0x90, 0x98, 0xA0, 0xA8, 0xB0, 0xB8):
            count, = struct.unpack_from(">H", data, cursor + 1)
            cursor += 3
            vertices = []
            if cursor + count * sum(widths) > end:
                raise ValueError("GX primitive exceeds its display list")
            for _ in range(count):
                vertex = []
                for width in widths:
                    if width == 1:
                        vertex.append(data[cursor])
                    elif width == 2:
                        vertex.append(struct.unpack_from(">H", data, cursor)[0])
                    cursor += width
                vertices.append(vertex)
            commands.append({"op": op, "vertices": vertices})
        else:
            raise ValueError("unsupported GX command 0x%02X" % op)
        if cursor > end:
            raise ValueError("GX command exceeds its display list")
    if commands and "nop" in commands[-1] and align(size - commands[-1]["nop"], 32) == size:
        commands.pop()
    return commands


def encode_display_list(commands, widths):
    out = bytearray()
    used = [w for w in widths if w]
    for command in commands:
        if "nop" in command:
            out += bytes(command["nop"])
        elif "bp" in command:
            out += struct.pack(">BI", 0x61, command["bp"])
        elif "cp" in command:
            out += struct.pack(">BBI", 0x08, *command["cp"])
        else:
            out += struct.pack(">BH", command["op"], len(command["vertices"]))
            for vertex in command["vertices"]:
                if len(vertex) != len(used):
                    raise ValueError("vertex has %d indices, its descriptor %d" %
                                     (len(vertex), len(used)))
                for width, index in zip(used, vertex):
                    if not 0 <= index < 1 << (8 * width):
                        raise ValueError("vertex index %d does not fit the descriptor's %d-byte "
                                         "index (widen the vertex descriptor in state 2)" %
                                         (index, width))
                    out += struct.pack(">B" if width == 1 else ">H", index)
    out += bytes(align(len(out), 32) - len(out))
    return bytes(out)


# ---------------------------------------------------------------------------------------------
# texture archive
# ---------------------------------------------------------------------------------------------
def decode_textures(reader, base):
    """TextureArchiveHeader {u16 count, u16 pad, TextureHeader[count]} with archive-relative
    data and palette offsets; pixel data and palettes are copied as stored."""
    count, pad = reader.unpack("HH", base)
    headers = []
    for i in range(count):
        h = base + 4 + i * 0x20
        data, palette = reader.unpack("II", h)
        headers.append((data, palette, bytes(reader.data[h + 8:h + 0x20])))
    # Blocks in file order. Two textures can share pixels when one's data starts the other's
    # (converter dedup): the longest is stored, the others point into it.
    blocks = {}
    for i, (data, palette, header) in enumerate(headers):
        if data:
            blocks.setdefault(data, []).append((texture_size(header), "data", i))
        if palette:
            blocks.setdefault(palette, []).append((palette_size(header), "palette", i))
    textures = [{"header": header.hex()} for _, _, header in headers]
    order = []
    starts = sorted(blocks) + [None]
    for off, end in zip(starts, starts[1:]):
        size, kind, owner = max(blocks[off], key=lambda b: (b[0], -b[2]))
        if end is not None and end - off < size:
            raise ValueError("texture %d %s overlaps the next block" % (owner, kind))
        reader.check(base + off, size)
        textures[owner][kind] = reader.data[base + off:base + off + size].hex()
        order.append([kind, owner])
        for other_size, other_kind, i in blocks[off]:
            if i != owner or other_kind != kind:
                if other_kind != "data" or kind != "data":
                    raise ValueError("texture %d shares a palette" % i)
                textures[i]["data_shared_with"] = owner
    for i, (data, palette, _) in enumerate(headers):
        if not data:
            raise ValueError("texture %d has no data" % i)
    return {"pad": pad, "textures": textures, "order": order}


def texture_size(header):
    """Byte size of a GX texture from the header bytes after the two offsets."""
    height, width = struct.unpack_from(">HH", header, 0)
    fmt = header[0x0F]
    bits, block = {0: (4, (8, 8)), 1: (8, (8, 4)), 2: (8, (8, 4)), 3: (16, (4, 4)),
                   4: (16, (4, 4)), 5: (16, (4, 4)), 6: (32, (4, 4)), 8: (4, (8, 8)),
                   9: (8, (8, 4)), 10: (16, (4, 4)), 14: (4, (8, 8))}[fmt]
    return align(width, block[0]) * align(height, block[1]) * bits // 8


def palette_size(header):
    colours, = struct.unpack_from(">H", header, 0x10)
    return 2 * colours


def encode_textures(archive):
    out = Writer()
    textures = archive["textures"]
    out.pack("HH", len(textures), archive["pad"])
    table = out.write(bytes(0x20 * len(textures)))
    offsets = {}
    for kind, i in archive["order"]:
        offsets[kind, i] = out.align(32)
        out.write(bytes.fromhex(textures[i][kind]))
    for i, texture in enumerate(textures):
        if "data_shared_with" in texture:
            offsets["data", i] = offsets["data", texture["data_shared_with"]]
        out.patch(table + 0x20 * i, "II", offsets["data", i], offsets.get(("palette", i), 0))
        out.data[table + 0x20 * i + 8:table + 0x20 * (i + 1)] = bytes.fromhex(texture["header"])
    return bytes(out.data)


# ---------------------------------------------------------------------------------------------
# actor layout (skeleton)
# ---------------------------------------------------------------------------------------------
def decode_layout(reader, base):
    version, actor_id, count, tree, root, name, skin, pad, user_size, user = reader.unpack(
        "IHHIIIHHII", base)
    if version != ACTOR_VERSION or user_size or tree != 0xC:
        raise ValueError("unsupported actor layout")
    index = {0x20 + 0x1C * i: i for i in range(count)}

    def bone_index(pointer):
        if pointer and pointer not in index:
            raise ValueError("bone link does not name a bone")
        return index.get(pointer)

    bones = []
    end = 0x20 + 0x1C * count
    for i in range(count):
        control, previous, following, parent, child, geometry, bone_id, inherit, priority, \
            bone_pad = reader.unpack("5IHHBBH", base + 0x20 + 0x1C * i)
        bone = {"bone_id": bone_id, "parent": bone_index(parent),
                "previous": bone_index(previous), "next": bone_index(following),
                "child": bone_index(child), "geometry_id": geometry, "inheritance": inherit,
                "priority": priority, "control": None}
        if bone_pad:
            raise ValueError("nonzero bone padding")
        if control:
            kind, pad3 = reader.unpack("B3s", base + control)
            if pad3 != bytes(3) or kind & 0x10:
                raise ValueError("unsupported bone control")
            bone["control"] = {"type": kind,
                               "values": list(reader.unpack("12f", base + control + 4))}
            end = max(end, control + CONTROL_SIZE)
        bones.append(bone)
    return {"actor_id": actor_id, "root": bone_index(root), "skin_file_id": skin,
            "pad": pad, "name": cstring(reader, base + end), "bones": bones}


def encode_layout(layout):
    bones = layout["bones"]
    out = Writer()
    controls = sum(1 for bone in bones if bone["control"])
    out.pack("IHHIIIHHII", ACTOR_VERSION, layout["actor_id"], len(bones), 0xC,
             0x20 + 0x1C * layout["root"], 0x20 + 0x1C * len(bones) + controls *
             CONTROL_SIZE_ASSUMED, layout["skin_file_id"], layout["pad"], 0, 0)
    link = lambda i: 0 if i is None else 0x20 + 0x1C * i
    cursor = 0x20 + 0x1C * len(bones)
    for bone in bones:
        out.pack("5IHHBBH", cursor if bone["control"] else 0, link(bone["previous"]),
                 link(bone["next"]), link(bone["parent"]), link(bone["child"]),
                 bone["geometry_id"], bone["bone_id"], bone["inheritance"], bone["priority"], 0)
        if bone["control"]:
            cursor += CONTROL_SIZE
    for bone in bones:
        if bone["control"]:
            out.pack("B3x12f", bone["control"]["type"], *bone["control"]["values"])
    out.write(layout["name"].encode("latin-1") + b"\0")
    return bytes(out.data)


# ---------------------------------------------------------------------------------------------
# geometry palette
# ---------------------------------------------------------------------------------------------
def decode_geo(reader, base):
    version, user_size, user, count, table = reader.unpack("5I", base)
    if version != GEO_VERSION or user_size or table != 0x14:
        raise ValueError("unsupported geo palette")
    descriptors = []
    for i in range(count):
        layout_offset, name = reader.unpack("II", base + table + 8 * i)
        descriptor = decode_descriptor(reader, base + layout_offset)
        descriptor["name"] = cstring(reader, base + name)
        descriptors.append(descriptor)
    return {"descriptors": descriptors}


def decode_descriptor(reader, layout):
    """DODisplayLayout (0x34 in this game: the SDK's 0x18 bytes, a word the loader relocates,
    then the bounding box min x, max x, min y, max y, min z, max z) and everything it points
    to. Vertex arrays keep their raw components (value / 2**(quant & 15) for integer formats);
    an interleaved array (comps 6) holds each skinned vertex's position then normal. Display
    lists become commands; a primitive's vertices list the index of each attribute present in
    the list's vertex descriptor (state 2), in GX attribute order."""
    position, color, texture, lighting, display, channels, pad8, pad16, extra = reader.unpack(
        "5IBBHI", layout)
    if extra:
        raise ValueError("descriptor word 0x18 is set")
    result = {"pad8": pad8, "pad16": pad16, "bounds": list(reader.unpack("6f", layout + 0x1C)),
              "positions": None, "colors": None, "texcoords": [], "normals": None,
              "states": []}
    interleaved = None
    if position:
        array, count, quant, comps = reader.unpack("IHBB", layout + position)
        if comps not in (3, 6):
            raise ValueError("unsupported position layout")
        result["positions"] = {"quant": quant, "comps": comps,
                               "values": read_values(reader, layout + array, count, comps, quant)}
        interleaved = array if comps == 6 else None
    if color:
        array, count, quant, comps = reader.unpack("IHBB", layout + color)
        size = COLOR_SIZE[quant >> 4]
        reader.check(layout + array, count * size)
        result["colors"] = {"quant": quant, "comps": comps,
                            "values": [reader.data[layout + array + size * i:
                                                   layout + array + size * (i + 1)].hex()
                                       for i in range(count)]}
    names = set()
    for j in range(channels if texture else 0):
        array, count, quant, comps, name, palette = reader.unpack("IHBBII", layout + texture + 16 * j)
        if palette:
            raise ValueError("stored texture palette pointer")
        result["texcoords"].append({"quant": quant, "comps": comps,
                                    "values": read_values(reader, layout + array, count, comps,
                                                          quant)})
        names.add(name)
    if not texture and channels:
        result["channels_without_texcoords"] = channels
    if lighting:
        array, count, quant, comps, ambient = reader.unpack("IHBBf", layout + lighting)
        normals = {"quant": quant, "comps": comps, "ambient": ambient}
        if comps == 6:  # the normals of the interleaved position/normal array
            if array != interleaved + 6 or count != len(result["positions"]["values"]):
                raise ValueError("interleaved normals do not follow their positions")
        else:
            normals["values"] = read_values(reader, layout + array, count, comps, quant)
        result["normals"] = normals
    palette_name_offset = None
    if display:
        bank, states, count, pad = reader.unpack("IIHH", layout + display)
        if pad:
            raise ValueError("display data padding is set")
        vcd = None
        lists = []
        for j in range(count):
            state_id, pad8, pad16, setting, primitive, size = reader.unpack(
                "BBHIII", layout + states + 16 * j)
            state = {"id": state_id, "pad8": pad8, "pad16": pad16, "setting": setting}
            if state_id == 2:
                vcd = setting
            if primitive:
                if vcd is None:
                    raise ValueError("display list before its vertex descriptor")
                state["commands"] = decode_display_list(reader.data, layout + primitive, size,
                                                        vertex_widths(vcd))
                lists.append((primitive, size, state_id))
            result["states"].append(state)
        if lists and lists[0][0] != bank:
            raise ValueError("primitive bank does not start at the first list")
        end = max((off + size for off, size, _ in lists), default=bank)
        state2 = bank + sum(size for _, size, state_id in lists if state_id == 2)
        palette_name_offset = (end, state2)
    if names:
        if len(names) != 1:
            raise ValueError("texture channels name different palettes")
        name, = names
        # The name always follows the last display list; hi-detail bodies and sub-items point
        # there, lo-detail bodies (and King Boo's, Petey's and Boo's hi bodies) point past the
        # state-2 lists only (a converter miscount; the game never reads the name).
        if palette_name_offset is None:
            raise ValueError("texture palette name without display data")
        rule = {palette_name_offset[0]: "end", palette_name_offset[1]: "state2"}.get(name)
        if rule is None:
            raise ValueError("texture palette name offset 0x%X fits no rule" % name)
        end = palette_name_offset[0]
        result["palette_name"] = cstring(reader, layout + end)
        result["palette_name_rule"] = rule
    return result


def encode_geo(geo):
    out = Writer()
    descriptors = geo["descriptors"]
    out.pack("5I", GEO_VERSION, 0, 0, len(descriptors), 0x14)
    table = out.write(bytes(8 * len(descriptors)))
    for i, descriptor in enumerate(descriptors):
        out.align(4)
        out.patch(table + 8 * i, "I", out.tell())
        encode_descriptor(out, descriptor)
    out.align(4)  # names are packed after the first
    for i, descriptor in enumerate(descriptors):
        out.patch(table + 8 * i + 4, "I", out.write(descriptor["name"].encode("latin-1") + b"\0"))
    return bytes(out.data)


def encode_descriptor(out, descriptor):
    """Inverse of decode_descriptor, in the converter's order: layout, position header and
    array (32-byte aligned and padded when interleaved with normals: the skin's target), colour
    header and array, texture headers and arrays, normal header and array, display header,
    states, then the 32-byte aligned display lists and the palette name."""
    layout = out.pack("5IBBHI", 0, 0, 0, 0, 0, 0, descriptor["pad8"], descriptor["pad16"], 0)
    out.pack("6f", *descriptor["bounds"])
    interleaved = None
    positions = descriptor["positions"]
    if positions:
        header = out.pack("IHBB", 0, len(positions["values"]), positions["quant"],
                          positions["comps"])
        out.patch(layout, "I", header - layout)
        if positions["comps"] == 6:
            out.align(32)
        array = out.write(pack_values(positions["values"], positions["quant"]))
        if positions["comps"] == 6:
            out.align(32)
            interleaved = array
        out.patch(header, "I", array - layout)
        out.align(4)
    colors = descriptor["colors"]
    if colors:
        header = out.pack("IHBB", 0, len(colors["values"]), colors["quant"], colors["comps"])
        out.patch(layout + 4, "I", header - layout)
        out.patch(header, "I", out.write(bytes.fromhex("".join(colors["values"]))) - layout)
        out.align(4)
    texcoords = descriptor["texcoords"]
    headers = None
    channels = len(texcoords) or descriptor.get("channels_without_texcoords", 0)
    out.patch(layout + 0x14, "B", channels)
    if texcoords:
        headers = out.write(bytes(16 * len(texcoords)))
        out.patch(layout + 8, "I", headers - layout)
        for j, channel in enumerate(texcoords):
            out.patch(headers + 16 * j, "IHBB", out.write(pack_values(channel["values"],
                                                                      channel["quant"])) - layout,
                      len(channel["values"]), channel["quant"], channel["comps"])
            out.align(4)
    normals = descriptor["normals"]
    if normals:
        if normals["comps"] == 6:
            header = out.pack("IHBBf", interleaved + 6 - layout, len(positions["values"]),
                              normals["quant"], normals["comps"], normals["ambient"])
        else:
            header = out.pack("IHBBf", 0, len(normals["values"]), normals["quant"],
                              normals["comps"], normals["ambient"])
            out.patch(header, "I", out.write(pack_values(normals["values"],
                                                         normals["quant"])) - layout)
            out.align(4)
        out.patch(layout + 0xC, "I", header - layout)
    states = descriptor["states"]
    if states or descriptor.get("palette_name") is not None:
        display = out.pack("IIHH", 0, 0, len(states), 0)
        out.patch(layout + 0x10, "I", display - layout)
        table = out.write(bytes(16 * len(states)))
        out.patch(display + 4, "I", table - layout)
        vcd = None
        bank = None
        state2 = 0
        for j, state in enumerate(states):
            if state["id"] == 2:
                vcd = state["setting"]
            primitive = size = 0
            if "commands" in state:
                payload = encode_display_list(state["commands"], vertex_widths(vcd))
                primitive = out.align(32) - layout
                out.write(payload)
                size = len(payload)
                if bank is None:
                    bank = primitive
                if state["id"] == 2:
                    state2 += size
            out.patch(table + 16 * j, "BBHIII", state["id"], state["pad8"], state["pad16"],
                      state["setting"], primitive, size)
        if bank is None:
            bank = out.tell() - layout
        out.patch(display, "I", bank)
        name = descriptor.get("palette_name")
        if name is not None:
            end = out.tell() - layout
            pointer = end if descriptor["palette_name_rule"] == "end" else bank + state2
            out.write(name.encode("latin-1") + b"\0")
            for j in range(len(texcoords)):
                out.patch(headers + 16 * j + 8, "I", pointer)


# ---------------------------------------------------------------------------------------------
# skin (SK1 one-bone, SK2 two-bone and accumulator lists)
# ---------------------------------------------------------------------------------------------
def decode_skin(reader, base, target):
    """`target` is the skin descriptor's interleaved position/normal array (12-byte vertices).
    Each list's source copy of its vertices is regenerated from that array on encode."""
    n1, n2, na, shift, pad8, p1, p2, pa, bzero, bzero_size, flush, flush_count = reader.unpack(
        "HHHBBIIIIIII", base)
    skin = {"pos_nrm_shift": shift, "pad8": pad8, "bzero": [bzero, bzero_size],
            "flush": list(reader.unpack("%dH" % flush_count, base + flush)) if flush_count else [],
            "sk1": [], "sk2": [], "acc": []}
    if flush_count == 0 and flush:
        raise ValueError("flush list offset without entries")

    def zero_matrix(offset, size):
        if any(reader.data[offset:offset + size]):
            raise ValueError("stored skin matrix")

    starts = [flush] if flush_count else []
    starts += [reader.unpack("I", base + p1 + 0x40 * i + 0x30)[0] for i in range(n1)]
    starts += [x for i in range(n2) for x in reader.unpack("II", base + p2 + 0x74 * i + 0x60)]
    starts += [x for i in range(na) for x in reader.unpack("II", base + pa + 0x44 * i + 0x30)]
    starts = sorted(set(starts))
    following = dict(zip(starts, starts[1:] + [None]))

    def first_vertex(dst, offset, count, source, item):
        """The list's first vertex; also checks its source block, a 32-byte aligned copy of the
        array from the list's first block. Some blocks are followed by one or two zero blocks
        (stored as "source_extra"; the converter's reason is unknown)."""
        start = dst + offset
        if dst % 32 or offset >= 32 or start % 12:
            raise ValueError("unexpected skin destination")
        span = align(offset + 12 * count, 32)
        if reader.data[base + source:base + source + span] != reader.data[target + dst:
                                                                         target + dst + span]:
            raise ValueError("skin source differs from the bind-pose array")
        end = following[source]
        if end is not None and end - source > span:
            if any(reader.data[base + source + span:base + end]):
                raise ValueError("skin source block has extra data")
            item["source_extra"] = (end - source - span) // 32
        return start // 12

    for i in range(n1):
        record = base + p1 + 0x40 * i
        zero_matrix(record, 0x30)
        source, dst, bone, count, offset, pad8_, pad16 = reader.unpack("IIHHBBH", record + 0x30)
        if pad8_ or pad16:
            raise ValueError("SK1 padding is set")
        item = {"bone": bone, "count": count}
        item["first"] = first_vertex(dst, offset, count, source, item)
        skin["sk1"].append(item)
    for i in range(n2):
        record = base + p2 + 0x74 * i
        zero_matrix(record, 0x60)
        source, weights, dst, bone0, bone1, count, offset, pad8_ = reader.unpack(
            "IIIHHHBB", record + 0x60)
        if pad8_:
            raise ValueError("SK2 padding is set")
        item = {"bones": [bone0, bone1],
                "weights": [list(reader.unpack("BB", base + weights + 2 * j))
                            for j in range(count)]}
        item["first"] = first_vertex(dst, offset, count, source, item)
        skin["sk2"].append(item)
    for i in range(na):
        record = base + pa + 0x44 * i
        zero_matrix(record, 0x30)
        source, indices, dst, weights, bone, count = reader.unpack("IIIIHH", record + 0x30)
        if dst:
            raise ValueError("accumulator destination offset is set")
        vertices = list(reader.unpack("%dH" % count, base + indices))
        for j, vertex in enumerate(vertices):
            if (reader.data[base + source + 12 * j:base + source + 12 * j + 12] !=
                    reader.data[target + 12 * vertex:target + 12 * vertex + 12]):
                raise ValueError("accumulator source differs from the bind-pose array")
        skin["acc"].append({"bone": bone, "vertices": vertices,
                            "weights": list(reader.unpack("%dB" % count, base + weights))})
    return skin


def skin_cache_ranges(skin, target):
    """The bzero range and cache-flush list the runtime needs. Retail skins (pos_nrm_shift
    10/11) are skinned by fn_800BF2A8 on 12-byte vertices (mssb-dtk gap_800BD3A0.c; SKNIt's
    float path is not modeled): SK1/SK2 lists DMA whole 32-byte lines into the target array,
    then SKNBzero32B runs size / 32 dcbz from the (unaligned) base, each clearing the line it
    falls in, so the vertices only accumulator lists write start from zero; the accumulators add
    in, and the flush list dcbf's the lines (target + 12 * index) of accumulator vertices that
    SK1/SK2 also write.

    A stored range is kept when it covers the accumulator-only vertices' bytes, else it is
    recomputed to cover their lines (retail uses [12 * first, align(12 * count, 32)], which in
    six bodies leaves the last vertex's tail line out). Either way it must not clear a line
    holding SK1/SK2 output. A stored flush list is kept (the converter's order, with repeats,
    is not understood) and lines it misses are appended."""
    count = len(target) // 12
    padded = align(12 * count, 32)
    covered = set()
    for item in skin["sk1"]:
        covered.update(range(item["first"], item["first"] + item["count"]))
    for item in skin["sk2"]:
        covered.update(range(item["first"], item["first"] + len(item["weights"])))
    vertices = sorted(set(v for item in skin["acc"] for v in item["vertices"]))
    if any(v >= count for v in vertices):
        raise ValueError("skin accumulator vertex outside the %d-vertex array" % count)
    lines_of = lambda v: range(12 * v // 32, (12 * v + 11) // 32 + 1)
    only = [v for v in vertices if v not in covered]
    first = 12 * only[0] if only else 0
    span = 12 * (only[-1] + 1 - only[0]) if only else 0
    base, size = skin.get("bzero", (0, -1))
    if not (base <= first and first + span <= base + size):
        base, size = first, align(first + span, 32) - first // 32 * 32 if only else 0
    cleared = set((base + 32 * k) // 32 for k in range(align(size, 32) // 32))  # SKNBzero32B rounds the size up
    clash = sorted(v for v in covered if cleared.intersection(lines_of(v)))
    if clash:
        raise ValueError("skin bzero range [0x%X, +0x%X) would clear SK1/SK2 output (vertex %d "
                         "shares a cache line with it); keep accumulator-only vertices apart "
                         "from SK1/SK2 vertices" % (base, size, clash[0]))
    flush = list(skin.get("flush", []))
    have = set(12 * v // 32 for v in flush)
    missing = sorted(set(line for v in vertices if v in covered for line in lines_of(v)) - have)
    flush += [-(-32 * line // 12) for line in missing]  # the first vertex starting in each line
    if any(not 0 <= 12 * v < padded for v in flush):
        raise ValueError("skin flush entry outside the %d-vertex array" % count)
    return [base, size], flush


def encode_skin(skin, target):
    """`target`: the encoded interleaved array of the skin descriptor (bind pose)."""
    out = Writer()
    sk1, sk2, acc = skin["sk1"], skin["sk2"], skin["acc"]
    bzero, flush = skin_cache_ranges(skin, target)
    header = out.pack("HHHBBIIIIIII", len(sk1), len(sk2), len(acc), skin["pos_nrm_shift"],
                      skin["pad8"], 0, 0, 0, bzero[0], bzero[1], 0, len(flush))
    tables = [out.write(bytes(0x40 * len(sk1))), out.write(bytes(0x74 * len(sk2))),
              out.write(bytes(0x44 * len(acc)))]
    out.patch(header + 8, "III", *(offset if count else 0 for offset, count in
                                    zip(tables, (len(sk1), len(sk2), len(acc)))))

    def copy(first, count, extra):
        start = 12 * first
        dst, offset = start - start % 32, start % 32
        span = align(offset + 12 * count, 32)
        block = target[dst:dst + span]
        return dst, offset, out.write(block + bytes(span - len(block) + 32 * extra))

    sources = []
    for item in sk1:
        out.align(32)
        sources.append(copy(item["first"], item["count"], item.get("source_extra", 0)))
    for item in sk2:
        out.align(32)
        sources.append(copy(item["first"], len(item["weights"]), item.get("source_extra", 0)))
    if flush:
        out.patch(header + 0x1C, "I", out.align(32))
        out.pack("%dH" % len(flush), *flush)
    for i, item in enumerate(sk1):
        dst, offset, source = sources[i]
        out.patch(tables[0] + 0x40 * i + 0x30, "IIHHBBH", source, dst, item["bone"],
                  item["count"], offset, 0, 0)
    for i, item in enumerate(sk2):
        dst, offset, source = sources[len(sk1) + i]
        weights = out.align(32)
        out.write(bytes(x for pair in item["weights"] for x in pair))
        out.patch(tables[1] + 0x74 * i + 0x60, "IIIHHHBB", source, weights, dst,
                  item["bones"][0], item["bones"][1], len(item["weights"]), offset, 0)
    for i, item in enumerate(acc):
        source = out.align(32)
        for vertex in item["vertices"]:
            out.write(target[12 * vertex:12 * vertex + 12])
        indices = out.align(32)
        out.pack("%dH" % len(item["vertices"]), *item["vertices"])
        weights = out.align(32)
        out.write(bytes(item["weights"]))
        out.patch(tables[2] + 0x44 * i + 0x30, "IIIIHH", source, indices, 0, weights,
                  item["bone"], len(item["vertices"]))
    out.align(32)
    return bytes(out.data)


# ---------------------------------------------------------------------------------------------
# morph block (face and hand shapes) and sub-item event script
# ---------------------------------------------------------------------------------------------
SHAPE_FORMAT = {1: "b", 2: "h", 4: "f"}  # morph shape element component sizes


def morph_source(model, morph, kind, descriptor):
    """The bytes a morph array's work buffer holds: the array it binds with the first shape of
    every target on it applied. The array is, for kind 0, accumulator list `descriptor`'s
    source vertices; 1, descriptor `descriptor`'s positions; 4..7 its TEX0..3 coordinates.
    (The geo array usually equals that already; Wario's and Waluigi's hands store their
    second shape there instead.)"""
    if kind == 0:
        target = descriptor_arrays(model)["skin_target"]
        data = b"".join(target[12 * v:12 * v + 12]
                        for v in model["skin"]["acc"][descriptor]["vertices"])
    elif kind == 1:
        entry = model["geo"]["descriptors"][descriptor]
        data = pack_values(entry["positions"]["values"], entry["positions"]["quant"])
    elif 4 <= kind <= 7:
        channel = model["geo"]["descriptors"][descriptor]["texcoords"][kind - 4]
        data = pack_values(channel["values"], channel["quant"])
    else:
        raise ValueError("unsupported morph array kind %d" % kind)
    data = bytearray(data)
    for group in morph["groups"]:
        for target in group["targets"]:
            if target["descriptor"] != descriptor or target["kind"] & 0x7F != kind:
                continue
            element = target["comps"] * target["size"]
            shape = pack_shape(target, 0)
            done = 0
            for start, length in target["runs"]:
                data[start * element:(start + length) * element] = \
                    shape[done * element:(done + length) * element]
                done += length
    return bytes(data)


def pack_shape(target, index):
    fmt = SHAPE_FORMAT[target["size"]]
    flat = [x for value in target["shapes"][index] for x in value]
    return struct.pack(">%d%s" % (len(flat), fmt), *flat)


def descriptor_arrays(model):
    skin_id = model["layout"]["skin_file_id"]
    result = {"skin_target": b""}
    descriptors = model["geo"]["descriptors"]
    if skin_id != 0xFFFF and skin_id < len(descriptors) and descriptors[skin_id]["positions"]:
        positions = descriptors[skin_id]["positions"]
        result["skin_target"] = pack_values(positions["values"], positions["quant"])
    return result


def decode_morph(reader, base, model):
    """Morph block {u16 version, u16 groups, u16 arrays, u16 pad, groups, arrays, slot}: each
    group's targets list runs {start, count} of array elements and, per shape, the
    replacement elements; each array names the geometry it binds and has a work buffer."""
    version, groups, arrays, pad, group_table, array_table, slot = reader.unpack(
        "HHHHIII", base)
    morph = {"version": version, "pad": pad, "slot": slot, "arrays": [], "groups": None,
             "group_count": groups}
    if not group_table:
        # Monty's and Petey's hands: a group count with no tables (nothing to bind).
        if arrays or array_table:
            raise ValueError("morph arrays without groups")
        return morph
    morph["groups"] = []
    del morph["group_count"]
    for g in range(groups):
        shapes, targets, stride, first = reader.unpack("HHII", base + group_table + 12 * g)
        if stride != 12 + 4 * shapes:
            raise ValueError("unexpected morph target stride")
        group = {"shapes": shapes, "targets": []}
        for t in range(targets):
            target = base + first + stride * t
            count, descriptor, kind, comps, size, runs = reader.unpack("IBBBBI", target)
            run_list = []
            cursor = base + runs
            while True:
                start, length = reader.unpack("HH", cursor)
                cursor += 4
                if not length:
                    if start:
                        raise ValueError("morph run terminator is not zero")
                    break
                run_list.append([start, length])
            if sum(length for _, length in run_list) != count:
                raise ValueError("morph runs do not add up to the target's count")
            shape_values = []
            for s in range(shapes):
                offset, = reader.unpack("I", target + 12 + 4 * s)
                flat = reader.unpack("%d%s" % (count * comps, SHAPE_FORMAT[size]), base + offset)
                shape_values.append([list(flat[i * comps:(i + 1) * comps])
                                     for i in range(count)])
            group["targets"].append({"descriptor": descriptor, "kind": kind, "comps": comps,
                                     "size": size, "runs": run_list, "shapes": shape_values})
        morph["groups"].append(group)
    for a in range(arrays):
        descriptor, kind, layout, dst, original, work = reader.unpack(
            "HBBIII", base + array_table + 16 * a)
        if dst or original:
            raise ValueError("stored morph array pointers")
        morph["arrays"].append({"descriptor": descriptor, "kind": kind, "format": layout,
                                "work": bool(work)})
        if work:
            source = morph_source(model, morph, kind & 0x7F, descriptor)
            if reader.data[base + work:base + work + len(source)] != source:
                raise ValueError("morph work buffer is not its array with the first shapes")
    return morph


def encode_morph(morph, model):
    """Header, array table, group table, then per group its targets, runs and shapes, then the
    32-byte aligned work buffers."""
    out = Writer()
    arrays = morph["arrays"]
    groups = morph["groups"]
    if groups is None:
        out.pack("HHHHIII", morph["version"], morph["group_count"], 0, morph["pad"], 0, 0,
                 morph["slot"])
        return bytes(out.data)
    header = out.pack("HHHHIII", morph["version"], len(groups), len(arrays), morph["pad"], 0, 0,
                      morph["slot"])
    array_table = out.write(bytes(16 * len(arrays)))
    group_table = out.write(bytes(12 * len(groups)))
    out.patch(header + 8, "II", group_table, array_table)
    for g, group in enumerate(groups):
        targets = group["targets"]
        stride = 12 + 4 * group["shapes"]
        first = out.write(bytes(stride * len(targets)))
        out.patch(group_table + 12 * g, "HHII", group["shapes"], len(targets), stride, first)
        runs = []
        for target in targets:
            runs.append(out.tell())
            for start, length in target["runs"]:
                out.pack("HH", start, length)
            out.pack("HH", 0, 0)
        for t, target in enumerate(targets):
            record = first + stride * t
            out.patch(record, "IBBBBI", sum(length for _, length in target["runs"]),
                      target["descriptor"], target["kind"], target["comps"], target["size"],
                      runs[t])
            for s in range(group["shapes"]):
                out.patch(record + 12 + 4 * s, "I", out.write(pack_shape(target, s)))
    works = []
    for array in arrays:
        work = 0
        if array["work"]:
            work = out.align(32)
            out.write(morph_source(model, morph, array["kind"] & 0x7F, array["descriptor"]))
        works.append(work)
    for a, (array, work) in enumerate(zip(arrays, works)):
        out.patch(array_table + 16 * a, "HBBIII", array["descriptor"], array["kind"],
                  array["format"], 0, 0, work)
    return bytes(out.data)


def decode_script(reader, base):
    """Sub-item event script: entry table, rows of s8 entry ids by action index."""
    count, entries, rows, row_count = reader.unpack("4I", base)
    lengths = list(reader.unpack("%dI" % row_count, base + 16))
    script = {"entries": [], "rows": []}
    for e in range(count):
        offset, = reader.unpack("I", base + entries + 4 * e)
        duration, keys = reader.unpack("HH", base + offset)
        script["entries"].append({"duration": duration,
                                  "keys": [list(reader.unpack("HBB", base + offset + 4 + 4 * k))
                                           for k in range(keys)]})
    for r, length in enumerate(lengths):
        offset, = reader.unpack("I", base + rows + 4 * r)
        script["rows"].append(list(reader.unpack("%db" % length, base + offset)))
    return script


def encode_script(script):
    out = Writer()
    entries, rows = script["entries"], script["rows"]
    out.pack("4I", len(entries), 0, 0, len(rows))
    out.pack("%dI" % len(rows), *(len(row) for row in rows))
    entry_table = out.write(bytes(4 * len(entries)))
    row_table = out.write(bytes(4 * len(rows)))
    out.patch(4, "II", entry_table, row_table)
    for e, entry in enumerate(entries):
        out.patch(entry_table + 4 * e, "I", out.pack("HH", entry["duration"], len(entry["keys"])))
        for key in entry["keys"]:
            out.pack("HBB", *key)
    for r, row in enumerate(rows):
        out.patch(row_table + 4 * r, "I", out.pack("%db" % len(row), *row))
    out.align(4)  # also the end of a sub-item file
    return bytes(out.data)


# ---------------------------------------------------------------------------------------------
# whole files
# ---------------------------------------------------------------------------------------------
def is_body(data):
    """Bodies start with the texture archive offset 0x20; sub-items with the layout's 0x20 and
    then the geo palette."""
    reader = Reader(data)
    first, second = reader.unpack("II", 0)
    return first == 0x20 and reader.unpack("I", second)[0] != GEO_VERSION


def decode(data):
    reader = Reader(data)
    body = is_body(data)
    if body:
        textures, layout, geo, skin, morph = reader.unpack("5I", 0)
        script = 0
        if data[0x14:0x20] != bytes(12) or not (textures == 0x20 and layout and geo):
            raise ValueError("unsupported body root")
    else:
        layout, geo, morph, script = reader.unpack("4I", 0)
        textures = skin = 0
        if data[0x10:0x20] != bytes(16) or layout != 0x20:
            raise ValueError("unsupported sub-item root")
    model = {"kind": "body" if body else "subitem"}
    model["textures"] = decode_textures(reader, textures) if textures else None
    model["layout"] = decode_layout(reader, layout)
    model["geo"] = decode_geo(reader, geo)
    model["skin"] = None
    if skin:
        skin_id = model["layout"]["skin_file_id"]
        descriptor_layout, = reader.unpack("I", geo + 0x14 + 8 * skin_id)
        position, = reader.unpack("I", geo + descriptor_layout)
        array, = reader.unpack("I", geo + descriptor_layout + position)
        model["skin"] = decode_skin(reader, skin, geo + descriptor_layout + array)
    model["morph"] = decode_morph(reader, morph, model) if morph else None
    model["script"] = decode_script(reader, script) if script else None
    return model


def encode(model):
    out = Writer()
    body = model["kind"] == "body"
    sections = []
    if body:
        out.write(bytes(0x20))
        sections.append(encode_textures(model["textures"]))
    else:
        out.write(bytes(0x20))
    sections.append(encode_layout(model["layout"]))
    sections.append(encode_geo(model["geo"]))
    if body:
        sections.append(encode_skin(model["skin"], descriptor_arrays(model)["skin_target"])
                        if model["skin"] else None)
    sections.append(encode_morph(model["morph"], model) if model["morph"] else None)
    if not body:
        sections.append(encode_script(model["script"]) if model["script"] else None)
    root = []
    for section in sections:
        if section is None:
            root.append(0)
            continue
        root.append(out.align(32))
        out.write(section)
    out.align(4)
    out.patch(0, "%dI" % len(root), *root)
    return bytes(out.data)


# ---------------------------------------------------------------------------------------------
# every character model and animation bank on a disc
# ---------------------------------------------------------------------------------------------
def character_files(cat):
    """[(catalog file, kind)] for every distinct character file: kind "model" (body or
    sub-item), "textures" (ARAM texture overlay), "script" (ARAM event script) or "bank"."""
    def unique(ids):
        files = {}
        for name in ids:
            f = cat.find(name)
            files.setdefault(f.id, f)
        return list(files.values())

    disc = ["subfile.%d" % (c * 19 + t) for c in range(54) for t in (0, 1)]
    disc += ["subitem.%d" % i for i in range(54 * 6)]
    result = [(f, "model") for f in unique(disc)]
    for f in unique(["master.%d" % i for i in range(54)]):
        result.append((f, "model" if f.refs[0].index < 33 else "textures"))
    # master 54 + c*7 + k: sub-item models and event scripts (mostly k 0..3 and 4..6); a model
    # starts with its layout offset 0x20
    for f in unique(["master.%d" % i for i in range(54, 432)]):
        result.append((f, "model" if cat.head(f, 4) == b"\0\0\0\x20" else "script"))
    scripts = [f.id for f in cat.files.values()
               if f.refs[0].table["id"] == "master" and f.refs[0].index >= 486]
    result += [(f, "script") for f in unique(scripts)]
    banks = ["subfile.%d" % (c * 19 + t) for c in range(54) for t in range(2, 19)]
    result += [(f, "bank") for f in unique(banks + ["master.%d" % (432 + c) for c in range(54)])]
    return result


def reencode(data, kind):
    """Decode a character file of `kind` (character_files) and encode it again."""
    import animations
    if kind == "model":
        return encode(json.loads(json.dumps(decode(data), allow_nan=False)))  # via JSON too
    if kind == "textures":
        return encode_textures(decode_textures(Reader(data), 0))
    if kind == "script":
        return encode_script(decode_script(Reader(data), 0))
    bank = animations.parse_bank(data, keyframes=True)
    return animations.write_bank(json.loads(json.dumps(bank, allow_nan=False)))


def rebuild_disc(source, out, log=print):
    """Write a copy of `source` (disc folder or ISO) to `out` (folder, or ISO if it ends in
    .iso) with every character model and bank decoded, re-encoded and put back through
    mssb_files' replace logic. Returns {replaced, same_packed, moved}."""
    import shutil
    import tempfile
    import mssb_files as mf
    import disc as dm
    source, out = Path(source), Path(out)
    if out.exists():
        raise ValueError("%s already exists" % out)
    iso = out.suffix.lower() == ".iso"
    root = Path(tempfile.mkdtemp(prefix="mssb_rebuild_", dir=str(out.parent))) / "disc" \
        if iso else out
    stats = {"replaced": 0, "same_packed": 0, "moved": 0}
    try:
        log("copying %s ..." % source)
        if source.is_file():
            dm.cc.extract_iso(source, root, log)
        else:
            shutil.copytree(str(source), str(root))
        work = mf.Work(root)
        orig_fst = bytes(work.disc.fst)
        for f, kind in character_files(work.cat):
            data = work.cat.data(f)
            new = reencode(data, kind)
            if new != data:
                raise ValueError("%s does not re-encode identically" % f.id)
            packed, _, _ = mf.build_packed(f, new)
            stats["same_packed"] += packed == work.cat.raw(f)
            report = mf.apply_replace(work, f.id, new)
            stats["moved"] += not report["placement"].startswith("in place")
            stats["replaced"] += 1
        work.finish()
        if iso:
            log("writing %s ..." % out)
            mf.write_iso(root, out, orig_fst, base_iso=source if source.is_file() else None)
    finally:
        if iso:
            shutil.rmtree(str(root.parent), ignore_errors=True)
    log("%(replaced)d files re-encoded and put back; %(same_packed)d repacked to the retail "
        "bytes, %(moved)d moved" % stats)
    return stats


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    sub = parser.add_subparsers(dest="command", required=True)
    one = sub.add_parser("check", help="decode a model file and check it re-encodes identically")
    one.add_argument("file", type=Path)
    one = sub.add_parser("decode", help="model file -> JSON")
    one.add_argument("file", type=Path)
    one.add_argument("out", type=Path)
    one = sub.add_parser("encode", help="JSON (from decode) -> model file")
    one.add_argument("json", type=Path)
    one.add_argument("out", type=Path)
    one = sub.add_parser("rebuild-disc", help="copy a disc with every character model and bank "
                                              "re-encoded (a round-trip check)")
    one.add_argument("disc", type=Path)
    one.add_argument("out", type=Path, help="new folder, or a .iso")
    args = parser.parse_args()
    try:
        if args.command == "rebuild-disc":
            rebuild_disc(args.disc, args.out)
            return 0
        if args.command == "encode":
            args.out.write_bytes(encode(json.loads(args.json.read_text(encoding="utf-8"))))
            return 0
        data = args.file.read_bytes()
        model = decode(data)
        if args.command == "decode":
            args.out.write_text(json.dumps(model, allow_nan=False) + "\n", encoding="utf-8")
        same = encode(model) == data
        print("%s: %s, %d bones, %d descriptors; re-encodes %s" % (
            args.file, model["kind"], len(model["layout"]["bones"]),
            len(model["geo"]["descriptors"]), "identically" if same else "DIFFERENTLY"))
        return 0 if same else 1
    except (ValueError, OSError, KeyError, struct.error) as error:
        parser.exit(2, "error: %s\n" % error)


if __name__ == "__main__":
    sys.exit(main())
