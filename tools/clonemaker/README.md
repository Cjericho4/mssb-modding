# MSSB Clone Maker

Put copies of one character on other characters' slots in **Mario Superstar Baseball**: a blue,
green, purple and yellow Mario on the four Toad colors, a Luigi wearing your own painted
textures, a Mario who moves like Luigi, and so on.

Each clone gets the character's look, voice, size and (if you like) stats. The Clone Maker never
changes your original game. It saves a new `.iso` next to it.

> **Beta.** Clones of Mario, Peach, King Boo, DK, Bowser, Boo and Dry Bones, and games mixing several of them, have been
> played in Project Rio; other characters are still being tested. See [Known issues](#known-issues), and use **Report a problem or an idea** in the app to tell us
> what you find.

**Contents**
[What you need](#what-you-need) ·
[1. Get the app](#1-get-the-app) ·
[2. Choose your game](#2-choose-your-game) ·
[Finding your way around](#finding-your-way-around) ·
[3. Set up your clones](#3-set-up-your-clones) ·
[4. Create the game](#4-create-the-game) ·
[5. Play it](#5-play-it) ·
[Clones of several characters](#clones-of-several-characters) ·
[Your own textures](#your-own-textures) ·
[Animations from another character](#animations-from-another-character) ·
[Open a character in Blender](#open-a-character-in-blender) ·
[Options for the new game](#options-for-the-new-game) ·
[Known issues](#known-issues) ·
[Troubleshooting](#troubleshooting) ·
[Feedback](#feedback)

## What you need

Game Plan and Tournament Mode can exchange team sheets using only the app. To build and play a game, you need:

- Your own copy of **Mario Superstar Baseball (USA)** as an `.iso` file (game ID GYQE01).
- **Project Rio** or **Dolphin** to play it.
- About **3.5 GB of free disk space** while the new game is being made (it ends up using 1.5 GB).

## 1. Get the app

1. Open the **[latest release](https://github.com/Cjericho4/mssb-modding/releases/latest)**
   (no GitHub account needed).
2. Under **Assets**, download:
   - **Windows:** `MSSB-Clone-Maker.exe`. Put it anywhere (the Desktop is fine) and double-click it.
     Nothing to install. If Windows blocks it, see [Troubleshooting](#troubleshooting).
   - **Mac:** `MSSB-Clone-Maker-Mac.zip`. Double-click the zip to get **MSSB Clone Maker.app**.
     The first time, macOS blocks it because the app isn't signed with a paid Apple account:
     double-click it, click **Done**, then go to **System Settings → Privacy & Security** and click
     **Open Anyway**.
3. When a newer version is out, a **Get version …** button appears at the top of the app. Click it to
   open the download page. The version you have stands beside the app's name.

## 2. Choose your game

Click **Choose your game** and pick your Mario Superstar Baseball `.iso`. If you have an extracted game
folder instead, click **Use an extracted folder**. When the game can be used, the studio opens. If not, the
app says what is wrong: wrong file, not the USA version, already patched, and so on. To use a different game
later, open the **⋯** menu at the top right.

You can plan a team without a game: **Game Plan → Plan my team**.

The first time a game loads, a short tour points out each part of the screen. **Show me around** in the
**⋯** menu shows it again.

## Finding your way around

- **Your clones (left):** one line for each clone, with the character's face on its color, its name (for example
  **Blue Mario**) and who it replaces. Click a line to change that clone. **Add a Mario clone** adds one more of
  the same character, **Clone another character** starts with somebody else. The arrow hides the names. In a small
  window only the faces show. A **!** means that two clones want the same place.
- **The stage (middle):** the selected clone as it will look in the game. Drag it to turn it, or use **Front**,
  **Side**, **Back**, the arrows and **Spin** under it. **Textures** (top right) shows every texture of the
  character, original and new, at full size.
- **The panel (right):** **This clone** holds everything about the selected clone, in the order you need it.
  **Files and options** has the exports and the choices for the new game.
- **The bar (bottom):** where the new game is saved, and the button that creates it.
- **Right-click** a clone or the stage for shortcuts (remove a clone, export, turn the character, …).
- **The ⋯ menu:** tour, theme, another game, stats, **Start over…**, **Version and help**, and the page for
  problems and ideas. Start over clears every clone and choice after asking; your game is never touched.

## 3. Set up your clones

The app starts with one clone of Mario. In the panel, under **This clone**:

| Part | What it does |
|---|---|
| **Character** | Who the clone copies. Click it to see every character's face and pick somebody else. With several clones of the same character, all of them change together and keep their colors. |
| **Look: New color** | One of the swatches, or the rainbow one for any color (only its hue is used; the light and dark shading comes from the original). On a Mac the rainbow swatch may need a double-click. |
| **Parts that change color** | The character's own colors, each with a small swatch. The main one is ticked: Mario's red, Luigi's green, Peach's pink dress, Donkey Kong's brown fur, a Koopa's shell and so on. Tick more to change them too (for example Mario's blue overalls). Skin and eyes never change, and the baseball glove keeps its leather color (only bits of the character on it, like Yoshi's green, follow). The same for all clones of one character. |
| **Light and shadow** | How closely the new color follows the original's light and dark areas. Towards **Like the original** keeps more of the shading; towards **Flat, bright** is brighter and flatter. The same for every clone. |
| **Look: My own textures** | Uses pictures you painted instead of a color. See [Your own textures](#your-own-textures). **New color** takes them off again. |
| **Takes the place of** | Which character the clone replaces in the new game. The window shows good choices first: the extra colors of Toad, Shy Guy, Koopa, Magikoopa and others. With these the team screen stays exactly as it was. You can also replace anybody else, for example Luigi. |
| **Moves and stats** | Another character's moves (see [Animations from another character](#animations-from-another-character)) and [the clone's own stats](#edit-one-clones-stats). Most people leave these alone. |

Add more clones with **Add a Mario clone** on the left: for example four Marios in the places of the four
extra Toad colors.

## 4. Create the game

The new game is saved next to your original as `… - Clones.iso`. The bar at the bottom shows where;
**Change…** picks another place. Click **Create the new game**. It usually takes about a minute, mostly copying
the 1.4 GB game. The bar shows each stage, and **Cancel** stops it and cleans up. Your own game is only read.
When it is done, **Show the file** opens the folder with the new game.

The log of every step is saved as `… - Clones.log` next to the new game: attach that file if you report a
problem. You can also read it under **Files and options → Show the log**.

## 5. Play it

**In Project Rio or Dolphin:** **File → Open…** and pick the new `.iso`, or add its folder to your
game list (**Config → Paths → Add…**). Keep your original `.iso` too; the new one is a separate game.

**Picking the clones:**

- **Extra Toad colors (the default):** on the team screen, point at **Toad** and press **L** (the game shows
  **Change Color**). Each press shows the next Toad's name above the stats; the picture on the square
  stays the red Toad. Stop at your clone's name and press **A**. The same goes for other families:
  point at Shy Guy and press **L** if you used Shy Guy slots, and so on.
  The game allows one Toad per team, whatever its color. For more clones on one team, give each clone a
  slot from a different family, turn on Rio's **Duplicate Characters** code, or
  [plan both teams in Game Plan](#save-two-teams-for-project-rio).
- **A main character such as Luigi:** pick Luigi as usual. He plays as your clone.

With [the character's name in menus](#options-for-the-new-game) on (the default), the Toads you replaced show the
cloned character's name and a picture in the clone's color, and the announcer uses that name.

## Clones of several characters

One game can hold clones of more than one character, for example two Mario recolors on the Toad
colors and a green Bowser on a Shy Guy slot.

1. Set up the first character's clones as usual.
2. Click **Clone another character** on the left and pick who it copies. The new clone starts on a free place.
3. Each character works like the first: its own parts to recolor, clones, textures and exports. To remove a
   character and its clones, use **Remove … and its clones** under **Files and options**, or right-click one of
   its clones.

A slot can only be used once in the whole game, and a character you clone can't also be replaced.
Characters that another clone already replaces are marked **In use** and can't be picked.
The [options for the new game](#options-for-the-new-game) apply to every character.

## Edit one clone's stats

1. Select the clone on the left.
2. Open **Moves and stats → See stats…** to see the current values. Stat editing is locked when Clone Maker starts.
3. Keep the default stats for normal play. In-game testing of custom stats is limited. Undisclosed changes can give one player an unfair advantage.
4. If both players intend to use custom stats, read the warning, check the acknowledgement and choose **Enable stat editing for this session**.
5. Enter the values you want to change and select **Apply**.
6. Click **Create the new game**.

Each blank field inherits its value from the source character or the replaced slot.
Use the stats checkbox under **Files and options** to select that baseline.

Use **0–140** for throwing arm, **110–223** for fastball speed, and **110–235** for curveball speed.
Star Player adds 50 to several other stats. Use **0–205** for slap and charge contact, slap and charge power, bunt contact, running speed, cursed ball strength, curve and curve control.
Star Player adds 50 to throwing arm and 20 to each pitch speed, so these limits keep every boosted value within 255.
A clone can be made a Star Player only if the character whose slot it takes can be one in your save. The unlock follows the slot, not the source character.
If an older team sheet exceeds a limit, open the named batter’s stats and correct the value before building.

Each clone keeps its own overrides, including clones with painted textures.
For **Magical Catch**, choose **Inherit**, **On** or **Off**. The ability stays with the clone when you change its field position.
The four display bars control the menu. Edit the corresponding gameplay fields to change play.
Use **Reset all** and **Apply** to clear overrides for the selected clone.

## Save two teams for Project Rio

### Send your team to a tournament organizer

1. Open **Game Plan** and choose **Plan my team**. Pick characters in batting order or drop them onto field positions.
2. Click a player's name in the lineup or on the field to edit it. Both views update together.
3. To give a player a custom look, select their portrait. Under **Own textures**, choose **My textures…** and open your painted Studio folder. Use **Add PNGs…** to add individual pictures. Click a thumbnail to see the full picture.
4. Choose **Export team…**, name your team in the save dialog, and send the resulting `.team.json` file to the organizer.

You can export an unfinished lineup. The file contains only the selected team’s character choices, batting order, positions, names, captain and superstar choices, optional stat edits, and custom texture pixels. Each player supplies their own original game when it is time to build.

### Add a player's team to a matchup

1. Open **Tournament Mode** and choose **Away** or **Home**.
2. Choose **Import team into Away…** or **Import team into Home…**. Open the player's `.team.json` file.
3. If the selected side already has a team, review the replacement prompt. The other side keeps its lineup.
4. To reuse an imported team later, choose it from **Team library** and load it into either side.

For a file that contains both lineups, choose **Matchup files → Import matchup…**.

### Set up league players

Use [Leagues](docs/matchup/seasons.md) to save clubs, trade players, schedule games and record season stats.

1. Open **League setup** in Game Plan. Enter the public team name, abbreviation, uniform ID and colors.
2. Choose **Create league IDs** once per team. Export the team. Use this version 2 sheet for future games.
3. Select a player. Open the league settings. Enter an optional jersey number. Choose **Save league settings** before you change players.
4. Keep the player ID when you change a name, character or batting order. For a transfer, copy the ID to the new team and remove the player from the old team. For a replacement, remove the old player first.
5. Export each updated team. Build the matchup. Review the 18-player preview.
6. Give both players the same `Players.league.json`. Give the broadcaster only the contents of `Broadcast`.
7. Use [the league weekend guide](docs/matchup/league-weekend.md) to verify each player build and run the series.

For the Rio duplicate draft, select **Include native draft package** during the review.
Use the [native draft guide](docs/matchup/native-dk.md) for painted textures on all 54 characters or automatic jerseys on eight characters.
Select **Launch in Rio** after verification. Check the fingerprint on both computers.
Clone Maker builds and checks the local models on each computer.

Colors and numbers also appear on the field when you enable fitted jerseys.
See the [custom league architecture and acceptance plan](docs/matchup/architecture.md).
Two original sheets still work together. They do not produce a manifest.
See the [manifest specification](docs/matchup/README.md) for the file format and live tracking limits.
Try the [18-player DK demonstration](docs/matchup/showcase/README.md) with the sample matchup.

### Fit numbered jerseys

Use Luigi, DK, Daisy, Toadette, Blue Toad, King Boo, Petey Piranha or Dixie Kong.

1. Select a player in a league lineup. Open **Team uniforms**.
2. Save a copy of any painted artwork. Remove the team and player textures for the selected character.
3. Select **Fit numbered jerseys** for that character. Repeat for each character and team.
4. Open **League** for each fitted player. Enter one to three digits. Select **Save league settings**. Use a different number for each teammate.
5. Export the team. Build the matchup with the same version of Clone Maker on both computers.

The home shirt is white. The away shirt is gray. The team colors set the trim.
Light primary colors use dark numbers. Leading zeros stay on the shirt.
Each fitted player uses a separate game slot. The original character stays available.
Other characters keep their existing textures. You can still edit each player's stats.

Use the [numbered matchup](docs/matchup/showcase/DK-jerseys.matchup.json) to check the result.
Check the pitcher and shortstop after a hit. Look for 34 and 13.
The batting camera can hide part of the number.
See [the fitting and verification steps](docs/matchup/showcase/README.md#verify-the-fitted-models).

### Set up team uniforms

1. Export a texture folder from Studio for each character on the team.
2. Paint the uniform in the exported PNGs. Keep the names and dimensions.
3. Select a league player in Game Plan. Open **Team uniforms**.
4. Select **Both sides** to use a folder for every copy of this character.
5. To change a texture for one side, choose a **Home** or **Away** folder.
6. To change a texture for one player, select **Own textures** for that player.
7. Export the team once. Both kits travel with the team file.

Clone Maker applies the shared folder first. The matching side replaces files
with the same name. The player folder takes priority over both. Each character
uses its own texture layout. Repeat the setup for each different character.
A player override replaces the complete picture. Include the jersey in that
picture if the jersey and player details share a texture.

The team file stores each folder once. The 16 MiB and 16 megapixel team
limits include both kits and all player textures. Use the same version of
Clone Maker on both computers.

### Play a standard matchup in Project Rio

For a league game, follow the [league weekend guide](docs/matchup/league-weekend.md).

1. Fill all nine spots on each side, choose a captain for each team, and enter both Rio lobby names.
2. Save the matchup under **Matchup files** and share it. On each computer, use **Build tournament matchup…** with the same clean USA ISO.
3. Open **Game Plan → Open finished-game roster…**. Choose the built `matchup.iso`, select **Load matchup…**, and open the generated `hud.json`.
4. Compare the matchup IDs. Close Rio. Choose **Use in Rio…** and select the **HudFiles** folder on each computer. Clone Maker backs up the previous HUD there.
5. Have both players join a private **No Game Mode** lobby in Project Rio 2.2.0. Assign controller ports before enabling **Fast Reset**. If the ports change, turn Fast Reset off and on again.

After the host starts the game, both players press their mapped GameCube **A** button through the pregame menus. Rio loads the saved batting orders and positions even if the draft screen shows other players.

Check that Rio updates its HUD after the first pitch. A starting lineup alone does not confirm live tracking. Keep the portable matchup file to reuse both starting lineups.

## Your own textures

Paint a character any way you like instead of picking a color.

1. Under **Look**, click **My own textures**, then **Save the textures…**, and pick a place to save.
   The app makes a folder (for example *Mario textures*) with one PNG picture per texture and a
   `README.txt`. Each export gets a new folder. A second Mario export goes into *Mario textures (2)*, so you can keep painting the first kit.
2. Paint over the pictures in any paint program. **Keep each picture's size and file name.**
   To leave a texture as it was, don't change its picture (or delete it).
3. Click **Choose the folder…** and pick that folder. The stage shows your textures.
   A clone with its own textures gets no color
   change, so everything you didn't paint keeps the original colors.

If a picture has the wrong size or name, the app says which one before it makes the game.

## Animations from another character

**Moves like**, under **Moves and stats**, makes the clone move like someone else, for example
Mario with Luigi's animations.

- The selected animations supply the starting frames for slides and the release frame for overhand throws.
- The list only offers characters whose skeleton fits the clone.
- Characters at the top fit exactly.
- Characters under **May look odd: some bones differ** fit with a few bones that don't line up; hover over the
  dropdown to see which. They work, but some moves can look **glitchy** (limbs bending oddly for a
  moment). Mario with Luigi's animations plays fine but isn't perfect.
- **Not well tested yet:** borrowed animations may change the clone's hitboxes (how it swings,
  fields and catches), not just how it looks.
- Leave it on the character's own animations if you only want a new look.

## Open a character in Blender

Look at any character's model, skeleton and animations in [Blender](https://www.blender.org/)
(3.6 or newer), for example to study a move up close.

1. Choose your game, then click **Save the 3D model…** under **Files and options**.
2. Pick the **Character**; it starts with the one you're cloning. Leave **With all animations** ticked
   for every batting, running, fielding and pitching move (about 115), or untick it for just the
   normal swing (a much smaller file).
3. Click **Save as…** and choose where to save the `.gltf` file. It takes a second or two.

Then, in Blender:

1. **File > Import > glTF 2.0**, and pick the file.
2. Blender plays only the first animation (`t2_s00_id75_BatterIdle`). To pick another: select the
   skeleton, enter **Pose Mode**, set a Dope Sheet panel to **Action Editor**, click the browse
   icon left of the action name and choose one. Names start with `t2` (batting), `t3` (running),
   `t4` (fielding), `t5` (pitching) or `t15` (extras).
3. The normal swing (`t2_s02_id77_BatterSwingBat`) is only **6 frames**: set the timeline end to 6,
   or step through it with the arrow keys.

Each part shows its main texture; see-through parts of a texture show as a gray checkerboard.
The file contains the game's models and textures: **keep it to yourself**, don't share or upload
it.

## Options for the new game

Click **Options** in the bar at the bottom, or **Files and options** at the top of the panel. You normally don't
need these. They apply to every clone in the game; with several characters, each clone follows the character it copies.

- **Menus, scoreboard and announcer show clones as … (recommended):** the roster screen, select grid, lineup and
  in-match card show the cloned character's name and a picture in the clone's color, and the announcer says that
  name. Untick it if a menu shows something odd; clones then keep the replaced character's name and picture in
  menus. The player card follows that choice. The field effects still follow the character you cloned.
  - **Keep the color of the replaced character's name box:** off by default. On the roster screen a color
    variant's name sits on a colored box; normally a clone's box takes the color closest to the clone's (red,
    blue, yellow, green or purple). Tick it to keep the replaced character's box color, for example Purple Toad's
    purple.
- **Clones play with …'s stats:** on by default. Untick to keep the replaced character's stats. Changing stats has
  to be allowed first.
- **Keep the working folder:** for troubleshooting only.

The **theme** is in the **⋯** menu: **Night** (dark, the default), **Honey** (dark, honey gold), **Ballpark** (dark,
grass and clay), **Light** or **Strawberry milk** (light, cream and pink).

## Known issues

- **Moves marked "some bones differ" can look glitchy** in a few moves.
- **Some recolors have rough spots**, especially on Donkey Kong and Peach (small areas that keep
  the old color or change when they shouldn't). For Peach, tick both **Pink (dress)** and
  **Dark pink (dress)**: part of her dress is the darker pink, so with only the first ticked a
  pink patch stays ([#16](https://github.com/Cjericho4/mssb-modding/issues/16)).
- **On the select screen, the big 3D character behind the team shows the cloned character in
  its own colors**, not the clone's color (those menu models can't be recolored yet).
- When Petey replaces Luigi, Exhibition uses Luigi’s 3D model on the captain selection screen. The name, portrait and voice belong to Petey. Petey appears on the field.
- Project Rio’s stat files name a clone after the slot it uses. A Mario clone on the Blue Toad slot is listed as **Toad(B)**.
- In-game testing covers a subset of characters. Custom stats are experimental. Keep the default stats for normal play.
- The paired-team workflow targets private **No Game Mode** play. Ranked modes expect the original game.
  A live Rio 2.2.0 test verified all 18 lineup slots and positions on Mac and Linux.
  Both players saw the blue and green Mario clones. Both games loaded each clone's running speed, running bar and handedness.

## Troubleshooting

- **"This is a compressed .rvz file"**: the app needs a plain `.iso`. In Dolphin or Rio, right-click
  the game in the list → **Convert File…** → Format **ISO** → **Convert…**, then choose the new
  `.iso`. `.nkit`, `.gcz` and `.wbfs` files are converted the same way.
- **"already been patched"**: choose your original game, not a `- Clones.iso` you made earlier.
- **"not the USA version"**: only the USA (NTSC-U) disc, game ID GYQE01, is supported.
- **"Windows protected your PC"** when starting the `.exe` (not everyone sees this): click
  **More info**, then **Run anyway**.
- **Smart App Control blocked it** (Windows 11; there's no Run anyway button): right-click the
  downloaded file → **Properties**, tick **Unblock** at the bottom, click **OK**, and open it again.
  If it is still blocked, the only other way is turning Smart App Control off (Windows Security →
  App & browser control), which Windows won't let you turn back on without resetting Windows, so
  only do that if you're sure.
- **Project Rio: the game crashes or the clones look wrong**: turn off Rio's Gecko codes for this game
  (right-click the game → **Properties** → **Gecko Codes**, untick them all).
- **Not enough disk space**: free up about 3.5 GB on the drive you save to, or click **Change…** and save to
  another drive.
- **The game won't start, or hangs on a loading screen**: first check that your *original* game still
  starts. If it doesn't, the problem is your Rio or Dolphin setup, not the clones. Then open the new
  `.iso` (not an extracted folder) and make sure no cheat or Gecko codes are on for it.
- **A clone looks like the plain character, has black or garbled textures, or a menu shows an odd
  name or picture**: untick **Menus, scoreboard and announcer show clones as …** under Files and options, make the game again, and see
  whether that changes it. Then report it (below) with the `.log` file.
- **Colors look wrong but the game runs**: tick the other parts, or pick a different color.

To undo everything, delete the `- Clones.iso`. Your original game was never changed.

## Feedback

Click **Report a problem or an idea** in the **⋯** menu, or
**[open a report on GitHub](https://github.com/Cjericho4/mssb-modding/issues/new/choose)**.
Choose **Bug report** or **Idea**. For a bug, please include:

- the lines from **⋯ → Version and help** (**Copy these lines** copies them),
- what you cloned: the character, the slots, colors, animations and whether you used your own
  textures,
- what happened and on which screen, and the `… - Clones.log` file.

Please **don't attach game files** (`.iso`, extracted files): we can't accept them.

---

Developers: the app's design is in [app/README.md](app/README.md), its commands in [API.md](API.md),
and the original Python patcher is `tools/modding/clone_character.py` (`--help` lists every option).
