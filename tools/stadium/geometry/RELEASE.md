# Checking a park release's wall

`release.py` reads a `*.park-release.json` file, builds its Mario Stadium wall in memory and checks the finished bytes.
It saves nothing and never prints game data.

**Offline research only.** A pass does not make a wall eligible for Front Office, installing, NetPlay or gameplay export.

## Run it

From `tools/stadium`. `DISC` is your clean USA revision 0 ISO or extracted folder.

```
python3 geometry/release.py DISC RELEASE.json
python3 geometry/test_release.py                   # no game needed
MSSB_DISC=DISC python3 geometry/test_release.py    # also builds real walls
```

## Wall settings

Whole numbers, in tenths of a game unit.

| Setting | Range | Stock | Meaning |
|---|---|---|---|
| `left` | 40 to 80 | 40 | Height of the left field wall |
| `center` | 0 to 40 | 0 | How far center field moves in |
| `right` | 40 to 80 | 40 | Height of the right field wall |
| `bend` | 0 to 40 | 0 | How far the bend in right field moves in |

| Studied wall | Settings, others stock |
|---|---|
| `tall-left` | `left` 75 |
| `angled-right` | `right` 65, `bend` 30 |
| `short-center` | `center` 40 |

These three give exactly the keys in `geometry.py`. Other values use the same positions along the wall.

**Combining:** `center` and `bend` both move part of right-center, so their distances are added there. The total may not
pass 4 units, which means `0.431 x center + bend` must be at most 40. For example, `center` 40 with `bend` 30 is refused.
A combination within the limits must still pass every check on the finished bytes.

## Result

Success prints one line of JSON and exits with 0:

| Field | Meaning |
|---|---|
| `releaseSha256` | SHA256 of the release file's exact bytes, spaces and line breaks included |
| `park`, `use` | Always `mario-stadium` and `offline-research-only` |
| `wall` | The four settings |
| `validation` | `passed` is always `true` here, with the names of the `checks` |
| `stockSha256`, `geometrySha256` | The unpacked stadium file before and after. The same settings give the same result |
| `counts` | File size, bytes and collision triangles added, collision groups changed, drawn corners moved |

Anything else prints a reason on the error stream, prints no JSON and exits with an error.

## Refused

- Missing, extra or repeated fields, wrong types, values out of range, or a file over 32 MiB.
- A stock wall, any hazard change, or any other park.
- A disc whose Mario Stadium is not the stock file.
- Any failed check from `geometry.verify_edit`, or a solid wall that is not where the settings put it.

Only the project's outer fields are checked here. The park editor checks its surfaces and pictures.
