//! Reading and writing big-endian numbers, as both consoles store them.
use sha2::{Digest, Sha256};

pub fn u16be(b: &[u8], o: usize) -> u16 {
    u16::from_be_bytes([b[o], b[o + 1]])
}
pub fn i16be(b: &[u8], o: usize) -> i16 {
    u16be(b, o) as i16
}
pub fn u32be(b: &[u8], o: usize) -> u32 {
    u32::from_be_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]])
}
/// The same as `u32be`, as a place in a file.
pub fn at(b: &[u8], o: usize) -> usize {
    u32be(b, o) as usize
}
pub fn f32be(b: &[u8], o: usize) -> f64 {
    f32::from_bits(u32be(b, o)) as f64
}
pub fn align(n: usize, to: usize) -> usize {
    n.div_ceil(to) * to
}
pub fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}
pub fn sha(b: &[u8]) -> String {
    hex(&Sha256::digest(b))
}

/// A growing file. Places are filled in later with `put32` and `put16`.
#[derive(Default)]
pub struct Out(pub Vec<u8>);

impl Out {
    pub fn len(&self) -> usize {
        self.0.len()
    }
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
    pub fn align(&mut self, to: usize) -> usize {
        self.0.resize(align(self.0.len(), to), 0);
        self.0.len()
    }
    pub fn zeros(&mut self, n: usize) -> usize {
        self.bytes(&vec![0; n])
    }
    /// Append bytes and say where they start.
    pub fn bytes(&mut self, b: &[u8]) -> usize {
        self.0.extend_from_slice(b);
        self.0.len() - b.len()
    }
    pub fn b(&mut self, v: usize) -> &mut Self {
        self.0.push(v as u8);
        self
    }
    pub fn h(&mut self, v: usize) -> &mut Self {
        debug_assert!(v < 65536);
        self.0.extend((v as u16).to_be_bytes());
        self
    }
    pub fn w(&mut self, v: usize) -> &mut Self {
        self.0.extend((v as u32).to_be_bytes());
        self
    }
    pub fn f(&mut self, v: f64) -> &mut Self {
        self.0.extend((v as f32).to_be_bytes());
        self
    }
    pub fn put32(&mut self, o: usize, v: usize) {
        self.0[o..o + 4].copy_from_slice(&(v as u32).to_be_bytes());
    }
    pub fn put(&mut self, o: usize, b: &[u8]) {
        self.0[o..o + b.len()].copy_from_slice(b);
    }
}
