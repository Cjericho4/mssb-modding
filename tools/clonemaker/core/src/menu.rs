//! HUD portrait palettes, sprite frame maps and safe menu texture retargeting.
use crate::binary::{Descriptor, Dol, put_u32, rel_header, rel_self_relocs, u16_at, u32_at};
use crate::colour::Recolour;
use crate::texture::Texture;
use crate::{Error, Result, align};

/// A decompressed UI resource with a root-relative texture archive.
#[derive(Clone)]
pub struct TextureFile {
    /// Entire decompressed resource including sprite banks.
    pub data: Vec<u8>,
    /// Texture archive's file offset.
    pub archive: usize,
    /// Texture headers in archive order.
    pub textures: Vec<Texture>,
}
impl TextureFile {
    /// Parse the root texture archive and all its headers.
    pub fn new(data: Vec<u8>) -> Result<Self> {
        let archive = u32_at(&data, 0)? as usize;
        let textures = (0..u16_at(&data, archive)? as usize)
            .map(|i| Texture::parse(&data, archive, i))
            .collect::<Result<_>>()?;
        Ok(Self {
            data,
            archive,
            textures,
        })
    }
    /// Borrow a texture's palette.
    pub fn tlut(&self, i: usize) -> &[u8] {
        let t = &self.textures[i];
        &self.data[t.tlut..t.tlut + t.colours * 2]
    }
    /// Find the 54 charID-ordered 50x50 CI8 HUD portraits and validate their palettes.
    pub fn portraits(&self) -> Result<Vec<usize>> {
        let out: Vec<_> = self
            .textures
            .iter()
            .filter(|t| (t.w, t.h, t.fmt) == (50, 50, 9))
            .map(|t| t.index)
            .collect();
        if out.len() != 54 {
            return Err(Error::new(format!(
                "portrait file: expected 54 50x50 CI8 textures, found {}",
                out.len()
            )));
        }
        for i in &out {
            let t = &self.textures[*i];
            if t.colours != 256 || t.tlut_fmt != 2 {
                return Err(Error::new(format!(
                    "portrait {} is not CI8 with a 256-entry RGB5A3 palette",
                    t.index
                )));
            }
        }
        Ok(out)
    }
    /// Replace a donor's HUD portrait pixels and recolour the source's palette.
    pub fn copy_portrait(&mut self, s: usize, c: usize, rc: &Recolour) -> Result<()> {
        let por = self.portraits()?;
        let src = self.textures[por[c]].clone();
        let dst = self.textures[por[s]].clone();
        if src.size != dst.size {
            return Err(Error::new("portrait sizes differ".into()));
        }
        self.data
            .copy_within(src.data..src.data + src.size, dst.data);
        let pal = rc.for_palette().recolour_tlut(self.tlut(por[c]))?;
        self.data[dst.tlut..dst.tlut + 512].copy_from_slice(&pal);
        Ok(())
    }
}
/// Check that both DOL portrait descriptors agree and reference an LZSS resource.
pub fn portrait_desc(dol: &Dol) -> Result<Descriptor> {
    let d = dol.desc(crate::constants::ADDR_PORTRAIT_DESC, 0)?;
    if dol.desc(crate::constants::ADDR_PORTRAIT_DESC2, 0)? != d {
        return Err(Error::new(
            "main.dol: the two portrait-file descriptor rows disagree (patched DOL?)".into(),
        ));
    }
    if d.0[0] != 0x40b || d.0[1] & 0x40000000 == 0 {
        return Err(Error::new(
            "main.dol: portrait file descriptor is not an LZSS file".into(),
        ));
    }
    Ok(d)
}
/// Expand the type-0 templates and type-2 delta records of a menu sprite-bank sequence.
pub fn frame_textures(data: &[u8], sequence: usize) -> Result<Vec<usize>> {
    let bank = u32_at(data, 4)? as usize;
    let table = bank + u32_at(data, bank + 8)? as usize;
    if sequence >= u32_at(data, table)? as usize {
        return Err(Error::new("sequence outside sprite bank".into()));
    }
    let seq = table + u32_at(data, table + 8 + sequence * 4)? as usize;
    if u32_at(data, seq)? & 0x7fffffff != 2 {
        return Err(Error::new(
            "expected header list plus one image list".into(),
        ));
    }
    let group = seq + u32_at(data, seq + 12)? as usize;
    let count = u16_at(data, group)? as usize;
    let stride = u16_at(data, group + 2)? as usize;
    let mut pos = group + 4;
    let template = data
        .get(pos..pos + stride)
        .ok_or_else(|| Error::new("truncated sprite template".into()))?;
    let mut frames = vec![None; count];
    for _ in 0..count {
        let kind = u16_at(data, pos)? & 0x7fff;
        let frame = u16_at(data, pos + 2)? as usize;
        let mut record = template.to_vec();
        let size = match kind {
            0 => stride,
            2 => {
                record[..4].copy_from_slice(&data[pos..pos + 4]);
                let changes = u16_at(data, pos + 4)? as usize;
                let size = u16_at(data, pos + 6)? as usize * 4;
                let values = pos + size - changes * 4;
                for i in 0..changes {
                    let dst = 4 + u16_at(data, pos + 8 + i * 2)? as usize * 4;
                    if dst + 4 > stride {
                        return Err(Error::new("delta outside expanded record".into()));
                    }
                    record[dst..dst + 4].copy_from_slice(&data[values + i * 4..values + i * 4 + 4]);
                }
                size
            }
            _ => {
                return Err(Error::new(format!(
                    "unexpected record type {kind} in a character list"
                )));
            }
        };
        if frame >= count {
            return Err(Error::new("character frames are not contiguous".into()));
        }
        if frames[frame].is_some() {
            return Err(Error::new("duplicate frame".into()));
        }
        frames[frame] = Some(u16_at(&record, 6)? as usize);
        pos += size;
    }
    frames
        .into_iter()
        .map(|f| f.ok_or_else(|| Error::new("character frames are not contiguous".into())))
        .collect()
}
/// A UI texture editor that allocates private palettes only from unreferenced buffers.
pub struct MenuTextures {
    /// Editable texture resource.
    pub tf: TextureFile,
    /// Palette bytes appended when no freed buffer fits.
    pub grown: usize,
    free: Vec<(usize, usize)>,
}
impl MenuTextures {
    /// Parse a CI menu resource and reject unsupported pixel formats.
    pub fn new(data: Vec<u8>) -> Result<Self> {
        let tf = TextureFile::new(data)?;
        for t in &tf.textures {
            if ![8, 9].contains(&t.fmt) {
                return Err(Error::new(format!(
                    "menu art: texture {} has unsupported format {}",
                    t.index, t.fmt
                )));
            }
        }
        Ok(Self {
            tf,
            grown: 0,
            free: Vec::new(),
        })
    }
    fn referenced(&self, start: usize, end: usize) -> bool {
        self.tf.textures.iter().any(|t| {
            [(t.data, t.size), (t.tlut, t.colours * 2)]
                .iter()
                .any(|(s, n)| *s < end && start < s + n)
        })
    }
    fn set(&mut self, i: usize, data: Option<usize>, tlut: Option<usize>) -> Result<()> {
        let t = &mut self.tf.textures[i];
        if let Some(d) = data {
            put_u32(&mut self.tf.data, t.hdr, (d - self.tf.archive) as u32)?;
            t.data = d;
        }
        if let Some(p) = tlut {
            put_u32(&mut self.tf.data, t.hdr + 4, (p - self.tf.archive) as u32)?;
            t.tlut = p;
        }
        Ok(())
    }
    fn alloc(&mut self, n: usize) -> usize {
        for (k, (s, e)) in self.free.iter().copied().enumerate() {
            if e.saturating_sub(s) >= n && !self.referenced(s, e) {
                self.free[k] = (align(s + n, 0x20), e);
                return s;
            }
        }
        let off = align(self.tf.data.len(), 0x20);
        self.tf.data.resize(off + n, 0);
        self.grown += n;
        off
    }
    /// Retarget a donor's image and optionally install a private recoloured palette.
    pub fn retarget(&mut self, dst: usize, src: usize, tlut: Option<&[u8]>) -> Result<()> {
        let d = self.tf.textures[dst].clone();
        let s = self.tf.textures[src].clone();
        if (d.w, d.h, d.fmt, d.colours, d.tlut_fmt) != (s.w, s.h, s.fmt, s.colours, s.tlut_fmt) {
            return Err(Error::new(format!(
                "menu art: textures {dst} and {src} differ in size/format"
            )));
        }
        self.set(dst, Some(s.data), Some(s.tlut))?;
        self.free.splice(
            0..0,
            [(d.tlut, d.tlut + d.colours * 2), (d.data, d.data + d.size)],
        );
        let Some(tlut) = tlut else {
            return Ok(());
        };
        if tlut == self.tf.tlut(src) {
            return Ok(());
        }
        if tlut.len() != s.colours * 2 {
            return Err(Error::new("palette size".into()));
        }
        let off = self.alloc(tlut.len());
        self.tf.data[off..off + tlut.len()].copy_from_slice(tlut);
        self.set(dst, None, Some(off))
    }
}
/// Copy names and recoloured mini/grid portraits using the resources' validated frame mappings.
pub fn patch_menu_art(
    common: Vec<u8>,
    grid: Vec<u8>,
    srcs: &[usize],
    clones: &[(usize, Recolour)],
) -> Result<(MenuTextures, MenuTextures)> {
    let names = frame_textures(&common, 0x82)?;
    let mini = frame_textures(&common, 0x83)?;
    let portraits = frame_textures(&grid, 0x19)?;
    if names.len() < 54
        || mini.len() < 54
        || portraits.len() < 54
        || (0..54).any(|c| {
            names[c] != if c < 29 { c } else { c + 28 }
                || mini[c] != 153 + c
                || portraits[c] != 4 + c
        })
    {
        return Err(Error::new("menu art: the name/picture/portrait frame lists are not the retail ones (patched disc?)".into()));
    }
    let mut ce = MenuTextures::new(common)?;
    let mut ge = MenuTextures::new(grid)?;
    for ((s, _), &c) in clones.iter().zip(srcs) {
        ce.retarget(names[*s], names[c], None)?;
    }
    for ((s, rc), &c) in clones.iter().zip(srcs) {
        let pal = rc.for_palette();
        let cp = pal.recolour_tlut(ce.tf.tlut(mini[c]))?;
        let gp = pal.recolour_tlut(ge.tf.tlut(portraits[c]))?;
        ce.retarget(mini[*s], mini[c], Some(&cp))?;
        ge.retarget(portraits[*s], portraits[c], Some(&gp))?;
    }
    Ok((ce, ge))
}
/// Retail name-box colour label of a charID: `fn_2_74F40`'s switch (menus .text 0x75440) picks
/// frame 1 red, 2 blue, 3 yellow, 4 green, 5 purple, 6 black of pane 0xAE + side (common
/// sequence 0x7B); 0 is the plain box of characters without colour variants.
pub fn colour_label(c: usize) -> usize {
    for (lab, ids) in [
        (1, &[13, 16, 20, 22, 25, 34, 42, 50, 52][..]),
        (2, &[21, 24, 29, 33, 44, 51, 53]),
        (3, &[23, 30, 36, 45]),
        (4, &[12, 26, 27, 31, 35, 43, 46, 49]),
        (5, &[32]),
        (6, &[47]),
    ] {
        if ids.contains(&c) {
            return lab;
        }
    }
    0
}
/// Name of a name-box label for log lines.
pub fn label_name(label: usize) -> &'static str {
    ["plain", "red", "blue", "yellow", "green", "purple", "black"][label]
}
/// The name-box label of the colour preset nearest to `hue` (red and orange -> red, yellow ->
/// yellow, green -> green, cyan and blue -> blue, purple and pink -> purple); `None` for a spec
/// without a hue. Black (6) is never chosen.
pub fn label_for_hue(hue: Option<f64>) -> Option<usize> {
    let hue = hue?;
    let label = |p: &str| match p {
        "red" | "orange" => 1,
        "cyan" | "blue" => 2,
        "yellow" => 3,
        "green" => 4,
        _ => 5,
    };
    crate::constants::PRESETS
        .iter()
        .min_by(|a, b| {
            crate::colour::hue_distance(hue, a.1).total_cmp(&crate::colour::hue_distance(hue, b.1))
        })
        .map(|p| label(p.0))
}
/// Point donor colour-word (name-box) switch entries at new labels, after checking the retail
/// table; entries already holding their label are left alone. Returns the edited addend offsets.
pub fn patch_colour_word(rel: &mut [u8], labels: &[(usize, usize)]) -> Result<Vec<usize>> {
    let cases = [
        0x7559c, 0x7556c, 0x75574, 0x7557c, 0x75584, 0x7558c, 0x75594,
    ];
    let hdr = rel_header(rel)?;
    let text = hdr.sections[1].0 as usize;
    for (lab, case) in cases.iter().enumerate() {
        if u32_at(rel, text + case)? != 0x38000000 | lab as u32 {
            return Err(Error::new(format!(
                "menus.rel: fn_2_74F40's colour-word case {lab} is not li r0, {lab}"
            )));
        }
    }
    let mut found = std::collections::BTreeMap::new();
    for r in rel_self_relocs(rel)? {
        if r.section == Some(5) && (0x2d844..0x2d844 + 4 * 42).contains(&r.offset) {
            let c = 12 + (r.offset as usize - 0x2d844) / 4;
            if r.kind != 1 || r.target_section != 1 || r.addend != cases[colour_label(c)] as u32 {
                return Err(Error::new(format!(
                    "menus.rel: colour-word jump-table entry for charID {c} is not retail"
                )));
            }
            found.insert(c, r.entry);
        }
    }
    if found.keys().copied().collect::<Vec<_>>() != (12..54).collect::<Vec<_>>() {
        return Err(Error::new(
            "menus.rel: colour-word jump table not found".into(),
        ));
    }
    let mut out = Vec::new();
    for (s, label) in labels {
        if colour_label(*s) != *label {
            let p = found.get(s).ok_or_else(|| {
                Error::new(format!(
                    "menus.rel: charID {s} has no colour-word jump-table entry"
                ))
            })? + 4;
            put_u32(rel, p, cases[*label] as u32)?;
            out.push(p);
        }
    }
    Ok(out)
}
/// menus.rel `.data` offset of `menu_char_a` (54 x 16-byte disc descriptors, charID-keyed): the
/// 3D character models of the captain/teammate select screens (`fn_2_18398` picks the charID,
/// `fn_2_18148` loads `menu_char_a[charID]` by ARAMTransfer).
pub const MENU_MODELS: usize = 0x241c;
/// Point each donor's `menu_char_a` row at the source's model, after checking that the table is
/// the retail one (54 distinct LZSS rows). Returns the edited rows' file offsets.
/// The select-screen preview buffer stride (`fn_2_17C88` / `fn_2_17ED8`): the largest
/// `menu_char_a[charID]` unpacked size over stat rows 0..52 only (row 53 is never scanned),
/// rounded up to 32 B. `stat_ids` are the stats block's per-row charIDs (+0x24).
pub fn menu_model_stride(rel: &[u8], stat_ids: &[i16]) -> Result<usize> {
    let table = rel_header(rel)?.sections[5].0 as usize + MENU_MODELS;
    let mut stride = 0;
    for id in stat_ids.iter().take(53) {
        if (0..54).contains(id) {
            let size = (u32_at(rel, table + *id as usize * 16 + 4)? & 0x0fffffff) as usize;
            stride = stride.max(align(size, 32));
        }
    }
    Ok(stride)
}
/// A donor that must keep its own select-screen model.
pub struct KeptMenuModel {
    /// The original slot whose descriptor was kept.
    pub slot: usize,
    /// The explanation shown in the build log.
    pub reason: &'static str,
}

