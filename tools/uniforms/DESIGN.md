# Uniform Maker: design

Version 0.5.0. Written so that Clone Maker can follow the same rules and both apps feel like one family. **Shared** marks what both apps use; the rest is this app.

## The guide: Microsoft Fluent 2
https://fluent2.microsoft.design. Read: layout, typography, color, shapes, elevation, motion, accessibility, content design, onboarding, wait, button, dialog, message bar, accordion, toast,
and the token values in microsoft/fluentui (`packages/tokens`). The page about teaching popovers was not there (404), so the tour follows the onboarding page.

**Why.** Both apps are desktop tools: one large picture in the middle, controls beside it, a mouse, and mostly Windows, often at 125 or 150 %. Fluent is written for that. It gives numbers for
dense but calm controls (32 px, 4 px grid, 14 px text), color as named *roles*, which is what Clone Maker's five themes and our light and dark look need, and plain rules for the moments where
people get lost: waiting, messages, first start, questions.

**Why not the others**
- **Apple HIG:** the best writing and onboarding advice, but its layout leans on system parts (sidebars, glass, SF) that a page in a browser on Windows does not have. We keep three of its rules:
  show less at first, the main button is never the destructive one, leave out "my" and "we".
- **Material 3:** made for touch first. Its 40 px round buttons and large spacing would take room from the characters. m3.material.io shows nothing without scripts; read instead: Material Web on
  GitHub and Android's pages about canonical layouts. Our window is its "supporting pane" layout.
- **IBM Carbon:** very good on empty states, which we follow. Otherwise square, dense and made for company data.
- **Atlassian:** nearly the same scale as Fluent, made for pages of text and tickets. Its writing page could not be read without scripts.
- **Ant Design:** made for forms and tables in back offices, with few numbers in words.

We take rules and numbers, not the look: no Segoe, no Fluent icons, no Microsoft blue.

## Shared: spacing, shape, type, motion
**Spacing** on 4 px: 2, 4, 8, 12, 16, 20, 24, 32, 40, 48 (6 and 10 only around icons). 4 to 8 inside a control, 12 between controls, 16 to 20 as panel padding, 24 in dialogs, 32 and more between blocks.

**Sizes.** Control 32 px, main action of a screen 44 px, icon button 32 x 32, header 56, bar 52, side panel 320 (288 below 1180 px).

**Corners** 4 px for controls, 8 px for boxes, 12 px for dialogs and the tour. Parts that touch the window edge have none. **Lines** 1 px, 2 px for selected and focus.

**Shadows** only for what floats: menu and toast `0 8px 16px`, dialog and tour `0 32px 64px`. Panels and bars use a line.

**Type,** Fluent's ramp, size/line:

| Role | Size | Face and weight |
|---|---|---|
| Small notes | 12/16 | text 400 |
| Text, controls | 14/20 | text 400, 600 for selected and labels |
| Section title, character name | 16/22 | text 600 |
| Bar and panel title | 20/26 | display 700 |
| Dialog title | 24/32 | display 700 |
| Page title | 40/48 (28/36 in low windows) | display 700 |

Text: **Atkinson Hyperlegible Next**, made by the Braille Institute so that letters are not mixed up. Display: **Sansita Bold**, a round, warm face with something of a ballpark sign; only from 20 px up.
Both SIL Open Font License, in `ui/fonts` with their licenses. No all-caps, no centered paragraphs, lines of 70 letters at most.

**Motion.** 100 ms for hover and press, 150 ms for something that opens, 200 ms for the tour's light; `cubic-bezier(.33,0,.67,1)`, opening `cubic-bezier(0,0,0,1)`. Opacity and position only.
Nothing moves by itself except waiting. With "reduce motion" nothing moves.

## Shared: color roles
Components use only roles. A theme is one set of values. Measured contrast in brackets, light then dark.

| Role | Light | Dark | Use |
|---|---|---|---|
| `page` | #f3f4f3 | #1c1f1e | behind everything |
| `surface` | #ffffff | #272b29 | header, panel, bars, dialogs |
| `ink` | #1b1f1d | #f1f4f2 | text (on surface 16.7, 13.0) |
| `ink-2` | #565e5a | #b3bbb7 | second text (6.7, 7.3) |
| `line` | #d8dcd9 | #3d4340 | dividers |
| `edge` | #818a85 | #838d88 | edge of a field or button (3.6, 4.2) |
| `accent` | #166a49 | #23805a | the main button, filled (white on it 6.6, 4.9) |
| `accent-text` | #166a49 | #74d3a8 | links, selected edge and icons (6.6, 7.9) |
| `soft` | #e2f1e9 | #1d3d2f | behind something selected (ink on it 14.3, 10.8) |
| `warn`, `warn-ink` | #fff3d3, #5c4200 | #3d3114, #f6d78a | careful (8.5, 9.1) |
| `bad`, `bad-ink` | #fdecea, #9f2018 | #46211d, #ffb4aa | it did not work (6.8, 8.3) |
| `wall`, `floor` | #d6d6d6, #c6c6c6 | #4a4a4a, #3c3c3c | behind characters. **Pure grey in every theme**, so that nothing colors the artist's colors (names 9.8 or more, 8.9 or more) |

The accent is ballpark green. An app or theme may have another accent; it needs 4.5:1 under white text, and 4.5:1 as `accent-text` on `surface` and `soft`.
Only this app: `stitch` #c23a2e / #ec7163, the red thread of a baseball, on the white jersey and nowhere else.

