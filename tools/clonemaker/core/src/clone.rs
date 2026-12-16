//! Assemble a complete clone patch using the reference's resource ordering and log messages.
use crate::anims;
use crate::asset_verification::{self, Fingerprint, REL_NAMES, SlotAssets};
use crate::binary::*;
use crate::challenge_catalog::{Catalog, Choice};
use crate::colour::{Recolour, source_regions};
use crate::constants::*;
use crate::custom_textures;
use crate::disc::{Disc, open_disc, preflight, write_iso};
use crate::lzss;
use crate::menu::*;
use crate::sound::*;
use crate::stats::{self, Overrides};
use crate::texture::Gpc;
use crate::{Error, Result, align};
use std::collections::BTreeMap;
use std::fs::{self, OpenOptions};
use std::io::{Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

/// CLI patch options; the window's job adapter uses the same patch path.
#[derive(Clone, Debug)]
pub struct CloneArgs {
    /// Original clean extracted game or ISO.
    pub disc: PathBuf,
    /// Destination extraction to create.
    pub out: PathBuf,
    /// Character name or numeric charID.
    pub source: String,
    /// Repeatable SLOT[:RECOLOUR] specifications, empty for the four Toad defaults.
    pub slots: Vec<String>,
    /// Optional ISO destination.
    pub iso: Option<PathBuf>,
    /// Keep uncoloured source bodies in matches.
    pub no_aram_overlay: bool,
    /// Copy source menu art, HUD and announcer identity.
    pub ui_source: bool,
    /// Name-box colour ("colour word") of the donors on the roster screen.
    pub colour_word: ColourWord,
    /// Force the appendix path for menu resources (differential test option).
    pub relocate_menu_art: bool,
    /// Preserve donor stats.
    pub no_stats: bool,
    /// Per-donor stat values applied after choosing the source or donor baseline.
    pub stats: BTreeMap<usize, Overrides>,
    /// Preserve donor gameplay tables.
    pub no_gameplay: bool,
    /// Replace an existing output extraction.
    pub force: bool,
    /// Compute and log edits without writing.
    pub dry_run: bool,
    /// Painted texture folders by donor slot (`custom_textures`), empty for recolours only.
    pub textures: Vec<(usize, PathBuf)>,
    /// Fitted uniforms by donor slot.
    pub jerseys: BTreeMap<usize, crate::jersey::Jersey>,
    /// "Animations from" by donor slot (#9, `anims`): the charID whose ANIM banks that clone
    /// plays; slots not listed play the source's.
    pub anims: Vec<(usize, usize)>,
    /// Clones of several characters (#18) by donor slot: the charID that clone copies; slots not
    /// listed copy `source`.
    pub from: Vec<(usize, usize)>,
}
/// `--colour-word`: what the roster screen's coloured name box shows for a donor slot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ColourWord {
    /// The colour nearest the clone's recolour hue (the donor's own without a hue).
    Clone,
    /// The donor's retail colour.
    Donor,
    /// The plain box (the frozen Python reference's default).
    None,
}
impl Default for CloneArgs {
    fn default() -> Self {
        Self {
            disc: PathBuf::new(),
            out: PathBuf::new(),
            source: "mario".into(),
            slots: Vec::new(),
            iso: None,
            no_aram_overlay: false,
            ui_source: true,
            colour_word: ColourWord::Clone,
            relocate_menu_art: false,
            no_stats: false,
            stats: BTreeMap::new(),
            no_gameplay: false,
            force: false,
            dry_run: false,
            textures: Vec::new(),
            jerseys: BTreeMap::new(),
            anims: Vec::new(),
            from: Vec::new(),
        }
    }
}
/// A completed patch's selected characters and output locations.
#[derive(Debug, serde::Serialize)]
pub struct CloneResult {
    /// Source charID.
    pub source: usize,
    /// Donor charIDs and their original recolour spec strings.
    pub slots: Vec<(usize, String)>,
    /// Destination extracted disc folder.
    pub out: PathBuf,
    /// Written ISO, or none for a dry run or folder-only patch.
    pub iso: Option<PathBuf>,
    /// Whether files were deliberately left unwritten.
    pub dry_run: bool,
}
/// A cancellable overall progress callback for the window.
pub type PatchProgress<'a> = dyn FnMut(f64, &str) -> Result<()> + 'a;
fn stage(progress: &mut Option<&mut PatchProgress<'_>>, fraction: f64, label: &str) -> Result<()> {
    if let Some(step) = progress {
        step(fraction, label)?;
    }
    Ok(())
}
fn norm_name(s: &str) -> String {
    s.to_lowercase()
        .chars()
        .filter(|c| c.is_alphanumeric())
        .collect()
}
/// Parse the patcher's character IDs and punctuation-insensitive character names.
pub fn parse_char(s: &str) -> Result<usize> {
    let s = s.trim();
    if !s.is_empty() && s.chars().all(|c| c.is_ascii_digit()) {
        let v = s
            .parse::<usize>()
            .map_err(|_| Error::new(format!("character id out of range: {s}")))?;
        if v >= 54 {
            return Err(Error::new(format!("character id out of range: {v}")));
        }
        return Ok(v);
    }
    let key = norm_name(s);
    CHAR_NAMES
        .iter()
        .position(|n| norm_name(n) == key)
        .ok_or_else(|| Error::new(format!("unknown character '{s}' (use --list-slots)")))
}
fn parse_slot(s: &str) -> Result<(usize, Recolour)> {
    let (slot, rc) = s.split_once(':').unwrap_or((s, ""));
    Ok((
        parse_char(slot)?,
        Recolour::new(if rc.is_empty() { "hue=blue" } else { rc })?,
    ))
}
/// The donor slots of `--slot` specifications (the four Toad defaults when there are none).
pub fn donor_slots(slots: &[String]) -> Result<Vec<usize>> {
    if slots.is_empty() {
        return Ok(vec![29, 30, 31, 32]);
    }
    slots
        .iter()
        .map(|s| parse_char(s.split_once(':').map_or(s.as_str(), |p| p.0)))
        .collect()
}
/// "A, B := Mario's; C := Luigi's": the clones grouped by the character they copy.
fn assign(clones: &[(usize, Recolour)], srcs: &[usize], sources: &[usize]) -> String {
    sources
        .iter()
        .filter(|c| srcs.contains(c))
        .map(|c| {
            let group: Vec<_> = clones
                .iter()
                .zip(srcs)
                .filter(|(_, s)| *s == c)
                .map(|((s, _), _)| CHAR_NAMES[*s])
                .collect();
            format!("{} := {}'s", group.join(", "), CHAR_NAMES[*c])
        })
        .collect::<Vec<_>>()
        .join("; ")
}
/// One cloned character's files, read before any table is changed.
struct Source {
    c: usize,
    case: u32,
    tracks: [Gpc; 2],
    body: Gpc,
}
fn ids(clones: &[(usize, Recolour)]) -> Vec<usize> {
    clones.iter().map(|p| p.0).collect()
}
fn copy_tree(
    src: &Path,
    dst: &Path,
    done: &mut u64,
    total: u64,
    progress: &mut Option<&mut PatchProgress<'_>>,
) -> Result<()> {
    fs::create_dir(dst)?;
    for item in fs::read_dir(src)? {
        let item = item?;
        let from = item.path();
        let to = dst.join(item.file_name());
        if from.is_dir() {
            copy_tree(&from, &to, done, total, progress)?;
        } else {
            fs::copy(&from, &to)?;
            *done += fs::metadata(&to)?.len();
            stage(
                progress,
                0.45 * *done as f64 / total.max(1) as f64,
                "Copying the game",
            )?;
        }
    }
    Ok(())
}
fn tree_size(src: &Path) -> Result<u64> {
    let mut n = 0;
    for item in fs::read_dir(src)? {
        let p = item?.path();
        n += if p.is_dir() {
            tree_size(&p)?
        } else {
            fs::metadata(p)?.len()
        };
    }
    Ok(n)
}
fn prepare_output(out: &Path, force: bool) -> Result<()> {
    if out.exists() {
        if !force {
            return Err(Error::new(format!(
                "{} exists; use --force to overwrite it (or delete it to start over)",
                out.display()
            )));
        }
        fs::remove_dir_all(out)?;
    }
    Ok(())
}
struct Appendix {
    start: usize,
    cursor: usize,
    chunks: Vec<(usize, Vec<u8>)>,
}
impl Appendix {
    fn place(&mut self, b: Vec<u8>, al: usize) -> usize {
        self.cursor = align(self.cursor, al);
        let off = self.cursor;
        self.cursor += b.len();
        self.chunks.push((off, b));
        off
    }
}
fn compress_checked(data: &[u8], optimal: bool, label: &str) -> Result<Vec<u8>> {
    let comp = if optimal {
        lzss::compress_optimal(data, 11, 4, 256)?
    } else {
        lzss::compress(data, 11, 4, 48)?
    };
    if lzss::decompress(&comp, data.len(), 11, 4)?.0 != data {
        return Err(Error::new(format!(
            "internal error: LZSS round trip failed{label}"
        )));
    }
    Ok(comp)
}
fn load_menu(disc: &Disc, dol: &Dol, addr: u32) -> Result<(Vec<u8>, Descriptor)> {
    let d = dol.desc(addr, 0)?;
    if d.0[0] != 0x40b || d.0[1] & 0x40000000 == 0 {
        return Err(Error::new(format!(
            "main.dol: descriptor at {addr:08X} is not an LZSS file"
        )));
    }
    Ok((disc.load("ZZZZ.dat", d, 0)?, d))
}
struct Move {
    label: &'static str,
    counts: [usize; 3],
    old: Descriptor,
    new: Descriptor,
}
fn output_result(args: &CloneArgs, c: usize, clones: &[(usize, Recolour)]) -> CloneResult {
    CloneResult {
        source: c,
        slots: clones.iter().map(|(s, rc)| (*s, rc.spec.clone())).collect(),
        out: args.out.clone(),
        iso: if args.dry_run { None } else { args.iso.clone() },
        dry_run: args.dry_run,
    }
}
/// Patch a clean game into a new extraction, optionally writing an ISO; never mutate the input.
pub fn clone(
    args: &CloneArgs,
    log: &mut dyn FnMut(&str),
    mut progress: Option<&mut PatchProgress<'_>>,
) -> Result<CloneResult> {
    // Protect both aliases and output paths nested inside the original extraction.
    let input = absolute_path(&args.disc)?;
    let output = absolute_path(&args.out)?;
    if input.starts_with(&output) || (input.is_dir() && output.starts_with(&input)) {
        return Err(Error::new(
            "--out must be a different folder from --disc".into(),
        ));
    }
    if let Some(iso) = &args.iso {
        let iso = absolute_path(iso)?;
        if iso == input || (input.is_dir() && iso.starts_with(&input)) {
            return Err(Error::new(
                "--iso must not replace or modify the original disc".into(),
            ));
        }
    }
    if !args.stats.is_empty() {
        let slots = donor_slots(&args.slots)?;
        stats::validate_slots(&slots, &args.stats)?;
    }
    let from_iso = args.disc.is_file();
    let mut temp = None;
    let src_disc = if from_iso && args.dry_run {
        let t = tempfile::tempdir()?;
        let d = open_disc(&args.disc, &t.path().join("disc"), log, None)?;
        temp = Some(t);
        d
    } else if from_iso {
        prepare_output(&args.out, args.force)?;
        let mut step = |done: u64, total: u64| {
            stage(
                &mut progress,
                0.45 * done as f64 / total.max(1) as f64,
                "Unpacking the game",
            )
        };
        open_disc(&args.disc, &args.out, log, Some(&mut step))?
    } else {
        Disc::folder(&args.disc)?
    };
    preflight(&src_disc, &Dol::new(src_disc.system("main.dol")?)?, log)?;
    let disc = if args.dry_run {
        log("DRY RUN: nothing will be written");
        src_disc
    } else if from_iso {
        src_disc
    } else {
        prepare_output(&args.out, args.force)?;
        log(&format!(
            "copying {} -> {} (this includes the 450 MB ZZZZ.dat)",
            src_disc.root.display(),
            args.out.display()
        ));
        let total = tree_size(&src_disc.root)?;
        copy_tree(&src_disc.root, &args.out, &mut 0, total, &mut progress)?;
        Disc::folder(&args.out)?
    };
    let mut dol = Dol::new(disc.system("main.dol")?)?;
    let c = parse_char(&args.source)?;
    let mut clones = if args.slots.is_empty() {
        [
            (29, "hue=blue"),
            (30, "hue=green"),
            (31, "hue=purple"),
            (32, "hue=yellow"),
        ]
        .iter()
        .map(|(s, rc)| Ok((*s, Recolour::new(rc)?)))
        .collect::<Result<Vec<_>>>()?
    } else {
        args.slots
            .iter()
            .map(|s| parse_slot(s))
            .collect::<Result<_>>()?
    };
    let slots = ids(&clones);
    if slots.iter().collect::<std::collections::HashSet<_>>().len() != slots.len() {
        return Err(Error::new("duplicate donor slot".into()));
    }
    for (i, (slot, _)) in args.from.iter().enumerate() {
        if !slots.contains(slot) {
            return Err(Error::new(format!(
                "--from {slot}: slot {slot} ({}) is not one of the clones",
                CHAR_NAMES[*slot]
            )));
        }
        if args.from[..i].iter().any(|(s, _)| s == slot) {
            return Err(Error::new(format!("--from {slot} was given twice")));
        }
    }
    // The character each clone copies, and the cloned characters in order of first use.
    let srcs: Vec<usize> = slots
        .iter()
        .map(|s| args.from.iter().find(|(f, _)| f == s).map_or(c, |p| p.1))
        .collect();
    let mut sources: Vec<usize> = Vec::new();
    for s in &srcs {
        if !sources.contains(s) {
            sources.push(*s);
        }
    }
    // Load-bearing: every source row read below (DOL, game.rel, stats) is still the clean one.
    if let Some(s) = slots.iter().find(|s| sources.contains(s)) {
        return Err(Error::new(if sources.len() == 1 {
            "the source cannot be one of its own donors".into()
        } else {
            format!(
                "{} is cloned, so it cannot also be a donor slot",
                CHAR_NAMES[*s]
            )
        }));
    }
    let mut table = disc.read("ZZZZ.dat", stats::OFFSET, stats::SIZE)?;
    stats::patch(&mut table, &slots, &srcs, !args.no_stats, &args.stats)?;
    let stat_table = (!args.no_stats || !args.stats.is_empty()).then_some(table);
    let use_overlay = !args.no_aram_overlay;
    for (slot, kit) in &args.jerseys {
        let index = slots
            .iter()
            .position(|s| s == slot)
            .filter(|_| use_overlay)
            .ok_or_else(|| {
                Error::new("A fitted jersey requires a donor with private ARAM storage.".into())
            })?;
        kit.validate_for(srcs[index], args.textures.iter().any(|(s, _)| s == slot))?;
    }
    let default_case = dol.u32(ADDR_JUMPTABLE)?;
    let case_of = |c: usize| -> Result<u32> {
        if c < 48 {
            dol.u32(ADDR_JUMPTABLE + c as u32 * 4)
        } else {
            Ok(default_case)
        }
    };
    for (s, _) in &clones {
        if use_overlay && dol.private_entry(*s)?.is_none() {
            return Err(Error::new(format!(
                "slot {s} ({}) shares its ARAM body with other slots; pick a colour variant (Toads 29-32, Shy Guys 44-47, ...) or a stand-alone character, or use --no-aram-overlay",
                CHAR_NAMES[*s]
            )));
        }
    }
    for (slot, _) in &args.textures {
        if !slots.contains(slot) {
            return Err(Error::new(format!(
                "--textures {slot}: slot {slot} ({}) is not one of the clones",
                CHAR_NAMES[*slot]
            )));
        }
    }
    for (slot, _) in &args.anims {
        if !slots.contains(slot) {
            return Err(Error::new(format!(
                "animations for {} were given, but it is not one of the clone slots",
                crate::api::pretty_name(*slot)
            )));
        }
    }
    stage(&mut progress, 0.45, "Patching")?;
    let mut loaded: std::collections::HashMap<usize, Source> = std::collections::HashMap::new();
    for &c in &sources {
        log(&format!("source: {c} {}", CHAR_NAMES[c]));
        let src_tracks = [
            Gpc::new(disc.load_subfile(&dol, c * 19)?)?,
            Gpc::new(disc.load_subfile(&dol, c * 19 + 1)?)?,
        ];
        let src_body = Gpc::new(disc.effective_body(&dol, c)?)?;
        for g in [&src_tracks[0], &src_tracks[1], &src_body] {
            g.check()?;
        }
        log(&format!(
            "  track0 {} B, track1 {} B, ARAM body {} B, texture archive {} B ({} textures)",
            src_tracks[0].data.len(),
            src_tracks[1].data.len(),
            src_body.data.len(),
            src_body.archive_bytes().len(),
            src_body.textures.len()
        ));
        let regions = source_regions(&disc, &dol, c, &src_body)?;
        log(&format!(
            "  colour regions: {}",
            regions
                .iter()
                .enumerate()
                .map(|(i, r)| format!(
                    "{i} {}{}",
                    r.name,
                    if r.default { " (default)" } else { "" }
                ))
                .collect::<Vec<_>>()
                .join("; ")
        ));
        for ((_, rc), _) in clones.iter_mut().zip(&srcs).filter(|(_, s)| **s == c) {
            rc.resolve(&regions)?;
        }
        loaded.insert(
            c,
            Source {
                c,
                case: case_of(c)?,
                tracks: src_tracks,
                body: src_body,
            },
        );
    }
    let group = |c: usize| -> Vec<usize> {
        slots
            .iter()
            .zip(&srcs)
            .filter(|(_, s)| **s == c)
            .map(|(s, _)| *s)
            .collect()
    };
    let mut painted = std::collections::HashMap::new();
    for &c in &sources {
        let mine = group(c);
        let folders: Vec<_> = args
            .textures
            .iter()
            .filter(|(s, _)| mine.contains(s))
            .cloned()
            .collect();
        painted.extend(custom_textures::load_for_clones(
            &folders,
            &loaded[&c].body,
            c,
            &mine,
            log,
        )?);
    }
    // Before any descriptor changes: the check, and the copies below, read the clean tables (an
    // "Animations from" character can itself be a clone slot whose rows get replaced).
    let clean = dol.clone();
    crate::goomba::patch(&mut dol, &slots, &srcs, args.ui_source)?;
    let mut rigs = anims::Rigs::default();
    let mut anim_plan = Vec::new();
    for &c in &sources {
        let mine = group(c);
        let wanted: Vec<_> = args
            .anims
            .iter()
            .filter(|(s, _)| mine.contains(s))
            .copied()
            .collect();
        anim_plan.extend(anims::plan(&mut rigs, &disc, &dol, c, &mine, &wanted)?);
    }
    let plan_of = |s: usize| anim_plan.iter().find(|p| p.slot == s).unwrap();
    let choices: Vec<_> = slots
        .iter()
        .zip(&srcs)
        .map(|(&slot, &body)| Choice {
            slot,
            body,
            anims: plan_of(slot).anims,
        })
        .collect();
    let mut challenge = disc.load_rel(&clean, 2)?;
    let catalog = Catalog::read(&challenge)?;
    let mut assets = Vec::new();
    if !args.dry_run {
        for (choice, (slot, colour)) in choices.iter().zip(&clones) {
            let source = &loaded[&choice.body];
            assets.push(SlotAssets::requested(
                *choice,
                &source.tracks,
                &source.body,
                colour,
                painted.get(slot),
                args.jerseys.get(slot),
                use_overlay,
            )?);
        }
    }
    let start = align(disc.file_size("ZZZZ.dat")? as usize, 0x800);
    let mut appendix = Appendix {
        start,
        cursor: start,
        chunks: Vec::new(),
    };
    let blob_desc = dol.desc(ADDR_MASTER, 515)?;
    let mut blob = if use_overlay {
        disc.read("ZZZZ.dat", blob_desc.0[2] as u64, blob_desc.0[3] as usize)?
    } else {
        Vec::new()
    };
    let mut inplace = Vec::new();
    let mut moves = Vec::new();
    let mut colour_word: Vec<(usize, usize)> = Vec::new();
    if args.ui_source {
        let mut uniques = Vec::new();
        for &c in &sources {
            let unique = dol.u8(ADDR_FAMILY + c as u32 * 6 + 2)?;
            let mine = group(c);
            for s in &mine {
                dol.write(ADDR_FAMILY + *s as u32 * 6 + 2, &[unique])?;
            }
            uniques.push(format!(
                "{} -> {unique} ({}'s)",
                mine.iter()
                    .map(|s| CHAR_NAMES[*s])
                    .collect::<Vec<_>>()
                    .join(", "),
                CHAR_NAMES[c]
            ));
        }
        dol.write(ADDR_FINDCHAR, FINDCHAR_PATCH)?;
        log(&format!(
            "ui: unique index of {}; fn_800698F8 rewritten to read lbl_800E8558[charID].uniqueIdx",
            uniques.join("; ")
        ));
        let pdesc = portrait_desc(&dol)?;
        let mut pf = TextureFile::new(disc.load("ZZZZ.dat", pdesc, 0)?)?;
        for ((s, rc), &c) in clones.iter().zip(&srcs) {
            pf.copy_portrait(*s, c, rc)?;
        }
        let mut comp = compress_checked(&pf.data, true, " (portraits)")?;
        let packed = comp.len();
        if packed > pdesc.0[3] as usize {
            return Err(Error::new(format!(
                "the re-packed HUD portrait file is {packed} B but only {} B fit at its disc offset; rerun with --ui donor",
                pdesc.0[3]
            )));
        }
        comp.resize(pdesc.0[3] as usize, 0);
        inplace.push((pdesc.0[2] as usize, comp));
        log(&format!(
            "ui: HUD portraits {} (palette recoloured); file re-packed in place at ZZZZ.dat+0x{:08X} ({packed} of {} B)",
            assign(&clones, &srcs, &sources),
            pdesc.0[2],
            pdesc.0[3]
        ));
        let (common, cd) = load_menu(&disc, &dol, ADDR_MENU_COMMON_DESC)?;
        let (grid, gd) = load_menu(&disc, &dol, ADDR_MENU_GRID_DESC)?;
        let (ce, ge) = patch_menu_art(common, grid, &srcs, &clones)?;
        log(&format!(
            "ui: menus: preview name, mini picture and grid portrait of {} (pictures recoloured)",
            assign(&clones, &srcs, &sources)
        ));
        for (label, desc, ed, counts) in [
            ("common menu file", cd, ce, [0, 5, 1]),
            ("grid portrait file", gd, ge, [9, 5, 1]),
        ] {
            let data = ed.tf.data;
            let mut comp = compress_checked(&data, true, &format!(" ({label})"))?;
            let packed = comp.len();
            if data.len() == (desc.0[1] & 0x0fffffff) as usize
                && packed <= desc.0[3] as usize
                && !args.relocate_menu_art
            {
                comp.resize(desc.0[3] as usize, 0);
                inplace.push((desc.0[2] as usize, comp));
                log(&format!(
                    "ui: {label} re-packed in place at ZZZZ.dat+0x{:08X} ({packed} of {} B, {} B to spare)",
                    desc.0[2],
                    desc.0[3],
                    desc.0[3] as usize - packed
                ));
            } else {
                let off = appendix.place(comp, 0x800);
                let new = Descriptor([
                    desc.0[0],
                    0x40000000 | data.len() as u32,
                    off as u32,
                    packed as u32,
                ]);
                let n = replace_desc(&mut dol.data, desc, new);
                if n != 2 {
                    return Err(Error::new(format!(
                        "main.dol: expected 2 copies of the {label} descriptor, found {n}"
                    )));
                }
                moves.push(Move {
                    label,
                    counts,
                    old: desc,
                    new,
                });
                log(&format!(
                    "ui: {label} ({} -> {packed} B{}) moved to ZZZZ.dat+0x{off:08X}; {n} DOL descriptor copies updated, REL copies below",
                    data.len(),
                    if ed.grown != 0 {
                        format!(", grew {} B", ed.grown)
                    } else {
                        String::new()
                    }
                ));
            }
        }
        match args.colour_word {
            ColourWord::Donor => {
                log("ui: colour word: the donors keep theirs (--colour-word donor)")
            }
            ColourWord::None => {
                colour_word = clones.iter().map(|(s, _)| (*s, 0)).collect();
            }
            ColourWord::Clone => {
                let mut kept = Vec::new();
                for (s, rc) in &clones {
                    // fn_2_74F40 draws the box only for colour-variant charIDs (family != 0).
                    if dol.u8(ADDR_FAMILY + *s as u32 * 6)? == 0 {
                        continue;
                    }
                    let retail = colour_label(*s);
                    let label = label_for_hue(rc.hue()).unwrap_or(retail);
                    if label == retail {
                        kept.push(CHAR_NAMES[*s]);
                    } else {
                        colour_word.push((*s, label));
                    }
                }
                if !kept.is_empty() {
                    log(&format!(
                        "ui: colour word: {} keep{} the donor's name-box colour",
                        kept.join(", "),
                        if kept.len() == 1 { "s" } else { "" }
                    ));
                }
            }
        }
    } else {
        log("ui: donor (menus, HUD and announcer keep the donor's name/portrait/call-out)");
    }
    for ((s, rc), src) in clones.iter_mut().zip(&srcs) {
        let Source {
            c,
            case: src_case,
            tracks: src_tracks,
            body: src_body,
        } = &loaded[src];
        let (c, src_case) = (*c, *src_case);
        let plan = plan_of(*s);
        let fitted = args.jerseys.get(s);
        log(&format!(
            "clone -> slot {s} {}  ({}; recolours {})",
            CHAR_NAMES[*s],
            rc.spec,
            rc.describe()
        ));
        // "Animations from" (#9): the clone's ANIM banks, the ARAM copy of track 15 and the
        // frame-event windows below come from `a`; everything else from the source.
        let a = plan.anims;
        log_animations(plan, c, args.no_gameplay, log);
        for t in anims::ANIM_TRACKS {
            let d = clean.desc(ADDR_SUBFILES, a * 19 + t)?;
            dol.set_desc(ADDR_SUBFILES, *s * 19 + t, d)?;
        }
        for (t, src_track) in src_tracks.iter().enumerate() {
            let mut g = src_track.clone();
            // A painted clone keeps the source's colours wherever it was not painted.
            if let Some(kit) = fitted {
                kit.apply(c, &mut g)?;
            } else if !painted.contains_key(s) {
                rc.recolour_gpc(&mut g)?;
            }
            if let Some(p) = painted.get(s) {
                log(&format!(
                    "  track {t}: {}",
                    p.paint(src_body, src_track, &mut g)?
                ));
            }
            g.check()?;
            let comp = compress_checked(&g.data, false, "")?;
            let packed = comp.len();
            let off = appendix.place(comp, 0x20);
            dol.set_desc(
                ADDR_SUBFILES,
                *s * 19 + t,
                Descriptor([
                    0x40b,
                    0x40000000 | g.data.len() as u32,
                    off as u32,
                    packed as u32,
                ]),
            )?;
            log(&format!(
                "  track {t} -> ZZZZ.dat+0x{off:08X} ({} -> {packed} B)",
                g.data.len()
            ));
        }
        for k in 0..7 {
            let d = dol.desc(ADDR_MASTER, 54 + c * 7 + k)?;
            dol.set_desc(ADDR_MASTER, 54 + *s * 7 + k, d)?;
        }
        // track 15's ARAM copy: fn_80021BBC plays it instead of disc track 15 once the ARAM
        // blob is loaded, so it must follow the disc banks (animations.md §1, §4 step 3)
        let d = clean.desc(ADDR_MASTER, 432 + a)?;
        dol.set_desc(ADDR_MASTER, 432 + *s, d)?;
        let src_body_entry = dol.pair(c)?.0;
        if use_overlay {
            let o = dol.private_entry(*s)?.unwrap();
            let mut g = src_body.clone();
            if let Some(kit) = fitted {
                kit.apply(c, &mut g)?;
            } else if !painted.contains_key(s) {
                rc.recolour_gpc(&mut g)?;
            }
            if let Some(p) = painted.get(s) {
                log(&format!(
                    "  ARAM body: {}",
                    p.paint(src_body, src_body, &mut g)?
                ));
            }
            let archive = if fitted.is_some() {
                g.data.as_slice()
            } else {
                g.archive_bytes()
            };
            let comp = compress_checked(archive, false, "")?;
            let packed = comp.len();
            let off = align(blob.len(), 0x20);
            blob.resize(off, 0);
            blob.extend(comp);
            dol.set_desc(
                ADDR_MASTER,
                o,
                Descriptor([
                    0x40b,
                    0x40000000 | archive.len() as u32,
                    off as u32,
                    packed as u32,
                ]),
            )?;
            if fitted.is_some() {
                dol.set_pair(*s, o as i8, -1)?;
                log(&format!(
                    "  Fitted ARAM body -> master[{o}] blob+0x{off:08X} ({packed} B)"
                ));
            } else {
                dol.set_pair(*s, src_body_entry, o as i8)?;
                log(&format!(
                    "  ARAM overlay -> master[{o}] blob+0x{off:08X} ({} -> {packed} B); pair = {{{src_body_entry}, {o}}}",
                    archive.len()
                ));
            }
        } else {
            let (b, o) = dol.pair(c)?;
            dol.set_pair(*s, b, o)?;
            log("  ARAM body = source's (no recolour in the ARAM path)");
            if painted.contains_key(s) {
                log("  (so batting and menus show the original textures, not yours)");
            }
        }
        // The model scale belongs with the body, so it is copied in every mode (#38).
        for (addr, rs) in [
            (ADDR_GLOVE, 2),
            (ADDR_MODELMAP, 2),
            (ADDR_ROWKIND, 1),
            (ADDR_CHARSIZE, 8),
        ] {
            let b = dol.read(addr + c as u32 * rs, rs as usize)?.to_vec();
            dol.write(addr + *s as u32 * rs, &b)?;
        }
        for k in 0..6 {
            let d = dol.desc(ADDR_SUBITEM_FILES, c * 6 + k)?;
            dol.set_desc(ADDR_SUBITEM_FILES, *s * 6 + k, d)?;
        }
        if *s < 48 {
            dol.write(ADDR_JUMPTABLE + *s as u32 * 4, &src_case.to_be_bytes())?;
        }
        if !args.no_gameplay {
            // The 15 DOL windows are frame numbers inside the playing clip, so they follow the
            // animations (see TIMING_ROWS).
            for k in 0..15 {
                let b = clean
                    .read(ADDR_ANIMPARAMS + ((k * 54 + a) * 2) as u32, 2)?
                    .to_vec();
                dol.write(ADDR_ANIMPARAMS + ((k * 54 + *s) * 2) as u32, &b)?;
            }
        }
    }
    stage(&mut progress, 0.50, "Patching")?;
    if use_overlay {
        blob.resize(align(blob.len(), 0x20), 0);
        let size = blob.len();
        if !args.jerseys.is_empty() && size > 0x1000000 - 0x804000 {
            return Err(Error::new(
                "The fitted bodies exceed the available GameCube ARAM.".into(),
            ));
        }
        let off = appendix.place(blob, 0x800);
        dol.set_desc(
            ADDR_MASTER,
            515,
            Descriptor([blob_desc.0[0], size as u32, off as u32, size as u32]),
        )?;
        let old_alloc = dol.blob_alloc_size()?;
        if old_alloc != blob_desc.0[3] {
            return Err(Error::new(format!(
                "ARAM allocation (0x{old_alloc:X}) does not match the blob descriptor (0x{:X})",
                blob_desc.0[3]
            )));
        }
        dol.set_blob_alloc_size(size as u32)?;
        log(&format!(
            "ARAM blob moved to ZZZZ.dat+0x{off:08X}, size 0x{:X} -> 0x{size:X} (fn_800227E4 immediates patched)",
            blob_desc.0[3]
        ));
    }
    // Voice (#29): the clones always ask for the source's SFX ids (game.rel 0x8168, written
    // below). With --ui donor the game loads the donor family's bank, so that bank gets the
    // source's sounds too.
    let mut game_rel = disc.load_rel(&dol, 1)?;
    let mut voice_bases = std::collections::HashMap::new();
    {
        let (base, size) = rel_data_section(&game_rel)?;
        if REL_VOICE_BASE + 54 * 2 > size {
            return Err(Error::new(format!(
                "game.rel table at 0x{REL_VOICE_BASE:X} is outside .data"
            )));
        }
        for &c in &sources {
            voice_bases.insert(c, u16_at(&game_rel, base + REL_VOICE_BASE + c * 2)?);
        }
    }
    let sound_moves = if args.ui_source {
        Vec::new()
    } else {
        let pairs: Vec<_> = slots.iter().copied().zip(srcs.iter().copied()).collect();
        merge_voice_banks(&disc, &mut dol, &pairs, &voice_bases, &mut appendix, log)?
    };
    let rel_addrs = [0x800e8aa8, 0x800e8ab8, 0x800e8ac8];
    let rel_names = REL_NAMES;
    let mut rel_ends = Vec::new();
    for a in rel_addrs {
        rel_ends.push(dol.desc(a, 0)?.0[2] as u64);
    }
    rel_ends.push(disc.file_size("aaaa.dat")?);
    rel_ends.sort();
    let mut rel_patches = Vec::new();
    let mut modules = Vec::new();
    for i in 0..3 {
        let edits: Vec<_> = moves.iter().filter(|m| m.counts[i] != 0).collect();
        if i == 0 && !args.ui_source && colour_word.is_empty() && edits.is_empty() {
            continue;
        }
        let old = dol.desc(rel_addrs[i], 0)?;
        let mut rel = if i == 1 {
            std::mem::take(&mut game_rel)
        } else if i == 2 {
            std::mem::take(&mut challenge)
        } else {
            disc.load_rel(&dol, i)?
        };
        let mut lines = Vec::new();
        if i == 0 && args.ui_source {
            // The preview stride scans the stat rows' charIDs (+0x24); the stats step below
            // keeps row s's CharID = s, so the clean block's IDs are the patched ones.
            let stats = disc.read("ZZZZ.dat", 0x6cf8800, 54 * 0xa0)?;
            let mut stat_ids = (0..54)
                .map(|k| u16_at(&stats, k * 0xa0 + 0x24).map(|v| v as i16))
                .collect::<Result<Vec<_>>>()?;
            if !args.no_stats {
                for s in &slots {
                    stat_ids[*s] = *s as i16;
                }
            }
            let pairs: Vec<_> = slots.iter().copied().zip(srcs.iter().copied()).collect();
            let (rows, skipped) = patch_menu_models(&mut rel, &pairs, &stat_ids)?;
            let (dc, ds): (Vec<_>, Vec<_>) = clones
                .iter()
                .zip(&srcs)
                .filter(|((s, _), _)| !skipped.iter().any(|kept| kept.slot == *s))
                .map(|((s, rc), c)| ((*s, rc.clone()), *c))
                .unzip();
            let again: Vec<_> = dc.iter().map(|p| p.0).zip(ds.iter().copied()).collect();
            let other_rows = patch_menu_models_c(&mut rel, &again)?;
            let original_size = rel.len();
            crate::menu_identity::patch(&mut rel, &again)?;
            let shift = rel.len() - original_size;
            if !rows.is_empty() {
                lines.push(format!(
                    "3D select models (menu_char_a) of {} (rows at {})",
                    assign(&dc, &ds, &sources),
                    rows.iter()
                        .map(|o| format!("0x{:X}", o + shift))
                        .collect::<Vec<_>>()
                        .join(", ")
                ));
            }
            for kept in &skipped {
                lines.push(format!(
                    "3D select model of {} kept: {}",
                    CHAR_NAMES[kept.slot], kept.reason
                ));
            }
            if !other_rows.is_empty() {
                lines.push(format!(
                    "second menu models (menu_char_c) of {} (rows at {})",
                    assign(&dc, &ds, &sources),
                    other_rows
                        .iter()
                        .map(|o| format!("0x{:X}", o + shift))
                        .collect::<Vec<_>>()
                        .join(", ")
                ));
            }
        }
        if i == 0 && args.colour_word == ColourWord::None && !colour_word.is_empty() {
            let offsets = patch_colour_word(&mut rel, &colour_word)?;
            lines.insert(
                0,
                format!(
                    "colour word: label 0 for charIDs {slots:?} (relocation addends at {})",
                    if offsets.is_empty() {
                        "none needed".into()
                    } else {
                        offsets
                            .iter()
                            .map(|o| format!("0x{o:X}"))
                            .collect::<Vec<_>>()
                            .join(", ")
                    }
                ),
            );
        } else if i == 0 && !colour_word.is_empty() {
            let offsets = patch_colour_word(&mut rel, &colour_word)?;
            lines.insert(
                0,
                format!(
                    "colour word: {} (relocation addends at {})",
                    colour_word
                        .iter()
                        .map(|(s, l)| format!(
                            "{} name box {} (label {l})",
                            CHAR_NAMES[*s],
                            label_name(*l)
                        ))
                        .collect::<Vec<_>>()
                        .join(", "),
                    offsets
                        .iter()
                        .map(|o| format!("0x{o:X}"))
                        .collect::<Vec<_>>()
                        .join(", ")
                ),
            );
        }
        if i == 1 {
            let (base, size) = rel_data_section(&rel)?;
            let tables: &[(usize, usize)] = if args.no_gameplay {
                &[(REL_VOICE_BASE, 2)]
            } else {
                &[
                    (REL_VOICE_BASE, 2),
                    (0x6ef8, 0x24),
                    (0x7690, 2),
                    (0x7870, 6),
                    (0x7e34, 4),
                    (0x17000, 4),
                    // fielder hitbox and height, scaled by charSizeMultipliers (#38)
                    (0x79b4, 0x10),
                    (0x7f10, 2),
                ]
            };
            let clean_rel = rel.clone();
            copy_char_rows(&mut rel, base, size, tables, &slots, &srcs)?;
            if !args.no_gameplay {
                // Before the timing rows: 0x7760 columns 2 and 4 are overwritten from the
                // animations' character below.
                copy_char_rows(&mut rel, base, size, BODY_ROWS, &slots, &srcs)?;
                copy_matchups(&mut rel, base, size, &slots, &srcs)?;
            }
            lines.push(if args.no_gameplay {
                "copied the voice table (SFX base; --no-gameplay keeps the other tables)".into()
            } else {
                "copied voice/hitbox/timing tables".into()
            });
            if !args.no_gameplay {
                let timing: Vec<_> = anim_plan.iter().map(|p| (p.slot, p.anims)).collect();
                copy_timing_rows(&mut rel, &clean_rel, base, size, &timing)?;
                for (&slot, &source) in slots.iter().zip(&srcs) {
                    let a = plan_of(slot).anims;
                    if a != source {
                        lines.push(format!(
                            "slide, throw and other animation frame rows of {} from {}",
                            CHAR_NAMES[slot], CHAR_NAMES[a]
                        ));
                    }
                }
            }
        }
        if i == 1 {
            let mut changed_voice_bank = false;
            for &slot in &slots {
                let addr = ADDR_FAMILY + slot as u32 * 6 + 2;
                changed_voice_bank |= clean.u8(addr)? != dol.u8(addr)?;
            }
            crate::roster_identity::patch(&mut rel, &slots, &srcs, changed_voice_bank)?;
        }
        if i == 1 {
            let mut code = crate::game_code::GameCode::new(&rel)?;
            if crate::release_points::patch(&mut code, &mut rel, &slots, &srcs)? {
                lines.push("matched held-ball and release attachments to the cloned bodies".into());
            }
            if crate::charid_switches::patch(
                &mut code,
                &mut rel,
                &slots,
                &srcs,
                !args.no_stats,
                !args.ui_source && !args.no_gameplay,
            )? {
                lines.push("character special cases follow the cloned bodies".into());
            }
            code.install(&mut rel)?;
        }
        if i == 2 {
            catalog.patch(&mut rel, &choices, &clean, &dol)?;
            if choices.iter().any(|row| row.slot != row.body) {
                crate::charid_switches::patch_challenge(&mut rel)?;
            }
            lines.push("updated both Challenge preview banks and each clone's extra file".into());
            for (row, old, new) in &sound_moves {
                let n = replace_desc(&mut rel, *old, *new);
                if n == 0 {
                    return Err(Error::new(format!(
                        "challenge.rel: no copy of the sound.{row} descriptor found"
                    )));
                }
                lines.push(format!("{n} sound.{row} descriptor copies updated"));
            }
        }
        for m in edits {
            let n = replace_desc(&mut rel, m.old, m.new);
            if n != m.counts[i] {
                return Err(Error::new(format!(
                    "{}: expected {} copies of the {} descriptor, found {n}",
                    rel_names[i], m.counts[i], m.label
                )));
            }
            lines.push(format!("{n} {} descriptor copies updated", m.label));
        }
        modules.push((i, Fingerprint::of(&rel)));
        let mut comp = compress_checked(&rel, true, &format!(" ({})", rel_names[i]))?;
        let packed = comp.len();
        let room = rel_ends.iter().find(|end| **end > old.0[2] as u64).unwrap() - old.0[2] as u64;
        if packed as u64 > room {
            let hint = match i {
                1 if args.no_gameplay => "",
                1 => "; rerun with --no-gameplay",
                2 if !sound_moves.is_empty() => "; rerun with --ui source",
                _ => "; rerun with --ui donor",
            };
            return Err(Error::new(format!(
                "patched {} packs to {packed} B but only {room} B fit in aaaa.dat{hint}",
                rel_names[i]
            )));
        }
        comp.resize(packed.max(old.0[3] as usize), 0);
        rel_patches.push((old.0[2] as usize, comp));
        dol.set_desc(
            rel_addrs[i],
            0,
            Descriptor([
                old.0[0],
                0x40000000 | rel.len() as u32,
                old.0[2],
                packed as u32,
            ]),
        )?;
        log(&format!(
            "{}: {}; re-packed in place at aaaa.dat+0x{:08X} ({packed} B, room {room} B)",
            rel_names[i],
            lines.join("; "),
            old.0[2]
        ));
    }
    if args.dry_run {
        log(&format!(
            "DRY RUN summary: {} B in {} chunks appended to ZZZZ.dat from 0x{:08X}; {} in-place rewrite(s); main.dol/stats/game.rel rows for slots {slots:?}",
            appendix.cursor - appendix.start,
            appendix.chunks.len(),
            appendix.start,
            inplace.len()
        ));
        log("DRY RUN: no files written");
        return Ok(output_result(args, c, &clones));
    }
    stage(&mut progress, 0.525, "Patching")?;
    let zz_path = disc.root.join("files/ZZZZ.dat");
    let mut zz = OpenOptions::new().read(true).write(true).open(&zz_path)?;
    for (off, bytes) in inplace.into_iter().chain(appendix.chunks) {
        zz.seek(SeekFrom::Start(off as u64))?;
        zz.write_all(&bytes)?;
    }
    let end = zz.seek(SeekFrom::End(0))? as usize;
    let new_size = align(end, 0x8000);
    zz.write_all(&vec![0; new_size - end])?;
    log(&format!("ZZZZ.dat: {start} -> {new_size} bytes"));
    if let Some(table) = stat_table {
        zz.seek(SeekFrom::Start(stats::OFFSET))?;
        zz.write_all(&table)?;
        if !args.no_stats {
            for &c in &sources {
                log(&format!(
                    "stats: copied {}'s row and chemistry to {}",
                    CHAR_NAMES[c],
                    group(c)
                        .iter()
                        .map(|s| CHAR_NAMES[*s])
                        .collect::<Vec<_>>()
                        .join(", ")
                ));
            }
        }
        for (slot, fields) in &args.stats {
            log(&format!(
                "stats: customized {} on {}",
                fields
                    .keys()
                    .map(String::as_str)
                    .collect::<Vec<_>>()
                    .join(", "),
                CHAR_NAMES[*slot]
            ));
        }
    }
    if !rel_patches.is_empty() {
        let mut aa = OpenOptions::new()
            .write(true)
            .open(disc.root.join("files/aaaa.dat"))?;
        for (off, bytes) in rel_patches {
            aa.seek(SeekFrom::Start(off as u64))?;
            aa.write_all(&bytes)?;
        }
    }
    fs::write(
        disc.root.join("sys/fst.bin"),
        patch_fst_size(&disc.system("fst.bin")?, "ZZZZ.dat", new_size as u32)?,
    )?;
    fs::write(disc.root.join("sys/main.dol"), &dol.data)?;
    log("main.dol and fst.bin written");
    if let Some(iso) = &args.iso {
        let mut step = |done: u64, total: u64| {
            stage(
                &mut progress,
                0.55 + (0.97 - 0.55) * done as f64 / total.max(1) as f64,
                "Writing the new ISO",
            )
        };
        write_iso(&disc, iso, log, Some(&mut step))?;
    }
    stage(&mut progress, 0.98, "Checking finished clone assets")?;
    let finished = match &args.iso {
        Some(iso) => Disc::iso(iso)?,
        None => Disc::folder(&disc.root)?,
    };
    let original = if from_iso {
        Disc::iso(&args.disc)?
    } else {
        Disc::folder(&args.disc)?
    };
    asset_verification::verify(
        &original, &finished, &clean, &catalog, &choices, &assets, &modules,
    )
    .map_err(|e| Error::new(format!("Finished game failed verification: {e}")))?;
    log(
        "Verified the finished game's clone models, textures, animation tracks, both Challenge preview banks, and all patched modules.",
    );
    stage(&mut progress, 1.0, "Finished checking clone assets")?;
    log("");
    log(&format!(
        "Done.  In the game, pick: {}",
        clones
            .iter()
            .map(|(s, rc)| format!("{} (slot {s}) -> {}", CHAR_NAMES[*s], rc.spec))
            .collect::<Vec<_>>()
            .join(", ")
    ));
    if args.ui_source {
        log(&format!(
            "Menus (preview name, mini picture, grid portrait), HUD and the announcer show/say {} for these slots{}.",
            if sources.len() == 1 {
                CHAR_NAMES[sources[0]]
            } else {
                "the character each clone copies"
            },
            if args.colour_word == ColourWord::Donor {
                "; the donors keep their colour word"
            } else {
                ""
            }
        ));
    }
    log(&format!(
        "Boot: Dolphin -> File -> Open -> {}",
        args.out.join("sys/main.dol").display()
    ));
    drop(temp);
    Ok(output_result(args, c, &clones))
}
/// Per-character timing that belongs to the **animations** rather than the body (#9), as
/// (game.rel .data offset of the first copied byte, row stride, byte count taken from the animations'
/// character). Evidence, mssb-dtk `.agent/stats.md` §6.1 and §7, `animations.md` §5:
/// * the 15 DOL windows at 0x800FB798 (copied in the slot loop) are inclusive frame intervals
///   and one exact frame **inside** clips 0x10/0x1A/0x1B (track 4), 0x30/0x32..0x34 (track 3) and
///   0x62 (track 2), compared with the clip's frame in `fn_8001C234` → `fn_8004B208`. Retail rows
///   are equal within every bank-sharing family, except Red Toad's skid window and Red Shy Guy's
///   fielder-dive window against their colour variants.
/// * 0x7760 u8[5]: columns 2/4 select the starting frames of slide clips 0x32/0x34
///   in `fn_3_631AC`. Columns 0, 1 and 3 (slide window and the countdown after it) are gameplay
///   and come from the source (`BODY_ROWS`).
/// * 0x7D24 u8[5]: columns 0..=2 are release ticks for throw clips 0x1D..=0x1F
///   in `fn_3_61228`.
/// * 0x7870 s16[3]: [1] is the frame lead-off clip 0x35 resumes at, [2] the entry frame of runner
///   clip 0x2E (`fn_3_631AC`); [0] the turn-around state's cutoff in frames (`fn_3_63874`), taken
///   with its row (25 for every retail character but Peach, whose whole row differs).
/// * 0x7E34 u8[4]: [0] entry frame of body-check clip 0x21, [1] the countdown at which looped
///   clip 0x23 starts (`fn_3_60E90`). Bytes 2-3 (knock-back countdown, collision event frame;
///   `fn_3_A96FC`) are gameplay and stay the source's (120 and 5 for all 54 in retail).
///
/// Kept with the source (body/gameplay): hitbox 0x6EF8, charge frames 0x7690 (a batter constant
/// with no traced link to a clip frame), foot height 0x17000 (foot bones 0x1E/0x22 against the
/// actor: body proportions), fielder hitbox/height 0x79B4/0x7F10, voice 0x8168, the `BODY_ROWS`
/// tables and the matchup matrix, model scale, attachment-bone list and model script (DOL).
const TIMING_ROWS: &[(usize, usize, usize)] = &[
    (0x7760 + 2, 5, 1),
    (0x7760 + 4, 5, 1),
    (0x7870, 6, 6),
    (0x7d24, 5, 3),
    (0x7e34, 4, 2),
];
/// Copy each animation timing row (`TIMING_ROWS`) of `clean` from the animations' character to
/// its clone; `clones` are (slot, animations' charID).
fn copy_timing_rows(
    rel: &mut [u8],
    clean: &[u8],
    base: usize,
    size: usize,
    clones: &[(usize, usize)],
) -> Result<()> {
    for &(off, stride, len) in TIMING_ROWS {
        if off + 53 * stride + len > size {
            return Err(Error::new(format!(
                "game.rel animation timing at 0x{off:X} is outside .data"
            )));
        }
        for &(slot, anims) in clones {
            let src = base + off + anims * stride;
            let dst = base + off + slot * stride;
            rel[dst..dst + len].copy_from_slice(&clean[src..src + len]);
        }
    }
    Ok(())
}

