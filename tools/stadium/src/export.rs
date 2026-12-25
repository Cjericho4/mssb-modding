//! Writes a new texture-pack folder, all or nothing.
use crate::{
    catalog::{Edge, Surface},
    design::{self, Design, Layout, Project},
    game::{Game, Loaded, file_name},
    paths,
};
use mssb_clone_core::{Error, Result, custom_textures::rgba_png};
use serde::Serialize;
use std::{
    collections::BTreeMap,
    fs,
    io::Write,
    path::{Path, PathBuf},
};
use xxhash_rust::xxh64::xxh64;

fn err<T>(message: impl Into<String>) -> Result<T> {
    Err(Error::new(message.into()))
}

/// Name of the record written beside the pictures. Rio ignores it.
pub const RECORD: &str = "park-design.json";

/// Another pack that replaces the same picture.
#[derive(Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub struct Conflict {
    /// Surface name.
    pub surface: String,
    /// File in the other pack, relative to the checked folder.
    pub file: String,
}

fn surfaces(project: &Project) -> Result<Vec<(&'static Surface, &Design)>> {
    let park = project.park()?;
    if project.designs.is_empty() {
        return err("Add a picture to at least one surface first.");
    }
    project
        .designs
        .iter()
        .map(|(id, d)| {
            park.surface(id)
                .map(|s| (s, d))
                .ok_or_else(|| Error::new("Unknown surface.".into()))
        })
        .collect()
}

/// Rio's file name for a picture, or for one of its smaller versions.
fn level_name(key: &str, level: usize) -> String {
    match level {
        0 => format!("{key}.png"),
        n => format!("{key}_mip{n}.png"),
    }
}

/// A texture name with its picture and smaller versions, largest first.
pub type Levels = (&'static str, Vec<Vec<u8>>);

/// A design and the surface it is on.
pub type Side<'a> = Option<(&'a Design, &'static Surface)>;

/// The user's grass and dirt beside the strip. An original without changes does not count.
pub fn sides<'a>(loaded: &Loaded, project: &'a Project, e: Edge) -> Result<(Side<'a>, Side<'a>)> {
    let side = |id: &str| -> Result<Side<'a>> {
        match project.designs.get(id).zip(loaded.park.surface(id)) {
            Some((d, s)) if !loaded.untouched(s, d)? => Ok(Some((d, s))),
            _ => Ok(None),
        }
    };
    Ok((side(e.grass)?, side(e.dirt)?))
}

/// The strip between grass and dirt, when either of them has changed.
pub fn edge(loaded: &Loaded, project: &Project) -> Result<Option<Levels>> {
    let Some(e) = loaded.park.edge else {
        return Ok(None);
    };
    let (grass, dirt) = sides(loaded, project, e)?;
    if grass.is_none() && dirt.is_none() {
        return Ok(None);
    }
    let t = &loaded.day.scene.images[e.strip.texture].t;
    let (w, h) = (t.w * e.scale, t.h * e.scale);
    let px = design::edge(grass, dirt, e.strip.size, w, h)?;
    Ok(Some((
        e.strip.key,
        design::chain(px, w, h, e.strip.key.contains("_m_"))?,
    )))
}

/// Build every file in memory after checking the disc again.
pub fn build(game: &Game, project: &Project) -> Result<BTreeMap<String, Vec<u8>>> {
    let chosen = surfaces(project)?;
    let loaded = game.park(project.park()?)?;
    game.sharing()?;
    let mut files = BTreeMap::new();
    let mut record = Vec::new();
    for (s, d) in chosen {
        if loaded.untouched(s, d)? {
            continue;
        }
        let mut written = Vec::new();
        let main = std::iter::once((s.texture, s.key, s.size));
        for (texture, key, size) in main.chain(s.twins.iter().map(|t| (t.texture, t.key, t.size))) {
            let p = loaded.finished(s, d, texture, size)?;
            let levels = design::chain(p.px, p.w, p.h, key.contains("_m_"))?;
            for (i, png) in levels.into_iter().enumerate() {
                written.push((level_name(key, i), png));
            }
        }
        // A second picture of the original art belongs to the original's layout.
        let blank = if d.layout.is_some() { &[] } else { s.blank };
        record.push(serde_json::json!({
            "surface": s.id, "name": s.name, "file": written[0].0, "xxh64": format!("{:016x}", xxh64(&written[0].1, 0)),
            "alsoWrites": written[1..].iter().map(|(f, _)| f).collect::<Vec<_>>(),
            "blanked": blank.iter().map(|b| format!("{}.png", b.key)).collect::<Vec<_>>(),
            "madeFromOriginal": d.layout == Some(Layout::Original),
            "alsoChanges": s.files.iter().filter(|f| **f != loaded.park.name).collect::<Vec<_>>(),
        }));
        for (file, png) in written {
            if files.insert(file, png).is_some() {
                return err("Two designs would replace the same picture.");
            }
        }
        for b in blank {
            // Black adds no light, so the leftover original art disappears. Rio warns about
            // replacements whose size is not a whole multiple, so this one keeps the native size.
            let t = &loaded.version(s.variant)?.scene.images[b.texture].t;
            let black = rgba_png(t.w, t.h, &[0, 0, 0, 255].repeat(t.w * t.h))?;
            if files.insert(format!("{}.png", b.key), black).is_some() {
                return err("Two designs would replace the same picture.");
            }
        }
    }
    if files.is_empty() {
        return err(
            "Every picture here is still the unchanged original, so there is nothing to export. Change one first.",
        );
    }
    if let Some((key, levels)) = edge(&loaded, project)? {
        for (i, png) in levels.into_iter().enumerate() {
            files.insert(level_name(key, i), png);
        }
    }
    let record = serde_json::json!({
        "format": "mssb-park-pack", "version": 1, "name": project.name, "park": loaded.park.name,
        "game": "GYQE01 revision 0", "surfaces": record,
        "design": format!("{:016x}", xxh64(project.json()?.as_bytes(), 0)),
    });
    let mut text = serde_json::to_string_pretty(&record).map_err(|e| Error::new(e.to_string()))?;
    text.push('\n');
    files.insert(RECORD.into(), text.into_bytes());
    Ok(files)
}

