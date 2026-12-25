"""Write a changed stadium into a new private copy of a clean disc. For offline experiments only.

    from disc_writer import write_copy
    result = write_copy(Path("clean.iso"), Path("new.iso"), stadium, props)

`stadium` is the unpacked normal Mario Stadium file, and `props` is its unpacked prop file or None. For another park, pass
`park`, an entry of walls.parks(), and leave `props` out. Rio's night option loads a second file for Mario Stadium. Pass it in
`more` as (park, bytes). The caller checks the geometry. This module checks the disc:

- The source must be the exact USA revision 0 disc. It is only read, and an existing file is never replaced.
- Files are packed again to exactly the space they have now, so nothing on the disc moves.
- If the stadium changes size, every copy of its descriptor changes: main.dol, the game module and the challenge module.
  Some parks use one file for their minigames or practice too, so their descriptor appears two or three times as often.
- Before the new disc gets its name, every other byte is compared with the source and the new files are unpacked again.

The codec comes from tools/modding/clone_character.py. It uses the compiled library beside that file or in a PyInstaller
bundle, and otherwise slower Python code that packs the same way.
"""
from collections import namedtuple
from hashlib import sha256
from pathlib import Path
import os
import shutil
import struct
import tempfile

import geometry as g   # also puts tools/datamap on the import path
import disc as dm

SOURCE = "e3cd4dc92dd85f72b3dd10a95f2e075f612c197862b94c86466c64970f4efae9"          # the whole clean disc
STOCK_STADIUM = "c140947a409c45324fb0c8297822092b68c8f1a07566b18425010cbb905b7d19"   # unpacked
STOCK_PROPS = "954ed56007b66a999eed48911c474d29bf0ebf52c1ee662411d81324a13e4819"     # unpacked
PROPS = (0x40B, 0x40022EF0, 0x07684800, 0x16B18)
PROP_TABLE = 19 * 4             # offsets at the start of the prop file, which must not change
MAX_STADIUM = 1491256           # the largest stock stadium, unpacked
COPIES = {"dol": 1, "menus": 0, "game": 1, "challenge": 3}   # descriptors of the normal Mario Stadium
CHUNK = 4 << 20
SPARE = 32 << 20                # free space to leave on the drive

Change = namedtuple("Change", "name offset old new")


class DiscError(ValueError):
    """A disc, file or destination this writer refuses."""


# ---- Packing to an exact size ------------------------------------------------------------------------
def _tokens(stream, size, look, repeat):
    """The packed stream as (0, byte) for a plain byte and (distance, length) for a repeat."""
    words = struct.iter_unpack(">I", stream)
    held = count = done = 0

    def read(bits):
        nonlocal held, count
        if count >= bits:
            value = held & ((1 << bits) - 1)
            held >>= bits
            count -= bits
            return value
        # A value that crosses words has its high bits in the old word and its low bits in the new one.
        need = bits - count
        word, = next(words)
        value = held << need | word & ((1 << need) - 1)
        held, count = word >> need, 32 - need
        return value

    out = []
    while done < size:
        if read(1):
            out.append((0, read(8)))
            done += 1
        else:
            distance = read(look) + 1
            length = read(repeat) + 2
            out.append((distance, length))
            done += length
    return out


def _encode(tokens, look, repeat):
    writer = dm.cc._BitWriter()     # the project's bit order
    for distance, value in tokens:
        if distance:
            writer.write(0, 1)
            writer.write(distance - 1, look)
            writer.write(value - 2, repeat)
        else:
            writer.write(1, 1)
            writer.write(value, 8)
    return writer.finish()