/// Redirect compatible select-screen model descriptors. Preserve the retail descriptor when
/// a model cannot be previewed in that slot or would exceed the patched preview buffer.
pub fn patch_menu_models(
    rel: &mut [u8],
    donors: &[(usize, usize)],
    stat_ids: &[i16],
) -> Result<(Vec<usize>, Vec<KeptMenuModel>)> {
    let hdr = rel_header(rel)?;
    let (data, size) = hdr.sections[5];
    let table = data as usize + MENU_MODELS;
    if (size as usize) < MENU_MODELS + 54 * 16 {
        return Err(Error::new(
            "menus.rel: .data is too small for the menu model table".into(),
        ));
    }
    let mut offsets = std::collections::BTreeSet::new();
    for k in 0..54 {
        let row = table + k * 16;
        let (w0, w1, w2, w3) = (
            u32_at(rel, row)?,
            u32_at(rel, row + 4)?,
            u32_at(rel, row + 8)?,
            u32_at(rel, row + 12)?,
        );
        if w0 != 0x40b || w1 & 0xf0000000 != 0x40000000 || w2 == 0 || w2 % 0x800 != 0 || w3 == 0 {
            return Err(Error::new(format!(
                "menus.rel: menu model row {k} is not a retail descriptor"
            )));
        }
        offsets.insert(w2);
    }
    if offsets.len() != 54 {
        return Err(Error::new(
            "menus.rel: menu model rows share files (patched disc?)".into(),
        ));
    }
    // donors are (slot, the character it copies); sources are never slots, so their rows stay clean
    let old = rel.to_vec();
    let mut skipped = Vec::new();
    let mut redirected = Vec::new();
    for &(s, c) in donors {
        // Highlighting Luigi as player one's captain exits Exhibition with Petey's menu
        // model. Keep this one retail descriptor. The in-game body is separate.
        if (s, c) == (1, 38) {
            skipped.push(KeptMenuModel {
                slot: s,
                reason: "Petey's select model cannot be used in Luigi's captain slot",
            });
            continue;
        }
        rel.copy_within(table + c * 16..table + c * 16 + 16, table + s * 16);
        redirected.push((s, c));
    }
    let stride = menu_model_stride(rel, stat_ids)?;
    let mut out = Vec::new();
    for (s, c) in redirected {
        let row = table + s * 16;
        let need = align(
            (u32_at(&old, table + c * 16 + 4)? & 0x0fffffff) as usize,
            32,
        );
        if need > stride {
            rel[row..row + 16].copy_from_slice(&old[row..row + 16]);
            skipped.push(KeptMenuModel {
                slot: s,
                reason: "the source model exceeds the select screen's preview buffer",
            });
        } else {
            out.push(row);
        }
    }
    Ok((out, skipped))
}
/// menus.rel `.data` offset of the second per-character menu model table (`lbl_2_data_2FA60`,
/// 54 x 16-byte disc descriptors, larger files than `menu_char_a`'s; `menu_char_c` in
/// `tools/datamap/catalog.py`). `fn_2_8E6A4` loads row `lbl_2_data_2FDC0[unique index]`, one of
/// the 32 base charIDs, for the character picked on a 32-character grid (`fn_2_5A224`; which
/// screen that is was not identified), then `fn_2_8D9DC` / `fn_2_8D270` set the model up from the
/// main.dol tables of that charID, which a clone has replaced with its source's. Rows of
/// colour-variant charIDs are never read.
pub const MENU_MODELS_C: usize = 0x2fa60;
/// Point each donor's `MENU_MODELS_C` row at its source's file. `donors` are (slot, the character
/// it copies), the pairs whose `menu_char_a` row `patch_menu_models` redirected, so both menu
/// models of a slot stay the same character (Petey in Luigi's slot keeps Luigi in both; whether
/// this scene has that problem too is untested). Returns the edited rows' file offsets.
///
/// No size check is needed: `fn_2_8E6A4` passes `ARAMTransfer` a null destination, which
/// allocates the file's own unpacked size (retail row 1, 0x62C34 B, is already larger than the
/// 0x61CC0 B slot `fn_2_8DCD8` sizes from the 13-row scene table at 0x2F990).
///
/// Retail row 22 (Red Pianta, never read) names Red Paratroopa's file, the same descriptor as
/// row 20, so a Red Pianta clone gets row 21, the file retail shows for the Pianta family.
pub fn patch_menu_models_c(rel: &mut [u8], donors: &[(usize, usize)]) -> Result<Vec<usize>> {
    let (data, size) = rel_header(rel)?.sections[5];
    let table = data as usize + MENU_MODELS_C;
    if (size as usize) < MENU_MODELS_C + 54 * 16 {
        return Err(Error::new(
            "menus.rel: .data is too small for the second menu model table".into(),
        ));
    }
    for k in 0..54 {
        let row = table + k * 16;
        let (w0, w1, w2, w3) = (
            u32_at(rel, row)?,
            u32_at(rel, row + 4)?,
            u32_at(rel, row + 8)?,
            u32_at(rel, row + 12)?,
        );
        if w0 != 0x40b || w1 & 0xf0000000 != 0x40000000 || w2 == 0 || w2 % 0x800 != 0 || w3 == 0 {
            return Err(Error::new(format!(
                "menus.rel: second menu model row {k} is not a retail descriptor"
            )));
        }
    }
    // A source is never a slot, but row 21 (used for a Red Pianta clone) can be one.
    let old = rel[table..table + 54 * 16].to_vec();
    let mut out = Vec::new();
    for &(s, c) in donors {
        let from = if c == 22 { 21 } else { c };
        let row = table + s * 16;
        rel[row..row + 16].copy_from_slice(&old[from * 16..from * 16 + 16]);
        out.push(row);
    }
    Ok(out)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn second_menu_models_follow_the_source() {
        let mut rel = vec![0u8; 0x100 + MENU_MODELS_C + 54 * 16 + 0x80];
        put_u32(&mut rel, 0xc, 6).unwrap();
        put_u32(&mut rel, 0x10, 0x40).unwrap();
        put_u32(&mut rel, 0x40 + 5 * 8, 0x100).unwrap();
        put_u32(
            &mut rel,
            0x40 + 5 * 8 + 4,
            (MENU_MODELS_C + 54 * 16 + 0x80) as u32,
        )
        .unwrap();
        let table = 0x100 + MENU_MODELS_C;
        for k in 0..54 {
            // like retail, row 22 repeats row 20
            let file = if k == 22 { 20 } else { k as u32 };
            let row = table + k * 16;
            put_u32(&mut rel, row, 0x40b).unwrap();
            put_u32(&mut rel, row + 4, 0x40001000 + file).unwrap();
            put_u32(&mut rel, row + 8, 0x800 * (file + 1)).unwrap();
            put_u32(&mut rel, row + 12, 0x100).unwrap();
        }
        // the 32 base charIDs that follow the table (lbl_2_data_2FDC0) must not move
        for k in 0..32 {
            put_u32(&mut rel, table + 54 * 16 + k * 4, k as u32).unwrap();
        }
        let clean = rel.clone();
        let row = |rel: &[u8], k: usize| rel[table + k * 16..table + k * 16 + 16].to_vec();
        // Luigi's slot is Mario, Blue Pianta's slot is Bowser, Mario... and a Red Pianta clone
        let rows = patch_menu_models_c(&mut rel, &[(1, 0), (21, 9), (14, 22)]).unwrap();
        assert_eq!(rows, vec![table + 16, table + 21 * 16, table + 14 * 16]);
        assert_eq!(row(&rel, 1), row(&clean, 0));
        assert_eq!(row(&rel, 21), row(&clean, 9));
        // Red Pianta's own row is Paratroopa's file: the family's clean row 21 is used instead
        assert_eq!(row(&rel, 14), row(&clean, 21));
        for k in (0..54).filter(|k| ![1, 21, 14].contains(k)) {
            assert_eq!(row(&rel, k), row(&clean, k), "row {k}");
        }
        assert_eq!(rel[..table], clean[..table]);
        assert_eq!(rel[table + 54 * 16..], clean[table + 54 * 16..]);
        // no donors, nothing written; a broken row or a short section is refused
        let mut same = clean.clone();
        assert!(patch_menu_models_c(&mut same, &[]).unwrap().is_empty());
        assert_eq!(same, clean);
        let mut bad = clean.clone();
        put_u32(&mut bad, table + 5 * 16, 0).unwrap();
        assert!(
            patch_menu_models_c(&mut bad, &[(1, 0)])
                .err()
                .unwrap()
                .message
                .contains("row 5 is not a retail descriptor")
        );
        let mut short = clean.clone();
        put_u32(
            &mut short,
            0x40 + 5 * 8 + 4,
            (MENU_MODELS_C + 54 * 16 - 1) as u32,
        )
        .unwrap();
        assert!(patch_menu_models_c(&mut short, &[(1, 0)]).is_err());
    }
    #[test]
    fn name_box_labels() {
        let spec = |s: &str| label_for_hue(Recolour::new(s).unwrap().hue());
        for (preset, label) in [
            ("red", 1),
            ("orange", 1),
            ("yellow", 3),
            ("green", 4),
            ("cyan", 2),
            ("blue", 2),
            ("purple", 5),
            ("pink", 5),
        ] {
            assert_eq!(
                spec(&format!("hue={preset},keeplum=0.5")),
                Some(label),
                "{preset}"
            );
            assert_eq!(spec(preset), Some(label), "{preset}");
        }
        assert_eq!(spec("hue=0.000,keeplum=0.5"), Some(1));
        assert_eq!(spec("hue=0.317,sat=1.1"), Some(4));
        assert_eq!(spec("hue=0.97"), Some(1));
        assert_eq!(spec("hue=0.7"), Some(5));
        assert_eq!(spec("keeplum=0.5"), None);
        assert_eq!(
            [30, 32, 42, 47, 48, 0].map(colour_label),
            [3, 5, 1, 6, 0, 0]
        );
        assert_eq!(label_name(5), "purple");
    }
    #[test]
    fn menu_models_refuse_non_retail() {
        let mut rel = vec![0u8; 0x100 + 0x60 + MENU_MODELS + 54 * 16];
        // a REL header with six sections; section 5 (.data) at 0x100
        put_u32(&mut rel, 0xc, 6).unwrap();
        put_u32(&mut rel, 0x10, 0x40).unwrap();
        put_u32(&mut rel, 0x40 + 5 * 8, 0x100).unwrap();
        put_u32(&mut rel, 0x40 + 5 * 8 + 4, (MENU_MODELS + 54 * 16) as u32).unwrap();
        let table = 0x100 + MENU_MODELS;
        for k in 0..54 {
            let row = table + k * 16;
            put_u32(&mut rel, row, 0x40b).unwrap();
            put_u32(&mut rel, row + 4, 0x40001000).unwrap();
            put_u32(&mut rel, row + 8, 0x800 * (k as u32 + 1)).unwrap();
            put_u32(&mut rel, row + 12, 0x100).unwrap();
        }
        assert_eq!(rel_header(&rel).unwrap().sections[5].0, 0x100);
        let ids: Vec<i16> = (0..54).collect();
        let mut captain = rel.clone();
        let (edits, kept) =
            patch_menu_models(&mut captain, &[(1, 38), (29, 38), (32, 2)], &ids).unwrap();
        assert_eq!(edits, vec![table + 29 * 16, table + 32 * 16]);
        assert_eq!(kept.len(), 1);
        assert_eq!(kept[0].slot, 1);
        assert_eq!(captain[table + 16..table + 32], rel[table + 16..table + 32]);
        assert_eq!(
            captain[table + 29 * 16..table + 30 * 16],
            rel[table + 38 * 16..table + 39 * 16]
        );
        let (rows, skipped) = patch_menu_models(&mut rel, &[(30, 2), (32, 2)], &ids).unwrap();
        assert_eq!(rows, vec![table + 30 * 16, table + 32 * 16]);
        assert!(skipped.is_empty());
        assert_eq!(
            rel[table + 30 * 16..table + 31 * 16],
            rel[table + 32..table + 48]
        );
        assert!(
            patch_menu_models(&mut rel, &[(31, 2)], &ids)
                .err()
                .unwrap()
                .message
                .contains("share files")
        );
        // Preview stride: rows 0..52 only. Make charID 3's model the largest (0x2001 -> 0x2020)
        // and let no stat row 0..52 name charID 3: a clone of 3 on slot 53 does not fit.
        let mut rel2 = rel.clone();
        for k in 0..54 {
            put_u32(&mut rel2, table + k * 16 + 8, 0x800 * (k as u32 + 1)).unwrap();
        }
        put_u32(&mut rel2, table + 3 * 16 + 4, 0x40002001).unwrap();
        let mut ids: Vec<i16> = (0..54).collect();
        assert_eq!(menu_model_stride(&rel2, &ids).unwrap(), 0x2020);
        ids[3] = 4;
        assert_eq!(menu_model_stride(&rel2, &ids).unwrap(), 0x1000);
        let before = rel2.clone();
        let (rows, skipped) = patch_menu_models(&mut rel2, &[(53, 3)], &ids).unwrap();
        assert!(rows.is_empty());
        assert_eq!(skipped.len(), 1);
        assert_eq!(skipped[0].slot, 53);
        assert_eq!(rel2, before);
        // A donor inside rows 0..52 is scanned, so its new size counts and it fits.
        let (rows, skipped) = patch_menu_models(&mut rel2, &[(5, 3)], &ids).unwrap();
        assert_eq!((rows.len(), skipped.len()), (1, 0));
    }
}
