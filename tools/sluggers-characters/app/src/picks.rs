//! Who may be picked twice on the team screen. The older game allows one colour of a character, both teams together; Super Sluggers allows
//! every colour once. The code here is written into memory by customs.xml, beside the loader or without it. It changes no place that the
//! known Gecko code "Duplicate Characters" changes, and while that code is on, it does nothing.
use crate::baseball::Disc;
use crate::bytes::*;
use crate::fail::*;
use std::collections::HashMap;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Rule {
    /// As in the versions before: every colour of a new character once, one colour of a character of the older game.
    Mixed,
    /// One colour of each character, the new ones too.
    Superstar,
    /// Every colour of each character once, those of the older game too.
    Sluggers,
}
/// (rule, its name for the command line and the window, what it means)
pub const ALL: [(Rule, &str, &str); 3] = [
    (Rule::Mixed, "mixed", "Hybrid: MSSB character selection behaves as normal, newly imported Sluggers characters can have each of their variants selected once"),
    (Rule::Superstar, "superstar", "MSSB: each character can only have one of their variants selected (including new Sluggers characters)"),
    (Rule::Sluggers, "sluggers", "MSS: each character can have each variant selected once"),
];
impl Rule {
    pub fn find(name: &str) -> Res<Rule> {
        let names = || ALL.map(|r| r.1).join(", ");
        ALL.iter()
            .find(|r| r.1.eq_ignore_ascii_case(name.trim()))
            .map(|r| r.0)
            .ok_or_else(|| Fail::Input(format!("There is no rule \"{name}\" for picking characters. Rules: {}.", names())))
    }
    pub fn id(self) -> &'static str {
        ALL.iter().find(|r| r.0 == self).unwrap().1
    }
}
/// The square of the coloured Yoshis on a new page. With "one colour of each character" it can belong together with the game's own Yoshi, if
/// the person wants that.
pub struct Square {
    pub page: u8,
    pub cell: u8,
    /// Where the loader keeps the number of the page that is shown. 0 = the game's own.
    pub shown: u32,
}

/// Room for our code: a table for C++ exceptions, which the game never throws. Rio's Debug Mode uses most other free places, but not this one.
const ROOM: u32 = 0x80005800;
/// Four bytes that nobody uses: the badge on Yoshi's squares and 1, or 0 if nobody has a Yoshi.
const YOSHI_HELD: u32 = 0x803C664C;
pub const YOSHI: i32 = 6;
/// The table of numbers. Behind it: which characters are taken (+0x4757), and the player of each team (+0x46F8).
const TABLE: u32 = 0x8034E9A0;
const TAKEN: i32 = 0x4757;
const PLAYER: i32 = 0x46F8;
/// The grid: +0x28 the badge on each square, -1 none; +0x83 the colour that each of the nine groups shows.
const GRID: u32 = 0x803C6028;
const BADGE: i32 = 0x28;
const COLOUR: i32 = 0x83;
/// The picks, 9 for each team, from the grid; and behind them the loader's marks for the new characters.
const PICKS: i32 = 0x6FE;
const MARK: i32 = 0x36;
/// The character on each square.
const SQUARES: u32 = 0x800FDE84;
/// The nine colour groups, 5 bytes each, 255 = none; and once more as half words, in another order.
const COLOURS: u32 = 0x800FE93C;
const PAIRS: u32 = 0x80108EDC;
/// +7 the game mode, 5 = Challenge; +0x10 is 0 against the computer.
const SETTINGS: u32 = 0x800E86FC;
/// The Gecko code "Duplicate Characters" changes this instruction.
const DUPLICATES: (u32, u32) = (0x80067BAC, 0x98A34757);
const UNLOCKED: u32 = 0x80024C04;
const STORE: u32 = 0x8006E8C4;
const INVALIDATE: u32 = 0x8006E94C;

