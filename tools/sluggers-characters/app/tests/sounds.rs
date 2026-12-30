//! Reading a sound archive and writing sound files, on a made-up archive: the test writes it itself after the description of the format.
use sluggers::bytes::{Out, at, sha, u16be};
use sluggers::sounds::{Archive, BAT, PICK, VOICES, Voices, fit, menu, number};

/// Packed bytes that look random. Frame headers use only the 8 pairs of numbers that exist.
fn noise(n: usize, seed: u32) -> Vec<u8> {
    let mut x = seed;
    (0..n)
        .map(|i| {
            x = x.wrapping_mul(1664525).wrapping_add(1013904223);
            if i % 8 == 0 { (x >> 24) as u8 & 0x79 } else { (x >> 24) as u8 }
        })
        .collect()
}
const FACTORS: [i16; 16] = [0, 0, 2048, -100, 1500, 300, -900, 200, 1800, -700, 400, 400, -300, -300, 3000, -1400];
fn wave(samples: usize, rate: usize, seed: u32) -> Vec<u8> {
    let mut o = Out::default();
    o.bytes(b"RWAV").to_string();
    o.zeros(12);
    o.w(32).w(0).w(0x100).w(0);
    // the description: 8 bytes in front of it
    o.zeros(8);
    o.b(2).b(0).b(1).b(rate >> 16).h(rate & 0xFFFF).h(0).w(0).w(samples / 14 * 16 + if samples.is_multiple_of(14) { 0 } else { samples % 14 + 2 }).w(0x1C).w(0).w(0);
    o.w(0x20).w(0).w(0x28 + 8).w(0);
    o.0.resize(40 + 0x20, 0);
    o.w(0).w(0x28).zeros(32 - 24);
    o.0.resize(40 + 0x28, 0);
    FACTORS.iter().for_each(|f| {
        o.h(*f as u16 as usize);
    });
    o.0.resize(0x108, 0);
    o.bytes(&noise(samples.div_ceil(14) * 8, seed));
    o.align(32);
    // where the only channel is described
    o.put32(40 + 16, 0x1C);
    o.put32(40 + 0x1C, 0x20);
    o.0
}
/// One group with one file: a sound per name, a recording per sound.
fn archive(names: &[String]) -> Vec<u8> {
    let waves: Vec<Vec<u8>> = (0..names.len()).map(|i| wave(100 + 37 * i, if i == 1 { 44100 } else { 32000 }, i as u32)).collect();
    let mut data = Out::default(); // RWSD
    data.zeros(16);
    data.w(24).w(0).zeros(8);
    let d = data.len();
    data.w(names.len());
    let list = data.zeros(8 * names.len());
    for i in 0..names.len() {
        let s = data.zeros(24) - d;
        let notes = data.w(1).w(0).zeros(4) - 8 - d;
        let note = data.w(i).len() - 4 - d;
        data.put32(list + 8 * i + 4, s);
        data.put32(d + s + 20, notes);
        data.put32(d + notes + 8, note);
    }
    let mut a = Out::default(); // RWAR
    a.zeros(16);
    a.w(32).w(0).w(0x400).w(0);
    a.zeros(8);
    a.w(names.len());
    let table = a.zeros(12 * names.len());
    a.0.resize(0x400, 0);
    for (i, w) in waves.iter().enumerate() {
        let from = a.bytes(w) - 0x400;
        a.put32(table + 12 * i + 4, from);
    }
    let mut o = Out::default();
    o.bytes(b"RSAR");
    o.zeros(0x3C);
    o.zeros(8);
    let y = o.len(); // names
    o.put32(0x10, y - 8);
    o.w(16).zeros(12);
    o.w(names.len() + 1);
    let places = o.zeros(4 * names.len() + 4);
    for (i, n) in names.iter().map(|n| &n[..]).chain(["a group"]).enumerate() {
        let p = o.bytes(&[n.as_bytes(), &[0]].concat());
        o.put32(places + 4 * i, p - y);
    }
    o.align(4);
    o.zeros(8);
    let f = o.len(); // the lists
    o.put32(0x18, f - 8);
    o.zeros(48);
    let list = |o: &mut Out, which: usize, n: usize| {
        let l = o.w(n).len() - 4;
        o.zeros(8 * n);
        o.put32(f + 8 * which + 4, l - f);
        l
    };
    let sounds = list(&mut o, 0, names.len());
    for i in 0..names.len() {
        let s = o.w(i).w(0).zeros(20 + 8) - 8;
        let detail = o.w(i).len() - 4;
        o.put32(s + 28, detail - f);
        o.put32(sounds + 8 + 8 * i, s - f);
    }
    list(&mut o, 3, 1);
    let groups = list(&mut o, 4, 1);
    let g = o.w(names.len()).zeros(36) - 4;
    o.put32(groups + 8, g - f);
    let items = o.w(1).w(0).w(0).len() - 12;
    let item = o.zeros(24);
    o.put32(g + 36, items - f);
    o.put32(items + 8, item - f);
    let p = o.bytes(&data.0);
    o.put32(g + 16, p);
    let p = o.bytes(&a.0);
    o.put32(g + 24, p);
    o.0
}

