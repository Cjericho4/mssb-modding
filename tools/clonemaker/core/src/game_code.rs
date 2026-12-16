//! Keep game.rel and every retail section at the same size and address.
//! Rio reads gameplay state at fixed addresses. OSLink allocates BSS separately.
use crate::binary::{put_u32, rel_header, u16_at, u32_at};
use crate::rel_text::GAME_TEXT;
use crate::{Error, Result};

const SECTION: usize = 7;
const HEADER: usize = 0x4c + SECTION * 8;
const SPACE: usize = 1280;
const TEXT: usize = 0xd4;

fn invalid() -> Error {
    Error::new("Cannot preserve the GYQE01 game module layout.".into())
}

pub(crate) struct GameCode {
    start: usize,
    bytes: Vec<u8>,
}

impl GameCode {
    pub(crate) fn new(rel: &[u8]) -> Result<Self> {
        if GAME_TEXT.bounds(rel)? != (TEXT, GAME_TEXT.retail_size)
            || u32_at(rel, HEADER)? != 0
            || u32_at(rel, HEADER + 4)? != 0
            || !rel.len().is_multiple_of(4)
            || rel.len() >= 0x02000000
        {
            return Err(invalid());
        }
        Ok(Self {
            start: rel.len() - SPACE,
            bytes: Vec::new(),
        })
    }

    pub(crate) fn next(&self) -> usize {
        self.start - TEXT + self.bytes.len()
    }

    pub(crate) fn push(&mut self, extra: Vec<u8>) {
        self.bytes.extend(extra);
    }

    pub(crate) fn install(self, rel: &mut [u8]) -> Result<()> {
        if self.bytes.is_empty() {
            return Ok(());
        }
        if self.bytes.len() > SPACE || self.start + SPACE != rel.len() {
            return Err(invalid());
        }
        let header = rel_header(rel)?;
        let [(3, local), (0, dol)] = header.imports[..] else {
            return Err(invalid());
        };
        let first = dol as usize;
        if local >= dol
            || first >= self.start
            || u32_at(rel, first)? != 0xca01
            || u32_at(rel, rel.len() - 8)? != 0xcb00
        {
            return Err(invalid());
        }
        // Only ADDR16_LO and ADDR16_HA against the fixed DOL are independent
        // of module placement. Keep every REL24 for OSLink and carry each
        // removed record's delta into the next retained relocation.
        let mut rewritten = Vec::new();
        let mut writes = Vec::new();
        let mut offset = 0usize;
        let mut carry = 0usize;
        for pos in (first + 8..rel.len() - 8).step_by(8) {
            let delta = u16_at(rel, pos)? as usize;
            let kind = u16_at(rel, pos + 2)? & 0xff00;
            let value = u32_at(rel, pos + 4)?;
            offset += delta;
            carry += delta;
            if offset >= GAME_TEXT.retail_size
                || carry > 65535
                || !matches!(kind, 0x400 | 0x600 | 0xa00)
            {
                return Err(invalid());
            }
            if writes.len() < SPACE / 8 + 1
                && kind != 0xa00
                && offset % 4 == 2
                && carry + u16_at(rel, pos + 8)? as usize <= 65535
            {
                let half = if kind == 0x600 {
                    value.wrapping_add(0x8000) >> 16
                } else {
                    value
                };
                writes.push((TEXT + offset, half as u16));
            } else {
                rewritten.extend_from_slice(&(carry as u16).to_be_bytes());
                rewritten.extend_from_slice(&rel[pos + 2..pos + 8]);
                carry = 0;
            }
        }
        // An executable SECTION record makes OSLink flush the code cache.
        rewritten.extend_from_slice(&[
            0,
            0,
            202,
            SECTION as u8,
            0,
            0,
            0,
            0,
            0,
            0,
            203,
            0,
            0,
            0,
            0,
            0,
        ]);
        if first + 8 + rewritten.len() != self.start {
            return Err(invalid());
        }
        for (pos, half) in writes {
            rel[pos..pos + 2].copy_from_slice(&half.to_be_bytes());
        }
        rel[first + 8..self.start].copy_from_slice(&rewritten);
        put_u32(rel, HEADER, self.start as u32 | 1)?;
        put_u32(rel, HEADER + 4, self.bytes.len() as u32)?;
        rel[self.start..].fill(0);
        rel[self.start..self.start + self.bytes.len()].copy_from_slice(&self.bytes);
        Ok(())
    }
}

#[cfg(test)]
pub(crate) fn fixture_imports(rel: &mut Vec<u8>) {
    let imports = u32_at(rel, 0x28).unwrap() as usize;
    put_u32(rel, imports, 3).unwrap();
    put_u32(rel, imports + 8, 0).unwrap();
    let stream = u32_at(rel, imports + 12).unwrap() as usize;
    rel.truncate(stream);
    rel.extend_from_slice(&[0, 0, 202, 1, 0, 0, 0, 0]);
    for i in 0..=SPACE / 8 {
        rel.extend_from_slice(&[
            0,
            if i == 0 { 2 } else { 4 },
            if i % 2 == 0 { 6 } else { 4 },
            9,
            0x80,
            0x11,
            0x80,
            0x01,
        ]);
    }
    rel.extend_from_slice(&[0, 2, 10, 4, 0x80, 1, 2, 0, 0, 0, 203, 0, 0, 0, 0, 0]);
}
