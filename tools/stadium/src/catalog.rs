//! The surfaces this editor may change, each proven against the USA revision 0 disc.
//! A surface missing here cannot be exported. `docs/TECHNICAL_MAP.md` holds the evidence.

/// xxh64 of `sys/main.dol`, USA revision 0.
pub const DOL: u64 = 0xe301a1c7183b4c70;
/// `StadiumFiles` in main.dol: three descriptors (normal, minigame, practice) per stadium ID.
pub const STADIUM_FILES: u32 = 0x800efbe8;

/// How the game combines the picture with what is behind it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Draw {
    /// A solid board. The picture needs a background colour.
    Solid,
    /// Transparent pixels show what is behind.
    Clear,
    /// The picture's light is added to the turf, so black adds nothing.
    Glow,
    /// Only the shape is used. The game fills it with darker grass.
    Stencil,
}

/// Which way round the game shows a picture.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Facing {
    /// As drawn.
    Straight,
    /// Mirrored everywhere. The export is flipped to make up for it.
    Mirrored,
    /// Mirrored on some copies only, so no single picture reads correctly on all of them.
    Both,
}

/// How a picture covers its surface.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Fill {
    /// One picture is placed on a board and can be moved.
    Place,
    /// The surface repeats its picture many times, like paint or wallpaper.
    Tile,
    /// One picture is stretched over the whole sky: its top is overhead, its bottom below the horizon.
    Sky,
}

/// Another texture that covers part of the same surface and gets the same picture.
#[derive(Clone, Copy, Debug, serde::Serialize)]
pub struct Twin {
    /// Texture number.
    pub texture: usize,
    /// Rio's file name without `.png`.
    pub key: &'static str,
    /// Triangles that draw it.
    pub triangles: usize,
    /// Width and height of one repeat in game units, so the picture keeps its scale.
    pub size: [f32; 2],
}

/// The ragged strip where grass meets dirt. The editor draws it from the user's own grass and dirt.
#[derive(Clone, Copy, Debug)]
pub struct Edge {
    /// The strip itself: dirt side at the top of its picture, grass at the bottom.
    pub strip: Twin,
    /// Exported pixels per original pixel.
    pub scale: usize,
    /// Surface ID of the grass.
    pub grass: &'static str,
    /// Surface ID of the dirt.
    pub dirt: &'static str,
}

/// A spot of a picture that the game also stretches over a thing players read during a game.
#[derive(Clone, Copy, Debug, serde::Serialize)]
pub struct Cue {
    /// What it colours.
    pub what: &'static str,
    /// The spot with a small margin: left, top, right, bottom from 0 to 1.
    pub area: [f32; 4],
    /// Its colour in the original picture, kept unless the user turns that off.
    pub colour: [u8; 3],
}

/// Where one texture ends up on screen.
#[derive(Clone, Copy, Debug, serde::Serialize)]
pub struct Surface {
    /// Stable ID used in saved projects.
    pub id: &'static str,
    /// Short name.
    pub name: &'static str,
    /// Where to look for it.
    pub place: &'static str,
    /// Texture number in the park's scene archive.
    pub texture: usize,
    /// Rio's file name for the untouched texture, without `.png`.
    pub key: &'static str,
    /// Camera spot that shows it best, for surfaces spread over the park. Empty for a board.
    pub look: &'static str,
    /// Part of the park it belongs to, for grouping in the window.
    pub group: &'static str,
    /// 1 for a picture that only the night version of Mario Stadium has.
    pub variant: usize,
    /// Blend behaviour.
    pub draw: Draw,
    /// Placed once or repeated.
    pub fill: Fill,
    /// Every way the park draws it: layer, colour mode and blend word.
    pub uses: &'static [(usize, u8, u16)],
    /// Top and bottom of the part of the texture that is ever seen, from 0 to 1. Only for a sky.
    pub band: [f32; 2],
    /// Other textures on the same surface.
    pub twins: &'static [Twin],
    /// Width and height of the board, or of one repeat, in game units.
    pub size: [f32; 2],
    /// Exported pixels per original pixel.
    pub scale: usize,
    /// Triangles that draw it in the normal park.
    pub triangles: usize,
    /// Which way round it is shown, seen from the field.
    pub facing: Facing,
    /// How often the picture is seen.
    pub copies: &'static str,
    /// Things to know before designing.
    pub note: &'static str,
    /// Parts of the picture that must stay empty: left, top, right, bottom from 0 to 1.
    pub keep_clear: &'static [[f32; 4]],
    /// Spots that also colour a play cue somewhere else.
    pub cues: &'static [Cue],
    /// Added-light pictures that belong to the original art and are blanked with it.
    pub blank: &'static [Blank],
    /// Every stadium file holding the same texture.
    pub files: &'static [&'static str],
    /// Those of `files` that hold it but never draw it, so nothing changes there.
    pub idle: &'static [&'static str],
    /// Themes bundled with Rio 2.3.0 that replace the same texture.
    pub themes: &'static [&'static str],
}

/// A second picture that has to disappear when the main one changes.
#[derive(Clone, Copy, Debug, serde::Serialize)]
pub struct Blank {
    /// Texture number.
    pub texture: usize,
    /// Rio's file name without `.png`.
    pub key: &'static str,
    /// Triangles that draw it.
    pub triangles: usize,
}

/// Defaults for a sign that shows one picture.
const SIGN: Surface = Surface {
    id: "",
    name: "",
    place: "",
    texture: 0,
    key: "",
    look: "",
    group: "Signs",
    variant: 0,
    draw: Draw::Solid,
    fill: Fill::Place,
    uses: &[(0, 1, 0x4a1)],
    band: [0.0, 1.0],
    twins: &[],
    size: [1.0, 1.0],
    scale: 8,
    triangles: 0,
    facing: Facing::Straight,
    copies: "Once",
    note: "",
    keep_clear: &[],
    cues: &[],
    blank: &[],
    files: &[],
    idle: &[],
    themes: &[],
};

/// Defaults for paint that repeats.
#[allow(dead_code)]
const TILE: Surface = Surface {
    fill: Fill::Tile,
    look: "outfield",
    copies: "Many times, side by side",
    ..SIGN
};

/// A surface that was examined and refused.
#[derive(Clone, Copy, Debug, serde::Serialize)]
pub struct Held {
    /// Short name.
    pub name: &'static str,
    /// Texture number.
    pub texture: usize,
    /// Why it cannot be exported.
    pub reason: &'static str,
}

/// Haze between the camera and far things. The sky is drawn without it.
#[derive(Clone, Copy, Debug, serde::Serialize)]
pub struct Fog {
    /// Colour it fades to.
    pub colour: [u8; 3],
    /// Distance where it starts and where it is complete, in game units.
    pub range: [f32; 2],
    /// Whether it thickens slowly at first (the game's reversed square curve) instead of evenly.
    pub late: bool,
}

/// One playable park.
#[derive(Clone, Copy, Debug)]
pub struct Park {
    /// ID used in saved projects.
    pub id: &'static str,
    /// Name used by Front Office lineups and Rio HUD files.
    pub name: &'static str,
    /// The game's stadium ID.
    pub stadium: usize,
    /// Only used by a minigame, so it has no place in the league.
    pub minigame: bool,
    /// xxh64 of the unpacked normal-game stadium file.
    pub file: u64,
    /// xxh64 of the night version, where Rio offers one.
    pub night: Option<u64>,
    /// Haze, from the park's record in game.rel.
    pub fog: Option<Fog>,
    /// Where grass meets dirt, if the park has one strip for it.
    pub edge: Option<Edge>,
    /// Surfaces that can be exported.
    pub surfaces: &'static [Surface],
    /// Surfaces that cannot.
    pub held: &'static [Held],
}

/// Names of the stadium files, indexed by `stadium * 3 + variant`.
pub const FILES: [&str; 21] = [
    "Mario Stadium",
    "Mario Stadium minigame",
    "Mario Stadium practice",
    "Bowser Castle",
    "Bowser Castle minigame",
    "Bowser Castle practice",
    "Wario Palace",
    "Wario Palace",
    "Wario Palace",
    "Yoshi Park",
    "Yoshi Park minigame",
    "Yoshi Park",
    "Peach Garden",
    "Peach Garden minigame",
    "Peach Garden",
    "DK Jungle",
    "DK Jungle",
    "DK Jungle",
    "Toy Field",
    "Toy Field",
    "Toy Field",
];

const MARIO_FILES: &[&str] = &[
    "Mario Stadium",
    "Mario Stadium minigame",
    "Mario Stadium practice",
    "Bowser Castle practice",
];

const PEACH_FILES: &[&str] = &["Peach Garden", "Peach Garden minigame"];