#[test]
fn from_the_archive_into_a_sound_file() {
    let mut names: Vec<String> = VOICES.iter().map(|v| format!("kurittar_v{}", v.0)).collect();
    names.extend(["bb_hit_iron_b", "bb_hit_iron_m", "bb_hit_iron_l"].map(String::from));
    let a = Archive::read(archive(&names)).unwrap();
    let v = Voices::read(&a, 36, &(0..12).collect::<Vec<_>>()).unwrap();
    assert_eq!((v.waves.len(), v.bat.len(), &v.waves[2].name[..], v.waves[1].rate, v.waves[2].samples), (12, 3, "kurittar_v4", 44100, 174));
    assert_eq!(v.waves[3].data, noise(211usize.div_ceil(14) * 8, 3));

    // .wav: first by hand, then everything
    let w = &v.waves[0];
    let (k, scale) = ((w.data[0] >> 4) as usize, w.data[0] & 15);
    let first = (((((w.data[1] as i8 >> 4) as i64) << scale) << 11) + 1024) >> 11;
    assert_eq!((w.unpack()[0] as i64, k < 8), (first.clamp(-32768, 32767), true));
    let wav = w.wav();
    assert_eq!((wav.len(), &wav[..4], &wav[8..16], wav[24..28].to_vec()), (44 + 200, &b"RIFF"[..], &b"WAVEfmt "[..], 32000u32.to_le_bytes().to_vec()));
    let (list, files) = v.export();
    assert_eq!((files.len(), list[14]["event"].as_str(), list[10]["file"].as_str()), (15, Some("iron_bat_perfect_hit"), Some("sounds/picked.wav")));
    let sum = sha(&files.iter().flat_map(|f| f.1.clone()).collect::<Vec<u8>>());
    assert_eq!(&sum[..16], "8d8b87772c5ace76", "the .wav files differ on this computer");

    // the file for a match: 13 sounds in rising order, every one with a macro and a recording of the same number
    let f = v.file();
    let (p, s) = (at(&f, 0), at(&f, 8));
    let fx = p + at(&f, p + 28);
    let numbers: Vec<usize> = (0..u16be(&f, fx) as usize).map(|i| u16be(&f, fx + 4 + 10 * i) as usize).collect();
    let want: Vec<usize> = [0, 2, 3, 4, 5, 6, 7, 9, 10, 11, BAT, BAT + 1, BAT + 2].map(|c| number(36, c)).into();
    assert_eq!((u16be(&f, p + 4), numbers), (0x124, want.clone()));
    for (i, n) in want.iter().enumerate() {
        assert_eq!((u16be(&f, s + 32 * i) as usize, at(&f, s + 32 * i + 4) % 32), (*n, 0));
    }
    assert_eq!(&sha(&f)[..16], "35e97562044a1d6e", "the sound file differs on this computer");

    // a file like that of the menus gets the voice of the team screen, behind the others. Everything that was in it stays
    let other = Voices { family: 40, waves: v.waves.clone(), bat: vec![] };
    let m = menu(&f, &[&other]).unwrap();
    let (p, s) = (at(&m, 0), at(&m, 8));
    let fx = p + at(&m, p + 28);
    assert_eq!((u16be(&m, fx), u16be(&m, fx + 4 + 130) as usize, u16be(&m, s + 32 * 13) as usize), (14, number(40, PICK), number(40, PICK)));
    let (old, new) = (at(&f, 24), at(&m, 24));
    assert!(m[new..new + f.len() - old] == f[old..] && m[new + at(&m, s + 32 * 13 + 4)..].starts_with(&v.waves[10].data));
    assert!(menu(&f[..f.len() / 8], &[&other]).is_err(), "a file that is cut off");
}
#[test]
fn too_long() {
    let names: Vec<String> = VOICES.iter().map(|v| format!("funky_v{}", v.0)).collect();
    let a = Archive::read(archive(&names)).unwrap();
    let voices = |family: usize, seconds: usize| {
        let mut v = Voices::read(&a, 34, &(0..12).collect::<Vec<_>>()).unwrap();
        v.family = family;
        v.waves[0].samples = seconds * 32000;
        v.waves[0].data = noise((seconds * 32000).div_ceil(14) * 8, 1);
        v
    };
    let one = |v| ("Somebody".to_string(), v);
    let stock = [vec![252_928], vec![170_000; 31]].concat();
    let (short, long, longer) = (voices(34, 5), voices(35, 13), voices(36, 20));
    fit(&[one(&short), one(&long)], &stock, 0).unwrap();
    assert!(fit(&[one(&longer)], &stock, 0).unwrap_err().to_string().contains("voices of Somebody are"));
    let many: Vec<Voices> = (0..11).map(|i| voices(i, 13)).collect();
    assert!(fit(&many.iter().map(one).collect::<Vec<_>>(), &stock, 0).unwrap_err().to_string().contains("sound memory"));
}
