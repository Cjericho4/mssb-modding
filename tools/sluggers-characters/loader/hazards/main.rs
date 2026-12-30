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
    _more: [i32; 3],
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
const BALL_RESULT: u32 = BALL + 0x1B7A; // s16: -1 foul, 0 in the air, 1 on the ground, 2 fielded, 3 caught
const BALL_STATE: u32 = BALL + 0x1BC9; // 0 hit, 1 held, 2 thrown, 3 loose
const BALL_DEAD: u32 = BALL + 0x1BD1;
const BALL_ROLLS: u32 = BALL + 0x1BE4;
const BALL_TOUCHED: u32 = BALL + 0x1BF1; // the ball has hit something of the stadium in this play
const LOGIC: u32 = 0x8089_298C;
const AT_BAT: u32 = LOGIC + 4; // the team
const BATTER: u32 = LOGIC + 0xDC; // per team
const STATUS: u32 = LOGIC + 0x11E; // 0 before a play, 1 at bat, 2 the ball is live
const FIELDERS: u32 = 0x8088_F368;
const FIELDER: u32 = 0x268;
const DOWN: u32 = 0x210; // knocked out
const ACTION: u32 = 0x259; // 2 = dive
const THINGS: u32 = 0x8089_61C4; // the frame of the stadium objects
const MODELS: u32 = 0x8036_E548 + 0x60 + 12;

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
/// The ball goes another way from now on.
unsafe fn send_ball(x: f32, y: f32, z: f32) {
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
/// All with the volume of the older game's loud hazards.
unsafe fn sound(n: u32) {
    (*obj(0)).voice = sndStart(n, 110, 63, 0) as i32; // -1: it is not in memory. For tests
}

// ---- what comes from the program ----
/// The kinds of stadium, and how many models of each. The order of the models is that of `app/src/hazards.rs`.
const PEACH: u32 = 1;
const WARIO: u32 = 2;
const NIGHT: u32 = 0x100;

/// Object 0 of every stadium: it shows nothing and notices when a play, a batter or a half inning begins.
unsafe fn begin(o: *mut Obj) -> i32 {
    let (status, team) = (u8at(STATUS) as i32, i32at(AT_BAT));
    let batter = i32at(BATTER + 4 * team as u32) + 1;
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
    let count = if kind == PEACH { if night != 0 { 1 + FREEZIES + PIECES + RINGS + LIGHTS } else { 1 + FREEZIES + PIECES } } else { 24 };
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
    if kind == PEACH {
        peach_load(night != 0, file);
        (*obj(0)).update = peach as u32;
    } else {
        wario_load();
        (*obj(0)).update = wario as u32;
    }
}
trait Add1 { unsafe fn add(self, n: usize) -> Self; }
impl Add1 for *mut u8 { #[inline(always)] unsafe fn add(self, n: usize) -> *mut u8 { (self as u32 + n as u32) as *mut u8 } }
impl Add1 for *mut u32 { #[inline(always)] unsafe fn add(self, n: usize) -> *mut u32 { (self as u32 + 4 * n as u32) as *mut u32 } }

// ---- Peach Ice Garden ----
// Objects: 1 to 5 Freezies, 14 pieces of the last one that broke, at night 6 star rings and 9 spotlights. Models: Freezie, 14 pieces, ring, spotlight.
const FREEZIES: u32 = 5;
const PIECES: u32 = 14;
const NIGHTLY: u32 = 1 + FREEZIES + PIECES;
const RINGS: u32 = 6;
const LIGHTS: u32 = 9;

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
/// Star rings in the air. A ball that flies through one turns the spotlights on: they follow the ball and the fielders.
unsafe fn rings(me: *mut Obj) {
    if ball_is_free() && u8at(BALL_STATE) == 0 {
        let (bx, by, bz) = (f32at(BALL), f32at(BALL + 4), f32at(BALL + 8));
        let mut i = 0;
        while i < RINGS {
            let o = obj(NIGHTLY + i);
            if (*o).state == 0 && length(bx - (*o).x, by - (*o).y, bz - (*o).z) < 4.2 {
                (*o).state = 1;
                show(o, false);
                (*me).m1 = 1;
                sound(SOUND_RING);
                sound(SOUND_LIGHTS);
            }
            i = i + 1;
        }
    }
    let on = (*me).m1 != 0 && live();
    let mut i = 0;
    while i < LIGHTS {
        let o = obj(NIGHTLY + RINGS + i);
        // the ball, then all fielders but the catcher
        let at = if i == 0 { BALL } else { FIELDERS + if i == 1 { 0 } else { i } * FIELDER };
        (*o).x = f32at(at);
        (*o).z = f32at(at + 8);
        place(o);
        show(o, on);
        i = i + 1;
    }
}

// ---- Wario City ----
// Objects: 1 to 5 manholes (closed, or the open rim), 6 to 10 the lid that the water lifts, 11 to 15 the water, 16 to 23 arrows.
// Models: closed manhole, rim, lid, water, arrow, lit arrow.
const HOLES: u32 = 5;
const ARROWS: u32 = 8;
const SMALL: f32 = 0.7; // the manholes are drawn smaller than their models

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
            (*o).y = 0.0 - 0.4;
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
    model(o, 0);
    setRotation(o, 0.0, 0.0, 0.0);
    show(o, true);
    show(lid, false);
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
/// How far the lid moves in one frame, in cm: quickly up, then it dances on the water.
fn rise(t: i32) -> i32 {
    if t < 40 {
        33 - t
    } else {
        // from -7 up to 13 and back in 40 frames
        let k = t - 40;
        let k = if k >= 40 { k - 40 } else { k };
        if k < 20 { k - 7 } else { 33 - k }
    }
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
    let free = ball_is_free();
    if (*o).state == 1 {
        // armed: it rattles
        (*o).time = (*o).time + 1;
        let t = (*o).time & 31;
        let shake = if t < 16 { if t & 2 == 0 { 1.6 } else { 0.0 - 1.6 } } else { 0.0 };
        setRotation(o, shake, 0.0, shake * 0.6);
        if free && length(dx, by, dz) < 8.0 {
            (*o).state = 2;
            (*o).time = 0;
            model(o, 1);
            setRotation(o, 0.0, 0.0, 0.0);
            show(lid, true);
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
        (*o).high = before - (*o).was;
        if t == 0 {
            (*o).was = before / 55.0;
            (*o).high = before - (*o).was;
        }
        if t >= 55 {
            hole_close(i, 0);
            return;
        }
    }
    let high = (*o).high;
    (*lid).y = high - 0.2;
    place(lid);
    setRotation(lid, 0.0, (*lid).turn, 0.0);
    (*lid).turn = (*lid).turn + 2.0;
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

// The sounds in the order of `SOUNDS` in app/src/hazards.rs. They stand behind those of Mario Stadium, in the same sound group.
const SOUND_BOUNCE: u32 = 0x3000;
const SOUND_SHATTER: u32 = 0x3001;
const SOUND_RING: u32 = 0x3002;
const SOUND_LIGHTS: u32 = 0x3003;
const SOUND_WATER: u32 = 0x3004;
const SOUND_SPLASH: u32 = 0x3005;
const SOUND_ARROW: u32 = 0x3006;
