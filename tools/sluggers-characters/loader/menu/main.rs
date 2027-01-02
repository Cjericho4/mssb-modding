// The page "Mods" of the main menu: a row below "Options", and behind it the settings that would otherwise need another mod, with another match
// code. They stand in memory only, so everybody has the same files. In an online game both consoles get the same buttons, so they also have
// the same settings.
//
// `build.py` compiles it, `app/src/pack.rs` puts it behind the loader and corrects the addresses. Two places of the game come here:
//   on_text   0x8003568C in main.dol: the texts of a layer are drawn. In one of them we draw, with the game's own letters and shapes
//   on_menu   0x80641C38 in menus.rel: the main menu runs, once per frame. `on_text` puts this call in when that part of the game is there
//
// Units: the picture is 640 wide and 448 high, y goes down.
#![feature(no_core, lang_items, intrinsics, rustc_attrs, auto_traits)]
#![no_core]
#![no_std]
#![allow(internal_features, dead_code, unused_macros)]
#[path = "../hazards/mini.rs"]
#[macro_use]
mod mini;
use mini::*;
mod texts; // written by build.py from the lines "//= NAME text"
use texts::*;

//@ memset 0x8000540C
//@ memcpy 0x800054F4
//@ drawTextGroup 0x80010F2C
//@ DrawText 0x80010498
//@ drawColoredSpriteFan 0x800B13C0
//@ setTextRenderingMode 0x800B2160
//@ drawUIElement 0x8000D838
//@ setUIAttachCallback 0x8000A094
//@ sndFXStartEx 0x800C836C
//@ setProcess 0x800625A4
//@ DCStoreRange 0x8006E8C4
//@ ICInvalidateRange 0x8006E94C
//@ mainMenu 0x80640FC4
//@ randRangeInclusive 0x80042BF0
//@ isCharacterUnlocked 0x80024C04
//@ setVariantsSelected 0x80067B40
//@ charGrid_setSlotTeam 0x800506E8
//@ fillByClass 0x8064E294
//@ fillAny 0x8064EB34
//@ fillByChemistry 0x8064ED48
extern "C" {
    fn drawTextGroup(group: u32);
    fn DrawText(block: u32);
    fn drawColoredSpriteFan(places: *const f32, colours: *const u32, count: u32);
    fn setTextRenderingMode(mode: u32);
    fn drawUIElement(frame: *mut u32, layout: u32, element: u32, places: *const f32, bits: u32, colour: u32, key: *mut u32, textures: u32) -> u32;
    fn setUIAttachCallback(to: u32);
    fn sndFXStartEx(id: u32, volume: u32, pan: u32, aux: u32);
    fn setProcess(port: u32, code: u32);
    fn DCStoreRange(at: u32, size: u32);
    fn ICInvalidateRange(at: u32, size: u32);
    fn mainMenu();
    fn randRangeInclusive(from: i32, to: i32) -> i32;
    fn isCharacterUnlocked(id: u32) -> u32;
    fn setVariantsSelected(side: u32, id: u32, on: u32);
    fn charGrid_setSlotTeam(player: u32, id: u32, on: u32);
    fn fillByClass(side: u32);
    fn fillAny(side: u32);
    fn fillByChemistry(side: u32);
    /// Written by pack.rs, at the same place as `behind`: a jump to `page` in page.c. 2, 4, 5 = put the stand-ins in place, 3 = take them out.
    fn loader(what: u32, registers: u32, table: u32);
    /// Written by pack.rs: that jump, the loader's table, its state, how many characters have colours, then the address of each one's rule.
    static behind: u32;
}

//= MODS Mods
//= ABOUT_1 Choose who can be picked
//= ABOUT_2 twice on the team screen.
//= SHORT Character Selection
//= PICKS Character Selection Behavior
//= MSSB MSSB
//= MSS MSS
//= HYBRID Hybrid
//= YOSHIS Yoshis are Variants of Captain Yoshi
//= YES Yes
//= NO No
//= IS_MSSB Each character can have only one of their\nvariants selected, including the new\nSluggers characters.
//= IS_MSS Each character can have each variant\nselected once.
//= IS_HYBRID MSSB characters are selected as usual.\nNew Sluggers characters can have each\nvariant selected once.
//= IS_YES All Yoshis count as one character:\nonly one of them can be selected.
//= IS_NO Captain Yoshi and one of Sluggers' Yoshis\ncan both be selected.
//= IS_UNUSED Only used when Character Selection\nBehavior is set to MSSB.
//= FRIENDS Duplicates and Variants Have Chemistry
//= IS_FRIENDS Characters have chemistry with\nthemselves and with their variants,\nincluding the new Sluggers characters.
//= IS_STRANGERS Chemistry as usual, unless other Gecko\ncodes are on to modify it.
//= CHANGE Change
//= HAZARDS_ON Hazards
//= HAZARDS_OFF Hazardless
//= DAY Day
//= NIGHT Night
//= TURN Page

// ---- the game's memory ----
const TASK: u32 = 0x803C_BBCC; // pointer: +2 the screen, +4 its state
const RUNNING: u32 = 2;
const BUTTONS: u32 = 0x8034_E9A0 + 0x472C; // of player 1: +2 pressed now, +4 the same with repeats
const LOCKED: u32 = 0x803C_66B0 + 0x55; // something moves
const CURSOR: u32 = 0x8075_0BF0; // 0 to 6, and behind it the one before
const SHOWN: u32 = 0x8074_C020; // where the orange one was
const HELD: u32 = 0x8034_E9A0 + 0x4751; // a held direction moves it, and behind it: that has just ended
const STEP: u32 = 0x803C_66B0 + 0x5D; // which movement runs
const MOVE: u32 = 0x56;
const REST: u32 = 0x57;
const HANDLES: u32 = 0x8037_1C30; // record, scene: 8 bytes each
const SCENE: u32 = 0x806B_3890; // what runs the rows of the main menu
const BLOCK: u32 = 0x8036_6B18 + 29 * 0x38; // the last of the game's 30 texts. We borrow it and give it back
const VOLUMES: u32 = 0x800E_FBA4;
const MENUS: u32 = 0x8063_EFC0; // the part of the game that is loaded: +0 its number, +0x10 true once it is linked
const CALL: u32 = 0x8064_1C38;
const WAS: u32 = 0x4BFF_F38D;
const LEFT: u32 = 1;
const RIGHT: u32 = 2;
const DOWN: u32 = 4;
const UP: u32 = 8;
const A: u32 = 0x100;
const B: u32 = 0x200;

