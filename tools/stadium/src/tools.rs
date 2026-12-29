//! What each tool does. `AGENTS.md` lists them, and a test keeps that list the same as this one.
use crate::{
    agent::{Desk, Effect, Kept, Opened, Reply, Say, Tool, err, park_ids, read_file},
    catalog::{Draw, Facing, Fill, Park, Surface, park},
    copy,
    design::{Design, Ink, Layout, MAX_PICTURE, Project, clean, picture},
    draw::{self, Pixels, Scenery},
    export,
    game::{about_original, layout_of},
    live, paths, wallcheck,
    walls::{self, Changes, Wall},
};
use base64::{Engine, engine::general_purpose::STANDARD};
use mssb_clone_core::{Error, Result, custom_textures::rgba_png};
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    io::{BufRead, BufReader},
    path::Path,
    process::{Command, Stdio},
};

const FEET: f64 = 3.280_84;
/// The finished sample parks. A `static`, so the 24 MB are in the program only once.
pub static SAMPLES: [(&str, &str); 2] = [
    (
        "Moonlight Park",
        include_str!("../samples/Moonlight Park.park.json"),
    ),
    (
        "Ivy Lane Grounds",
        include_str!("../samples/Ivy Lane Grounds.park.json"),
    ),
];

/// Surfaces whose left and right edges never lie side by side in the park. A test proves both lists on the disc.
const FREE_SIDES: &[&str] = &[
    "mario-steps",
    "mario-dugout",
    "mario-posts",
    "mario-sky-colour",
    "bowser-side-gates",
    "bowser-sky-colour",
    "wario-doors",
    "wario-gate",
    "yoshi-side-fence",
    "peach-steps",
    "toy-yellow",
    "toy-metal",
    "toy-lamps",
    "toy-panels",
];
/// Surfaces that show one copy from top to bottom, so their top and bottom edges never touch.
const ONE_HIGH: &[&str] = &[
    "mario-wall",
    "mario-wall-top",
    "mario-side-wall",
    "mario-side-top",
    "mario-dugout",
    "mario-posts",
    "mario-clouds",
    "mario-sky-colour",
    "mario-shallows",
    "mario-house-roof",
    "mario-house-wall",
    "mario-night-sky",
    "bowser-wall-cap",
    "bowser-boulders",
    "bowser-clouds",
    "bowser-sky-colour",
    "wario-wall",
    "wario-doors",
    "wario-gate",
    "wario-flags",
    "wario-domes",
    "wario-sky",
    "yoshi-side-fence",
    "yoshi-sea",
    "yoshi-sky",
    "peach-edging",
    "peach-hedges",
    "peach-wall",
    "peach-carpet",
    "peach-hills",
    "peach-sky",
    "dk-wall",
    "dk-tent",
    "dk-jungle-trees",
    "dk-clouds",
    "dk-sky-colour",
    "toy-panels",
    "toy-yellow",
    "toy-posts",
    "toy-metal",
    "toy-sky",
];

/// Whether the left and right edges, and the top and bottom edges, of a surface's picture meet in the park.
fn meets(s: &Surface) -> [bool; 2] {
    let covers = s.fill != Fill::Place;
    [
        covers && !FREE_SIDES.contains(&s.id),
        covers && !ONE_HIGH.contains(&s.id),
    ]
}

