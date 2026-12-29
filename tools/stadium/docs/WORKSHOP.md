# Offline Workshop

**To change a wall, use [Walls](WALLS.md) in Park Editor.** It needs no Python. This Python workshop stays for the Chicago backdrop, the hazard plans, the older Mario Stadium studies, and as the reference that Park Editor is compared with.

Use the workshop to test a custom field in a private game. Use a clean USA revision 0 ISO (GYQE01). Keep the game and all copies on your own computer. Never distribute a game file. This build has no lobby interlock. Keep modified games and page codes out of NetPlay, ranked play and league matches.

## Pick a park and change its wall

The first tab, **Park and wall**, edits six of the seven parks. Pick a park, then a point on its wall, and change the height or the distance. The limits, the
reasons, the checks and the test results are in [Walls](WALLS.md). The rest of this page covers the older Mario Stadium studies and the other tabs.

## Build a Mario Stadium study

1. Select **Park Editor studies**. Choose the clean ISO. Reserve at least 1.6 GB on a local drive.
2. Select **Green Monster**. Leave the Chicago setting on to reproduce the combined field test.
3. Select a parent folder outside the folders that Rio scans. Use a new destination for each build.
4. Select **Build private copy**. Wait for verification. The workshop reads the new copy again.
5. Open **Private park.iso** directly in a separate offline Project Rio profile. Start an exhibition game. Choose **Mario Stadium**. The skyline and wall are in the game. A separate texture pack can change the wall color.
6. To return to stock, close the game and open the original ISO in your regular profile. Keep the modified copy outside that profile's search paths.

Park Editor makes new walls in **Walls**. An older study still opens there: its **Offline layout** button shows the study, **Save study** saves it, and **Continue in Walls** moves its shape over. To build the study itself, in the workshop, choose **Saved field layout…** or use the **Saved study** file picker. Open the resulting `.park-release.json` file. The workshop reads the wall settings. It saves the original design with the copy. It does not apply pictures from the design. Use the editor's separate artwork export for textures.

| Layout | Effect |
| --- | --- |
| Green Monster | Raise left field from 4 to 7.5 units. Keep the original foul poles. |
| Angled right | Raise right field to 6.5 units. Move the bend in by 3 units. |
| Short center | Move center field in by 4 units. |
| Stock wall | Keep the original collision. Select Chicago to change the scenery. |
| Chicago | Replace the waterfront, boat and palms with static city scenery. Check the total size after each wall edit. |

The wall sketch is a design aid. The city is a fixed backdrop for Mario Stadium. The workshop cannot place arbitrary models or add a seventh native stadium ID. The league workflow continues to accept only stock gameplay.

## What the builder checks

- Verify the clean image before reading game resources. Require the original Mario Stadium and props.
- Generate the wall from the saved settings. Check drawing and collision together. Build the backdrop independently. Compare its model, layout and pictures with the combined result. Check the final collision against the wall alone.
- Require at most 1,491,256 bytes for the unpacked stadium. Fit the compressed stream into its original region. Keep the prop file size fixed. Stop on any failure.
- Write a private staged copy. Change the size entry in the main executable and four module copies if needed. Compare the entire copy against the expected edit ranges. Read back the files and all five entries. Publish the ISO only after the checks pass.
- Save `Build.json` for local diagnostics. The geometry section lists what that stage excludes. The disc and copy sections record the later checks. No stage tests actual gameplay automatically.

Use **Compare copies** to reopen the finished game. Exchange only `Park.check.json`. Compare it with the actual local file on both computers. The report covers ISO bytes, stadium data and collision. A match does not prove live settings, the enabled texture packs, hazard code, sender identity or NetPlay safety. See [NetPlay and Stream Helper](NETPLAY_PARKS.md).

## Hazard studies

Use **Hazard studies** to read an editor release with a hazard change. The plan lists the extra page, the expected objects and manual checks. It leaves Rio unchanged. The separate page code requires a private test profile and the clean game. Read [the hazard guide](OFFLINE_HAZARDS.md) before using it. Do not combine page tests and custom disc tests. The workshop does not install a code or activate a page.

## Results

The Mac and Linux builders used separate clean copies. The Windows package ran through Wine on Linux. All three created the same combined ISO and check. SHA-256 of the combined game is `b1384214754cf940a7d85734bfef748c08cdab8571b4231014d2f18bf105d8e7`.

The combined file used 1,489,836 bytes. The editor moved 62 drawn corners and added 16 collision triangles. A second design with left 60, center 10, right 50 and bend 10 exceeded the limit by 596 bytes with Chicago. The builder refused it. With the original scenery it passed. The comparison tool rejected the two different builds. An edit to the final byte of a disposable ISO also failed verification.

### Controlled shots in Project Rio

Two isolated Linux sessions used the same launch settings. The harness placed a live batted ball near the fence. It set the position and velocity. The game determined the outcome. Both sessions loaded 24 collision groups. The collision data in memory matched the intended file after pointer relocation.

| Shot | Original | Chicago and Green Monster |
| --- | --- | --- |
| 34° left, target height 6.5 | Home run | Rebounded at height 6.17 and distance 86.443 |
| 37° left, target height 8.6 | Home run | Home run |
| Center, target height 2.5 | Rebounded at distance 99.889 | Rebounded at distance 99.889 |

Each wall session stopped after three shots. The test used a fixed camera for the capture. Do not use these shots to estimate game balance. Fielding, wall jumps, robbery events, other cameras and a full game at the combined field still need tests.

Two separate headless Yoshi Park games finished three innings. The harness selected the page in memory. All four extra plants reacted on page 3. Page 2 loaded zero plants. Neither run logged emulator errors. These checks do not test navigating the menu.

## Run from source

Use Python 3.9 or later. For the desktop window, use Tk 8.6 or later. The bundled Mac app uses Tk 9. Run these commands in `tools/stadium`. Use a new folder for each build.

```sh
python3 geometry/window.py
python3 geometry/workshop.py build "/path/clean.iso" "/local/new-park" --preset "Green Monster" --chicago
python3 geometry/workshop.py build "/path/clean.iso" "/local/other-park" --design "/local/my.park-release.json"
python3 geometry/workshop.py compare "/local/new-park" "/other/Park.check.json"
python3 geometry/workshop.py hazards "/local/ten-plants.park-release.json"
```

Use a disposable folder and a clean ISO for the full suite. Node is required for the preview test. The display test opens a window. Use a private display for automated runs.

```sh
export MSSB_ISO="/path/clean.iso"
export MSSB_DISC="$MSSB_ISO"
export MSSB_STADIUM="/path/new-private-directory/stock.bin"
export PARK_WINDOW_TEST=1
PYTHONPATH=geometry python3 - <<'PY'
from contextlib import closing
import os, geometry
with closing(geometry.load(os.environ["MSSB_DISC"])) as read:
    with open(os.environ["MSSB_STADIUM"], "xb") as out:
        out.write(read(0)[0])
PY
python3 -m unittest discover -s geometry -p 'test_*.py'
```

Keep the temporary stadium file private. Remove the test copies after verification. Never commit an extracted game resource.
