# Clone Maker: design

Version 0.10.0. The rules marked **Shared** are the ones of Uniform Maker (`tools/uniforms/DESIGN.md`), so that both apps feel like one family. The numbers live in `ui/theme.css`.

## The guide: Microsoft Fluent 2
https://fluent2.microsoft.design. Read: layout, typography, shapes, motion, accessibility, buttons. Uniform Maker chose the same guide.

**Why it fits here.** Clone Maker is a desktop tool with a list, a large stage and a panel, used with a mouse, mostly on Windows, often at 125 or 150 %. Fluent gives numbers for exactly
that: a 4 px grid, 14 px text, 32 px controls. It names colors by their *role*, so five themes are five sets of values. And it says "only use one primary button in a layout for the most important action".

**What the others gave us**
- **Apple HIG:** progressive disclosure, the filled button is never the one that destroys something, 44 pt for what matters most. Its layout leans on system parts that a page on Windows does not have.
- **Carbon:** its rules for empty states: say what belongs here, give one next step, no dead ends. Otherwise dense and made for company data.
- **Material 3:** its window sizes and the order in which panes give way. Its controls are made for touch and would take room from the character.
- **Atlassian, Ant Design:** nearly the same spacing; made for pages of text, forms and tables.

Rules and numbers are taken, not the look: no Segoe, no Fluent icons, no Microsoft blue.

## What was wrong in 0.9.0, worst first
Seen as somebody who opens the app for the first time.
1. **Nothing says where to start.** The largest words are "Make it your own", which is not a button. The real first step is a small grey button at the top right, among disabled fields, an empty preview and a big disabled button.
2. **The most important choice is hidden.** Who to clone is a list called "These clones copy" on a second tab named "Mario". Many people will think that the app only makes Marios.
3. **The clone has the wrong name.** A blue Mario stands there under the giant title BLUE TOAD. That "Slot it takes over" means "this character is replaced" has to be guessed.
4. **The list of clones is a riddle:** "Ma", a blue dot, a dashed plus, another dashed plus and an arrow. Two of the five add something, and nothing says what.
5. **The last step does not calm anybody.** A path and a button: not what happens, how long it takes, or that the own game stays as it is. At the end there is only "OK".
6. **Advanced options is a drawer for everything:** tour, theme, stats, menus, working folder. It opens below the fold, and "Log" is as loud as the rest.
7. **The same thing twice or three times:** Stats in the header, on the stage and in the options; small before and after pictures beside a Textures mode; Front and Reset; two ways to start with a game.
8. **Words from the workshop:** slot, donor, GYQE01, keep shading, inherited, patched.
9. Painting an own look needs two tabs: export here, choose the folder there, and no steps.
10. 10 and 11 px text, buttons of 26 px, eight symbols without words; the dark blue stage colors the character.

## Shared: spacing, shape, type, motion
- **Spacing** on 4 px: 2, 4, 8, 12, 16, 20, 24, 32, 40, 48; 6 and 10 only around icons. 8 between controls that belong together, 16 as panel padding, 20 between the parts of the panel, 24 in dialogs.
- **Sizes:** control 32 px, main action 44 px, a choice with a face 48 px, header 56 px.
- **Corners** 4 px for controls, 8 px for boxes, 12 px for dialogs. **Lines** 1 px; 2 px for selected and focus.
- **Shadows** only for what floats: menu `0 8px 16px`, dialog and tour `0 32px 64px`.
- **Type,** size/line: 12/16 notes, 14/20 text and controls, 16/22 choices and the main button, 20/26 panel titles, 24/32 dialogs, 28/36 the clone's name, 40/48 the first screen. Text is **Atkinson Hyperlegible Next**
  (400, 600), titles from 20 px are **Sansita Bold**. **JetBrains Mono** only for the log and the lines of Version and help. All three are SIL OFL, with their licenses in `ui/fonts`. Nothing is smaller than 12 px. No all-caps.
- **Motion:** 100 ms for hover and press, 150 ms for something that opens, 200 ms for the light of the tour. Nothing moves by itself except the character's own idle pose and the line while a game is checked. With "reduce
  motion" nothing moves, the character included.

## Colors
Components use roles only. `page`, `surface`, `ink`, `ink-2`, `line`, `edge`, `accent`, `accent-text`, `soft`, `ok`, `warn`, `danger` mean the same as in Uniform Maker. Clone Maker adds the `rail` roles for the header and the
list of clones, because a dark frame is part of Honey, Ballpark and Strawberry milk. The older names (`--card`, `--paper`, `--rule`, `--ice` ...) are kept as other names of the same roles: League Desk and the planner use them.

**Behind the character everything is pure grey, in every theme** (shared rule): a wall, a floor and a chalk plate. A theme must not change how a color looks that somebody is choosing.

Measured contrast (needed: 4.5 for text, 3 for edges):

| | Light | Night | Honey | Ballpark | Strawberry |
|---|---|---|---|---|---|
| ink on surface | 16.4 | 13.7 | 15.3 | 13.4 | 16.0 |
| second text on surface | 6.4 | 8.2 | 9.0 | 7.9 | 6.8 |
| second text on page | 5.8 | 9.3 | 9.8 | 9.0 | 6.2 |
| edge of a control on surface | 3.6 | 4.3 | 4.4 | 4.4 | 3.9 |
| words on the filled button | 6.0 | 5.0 | 9.8 | 6.7 | 5.5 |
| accent text on surface | 6.0 | 8.7 | 10.5 | 7.6 | 6.3 |
| second text on something selected | 5.4 | 6.2 | 6.7 | 6.7 | 5.6 |
| error text on its box | 6.8 | 8.3 | 8.3 | 8.3 | 6.8 |
| second text in the header | 6.4 | 8.5 | 8.8 | 8.4 | 8.8 |
| small text on the grey wall, lightest spot | 7.9 | 4.9 | 4.9 | 4.9 | 7.9 |

