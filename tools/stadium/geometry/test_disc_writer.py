#!/usr/bin/env python3
"""python3 geometry/test_disc_writer.py                     synthetic tests, no game needed
MSSB_ISO=clean.iso python3 geometry/test_disc_writer.py    also writes one real copy to the temporary folder, then removes it

The real test needs about 1.5 GB there. Set TMPDIR to use another folder."""
from hashlib import sha256
from pathlib import Path
from unittest import mock
import os
import struct
import tempfile
import unittest

import disc_writer as w

dm = w.dm
FLAGS, PACKED = 0x40B, dm.SIZE_COMPRESSED
DATA = 0x800E8A00           # start of the made-up main.dol's only section
GAME_COPIES, CHALLENGE_COPIES = (0x7EC,), (0x100, 0x518, 0xA74)


def digest(data):
    return sha256(data).hexdigest()


def payload(size, seed):
    """Made-up bytes that pack to well under their own size."""
    out = bytearray()
    while len(out) < size:
        seed = (seed * 1103515245 + 12345) & 0x7FFFFFFF
        out += bytes([seed >> 16 & 15]) * (1 + (seed >> 24 & 3))
    return bytes(out[:size])


def spaced(data, spare):
    """Packed bytes with room after them, like a file whose first packer was less thorough."""
    return dm.pack(data, FLAGS) + bytes(spare)


def pad(data, size=0x800):
    return data + bytes(-len(data) % size)


class Made:
    """A tiny disc with the tables and files that the writer uses."""

    def __init__(self):
        self.stadium = struct.pack(">16I", 0x40, *[0] * 15) + payload(6000, 1)
        self.props = payload(3000, 2)
        zzzz = bytes(0x800)
        packed = spaced(self.stadium, 256)
        self.desc = (FLAGS, PACKED | len(self.stadium), len(zzzz), len(packed))
        zzzz = pad(zzzz + packed)
        packed = spaced(self.props, 128)
        self.prop_desc = (FLAGS, PACKED | len(self.props), len(zzzz), len(packed))
        zzzz = pad(zzzz + packed) + payload(0x900, 3)

        dol = bytearray(0x100 + 0x7800)
        struct.pack_into(">I", dol, 0x1C, 0x100)
        struct.pack_into(">I", dol, 0x64, DATA)
        struct.pack_into(">I", dol, 0xAC, 0x7800)
        struct.pack_into(">4I", dol, 0x100 + w.g.STADIUM_FILES - DATA, *self.desc)
        aaaa = bytes(0x800)
        for name, address in dm.REL_DESC_ADDRS:
            rel = bytearray(bytes(0x40) + payload(0xC00, 4 + len(name)))
            for at in {"game": GAME_COPIES, "challenge": CHALLENGE_COPIES}.get(name, ()):
                struct.pack_into(">4I", rel, at, *self.desc)
            packed = spaced(bytes(rel), 64)
            struct.pack_into(">4I", dol, 0x100 + address - DATA, FLAGS, PACKED | len(rel), len(aaaa), len(packed))
            aaaa = pad(aaaa + packed)

        dol_at, fst_at = 0x800, 0x8800
        aaaa_at = 0x9000
        zzzz_at = aaaa_at + len(aaaa) + 0x800
        fst = struct.pack(">9I", 0x01000000, 0, 3, 0, aaaa_at, len(aaaa), 9, zzzz_at, len(zzzz)) + b"aaaa.dat\0ZZZZ.dat\0"
        iso = bytearray(payload(zzzz_at + len(zzzz) + 0x500, 5))
        iso[:0x440] = bytes(0x440)
        iso[:6] = b"GYQE01"
        struct.pack_into(">I", iso, 0x1C, 0xC2339F3D)
        struct.pack_into(">3I", iso, 0x420, dol_at, fst_at, len(fst))
        for at, data in ((dol_at, dol), (fst_at, fst), (aaaa_at, aaaa), (zzzz_at, zzzz)):
            iso[at:at + len(data)] = data
        self.iso = bytes(iso)


