"""import_model tests. The synthetic ones need no game files; the disc ones read your own copy:

    set MSSB_DISC=C:\\path\\to\\extracted_disc    (or .iso; default orig/GYQE01 in the repo)
"""
import base64
import collections
import json
import os
from pathlib import Path
import struct
import subprocess
import sys
import tempfile
import unittest

import export_gltf as eg
import gpc
import import_anim as ia
import import_model as im
import mssb_files

HERE = Path(__file__).resolve().parent
REAL = os.environ.get("MSSB_DISC") or str(HERE.parents[1] / "orig" / "GYQE01")
HAVE_REAL = Path(REAL).exists()


class SkinRuleTests(unittest.TestCase):
    def test_weights_sum_to_256(self):
        for infl in ([(1, 0.5), (2, 0.5)], [(1, 0.2), (2, 0.3), (3, 0.5)],
                     [(1, 0.999), (2, 0.001)], [(4, 1.0)]):
            pairs = im.weight_bytes(infl)
            self.assertEqual(sum(w for _, w in pairs), 256, infl)
        self.assertEqual(im.weight_bytes([(1, 0.999), (2, 0.001)]), [(1, 256)])

    def test_retail_weight_totals_survive(self):
        # export_gltf writes byte / total; retail totals of 255 and 257 come back as they were
        self.assertEqual(im.weight_bytes([(1, 128 / 257), (2, 129 / 257)]), [(1, 128), (2, 129)])
        self.assertEqual(im.weight_bytes([(1, 1 / 3), (2, 1 / 3), (3, 1 / 3)]),
                         [(1, 85), (2, 85), (3, 85)])
        self.assertEqual(im.weight_bytes([(1, 0.3), (2, 0.7)]), [(1, 77), (2, 179)])

    def test_split_even(self):
        self.assertEqual([len(c) for c in im.split_even(list(range(681)), 680, 3)], [341, 340])
        self.assertEqual(im.split_even([], 10, 3), [])

    def test_lists_start_on_fresh_lines(self):
        tris = []
        # 5 vertices on bone A, 4 shared by A and B, 1 on three bones, 2 lonely on bone C
        def corner(x, infl):
            return {"pos": [x / 64.0, 0.0, 0.0], "nrm": [0.0, 1.0, 0.0], "uv": [0.0, 0.0],
                    "influences": infl}
        a = [corner(i, [(10, 1.0)]) for i in range(5)]
        ab = [corner(10 + i, [(10, 0.5), (11, 0.5)]) for i in range(4)]
        abc = [corner(20, [(10, 0.4), (11, 0.4), (12, 0.2)])]
        c = [corner(30 + i, [(12, 1.0)]) for i in range(2)]
        pool = a + ab + abc + c
        for i in range(0, len(pool) - 2):
            tris.append((None, pool[i:i + 3]))
        template = {"positions": {"quant": 0x3B, "comps": 6, "values": []},
                    "normals": {"quant": 0x3B, "comps": 6, "ambient": 0.0},
                    "colors": None, "pad8": 0, "pad16": 0, "bounds": [0] * 6,
                    "texcoords": [{"quant": 0x3E, "comps": 2, "values": []}],
                    "states": [{"id": 1, "pad8": 0, "pad16": 0, "setting": 0x15110001},
                               {"id": 2, "pad8": 0, "pad16": 0, "setting": 0x0C3C,
                                "commands": []}]}
        rank = {10: 0, 11: 1, 12: 2}
        desc, skin = im.build_skin(template, {"pos_nrm_shift": 11, "pad8": 0}, tris, rank, 1)
        self.assertEqual([(s["bone"], s["count"], s["first"]) for s in skin["sk1"]], [(0, 5, 0)])
        # the 3-bone vertex joins the A+B pair list; its third bone is an accumulator entry
        self.assertEqual([(s["bones"], len(s["weights"])) for s in skin["sk2"]], [([0, 1], 5)])
        first2 = skin["sk2"][0]["first"]
        self.assertGreaterEqual(12 * first2, gpc.align(12 * 5, 32))   # SK2 starts on a new line
        self.assertLess(12 * first2 % 32, 12)
        lonely = [a for a in skin["acc"] if a["bone"] == 2]
        self.assertEqual([w for a in lonely for w in a["weights"]].count(255), 2)  # 255 + 1
        gpc.skin_cache_ranges(skin, gpc.pack_values(desc["positions"]["values"], 0x3B))


def canonical(tri):
    """A triangle's corners rotated to start at the smallest (winding kept)."""
    k = tri.index(min(tri))
    return tuple(tri[k:] + tri[:k])


