// The hazards of Super Sluggers' stadiums. This code stands in the file with the moving things of a stadium, behind the models, so it is in
// memory only while that stadium is played. `build.py` compiles it, `loader/pages.s` puts it in place and calls `load`.
//
// The game has a list of objects per stadium and calls each one's `update` once per frame. Everything that must come back in a replay stands
// in the objects themselves (`own`): the game copies them. There is no global state. Random numbers come from the game's `rng`, whose seed
// belongs to the match, so two consoles in an online game see the same.
//
// Units: metres and frames (60 per second). The ball has y upwards; the objects have it downwards. z points to the outfield.
// The numbers of the rules are those of Super Sluggers' own code, see DEVELOPING.md, "Hazards".
#![feature(no_core, lang_items, intrinsics, rustc_attrs, auto_traits)]
#![no_core]
#![no_std]
#![allow(internal_features, dead_code, function_casts_as_integer)]
#[macro_use]
mod mini;
use mini::*;

//@ osAlloc 0x800ACFD0
//@ memset 0x8000540C
//@ memcpy 0x800054F4
//@ initTable 0x800BDD74
//@ initEntry 0x800BDC88
//@ storeDrawArgs 0x800BD548
//@ setTranslation 0x800B9880
//@ setRotation 0x800B98E0
//@ setScale 0x800B9914
//@ sqrtf_mag 0x80076398
//@ sndStart 0x800C836C
//@ processFile 0x806F8DFC
//@ statusFlag 0x806F8430
//@ rng 0x806F7004
//@ ballFree 0x80645688
//@ knockOut 0x80664438
//@ angleOf 0x806DEC20
//@ burn 0x806648D8
//@ sine 0x800A0F2C
//@ cosine 0x800A0F50
//@ angle_xy 0x806DEBD4
//@ checkCollision 0x8063F9A8
//@ hold_ball 0x806456B4
//@ shake 0x80653EE4
//@ storeCache 0x8006E8C4
//@ ICInvalidateRange 0x8006E94C
//@ readPictures 0x800C0770
//@ newEffect 0x80033A24
//@ bombBlast 0x8078680C
//@ bombBlastMoves 0x80786410
//@ cancelAllFielderCatches 0x806666DC
//@ foul_isBallWithin3mFair 0x806F6E00
//@ QueueTextToDisplay 0x806989AC
//@ setDeadBall_homeRun 0x80649038
//@ setDeadBall_groundRuleDoubleOrBallDead 0x80648F18
extern "C" {
    fn osAlloc(align: u32, size: u32) -> *mut u8;
    fn memset(p: *mut u8, v: i32, n: u32);
    fn initTable(n: u32) -> *mut u8;
    fn initEntry(table: *mut u8, index: u32, slot: u32, layout: u32, anim: u32, skin: u32);
    fn storeDrawArgs(entry: *mut u8, n: u32, a: u32, b: u32, c: u32, d: u32);
    fn setTranslation(o: *mut Obj, x: f32, y: f32, z: f32);
    fn setRotation(o: *mut Obj, x: f32, y: f32, z: f32);
    fn setScale(o: *mut Obj, x: f32, y: f32, z: f32);
    fn sqrtf_mag(v: *const V) -> f32;
    fn sndStart(id: u32, volume: u32, pan: u32, aux: u32) -> u32;
    fn processFile(types: *const u8, n: u32, file: *mut u32, first: *mut u32);
    fn statusFlag();
    fn rng(max: i32) -> i32;
    fn ballFree();
    fn knockOut(fielder: i32, angle: i32) -> i32;
    fn angleOf(x: f32, z: f32) -> i32;
    fn burn(fielder: i32, kind: i32);
    fn sine(a: f32) -> f32;
    fn cosine(a: f32) -> f32;
    fn angle_xy(x: f32, y: f32) -> f32; // from the x axis
    fn hold_ball(); // it stays where it is, as in one of the game's plants, until ballFree
    fn shake(); // the camera
    fn storeCache(p: u32, size: u32);
    fn ICInvalidateRange(p: u32, size: u32);
    fn readPictures(file: u32);
    fn newEffect(update: u32, order: i32, kind: i32, particles: i32, all: i32, id: u32) -> *mut u32;
    // the bomb of the minigame Piranha Panic
    fn bombBlast(effect: *mut u32, at: *mut V);
    fn bombBlastMoves(effect: *mut u32) -> i32;
    fn cancelAllFielderCatches();
    fn foul_isBallWithin3mFair(x: f32, z: f32) -> i32;
    fn QueueTextToDisplay(banner: i32, unused: i32);
    // as when the ball falls into the stands, with the banner; what follows the game does by itself
    fn setDeadBall_homeRun();
    fn setDeadBall_groundRuleDoubleOrBallDead();
    fn checkCollision(ray: *const Ray, hit: *mut Ray, how: i32, ball: i32) -> i32;
}

/// One of the game's stadium objects.
#[repr(C)]
struct Obj {
    control: [u8; 0x44],
    world: [f32; 12],
    model: u32,
    triangles: u32,
    update: u32,
    on_hit: u32,
    before: u32,
    after: u32,
    effect: u32,
    flags: u8, // 0x80 visible, 0x40 solid, 0x20 fades with the distance
    _91: u8,
    alpha: u8,
    node: u8,
    faces: u16,
    bone: u16,
    pass: u8,
    _99: u8,
    shadow: u8,
    _9b: u8,
    index: u8,
    kind: u8,
    _9e: u16,
    // from here on it is ours
    state: i32,
    time: i32,
    pause: i32,
    spare: i32,
    x: f32,
    y: f32,
    z: f32,
    high: f32,
    was: f32,
    turn: f32,
    m0: i32,
    m1: i32,
    m2: i32,
    m3: i32,
    voice: i32,
    _more0: i32,
    // what moves smoothly, see `act`: `_more0` which animations, and the time in this one and the one before. `then` of object 0: the file
    now: f32,
    then: f32,
}
#[repr(C)]
struct Ray {
    a: V,
    b: V,
}
#[repr(C)]
struct V {
    x: f32,
    y: f32,
    z: f32,
}

// ---- the game's memory ----
const BALL: u32 = 0x8089_0B38;
const BALL_VX: u32 = BALL + 0x180 + 0x198;
const BALL_AX: u32 = BALL + 0x180 + 0x1A4;
const LANDING: u32 = BALL + 0x180 + 0x1C8; // x and z of where it will come down
const BALL_RESULT: u32 = BALL + 0x1B7A; // s16: -1 foul, 0 in the air, 1 on the ground, 2 fielded, 3 caught
const BALL_FIRST: u32 = BALL + 0x1B8E; // s16: the fielder who had it first in this play, -1: nobody yet
const BALL_STATE: u32 = BALL + 0x1BC9; // 0 hit, 1 held, 2 thrown, 3 loose
const BALL_DEAD: u32 = BALL + 0x1BD1;
const BALL_ROLLS: u32 = BALL + 0x1BE4;
const BALL_WAS_DOWN: u32 = BALL + 0x1BC6; // it is settled that it is fair
const BALL_BOUNCES: u32 = BALL + 0x1BD6; // u8: how often it was down before somebody had it
const BALL_HELD: u32 = BALL + 0x1BF3; // since hold_ball
const BALL_TOUCHED: u32 = BALL + 0x1BF1; // the ball has hit something of the stadium in this play
const BALL_HOW_FOUL: u32 = BALL + 0x1BC7; // 0: it will not be foul
const GUESS: u32 = 0x8089_09A4; // what the game expects of the hit: 2 fair, 3 foul, 4 a home run, 5 a fair bunt, 6 a foul bunt
const PARK_FILE: u32 = 0x8036_E54C;
const CAMERAS: u32 = 0x803C_639C;
const LOGIC: u32 = 0x8089_298C;
const AT_BAT: u32 = LOGIC + 4; // the team
const SIDE: u32 = LOGIC + 0xC; // 0 the away team is at bat, 1 the home team
const BATTER: u32 = LOGIC + 0xDC; // away, home
const STATUS: u32 = LOGIC + 0x11E; // 0 before a play, 1 at bat, 2 the ball is live
const FIELDERS: u32 = 0x8088_F368;
const FIELDER: u32 = 0x268;
const SPEED: u32 = 0x30; // x, z
const DOWN: u32 = 0x210; // knocked out
const BURNS: u32 = 0x20F;
const INNINGS: u32 = 0x800E_8754; // of this game
const ACTION: u32 = 0x259; // 2 = dive
const THINGS: u32 = 0x8089_61C4; // the frame of the stadium objects
const MODELS: u32 = 0x8036_E548 + 0x60 + 12;
const BALL_MODELS: u32 = 0x8036_E548 + 0x60 + 4; // the table of the ball, its shadow and its markers, like ours at MODELS
const SELECTED: u32 = 0x8089_2750 + 0xB0; // s16: the fielder that a player moves, or whom the computer sends to the ball
const TRAIL: u32 = 0x8086_2788; // how strong the trail of the ball is, 0 to 255
const TRAIL_ON: u32 = 0x8089_38D0;
/// A Gecko code writes OFF here for stadiums without hazards, see GUIDE.md. Free memory of the game, behind the variable of the loader.
const SWITCH: u32 = 0x803C_6650;
const OFF: u32 = 0x4E4F_485A; // "NOHZ"

#[inline(always)]
unsafe fn u8at(a: u32) -> u8 { volatile_load(a as *const u8) }
#[inline(always)]
unsafe fn i16at(a: u32) -> i32 { volatile_load(a as *const i16) as i32 }
#[inline(always)]
unsafe fn i32at(a: u32) -> i32 { volatile_load(a as *const i32) }
#[inline(always)]
unsafe fn u32at(a: u32) -> u32 { volatile_load(a as *const u32) }
#[inline(always)]
unsafe fn f32at(a: u32) -> f32 { volatile_load(a as *const f32) }
#[inline(always)]
unsafe fn putf(a: u32, v: f32) { volatile_store(a as *mut f32, v) }
#[inline(always)]
unsafe fn put8(a: u32, v: u8) { volatile_store(a as *mut u8, v) }
#[inline(always)]
unsafe fn put16(a: u32, v: i32) { volatile_store(a as *mut i16, v as i16) }
#[inline(always)]
unsafe fn put32(a: u32, v: u32) { volatile_store(a as *mut u32, v) }

unsafe fn length(x: f32, y: f32, z: f32) -> f32 {
    let v = V { x: x, y: y, z: z };
    sqrtf_mag(&v)
}
fn abs(x: f32) -> f32 { if x < 0.0 { 0.0 - x } else { x } }
fn between(x: f32, low: f32, high: f32) -> f32 { if x < low { low } else if x > high { high } else { x } }
#[inline(always)]
unsafe fn obj(i: u32) -> *mut Obj { (u32at(THINGS) + i * 0xE8) as *mut Obj }
unsafe fn show(o: *mut Obj, on: bool) { (*o).flags = if on { (*o).flags | 0x80 } else { (*o).flags & 0x7F } }
unsafe fn model(o: *mut Obj, n: u32) { (*o).model = u32at(MODELS) + 0x34 + n * 0x90 }
unsafe fn place(o: *mut Obj) { setTranslation(o, (*o).x, 0.0 - (*o).y, (*o).z) }
unsafe fn live() -> bool { u8at(STATUS) == 2 && u8at(BALL_DEAD) == 0 }
/// The ball flies or rolls and nobody has it.
unsafe fn ball_is_free() -> bool { live() && u8at(BALL_STATE) != 1 && i16at(BALL_RESULT) < 3 }
/// The same, and it is not a throw. In Super Sluggers a throw touches only what has a mark for it (0x8012E4F0): pipes, Freezies, tables, Cheep
/// Cheeps, graves and the Bob-omb. It passes everything else.
unsafe fn ball_is_hit() -> bool { ball_is_free() && u8at(BALL_STATE) != 2 }
/// A batted ball has touched something of the stadium, and the play goes on, also where it would have been foul. The game has guessed at the hit
/// that it will be foul, and then the batter stays where he is: he has to run now. If it does come down foul, it is foul as always.
unsafe fn in_play() {
    let guess = u8at(GUESS);
    if u8at(BALL_STATE) == 0 && i16at(BALL_RESULT) >= 0 && (guess == 3 || guess == 6) {
        put8(GUESS, guess - 1);
        put8(BALL_HOW_FOUL, 0);
    }
}
/// The ball goes another way from now on.
unsafe fn send_ball(x: f32, y: f32, z: f32) {
    in_play();
    putf(BALL_VX, x);
    putf(BALL_VX + 4, y);
    putf(BALL_VX + 8, z);
    putf(BALL_AX, 0.0);
    putf(BALL_AX + 4, 0.0);
    putf(BALL_AX + 8, 0.0);
    if y > 0.02 {
        put8(BALL_ROLLS, 0);
    }
    put8(BALL_TOUCHED, 1);
    ballFree();
}
/// The ball has come back from something that counts like a wall or the ground: it is down, so whoever catches it now has no out. The game does
/// the same at its walls (`fairOrFoulBall`), and Super Sluggers in 0x8012F6AC.
unsafe fn down() {
    if i16at(BALL_RESULT) == 0 {
        put16(BALL_RESULT, 1);
        put8(BALL_WAS_DOWN, 1);
        if foul_isBallWithin3mFair(f32at(BALL), f32at(BALL + 8)) != 0 {
            QueueTextToDisplay(4, 1);
        }
    }
    let n = u8at(BALL_BOUNCES);
    if n != 255 {
        put8(BALL_BOUNCES, n + 1);
    }
}
/// The same, and who is about to catch it stops.
unsafe fn off_the_wall() {
    down();
    cancelAllFielderCatches();
}
/// All with the volume of the older game's loud hazards.
unsafe fn sound(n: u32) { sound_at(n, 110) }
unsafe fn sound_at(n: u32, volume: u32) {
    (*obj(0)).voice = sndStart(n, volume, 63, 0) as i32; // -1: it is not in memory. For tests
}

// ---- what comes from the program ----
/// The kinds of stadium, and how many models of each. The order of the models is that of `app/src/hazards.rs`.
const PEACH: u32 = 1;
const WARIO: u32 = 2;
const PLAYROOM: u32 = 3;
const CASTLE: u32 = 4;
const PARK: u32 = 5;
const JUNGLE: u32 = 6;
const MANSION: u32 = 7;
const SHIP: u32 = 8;
const NIGHT: u32 = 0x100;

/// Object 0 of every stadium: it shows nothing and notices when a play, a batter or a half inning begins.
unsafe fn begin(o: *mut Obj) -> i32 {
    let (status, team) = (u8at(STATUS) as i32, i32at(AT_BAT));
    // the batters stand in the order away, home, but the teams in the order of the players
    let batter = i32at(BATTER + 4 * u32at(SIDE)) + 1;
    let before = (*o).state;
    (*o).state = status + 1;
    if status != 0 || before == 1 {
        return 0;
    }
    // 1 = a new play, 2 = also another batter, 3 = also the other team
    if (*o).time != team + 1 {
        (*o).time = team + 1;
        (*o).pause = batter;
        3
    } else if (*o).pause != batter {
        (*o).pause = batter;
        2
    } else {
        1
    }
}