/// The six parks of a normal game and the Toy Field minigame, in stadium ID order.
pub const PARKS: [Park; 7] = [
    Park {
        id: "mario-stadium",
        name: "Mario Stadium",
        stadium: 0,
        minigame: false,
        file: 0x46d124d32162c6f9,
        night: Some(0xa1e499b96b496ee2),
        fog: None,
        edge: Some(Edge {
            strip: Twin {
                texture: 18,
                key: "tex1_256x64_m_aa1a38b317eea404_14",
                triangles: 482,
                size: [3.975, 1.304],
            },
            scale: 4,
            grass: "mario-grass",
            dirt: "mario-dirt",
        }),
        surfaces: &[
            Surface {
                id: "mario-turf",
                name: "Center field turf mark",
                place: "Painted on the grass behind second base",
                texture: 73,
                key: "tex1_512x64_176cbb167ce85bca_e15a9993b3190065_8",
                draw: Draw::Glow,
                size: [38.7, 5.46],
                scale: 4,
                triangles: 24,
                note: "The game adds this picture's light to the grass. Bright colours show best and black disappears.",
                files: MARIO_FILES,
                idle: &["Bowser Castle practice"],
                uses: &[(0, 1, 0x421)],
                group: "Field",
                ..SIGN
            },
            Surface {
                id: "mario-emblem",
                name: "Scoreboard emblem",
                place: "The round badge on top of the scoreboard",
                texture: 137,
                key: "tex1_64x64_2fc3e7db12b19785_14",
                size: [5.28, 4.58],
                triangles: 60,
                facing: Facing::Mirrored,
                note: "The badge is round, so the corners are cut off. Its rim takes the colour at the edge of your picture.",
                files: MARIO_FILES,
                idle: &["Bowser Castle practice"],
                ..SIGN
            },
            Surface {
                id: "mario-grass",
                name: "Grass",
                place: "All the grass, infield and outfield",
                texture: 12,
                key: "tex1_256x256_m_fabe3c551c053784_14",
                group: "Field",
                size: [4.3, 4.008],
                scale: 4,
                triangles: 334,
                note: "The game lays its mowing pattern over your grass. The ragged edge around the dirt is drawn from your picture too.",
                files: MARIO_FILES,
                themes: &[
                    "Candy Land Theme",
                    "Cyan Theme",
                    "Golden Theme",
                    "Purple Theme",
                    "Red Theme",
                ],
                ..TILE
            },
            Surface {
                id: "mario-dirt",
                name: "Infield dirt",
                place: "Base paths, mound and warning track",
                texture: 11,
                key: "tex1_256x256_m_0b13a05bba53acbe_14",
                group: "Field",
                look: "infield",
                twins: &[Twin {
                    texture: 17,
                    key: "tex1_128x128_m_bc0c7e8dd39475cd_14",
                    triangles: 56,
                    size: [1.691, 1.929],
                }],
                size: [3.745, 3.663],
                scale: 4,
                triangles: 289,
                note: "The ragged edge next to the grass is drawn from your picture too.",
                files: MARIO_FILES,
                themes: &[
                    "Candy Land Theme",
                    "Cyan Theme",
                    "Golden Theme",
                    "Purple Theme",
                    "Red Theme",
                ],
                ..TILE
            },
            Surface {
                id: "mario-mow-out",
                name: "Mowing pattern, outfield",
                place: "Lighter stripes on the outfield grass",
                texture: 26,
                key: "tex1_64x64_e8874bb2584dd654_1f0c66a42c01585c_8",
                group: "Field",
                draw: Draw::Glow,
                uses: &[(0, 1, 0x421)],
                size: [8.267, 8.267],
                triangles: 51,
                note: "The game adds this picture's light to the grass, so black adds nothing. Keep it dark and soft. The original is only a few shades above black. The picture lies turned by 45 degrees, its top toward right field, so a diagonal stripe in it runs straight out or straight across. The Challenge map uses the same picture for its small field.",
                files: MARIO_FILES,
                idle: &["Bowser Castle practice"],
                ..TILE
            },
            Surface {
                id: "mario-mow-in",
                name: "Mowing pattern, infield",
                place: "Lighter stripes inside the diamond",
                texture: 25,
                key: "tex1_64x64_ba55ef81e90e56e1_1f0c66a42c01585c_8",
                group: "Field",
                look: "infield",
                draw: Draw::Glow,
                uses: &[(0, 1, 0x421)],
                size: [6.663, 7.694],
                triangles: 18,
                note: "The game adds this picture's light to the grass, so black adds nothing. Keep it dark and soft. Its top points to the outfield. The Challenge map uses the same picture for its small field.",
                files: MARIO_FILES,
                idle: &["Bowser Castle practice"],
                ..TILE
            },
            Surface {
                id: "mario-wall",
                name: "Outfield wall",
                place: "The wall from corner to corner",
                texture: 27,
                key: "tex1_128x64_7a9971b6c1cac140_14",
                group: "Walls",
                twins: &[Twin {
                    texture: 28,
                    key: "tex1_128x64_0ca1de441c6b3222_14",
                    triangles: 21,
                    size: [11.07, 4.016],
                }],
                size: [11.89, 4.016],
                triangles: 47,
                note: "The bunting and its shadows stay on top of your picture.",
                files: MARIO_FILES,
                themes: &[
                    "Candy Land Theme",
                    "Cyan Theme",
                    "Golden Theme",
                    "Purple Theme",
                    "Red Theme",
                ],
                ..TILE
            },
            Surface {
                id: "mario-wall-top",
                name: "Outfield wall top",
                place: "The flat top edge of the outfield wall",
                texture: 29,
                key: "tex1_128x8_46fc01a671300a84_14",
                group: "Walls",
                size: [11.92, 0.717],
                triangles: 32,
                facing: Facing::Both,
                note: "It is seen as a thin line, so use a plain colour.",
                files: MARIO_FILES,
                themes: &[
                    "Candy Land Theme",
                    "Cyan Theme",
                    "Golden Theme",
                    "Purple Theme",
                    "Red Theme",
                ],
                ..TILE
            },
            Surface {
                id: "mario-side-wall",
                name: "Side walls",
                place: "The low walls in foul ground",
                texture: 32,
                key: "tex1_256x32_f14b0b3d59fe77ec_14",
                group: "Walls",
                look: "backstop",
                size: [15.4, 2.008],
                scale: 4,
                triangles: 50,
                facing: Facing::Both,
                files: MARIO_FILES,
                themes: &[
                    "Candy Land Theme",
                    "Cyan Theme",
                    "Golden Theme",
                    "Purple Theme",
                    "Red Theme",
                ],
                ..TILE
            },
            Surface {
                id: "mario-side-top",
                name: "Side wall top",
                place: "The flat top edge of the low walls",
                texture: 34,
                key: "tex1_128x8_a41b70aaa3d7ea9b_253e82198ad579f2_8",
                group: "Walls",
                look: "backstop",
                size: [7.707, 0.5153],
                triangles: 22,
                facing: Facing::Both,
                note: "It is seen as a thin line, so use a plain colour.",
                files: MARIO_FILES,
                themes: &[
                    "Candy Land Theme",
                    "Cyan Theme",
                    "Golden Theme",
                    "Purple Theme",
                    "Red Theme",
                ],
                ..TILE
            },
            Surface {
                id: "mario-bunting",
                name: "Bunting",
                place: "Half-round cloths hung on the outfield wall",
                texture: 75,
                key: "tex1_128x64_0907887cf04b87f4_14",
                group: "Walls",
                look: "homerun",
                size: [6.705, 3.331],
                triangles: 126,
                copies: "On seven cloths along the wall",
                note: "The cloth is a half circle, flat side up, so the lower corners are cut off. The shadow on the wall behind goes away.",
                blank: &[
                    Blank {
                        texture: 109,
                        key: "tex1_64x32_fed6608c920af54f_602f413bc39a6204_8",
                        triangles: 12,
                    },
                    Blank {
                        texture: 110,
                        key: "tex1_64x32_bded1d03043bb1c5_d08f3c7c372b7f2e_8",
                        triangles: 12,
                    },
                ],
                files: MARIO_FILES,
                idle: &["Bowser Castle practice"],
                ..SIGN
            },
            Surface {
                id: "mario-seats-low",
                name: "Lower seats",
                place: "Seats of the lower deck, behind the crowd",
                texture: 52,
                key: "tex1_128x32_f00ca1fe6cd65199_b1c9a0835c205592_8",
                group: "Stands",
                look: "backstop",
                draw: Draw::Clear,
                size: [10.53, 1.902],
                triangles: 51,
                facing: Facing::Both,
                note: "The original shows a row of blue seats with an empty gap under it. The crowd covers most of them.",
                files: MARIO_FILES,
                idle: &["Bowser Castle practice"],
                ..TILE
            },
            Surface {
                id: "mario-seats-high",
                name: "Upper seats",
                place: "Seats of the upper deck, behind the crowd",
                texture: 53,
                key: "tex1_128x32_da26310ed7ccbbc8_02bbcb9faea8c250_8",
                group: "Stands",
                look: "backstop",
                draw: Draw::Clear,
                size: [10.53, 1.778],
                triangles: 42,
                facing: Facing::Both,
                note: "The original shows a row of seats with an empty gap under it. The crowd covers most of them.",
                files: MARIO_FILES,
                idle: &["Bowser Castle practice"],
                ..TILE
            },
            Surface {
                id: "mario-deck",
                name: "Deck front",
                place: "The long pale band along both decks",
                texture: 30,
                key: "tex1_256x32_13f965833181ec10_14",
                group: "Stands",
                look: "infield",
                size: [16.03, 2.016],
                scale: 4,
                triangles: 508,
                facing: Facing::Both,
                files: MARIO_FILES,
                ..TILE
            },
            Surface {
                id: "mario-steps",
                name: "Steps",
                place: "Stairs between the seats",
                texture: 46,
                key: "tex1_32x128_440654ba45634c6f_f1cf205d3703c220_8",
                group: "Stands",
                look: "backstop",
                size: [2.209, 8.647],
                triangles: 102,
                facing: Facing::Both,
                files: MARIO_FILES,
                ..TILE
            },
            Surface {
                id: "mario-roof",
                name: "Roof, top",
                place: "The curved roofs seen from above",
                texture: 31,
                key: "tex1_64x128_0e8eaee1926028d9_14",
                group: "Stands",
                look: "overhead",
                size: [4.751, 11.11],
                triangles: 384,
                facing: Facing::Both,
                files: MARIO_FILES,
                idle: &["Bowser Castle practice"],
                ..TILE
            },
            Surface {
                id: "mario-roof-under",
                name: "Roof, underside",
                place: "The curved roofs seen from the field",
                texture: 41,
                key: "tex1_64x128_21f271dd31635fbe_14",
                group: "Stands",
                look: "infield",
                size: [4.751, 11.11],
                triangles: 192,
                facing: Facing::Both,
                files: MARIO_FILES,
                idle: &["Bowser Castle practice"],
                ..TILE
            },
            Surface {
                id: "mario-dugout",
                name: "Dugout back wall",
                place: "Behind the benches on both sides",
                texture: 35,
                key: "tex1_256x64_765f8b4aa53d8382_14",
                group: "Stands",
                look: "infield",
                size: [17.32, 4.008],
                scale: 4,
                triangles: 4,
                facing: Facing::Both,
                files: MARIO_FILES,
                ..TILE
            },
            Surface {
                id: "mario-scoreboard",
                name: "Scoreboard board",
                place: "The big board behind the numbers",
                texture: 135,
                key: "tex1_128x64_4ee152cf61a8802b_14",
                group: "Scoreboard",
                look: "outfield",
                size: [16.02, 8.661],
                triangles: 16,
                facing: Facing::Both,
                note: "The front shows the left nine tenths of the picture. The right tenth colours the sides. The labels and number boxes stay on top.",
                files: MARIO_FILES,
                idle: &["Bowser Castle practice"],
                ..SIGN
            },
            Surface {
                id: "mario-posts",
                name: "Scoreboard posts",
                place: "The posts that hold the scoreboard",
                texture: 138,
                key: "tex1_32x32_311a1530d9118dea_fe5d44b3ad82d523_8",
                group: "Scoreboard",
                look: "homerun",
                size: [2.313, 2.008],
                triangles: 50,
                files: MARIO_FILES,
                idle: &["Bowser Castle practice"],
                ..TILE
            },
            Surface {
                id: "mario-tower-boards",
                name: "Light tower boards",
                place: "The two boards on the light towers in left and right field",
                texture: 60,
                key: "tex1_256x64_416013715a0b35f8_14",
                group: "Walls",
                look: "right",
                size: [19.96, 5.192],
                scale: 4,
                triangles: 132,
                copies: "On two boards, on both faces",
                note: "The game rounds the ends of the board. It draws the left board with much harder contrast than the right one, and dark colours turn black there, so use a light background.",
                cues: &[
                    Cue {
                        what: "Left line",
                        area: [0.3655, 0.213, 0.3755, 0.252],
                        colour: [255, 255, 255],
                    },
                    Cue {
                        what: "Right line",
                        area: [0.683, 0.2635, 0.688, 0.2815],
                        colour: [255, 255, 255],
                    },
                ],
                files: &[
                    "Mario Stadium",
                    "Mario Stadium minigame",
                    "Mario Stadium practice",
                ],
                ..SIGN
            },
            Surface {
                id: "mario-clouds",
                name: "Clouds",
                place: "The sky all around",
                texture: 1,
                key: "tex1_512x256_3d0c2749e7afb1b2_14",
                group: "Backdrop",
                look: "home",
                draw: Draw::Clear,
                uses: &[(0, 4, 0x4a1)],
                size: [215.2, 114.2],
                scale: 2,
                triangles: 32,
                note: "Transparent parts show the blue sky behind. The picture goes around the park eight times.",
                files: &[
                    "Mario Stadium",
                    "Mario Stadium practice",
                    "Bowser Castle practice",
                ],
                ..TILE
            },
            Surface {
                id: "mario-sky-colour",
                name: "Sky colour",
                place: "The sky above and behind the clouds, by day",
                texture: 0,
                key: "tex1_8x8_1c4dd28ec8a6bec4_5ca06c1e3ccb51e4_8",
                group: "Backdrop",
                look: "sky",
                uses: &[(0, 4, 0x4a1)],
                fill: Fill::Sky,
                band: [0.38, 0.6],
                size: [804.0, 1522.0],
                scale: 128,
                triangles: 80,
                facing: Facing::Both,
                copies: "Over the whole sky",
                note: "The top of your picture is straight overhead and the bottom is below the horizon. The clouds cover the lower half, so match their top colour, or let the top of your cloud picture fade out. The left and right halves of the sky mirror each other. The night sky does not use it.",
                files: &[
                    "Mario Stadium",
                    "Mario Stadium minigame",
                    "Mario Stadium practice",
                    "Bowser Castle practice",
                    "Yoshi Park",
                    "Yoshi Park minigame",
                ],
                idle: &[
                    "Mario Stadium minigame",
                    "Yoshi Park",
                    "Yoshi Park minigame",
                ],
                ..SIGN
            },
            Surface {
                id: "mario-mountain",
                name: "Mountain",
                place: "Behind the stands at home plate",
                texture: 131,
                key: "tex1_256x128_5ed6f1ca434a001b_14",
                group: "Backdrop",
                look: "infield",
                draw: Draw::Clear,
                size: [247.9, 66.89],
                scale: 4,
                triangles: 10,
                note: "Transparent parts show the sky.",
                files: MARIO_FILES,
                idle: &["Bowser Castle practice"],
                ..SIGN
            },
            Surface {
                id: "mario-cliffs",
                name: "Rock cliffs",
                place: "Hills and cliffs beyond the foul lines",
                texture: 132,
                key: "tex1_256x128_e0317d52dde8ff78_14",
                group: "Backdrop",
                look: "right",
                uses: &[(0, 1, 0x421), (0, 1, 0x4a1)],
                size: [69.56, 41.99],
                scale: 4,
                triangles: 228,
                facing: Facing::Both,
                files: MARIO_FILES,
                idle: &["Bowser Castle practice"],
                ..TILE
            },
            Surface {
                id: "mario-trees",
                name: "Hillside trees",
                place: "The green tops of the hills",
                texture: 134,
                key: "tex1_64x64_1aa8e36f0ff06aad_14",
                group: "Backdrop",
                look: "right",
                uses: &[(1, 12, 0x4a1)],
                size: [12.36, 9.159],
                triangles: 86,
                facing: Facing::Both,
                note: "The game cuts ragged tree shapes out of your picture.",
                files: MARIO_FILES,
                idle: &["Bowser Castle practice"],
                ..TILE
            },
            Surface {
                id: "mario-beach",
                name: "Beach",
                place: "The sand beyond center field",
                texture: 115,
                key: "tex1_128x128_d9c8b188e62f5977_14",
                group: "Backdrop",
                size: [19.23, 13.01],
                triangles: 69,
                files: MARIO_FILES,
                idle: &["Bowser Castle practice"],
                ..TILE
            },
            Surface {
                id: "mario-shallows",
                name: "Shallow water",
                place: "The water by the beach",
                texture: 116,
                key: "tex1_128x128_9e2b32b7cb8e9ffb_14",
                group: "Backdrop",
                size: [57.87, 74.35],
                triangles: 15,
                files: MARIO_FILES,
                idle: &["Bowser Castle practice"],
                ..TILE
            },
            Surface {
                id: "mario-house-roof",
                name: "Beach house roof",
                place: "The house beyond right-center field",
                texture: 124,
                key: "tex1_64x64_bdacce1bb4b426d1_14",
                group: "Backdrop",
                look: "homerun",
                size: [5.475, 5.686],
                triangles: 8,
                files: MARIO_FILES,
                idle: &["Bowser Castle practice"],
                ..TILE
            },
            Surface {
                id: "mario-house-wall",
                name: "Beach house walls",
                place: "The house beyond right-center field",
                texture: 125,
                key: "tex1_64x64_d472adb84e32b0cc_14",
                group: "Backdrop",
                look: "homerun",
                size: [9.897, 3.72],
                triangles: 50,
                facing: Facing::Both,
                files: MARIO_FILES,
                idle: &["Bowser Castle practice"],
                ..TILE
            },
            Surface {
                id: "mario-night-sky",
                name: "Night sky",
                place: "The sky all around, only at night",
                texture: 1,
                key: "tex1_512x256_843f3b97f057ae5b_14",
                group: "Backdrop",
                look: "home",
                variant: 1,
                uses: &[(0, 4, 0x4a1)],
                size: [225.3, 120.8],
                scale: 2,
                triangles: 112,
                note: "Only the night version of the park uses it. The top line of your picture also fills the sky overhead, so keep the top one plain colour.",
                files: &["Mario Stadium minigame"],
                ..TILE
            },
        ],
        held: &[
            Held {
                name: "Crowd",
                texture: 2,
                reason: "The game redraws the fans while you play, so one picture cannot replace them.",
            },
            Held {
                name: "Big stadium sign",
                texture: 129,
                reason: "It is cut to the shape of its original letters, so other art would show only in pieces.",
            },
            Held {
                name: "Scoreboard labels and number boxes",
                texture: 136,
                reason: "All of them are cut from one sheet, and the score is drawn on top of it.",
            },
            Held {
                name: "Palm trees, sea and boat",
                texture: 70,
                reason: "They move, so they come from a separate file that this editor does not change.",
            },
            Held {
                name: "Lines and bases",
                texture: 16,
                reason: "The same pictures are used in three parks, and players need them to look the same.",
            },
        ],
    },
    Park {
        id: "bowser-castle",
        name: "Bowser Castle",
        stadium: 1,
        minigame: false,
        file: 0x6e31469d422d44e0,
        night: None,
        fog: None,
        edge: None,
        surfaces: &[
            Surface {
                id: "bowser-gate",
                name: "Gate behind home plate",
                place: "The big door behind the batter",
                texture: 53,
                key: "tex1_128x128_cfc65a6293a969e2_ef3fee18526cddb2_9",
                size: [10.3, 10.3],
                triangles: 12,
                note: "The doorway has a rounded top, so the upper corners are cut off.",
                files: &["Bowser Castle", "Bowser Castle minigame"],
                ..SIGN
            },
            Surface {
                id: "bowser-floor",
                name: "Stone floor",
                place: "Most of the playing field",
                texture: 6,
                key: "tex1_256x256_m_9968a0b5c1acd2c9_14",
                group: "Field",
                size: [7.885, 8.361],
                scale: 4,
                triangles: 218,
                files: &["Bowser Castle", "Bowser Castle minigame"],
                ..TILE
            },
            Surface {
                id: "bowser-paving",
                name: "Pale paving",
                place: "Base paths, mound and the big face in center field",
                texture: 10,
                key: "tex1_256x256_m_e2771e2d3e3f8423_14",
                group: "Field",
                size: [6.225, 6.117],
                scale: 4,
                triangles: 2637,
                note: "The face is cut into the floor, so its shape stays.",
                files: &["Bowser Castle", "Bowser Castle minigame"],
                ..TILE
            },
            Surface {
                id: "bowser-trim",
                name: "Stone trim",
                place: "Rounded stones around the base paths and the face",
                texture: 8,
                key: "tex1_128x128_fc286e4d6cd2a8db_14",
                group: "Field",
                look: "infield",
                size: [5.021, 5.089],
                triangles: 5821,
                files: &["Bowser Castle", "Bowser Castle minigame"],
                ..TILE
            },
            Surface {
                id: "bowser-wall",
                name: "Outfield wall",
                place: "The high brick wall and the round towers in it",
                texture: 13,
                key: "tex1_128x128_20c75fdd80d04a75_14",
                group: "Walls",
                look: "homerun",
                size: [6.329, 6.11],
                triangles: 512,
                facing: Facing::Both,
                files: &["Bowser Castle", "Bowser Castle minigame"],
                ..TILE
            },
            Surface {
                id: "bowser-wall-cap",
                name: "Wall cap and side walls",
                place: "The top rows of the outfield wall, and the low walls in foul ground",
                texture: 23,
                key: "tex1_128x64_ba58abcf0da5f6eb_14",
                group: "Walls",
                look: "homerun",
                size: [6.521, 3.403],
                triangles: 104,
                facing: Facing::Both,
                files: &["Bowser Castle", "Bowser Castle minigame"],
                ..TILE
            },
            Surface {
                id: "bowser-boulders",
                name: "Boulders",
                place: "The row of stones along the foot of the wall",
                texture: 64,
                key: "tex1_256x64_13650d60e1d91eba_14",
                group: "Walls",
                look: "homerun",
                draw: Draw::Clear,
                uses: &[(1, 7, 0x4a1)],
                size: [13.04, 2.505],
                scale: 4,
                triangles: 48,
                facing: Facing::Both,
                note: "Transparent parts show the wall behind.",
                files: &["Bowser Castle", "Bowser Castle minigame"],
                ..TILE
            },
            Surface {
                id: "bowser-rail",
                name: "Bronze rail",
                place: "Along the low outfield walls, and around the lava pits",
                texture: 60,
                key: "tex1_64x32_5b0b9b5b70124ac0_75e3577b7d052278_8",
                group: "Walls",
                look: "home",
                size: [2.363, 1.243],
                triangles: 330,
                facing: Facing::Both,
                files: &["Bowser Castle", "Bowser Castle minigame"],
                ..TILE
            },
            Surface {
                id: "bowser-side-gates",
                name: "Side gates",
                place: "The tall wooden gates at both foul poles",
                texture: 54,
                key: "tex1_128x64_62873d0960f2f6df_cefb7eaee41947ac_9",
                group: "Walls",
                look: "left",
                size: [13.78, 6.958],
                triangles: 16,
                facing: Facing::Both,
                files: &["Bowser Castle", "Bowser Castle minigame"],
                ..TILE
            },
            Surface {
                id: "bowser-back-wall",
                name: "Castle walls",
                place: "The walls behind home plate and behind the outfield",
                texture: 25,
                key: "tex1_128x128_d4493ab6da9313e1_14",
                group: "Walls",
                look: "infield",
                size: [10.45, 10.73],
                triangles: 168,
                facing: Facing::Both,
                files: &["Bowser Castle", "Bowser Castle minigame"],
                ..TILE
            },
            Surface {
                id: "bowser-towers",
                name: "Gate towers",
                place: "The towers beside the gate behind home plate",
                texture: 39,
                key: "tex1_128x128_90bd43d7a1db9661_14",
                group: "Walls",
                look: "backstop",
                size: [8.037, 7.157],
                triangles: 300,
                facing: Facing::Both,
                files: &["Bowser Castle", "Bowser Castle minigame"],
                ..TILE
            },
            Surface {
                id: "bowser-far-towers",
                name: "Outer towers",
                place: "The towers and walls beyond the outfield",
                texture: 29,
                key: "tex1_128x128_35b6be81244a82c1_14",
                group: "Backdrop",
                look: "home",
                size: [8.379, 6.289],
                triangles: 786,
                facing: Facing::Both,
                files: &["Bowser Castle", "Bowser Castle minigame"],
                ..TILE
            },
            Surface {
                id: "bowser-hills",
                name: "Hills",
                place: "The rocks around the castle",
                texture: 12,
                key: "tex1_256x256_0809003fe79a3ce3_14",
                group: "Backdrop",
                look: "infield",
                size: [41.24, 46.85],
                scale: 4,
                triangles: 738,
                facing: Facing::Both,
                files: &["Bowser Castle", "Bowser Castle minigame"],
                ..TILE
            },
            Surface {
                id: "bowser-clouds",
                name: "Storm clouds",
                place: "The sky all around",
                texture: 1,
                key: "tex1_512x256_aca1691bdc79ad14_14",
                group: "Backdrop",
                look: "home",
                draw: Draw::Clear,
                uses: &[(0, 4, 0x4a1)],
                size: [191.1, 118.8],
                scale: 2,
                triangles: 32,
                note: "Transparent parts show the dark sky behind.",
                files: &["Bowser Castle", "Bowser Castle minigame"],
                ..TILE
            },
            Surface {
                id: "bowser-sky-colour",
                name: "Sky colour",
                place: "The sky above and behind the storm clouds",
                texture: 0,
                key: "tex1_8x8_cbb2a42565b2370e_03f038ababc9f7fb_8",
                group: "Backdrop",
                look: "sky",
                uses: &[(0, 4, 0x4a1)],
                fill: Fill::Sky,
                band: [0.34, 0.6],
                size: [805.4, 1275.0],
                scale: 128,
                triangles: 80,
                facing: Facing::Both,
                copies: "Over the whole sky",
                note: "The top of your picture is straight overhead and the bottom is below the horizon. The storm clouds cover the lower half, so match their top colour, or let the top of your cloud picture fade out. The left and right halves of the sky mirror each other.",
                files: &["Bowser Castle", "Bowser Castle minigame"],
                ..SIGN
            },
        ],
        held: &[
            Held {
                name: "Lava, Thwomps, star pads and fireballs",
                texture: 9,
                reason: "They move or are part of play, so they come from a separate file that this editor does not change.",
            },
            Held {
                name: "Stone statue",
                texture: 34,
                reason: "The picture is wrapped around a model in small pieces.",
            },
            Held {
                name: "Turrets, battlements and spikes",
                texture: 31,
                reason: "Many small stones are cut from one sheet.",
            },
        ],
    },
    Park {
        id: "wario-palace",
        name: "Wario Palace",
        stadium: 2,
        minigame: false,
        file: 0xdc1e8bd6fa95a9ac,
        night: None,
        fog: None,
        edge: None,
        surfaces: &[
            Surface {
                id: "wario-mound",
                name: "Pitcher's mound",
                place: "The round mat under the pitcher",
                texture: 17,
                key: "tex1_256x256_e6be001bbbf636bf_14",
                size: [8.1, 8.1],
                triangles: 184,
                note: "The mat is a circle, so the corners are cut off.",
                files: &["Wario Palace"],
                group: "Field",
                ..SIGN
            },
            Surface {
                id: "wario-banners",
                name: "Hanging banners",
                place: "On the towers around the outfield",
                texture: 33,
                key: "tex1_128x256_f8cd630efbd01f09_14",
                size: [4.0, 8.66],
                triangles: 184,
                facing: Facing::Both,
                copies: "On four banners",
                note: "Text reads backwards on the far left banner, because the game mirrors that one. A symmetrical badge looks right on all four. The bottom is cut to a point, and the top edge also wraps around the pole.",
                files: &["Wario Palace"],
                themes: &["Golden Theme", "Purple Theme"],
                ..SIGN
            },
            Surface {
                id: "wario-sand",
                name: "Outfield sand",
                place: "Most of the playing field",
                texture: 10,
                key: "tex1_256x256_m_01107594c72dcb27_14",
                group: "Field",
                size: [6.453, 6.453],
                scale: 4,
                triangles: 214,
                note: "The game lays soft ripples and shadows over it.",
                files: &["Wario Palace"],
                themes: &["Golden Theme", "Purple Theme"],
                ..TILE
            },
            Surface {
                id: "wario-sand-in",
                name: "Infield sand",
                place: "The paler sand around the bases",
                texture: 11,
                key: "tex1_256x256_m_5023cd634c6e2a5a_14",
                group: "Field",
                look: "infield",
                size: [6.453, 6.453],
                scale: 4,
                triangles: 320,
                files: &["Wario Palace"],
                themes: &["Golden Theme", "Purple Theme"],
                ..TILE
            },
            Surface {
                id: "wario-wall",
                name: "Outfield wall",
                place: "The painted wall all around the field",
                texture: 58,
                key: "tex1_256x256_8491a264d4fbdbcc_14",
                group: "Walls",
                look: "homerun",
                size: [10.42, 5.714],
                scale: 4,
                triangles: 280,
                facing: Facing::Both,
                files: &["Wario Palace"],
                themes: &["Golden Theme", "Purple Theme"],
                ..TILE
            },
            Surface {
                id: "wario-panels",
                name: "Purple panels",
                place: "Around the giant W beyond center field",
                texture: 42,
                key: "tex1_32x32_fe218a4a0c7f03ce_b97be40b1c0f8487_8",
                group: "Walls",
                look: "homerun",
                size: [2.08, 1.929],
                triangles: 8,
                facing: Facing::Both,
                files: &["Wario Palace"],
                ..TILE
            },
            Surface {
                id: "wario-doors",
                name: "Wooden doors",
                place: "Inside the giant W beyond center field",
                texture: 7,
                key: "tex1_128x128_cfc78ab102296e44_14",
                group: "Walls",
                look: "homerun",
                size: [7.196, 8.439],
                triangles: 46,
                files: &["Wario Palace"],
                ..TILE
            },
            Surface {
                id: "wario-towers",
                name: "Tower stone",
                place: "The tall towers beyond the outfield, and the wall behind home plate",
                texture: 48,
                key: "tex1_128x128_c0e3d613e64db103_14",
                group: "Walls",
                look: "home",
                size: [4.277, 5.667],
                triangles: 818,
                facing: Facing::Both,
                files: &["Wario Palace"],
                ..TILE
            },
            Surface {
                id: "wario-gate",
                name: "Home gate",
                place: "The low gate behind home plate",
                texture: 5,
                key: "tex1_128x128_a90e25ba0397e041_14",
                group: "Walls",
                look: "backstop",
                size: [6.282, 4.676],
                triangles: 146,
                facing: Facing::Both,
                note: "The gate has two doors. Each shows the whole picture, one of them mirrored.",
                files: &["Wario Palace"],
                themes: &["Golden Theme", "Purple Theme"],
                ..TILE
            },
            Surface {
                id: "wario-sign",
                name: "Sign behind home plate",
                place: "The cloth sign over the arch",
                texture: 29,
                key: "tex1_256x64_c309162866e380ba_a0e8d8797fd0e5db_8",
                group: "Walls",
                look: "backstop",
                draw: Draw::Clear,
                size: [16.76, 6.285],
                scale: 4,
                triangles: 4,
                note: "Transparent parts show the cloth. The top fifth stays empty, because the game repeats it along the bottom edge.",
                keep_clear: &[[0.0, 0.0, 1.0, 0.2]],
                files: &["Wario Palace"],
                themes: &["Golden Theme", "Purple Theme"],
                ..SIGN
            },
            Surface {
                id: "wario-flags",
                name: "Pole flags",
                place: "Pairs of small flags beyond the outfield",
                texture: 34,
                key: "tex1_64x128_8a71899e27cc200b_6fe6b99069a5832c_8",
                look: "left",
                size: [2.542, 5.467],
                triangles: 552,
                facing: Facing::Both,
                copies: "On sixteen small flags",
                note: "Each flag shows the whole picture.",
                files: &["Wario Palace"],
                themes: &["Golden Theme", "Purple Theme"],
                ..TILE
            },
            Surface {
                id: "wario-dome",
                name: "Dome",
                place: "The big dome behind home plate",
                texture: 45,
                key: "tex1_64x64_bcbadb021311f076_121c0d559ee31283_8",
                group: "Backdrop",
                look: "backstop",
                size: [7.909, 5.011],
                triangles: 40,
                files: &["Wario Palace"],
                ..TILE
            },
            Surface {
                id: "wario-domes",
                name: "Tower domes",
                place: "The small striped domes on the towers",
                texture: 38,
                key: "tex1_64x64_34fdeb59cf35faae_14",
                group: "Backdrop",
                look: "home",
                size: [5.033, 8.235],
                triangles: 180,
                facing: Facing::Both,
                files: &["Wario Palace"],
                ..TILE
            },
            Surface {
                id: "wario-plaster",
                name: "City walls",
                place: "The plaster walls around the park",
                texture: 61,
                key: "tex1_256x128_bb36153124b5a141_bcc1a995c263448c_8",
                group: "Backdrop",
                look: "infield",
                size: [18.17, 14.13],
                scale: 4,
                triangles: 651,
                facing: Facing::Both,
                files: &["Wario Palace"],
                ..TILE
            },
            Surface {
                id: "wario-bricks",
                name: "City bricks",
                place: "Brick walls around the park",
                texture: 40,
                key: "tex1_128x128_9712027a0eb23134_14",
                group: "Backdrop",
                look: "backstop",
                size: [7.708, 7.055],
                triangles: 630,
                facing: Facing::Both,
                files: &["Wario Palace"],
                ..TILE
            },
            Surface {
                id: "wario-cobbles",
                name: "Cobbles",
                place: "The ground outside the walls",
                texture: 37,
                key: "tex1_128x128_m_3458a9cecc29cf78_14",
                group: "Backdrop",
                size: [9.525, 9.524],
                triangles: 296,
                files: &["Wario Palace"],
                ..TILE
            },
            Surface {
                id: "wario-sky",
                name: "Sky",
                place: "The sky all around",
                texture: 36,
                key: "tex1_512x256_1079862b6a69f2c8_14",
                group: "Backdrop",
                look: "home",
                uses: &[(0, 4, 0x4a1)],
                size: [284.2, 145.4],
                scale: 2,
                triangles: 80,
                facing: Facing::Mirrored,
                note: "The picture goes around the park five times. The top line of your picture also fills the sky overhead, so keep the top one plain colour.",
                files: &["Wario Palace"],
                ..TILE
            },
        ],
        held: &[
            Held {
                name: "Golden head and statue",
                texture: 1,
                reason: "The picture is wrapped around a model, and the gold shine is separate.",
            },
            Held {
                name: "Green base mats",
                texture: 16,
                reason: "One quarter of the circle is turned four ways, so words and badges cannot work.",
            },
            Held {
                name: "Dugout curtains",
                texture: 32,
                reason: "The cloth and its badge are cut from one sheet.",
            },
            Held {
                name: "Chain Chomp, palms and star pads",
                texture: 9,
                reason: "They move or are part of play, so they come from a separate file that this editor does not change.",
            },
        ],
    },
    Park {
        id: "yoshi-park",
        name: "Yoshi Park",
        stadium: 3,
        minigame: false,
        file: 0x3f89a8e313715ab4,
        night: None,
        fog: None,
        edge: None,
        surfaces: &[
            Surface {
                id: "yoshi-turf",
                name: "Outfield grass mark",
                place: "Mown into the grass beyond second base",
                texture: 15,
                key: "tex1_256x256_b35406c706b32cc5_0",
                draw: Draw::Stencil,
                size: [38.4, 38.5],
                triangles: 32,
                note: "The game mows this shape into the grass, so only the shape matters and colours are ignored. The four corners stay empty because the game reuses them elsewhere in orange.",
                keep_clear: &[
                    [0.0, 0.0, 0.25, 0.2],
                    [0.83, 0.0, 1.0, 0.2],
                    [0.87, 0.82, 1.0, 1.0],
                    [0.0, 0.87, 0.11, 1.0],
                ],
                blank: &[Blank {
                    texture: 16,
                    key: "tex1_128x256_18f6ca280584037e_7d98b018db67334a_8",
                    triangles: 2,
                }],
                files: &["Yoshi Park", "Yoshi Park minigame"],
                themes: &["Candy Land Theme", "Red Theme"],
                uses: &[(0, 10, 0x4a1)],
                group: "Field",
                ..SIGN
            },
            Surface {
                id: "yoshi-grass",
                name: "Grass",
                place: "All the grass, on the field and around it",
                texture: 3,
                key: "tex1_256x256_m_a07ee33ae343ec57_14",
                group: "Field",
                uses: &[(0, 1, 0x4a1), (2, 7, 0x4a1)],
                twins: &[Twin {
                    texture: 5,
                    key: "tex1_256x256_m_2503b89b77321967_14",
                    triangles: 947,
                    size: [5.249, 5.249],
                }],
                size: [5.246, 5.246],
                scale: 4,
                triangles: 848,
                note: "The original mixes a smooth and a rough grass. Your picture replaces both.",
                files: &["Yoshi Park", "Yoshi Park minigame"],
                themes: &["Candy Land Theme", "Red Theme"],
                ..TILE
            },
            Surface {
                id: "yoshi-dirt",
                name: "Dirt",
                place: "The round patches at the bases and the mound",
                texture: 2,
                key: "tex1_256x256_m_cb448fa7e63546fe_14",
                group: "Field",
                look: "infield",
                uses: &[(0, 1, 0x4a1), (2, 7, 0x4a1)],
                size: [12.09, 11.66],
                scale: 4,
                triangles: 352,
                files: &["Yoshi Park", "Yoshi Park minigame"],
                themes: &["Candy Land Theme", "Red Theme"],
                ..TILE
            },
            Surface {
                id: "yoshi-dark-grass",
                name: "Dark grass",
                place: "The grass mark in the outfield, the rings around the bases, and patches outside",
                texture: 6,
                key: "tex1_128x128_m_700767acd94f8162_14",
                group: "Field",
                uses: &[(1, 12, 0x4a1), (2, 7, 0x4a1)],
                size: [2.562, 2.563],
                triangles: 1542,
                note: "The game cuts the mark and the rings out of this picture. The petals around the mound, and the foul lines where they cross a ring, are light added to it, so keep it darker than the grass or they disappear.",
                files: &["Yoshi Park", "Yoshi Park minigame"],
                themes: &["Candy Land Theme", "Red Theme"],
                ..TILE
            },
            Surface {
                id: "yoshi-fence",
                name: "Outfield fence",
                place: "The board fence around the outfield",
                texture: 21,
                key: "tex1_128x128_049426a0625fffe7_14",
                group: "Walls",
                look: "homerun",
                size: [8.643, 7.205],
                triangles: 344,
                note: "Each section of the fence starts at another height of your picture, so a snow cap or a level stripe would jump. Use upright patterns.",
                files: &["Yoshi Park", "Yoshi Park minigame"],
                themes: &["Candy Land Theme", "Red Theme"],
                ..TILE
            },
            Surface {
                id: "yoshi-side-fence",
                name: "Infield fence",
                place: "The rail fence in foul ground",
                texture: 20,
                key: "tex1_128x128_0ca75f7ca52afd17_14",
                group: "Walls",
                look: "backstop",
                size: [5.638, 5.612],
                triangles: 440,
                facing: Facing::Both,
                files: &["Yoshi Park", "Yoshi Park minigame"],
                themes: &["Candy Land Theme", "Red Theme"],
                ..TILE
            },
            Surface {
                id: "yoshi-house",
                name: "House behind home plate",
                place: "The long green house, and some of the trees",
                texture: 35,
                key: "tex1_64x64_7e92b04b675e5512_14",
                group: "Backdrop",
                look: "backstop",
                size: [4.599, 4.141],
                triangles: 452,
                facing: Facing::Both,
                note: "The dark green trees use the same picture.",
                files: &["Yoshi Park", "Yoshi Park minigame"],
                ..TILE
            },
            Surface {
                id: "yoshi-windmill",
                name: "Windmill walls",
                place: "The white windmill in left field and the houses",
                texture: 26,
                key: "tex1_128x128_9c263a97aa313dfc_14",
                group: "Backdrop",
                look: "left",
                size: [6.322, 9.57],
                triangles: 207,
                files: &["Yoshi Park", "Yoshi Park minigame"],
                ..TILE
            },
            Surface {
                id: "yoshi-roofs",
                name: "Red roofs",
                place: "The windmill and house roofs",
                texture: 27,
                key: "tex1_128x128_3a38c9d2bd441843_14",
                group: "Backdrop",
                look: "left",
                size: [7.675, 6.071],
                triangles: 64,
                facing: Facing::Both,
                files: &["Yoshi Park", "Yoshi Park minigame"],
                ..TILE
            },
            Surface {
                id: "yoshi-sea",
                name: "Sea",
                place: "The water around the island",
                texture: 81,
                key: "tex1_256x128_4e8ec866e7bd7444_14",
                group: "Backdrop",
                size: [228.5, 176.9],
                scale: 4,
                triangles: 96,
                files: &["Yoshi Park", "Yoshi Park minigame"],
                themes: &["Candy Land Theme", "Red Theme"],
                ..TILE
            },
            Surface {
                id: "yoshi-sky",
                name: "Sky",
                place: "The sky all around",
                texture: 1,
                key: "tex1_512x256_c3dc01d55d1fe3e9_14",
                group: "Backdrop",
                look: "home",
                uses: &[(0, 4, 0x4a1)],
                size: [249.8, 127.2],
                scale: 2,
                triangles: 112,
                facing: Facing::Both,
                note: "The picture goes around the park eight times. The top line of your picture also fills the sky overhead, so keep the top one plain colour.",
                files: &["Yoshi Park", "Yoshi Park minigame"],
                themes: &["Candy Land Theme", "Red Theme"],
                ..TILE
            },
        ],
        held: &[
            Held {
                name: "Cardboard trees",
                texture: 38,
                reason: "Each colour of card is shared by many trees and houses around the park.",
            },
            Held {
                name: "Fruit tree",
                texture: 74,
                reason: "Each fruit has its own small picture, cut to its shape.",
            },
            Held {
                name: "Piranha Plants and windmill sails",
                texture: 91,
                reason: "They move or are part of play, so they come from a separate file that this editor does not change.",
            },
            Held {
                name: "Flowers and leaves",
                texture: 87,
                reason: "They are scattered over the field, and a louder picture could hide the ball.",
            },
        ],
    },
    Park {
        id: "peach-garden",
        name: "Peach Garden",
        stadium: 4,
        minigame: false,
        file: 0x45662dc69991eb92,
        night: None,
        fog: Some(Fog {
            colour: [0x96, 0xaa, 0xdc],
            range: [80.0, 300.0],
            late: false,
        }),
        edge: None,
        surfaces: &[
            Surface {
                id: "peach-emblem",
                name: "Castle emblem",
                place: "High on the castle beyond center field",
                texture: 93,
                key: "tex1_128x128_3c5478384b7f23a5_c1366d6a82cc9ad7_9",
                draw: Draw::Clear,
                size: [7.6, 8.89],
                triangles: 4,
                copies: "Once, plus its reflection in the pond",
                note: "Transparent parts show the castle wall.",
                files: PEACH_FILES,
                ..SIGN
            },
            Surface {
                id: "peach-portrait",
                name: "Portrait behind home plate",
                place: "Between the columns behind the batter",
                texture: 94,
                key: "tex1_128x128_462a69d3ce3d4aa9_14",
                size: [5.6, 8.01],
                triangles: 4,
                files: PEACH_FILES,
                ..SIGN
            },
            Surface {
                id: "peach-grass",
                name: "Grass",
                place: "All the grass",
                texture: 11,
                key: "tex1_256x256_m_fd83d5f3a7083d95_14",
                group: "Field",
                size: [5.982, 5.5],
                scale: 4,
                triangles: 162,
                files: PEACH_FILES,
                ..TILE
            },
            Surface {
                id: "peach-clay",
                name: "Clay paths",
                place: "Base paths, mound and garden paths",
                texture: 12,
                key: "tex1_256x256_m_62e8b1a4a6ce0f3c_14",
                group: "Field",
                look: "infield",
                size: [3.749, 3.606],
                scale: 4,
                triangles: 136,
                facing: Facing::Both,
                files: PEACH_FILES,
                ..TILE
            },
            Surface {
                id: "peach-edging",
                name: "Path edging",
                place: "The stone borders of the paths",
                texture: 23,
                key: "tex1_256x64_m_cdccff542a92070c_14",
                group: "Field",
                look: "infield",
                twins: &[
                    Twin {
                        texture: 24,
                        key: "tex1_256x64_m_9febef34e1fd67d8_14",
                        triangles: 52,
                        size: [6.175, 1.608],
                    },
                    Twin {
                        texture: 25,
                        key: "tex1_256x64_m_d76c79bcf0d6aa84_14",
                        triangles: 70,
                        size: [6.176, 1.608],
                    },
                    Twin {
                        texture: 26,
                        key: "tex1_256x64_m_75a869e746e9953c_14",
                        triangles: 113,
                        size: [6.178, 1.599],
                    },
                ],
                size: [6.178, 1.599],
                scale: 4,
                triangles: 159,
                files: PEACH_FILES,
                ..TILE
            },
            Surface {
                id: "peach-hedges",
                name: "Hedges",
                place: "The low hedges in the outfield",
                texture: 21,
                key: "tex1_128x64_5943f4697c1fd0a3_14",
                group: "Walls",
                size: [3.624, 2.78],
                triangles: 272,
                facing: Facing::Both,
                files: PEACH_FILES,
                ..TILE
            },
            Surface {
                id: "peach-wall",
                name: "Garden wall",
                place: "The brick wall around the field",
                texture: 43,
                key: "tex1_128x128_c1599feca5611dcb_14",
                group: "Walls",
                look: "left",
                size: [6.845, 8.0],
                triangles: 338,
                facing: Facing::Both,
                files: PEACH_FILES,
                ..TILE
            },
            Surface {
                id: "peach-pennants",
                name: "Foul pole pennants",
                place: "The two cloths under the foul poles",
                texture: 86,
                key: "tex1_128x64_abd06199dec2b372_14",
                look: "left",
                size: [5.455, 2.889],
                triangles: 8,
                facing: Facing::Both,
                copies: "Once in each corner",
                files: PEACH_FILES,
                ..SIGN
            },
            Surface {
                id: "peach-castle",
                name: "Castle stone",
                place: "The front of the castle",
                texture: 30,
                key: "tex1_128x128_3ef6f5c10acabf8a_14",
                group: "Backdrop",
                look: "homerun",
                size: [7.349, 6.01],
                triangles: 208,
                facing: Facing::Both,
                files: PEACH_FILES,
                ..TILE
            },
            Surface {
                id: "peach-castle-pillars",
                name: "Castle pillars",
                place: "The tall pillars on the castle front",
                texture: 34,
                key: "tex1_128x128_5092558fa23f2c54_14",
                group: "Backdrop",
                look: "homerun",
                size: [4.689, 5.991],
                triangles: 124,
                facing: Facing::Both,
                files: PEACH_FILES,
                ..TILE
            },
            Surface {
                id: "peach-castle-roof",
                name: "Castle roof",
                place: "The red roofs of the castle",
                texture: 29,
                key: "tex1_128x128_6ca3a7583290fb0d_14",
                group: "Backdrop",
                uses: &[(0, 1, 0x421), (0, 1, 0x4a1)],
                size: [6.698, 5.409],
                triangles: 284,
                facing: Facing::Both,
                files: PEACH_FILES,
                ..TILE
            },
            Surface {
                id: "peach-door",
                name: "Castle door",
                place: "The big door beyond center field",
                texture: 36,
                key: "tex1_128x128_ef9ecfa095743faa_14",
                group: "Backdrop",
                look: "homerun",
                size: [10.02, 10.99],
                triangles: 12,
                facing: Facing::Both,
                copies: "Once, plus its reflection in the pond",
                note: "The top corners are cut off.",
                files: PEACH_FILES,
                ..SIGN
            },
            Surface {
                id: "peach-back-walls",
                name: "Garden outer walls",
                place: "The rough stone walls beyond the outfield corners",
                texture: 39,
                key: "tex1_128x128_b73a60f5ff9fb1b9_14",
                group: "Backdrop",
                look: "left",
                size: [7.393, 6.813],
                triangles: 178,
                facing: Facing::Both,
                files: PEACH_FILES,
                ..TILE
            },
            Surface {
                id: "peach-court-walls",
                name: "Court walls",
                place: "The pale walls behind home plate",
                texture: 62,
                key: "tex1_128x128_317ee722886bef14_14",
                group: "Stands",
                look: "backstop",
                size: [4.759, 5.678],
                triangles: 18,
                facing: Facing::Both,
                files: PEACH_FILES,
                ..TILE
            },
            Surface {
                id: "peach-carpet",
                name: "Stand floor",
                place: "The red floor under the crowd",
                texture: 58,
                key: "tex1_128x64_f381b758f0a36f40_14",
                group: "Stands",
                look: "infield",
                size: [7.225, 2.325],
                triangles: 100,
                facing: Facing::Both,
                files: PEACH_FILES,
                ..TILE
            },
            Surface {
                id: "peach-steps",
                name: "Stand steps",
                place: "The red steps between the seats",
                texture: 57,
                key: "tex1_64x64_0475ee508cfae655_14",
                group: "Stands",
                look: "infield",
                size: [2.199, 2.505],
                triangles: 48,
                facing: Facing::Both,
                files: PEACH_FILES,
                ..TILE
            },
            Surface {
                id: "peach-hills",
                name: "Hills",
                place: "The hills around the garden",
                texture: 92,
                key: "tex1_512x128_782b4e5a6aa9401f_14",
                group: "Backdrop",
                look: "left",
                draw: Draw::Clear,
                size: [171.7, 59.85],
                scale: 2,
                triangles: 32,
                facing: Facing::Mirrored,
                note: "Transparent parts show the sky.",
                files: PEACH_FILES,
                ..TILE
            },
            Surface {
                id: "peach-sky",
                name: "Sky",
                place: "The sky all around",
                texture: 1,
                key: "tex1_512x256_515441f9bf018915_14",
                group: "Backdrop",
                look: "home",
                uses: &[(0, 4, 0x4a1)],
                size: [233.4, 119.6],
                scale: 2,
                triangles: 112,
                facing: Facing::Both,
                note: "The picture goes around the park eight times. The top line of your picture also fills the sky overhead, so keep the top one plain colour.",
                files: PEACH_FILES,
                ..TILE
            },
        ],
        held: &[
            Held {
                name: "Crowd",
                texture: 2,
                reason: "The game redraws the fans while you play, so one picture cannot replace them.",
            },
            Held {
                name: "Bricks, note blocks and fountain",
                texture: 42,
                reason: "They move or are part of play, so they come from a separate file that this editor does not change.",
            },
            Held {
                name: "Columns and carved stone",
                texture: 71,
                reason: "Tall narrow pieces that are wrapped around the columns.",
            },
            Held {
                name: "Pond reflection",
                texture: 95,
                reason: "The game draws it from the castle itself, so it follows your castle pictures.",
            },
        ],
    },
    Park {
        id: "dk-jungle",
        name: "DK Jungle",
        stadium: 5,
        minigame: false,
        file: 0x3965137d9525aada,
        night: None,
        fog: Some(Fog {
            colour: [0xaa, 0xbe, 0xd2],
            range: [0.0, 380.0],
            late: true,
        }),
        edge: None,
        surfaces: &[
            Surface {
                id: "dk-sign",
                name: "Outfield sign",
                place: "The wide board beyond center field",
                texture: 25,
                key: "tex1_256x64_ea10de9e7e9b61d9_9c00d3347a943fda_8",
                size: [27.3, 7.03],
                triangles: 12,
                files: &["DK Jungle"],
                themes: &["Golden Theme", "Red Theme"],
                ..SIGN
            },
            Surface {
                id: "dk-grass",
                name: "Grass",
                place: "The grass on the field and the banks",
                texture: 12,
                key: "tex1_256x256_m_d3639c7718ce89d3_14",
                group: "Field",
                uses: &[(0, 1, 0x4a1), (1, 12, 0x4a1)],
                size: [4.576, 4.682],
                scale: 4,
                triangles: 666,
                note: "The game cuts ragged patches out of your picture, so its edges into the dirt come by themselves.",
                files: &["DK Jungle"],
                themes: &["Golden Theme", "Red Theme"],
                ..TILE
            },
            Surface {
                id: "dk-dirt",
                name: "Dirt",
                place: "The bare ground on the field and the banks",
                texture: 8,
                key: "tex1_256x256_e21393bfa72c106d_14",
                group: "Field",
                look: "infield",
                size: [12.09, 12.24],
                scale: 4,
                triangles: 418,
                files: &["DK Jungle"],
                themes: &["Golden Theme", "Red Theme"],
                ..TILE
            },
            Surface {
                id: "dk-river",
                name: "River bed",
                place: "The stream across the outfield",
                texture: 10,
                key: "tex1_128x128_a8a0329c8f25f328_14",
                group: "Field",
                size: [12.08, 10.08],
                triangles: 48,
                note: "Moving water is drawn over it.",
                files: &["DK Jungle"],
                ..TILE
            },
            Surface {
                id: "dk-wood-bases",
                name: "Wooden mound and bases",
                place: "The round wooden floors at the mound and the bases",
                texture: 51,
                key: "tex1_256x256_cd6616220742b1f1_14",
                group: "Field",
                look: "infield",
                size: [4.079, 4.081],
                scale: 4,
                triangles: 252,
                files: &["DK Jungle"],
                ..TILE
            },
            Surface {
                id: "dk-wall",
                name: "Earth walls",
                place: "The outfield wall and the banks behind home plate",
                texture: 14,
                key: "tex1_256x128_35f7f4ddf354675c_14",
                group: "Walls",
                look: "homerun",
                size: [15.34, 6.39],
                scale: 4,
                triangles: 172,
                facing: Facing::Both,
                files: &["DK Jungle"],
                ..TILE
            },
            Surface {
                id: "dk-planks",
                name: "Planks",
                place: "Board fences, benches and the hut",
                texture: 49,
                key: "tex1_128x64_a4ff5a624d0ca3ce_14",
                group: "Walls",
                look: "right",
                size: [5.065, 3.37],
                triangles: 842,
                facing: Facing::Both,
                files: &["DK Jungle"],
                ..TILE
            },
            Surface {
                id: "dk-cannon-sign",
                name: "Cannon sign",
                place: "Carved into the board fence in right-center field",
                texture: 15,
                key: "tex1_256x128_0291def8df156bca_09f9c79035aa6e8c_8",
                group: "Walls",
                look: "home",
                draw: Draw::Clear,
                size: [13.08, 7.694],
                scale: 4,
                triangles: 2,
                note: "Transparent parts show the planks.",
                files: &["DK Jungle"],
                themes: &["Golden Theme", "Red Theme"],
                ..SIGN
            },
            Surface {
                id: "dk-tent",
                name: "Tent",
                place: "The striped tent in right field",
                texture: 46,
                key: "tex1_128x128_1186431ab2f7940f_14",
                group: "Backdrop",
                look: "right",
                size: [7.165, 18.38],
                triangles: 262,
                facing: Facing::Both,
                files: &["DK Jungle"],
                ..TILE
            },
            Surface {
                id: "dk-temple",
                name: "Temple stone",
                place: "The ruins in left field",
                texture: 39,
                key: "tex1_128x128_a9e8f5a3d1f2a0f0_14",
                group: "Backdrop",
                look: "left",
                size: [7.994, 9.922],
                triangles: 339,
                files: &["DK Jungle"],
                ..TILE
            },
            Surface {
                id: "dk-rocks",
                name: "Rocks",
                place: "The volcano and the grey cliffs",
                texture: 43,
                key: "tex1_256x256_aa8c6012e9284240_14",
                group: "Backdrop",
                look: "home",
                size: [19.24, 27.68],
                scale: 4,
                triangles: 398,
                facing: Facing::Both,
                files: &["DK Jungle"],
                ..TILE
            },
            Surface {
                id: "dk-jungle-trees",
                name: "Jungle",
                place: "The dark trees all around",
                texture: 5,
                key: "tex1_512x256_1b6c9a3f059e2467_14",
                group: "Backdrop",
                look: "infield",
                draw: Draw::Clear,
                size: [76.76, 36.68],
                scale: 2,
                triangles: 48,
                note: "Transparent parts show the misty hills and the sky.",
                files: &["DK Jungle"],
                themes: &["Golden Theme", "Red Theme"],
                ..TILE
            },
            Surface {
                id: "dk-clouds",
                name: "Clouds",
                place: "The sky all around",
                texture: 37,
                key: "tex1_512x256_e05fefe844dccd56_14",
                group: "Backdrop",
                look: "home",
                size: [152.7, 142.9],
                scale: 2,
                triangles: 96,
                facing: Facing::Mirrored,
                files: &["DK Jungle"],
                themes: &["Golden Theme", "Red Theme"],
                ..TILE
            },
            Surface {
                id: "dk-sky-colour",
                name: "Sky colour",
                place: "The sky above and behind the clouds",
                texture: 36,
                key: "tex1_32x32_3710497346399ff8_14",
                group: "Backdrop",
                look: "sky",
                fill: Fill::Sky,
                band: [0.01, 0.99],
                size: [315.5, 244.4],
                scale: 32,
                triangles: 80,
                facing: Facing::Mirrored,
                copies: "Five times around the park",
                note: "The top of your picture is straight overhead and the bottom is the horizon. The clouds fade into it by themselves.",
                files: &["DK Jungle"],
                ..SIGN
            },
        ],
        held: &[
            Held {
                name: "Dugout badges",
                texture: 19,
                reason: "A moving object in the park uses the same picture.",
            },
            Held {
                name: "Barrel cannons, Klaptraps and waterfalls",
                texture: 45,
                reason: "They move or are part of play, so they come from a separate file that this editor does not change.",
            },
            Held {
                name: "Leaves and ferns",
                texture: 26,
                reason: "Hundreds of small plants share each picture, and it is cut to the shape of one leaf.",
            },
            Held {
                name: "Home plate rings",
                texture: 3,
                reason: "One quarter of the circle is turned four ways.",
            },
        ],
    },
    Park {
        id: "toy-field",
        name: "Toy Field",
        stadium: 6,
        minigame: true,
        file: 0x66e3dd9b9ab8c631,
        night: None,
        fog: None,
        edge: None,
        surfaces: &[
            Surface {
                id: "toy-plastic",
                name: "Blue plastic",
                place: "The floor and most of the walls",
                texture: 9,
                key: "tex1_128x128_m_80c85fa416fbd4d4_14",
                group: "Field",
                size: [6.137, 3.758],
                triangles: 12583,
                facing: Facing::Both,
                note: "The moving pads use the same picture.",
                files: &["Toy Field"],
                ..TILE
            },
            Surface {
                id: "toy-panels",
                name: "Blue panels",
                place: "The sloped panels and the sign board behind the infield",
                texture: 14,
                key: "tex1_32x16_616b5056a205f124_14",
                group: "Walls",
                look: "infield",
                size: [29.5, 11.86],
                triangles: 582,
                facing: Facing::Both,
                files: &["Toy Field"],
                ..TILE
            },
            Surface {
                id: "toy-yellow",
                name: "Yellow panels",
                place: "The sloped panels above the outfield wall",
                texture: 16,
                key: "tex1_32x16_b580d0c8aeef2a35_14",
                group: "Walls",
                look: "homerun",
                size: [24.27, 13.01],
                triangles: 364,
                files: &["Toy Field"],
                ..TILE
            },
            Surface {
                id: "toy-posts",
                name: "Yellow posts",
                place: "The posts of the outfield wall",
                texture: 8,
                key: "tex1_32x64_423ab44e3175749f_14",
                group: "Walls",
                look: "homerun",
                size: [0.7441, 11.81],
                triangles: 352,
                facing: Facing::Both,
                files: &["Toy Field"],
                ..TILE
            },
            Surface {
                id: "toy-tubes",
                name: "Grey tubes",
                place: "The posts and rails behind the infield",
                texture: 7,
                key: "tex1_32x64_3aa400ba010a2f39_14",
                group: "Walls",
                look: "infield",
                size: [1.553, 11.86],
                triangles: 1204,
                facing: Facing::Both,
                files: &["Toy Field"],
                ..TILE
            },
            Surface {
                id: "toy-metal",
                name: "Grey metal",
                place: "Frames and trim around the field",
                texture: 10,
                key: "tex1_32x32_ec1286dbbfbc97c7_14",
                group: "Walls",
                look: "infield",
                size: [8.008, 0.7841],
                triangles: 4964,
                facing: Facing::Both,
                files: &["Toy Field"],
                ..TILE
            },
            Surface {
                id: "toy-lamps",
                name: "Lamp housings",
                place: "The machines beyond the wall",
                texture: 2,
                key: "tex1_64x64_3f1dc99551e15735_14",
                group: "Backdrop",
                look: "home",
                size: [14.4, 6.705],
                triangles: 420,
                facing: Facing::Both,
                note: "Some moving parts use the same picture.",
                files: &["Toy Field"],
                ..TILE
            },
            Surface {
                id: "toy-sky",
                name: "Night sky",
                place: "The sky all around",
                texture: 0,
                key: "tex1_512x256_0c3a65af2108ca78_14",
                group: "Backdrop",
                look: "home",
                uses: &[(0, 4, 0x4a1)],
                size: [332.8, 132.4],
                scale: 2,
                triangles: 80,
                facing: Facing::Both,
                note: "The top line of your picture also fills the sky overhead, so keep the top one plain colour.",
                files: &["Toy Field"],
                ..TILE
            },
        ],
        held: &[
            Held {
                name: "Hit, coin and bonus pads",
                texture: 12,
                reason: "They are part of play and move, so they come from a separate file that this editor does not change. The preview shows holes in their place, and it cannot show the shine on the plastic.",
            },
            Held {
                name: "Floodlights",
                texture: 22,
                reason: "Each lamp adds its light from one small picture, repeated hundreds of times.",
            },
            Held {
                name: "Screws and home plate",
                texture: 17,
                reason: "Very small, and players need home plate to look the same.",
            },
        ],
    },
];

/// Find a park by project ID.
pub fn park(id: &str) -> Option<&'static Park> {
    PARKS.iter().find(|p| p.id == id)
}

impl Park {
    /// Find an exportable surface.
    pub fn surface(&self, id: &str) -> Option<&'static Surface> {
        self.surfaces.iter().find(|s| s.id == id)
    }
}

impl Surface {
    /// Every texture name this surface replaces.
    pub fn keys(&self) -> impl Iterator<Item = &'static str> {
        [self.key]
            .into_iter()
            .chain(self.twins.iter().map(|t| t.key))
            .chain(self.blank.iter().map(|b| b.key))
    }
}