/// (address, original instruction). In the drawing of the grid, and in the moving of its cursor, both behind the loader's own hooks.
const DRAW: (u32, u32) = (0x800513B8, 0x836D8A78);
const MOVE: (u32, u32) = (0x80050784, 0x7C7E1B78);
/// In menus.rel, so they are changed when the team screen is there: L on a picked character, the same while changing positions, and the random team.
const CYCLE: [(u32, u32); 2] = [(0x8064F954, 0x1CA9000A), (0x8064357C, 0x1CA9000A)];
const RANDOM: (u32, u32) = (0x8064F378, 0x7C7D1B78);

/// A small assembler. Registers are numbers; labels are words.
struct Code {
    at: u32,
    words: Vec<u32>,
    labels: HashMap<&'static str, u32>,
    /// (index, label, mask of the distance)
    jumps: Vec<(usize, &'static str, u32)>,
}
const fn high(a: u32) -> i32 {
    (a.wrapping_add(0x8000) >> 16) as i32
}
const fn low(a: u32) -> i32 {
    a as u16 as i16 as i32
}
const fn call(from: u32, to: u32) -> u32 {
    0x48000001 | to.wrapping_sub(from) & 0x3FFFFFC
}
#[derive(Clone, Copy)]
enum If {
    Less,
    NotLess,
    Equal,
    Not,
}
#[rustfmt::skip]
impl Code {
    fn new(at: u32) -> Code { Code { at, words: vec![], labels: HashMap::new(), jumps: vec![] } }
    fn here(&self) -> u32 { self.at + 4 * self.words.len() as u32 }
    fn label(&mut self, l: &'static str) { assert!(self.labels.insert(l, self.here()).is_none(), "{l} twice"); }
    fn w(&mut self, w: u32) { self.words.push(w); }
    fn d(&mut self, op: u32, d: u32, a: u32, i: i32) { self.w(op << 26 | d << 21 | a << 16 | i as u32 & 0xFFFF); }
    fn x(&mut self, op: u32, d: u32, a: u32, b: u32) { self.w(31 << 26 | d << 21 | a << 16 | b << 11 | op << 1); }
    fn li(&mut self, d: u32, i: i32) { self.d(14, d, 0, i); }
    fn lis(&mut self, d: u32, i: i32) { self.d(15, d, 0, i); }
    fn addi(&mut self, d: u32, a: u32, i: i32) { self.d(14, d, a, i); }
    fn mulli(&mut self, d: u32, a: u32, i: i32) { self.d(7, d, a, i); }
    fn lwz(&mut self, d: u32, i: i32, a: u32) { self.d(32, d, a, i); }
    fn lbz(&mut self, d: u32, i: i32, a: u32) { self.d(34, d, a, i); }
    fn lhz(&mut self, d: u32, i: i32, a: u32) { self.d(40, d, a, i); }
    fn stw(&mut self, d: u32, i: i32, a: u32) { self.d(36, d, a, i); }
    fn stb(&mut self, d: u32, i: i32, a: u32) { self.d(38, d, a, i); }
    fn lbzx(&mut self, d: u32, a: u32, b: u32) { self.x(87, d, a, b); }
    fn lhax(&mut self, d: u32, a: u32, b: u32) { self.x(343, d, a, b); }
    fn add(&mut self, d: u32, a: u32, b: u32) { self.x(266, d, a, b); }
    fn mr(&mut self, a: u32, s: u32) { self.x(444, s, a, s); }
    fn cmpi(&mut self, a: u32, i: i32) { self.d(11, 0, a, i); }
    fn cmp(&mut self, a: u32, b: u32) { self.x(0, 0, a, b); }
    fn count(&mut self, s: u32) { self.w(0x7C0903A6 | s << 21); }
    fn mflr(&mut self, d: u32) { self.w(0x7C0802A6 | d << 21); }
    fn mtlr(&mut self, s: u32) { self.w(0x7C0803A6 | s << 21); }
    fn back(&mut self) { self.w(0x4E800020); }
    fn address(&mut self, d: u32, a: u32) { self.lis(d, high(a)); self.addi(d, d, low(a)); }
    fn word(&mut self, d: u32, w: u32) { self.lis(d, (w >> 16) as i32); self.d(24, d, d, w as u16 as i32); }
    fn call(&mut self, to: u32) { self.w(call(self.here(), to)); }
    fn go(&mut self, l: &'static str) { self.jumps.push((self.words.len(), l, 0x3FFFFFC)); self.w(18 << 26); }
    fn go_if(&mut self, c: If, l: &'static str) {
        let (bo, bi) = match c { If::Less => (12, 0), If::NotLess => (4, 0), If::Equal => (12, 2), If::Not => (4, 2) };
        self.jumps.push((self.words.len(), l, 0xFFFC));
        self.d(16, bo, bi, 0);
    }
    /// Counts down, and jumps until it is 0.
    fn again(&mut self, l: &'static str) { self.jumps.push((self.words.len(), l, 0xFFFC)); self.d(16, 16, 0, 0); }
    /// To `l` if everybody may be picked as often as one likes. Uses two registers.
    fn if_duplicates(&mut self, a: u32, b: u32, l: &'static str) {
        self.lis(a, high(DUPLICATES.0));
        self.lwz(a, low(DUPLICATES.0), a);
        self.word(b, DUPLICATES.1);
        self.cmp(a, b);
        self.go_if(If::Not, l);
    }
    fn finish(mut self) -> (Vec<u32>, HashMap<&'static str, u32>) {
        for (i, l, mask) in self.jumps {
            self.words[i] |= self.labels[l].wrapping_sub(self.at + 4 * i as u32) & mask;
        }
        (self.words, self.labels)
    }
}

/// Runs whenever the grid is drawn, once per frame. The loader's stand-ins are not in place then: every pick has the ID of his base.
fn draw(c: &mut Code, rule: Rule, yoshi: Option<&Square>, own_yoshi: i32) {
    let (link, settings, grid, table) = (28, 29, 30, 31);
    c.label("draw");
    c.d(37, 1, 1, -0x90); // stwu
    c.mflr(0);
    c.stw(0, 0x94, 1);
    c.d(47, 3, 1, 8); // stmw r3
    c.li(link, 0);
    // only the team screen, not Challenge, not with duplicates
    c.lis(3, high(0x800E877C));
    c.lhz(3, low(0x800E877C), 3);
    c.cmpi(3, 4);
    c.go_if(If::Not, "draw end");
    c.lis(3, high(0x803CBBCC));
    c.lwz(3, low(0x803CBBCC), 3);
    c.w(0x5464463E); // srwi r4, r3, 24
    c.cmpi(4, 0x80);
    c.go_if(If::Not, "draw end");
    c.lhz(3, 2, 3);
    c.cmpi(3, 10);
    c.go_if(If::Not, "draw end");
    c.address(settings, SETTINGS);
    c.lbz(3, 7, settings);
    c.cmpi(3, 5);
    c.go_if(If::Equal, "draw end");
    c.if_duplicates(3, 4, "draw end");
    c.address(table, TABLE);
    c.address(grid, GRID);
    if rule == Rule::Sluggers {
        each_colour(c, grid, table);
    }
    if let Some(y) = yoshi {
        one_yoshi(c, y, own_yoshi, (link, settings, grid, table));
    }
    c.label("draw end");
    if yoshi.is_some() {
        c.lis(3, high(YOSHI_HELD));
        c.stw(link, low(YOSHI_HELD), 3);
    }
    c.d(46, 3, 1, 8); // lmw r3
    c.lwz(0, 0x94, 1);
    c.mtlr(0);
    c.addi(1, 1, 0x90);
    c.w(DRAW.1);
    c.back();
}
/// The game marks all colours of a group as taken when one is picked. Here each one gets his own mark, the square shows a colour that is
/// still free, and it is taken when none is left.
fn each_colour(c: &mut Code, grid: u32, table: u32) {
    let (group, row, square, free, n) = (26, 27, 25, 24, 23);
    // the places in menus.rel, once after it was loaded
    for (i, (at, old)) in CYCLE.into_iter().chain([RANDOM]).enumerate() {
        let skip = ["placed 0", "placed 1", "placed 2"][i];
        c.address(row, at);
        c.lwz(4, 0, row);
        c.word(5, old);
        c.cmp(4, 5);
        c.go_if(If::Not, skip);
        // the distance of the call: not known yet, see `code`
        c.label(["new 0", "new 1", "new 2"][i]);
        c.word(5, 0);
        c.stw(5, 0, row);
        for f in [STORE, INVALIDATE] {
            c.mr(3, row);
            c.li(4, 4);
            c.call(f);
        }
        c.label(skip);
    }
    c.address(row, COLOURS);
    c.li(group, 0);
    c.label("group");
    c.lbz(3, 0, row);
    c.address(4, SQUARES);
    c.li(square, -1);
    c.li(5, 0);
    c.label("square");
    c.lbzx(6, 4, 5);
    c.cmp(6, 3);
    c.go_if(If::Not, "other square");
    c.mr(square, 5);
    c.label("other square");
    c.addi(5, 5, 1);
    c.cmpi(5, 36);
    c.go_if(If::Less, "square");
    c.call(UNLOCKED);
    c.cmpi(3, 0);
    c.go_if(If::Equal, "next group");
    c.li(free, 0);
    c.li(n, 0);
    c.label("colour");
    c.lbzx(3, row, n);
    c.cmpi(3, 255);
    c.go_if(If::Equal, "colours done");
    c.addi(4, grid, PICKS);
    c.li(5, 18);
    c.count(5);
    c.li(5, 0);
    c.label("pick");
    c.lbz(6, 0, 4);
    c.cmp(6, 3);
    c.go_if(If::Not, "other pick");
    c.lbz(6, MARK, 4);
    c.cmpi(6, 0);
    c.go_if(If::Not, "other pick");
    c.li(5, 1);
    c.label("other pick");
    c.addi(4, 4, 1);
    c.again("pick");
    c.add(6, table, 3);
    c.stb(5, TAKEN, 6);
    c.cmpi(5, 0);
    c.go_if(If::Not, "not free");
    c.addi(free, free, 1);
    c.label("not free");
    c.addi(n, n, 1);
    c.cmpi(n, 5);
    c.go_if(If::Less, "colour");
    c.label("colours done");
    c.cmpi(free, 0);
    c.go_if(If::Equal, "next group");
    c.add(7, grid, group);
    c.lbz(4, COLOUR, 7);
    c.label("shown");
    c.lbzx(3, row, 4);
    c.add(6, table, 3);
    c.lbz(5, TAKEN, 6);
    c.cmpi(5, 0);
    c.go_if(If::Equal, "show");
    c.addi(4, 4, 1);
    c.cmp(4, n);
    c.go_if(If::Less, "shown");
    c.li(4, 0);
    c.go("shown");
    c.label("show");
    c.stb(4, COLOUR, 7);
    c.cmpi(square, 0);
    c.go_if(If::Less, "next group");
    c.add(6, grid, square);
    c.li(5, -1);
    c.stb(5, BADGE, 6);
    c.label("next group");
    c.addi(row, row, 5);
    c.addi(group, group, 1);
    c.cmpi(group, 9);
    c.go_if(If::Less, "group");
}
/// Yoshi and the new coloured ones are one group: if a team has any of them, both squares are taken.
fn one_yoshi(c: &mut Code, y: &Square, own: i32, (link, settings, grid, table): (u32, u32, u32, u32)) {
    c.li(5, 0);
    c.addi(6, grid, PICKS);
    c.label("team");
    c.li(3, 9);
    c.count(3);
    c.label("player");
    c.lbz(3, 0, 6);
    c.addi(6, 6, 1);
    c.cmpi(3, YOSHI); // a new one has the ID of his base
    c.go_if(If::Equal, "held");
    c.again("player");
    c.addi(5, 5, 1);
    c.cmpi(5, 2);
    c.go_if(If::Less, "team");
    c.li(7, 0);
    c.go("mark");
    // the badge of that team, as the game finds it
    c.label("held");
    c.lbz(3, PLAYER, table);
    c.cmpi(5, 0);
    c.go_if(If::Equal, "badge");
    c.lbz(4, 0x10, settings);
    c.cmpi(4, 0);
    c.go_if(If::Not, "two players");
    c.x(26, 3, 3, 0); // cntlzw
    c.w(0x5463D97E); // srwi r3, r3, 5: 1 if it was 0
    c.go("badge");
    c.label("two players");
    c.lbz(3, PLAYER + 1, table);
    c.label("badge");
    c.addi(link, 3, 1);
    c.li(7, 1);
    c.label("mark");
    c.stb(7, TAKEN + YOSHI, table); // a random team looks here
    c.addi(8, link, -1);
    c.lis(3, high(SQUARES));
    c.lbz(3, low(SQUARES) + own, 3);
    c.cmpi(3, YOSHI); // not covered by a new page
    c.go_if(If::Not, "covered");
    c.stb(8, BADGE + own, grid);
    // also when nobody has one any more: the loader clears that square only while a new character is in play
    c.label("covered");
    c.lis(3, high(y.shown));
    c.lbz(3, low(y.shown), 3);
    c.cmpi(3, y.page as i32 + 1);
    c.go_if(If::Not, "draw end");
    c.stb(8, BADGE + y.cell as i32, grid);
}
/// Before the cursor looks at the squares: the loader has cleared the one with the new Yoshis, because it knows only those.
fn moving(c: &mut Code, y: &Square) {
    c.label("move");
    c.d(37, 1, 1, -0x20); // stwu
    c.stw(3, 8, 1);
    c.stw(4, 12, 1);
    c.lis(3, high(YOSHI_HELD));
    c.lwz(3, low(YOSHI_HELD), 3);
    c.cmpi(3, 0);
    c.go_if(If::Equal, "move end");
    c.lis(4, high(y.shown));
    c.lbz(4, low(y.shown), 4);
    c.cmpi(4, y.page as i32 + 1);
    c.go_if(If::Not, "move end");
    c.addi(3, 3, -1);
    c.lis(4, high(GRID));
    c.stb(3, low(GRID) + BADGE + y.cell as i32, 4);
    c.label("move end");
    c.lwz(3, 8, 1);
    c.lwz(4, 12, 1);
    c.addi(1, 1, 0x20);
    c.w(MOVE.1);
    c.back();
}
/// L on a picked character. The game tries only the next colour, and does not look whether the first one is free after the fifth. This goes on
/// to the next colour that nobody has. r9 = group, r10 = colour, r26 = place in the team; r0 must stay.
fn cycle(c: &mut Code) {
    let (row, team) = (8, 7);
    c.label("cycle 0");
    c.mr(team, 27);
    c.go("cycle");
    c.label("cycle 1");
    c.mr(team, 31);
    c.label("cycle");
    c.if_duplicates(3, 4, "as before");
    c.mulli(5, 9, 10);
    c.address(row, PAIRS);
    c.add(row, row, 5);
    c.mr(5, 10);
    c.label("next");
    c.addi(5, 5, 1);
    c.cmpi(5, 5);
    c.go_if(If::NotLess, "first");
    c.add(3, 5, 5);
    c.lhax(6, row, 3);
    c.cmpi(6, -1);
    c.go_if(If::Not, "there is one");
    c.label("first");
    c.li(5, 0);
    c.lhax(6, 0, row); // lhax r6, 0, r8
    c.label("there is one");
    c.cmp(5, 10);
    c.go_if(If::Equal, "cycle end"); // all others are taken
    c.address(4, GRID + PICKS as u32 - 1);
    c.li(3, 18);
    c.count(3);
    c.label("who");
    c.d(35, 3, 4, 1); // lbzu
    c.cmp(3, 6);
    c.go_if(If::Equal, "next");
    c.again("who");
    c.mulli(4, team, 9);
    c.w(0x5743063E); // clrlwi r3, r26, 24
    c.add(4, 4, 3);
    c.address(3, GRID + PICKS as u32);
    c.x(215, 6, 3, 4); // stbx
    c.label("cycle end"); // behind the game's own code for this
    c.mflr(3);
    c.addi(3, 3, 0x150);
    c.mtlr(3);
    c.back();
    c.label("as before");
    c.w(CYCLE[0].1);
    c.back();
}
/// Before the game fills a team by chance: it always takes the first colour of a group. So groups of which somebody has a colour are out,
/// as in the older game. r0, r5 and r6 must stay.
fn random(c: &mut Code) {
    c.label("random");
    c.w(RANDOM.1); // r29 = r3
    c.lis(3, high(SETTINGS + 7));
    c.lbz(3, low(SETTINGS + 7), 3);
    c.cmpi(3, 5);
    c.go_if(If::Equal, "random end");
    c.if_duplicates(3, 4, "random end");
    c.address(3, TABLE);
    c.li(4, 1);
    c.address(12, GRID + PICKS as u32);
    c.li(11, 18);
    c.label("one pick");
    c.lbz(10, 0, 12);
    c.addi(12, 12, 1);
    c.cmpi(10, 255);
    c.go_if(If::Equal, "no colours");
    c.address(9, COLOURS);
    c.li(8, 0);
    c.label("find");
    c.lbzx(7, 9, 8);
    c.cmp(7, 10);
    c.go_if(If::Equal, "found");
    c.addi(8, 8, 1);
    c.cmpi(8, 45);
    c.go_if(If::Less, "find");
    c.go("no colours");
    c.label("found");
    c.li(7, 5);
    c.x(459, 8, 8, 7); // divwu
    c.mulli(8, 8, 5);
    c.add(9, 9, 8);
    c.li(8, 0);
    c.label("whole group");
    c.lbzx(7, 9, 8);
    c.cmpi(7, 255);
    c.go_if(If::Equal, "no colours");
    c.add(7, 7, 3);
    c.stb(4, TAKEN, 7);
    c.addi(8, 8, 1);
    c.cmpi(8, 5);
    c.go_if(If::Less, "whole group");
    c.label("no colours");
    c.addi(11, 11, -1);
    c.cmpi(11, 0);
    c.go_if(If::Not, "one pick");
    c.label("random end");
    c.back();
}
/// The code, and the places in the program that call it: (address, original instruction, new one).
fn code(rule: Rule, yoshi: Option<&Square>, own_yoshi: i32) -> (Vec<u32>, Vec<(u32, u32, u32)>) {
    let yoshi = yoshi.filter(|_| rule == Rule::Superstar); // the other rules know no such group
    if rule == Rule::Mixed || (rule == Rule::Superstar && yoshi.is_none()) {
        return (vec![], vec![]); // the loader alone, or the game alone, is enough
    }
    let mut c = Code::new(ROOM);
    draw(&mut c, rule, yoshi, own_yoshi);
    if let Some(y) = yoshi {
        moving(&mut c, y);
    }
    if rule == Rule::Sluggers {
        cycle(&mut c);
        random(&mut c);
    }
    let (mut words, labels) = c.finish();
    if rule == Rule::Sluggers {
        for (i, ((at, _), to)) in CYCLE.into_iter().chain([RANDOM]).zip(["cycle 0", "cycle 1", "random"]).enumerate() {
            let (k, new) = ((labels[["new 0", "new 1", "new 2"][i]] - ROOM) as usize / 4, call(at, labels[to]));
            words[k] |= new >> 16;
            words[k + 1] |= new & 0xFFFF;
        }
    }
    let mut places = vec![(DRAW.0, DRAW.1, call(DRAW.0, labels["draw"]))];
    if yoshi.is_some() {
        places.push((MOVE.0, MOVE.1, call(MOVE.0, labels["move"])));
    }
    (words, places)
}
/// The lines that put it into memory.
pub fn lines(rule: Rule, yoshi: Option<&Square>, disc: &Disc) -> Res<Vec<String>> {
    let word = |a: u32| u32be(&disc.dol, disc.place(a));
    let own = (0..36).find(|i| disc.dol[disc.place(SQUARES + i)] as i32 == YOSHI).unwrap_or(0);
    let (words, places) = code(rule, yoshi, own as i32);
    if words.is_empty() {
        return Ok(vec![]);
    }
    if places.iter().any(|p| word(p.0) != p.1) {
        return input("The game on this disc image is not the expected one.");
    }
    let hex = |w: &mut dyn Iterator<Item = u32>| w.map(|w| format!("{w:08X}")).collect::<String>();
    let mut all = vec![(ROOM, hex(&mut words.iter().copied()), hex(&mut (0..words.len() as u32).map(|i| word(ROOM + 4 * i))))];
    all.extend(places.iter().map(|p| (p.0, format!("{:08X}", p.2), format!("{:08X}", p.1))));
    Ok(all.into_iter().map(|(at, new, old)| format!("<memory offset=\"0x{at:08X}\" value=\"{new}\" original=\"{old}\"/>")).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    const SQUARE: Square = Square { page: 0, cell: 5, shown: 0x817D3003 };
    fn to(at: u32, w: u32) -> u32 {
        at.wrapping_add((((w & 0x3FFFFFC) << 6) as i32 >> 6) as u32)
    }
    #[test]
    fn nothing_changes_unless_somebody_says_so() {
        for (rule, y) in [(Rule::Mixed, Some(&SQUARE)), (Rule::Mixed, None), (Rule::Superstar, None)] {
            assert!(code(rule, y, 7).0.is_empty() && code(rule, y, 7).1.is_empty());
        }
    }
    #[test]
    fn every_call_stays_in_or_goes_to_the_game() {
        for (rule, y, calls) in [(Rule::Superstar, Some(&SQUARE), vec![]), (Rule::Sluggers, None, vec![STORE, INVALIDATE, STORE, INVALIDATE, STORE, INVALIDATE, UNLOCKED])] {
            let (w, places) = code(rule, y, 7);
            let end = ROOM + 4 * w.len() as u32;
            assert!(end <= 0x80006C48, "the room ends there");
            let all: Vec<(u32, u32)> = (0u32..).zip(&w).filter(|(_, w)| *w >> 26 == 18).map(|(i, w)| (*w & 1, to(ROOM + 4 * i, *w))).collect();
            assert_eq!(all.iter().filter(|x| x.0 == 1).map(|x| x.1).collect::<Vec<_>>(), calls);
            assert!(all.iter().filter(|x| x.0 == 0).all(|x| (ROOM..end).contains(&x.1)));
            assert!(places.iter().all(|p| p.2 >> 26 == 18 && p.2 & 1 == 1 && (ROOM..end).contains(&to(p.0, p.2))));
        }
    }
    /// The two known codes for duplicates write here, in every frame. A place that both change would break one of them.
    #[test]
    fn the_codes_for_duplicates_keep_their_places() {
        let theirs =
            [0x80067BAC, 0x80067BC8, 0x80067BE4, 0x80067C00, 0x80067C1C, 0x8064ECE8, 0x8064EC38, 0x8064EC28, 0x8064F394, 0x8004E548, 0x806553F8, 0x8004E6B0, 0x806553D4u32];
        assert!([DRAW, MOVE, CYCLE[0], CYCLE[1], RANDOM].iter().all(|p| !theirs.contains(&p.0)));
        assert!(theirs.contains(&DUPLICATES.0), "this is how we see that the code is on");
    }
    #[test]
    fn names() {
        assert!(ALL.iter().all(|r| Rule::find(r.1).ok() == Some(r.0) && r.0.id() == r.1));
        assert!(Rule::find("pink").is_err());
    }
}
