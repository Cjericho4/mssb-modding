#!/usr/bin/env python3
"""Turn a park release with changed hazards into a plan for a private offline test. It installs nothing.

  python3 hazard_plan.py RELEASE.json

Prints one line of JSON: which hazard page to choose by hand, how, and what to check before trusting it.
Anything else prints a reason and exits with an error. This file needs no other file from the project.
Limits and evidence: docs/OFFLINE_HAZARDS.md
"""
import sys
sys.dont_write_bytecode = True
import base64    # noqa: E402
import hashlib   # noqa: E402
import json      # noqa: E402
import re        # noqa: E402
import struct    # noqa: E402
import unicodedata   # noqa: E402

MAX_BYTES = 32 << 20
MAX_PICTURE = 16 << 20
MAX_SIDE = 4096
STOCK_WALL = {"left": 40, "center": 0, "right": 40, "bend": 0}

# The hash covers only the extra pages block, without the replay setting in the test profile.
TESTED_CODE_SHA256 = {
    ("yoshi-park", mode): "b62f5beabbbe4ec43f9f76eee12edf448874f9ed11f9c5b433cc1db4f30027d5"
    for mode in ("more", "none")
}

PAGES = {"none": 2, "more": 3}
# "hazards" is (name in the editor, object name, stock count, count on the "more" page).
PARKS = {
    "yoshi-park": {
        "name": "Yoshi Park", "stadium": 3, "hazards": [("Plants", "plant", 6, 10)]},
    "bowser-castle": {
        "name": "Bowser Castle", "stadium": 1,
        "hazards": [("Thwomps", "thwomp", 6, 10), ("Fireball spots", "fire", 6, 10)]},
    "wario-palace": {
        "name": "Wario Palace", "stadium": 2, "hazards": [("Tornado machines", "tornado", 2, 5)]},
    "dk-jungle": {
        "name": "DK Jungle", "stadium": 5, "hazards": [("Barrel cannons", "cannon", 2, 5)]},
}