pub(crate) const ALL: &[Tool] = &[
    Tool {
        name: "list_parks",
        title: "List the parks",
        about: "Every park with what can change in it, and the finished sample designs. Start here.",
        effect: Effect::Reads,
        game: false,
        input: || json!({"properties": {}}),
        run: list_parks,
    },
    Tool {
        name: "list_surfaces",
        title: "List a park's surfaces",
        about: "The surfaces of a park that take a picture or a colour: grass, dirt, walls, signs, sky and more. Use the id in the other tools.",
        effect: Effect::Reads,
        game: false,
        input: || {
            json!({"required": ["park"], "properties": {
                "park": park_field(),
                "group": {"type": "string", "maxLength": 40, "description": "Only this group, for example Field, Walls or Sky."},
                "fixed": {"type": "boolean", "description": "true: say why the things in cannot_change stay as they are."},
            }})
        },
        run: list_surfaces,
    },
    Tool {
        name: "explain_surface",
        title: "Explain a surface",
        about: "Everything to know before drawing for one surface: best picture size, whether it repeats, how the game draws it, where else it appears, and spots that must stay readable.",
        effect: Effect::Reads,
        game: false,
        input: || {
            json!({"required": ["park"], "properties": {
                "park": park_field(),
                "surface": surface_field(),
                "group": {"type": "string", "maxLength": 40, "description": "Explain every surface of this group instead, for example Walls."},
            }})
        },
        run: explain_surface,
    },
    Tool {
        name: "show_wall",
        title: "Show a park's outfield wall",
        about: "The points of a park's outfield wall in the original game, with the height and distance limits of each, the reasons, and ready examples.",
        effect: Effect::Reads,
        game: false,
        input: || json!({"required": ["park"], "properties": {"park": park_field()}}),
        run: show_wall,
    },
    Tool {
        name: "start_design",
        title: "Start a design",
        about: "Make a new design in the work folder. Start empty for a park, or from a sample, from another design in the folder (as a saved copy to return to), or from a design file the person has. Every later change is saved by itself.",
        effect: Effect::Adds,
        game: false,
        input: || {
            json!({"required": ["design"], "properties": {
                "design": {"type": "string", "maxLength": 60, "description": "Name of the new design. Letters, numbers, spaces, dashes and underscores."},
                "park": {"type": "string", "enum": park_ids(), "description": "Park for an empty design. Leave out with from."},
                "from": {"type": "string", "description": "Moonlight Park, Ivy Lane Grounds, the name of a design in the work folder, or the path of a .park.json or .park-walls.json file."},
            }})
        },
        run: start_design,
    },
    Tool {
        name: "show_design",
        title: "Show a design",
        about: "What a design changes, and where its files are. Without a name: every design in the work folder. Use it to continue earlier work.",
        effect: Effect::Reads,
        game: false,
        input: || json!({"properties": {"design": design_field()}}),
        run: show_design,
    },
    Tool {
        name: "set_surface",
        title: "Put a picture or colour on a surface",
        about: "Give one surface a PNG file or one plain colour, or adjust the picture it already has. Settings that are left out stay as they are. The reply has tips when something may look wrong.",
        effect: Effect::Edits,
        game: false,
        input: || {
            json!({"required": ["design", "surface"], "properties": {
                "design": design_field(),
                "surface": surface_field(),
                "file": {"type": "string", "description": "Path of a PNG, at most 4096 pixels a side and 16 MB. A relative path starts at the work folder. The file is only read."},
                "colour": {"type": "string", "maxLength": 7, "description": "One plain colour as #rrggbb instead of a file. Not for surfaces that show one placed picture."},
                "size": {"type": "integer", "minimum": 10, "maximum": 400, "description": "Placed pictures: size in percent. 100 fits the whole picture on the board."},
                "x": {"type": "integer", "minimum": -100, "maximum": 100, "description": "Move right, in percent of the board, or of one copy on a repeating surface."},
                "y": {"type": "integer", "minimum": -100, "maximum": 100, "description": "Move down, in percent."},
                "repeat": {"type": "integer", "minimum": 1, "maximum": 8, "description": "Repeating surfaces: copies from top to bottom of one original repeat. More copies make the pattern smaller."},
                "board_colour": {"type": "string", "maxLength": 7, "description": "Solid boards: the colour behind and around the picture, #rrggbb. A new picture starts with the mean colour of its own edge."},
                "shape_from": {"type": "string", "enum": ["shape", "dark", "light"], "description": "Grass marks: use everything visible, only the dark parts, or only the light parts of the picture."},
                "layout": {"type": "string", "enum": ["original", "fit"], "description": "original: the picture is an original from save_pictures, unchanged or edited, so it goes back exactly where it was, without size, x, y or repeat. fit: the usual placing. Files that keep the name save_pictures gave them are recognized by themselves."},
                "keep_foul_lines": {"type": "boolean", "description": "Surfaces that also colour the foul lines: false lets the picture colour them too. Default true."},
            }})
        },
        run: set_surface,
    },
    Tool {
        name: "save_pictures",
        title: "Save pictures to edit",
        about: "Save the park's original pictures as PNG files, to edit them and bring them back with set_surface. Each file has the original's size, colours and transparency and its surface id as its name. With design instead of park: that design's finished pictures. The originals are the game's art, for the person's own use. An existing folder is never replaced.",
        effect: Effect::Adds,
        game: true,
        input: || {
            json!({"properties": {
                "park": {"type": "string", "enum": park_ids(), "description": "Save the originals of this park. Leave out with design."},
                "design": design_field(),
                "surface": {"type": "string", "maxLength": 60, "description": "Only this surface. Without it: every surface of the park, or every changed surface of the design."},
                "folder_name": {"type": "string", "maxLength": 60, "description": "Name of the new folder, inside originals or finished in the work folder. Default: the name of the park or design."},
            }})
        },
        run: save_pictures,
    },
    Tool {
        name: "remove_surface",
        title: "Give a surface its original picture back",
        about: "Remove the design's picture from one surface.",
        effect: Effect::Edits,
        game: false,
        input: || json!({"required": ["design", "surface"], "properties": {"design": design_field(), "surface": surface_field()}}),
        run: remove_surface,
    },
    Tool {
        name: "set_wall",
        title: "Change the outfield wall",
        about: "Change the wall's height and distance, for private offline games only. Give points, an example, or original. Points that are not named stay as they are, and the wall runs straight from point to point. A wall outside the limits, or one that fails the full check, is refused with the reason and not saved. Heights and distances are in units of one metre (3.28 feet).",
        effect: Effect::Edits,
        game: false,
        input: || {
            json!({"required": ["design"], "properties": {
                "design": design_field(),
                "points": {"type": "array", "minItems": 1, "maxItems": 20, "description": "New values by point number from show_wall.", "items": {
                    "type": "object", "required": ["point"], "additionalProperties": false, "properties": {
                        "point": {"type": "integer", "minimum": 0, "maximum": 30, "description": "Point number."},
                        "height": {"type": "number", "minimum": 0, "maximum": 20, "description": "Height of the top in metres."},
                        "toward_home": {"type": "number", "minimum": -10, "maximum": 10, "description": "Metres closer to home than the original. Negative is farther away. 0 is the original place."},
                    },
                }},
                "example": {"type": "string", "maxLength": 60, "description": "Name of an example from show_wall. It replaces the whole wall."},
                "original": {"type": "boolean", "description": "true brings the original wall back."},
            }})
        },
        run: set_wall,
    },
    Tool {
        name: "look",
        title: "Look at the park",
        about: "See a design in the park as a picture, or the original with park instead of design. Choose one: camera, cameras, surface, wall_point, or eye with target. Camera all gives one sheet with every camera. It needs no emulator and takes about a second. Players, hazards and props that the game adds later (palms, a boat, windmill sails), special effects and score digits are not drawn.",
        effect: Effect::Reads,
        game: true,
        input: || {
            let spot = |what: &str| json!({"type": "array", "minItems": 3, "maxItems": 3, "items": {"type": "number", "minimum": -400, "maximum": 400}, "description": what});
            json!({"properties": {
                "design": design_field(),
                "park": {"type": "string", "enum": park_ids(), "description": "See the original park. Leave out with design."},
                "camera": {"type": "string", "enum": cameras(true), "description": "A set camera, the same in every park. Default home. all shows every camera on one sheet."},
                "cameras": {"type": "array", "minItems": 2, "maxItems": 10, "items": {"type": "string", "enum": cameras(false)}, "description": "Several cameras on one sheet."},
                "surface": {"type": "string", "maxLength": 60, "description": "Go where this surface shows best. A board is shown whole. Add camera to look at a board from there, for example the one in left field."},
                "highlight": {"type": "string", "maxLength": 60, "description": "Id of a surface to paint yellow, to see exactly which part of the park it is. Works from any camera."},
                "grid": {"type": "string", "maxLength": 60, "description": "Id of a surface to cover with a numbered test picture, to plan where things land. It has 5 by 5 squares: A0 is the top left fifth of your picture, E4 the bottom right. Works from any camera, and the design is not changed."},
                "wall_point": {"type": "integer", "minimum": 0, "maximum": 30, "description": "Stand in the field in front of this wall point."},
                "eye": spot("Free camera: where it stands, as [right, up, out] in metres from home plate. Out is toward center field."),
                "target": spot("Free camera: what it looks at, as [right, up, out]."),
                "zoom": {"type": "number", "minimum": 0.2, "maximum": 8, "description": "Free camera lens. 0.6 is wide, like the set cameras. 1 is the batting camera's normal lens."},
                "night": {"type": "boolean", "description": "The night version. Mario Stadium only. A changed wall is the same at night, and in the Bob-omb Derby minigame."},
                "compare": {"type": "boolean", "description": "Also show the original from the same place, above yours in the same picture."},
                "width": {"type": "integer", "minimum": 256, "maximum": 2048, "description": "Width of the picture in pixels. Default 1024, or 1536 for a sheet."},
            }})
        },
        run: look,
    },
    Tool {
        name: "look_at_surface",
        title: "Look at one surface flat",
        about: "The design's finished picture for one surface, flat and as it reads in the park. A repeating picture is shown two by two, so seams can be seen. Yellow boxes mark spots that colour the foul lines, red boxes mark parts that must stay empty.",
        effect: Effect::Reads,
        game: false,
        input: || {
            json!({"required": ["design", "surface"], "properties": {
                "design": design_field(),
                "surface": surface_field(),
                "width": {"type": "integer", "minimum": 128, "maximum": 2048, "description": "Longest side in pixels. Default 768."},
            }})
        },
        run: look_at_surface,
    },
    Tool {
        name: "check_design",
        title: "Check a design",
        about: "Check everything before exporting: pictures, wall, and the person's game. Problems must be fixed. Tips are worth a look.",
        effect: Effect::Reads,
        game: true,
        input: || json!({"required": ["design"], "properties": {"design": design_field(), "for_league": league_field()}}),
        run: check_design,
    },
    Tool {
        name: "export_pack",
        title: "Export the texture pack",
        about: "Write the design's pictures as a new texture pack folder for Project Rio, in packs inside the work folder. It never holds the changed wall. An existing folder is never replaced.",
        effect: Effect::Adds,
        game: true,
        input: || json!({"required": ["design"], "properties": {"design": design_field(), "folder_name": folder_field(), "for_league": league_field()}}),
        run: export_pack,
    },
    Tool {
        name: "build_private_copy",
        title: "Build a private game copy with the changed wall",
        about: "Write a second, complete copy of the person's game (about 1.5 GB) with the changed wall, in copies inside the work folder. Only needed for a changed wall. The original game is only read. The copy is the person's game: it must never be shared or used online. Ask the person before calling this.",
        effect: Effect::Adds,
        game: true,
        input: || {
            json!({"required": ["design", "person_agreed"], "properties": {
                "design": design_field(),
                "person_agreed": {"type": "boolean", "description": "true only after the person said yes to writing about 1.5 GB."},
                "folder_name": folder_field(),
            }})
        },
        run: build_private_copy,
    },
    Tool {
        name: "photograph_in_rio",
        title: "Take pictures in the real game",
        about: "Start the person's own Project Rio, play a short demo in the park and bring back real pictures. It takes about half a minute, opens a window on the person's screen, uses an empty temporary Rio folder and stays offline. Use look first. Ask the person before calling this.",
        effect: Effect::Starts,
        game: true,
        input: || {
            json!({"required": ["design", "person_agreed"], "properties": {
                "design": design_field(),
                "person_agreed": {"type": "boolean", "description": "true only after the person said yes to opening Project Rio."},
                "cameras": {"type": "array", "minItems": 1, "maxItems": 10, "items": {"type": "string", "enum": cameras(false)}, "description": "Set cameras. Default home, outfield, left and right."},
                "private_copy": {"type": "string", "maxLength": 60, "description": "Folder name of a copy from build_private_copy, to see the changed wall. Without it the original wall is shown."},
                "compare": {"type": "boolean", "description": "Visit the original too. Takes twice as long."},
                "night": {"type": "boolean", "description": "Night game. Mario Stadium only."},
            }})
        },
        run: photograph_in_rio,
    },
    Tool {
        name: "open_in_window",
        title: "Open the design for the person",
        about: "Open Park Editor in the person's browser with a copy of this design, so they can look around and change it. Their changes are saved to their own downloads, not to the work folder. To continue from their file, use start_design with from.",
        effect: Effect::Starts,
        game: true,
        input: || json!({"required": ["design"], "properties": {"design": design_field()}}),
        run: open_in_window,
    },
];

// ---- Shared pieces ------------------------------------------------------------------------------------------------
fn park_field() -> Value {
    json!({"type": "string", "enum": park_ids(), "description": "Park id."})
}
fn design_field() -> Value {
    json!({"type": "string", "maxLength": 60, "description": "Name of a design in the work folder."})
}
fn surface_field() -> Value {
    json!({"type": "string", "maxLength": 60, "description": "Surface id from list_surfaces."})
}
fn folder_field() -> Value {
    json!({"type": "string", "maxLength": 60, "description": "Name of the new folder. Default: the design's name."})
}
fn league_field() -> Value {
    json!({"type": "boolean", "description": "true for a league game. A changed wall and the minigame park are then refused."})
}
fn cameras(all: bool) -> Vec<String> {
    let mut ids: Vec<String> = park("mario-stadium")
        .map(live::views)
        .unwrap_or_default()
        .into_iter()
        .map(|v| v.id)
        .collect();
    if all {
        ids.push("all".into());
    }
    ids
}

fn text<'a>(v: &'a Value, name: &str) -> Option<&'a str> {
    v[name].as_str()
}
fn yes(v: &Value, name: &str) -> bool {
    v[name] == true
}
fn whole(v: &Value) -> Option<i64> {
    v.as_f64().map(|f| f as i64)
}
fn tidy(v: f64) -> f64 {
    let v = (v * 100.0).round() / 100.0;
    if v == 0.0 { 0.0 } else { v }
}

