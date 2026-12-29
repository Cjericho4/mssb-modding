//! Reading RVZ files, on made-up discs: the test writes them itself after the description of the format.
use sluggers::container::{Container, adler32};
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

// ---- WBFS and CISO ----

const GAMECUBE: u64 = 1_459_978_240;
const WII: u64 = 4_699_979_776;
/// The pieces of a disc that are not empty, as (number, content).
fn pieces(d: &[u8], step: usize) -> Vec<(usize, Vec<u8>)> {
    let full = |c: &[u8]| [c.to_vec(), vec![0; step - c.len()]].concat();
    d.chunks(step).enumerate().filter(|c| c.1.iter().any(|b| *b != 0)).map(|(i, c)| (i, full(c))).collect()
}
fn wbfs(parts: &[(usize, Vec<u8>)], step: usize) -> Vec<u8> {
    let mut b = vec![0; step];
    b[..4].copy_from_slice(b"WBFS");
    put(&mut b, 4, ((parts.len() + 1) * step / 512) as u32);
    b[8] = 9;
    b[9] = step.trailing_zeros() as u8;
    b[12] = 1;
    b[0x200..0x300].copy_from_slice(&parts[0].1[..0x100]);
    // the last piece of the disc comes first in the file: the order must not matter
    for (at, (i, c)) in parts.iter().rev().enumerate() {
        b[0x300 + 2 * i..0x302 + 2 * i].copy_from_slice(&(at as u16 + 1).to_be_bytes());
        b.extend(c);
    }
    b
}
fn ciso(parts: &[(usize, Vec<u8>)], step: usize) -> Vec<u8> {
    let mut b = [&b"CISO"[..], &(step as u32).to_le_bytes(), &[0; 0x7FF8]].concat();
    for (i, c) in parts {
        b[8 + i] = 1;
        b.extend(c);
    }
    b
}
/// What a GCZ file holds, read after Dolphin's description, in the stretch from..to.
fn from_gcz(b: &[u8], from: u64, to: u64) -> Vec<u8> {
    let w = |o: usize| u32::from_le_bytes(b[o..o + 4].try_into().unwrap());
    let q = |o: usize| u64::from_le_bytes(b[o..o + 8].try_into().unwrap());
    let (step, n) = (w(24) as u64, w(28) as usize);
    assert_eq!((w(0), w(4), n as u64 * step), (0xB10BC001, 1, q(16)));
    assert_eq!(b.len() as u64, 32 + 12 * n as u64 + q(8));
    let place = |i: usize| if i == n { q(8) } else { q(32 + 8 * i) & !(1 << 63) };
    let mut out = vec![];
    for i in (from / step) as usize..to.div_ceil(step) as usize {
        let at = |x: usize| 32 + 12 * n + place(x) as usize;
        let c = &b[at(i)..at(i + 1)];
        assert_eq!(w(32 + 8 * n + 4 * i), adler32(c), "checksum of block {i}");
        out.extend(if q(32 + 8 * i) >> 63 == 1 { c.to_vec() } else { miniz_oxide::inflate::decompress_to_vec_zlib(c).unwrap() });
        assert_eq!(out.len() as u64 % step, 0, "block {i}");
    }
    out[(from % step) as usize..][..(to - from) as usize].to_vec()
}
/// A disc with a gap in it that the game does not use.
fn gappy(wii: bool) -> Vec<u8> {
    let (mut d, file) = data(wii);
    d.resize(5 << 20, 0);
    d.extend(&file[..300_000]);
    d
}
#[test]
fn a_locked_disc_in_wbfs_and_ciso_becomes_a_gcz() {
    let d = gappy(true);
    let to = save("copy.gcz", &[]);
    for step in [0x40000, 0x100000, 0x200000] {
        let parts = pieces(&d, step);
        assert!(parts.len() < d.len().div_ceil(step), "something is left out");
        let whole = wbfs(&parts, step);
        // split where files usually are not split: in the middle of a piece
        let cut = step + step / 2 + 77;
        let split = [save(&format!("{step}.wbfs"), &whole[..cut]), save(&format!("{step}.wbf1"), &whole[cut..cut + step]), save(&format!("{step}.wbf2"), &whole[cut + step..])];
        for (what, p) in [("wbfs", save("one.wbfs", &whole)), ("ciso", save("one.ciso", &ciso(&parts, step)))].iter().map(|x| (x.0, &x.1)).chain([("split", &split[0])]) {
            assert_eq!(kind(p).unwrap(), Kind::Wii("RMBE01".into()), "{what} {step:#x}");
            let c = Container::open(p).unwrap().unwrap_or_else(|| panic!("{what} {step:#x}"));
            assert!(c.read(0, d.len()).unwrap() == d, "{what} {step:#x}");
            assert_eq!(c.read(WII - 2, 2).unwrap(), [0, 0]);
            assert!(c.read(WII - 1, 2).is_err());
            let last = std::cell::Cell::new(0);
            c.gcz(&to, &|n| n >= last.replace(n)).unwrap();
            let g = std::fs::read(&*to).unwrap();
            assert!(g.len() as u64 <= c.room() && last.get() > 0 && last.get() <= g.len() as u64);
            assert!(from_gcz(&g, 0, d.len() as u64) == d, "{what} {step:#x}: the copy");
            assert!(from_gcz(&g, WII - 0x20000, WII).iter().all(|b| *b == 0));
            // stopped
            assert!(matches!(c.gcz(&to, &|_| false), Err(sluggers::fail::Fail::Stopped)));
        }
    }
    // something behind the end of the first layer: a disc with two
    let far = (WII / 0x200000) as usize + 1;
    let two = [pieces(&d, 0x200000), vec![(far, vec![9; 0x200000])]].concat();
    let p = save("two.wbfs", &wbfs(&two, 0x200000));
    let c = Container::open(&p).unwrap().unwrap();
    assert_eq!(c.read(far as u64 * 0x200000 - 1, 2).unwrap(), [0, 9]);
    assert!(c.read(8_511_160_319, 1).is_ok() && c.read(8_511_160_320, 1).is_err());
}
#[test]
fn a_gamecube_disc_in_a_ciso_needs_no_tool() {
    let mut d = gappy(false);
    let (from, size) = (0x3000, 700_000);
    for step in [0x8000, 0x200000] {
        let p = save("cube.ciso", &ciso(&pieces(&d, step), step));
        assert_eq!(kind(&p).unwrap(), Kind::GameCube("GYQE01".into()));
        let i = Image::plain(&p).unwrap();
        let (dol, f) = i.find(false, &["big.dat", "none.dat"]).unwrap();
        assert_eq!((dol.len(), dol[0x100], &f[..]), (0x140, 7, &[Some((from, size)), None][..]));
        assert!(i.read(0, d.len()).unwrap() == d);
        assert!(i.read(GAMECUBE - 1, 1).is_ok() && i.read(GAMECUBE, 1).is_err());
    }
    // the last piece of the file may end with the disc
    d.resize(0x200000 * 3, 1);
    let mut parts = pieces(&d[..0x200000], 0x200000);
    parts.push(((GAMECUBE / 0x200000) as usize, vec![5; (GAMECUBE % 0x200000) as usize]));
    let p = save("end.ciso", &ciso(&parts, 0x200000));
    assert_eq!(Image::plain(&p).unwrap().read(GAMECUBE - 3, 3).unwrap(), [5, 5, 5]);
}
#[test]
fn damaged_containers_are_refused_with_the_reason() {
    let parts = pieces(&gappy(true), 0x40000);
    let (w, c) = (wbfs(&parts, 0x40000), ciso(&parts, 0x40000));
    let open = |name: &str, b: &[u8]| Container::open(&save(name, b)).map(|c| c.is_some());
    let refused = |name: &str, b: &[u8], text: &str| {
        let e = open(name, b).unwrap_err().to_string();
        assert!(e.contains(text), "{name}: {e}");
    };
    refused("cut.wbfs", &w[..w.len() - 1], "all parts must be in the same folder");
    refused("cut.ciso", &c[..c.len() - 1], "the end of the .ciso file is missing");
    let changed = |b: &[u8], o: usize, v: u8| {
        let mut b = b.to_vec();
        b[o] = v;
        b
    };
    for (o, v) in [(8, 0), (8, 40), (9, 3), (9, 200), (12, 0)] {
        refused("odd.wbfs", &changed(&w, o, v), "cut off or damaged");
    }
    refused("odd.wbfs", &changed(&w, 0x302, 0xFF), "is missing");
    refused("odd.ciso", &changed(&c, 6, 0xFF), "is missing");
    refused("empty.ciso", &[&b"CISO\0\0\x20\0"[..], &[0; 0x9000]].concat(), "damaged");
    refused("no disc.ciso", &[&c[..0x8000], &vec![3; c.len() - 0x8000]].concat(), "damaged");
    assert!(!open("other.bin", &[7; 0x9000]).unwrap() && !open("short.wbfs", b"WBFS").unwrap());
    // no byte of the header may lead to a crash
    for o in (0..0x400).step_by(3) {
        for v in [0, 1, 0x7F, 0xFF] {
            let _ = open("any.wbfs", &changed(&w[..0x60000], o, v));
            let _ = open("any.ciso", &changed(&c[..0x60000], o, v));
        }
    }
}
/// A script in the place of DolphinTool. It gets: convert -u FOLDER -i IMAGE -o COPY -f rvz ..., so $5 is the image and $7 the copy.
#[cfg(unix)]
fn tool(name: &str, text: &str) -> (Temporary, sluggers::dolphin::Tool) {
    let t = save(name, format!("#!/bin/sh\n{text}\n").as_bytes());
    std::fs::set_permissions(&*t, std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
    let found = sluggers::dolphin::Tool::Program(t.to_path_buf());
    (t, found)
}
/// A tool like Dolphin's that has no window: its question is answered with "no".
#[cfg(unix)]
#[test]
fn the_tool_never_gets_the_container_itself() {
    use sluggers::{dolphin, fail::Fail};
    let ask = "echo 'Condition: infile->GetDataSizeType()'; echo 'Ignore and continue?'; exit 132";
    // takes only a GCZ file (01 C0 0B B1), copies it as its result
    let good = tool("good.sh", &format!("[ \"$(head -c 4 \"$5\" | od -An -tx1 | tr -d ' ')\" = 01c00bb1 ] && cp \"$5\" \"$7\" && exit 0; {ask}"));
    let bad = tool("bad.sh", ask);
    let parts = pieces(&gappy(true), 0x200000);
    let out = std::env::temp_dir().join(format!("sluggers-characters-tool-{}", std::process::id()));
    for p in [save("asked.wbfs", &wbfs(&parts, 0x200000)), save("asked.ciso", &ciso(&parts, 0x200000))] {
        let steps = std::sync::Mutex::new(vec![]);
        let (rvz, work) = dolphin::convert(&p, &out, &good.1, &|i, n, text| {
            steps.lock().unwrap().push((i, n, text.to_owned()));
            true
        })
        .unwrap();
        assert!(from_gcz(&std::fs::read(rvz).unwrap(), 0, 5 << 20) == gappy(true)[..5 << 20]);
        drop(work);
        assert!(!out.exists(), "the copy is deleted");
        let steps = steps.into_inner().unwrap();
        assert!(steps[0].2.starts_with("Reading the ") && steps.windows(2).all(|s| s[0].0 <= s[1].0 && s[0].1 == s[1].1), "{steps:?}");

        let e = dolphin::convert(&p, &out, &bad.1, &|_, _, _| true).err().unwrap().to_string();
        assert!(!e.contains("Ignore") && !e.contains("Convert File") && e.contains("fault of its own") && e.contains("Extract Entire Disc"), "{e}");
        assert!(matches!(dolphin::convert(&p, &out, &good.1, &|_, _, _| false), Err(Fail::Stopped)));
        assert!(!out.exists(), "nothing is left");
    }
}
#[test]
fn the_copy_is_packed_only_if_space_is_short() {
    let way = |free: u64, copy: u64| sluggers::dolphin::way(free, copy).map(|w| w.0.join(" "));
    let (plain, packed) = (Some("-c none".to_string()), Some("-c zstd -l 1".to_string()));
    assert_eq!([way(u64::MAX, 0), way(2_000_000_000, 0)], [plain.clone(), plain.clone()]);
    assert_eq!([way(1_999_999_999, 0), way(1_600_000_000, 0)], [packed.clone(), packed.clone()]);
    assert_eq!([way(1_599_999_999, 0), way(0, 0)], [None, None]);
    // the copy of a WBFS or CISO file lies there at the same time
    assert_eq!([way(3_700_000_000, 1_700_000_000), way(3_699_999_999, 1_700_000_000)], [plain, packed.clone()]);
    assert_eq!([way(3_300_000_000, 1_700_000_000), way(3_299_999_999, 1_700_000_000)], [packed, None]);
}
/// Needs 2 GB of free space in the folder for temporary files.
#[cfg(unix)]
#[test]
fn the_copy_is_plain_and_goes_away_in_every_case() {
    use sluggers::{dolphin, fail::Fail};
    let p = save("locked.iso", &data(true).0);
    let out = std::env::temp_dir().join(format!("sluggers-characters-copy-{}", std::process::id()));
    // the made-up tool writes down what it was asked for
    let asked = tool("asked.sh", "echo \"$*\" > \"$7\"");
    let (rvz, work) = dolphin::convert(&p, &out, &asked.1, &|_, _, _| true).unwrap();
    let words = std::fs::read_to_string(&rvz).unwrap();
    assert!(words.trim_end().ends_with("-f rvz -b 131072 -c none"), "{words}");
    assert!(rvz.starts_with(&out));
    drop(work);
    assert!(!out.exists(), "after success");
    let bad = tool("half.sh", "echo half > \"$7\"; echo no; exit 1");
    let e = dolphin::convert(&p, &out, &bad.1, &|_, _, _| true).err().unwrap().to_string();
    assert!(e.contains("could not open the disc image") && e.contains("(no)") && !out.exists(), "after an error: {e}");
    // Stop while the tool is at work. It would take a minute
    let (slow, start) = (tool("slow.sh", "echo half > \"$7\"; exec sleep 60"), std::time::Instant::now());
    let half = |_: usize, _: usize, _: &str| !std::fs::read_dir(out.join("sluggers-characters-temporary")).unwrap().flatten().any(|d| d.path().join("disc.rvz").is_file());
    assert!(matches!(dolphin::convert(&p, &out, &slow.1, &half), Err(Fail::Stopped)));
    assert!(!out.exists() && start.elapsed().as_secs() < 30, "after Stop");
}
