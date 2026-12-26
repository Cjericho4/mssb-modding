//! Names we gave to characters, clips and joints. The numbers are the game's.

/// Folder number in the game's file list, and the name. Every one was looked at once.
pub const NAMES: [(usize, &str); 77] = [
    (18, "Mario"),
    (19, "Luigi"),
    (20, "Donkey Kong"),
    (21, "Diddy Kong"),
    (22, "Peach"),
    (23, "Daisy"),
    (24, "Yoshi"),
    (25, "Baby Mario"),
    (26, "Baby Luigi"),
    (27, "Bowser"),
    (28, "Wario"),
    (29, "Waluigi"),
    (30, "Koopa"),
    (31, "Toad"),
    (32, "Boo"),
    (33, "Toadette"),
    (34, "Shy Guy"),
    (35, "Birdo"),
    (36, "Monty Mole"),
    (37, "Bowser Jr"),
    (38, "Paratroopa"),
    (39, "Pianta"),
    (40, "Red Pianta"),
    (41, "Yellow Pianta"),
    (42, "Noki"),
    (43, "Red Noki"),
    (44, "Green Noki"),
    (45, "Hammer Bro"),
    (46, "Toadsworth"),
    (47, "Blue Toad"),
    (48, "Yellow Toad"),
    (49, "Green Toad"),
    (50, "Purple Toad"),
    (51, "Magikoopa"),
    (52, "Red Magikoopa"),
    (53, "Green Magikoopa"),
    (54, "Yellow Magikoopa"),
    (55, "King Boo"),
    (56, "Petey Piranha"),
    (57, "Dixie Kong"),
    (58, "Goomba"),
    (59, "Paragoomba"),
    (60, "Red Koopa"),
    (61, "Green Paratroopa"),
    (62, "Blue Shy Guy"),
    (63, "Yellow Shy Guy"),
    (64, "Green Shy Guy"),
    (65, "Gray Shy Guy"),
    (66, "Dry Bones"),
    (67, "Green Dry Bones"),
    (68, "Dark Bones"),
    (69, "Blue Dry Bones"),
    (70, "Fire Bro"),
    (71, "Boomerang Bro"),
    (72, "Wiggler"),
    (73, "Blooper"),
    (74, "Funky Kong"),
    (75, "Tiny Kong"),
    (76, "Kritter"),
    (77, "Blue Kritter"),
    (78, "Red Kritter"),
    (79, "Brown Kritter"),
    (80, "King K Rool"),
    (81, "Baby Peach"),
    (82, "Baby Daisy"),
    (83, "Baby DK"),
    (84, "Red Yoshi"),
    (85, "Blue Yoshi"),
    (86, "Yellow Yoshi"),
    (87, "Light-Blue Yoshi"),
    (88, "Pink Yoshi"),
    (89, "Unused Yoshi A"),
    (90, "Unused Yoshi B"),
    (91, "Unused Toad"),
    (92, "Unused Pianta"),
    (93, "Unused Kritter"),
    (94, "Unused Koopa"),
];

/// The same model and clips with other pictures: first the one that lends its name.
pub const COLOURS: &[(usize, &[usize])] = &[
    (24, &[84, 85, 86, 87, 88, 89, 90]),
    (30, &[60, 94]),
    (31, &[47, 48, 49, 50, 91]),
    (34, &[62, 63, 64, 65]),
    (38, &[61]),
    (39, &[40, 41, 92]),
    (42, &[43, 44]),
    (51, &[52, 53, 54]),
    (66, &[67, 69]),
    (70, &[71]),
    (76, &[77, 78, 79, 93]),
];

/// Files 6 to 14 of a character hold clips.
pub const CLIP_FILES: [(usize, &str); 9] = [(6, "field"), (7, "bat"), (8, "run"), (9, "pitch"), (10, "catch"), (11, "mvp"), (12, "menu"), (13, "file13"), (14, "file14")];