class Packing(unittest.TestCase):
    def test_every_reachable_size(self):
        data = payload(2500, 9)
        smallest = w.pack_exact(data, len(dm.pack(data, FLAGS)), FLAGS)[1]
        for target in range(smallest, smallest + 400, 4):
            packed, least = w.pack_exact(data, target, FLAGS)
            self.assertEqual((len(packed), least), (target, smallest))
            self.assertEqual(dm.cc.lzss_decompress(packed, len(data)), (data, target))

    def test_only_long_repeats(self):
        # Whole repeats of 17 bytes are too coarse here, so single bytes must finish the job.
        data = bytes(1000)
        smallest = w.pack_exact(data, len(dm.pack(data, FLAGS)), FLAGS)[1]
        for target in range(smallest, 1000, 4):
            packed, _ = w.pack_exact(data, target, FLAGS)
            self.assertEqual(dm.cc.lzss_decompress(packed, len(data)), (data, target))

    def test_reader_and_writer_match_the_project_packer(self):
        data = payload(3000, 11)
        stream = dm.pack(data, FLAGS)
        used = dm.cc.lzss_decompress(stream, len(data))[1]
        self.assertEqual(w._encode(w._tokens(stream, len(data), 11, 4), 11, 4), stream[:used])

    def test_impossible_sizes(self):
        data = payload(2500, 9)
        smallest = w.pack_exact(data, len(dm.pack(data, FLAGS)), FLAGS)[1]
        for target in (0, -4, smallest + 1, smallest - 4, 4000):
            with self.subTest(target=target), self.assertRaises(w.DiscError):
                w.pack_exact(data, target, FLAGS)