# Every surface of these parks: park, ID, how it is drawn, how a picture fills it, texture key. Copied from
# src/catalog.rs. The Rust test `the_hazard_planner_knows_every_surface` prints the current rows when these are old.
SURFACES = [
    ("bowser-castle", "bowser-gate", "solid", "place", "tex1_128x128_cfc65a6293a969e2_ef3fee18526cddb2_9"),
    ("bowser-castle", "bowser-floor", "solid", "tile", "tex1_256x256_m_9968a0b5c1acd2c9_14"),
    ("bowser-castle", "bowser-paving", "solid", "tile", "tex1_256x256_m_e2771e2d3e3f8423_14"),
    ("bowser-castle", "bowser-trim", "solid", "tile", "tex1_128x128_fc286e4d6cd2a8db_14"),
    ("bowser-castle", "bowser-wall", "solid", "tile", "tex1_128x128_20c75fdd80d04a75_14"),
    ("bowser-castle", "bowser-wall-cap", "solid", "tile", "tex1_128x64_ba58abcf0da5f6eb_14"),
    ("bowser-castle", "bowser-boulders", "clear", "tile", "tex1_256x64_13650d60e1d91eba_14"),
    ("bowser-castle", "bowser-rail", "solid", "tile", "tex1_64x32_5b0b9b5b70124ac0_75e3577b7d052278_8"),
    ("bowser-castle", "bowser-side-gates", "solid", "tile", "tex1_128x64_62873d0960f2f6df_cefb7eaee41947ac_9"),
    ("bowser-castle", "bowser-back-wall", "solid", "tile", "tex1_128x128_d4493ab6da9313e1_14"),
    ("bowser-castle", "bowser-towers", "solid", "tile", "tex1_128x128_90bd43d7a1db9661_14"),
    ("bowser-castle", "bowser-far-towers", "solid", "tile", "tex1_128x128_35b6be81244a82c1_14"),
    ("bowser-castle", "bowser-hills", "solid", "tile", "tex1_256x256_0809003fe79a3ce3_14"),
    ("bowser-castle", "bowser-clouds", "clear", "tile", "tex1_512x256_aca1691bdc79ad14_14"),
    ("bowser-castle", "bowser-sky-colour", "solid", "sky", "tex1_8x8_cbb2a42565b2370e_03f038ababc9f7fb_8"),
    ("wario-palace", "wario-mound", "solid", "place", "tex1_256x256_e6be001bbbf636bf_14"),
    ("wario-palace", "wario-banners", "solid", "place", "tex1_128x256_f8cd630efbd01f09_14"),
    ("wario-palace", "wario-sand", "solid", "tile", "tex1_256x256_m_01107594c72dcb27_14"),
    ("wario-palace", "wario-sand-in", "solid", "tile", "tex1_256x256_m_5023cd634c6e2a5a_14"),
    ("wario-palace", "wario-wall", "solid", "tile", "tex1_256x256_8491a264d4fbdbcc_14"),
    ("wario-palace", "wario-panels", "solid", "tile", "tex1_32x32_fe218a4a0c7f03ce_b97be40b1c0f8487_8"),
    ("wario-palace", "wario-doors", "solid", "tile", "tex1_128x128_cfc78ab102296e44_14"),
    ("wario-palace", "wario-towers", "solid", "tile", "tex1_128x128_c0e3d613e64db103_14"),
    ("wario-palace", "wario-gate", "solid", "tile", "tex1_128x128_a90e25ba0397e041_14"),
    ("wario-palace", "wario-sign", "clear", "place", "tex1_256x64_c309162866e380ba_a0e8d8797fd0e5db_8"),
    ("wario-palace", "wario-flags", "solid", "tile", "tex1_64x128_8a71899e27cc200b_6fe6b99069a5832c_8"),
    ("wario-palace", "wario-dome", "solid", "tile", "tex1_64x64_bcbadb021311f076_121c0d559ee31283_8"),
    ("wario-palace", "wario-domes", "solid", "tile", "tex1_64x64_34fdeb59cf35faae_14"),
    ("wario-palace", "wario-plaster", "solid", "tile", "tex1_256x128_bb36153124b5a141_bcc1a995c263448c_8"),
    ("wario-palace", "wario-bricks", "solid", "tile", "tex1_128x128_9712027a0eb23134_14"),
    ("wario-palace", "wario-cobbles", "solid", "tile", "tex1_128x128_m_3458a9cecc29cf78_14"),
    ("wario-palace", "wario-sky", "solid", "tile", "tex1_512x256_1079862b6a69f2c8_14"),
    ("yoshi-park", "yoshi-turf", "stencil", "place", "tex1_256x256_b35406c706b32cc5_0"),
    ("yoshi-park", "yoshi-grass", "solid", "tile", "tex1_256x256_m_a07ee33ae343ec57_14"),
    ("yoshi-park", "yoshi-dirt", "solid", "tile", "tex1_256x256_m_cb448fa7e63546fe_14"),
    ("yoshi-park", "yoshi-dark-grass", "solid", "tile", "tex1_128x128_m_700767acd94f8162_14"),
    ("yoshi-park", "yoshi-fence", "solid", "tile", "tex1_128x128_049426a0625fffe7_14"),
    ("yoshi-park", "yoshi-side-fence", "solid", "tile", "tex1_128x128_0ca75f7ca52afd17_14"),
    ("yoshi-park", "yoshi-house", "solid", "tile", "tex1_64x64_7e92b04b675e5512_14"),
    ("yoshi-park", "yoshi-windmill", "solid", "tile", "tex1_128x128_9c263a97aa313dfc_14"),
    ("yoshi-park", "yoshi-roofs", "solid", "tile", "tex1_128x128_3a38c9d2bd441843_14"),
    ("yoshi-park", "yoshi-sea", "solid", "tile", "tex1_256x128_4e8ec866e7bd7444_14"),
    ("yoshi-park", "yoshi-sky", "solid", "tile", "tex1_512x256_c3dc01d55d1fe3e9_14"),
    ("dk-jungle", "dk-sign", "solid", "place", "tex1_256x64_ea10de9e7e9b61d9_9c00d3347a943fda_8"),
    ("dk-jungle", "dk-grass", "solid", "tile", "tex1_256x256_m_d3639c7718ce89d3_14"),
    ("dk-jungle", "dk-dirt", "solid", "tile", "tex1_256x256_e21393bfa72c106d_14"),
    ("dk-jungle", "dk-river", "solid", "tile", "tex1_128x128_a8a0329c8f25f328_14"),
    ("dk-jungle", "dk-wood-bases", "solid", "tile", "tex1_256x256_cd6616220742b1f1_14"),
    ("dk-jungle", "dk-wall", "solid", "tile", "tex1_256x128_35f7f4ddf354675c_14"),
    ("dk-jungle", "dk-planks", "solid", "tile", "tex1_128x64_a4ff5a624d0ca3ce_14"),
    ("dk-jungle", "dk-cannon-sign", "clear", "place", "tex1_256x128_0291def8df156bca_09f9c79035aa6e8c_8"),
    ("dk-jungle", "dk-tent", "solid", "tile", "tex1_128x128_1186431ab2f7940f_14"),
    ("dk-jungle", "dk-temple", "solid", "tile", "tex1_128x128_a9e8f5a3d1f2a0f0_14"),
    ("dk-jungle", "dk-rocks", "solid", "tile", "tex1_256x256_aa8c6012e9284240_14"),
    ("dk-jungle", "dk-jungle-trees", "clear", "tile", "tex1_512x256_1b6c9a3f059e2467_14"),
    ("dk-jungle", "dk-clouds", "solid", "tile", "tex1_512x256_e05fefe844dccd56_14"),
    ("dk-jungle", "dk-sky-colour", "solid", "sky", "tex1_32x32_3710497346399ff8_14"),
]
MAX_REPEAT = 8