fn named_park(input: &Value) -> Result<&'static Park> {
    text(input, "park")
        .and_then(park)
        .ok_or_else(|| Error::new("Unknown park. list_parks shows them.".into()))
}
fn named_surface(p: &'static Park, input: &Value) -> Result<&'static Surface> {
    surface_called(p, text(input, "surface").unwrap_or_default())
}
fn surface_called(p: &'static Park, id: &str) -> Result<&'static Surface> {
    p.surface(id).ok_or_else(|| {
        Error::new(format!(
            "{} has no surface \"{id}\". list_surfaces with park {} shows them.",
            p.name, p.id
        ))
    })
}
fn named_design<'a>(desk: &Desk, input: &'a Value) -> Result<(&'a str, Kept)> {
    let name = text(input, "design").unwrap_or_default();
    Ok((name, desk.design(name)?))
}

/// The exported size in pixels, which is written in the texture's own name.
fn exported(s: &Surface) -> (usize, usize) {
    let mut sides = s
        .key
        .split('_')
        .nth(1)
        .into_iter()
        .flat_map(|t| t.split('x'))
        .map(|n| n.parse().unwrap_or(64));
    let mut side = || sides.next().unwrap_or(64) * s.scale;
    (side(), side())
}

/// A picture size that fills the surface without wasting pixels.
fn best_size(s: &Surface) -> [usize; 2] {
    let (w, h) = exported(s);
    let ratio = if s.fill == Fill::Sky {
        4.0
    } else {
        s.size[0] as f64 / s.size[1] as f64
    };
    let tall = ((w * h) as f64 / ratio).sqrt();
    let k = (2048.0 / (tall * ratio).max(tall)).min(1.0);
    [tall * ratio * k, tall * k].map(|v| (v.round() as usize).max(8))
}

fn wall_rows(wall: &Wall, changes: &Changes) -> Vec<Value> {
    changes
        .iter()
        .map(|(i, (top, inward))| {
            let p = &wall.points[*i];
            json!({"point": i, "place": p.label, "height": tidy(*top), "toward_home": tidy(*inward), "feet_from_home": ((p.away - inward) * FEET).round()})
        })
        .collect()
}

/// How much taller the wall gets at the most, compared with the original.
fn stretch(wall: &Wall, changes: &Changes) -> f64 {
    changes
        .iter()
        .map(|(i, (top, _))| top / wall.points[*i].top)
        .fold(1.0, f64::max)
}

// ---- Looking things up --------------------------------------------------------------------------------------------
fn list_parks(_: &Desk, _: &Value, _: Say) -> Result<Reply> {
    let rows: Vec<_> = crate::catalog::PARKS
        .iter()
        .map(|p| {
            let wall = walls::wall(p.id);
            json!({
                "id": p.id, "name": p.name, "surfaces": p.surfaces.len(), "wall_can_change": wall.is_some_and(|w| w.editable),
                "night_version": p.night.is_some(), "league": !p.minigame,
            })
        })
        .collect();
    Ok(json!({
        "parks": rows, "samples": SAMPLES.each_ref().map(|(n, _)| *n),
        "note": "Your own pictures are safe to share and can be used in a league. Pictures made from saved originals are the game's art and for your own use. A changed wall is for private offline games only.",
    })
    .into())
}

fn list_surfaces(_: &Desk, input: &Value, _: Say) -> Result<Reply> {
    let p = named_park(input)?;
    if yes(input, "fixed") {
        let rows: Vec<_> = p
            .held
            .iter()
            .map(|h| json!({"name": h.name, "reason": h.reason}))
            .collect();
        return Ok(json!({"park": p.id, "cannot_change": rows}).into());
    }
    let mut groups: Vec<&str> = Vec::new();
    p.surfaces.iter().for_each(|s| {
        if !groups.contains(&s.group) {
            groups.push(s.group);
        }
    });
    let wanted = text(input, "group");
    if let Some(g) = wanted.filter(|g| !groups.iter().any(|h| h.eq_ignore_ascii_case(g))) {
        return err(format!(
            "{} has no group \"{g}\". Its groups are: {}.",
            p.name,
            groups.join(", ")
        ));
    }
    let rows: Vec<_> = p
        .surfaces
        .iter()
        .filter(|s| wanted.is_none_or(|g| s.group.eq_ignore_ascii_case(g)))
        .map(|s| {
            json!({
                "id": s.id, "name": s.name, "where": s.place, "group": s.group,
                "kind": match s.fill { Fill::Tile => "repeats", Fill::Place => "one picture", Fill::Sky => "sky" },
            })
        })
        .collect();
    let fixed: Vec<_> = p.held.iter().map(|h| h.name).collect();
    Ok(json!({"park": p.id, "groups": groups, "surfaces": rows, "cannot_change": fixed}).into())
}

fn elsewhere(p: &Park, s: &Surface) -> Vec<&'static str> {
    s.files
        .iter()
        .copied()
        .filter(|f| *f != p.name && !s.idle.contains(f))
        .map(|f| {
            if f == "Mario Stadium minigame" {
                "Mario Stadium at night and in minigames"
            } else {
                f
            }
        })
        .collect()
}

fn explain_surface(_: &Desk, input: &Value, _: Say) -> Result<Reply> {
    let p = named_park(input)?;
    match (text(input, "surface"), text(input, "group")) {
        (Some(id), None) => Ok(explained(p, surface_called(p, id)?).into()),
        (None, Some(g)) => {
            let mine = p
                .surfaces
                .iter()
                .filter(|s| s.group.eq_ignore_ascii_case(g));
            let rows: Vec<_> = mine.map(|s| explained(p, s)).collect();
            if rows.is_empty() {
                return err(format!(
                    "{} has no group \"{g}\". list_surfaces shows its groups.",
                    p.name
                ));
            }
            Ok(json!({"park": p.id, "surfaces": rows}).into())
        }
        _ => err("Give surface for one, or group for all of a group."),
    }
}

fn explained(p: &Park, s: &Surface) -> Value {
    let [w, h] = best_size(s);
    let mut settings = match s.fill {
        Fill::Tile => vec!["file or colour", "repeat", "x", "y"],
        Fill::Place => vec!["file", "size", "x", "y"],
        Fill::Sky => vec!["file or colour"],
    };
    match s.draw {
        Draw::Solid => settings.push("board_colour"),
        Draw::Stencil => settings.push("shape_from"),
        _ => {}
    }
    if !s.cues.is_empty() {
        settings.push("keep_foul_lines");
    }
    settings.push("layout");
    let percent = |v: f32| (v * 100.0).round();
    let mut out = json!({
        "id": s.id, "name": s.name, "where": s.place, "note": s.note,
        "covers": match s.fill {
            Fill::Tile => format!("Repeats. One repeat is {:.1} by {:.1} metres. From far away it is seen as a pattern, not as single pictures.", s.size[0], s.size[1]),
            Fill::Place => format!("Shows one picture on a board of {:.1} by {:.1} metres.", s.size[0], s.size[1]),
            Fill::Sky => "One picture is stretched over the whole sky. A colour that changes from top to bottom works best.".into(),
        },
        "drawn_as": match s.draw {
            Draw::Solid => "Solid. Transparent parts show board_colour. The park's light and shade stay on top.",
            Draw::Clear => "Transparent parts show what is behind.",
            Draw::Glow => "Only adds light to what is under it. Black adds nothing, and nothing can be made darker.",
            Draw::Stencil => "Only the shape counts. The game fills it with darker grass, so colours are lost.",
        },
        "best_picture": {"width": w, "height": h},
        "direction": match s.facing {
            Facing::Straight => "Reads as drawn.",
            Facing::Mirrored => "The game mirrors it. The export turns it back, so draw it normally.",
            Facing::Both => "Some copies are mirrored, so avoid text and anything with a direction.",
        },
        "seen": s.copies, "settings": settings,
    });
    let about = about_original(p, s);
    if !about.is_empty() {
        out["when_you_edit_the_original"] = json!(about);
    }
    if s.fill != Fill::Place {
        out["edges_that_must_meet"] = match meets(s) {
            [true, true] => "left with right, and top with bottom",
            [true, false] => "left with right",
            [false, true] => "top with bottom",
            _ => "none",
        }
        .into();
    }
    let others = elsewhere(p, s);
    if !others.is_empty() {
        out["also_changes"] = json!(others);
    }
    if !s.look.is_empty() {
        out["best_camera"] = s.look.into();
    }
    if !s.themes.is_empty() {
        out["competes_with_rio_themes"] = json!(s.themes);
    }
    if s.variant == 1 {
        out["night_only"] = true.into();
    }
    if !s.cues.is_empty() {
        out["also_colours"] = s.cues.iter().map(|c| {
            json!({"what": c.what, "from_left_percent": [percent(c.area[0]), percent(c.area[2])], "from_top_percent": [percent(c.area[1]), percent(c.area[3])]})
        }).collect();
    }
    if !s.keep_clear.is_empty() {
        out["always_empty"] = s.keep_clear.iter().map(|a| {
            json!({"from_left_percent": [percent(a[0]), percent(a[2])], "from_top_percent": [percent(a[1]), percent(a[3])]})
        }).collect();
    }
    out
}

fn show_wall(_: &Desk, input: &Value, _: Say) -> Result<Reply> {
    let p = named_park(input)?;
    let Some(w) = walls::wall(p.id) else {
        return err("This park has no wall data.");
    };
    if !w.editable {
        return Ok(json!({"park": p.id, "can_change": false, "why": w.why}).into());
    }
    let mut reasons: Vec<(String, Vec<usize>)> = Vec::new();
    for q in &w.points {
        for (what, why) in [("Height", &q.why.top), ("Distance", &q.why.inward)] {
            let line = format!("{what}: {why}");
            match reasons.iter_mut().find(|(t, _)| *t == line) {
                Some((_, all)) => all.push(q.number),
                None => reasons.push((line, vec![q.number])),
            }
        }
    }
    let points: Vec<_> = w
        .points
        .iter()
        .map(|q| {
            json!({
                "point": q.number, "place": q.label, "degrees": q.angle.round(), "feet_from_home": (q.away * FEET).round(),
                "height": tidy(q.top), "height_limits": [tidy(q.low), tidy(q.high)], "toward_home_limits": [tidy(q.out), tidy(q.near)],
            })
        })
        .collect();
    let examples: Vec<_> = w
        .examples
        .iter()
        .map(|(n, e)| json!({"name": n, "about": e.about}))
        .collect();
    Ok(json!({
        "park": p.id, "can_change": true, "about": w.why, "units": "metres; 1 metre is 3.28 feet. Left field has negative degrees.",
        "points": points, "limits_because": reasons.iter().map(|(t, p)| json!({"points": p, "reason": t})).collect::<Vec<_>>(),
        "examples": examples, "notes": w.notes,
    })
    .into())
}