/// Accept only names that work on Windows, Mac and Linux.
pub fn folder_name(name: &str) -> Result<()> {
    let plain = |c: char| c.is_ascii_alphanumeric() || " -_".contains(c);
    if name.is_empty() || name.len() > 60 || name.trim() != name || !name.chars().all(plain) {
        return err(
            "Name the folder with up to 60 letters, numbers, spaces, dashes or underscores.",
        );
    }
    // Windows cannot open these names, and packs are shared between computers.
    let upper = name.to_ascii_uppercase();
    let port = |p: &str| {
        upper
            .strip_prefix(p)
            .is_some_and(|n| n.len() == 1 && n.as_bytes()[0].is_ascii_digit())
    };
    if ["CON", "PRN", "AUX", "NUL"].contains(&upper.as_str()) || port("COM") || port("LPT") {
        return err(format!(
            "Windows reserves the name \"{name}\". Choose another folder name."
        ));
    }
    Ok(())
}

/// A finished export.
#[derive(Debug, Serialize)]
pub struct Written {
    /// The new pack folder.
    pub folder: PathBuf,
    /// Every picture Rio will replace, by file name.
    pub pictures: Vec<String>,
}

fn taken<T>(target: &Path) -> Result<T> {
    let name = target.file_name().unwrap_or_default().to_string_lossy();
    err(format!(
        "\"{name}\" already exists there. Choose a new name. Nothing was changed."
    ))
}

/// Check where a new folder should go, and that its name is free. The parent and the new folder.
fn spot(game: &Game, parent: &Path, name: &str) -> Result<(PathBuf, PathBuf)> {
    folder_name(name)?;
    let Ok(parent) = paths::real(parent) else {
        return err("Choose an existing folder to export into.");
    };
    if !parent.is_dir() {
        return err("Choose an existing folder to export into.");
    }
    let root = paths::real(game.root())?;
    if root.is_dir() && parent.starts_with(&root) {
        return err("Choose a folder outside your game.");
    }
    let target = parent.join(name);
    if fs::symlink_metadata(&target).is_ok() {
        return taken(&target);
    }
    Ok((parent, target))
}

/// Names of the surfaces whose picture was made from the game's own art.
pub fn from_originals(project: &Project) -> Result<Vec<&'static str>> {
    let park = project.park()?;
    let ours = project
        .designs
        .iter()
        .filter(|(_, d)| d.layout == Some(Layout::Original));
    Ok(ours
        .filter_map(|(id, _)| Some(park.surface(id)?.name))
        .collect())
}

/// Save pictures for editing into the new folder `parent/name`: the originals of the chosen surfaces, or with a design
/// its finished pictures.
pub fn save_pictures(
    game: &Game,
    loaded: &Loaded,
    chosen: &[&Surface],
    project: Option<&Project>,
    parent: &Path,
    name: &str,
) -> Result<Written> {
    let (parent, target) = spot(game, parent, name)?;
    let mut files = BTreeMap::new();
    for s in chosen {
        let d = match project {
            Some(p) => match p.designs.get(s.id) {
                Some(d) => Some(d),
                None => continue,
            },
            None => None,
        };
        files.insert(file_name(s, d), loaded.to_edit(s, d)?.png()?);
    }
    if files.is_empty() {
        return err("There is no picture to save.");
    }
    place(&parent, &target, &files)?;
    Ok(Written {
        folder: target,
        pictures: files.into_keys().collect(),
    })
}