# What page 3 adds, as (object, x, z) in game units with home plate at (0, 0). Copied from slots/hazards.py.
ADDED = {
    "yoshi-park": [("plant", 0, 66), ("plant", 0, 84), ("plant", -50, 60), ("plant", 50, 60)],
    "bowser-castle": [("thwomp", -57, 57.5), ("thwomp", -23.5, 88.4), ("thwomp", 57, 57.5), ("thwomp", 23.5, 88.4),
                      ("fire", -48, 25), ("fire", -43, 56), ("fire", 45, 23), ("fire", 43, 56)],
    "wario-palace": [("tornado", 0, 62), ("tornado", 46, 60), ("tornado", -46, 60)],
    "dk-jungle": [("cannon", 0, 100), ("cannon", -17, 98.6), ("cannon", 17, 98.6)],
}

BUTTONS, MEMORY = "chosen with buttons", "written into memory"
FULL = "A 3-inning game finished with no emulator errors."
NOT_CHOSEN = "Choosing this page with buttons and then playing this park."
NOT_FULL = "A full 3-inning game after choosing this page with buttons."
NO_BALL = "Whether the objects that stay loaded react to a ball."
# For each choice: the hazard objects counted in game memory, the runs (name, how the page was set, whether the whole
# run passed, what it showed) and what no run covered.
MEASURED = {
    ("yoshi-park", "none"): ({}, [
        ("ppf6znone", MEMORY, True, "The same page code loaded zero plants. " + FULL),
        ("haz_birdo_none2", BUTTONS, True, "No plants were loaded. " + FULL)], []),
    ("yoshi-park", "more"): ({"plant": 10}, [
        ("ppf6zhaz", MEMORY, True, "All four added plants reacted to a placed ball. " + FULL),
        ("fast_birdo_more", MEMORY, True, "All 10 plants reacted to a placed ball. " + FULL),
        ("carry1", BUTTONS, True, "10 plants were loaded, then 6 on the normal page, then none on page 2."),
        ("kit2", BUTTONS, False, "A one-inning game with 10 plants finished. The run then got stuck in the menus."),
        ("haz_birdo_more", BUTTONS, False, "10 plants were loaded, but the reaction check did not pass."),
        ("haz_birdo_more2", BUTTONS, False, "10 plants were loaded, but only 3 of the 6 tried reacted.")], [NOT_FULL]),
    ("bowser-castle", "none"): ({"thwomp": 6, "fire": 6}, [
        ("fast_bowser_none", MEMORY, True, "None of the 6 fireball spots launched. " + FULL)], [NOT_CHOSEN, NO_BALL]),
    ("bowser-castle", "more"): ({"thwomp": 10, "fire": 10}, [
        ("fast_bowser_more", MEMORY, True, "All 10 Thwomps reacted and all 10 fireball spots launched. " + FULL),
        ("haz_bowser_more", BUTTONS, False, "All were loaded, but only 3 of the 8 Thwomps tried reacted and 8 of 10 "
                                            "fireball spots launched."),
        ("haz_bowser_more2", BUTTONS, False, "The test tool stopped with an error before a result.")], [NOT_FULL]),
    ("wario-palace", "none"): ({"chomp": 2, "tornado": 2}, [
        ("fast_wario_none", MEMORY, True, FULL)], [NOT_CHOSEN, NO_BALL]),
    ("wario-palace", "more"): ({"chomp": 2, "tornado": 5}, [
        ("fast_wario_more", MEMORY, True, "The 3 added tornado machines reacted to a placed ball. " + FULL),
        ("haz_wario_more", BUTTONS, True, "All 5 tornado machines reacted to a placed ball.")], [NOT_FULL]),
    ("dk-jungle", "none"): ({"cannon": 2}, [
        ("fast_dk_none", MEMORY, True, "No Klaptraps were loaded. " + FULL)], [NOT_CHOSEN, NO_BALL]),
    ("dk-jungle", "more"): ({"cannon": 5, "klaptrap": 3}, [
        ("fast_dk_more", MEMORY, True, "The 3 added cannons reacted to a placed ball. " + FULL),
        ("haz_dk_more", BUTTONS, False, "All 5 cannons were loaded, but none passed the check for turning."),
        ("haz_dk_more2", BUTTONS, True, "All 5 cannons reacted to a placed ball.")], [NOT_FULL]),
}