const SETTINGS: u32 = 0x800E_86FC; // +7 the kind of game, 0 = exhibition; +9 the stadium; +0x50 and +0x51 the controllers that play
const SIDES: u32 = 0x8035_3098; // the controllers of the two sides
const PADS: u32 = 0x803C_77BA; // what was pressed now, 32 bytes each
const PARKS: u32 = 0xC; // the screen Select Ball Park

// ---- ours, in a hole that the game sets to 0 when it starts. The numbers are known to app/src/picks.rs ----
const RULE: u32 = 0x803C_6654; // 0 MSSB, 1 Hybrid, 2 MSS
const ONE_YOSHI: u32 = RULE + 1; // 1 yes
const ROW: u32 = RULE + 2; // 1 = our row is chosen
const PAGE: u32 = RULE + 3; // 1 = our page is open
const LINE: u32 = RULE + 4; // the setting on it
const FRIENDS_ON: u32 = RULE + 6; // 1 = good chemistry with himself and with his variants
const CHANGED: u32 = RULE + 7; // what `friends` has done: 0 nothing, 1 the new characters, because Rio's code is on, 2 everybody
const SWITCH: u32 = 0x803C_6650; // OFF = no hazards. The hazards of our stadiums ask for it when they are loaded, see loader/hazards
const OFF: u32 = 0x4E4F_485A; // "NOHZ"
/// Changes that on Select Ball Park. The game uses A, B, left, right and R there, and pages.s up, down and Y.
const HAZARD_BUTTON: u32 = 0x400; // X
/// The tables of pages.s, and in front of them what its pages show.
const TABLES: u32 = 0x8003_EFD0;
const PARK: u32 = TABLES - 24; // where Mario Stadium stands on the disc: so we see that pages.s is there
const WHICH: u32 = TABLES - 48; // 0 = the page of the game
const DARK: u32 = TABLES - 45; // 1 = the pages show the night
const NIGHTS: u32 = TABLES + 6;
const SPOTS: u32 = TABLES + 8 + 17 * 16 + 16 * 16 + 4; // the file of each place in the day, and 10 bytes on at night
const PARK_CURSOR: u32 = 0x8075_0C34; // 0 to 5

#[inline(always)]
unsafe fn r8(a: u32) -> u32 { volatile_load(a as *const u8) as u32 }
#[inline(always)]
unsafe fn r16(a: u32) -> u32 { volatile_load(a as *const u16) as u32 }
#[inline(always)]
unsafe fn r32(a: u32) -> u32 { volatile_load(a as *const u32) }
#[inline(always)]
unsafe fn w8(a: u32, v: u32) { volatile_store(a as *mut u8, v as u8) }
#[inline(always)]
unsafe fn w16(a: u32, v: u32) { volatile_store(a as *mut u16, v as u16) }
#[inline(always)]
unsafe fn w32(a: u32, v: u32) { volatile_store(a as *mut u32, v) }

/// 0 cursor, 1 chosen, 2 back.
unsafe fn sound(n: u32) { sndFXStartEx(439 + n, r8(VOLUMES + n), 0x3F, 0) }

// ---- the main menu ----
/// One of the records of its rows, or 0.
unsafe fn record(n: u32) -> u32 {
    let mut i = 0;
    while i < 864 {
        let s = r32(HANDLES + 8 * i + 4);
        if s >= 0x8000_3100 && s < 0x8180_0000 && r32(s) == SCENE {
            return r32(HANDLES + 8 * (r16(s + 0x14) + n));
        }
        i = i + 1;
    }
    0
}
/// The orange mark on the game's own row, and its bright letters.
unsafe fn mark(row: u32, on: bool) {
    let r = record(3 + row);
    if r != 0 {
        w32(r + 0x54, if on { r32(r + 0x54) | 2 } else { r32(r + 0x54) & 0xFFFF_FFFD });
    }
    let mut i = 0x20;
    while i < 0x22 {
        // the picture and the words in the frame beside the rows
        let r = record(i);
        if r != 0 {
            w32(r + 0x54, if on { r32(r + 0x54) | 2 } else { r32(r + 0x54) & 0xFFFF_FFFD });
        }
        i = i + 1;
    }
    let r = record(0x18 + row);
    if r != 0 && !on {
        w32(r + 0x5C, 0);
        w8(r + 0x68, 0);
    }
}
/// On our row, the game's cursor rests and is not seen. When a held direction is let go, the game shows its cursor once more and waits until
/// that movement and the picture beside it are finished. The picture is hidden here, so it would wait for ever.
unsafe fn rest() {
    if r8(HELD) != 0 || r8(HELD + 1) != 0 || r8(STEP) != REST || r8(LOCKED) != 0 {
        w8(HELD, 0);
        w8(HELD + 1, 0);
        w8(LOCKED, 0);
        w32(CURSOR + 4, r32(CURSOR));
        w32(SHOWN, r32(CURSOR));
        setProcess(0, REST);
    }
    mark(r32(CURSOR), false);
}
/// From our row to one of the game's: it moves there as from the row beside it.
unsafe fn to_row(row: u32, from: u32) {
    w8(ROW, 0);
    mark(row, true);
    w32(SHOWN, from);
    w32(CURSOR + 4, from);
    w32(CURSOR, row);
    setProcess(0, MOVE);
    sound(0);
}
/// In place of the game's function that runs the main menu.
#[no_mangle]
unsafe extern "C" fn on_menu() {
    let state = r16(r32(TASK) + 4);
    if state == 0 {
        w8(ROW, 0);
        w8(PAGE, 0);
    }
    if state != RUNNING {
        mainMenu();
        return;
    }
    let (new, again) = (r16(BUTTONS + 2), r16(BUTTONS + 4));
    if r8(PAGE) != 0 {
        rest();
        page(new, again);
        return;
    }
    let row = r32(CURSOR);
    if r8(ROW) != 0 {
        rest();
        if new & A != 0 {
            w8(PAGE, 1);
            w8(LINE, 0);
            sound(1);
        } else if new & B != 0 {
            w8(ROW, 0);
            mark(row, true);
            mainMenu();
        } else if again & UP != 0 {
            to_row(6, 5);
        } else if again & DOWN != 0 {
            to_row(0, 6);
        }
        return;
    }
    if r8(LOCKED) == 0 && new & (A | B) == 0 && (row == 0 && again & UP != 0 || row == 6 && again & UP == 0 && again & DOWN != 0) {
        w8(ROW, 1);
        rest();
        sound(0);
        return;
    }
    mainMenu();
}