/// A design that changes nothing.
fn empty(park: &str, name: &str) -> Project {
    Project {
        format: "mssb-park-design".into(),
        version: 1,
        name: name.into(),
        park: park.into(),
        designs: BTreeMap::new(),
    }
}

/// A picture on a surface with the usual settings.
fn new_picture(s: &Surface, png: &[u8]) -> Design {
    Design {
        key: s.key.into(),
        image: STANDARD.encode(png),
        size: 100,
        x: 0,
        y: 0,
        background: (s.draw == Draw::Solid).then(|| "#17325c".into()),
        ink: (s.draw == Draw::Stencil).then_some(Ink::Shape),
        repeat: (s.fill == Fill::Tile).then_some(1),
        recolour: None,
        layout: None,
    }
}

/// The mean colour along the edge of a picture, for the board around it. A clear edge has none.
fn rim(png: &[u8]) -> Result<Option<String>> {
    let (w, h, px) = picture(png)?;
    let px = px.as_chunks::<4>().0;
    let edge = |i: &usize| [0, w - 1].contains(&(i % w)) || [0, h - 1].contains(&(i / w));
    let rim: Vec<_> = (0..w * h).filter(edge).map(|i| px[i]).collect();
    if rim.iter().any(|p| p[3] < 250) {
        return Ok(None);
    }
    let mean = |k: usize| rim.iter().map(|p| p[k] as usize).sum::<usize>() / rim.len();
    Ok(Some(format!(
        "#{:02x}{:02x}{:02x}",
        mean(0),
        mean(1),
        mean(2)
    )))
}

/// Five by five numbered squares, in the shape of the surface, with letters that can be read from the field.
fn test_picture(s: &Surface) -> Result<Vec<u8>> {
    let [w, h] = best_size(s).map(|v| v as f64);
    let k = 240.0 / w.min(h);
    let [w, h] = [w * k, h * k].map(|v| (v.round() as usize).min(2048));
    let mut p = Pixels::plain(w, h, [0, 0, 0, 255]);
    let glow = s.draw == Draw::Glow;
    for (i, c) in p.px.iter_mut().enumerate() {
        let (x, y) = (i % w * 5 / w, i / w * 5 / h);
        let (red, blue) = (60 + 38 * x as u8, 60 + 38 * y as u8);
        let light = if (x + y) % 2 == 0 { 90 } else { 150 };
        *c = if glow {
            [red / 3, light / 3, blue / 3, 255]
        } else {
            [red, light, blue, 255]
        };
        if s.draw == Draw::Stencil && (x + y) % 2 == 1 {
            c[3] = 0;
        }
    }
    for y in 0..5 {
        for x in 0..5 {
            let name = format!("{}{x}", (b'A' + y as u8) as char);
            draw::label(
                &mut p,
                &name,
                (x * w).div_ceil(5) + 3,
                (y * h).div_ceil(5) + 3,
            );
        }
    }
    p.png()
}

// ---- Designs ------------------------------------------------------------------------------------------------------
fn start_design(desk: &Desk, input: &Value, _: Say) -> Result<Reply> {
    let name = text(input, "design").unwrap_or_default();
    let kept = match (text(input, "from"), text(input, "park")) {
        (Some(_), Some(_)) => {
            return err("Give park for an empty design, or from for a copy, not both.");
        }
        (None, None) => return err("Give park for an empty design, or from for a copy."),
        (None, Some(p)) => Kept {
            project: empty(p, name),
            changes: Changes::new(),
        },
        (Some(from), None) => {
            if let Some((_, sample)) = SAMPLES.iter().find(|(n, _)| n.eq_ignore_ascii_case(from)) {
                Kept {
                    project: Project::parse(sample)?,
                    changes: Changes::new(),
                }
            } else if from.ends_with(".json") {
                let bytes = read_file(&desk.work().join(from), 256 << 20)
                    .map_err(|e| Error::new(format!("{from} could not be read. {}", e.message)))?;
                let json: Value = serde_json::from_slice(&bytes)
                    .map_err(|_| Error::new("That file is not a design of this editor.".into()))?;
                if json["format"] == "mssb-park-walls" {
                    let (wall, _, changes) = walls::parse(&bytes)?;
                    let project = empty(&wall.slug, name);
                    Kept {
                        project,
                        changes: walls::real(wall, &changes),
                    }
                } else {
                    let text = String::from_utf8_lossy(&bytes);
                    Kept {
                        project: Project::parse(&text)?,
                        changes: Changes::new(),
                    }
                }
            } else {
                desk.design(from)?
            }
        }
    };
    let mut kept = kept;
    kept.project.name = name.into();
    let _held = desk.hold()?;
    desk.keep(name, &kept, true)?;
    let mut out = summary(desk, name, &kept)?;
    out["next"] =
        "Look at the original with look and park, then change surfaces with set_surface.".into();
    Ok(out.into())
}

fn summary(desk: &Desk, name: &str, kept: &Kept) -> Result<Value> {
    let p = kept.park()?;
    let (pictures, wall) = desk.paths(name)?;
    let rows: Vec<_> = kept
        .project
        .designs
        .iter()
        .filter_map(|(id, d)| Some(placed(p.surface(id)?, d)))
        .collect();
    let mut out = json!({"design": name, "park": p.id, "changed_surfaces": rows, "file": pictures});
    if let Some(file) = wall {
        out["changed_wall"] = json!({"points": wall_rows(kept.wall()?, &kept.changes), "file": file, "use": "private offline games only"});
    }
    Ok(out)
}

/// A surface's settings, without the picture itself.
fn placed(s: &Surface, d: &Design) -> Value {
    let mut out = json!({"surface": s.id});
    if let Some(l) = d.layout {
        out["layout"] = json!(l);
        return out;
    }
    if s.fill != Fill::Sky {
        (out["x"], out["y"]) = (d.x.into(), d.y.into());
    }
    match (s.fill, d.repeat) {
        (Fill::Place, _) => out["size"] = d.size.into(),
        (_, Some(n)) => out["repeat"] = n.into(),
        _ => {}
    }
    if let Some(b) = &d.background {
        out["board_colour"] = json!(b);
    }
    if let Some(i) = d.ink {
        out["shape_from"] = json!(i);
    }
    if !s.cues.is_empty() {
        out["keep_foul_lines"] = d.recolour.is_none().into();
    }
    out
}

fn show_design(desk: &Desk, input: &Value, _: Say) -> Result<Reply> {
    if text(input, "design").is_some() {
        let (name, kept) = named_design(desk, input)?;
        return Ok(summary(desk, name, &kept)?.into());
    }
    let rows: Vec<_> = desk
        .names()?
        .iter()
        .map(|n| match desk.design(n) {
            Ok(k) => json!({"design": n, "park": k.project.park, "changed_surfaces": k.project.designs.len(), "changed_wall": !k.changes.is_empty()}),
            Err(e) => json!({"design": n, "problem": e.message}),
        })
        .collect();
    Ok(json!({"work_folder": desk.work(), "designs": rows}).into())
}

fn colour(s: &str) -> Result<[u8; 3]> {
    let digits = s
        .strip_prefix('#')
        .filter(|h| h.len() == 6 && h.bytes().all(|b| b.is_ascii_hexdigit()));
    match digits.and_then(|h| u32::from_str_radix(h, 16).ok()) {
        Some(v) => Ok([(v >> 16) as u8, (v >> 8) as u8, v as u8]),
        None => err(format!(
            "\"{s}\" is not a colour. Write it as #rrggbb, for example #2f6f3a."
        )),
    }
}