class PlanError(Exception):
    """A release this tool refuses, in words for the user."""


# ---- Reading the release -------------------------------------------------------------------------------
def exact(value, names, what):
    if type(value) is not dict or set(value) != set(names):
        raise PlanError("%s must have exactly these fields: %s." % (what, ", ".join(names)))
    return value


def no_repeats(pairs):
    out = dict(pairs)
    if len(out) != len(pairs):
        raise PlanError("The release has a repeated field.")
    return out


def no_constants(name):
    raise PlanError("The release has a value that is not a number: %s." % name)


def whole(value, low, high):
    return type(value) is int and low <= value <= high


def check_picture(text):
    """The base64, the PNG header and the size limits. The park editor decodes the pixels."""
    if type(text) is not str or len(text) > MAX_PICTURE * 4 // 3 + 4:
        raise PlanError("A saved picture is damaged or over 16 MB.")
    try:
        data = base64.b64decode(text, validate=True)
    except ValueError:
        raise PlanError("A saved picture is damaged.") from None
    if base64.b64encode(data).decode("ascii") != text or len(data) > MAX_PICTURE:
        raise PlanError("A saved picture is damaged or over 16 MB.")
    if len(data) < 33 or data[:16] != b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR":
        raise PlanError("A saved picture is not a PNG.")
    if not all(1 <= side <= MAX_SIDE for side in struct.unpack_from(">2I", data, 16)):
        raise PlanError("A saved picture is empty or over %d pixels on a side." % MAX_SIDE)


def check_design(design, draw, fill, key):
    extra = {"solid": ("background",), "stencil": ("ink",)}.get(draw, ()) + (("repeat",) if fill == "tile" else ())
    exact(design, ("key", "image", "size", "x", "y") + extra, "A design for this surface")
    if design["key"] != key:
        raise PlanError("A design was made for a different texture.")
    if not (whole(design["size"], 10, 400) and whole(design["x"], -100, 100) and whole(design["y"], -100, 100)):
        raise PlanError("A design's size or position is out of range.")
    if fill == "tile" and not (whole(design["repeat"], 1, MAX_REPEAT) and design["size"] == 100):
        raise PlanError("A design's repeat setting is not valid.")
    if fill == "sky" and (design["size"], design["x"], design["y"]) != (100, 0, 0):
        raise PlanError("A sky picture always covers the whole sky.")
    if draw == "solid":
        colour = design["background"]
        if type(colour) is not str or not re.fullmatch("#[0-9A-Fa-f]{6}", colour):
            raise PlanError("A design's board colour is not valid.")
    if draw == "stencil" and design["ink"] not in ("shape", "dark", "light"):
        raise PlanError("A design's shape setting is not valid.")
    check_picture(design["image"])


