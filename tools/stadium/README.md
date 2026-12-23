# Park Editor

Change the pictures of any park, from one banner to the whole look. See it in 3D and in your own game, and export
a texture pack for Project Rio 2.3.0. It works offline and only reads your game.

1. Start `mssb-park-editor` and choose your clean USA ISO or extracted disc folder.
2. Pick a park and a surface, then drop in a PNG. Adjust its size and position.
3. **Save design** keeps a small `.park.json` you can share. It holds your pictures and no game data.
   **Sample parks** opens a finished design to start from: Moonlight Park (Mario Stadium) or Ivy Lane Grounds (Peach Garden).
4. **Export pack** creates a new folder. Put it in Rio's texture packs and turn it on in the Texture
   Pack Manager, above any stadium theme. Turn it off to get the original park back.

Each player sees the packs on their own computer, so both players need the same pack to see the same art.

Use [League parks](docs/LEAGUE_PARKS.md) to approve a design for a scheduled game. Give both
streamers one private game file. Build the pack on each computer and compare the checks.
See [Verification](docs/PARK_TESTS.md) for the tested configurations and limits.

| Park | Surfaces | Examples |
|---|---|---|
| Mario Stadium | 31 | Grass, dirt, mowing pattern, outfield wall, bunting, seats, roofs, scoreboard, emblem, clouds, sky colour, night sky |
| Bowser Castle | 15 | Floor, paving, outfield wall, gates, towers, hills, storm clouds, sky colour |
| Wario Palace | 17 | Sand, mound, wall, banners, flags, sign, domes, city, sky |
| Yoshi Park | 11 | Grass, grass mark, fences, house, windmill, sea, sky |
| Peach Garden | 18 | Grass, clay, hedges, garden wall, pennants, castle, emblem, portrait, sky |
| DK Jungle | 14 | Grass, dirt, river, earth walls, signs, planks, temple, rocks, jungle, sky colour |
| Toy Field (minigame, not for the league) | 8 | Plastic, panels, posts, sky |

[Every picture in every park](docs/PICTURES.md) says what each one covers, what shares it and why some cannot be changed.

**Walls, grass and skies repeat their picture.** Drop in a tile whose edges meet, or pick one plain colour. The window warns when a picture
repeats or is shared with another place. A new grass or dirt also redraws the ragged edge between them.

**See it in the game** opens your own Project Rio with your own disc, plays a short computer demo in the park and brings back real pictures from set
cameras, original and edited side by side. It is optional. It uses an empty temporary Rio folder and never your profile. It has no account
and Rio's own web requests are sent to a closed port, so it stays offline. A visit takes about half a minute and needs up to 100 MB for a moment.
It was tested on Linux only.

League exports change pictures only. Collision, hazards, stats and stadium IDs stay the same.
To change the outfield wall of a park, open the [Offline Workshop](docs/WORKSHOP.md) with `python3 geometry/window.py`,
pick the park and edit its [wall](docs/WALLS.md). The workshop also builds Mario Stadium studies saved in **Field layout**,
tests a backdrop and checks a hazard plan. The [geometry checker](geometry/RELEASE.md)
still works without writing a game. Keep modified games and hazard pages out of NetPlay and league play.

A changed wall and changed pictures can go together: [how](docs/WALLS_AND_PICTURES.md).

## Pictures from the command line

```
mssb-park-editor photograph GAME RIO DESIGN.park.json NEW_FOLDER            # the design, from every set camera
mssb-park-editor photograph GAME RIO mario-stadium NEW_FOLDER --night       # the original park at night
```

`RIO` is the program you normally start: `ProjectRio.exe`, `Project Rio.app` or the Linux AppImage. The code that moves the camera is in
`src/tour.s`. It runs only in the temporary folder.

## Build and test

Run from `tools/stadium`:

```
cargo build --release
cargo test
MSSB_DISC=/path/to/disc cargo test -- --include-ignored
node --test tests/layout.test.mjs
MSSB_DISC=disc PLAYWRIGHT=node_modules/playwright PARK_EDITOR=target/release/mssb-park-editor node tests/window.mjs
```

`python3 audit.py DISC` searches the whole disc for other copies of the editable pictures. How the parks work,
and what bigger changes would take, is in [docs/TECHNICAL_MAP.md](docs/TECHNICAL_MAP.md).

The league side of a park release (League Desk) is not in this branch yet, so the steps that need it cannot be followed here.
The editor uses files from `../clonemaker`, so keep both folders.