/// What the clips show, worked out on Funky Kong beside the clips of Mario Superstar Baseball. All 77 characters have the same number
/// of clips per file. "~" is a guess from the picture. Clips that are missing here have no name yet.
const CLIPS: &[(usize, usize, &str)] = &[
    (6, 0, "stand"),
    (6, 1, "hold_ball"),
    (6, 2, "ready"),
    (6, 3, "ready_overhead"),
    (6, 4, "disappointed"),
    (6, 6, "run"),
    (6, 7, "run_look_up"),
    (6, 8, "walk"),
    (6, 9, "walk_look_up"),
    (6, 10, "walk_back"),
    (6, 11, "sidle_left"),
    (6, 12, "sidle_right"),
    (6, 13, "run_low"),
    (6, 14, "jump_other~"),
    (6, 15, "catch_front"),
    (6, 16, "catch_low"),
    (6, 17, "catch_right"),
    (6, 18, "catch_left"),
    (6, 19, "dive"),
    (6, 20, "pick_up"),
    (6, 21, "throw"),
    (6, 22, "throw_long"),
    (6, 23, "throw_lob"),
    (6, 24, "jump_rise"),
    (6, 25, "jump_hang"),
    (6, 26, "jump_land"),
    (6, 27, "low_swipe~"),
    (6, 30, "on_fire"),
    (6, 31, "dizzy~"),
    (6, 33, "hit_by_ball"),
    (6, 37, "knocked_down"),
    (6, 38, "get_up"),
    (6, 39, "wall_hang"),
    (6, 40, "wall_catch"),
    (6, 41, "wall_climb"),
    (6, 42, "wall_right"),
    (6, 43, "wall_left"),
    (7, 0, "idle"),
    (7, 1, "swing"),
    (7, 2, "swing_end"),
    (7, 3, "swing_reset"),
    (7, 4, "ready"),
    (7, 5, "charge_hold"),
    (7, 6, "charge_cancel~"),
    (7, 7, "small_swing"),
    (7, 8, "small_swing_end"),
    (7, 9, "swing_reset_2"),
    (7, 10, "strike_pose"),
    (7, 11, "hold_pose"),
    (7, 12, "bunt_start"),
    (7, 13, "bunt_hold"),
    (7, 14, "bunt_end"),
    (7, 15, "bunt_strikeout"),
    (7, 16, "swinging_strikeout"),
    (7, 17, "looking_strikeout"),
    (7, 18, "charge_strikeout"),
    (7, 19, "base_on_balls"),
    (7, 20, "hit_by_pitch"),
    (7, 21, "unhappy~"),
    (7, 22, "swing_other~"),
    (7, 23, "turn_to_base~"),
    (7, 24, "intro"),
    (7, 26, "walk_up"),
    (8, 0, "run"),
    (8, 1, "walk"),
    (8, 2, "skid"),
    (8, 3, "turn_round"),
    (8, 4, "slide_start"),
    (8, 5, "slide_end"),
    (8, 6, "slide_end_side"),
    (8, 9, "wait"),
    (8, 10, "excited"),
    (8, 11, "celebration"),
    (8, 12, "home_run"),
    (9, 0, "idle"),
    (9, 1, "wind_up"),
    (9, 2, "charge"),
    (9, 3, "charged_pitch"),
    (9, 4, "wait"),
    (9, 5, "recover"),
    (9, 6, "pitch"),
    (9, 7, "happy"),
    (9, 8, "sad"),
    (9, 9, "taunt"),
    (10, 0, "catcher_idle"),
    (11, 0, "mvp_entrance"),
    (12, 0, "menu_idle~"),
    (12, 1, "run_arms_out~"),
    (12, 4, "stretch~"),
    (12, 22, "jump_for_joy~"),
    (12, 23, "win_celebration"),
];

/// Joints whose meaning is known. Mario Superstar Baseball uses the same numbers.
const JOINTS: &[(u16, &str)] = &[
    (0, "root"),
    (2, "item.L"),
    (3, "item.R"),
    (4, "hips"),
    (5, "pelvis"),
    (6, "spine"),
    (7, "chest"),
    (8, "neck"),
    (9, "head"),
    (16, "collar.L"),
    (17, "upper_arm.L"),
    (18, "forearm.L"),
    (19, "hand.L"),
    (22, "collar.R"),
    (23, "upper_arm.R"),
    (24, "forearm.R"),
    (25, "hand.R"),
    (28, "thigh.L"),
    (29, "shin.L"),
    (30, "foot.L"),
    (31, "toes.L"),
    (32, "thigh.R"),
    (33, "shin.R"),
    (34, "foot.R"),
    (35, "toes.R"),
];

pub const NO_TRACK: u16 = 0xFFFF;

pub fn name(folder: usize) -> &'static str {
    NAMES.iter().find(|n| n.0 == folder).map_or("?", |n| n.1)
}
pub fn colour_of(folder: usize) -> Option<usize> {
    COLOURS.iter().find(|c| c.1.contains(&folder)).map(|c| c.0)
}
pub fn joint(track: u16) -> Option<&'static str> {
    JOINTS.iter().find(|j| j.0 == track).map(|j| j.1)
}
/// ("bat_01_swing", is the meaning a guess?)
pub fn clip(file: usize, index: usize) -> (String, bool) {
    let group = CLIP_FILES.iter().find(|f| f.0 == file).map_or("?", |f| f.1);
    let known = CLIPS.iter().find(|c| c.0 == file && c.1 == index).map_or("", |c| c.2);
    let plain = known.trim_end_matches('~');
    let name = if plain.is_empty() { format!("{group}_{index:02}") } else { format!("{group}_{index:02}_{plain}") };
    (name, known.ends_with('~'))
}

/// Number, exact name or part of a name.
pub fn find(text: &str) -> Result<usize, String> {
    let low = text.trim().to_lowercase();
    if let Some(n) = low.parse().ok().filter(|n| NAMES.iter().any(|x| x.0 == *n)) {
        return Ok(n);
    }
    let hits = |f: &dyn Fn(&str) -> bool| NAMES.iter().filter(|n| f(&n.1.to_lowercase())).collect::<Vec<_>>();
    let mut h = hits(&|n| n == low);
    if h.is_empty() && !low.is_empty() {
        h = hits(&|n| n.contains(&low));
    }
    match h[..] {
        [one] => Ok(one.0),
        [] => Err(format!("There is no character \"{text}\". Use \"list\".")),
        _ => Err(format!("\"{text}\" fits several: {}", h.iter().map(|n| format!("{} {}", n.0, n.1)).collect::<Vec<_>>().join(", "))),
    }
}