/// game.rel `.data` tables indexed by charID that describe the cloned **body** (its size on
/// screen, the bone and scripts the camera uses for it, its effect colour), as (offset, row size).
/// They are copied from the source with the other gameplay tables and stay the slot's under
/// `--no-gameplay`. Addresses, sizes and row counts were checked against the symbols and readers
/// of nlopez99/mssb-decomp (`config/GYQE01/game/symbols.txt`, `src/game/`) and the retail
/// game.rel; the meaning of each value on screen is inferred and none was tested in Dolphin.
/// Rows 0..53 only: the 55-row tables end in a "no character" row that is never a clone.
/// * 0x111C8 f32[54][2]: width and height `fn_3_BF070` / `fn_3_BF6C0` pass to `fn_8003A6B0` for
///   each actor's `_252` (most likely the ground shadow; 0.5 for the babies up to 1.5 for DK and
///   Bowser). The audit lists 55 rows; the symbol is 0x1B0 bytes, 54 rows.
/// * 0x172EC s32[54][2]: effect height by `actor->_252` in `fn_3_C1770` (/100000; 0.5 to 1.5,
///   following body height).
/// * 0x27ED8 u8[54]: marker size class (0 small, 1 normal, 2 big), a row of 0x27EC0, by
///   `player->_252` in `fn_3_15FB84`.
/// * 0x285A8 s32[54]: y offset of an object drawn at the player in `fn_3_168704` /
///   `fn_3_168DFC` (/100000; -1.5 to -3.5).
/// * 0x1F1F0, 0x1F2C8 f32[54]: camera move rate and a second camera value by `model->_252`,
///   opcodes 0x63 and 0x66 of the camera script reader `fn_3_FDB30` (0x1F2C8 is 7.0 for Peach
///   and 0 for everyone else).
/// * 0x37AC, 0x3888, 0x3964, 0x3A40 s32[55]: camera script ids by `g_Runners[0].charID`,
///   opcodes 0x51..0x54 of `fn_3_FDB30` (0x37AC has one id per character family; the other three
///   differ only for Mario and Wario).
/// * 0x3B4C s32[54]: the bone the camera follows, by fielder `_17A` or runner charID
///   (`fn_3_106270`, `fn_3_FDB30` opcodes 0x3F and 0x57 store it in `_0938`, which is the bone
///   argument of `getAnimRelatedCoordinates`): 9, Bowser 78, Petey 52. A bone of the body's own
///   skeleton, so it follows the body and not "Animations from".
/// * 0x6940 u8[54]: which texture `fn_3_67620` uses for effect types 10 (by the pitcher's
///   charID) and 11 (the batter's), entry `value + 33` of a loaded file list. It is a colour:
///   retail values run in step with the colour variants (Toads red, blue, yellow, green, purple
///   = 0, 1, 2, 3, 4; Shy Guys red, blue, yellow, green, black = 0, 1, 2, 3, 6; Magikoopas blue,
///   red, green, yellow = 1, 0, 3, 2; Boo, King Boo and Gray Dry Bones 5). The clone takes its
///   source's value, the colour that character has in retail; it is not matched to the clone's
///   recolour.
/// * 0x7760 u8[54][5], whole row: columns 2 and 4 are then replaced from the animations'
///   character (`TIMING_ROWS`). Columns 0, 1 and 3 are gameplay, not clip frames: 0 and 1 bound
///   the number of frames left before the base at which a slide may start (`fn_3_7F494`, a value
///   computed from the runner's distance and speed), and 3 is the countdown of the state after
///   the slide reaches the base (`fn_3_823B4`, action stage 2). Neither is passed to
///   `AnimateCharacter`. Retail has 16, 22 and 25 for all 54 characters while the clip frames in
///   columns 2 and 4 vary from 29 to 53, so they are rules rather than clip data, like bytes 2-3
///   of 0x7E34.
const BODY_ROWS: &[(usize, usize)] = &[
    (0x111c8, 8),
    (0x172ec, 8),
    (0x27ed8, 1),
    (0x285a8, 4),
    (0x1f1f0, 4),
    (0x1f2c8, 4),
    (0x37ac, 4),
    (0x3888, 4),
    (0x3964, 4),
    (0x3a40, 4),
    (0x3b4c, 4),
    (0x6940, 1),
    (0x7760, 5),
];
/// Copy the source's row to each clone in game.rel `.data` tables of (offset, row size) with one
/// row per charID. Sources are never clone slots, so their rows are still the clean ones.
fn copy_char_rows(
    rel: &mut [u8],
    base: usize,
    size: usize,
    tables: &[(usize, usize)],
    slots: &[usize],
    srcs: &[usize],
) -> Result<()> {
    for &(off, rs) in tables {
        if off + 54 * rs > size {
            return Err(Error::new(format!(
                "game.rel table at 0x{off:X} is outside .data"
            )));
        }
        for (s, c) in slots.iter().zip(srcs) {
            rel.copy_within(
                base + off + c * rs..base + off + (c + 1) * rs,
                base + off + s * rs,
            );
        }
    }
    Ok(())
}
/// game.rel `.data` offset of the matchup matrix, u8[55][55] indexed `[batter charID][pitcher
/// charID]` (`lbl_3_data_2BD8`). `fn_3_21F14` reads it to allow or forbid rows of the at-bat
/// event table `lbl_3_data_2398` that ask for a listed pair (Mario against Luigi, DK, Bowser or
/// Wario, Yoshi and the babies, Boo and King Boo, ...; not symmetric, and no colour variant has
/// a pair in retail).
const MATCHUPS: usize = 0x2bd8;
/// Give each clone its source's matchups as batter (row) and as pitcher (column), the same shape
/// as the chemistry copy in `stats::patch`: all rows first, then the columns in place, so two
/// clones of different characters get those characters' matchup with each other. Row and column
/// 54 ("no character") are left alone.
fn copy_matchups(
    rel: &mut [u8],
    base: usize,
    size: usize,
    slots: &[usize],
    srcs: &[usize],
) -> Result<()> {
    if MATCHUPS + 55 * 55 > size {
        return Err(Error::new(format!(
            "game.rel table at 0x{MATCHUPS:X} is outside .data"
        )));
    }
    let table = base + MATCHUPS;
    for (s, c) in slots.iter().zip(srcs) {
        rel.copy_within(table + c * 55..table + c * 55 + 54, table + s * 55);
    }
    for (s, c) in slots.iter().zip(srcs) {
        for row in 0..54 {
            rel[table + row * 55 + s] = rel[table + row * 55 + c];
        }
    }
    Ok(())
}