// ---- the page ----
/// The settings from left to right as they are stored.
unsafe fn at(line: u32) -> u32 {
    if line == 0 {
        // MSSB, MSS, Hybrid
        let r = r8(RULE);
        if r == 0 { 0 } else { 3 - r }
    } else {
        // Yes, No
        1 - r8(if line == 1 { ONE_YOSHI } else { FRIENDS_ON })
    }
}
unsafe fn set(line: u32, place: u32) {
    if line == 0 { w8(RULE, if place == 0 { 0 } else { 3 - place }) } else { w8(if line == 1 { ONE_YOSHI } else { FRIENDS_ON }, 1 - place) }
}
unsafe fn page(new: u32, again: u32) {
    let line = r8(LINE);
    let count = if line == 0 { 3 } else { 2 };
    if new & B != 0 {
        w8(PAGE, 0);
        sound(2);
    } else if again & UP != 0 {
        w8(LINE, if line == 0 { 2 } else { line - 1 });
        sound(0);
    } else if again & DOWN != 0 {
        w8(LINE, if line == 2 { 0 } else { line + 1 });
        sound(0);
    } else if again & LEFT != 0 {
        let p = at(line);
        set(line, if p == 0 { count - 1 } else { p - 1 });
        sound(0);
    } else if again & RIGHT != 0 || new & A != 0 {
        let p = at(line) + 1;
        set(line, if p == count { 0 } else { p });
        sound(0);
    }
}

// ---- drawing ----
/// The place of a point for the game's camera, as its texts have it.
#[inline(always)]
unsafe fn point(p: u32, x: f32, y: f32) {
    volatile_store(p as *mut f32, (x - 320.0) * 0.0015625);
    volatile_store((p + 4) as *mut f32, (y - 224.0) * 0.0015625);
    volatile_store((p + 8) as *mut f32, 0.0 - 2.0);
}
/// A box with round corners, with one colour above and one below. All colours are red, green, blue, how solid.
#[inline(never)]
unsafe fn slab(x0: f32, y0: f32, x1: f32, y1: f32, r: f32, top: u32, bottom: u32) {
    let mut places: [f32; 48] = [0.0; 48];
    let mut colours: [u32; 16] = [0; 16];
    let (p, c) = (&raw mut places as u32, &raw mut colours as u32);
    let mut i = 0;
    while i < 16 {
        // four points for each corner: 0, 30, 60 and 90 degrees
        let k = i & 3;
        let (a, b) = if k == 0 { (0.0, 1.0) } else if k == 1 { (0.5, 0.866) } else if k == 2 { (0.866, 0.5) } else { (1.0, 0.0) };
        let q = i >> 2;
        let (x, y) = if q == 0 {
            (x0 + r - r * b, y0 + r - r * a)
        } else if q == 1 {
            (x1 - r + r * a, y0 + r - r * b)
        } else if q == 2 {
            (x1 - r + r * b, y1 - r + r * a)
        } else {
            (x0 + r - r * a, y1 - r + r * b)
        };
        point(p + 12 * i, x, y);
        w32(c + 4 * i, if q < 2 { top } else { bottom });
        i = i + 1;
    }
    drawColoredSpriteFan(p as *const f32, c as *const u32, 16);
}
/// The game's own menu graphics, in sets. They are all in memory while the main menu runs.
const SETS: u32 = 0x803C_4BE0;
const COMMON: u32 = 1; // background, bars, buttons of all menus
const MAIN: u32 = 2; // the main menu
const OPTIONS: u32 = 4; // the options
/// Draws one of them, at this time of its animation. `wide`: 1.0 = as it is.
#[inline(never)]
unsafe fn part(set: u32, element: u32, time: u32, x: f32, y: f32, wide: f32, colour: u32) {
    let mut m: [f32; 12] = [0.0; 12];
    let p = &raw mut m as u32;
    point(p + 48 - 12, 0.0, 0.0); // only for the last number
    volatile_store(p as *mut f32, 0.0015625 * wide);
    volatile_store((p + 12) as *mut f32, (x - 320.0) * 0.0015625);
    volatile_store((p + 20) as *mut f32, 0.0015625);
    volatile_store((p + 28) as *mut f32, (y - 224.0) * 0.0015625);
    volatile_store((p + 32) as *mut f32, 0.0);
    volatile_store((p + 36) as *mut f32, 0.0);
    volatile_store((p + 40) as *mut f32, 1.0);
    volatile_store((p + 44) as *mut f32, 0.0 - 2.0);
    let s = SETS + 0x3C * set;
    let mut frame: u32 = time << 16;
    let mut key: u32 = 0;
    drawUIElement(&raw mut frame, r32(s + 0x38), element, p as *const f32, 0, colour, &raw mut key, r32(s + 0x34));
}
const LARGE: u32 = 0;
const SMALL: u32 = 1;
const MIDDLE: u32 = 1;
const FLAT: u32 = 2;
const ONCE: u32 = 8; // a picture: not once more beside itself
/// Writes with the game's letters. `how`: 0 from x on, MIDDLE around it; FLAT without a shadow.
#[inline(never)]
unsafe fn write(t: u32, x: u32, y: u32, colour: u32, style: u32, how: u32) {
    let mut kept: [u32; 14] = [0; 14];
    // the game puts a centred text half a space too far to the right
    let x = if how & MIDDLE != 0 { x - if style == LARGE { 11 } else { 9 } } else { x };
    let k = &raw mut kept as u32;
    let mut i = 0;
    while i < 0x38 {
        w32(k + i, r32(BLOCK + i));
        w32(BLOCK + i, 0);
        i = i + 4;
    }
    w32(BLOCK + 4, t);
    w32(BLOCK + 8, colour);
    w32(BLOCK + 0xC, if how & FLAT != 0 { 0 } else { colour & 0xFF }); // its shadow
    w16(BLOCK + 0x10, x);
    w16(BLOCK + 0x12, y);
    w32(BLOCK + 0x14, 0x0002_0002);
    w16(BLOCK + 0x28, 0xFFFF); // all letters
    w8(BLOCK + 0x2A, 2); // shown
    w8(BLOCK + 0x2C, style);
    w8(BLOCK + 0x2D, 0xFF); // letters one closer
    w8(BLOCK + 0x2E, 4); // between two lines
    w8(BLOCK + 0x2F, how & MIDDLE);
    DrawText(29);
    if how & ONCE == 0 {
        // once more beside it, without the shadow: bolder, like the rest of the menu
        w16(BLOCK + 0x10, x + 1);
        w32(BLOCK + 0xC, 0);
        w8(BLOCK + 0x34, 0);
        DrawText(29);
    }
    let mut i = 0;
    while i < 0x38 {
        w32(BLOCK + i, r32(k + i));
        i = i + 4;
    }
}
/// The game's own pictures of the buttons, `controller_button_icons.dat`, 27 x 22, always there. In its texts they are the signs from 0x2D on:
/// stick, A, B, X, Y, R, L, Z, a note.
const ICON_STICK: u16 = 0;
const ICON_X: u16 = 3;
const ICON_Y: u16 = 4;
#[allow(dead_code)]
const ICON_Z: u16 = 7;
unsafe fn icon(which: u16, x: u32, y: u32) {
    let mut t: [u16; 2] = [0; 2];
    let p = &raw mut t as u32;
    w16(p, 0x4000 | 0x2D + which as u32);
    w16(p + 2, 0x4000); // the end
    write(p, x, y, WHITE, SMALL, FLAT | ONCE);
}
macro_rules! say { ($t:ident, $x:expr, $y:expr, $c:expr, $s:expr, $h:expr) => { write(&raw const $t as u32, $x, $y, $c, $s, $h) } }
const WHITE: u32 = 0xFFFF_FFFF;
const ORANGE: u32 = 0xFFA0_30FF;