def check_project(project):
    """Returns the park ID and the surfaces with pictures."""
    exact(project, ("format", "version", "name", "park", "designs"), "The project")
    if project["format"] != "mssb-park-design" or not whole(project["version"], 1, 1):
        raise PlanError("The project is not a version 1 park design.")
    name = project["name"].strip() if type(project["name"]) is str else ""
    if not name or len(name.encode("utf-8")) > 60 or any(unicodedata.category(c) == "Cc" for c in project["name"]):
        raise PlanError("The project needs a name of up to 60 characters.")
    park = project["park"]
    if type(park) is not str or park not in PARKS:
        raise PlanError("Only Yoshi Park, Bowser Castle, Wario Palace and DK Jungle have tested hazard pages.")
    if type(project["designs"]) is not dict:
        raise PlanError("The project's designs are damaged.")
    surfaces = {surface: rest for owner, surface, *rest in SURFACES if owner == park}
    for surface, design in project["designs"].items():
        if surface not in surfaces:
            raise PlanError("A design is for a surface that this park does not have.")
        check_design(design, *surfaces[surface])
    return park, sorted(project["designs"])


def check_rules(rules):
    exact(rules, ("wall", "hazards"), "The rules")
    wall = exact(rules["wall"], tuple(STOCK_WALL), "The wall")
    if any(type(value) is not int for value in wall.values()) or wall != STOCK_WALL:
        raise PlanError("These parks must have the stock wall.")
    hazards = rules["hazards"]
    if type(hazards) is not str or hazards not in ("stock", *PAGES):
        raise PlanError("Hazards must be stock, none or more.")
    if hazards == "stock":
        raise PlanError("The hazards are stock, so no hazard page is needed.")
    return hazards


def parse(raw):
    """Check a release file's bytes. Returns the park ID, the hazard choice and the surfaces with pictures."""
    if type(raw) is not bytes:
        raise PlanError("The release must be given as the file's exact bytes.")
    if len(raw) > MAX_BYTES:
        raise PlanError("The release is over 32 MB.")
    try:
        release = json.loads(raw.decode("utf-8"), object_pairs_hook=no_repeats, parse_constant=no_constants)
        exact(release, ("format", "version", "game", "team", "project", "rules"), "The release")
        if release["format"] != "mssb-park-release" or not whole(release["version"], 1, 1):
            raise PlanError("This is not a version 1 park release.")
        if release["game"] != "GYQE01-r0":
            raise PlanError("The release is for a different game.")
        if type(release["team"]) is not str or not re.fullmatch("[A-Za-z0-9_-]{1,80}", release["team"]):
            raise PlanError("The team must be 1 to 80 letters, digits, _ or -.")
        park, pictures = check_project(release["project"])
        return park, check_rules(release["rules"]), pictures
    except (ValueError, RecursionError):
        raise PlanError("The release is not valid UTF-8 JSON.") from None


# ---- The plan --------------------------------------------------------------------------------------------
def code(park, hazards):
    tested = TESTED_CODE_SHA256.get((park, hazards))
    out = {"file": "slots/extra_pages.txt", "build": "sh build.sh 3", "extraPages": 3,
           "testedSha256": tested, "digestProven": tested is not None}
    if tested is None:
        out["reason"] = "The test runs did not record a hash of the code they loaded, so no code file can be " \
                        "confirmed as the tested one."
    return out