/// Log one clone's "Animations from" (nothing when it plays the source's own).
fn log_animations(plan: &anims::Choice, c: usize, no_gameplay: bool, log: &mut dyn FnMut(&str)) {
    if let Some(same) = plan.same_as_source {
        log(&format!(
            "  animations: {} shares every bank with {}; nothing to change",
            CHAR_NAMES[same], CHAR_NAMES[c]
        ));
    }
    if plan.anims == c {
        return;
    }
    let a = CHAR_NAMES[plan.anims];
    log(&format!(
        "  animations: {a}'s (tracks 2-18 and ARAM master[{}] point at {a}'s banks; no file rewritten)",
        432 + plan.slot
    ));
    log(&if no_gameplay {
        format!(
            "  animations: --no-gameplay: frame-event windows and game.rel timing rows stay {}'s",
            CHAR_NAMES[plan.slot]
        )
    } else {
        format!(
            "  animations: frame-event windows and clip frame rows from {a}; hitboxes, charge, foot height, size and voice from {}",
            CHAR_NAMES[c]
        )
    });
    for w in &plan.warnings {
        log(&format!("  animations: warning: {w}"));
    }
}
/// `--ui donor`: the game loads the donor family's voice bank (`sound.(5 + u_D)`, by the donor's
/// unique index) but plays the source's SFX ids. Rebuild each such bank with the source's sounds
/// added under their retail ids (same group id), append it to ZZZZ.dat and point the DOL
/// descriptor at it; the returned (row, old, new) descriptors are also replaced in challenge.rel.
/// A family that already shares the source's bank needs nothing.
fn merge_voice_banks(
    disc: &Disc,
    dol: &mut Dol,
    clones: &[(usize, usize)],
    voice_bases: &std::collections::HashMap<usize, u16>,
    appendix: &mut Appendix,
    log: &mut dyn FnMut(&str),
) -> Result<Vec<(usize, Descriptor, Descriptor)>> {
    let unique = |dol: &Dol, ch: usize| -> Result<usize> {
        Ok(dol.u8(ADDR_FAMILY + ch as u32 * 6 + 2)? as usize)
    };
    let load = |dol: &Dol, row: usize| -> Result<(Vec<u8>, Descriptor)> {
        let d = dol.desc(ADDR_SOUND_GROUPS, row)?;
        if d.0[0] != 0 || d.0[1] != d.0[3] {
            return Err(Error::new(format!(
                "main.dol: sound.{row} descriptor is not a stored sound group"
            )));
        }
        Ok((disc.load("ZZZZ.dat", d, 0)?, d))
    };
    // Donor family banks with the slots that use them and the characters whose voices they need
    // (two clones of different characters on one family's colours both go into its bank).
    let mut banks: Vec<(usize, Vec<usize>, Vec<usize>)> = Vec::new();
    for &(s, c) in clones {
        let u = unique(dol, s)?;
        let uc = unique(dol, c)?;
        if u == uc {
            log(&format!(
                "voice: {} already uses {}'s voice bank (sound.{})",
                CHAR_NAMES[s],
                CHAR_NAMES[c],
                VOICE_ROW0 + u
            ));
        } else if let Some(bank) = banks.iter_mut().find(|b| b.0 == u) {
            bank.1.push(s);
            if !bank.2.contains(&c) {
                bank.2.push(c);
            }
        } else {
            banks.push((u, vec![s], vec![c]));
        }
    }
    if banks.is_empty() {
        return Ok(Vec::new());
    }
    let mut voiced: Vec<usize> = Vec::new();
    let mut merged = Vec::new();
    for (u, family, sources) in banks {
        let row = VOICE_ROW0 + u;
        let (file, old) = load(dol, row)?;
        let mut bank = Group::parse(&file)?;
        let before = bank.aram_bytes();
        let mut originals = Vec::new();
        let mut added = Vec::new();
        for c in sources {
            let (source_file, _) = load(dol, VOICE_ROW0 + unique(dol, c)?)?;
            added.push((c, bank.merge(&Group::parse(&source_file)?)?));
            originals.push((source_file, voice_bases[&c]));
            if !voiced.contains(&c) {
                voiced.push(c);
            }
        }
        let bytes = bank.to_bytes();
        let refs: Vec<_> = originals.iter().map(|(f, b)| (f.as_slice(), *b)).collect();
        verify_merged(&bytes, &file, &refs)?;
        merged.push((row, family, old, file.len(), before, added, bank, bytes));
    }
    // ARAM: a merged bank also uploads the source's samples (once per match, whichever bank
    // brings them first). Refuse a set of banks that could overflow MusyX's sample heap.
    let mut fixed = std::collections::BTreeMap::new();
    for row in MATCH_ROWS {
        fixed.extend(pushed_samples(&load(dol, row)?.0)?);
    }
    let mut stadium = std::collections::BTreeMap::new();
    for row in STADIUM_ROWS {
        let s = pushed_samples(&load(dol, row)?.0)?;
        if s.values().sum::<usize>() > stadium.values().sum::<usize>() {
            stadium = s;
        }
    }
    fixed.extend(stadium);
    let mut voices = Vec::new();
    for u in 0..32 {
        let row = VOICE_ROW0 + u;
        voices.push(match merged.iter().find(|m| m.0 == row) {
            Some(m) => pushed_samples(&m.7)?,
            None => pushed_samples(&load(dol, row)?.0)?,
        });
    }
    let worst = worst_match_aram(&fixed, &voices);
    if worst > SAMPLE_HEAP {
        return Err(Error::new(format!(
            "with {}'s voice added to the donors' voice banks, a match could need {worst} B of sound memory (ARAM) but only {SAMPLE_HEAP} B exist; use --ui source",
            voiced
                .iter()
                .map(|c| CHAR_NAMES[*c])
                .collect::<Vec<_>>()
                .join(" and ")
        )));
    }
    let mut moves = Vec::new();
    for (row, family, old, old_len, before, added, bank, bytes) in merged {
        let size = bytes.len() as u32;
        let off = appendix.place(bytes, 0x800) as u32;
        let new = Descriptor([0, size, off, size]);
        let n = replace_desc(&mut dol.data, old, new);
        if n != 1 {
            return Err(Error::new(format!(
                "main.dol: expected 1 copy of the sound.{row} descriptor, found {n}"
            )));
        }
        let what = added
            .iter()
            .map(|(c, n)| {
                let b = voice_bases[c];
                format!(
                    "{}'s {n} SFX 0x{b:X}..0x{:X}",
                    CHAR_NAMES[*c],
                    b + VOICE_LINES - 1
                )
            })
            .collect::<Vec<_>>()
            .join(" + ");
        log(&format!(
            "voice: sound.{row} (voice bank of {}, group {}) + {what} -> ZZZZ.dat+0x{off:08X} ({old_len} -> {size} B, ARAM {before} -> {} B); main.dol descriptor updated, challenge.rel copies below",
            family
                .iter()
                .map(|s| CHAR_NAMES[*s])
                .collect::<Vec<_>>()
                .join(", "),
            bank.gid,
            bank.aram_bytes()
        ));
        moves.push((row, old, new));
    }
    log(&format!(
        "voice: worst-case match sound memory (ARAM) {worst} of {SAMPLE_HEAP} B ({} B to spare)",
        SAMPLE_HEAP - worst
    ));
    Ok(moves)
}
/// Resolve an output path even if its final components do not yet exist.
pub fn absolute_path(path: &Path) -> Result<PathBuf> {
    let path = if path.as_os_str().is_empty() {
        Path::new(".")
    } else {
        path
    };
    let absolute = std::path::absolute(path)?;
    let mut resolved = PathBuf::new();
    for component in absolute.components() {
        match component {
            std::path::Component::ParentDir => {
                resolved.pop();
            }
            std::path::Component::CurDir => {}
            other => {
                resolved.push(other.as_os_str());
                if resolved.exists() {
                    resolved = canonical(&resolved)?;
                }
            }
        }
    }
    Ok(resolved)
}