fn set_surface(desk: &Desk, input: &Value, _: Say) -> Result<Reply> {
    let _held = desk.hold()?;
    let (name, mut kept) = named_design(desk, input)?;
    let p = kept.park()?;
    let s = named_surface(p, input)?;
    let (tile, place) = (s.fill == Fill::Tile, s.fill == Fill::Place);
    // A setting that does nothing here would only mislead.
    for (field, fits, instead) in [
        ("size", place, "Use repeat on a repeating surface."),
        (
            "repeat",
            tile,
            "Use size on a surface that shows one picture.",
        ),
        (
            "x",
            s.fill != Fill::Sky,
            "A sky picture always covers the whole sky.",
        ),
        (
            "y",
            s.fill != Fill::Sky,
            "A sky picture always covers the whole sky.",
        ),
        (
            "board_colour",
            s.draw == Draw::Solid,
            "It has no solid board.",
        ),
        (
            "shape_from",
            s.draw == Draw::Stencil,
            "It is not a grass mark.",
        ),
        (
            "keep_foul_lines",
            !s.cues.is_empty(),
            "It does not colour the foul lines.",
        ),
        (
            "colour",
            !place,
            "It shows one placed picture. Give a file, or change board_colour.",
        ),
    ] {
        if !input[field].is_null() && !fits {
            return err(format!(
                "{} does not use {field}. {instead} Nothing was changed.",
                s.name
            ));
        }
    }
    let old = kept.project.designs.get(s.id).cloned();
    let png = match (text(input, "file"), text(input, "colour")) {
        (Some(_), Some(_)) => {
            return err("Give a file or a colour, not both. Nothing was changed.");
        }
        (Some(file), None) => {
            let path = desk.work().join(file);
            let bytes = read_file(&path, MAX_PICTURE as u64).map_err(|e| {
                Error::new(format!(
                    "{} could not be read. {}",
                    path.display(),
                    e.message
                ))
            })?;
            Some(clean(&bytes)?)
        }
        (None, Some(c)) => {
            let [r, g, b] = colour(c)?;
            Some(rgba_png(16, 16, &[r, g, b, 255].repeat(256))?)
        }
        (None, None) if old.is_none() => {
            return err(format!(
                "{} has no picture yet. Give a file{}.",
                s.name,
                if place { "" } else { " or a colour" }
            ));
        }
        (None, None) => None,
    };
    let fresh = old.is_none();
    let named = text(input, "file")
        .and_then(|f| Path::new(f).file_name()?.to_str())
        .and_then(|f| layout_of(s, f));
    let mut d = old.unwrap_or_else(|| new_picture(s, &[]));
    if let Some(png) = png {
        if fresh
            && d.background.is_some()
            && let Some(c) = rim(&png)?
        {
            d.background = Some(c);
        }
        d.image = STANDARD.encode(png);
        // An edited original may have a new name. It still has the original's shape.
        let ((w, h), (tw, th)) = (d.pixels()?, exported(s));
        d.layout = named.or(d
            .layout
            .filter(|_| w * th == h * tw && text(input, "file").is_some()));
        if let Some(c) = text(input, "colour").filter(|_| d.background.is_some()) {
            d.background = Some(c.to_lowercase());
        }
    }
    match text(input, "layout") {
        Some("original") => d.layout = named.or(d.layout).or(Some(Layout::Original)),
        Some(_) => d.layout = None,
        None => {}
    }
    if d.layout.is_some() {
        (d.size, d.x, d.y, d.repeat) = (100, 0, 0, d.repeat.map(|_| 1));
    }
    if let Some(v) = whole(&input["size"]) {
        d.size = v as u16;
    }
    if let Some(v) = whole(&input["x"]) {
        d.x = v as i16;
    }
    if let Some(v) = whole(&input["y"]) {
        d.y = v as i16;
    }
    if let Some(v) = whole(&input["repeat"]) {
        d.repeat = Some(v as u8);
    }
    if let Some(c) = text(input, "board_colour") {
        colour(c)?;
        d.background = Some(c.to_lowercase());
    }
    match text(input, "shape_from") {
        Some("dark") => d.ink = Some(Ink::Dark),
        Some("light") => d.ink = Some(Ink::Light),
        Some(_) => d.ink = Some(Ink::Shape),
        None => {}
    }
    if let Some(keep) = input["keep_foul_lines"].as_bool() {
        d.recolour = (!keep).then_some(true);
    }
    // Everything that would stop an export is found now, not at the end.
    d.compose(s, 128, 128)?;
    let mut out = placed(s, &d);
    let tips = tips(s, &d)?;
    kept.project.designs.insert(s.id.into(), d);
    desk.keep(name, &kept, false)?;
    out["design"] = name.into();
    out["saved"] = true.into();
    if !tips.is_empty() {
        out["tips"] = json!(tips);
    }
    Ok(out.into())
}

fn save_pictures(desk: &Desk, input: &Value, say: Say) -> Result<Reply> {
    let kept = match (text(input, "design"), text(input, "park")) {
        (Some(_), None) => Some(named_design(desk, input)?),
        (None, Some(_)) => None,
        _ => return err("Give park for the originals, or design for its finished pictures."),
    };
    let p = match &kept {
        Some((_, k)) => k.park()?,
        None => named_park(input)?,
    };
    let chosen: Vec<_> = match text(input, "surface") {
        Some(id) => vec![surface_called(p, id)?],
        None => p.surfaces.iter().collect(),
    };
    say("Reading the park", 0.1)?;
    let opened = desk.open()?;
    let loaded = opened.park(p)?;
    let name = kept.as_ref().map_or(p.name, |(n, _)| *n);
    let done = export::save_pictures(
        &opened.game,
        &loaded,
        &chosen,
        kept.as_ref().map(|(_, k)| &k.project),
        &desk.folder(if kept.is_none() {
            "originals"
        } else {
            "finished"
        })?,
        text(input, "folder_name").unwrap_or(name),
    )?;
    let mut out = json!({
        "folder": done.folder, "files": done.pictures,
        "use": "Edit a file, keep its shape, and give it to set_surface. A larger picture of the same shape is fine and gives more detail.",
    });
    if kept.is_none() {
        out["sharing"] =
            "These are the game's own pictures. They are for the person's own use.".into();
    }
    Ok(out.into())
}

fn remove_surface(desk: &Desk, input: &Value, _: Say) -> Result<Reply> {
    let _held = desk.hold()?;
    let (name, mut kept) = named_design(desk, input)?;
    let s = named_surface(kept.park()?, input)?;
    if kept.project.designs.remove(s.id).is_none() {
        return err(format!("{} already has its original picture.", s.name));
    }
    desk.keep(name, &kept, false)?;
    Ok(json!({"design": name, "surface": s.id, "now": "original", "changed_surfaces": kept.project.designs.len()}).into())
}

/// Things about a picture that may look wrong in the park.
fn tips(s: &Surface, d: &Design) -> Result<Vec<String>> {
    let bytes = STANDARD
        .decode(&d.image)
        .map_err(|_| Error::new("The saved picture is damaged.".into()))?;
    let (w, h, px) = picture(&bytes)?;
    let px = px.as_chunks::<4>().0;
    let mut out = Vec::new();
    if d.layout.is_some() {
        let (tw, th) = exported(s);
        if w * th != h * tw {
            out.push(format!("The picture is {w} by {h}, which is not the shape of the original, so it is stretched. Use layout fit to place it instead."));
        }
        return Ok(out);
    }
    let differ =
        |a: [u8; 4], b: [u8; 4]| (0..3).map(|k| a[k].abs_diff(b[k]) as f64).sum::<f64>() / 3.0;
    let plain = px.iter().all(|p| *p == px[0]);
    if s.fill != Fill::Place && !plain && w > 3 && h > 3 {
        // An edge is a seam when it changes more than any two neighbouring rows or columns inside the picture do.
        // A pattern with hard steps of its own, like a checkerboard, may also step at its edge.
        let (sx, sy) = ((w / 256).max(1), (h / 256).max(1));
        let column = |a: usize, b: usize| {
            let rows = (0..h).step_by(sy);
            let n = rows.len() as f64;
            rows.map(|y| differ(px[y * w + a], px[y * w + b]))
                .sum::<f64>()
                / n
        };
        let row = |a: usize, b: usize| {
            let columns = (0..w).step_by(sx);
            let n = columns.len() as f64;
            columns
                .map(|x| differ(px[a * w + x], px[b * w + x]))
                .sum::<f64>()
                / n
        };
        let most = |n: usize, f: &dyn Fn(usize, usize) -> f64| {
            (1..n).map(|i| f(i - 1, i)).fold(0.0, f64::max)
        };
        let [sides, ends] = meets(s);
        // An edge that is mostly clear has nothing to meet.
        let solid = |mut rim: Box<dyn Iterator<Item = usize>>| rim.all(|i| px[i][3] > 127);
        let sides = sides && solid(Box::new((0..h).flat_map(|y| [y * w, y * w + w - 1])));
        let ends = ends && solid(Box::new((0..w).chain((h - 1) * w..h * w)));
        let across = sides && column(0, w - 1) > 1.2 * most(w, &column) + 5.0;
        let down = ends && row(0, h - 1) > 1.2 * most(h, &row) + 5.0;
        if across || down {
            let which = match (across, down) {
                (true, true) => "left and right edges, and top and bottom edges,",
                (true, false) => "left and right edges",
                _ => "top and bottom edges",
            };
            out.push(format!("The picture's {which} do not meet, so a seam will show. See it with look_at_surface."));
        }
    }
    let mean = |k: usize| {
        px.iter()
            .map(|p| p[k] as f64 * p[3] as f64 / 255.0)
            .sum::<f64>()
            / px.len() as f64
    };
    let light = 0.299 * mean(0) + 0.587 * mean(1) + 0.114 * mean(2);
    if s.group == "Field" && s.draw == Draw::Solid && s.fill == Fill::Tile && light > 190.0 {
        out.push("This ground is very bright. The ball, the bases and the foul lines are white and will be hard to see. Darker or tinted ground is safer.".into());
    }
    if s.draw == Draw::Glow && s.fill == Fill::Tile && light > 45.0 {
        out.push("This surface adds its light to the grass, and the picture is bright, so the grass will look washed out. Keep it near black.".into());
    }
    if s.fill == Fill::Place && s.draw == Draw::Solid && d.size == 100 {
        let (mine, board) = (w as f32 / h as f32, s.size[0] / s.size[1]);
        if !(0.8..=1.25).contains(&(mine / board)) {
            let [bw, bh] = best_size(s);
            out.push(format!("The picture is {w} by {h}, but the board has the shape {bw} by {bh}. The rest shows board_colour."));
        }
    }
    let (_, need) = exported(s);
    if !plain && s.fill == Fill::Place && h * 4 < need {
        out.push(format!(
            "The picture is only {w} by {h} pixels and will look soft."
        ));
    }
    Ok(out)
}

