# Park Editor

Change the pictures of any park, from one banner to the whole look, and change its outfield wall. See it in 3D and in your own
game. It is one program, works offline, needs nothing else installed, and only reads your game.

The two buttons at the top choose what you work on:

- **Pictures** makes a texture pack for Project Rio 2.3.0. A pack of your own art is safe to share and can be approved for league games.
- **Walls** makes a private second copy of your game with a different outfield wall. It is for offline games only.

## Pictures

1. Start `mssb-park-editor` and choose your clean USA ISO or extracted disc folder.
2. Pick a park and a surface, then drop in a PNG. Adjust its size and position.
3. **Save design** keeps a small `.park.json` with your pictures. With your own art in it, you can share it.
   **Sample parks** opens a finished design to start from: Moonlight Park (Mario Stadium) or Ivy Lane Grounds (Peach Garden).
4. **Export pack** creates a new folder. Put it in Rio's texture packs and turn it on in the Texture
   Pack Manager, above any stadium theme. Turn it off to get the original park back.

### Edit the original pictures

- **Save original** saves the game's own picture of a surface as a PNG: its real size, colours and transparency, the way round you see it in the
  park. **Original pictures** at the top saves every surface of the park into a new folder. The files are named after their surface, like `dk-grass.original.png`.
- Edit a file in Photoshop or any other program, keep its shape, and drop it on its surface. **Bring edited files back** takes many at once and
  skips the unchanged ones. The name tells the editor to lay it exactly where the original lies. With another name, tick **Same layout as the original**.
- A larger version gives more detail, up to 2, 4 or 8 times the original, depending on the surface.
- An unchanged original comes back exactly, on all 114 surfaces. It is left out of the pack. An edited one can reach further where the game has more than one picture, and
  the window says so there: Mario Stadium's dirt and wall, Yoshi Park's grass and Peach Garden's path edging use one picture for all, and an edited grass or dirt in Mario Stadium redraws the ragged edge.
- **The originals are the game's art, for your own use.** A design or pack made from them holds the game's art too, so it is not one to share. The export says which pictures that concerns.

## Walls

1. Pick a park and choose **Walls**. **Start from** has the original wall and a few examples.
2. Drag a point in the two drawings, or type its height and how far it moves toward home. The limits and their reasons are beside it.
   With the keyboard, Left and Right pick a point and Up and Down move it. Page Up and Page Down take bigger steps.
3. The 3D view shows the real changed park with your own pictures on it. The box at the bottom right runs the full check after every change.
4. **Save wall** keeps a small `.park-walls.json` with your changes and no game data.
5. **Build private copy** writes the game into a new folder. It needs about 1.5 GB and often takes less than a minute.

A wall in Mario Stadium also applies with Rio's **Night Mario Stadium** option. It also changes the Bob-omb Derby minigame, because that minigame uses the night park.
Start night games from the game's menus. A game started from a HUD file loads the day park, even with the night option on.

Never share the copy: it is your game. Keep it out of NetPlay, ranked play and league games. **Compare copies** checks that a friend
who built the same wall has exactly the same game. Six of the seven parks can change. Limits, checks and results: [Walls](docs/WALLS.md).

## Playing together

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
While a wall is changed, the program refuses to share the park with a league and says why.

Two older studies still need Python: the Chicago backdrop and the hazard plans, in the [Offline Workshop](docs/WORKSHOP.md). The
[geometry checker](geometry/RELEASE.md) still works without writing a game. Keep modified games and hazard pages out of NetPlay and league play.

A changed wall and changed pictures can go together: [how](docs/WALLS_AND_PICTURES.md).

## Let an agent do it

An AI agent such as Claude can use Park Editor for you. It draws the pictures, sees the park from every camera without an emulator, checks the design and
exports the pack. It can also save the original pictures for you. In Claude Code, on Windows:

```
claude mcp add park-editor -- "C:\Tools\mssb-park-editor.exe" mcp --game "D:\Games\your game.iso"
```

Then ask, for example: *Make Yoshi Park a snowy park, show me pictures, and export the pack.* [AGENTS.md](AGENTS.md) has the setup for Claude Desktop, other
programs, Linux and Mac, and everything an agent must know. An agent without MCP can use `mssb-park-editor call`, and `mssb-park-editor agent-guide` prints the guide.

Everything it makes goes to the folder `MSSB Park Editor` in your own folder. It never changes your game and never replaces a pack. It must ask before it makes a
private game copy or opens Project Rio. Pictures of the park show your game, so decide yourself where they go.

## Pictures from the command line

```
mssb-park-editor photograph GAME RIO DESIGN.park.json NEW_FOLDER            # the design, from every set camera
mssb-park-editor photograph GAME RIO mario-stadium NEW_FOLDER --night       # the original park at night
```

`RIO` is the program you normally start: `ProjectRio.exe`, `Project Rio.app` or the Linux AppImage. The code that moves the camera is in
`src/tour.s`. It runs only in the temporary folder.

## Walls from the command line

```
mssb-park-editor walls parks                                        # every park and why
mssb-park-editor walls show yoshi-park                              # points, limits, reasons, examples
mssb-park-editor walls check GAME --park yoshi-park 4:top=8 4:in=2
mssb-park-editor walls check GAME MY.park-walls.json
mssb-park-editor walls build GAME.iso NEW_FOLDER MY.park-walls.json
mssb-park-editor walls compare MY_FOLDER THEIR.Park.check.json
```

## Build and test

Run from `tools/stadium`:

```
cargo build --release
cargo test
python3 geometry/wall_cases.py /path/to/disc NEW.json                       # once, 8 minutes: the Python answers for the walls
MSSB_DISC=/path/to/disc WALL_CASES=NEW.json cargo test -- --include-ignored
node --test tests/*.test.mjs
MSSB_DISC=disc PLAYWRIGHT=node_modules/playwright PARK_EDITOR=target/release/mssb-park-editor node tests/window.mjs
MCP_CLIENT=clients PARK_EDITOR=target/release/mssb-park-editor node tests/mcp.mjs     # see docs/PARK_TESTS.md
```

`python3 audit.py DISC` searches the whole disc for other copies of the editable pictures. How the parks work,
and what bigger changes would take, is in [docs/TECHNICAL_MAP.md](docs/TECHNICAL_MAP.md).

The league side of a park release (Front Office) is not in this branch yet, so the steps that need it cannot be followed here.
The editor uses files from `../clonemaker`, so keep both folders.