def activation(name, page):
    return [
        "Nothing is active yet. Saving, sharing or planning this release installs nothing and changes no settings.",
        "Use a separate private copy of Project Rio 2.3.0 and a clean USA revision 0 disc. Stay offline: no NetPlay, "
        "no ranked or league games, and do not share the copy.",
        "In that copy only, add the three-page build of slots/extra_pages.txt as a Gecko code for GYQE01 and turn it on. "
        "The one-page build does not have this page. Write down the SHA-256 of the file you used.",
        "Start an exhibition game from the title screen, not from a HUD file, and open Select Ball Park. "
        "It always opens on the normal page.",
        "Press Up %d times to reach page %d. Wait for the screen to settle after each press, because presses during an "
        "animation are ignored. Without a texture pack for the page, the screen does not show which page you are on."
        % (page, page),
        "Move to %s with Left or Right and choose it. Do not press Up or Down again." % name,
        "When the park loads, do every check under verification before you rely on the game.",
        "The page goes back to normal when the menu loads again, so repeat these steps for every game.",
    ]


def verification(park, hazards, objects):
    page, stadium = PAGES[hazards], PARKS[park]["stadium"]
    checks = [
        {"id": "code", "when": "before starting",
         "check": "Record the code file's SHA-256 with the results." if (park, hazards) not in TESTED_CODE_SHA256 else
                  "Check that the code file has SHA-256 " + TESTED_CODE_SHA256[park, hazards] + "."},
        {"id": "page", "when": "after the park loads", "address": "0x800E8753", "bytes": 1, "expect": page,
         "check": "The game holds this page number."},
        {"id": "stadium", "when": "after the park loads", "address": "0x800E8705", "bytes": 1, "expect": stadium,
         "check": "The game still sees the ordinary park number."},
        {"id": "objects", "when": "after the park loads", "expect": dict(objects),
         "check": "The hazard objects in game memory match these counts exactly."},
    ]
    if hazards == "more":
        checks.append({"id": "reactions", "when": "during play",
                       "check": "Every added hazard works when a ball reaches it."})
    else:
        checks.append({"id": "inactive", "when": "during play",
                       "check": "No hazard acts. Objects can stay loaded on this page, so a count alone proves nothing."})
    checks.append({"id": "finish", "when": "after the game",
                   "check": "The game finishes with no emulator errors."})
    return checks


def plan(release_bytes):
    """Check the exact bytes of a park release and return the offline test plan. Raises PlanError."""
    park, hazards, pictures = parse(release_bytes)
    info, page = PARKS[park], PAGES[hazards]
    objects, runs, gaps = MEASURED[park, hazards]
    more = hazards == "more"
    return {
        "format": "mssb-offline-hazard-plan", "version": 1,
        "use": "offline-research-only", "installed": False,
        "releaseSha256": hashlib.sha256(release_bytes).hexdigest(),
        "park": park, "parkName": info["name"], "stadiumId": info["stadium"],
        "hazards": hazards, "page": page,
        "counts": [{"hazard": title, "object": kind, "stock": stock, "planned": extra if more else "off"}
                   for title, kind, stock, extra in info["hazards"]],
        "addedPlacements": [{"object": kind, "x": x, "z": z} for kind, x, z in ADDED[park]] if more else [],
        "code": code(park, hazards),
        "activation": activation(info["name"], page),
        "verification": {"required": True, "done": False, "checks": verification(park, hazards, objects)},
        "evidence": {
            "runs": [{"run": run, "page": how, "passed": passed, "result": result} for run, how, passed, result in runs],
            "notTested": gaps + ["This release's pictures on this page.", "Online play, Windows and Mac."]},
        "pictures": {"surfaces": pictures, "included": False,
                     "note": "This plan covers hazards only. Pictures made for the normal park do not show on this page."},
    }


def main(args):
    if len(args) != 1:
        raise SystemExit(__doc__)
    try:
        with open(args[0], "rb") as f:
            report = plan(f.read(MAX_BYTES + 1))
    except PlanError as e:
        print(e, file=sys.stderr)
        return 1
    except (OSError, ValueError) as e:
        print("The release could not be read (%s)." % type(e).__name__, file=sys.stderr)
        return 1
    print(json.dumps(report, separators=(",", ":")))
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