def flatten(commands):
    """GX-order triangles of [(op, vertices)] (export_gltf.gx_triangles swaps to glTF order)."""
    return [(t[0], t[2], t[1]) for op, vs in commands for t in eg.gx_triangles(op, list(vs))]


class PrimitiveTests(unittest.TestCase):
    def test_retail_shape_comes_back(self):
        commands = [(0x90, [1, 2, 3, 4, 5, 6]), (0x80, [7, 8, 9, 10, 11, 12, 13, 14]),
                    (0x98, [20, 21, 22, 23, 24, 25, 26]), (0x98, [30, 31, 32, 33, 34]),
                    (0xA0, [40, 41, 42, 43, 44, 45]), (0xA0, [50, 51, 52, 53, 54])]
        self.assertEqual(im.gx_primitives(flatten(commands)), commands)

    def test_grid_is_stripped_with_its_winding(self):
        n = 6
        v = lambda x, y: y * (n + 1) + x
        tris = []
        for y in range(n):
            for x in range(n):
                tris += [(v(x, y), v(x + 1, y), v(x, y + 1)),
                         (v(x + 1, y), v(x + 1, y + 1), v(x, y + 1))]
        tris = tris[::3] + tris[1::3] + tris[2::3]            # scrambled order
        commands = im.gx_primitives(tris)
        self.assertEqual(sorted(canonical(list(t)) for t in flatten(commands)),
                         sorted(canonical(list(t)) for t in tris))
        self.assertLess(sum(len(vs) for _, vs in commands), 3 * len(tris) * 2 // 3)
        ops = [op for op, _ in commands]
        self.assertLessEqual(ops.count(0x90), 1)
        self.assertLessEqual(ops.count(0x80), 1)
        self.assertTrue(all(len(vs) <= im.FAN_MAX for op, vs in commands if op == 0xA0))

    def test_degenerate_triangles_stay_loose(self):
        tris = [(1, 1, 2), (1, 2, 3), (3, 2, 4), (3, 4, 5)]
        commands = im.gx_primitives(tris)
        self.assertEqual(commands[0], (0x90, [1, 1, 2]))
        self.assertEqual(sorted(canonical(list(t)) for t in flatten(commands)),
                         sorted(canonical(list(t)) for t in tris))

    def test_long_strip_splits_at_the_u16_count(self):
        tris = [(k, k + 1, k + 2) if k % 2 == 0 else (k + 1, k, k + 2) for k in range(70000)]
        tris = tris[::2] + tris[1::2]       # no two in a row share an edge: the greedy pass
        commands = im.gx_primitives(tris)
        self.assertEqual([op for op, _ in commands].count(0x98), 2)
        self.assertTrue(all(len(vs) <= im.GX_MAX_VERTICES for _, vs in commands))
        self.assertEqual(sorted(canonical(list(t)) for t in flatten(commands)),
                         sorted(canonical(list(t)) for t in tris))


def run_export(out, character="mario"):
    subprocess.run([sys.executable, str(HERE / "export_gltf.py"), "--disc", REAL, "--character",
                    character, "--no-attachments", "--bank", "10",
                    "--sequence", "2", "--out", str(out)], check=True, capture_output=True)


def semantic(data):
    """{role: Counter of triangles} with per-corner raw position, normal, uv and weights by bone
    id, corners rotated to start at the smallest."""
    m = gpc.decode(data)
    layout = m["layout"]
    rank = im.runtime_rank(layout)
    by_rank = {r: b for b, r in rank.items()}
    weights = collections.defaultdict(dict)

    def add(v, b, w):
        weights[v][by_rank[b]] = weights[v].get(by_rank[b], 0) + w
    s = m["skin"]
    for item in s["sk1"]:
        for v in range(item["first"], item["first"] + item["count"]):
            add(v, item["bone"], 256)
    for item in s["sk2"]:
        for j, (a, b) in enumerate(item["weights"]):
            add(item["first"] + j, item["bones"][0], a)
            add(item["first"] + j, item["bones"][1], b)
    for item in s["acc"]:
        for v, w in zip(item["vertices"], item["weights"]):
            add(v, item["bone"], w)
    owner = {b["geometry_id"]: b["bone_id"] for b in layout["bones"] if b["geometry_id"] != 0xFFFF}
    out = {}
    for d, desc in enumerate(m["geo"]["descriptors"]):
        role = "skin" if d == layout["skin_file_id"] else owner[d]
        P = desc["positions"]["values"]
        U = desc["texcoords"][0]["values"] if desc["texcoords"] else []
        N = desc["normals"].get("values")
        vcd = tex = None
        tris = collections.Counter()
        for st in desc["states"]:
            if st["id"] == 2:
                vcd = st["setting"]
            if im.is_texture_state(st):
                tex = st["setting"] & 0x1FFF
            for cmd in st.get("commands", []):
                if "op" not in cmd:
                    continue
                present = [k for k, f in enumerate(im.vcd_fields(vcd)) if f]
                recs = [dict(zip(present, v)) for v in cmd["vertices"]]
                for t in eg.gx_triangles(cmd["op"], list(range(len(recs)))):
                    cs = []
                    for i in t:
                        r = recs[i]
                        p = P[r[1]]
                        pos, nrm = ((p[:3], p[3:]) if desc["positions"]["comps"] == 6 else
                                    (p, N[r[2]] if 2 in r else ()))
                        w = tuple(sorted(weights[r[1]].items())) if role == "skin" else ()
                        cs.append((tuple(pos), tuple(nrm), tuple(U[r[5]]) if 5 in r else (), w))
                    k = cs.index(min(cs))
                    tris[(tex, tuple(cs[k:] + cs[:k]))] += 1
        out[role] = tris
    return out


def resolved_draws(data):
    """[[(setting, [register write or (op, [(raw position, raw TEX0)])])] per descriptor]: each
    display list with its vertex indices resolved to values (normals left out)."""
    out = []
    for desc in gpc.decode(data)["geo"]["descriptors"]:
        P = desc["positions"]["values"]
        U = desc["texcoords"][0]["values"] if desc["texcoords"] else []
        vcd, draws = None, []
        for st in desc["states"]:
            if st["id"] == 2:
                vcd = st["setting"]
            if "commands" not in st:
                continue
            present = [k for k, f in enumerate(im.vcd_fields(vcd)) if f]
            cmds = []
            for cmd in st["commands"]:
                if "op" not in cmd:
                    cmds.append(cmd)
                    continue
                recs = [dict(zip(present, v)) for v in cmd["vertices"]]
                cmds.append((cmd["op"], [(tuple(P[r[1]][:3]), tuple(U[r[5]]) if 5 in r else ())
                                         for r in recs]))
            draws.append((st["setting"], cmds))
        out.append(draws)
    return out


def compare(test, a, b, normal_tol=1, weight_tol=1):
    """Same triangles (exact positions, same texture, UVs and bone sets) with normals and
    weights within the given raw steps."""
    test.assertEqual(sorted(a, key=str), sorted(b, key=str))
    for role in a:
        key = lambda t: (t[0], tuple(c[0] for c in t[1]))
        pool = collections.defaultdict(list)
        for t, n in a[role].items():
            pool[key(t)] += [t] * n
        for t, n in b[role].items():
            for _ in range(n):
                test.assertTrue(pool[key(t)], "%s: triangle %s not in retail" % (role, key(t)))
                # coincident triangles (same corners, other normals) exist: take the closest
                cands = pool[key(t)]
                u = min(cands, key=lambda c: sum(abs(x - y) for ca, cb in zip(c[1], t[1])
                                                 for x, y in zip(ca[1], cb[1])))
                cands.remove(u)
                for ca, cb in zip(u[1], t[1]):
                    test.assertLessEqual(max(abs(x - y) for x, y in zip(ca[1], cb[1])), normal_tol)
                    test.assertEqual(ca[2], cb[2])
                    wa, wb = dict(ca[3]), dict(cb[3])
                    test.assertEqual(set(wa), set(wb))
                    for k in wa:
                        test.assertLessEqual(abs(wa[k] - wb[k]), weight_tol)


def scale_mesh(doc, blob, mesh_name, centre, factor):
    """A copy of (doc, blob) with mesh_name's positions scaled about `centre` (glTF space)."""
    blob = bytearray(blob)
    for node in doc["nodes"]:
        if node.get("name") != mesh_name:
            continue
        for prim in doc["meshes"][node["mesh"]]["primitives"]:
            acc = doc["accessors"][prim["attributes"]["POSITION"]]
            start = doc["bufferViews"][acc["bufferView"]].get("byteOffset", 0) + acc.get("byteOffset", 0)
            for i in range(acc["count"]):
                p = struct.unpack_from("<3f", blob, start + 12 * i)
                struct.pack_into("<3f", blob, start + 12 * i,
                                 *[c + (x - c) * factor for x, c in zip(p, centre)])
            acc.pop("min", None)
            acc.pop("max", None)
    return doc, bytes(blob)


@unittest.skipUnless(HAVE_REAL, "needs your game (MSSB_DISC)")
class DiscTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.tmp = tempfile.TemporaryDirectory()
        cls.gltf = Path(cls.tmp.name) / "mario.gltf"
        run_export(cls.gltf)
        cls.doc, cls.blob = ia.load_gltf(cls.gltf)
        cls.disc, cls.cat = mssb_files.open_catalog(REAL)
        cls.dol = bytes(cls.cat.disc.dol.data)
        cls.retail = cls.cat.data(cls.cat.find("subfile.0"))

    @classmethod
    def tearDownClass(cls):
        cls.cat.disc.close()
        cls.tmp.cleanup()

    def plan(self, doc=None, blob=None, lo="auto"):
        return im.plan_import(self.cat, self.dol, json.loads(json.dumps(doc or self.doc)),
                              blob or self.blob, 0, lo, log=lambda m: None)

    def test_unchanged_export_matches_retail(self):
        files, report = self.plan()
        self.assertEqual(files["subfile.0"], files["master.0"])
        compare(self, semantic(self.retail), semantic(files["subfile.0"]), normal_tol=0,
                weight_tol=0)
        # same display lists (register writes, primitives, corner order) up to vertex numbering
        self.assertEqual(resolved_draws(self.retail), resolved_draws(files["subfile.0"]))
        self.assertLessEqual(len(files["subfile.0"]), len(self.retail))
        new = gpc.decode(files["subfile.0"])
        self.assertIsNotNone(new["morph"])                 # head order kept: face shapes stay
        self.assertEqual(new["morph"], gpc.decode(self.retail)["morph"])
        self.assertEqual(new["geo"]["descriptors"][1], gpc.decode(self.retail)["geo"]["descriptors"][1])
        self.assertEqual(new["textures"], gpc.decode(self.retail)["textures"])
        self.assertEqual(report["workspace"]["hi"], 0x5260)
        self.assertNotIn("subfile.1", files)  # Mario's whole mesh is too big for the lo slot

    def test_retail_draws_come_back_from_their_triangles(self):
        m = gpc.decode(self.retail)
        for desc in m["geo"]["descriptors"]:
            for st in desc["states"]:
                prims = [(c["op"], [tuple(v) for v in c["vertices"]])
                         for c in st.get("commands", []) if "op" in c]
                if prims:
                    self.assertEqual(im.gx_primitives(flatten(prims)), prims)

    def test_retail_workspace(self):
        self.assertEqual(im.workspace_bytes(gpc.decode(self.retail)), 0x5260)

    def test_lo_same_refuses_an_oversized_low_body(self):
        with self.assertRaises(im.ModelError):
            self.plan(lo="same")

    def test_skin_layout_rules(self):
        files, _ = self.plan()
        m = gpc.decode(files["subfile.0"])
        skin = m["skin"]
        count = len(m["geo"]["descriptors"][m["layout"]["skin_file_id"]]["positions"]["values"])
        im.check_skin_lists(skin, count)
        self.assertTrue(all(s["count"] >= im.MIN_LIST for s in skin["sk1"]))
        self.assertTrue(all(len(s["weights"]) >= im.MIN_LIST for s in skin["sk2"]))

    def test_moved_head_keeps_morph_and_moves_shapes(self):
        centre = None
        worlds = im.node_worlds(self.doc)
        for i, node in enumerate(self.doc["nodes"]):
            if node.get("name") == "bone_70":
                centre = [worlds[i][r][3] for r in range(3)]
        doc, blob = scale_mesh(json.loads(json.dumps(self.doc)), self.blob, "geo_1", centre, 1.5)
        files, report = self.plan(doc, blob)
        old, new = gpc.decode(self.retail), gpc.decode(files["subfile.0"])
        self.assertIsNotNone(new["morph"])
        a = old["geo"]["descriptors"][1]["positions"]["values"]
        b = new["geo"]["descriptors"][1]["positions"]["values"]
        moved = [i for i in range(len(a)) if a[i] != b[i]]
        self.assertGreater(len(moved), len(a) // 2)
        target = old["morph"]["groups"][0]["targets"][0]
        new_target = new["morph"]["groups"][0]["targets"][0]
        i = target["runs"][0][0]
        delta = [y - x for x, y in zip(a[i], b[i])]
        self.assertEqual([y - x for x, y in zip(target["shapes"][1][0], new_target["shapes"][1][0])],
                         delta)
        compare(self, {"skin": semantic(self.retail)["skin"]},
                {"skin": semantic(files["subfile.0"])["skin"]})

    def test_new_topology_drops_morph_and_round_trips(self):
        doc = json.loads(json.dumps(self.doc))
        for node in doc["nodes"]:
            if node.get("name") == "geo_1":
                prim = doc["meshes"][node["mesh"]]["primitives"][0]
                acc = doc["accessors"][prim["indices"]]
                acc["count"] = acc["count"] // 6 * 3          # keep the first half of its faces
        files, report = self.plan(doc)
        new = gpc.decode(files["subfile.0"])
        self.assertIsNone(new["morph"])
        self.assertIn("morph block dropped", " ".join(report["notes"]))
        tris = semantic(files["subfile.0"])
        self.assertEqual(sum(tris["skin"].values()), sum(semantic(self.retail)["skin"].values()))
        meshes = im.read_gltf_meshes(doc, self.blob, 9)
        head = [m for m in meshes if m["name"] == "geo_1"][0]
        self.assertEqual(sum(tris[70].values()), sum(len(p["triangles"]) for p in head["primitives"]))

    def test_shared_body_is_refused(self):
        with self.assertRaises(im.ModelError):
            im.plan_import(self.cat, self.dol, self.doc, self.blob, 22, log=lambda m: None)

    def test_write_disc(self):
        files, _ = self.plan()
        with tempfile.TemporaryDirectory(dir=str(HERE.parents[1] / ".scratch")
                                         if (HERE.parents[1] / ".scratch").exists() else None) as tmp:
            out = Path(tmp) / "disc"
            placements = im.write_disc(REAL, files, out, log=lambda m: None)
            self.assertEqual(set(placements), set(files))
            _, check = mssb_files.open_catalog(str(out))
            try:
                for fid, data in files.items():
                    self.assertEqual(check.data(check.find(fid)), data)
                self.assertEqual(check.data(check.find("subfile.1")),
                                 self.cat.data(self.cat.find("subfile.1")))
            finally:
                check.disc.close()


@unittest.skipUnless(HAVE_REAL and os.environ.get("MSSB_SLOW"), "needs your game and MSSB_SLOW=1")
class EveryCharacterTests(unittest.TestCase):
    def test_unchanged_exports_match_retail(self):
        """Every character whose body is its own: export, import unchanged, same triangles.
        Normals within the importer's weld tolerance (1/64)."""
        disc, cat = mssb_files.open_catalog(REAL)
        dol = bytes(cat.disc.dol.data)
        refused = []
        try:
            with tempfile.TemporaryDirectory() as tmp:
                for c in range(54):
                    if im.body_entries(cat, dol, c)[3]:
                        continue                                  # colour variants: refused
                    gltf = Path(tmp) / ("c%d.gltf" % c)
                    run_export(gltf, str(c))
                    doc, blob = ia.load_gltf(gltf)
                    try:
                        files, _ = im.plan_import(cat, dol, doc, blob, c, log=lambda m: None)
                    except im.ModelError as e:
                        self.assertIn("several bones of this skeleton share", str(e))
                        refused.append(c)
                        continue
                    with self.subTest(character=c):
                        compare(self, semantic(cat.data(cat.find("subfile.%d" % (c * 19)))),
                                semantic(files["subfile.%d" % (c * 19)]), normal_tol=32)
        finally:
            cat.disc.close()
        self.assertEqual(refused, [1, 15, 28])   # bodies weighted to a shared bone id (65535)


BLENDER = os.environ.get("BLENDER")   # path to a Blender 3.6+ executable (optional)


@unittest.skipUnless(HAVE_REAL and BLENDER, "needs your game (MSSB_DISC) and BLENDER")
class TestFigureTests(unittest.TestCase):
    def test_figure_imports_as_sk1_boxes(self):
        with tempfile.TemporaryDirectory() as tmp:
            src, out = Path(tmp) / "mario.gltf", Path(tmp) / "figure.gltf"
            run_export(src)
            subprocess.run([BLENDER, "--background", "--factory-startup", "--python",
                            str(HERE / "make_test_figure.py"), "--", str(src), str(out)],
                           check=True, capture_output=True)
            doc, blob = ia.load_gltf(out)
            disc, cat = mssb_files.open_catalog(REAL)
            try:
                files, report = im.plan_import(cat, bytes(cat.disc.dol.data), doc, blob, 0,
                                               log=lambda m: None)
            finally:
                cat.disc.close()
        self.assertIn("subfile.1", files)                       # small enough for fielders
        for fid in ("subfile.0", "subfile.1"):
            m = gpc.decode(files[fid])
            self.assertEqual(m["skin"]["sk2"], [])               # every box hangs on one bone
            self.assertIsNone(m["morph"])
            self.assertLessEqual(im.workspace_bytes(m), im.ACTOR_MEM_BLOCK_SIZE)
        self.assertLessEqual(len(files["subfile.1"]), im.LO_BODY_LIMIT)


if __name__ == "__main__":
    unittest.main()