/// `file`: the file with the models, `what`: kind and number of models. Takes the place of the function that sets up Mario Stadium.
#[no_mangle]
unsafe extern "C" fn load(file: *mut u32, what: u32) {
    let (kind, night, models) = (what >> 16 & 0xFF, what >> 16 & NIGHT, what & 0xFFFF);
    let off = u32at(SWITCH) == OFF;
    let count = if off {
        1
    } else if kind == PEACH {
        if night != 0 { DARK + 1 } else { 1 + FREEZIES + PIECES }
    } else if kind == WARIO {
        24
    } else if kind == PLAYROOM {
        LINK + LINKS
    } else if kind == CASTLE {
        DROP + 8 * DROPS
    } else if kind == PARK {
        if night != 0 { PLANT + 6 + 2 * 5 } else { PLANT + 2 * 3 }
    } else if kind == JUNGLE {
        STAVE + STAVES + SCENTS + if night != 0 { FIRES + 7 } else { 0 }
    } else if kind == MANSION {
        GHOST + 3
    } else {
        if night != 0 { WAVES + 1 } else { 1 + TABLES }
    };
    // the entries: our code, the pictures, then the models
    let types = osAlloc(4, 64);
    memset(types, 2, 64);
    *types = 0;
    *types.add(1) = 1;
    let first = osAlloc(4, 4 * (models + 2)) as *mut u32;
    put32(THINGS + 0x34, first as u32);
    processFile(types, models + 2, file, first);
    let table = initTable(models);
    put32(MODELS, table as u32);
    put8(THINGS + 0x6D, models as u8);
    let mut i = 0;
    while i < models {
        initEntry(table, i, i, *file.add(2 + 2 * i as usize), 0, 0);
        let entry = (table as u32 + 0x34 + i * 0x90) as *mut u8;
        storeDrawArgs(entry, 4, u32at(THINGS + 0x20), u32at(THINGS + 0x24), u32at(THINGS + 0x28), u32at(THINGS + 0x2C));
        i = i + 1;
    }
    let size = count * 0xE8;
    put32(THINGS + 0x30, count);
    let objects = osAlloc(0x20, size);
    memset(objects, 0, size);
    put32(THINGS, objects as u32);
    let saved = osAlloc(0x20, size);
    memset(saved, 0, size);
    put32(THINGS + 4, saved as u32);
    put32(THINGS + 0x18, statusFlag as u32);
    put32(THINGS + 0x1C, 0);
    put32(THINGS + 0x48, 0); // no boxes: we look for the ball ourselves
    let mut i = 0;
    while i < count {
        let o = obj(i);
        (*o).alpha = 255;
        (*o).bone = 0xFFFF;
        (*o).pass = 1;
        (*o).index = i as u8;
        (*o).flags = 0;
        model(o, 0);
        setTranslation(o, 0.0, 0.0, 0.0);
        i = i + 1;
    }
    (*obj(0)).spare = night as i32;
    put32(&raw const (*obj(0)).then as u32, file as u32);
    if off {
        // object 0 alone, which shows nothing. Only the lines of the mansion still glow
        if kind == MANSION {
            lines_load(file, models);
            (*obj(0)).update = glow as u32;
        } else if kind == JUNGLE {
            roots_load();
            (*obj(0)).update = roots as u32;
        }
    } else if kind == PEACH {
        peach_load(night != 0, file);
        (*obj(0)).update = peach as u32;
    } else if kind == WARIO {
        wario_load();
        (*obj(0)).update = wario as u32;
    } else if kind == PLAYROOM {
        playroom_load(file);
        (*obj(0)).update = playroom as u32;
    } else if kind == CASTLE {
        castle_load(file, models);
        (*obj(0)).update = castle as u32;
    } else if kind == PARK {
        park_load(file, models);
        (*obj(0)).update = park as u32;
    } else if kind == JUNGLE {
        jungle_load(file);
        roots_load();
        (*obj(0)).update = jungle as u32;
    } else if kind == MANSION {
        mansion_load(file, models);
        (*obj(0)).update = mansion as u32;
    } else {
        ship_load(file, models);
        (*obj(0)).update = ship as u32;
    }
}
trait Add1 { unsafe fn add(self, n: usize) -> Self; }
impl Add1 for *mut u8 { #[inline(always)] unsafe fn add(self, n: usize) -> *mut u8 { (self as u32 + n as u32) as *mut u8 } }
impl Add1 for *mut u32 { #[inline(always)] unsafe fn add(self, n: usize) -> *mut u32 { (self as u32 + 4 * n as u32) as *mut u32 } }

// ---- What moves smoothly ----
// `Alive` in hazards.rs keeps the points of a model in the poses of its animations. Here they slide from one to the next. What is drawn depends
// only on the object, so a replay shows the same.

/// One animation goes over into the next one in so many frames. Super Sluggers mixes them, too (0x8037FD78).
const MIX: i32 = 8;
/// From now on the object is at this time of animation `clip` of its model. Once per frame. In `_more0`: the animation + 1, 0 is none, the one
/// before, and how many frames that is still mixed in.
unsafe fn act(o: *mut Obj, clip: i32, time: f32) {
    let was = (*o)._more0 & 0xFF;
    if was != clip + 1 {
        (*o).then = (*o).now;
        (*o)._more0 = clip + 1 | was << 8 | if was == 0 { 0 } else { MIX << 16 };
    } else if (*o)._more0 >> 16 > 0 {
        (*o)._more0 = (*o)._more0 - 0x10000;
    }
    (*o).now = time;
}
/// The next `act` starts without mixing.
unsafe fn rest(o: *mut Obj) { (*o)._more0 = 0 }
/// -1: none.
unsafe fn clip_of(o: *mut Obj) -> i32 { ((*o)._more0 & 0xFF) - 1 }
/// What moves in model `n`: see `moving` in hazards.rs.
unsafe fn moves_of(n: u32) -> u32 {
    let file = u32at(&raw const (*obj(0)).then as u32);
    let list = file + u32at(file + 4 * (2 + 2 * u8at(THINGS + 0x6D) as u32));
    list + u32at(list + 4 * n)
}
/// Two poses of an animation and how far it is from one to the other.
unsafe fn between_poses(entry: u32, clip: i32, time: f32) -> (u32, u32, f32) {
    let c = entry + 4 + 16 * clip as u32;
    let (first, n) = (u32at(c), u32at(c + 4));
    let x = time / f32at(c + 8);
    let k = x as i32 as u32;
    let part = x - k as f32;
    if u32at(c + 12) != 0 {
        // in a circle
        let k = k - whole(k as i32, n as i32) as u32 * n;
        return (first + k, first + if k + 1 == n { 0 } else { k + 1 }, part);
    }
    if k + 1 >= n { (first + n - 1, first + n - 1, 0.0) } else { (first + k, first + k + 1, part) }
}
/// Puts the points of model `n` where they belong: as `act` says for this object. Only one object can show a model that moves, or all that show it
/// are in the same pose.
unsafe fn pose(o: *mut Obj, n: u32) {
    let entry = moves_of(n);
    let clips = (*o)._more0;
    let now = between_poses(entry, (clips & 0xFF) - 1, (*o).now);
    let mix = clips >> 16;
    let then = if mix > 0 { between_poses(entry, (clips >> 8 & 0xFF) - 1, (*o).then) } else { now };
    slide(n, entry, now, then, mix as f32 / (MIX + 1) as f32);
}
/// The same at this time of an animation, mixed with nothing.
unsafe fn pose_at(n: u32, clip: i32, time: f32) {
    let entry = moves_of(n);
    let now = between_poses(entry, clip, time);
    slide(n, entry, now, now, 0.0);
}
unsafe fn slide(n: u32, entry: u32, now: (u32, u32, f32), then: (u32, u32, f32), mix: f32) {
    let file = u32at(&raw const (*obj(0)).then as u32);
    // the game has made addresses of the places of the models; that of the poses is still a place in the file
    let geometry = u32at(file + 4 * (3 + 2 * n));
    let ((a, b, p), (c, d, q)) = (now, then);
    let mut at = entry + 4 + 16 * u32at(entry);
    let (mut pieces, poses) = (u32at(at), u32at(at + 4));
    at = at + 8;
    while pieces != 0 {
        let (first, size) = (geometry + u32at(at), 6 * u32at(at + 4));
        at = at + 8;
        let (a, b, c, d) = (at + a * size, at + b * size, at + c * size, at + d * size);
        let mut k = 0;
        while k < size {
            let x = i16at(a + k) as f32;
            let mut x = x + (i16at(b + k) as f32 - x) * p;
            if mix > 0.0 {
                let y = i16at(c + k) as f32;
                x = x + (y + (i16at(d + k) as f32 - y) * q - x) * mix;
            }
            put16(first + k, x as i32);
            k = k + 2;
        }
        storeCache(first, size);
        at = at + (poses * size + 3 >> 2 << 2);
        pieces = pieces - 1;
    }
}

// ---- Peach Ice Garden ----
// Objects: 1 to 5 Freezies, 14 pieces of the last one that broke, at night 6 star rings, 5 spotlights and the darkness. Models: Freezie, 14 pieces,
// ring, spotlight, darkness.
const FREEZIES: u32 = 5;
const PIECES: u32 = 14;
const NIGHTLY: u32 = 1 + FREEZIES + PIECES;
const RINGS: u32 = 6;
const LIGHTS: u32 = 5;
/// The last object: of those that do not fade with the distance the game draws the last one first, after the stadium. So the darkness lies on the
/// stadium, and everything that comes behind it is as light as ever: spotlights, Freezies, players, the ball. Super Sluggers darkens its stadium only,
/// too: it multiplies the colours of all that has a number above 0x1000A by 8/255 (0x802FB778), like the stadium (0x804B8084). Other models have 0x10000.
const DARK: u32 = NIGHTLY + RINGS + LIGHTS;
/// For so long the ball cannot be seen (0x807993F8), then it gets its light. All is over after this time (0x807993FC).
const UNSEEN: i32 = 120;
const LIGHTS_OUT: i32 = 300;

unsafe fn freezie_place(i: u32) -> (f32, f32) {
    match_place(i, 20.0, 50.0, 35.0, 75.0)
}
unsafe fn match_place(i: u32, a: f32, b: f32, c: f32, d: f32) -> (f32, f32) {
    if i == 0 { (a, b) } else if i == 1 { (0.0 - a, b) } else if i == 2 { (c, d) } else if i == 3 { (0.0 - c, d) } else { (0.0, 95.0) }
}
unsafe fn peach_load(night: bool, file: *mut u32) {
    let mut i = 0;
    while i < FREEZIES {
        let o = obj(1 + i);
        (*o).shadow = 1;
        (*o).flags = 0x20;
        i = i + 1;
    }
    let mut i = 0;
    while i < PIECES {
        let p = obj(1 + FREEZIES + i);
        model(p, 1 + i);
        // where its middle is: the place of the first bone of its model
        let layout = u32at(file as u32 + 4 * (4 + 2 * i));
        let bone = layout + 0x20 + 0x1C * i16at(layout + 6) as u32;
        (*p).high = f32at(bone + 32);
        (*p).was = f32at(bone + 40);
        i = i + 1;
    }
    let mut i = 0;
    while night && i < RINGS + LIGHTS {
        let o = obj(NIGHTLY + i);
        if i < RINGS {
            model(o, 1 + PIECES);
            // x, height, z, turned to home base
            let (x, y, z, t) = if i < 2 { (32.0, 10.0, 51.0, 27.0) } else if i < 4 { (30.0, 18.0, 65.0, 15.0) } else { (13.0, 10.0, 60.0, 8.0) };
            let s = if i & 1 == 0 { 0.0 - 1.0 } else { 1.0 };
            (*o).x = x * s;
            (*o).y = y;
            (*o).z = z;
            (*o).turn = t * s;
            place(o);
            setRotation(o, 0.0, (*o).turn, 0.0);
        } else {
            model(o, 2 + PIECES);
        }
        i = i + 1;
    }
    if night {
        let o = obj(DARK);
        model(o, 3 + PIECES);
        (*o).before = unseen as u32;
    }
    peach_new(3, night);
}
unsafe fn peach_new(what: i32, night: bool) {
    let mut i = 0;
    while i < FREEZIES {
        let o = obj(1 + i);
        // broken ones come back with the next half inning
        if what == 3 {
            (*o).state = 0;
        }
        show(o, (*o).state == 0);
        i = i + 1;
    }
    (*obj(0)).m2 = 0;
    pieces(obj(0));
    let mut i = 0;
    while night && i < RINGS + LIGHTS {
        let o = obj(NIGHTLY + i);
        if i < RINGS {
            if what == 3 {
                (*o).state = 0;
            }
            show(o, (*o).state == 0);
        } else {
            show(o, false);
        }
        i = i + 1;
    }
    (*obj(0)).m1 = 0;
    if night {
        show(obj(DARK), false);
    }
}
/// How wide a Freezie is at this height. 5.2 m high, widest near the ground.
fn freezie_width(y: f32) -> f32 { if y < 2.6 { 2.4 } else { 2.4 - (y - 2.6) * 0.75 } }

unsafe extern "C" fn peach(me: *mut Obj) {
    let night = (*me).spare != 0;
    let new = begin(me);
    if new != 0 {
        peach_new(new, night);
    }
    // they slide 10 m to both sides and back in ten seconds
    let t = (*me).m0 + 1;
    (*me).m0 = if t >= 600 { 0 } else { t };
    let t = (*me).m0 as f32;
    let slide = if t < 300.0 { 20.0 * (t * 0.0033333334 - 0.5) } else { 20.0 * (1.5 - t * 0.0033333334) };
    let mut i = 0;
    while i < FREEZIES {
        freezie(obj(1 + i), i, slide);
        i = i + 1;
    }
    pieces(me);
    if night {
        rings(me);
    }
}
/// The pieces of a broken Freezie fly apart and fall through the ice. After a third of a second they flicker, as in Super Sluggers.
unsafe fn pieces(me: *mut Obj) {
    let left = (*me).m2;
    if left == 0 - 1 {
        return;
    }
    (*me).m2 = left - 1;
    let t = (50 - left) as f32;
    let mut i = 0;
    while i < PIECES {
        let p = obj(1 + FREEZIES + i);
        let far = 1.0 / length((*p).high, 0.4, (*p).was) * 0.09 * t;
        setTranslation(p, (*me).x + (*p).high * far, 0.0 - t * (0.07 - t * 0.0035), (*me).z + (*p).was * far);
        setRotation(p, (*p).was * t * 0.8, 0.0, (*p).high * t * 0.8);
        show(p, left > 0 && (left > 30 || left & 1 == 0));
        i = i + 1;
    }
}
unsafe fn freezie(o: *mut Obj, i: u32, slide: f32) {
    if (*o).state != 0 {
        return;
    }
    let (x, z) = freezie_place(i);
    let right = x + slide > (*o).x;
    (*o).x = x + slide;
    (*o).z = z;
    place(o);
    if (*o).pause > 0 {
        (*o).pause = (*o).pause - 1;
    }
    if !live() {
        return;
    }
    // the players cannot walk through it, but who dives into it breaks it
    let mut k = 0;
    while k < 9 {
        let f = FIELDERS + k * FIELDER;
        let (dx, dz) = (f32at(f) - (*o).x, f32at(f + 8) - (*o).z);
        let d = length(dx, 0.0, dz);
        if d < 2.7 && d > 0.01 {
            if u8at(f + ACTION) == 2 {
                shatter(o);
                return;
            }
            // out of it, and a bit to the side that it leaves: who runs straight at it must not get stuck
            let (nx, nz) = (dx / d, dz / d);
            let side = if (nz > 0.0) == right { 0.06 } else { 0.0 - 0.06 };
            putf(f, (*o).x + nx * 2.7 - nz * side);
            putf(f + 8, (*o).z + nz * 2.7 + nx * side);
        }
        k = k + 1;
    }
    if !ball_is_free() || (*o).pause > 0 {
        return;
    }
    let (bx, by, bz) = (f32at(BALL), f32at(BALL + 4), f32at(BALL + 8));
    if by > 5.4 {
        return;
    }
    let (dx, dz) = (bx - (*o).x, bz - (*o).z);
    let d = length(dx, 0.0, dz);
    let (vx, vy, vz) = (f32at(BALL_VX), f32at(BALL_VX + 4), f32at(BALL_VX + 8));
    // the ball may cross it within one frame: the nearest point of its way
    let step = vx * vx + vz * vz;
    let back = if step > 0.0001 { between((dx * vx + dz * vz) / step, 0.0, 1.0) } else { 0.0 };
    let (nx, nz) = (dx - vx * back, dz - vz * back);
    let near = length(nx, 0.0, nz);
    if near > freezie_width(by) + 0.15 || dx * vx + dz * vz - step > 0.0 && d > near + 0.5 && back >= 1.0 {
        return;
    }
    if u8at(BALL_STATE) == 2 {
        shatter(o); // a throw goes on
        return;
    }
    let speed = length(vx, vy, vz);
    let into = (nx * vx + nz * vz) / if near > 0.05 { near } else { 0.05 };
    // a slow ball bounces off, a fast one breaks it
    let fast = speed >= 0.16;
    let mut k = between(speed * 0.6, 0.04, 0.15);
    if speed > 0.0001 {
        k = k / speed;
    }
    if into < 0.0 && near > 0.05 {
        let m = 2.0 * into / near;
        send_ball((vx - m * nx) * k, abs(vy) * k, (vz - m * nz) * k);
    } else {
        send_ball((0.0 - vx) * k, abs(vy) * k, (0.0 - vz) * k);
    }
    if fast {
        shatter(o);
    } else {
        (*o).pause = 10;
        sound(SOUND_BOUNCE);
    }
}
unsafe fn shatter(o: *mut Obj) {
    show(o, false);
    (*o).state = 1;
    let me = obj(0);
    (*me).x = (*o).x;
    (*me).z = (*o).z;
    (*me).m2 = 50;
    sound(SOUND_SHATTER);
}
/// Star rings in the air. When a batted ball flies through one, the lights of the stadium go out and all rings are gone. For two seconds nobody sees
/// the ball, its trail or where it will come down. Then a spotlight finds it. It is light again as soon as a fielder has had the ball, or after five
/// seconds, and after those another ring can do the same in this play. All at once, without fading: 0x802FD594, 0x802FEAF4, 0x802FD6F4. `m1`: for how long it is dark.
unsafe fn rings(me: *mut Obj) {
    let t = (*me).m1;
    if t > 0 {
        if u8at(STATUS) != 2 || i16at(BALL_FIRST) != -1 || t >= LIGHTS_OUT {
            (*me).m1 = 0;
            sound(SOUND_LIGHTS);
        } else {
            (*me).m1 = t + 1;
            if t == UNSEEN {
                sound(SOUND_FOUND);
            }
        }
    } else if ball_is_free() && u8at(BALL_STATE) == 0 && i16at(BALL_FIRST) == -1 {
        let (bx, by, bz) = (f32at(BALL), f32at(BALL + 4), f32at(BALL + 8));
        let mut i = 0;
        while i < RINGS {
            let o = obj(NIGHTLY + i);
            if (*me).m1 == 0 && (*o).state == 0 && length(bx - (*o).x, by - (*o).y, bz - (*o).z) < 4.2 {
                (*o).state = 1;
                (*me).m1 = 1;
                sound(SOUND_RING);
                sound(SOUND_LIGHTS);
                sound(SOUND_SEARCH);
            }
            i = i + 1;
        }
    }
    let t = (*me).m1;
    let mut i = 0;
    while i < RINGS {
        let o = obj(NIGHTLY + i);
        show(o, t == 0 && (*o).state == 0);
        i = i + 1;
    }
    // a box around the camera, so large that it does not matter if the camera jumps before the next picture. These heights have the same sign
    let dark = obj(DARK);
    setTranslation(dark, f32at(CAMERAS + 0x70), f32at(CAMERAS + 0x74), f32at(CAMERAS + 0x78));
    show(dark, t > 0);
    if t > 0 && t <= UNSEEN {
        // as the game ends it itself
        putf(TRAIL, 0.0);
        put8(TRAIL_ON, 0);
        if t < UNSEEN {
            stand_still();
        }
    }
    // the ball, whoever goes for it, and the three in the outfield (0x802FD084)
    let chosen = i16at(SELECTED);
    let mut i = 0;
    while i < LIGHTS {
        let o = obj(NIGHTLY + RINGS + i);
        let who = if i < 2 { chosen } else { 4 + i as i32 };
        let on = if i == 0 { t > UNSEEN } else if i == 1 { t > 0 && chosen >= 0 && chosen < 9 } else { t > 0 && who != chosen };
        if on {
            let at = if i == 0 { BALL } else { FIELDERS + who as u32 * FIELDER };
            (*o).x = f32at(at);
            (*o).z = f32at(at + 8);
            // one above the other, or they flicker where two meet. That of the ball is the highest
            (*o).y = 0.03 * (LIGHTS - i) as f32;
            place(o);
        }
        show(o, on);
        i = i + 1;
    }
}
/// What a fielder is doing with his body, a byte each, 0 if nothing: a catch, a throw, a tag, knocked back, a jump, on a wall, burning, knocked down,
/// pushed by a runner, under a fly ball, a dive, a running catch. All of that goes on in the dark until it is over.
static BUSY: [u16; 17] = [0x1EC, 0x1ED, 0x1EE, 0x1F9, 0x1FD, 0x203, 0x205, 0x207, 0x20F, 0x210, 0x211, 0x252, 0x256, 0x259, 0x25A, 0x25E, 0x262];
/// Tasks with which they go on in the dark, as in Super Sluggers, whose tasks have the same numbers (0x800E9D84): 1 covers a base, 5 and 11 the cutoff
/// man, 6 to 8 an outfielder who cannot get the ball, 10 has the ball, 14 helps in the infield. And 17, off the field.
const GO_ON: u32 = 1 << 1 | 7 << 6 | 1 << 5 | 1 << 11 | 1 << 10 | 1 << 14 | 1 << 17;
const TASK: u32 = 0x1D3;
const LOCKED: u32 = 0x1D2; // for so many frames after the hit he does not react
const STUN: u32 = 0x1EF; // frames that he stands stunned, by a star hit. The game counts them down
const PACE: u32 = 0x50; // how fast he is. By this the game chooses if he stands or runs
const SINCE_HIT: u32 = BALL + 0x1B66; // s16
/// Nobody sees the ball, so whoever is not after it stands still. Super Sluggers takes their tasks away. Here they keep them and are only stunned for
/// the next frame, again and again, so there is nothing to put back: without a new one it is over by itself. Who is near the ball may catch it.
unsafe fn stand_still() {
    if !live() {
        return;
    }
    let chosen = i16at(SELECTED);
    let mut n = 0;
    while n < 9 {
        let f = FIELDERS + n * FIELDER;
        let mut free = n as i32 == chosen || GO_ON >> (u8at(f + TASK) as u32 & 31) & 1 != 0 || i16at(SINCE_HIT) <= u8at(f + LOCKED) as i32;
        free = free || f32at(BALL + 4) < 5.0 && length(f32at(BALL) - f32at(f), 0.0, f32at(BALL + 8) - f32at(f + 8)) < 6.0;
        let mut i = 0;
        while i < 17 {
            free = free || u8at(f + i16at(&raw const BUSY as u32 + 2 * i) as u32) != 0;
            i = i + 1;
        }
        if !free {
            if u8at(f + STUN) < 2 {
                put8(f + STUN, 2);
            }
            putf(f + PACE, 0.0);
        }
        n = n + 1;
    }
}
/// The game calls this before it draws the darkness, and only then. In the first two seconds the ball, its shadow and the markers of the place where it
/// comes down are left out of this picture. The game decides that anew for each one, so there is nothing to put back. 4 to 6 belong to the batter.
unsafe extern "C" fn unseen(_dark: *mut Obj) {
    let table = u32at(BALL_MODELS);
    if table == 0 || (*obj(0)).m1 > UNSEEN {
        return;
    }
    let mut i = 0;
    while i < 17 {
        if i < 4 || i > 6 {
            put8(table + 0x34 + i * 0x90 + 0x6C, 0);
        }
        i = i + 1;
    }
}

// ---- Wario City ----
// Objects: 1 to 5 manholes (closed, or the open rim), 6 to 10 the lid that rattles or that the water lifts, 11 to 15 the water, 16 to 23 arrows.
// Models: closed manhole, rim, lid of the first manhole, water, arrow, lit arrow, rattling lid, lids of the others.
const HOLES: u32 = 5;
const ARROWS: u32 = 8;
const SMALL: f32 = 0.7; // the manholes are drawn smaller than their models
const DEEP: f32 = 0.4; // so far they lie in the ground
const RATTLES: u32 = 6;

unsafe fn hole_place(i: u32) -> (f32, f32) {
    if i == 0 { (50.0, 40.0) } else if i == 1 { (30.0, 75.0) } else if i == 2 { (0.0, 0.0 - 11.0) } else if i == 3 { (0.0 - 30.0, 75.0) } else { (0.0 - 50.0, 40.0) }
}
/// Place of an arrow, and its angle in degrees.
unsafe fn arrow_place(i: u32) -> (f32, f32, f32) {
    let k = i & 3;
    if i < 4 {
        if k == 0 { (0.0 - 45.0, 66.0, 135.0) } else if k == 1 { (0.0 - 16.0, 82.0, 102.0) } else if k == 2 { (16.0, 82.0, 78.0) } else { (45.0, 66.0, 45.0) }
    } else if k == 0 { (0.0 - 32.0, 56.0, 0.0 - 45.0) } else if k == 1 { (0.0 - 13.0, 66.0, 0.0 - 78.0) } else if k == 2 { (13.0, 66.0, 0.0 - 102.0) } else { (32.0, 56.0, 0.0 - 135.0) }
}
/// -sin and cos of that angle: where an arrow sends the ball.
unsafe fn arrow_way(i: u32) -> (f32, f32) {
    let k = i & 3;
    let (s, c) = if k == 0 { (0.7071, 0.7071) } else if k == 1 { (0.9781, 0.2079) } else if k == 2 { (0.9781, 0.0 - 0.2079) } else { (0.7071, 0.0 - 0.7071) };
    // 0 to 3 have the angles 135, 102, 78, 45; 4 to 7 have -45, -78, -102, -135
    if i < 4 { (0.0 - s, 0.0 - c) } else { (s, c) }
}
unsafe fn wario_load() {
    let mut i = 0;
    while i < HOLES {
        let (x, z) = hole_place(i);
        let mut k = 0;
        while k < 3 {
            let o = obj(1 + i + k * HOLES);
            (*o).x = x;
            (*o).z = z;
            (*o).y = 0.0 - DEEP;
            model(o, if k == 0 { 0 } else { k + 1 });
            setScale(o, SMALL, SMALL, SMALL);
            place(o);
            k = k + 1;
        }
        (*obj(1 + i + HOLES)).shadow = 1;
        i = i + 1;
    }
    let mut i = 0;
    while i < ARROWS {
        let o = obj(16 + i);
        let (x, z, t) = arrow_place(i);
        (*o).x = x;
        (*o).z = z;
        (*o).turn = t;
        place(o);
        i = i + 1;
    }
    (*obj(0)).m0 = 1;
    wario_new(3);
}
unsafe fn wario_new(what: i32) {
    let me = obj(0);
    if what >= 2 {
        // with every batter the arrows turn round
        (*me).m0 = if what == 3 { 0 } else { 1 - (*me).m0 };
        // and the manholes are dangerous for one batter in ten, at night for one in five
        let chance = if (*me).spare != 0 { 20 } else { 10 };
        let r = rng(100);
        (*me).m1 = if (if r < 0 { 0 - r } else { r }) < chance { 1 } else { 0 };
    }
    let mut i = 0;
    while i < HOLES {
        hole_close(i, (*me).m1);
        i = i + 1;
    }
    let mut i = 0;
    while i < ARROWS {
        let o = obj(16 + i);
        setRotation(o, 0.0, 0.0 - (*o).turn - 180.0 * (*me).m0 as f32, 0.0);
        model(o, 4);
        show(o, true);
        i = i + 1;
    }
    (*me).m2 = 0; // no arrow has been hit in this play
    (*me).m3 = 0; // the time until they go away
}
unsafe fn hole_close(i: u32, state: i32) {
    let (o, lid, water) = (obj(1 + i), obj(1 + HOLES + i), obj(1 + 2 * HOLES + i));
    (*o).state = state;
    (*o).time = 0;
    (*o).pause = 0;
    (*o).high = 0.0;
    // the lid of an armed one is a thing for itself
    let armed = state == 1;
    model(o, if armed { 1 } else { 0 });
    show(o, true);
    model(lid, RATTLES);
    (*lid).shadow = 0;
    (*lid).y = 0.0 - DEEP;
    place(lid);
    if armed {
        pose_at(RATTLES, 0, 0.0);
    }
    show(lid, armed);
    show(water, false);
}
unsafe extern "C" fn wario(me: *mut Obj) {
    let new = begin(me);
    if new != 0 {
        wario_new(new);
    }
    let mut i = 0;
    while i < HOLES {
        hole(i);
        i = i + 1;
    }
    arrows(me);
}
/// How far the lid moves in one frame, in cm: quickly up, then it dances on the water. The same numbers as the table at 0x806A4FE8.
fn rise(t: i32) -> i32 {
    if t < 40 {
        33 - t
    } else if t >= 115 {
        t - 115
    } else {
        // from -7 up to 13 and back in 40 frames
        let k = t - 40;
        let k = if k >= 40 { k - 40 } else { k };
        if k < 20 { k - 7 } else { 33 - k }
    }
}
/// And how far it falls: the table at 0x806A5060. 810 cm in 55 frames, as much as it has risen.
fn fall(t: i32) -> i32 {
    let k = t - whole(t, 9) * 9;
    if k == 0 && t > 0 && t < 54 { 27 } else if k & 1 == 1 || t == 54 { 14 } else { 13 }
}
unsafe fn hole(i: u32) {
    let (o, lid, water) = (obj(1 + i), obj(1 + HOLES + i), obj(1 + 2 * HOLES + i));
    if (*o).state == 0 {
        return;
    }
    if (*o).pause > 0 {
        (*o).pause = (*o).pause - 1;
    }
    let (bx, by, bz) = (f32at(BALL), f32at(BALL + 4), f32at(BALL + 8));
    let (dx, dz) = (bx - (*o).x, bz - (*o).z);
    let free = ball_is_hit();
    let reels = if i == 0 { 2 } else { RATTLES + i };
    if (*o).state == 1 {
        // armed: it rattles, all of them alike
        (*o).time = (*o).time + 1;
        pose_at(RATTLES, 0, (*o).time as f32 * 0.5);
        if free && length(dx, by, dz) < 8.0 {
            (*o).state = 2;
            (*o).time = 0;
            pose_at(reels, 0, 0.0);
            model(lid, reels);
            (*lid).shadow = 1;
            show(water, true);
        }
        return;
    }
    let t = (*o).time;
    (*o).time = t + 1;
    let before = (*o).high;
    // 0.83 seconds of water, again and again
    let whole = if (*o).state == 2 { t } else { t + 120 };
    if whole == 0 || whole == 49 || whole == 98 {
        sound(SOUND_WATER);
    }
    if (*o).state == 2 {
        (*o).high = before + rise(t) as f32 * 0.01;
        if t >= 119 {
            (*o).state = 3;
            (*o).time = 0;
        }
    } else {
        // it rests for one frame
        if t > 0 {
            (*o).high = before - fall(t - 1) as f32 * 0.01;
        }
        if t >= 55 {
            hole_close(i, 0);
            return;
        }
    }
    let high = (*o).high;
    (*lid).y = high - DEEP;
    place(lid);
    // its time runs on while it falls
    pose_at(reels, 0, whole as f32 * 0.5);
    let k = if high > 0.2 { high } else { 0.2 };
    (*water).turn = (*water).turn + 7.0;
    setScale(water, SMALL, k, SMALL);
    setRotation(water, 0.0, (*water).turn, 0.0);
    (*water).y = 0.0;
    place(water);
    // who stands in the water is thrown over
    let mut n = 0;
    while live() && n < 9 {
        let f = FIELDERS + n * FIELDER;
        let (fx, fz) = (f32at(f) - (*o).x, f32at(f + 8) - (*o).z);
        if u8at(f + DOWN) == 0 && f32at(f + 4) < high && length(fx, 0.0, fz) < 2.4 {
            if knockOut(n as i32, angleOf(fx, fz)) != 0 {
                sound(SOUND_SPLASH);
            }
        }
        n = n + 1;
    }
    // the lid throws the ball up
    if free && (*o).pause == 0 && length(dx, 0.0, dz) < 2.4 && by >= before - 0.6 && by <= high + 0.7 {
        let vy = f32at(BALL_VX + 4);
        let push = high - before;
        let up = if vy < 0.0 { 0.0 - vy * if (*o).state == 2 { 0.8 } else { 0.7 } } else { vy };
        let up = between(if push > up { push } else { up }, 0.0, 0.5);
        (*o).pause = 3;
        putf(BALL + 4, if by > high { by } else { high + 0.15 });
        send_ball(f32at(BALL_VX), up, f32at(BALL_VX + 8));
        if vy < 0.0 {
            down();
        }
    }
}
unsafe fn arrows(me: *mut Obj) {
    if (*me).m3 > 0 {
        (*me).m3 = (*me).m3 - 1;
        let (left, hit) = ((*me).m3, (*me).m2);
        // the one that was hit shines for a second. Then all blink for another one and are gone
        let mut i = 0;
        while i < ARROWS {
            let o = obj(16 + i);
            if left < 60 {
                show(o, left & 8 != 0);
            }
            if left == 60 && hit == i as i32 + 1 {
                model(o, 4);
            }
            i = i + 1;
        }
        return;
    }
    if !live() {
        return;
    }
    if (*me).m2 != 0 {
        return;
    }
    let result = i16at(BALL_RESULT);
    if u8at(BALL_STATE) == 1 || result >= 2 {
        (*me).m2 = 0 - 1;
        (*me).m3 = 60;
        return;
    }
    // only a hit ball on the ground
    if result != 1 || u8at(BALL_STATE) != 0 || f32at(BALL + 4) > 0.45 {
        return;
    }
    let (bx, bz) = (f32at(BALL), f32at(BALL + 8));
    let mut i = 0;
    while i < ARROWS {
        let o = obj(16 + i);
        let (dx, dz) = (bx - (*o).x, bz - (*o).z);
        let (wx, wz) = arrow_way(i);
        // along the arrow and across
        if abs(dx * wx + dz * wz) < 3.2 && abs(dx * wz - dz * wx) < 1.9 {
            let speed = if (*me).spare != 0 { 0.45 } else { 0.2 };
            let speed = if (*me).m0 != 0 { 0.0 - speed } else { speed };
            let vy = f32at(BALL_VX + 4);
            send_ball(wx * speed, abs(vy), wz * speed);
            model(o, 5);
            (*me).m2 = i as i32 + 1;
            (*me).m3 = 120;
            sound(SOUND_ARROW);
            return;
        }
        i = i + 1;
    }
}

// ---- for several stadiums ----
const PI: f32 = 3.1415927;
const DEGREES: f32 = 57.29578;
/// A whole number below `n`.
unsafe fn random(n: i32) -> i32 {
    let r = rng(n);
    if r < 0 { 0 - r } else { r }
}
/// Heads or tails. Not `random(2)`: the game's numbers are even and odd in turns, so that would follow from the ones before.
unsafe fn coin() -> bool { random(32767) < 16384 }
/// How often `b` is in `a`.
fn whole(a: i32, b: i32) -> i32 { ((a as f32 + 0.5) / b as f32) as i32 }
/// The angle whose sine and cosine these are.
unsafe fn angle(s: f32, c: f32) -> f32 { angle_xy(c, s) }
/// Turns a thing whose front looks to home base so that it looks along x, z, with its nose up by `up`, all in radians.
unsafe fn look(o: *mut Obj, x: f32, z: f32, up: f32) {
    setRotation(o, 0.0 - up * DEGREES, 0.0 - angle(x, 0.0 - z) * DEGREES, 0.0);
}
/// Is there a wall between two places? Heights go up.
unsafe fn wall(ax: f32, ay: f32, az: f32, bx: f32, by: f32, bz: f32) -> bool {
    let ray = Ray { a: V { x: ax, y: 0.0 - ay, z: az }, b: V { x: bx, y: 0.0 - by, z: bz } };
    let mut hit = Ray { a: V { x: 0.0, y: 0.0, z: 0.0 }, b: V { x: 0.0, y: 0.0, z: 0.0 } };
    let kind = checkCollision(&ray, &mut hit, 0, 0) & 0x7F;
    kind == 2 || kind == 5
}
/// The number of a fielder within `reach` of this place, on the ground, or -1. Who is down already does not count.
unsafe fn near(x: f32, z: f32, reach: f32) -> i32 {
    let (mut n, mut best, mut least) = (0, 0 - 1, reach);
    while n < 9 {
        let f = FIELDERS + n * FIELDER;
        let d = length(f32at(f) - x, 0.0, f32at(f + 8) - z);
        if d < least && u8at(f + DOWN) == 0 && u8at(f + BURNS) == 0 {
            least = d;
            best = n as i32;
        }
        n = n + 1;
    }
    best
}
unsafe fn knock(n: i32, x: f32, z: f32) {
    let f = FIELDERS + n as u32 * FIELDER;
    knockOut(n, angleOf(f32at(f) - x, f32at(f + 8) - z));
}
/// A ball that comes near the middle of a round thing bounces off it, as fast as it was, but within limits.
unsafe fn bounce_ball(x: f32, y: f32, z: f32, reach: f32, share: f32) -> bool {
    let (dx, dy, dz) = (f32at(BALL) - x, f32at(BALL + 4) - y, f32at(BALL + 8) - z);
    let d = length(dx, dy, dz);
    if !ball_is_hit() || d > reach || d < 0.01 {
        return false;
    }
    let (vx, vy, vz) = (f32at(BALL_VX), f32at(BALL_VX + 4), f32at(BALL_VX + 8));
    let (nx, ny, nz) = (dx / d, dy / d, dz / d);
    let into = vx * nx + vy * ny + vz * nz;
    let speed = between(length(vx, vy, vz), 0.2, 0.5) * share;
    // the mirror image of its way; if it was hit from behind, straight away from the thing
    let (rx, ry, rz) = if into < 0.0 { (vx - 2.0 * into * nx, vy - 2.0 * into * ny, vz - 2.0 * into * nz) } else { (nx, ny, nz) };
    let l = length(rx, ry, rz);
    let k = speed / if l > 0.001 { l } else { 0.001 };
    putf(BALL, x + nx * reach);
    putf(BALL + 4, y + ny * reach);
    putf(BALL + 8, z + nz * reach);
    send_ball(rx * k, ry * k, rz * k);
    true
}
/// Something was hit: it flies off in an arc, turning and flickering, and is gone where it lands. `spin`: how it turned before.
/// Its way is in high, was and pause (thousandths upwards).
unsafe fn throw_off(o: *mut Obj, x: f32, z: f32) {
    let (dx, dz) = ((*o).x - x, (*o).z - z);
    let d = length(dx, 0.0, dz);
    let k = 0.2 / if d > 0.01 { d } else { 0.01 };
    (*o).high = dx * k;
    (*o).was = dz * k;
    (*o).pause = 600;
}
unsafe fn fly_off(o: *mut Obj) -> bool {
    (*o).x = (*o).x + (*o).high;
    (*o).z = (*o).z + (*o).was;
    (*o).y = (*o).y + (*o).pause as f32 * 0.001;
    (*o).pause = (*o).pause - 50;
    (*o).m3 = (*o).m3 + 12;
    place(o);
    setRotation(o, (*o).m3 as f32, 0.0 - (*o).turn * DEGREES, 0.0);
    show(o, (*o).pause & 0x32 != 0x32 && (*o).y > 0.0);
    if (*o).y <= 0.0 && (*o).pause < 0 {
        show(o, false);
        return true;
    }
    false
}

// ---- Bowser Jr. Playroom ----
// Objects: 1 and 2 the drawings of Chain Chomp, 3 and 4 those of Bullet Bill, 5 to 16 the Thwomps, two in each of six places, then the
// ten pieces of a broken one, Bullet Bill, Chain Chomp, his chain. Models: the drawings, Thwomp, 10 pieces, Bullet Bill, Chain Chomp, link.
// Chain Chomp snaps and nods all the time, 10 units of his file each. Its second animation is the same as the first.
const DRAWING: u32 = 1;
const THWOMP: u32 = 5;
const CRUMBS: u32 = 10;
const CRUMB: u32 = THWOMP + 12;
const BILL: u32 = CRUMB + CRUMBS;
const CHOMP: u32 = BILL + 1;
const LINK: u32 = CHOMP + 1;
const LINKS: u32 = 8;
/// Thwomps are this much bigger than their model: 9 m wide and 10 m high, their feet 6 m up in the wall.
const BIG: f32 = 9.5;
/// What rises over a Bullet Bill that comes out of the ground: the loop that he flies.
const LOOP: f32 = 3.8197186;

/// Where a Thwomp is: x, z, and the angle to which he looks, from the line to home base, in radians.
fn thwomp_place(i: u32) -> (f32, f32, f32) {
    let k = if i >= 3 { i - 3 } else { i };
    let (x, z, a) = if k == 0 { (45.15, 79.2, 0.872665) } else if k == 1 { (50.5, 71.4, 1.029744) } else { (54.5, 63.0, 1.186824) };
    if i >= 3 { (x, z, 0.0 - a) } else { (0.0 - x, z, a) }
}
fn drawing_place(i: u32) -> (f32, f32, f32) {
    if i == 0 { (0.0 - 23.0, 53.0, 0.2618) } else if i == 1 { (23.0, 72.0, 4.08407) } else if i == 2 { (0.0 - 10.0, 84.0, 6.0912) } else { (26.0, 43.0, 3.80482) }
}
unsafe fn playroom_load(file: *mut u32) {
    let mut i = 0;
    while i < 4 {
        let (o, (x, z, a)) = (obj(DRAWING + i), drawing_place(i));
        model(o, i >> 1);
        setTranslation(o, x, 0.0 - 0.03, z);
        setRotation(o, 0.0, 0.0 - a * DEGREES, 0.0);
        (*o).x = x;
        (*o).z = z;
        i = i + 1;
    }
    let mut i = 0;
    while i < 12 {
        let (o, (x, z, a)) = (obj(THWOMP + i), thwomp_place(i >> 1));
        model(o, 2);
        setScale(o, BIG, BIG, BIG);
        setRotation(o, 0.0, 0.0 - a * DEGREES, 0.0);
        (*o).x = x;
        (*o).y = 6.0;
        (*o).z = z;
        (*o).turn = a;
        i = i + 1;
    }
    let mut i = 0;
    while i < CRUMBS {
        let o = obj(CRUMB + i);
        model(o, 3 + i);
        setScale(o, BIG, BIG, BIG);
        // its middle, seen from the feet of the Thwomp
        let layout = u32at(file as u32 + 4 * (2 + 2 * (3 + i)));
        let bone = layout + 0x20 + 0x1C * i16at(layout + 6) as u32;
        (*o).high = f32at(bone + 32) * BIG;
        (*o).was = f32at(bone + 36) * BIG;
        i = i + 1;
    }
    model(obj(BILL), 3 + CRUMBS);
    model(obj(CHOMP), 4 + CRUMBS);
    (*obj(BILL)).shadow = 1;
    (*obj(CHOMP)).shadow = 1;
    let mut i = 0;
    while i < LINKS {
        model(obj(LINK + i), 5 + CRUMBS);
        i = i + 1;
    }
    playroom_new(3);
}
unsafe fn playroom_new(what: i32) {
    let me = obj(0);
    // which drawing the ball has touched, from 1, and the time until something comes out of it
    (*me).m0 = 0;
    (*me).m1 = 0;
    let mut i = 0;
    while i < 4 {
        show(obj(DRAWING + i), true);
        i = i + 1;
    }
    let mut i = 0;
    while i < 1 + 1 + LINKS + CRUMBS {
        let o = obj(CRUMB + i);
        (*o).state = 0;
        show(o, false);
        i = i + 1;
    }
    // the place whose front Thwomp is breaking, from 1, and since when
    (*me).m2 = 0;
    (*me).m3 = 0;
    let mut i = 0;
    while i < 6 {
        // all are back with the next half inning
        let front = obj(THWOMP + 2 * i);
        if what == 3 {
            (*front).state = 2;
        }
        thwomps(i, 0.0);
        i = i + 1;
    }
}
/// Shows the Thwomps of a place. The second one stands 5 m behind the first, `way`: how far he has come.
unsafe fn thwomps(i: u32, way: f32) {
    let (front, back) = (obj(THWOMP + 2 * i), obj(THWOMP + 2 * i + 1));
    let left = (*front).state;
    show(front, left == 2);
    show(back, left >= 1);
    place(front);
    let far = if left == 2 { 5.0 } else { 5.0 * (1.0 - way) };
    let far = if left == 1 && way == 0.0 { 0.0 } else { far };
    let a = (*front).turn;
    setTranslation(back, (*front).x - sine(a) * far, 0.0 - 6.0, (*front).z + cosine(a) * far);
}
unsafe extern "C" fn playroom(me: *mut Obj) {
    let new = begin(me);
    if new != 0 {
        playroom_new(new);
    }
    drawings(me);
    thwomp_hit(me);
    bill();
    chomp();
}
/// A ball on a drawing wakes what is drawn there, once in a play. It comes 12 frames later, if no fielder has the ball by then.
unsafe fn drawings(me: *mut Obj) {
    if !live() {
        return;
    }
    let loose = u8at(BALL_STATE) == 0 && i16at(BALL_RESULT) >= 0 && i16at(BALL_RESULT) < 2;
    let (bx, by, bz) = (f32at(BALL), f32at(BALL + 4), f32at(BALL + 8));
    if (*me).m0 == 0 {
        let mut i = 0;
        while loose && by < 1.0 && i < 4 {
            let o = obj(DRAWING + i);
            if length(bx - (*o).x, 0.0, bz - (*o).z) < if i < 2 { 11.0 } else { 10.0 } {
                (*me).m0 = i as i32 + 1;
                (*me).m1 = 12;
                return;
            }
            i = i + 1;
        }
        return;
    }
    if (*me).m1 == 0 {
        return;
    }
    if !loose {
        (*me).m1 = 0;
        return;
    }
    (*me).m1 = (*me).m1 - 1;
    if (*me).m1 != 0 {
        return;
    }
    let i = (*me).m0 as u32 - 1;
    show(obj(DRAWING + i), false);
    sound(SOUND_WAKE);
    // the place farthest from the ball
    let (mut k, mut best, mut x, mut z) = (0, 0.0 - 1.0, 0.0, 0.0);
    while k < if i < 2 { 2 } else { 3 } {
        let (px, pz) = if i == 0 {
            (if k == 0 { 0.0 - 31.0 } else { 0.0 - 15.0 }, 53.0)
        } else if i == 1 {
            (if k == 0 { 15.0 } else { 31.0 }, 72.0)
        } else if i == 2 {
            if k == 0 { (0.0 - 6.0, 80.0) } else if k == 1 { (0.0 - 10.0, 88.0) } else { (0.0 - 14.0, 80.0) }
        } else if k == 0 {
            (30.0, 39.0)
        } else if k == 1 {
            (26.0, 47.0)
        } else {
            (22.0, 39.0)
        };
        let d = length(bx - px, 0.0, bz - pz);
        if d > best {
            best = d;
            x = px;
            z = pz;
        }
        k = k + 1;
    }
    let o = obj(if i < 2 { CHOMP } else { BILL });
    (*o).x = x;
    (*o).y = 0.0;
    (*o).z = z;
    (*o).state = 1;
    (*o).time = 0;
    (*o).pause = 0;
    (*o).spare = 0;
    (*o).m3 = 0;
    if i < 2 {
        // he runs to the fielder who is nearest
        let n = near(x, z, 1000.0);
        let f = FIELDERS + if n < 0 { 0 } else { n as u32 } * FIELDER;
        (*o).turn = angle(f32at(f) - x, z - f32at(f + 8));
        (*o).high = 0.0;
        let mut i = 0;
        while i < LINKS {
            let l = obj(LINK + i);
            (*l).x = x;
            (*l).y = 0.5;
            (*l).z = z;
            (*l).high = 0.0;
            i = i + 1;
        }
    } else {
        // he flies to where the ball is now, but not straight to home base
        let a = angle(x - bx, bz - z);
        let (low, high) = if i == 2 { (0.0 - 140.0, 140.0) } else { (0.0 - 120.0, if k == 1 { 80.0 } else { 60.0 }) };
        (*o).turn = PI + between(a, low / DEGREES, high / DEGREES);
    }
}
unsafe fn thwomp_hit(me: *mut Obj) {
    if (*me).m2 == 0 {
        if !ball_is_hit() {
            return;
        }
        let (bx, by, bz) = (f32at(BALL), f32at(BALL + 4), f32at(BALL + 8));
        let (vx, vz) = (f32at(BALL_VX), f32at(BALL_VX + 8));
        if by < 6.0 || by > 16.0 {
            return;
        }
        let mut i = 0;
        while i < 6 {
            let o = obj(THWOMP + 2 * i);
            let (s, c) = (sine((*o).turn), cosine((*o).turn));
            let (dx, dz) = (bx - (*o).x, bz - (*o).z);
            // in front of his face, and beside its middle
            let (ahead, beside) = (dx * s - dz * c, dx * c + dz * s);
            let speed = vx * s - vz * c;
            if (*o).state > 0 && speed < 0.0 && abs(beside) < 4.5 && ahead < 1.6 && ahead - speed > 0.0 - 1.4 {
                send_ball(0.0 - 0.3 * vx, 0.3 * f32at(BALL_VX + 4), 0.0 - 0.3 * vz);
                off_the_wall();
                sound(SOUND_CRACK);
                (*o).state = (*o).state - 1;
                (*me).m2 = i as i32 + 1;
                (*me).m3 = 0;
                show(o, false);
                show(obj(THWOMP + 2 * i + 1), false);
                return;
            }
            i = i + 1;
        }
        return;
    }
    // he shakes for a second, falls apart for half a second, and the one behind him takes his place in half a second
    let t = (*me).m3 + 1;
    (*me).m3 = t;
    let i = (*me).m2 as u32 - 1;
    let o = obj(THWOMP + 2 * i);
    let left = (*o).state;
    let (s, c) = (sine((*o).turn), cosine((*o).turn));
    let mut k = 0;
    while k < CRUMBS && t <= 90 {
        let p = obj(CRUMB + k);
        let f = if t > 60 { (t - 60) as f32 } else { 0.0 };
        let shake = if t < 60 && t & 4 != 0 { 0.12 } else { 0.0 };
        let (side, out) = ((*p).high * (1.0 + f * 0.012) + shake, f * 0.09);
        // the model looks to home base: its left is +x
        setTranslation(p, (*o).x + side * c + out * s, 0.0 - 6.0 + (*p).was + f * f * 0.012, (*o).z + side * s - out * c);
        setRotation(p, f * (3.0 + (*p).was * 0.3), 0.0 - (*o).turn * DEGREES, f * (*p).high * 0.8);
        show(p, t < 90 && (t < 75 || t & 1 == 0));
        k = k + 1;
    }
    if t < 90 {
        return;
    }
    if left == 0 {
        (*me).m2 = 0;
        thwomps(i, 0.0);
        return;
    }
    if t == 90 {
        sound(SOUND_NEXT);
    }
    thwomps(i, (t - 89) as f32 / 31.0);
    if t >= 120 {
        (*me).m2 = 0;
    }
}
unsafe fn vanish(o: *mut Obj) {
    show(o, false);
    (*o).state = 0;
    sound(SOUND_GONE);
}
unsafe fn bill() {
    let o = obj(BILL);
    if (*o).state == 0 {
        return;
    }
    let (s, c) = (sine((*o).turn), cosine((*o).turn));
    let up = 1.5 + LOOP;
    if (*o).state == 5 {
        if fly_off(o) {
            (*o).state = 0;
        }
        return;
    }
    if !live() {
        vanish(o);
        return;
    }
    show(o, true);
    if (*o).pause > 0 {
        (*o).pause = (*o).pause - 1;
    }
    if (*o).state == 1 {
        // straight up out of the ground
        if (*o).time == 0 {
            sound(SOUND_FLY);
            (*o).time = 1;
            (*o).high = (*o).x;
            (*o).was = (*o).z;
        }
        (*o).y = (*o).y + 0.3;
        look(o, s, 0.0 - c, PI * 0.5);
        if (*o).y >= up {
            (*o).y = up;
            (*o).state = 2;
            (*o).time = 0;
        }
    } else if (*o).state == 2 {
        // a loop backwards in a second
        (*o).time = (*o).time + 1;
        let a = PI * (0.5 + 1.5 * (*o).time as f32 * 0.016666668);
        let far = LOOP * (1.0 - sine(a));
        (*o).y = up - LOOP * cosine(a);
        (*o).x = (*o).high - far * s;
        (*o).z = (*o).was + far * c;
        look(o, s, 0.0 - c, a);
        if (*o).time >= 60 {
            (*o).state = 3;
        }
    } else {
        let (x, z) = ((*o).x + 0.3 * s, (*o).z - 0.3 * c);
        look(o, s, 0.0 - c, 0.0);
        if wall((*o).x, 1.5, (*o).z, x + 1.5 * s, 1.5, z - 1.5 * c) || length(x, 0.0, z) > 150.0 {
            vanish(o);
            return;
        }
        (*o).x = x;
        (*o).z = z;
    }
    place(o);
    if (*o).pause == 0 && bounce_ball((*o).x, (*o).y, (*o).z, 1.95, 0.95) {
        (*o).pause = 10;
        sound(SOUND_IRON);
    }
    // whom he hits is thrown over, and he falls down himself
    let n = near((*o).x, (*o).z, 2.4);
    if n >= 0 && (*o).y < 3.6 {
        let f = FIELDERS + n as u32 * FIELDER;
        knock(n, (*o).x, (*o).z);
        sound(SOUND_OUT);
        throw_off(o, f32at(f), f32at(f + 8));
        (*o).state = 5;
    }
}
unsafe fn chomp() {
    let o = obj(CHOMP);
    if (*o).state == 0 {
        return;
    }
    if !live() {
        chomp_gone();
        return;
    }
    show(o, true);
    if (*o).pause > 0 {
        (*o).pause = (*o).pause - 1;
    }
    (*o).time = (*o).time + 1;
    let t = (*o).time;
    if (*o).state == 1 {
        // he waits half a second
        if t >= 30 {
            (*o).state = 2;
            (*o).time = 0;
        }
        pose_at(4 + CRUMBS, 0, 0.0);
        place(o);
        setRotation(o, 0.0, 90.0 - (*o).turn * DEGREES, 0.0);
        links(o, (*o).turn);
        return;
    }
    pose_at(4 + CRUMBS, 0, t as f32 * 0.5);
    if t - 18 * whole(t, 18) == 1 {
        sound(SOUND_BARK);
    }
    let mut a = (*o).turn;
    let mut speed = 0.2;
    if (*o).spare > 0 {
        // he turns round in 18 frames
        (*o).spare = (*o).spare - 1;
        a = a - PI * (*o).spare as f32 / 18.0;
        speed = 0.0;
    } else {
        // to the left and to the right by 5 degrees
        a = a + if whole(t, 12) & 1 == 0 { 0.087266 } else { 0.0 - 0.087266 };
    }
    // he hops
    let before = (*o).high;
    (*o).high = before - 0.05;
    if before > 0.0 && (*o).high <= 0.0 {
        sound(SOUND_CHAIN);
    }
    (*o).y = (*o).y + (*o).high;
    if (*o).y < 0.0 {
        (*o).y = 0.0;
        (*o).high = 0.6;
        sound(SOUND_HOP);
    }
    let (s, c) = (sine(a), cosine(a));
    let (x, z) = ((*o).x + speed * s, (*o).z - speed * c);
    // he stays in the outfield, 48 m from home base, and turns at walls
    let (far, was) = (length(x, 0.0, z), length((*o).x, 0.0, (*o).z));
    if speed > 0.0 && (far < 48.0 && far < was || wall((*o).x, 1.0, (*o).z, x + 3.0 * s, 1.0, z - 3.0 * c)) {
        (*o).turn = a + PI;
        (*o).spare = 18;
    } else {
        (*o).x = x;
        (*o).z = z;
    }
    place(o);
    setRotation(o, 0.0, 90.0 - a * DEGREES, 0.0);
    links(o, a);
    if (*o).pause == 0 && bounce_ball((*o).x, (*o).y + 3.0, (*o).z, 3.25, 0.95) {
        (*o).pause = 10;
        sound(SOUND_IRON);
    }
    let n = near((*o).x, (*o).z, 3.5);
    if n >= 0 && (*o).y < 2.5 {
        knock(n, (*o).x, (*o).z);
    }
    if t >= 300 {
        chomp_gone();
    }
}
unsafe fn chomp_gone() {
    vanish(obj(CHOMP));
    let mut i = 0;
    while i < LINKS {
        show(obj(LINK + i), false);
        i = i + 1;
    }
}
/// The chain: every link follows the one before it and falls to the ground.
unsafe fn links(o: *mut Obj, a: f32) {
    let (mut px, mut py, mut pz) = ((*o).x - 3.0 * sine(a), (*o).y + 3.0, (*o).z + 3.0 * cosine(a));
    let mut i = 0;
    while i < LINKS {
        let l = obj(LINK + i);
        (*l).high = (*l).high - 0.12;
        (*l).y = (*l).y + (*l).high;
        if (*l).y < 0.5 {
            (*l).y = 0.5;
            (*l).high = 0.0;
        }
        let (dx, dy, dz) = ((*l).x - px, (*l).y - py, (*l).z - pz);
        let d = length(dx, dy, dz);
        if d > 1.78 {
            let k = 1.78 / d;
            (*l).x = px + dx * k;
            (*l).y = py + dy * k;
            (*l).z = pz + dz * k;
            (*l).high = 0.0;
        }
        place(l);
        let flat = length(dx, 0.0, dz);
        setRotation(l, angle(dy, flat) * DEGREES, 0.0 - angle(dx, 0.0 - dz) * DEGREES, if i & 1 == 0 { 0.0 } else { 90.0 });
        show(l, true);
        px = (*l).x;
        py = (*l).y;
        pz = (*l).z;
        i = i + 1;
    }
}

// ---- Bowser Castle ----
// Objects: 1 King Bob-omb in his flying cup, 2 its propeller, 3 his Bob-omb, 4 to 7 Podoboos that jump onto the field, 8 to 11 the fire where
// they land, 12 to 15 those behind the wall, then the breath of the statue, then four drops for each Podoboo. Models: King Bob-omb, his
// propeller, Bob-omb, the same without its spark, lava, four Podoboos, those behind the wall, the drops. Behind them the pictures of the
// explosion.
const KING: u32 = 1;
const PROPELLER: u32 = 2;
const BOMB: u32 = 3;
const PODOBOO: u32 = 4;
const FIRE: u32 = 8;
const BEHIND: u32 = 12;
const FLAME: u32 = 16;
const FLAMES: u32 = 8;
const DROP: u32 = FLAME + FLAMES;
const DROPS: u32 = 4;
const LAVA: u32 = 4;
const JUMPER: u32 = 5;
const JUMPER_BEHIND: u32 = JUMPER + 4;
const DROPLET: u32 = JUMPER + 5;
// The animations of King Bob-omb, in the order of `BOMBER` in hazards.rs. Time in them is in units of 1/30 second.
const FLY: i32 = 0;
const THROW: i32 = 1;
/// How many frames the Bob-omb is in his hand.
const LIFT: i32 = 60;
/// Where his hand is while he throws, every four frames, like the poses: how far to the side, how high, and how far ahead, plus 2 m, in
/// 0.01 m. Joint 30 of file 60, two times as big.
static HAND: [u16; 48] = [
    260, 216, 255, 263, 223, 254, 271, 238, 249, 280, 258, 239, 287, 282, 221, 287, 303, 195, 281, 318, 166, 270, 326, 138, //
    259, 327, 116, 252, 324, 102, 247, 319, 92, 243, 311, 82, 239, 303, 74, 235, 295, 66, 232, 287, 60, 229, 280, 55,
];

unsafe fn castle_load(file: *mut u32, models: u32) {
    let blast = file as u32 + *file.add(3 + 2 * models as usize);
    readPictures(blast);
    (*obj(BOMB))._more0 = blast as i32; // m3 is its turning when it is knocked away
    model(obj(KING), 0);
    model(obj(PROPELLER), 1);
    setScale(obj(KING), 2.0, 2.0, 2.0);
    setScale(obj(PROPELLER), 2.0, 2.0, 2.0);
    model(obj(BOMB), 2);
    (*obj(KING)).shadow = 1;
    (*obj(BOMB)).shadow = 1;
    let mut i = PODOBOO;
    while i < FLAME + FLAMES {
        model(obj(i), LAVA);
        i = i + 1;
    }
    let mut i = 0;
    while i < 4 {
        (*obj(PODOBOO + i)).shadow = 1;
        model(obj(PODOBOO + i), JUMPER + i);
        model(obj(BEHIND + i), JUMPER_BEHIND);
        (*obj(BEHIND + i)).time = 20 + random(41);
        i = i + 1;
    }
    let mut i = 0;
    while i < 8 * DROPS {
        model(obj(DROP + i), DROPLET);
        i = i + 1;
    }
    castle_new(3);
}
unsafe fn castle_new(what: i32) {
    let me = obj(0);
    if what >= 2 {
        // does the statue breathe fire at this batter? The later in the game the more often, from 15 to 40 in 100
        let left = u8at(INNINGS) as i32 - i32at(LOGIC);
        let left = if left < 0 { 0 } else if left > 5 { 5 } else { left };
        (*me).m1 = if random(100) < 40 - 5 * left { 1 } else { 0 };
        (*me).m2 = 0;
    }
    let king = obj(KING);
    (*king).state = 0;
    (*king).pause = 0;
    if what == 3 {
        // he flies his round to the left or to the right
        (*king).spare = if coin() { 1 } else { 0 - 1 };
    }
    let mut i = BOMB;
    while i < BEHIND {
        let o = obj(i);
        (*o).state = 0;
        show(o, false);
        i = i + 1;
    }
    if (*me).m1 != 0 && (*me).m2 > 0 {
        (*me).m1 = 0; // it has breathed at this batter already
    }
    (*me).m2 = 0;
}
unsafe extern "C" fn castle(me: *mut Obj) {
    let new = begin(me);
    if new != 0 {
        castle_new(new);
    }
    king();
    bomb();
    // those behind the wall glow all the time, so all at once, and the drops with them
    glows(obj(BEHIND), JUMPER_BEHIND);
    pose_at(DROPLET, 0, (*obj(BEHIND)).now);
    let mut i = 0;
    while i < 4 {
        podoboo(i);
        drops(obj(PODOBOO + i), i, (*obj(PODOBOO + i)).state == 2, live());
        behind(i);
        drops(obj(BEHIND + i), 4 + i, (*obj(BEHIND + i)).time == 0, true);
        i = i + 1;
    }
    breath(me);
}
unsafe fn king() {
    let (o, p) = (obj(KING), obj(PROPELLER));
    // the clock of his bobbing: a second
    (*o).m0 = if (*o).m0 >= 59 { 0 } else { (*o).m0 + 1 };
    (*o).y = 5.5 + 0.5 * sine(2.0 * PI * (*o).m0 as f32 * 0.016666668);
    if (*o).state == 3 && !live() {
        (*o).state = 0;
        show(obj(BOMB), false);
    }
    let throwing = (*o).state == 3;
    let wish;
    if throwing {
        wish = angle((*o).high - (*o).x, (*o).z - (*o).was);
    } else {
        // his round takes 15 seconds: 40 m to each side
        (*o).m1 = if (*o).m1 >= 899 { 0 } else { (*o).m1 + 1 };
        let t = (*o).m1 as f32;
        let s = sine(2.0 * PI * t * 0.0011111111) * (*o).spare as f32;
        let (x, z) = (40.0 * s, 75.0 - 6.0 * cosine(2.0 * PI * t * 0.0033333334) - 20.0 * s * s);
        wish = angle(x - (*o).x, (*o).z - z);
        (*o).x = x;
        (*o).z = z;
    }
    // he turns by 5 degrees a frame at most
    let mut d = wish - (*o).turn;
    if d > PI {
        d = d - 2.0 * PI;
    }
    if d < 0.0 - PI {
        d = d + 2.0 * PI;
    }
    (*o).turn = (*o).turn + between(d, 0.0 - 0.087266, 0.087266);
    if (*o).turn > PI {
        (*o).turn = (*o).turn - 2.0 * PI;
    }
    if (*o).turn < 0.0 - PI {
        (*o).turn = (*o).turn + 2.0 * PI;
    }
    if throwing {
        act(o, THROW, ((*o).time + 1) as f32 * 0.5);
    } else {
        act(o, FLY, if clip_of(o) == FLY { (*o).now + 0.5 } else { 0.0 });
        if (*o).now >= 40.0 {
            (*o).now = (*o).now - 40.0;
        }
    }
    pose(o, 0);
    place(o);
    setRotation(o, 0.0, 0.0 - (*o).turn * DEGREES, 0.0);
    show(o, true);
    let (s, c) = (sine((*o).turn), cosine((*o).turn));
    // in both animations the propeller turns by 9 degrees a unit, round an axis 0.16 m ahead of his middle
    (*p).turn = (*p).turn + 0.07853982;
    if (*p).turn > PI {
        (*p).turn = (*p).turn - 2.0 * PI;
    }
    let way = (*o).turn + (*p).turn;
    setTranslation(p, (*o).x + 0.16 * (s - sine(way)), 0.0 - (*o).y, (*o).z - 0.16 * (c - cosine(way)));
    setRotation(p, 0.0, 0.0 - way * DEGREES, 0.0);
    show(p, true);
    if (*o).pause > 0 {
        (*o).pause = (*o).pause - 1;
    }
    if !live() {
        return;
    }
    if (*o).pause == 0 && bounce_ball((*o).x, (*o).y + 1.8, (*o).z, 3.0, 0.6) {
        (*o).pause = 10;
        sound(SOUND_KING);
    }
    let b = obj(BOMB);
    (*o).time = (*o).time + 1;
    if (*o).state == 0 || (*o).state == 4 {
        // a hit ball within 20 m wakes him. After a throw he waits 4 seconds
        let close = length(f32at(BALL) - (*o).x, f32at(BALL + 4) - (*o).y, f32at(BALL + 8) - (*o).z) < 20.0;
        if u8at(BALL_STATE) == 2 || !close || (*o).state == 4 && (*o).time < 240 {
            return;
        }
        let n = near((*o).x, (*o).z, 15.0);
        if n < 0 || (*b).state != 0 {
            return;
        }
        // he aims at the fielder, up to 2 m beside him, and never into the infield or over the wall
        let f = FIELDERS + n as u32 * FIELDER;
        let (r, a) = (random(200) as f32 * 0.01, random(628) as f32 * 0.01);
        let (x, z) = (f32at(f) + r * sine(a), f32at(f + 8) + r * cosine(a));
        let d = length(x, 0.0, z);
        let k = between(d, 48.0, 90.0) / if d > 1.0 { d } else { 1.0 };
        (*o).high = x * k;
        (*o).was = z * k;
        (*o).state = 3;
        (*o).time = 0;
        return;
    }
    // the Bob-omb in his hand
    let t = (*o).time;
    let (side, ahead) = (hand(t, 0), hand(t, 4) - 2.0);
    (*b).x = (*o).x - side * c + ahead * s;
    (*b).y = (*o).y + hand(t, 2);
    (*b).z = (*o).z - side * s - ahead * c;
    (*b).turn = (*o).turn;
    place(b);
    setRotation(b, 0.0, 0.0 - (*b).turn * DEGREES, 0.0);
    model(b, 2);
    show(b, true);
    if t >= LIFT {
        // 45 frames in the air, and down where he aimed
        (*b).high = ((*o).high - (*b).x) / 45.0;
        (*b).was = ((*o).was - (*b).z) / 45.0;
        (*b).m0 = ((0.006 * 0.5 * 45.0 - (*b).y / 45.0) * 100000.0) as i32;
        (*b).state = 1;
        (*b).time = 0;
        (*b).pause = 0;
        (*b).turn = angle((*b).high, 0.0 - (*b).was);
        sound(SOUND_THROW);
        // and he flies on
        (*o).state = 4;
        (*o).time = 0;
    }
}
/// See `HAND`. `which`: 0 to the side, 2 high, 4 ahead.
unsafe fn hand(t: i32, which: u32) -> f32 {
    let k = whole(t, 4);
    let m = &raw const HAND as u32 + 6 * k as u32 + which;
    let n = if t < LIFT { m + 6 } else { m };
    (i16at(m) as f32 + (i16at(n) - i16at(m)) as f32 * (t - 4 * k) as f32 * 0.25) * 0.01
}
unsafe fn bomb() {
    let o = obj(BOMB);
    let state = (*o).state;
    if state == 0 {
        return;
    }
    if !live() {
        show(o, false);
        (*o).state = 0;
        return;
    }
    if state == 5 {
        if fly_off(o) {
            (*o).state = 0;
        }
        return;
    }
    (*o).time = (*o).time + 1;
    let t = (*o).time;
    if state == 3 {
        // the explosion: 6 m, and half a second
        let n = near((*o).x, (*o).z, 6.0);
        if n >= 0 {
            knock(n, (*o).x, (*o).z);
        }
        if t >= 30 {
            (*o).state = 0;
        }
        return;
    }
    show(o, true);
    if state == 1 {
        // in the air. It bounces off walls
        (*o).m0 = (*o).m0 - 600;
        let (x, z) = ((*o).x + (*o).high, (*o).z + (*o).was);
        if wall((*o).x, (*o).y, (*o).z, x + (*o).high, (*o).y, z + (*o).was) {
            (*o).high = 0.0 - (*o).high;
            (*o).was = 0.0 - (*o).was;
        } else {
            (*o).x = x;
            (*o).z = z;
        }
        (*o).y = (*o).y + (*o).m0 as f32 * 0.00001;
        if (*o).y <= 0.0 {
            (*o).y = 0.0;
            (*o).state = 2;
            (*o).time = 0;
        }
    } else {
        // on the ground: 45 frames. Who runs against it pushes it along
        let n = near((*o).x, (*o).z, 1.6);
        if n >= 0 {
            let f = FIELDERS + n as u32 * FIELDER;
            let (dx, dz) = ((*o).x - f32at(f), (*o).z - f32at(f + 8));
            let d = length(dx, 0.0, dz);
            let k = 1.6 / if d > 0.05 { d } else { 0.05 };
            let (x, z) = (f32at(f) + dx * k, f32at(f + 8) + dz * k);
            if !wall((*o).x, 0.5, (*o).z, x, 0.5, z) {
                (*o).x = x;
                (*o).z = z;
            }
        }
        model(o, if t & 4 == 0 { 2 } else { 3 });
        if t >= 45 {
            show(o, false);
            (*o).state = 3;
            (*o).time = 0;
            sound(SOUND_BOOM);
            blast(o);
            return;
        }
    }
    place(o);
    setRotation(o, 0.0, 0.0 - (*o).turn * DEGREES, 0.0);
    // the ball knocks it away, and so does fire
    let (bx, by, bz) = (f32at(BALL), f32at(BALL + 4), f32at(BALL + 8));
    if ball_is_free() && length(bx - (*o).x, by - (*o).y - 0.6, bz - (*o).z) < 1.15 {
        sound(SOUND_THROWN_OFF);
        throw_off(o, bx, bz);
        (*o).state = 5;
        return;
    }
    let mut i = 0;
    while i < 4 {
        let p = obj(PODOBOO + i);
        if (*p).state == 3 && (*o).y < 1.0 && length((*p).x - (*o).x, 0.0, (*p).z - (*o).z) < (*p).high + 1.0 {
            throw_off(o, (*p).x, (*p).z);
            (*o).state = 5;
        }
        i = i + 1;
    }
}
/// The explosion of the minigame: four bursts of fire and seven puffs of smoke. It takes its pictures from a file that only minigames load.
unsafe fn blast(o: *mut Obj) {
    let e = newEffect(bombBlastMoves as u32, 0x80, 0, 11, 1, 0x26);
    if e as u32 != 0 {
        let mut at = V { x: (*o).x, y: 0.0 - 1.5, z: (*o).z };
        bombBlast(e, &mut at);
        *e.add(4) = (*o)._more0 as u32;
    }
}
/// Where a Podoboo starts, where the fielder must be, the way it jumps.
fn podoboo_place(i: u32) -> (f32, f32, f32, f32, f32) {
    let side = if i < 2 { 0.0 - 1.0 } else { 1.0 };
    if i & 1 == 0 { (62.0 * side, 82.0, 40.0 * side, 60.0, 0.0 - 0.785398 * side) } else { (40.0 * side, 105.0, 29.0 * side, 76.0, 0.0 - 0.349066 * side) }
}
/// A flat piece of lava as it hangs in the air: it looks to home base and a little up.
unsafe fn hang(o: *mut Obj, x: f32, y: f32, z: f32, size: f32) {
    setTranslation(o, x, 0.0 - y, z);
    setRotation(o, 0.0 - 25.0, 0.0, 0.0);
    setScale(o, size, size, size);
    show(o, true);
}
/// A Podoboo or a drop of it. Its discs always look to the camera, as in Super Sluggers (the mark 0x8000 at their joints, 0x804EEF14).
unsafe fn face(o: *mut Obj, size: f32) {
    place(o);
    let (x, y, z) = (f32at(CAMERAS + 0x70) - f32at(CAMERAS + 0x7C), f32at(CAMERAS + 0x80) - f32at(CAMERAS + 0x74), f32at(CAMERAS + 0x78) - f32at(CAMERAS + 0x84));
    look(o, x, z, angle(y, length(x, 0.0, z)));
    setScale(o, size, size, size);
    show(o, true);
}
/// Its animation takes 200 frames and begins again. It stands still while the Podoboo is not there.
unsafe fn glows(o: *mut Obj, n: u32) {
    let t = (*o).now + 0.5;
    (*o).now = if t >= 100.0 { t - 100.0 } else { t };
    pose_at(n, 0, (*o).now);
}
/// What falls off a Podoboo in the air (0x802F1430): a drop every 3 to 12 frames. It moves up to 5 cm a frame to each side, a little slower each time,
/// and is gone after 20 frames. Super Sluggers takes all that by chance; here the same numbers come in turns. `i`: which Podoboo.
unsafe fn drops(o: *mut Obj, i: u32, flies: bool, on: bool) {
    if flies {
        (*o).m1 = (*o).m1 - 1;
        if (*o).m1 <= 0 {
            let n = (*o).m2;
            (*o).m2 = if n >= 19 { 0 } else { n + 1 };
            (*o).m1 = 3 + tenth(7 * n + 3 * i as i32);
            let d = obj(DROP + DROPS * i + (n as u32 & 3));
            (*d).time = 20;
            (*d).x = (*o).x;
            (*d).y = (*o).y;
            (*d).z = (*o).z;
            (*d).high = aside(3 * n + i as i32);
            (*d).turn = aside(7 * n + 5 * i as i32 + 2);
            (*d).was = aside(9 * n + 7 * i as i32 + 5);
        }
    }
    let mut k = 0;
    while k < DROPS {
        let d = obj(DROP + DROPS * i + k);
        let left = if on { (*d).time - 1 } else { 0 };
        if left > 0 {
            (*d).time = left;
            (*d).x = (*d).x + (*d).high;
            (*d).y = (*d).y + (*d).turn;
            (*d).z = (*d).z + (*d).was;
            (*d).high = (*d).high * 0.99;
            (*d).turn = (*d).turn * 0.99;
            (*d).was = (*d).was * 0.99;
            face(d, 0.05 * left as f32);
        } else {
            (*d).time = 0;
            show(d, false);
        }
        k = k + 1;
    }
}
/// The last figure of a number.
fn tenth(n: i32) -> i32 { n - 10 * whole(n, 10) }
fn aside(n: i32) -> f32 { (tenth(n) as f32 - 4.5) * 0.011 }
unsafe fn podoboo(i: u32) {
    let (o, fire) = (obj(PODOBOO + i), obj(FIRE + i));
    if !live() {
        if (*o).state != 0 {
            (*o).state = 0;
            show(o, false);
            show(fire, false);
        }
        return;
    }
    let (x, z, tx, tz, a) = podoboo_place(i);
    let state = (*o).state;
    if state == 0 || state == 4 {
        // the first time the ball must be within 30 m, and a fielder within 5. Then it comes again and again, after a second each
        if state == 0 {
            if length(f32at(BALL) - tx, 0.0, f32at(BALL + 8) - tz) > 30.0 || near(tx, tz, 5.0) < 0 {
                return;
            }
        } else {
            (*o).time = (*o).time - 1;
            if (*o).time > 0 {
                return;
            }
        }
        let speed = 0.2 + random(1000) as f32 * 0.0001;
        (*o).x = x;
        (*o).y = 0.0;
        (*o).z = z;
        (*o).high = speed * sine(a);
        (*o).was = speed * cosine(a);
        (*o).m0 = 9500; // upwards, in 1/10000
        (*o).m1 = 1;
        (*o).state = 2;
        return;
    }
    if state == 2 {
        (*o).m0 = (*o).m0 - 200;
        (*o).x = (*o).x + (*o).high;
        (*o).y = (*o).y + (*o).m0 as f32 * 0.0001;
        (*o).z = (*o).z - (*o).was;
        glows(o, JUMPER + i);
        face(o, 1.0);
        if (*o).y <= 0.0 {
            show(o, false);
            (*o).state = 3;
            (*o).time = 0;
            sound(SOUND_LAVA);
        }
        return;
    }
    // where it lands there is fire for a second, up to 5 m wide
    (*o).time = (*o).time + 1;
    let t = (*o).time;
    let r = if t < 30 { 5.0 * t as f32 / 30.0 } else { 5.0 };
    (*o).high = r;
    let size = r / 1.6;
    setTranslation(fire, (*o).x, 0.0 - 0.12, (*o).z);
    setRotation(fire, 0.0 - 90.0, 0.0, 0.0);
    setScale(fire, size, size, size);
    (*fire).alpha = if t > 45 { ((60 - t) * 14) as u8 } else if t & 4 == 0 { 230 } else { 190 };
    show(fire, true);
    let n = near((*o).x, (*o).z, r);
    if n >= 0 {
        burn(n, 1);
    }
    if t >= 60 {
        show(fire, false);
        (*o).state = 4;
        (*o).time = 60;
    }
}
/// Those behind the wall only jump out of the lava and back. Nobody comes near them.
unsafe fn behind(i: u32) {
    let o = obj(BEHIND + i);
    let side = if i < 2 { 0.0 - 1.0 } else { 1.0 };
    let (x, z, a) = if i & 1 == 0 { (65.0 * side, 80.0, 0.0 - 0.785398 * side) } else { (30.0 * side, 110.0, 0.0 - 0.349066 * side) };
    if (*o).time > 0 {
        (*o).time = (*o).time - 1;
        if (*o).time == 0 {
            (*o).m0 = 9500;
            (*o).x = x;
            (*o).y = 0.0 - 2.0;
            (*o).z = z;
        }
        return;
    }
    (*o).m0 = (*o).m0 - 200;
    (*o).x = (*o).x - 0.05 * sine(a);
    (*o).y = (*o).y + (*o).m0 as f32 * 0.0001;
    (*o).z = (*o).z + 0.05 * cosine(a);
    face(o, 1.0);
    if (*o).y < 0.0 - 2.0 {
        show(o, false);
        (*o).time = 20 + random(41);
    }
}
/// The statue above the middle of the wall. If it is awake, a fielder below it gets its fire: it grows, stays and goes, half a second each.
unsafe fn breath(me: *mut Obj) {
    let t = (*me).m2;
    if (*me).m1 == 0 || !live() {
        if t != 0 {
            (*me).m1 = 0;
            (*me).m2 = 0;
        }
        let mut i = 0;
        while i < FLAMES {
            show(obj(FLAME + i), false);
            i = i + 1;
        }
        return;
    }
    if t == 0 {
        // a glow in its mouth warns the fielders
        let glow = (*me).m3 + 1;
        (*me).m3 = if glow > 59 { 0 } else { glow };
        hang(obj(FLAME), 0.0, 12.0, 98.5, 0.45 + 0.1 * sine(2.0 * PI * glow as f32 * 0.016666668));
        let mut n = 0;
        while n < 9 {
            let f = FIELDERS + n * FIELDER;
            if abs(f32at(f)) < 16.0 && f32at(f + 8) > 84.0 {
                (*me).m2 = 1;
                sound(SOUND_BREATH);
                return;
            }
            n = n + 1;
        }
        return;
    }
    (*me).m2 = t + 1;
    let k = if t < 30 { t as f32 / 30.0 } else if t < 60 { 1.0 } else { (90 - t) as f32 / 30.0 };
    // it blows down and to home base
    let mut i = 0;
    while i < FLAMES {
        let o = obj(FLAME + i);
        let move_ = (t * 3 + i as i32 * 12 - 96 * whole(t * 3 + i as i32 * 12, 96)) as f32 / 96.0 * k;
        hang(o, 3.0 * sine((t + 40 * i as i32) as f32 * 0.2) * move_, 12.0 - 12.0 * move_, 98.5 - 5.5 * move_, 0.35 + 2.1 * move_);
        (*o).alpha = (230.0 - 120.0 * move_) as u8;
        i = i + 1;
    }
    let mut n = 0;
    while n < 9 {
        let f = FIELDERS + n * FIELDER;
        if abs(f32at(f)) < 10.0 * k && f32at(f + 8) > 100.0 - 11.6 * k && f32at(f + 8) < 101.0 && u8at(f + BURNS) == 0 && u8at(f + DOWN) == 0 {
            burn(n as i32, 1);
        }
        n = n + 1;
    }
    if t >= 90 {
        (*me).m1 = 0;
        (*me).m2 = 0;
    }
}

/// A ball that touched the side of something: it goes the other way along `nx`, `nz`, with this share of its speed.
unsafe fn turn_ball(nx: f32, nz: f32, share: f32, least: f32, most: f32) {
    let (vx, vy, vz) = (f32at(BALL_VX), f32at(BALL_VX + 4), f32at(BALL_VX + 8));
    let into = vx * nx + vz * nz;
    let (rx, rz) = if into < 0.0 { (vx - 2.0 * into * nx, vz - 2.0 * into * nz) } else { (vx + 0.1 * nx, vz + 0.1 * nz) };
    let speed = length(vx, vy, vz);
    let l = length(rx, vy, rz);
    let k = between(speed * share, least, most) / if l > 0.001 { l } else { 0.001 };
    send_ball(rx * k, vy * k, rz * k);
}
/// Nobody walks through this.
unsafe fn push_out(x: f32, z: f32, reach: f32) {
    let mut k = 0;
    while k < 9 {
        let f = FIELDERS + k * FIELDER;
        let (dx, dz) = (f32at(f) - x, f32at(f + 8) - z);
        let d = length(dx, 0.0, dz);
        if d < reach && d > 0.01 {
            // out of it and a bit along it, so that who runs straight at it comes round: to the side that he runs to already. Always to the
            // same side, he would run in place where that and his own way cancel each other
            let (vx, vz) = (f32at(f + SPEED), f32at(f + SPEED + 4));
            let side = if vx == 0.0 && vz == 0.0 { 0.0 } else if dx * vz - dz * vx < 0.0 { 0.0 - 0.02 } else { 0.02 };
            putf(f, x + (dx - dz * side) * reach / d);
            putf(f + 8, z + (dz + dx * side) * reach / d);
        }
        k = k + 1;
    }
}

// ---- Yoshi Park ----
// Objects: 1 to 6 pipes, at night 7 to 12 the plants in them, then the train, then the wheels of its engine and of each car. Models: pipe, at
// night a plant for each pipe, engine, cars (by day two kinds), the wheels of the engine and of each car.
const PIPE: u32 = 1;
const PLANT: u32 = 7;
/// By day, from the ball in one pipe to the ball out of the other: 12 frames, 45, 12 (0x807995E8 to 0x807995EF), and one for each step.
const INSIDE: i32 = 59;
const OUTSIDE: i32 = 72;
/// At night it is longer, because the plants take their time (0x80304854 and 0x80306184): 24 frames, 45, then the other plant comes up for 50
/// and swings for 65. If a plant has eaten the ball, it ends its snap first and chews for 30.
const AWAY: i32 = 72;
const UP: i32 = 50;
const SWING: i32 = 65;
const SNAPS: i32 = 30;
const CHEWS: i32 = 30;
const SINKS: i32 = 24;
/// A thrown ball is out again after 45 frames (0x807995F0), and only touches a pipe up to this height (0x80645224): higher ones pass.
const THROWN: i32 = 0x10000;
const THROWN_OUTSIDE: i32 = 45;
const THROWN_BELOW: f32 = 1.5;

fn pipe_place(i: u32) -> (f32, f32) {
    let (x, z) = if i < 2 { (30.0, 16.0) } else if i < 4 { (22.0, 70.0) } else { (38.0, 48.0) };
    if i & 1 == 0 { (x, z) } else { (0.0 - x, z) }
}
/// Where a pipe spits the ball to, in degrees: 0 is the outfield, 90 is +x.
fn pipe_way(i: u32) -> i32 {
    if i == 0 { 310 } else if i == 1 { 50 } else if i == 2 { 200 } else if i == 3 { 160 } else if i == 4 { 270 } else { 90 }
}
unsafe fn cars(me: *mut Obj) -> u32 { if (*me).spare != 0 { 5 } else { 3 } }
unsafe fn train(me: *mut Obj) -> u32 { if (*me).spare != 0 { PLANT + 6 } else { PLANT } }
/// The first model with wheels.
unsafe fn wheels(me: *mut Obj) -> u32 { if (*me).spare != 0 { 9 } else { 4 } }

unsafe fn park_load(file: *mut u32, models: u32) {
    let me = obj(0);
    let mut i = 0;
    while i < 6 {
        let (x, z) = pipe_place(i);
        let o = obj(PIPE + i);
        setTranslation(o, x, 0.0 - 1.5, z);
        show(o, true);
        if (*me).spare != 0 {
            let p = obj(PLANT + i);
            (*p).x = x;
            (*p).z = z;
            (*p).shadow = 1;
            model(p, 1 + i);
        }
        i = i + 1;
    }
    let mut i = 0;
    while i < cars(me) {
        let o = obj(train(me) + i);
        model(o, if (*me).spare != 0 { if i == 0 { 7 } else { 8 } } else { 1 + i });
        (*o).shadow = 1;
        model(obj(train(me) + cars(me) + i), wheels(me) + i);
        i = i + 1;
    }
    (*me).m2 = 0;
    park_new();
}
unsafe fn park_new() {
    let me = obj(0);
    // since when the ball is in a pipe, and the numbers of the two pipes
    (*me).m0 = 0;
    (*me).m1 = 0;
    (*me).m3 = 0;
    let mut i = 0;
    while (*me).spare != 0 && i < 6 {
        let p = obj(PLANT + i);
        (*p).state = 0;
        rest(p);
        show(p, false);
        i = i + 1;
    }
    let mut i = 0;
    while i < cars(me) {
        (*obj(train(me) + i)).state = 0;
        i = i + 1;
    }
}
unsafe extern "C" fn park(me: *mut Obj) {
    if begin(me) != 0 {
        park_new();
    }
    ride(me);
    if (*me).m0 > 0 {
        in_pipe(me);
    } else {
        pipes(me);
    }
    let mut i = 0;
    while (*me).spare != 0 && i < 6 {
        plant(me, i);
        i = i + 1;
    }
}
unsafe fn swallow(me: *mut Obj, i: u32) {
    // out of another one
    let k = random(5) as u32;
    let k = if k >= i { k + 1 } else { k };
    (*me).m0 = 1;
    (*me).m1 = (i | k << 8) as i32;
    (*me).was = 0.0;
    (*me).high = (pipe_way(k) + random(45) - 22) as f32 / DEGREES;
    in_play();
    cancelAllFielderCatches();
    hold_ball();
    if (*me).spare == 0 {
        sound(SOUND_PIPE);
    }
}
/// A throw that hits a pipe goes in, too, but always comes out of one of the two beside the infield, and towards it (0x80305C38).
unsafe fn swallow_throw(me: *mut Obj, i: u32) {
    let k = random(2) as u32;
    let k = if k == i { 1 - k } else { k };
    (*me).m0 = 1;
    (*me).m1 = (i | k << 8) as i32 | THROWN;
    (*me).high = if k == 0 { 280.0 } else { 80.0 } / DEGREES;
    cancelAllFielderCatches();
    hold_ball();
    sound(SOUND_PIPE);
}
unsafe fn in_pipe(me: *mut Obj) {
    let t = (*me).m0 + 1;
    (*me).m0 = t;
    if !live() {
        (*me).m0 = 0;
        ballFree();
        return;
    }
    let (from, to) = ((*me).m1 as u32 & 0xFF, (*me).m1 as u32 >> 8 & 0xFF);
    let thrown = (*me).m1 & THROWN != 0;
    let night = (*me).spare != 0;
    // `was`: what the plant that has eaten it still has to do
    let away = (*me).was as i32 + AWAY;
    let (x, z) = pipe_place(if t < if thrown { THROWN_OUTSIDE } else if night { away } else { INSIDE } { from } else { to });
    putf(BALL, x);
    putf(BALL + 4, 1.5);
    putf(BALL + 8, z);
    putf(BALL_VX, 0.0);
    putf(BALL_VX + 4, 0.0);
    putf(BALL_VX + 8, 0.0);
    if thrown {
        if t >= THROWN_OUTSIDE {
            (*me).m0 = 0;
            (*me).m3 = 30;
            putf(BALL + 4, 3.0);
            send_ball(0.14 * sine((*me).high), 0.09, 0.14 * cosine((*me).high));
            sound(SOUND_PIPE);
        }
        return;
    }
    if t == INSIDE && !night {
        sound(SOUND_PIPE);
    }
    if t == away && night {
        let p = obj(PLANT + to);
        // who is up already only turns round
        (*p).spare = ((*p).state != 0) as i32;
        (*p).state = 6;
        (*p).time = 0;
    }
    if t < if night { away + UP + SWING } else { OUTSIDE } {
        return;
    }
    (*me).m0 = 0;
    (*me).m3 = 30;
    let (s, c) = (sine((*me).high), cosine((*me).high));
    if (*me).spare != 0 {
        putf(BALL, x + 5.0 * s);
        putf(BALL + 4, 4.0);
        putf(BALL + 8, z + 5.0 * c);
        send_ball(0.2 * s, 0.0 - 0.1, 0.2 * c);
        sound(SOUND_SPIT);
    } else {
        putf(BALL + 4, 3.3);
        send_ball(0.12 * s, 0.08, 0.12 * c);
    }
}
unsafe fn pipes(me: *mut Obj) {
    if (*me).m3 > 0 {
        (*me).m3 = (*me).m3 - 1;
    }
    let (bx, by, bz) = (f32at(BALL), f32at(BALL + 4), f32at(BALL + 8));
    let (vx, vy, vz) = (f32at(BALL_VX), f32at(BALL_VX + 4), f32at(BALL_VX + 8));
    let thrown = u8at(BALL_STATE) == 2;
    let free = ball_is_free() && (*me).m3 == 0 && by < if thrown { THROWN_BELOW } else { 3.2 };
    let mut i = 0;
    while i < 6 {
        let (x, z) = pipe_place(i);
        push_out(x, z, 2.1);
        let (dx, dz) = (bx - x, bz - z);
        let d = length(dx, 0.0, dz);
        if free && d < 1.95 {
            // from above it falls in, else it bounces off
            if thrown {
                swallow_throw(me, i);
            } else if by - vy >= 2.9 && vy < 0.0 && u8at(BALL_STATE) == 0 {
                swallow(me, i);
            } else {
                let d = if d > 0.05 { d } else { 0.05 };
                putf(BALL, x + dx / d * 1.96);
                putf(BALL + 8, z + dz / d * 1.96);
                if dx * vx + dz * vz < 0.0 {
                    turn_ball(dx / d, dz / d, 0.5, 0.02, 1.0);
                    down();
                    sound(SOUND_PIPE_SIDE);
                }
                (*me).m3 = 3;
            }
            return;
        }
        i = i + 1;
    }
}
// The animations of a plant, in the order of `PLANT` in hazards.rs. Time in them is in units of 1/30 second.
const SNAP: i32 = 0;
const SINK: i32 = 1;
const CHEW: i32 = 2;
const RISE: i32 = 3;
const SWAY: i32 = 4;
const SPIT: i32 = 5;
/// Where the mouth is while he snaps, every four frames: how far ahead, plus 3, and how high, in 0.1 m. From the joint
/// between the jaws.
static MOUTH: [u16; 18] = [43, 67, 23, 78, 5, 73, 25, 81, 57, 67, 61, 38, 54, 27, 51, 26, 53, 29];
/// Plants: 0 in the pipe, 1 coming up, 2 looking for the ball, 3 snapping, 4 chewing, 5 going down, 6 coming up with the ball of another
/// pipe and spitting. `spare`: in 3 he has the ball, in 6 he was up already.
unsafe fn plant(me: *mut Obj, i: u32) {
    let o = obj(PLANT + i);
    let t = (*o).time + 1;
    (*o).time = t;
    let state = (*o).state;
    let (bx, by, bz) = (f32at(BALL), f32at(BALL + 4), f32at(BALL + 8));
    let (dx, dz) = (bx - (*o).x, bz - (*o).z);
    let far = length(dx, 0.0, dz);
    let loose = live() && u8at(BALL_STATE) == 0 && i16at(BALL_RESULT) >= 0 && i16at(BALL_RESULT) < 2 && (*me).m0 == 0;
    let mut go = state;
    let mut look_at = 0;
    if state == 0 {
        if !loose || far >= 20.0 || (*me).m3 > 0 {
            return;
        }
        (*o).turn = angle(dx, 0.0 - dz);
        go = 1;
        act(o, RISE, 0.0);
        sound(SOUND_PLANT);
    } else if state == 1 {
        look_at = 1;
        act(o, RISE, t as f32 * 0.5);
        if t >= UP {
            go = 2;
        }
    } else if state == 2 {
        look_at = 1;
        act(o, SWAY, if clip_of(o) == SWAY { (*o).now + 0.5 } else { 0.0 });
        if !loose || far > 20.0 {
            go = 5;
        } else if t > 0 && far < 7.0 && by > 1.5 && by < 10.0 {
            go = 3;
            (*o).spare = 0;
        }
    } else if state == 3 {
        look_at = 1;
        act(o, SNAP, t as f32 * 0.5);
        let k = whole(t, 4) as u32;
        let p = (t - 4 * k as i32) as f32 * 0.25;
        let m = &raw const MOUTH as u32 + 4 * k;
        let n = if k < 8 { m + 4 } else { m };
        let ahead = (i16at(m) as f32 + (i16at(n) - i16at(m)) as f32 * p) * 0.1 - 3.0;
        let high = (i16at(m + 2) as f32 + (i16at(n + 2) - i16at(m + 2)) as f32 * p) * 0.1;
        let (s, c) = (sine((*o).turn), cosine((*o).turn));
        if loose && length(dx - s * ahead, by - high, dz + c * ahead) < 1.68 {
            swallow(me, i);
            (*me).was = (SNAPS - t + CHEWS) as f32;
            (*o).spare = 1;
        }
        if t >= SNAPS {
            go = if (*o).spare != 0 { 4 } else { 2 };
            if go == 4 {
                sound(SOUND_EAT);
            }
        }
    } else if state == 4 {
        act(o, CHEW, t as f32 * 0.5);
        if t >= CHEWS {
            go = 5;
        }
    } else if state == 6 {
        let way = angle(sine((*me).high), 0.0 - cosine((*me).high));
        if (*o).spare == 0 {
            (*o).turn = way;
        } else {
            turn_to(o, way);
        }
        if t > UP {
            act(o, SPIT, (t - UP) as f32 * 0.5);
        } else if (*o).spare != 0 {
            act(o, SWAY, if clip_of(o) == SWAY { (*o).now + 0.5 } else { 0.0 });
        } else {
            act(o, RISE, t as f32 * 0.5);
        }
        if t >= UP + SWING {
            go = 5;
        }
    } else {
        act(o, SINK, t as f32 * 0.5);
        if t >= SINKS {
            (*o).state = 0;
            rest(o);
            show(o, false);
            return;
        }
    }
    if look_at != 0 && far > 0.1 {
        turn_to(o, angle(dx, 0.0 - dz));
    }
    if go != state {
        (*o).state = go;
        // after a snap that missed, he waits
        (*o).time = if state == 3 && go == 2 { 0 - 60 } else { 0 };
    }
    pose(o, 1 + i);
    setTranslation(o, (*o).x, 0.0 - 2.72, (*o).z);
    setRotation(o, 0.0, 0.0 - (*o).turn * DEGREES, 0.0);
    show(o, true);
}
/// By 0.3 a frame at most.
unsafe fn turn_to(o: *mut Obj, way: f32) {
    let mut d = way - (*o).turn;
    if d > PI {
        d = d - 2.0 * PI;
    }
    if d < 0.0 - PI {
        d = d + 2.0 * PI;
    }
    (*o).turn = (*o).turn + between(d, 0.0 - 0.3, 0.3);
}
/// The railway: from the left tunnel to the right one in front of the wall. u: 0 to 1, before and after that in the tunnels.
unsafe fn rail(u: f32) -> (f32, f32) {
    let k = between(u, 0.0, 1.0);
    let a = PI + (k - 0.5) * 1.4661;
    let (x, z) = (0.0 - 70.0 * sine(a), 0.0 - 94.0 * cosine(a));
    let far = (u - k) * 110.8;
    // x: 0.956 to the side, 0.291 outwards
    (x + far * 0.956, z + abs(far) * 0.291)
}
/// The wheels go round once in so many units of 1/30 second.
const LAP: f32 = 60.0;
unsafe fn ride(me: *mut Obj) {
    let night = (*me).spare != 0;
    let across = if night { 450.0 } else { 600.0 };
    let t = (*me).m2 + 1;
    (*me).m2 = if t as f32 >= across + 240.0 { 0 } else { t };
    let u = (t - 120) as f32 / across;
    let mut i = 0;
    while i < cars(me) {
        let o = obj(train(me) + i);
        // how far behind the engine
        let behind = if i == 0 { 0.0 } else if night { 5.6 + 4.4 * (i - 1) as f32 } else { 6.5 + 4.5 * (i - 1) as f32 };
        let v = u - behind / 110.8;
        let (x, z) = rail(v);
        let (ax, az) = rail(v + 0.004);
        let l = length(ax - x, 0.0, az - z);
        let l = if l > 0.001 { l } else { 0.001 };
        let (s, c) = ((ax - x) / l, (az - z) / l); // the way it goes
        (*o).x = x;
        (*o).z = z;
        place(o);
        let way = 90.0 - angle(s, 0.0 - c) * DEGREES;
        setRotation(o, 0.0, way, 0.0);
        let seen = abs(x) < 66.0;
        show(o, seen);
        // The wheels turn while the car is shown (0x80302CC4), those of the engine already in the left tunnel (0x803030A4)
        let w = obj(train(me) + cars(me) + i);
        if seen || i == 0 && x < 0.0 {
            let time = (*w).now + 0.5;
            act(w, 0, if time < LAP { time } else { time - LAP });
        }
        show(w, seen);
        if seen {
            (*w).x = x;
            (*w).z = z;
            place(w);
            setRotation(w, 0.0, way, 0.0);
            pose(w, wheels(me) + i);
            car(me, o, s, c, i > 0);
            // the ball in this car rides along. In the tunnel it stays where it is
            if (*o).state != 0 && u8at(BALL_HELD) != 0 {
                putf(BALL, x);
                putf(BALL + 4, 0.0);
                putf(BALL + 8, z);
            }
        }
        i = i + 1;
    }
    // one whistle as the train leaves the tunnel. Wiggler has none
    let status = u8at(STATUS);
    if t == 120 && !night && (status == 1 || status == 2) {
        sound_at(SOUND_TRAIN, 59);
    }
}
/// What a car does to who and what is in its way. `open`: one of the cars behind the engine or behind Wiggler's head, which are open above.
unsafe fn car(me: *mut Obj, o: *mut Obj, s: f32, c: f32, open: bool) {
    let night = (*me).spare != 0;
    // half of its length, and how high it is
    let half = if open { 2.3 } else { 4.3 };
    let top = if !open { 4.0 } else if night { 3.4 } else { 3.2 };
    if (*o).pause > 0 {
        (*o).pause = (*o).pause - 1;
    }
    if !live() {
        return;
    }
    let mut n = 0;
    while n < 9 {
        let f = FIELDERS + n * FIELDER;
        let (dx, dz) = (f32at(f) - (*o).x, f32at(f + 8) - (*o).z);
        if abs(dx * s + dz * c) < half + 0.4 && abs(dx * c - dz * s) < 2.3 && u8at(f + DOWN) == 0 {
            knock(n as i32, (*o).x, (*o).z);
        }
        n = n + 1;
    }
    let (dx, dz) = (f32at(BALL) - (*o).x, f32at(BALL + 8) - (*o).z);
    let (along, beside) = (dx * s + dz * c, dx * c - dz * s);
    if !ball_is_hit() || (*o).pause > 0 || (*me).m0 > 0 || f32at(BALL + 4) > top || abs(along) > half + 0.2 || abs(beside) > 2.1 {
        return;
    }
    // Into an open car from above, before a fielder had it: a home run, or a ground rule double if it was down before. As in Super Sluggers,
    // 0x80303D9C: what counts is how high the ball was a frame ago
    let edge = if night { 2.7 } else { 2.8 };
    if open && f32at(BALL + 4) - f32at(BALL_VX + 4) > edge && i16at(BALL_FIRST) == -1 && i16at(BALL_RESULT) >= 0 {
        if i16at(BALL_RESULT) == 0 {
            setDeadBall_homeRun();
        } else {
            setDeadBall_groundRuleDoubleOrBallDead();
        }
        hold_ball();
        putf(BALL_VX, 0.0);
        putf(BALL_VX + 4, 0.0);
        putf(BALL_VX + 8, 0.0);
        (*o).state = 1;
        return;
    }
    // off its side, or off its front
    let side = if beside > 0.0 { 1.0 } else { 0.0 - 1.0 };
    if abs(beside) / 2.1 > abs(along) / half {
        putf(BALL, f32at(BALL) + (2.12 * side - beside) * c);
        putf(BALL + 8, f32at(BALL + 8) - (2.12 * side - beside) * s);
        turn_ball(c * side, 0.0 - s * side, 0.95, 0.15, 0.5);
    } else {
        let front = if along > 0.0 { 1.0 } else { 0.0 - 1.0 };
        turn_ball(s * front, c * front, 0.95, 0.15, 0.5);
    }
    off_the_wall();
    (*o).pause = 10;
    sound(SOUND_PIPE_SIDE);
}

// ---- DK Jungle ----
// Objects: 1 to 6 flowers, 7 and 8 the cannons, 9 their barrel, 10 to 9 + STAVES its pieces; at night then 12 fires and Donkey Kong: his
// body, his two arms, three drums and their feet. Last the scent of each flower. Models: flower, cannon, barrel, the pieces; at night fire,
// body, arms, drum, feet; then the 15 pictures of the scent, the other cannon, and last the other five flowers.
const FLOWER: u32 = 1;
const CANNON: u32 = 7;
const BARREL: u32 = 9;
const STAVE: u32 = 10;
const STAVES: u32 = 7;
const FIRES: u32 = 12;
const SCENTS: u32 = 6;
/// On the lawn of the temple, which is 12 m high.
const DONKEY: (f32, f32) = (12.0, 116.0);

fn flower_place(i: u32) -> (f32, f32) {
    let (x, z) = if i < 2 { (28.0, 39.0) } else if i < 4 { (18.0, 53.0) } else { (13.0, 70.0) };
    if i & 1 == 0 { (x, z) } else { (0.0 - x, z) }
}
unsafe fn jungle_load(file: *mut u32) {
    let me = obj(0);
    let night = (*me).spare != 0;
    let mut i = 0;
    while i < 6 {
        let (o, (x, z)) = (obj(FLOWER + i), flower_place(i));
        model(o, flower_model(me, i));
        (*o).x = x;
        (*o).z = z;
        setTranslation(o, x, 0.0, z);
        i = i + 1;
    }
    let mut i = 0;
    while i < 2 {
        let o = obj(CANNON + i);
        model(o, cannon_model(me, i));
        (*o).x = if i == 0 { 0.0 - 39.0 } else { 39.0 };
        (*o).y = 4.0;
        (*o).z = 93.5;
        place(o);
        aim(o, 0.0, 40.0);
        act(o, 0, RECOIL);
        pose(o, cannon_model(me, i));
        show(o, true);
        i = i + 1;
    }
    let b = obj(BARREL);
    model(b, 2);
    setScale(b, 1.5, 1.5, 1.5);
    (*b).shadow = 1;
    let mut i = 0;
    while i < STAVES {
        let o = obj(STAVE + i);
        model(o, 3 + i);
        setScale(o, 1.5, 1.5, 1.5);
        let layout = u32at(file as u32 + 4 * (2 + 2 * (3 + i)));
        let bone = layout + 0x20 + 0x1C * i16at(layout + 6) as u32;
        (*o).high = f32at(bone + 32) * 1.5;
        (*o).was = f32at(bone + 40) * 1.5;
        i = i + 1;
    }
    if night {
        let mut i = 0;
        while i < FIRES {
            model(obj(STAVE + STAVES + i), 3 + STAVES);
            i = i + 1;
        }
        let mut i = 0;
        while i < 7 {
            let o = obj(STAVE + STAVES + FIRES + i);
            // body, arms at his shoulders, drums
            let (what, x, y, z) = if i == 0 {
                (0, 0.0, 0.0, 0.0)
            } else if i < 3 {
                (i, if i == 1 { 4.5 } else { 0.0 - 4.5 }, 11.0, 0.0)
            } else if i < 6 {
                (3, 5.0 * (i as f32 - 4.0), 0.5, 0.0 - if i == 4 { 11.0 } else { 8.0 })
            } else {
                (4, 0.0, 0.0, 0.0 - 9.0)
            };
            model(o, 4 + STAVES + what);
            setTranslation(o, x, 0.0 - DONKEY.0 - y, DONKEY.1 + z);
            show(o, true);
            i = i + 1;
        }
    }
    jungle_new(3);
}
/// The roots along the wall are up to 3.6 m high, and players run over them. The game looks for the ground under a fielder from 1 m above the
/// field, so he would run through the higher ones. Here it looks from 3.97 m, like Super Sluggers from 20 m. Not from higher up: the ledge on
/// the wall is at 4 m. The same instruction takes its number from another place: an instruction of the game that happens to be this number.
/// This part of the game is loaded anew for each match, so nothing has to be put back.
unsafe fn roots_load() {
    if u32at(GROUND_LOOK) == 0xC045_0000 && u32at(FROM_HIGHER) == 0xC07E_0020 {
        put32(GROUND_LOOK, 0xC045_D57C);
        storeCache(GROUND_LOOK, 4);
        ICInvalidateRange(GROUND_LOOK, 4);
    }
}
const GROUND_LOOK: u32 = 0x8069_3664;
const FROM_HIGHER: u32 = 0x807A_B658;
/// The game compares the height of the ball with how high a fielder reaches, both from the field up. Who stands on a root reaches higher.
/// What we have written and what it was before stand with the fielder, in numbers that the game never uses: it copies fielders for a replay and
/// puts them back after it.
unsafe extern "C" fn roots(_me: *mut Obj) {
    let mut n = 0;
    while n < 9 {
        let f = FIELDERS + n * FIELDER;
        let (now, ground) = (f32at(f + REACH), f32at(f + GROUND));
        let own = if now == f32at(f + WRITTEN) { f32at(f + OWN) } else { now };
        let high = if ground > 0.5 { own + ground } else { own };
        putf(f + REACH, high);
        putf(f + WRITTEN, high);
        putf(f + OWN, own);
        n = n + 1;
    }
}
const WRITTEN: u32 = 0xDC;
const OWN: u32 = 0xE0;
const GROUND: u32 = 0x10; // how high the ground under him is
const REACH: u32 = 0xF4;
unsafe fn aim(o: *mut Obj, x: f32, z: f32) {
    look(o, x - (*o).x, z - (*o).z, 0.0);
}
unsafe fn jungle_new(what: i32) {
    let me = obj(0);
    if what == 3 {
        // four to six flowers grow, others with each half inning
        let gone = random(3);
        let a = random(6);
        let b = random(5);
        let b = if b >= a { b + 1 } else { b };
        let mut i = 0;
        while i < 6 {
            (*obj(FLOWER + i)).spare = if gone >= 1 && a == i as i32 || gone >= 2 && b == i as i32 { 0 } else { 1 };
            i = i + 1;
        }
    }
    let mut i = 0;
    while i < 6 {
        let o = obj(FLOWER + i);
        (*o).state = 0;
        show(o, (*o).spare != 0);
        i = i + 1;
    }
    // 1: a cannon may shoot in this play
    (*me).m0 = if random(100) < 40 { 1 } else { 0 };
    if what >= 2 {
        // Donkey Kong is awake at 12 of 100 batters
        (*me).m1 = if (*me).spare != 0 && random(100) < 12 { 1 } else { 0 };
    }
    (*me).m3 = 0;
    (*obj(CANNON)).state = 0;
    (*obj(CANNON + 1)).state = 0;
    (*obj(BARREL)).state = 0;
    show(obj(BARREL), false);
    let mut i = 0;
    while i < STAVES + if (*me).spare != 0 { FIRES } else { 0 } {
        (*obj(STAVE + i)).state = 0;
        show(obj(STAVE + i), false);
        i = i + 1;
    }
    let mut n = 0;
    while n < 9 {
        (*obj(FLOWER + n)).voice = 0;
        n = n + 1;
    }
    (*me)._more0 = 0;
}
unsafe extern "C" fn jungle(me: *mut Obj) {
    roots(me);
    let new = begin(me);
    if new != 0 {
        jungle_new(new);
    }
    let mut i = 0;
    while i < 6 {
        let o = obj(FLOWER + i);
        flower(me, o);
        if (*o).spare != 0 {
            breathe(o, flower_model(me, i), (*me).spare != 0);
        }
        i = i + 1;
    }
    scents(me);
    fast(me);
    cannons(me);
    barrel(me);
    staves();
    if (*me).spare != 0 {
        fires();
        donkey(me);
    }
}
/// A flower opens when the ball comes near. By day its scent makes dizzy, at night it makes fast.
unsafe fn flower(me: *mut Obj, o: *mut Obj) {
    if (*o).spare == 0 {
        return;
    }
    if (*o).state == 2 {
        (*o).time = (*o).time + 1;
        return;
    }
    if !live() || (*o).state == 0 {
        let near_ball = length(f32at(BALL) - (*o).x, f32at(BALL + 4), f32at(BALL + 8) - (*o).z) < 8.0;
        if live() && near_ball && u8at(BALL_STATE) == 0 && i16at(BALL_RESULT) >= 0 && i16at(BALL_RESULT) < 2 {
            (*o).state = 1;
            (*o).time = 0;
        }
        return;
    }
    (*o).time = (*o).time + 1;
    let t = (*o).time;
    if t >= 48 {
        (*o).state = 2;
        (*o).time = 0;
        sound(SOUND_SCENT);
        let night = (*me).spare != 0;
        let s = scent(me, (*o).index as u32 - FLOWER);
        (*s).time = 1;
        // Super Sluggers has it at the foot of the flower. But it spreads upwards from there, and seen from the cameras of this game it
        // hangs behind the flower. Nearer to the camera, and a bit to the left, it comes out of it. And 1.2 m higher (minus is up here), or the ground cuts it off
        let (cx, cz) = (f32at(CAMERAS + 0x70) - (*o).x, f32at(CAMERAS + 0x78) - (*o).z);
        let l = length(cx, 0.0, cz);
        let k = if l > 6.0 { 5.2 / l } else { 0.0 };
        setTranslation(s, (*o).x + cx * k - 0.35, 0.0 - 1.2, (*o).z + cz * k);
        setRotation(s, 0.0 - 25.0, 0.0, 0.0);
        let mut n = 0;
        while n < 9 {
            let f = FIELDERS + n * FIELDER;
            if length(f32at(f) - (*o).x, 0.0, f32at(f + 8) - (*o).z) < 4.5 && f32at(f + 4) < if night { 4.5 } else { 2.0 } && u8at(f + DOWN) == 0 {
                if night {
                    (*obj(FLOWER + n)).voice = 180;
                    sound(SOUND_FAST);
                } else {
                    knock(n as i32, (*o).x, (*o).z);
                    sound(SOUND_DIZZY);
                }
            }
            n = n + 1;
        }
    }
}
unsafe fn flower_model(me: *mut Obj, i: u32) -> u32 { if i == 0 { 0 } else { 18 + STAVES + i + if (*me).spare != 0 { 6 } else { 0 } } }
/// By day it closes for the breath and opens wide from a bud as it puffs: the second clip, which starts there without mixing, as in Super Sluggers
/// (0x802EAF54). At night it blows itself up, and goes down again in the same time. All clips run with half the speed, 0.5 per frame.
unsafe fn breathe(o: *mut Obj, n: u32, night: bool) {
    let t = (*o).time as f32 * 0.5;
    if (*o).state == 0 {
        pose_at(n, 0, 0.0);
    } else if (*o).state == 1 {
        pose_at(n, 0, t);
    } else if night {
        pose_at(n, 0, if t < 20.0 { 20.0 - t } else { 0.0 });
    } else {
        pose_at(n, 1, t);
    }
}
unsafe fn scent_model(me: *mut Obj) -> u32 { 3 + STAVES + if (*me).spare != 0 { 6 } else { 0 } }
unsafe fn scent(me: *mut Obj, i: u32) -> *mut Obj { obj(STAVE + STAVES + i + if (*me).spare != 0 { FIRES + 7 } else { 0 }) }
/// The clouds that shoot out of the flowers: 30 frames, from the 8th on they fade.
unsafe fn scents(me: *mut Obj) {
    let first = scent_model(me);
    let mut i = 0;
    while i < SCENTS {
        let o = scent(me, i);
        let t = (*o).time;
        if t > 0 {
            model(o, first + ((t - 1) as u32 >> 1));
            (*o).alpha = if t < 8 { 255 } else { ((30 - t) * 11) as u8 };
            show(o, true);
            (*o).time = if t >= 30 { 0 } else { t + 1 };
        } else {
            show(o, false);
        }
        i = i + 1;
    }
}
/// Fielders with the scent of the night in their nose run 1.8 times as fast. How long still stands in `voice` of the objects 1 to 9.
unsafe fn fast(me: *mut Obj) {
    let mut n = 0;
    while (*me).spare != 0 && n < 9 {
        let o = obj(FLOWER + n);
        if (*o).voice > 0 {
            (*o).voice = (*o).voice - 1;
            let f = FIELDERS + n * FIELDER;
            let (x, z) = (f32at(f), f32at(f + 8));
            let (vx, vz) = (f32at(f + 0x30) * 0.8, f32at(f + 0x34) * 0.8);
            let l = length(vx, 0.0, vz);
            if live() && l > 0.01 && l < 0.5 && u8at(f + DOWN) == 0 && !wall(x, 0.5, z, x + vx * 12.0, 0.5, z + vz * 12.0) {
                putf(f, x + vx);
                putf(f + 8, z + vz);
            }
        }
        n = n + 1;
    }
}
/// How long the animation of a cannon is: it draws in, shoots forwards and swings until it stands.
const RECOIL: f32 = 16.0;
unsafe fn cannon_model(me: *mut Obj, i: u32) -> u32 { if i == 0 { 1 } else { scent_model(me) + 15 } }
/// The cannon on the side where the ball will land shoots a barrel there, as soon as the ball falls and is more than 40 m from home base
/// (0x802E8E84). Until then both look after the ball, as long as nobody had it. Cannons: 0 looking, 1 about to shoot, 2 has shot, or will not any
/// more, 3 chosen, but the ball is too near.
unsafe fn cannons(me: *mut Obj) {
    let mut i = 0;
    while i < 2 {
        let o = obj(CANNON + i);
        if ((*o).state == 0 || (*o).state == 3) && u8at(BALL_STATE) == 0 && i16at(BALL_FIRST) == -1 {
            aim(o, f32at(BALL), f32at(BALL + 8));
        }
        // it goes on behind the shot and stays as it ends
        act(o, 0, if (*o).now < RECOIL { (*o).now + 0.5 } else { RECOIL });
        if (*o).state == 1 {
            (*o).time = (*o).time + 1;
            if (*o).time >= 12 {
                (*o).state = 2;
                if live() {
                    shoot(o, i as i32);
                }
            }
        }
        i = i + 1;
    }
    choose(me);
    let mut i = 0;
    while i < 2 {
        let o = obj(CANNON + i);
        if (*o).state == 3 {
            start(o);
        }
        pose(o, cannon_model(me, i));
        i = i + 1;
    }
}
unsafe fn choose(me: *mut Obj) {
    if (*me).m0 == 0 || !live() || u8at(BALL_STATE) != 0 || i16at(BALL_RESULT) != 0 || f32at(BALL_VX + 4) >= 0.0 {
        return;
    }
    (*me).m0 = 0;
    let (x, z) = (f32at(LANDING), f32at(LANDING + 4));
    let far = length(x, 0.0, z);
    if far < 40.0 || far > 75.0 || z < abs(x) {
        return;
    }
    let side = if abs(x) < far * 0.0872 { if coin() { 0 } else { 1 } } else if x < 0.0 { 0 } else { 1 };
    (*obj(CANNON + side)).state = 3;
}
/// A chosen cannon begins to shoot, if the ball is far enough. Who has the ball before that is spared.
unsafe fn start(o: *mut Obj) {
    if !live() || i16at(BALL_FIRST) != -1 {
        (*o).state = 2;
        return;
    }
    if length(f32at(BALL), 0.0, f32at(BALL + 8)) <= 40.0 {
        return;
    }
    (*o).state = 1;
    (*o).time = 0;
    act(o, 0, 0.0);
    // where the barrel will go
    let (b, z) = (obj(BARREL), f32at(LANDING + 4));
    (*b).high = f32at(LANDING);
    (*b).was = if z < 45.0 { 45.0 } else { z };
}
unsafe fn shoot(o: *mut Obj, side: i32) {
    let b = obj(BARREL);
    (*b).x = (*o).x;
    (*b).y = (*o).y + 9.2;
    (*b).z = (*o).z;
    (*b).m0 = 6000; // up, in 1/10000
    (*b).m1 = side;
    (*b).time = 0;
    (*b).pause = 0;
    (*b).spare = 0;
    (*b).state = 1;
    sound(SOUND_SHOT);
}
unsafe fn barrel(me: *mut Obj) {
    let o = obj(BARREL);
    if (*o).state == 0 {
        return;
    }
    if !live() {
        (*o).state = 0;
        show(o, false);
        return;
    }
    let night = (*me).spare != 0;
    (*o).time = (*o).time + 1;
    let t = (*o).time;
    if (*o).pause > 0 {
        (*o).pause = (*o).pause - 1;
    }
    // a curve of seven points: to where the ball will land, then across the field at that distance
    let (cx, cz) = (if (*o).m1 == 0 { 0.0 - 39.0 } else { 39.0 }, 93.5);
    let (tx, tz) = ((*o).high, (*o).was);
    let l = length(tx - cx, 0.0, tz - cz);
    let end = if (*o).m1 == 0 { 40.0 } else { 0.0 - 40.0 };
    let u = t as f32 * 0.0034286;
    let v = 1.0 - u;
    let (mut x, mut z, mut i, mut weight) = (0.0, 0.0, 0, v * v * v * v * v * v);
    while i < 7 {
        let k = i as f32 / 3.0;
        let (px, pz) = if i == 0 {
            (cx + 7.7 * (tx - cx) / l, cz + 7.7 * (tz - cz) / l)
        } else if i < 4 {
            (cx + (tx - cx) * k, cz + (tz - cz) * k)
        } else {
            (tx + (end - tx) * (k - 1.0), tz)
        };
        x = x + weight * px;
        z = z + weight * pz;
        // the next one: times (6 - i) / (i + 1) * u / v
        weight = weight * (6 - i) as f32 / (i + 1) as f32 * u / v;
        i = i + 1;
    }
    let (dx, dz) = (x - (*o).x, z - (*o).z);
    (*o).m0 = (*o).m0 - 400;
    let mut y = (*o).y + (*o).m0 as f32 * 0.0001;
    if y < 1.8 {
        y = 1.8;
        (*o).m0 = 0 - ((*o).m0 as f32 * 0.5) as i32;
        if (*o).m0 < 900 {
            (*o).m0 = 0;
        }
        (*o).spare = 1;
    }
    let step = length(dx, 0.0, dz);
    let (s, c) = if step > 0.001 { (dx / step, dz / step) } else { (0.0, 0.0 - 1.0) };
    if t > 1 && (*o).spare != 0 && wall((*o).x, 1.0, (*o).z, x + 2.5 * s, 1.0, z + 2.5 * c) || u >= 0.995 {
        smash(o);
        return;
    }
    (*o).x = x;
    (*o).y = y;
    (*o).z = z;
    place(o);
    // its long side is x. It rolls
    (*o).turn = (*o).turn + step / 2.0;
    if (*o).turn > 2.0 * PI {
        (*o).turn = (*o).turn - 2.0 * PI;
    }
    setRotation(o, 0.0 - (*o).turn * DEGREES, 0.0 - angle(s, 0.0 - c) * DEGREES, 0.0);
    show(o, true);
    if t & 63 == 20 {
        sound(SOUND_ROLL);
    }
    if night && (*o).spare != 0 && t - 6 * whole(t, 6) == 0 {
        let mut i = 0;
        while i < FIRES {
            let f = obj(STAVE + STAVES + i);
            if (*f).state == 0 {
                (*f).state = 42;
                (*f).x = x;
                (*f).z = z;
                break;
            }
            i = i + 1;
        }
    }
    let n = near(x, z, 2.7);
    if n >= 0 && y < 4.0 {
        if night {
            burn(n, 1);
        } else {
            knock(n, x, z);
        }
        smash(o);
        return;
    }
    if (*o).pause == 0 && ball_is_hit() && length(f32at(BALL) - x, f32at(BALL + 4) - y, f32at(BALL + 8) - z) < 2.4 {
        let up = between(abs(f32at(BALL_VX + 4)) * 0.8, 0.15, 0.5);
        send_ball(0.0 - f32at(BALL_VX), up, 0.0 - f32at(BALL_VX + 8));
        (*o).pause = 10;
        sound(SOUND_BARREL);
    }
}
unsafe fn smash(o: *mut Obj) {
    (*o).state = 0;
    show(o, false);
    sound(SOUND_SMASH);
    let p = obj(STAVE);
    (*p).state = 1;
    (*p).time = 0;
    (*p).x = (*o).x;
    (*p).y = (*o).y;
    (*p).z = (*o).z;
}
unsafe fn staves() {
    let first = obj(STAVE);
    if (*first).state == 0 {
        return;
    }
    let t = (*first).time + 1;
    (*first).time = t;
    let f = t as f32;
    let mut i = 0;
    while i < STAVES {
        let o = obj(STAVE + i);
        let y = (*first).y + f * (0.16 - f * 0.012);
        let y = if y < 0.4 { 0.4 } else { y };
        let g = if t < 22 { f } else { 22.0 };
        let out = 1.0 + g * 0.09;
        setTranslation(o, (*first).x + (*o).high * out + ((i & 3) as f32 - 1.5) * 0.05 * g, 0.0 - y, (*first).z + (*o).was * out + ((i & 1) as f32 - 0.5) * 0.1 * g);
        setRotation(o, g * (4.0 + i as f32), g * 3.0, g * (i as f32 - 3.0));
        show(o, t < 60 || t & 1 == 0 && t < 90);
        i = i + 1;
    }
    if t >= 90 {
        (*first).state = 0;
    }
}
unsafe fn fires() {
    let mut i = 0;
    while i < FIRES {
        let o = obj(STAVE + STAVES + i);
        let t = (*o).state;
        if t > 0 {
            (*o).state = t - 1;
            let k = if t < 12 { t as f32 / 12.0 } else { 1.0 };
            setTranslation(o, (*o).x, 0.0, (*o).z);
            setScale(o, if t & 4 == 0 { 0.4 } else { 0.0 - 0.4 }, 0.4 * k, 0.4);
            show(o, t > 1);
            let n = near((*o).x, (*o).z, 2.0);
            if live() && n >= 0 {
                burn(n, 1);
            }
        }
        i = i + 1;
    }
}
/// Frames of his drumming, as in the animation of Super Sluggers: one hand comes down at 25, 69 and 107, the other at 47, 85 and 129.
const DRUMMING: i32 = 165;
/// How far down a hand is, `t` frames after its beat: it takes 20 frames to come down, stays for 5, and goes up in 20.
fn stroke(t: i32) -> f32 {
    if t < 0 - 20 || t > 25 {
        0.0
    } else if t < 0 {
        (t + 20) as f32 * 0.05
    } else if t <= 5 {
        1.0
    } else {
        (25 - t) as f32 * 0.05
    }
}
/// Donkey Kong behind the wall. When he is awake he beats his drums, and if the ball is in the middle of the outfield, the ground shakes there.
unsafe fn donkey(me: *mut Obj) {
    let shaking = (*me)._more0;
    if live() && shaking == 0 && i16at(BALL_FIRST) != -1 {
        (*me).m1 = 0; // a fielder has the ball: he goes to sleep
    }
    let on = (*me).m1 != 0;
    // his arms: twice as fast while the ground shakes
    if shaking == 48 {
        (*me).m3 = 20; // the first of five fast beats comes at once, not after the pause at the end of the loop
    }
    let before = (*me).m3;
    (*me).m3 = before + if shaking > 0 && shaking <= 48 { 2 } else { 1 };
    if (*me).m3 >= DRUMMING {
        (*me).m3 = (*me).m3 - DRUMMING;
    }
    let now = (*me).m3;
    // he drums as long as he is awake, also before the pitch: whoever bats is warned
    let heard = on && u8at(STATUS) >= 1 && u8at(STATUS) <= 2;
    let mut i = 0;
    while i < 2 {
        let mut down = 0.0;
        let mut k = 0;
        while k < 3 {
            let beat = if i == 0 { 25 + 44 * k - 6 * (k >> 1) } else { 47 + 41 * k - 3 * (k & 1) };
            let s = stroke(now - beat);
            down = if s > down { s } else { down };
            // each hand has its drum, and each drum its sound: when the hand is down
            if heard && before < beat && now >= beat {
                sound_at(if i == 0 { SOUND_DRUM } else { SOUND_DRUM_2 }, if i == 0 { 127 } else { 120 });
            }
            k = k + 1;
        }
        let a = if on { down * 45.0 } else { 4.0 * sine(2.0 * PI * (now + 82 * i) as f32 / DRUMMING as f32) };
        setRotation(obj(STAVE + STAVES + FIRES + 1 + i as u32), a, 0.0, 0.0);
        i = i + 1;
    }
    if !on || !live() {
        (*me)._more0 = 0;
        return;
    }
    if shaking == 0 {
        let loose = u8at(BALL_STATE) == 0 && i16at(BALL_RESULT) >= 0 && i16at(BALL_RESULT) < 2;
        if loose && length(f32at(BALL), 0.0, f32at(BALL + 8) - 70.0) < 15.0 {
            (*me)._more0 = 48 + 12 + random(19);
        }
        return;
    }
    (*me)._more0 = shaking - 1;
    if shaking == 48 {
        sound(SOUND_QUAKE);
        shake();
    }
    if shaking <= 48 {
        let n = near(0.0, 70.0, 15.0);
        if n >= 0 {
            knock(n, 0.0, 70.0);
        }
    }
    if shaking == 1 {
        (*me).m1 = 0; // once at a batter
    }
}

// ---- Luigi's Mansion ----
// Objects: 1 to 8 graves, then three ghosts. Models: grave, a ghost of each kind. The ghosts move smoothly, see `pose`.
const GRAVE: u32 = 1;
const GHOST: u32 = 9;
/// What a ghost does, as `GHOST` in hazards.rs has it: he waves, over and over, and turns on his way up.
const WAVE: i32 = 0;
const LEAVE: i32 = 1;
/// At which frames the poses are, 10 of waving, then 9 of leaving: `GHOST_TIMES` in hazards.rs. Behind each the end.
static POSES: [u16; 21] = [0, 9, 17, 24, 28, 33, 41, 48, 53, 56, 60, 0, 5, 10, 19, 27, 36, 46, 59, 99, 100];
/// As he leaves he turns round twice and goes up as a whole, which the poses leave out. Every four frames: how far he has turned, plus 20, in
/// 0.1 degrees, then how high he is, plus 0.2 m, in 0.01 m. Joint 0 of animation 1.
static SPIN: [u16; 52] = [
    200, 157, 101, 86, 128, 243, 377, 543, 742, 984, 1208, 1480, 1820, 2125, 2369, 2665, 3012, 3424, 3816, 4236, 4705, 5223, 5801, 6419, 7046, 7728, //
    20, 65, 101, 118, 122, 117, 96, 70, 47, 25, 11, 10, 10, 15, 26, 43, 65, 88, 113, 139, 164, 189, 214, 240, 266, 291,
];
const CHARACTER: u32 = 0x17A; // s16 of a fielder
const HOLDER: u32 = BALL + 0x1B78; // s16: the fielder with the ball, -1 = nobody

fn grave_place(i: u32) -> (f32, f32) {
    if i == 0 {
        (0.0 - 21.0, 91.0)
    } else if i == 1 {
        (15.0, 90.0)
    } else if i == 2 {
        (22.0, 70.0)
    } else if i == 3 {
        (0.0 - 27.0, 47.0)
    } else if i == 4 {
        (0.0 - 37.0, 73.0)
    } else if i == 5 {
        (0.0 - 15.0, 64.0)
    } else if i == 6 {
        (49.0, 70.0)
    } else {
        (25.0, 48.0)
    }
}
/// The flames of the foul lines and batter's boxes run once along their picture in 250 frames. `list`: see `flames` in hazards.rs. The lines
/// belong to the park, so they are there without this code too.
unsafe extern "C" fn glow(me: *mut Obj) {
    let clock = if (*me).m3 >= 249 { 0 } else { (*me).m3 + 1 };
    (*me).m3 = clock;
    let mut at = (*me)._more0 as u32;
    let mut pieces = u32at(at);
    at = at + 4;
    while pieces != 0 {
        let (first, count) = (u32at(PARK_FILE) + u32at(at), u32at(at + 4));
        let by = (clock as f32 * u32at(at + 8) as i32 as f32 * 0.004) as i32 as u32;
        at = at + 12;
        let mut i = 0;
        while i < count {
            // two numbers of 16 bits. The first moves and stays below 0x8000
            put32(first + 4 * i, u32at(at + 4 * i) + (by << 16));
            i = i + 1;
        }
        storeCache(first, 4 * count);
        at = at + 4 * count;
        pieces = pieces - 1;
    }
}
unsafe fn lines_load(file: *mut u32, models: u32) {
    (*obj(0))._more0 = (file as u32 + *file.add(3 + 2 * models as usize)) as i32;
}
unsafe fn mansion_load(file: *mut u32, models: u32) {
    lines_load(file, models);
    let mut i = 0;
    while i < 8 {
        let (o, (x, z)) = (obj(GRAVE + i), grave_place(i));
        (*o).x = x;
        (*o).z = z;
        place(o);
        i = i + 1;
    }
    mansion_new(3);
}
unsafe fn mansion_new(what: i32) {
    let mut i = 0;
    while i < 8 && what == 3 {
        (*obj(GRAVE + i)).state = 0;
        show(obj(GRAVE + i), true);
        i = i + 1;
    }
    let mut i = 0;
    while i < 3 {
        (*obj(GHOST + i)).state = 0;
        show(obj(GHOST + i), false);
        i = i + 1;
    }
}
unsafe extern "C" fn mansion(me: *mut Obj) {
    let new = begin(me);
    if new != 0 {
        mansion_new(new);
    }
    glow(me);
    let mut i = 0;
    while i < 8 {
        grave(obj(GRAVE + i));
        i = i + 1;
    }
    let mut i = 0;
    while i < 3 {
        ghost(i);
        i = i + 1;
    }
}
/// Graves: 0 stands, 1 flickers, 2 gone, 3 its ghost waits for the ball, 4 empty.
unsafe fn grave(o: *mut Obj) {
    (*o).time = (*o).time + 1;
    let (t, x, z) = ((*o).time, (*o).x, (*o).z);
    let (bx, bz) = (f32at(BALL) - x, f32at(BALL + 8) - z);
    let far = length(bx, 0.0, bz);
    let mut go = (*o).state;
    if go == 0 {
        if live() && (near(x, z, 1.9) >= 0 || ball_is_free() && far < 1.8 && f32at(BALL + 4) < 3.9) {
            go = 1;
            sound(SOUND_GRAVE);
        }
    } else if go == 1 {
        show(o, t & 1 == 0);
        if t >= 30 {
            go = 2;
            show(o, false);
            sound(SOUND_FADES);
        }
    } else if go == 2 {
        if t >= 60 {
            go = 3;
        }
    } else if go == 3 && live() && far < 10.0 && u8at(BALL_STATE) != 2 {
        // who has the ball there, or is the nearest to it
        let n = if u8at(BALL_STATE) == 1 { i16at(HOLDER) } else { near(x, z, 100.0) };
        if n >= 0 && n < 9 {
            go = 4;
            let who = i16at(FIELDERS + n as u32 * FIELDER + CHARACTER);
            // Boo and King Boo are not afraid of ghosts
            if random(100) < 66 && who != 14 && who != 37 {
                let first = random(3) as u32;
                let mut k = 0;
                while k < 3 {
                    let i = if first + k >= 3 { first + k - 3 } else { first + k };
                    let g = obj(GHOST + i);
                    if (*g).state == 0 {
                        (*g).state = 1;
                        (*g).time = 0 - 12 - random(19);
                        (*g).m0 = n;
                        break;
                    }
                    k = k + 1;
                }
            }
        }
    }
    if go != (*o).state {
        (*o).state = go;
        (*o).time = 0;
    }
}
/// Ghosts: 0 not there, 1 about to come, 2 frightens a fielder, 3 goes up and away.
unsafe fn ghost(i: u32) {
    let o = obj(GHOST + i);
    if (*o).state == 0 {
        return;
    }
    (*o).time = (*o).time + 1;
    let t = (*o).time;
    if (*o).state == 1 {
        let n = (*o).m0;
        let f = FIELDERS + n as u32 * FIELDER;
        if !live() {
            (*o).state = 0;
        }
        if !live() || t < 0 || u8at(f + DOWN) != 0 || u8at(f + BURNS) != 0 {
            return;
        }
        // 2 m in front of him: where he runs, or where the ball is, or home base
        let (x, z) = (f32at(f), f32at(f + 8));
        let (vx, vz) = (f32at(f + 0x30), f32at(f + 0x34));
        let (bx, bz) = (f32at(BALL) - x, f32at(BALL + 8) - z);
        let (s, c) = if length(vx, 0.0, vz) > 0.02 { (vx, vz) } else if length(bx, 0.0, bz) > 1.0 { (bx, bz) } else { (0.0 - x, 0.0 - z) };
        let l = length(s, 0.0, c);
        let l = if l > 0.001 { l } else { 0.001 };
        (*o).x = x + 2.0 * s / l;
        (*o).z = z + 2.0 * c / l;
        // he looks at him
        (*o).turn = 0.0 - angle(0.0 - s / l, c / l) * DEGREES;
        (*o).state = 2;
        (*o).time = 0;
        rest(o);
        act(o, WAVE, 0.0);
        sound(SOUND_GHOST + i);
        knock(n, (*o).x, (*o).z);
    } else if (*o).state == 2 {
        if t >= 90 {
            (*o).state = 3;
            (*o).time = 0;
            act(o, LEAVE, 0.0);
        } else {
            act(o, WAVE, ghost_time(WAVE, t));
        }
    } else {
        if t >= 100 {
            (*o).state = 0;
            show(o, false);
            return;
        }
        act(o, LEAVE, ghost_time(LEAVE, t));
    }
    model(o, 1 + i);
    pose(o, 1 + i);
    let (turned, up) = if (*o).state == 3 { (spin((*o).time, 0) * 0.1 - 20.0, spin((*o).time, 52) * 0.01 - 0.2) } else { (0.0, 0.0) };
    setTranslation(o, (*o).x, 0.0 - 1.0 - up, (*o).z);
    setRotation(o, 0.0, (*o).turn - turned, 0.0);
    show(o, true);
}
/// The time of an animation as its poses count it: 1.5 is halfway from the second to the third one. Waving takes 60 frames and begins again.
unsafe fn ghost_time(clip: i32, t: i32) -> f32 {
    let t = if clip == WAVE { t - 60 * whole(t, 60) } else { t };
    let mut at = &raw const POSES as u32 + 22 * clip as u32;
    let mut k = 0;
    while t >= i16at(at + 2) {
        at = at + 2;
        k = k + 1;
    }
    k as f32 + (t - i16at(at)) as f32 / (i16at(at + 2) - i16at(at)) as f32
}
/// See `SPIN`. `which`: 0 how far he has turned, 52 how high he is.
unsafe fn spin(t: i32, which: u32) -> f32 {
    let k = whole(t, 4);
    let m = &raw const SPIN as u32 + 2 * k as u32 + which;
    i16at(m) as f32 + (i16at(m + 2) - i16at(m)) as f32 * (t - 4 * k) as f32 * 0.25
}

// ---- Daisy Cruiser ----
// Day: objects 1 to 10 are tables. Models: table, three that break, each for one table, and the pieces as they lie in the end, for all others.
// Night: 1 to 4 Cheep Cheeps, then Blooper, two of his arms, the long arm, the waves. Models: Cheep Cheep (2), Blooper, an arm, the other arm, the
// long arm, the waves, Cheep Cheep (2 more). All of them move smoothly, see `pose`.
const TABLES: u32 = 10;
const BREAKING: i32 = 3;
const LYING: u32 = 1 + BREAKING as u32;
/// From this frame on the pieces lie still.
const SETTLED: i32 = 62;
/// The state of the game between the score and the first batter of a half inning.
const VERSUS: u8 = 22;
const FISH: u32 = 1;
const BLOOPER: u32 = 5;
const LONG_ARM: u32 = 8;
const WAVES: u32 = 9;

/// Five ways to put five tables on the right side and five on the left.
fn table_place(way: i32, i: u32) -> (f32, f32) {
    let k = i as i32 >> 1;
    let (x, z) = if way == 0 {
        if k == 0 { (16.0, 85.0) } else if k == 1 { (37.0, 75.0) } else if k == 2 { (35.0, 50.0) } else if k == 3 { (22.0, 40.0) } else { (10.0, 65.0) }
    } else if way == 1 {
        if k == 0 { (10.0, 88.0) } else if k == 1 { (25.0, 77.0) } else if k == 2 { (10.0, 70.0) } else if k == 3 { (10.0, 52.0) } else { (45.0, 62.0) }
    } else if way == 2 {
        if k == 0 { (10.0, 90.0) } else if k == 1 { (10.0, 73.0) } else if k == 2 { (10.0, 55.0) } else if k == 3 { (40.0, 80.0) } else { (25.0, 65.0) }
    } else if way == 3 {
        if k == 0 { (8.0, 64.0) } else if k == 1 { (26.0, 58.0) } else if k == 2 { (39.0, 46.0) } else if k == 3 { (13.0, 52.0) } else { (26.0, 43.0) }
    } else {
        if k == 0 { (10.0, 68.0) } else if k == 1 { (37.0, 82.0) } else if k == 2 { (40.0, 55.0) } else if k == 3 { (20.0, 66.0) } else { (10.0, 85.0) }
    };
    if i & 1 == 0 { (x, z) } else { (0.0 - x, z) }
}
unsafe fn ship_load(file: *mut u32, models: u32) {
    let me = obj(0);
    if (*me).spare == 0 {
        pose_at(LYING, 0, SETTLED as f32 * 0.5);
        ship_new(3, true);
        return;
    }
    let mut i = 0;
    while i < 4 {
        (*obj(FISH + i)).shadow = 1;
        model(obj(FISH + i), fish_model(i));
        i = i + 1;
    }
    let b = obj(BLOOPER);
    setScale(b, 1.8, 1.8, 1.8);
    let mut i = 0;
    while i < 5 {
        model(obj(BLOOPER + i), 2 + i);
        i = i + 1;
    }
    // which colours of the waves are not clear: those fade, the edges stay clear
    let (list, count) = wave_colours();
    let mut i = 0;
    while i < count {
        if u8at(list + 2 * i + 1) & 15 != 0 {
            (*obj(WAVES)).m0 = (*obj(WAVES)).m0 | 1 << i as i32;
        }
        i = i + 1;
    }
    ship_new(3, true);
}
/// Where the colours of the waves are, and how many: two bytes each, the last four bits say how strong. The game has made these addresses.
unsafe fn wave_colours() -> (u32, u32) {
    let file = u32at(&raw const (*obj(0)).then as u32);
    let geometry = u32at(file + 4 * (3 + 2 * 6));
    let colours = u32at(u32at(u32at(geometry + 0x10)) + 4);
    (u32at(colours), i16at(colours + 4) as u32)
}
/// Draws the waves so strong, 0 to 15. `alpha` of an object does nothing with our models: the game uses it only for what it lights itself
/// (`DOVARender`), and ours have their light in their colours.
unsafe fn fade_waves(strong: u8) {
    let (list, count) = wave_colours();
    let mut i = 0;
    while i < count {
        if (*obj(WAVES)).m0 >> i as i32 & 1 != 0 {
            let a = list + 2 * i + 1;
            put8(a, u8at(a) & 0xF0 | strong);
        }
        i = i + 1;
    }
    storeCache(list, 2 * count);
    show(obj(WAVES), strong != 0);
}
/// `what`: see `begin`. `first`: the first half inning of the match.
unsafe fn ship_new(what: i32, first: bool) {
    let me = obj(0);
    if (*me).spare == 0 {
        if what == 3 {
            let way = random(5);
            let mut i = 0;
            while i < TABLES {
                let (o, (x, z)) = (obj(1 + i), table_place(way, i));
                (*o).x = x;
                (*o).z = z;
                (*o).state = 0;
                (*o).pause = 0;
                model(o, 0);
                place(o);
                show(o, true);
                i = i + 1;
            }
        }
        return;
    }
    // the long arm may hit again, and stands in its place
    (*me).m2 = 0;
    (*me).m3 = 0;
    (*obj(LONG_ARM)).m2 = 0;
    if what < 3 {
        return;
    }
    let mut i = 0;
    while i < 4 {
        let o = obj(FISH + i);
        // each in its part of the outfield, 70 m from home base, and not on a fielder
        let mut tries = 0;
        while tries < 6 {
            let a = ((random(80) - 40) as f32 * 0.1 + 15.0 * i as f32 - 22.5) / DEGREES;
            (*o).x = 70.0 * sine(a);
            (*o).z = 70.0 * cosine(a);
            tries = if near((*o).x, (*o).z, 8.0) < 0 { 6 } else { tries + 1 };
        }
        (*o).m0 = ((*o).x * 100.0) as i32;
        (*o).m1 = ((*o).z * 100.0) as i32;
        (*o).y = 0.5;
        (*o).high = 0.0;
        (*o).was = 0.0;
        (*o).m2 = 0;
        (*o).state = 1;
        setScale(o, 1.0, 1.0, 1.0);
        i = i + 1;
    }
    // when the sides change, Blooper may come, or he goes. So he stays for one half inning
    if (*me).m0 == 0 && !first && random(100) < 50 {
        (*me).m0 = 1;
        (*me).m1 = 0;
        (*me).high = if coin() { 1.0 } else { 0.0 - 1.0 };
    } else if (*me).m0 == 3 {
        (*me).m0 = 4;
        (*me).m1 = 0;
    }
}
unsafe extern "C" fn ship(me: *mut Obj) {
    let first = (*me).time == 0;
    let (status, team) = (u8at(STATUS), i32at(AT_BAT) + 1);
    if (*me).spare != 0 {
        if !first && (*me).time != team {
            // the sides change just now, and the picture is black. Then comes the score with the ship behind it: time for Blooper
            (*me).time = team;
            ship_new(3, false);
        } else if status == VERSUS || status < 2 {
            // black again, and then the next batter. Whoever skips the score finds the ship as it should be, too
            if (*me).m0 == 1 || (*me).m0 == 2 {
                (*me).m0 = 3;
                (*me).was = 1.0;
            } else if (*me).m0 > 3 {
                (*me).m0 = 0;
                (*me).was = 0.0;
            }
        }
    }
    let new = begin(me);
    if new != 0 {
        ship_new(new, first);
    }
    let mut i = 0;
    if (*me).spare == 0 {
        while i < TABLES {
            table(obj(1 + i));
            i = i + 1;
        }
        return;
    }
    while i < 4 {
        fish(obj(FISH + i), fish_model(i));
        i = i + 1;
    }
    blooper(me);
    lean(me);
}
/// How far the ship leans to the side with the larger x, in radians.
unsafe fn askew(me: *mut Obj) -> f32 { (*me).high * (*me).was * 5.0 / DEGREES }
/// Turns the control of something that does not lean with the ship. x, y and z: its place while the ship is level, y downwards.
unsafe fn afloat(me: *mut Obj, o: *mut Obj, x: f32, y: f32, z: f32) {
    let a = askew(me);
    let (s, c) = (sine(a), cosine(a));
    setTranslation(o, x * c + y * s, y * c - x * s, z);
}
/// Shows the ship askew. The field of this game is flat and stays so: the cameras stand on the ship and lean with it, and what `stadium.rs` has
/// marked, the sky and the sea, keeps level. Every match begins with level cameras (`resetCameras`), and nothing else of the game sets this value.
unsafe fn lean(me: *mut Obj) {
    let a = askew(me);
    let mut i = 0;
    while i < 2 {
        let up = CAMERAS + 0xA8 * i + 0x88;
        putf(up, sine(a));
        putf(up + 4, cosine(a));
        i = i + 1;
    }
    let park = u32at(PARK_FILE);
    let layout = park + u32at(park);
    let bones = u32at(layout + 4) & 0xFFFF;
    i = 0;
    while i < bones {
        let control = u32at(layout + 0x20 + 0x1C * i);
        let height = f32at(control + 0x30);
        if height != 0.0 {
            let o = control as *mut Obj;
            afloat(me, o, f32at(control + 0x2C), height - 1000.0, f32at(control + 0x28));
            setRotation(o, 0.0, 0.0, 0.0 - a * DEGREES);
        }
        i = i + 1;
    }
}
/// A table breaks. It gets a model for itself that no other one has now: its number is in `m0`. Three within a second are rare enough, but for a
/// fourth one the pieces of the first lie down at once.
unsafe fn break_table(o: *mut Obj) {
    let (mut free, mut longest, mut n) = (0, 0 - 1, 1);
    while n <= BREAKING {
        let (mut i, mut used) = (0, 0 - 1);
        while i < TABLES {
            let other = obj(1 + i);
            if (*other).state == 1 && (*other).m0 == n {
                used = (*other).time;
            }
            i = i + 1;
        }
        let used = if used < 0 { 1000 } else { used };
        if used > longest {
            longest = used;
            free = n;
        }
        n = n + 1;
    }
    let mut i = 0;
    while i < TABLES {
        let other = obj(1 + i);
        if (*other).state == 1 && (*other).m0 == free {
            (*other).m0 = 0;
            model(other, LYING);
        }
        i = i + 1;
    }
    (*o).state = 1;
    (*o).time = 0;
    (*o).m0 = free;
    model(o, free as u32);
    pose_at(free as u32, 0, 0.0);
    sound(SOUND_TABLE);
}
/// Tables: 0 stands, 1 breaks, 2 gone.
unsafe fn table(o: *mut Obj) {
    if (*o).state == 2 {
        return;
    }
    (*o).time = (*o).time + 1;
    let t = (*o).time;
    if (*o).state == 1 {
        if t >= SETTLED {
            (*o).m0 = 0;
        }
        let n = (*o).m0 as u32;
        model(o, if n == 0 { LYING } else { n });
        if n != 0 {
            pose_at(n, 0, t as f32 * 0.5);
        }
        show(o, t < 78 || t & 1 == 0);
        if t >= 108 {
            (*o).state = 2;
            show(o, false);
        }
        return;
    }
    if (*o).pause > 0 {
        (*o).pause = (*o).pause - 1;
    }
    if !live() {
        return;
    }
    let (x, z) = ((*o).x, (*o).z);
    let (dx, by, dz) = (f32at(BALL) - x, f32at(BALL + 4), f32at(BALL + 8) - z);
    let d = length(dx, 0.0, dz);
    // a throw at the height of its top knocks it over, too, and goes on
    let thrown = u8at(BALL_STATE) == 2;
    if near(x, z, 2.5) >= 0 || thrown && d < 2.3 && by > 1.4 && by < 1.85 {
        break_table(o);
        return;
    }
    if (*o).pause > 0 || !ball_is_hit() || d > 2.4 || by > 2.0 {
        return;
    }
    let (vx, vy, vz) = (f32at(BALL_VX), f32at(BALL_VX + 4), f32at(BALL_VX + 8));
    if by - vy >= 1.7 {
        // on the top
        if vy >= 0.0 {
            return;
        }
        putf(BALL + 4, 2.0);
        send_ball(vx, between(0.0 - vy, 0.0, 0.5), vz);
    } else {
        let d = if d > 0.05 { d } else { 0.05 };
        putf(BALL, x + dx / d * 2.42);
        putf(BALL + 8, z + dz / d * 2.42);
        turn_ball(dx / d, dz / d, 0.3, 0.02, 1.0);
    }
    off_the_wall();
    (*o).pause = 10;
    sound(SOUND_WOOD);
}
/// The length of the Cheep Cheeps' only animation.
const FLAP: f32 = 23.0;
fn fish_model(i: u32) -> u32 { if i < 2 { i } else { 5 + i } }
/// Cheep Cheeps on the deck: 1 flops about in its circle, 2 is gone with a puff. The fins flap all the time, whatever it does (0x80372830: half a
/// unit per frame). Only while it is gone they stand still (0x8037281C), so then it is behind the others.
unsafe fn fish(o: *mut Obj, n: u32) {
    if (*o).state == 0 {
        return;
    }
    let flap = (*o).now + 0.5;
    act(o, 0, if flap < FLAP { flap } else { flap - FLAP });
    pose(o, n);
    (*o).time = (*o).time + 1;
    let t = (*o).time;
    if (*o).state == 2 {
        let k = 1.0 - t as f32 / 12.0;
        if t >= 12 {
            (*o).state = 0;
            show(o, false);
            return;
        }
        setScale(o, 1.0 + 0.4 * (1.0 - k), k, 1.0 + 0.4 * (1.0 - k));
        return;
    }
    (*o).high = (*o).high - 0.015;
    (*o).x = (*o).x + (*o).was;
    (*o).y = (*o).y + (*o).high;
    (*o).z = (*o).z + (*o).m2 as f32 * 0.0001;
    if (*o).y < 0.5 {
        (*o).y = 0.5;
        (*o).high = 0.2 + random(20) as f32 * 0.01;
        let (a, r) = (random(628) as f32 * 0.01, random(30) as f32 * 0.1);
        let air = (*o).high * 133.3;
        (*o).was = ((*o).m0 as f32 * 0.01 + r * sine(a) - (*o).x) / air;
        (*o).m2 = (((*o).m1 as f32 * 0.01 + r * cosine(a) - (*o).z) / air * 10000.0) as i32;
        setRotation(o, 0.0, random(360) as f32, 0.0);
    }
    place(o);
    show(o, true);
    if !live() {
        return;
    }
    let n = if (*o).y < 2.5 { near((*o).x, (*o).z, 1.5) } else { 0 - 1 };
    if n >= 0 {
        knock(n, (*o).x, (*o).z);
    }
    if n >= 0 || ball_is_free() && length(f32at(BALL) - (*o).x, f32at(BALL + 4) - (*o).y, f32at(BALL + 8) - (*o).z) < 1.1 {
        (*o).state = 2;
        (*o).time = 0;
        sound(SOUND_FISH);
    }
}
/// His long arm in the animation that sways, every ten units of its time: how far the ball of the hand is in front of the foot, and how high, in
/// 0.1 m. From joint 33, which Super Sluggers takes, too (0x80645888).
static ARM_HAND: [u16; 18] = [166, 392, 158, 410, 132, 447, 97, 479, 78, 492, 97, 479, 132, 447, 158, 410, 166, 392];
/// Blooper: `m0` = 0 not there, 1 comes up, 2 leans on the ship, 3 is there, 4 lets go, 5 sinks. `m1` counts, `high` = his side, `was` = how far
/// the ship leans, 0 to 1.
unsafe fn blooper(me: *mut Obj) {
    let state = (*me).m0;
    let side = (*me).high;
    let b = obj(BLOOPER);
    if state == 0 {
        let mut i = 0;
        while i < 5 {
            rest(obj(BLOOPER + i));
            show(obj(BLOOPER + i), false);
            i = i + 1;
        }
        return;
    }
    if (*me).m1 == 0 && state == 1 {
        sound(SOUND_WAVE);
    }
    (*me).m1 = (*me).m1 + 1;
    let t = (*me).m1;
    let (mut y, mut go) = (0.0 - 10.0, state);
    // the animations of the two arms, half a unit per frame: 3 comes up, 0 waves and comes down on the deck, 1 lies there, 2 goes. Of 1 Super
    // Sluggers shows the first moment only. And of the long arm: 1 comes up, 0 sways. It goes as it comes, backwards: that is its animation 2
    let half = t as f32 * 0.5;
    let (mut clip, mut time) = (1, 0.0);
    let (mut long, mut long_time) = (0, 0.0);
    if state == 1 {
        y = t as f32 / 120.0 * 50.0 - 60.0;
        (clip, time) = if t <= 100 { (3, half) } else { (0, (t - 100) as f32) };
        (long, long_time) = (1, half);
        if t >= 120 {
            go = 2;
        }
    } else if state == 2 {
        // 70 frames less than there, see below. So they wave twice as fast, until they come down: that is 10 frames after the ship begins to lean
        (clip, time) = (0, if t < 30 { (t + 20) as f32 } else { half + 35.0 });
        // sooner than in Super Sluggers, where it begins after 110 frames: all is done while the score is shown
        if t == 40 {
            sound(SOUND_LEAN);
        }
        (*me).was = between((t - 40) as f32 / 70.0, 0.0, 1.0);
        if t >= 110 {
            go = 3;
        }
    } else if state == 4 {
        if t == 1 {
            sound(SOUND_LEAN);
        } else if t == 65 {
            sound(SOUND_WAVE);
        }
        (*me).was = between(1.0 - t as f32 / 70.0, 0.0, 1.0);
        (clip, time) = (2, half);
        (long, long_time) = (1, 50.0 - half);
        if t >= 90 {
            go = 5;
        }
    } else if state == 5 {
        clip = 0 - 1;
        (long, long_time) = (1, between(5.0 - half, 0.0, 5.0));
        y = 0.0 - 10.0 - t as f32 / 60.0 * 50.0;
        if t >= 60 {
            go = 0;
        }
    }
    // he moves slower than the others, 0.3 units per frame (0x802DDC64), and is turned by 50 degrees (0x802DDD8C), so he looks past home base, into
    // the field. Once he is up he stays at this height: all that moves then is his animation
    (*me)._more0 = (*me)._more0 + 1;
    let clock = (*me)._more0;
    pose_at(2, 0, clock as f32 * 0.3);
    afloat(me, b, 85.0 * side, 0.0 - y, 132.0);
    setRotation(b, 0.0, 50.0 * side, 0.0);
    show(b, true);
    afloat(me, obj(WAVES), 85.0 * side, 7.5, 132.0);
    // they roll in 200 frames, are a little askew, and come and go with him
    fade_waves(if state == 1 { whole(15 * t + 60, 120) as u8 } else if state == 5 { whole(15 * (60 - t) + 30, 60) as u8 } else { 15 });
    pose_at(6, 0, clock as f32 * 0.5);
    setRotation(obj(WAVES), 0.0, 0.0, 0.0 - 3.44 * side);
    let mut i = 0;
    while i < 2 {
        let o = obj(BLOOPER + 1 + i);
        if clip >= 0 {
            act(o, clip, time);
            pose(o, 3 + i);
        }
        // each is turned away from the other one a little
        afloat(me, o, 90.0 * side, 27.0, if i == 0 { 110.0 } else { 154.0 });
        setRotation(o, 0.0, if i == 0 { 80.0 * side } else { 100.0 * side }, 0.0);
        show(o, clip >= 0);
        i = i + 1;
    }
    long_arm(me, long, long_time);
    if go != state {
        (*me).m0 = go;
        (*me).m1 = 0;
    }
    // on the leaning deck the ball rolls to his side
    if (*me).was > 0.0 && ball_is_free() && f32at(BALL + 4) < 0.5 {
        putf(BALL_VX, f32at(BALL_VX) + side * (*me).was * 0.0004);
    }
}
/// The long arm sways and always turns to the ball. Once in a play it hits a ball that comes near him in the air: back to the infield. Its hand
/// needs 30 frames to the ball, it stays there until frame 100 and goes back in 30. In Super Sluggers it goes only 18 m towards the ball and
/// often misses it. `m2` of object 0: it has hit, `m3`: for how long it is out. In the arm: `m0` how long it sways, `m1` the same for its foot,
/// `m2` how far it is out, `x`, `high`, `z` the way.
unsafe fn long_arm(me: *mut Obj, clip: i32, time: f32) {
    let o = obj(LONG_ARM);
    let side = (*me).high;
    (*o).m0 = if clip != 0 || (*o).m0 >= 159 { 0 } else { (*o).m0 + 1 };
    act(o, clip, if clip == 0 { (*o).m0 as f32 * 0.5 } else { time });
    pose(o, 5);
    let there = (*me).m0 == 3;
    if there {
        (*o).m1 = if (*o).m1 >= 599 { 0 } else { (*o).m1 + 1 };
    }
    let (x, z) = (72.0 * side, 68.0);
    let (bx, by, bz) = (f32at(BALL), f32at(BALL + 4), f32at(BALL + 8));
    let flies = there && live() && u8at(BALL_STATE) == 0 && i16at(BALL_RESULT) == 0;
    // its hand hangs over to one side of the model
    let turn = angle(bx - x, z - bz);
    setRotation(o, 0.0, 0.0 - turn * DEGREES - 90.0, 0.0);
    let foot = z - 5.0 * sine((*o).m1 as f32 * 0.010472);
    let t = (*me).m3 + 1;
    if t > 1 {
        (*me).m3 = t;
        (*o).m2 = if t < 30 { t } else { 30 };
        if t <= 30 && flies {
            let k = whole((*o).m0, 20) as u32;
            let p = ((*o).m0 - 20 * k as i32) as f32 * 0.05;
            let m = &raw const ARM_HAND as u32 + 4 * k;
            let ahead = (i16at(m) as f32 + (i16at(m + 4) - i16at(m)) as f32 * p) * 0.1;
            let high = (i16at(m + 2) as f32 + (i16at(m + 6) - i16at(m + 2)) as f32 * p) * 0.1;
            let (s, c) = (sine(turn), 0.0 - cosine(turn));
            // the arm does not lean with the ship, see `afloat`. And the hand is 6.6 m beside its foot
            let a = askew(me);
            (*o).x = bx * cosine(a) + by * sine(a) - s * ahead - c * 6.6 - x;
            (*o).high = by * cosine(a) - bx * sine(a) - high + 36.0;
            (*o).z = bz - c * ahead + s * 6.6 - foot;
        }
        if t == 30 && flies {
            (*me).m2 = 1;
            let (vx, vy, vz) = (f32at(BALL_VX), f32at(BALL_VX + 4), f32at(BALL_VX + 8));
            let speed = between(length(vx, vy, vz) * 0.8, 0.2, 0.5);
            let l = length(bx, by, bz - 40.0);
            let k = speed / if l > 0.1 { l } else { 0.1 };
            send_ball(0.0 - bx * k, 0.0 - by * k, (40.0 - bz) * k);
            sound(SOUND_HAND);
        }
        if t >= 100 {
            (*me).m2 = 1;
            (*me).m3 = 0;
        }
    } else if (*o).m2 > 0 {
        (*o).m2 = (*o).m2 - 1;
    } else if flies && (*me).m2 == 0 && length(bx, 0.0, bz) > 45.0 && by > 0.0 && by < 50.0 && length(x - bx, 0.0, z - bz) < 38.0 {
        (*me).m3 = 1;
    }
    let out = (*o).m2 as f32 / 30.0;
    afloat(me, o, x + (*o).x * out, 36.0 - (*o).high * out, foot + (*o).z * out);
    show(o, true);
}

// The sounds in the order of `sounds_of` in app/src/hazards.rs. Every stadium has a sound file of its own, in which its own come behind those of
// Mario Stadium, in the same group.
const SOUND_BOUNCE: u32 = 0x3000;
const SOUND_SHATTER: u32 = 0x3001;
const SOUND_RING: u32 = 0x3002;
const SOUND_LIGHTS: u32 = 0x3003;
const SOUND_SEARCH: u32 = 0x3004;
const SOUND_FOUND: u32 = 0x3005;

const SOUND_WATER: u32 = 0x3000;
const SOUND_SPLASH: u32 = 0x3001;
const SOUND_ARROW: u32 = 0x3002;

const SOUND_CRACK: u32 = 0x3000;
const SOUND_NEXT: u32 = 0x3001;
const SOUND_BARK: u32 = 0x3002;
const SOUND_CHAIN: u32 = 0x3003;
const SOUND_HOP: u32 = 0x3004;
const SOUND_FLY: u32 = 0x3005;
const SOUND_OUT: u32 = 0x3006;
const SOUND_WAKE: u32 = 0x3007;
const SOUND_GONE: u32 = 0x3008;
const SOUND_IRON: u32 = 0x3009;

const SOUND_THROWN_OFF: u32 = 0x3000;
const SOUND_BREATH: u32 = 0x3001;
const SOUND_THROW: u32 = 0x3002;
const SOUND_KING: u32 = 0x3003;
const SOUND_LAVA: u32 = 0x3004;
const SOUND_BOOM: u32 = 0x3005;

const SOUND_PIPE: u32 = 0x3000;
const SOUND_PIPE_SIDE: u32 = 0x3001;
const SOUND_TRAIN: u32 = 0x3002;
const SOUND_PLANT: u32 = 0x3003;
const SOUND_EAT: u32 = 0x3004;
const SOUND_SPIT: u32 = 0x3005;

const SOUND_SCENT: u32 = 0x3000;
const SOUND_DIZZY: u32 = 0x3001;
const SOUND_FAST: u32 = 0x3002;
const SOUND_SHOT: u32 = 0x3003;
const SOUND_ROLL: u32 = 0x3004;
const SOUND_BARREL: u32 = 0x3005;
const SOUND_SMASH: u32 = 0x3006;
const SOUND_DRUM: u32 = 0x3007;
const SOUND_QUAKE: u32 = 0x3008;
const SOUND_DRUM_2: u32 = 0x3009;

const SOUND_GRAVE: u32 = 0x3000;
const SOUND_FADES: u32 = 0x3001;
/// Three of them, one for each ghost.
const SOUND_GHOST: u32 = 0x3002;

const SOUND_TABLE: u32 = 0x3000;
const SOUND_WOOD: u32 = 0x3001;
const SOUND_FISH: u32 = 0x3002;
const SOUND_WAVE: u32 = 0x3003;
const SOUND_LEAN: u32 = 0x3004;
const SOUND_HAND: u32 = 0x3005;