def pack_exact(data, target, flags):
    """Pack `data` to exactly `target` bytes by storing some repeats as plain bytes.

    Returns (packed bytes, smallest size this packer reaches)."""
    if target <= 0 or target % 4:
        raise DiscError("The space for a packed file must be a multiple of 4 bytes.")
    look, repeat = dm.lzss_params(flags)
    pair = 1 + look + repeat
    tokens = _tokens(dm.pack(data, flags), len(data), look, repeat)
    bits = sum(pair if distance else 9 for distance, _ in tokens)
    smallest = (bits + 31) // 32 * 4
    if smallest > target:
        raise DiscError("The packed file needs %d bytes, but only %d are available." % (smallest, target))
    # The stream fills the space when its last bit falls in the last 32-bit word.
    low, high = 8 * target - 32, 8 * target

    # Whole repeats first.
    spread, at = [], 0
    for distance, value in tokens:
        length = value if distance else 1
        more = 9 * length - pair
        if distance and bits <= low and more > 0 and bits + more <= high:
            spread += [(0, byte) for byte in data[at:at + length]]
            bits += more
        else:
            spread.append((distance, value))
        at += length

    # Then single bytes from the front of longer repeats. Each adds 9 bits, so it cannot jump over the last word.
    if bits <= low:
        tokens, spread, at = spread, [], 0
        for distance, value in tokens:
            while distance and value > 2 and bits <= low:
                spread.append((0, data[at]))
                at += 1
                value -= 1
                bits += 9
            spread.append((distance, value))
            at += value if distance else 1
    if bits <= low:
        raise DiscError("The packed file cannot be made large enough to fill its space.")

    packed = _encode(spread, look, repeat)
    if len(packed) != target:
        raise DiscError("The packed file is %d bytes instead of %d." % (len(packed), target))
    back, used = dm.cc.lzss_decompress(packed, len(data), lb_bits=look, rp_bits=repeat)
    if back != data or used != target:
        raise DiscError("The packed file does not unpack to the same bytes.")
    return packed, smallest


# ---- Checking the input ------------------------------------------------------------------------------
def _check_input(source, destination, stadium, props, more=()):
    for name, value in (("source", source), ("destination", destination)):
        if not isinstance(value, Path):
            raise TypeError("%s must be a pathlib.Path" % name)
    if not isinstance(stadium, bytes):
        raise TypeError("stadium must be bytes")
    if props is not None and not isinstance(props, bytes):
        raise TypeError("props must be bytes or None")

    for data in (stadium, *(data for _, data in more)):
        if not 0x40 < len(data) <= MAX_STADIUM:
            raise DiscError("The stadium file is %d bytes. The limit is %d." % (len(data), MAX_STADIUM))
        header = struct.unpack_from(">16I", data)
        used = [offset for offset in header if offset]
        if header[0] != 0x40 or used != sorted(used) or any(o % 32 for o in used) or used[-1] >= len(data):
            raise DiscError("This is not an unpacked stadium file.")
    if props is not None and len(props) != PROPS[1] & dm.SIZE_MASK:
        raise DiscError("The prop file must stay %d bytes." % (PROPS[1] & dm.SIZE_MASK))

    if not source.is_file():
        raise DiscError("The source disc was not found.")
    if destination.suffix.lower() != ".iso":
        raise DiscError("The new disc's name must end in .iso.")
    if destination.drive.startswith("\\\\"):
        raise DiscError("Choose a folder on this computer for the new disc.")
    if os.path.lexists(destination):
        raise DiscError("The destination already exists. Choose a new name.")
    if not destination.parent.is_dir():
        raise DiscError("The destination folder does not exist.")


def _hash(path):
    digest = sha256()
    with open(path, "rb") as stream:
        for block in iter(lambda: stream.read(CHUNK), b""):
            digest.update(block)
    return digest.hexdigest()


# ---- Planning ----------------------------------------------------------------------------------------
def _open(path):
    try:
        return dm.Disc(path)
    except SystemExit as error:     # the disc reader is also a command-line tool
        raise DiscError(str(error)) from None


def _images(disc):
    return {name: bytes(disc.image(name).data) for name in COPIES}


def _find(data, wanted):
    found, at = [], data.find(wanted)
    while at >= 0:
        found.append(at)
        at = data.find(wanted, at + 1)
    return found