fn set_wall(desk: &Desk, input: &Value, _: Say) -> Result<Reply> {
    let _held = desk.hold()?;
    let (name, mut kept) = named_design(desk, input)?;
    let wall = kept.wall()?;
    if !wall.editable {
        return err(format!(
            "The wall of {} cannot change. {}",
            wall.name, wall.why
        ));
    }
    let given = ["points", "example"]
        .iter()
        .filter(|k| !input[**k].is_null())
        .count()
        + yes(input, "original") as usize;
    if given != 1 {
        return err(
            "Give one of points, example or original. show_wall lists them. Nothing was changed.",
        );
    }
    let mut changes = if yes(input, "original") {
        Changes::new()
    } else if let Some(example) = text(input, "example") {
        wall.example(example).map_err(|_| {
            let names: Vec<_> = wall.examples.iter().map(|(n, _)| &**n).collect();
            Error::new(format!(
                "{} has no example \"{example}\". Its examples are: {}.",
                wall.name,
                names.join(", ")
            ))
        })?
    } else {
        kept.changes.clone()
    };
    for row in input["points"].as_array().into_iter().flatten() {
        let i = whole(&row["point"]).unwrap_or(-1) as usize;
        let Some(p) = wall.points.get(i) else {
            return err(format!(
                "{} has points 0 to {}. Nothing was changed.",
                wall.name,
                wall.points.len() - 1
            ));
        };
        let old = changes.get(&i).copied().unwrap_or((p.top, 0.0));
        let new = (
            row["height"].as_f64().unwrap_or(old.0),
            row["toward_home"].as_f64().unwrap_or(old.1),
        );
        changes.insert(i, new);
    }
    let changes = walls::real(wall, &changes);
    let found = walls::problems(wall, &changes);
    if !found.is_empty() {
        return err(format!("{} Nothing was changed.", found.join(" ")));
    }
    let mut checked =
        "Checked against the limits only. Start with --game for the full check.".to_owned();
    if desk.has_game() && !changes.is_empty() {
        let opened = desk.open()?;
        let built = wallcheck::build_files(|slot| opened.game.stadium(slot), wall, &changes)
            .map_err(|e| Error::new(format!("{} Nothing was changed.", e.message)))?;
        checked = passed(&built.report);
    }
    let mut out =
        json!({"design": name, "changed_points": wall_rows(wall, &changes), "saved": true});
    if changes.is_empty() {
        out["wall"] = "original".into();
    } else {
        out["checked"] = checked.into();
        out["use"] =
            "Private offline games only. The person needs build_private_copy to play it.".into();
        let tall = stretch(wall, &changes);
        if tall >= 1.3 {
            out["tips"] = json!([tall_tip(tall)]);
        }
    }
    kept.changes = changes;
    desk.keep(name, &kept, false)?;
    Ok(out.into())
}

/// The result of the full check in words.
fn passed(report: &Value) -> String {
    let n = report["validation"]["checks"]
        .as_array()
        .map_or(0, Vec::len);
    let both = if report["night"].is_null() {
        ""
    } else {
        ", by day and at night"
    };
    format!("Passed all {n} checks{both}.")
}

fn tall_tip(tall: f64) -> String {
    format!(
        "Pictures on the wall stretch with it, here up to {tall:.1} times as tall. Leaves, stone and plain colours still look right. Stars, badges, text and level lines do not. See it with look and wall_point."
    )
}

// ---- Looking ------------------------------------------------------------------------------------------------------
/// The cameras to draw, with a name for each.
fn spots(
    input: &Value,
    p: &'static Park,
    opened: &Opened,
    kept: Option<&Kept>,
) -> Result<Vec<(String, live::Camera)>> {
    let given = |k: &str| !input[k].is_null();
    let chosen = ["cameras", "surface", "wall_point", "eye"]
        .iter()
        .filter(|k| given(k))
        .count();
    // A camera alone is a place. With a board it says where to stand.
    let from_camera = given("camera") && given("surface");
    if chosen + (given("camera") && !from_camera) as usize > 1 {
        return err("Choose one of camera, cameras, surface, wall_point or eye.");
    }
    let views = live::views(p);
    let set = |id: &str| {
        views
            .iter()
            .find(|v| v.id == id)
            .map(|v| (v.id.clone(), v.camera.unwrap_or(live::AT_BAT)))
    };
    if input["eye"].is_null() != input["target"].is_null() {
        return err("A free camera needs both eye and target.");
    }
    if !input["eye"].is_null() {
        // People count up. The game's own axis points down.
        let spot = |k: &str| {
            [0, 1, 2].map(|i| {
                input[k][i].as_f64().unwrap_or(0.0) as f32 * if i == 1 { -1.0 } else { 1.0 }
            })
        };
        let (eye, target) = (spot("eye"), spot("target"));
        if (0..3).map(|k| (eye[k] - target[k]).abs()).sum::<f32>() < 0.1 {
            return err("eye and target are the same place.");
        }
        let zoom = input["zoom"].as_f64().unwrap_or(0.6) as f32;
        return Ok(vec![(
            "free camera".into(),
            live::Camera { eye, target, zoom },
        )]);
    }
    if !input["zoom"].is_null() {
        return err("zoom needs a free camera with eye and target.");
    }
    if let Some(list) = input["cameras"].as_array() {
        let wanted: Vec<_> = list.iter().filter_map(Value::as_str).collect();
        return Ok(views
            .iter()
            .filter(|v| wanted.contains(&&*v.id))
            .filter_map(|v| set(&v.id))
            .collect());
    }
    // A marked surface is worth going to when no place is named.
    let marked = if chosen == 0 && !given("camera") {
        text(input, "grid").or(text(input, "highlight"))
    } else {
        None
    };
    if let Some(id) = text(input, "surface").or(marked) {
        let s = surface_called(p, id)?;
        // Ground, walls and sky are seen best from a set place. A board is aimed at from there, so that nothing stands before it.
        let park = opened.park(p)?;
        let batches = &park.version(s.variant)?.batches;
        let stand = text(input, "camera").filter(|_| from_camera);
        if stand.is_some() && (s.fill != Fill::Place || stand == Some("all")) {
            return err(
                "camera and surface go together only for one board and one camera. Use one of them, with highlight to mark the surface.",
            );
        }
        let camera = match set(stand.unwrap_or(s.look)) {
            Some((_, c)) if s.fill == Fill::Place => draw::aim(s, batches, &c),
            Some((_, c)) => c,
            None => draw::approach(s, batches),
        };
        return Ok(vec![(s.id.into(), camera)]);
    }
    if let Some(i) = whole(&input["wall_point"]) {
        let wall =
            walls::wall(p.id).ok_or_else(|| Error::new("This park has no wall data.".into()))?;
        let Some(q) = wall.points.get(i as usize) else {
            return err(if wall.points.is_empty() {
                format!("The wall of {} has no points.", p.name)
            } else {
                format!("{} has points 0 to {}.", p.name, wall.points.len() - 1)
            });
        };
        let (top, inward) = kept
            .and_then(|k| k.changes.get(&q.number))
            .copied()
            .unwrap_or((q.top, 0.0));
        let k = 1.0 - inward / q.away;
        return Ok(vec![(
            format!("wall point {i}"),
            draw::at_wall(q.x * k, q.z * k, top),
        )]);
    }
    let id = text(input, "camera").unwrap_or("home");
    if id == "all" {
        return Ok(views.iter().filter_map(|v| set(&v.id)).collect());
    }
    Ok(set(id).into_iter().collect())
}

fn look(desk: &Desk, input: &Value, say: Say) -> Result<Reply> {
    let kept = match (text(input, "design"), text(input, "park")) {
        (Some(_), None) => Some(named_design(desk, input)?),
        (None, Some(_)) => None,
        _ => return err("Give design to see your work, or park to see the original."),
    };
    let p = match &kept {
        Some((_, k)) => k.park()?,
        None => named_park(input)?,
    };
    say("Opening the park", 0.1)?;
    let opened = desk.open()?;
    let loaded = opened.park(p)?;
    let one = |k: &str| text(input, k).map(|id| surface_called(p, id)).transpose();
    let (highlight, grid) = (one("highlight")?, one("grid")?);
    let night = yes(input, "night")
        || [one("surface")?, highlight, grid]
            .into_iter()
            .flatten()
            .any(|s| s.variant == 1);
    if night && p.night.is_none() {
        return err(format!(
            "{} has no night version. Only Mario Stadium has one.",
            p.name
        ));
    }
    let design = kept.as_ref().map(|(_, k)| k);
    let spots = spots(input, p, &opened, design)?;
    let stock = &loaded.version(night as usize)?.batches;
    let changed = match design.filter(|k| !k.changes.is_empty()) {
        Some(k) => Some(opened.shaped(&loaded, k.wall()?, &k.changes, night)?),
        None => None,
    };
    say("Preparing the pictures", 0.2)?;
    let batches = changed.as_ref().map_or(&stock[..], |b| &b[..]);
    // The grid goes on like any other picture, so it lands exactly where one would.
    let mut project = design.map(|k| k.project.clone());
    if let Some(s) = grid {
        project
            .get_or_insert_with(|| empty(p.id, "Grid"))
            .designs
            .insert(s.id.into(), new_picture(s, &test_picture(s)?));
    }
    let mut sets = vec![(
        "yours",
        Scenery::new(&loaded, night, batches, project.as_ref(), &desk.cache)?,
    )];
    let compare = yes(input, "compare");
    if design.is_none() {
        sets[0].0 = "original";
        if compare {
            return err("compare needs a design. With park you already see the original.");
        }
    }
    if compare {
        sets.insert(
            0,
            (
                "original",
                Scenery::new(&loaded, night, stock, None, &desk.cache)?,
            ),
        );
    }
    let lit_up: Vec<usize> = highlight
        .map(|s| {
            std::iter::once(s.texture)
                .chain(s.twins.iter().map(|t| t.texture))
                .collect()
        })
        .unwrap_or_default();
    let sheet = spots.len() > 1;
    let across = match spots.len() {
        1 => 1,
        2..=4 => 2,
        _ => 4,
    };
    let width = whole(&input["width"]).unwrap_or(if sheet { 1536 } else { 1024 }) as usize / across;
    let height = width * 3 / 4;
    let cells = spots.len() * sets.len();
    let mut page = Pixels::plain(
        width * across,
        height * cells.div_ceil(across),
        [12, 18, 30, 255],
    );
    for (i, (id, camera)) in spots.iter().enumerate() {
        for (j, (whose, scenery)) in sets.iter().enumerate() {
            let n = i * sets.len() + j;
            say(
                &format!("Drawing {id}"),
                0.3 + 0.7 * n as f64 / cells as f64,
            )?;
            let (x, y) = (n % across * width, n / across * height);
            page.paste(&draw::draw(scenery, camera, width, height, &lit_up), x, y);
            let label = match (sheet, compare) {
                (true, true) => format!("{id}, {whose}"),
                (true, false) => id.clone(),
                (false, true) => (*whose).into(),
                _ => continue,
            };
            draw::label(&mut page, &label, x + 6, y + 6);
        }
    }
    let mut view = match spots.len() {
        1 => spots[0].0.clone(),
        n if n == live::views(p).len() => "all".into(),
        _ => spots
            .iter()
            .map(|(id, _)| &**id)
            .collect::<Vec<_>>()
            .join(" "),
    };
    for (on, what) in [(grid, "grid"), (highlight, "marked")] {
        if let Some(s) = on {
            view += &format!(" {what} {}", s.id);
        }
    }
    if night {
        view += " night";
    }
    let subject = kept.as_ref().map_or(p.name, |(n, _)| n);
    let pictures = vec![(view, page)];
    let rows = desk.show(subject, &pictures, false)?;
    let mut data = json!({"park": p.id, "night": night, "pictures": rows});
    if let Some((n, _)) = &kept {
        data["design"] = json!(n);
    }
    Ok(Reply {
        data,
        pictures: pictures.into_iter().map(|(_, p)| p).collect(),
    })
}

