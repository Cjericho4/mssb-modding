# Planning an offline hazard test

`geometry/hazard_plan.py` reads a `*.park-release.json` file with hazards set to None or More. It prints which hazard page
to choose by hand and what to check. The pages themselves are described in `slots/README.md`.

**It installs nothing.** Choosing None or More in the Park Editor, saving the release, or making a plan does not change a
game, disc, profile or code setting. The page is active only after someone follows the plan's steps and its checks pass.

**Private and offline only.** Use a separate copy of Rio and a clean disc. Not for NetPlay, Front Office or sharing.

## Run it

```
python3 geometry/hazard_plan.py RELEASE.json
python3 geometry/test_hazard_plan.py      # no game needed
```

`hazard_plan.py` uses only the Python 3.9 standard library and no other project file, so it can be packaged alone. From
Python, call `plan(release_bytes)`. It returns a dictionary or raises `PlanError`. The tests need the whole project.

The tool holds its own copy of the four parks' surfaces, in `SURFACES`. After a change to `src/catalog.rs`, `cargo test` fails and prints the new rows.

## Pages

| Park | Stadium ID | More (page 3), stock in brackets | Objects in memory on None (page 2) |
|---|---|---|---|
| Yoshi Park | 3 | 10 plants (6) | none |
| Bowser Castle | 1 | 10 Thwomps (6), 10 fireball spots (6) | 6 Thwomps, 6 fireball spots |
| Wario Palace | 2 | 5 tornado machines (2) | 2 Chain Chomps, 2 tornado machines |
| DK Jungle | 5 | 5 barrel cannons (2) | 2 barrel cannons |

On None, the game can still load hazard objects that should do nothing. So "off" does not mean a count of zero, and the
expected objects are listed apart from the planned counts.

## Plan fields

| Field | Meaning |
|---|---|
| `installed`, `verification.done` | Always `false` |
| `releaseSha256` | SHA-256 of the release file's exact bytes |
| `park`, `stadiumId`, `hazards`, `page` | What to choose. The stadium ID stays the stock one |
| `counts` | Stock count, and the planned count or `off` |
| `addedPlacements` | Where More adds hazards, in game units. Fixed: a release cannot ask for other places |
| `code` | The code file to use, and whether its hash is proven |
| `activation` | The steps, in order |
| `verification` | Every check needed, with expected values |
| `evidence` | Past runs, including failed ones, and what was not tested |
| `pictures` | Surfaces with pictures in the release. They are not part of the plan |

## Limits

- Both Yoshi Park tests checked the exact code block in the isolated profile before startup.
  Its SHA-256 is `b62f5beabbbe4ec43f9f76eee12edf448874f9ed11f9c5b433cc1db4f30027d5`.
  The tests set the page in memory. Page 3 loaded ten plants. All four extra plants reacted.
  Page 2 loaded zero plants. Both games finished three innings. The digest excludes the separate replay setting.
  The other park and page combinations have no recorded code digest. Their `testedSha256` stays `null`.
- **Most full games did not use the menu.** Those runs wrote the page number into memory. Only Yoshi Park with None
  finished a 3-inning game after the page was chosen with buttons.
- **Some runs with buttons did not pass.** `haz_birdo_more`, `haz_birdo_more2`, `haz_bowser_more` and `haz_dk_more` failed
  a hazard check, and `haz_bowser_more2` stopped with a tool error. `kit2` stopped in the menus after its first game. Runs
  with the page set in memory passed for all three parks.
- **None is less tested than More.** At Bowser Castle, Wario Palace and DK Jungle, no ball was placed at the objects that
  stay loaded.
- **Pictures** made for the normal park do not show on a hazard page. This tool checks their settings and PNG headers but
  does not decode them. The park editor does.

## Refused

- Stock hazards, because there is nothing to plan, and any changed wall.
- Any other park, including Peach Garden. It has a page 2, but the release format does not allow it.
- Missing, extra or repeated fields, wrong types, values out of range, or a file over 32 MiB.
- Pictures for another park's surface or a different texture.