/// Our row in the main menu, and what stands in the frame beside it when it is chosen.
unsafe fn draw_row() {
    let on = r8(ROW) != 0;
    part(MAIN, 59, 10, 41.0, 401.0, 1.0, WHITE);
    if !on {
        say!(MODS, 144, 405, 0xB0B8_C8FF, SMALL, MIDDLE);
        return;
    }
    part(MAIN, 55, 47, 41.0, 401.0, 1.0, WHITE);
    say!(MODS, 144, 403, 0xE8E0_D8FF, LARGE, MIDDLE);
    say!(MODS, 440, 104, ORANGE, LARGE, MIDDLE);
    say!(SHORT, 440, 160, WHITE, SMALL, MIDDLE);
    part(MAIN, 43, 0, 378.0, 184.0, 0.6, WHITE);
    let r = r8(RULE);
    if r == 0 { say!(MSSB, 440, 190, WHITE, SMALL, MIDDLE) } else if r == 1 { say!(HYBRID, 440, 190, WHITE, SMALL, MIDDLE) } else { say!(MSS, 440, 190, WHITE, SMALL, MIDDLE) }
    say!(ABOUT_1, 440, 326, WHITE, SMALL, MIDDLE);
    say!(ABOUT_2, 440, 348, WHITE, SMALL, MIDDLE);
}
const SILVER: u32 = 0xC8C8_DCFF; // what the game colours these parts with
const FOCUS: u32 = 0xF088_10FF;
const TITLE: u32 = 0x8488_98FF;
/// One of the buttons of the options without its own word, which is its first part.
unsafe fn blank(element: u32, x: f32, y: f32, colour: u32) {
    let parts = r32(r32(r32(SETS + 0x3C * OPTIONS + 0x38) + 8) + 8 + 4 * element) + 12;
    let word = r32(parts);
    w32(parts, r32(parts + 4));
    part(OPTIONS, element, 0, x, y, 1.0, colour);
    w32(parts, word);
}
/// One choice: `now` it is the setting, `line` the cursor is on its row, `used` it matters.
unsafe fn button(t: u32, x: u32, y: u32, now: bool, line: bool, used: bool) {
    let solid = if !used { 0x60 } else if line { 0xFF } else { 0xB0 };
    // orange if the cursor is there, else orange letters, as in the options
    blank(if now && line { 22 } else { 21 }, x as f32, y as f32, 0xC8C8_DC00 | solid);
    let letters = if !now { 0x2020_2000 } else if line { 0x5038_0000 } else { 0xE070_0000 };
    write(t, x, y - 9, letters | solid, SMALL, MIDDLE | FLAT);
}
/// The screen for the options, with our settings on it.
unsafe fn draw_page() {
    let (line, rule, p, q, f) = (r8(LINE), r8(RULE), at(0), at(1), at(2));
    let used = rule == 0;
    part(COMMON, 301, 40, 0.0, 0.0, 1.0, WHITE);
    part(COMMON, 299, 44, 0.0, 0.0, 1.0, WHITE);
    part(COMMON, 302, 44, 0.0, 0.0, 1.0, WHITE);
    part(OPTIONS, 10, 44, 46.0, 45.0, 1.0, SILVER);
    part(OPTIONS, 9, 44, 320.0, 354.0, 1.0, WHITE);
    part(OPTIONS, 15, 44, 131.0, if line == 0 { 82.0 } else if line == 1 { 160.0 } else { 238.0 }, 1.0, SILVER);
    say!(PICKS, 137, 58, if line == 0 { FOCUS } else { TITLE }, SMALL, 0);
    button(&raw const MSSB as u32, 197, 102, p == 0, line == 0, true);
    button(&raw const MSS as u32, 322, 102, p == 1, line == 0, true);
    button(&raw const HYBRID as u32, 447, 102, p == 2, line == 0, true);
    say!(YOSHIS, 137, 136, if line == 1 { FOCUS } else if used { TITLE } else { TITLE & 0xFFFF_FF70 }, SMALL, 0);
    button(&raw const YES as u32, 197, 180, q == 0, line == 1, used);
    button(&raw const NO as u32, 322, 180, q == 1, line == 1, used);
    say!(FRIENDS, 137, 214, if line == 2 { FOCUS } else { TITLE }, SMALL, 0);
    button(&raw const YES as u32, 197, 258, f == 0, line == 2, true);
    button(&raw const NO as u32, 322, 258, f == 1, line == 2, true);
    // what the setting means
    if line == 0 {
        if p == 0 { say!(MSSB, 320, 311, WHITE, SMALL, MIDDLE) } else if p == 1 { say!(MSS, 320, 311, WHITE, SMALL, MIDDLE) } else { say!(HYBRID, 320, 311, WHITE, SMALL, MIDDLE) }
        if p == 0 { say!(IS_MSSB, 320, 334, WHITE, SMALL, MIDDLE) } else if p == 1 { say!(IS_MSS, 320, 334, WHITE, SMALL, MIDDLE) } else { say!(IS_HYBRID, 320, 334, WHITE, SMALL, MIDDLE) }
    } else if line == 2 {
        if f == 0 { say!(YES, 320, 311, WHITE, SMALL, MIDDLE) } else { say!(NO, 320, 311, WHITE, SMALL, MIDDLE) }
        if f == 0 { say!(IS_FRIENDS, 320, 334, WHITE, SMALL, MIDDLE) } else { say!(IS_STRANGERS, 320, 334, WHITE, SMALL, MIDDLE) }
    } else {
        if q == 0 { say!(YES, 320, 311, WHITE, SMALL, MIDDLE) } else { say!(NO, 320, 311, WHITE, SMALL, MIDDLE) }
        if !used { say!(IS_UNUSED, 320, 334, WHITE, SMALL, MIDDLE) } else if q == 0 { say!(IS_YES, 320, 334, WHITE, SMALL, MIDDLE) } else { say!(IS_NO, 320, 334, WHITE, SMALL, MIDDLE) }
    }
    // the bars above and below
    part(COMMON, 236, 20, 0.0, 0.0, 1.0, WHITE);
    part(COMMON, 232, 7, 0.0, 11.0, 1.0, WHITE);
    part(COMMON, 237, 7, 0.0 - 181.0, 8.0, 1.0, WHITE);
    part(COMMON, 238, 7, 10.0, 12.0, 1.0, WHITE);
    say!(MODS, 36, 10, WHITE, LARGE, 0);
    part(COMMON, 184, 10, 0.0, 0.0, 1.0, WHITE);
    part(COMMON, 183, 2, 0.0, 0.0, 1.0, WHITE);
    part(COMMON, 234, 15, 0.0, 0.0, 1.0, WHITE);
    part(COMMON, 229, 399, 0.0, 0.0, 1.0, WHITE);
    arrow(260.0, 424.0, 0.0 - 9.0);
    icon(ICON_STICK, 262, 413);
    arrow(291.0, 424.0, 9.0);
    say!(CHANGE, 308, 415, WHITE, SMALL, 0);
}
/// A triangle that points to the left or to the right.
unsafe fn arrow(x: f32, y: f32, wide: f32) {
    let mut places: [f32; 9] = [0.0; 9];
    let colours: [u32; 3] = [WHITE; 3];
    let p = &raw mut places as u32;
    point(p, x, y - 8.0);
    point(p + 12, x + wide, y);
    point(p + 24, x, y + 8.0);
    drawColoredSpriteFan(p as *const f32, &raw const colours as *const u32, 3);
}
/// Select Ball Park: is somebody pressing the button for the hazards?
unsafe fn hazards_button() {
    let mut i = 0;
    while i < 2 {
        let port = r8(SIDES + i);
        if port < 4 && (port == r8(SETTINGS + 0x50) || port == r8(SETTINGS + 0x51)) && r16(PADS + 32 * port) & HAZARD_BUTTON != 0 {
            w32(SWITCH, if r32(SWITCH) == OFF { 0 } else { OFF });
            sound(0);
            return;
        }
        i = i + 1;
    }
}
/// A label in a corner of the picture: a button and what is chosen.
unsafe fn corner(from: u32, wide: u32, button: u16, word: u32, colour: u32) {
    let x = from as f32;
    slab(x, 60.0, x + wide as f32, 83.0, 3.0, 0x1010_10A0, 0x1010_10A0);
    icon(button, from + 4, 61);
    write(word, from + 34, 62, colour, SMALL, 0);
}
/// Has the place under the cursor a day and a night? On the page of the game only Mario Stadium.
unsafe fn has_night() -> bool {
    if r32(PARK) != 0x06CF_D000 || r8(NIGHTS) == 0 {
        return false;
    }
    let (page, cursor) = (r8(WHICH), r32(PARK_CURSOR));
    if page == 0 {
        return cursor == 0;
    }
    let at = SPOTS + 6 * page - 6 + cursor;
    r8(at) != r8(at + 10)
}
/// Day or night on the left, hazards or not on the right.
unsafe fn draw_corners() {
    if has_night() {
        corner(22, 92, ICON_Y, if r8(DARK) != 0 { &raw const NIGHT as u32 } else { &raw const DAY as u32 }, WHITE);
    }
    let off = r32(SWITCH) == OFF;
    corner(456, 162, ICON_X, if off { &raw const HAZARDS_OFF as u32 } else { &raw const HAZARDS_ON as u32 }, if off { ORANGE } else { WHITE });
}
/// The game's own stadiums without hazards. Each of them has another form for the minigames, where the hazards do not come by themselves, and
/// asks for the kind of game (7 = a minigame) when it is loaded. Wario Palace has none, so its two hazards are changed: the whirlwind does
/// not show up, and the Chain Chomp stays out of sight. The same changes as in Project Rio's code for hazardless stadiums. {where, original, new}
static CHANGES: [[u32; 3]; 10] = [
    [0x8070_7CB8, 0x8803_0007, 0x3800_0007], // Bowser's Castle
    [0x8072_4428, 0x8803_0007, 0x3800_0007], // Yoshi Park
    [0x8073_9A28, 0x881F_0007, 0x3800_0007], // Peach's Garden
    [0x8073_6D08, 0x8803_0007, 0x3800_0007], // DK Jungle
    [0x8073_43A4, 0x9806_00C4, 0x6000_0000], // its cannons
    [0x8073_43B0, 0x9806_00C4, 0x6000_0000],
    [0x8070_FC30, 0x981E_00D1, 0x6000_0000], // Wario Palace
    [0x8071_339C, 0x881E_00CA, 0x3800_0000],
    [0x807C_9964, 0x41E4_0000, 0x42C8_0000],
    [0x807C_9998, 0xC1E4_0000, 0x42C8_0000],
];
const PALACE: u32 = 6; // from here on
/// Once the part of the game for a match is there, and long before its stadium is loaded.
unsafe fn no_hazards() {
    let t = &raw const CHANGES as u32;
    let count = if r8(SETTINGS + 9) == 2 { 10 } else { PALACE };
    let mut i = 0;
    while i < count {
        let (at, was, new) = (r32(t + 12 * i), r32(t + 12 * i + 4), r32(t + 12 * i + 8));
        if r32(at) == was {
            w32(at, new);
            DCStoreRange(at, 4);
            ICInvalidateRange(at, 4);
        }
        i = i + 1;
    }
}
// ---- R on Select Ball Park ----
/// The game lets its cursor jump a few times, over the six places that are shown. When that starts, we choose the page, day or night, and
/// with or without hazards. pages.s then loads the pictures, and keeps the cursor off the empty places of a page.
const ROLLING: u32 = 0x803C_BCD8;
const ROLLED: u32 = RULE + 5; // 1 = we have chosen for this one
const READER: u32 = 0x803C_66B0; // +0xD5D 1 = nothing is being read, +0xD64 what was read last
const WANTED: u32 = WHICH + 1; // 1 + the page that pages.s shall show, those at night behind those in the day
const COUNT: u32 = TABLES + 4; // places with a stadium on the new pages, and behind it: the number of these pages
unsafe fn random_park() {
    if r8(ROLLING) == 0 {
        w8(ROLLED, 0);
        return;
    }
    if r8(ROLLED) != 0 || r32(PARK) != 0x06CF_D000 || r8(READER + 0xD5D) != 1 {
        return;
    }
    w8(ROLLED, 1);
    // every stadium is as likely as the others
    let place = randRangeInclusive(0, 5 + r8(COUNT) as i32) as u32;
    let mut page = 0;
    let mut end = 6;
    while place >= end {
        page = page + 1;
        end = end + 6;
    }
    let dark = if r8(NIGHTS) == 0 { 0 } else { randRangeInclusive(0, 1) as u32 };
    w32(SWITCH, if randRangeInclusive(0, 1) == 0 { 0 } else { OFF });
    if page != r8(WHICH) || dark != r8(DARK) {
        w32(READER + 0xD64, 0); // so it does not take the last pictures for the new ones
        w8(WANTED, 1 + page + if dark != 0 { r8(COUNT + 1) + 1 } else { 0 });
    }
}