fn look_at_surface(desk: &Desk, input: &Value, _: Say) -> Result<Reply> {
    let (name, kept) = named_design(desk, input)?;
    let s = named_surface(kept.park()?, input)?;
    let Some(d) = kept.project.designs.get(s.id) else {
        return err(format!(
            "The design has no picture on {}. The original is not shown flat. See it in the park with look and surface, and where a picture lands with grid.",
            s.name
        ));
    };
    let longest = whole(&input["width"]).unwrap_or(768) as f64;
    let (w, h) = exported(s);
    let mut made = Pixels::new(w, h, &d.compose(s, w, h)?);
    let [band_top, band_bottom] = s.band;
    if s.fill == Fill::Sky {
        let rows = (band_top * h as f32) as usize..((band_bottom * h as f32) as usize).clamp(1, h);
        made = Pixels {
            w,
            h: rows.len(),
            px: made.px[rows.start * w..rows.end * w].to_vec(),
        };
    }
    if s.facing == Facing::Mirrored {
        made.px.chunks_exact_mut(w).for_each(<[_]>::reverse);
    }
    let times = if s.fill == Fill::Tile { 2 } else { 1 };
    let ratio = if s.fill == Fill::Sky {
        4.0
    } else {
        s.size[0] as f64 / s.size[1] as f64
    };
    let one = [longest.min(longest * ratio), longest.min(longest / ratio)]
        .map(|v| (v / times as f64).round().max(1.0) as usize);
    let small = made.scaled(one[0], one[1]);
    let mut page = Pixels::plain(one[0] * times, one[1] * times, [0, 0, 0, 255]);
    if matches!(s.draw, Draw::Clear | Draw::Stencil) {
        // White shapes and holes both show on a grey board.
        for (i, p) in page.px.iter_mut().enumerate() {
            let (x, y) = (i % (one[0] * times), i / (one[0] * times));
            let v = if (x / 12 + y / 12) % 2 == 0 { 90 } else { 120 };
            *p = [v, v, v, 255];
        }
    }
    for i in 0..times * times {
        page.paste(&small, i % times * one[0], i / times * one[1]);
    }
    let mut mark = |area: [f32; 4], colour: [u8; 4]| {
        let [l, t, r, b] = area;
        let (l, r) = if s.facing == Facing::Mirrored {
            (1.0 - r, 1.0 - l)
        } else {
            (l, r)
        };
        let on = |v: f32, n: usize| ((v * n as f32) as usize).min(n - 1);
        let (l, r, t, b) = (on(l, one[0]), on(r, one[0]), on(t, one[1]), on(b, one[1]));
        for x in l..=r {
            for y in t..=b {
                if x < l + 2 || x + 2 > r || y < t + 2 || y + 2 > b {
                    page.px[y * one[0] * times + x] = colour;
                }
            }
        }
    };
    s.cues.iter().for_each(|c| mark(c.area, [255, 214, 0, 255]));
    s.keep_clear
        .iter()
        .for_each(|a| mark(*a, [235, 60, 50, 255]));
    let pictures = vec![(format!("{} flat", s.id), page)];
    let rows = desk.show(name, &pictures, false)?;
    let mut data = json!({"design": name, "surface": s.id, "pictures": rows});
    if times == 2 {
        data["shown"] =
            "Two copies across and two down. In the park the light and the haze also change it."
                .into();
    }
    let tips = tips(s, d)?;
    if !tips.is_empty() {
        data["tips"] = json!(tips);
    }
    Ok(Reply {
        data,
        pictures: pictures.into_iter().map(|(_, p)| p).collect(),
    })
}

// ---- Finishing ----------------------------------------------------------------------------------------------------
fn league_problem(kept: &Kept) -> Result<Option<&'static str>> {
    Ok(if !kept.changes.is_empty() {
        Some(
            "League games always use the original wall. Bring it back with set_wall and original, or keep this design for private offline games.",
        )
    } else if kept.park()?.minigame {
        Some("Toy Field is a minigame park and is not used in league games.")
    } else {
        None
    })
}

fn check_design(desk: &Desk, input: &Value, say: Say) -> Result<Reply> {
    let (name, kept) = named_design(desk, input)?;
    let p = kept.park()?;
    let (mut problems, mut advice) = (Vec::new(), Vec::new());
    // Surfaces with the same tip share one line.
    let mut same = BTreeMap::<String, Vec<&str>>::new();
    say("Reading the game", 0.1)?;
    let opened = desk.open()?;
    opened.game.sharing()?;
    let loaded = opened.park(p)?;
    for (id, d) in &kept.project.designs {
        let Some(s) = p.surface(id) else { continue };
        let (w, h) = loaded.pixels(s, s.texture)?;
        if let Err(e) = d.compose(s, w.min(256), h.min(256)) {
            problems.push(format!("{}: {}", s.name, e.message));
        }
        for t in tips(s, d)? {
            same.entry(t).or_default().push(s.name);
        }
    }
    advice.extend(
        same.into_iter()
            .map(|(t, names)| format!("{}: {t}", names.join("; "))),
    );
    if kept.project.designs.is_empty() && kept.changes.is_empty() {
        problems.push("The design changes nothing yet. Use set_surface or set_wall.".into());
    }
    if let Some(e) = p.edge {
        let mean = |id: &str| -> Result<Option<[f64; 3]>> {
            let Some((d, s)) = kept.project.designs.get(id).zip(p.surface(id)) else {
                return Ok(None);
            };
            let px = d.compose(s, 32, 32)?;
            let px = px.as_chunks::<4>().0;
            Ok(Some([0, 1, 2].map(|k| {
                px.iter().map(|p| p[k] as f64).sum::<f64>() / px.len() as f64
            })))
        };
        if let (Some(a), Some(b)) = (mean(e.grass)?, mean(e.dirt)?)
            && (0..3).map(|k| (a[k] - b[k]).abs()).sum::<f64>() < 60.0
        {
            advice.push("Grass and dirt have nearly the same colour, so the infield is hard to read. Make one clearly darker or different.".into());
        }
    }
    let mut wall_report = Value::Null;
    if !kept.changes.is_empty() {
        say("Checking the wall", 0.6)?;
        let wall = kept.wall()?;
        match wallcheck::build_files(|slot| opened.game.stadium(slot), wall, &kept.changes) {
            Ok(b) => {
                wall_report = passed(&b.report).into();
            }
            Err(e) => problems.push(format!("Wall: {}", e.message)),
        }
        let tall = stretch(wall, &kept.changes);
        if tall >= 1.3 {
            advice.push(format!("Wall: {}", tall_tip(tall)));
        }
    }
    let league = league_problem(&kept)?;
    if let Some(why) = league.filter(|_| yes(input, "for_league")) {
        problems.push(why.into());
    }
    let changed = || kept.project.designs.keys().filter_map(|id| p.surface(id));
    let others: std::collections::BTreeSet<_> = changed().flat_map(|s| elsewhere(p, s)).collect();
    let mut out = json!({
        "design": name, "ready": problems.is_empty(), "problems": problems, "tips": advice, "fits_a_league": league.is_none(),
        "surfaces_checked": kept.project.designs.len(),
    });
    if !wall_report.is_null() {
        out["wall"] = wall_report;
    }
    if !others.is_empty() {
        out["also_changes_in"] = json!(others);
    }
    Ok(out.into())
}

fn export_pack(desk: &Desk, input: &Value, say: Say) -> Result<Reply> {
    let (name, kept) = named_design(desk, input)?;
    if let Some(why) = league_problem(&kept)?.filter(|_| yes(input, "for_league")) {
        return err(format!("{why} Nothing was exported."));
    }
    let folder = text(input, "folder_name").unwrap_or(name);
    say("Drawing every picture at full size", 0.1)?;
    let opened = desk.open()?;
    let done = export::write(&opened.game, &kept.project, &desk.folder("packs")?, folder)?;
    let mut out = json!({
        "folder": done.folder, "pictures": done.pictures.len(),
        "use": "Copy the folder into Project Rio's texture packs and turn it on in the Texture Pack Manager. Each player needs the same pack to see it.",
    });
    let ours = export::from_originals(&kept.project)?;
    if !ours.is_empty() {
        out["made_from_originals"] = json!(ours);
        out["sharing"] = "These pictures are made from the game's own art, so the pack is for the person's own use.".into();
    }
    if !kept.changes.is_empty() {
        out["note"] = "The changed wall is not in the pack. It needs build_private_copy.".into();
    }
    Ok(out.into())
}

