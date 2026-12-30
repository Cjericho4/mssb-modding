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
    /// Written by pack.rs: how many characters have colours, then the address of each one's rule.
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
//= CHANGE Change
//= HAZARDS_ON Hazards
//= HAZARDS_OFF Hazardless
//= DAY Day
//= NIGHT Night
//= LETTER_X X
//= LETTER_Y Y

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
        1 - r8(ONE_YOSHI)
    }
}
unsafe fn set(line: u32, place: u32) {
    if line == 0 { w8(RULE, if place == 0 { 0 } else { 3 - place }) } else { w8(ONE_YOSHI, 1 - place) }
}
unsafe fn page(new: u32, again: u32) {
    let line = r8(LINE);
    let count = 3 - line;
    if new & B != 0 {
        w8(PAGE, 0);
        sound(2);
    } else if again & (UP | DOWN) != 0 {
        w8(LINE, 1 - line);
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
    // once more beside it, without the shadow: bolder, like the rest of the menu
    w16(BLOCK + 0x10, x + 1);
    w32(BLOCK + 0xC, 0);
    w8(BLOCK + 0x34, 0);
    DrawText(29);
    let mut i = 0;
    while i < 0x38 {
        w32(BLOCK + i, r32(k + i));
        i = i + 4;
    }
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
    let (line, rule, p, q) = (r8(LINE), r8(RULE), at(0), at(1));
    let used = rule == 0;
    part(COMMON, 301, 40, 0.0, 0.0, 1.0, WHITE);
    part(COMMON, 299, 44, 0.0, 0.0, 1.0, WHITE);
    part(COMMON, 302, 44, 0.0, 0.0, 1.0, WHITE);
    part(OPTIONS, 10, 44, 46.0, 45.0, 1.0, SILVER);
    part(OPTIONS, 9, 44, 320.0, 354.0, 1.0, WHITE);
    part(OPTIONS, 15, 44, 131.0, if line == 0 { 98.0 } else { 198.0 }, 1.0, SILVER);
    say!(PICKS, 137, 72, if line == 0 { FOCUS } else { TITLE }, SMALL, 0);
    button(&raw const MSSB as u32, 197, 118, p == 0, line == 0, true);
    button(&raw const MSS as u32, 322, 118, p == 1, line == 0, true);
    button(&raw const HYBRID as u32, 447, 118, p == 2, line == 0, true);
    say!(YOSHIS, 137, 172, if line == 1 { FOCUS } else if used { TITLE } else { TITLE & 0xFFFF_FF70 }, SMALL, 0);
    button(&raw const YES as u32, 197, 218, q == 0, line == 1, used);
    button(&raw const NO as u32, 322, 218, q == 1, line == 1, used);
    // what the setting means
    if line == 0 {
        if p == 0 { say!(MSSB, 320, 311, WHITE, SMALL, MIDDLE) } else if p == 1 { say!(MSS, 320, 311, WHITE, SMALL, MIDDLE) } else { say!(HYBRID, 320, 311, WHITE, SMALL, MIDDLE) }
        if p == 0 { say!(IS_MSSB, 320, 334, WHITE, SMALL, MIDDLE) } else if p == 1 { say!(IS_MSS, 320, 334, WHITE, SMALL, MIDDLE) } else { say!(IS_HYBRID, 320, 334, WHITE, SMALL, MIDDLE) }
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
    arrow(276.0, 424.0, 0.0 - 9.0);
    arrow(282.0, 424.0, 9.0);
    say!(CHANGE, 300, 415, WHITE, SMALL, 0);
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
unsafe fn corner(from: u32, wide: u32, letter: u32, word: u32, colour: u32) {
    let x = from as f32;
    slab(x, 60.0, x + wide as f32, 83.0, 3.0, 0x1010_10A0, 0x1010_10A0);
    slab(x + 5.0, 63.0, x + 26.0, 80.0, 4.0, 0xF0F0_F0FF, 0xD0D0_D0FF);
    write(letter, from + 16, 62, 0x2020_20FF, SMALL, MIDDLE | FLAT);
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
        corner(22, 92, &raw const LETTER_Y as u32, if r8(DARK) != 0 { &raw const NIGHT as u32 } else { &raw const DAY as u32 }, WHITE);
    }
    let off = r32(SWITCH) == OFF;
    corner(456, 162, &raw const LETTER_X as u32, if off { &raw const HAZARDS_OFF as u32 } else { &raw const HAZARDS_ON as u32 }, if off { ORANGE } else { WHITE });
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
    let menus = r32(MENUS) == 2 && linked;
    if group == 1 && menus {
        if r32(CALL) == WAS {
            w32(CALL, 0x4800_0001 | (on_menu as u32 - CALL) & 0x03FF_FFFC);
            DCStoreRange(CALL, 4);
            ICInvalidateRange(CALL, 4);
        }
        // the loader's own mark for each character with colours: can each colour be selected once?
        let each = (r8(RULE) != 0) as u32;
        let t = &raw const behind as u32;
        let (n, mut i) = (r32(t), 0);
        while i < n {
            w8(r32(t + 4 + 4 * i), each);
            i = i + 1;
        }
    }
    if group != LAYER || !menus {
        return;
    }
    let task = r32(TASK);
    if task >= 0x8000_3100 && task < 0x8180_0000 && r16(task + 2) == PARKS && r16(task + 4) == 2 && r8(SETTINGS + 7) == 0 {
        hazards_button();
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