// ---- a random team ----
// The game knows three ways, one of them each time: by chemistry with the captain, anybody, or two of each class. They stay, but we choose who:
// the new characters too, and what the page "Mods" allows. First a character, then one of his colours that may be picked, so somebody
// with five colours is not more likely.
const STATIC: u32 = 0x8034_E9A0;
const PICKS_AT: u32 = 0x803C_6726; // 9 for each side
const MARKS: u32 = 0x803C_675C; // the number of the new character, or 0
const WITH_CAPTAIN: u32 = 0x803C_674A; // the chemistry
const TAKEN: u32 = STATIC + 0x4757;
const COLOURS: u32 = 0x800F_E93C; // nine groups of five, 255 = none
const NONE: u32 = 255;
const DUPLICATES: u32 = 0x8006_7BAC; // the Gecko code for duplicates changes this instruction
/// Who may be picked: his character, his ID or 64 + the number of a new one, his class, his chemistry with the captain.
const WHO: u32 = 80;
#[inline(always)]
unsafe fn tab() -> u32 { r32(&raw const behind as u32 + 4) }
#[inline(always)]
unsafe fn state() -> u32 { r32(&raw const behind as u32 + 8) }
unsafe fn new_one(k: u32) -> u32 { tab() + r32(tab() + 20) + 0xD0 * (k - 1) }
unsafe fn row(id: u32) -> u32 { STATIC + 0xA0 * id }
/// The first colour of a character of the older game, or himself.
#[inline(never)]
unsafe fn first(id: u32) -> u32 {
    let mut i = 0;
    while i < 45 {
        if r8(COLOURS + i) == id {
            let mut g = 0;
            while g + 5 <= i {
                g = g + 5;
            }
            return r8(COLOURS + g);
        }
        i = i + 1;
    }
    id
}
/// The same number for all colours of a character.
#[inline(never)]
unsafe fn character(who: u32) -> u32 {
    if who < 64 {
        return first(who);
    }
    let d = new_one(who - 64);
    let group = r8(d + 5);
    if group == 0 {
        who
    } else if r8(d) == 6 && r8(RULE) == 0 && r8(ONE_YOSHI) != 0 {
        6
    } else {
        128 + group
    }
}
/// Who stands there, as above, or NONE.
#[inline(never)]
unsafe fn picked(side: u32, i: u32) -> u32 {
    let (id, mark) = (r8(PICKS_AT + 9 * side + i), r8(MARKS + 9 * side + i));
    if id >= 54 {
        NONE
    } else if mark != 0 && mark <= r32(tab() + 4) && r8(new_one(mark)) == id {
        64 + mark
    } else {
        id
    }
}
/// Under the cursor of the other side.
unsafe fn under(side: u32) -> u32 {
    let work = (r16(0x8064_F6C6) << 16) + r16(0x8064_F6CA) - ((r16(0x8064_F6CA) & 0x8000) << 1);
    let cursors = (r16(0x8064_D44A) << 16) + r16(0x8064_D452) - ((r16(0x8064_D452) & 0x8000) << 1);
    if r8(work + 0x41 + side) == 0 {
        return NONE;
    }
    let mark = r8(state() + 8 + side);
    if mark != 0 { 64 + mark } else { r32(cursors + 0x20 + 4 * side) }
}
#[inline(never)]
unsafe fn allowed(who: u32, side: u32, other: u32) -> bool {
    if who < 64 && isCharacterUnlocked(who) == 0 || who == other {
        return false;
    }
    let free = r32(DUPLICATES) != 0x98A3_4757; // then only nobody twice in this team
    let one = if r8(RULE) == 0 { true } else { r8(RULE) == 1 && who < 64 }; // only one colour
    let mine = character(who);
    let mut i = 0;
    while i < 18 {
        let (s, k) = if i < 9 { (0, i) } else { (1, i - 9) };
        if s == side || !free {
            let p = picked(s, k);
            if p == who || p != NONE && one && !free && character(p) == mine {
                return false;
            }
        }
        i = i + 1;
    }
    !one || free || other == NONE || other >= 54 && other < 64 || character(other) != mine
}
#[inline(never)]
unsafe fn class(who: u32) -> u32 {
    if who < 64 {
        return r8(row(who) + 0x31);
    }
    let d = new_one(who - 64);
    let mut i = 0;
    while i < r8(d + 3) {
        if r8(d + 32 + 2 * i) == 0x31 {
            return r8(d + 33 + 2 * i);
        }
        i = i + 1;
    }
    r8(row(r8(d)) + 0x31)
}
#[inline(never)]
unsafe fn chemistry(who: u32, captain: u32) -> u32 {
    if who < 64 {
        return r8(row(who) + 0x3B + captain);
    }
    let d = new_one(who - 64);
    let v = r8(d + 112 + captain);
    if v != NONE {
        return v;
    }
    let (v, most) = (r8(row(r8(d)) + 0x3B + captain), r8(d + 4));
    if v > most { most } else { v }
}
const ANYBODY: u32 = 0;
const BY_CLASS: u32 = 1;
const BY_CHEMISTRY: u32 = 2;
/// Chooses one of those in the list (`n` times 4 bytes), or NONE. `want`: only this class, 4 = all.
#[inline(never)]
unsafe fn choose(list: u32, n: u32, want: u32, close: bool) -> u32 {
    // the characters, each once, with the place of the first of his colours
    let mut each: [u8; 96] = [0; 96];
    let e = &raw mut each as u32;
    let (mut m, mut i) = (0, 0);
    while i < n {
        let p = list + 4 * i;
        if want == 4 || r8(p + 2) == want {
            let mut k = 0;
            while k < m && r8(list + 4 * r8(e + k)) != r8(p) {
                k = k + 1;
            }
            if k == m {
                w8(e + m, i);
                m = m + 1;
            }
        }
        i = i + 1;
    }
    if m == 0 {
        return NONE;
    }
    if close {
        // the better two thirds come first
        let mut a = 0;
        while a < m {
            let mut b = a + 1;
            while b < m {
                let (x, y) = (r8(e + a), r8(e + b));
                if r8(list + 4 * y + 3) > r8(list + 4 * x + 3) {
                    w8(e + a, y);
                    w8(e + b, x);
                }
                b = b + 1;
            }
            a = a + 1;
        }
        let mut third = 0;
        while 3 * third + 3 <= m {
            third = third + 1;
        }
        m = m - third;
    }
    let who = r8(list + 4 * r8(e + randRangeInclusive(0, m as i32 - 1) as u32));
    // and one of his colours
    let (mut colours, mut i) = (0, 0);
    while i < n {
        if r8(list + 4 * i) == who {
            colours = colours + 1;
        }
        i = i + 1;
    }
    let mut left = randRangeInclusive(0, colours as i32 - 1);
    let mut i = 0;
    loop {
        if r8(list + 4 * i) == who {
            if left == 0 {
                return r8(list + 4 * i + 1);
            }
            left = left - 1;
        }
        i = i + 1;
    }
}
#[inline(never)]
unsafe fn fill(side: u32, how: u32) {
    // page.c has given the new ones the IDs of others for this moment. Take that back, choose, and let it do so again
    let s = state();
    let (depth, kind) = (r8(s + 1), r8(s + 5));
    if depth != 0 {
        w8(s + 1, 1);
        loader(3, 0, tab());
    }
    let mut list: [u32; 96] = [0; 96];
    let list = &raw mut list as u32;
    let captain = r32(STATIC + 0x46E0 + 4 * side);
    let other = under(side ^ 1);
    let mut i = 0;
    while i < 9 {
        if picked(side, i) == NONE {
            let all = 64 + r32(tab() + 4);
            let (mut n, mut who) = (0, 0);
            while who <= all {
                if (who < 54 || who > 64) && allowed(who, side, other) {
                    let p = list + 4 * n;
                    w8(p, character(who));
                    w8(p + 1, who);
                    w8(p + 2, class(who));
                    w8(p + 3, chemistry(who, captain));
                    n = n + 1;
                }
                who = who + 1;
            }
            let mut want = 4;
            if how == BY_CLASS {
                // the first class of which there are fewer than two
                let mut c = 4;
                while c > 0 {
                    c = c - 1;
                    let (mut has, mut k) = (0, 0);
                    while k < 9 {
                        let p = picked(side, k);
                        if p != NONE && class(p) == c {
                            has = has + 1;
                        }
                        k = k + 1;
                    }
                    if has < 2 {
                        want = c;
                    }
                }
            }
            let mut who = choose(list, n, want, how == BY_CHEMISTRY);
            if who == NONE {
                who = choose(list, n, 4, false);
            }
            if who != NONE {
                put(side, i, who, chemistry(who, captain));
            }
        }
        i = i + 1;
    }
    if depth != 0 {
        loader(if kind == 0 { 2 } else { kind + 3 }, 0, tab());
        w8(s + 1, depth);
        // what page.c gives back when the game's function ends: whether each of these IDs is taken
        let mut k = 1;
        while k <= r32(tab() + 4) {
            let id = r8(s + 104 + k);
            if id != NONE {
                w8(s + 236 + k, r8(TAKEN + id));
            }
            k = k + 1;
        }
    }
}
unsafe fn put(side: u32, i: u32, who: u32, chemistry: u32) {
    let id = if who < 64 { who } else { r8(new_one(who - 64)) };
    w8(PICKS_AT + 9 * side + i, id);
    w8(MARKS + 9 * side + i, if who < 64 { 0 } else { who - 64 });
    w8(WITH_CAPTAIN + 9 * side + i, chemistry);
    if who >= 64 {
        return; // page.c does the rest
    }
    let player = if side != 0 && r8(SETTINGS + 0x10) == 0 { (r8(STATIC + 0x46F8) == 0) as u32 } else { r8(STATIC + 0x46F8 + side) };
    charGrid_setSlotTeam(player, id, 1);
    if r32(DUPLICATES) == 0x98A3_4757 {
        w8(TAKEN + id, 1);
        if r8(RULE) != 2 {
            setVariantsSelected(side, id, 1);
        }
    }
}
unsafe extern "C" fn on_class(side: u32) {
    if r8(SETTINGS + 7) == 5 { fillByClass(side) } else { fill(side, BY_CLASS) }
}
unsafe extern "C" fn on_any(side: u32) {
    if r8(SETTINGS + 7) == 5 { fillAny(side) } else { fill(side, ANYBODY) }
}
unsafe extern "C" fn on_chemistry(side: u32) {
    if r8(SETTINGS + 7) == 5 { fillByChemistry(side) } else { fill(side, BY_CHEMISTRY) }
}
/// The game's three calls, in the part of it that has the team screen. {where, original}
unsafe fn random_places() {
    redirect(0x8064_F4D4, 0x4BFF_EDC1, on_class as u32);
    redirect(0x8064_F4C8, 0x4BFF_F66D, on_any as u32);
    redirect(0x8064_F4BC, 0x4BFF_F88D, on_chemistry as u32);
}
unsafe fn redirect(at: u32, was: u32, to: u32) {
    if r32(at) == was {
        w32(at, 0x4800_0001 | (to - at) & 0x03FF_FFFC);
        DCStoreRange(at, 4);
        ICInvalidateRange(at, 4);
    }
}
// ---- chemistry with himself and with his variants ----
// Everybody has 50 with himself and with his other colours, which is neither good nor bad. From 90 on it is good, and the game leaves out exactly
// 100 in its lists. Project Rio has a Gecko code that writes 99 into the table of the older game in every frame. Here it is a setting, and it
// counts for the new characters too. Their numbers stand in the loader's table, which page.c reads whenever it needs them, so nothing else has to
// know of this.
const GOOD: u32 = 99;
const PLAIN: u32 = 50;
/// The characters of the older game: each with himself, and with those of his group.
unsafe fn old_friends(from: u32, to: u32) {
    let mut i = 0;
    while i < 54 {
        let at = row(i) + 0x3B + i;
        if r8(at) == from {
            w8(at, to);
        }
        i = i + 1;
    }
    let mut g = 0;
    while g < 45 {
        let mut i = 0;
        while i < 25 {
            // two of the five places of a group
            let mut a = 0;
            while 5 * a + 5 <= i {
                a = a + 1;
            }
            let (x, y) = (r8(COLOURS + g + a), r8(COLOURS + g + i - 5 * a));
            if x < 54 && y < 54 && r8(row(x) + 0x3B + y) == from {
                w8(row(x) + 0x3B + y, to);
            }
            i = i + 1;
        }
        g = g + 5;
    }
}
/// The new ones: each with himself and with his variants. The coloured Yoshis are variants of the game's Yoshi, whatever `ONE_YOSHI` says. The Miis
/// share a square, but each colour is somebody of his own: `kin` of `Def` in page.c is 0, and their numbers with each other stay.
unsafe fn new_friends(value: u32) {
    let n = r32(tab() + 4);
    let mut k = 1;
    while k <= n {
        let d = new_one(k);
        let kin = r8(d + 24);
        let mut m = 1;
        while m <= n {
            if m == k || kin != 0 && r8(new_one(m) + 24) == kin {
                w8(d + 165 + m, value);
            }
            m = m + 1;
        }
        if kin != 0 && r8(d) == 6 {
            w8(d + 112 + 6, value);
        }
        k = k + 1;
    }
}
/// Once per frame in the menus.
unsafe fn friends() {
    // while a stand-in is in the table, its rows are not what they seem
    if r8(state() + 2) != 0 {
        return;
    }
    let before = r8(CHANGED);
    let good = r8(row(0) + 0x3B) == GOOD;
    if r8(FRIENDS_ON) != 0 {
        if before != 2 || !good {
            old_friends(PLAIN, GOOD);
            new_friends(GOOD);
            w8(CHANGED, 2);
        }
    } else if before == 2 {
        old_friends(GOOD, PLAIN);
        new_friends(PLAIN);
        w8(CHANGED, 0);
    } else if good as u32 != before {
        // not our doing: it is Rio's code
        new_friends(if good { GOOD } else { PLAIN });
        w8(CHANGED, good as u32);
    }
}