class Writing(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.made = Made()

    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.folder = Path(folder.name)
        self.source, self.new = self.folder / "clean.iso", self.folder / "new.iso"
        self.source.write_bytes(self.made.iso)
        for name, value in (("SOURCE", digest(self.made.iso)), ("STOCK_STADIUM", digest(self.made.stadium)),
                            ("STOCK_PROPS", digest(self.made.props)), ("PROPS", self.made.prop_desc), ("SPARE", 0)):
            patch = mock.patch.object(w, name, value)
            patch.start()
            self.addCleanup(patch.stop)

    def edited(self, grow=0):
        data = self.made.stadium
        return data[:0x200] + bytes(64) + data[0x240:] + bytes(grow)

    def edited_props(self):
        data = self.made.props
        return data[:0x400] + bytes(64) + data[0x440:]

    def names(self):
        return sorted(p.name for p in self.folder.iterdir())

    def check_copy(self, result, stadium, props):
        """Look at the finished file without using the writer's own checks."""
        new = self.new.read_bytes()
        self.assertEqual(self.names(), ["clean.iso", "new.iso"])
        self.assertEqual(self.source.read_bytes(), self.made.iso)
        self.assertEqual((result["isoSha256"], result["stadiumSha256"]), (digest(new), digest(stadium)))
        blank = bytearray(self.made.iso), bytearray(new)
        for change in result["changes"]:
            for data in blank:
                data[change["offset"]:change["offset"] + change["size"]] = bytes(change["size"])
        self.assertEqual(blank[0], blank[1])

        flags, size, offset, space = self.made.desc
        desc = (flags, PACKED | len(stadium), offset, space)
        disc = dm.Disc(self.new)
        self.addCleanup(disc.close)
        self.assertEqual(disc.dol.desc_at(disc.dol.ram_off(w.g.STADIUM_FILES)), desc)
        for name, places in (("game", GAME_COPIES), ("challenge", CHALLENGE_COPIES)):
            for at in places:
                self.assertEqual(disc.rels[name].desc_at(at), desc)
        self.assertEqual(dm.unpack(desc, disc.read_zzzz(offset, space)), stadium)
        prop_desc = self.made.prop_desc
        self.assertEqual(dm.unpack(prop_desc, disc.read_zzzz(prop_desc[2], prop_desc[3])), props)

    def test_larger_stadium_and_props(self):
        stadium, props = self.edited(96), self.edited_props()
        result = w.write_copy(self.source, self.new, stadium, props)
        self.check_copy(result, stadium, props)
        self.assertEqual(result["propsSha256"], digest(props))
        self.assertEqual([c["name"] for c in result["changes"]], [
            "main.dol stadium size", "game module stadium size", "challenge module stadium size",
            "Mario Stadium", "Mario Stadium props"])
        self.assertLess(result["packedBytes"], self.made.desc[3])

    def test_smaller_stadium(self):
        stadium = self.edited()[:-32]
        self.check_copy(w.write_copy(self.source, self.new, stadium), stadium, self.made.props)

    def test_same_size_changes_only_the_stadium(self):
        stadium = self.edited()
        result = w.write_copy(self.source, self.new, stadium)
        self.check_copy(result, stadium, self.made.props)
        self.assertEqual([c["name"] for c in result["changes"]], ["Mario Stadium"])
        self.assertIsNone(result["propsSha256"])

    def test_stock_files_keep_their_bytes(self):
        result = w.write_copy(self.source, self.new, self.made.stadium, self.made.props)
        self.assertEqual(result["changes"], [])
        self.assertEqual(self.new.read_bytes(), self.made.iso)

    def refuse(self, *args, error=w.DiscError, left=("clean.iso",)):
        with self.assertRaises(error):
            w.write_copy(*args)
        self.assertEqual(self.names(), sorted(left))
        self.assertEqual(self.source.read_bytes(), self.made.iso)

    def test_wrong_types(self):
        good = self.edited()
        for args in ((str(self.source), self.new, good), (self.source, str(self.new), good),
                     (self.source, self.new, bytearray(good)), (self.source, self.new, good, "props")):
            self.refuse(*args, error=TypeError)

    def test_bad_stadium(self):
        good = self.edited()
        for data in (b"", good[:0x40], bytes(len(good)), struct.pack(">I", 0x60) + good[4:],
                     good[:4] + struct.pack(">I", 0x41) + good[8:], good[:4] + struct.pack(">I", 1 << 20) + good[8:],
                     good + bytes(w.MAX_STADIUM)):
            with self.subTest(size=len(data)):
                self.refuse(self.source, self.new, data)

    def test_stadium_that_does_not_fit(self):
        noise = b"".join(sha256(bytes([i & 255, i >> 8])).digest() for i in range(300))
        self.refuse(self.source, self.new, self.made.stadium[:0x40] + noise)

    def test_bad_props(self):
        props = self.made.props
        for data in (b"", props[:-1], props + b"\0", bytes([props[0] ^ 1]) + props[1:]):
            with self.subTest(size=len(data)):
                self.refuse(self.source, self.new, self.edited(), data)

    def test_bad_paths(self):
        for source, new in ((self.folder / "missing.iso", self.new), (self.folder, self.new),
                            (self.source, self.source), (self.source, self.folder / "new.bin"),
                            (self.source, self.folder / "missing" / "new.iso")):
            with self.subTest(source=source.name, new=new.name):
                self.refuse(source, new, self.edited())

    def test_existing_destination_is_kept(self):
        self.new.write_bytes(b"mine")
        self.refuse(self.source, self.new, self.edited(), left=("clean.iso", "new.iso"))
        self.assertEqual(self.new.read_bytes(), b"mine")

    def test_dangling_link_is_kept(self):
        try:
            self.new.symlink_to(self.folder / "nowhere")
        except (OSError, NotImplementedError):
            self.skipTest("no symbolic links here")
        self.refuse(self.source, self.new, self.edited(), left=("clean.iso", "new.iso"))
        self.assertTrue(self.new.is_symlink())

    def test_destination_that_appears_late_is_kept(self):
        check = w._read_back

        def late(*args):
            check(*args)
            self.new.write_bytes(b"mine")
        with mock.patch.object(w, "_read_back", late):
            self.refuse(self.source, self.new, self.edited(), left=("clean.iso", "new.iso"))
        self.assertEqual(self.new.read_bytes(), b"mine")

    def test_changed_source_disc(self):
        with mock.patch.object(w, "SOURCE", digest(b"another disc")):
            self.refuse(self.source, self.new, self.edited())

    def test_unexpected_descriptor_count(self):
        with mock.patch.dict(w.COPIES, challenge=2):
            self.refuse(self.source, self.new, self.edited(32))

    def test_stray_write_is_caught(self):
        write = w._apply

        def stray(work, changes):
            write(work, changes)
            with open(work, "r+b") as stream:
                stream.seek(-1, os.SEEK_END)
                stream.write(b"\xff")
        with mock.patch.object(w, "_apply", stray):
            self.refuse(self.source, self.new, self.edited())

    def test_full_drive(self):
        with mock.patch.object(w, "SPARE", 1 << 80):
            self.refuse(self.source, self.new, self.edited())

    @unittest.skipIf(os.name == "nt", "Windows renames instead")
    def test_drive_without_hard_links(self):
        with mock.patch.object(w.os, "link", side_effect=PermissionError("no links")):
            self.refuse(self.source, self.new, self.edited())


@unittest.skipUnless(os.environ.get("MSSB_ISO"), "set MSSB_ISO to a clean USA disc")
class RealDisc(unittest.TestCase):
    def test_larger_stadium_and_props(self):
        source = Path(os.environ["MSSB_ISO"])
        disc = dm.Disc(source)
        try:
            desc = disc.dol.desc_at(disc.dol.ram_off(w.g.STADIUM_FILES))
            stock = bytes(dm.unpack(desc, disc.read_zzzz(desc[2], desc[3])))
            props = bytearray(dm.unpack(w.PROPS, disc.read_zzzz(w.PROPS[2], w.PROPS[3])))
        finally:
            disc.close()
        props[-1] ^= 1      # only tests the writer; this copy is never played
        stadium, props = stock + bytes(32), bytes(props)
        with tempfile.TemporaryDirectory() as folder:
            new = Path(folder) / "new.iso"
            result = w.write_copy(source, new, stadium, props)
            self.assertEqual(new.stat().st_size, source.stat().st_size)
            self.assertEqual(w._hash(new), result["isoSha256"])
            self.assertEqual(len(result["changes"]), 5)
            self.assertLessEqual(result["packedBytes"], desc[3])
        self.assertEqual(w._hash(source), w.SOURCE)


if __name__ == "__main__":
    unittest.main()
