//! Reading RVZ files, on made-up discs: the test writes them itself after the description of the format.
use sluggers::image::{Image, Kind, kind};
use std::path::{Path, PathBuf};

fn put(b: &mut [u8], o: usize, v: u32) {
    b[o..o + 4].copy_from_slice(&v.to_be_bytes());
}
/// The start of a disc: ID, mark, a program of 0x40 bytes and one file.
fn disc(id: &str, wii: bool, file: &[u8]) -> Vec<u8> {
    let k = if wii { 2 } else { 0 };
    let mut d = vec![0; 0x3000];
    d[..6].copy_from_slice(id.as_bytes());
    if wii {
        put(&mut d, 0x18, 0x5D1C9EA3)
    } else {
        put(&mut d, 0x1C, 0xC2339F3D)
    }
    [(0x420, 0x1000 >> k), (0x424, 0x2000 >> k), (0x428, 40 >> k)].into_iter().for_each(|(o, v)| put(&mut d, o, v));
    [(0x1000, 0x100), (0x1048, 0x80003000), (0x1090, 0x40)].into_iter().for_each(|(o, v)| put(&mut d, o, v));
    d[0x1100..0x1140].fill(7);
    // two entries: the root and the file
    [(0x2000, 0x0100_0000), (0x2008, 2), (0x200C, 0), (0x2010, 0x3000 >> k), (0x2014, file.len() as u32)].into_iter().for_each(|(o, v)| put(&mut d, o, v));
    d[0x2018..0x2021].copy_from_slice(b"big.dat\0\0");
    d.extend(file);
    d
}
fn zip(b: &[u8]) -> Vec<u8> {
    ruzstd::encoding::compress_to_vec(b, ruzstd::encoding::CompressionLevel::Fastest)
}
/// Writes an RVZ file. A Wii disc gets another part first, as real ones have.
fn rvz(data: &[u8], wii: bool, zstd: bool, chunk: usize, packed: bool) -> Vec<u8> {
    let step = if wii { chunk / 0x8000 * 0x7C00 } else { chunk };
    let mut out = vec![0; 0x48 + 0xDC];
    let mut groups = vec![];
    let other = vec![9u8; 0x7C00];
    for (n, piece) in (if wii { vec![&other[..]] } else { vec![] }).into_iter().chain(data.chunks(step)).enumerate() {
        let mut body = vec![];
        let marked = packed && n % 2 == 0;
        if marked {
            // the first half as it is, the second half as padding if it is all zeros
            let half = piece.len() / 2;
            let zero = piece[half..].iter().all(|b| *b == 0);
            body.extend((half as u32).to_be_bytes());
            body.extend(&piece[..half]);
            body.extend(((piece.len() - half) as u32 | if zero { 1 << 31 } else { 0 }).to_be_bytes());
            body.extend(if zero { &[5; 68][..] } else { &piece[half..] });
        } else {
            body.extend(piece);
        }
        // Wii pieces start with a list of checksum differences: here one entry, and none in every third piece
        let mut list = vec![];
        if wii {
            for _ in 0..(chunk >> 21).max(1) {
                list.extend(if n % 3 == 0 { vec![0, 0] } else { [vec![0, 1], vec![3; 22]].concat() });
            }
        }
        let size = body.len();
        let zipped = zstd && n % 4 != 1;
        if !zipped {
            list.resize(list.len().next_multiple_of(4), 0);
        }
        let body = [list, body].concat();
        let body = if zipped { zip(&body) } else { body };
        out.resize(out.len().next_multiple_of(4), 0);
        groups.push([out.len() as u32 / 4, body.len() as u32 | if zipped { 1 << 31 } else { 0 }, if marked { size as u32 } else { 0 }]);
        out.extend(body);
    }
    let mut table = |b: Vec<u8>, zipped: bool| {
        out.resize(out.len().next_multiple_of(4), 0);
        let b = if zipped { zip(&b) } else { b };
        out.extend(&b);
        (out.len() - b.len(), b.len() as u32)
    };
    let words = |w: &[u32]| w.iter().flat_map(|x| x.to_be_bytes()).collect::<Vec<u8>>();
    let count = groups.len() as u32;
    let g = table(words(&groups.concat()), zstd);
    let mut h = vec![0; 0xDC];
    [(0, if wii { 2 } else { 1 }), (4, if zstd { 5 } else { 0 }), (12, chunk as u32), (0xC4, count), (0xCC, g.0 as u32), (0xD0, g.1)]
        .into_iter()
        .for_each(|(o, v)| put(&mut h, o, v));
    if wii {
        h[16..22].copy_from_slice(b"RMBE01");
        let sectors = (data.len() / 0x7C00) as u32;
        let pieces = count - 1;
        // the game's part in two stretches: the first piece, and the rest
        let first = ((chunk / 0x8000) as u32).min(sectors);
        let part = |a: [u32; 8]| [vec![0; 16], words(&a)].concat();
        let p = table([part([2, 1, 0, 1, 3, 0, 0, 0]), part([100, first, 1, 1, 100 + first, sectors - first, 2, pieces - 1])].concat(), false);
        [(0x90, 2), (0x94, 0x30), (0x9C, p.0 as u32)].into_iter().for_each(|(o, v)| put(&mut h, o, v));
    } else {
        h[16..0x90].copy_from_slice(&data[..0x80]);
        let r = table(words(&[0, 0x80, 0, data.len() as u32 - 0x80, 0, count]), zstd);
        [(0xB4, 1), (0xBC, r.0 as u32), (0xC0, r.1)].into_iter().for_each(|(o, v)| put(&mut h, o, v));
    }
    out[..4].copy_from_slice(b"RVZ\x01");
    out[0x48..0x48 + 0xDC].copy_from_slice(&h);
    out
}
/// A file for a test. It goes away in every case, also when the test fails.
struct Temporary(PathBuf);
impl Drop for Temporary {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}
impl std::ops::Deref for Temporary {
    type Target = Path;
    fn deref(&self) -> &Path {
        &self.0
    }
}
fn save(name: &str, b: &[u8]) -> Temporary {
    let p = std::env::temp_dir().join(format!("sluggers image {} {name}", std::process::id()));
    std::fs::write(&p, b).unwrap();
    Temporary(p)
}
fn data(wii: bool) -> (Vec<u8>, Vec<u8>) {
    let file: Vec<u8> = (0..700_000u32).map(|i| if i % 90_000 > 60_000 { 0 } else { (i * 7 / 3 + i / 977) as u8 }).collect();
    let mut d = disc(if wii { "RMBE01" } else { "GYQE01" }, wii, &file);
    d.resize(d.len().next_multiple_of(0x7C00 * 0x8000 / 0x400), 0);
    (d, file)
}