// ---- Practice Mode ----
const SCENE_NOW: u32 = 0x800E_877C; // 5 = the part of the game for a match, a minigame or practice runs
const PRACTICE: u32 = 0x8089_5FD4; // g_Practice: +0x195 how far this screen is, +0x198 which screen of its menu, 6 = the grid of characters
/// Free Play, where somebody is chosen: Z turns the page, which `page.c` does. It stands in the line at the top, beside the game's B and A: the
/// game's words in the line at the bottom move over its whole width.
unsafe fn draw_z() {
    setTextRenderingMode(1);
    icon(ICON_Z, 354, 13);
    say!(TURN, 386, 13, WHITE, SMALL, 0);
}

/// The layer for us: lower ones lie on top. The main menu has 7 and more.
const LAYER: u32 = 3;
/// In place of the game's call that draws the texts of a layer, 1 to 8.
#[no_mangle]
unsafe extern "C" fn on_text(group: u32) {
    drawTextGroup(group);
    let linked = r32(MENUS + 0x10) == 0x8063_F00C;
    if group == 1 && linked && r32(MENUS) == 3 && r32(SWITCH) == OFF && r8(SETTINGS + 7) == 0 {
        no_hazards();
    }
    if group == LAYER && linked && r32(MENUS) == 3 && r8(SETTINGS + 7) == 2 && r16(SCENE_NOW) == 5 && r8(PRACTICE + 0x198) == 6 && r8(PRACTICE + 0x195) == 2 {
        draw_z();
    }
    let menus = r32(MENUS) == 2 && linked;
    if group == 1 && menus {
        redirect(CALL, WAS, on_menu as u32);
        random_places();
        friends();
        // the loader's own mark for each character with colours: can each colour be selected once?
        let each = (r8(RULE) != 0) as u32;
        let t = &raw const behind as u32;
        let (n, mut i) = (r32(t + 12), 0);
        while i < n {
            w8(r32(t + 16 + 4 * i), each);
            i = i + 1;
        }
    }
    if group != LAYER || !menus {
        return;
    }
    let task = r32(TASK);
    if task >= 0x8000_3100 && task < 0x8180_0000 && r16(task + 2) == PARKS && r16(task + 4) == 2 && r8(SETTINGS + 7) == 0 {
        hazards_button();
        random_park();
        setTextRenderingMode(1);
        draw_corners();
        return;
    }
    if task < 0x8000_3100 || task >= 0x8180_0000 || r16(task + 2) != 5 || r16(task + 4) == 0 || r32(CALL) == WAS {
        return;
    }
    setTextRenderingMode(1); // mix with what is there
    setUIAttachCallback(0); // our parts carry no others. The game sets it again in every frame
    if r8(PAGE) != 0 {
        draw_page();
    } else if record(0) != 0 {
        draw_row();
    }
}
