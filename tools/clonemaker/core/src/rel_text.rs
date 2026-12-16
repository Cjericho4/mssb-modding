//! GYQE01 REL text sections and section-relative branches.
use crate::binary::{put_u32, rel_header, u16_at, u32_at};
use crate::{Error, Result};

pub(crate) fn branch(from: usize, to: usize) -> u32 {
    // Every target is in the same <2 MiB text section. Branch without changing LR.
    0x48000000 | (to.wrapping_sub(from) as u32 & 0x03fffffc)
}

/// Every text-section word that OSLink rewrites when it applies any import's relocations.
pub(crate) fn relocated_text_words(rel: &[u8]) -> Result<std::collections::BTreeSet<usize>> {
    let mut out = std::collections::BTreeSet::new();
    for (_, stream) in rel_header(rel)?.imports {
        let mut p = stream as usize;
        let (mut section, mut offset) = (0u8, 0usize);
        loop {
            let delta = u16_at(rel, p)? as usize;
            let word = u16_at(rel, p + 2)?;
            match (word >> 8) as u8 {
                203 => break,
                202 => (section, offset) = (word as u8, 0),
                kind => {
                    offset += delta;
                    if kind != 201 && section == 1 {
                        out.insert(offset & !3);
                    }
                }
            }
            p += 8;
        }
    }
    Ok(out)
}

pub(crate) struct RelText {
    module: u32,
    pub(crate) retail_size: usize,
}

pub(crate) const GAME_TEXT: RelText = RelText {
    module: 3,
    retail_size: 0x16e3a4,
};

pub(crate) const CHALLENGE_TEXT: RelText = RelText {
    module: 1,
    retail_size: 0x29c5c,
};

pub(crate) const MENUS_TEXT: RelText = RelText {
    module: 2,
    retail_size: 0x96d94,
};

impl RelText {
    fn unexpected(&self) -> Error {
        Error::new(format!(
            "Unrecognized GYQE01 layout for module {}.",
            self.module
        ))
    }

    pub(crate) fn bounds(&self, rel: &[u8]) -> Result<(usize, usize)> {
        let section_table = u32_at(rel, 0x10)? as usize;
        let text_entry = section_table + 8;
        let text = u32_at(rel, text_entry)?;
        let text_start = (text & !1) as usize;
        let text_len = u32_at(rel, text_entry + 4)? as usize;
        let imports = u32_at(rel, 0x28)? as usize;
        let import_size = u32_at(rel, 0x2c)? as usize;
        if u32_at(rel, 0)? != self.module
            || u32_at(rel, 0x1c)? != 3
            || section_table != 0x4c
            || u32_at(rel, 0x0c)? != 17
            || text != 0xd5
            || text_len < self.retail_size
            || !text_len.is_multiple_of(4)
            || text_start + text_len > imports
            || imports + import_size > rel.len()
            || import_size != 16
        {
            return Err(self.unexpected());
        }
        Ok((text_start, text_len))
    }

    /// Append to executable section 1 so OSLink flushes the new instructions. Keep all existing
    /// section-relative addresses, relocation records and section alignments intact.
    pub(crate) fn append(&self, rel: &mut Vec<u8>, mut extra: Vec<u8>) -> Result<()> {
        let (text_start, text_len) = self.bounds(rel)?;
        let section_table = 0x4c;
        let text_entry = section_table + 8;
        let end = text_start + text_len;
        let imports = u32_at(rel, 0x28)? as usize;
        extra.resize(extra.len().next_multiple_of(32), 0);
        let growth = extra.len() as u32;
        // Shift file offsets only. Section-relative relocation sites and addends stay valid.
        let mut fields = Vec::new();
        for index in 2..17 {
            let field = section_table + index * 8;
            let old = u32_at(rel, field)?;
            if old != 0 {
                if ((old & !1) as usize) < end {
                    return Err(self.unexpected());
                }
                fields.push((field, old));
            }
        }
        for field in (imports + 4..imports + 16)
            .step_by(8)
            .chain([0x24, 0x28, 0x48])
        {
            let old = u32_at(rel, field)?;
            if (old as usize) < end || (old as usize) > rel.len() {
                return Err(self.unexpected());
            }
            fields.push((field, old));
        }
        for (field, old) in fields {
            put_u32(rel, field, old + growth)?;
        }
        put_u32(rel, text_entry + 4, text_len as u32 + growth)?;
        rel.splice(end..end, extra);
        Ok(())
    }
}