def _entries(disc, slot, before):
    """The main.dol places of this park's three table entries that hold the same descriptor."""
    first = disc.dol.ram_off(g.STADIUM_FILES + 16 * (slot // 3 * 3))
    return [first + 16 * i for i in range(3) if struct.pack(">4I", *disc.dol.desc_at(first + 16 * i)) == before]


def _plan(disc, stadium, props, park=None, more=()):
    """Returns (changes, expected module images, smallest packed size of each stadium file). Changes nothing."""
    base = {path: entry["offset"] for entry, path in disc.fst_files()}
    images = _images(disc)
    clean = dict(images)
    changes, smallest, grown = [], [], []

    first = (park.slot, park.name, park.sha256) if park else (0, "Mario Stadium", STOCK_STADIUM)
    for (slot, title, expected), data in ((first, stadium), *(((p.slot, p.name, p.sha256), d) for p, d in more)):
        place = disc.dol.ram_off(g.STADIUM_FILES + 16 * slot)
        desc = disc.dol.desc_at(place)
        packed = disc.read_zzzz(desc[2], desc[3])
        stock = bytes(dm.unpack(desc, packed))
        if sha256(stock).hexdigest() != expected:
            raise DiscError("The disc does not have the stock %s." % title)
        before = struct.pack(">4I", *desc)
        found = {name: _find(image, before) for name, image in clean.items()}
        entries = _entries(disc, slot, before) if park or more else [place]
        if place not in entries or found["dol"] != entries or {name: len(places) for name, places in found.items()} != {
                name: count * len(entries) for name, count in COPIES.items()}:
            raise DiscError("The stadium's descriptors are not where they should be.")
        if desc[3] >= g.PRELOAD:
            raise DiscError("The packed stadium does not fit the game's loading buffer.")

        least = desc[3]
        if data != stock:
            new, least = pack_exact(data, desc[3], desc[0])
            changes.append(Change(title, base["ZZZZ.dat"] + desc[2], packed, new))
        smallest.append(least)
        if len(data) != len(stock):
            size = struct.pack(">I", desc[1] & ~dm.SIZE_MASK | len(data))
            grown.append((found, before[4:8], size))

    # Every size is changed first, so a module that holds several of them is packed once.
    start, = struct.unpack_from(">I", disc.boot, 0x420)
    for found, old, size in grown:
        for name, places in found.items():
            image = bytearray(images[name])
            for at in places:
                image[at + 4:at + 8] = size
            images[name] = bytes(image)
        changes += [Change("main.dol stadium size", start + at + 4, old, size) for at in found["dol"]]
    for name, image in images.items():
        if name != "dol" and image != clean[name]:
            rel = disc.rel_desc[name]
            new, _ = pack_exact(image, rel[3], rel[0])
            changes.append(Change("%s module stadium size" % name, base["aaaa.dat"] + rel[2],
                                  bytes(disc.aaaa[rel[2]:rel[2] + rel[3]]), new))

    if props is not None:
        packed = disc.read_zzzz(PROPS[2], PROPS[3])
        stock = bytes(dm.unpack(PROPS, packed))
        if sha256(stock).hexdigest() != STOCK_PROPS:
            raise DiscError("The disc does not have the stock Mario Stadium props.")
        if props[:PROP_TABLE] != stock[:PROP_TABLE]:
            raise DiscError("The prop file's table of offsets must not change.")
        if props != stock:
            new, _ = pack_exact(props, PROPS[3], PROPS[0])
            changes.append(Change("Mario Stadium props", base["ZZZZ.dat"] + PROPS[2], packed, new))

    changes.sort(key=lambda change: change.offset)
    end = 0
    for change in changes:
        if change.offset < end or len(change.old) != len(change.new):
            raise DiscError("The planned changes overlap or change size.")
        end = change.offset + len(change.new)
    return changes, images, smallest


# ---- Writing and checking the copy ---------------------------------------------------------------------
def _copy(source, work):
    digest = sha256()
    with open(source, "rb") as old, open(work, "r+b") as new:
        for block in iter(lambda: old.read(CHUNK), b""):
            digest.update(block)
            new.write(block)
    if digest.hexdigest() != SOURCE:
        raise DiscError("The source disc changed while it was being copied.")


def _apply(work, changes):
    with open(work, "r+b") as stream:
        for change in changes:
            stream.seek(change.offset)
            if stream.read(len(change.old)) != change.old:
                raise DiscError("%s is not where it should be." % change.name)
            stream.seek(change.offset)
            stream.write(change.new)
        stream.flush()
        os.fsync(stream.fileno())


def _compare(source, work, changes):
    """Check every byte of the copy against the source and the plan. Returns the copy's SHA256."""
    clean, made = sha256(), sha256()
    with open(source, "rb") as old, open(work, "rb") as new:
        def same(count=None):
            """The next `count` bytes match, or everything up to the end."""
            while count is None or count > 0:
                size = CHUNK if count is None else min(CHUNK, count)
                a, b = old.read(size), new.read(size)
                if a != b:
                    raise DiscError("The copy differs from the source outside the planned changes.")
                if not a:
                    if count is None:
                        return
                    raise DiscError("The disc ends too early.")
                clean.update(a)
                made.update(b)
                if count is not None:
                    count -= len(a)

        at = 0
        for change in changes:
            same(change.offset - at)
            a, b = old.read(len(change.old)), new.read(len(change.new))
            if a != change.old or b != change.new:
                raise DiscError("%s was not written correctly." % change.name)
            clean.update(a)
            made.update(b)
            at = change.offset + len(change.new)
        same()
    if clean.hexdigest() != SOURCE:
        raise DiscError("The source disc changed while the copy was being made.")
    return made.hexdigest()


def _read_back(work, stadiums, props, images):
    """Open the copy as a disc and unpack everything that could have changed."""
    disc = _open(work)
    try:
        if _images(disc) != images:
            raise DiscError("The copy's modules do not read back correctly.")
        for slot, stadium in stadiums:
            desc = disc.dol.desc_at(disc.dol.ram_off(g.STADIUM_FILES + 16 * slot))
            if bytes(dm.unpack(desc, disc.read_zzzz(desc[2], desc[3]))) != stadium:
                raise DiscError("The copy's stadium does not read back correctly.")
        if props is not None and bytes(dm.unpack(PROPS, disc.read_zzzz(PROPS[2], PROPS[3]))) != props:
            raise DiscError("The copy's props do not read back correctly.")
    finally:
        disc.close()


def _publish(work, destination):
    """Give the finished file its name in one step. Fails if the name is taken."""
    try:
        if os.name == "nt":
            os.rename(work, destination)    # never replaces a file on Windows
        else:
            os.link(work, destination)      # os.rename would replace one here
    except FileExistsError:
        raise DiscError("The destination already exists. Choose a new name.") from None


def _check_links(work):
    """Find out before the long copy whether this drive can publish safely."""
    if os.name == "nt":
        return
    probe = work.with_name("probe")
    try:
        os.link(work, probe)
    except OSError:
        raise DiscError("This drive has no hard links, which are needed to save without replacing a file. "
                        "Choose a folder on another drive.") from None
    probe.unlink()


def write_copy(source, destination, stadium, props=None, park=None, more=()):
    """Create `destination`, a copy of the clean disc `source` with a new stadium and optional props.

    Raises DiscError for anything it refuses, and then leaves no new disc behind. Returns a dictionary:
      isoSha256, stadiumSha256, propsSha256   SHA256 of the new disc and the unpacked files, None without props
      changes       [{"name", "offset", "size"}] in disc order. A file identical to stock keeps its original bytes.
      packedBytes   smallest packed size of the stadium, before it is spread out to fill its space on the disc.
                    For the stock stadium, which is not packed again, its size on the disc.
      nightSha256, nightPackedBytes   the same for the file in `more`, only when there is one
    """
    more = list(more)
    _check_input(source, destination, stadium, props, more)
    if park and props is not None:
        raise DiscError("Only Mario Stadium's own builder may change the prop file.")
    if _hash(source) != SOURCE:
        raise DiscError("Use a clean, unmodified USA revision 0 disc in .iso format.")
    if shutil.disk_usage(destination.parent).free < source.stat().st_size + SPARE:
        raise DiscError("There is not enough free space for a copy of the disc.")

    # A private folder beside the destination, so the last step stays on one drive.
    with tempfile.TemporaryDirectory(prefix=".park-disc-", dir=str(destination.parent)) as folder:
        work = Path(folder) / "work.iso"
        os.close(os.open(work, os.O_CREAT | os.O_EXCL | os.O_RDWR, 0o600))
        _check_links(work)
        disc = _open(source)
        try:
            changes, images, smallest = _plan(disc, stadium, props, park, more)
        finally:
            disc.close()
        _copy(source, work)
        _apply(work, changes)
        iso = _compare(source, work, changes)
        _read_back(work, [(park.slot if park else 0, stadium), *((p.slot, data) for p, data in more)], props, images)
        _publish(work, destination)

    return {"isoSha256": iso,
            "stadiumSha256": sha256(stadium).hexdigest(),
            "propsSha256": None if props is None else sha256(props).hexdigest(),
            "changes": [{"name": c.name, "offset": c.offset, "size": len(c.new)} for c in changes],
            "packedBytes": smallest[0],
            **({"nightSha256": sha256(more[0][1]).hexdigest(), "nightPackedBytes": smallest[1]} if more else {})}