## Components and states
- **Buttons** (shared): *main* is filled, one on a screen, the next step. *Normal* has an edge. *Quiet* has none. Hover one step, press another, not possible yet: half as strong.
  The filled button is never the one that loses something: "Keep my clones", "Keep going", "Use another name…".
- **A choice with a face:** the face from the player's own game, the name, "Change". It opens **a window with every face**, a search field and arrow keys. Used for who to copy and for whose place the clone takes. Choices that
  another clone uses stay visible and say so. Without faces there are initials.
- **Either/or** (shared): two joined buttons. Selected is never shown by color alone: 2 px edge, soft ground, semibold.
- **Folded parts** show their present value beside the title: "Moves and stats: Same as Mario".
- **A clone in the list:** the face on the clone's color, its name in plain words ("Blue Mario", "Painted Mario"), who it replaces. `!` when two want the same place.
- **Focus** (shared): 2 px in ink, 2 px away. Dialogs keep the focus inside and give it back.
- **Empty:** the first screen has one filled button and nothing that does not work yet. No clone left: a sentence and "Add a Mario clone".
- **Busy:** checking a game shows a moving line at the place of the question. Creating replaces the bar with the step, a percentage, a line, "Your own game is only read" and Cancel. The character can still be turned.
- **Errors:** what happened and what to do, at the place where it happened. A game that can't be used keeps the first screen, and its button now says "Choose another file".
- **Done:** where the file is, how to open it, how to find each clone in the game; "Show the file" opens its folder.
- **Menu (⋯):** everything that is not part of making a clone: tour, theme, another game, stats, start over, Version and help, report. The same place and look as in Uniform Maker.

## Layout
```
first screen                              studio (from 1180 px)
+--------------------------------------+  +---------------------------------------------------+
| Clone Maker 0.10.0  Studio ...     ⋯ |  | Clone Maker  Studio  Game plan ...    Game ready ⋯ |
|                                      |  +-----------+--------------------------+------------+
|  Give any character                  |  | Your      | Blue Mario   [Char|Text] | This clone |
|  your own colors        a team photo |  | clones    | Replaces Blue Toad       | Character  |
|  [Choose your game]     in 5 colors  |  | (o) Blue  |        the character     | Look       |
|  only read, never changed            |  |  + Add    |   [Front Side Back Spin] | Place      |
|                                      |  | + Another |                          | v Moves... |
+--------------------------------------+  +-----------+--------------------------+------------+
                                          | saves a new game ... [path][Change…]  [Create ...] |
                                          +---------------------------------------------------+
```
The panel follows the order of the work: who, how it looks, whose place. The bold things are the character itself and, before there is one, the team photo. Everything else is quiet.

| Window | What changes |
|---|---|
| 1500 px and wider (1920 x 1080) | list 260, panel 360, small original and new textures on the stage |
| 1180 to 1499 (1280 x 720, 1440 x 900, 1920 at 125 or 150 %) | list 236, panel 320. At 1280 x 720 character, look and place fit without scrolling |
| 761 to 1179 (1366 at 125 % is 1093 x 614) | list of faces 64, names open over the stage, panel 288; below 1000 the other pages are symbols with names on hover |
| up to 760 (smallest window 640 x 560) | one column: faces, stage, panel, bar. "Options" is only the tab |

Game plan and Tournament mode have one filled button each: *Export team…* and *Build tournament matchup…*.

## Words
Shared: short sentences, sentence case, "you", no "we" or "my" for the app, verbs on buttons, the same word everywhere, American spelling. In this app:
- **clone**: the copy. **Replaces**, **takes the place of**: never "slot" or "donor".
- **new game** and **your own game**: never "patched" or "output".
- **textures** is the word players and the planner use; the first time it is said that they are ordinary pictures.
- **Files and options**, **Create the new game**, **Choose your game**, **Show the file**.
- Texts that come from the core (errors, log, the hint how to pick a clone) are the core's and stay as they are.

## Accessibility
Every control has a name; symbols have words for screen readers and on hover. Targets are at least 32 px, the filled buttons 44 px. In the list, arrow keys, Home and End change the clone. In the face window the arrow keys
move in the grid, Enter in the search takes the first face, Escape leaves everything as it was. The progress, the state of the game and errors are announced.

## Measured, 24 December
In the real window on Linux, where a processor draws the picture: a new color is on the character after 113 ms (0.9.0: 106), another character after 140 to 290 ms, one step of resizing takes 34 ms in a small and 51 ms in a wide
window (0.9.0: 34 and 57). Buttons, tabs and the face window react within the next frame or two.

## For whoever changes this
- Element ids, class names used by scripts and module names are stable; new things get new ones.
- Hidden `<select>` elements keep a clone's place, character and color. The face window and the swatches write into them.
- The planner's and League Desk's scripts are untouched. Their styles use the roles above. A new theme is one block in `theme.css`; run the numbers of the table again.
- Pictures with game art never go into the repository.