#[test]
fn both_games_in_every_form() {
    let mut n = 0;
    for wii in [false, true] {
        let (d, file) = data(wii);
        for zstd in [false, true] {
            for chunk in [0x8000, 0x20000, 0x200000] {
                for packed in [false, true] {
                    n += 1;
                    let p = save(&format!("{n}.rvz"), &rvz(&d, wii, zstd, chunk, packed));
                    let id = if wii { "RMBE01" } else { "GYQE01" };
                    assert_eq!(kind(&p).unwrap(), Kind::Rvz { id: id.into(), wii, readable: true });
                    let what = format!("wii {wii}, zstd {zstd}, pieces of {chunk:#x}, packed {packed}");
                    let i = Image::rvz(&p, id, None).unwrap_or_else(|e| panic!("{what}: {e}"));
                    let (dol, f) = i.find(wii, &["big.dat", "none.dat"]).unwrap_or_else(|e| panic!("{what}: {e}"));
                    assert_eq!((dol.len(), dol[0x100], &f[1]), (0x140, 7, &None), "{what}");
                    let (from, size) = f[0].unwrap();
                    assert!(i.read(from, size as usize).unwrap() == file, "{what}");
                    assert_eq!(i.sha(from, size as u64).unwrap(), sluggers::bytes::sha(&file), "{what}");
                    assert_eq!(i.read(from + 199_999, 3).unwrap(), file[199_999..200_002], "{what}");
                    assert!(i.read(d.len() as u64 - 1, 2).is_err(), "{what}: behind the end");
                }
            }
        }
    }
}
#[test]
fn damaged_files_are_refused_without_a_crash() {
    let (d, _) = data(true);
    let good = rvz(&d, true, true, 0x20000, true);
    let p = save("damaged.rvz", &good);
    let whole = |p: &Path| Image::rvz(p, "RMBE01", None).and_then(|i| i.read(0, d.len()));
    assert!(whole(&p).unwrap() == d);
    for cut in [0x60, 0x124, 0x2000, good.len() / 2, good.len() - 1] {
        std::fs::write(&*p, &good[..cut]).unwrap();
        assert!(whole(&p).is_err(), "cut at {cut}");
    }
    for o in (0x48..good.len()).step_by(good.len() / 400) {
        let mut b = good.clone();
        b[o] ^= 0xFF;
        std::fs::write(&*p, &b).unwrap();
        let _ = whole(&p); // an answer or a refusal, but never a crash
    }
}
#[test]
fn what_a_file_is() {
    let (gc, wii) = (disc("GYQE01", false, b"x"), disc("RMBE01", true, b"x"));
    let pad = |head: &[u8], at: usize, d: &[u8]| {
        let mut b = head.to_vec();
        b.resize(at, 0);
        b.extend(d);
        b
    };
    for (name, b, want) in [
        ("a.iso", gc, Kind::GameCube("GYQE01".into())),
        ("b.iso", wii.clone(), Kind::Wii("RMBE01".into())),
        ("c.wbfs", pad(b"WBFS", 0x200, &wii), Kind::Wii("RMBE01".into())),
        ("d.ciso", pad(b"CISO", 0x8000, &wii), Kind::Wii("RMBE01".into())),
        ("e.gcz", vec![1, 0xC0, 0x0B, 0xB1], Kind::Other("GCZ")),
        ("f.wia", b"WIA\x01".to_vec(), Kind::Other("WIA")),
        ("g.txt", b"hello".to_vec(), Kind::Unknown),
        ("h", vec![], Kind::Unknown),
    ] {
        let p = save(name, &b);
        assert_eq!(kind(&p).unwrap(), want, "{name}");
    }
}