## Shared: components and states
- **Buttons.** *Main*: filled, **one on a screen**, the next step. *Normal*: surface with an edge. *Quiet*: no edge, for small things beside something. A dialog has its main button last.
  Hover one step darker (lighter in the dark), pressed another. Not possible yet: grey, and a click says what comes first.
- **Focus** 2 px in `ink` with 2 px distance, always visible with the keyboard.
- **Selected** never by color alone: 2 px edge, `soft` behind it and semibold text.
- **Either/or** (Your uniform / Original): two joined buttons. **On/off that acts at once**: a switch with one name in both states and a line that says what is happening.
- **Side panel:** sections with one 20 px title each. What is needed now is open; the rest is folded with its present value beside the title. A closed section still takes a drop.
- **Tabs in the panel** say who gets the change. In this app: "Everybody" and "Only Mario". In Clone Maker the same place can hold the editor tabs.
- **Stage:** the picture gets all the room that is left. Its view buttons float at the bottom, the name is in the bar above. Text never lies on a character.
- **Message bar** under the bar, for something about the whole work: icon, sentence, and the control that solves it in the same line. **Toast** bottom right for what just happened, 7 seconds,
  never for something that must be done. **Dialog** only for a question or a task of its own; Escape and Close leave it.
- **Waiting:** below half a second nothing. Then a line, and a count if there is one ("12 of 54 ready"). From three seconds on a sentence says what happens and how long. The old picture stays
  until the new one is there.
- **Empty:** says what belongs there and is itself the button. **Errors:** what happened, then what to do, next to the place.

## Words (shared)
Short sentences, sentence case, "you". No "we", "I" or "my" in the app. Verbs on buttons, and the same word everywhere: *Put it in the game*, *Save design*, *Watch this file*, *Everybody*,
*Only Mario*. Names of Rio's and Front Office's own buttons are written exactly as they are there. No "texture hash", "LOD", "overlay" or "mirror UV". No exclamation marks, no congratulations.

## This app
**Four screens, one next step each:** choose your game, drop your image, look at everybody, look at one. The main button moves along: *Choose your game*, *Choose a file*, *Put it in the game*.

```
drop                                   everybody                          one character
+----------------------------------+   +-------+------------------------+ +-------+------------------------+
|  white jersey      ready designs |   | image | Everybody   find  o|o  | | Every-| < All    < Mario >  o|o |
|  "Drop your        [] [] [] []   |   | use   +------------------------+ | body /+------------------------+
|   image here"      [] [] [] []   |   | watch |  54 characters         | | Only  |  original   uniform    |
|  [Choose a file]   [] [] [] []   |   | v ... |  on a grey floor       | | Mario |  [Front Side Back]     |
+----------------------------------+   +-------+------------------------+ +-------+------------------------+
```
**The one bold thing** is the white jersey with red stitches as the place to drop the picture. Everything else is quiet, because the uniforms bring the color.

**Sizes.** 1280 x 720: jersey, button and all ready designs fit without scrolling; four characters in a row. 1440 x 900: five. 1920 x 1080: seven, and the first screens grow. Windows at 125 and 150 % makes a 1920 screen
1536 or 1280 wide and a 1366 one 1093 or 911: below 1180 the panel is 288, below 1000 the name field and some words go, below 900 the jersey stands above the
ready designs. All of this is one page: nothing disappears for good, and the version stays beside the name.

## What was wrong in 0.3.0, worst first
1. **No next step after the wall.** "Export" says nothing to somebody who wants to play, and there is no hint that a character can be clicked.
2. **The left panel shows everything at once:** image, use, watching, cloth, 13 designs in 11 px, logo, two settings. Half of it does nothing while an image covers the shirt.
3. **Everybody or one?** With Mario open, the panel still changes all 54, the notes about Mario squeeze him from below, and nothing says which is which.
4. **The ready designs are below the edge** of the first screen, under a pattern sheet whose pieces look scattered. Most people never see the third row.
5. **The question about shared pictures** is a thin strip with two equal buttons; what "Only" costs is in the small print.
6. **Export ends in a wall of text:** steps, code, warnings and a second box of advice with the same weight. Ten seconds of work show only a grey button.
7. **The first screen is an empty page** with one paragraph in a corner.
8. The characters are small in their cells, on a heavy grey. A blue dot means "painted by hand", a yellow one "not saved"; nothing says so.
9. Five equal dark buttons and a dark bar pull more than the uniforms. Messages cover the characters in the middle.
10. "I", "me" and "we" for the program, "Good to know" before the thing to do, 11 px labels, links 20 px high.

## Measured, 24 December
Real game, 1440 x 900, Chromium with the RTX 2070, other work running. Firefox ran on a display without a graphics card, so its turning model is the slowest case.

| | Chromium | Firefox |
|---|---|---|
| Click to a pressed button or tab | 1 to 16 ms | 1 to 22 ms |
| "On the front": all 54 | 0.6 s | not measured |
| Open a character: small picture, model | 15 ms, 0.11 s | 13 ms, 0.10 s |
| Turning model | 60 frames | 53 frames |
| Scrolling the wall | 60 frames | 59 frames |
| Dragging a color | 60 frames | 60 frames |

The only things that move the page are sections and tabs that the person opens, and the message bars above the characters.