/// `fs::canonicalize` without Windows' `\\?\` prefix on drive-letter paths, so messages show paths
/// as the user knows them (like Python's `Path.resolve()`).
fn canonical(path: &Path) -> Result<PathBuf> {
    let full = fs::canonicalize(path)?;
    if cfg!(windows)
        && let Some(plain) = full.to_str().and_then(|s| s.strip_prefix(r"\\?\"))
        && plain.as_bytes().get(1) == Some(&b':')
    {
        return Ok(PathBuf::from(plain));
    }
    Ok(full)
}

#[cfg(test)]
mod tests {
    use super::*;
    /// A synthetic game.rel `.data` (at `BASE`) in which every byte of every charID row differs.
    const BASE: usize = 0x40;
    const SIZE: usize = 0x2a4a8;
    fn synthetic_rel() -> Vec<u8> {
        let mut rel = vec![0u8; BASE + SIZE];
        for (i, b) in rel.iter_mut().enumerate() {
            *b = (i * 7 + i / 251) as u8;
        }
        rel
    }
    fn row(rel: &[u8], off: usize, rs: usize, id: usize) -> &[u8] {
        &rel[BASE + off + id * rs..BASE + off + (id + 1) * rs]
    }
    #[test]
    fn body_rows_follow_each_clone_source() {
        let clean = synthetic_rel();
        let mut rel = clean.clone();
        // two clones of Bowser and one of Peach
        let (slots, srcs) = ([29, 30, 44], [9, 9, 4]);
        copy_char_rows(&mut rel, BASE, SIZE, BODY_ROWS, &slots, &srcs).unwrap();
        for &(off, rs) in BODY_ROWS {
            for (s, c) in slots.iter().zip(&srcs) {
                assert_eq!(
                    row(&rel, off, rs, *s),
                    row(&clean, off, rs, *c),
                    "0x{off:X}"
                );
                assert_ne!(
                    row(&clean, off, rs, *s),
                    row(&clean, off, rs, *c),
                    "0x{off:X}"
                );
            }
            // every other row, the 55th of the camera tables and the bytes after it are untouched
            for id in (0..56).filter(|id| !slots.contains(id)) {
                assert_eq!(
                    row(&rel, off, rs, id),
                    row(&clean, off, rs, id),
                    "0x{off:X}"
                );
            }
        }
        let mut expected = clean.clone();
        for &(off, rs) in BODY_ROWS {
            for (s, c) in slots.iter().zip(&srcs) {
                let from = row(&clean, off, rs, *c).to_vec();
                expected[BASE + off + s * rs..BASE + off + (s + 1) * rs].copy_from_slice(&from);
            }
        }
        assert_eq!(rel, expected);
        // tables do not overlap each other or the matchup matrix
        let mut spans: Vec<_> = BODY_ROWS.iter().map(|&(o, rs)| (o, o + 54 * rs)).collect();
        spans.push((MATCHUPS, MATCHUPS + 55 * 55));
        spans.sort();
        assert!(spans.windows(2).all(|w| w[0].1 <= w[1].0));
        assert!(
            copy_char_rows(
                &mut rel,
                BASE,
                0x7760 + 54 * 5 - 1,
                &[(0x7760, 5)],
                &slots,
                &srcs
            )
            .err()
            .unwrap()
            .message
            .contains("0x7760 is outside .data")
        );
    }
    #[test]
    fn slide_row_is_the_sources_with_the_animations_clip_frames() {
        let clean = synthetic_rel();
        let mut rel = clean.clone();
        // slot 29 is Mario with Luigi's animations, slot 30 Mario with his own
        copy_char_rows(&mut rel, BASE, SIZE, BODY_ROWS, &[29, 30], &[0, 0]).unwrap();
        copy_timing_rows(&mut rel, &clean, BASE, SIZE, &[(29, 1), (30, 0)]).unwrap();
        let (mario, luigi) = (row(&clean, 0x7760, 5, 0), row(&clean, 0x7760, 5, 1));
        assert_eq!(
            row(&rel, 0x7760, 5, 29),
            [mario[0], mario[1], luigi[2], mario[3], luigi[4]]
        );
        assert_eq!(row(&rel, 0x7760, 5, 30), mario);
        assert_eq!(row(&rel, 0x7760, 5, 31), row(&clean, 0x7760, 5, 31));
        // the other timing rows still come from the animations' character
        assert_eq!(row(&rel, 0x7870, 6, 29), row(&clean, 0x7870, 6, 1));
        assert_eq!(
            row(&rel, 0x7d24, 5, 29)[..3],
            row(&clean, 0x7d24, 5, 1)[..3]
        );
        assert_eq!(
            row(&rel, 0x7d24, 5, 29)[3..],
            row(&clean, 0x7d24, 5, 29)[3..]
        );
    }
    #[test]
    fn matchups_copy_row_and_column() {
        let clean = synthetic_rel();
        let at = |rel: &[u8], batter: usize, pitcher: usize| {
            rel[BASE + MATCHUPS + batter * 55 + pitcher]
        };
        let mut rel = clean.clone();
        // 29 and 30 are Mario, 44 is Luigi
        let (slots, srcs) = ([29, 30, 44], [0, 0, 1]);
        copy_matchups(&mut rel, BASE, SIZE, &slots, &srcs).unwrap();
        let source = |id: usize| slots.iter().position(|s| *s == id).map_or(id, |k| srcs[k]);
        for batter in 0..54 {
            for pitcher in 0..54 {
                assert_eq!(
                    at(&rel, batter, pitcher),
                    at(&clean, source(batter), source(pitcher)),
                    "{batter} against {pitcher}"
                );
            }
        }
        // a Mario clone against a Luigi clone is Mario against Luigi, both ways round
        assert_eq!(at(&rel, 29, 44), at(&clean, 0, 1));
        assert_eq!(at(&rel, 44, 30), at(&clean, 1, 0));
        // row 54, column 54 and everything outside the matrix are untouched
        for k in 0..55 {
            assert_eq!(at(&rel, 54, k), at(&clean, 54, k));
            assert_eq!(at(&rel, k, 54), at(&clean, k, 54));
        }
        let table = BASE + MATCHUPS..BASE + MATCHUPS + 55 * 55;
        assert_eq!(rel[..table.start], clean[..table.start]);
        assert_eq!(rel[table.end..], clean[table.end..]);
        assert!(copy_matchups(&mut rel, BASE, MATCHUPS + 55 * 55 - 1, &slots, &srcs).is_err());
    }
    #[test]
    fn resolves_missing_components_and_parents() {
        let temp = tempfile::tempdir().unwrap();
        assert_eq!(
            absolute_path(&temp.path().join("missing/../output.iso")).unwrap(),
            canonical(temp.path()).unwrap().join("output.iso")
        );
        assert_eq!(
            absolute_path(Path::new("")).unwrap(),
            std::env::current_dir().unwrap()
        );
    }
}