fn build_private_copy(desk: &Desk, input: &Value, say: Say) -> Result<Reply> {
    let (name, kept) = named_design(desk, input)?;
    if kept.changes.is_empty() {
        return err(
            "This design has the original wall, so no copy is needed. Pictures only need export_pack.",
        );
    }
    if !yes(input, "person_agreed") {
        return err(
            "Ask the person first: this writes about 1.5 GB, a second copy of their game. Then call again with person_agreed true.",
        );
    }
    let folder = text(input, "folder_name").unwrap_or(name);
    export::folder_name(folder)?;
    let game = desk.game_path()?;
    if !game.is_file() {
        return err(
            "A private copy needs the game as one .iso file. This program was started with an extracted folder.",
        );
    }
    let target = desk.folder("copies")?.join(folder);
    if std::fs::symlink_metadata(&target).is_ok() {
        return err(format!(
            "There is already a copy called \"{folder}\". Choose another folder_name. Nothing was changed."
        ));
    }
    let raw = walls::design(kept.wall()?, name, &kept.changes);
    copy::make(game, raw.as_bytes(), &target, say)?;
    Ok(json!({
        "folder": target, "game": target.join(copy::COPY), "private_copy": folder,
        "use": "Open the game file in Project Rio, offline only. Never share it, and keep it out of NetPlay, ranked and league games. Turn on the exported pack for the pictures.",
    })
    .into())
}

fn photograph_in_rio(desk: &Desk, input: &Value, say: Say) -> Result<Reply> {
    let (name, kept) = named_design(desk, input)?;
    let p = kept.park()?;
    let rio = desk.rio()?.to_path_buf();
    if !yes(input, "person_agreed") {
        return err(
            "Ask the person first: this opens Project Rio on their screen for about half a minute. Then call again with person_agreed true.",
        );
    }
    let night = yes(input, "night");
    if night && p.night.is_none() {
        return err(format!(
            "{} has no night version. Only Mario Stadium has one.",
            p.name
        ));
    }
    let wanted: Vec<&str> = match input["cameras"].as_array() {
        Some(a) => a.iter().filter_map(Value::as_str).collect(),
        None => vec!["home", "outfield", "left", "right"],
    };
    let shots: Vec<_> = live::views(p)
        .into_iter()
        .filter(|v| wanted.contains(&&*v.id))
        .collect();
    say("Drawing every picture at full size", 0.02)?;
    let opened = desk.open()?;
    let clean = opened.game.root().clone();
    let disc = match text(input, "private_copy") {
        Some(folder) => {
            export::folder_name(folder)?;
            let file = desk.folder("copies")?.join(folder).join(copy::COPY);
            match paths::real(&file) {
                Ok(f) if f.starts_with(desk.work()) && f.is_file() => f,
                _ => {
                    return err(format!(
                        "There is no copy called \"{folder}\" in the work folder. Make it with build_private_copy."
                    ));
                }
            }
        }
        None => clean.clone(),
    };
    let pack = if kept.project.designs.is_empty() {
        BTreeMap::new()
    } else {
        export::build(&opened.game, &kept.project)?
    };
    let mut visits = vec![("yours", disc, pack)];
    if yes(input, "compare") {
        visits.insert(0, ("original", clean, BTreeMap::new()));
    }
    let steps = visits.len() * (shots.len() + 2);
    let (mut done, mut pictures) = (0, Vec::new());
    for (whose, disc, pack) in visits {
        let job = live::Job {
            stadium: p.stadium,
            variant: night as usize,
            shots: shots.clone(),
            pack,
        };
        let mut stopped = None;
        let mut note = |m: &str| {
            done += 1;
            stopped = say(m, (0.05 + 0.95 * done as f64 / steps as f64).min(0.99)).err();
            stopped.is_none()
        };
        let made = live::photograph(&rio, &disc, &job, &desk.folder("pictures")?, &mut note);
        if let Some(e) = stopped {
            return Err(e);
        }
        for (shot, png) in shots.iter().zip(made?) {
            let (w, h, px) = picture(&png)?;
            pictures.push((
                format!("in Rio {} {whose}", shot.id),
                Pixels::new(w, h, &px),
            ));
        }
    }
    let rows = desk.show(name, &pictures, true)?;
    // The files keep the full size. The answer carries one sheet.
    let across = if pictures.len() == 1 { 1 } else { 2 };
    let (w, h) = (1536 / across, 1152 / across);
    let mut sheet = Pixels::plain(
        w * across,
        h * pictures.len().div_ceil(across),
        [12, 18, 30, 255],
    );
    for (i, (view, p)) in pictures.iter().enumerate() {
        let (x, y) = (i % across * w, i / across * h);
        sheet.paste(&p.scaled(w, h), x, y);
        draw::label(&mut sheet, view, x + 6, y + 6);
    }
    let mut data = json!({"design": name, "park": p.id, "night": night, "pictures": rows});
    if !kept.changes.is_empty() && input["private_copy"].is_null() {
        data["note"] =
            "These show the original wall. Name a private_copy to see the changed one.".into();
    }
    Ok(Reply {
        data,
        pictures: vec![sheet],
    })
}

fn open_in_window(desk: &Desk, input: &Value, _: Say) -> Result<Reply> {
    let (name, _) = named_design(desk, input)?;
    let (pictures, wall) = desk.paths(name)?;
    // Find a wrong game now, not in a window that closes at once.
    desk.open()?;
    let mut command = Command::new(std::env::current_exe()?);
    command
        .arg("--game")
        .arg(desk.game_path()?)
        .arg("--design")
        .arg(pictures);
    if let Some(wall) = wall {
        command.arg("--walls").arg(wall);
    }
    if let Ok(rio) = desk.rio() {
        command.arg("--rio").arg(rio);
    }
    command
        .arg("--until-closed")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    #[cfg(windows)]
    {
        // No extra console window.
        std::os::windows::process::CommandExt::creation_flags(&mut command, 0x0800_0000);
    }
    let mut child = command.spawn()?;
    let mut line = String::new();
    if let Some(out) = child.stdout.take() {
        BufReader::new(out).read_line(&mut line)?;
    }
    let Some(url) = line.split_whitespace().find(|w| w.starts_with("http://")) else {
        let _ = child.kill();
        let _ = child.wait();
        return err("The editor window did not start.");
    };
    Ok(json!({
        "url": url, "process": child.id(),
        "note": "The editor is open in the person's browser. It closes by itself about two hours after its page is closed. The address works on this computer only.",
    })
    .into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    #[test]
    fn the_edge_lists_name_real_surfaces() {
        let known: Vec<_> = crate::catalog::PARKS
            .iter()
            .flat_map(|p| p.surfaces)
            .filter(|s| s.fill != Fill::Place)
            .map(|s| s.id)
            .collect();
        assert!(
            FREE_SIDES
                .iter()
                .chain(ONE_HIGH)
                .all(|id| known.contains(id))
        );
        for s in crate::catalog::PARKS.iter().flat_map(|p| p.surfaces) {
            let png = test_picture(s).unwrap();
            new_picture(s, &png)
                .compose(s, 64, 64)
                .unwrap_or_else(|e| panic!("{}: {}", s.id, e.message));
        }
    }

    /// Two edges meet where a triangle runs across them, or where two pieces lie side by side with one of the edges each.
    #[test]
    #[ignore = "needs MSSB_DISC"]
    fn the_edges_meet_where_the_lists_say() {
        let game = crate::game::Game::open(std::path::Path::new(
            &std::env::var_os("MSSB_DISC").expect("set MSSB_DISC"),
        ))
        .unwrap();
        for p in &crate::catalog::PARKS {
            let loaded = game.park(p).unwrap();
            for s in p.surfaces.iter().filter(|s| s.fill != Fill::Place) {
                let (mut all, mut found) = (0, [0; 2]);
                for texture in std::iter::once(s.texture).chain(s.twins.iter().map(|t| t.texture)) {
                    let mut places = [HashMap::new(), HashMap::new()];
                    for b in &loaded.version(s.variant).unwrap().batches {
                        for (i, _) in b
                            .layers
                            .iter()
                            .enumerate()
                            .filter(|(_, l)| l.texture == texture)
                        {
                            for (uv, at) in b.uv[i]
                                .as_chunks::<3>()
                                .0
                                .iter()
                                .zip(b.position.as_chunks::<3>().0)
                            {
                                all += 1;
                                for k in 0..2 {
                                    let low = uv.iter().map(|t| t[k]).fold(f32::INFINITY, f32::min);
                                    let high =
                                        uv.iter().map(|t| t[k]).fold(f32::NEG_INFINITY, f32::max);
                                    found[k] +=
                                        ((low + 0.02).floor() < (high - 0.02).floor()) as usize;
                                    for (t, q) in uv.iter().zip(at) {
                                        let edge = t[k].round();
                                        if (t[k] - edge).abs() < 0.03 && high - low > 0.05 {
                                            let place = q.map(|v| (v * 20.0).round() as i32);
                                            let sides = places[k].entry(place).or_insert(0u8);
                                            *sides |= if (low + high) / 2.0 > edge { 1 } else { 2 };
                                            found[k] += (*sides == 3) as usize;
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
                // A triangle or two in hundreds is out of sight.
                assert_eq!(
                    found.map(|n| n * 80 > all),
                    meets(s),
                    "{} {found:?} of {all}",
                    s.id
                );
            }
        }
    }
}