/// Create `parent/name` with the finished pack. An existing name is never touched, and a failure
/// leaves nothing behind.
pub fn write(game: &Game, project: &Project, parent: &Path, name: &str) -> Result<Written> {
    let (parent, target) = spot(game, parent, name)?;
    let files = build(game, project)?;
    place(&parent, &target, &files)?;
    let pictures = files.into_keys().filter(|f| f != RECORD).collect();
    Ok(Written {
        folder: target,
        pictures,
    })
}

/// Put finished files into a new folder, all or nothing.
fn place(parent: &Path, target: &Path, files: &BTreeMap<String, Vec<u8>>) -> Result<()> {
    // Removed automatically unless the rename below succeeds.
    let stage = tempfile::Builder::new()
        .prefix(".park-export-")
        .tempdir_in(parent)?;
    let inner = stage.path().join("pack");
    fs::create_dir(&inner)?;
    for (file, bytes) in files {
        let path = inner.join(file);
        let mut f = fs::File::create_new(&path)?;
        f.write_all(bytes)?;
        f.sync_all()?;
        if fs::read(&path)? != *bytes {
            return err("The export could not be verified. Nothing was changed.");
        }
    }
    // Claim the name first: this fails if anything appeared there, even an empty folder.
    if fs::create_dir(target).is_err() {
        return taken(target);
    }
    #[cfg(windows)]
    fs::remove_dir(target)?;
    if let Err(e) = fs::rename(&inner, target) {
        let _ = fs::remove_dir(target);
        return Err(e.into());
    }
    Ok(())
}

/// Look through other packs for files that would compete with this design. Read-only.
pub fn conflicts(project: &Project, folder: &Path) -> Result<Vec<Conflict>> {
    let chosen = surfaces(project)?;
    if !folder.is_dir() {
        return err("Choose an existing folder of texture packs.");
    }
    let mut found = Vec::new();
    let mut pending = vec![folder.to_path_buf()];
    let mut seen = 0;
    while let Some(dir) = pending.pop() {
        for entry in fs::read_dir(&dir)? {
            let entry = entry?;
            seen += 1;
            if seen > 200_000 {
                return err("That folder is too large. Choose the texture pack folder itself.");
            }
            let kind = entry.file_type()?;
            if kind.is_dir() {
                pending.push(entry.path());
                continue;
            }
            let file = entry.file_name().to_string_lossy().into_owned();
            let Some((stem, ext)) = file.rsplit_once('.') else {
                continue;
            };
            if !["png", "dds"].contains(&ext.to_ascii_lowercase().as_str()) {
                continue;
            }
            for (s, _) in &chosen {
                if s.keys().any(|k| replaces(stem, k)) {
                    let path = entry.path();
                    let shown = path
                        .strip_prefix(folder)
                        .unwrap_or(&path)
                        .to_string_lossy()
                        .replace('\\', "/");
                    found.push(Conflict {
                        surface: s.name.into(),
                        file: shown,
                    });
                }
            }
        }
    }
    found.sort();
    Ok(found)
}

/// Rio's lookup: the exact name, or `$` in place of the palette or the picture hash. `_arb` is dropped.
fn replaces(stem: &str, key: &str) -> bool {
    let stem = match stem.rfind("_arb") {
        Some(i) => format!("{}{}", &stem[..i], &stem[i + 4..]),
        None => stem.to_owned(),
    };
    let parts: Vec<&str> = key.split('_').collect();
    let wild = |i: usize| {
        let mut p = parts.clone();
        p[i] = "$";
        p.join("_")
    };
    // Rio tries the palette wildcard even for pictures without a palette.
    let palette = if parts.len() == 5 {
        wild(3)
    } else {
        format!("{}_$_{}", parts[..3].join("_"), parts[3])
    };
    stem == key || stem == palette || stem == wild(2)
}

#[cfg(test)]
mod tests {
    use super::replaces;

    #[test]
    fn rio_lookup_names() {
        let two = "tex1_512x64_176cbb167ce85bca_e15a9993b3190065_8";
        for name in [
            two,
            "tex1_512x64_176cbb167ce85bca_e15a9993b3190065_8_arb",
            "tex1_512x64_176cbb167ce85bca_$_8",
            "tex1_512x64_$_e15a9993b3190065_8",
        ] {
            assert!(replaces(name, two), "{name}");
        }
        for name in [
            "tex1_512x64_176cbb167ce85bca_8",
            "tex1_512x64_176cbb167ce85bca_e15a9993b3190065_8_mip1",
            "x",
        ] {
            assert!(!replaces(name, two), "{name}");
        }
        let one = "tex1_256x256_b35406c706b32cc5_0";
        assert!(replaces("tex1_256x256_$_0", one));
        assert!(replaces("tex1_256x256_b35406c706b32cc5_$_0", one));
    }
}
