"""Combine a custom outfield wall and the Chicago backdrop in one Mario Stadium file, in memory.

  stadium_bytes, report = scenery.compose(stock, {"left": 75, "center": 0, "right": 40, "bend": 0}, True)

For private, offline experiments on a copy of a clean game. Not for online play or sharing. This module never reads or
writes a file. It returns bytes only when every check on the finished file passes, and raises ReleaseError otherwise.

- `stock` must be the exact unpacked normal Mario Stadium (USA revision 0). `wall` follows geometry/RELEASE.md.
- A stock wall without the backdrop returns the stock bytes unchanged.
- The wall is built first and the backdrop second, so the wall writer never sees the new scenery.
- The finished file may not exceed chicago.LIMIT. The backdrop leaves room for one raised side wall, not both.
- The caller still has to check the packed size, update the size entries and hide the sea, boat and palms in the prop file.
"""
from hashlib import sha256
from pathlib import Path
import sys

sys.dont_write_bytecode = True
sys.path.insert(0, str(Path(__file__).resolve().parent))
import chicago as c   # noqa: E402
import geometry as g   # noqa: E402
import release as r   # noqa: E402

NOT_CHECKED = ("packed size", "size entries in main.dol and the game modules", "prop file", "look and play in the game")


class SceneryError(r.ReleaseError):
    """A combination this module refuses, in words for the user."""


def digest(data):
    return sha256(data).hexdigest()


def check_inputs(stock, wall, chicago_enabled):
    """The checked wall settings. Types are exact, so True is not a number and 1 is not a switch."""
    if type(chicago_enabled) is not bool:
        raise SceneryError("The Chicago setting must be true or false.")
    wall = r.check_wall(wall)
    if type(stock) is not bytes:
        raise SceneryError("The stadium must be given as bytes.")
    if digest(stock) != r.STOCK:
        raise SceneryError("This is not the stock Mario Stadium (USA revision 0).")
    return wall


# ---- Building --------------------------------------------------------------------------------------------
def build(stock, keys, chicago_enabled):
    """(wall alone, backdrop alone, finished file). A part that is not wanted is None. Nothing is checked here
    except what the two writers refuse themselves and the size."""
    walled = city = None
    try:
        if keys:
            park = g.Stadium(stock)
            g.edit(park, keys)
            walled = park.bytes()
        if chicago_enabled:
            city = c.build(stock)[0]
        result = c.build(walled)[0] if keys and chicago_enabled else walled or city or stock
    except g.Unsupported as e:
        raise SceneryError("This park cannot be built: %s." % e) from None
    if len(result) > c.LIMIT:
        raise SceneryError("This park cannot be built: the result is %d bytes, %d over the limit." % (
            len(result), len(result) - c.LIMIT))
    return walled, city, result


# ---- Checking --------------------------------------------------------------------------------------------
def same_backdrop(city, result):
    """Whether the added model, layout and pictures equal those of the backdrop built on its own. geometry.verify_edit
    ignores all corner positions, so it would miss a moved building."""
    a, b = g.Stadium(city), g.Stadium(result)
    old, new = a.models[-1], b.models[-1]
    parts = c.sections(city), c.sections(result)
    return (len(a.models) == len(b.models) and all(parts[0].get(i) == parts[1].get(i) for i in (0, 5))
            and (old.raw, old.unit, old.bounds, old.triangles, old.move)
            == (new.raw, new.unit, new.bounds, new.triangles, new.move))


def check_both(walled, city, result, keys, views=True):
    """Compare a combined file with each part on its own. Returns a list of (check, passed)."""
    return [
        *(("backdrop added to the wall: " + title, ok) for title, ok, _ in c.verify(walled, result, views)),
        *(("wall added to the backdrop: " + title, ok) for title, ok, _ in g.verify_edit(city, result, keys)[0]),
        ("collision is byte-identical to the wall on its own", c.sections(result)[2] == c.sections(walled)[2]),
        ("the backdrop is identical to the one on its own", same_backdrop(city, result)),
        ("the solid wall stands where the settings ask", r.in_place(g.Stadium(result), keys)),
    ]


def add_backdrop(stock, walled):
    """(bytes, report) for the backdrop on top of a wall that already passed its own checks. `stock` is the original park."""
    if digest(stock) != r.STOCK:
        raise SceneryError("This is not the stock Mario Stadium (USA revision 0).")
    try:
        city, result = c.build(stock)[0], c.build(walled)[0]
    except g.Unsupported as e:
        raise SceneryError("This park cannot be built: %s." % e) from None
    if len(result) > c.LIMIT:
        raise SceneryError("The wall and the Chicago backdrop do not fit together: the result is %d bytes over the limit. "
                           "Use the original backdrop, or change fewer points." % (len(result) - c.LIMIT))
    checks = [*((title, ok) for title, ok, _ in c.verify(walled, result)),
              ("collision is byte-identical to the wall on its own", c.sections(result)[2] == c.sections(walled)[2]),
              ("the backdrop is identical to the one on its own", same_backdrop(city, result)),
              ("the finished file reads back to the same bytes", g.Stadium(result).bytes() == result)]
    failed = [title for title, ok in checks if not ok]
    if failed:
        raise SceneryError("The park is not safe. Failed: %s." % "; ".join(failed))
    return result, {"passed": True, "checks": [title for title, _ in checks], "stadiumSha256": digest(result),
                    "stadiumBytes": len(result), "bytesSpare": c.LIMIT - len(result)}


def compose(stock, wall, chicago_enabled):
    """(stadium bytes, report). The report holds only settings, sizes, hashes and check names, and fits in JSON."""
    wall = check_inputs(stock, wall, chicago_enabled)
    keys = r.wall_keys(wall)
    walled, city, result = build(stock, keys, chicago_enabled)

    checks, wall_counts = [], {}
    if keys:
        alone = r.analyze(stock, wall)      # raises unless the wall passes on its own
        checks += [("wall: " + title, True) for title in alone["validation"]["checks"]]
        checks.append(("wall: rebuilt to the same bytes", alone["geometrySha256"] == digest(walled)))
        wall_counts = {k: alone["counts"][k] for k in ("collisionGroupsChanged", "collisionTrianglesAdded",
                                                      "drawnCornersMoved")}
    if keys and chicago_enabled:
        checks += check_both(walled, city, result, keys)
    elif chicago_enabled:
        checks += [("backdrop: " + title, ok) for title, ok, _ in c.verify(stock, result)]
    checks.append(("the finished file reads back to the same bytes", g.Stadium(result).bytes() == result))
    failed = [title for title, ok in checks if not ok]
    if failed:
        raise SceneryError("The park is not safe. Failed: %s." % "; ".join(failed))

    return result, {
        "park": "mario-stadium",
        "use": "offline-private-experiment-only",
        "wall": wall,
        "chicago": chicago_enabled,
        "changed": result != stock,
        "validation": {"passed": True, "checks": [title for title, _ in checks], "notChecked": list(NOT_CHECKED)},
        "stockSha256": digest(stock),
        "stadiumSha256": digest(result),
        "aloneSha256": {"wall": digest(walled) if keys else None, "chicago": digest(city) if chicago_enabled else None},
        "counts": {"stadiumBytes": len(result), "bytesAdded": len(result) - len(stock), "byteLimit": c.LIMIT,
                   "bytesSpare": c.LIMIT - len(result), **wall_counts},
    }
