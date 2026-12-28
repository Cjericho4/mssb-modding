//! Changed voices, on made-up sounds: reading .wav files as different programs write them, damaged ones, other sample rates, and the folder.
//! The checksums were written down on Linux with an Intel/AMD processor.
use sluggers::bytes::sha;
use sluggers::edited::*;
use sluggers::fail::Fail;
use sluggers::sounds::{Archive, VOICES, Voices, Wave};
use std::path::{Path, PathBuf};

fn dice(seed: u32) -> impl FnMut() -> u32 {
    let mut x = seed;
    move || {
        x = x.wrapping_mul(1664525).wrapping_add(1013904223);
        x >> 8
    }
}
/// A tone without the system's sine: a swinging spring in whole numbers.
fn tone(n: usize, height: i64) -> Vec<i16> {
    let (mut a, mut b) = (0i64, height << 16);
    (0..n)
        .map(|_| {
            a += b * 100 / 1024;
            b -= a * 100 / 1024;
            (a >> 16) as i16
        })
        .collect()
}
fn chunk(id: &[u8], b: &[u8]) -> Vec<u8> {
    [id, &(b.len() as u32).to_le_bytes(), b, &vec![0; b.len() % 2]].concat()
}
fn header(kind: u16, channels: u16, rate: u32, bits: u16) -> Vec<u8> {
    let step = channels * bits / 8;
    [&kind.to_le_bytes()[..], &channels.to_le_bytes(), &rate.to_le_bytes(), &(rate * step as u32).to_le_bytes(), &step.to_le_bytes(), &bits.to_le_bytes()].concat()
}
fn riff(parts: &[Vec<u8>]) -> Vec<u8> {
    chunk(b"RIFF", &[b"WAVE".to_vec(), parts.concat()].concat())
}
fn file(kind: u16, channels: u16, rate: u32, bits: u16, data: &[u8]) -> Vec<u8> {
    riff(&[chunk(b"fmt ", &header(kind, channels, rate, bits)), chunk(b"data", data)])
}
fn bytes<const N: usize>(x: &[i16], f: impl Fn(i16) -> [u8; N]) -> Vec<u8> {
    x.iter().flat_map(|v| f(*v)).collect()
}
fn message<T: std::fmt::Debug>(r: Result<T, Fail>) -> String {
    match r.unwrap_err() {
        Fail::Input(m) => m,
        e => panic!("{e:?}"),
    }
}

#[test]
fn every_usual_form_gives_the_same_samples() {
    let x: Vec<i16> = [tone(999, 20000), vec![0, 1, -1, i16::MIN, i16::MAX]].concat();
    let (two, four) = (bytes(&x, i16::to_le_bytes), bytes(&x, |v| (v as f32 / 32768.0).to_le_bytes()));
    let guid =
        |kind: u16| [&header(0xFFFE, 1, 32000, 24)[..], &[22, 0, 24, 0, 4, 0, 0, 0], &kind.to_le_bytes(), &[0, 0, 0, 0, 0x10, 0, 0x80, 0, 0, 0xAA, 0, 0x38, 0x9B, 0x71]].concat();
    let three = bytes(&x, |v| [0, v as u8, (v >> 8) as u8]);
    let mut stream = file(1, 1, 32000, 16, &two);
    stream[40..44].fill(0xFF);
    let forms = [
        ("16 bits", file(1, 1, 32000, 16, &two)),
        ("24 bits", file(1, 1, 32000, 24, &three)),
        ("32 bits", file(1, 1, 32000, 32, &bytes(&x, |v| ((v as i32) << 16).to_le_bytes()))),
        ("fractions", file(3, 1, 32000, 32, &four)),
        ("long fractions", file(3, 1, 32000, 64, &bytes(&x, |v| (v as f64 / 32768.0).to_le_bytes()))),
        ("stereo", file(1, 2, 32000, 16, &bytes(&x, |v| ((v as u16 as u32) << 16 | v as u16 as u32).to_le_bytes()))),
        ("extensible", riff(&[chunk(b"fmt ", &guid(1)), chunk(b"data", &three)])),
        ("more parts", riff(&[chunk(b"JUNK", &[0; 27]), chunk(b"fmt ", &header(1, 1, 32000, 16)), chunk(b"LIST", b"odd"), chunk(b"data", &two), chunk(b"id3 ", b"abc")])),
        ("odd part without its zero", riff(&[chunk(b"LIST", b"odd")[..11].to_vec(), chunk(b"fmt ", &header(1, 1, 32000, 16)), chunk(b"data", &two)])),
        ("half a sample too much", file(1, 1, 32000, 16, &[&two[..], &[7]].concat())),
        ("size not known", stream),
    ];
    for (what, f) in forms {
        let s = wav(&f).unwrap_or_else(|e| panic!("{what}: {e}"));
        assert_eq!((s.rate, samples(&s, 32000)), (32000, (x.clone(), 0)), "{what}");
    }
    assert_eq!(wav(&file(1, 1, 8000, 8, &[128, 255, 0])).unwrap().x, [0, 127 << 16, -128 << 16]);
    let loud: Vec<u8> = [1.0f32, 1.5, -2.0, 1e30, -1e30, 1e-40].iter().flat_map(|v| v.to_le_bytes()).collect();
    assert_eq!(samples(&wav(&file(3, 1, 32000, 32, &loud)).unwrap(), 32000), (vec![32767, 32767, -32768, 32767, -32768, 0], 5));
}

#[test]
fn what_is_not_read_is_explained() {
    let x = [0u8; 64];
    let cut = &file(1, 1, 32000, 16, &x)[..80];
    let cases: [(&str, Vec<u8>); 13] = [
        ("empty", vec![]),
        ("MP3", b"ID3\x04 and so on".to_vec()),
        ("MP3", vec![0xFF, 0xFB, 0x90, 0]),
        ("Ogg", b"OggS....".to_vec()),
        ("not a WAV", b"hello, this is text".to_vec()),
        ("compressed (kind 2)", file(2, 1, 32000, 4, &x)),
        ("compressed (kind 85)", file(85, 2, 44100, 0, &x)),
        ("12 bits", file(1, 1, 32000, 12, &x)),
        ("6 channels", file(1, 6, 32000, 16, &x)),
        ("cut off", cut.to_vec()),
        ("no sound", file(1, 1, 32000, 16, &[])),
        ("damaged", file(1, 1, 0, 16, &x)),
        ("not a number", file(3, 1, 32000, 32, &f32::NAN.to_le_bytes())),
    ];
    for (want, f) in cases {
        let m = message(wav(&f));
        assert!(m.contains(want), "{want}: {m}");
    }
    assert!(message(wav(&file(1, 1, 8000, 8, &vec![128; 41000]))).contains("5.1 seconds long. A voice may have 5 seconds"));
}

/// Damaged files give a message or some sound, but never stop the program.
#[test]
fn damaged_files() {
    let mut d = dice(5);
    let good = riff(&[chunk(b"LIST", b"odd"), chunk(b"fmt ", &header(1, 2, 44100, 24)), chunk(b"data", &[9; 60])]);
    for n in 0..=good.len() {
        let _ = wav(&good[..n]);
    }
    for _ in 0..40_000 {
        let mut f = good.clone();
        for _ in 0..1 + d() % 4 {
            let i = d() as usize % f.len();
            f[i] = if d().is_multiple_of(3) { 0xFF } else { d() as u8 };
        }
        if let Ok(s) = wav(&f) {
            samples(&s, 32000);
        }
        let noise: Vec<u8> = (0..d() % 60).map(|_| d() as u8).collect();
        let _ = wav(&[&good[..12], &noise].concat());
    }
}

#[test]
fn other_sample_rates() {
    let x: Vec<i32> = tone(4410, 20000).iter().map(|v| (*v as i32) << 8).collect();
    let mut sums = String::new();
    for from in [8000, 11025, 16000, 22050, 24000, 44100, 48000, 96000, 192000, 44101] {
        let y = resample(&x, from, 32000);
        assert_eq!(y.len(), (4410 * 32000usize).div_ceil(from));
        sums += &sha(&y.iter().flat_map(|v| v.to_be_bytes()).collect::<Vec<u8>>());
    }
    assert_eq!(&sha(sums.as_bytes())[..16], "3ac4fc417d3167c8", "this computer calculates differently");
    // a steady value stays, away from the ends
    let flat = resample(&[1_000_000; 4000], 48000, 32000);
    assert!(flat[200..2400].iter().all(|v| *v == 1_000_000));
    // there and back again
    let wide = resample(&resample(&x, 32000, 48000), 48000, 32000);
    let worst = (200..4200).map(|i| (wide[i] - x[i]).abs()).max().unwrap();
    assert!(worst < 256, "off by {worst} of 8 million");
    // a tone above what the lower rate can hold must disappear, not come back as another tone
    let high: Vec<i32> = (0..9600).map(|i| [0, 5_000_000, 0, -5_000_000][i % 4]).collect();
    let left = resample(&high, 96000, 32000)[200..3000].iter().map(|v| v.abs()).max().unwrap();
    assert!(left < 300, "{left} of 5 million are left");
    assert_eq!(resample(&[5], 44100, 32000).len(), 1);
}

#[test]
fn how_loud() {
    let (x, y) = (tone(8000, 20000), tone(8000, 10000));
    assert_eq!(loudness(&x, 32000) * 10 / loudness(&y, 32000), 40);
    assert_eq!((loudness(&[], 32000), loudness(&[0; 9], 32000), loudness(&[100; 9], 32000)), (0, 0, 10000));
    // only the loudest part counts, not the silence round it
    assert_eq!(loudness(&[vec![0; 5000], x.clone(), vec![0; 5000]].concat(), 32000), loudness(&x, 32000));
}

/// Made-up originals: Kritter (76) and Red Kritter (78) share a family, Funky Kong (74) has his own.
fn voices(n: usize) -> Result<Voices, Fail> {
    let family = if n == 74 { 3 } else { 9 };
    let one = |i: usize| {
        let mut d = dice((family * 100 + i) as u32);
        let data = (0..200 * 8).map(|k| if k % 8 == 0 { 8 } else { d() as u8 }).collect();
        Wave { name: format!("x_v{i}"), group: "g".into(), rate: 32000, samples: 2795, coefficients: [0; 16], data }
    };
    Ok(Voices { family, waves: (0..12).map(one).collect(), bat: if n == 74 { vec![] } else { (12..15).map(one).collect() } })
}
struct Folder(PathBuf);
impl Folder {
    fn new(name: &str) -> Folder {
        let p = std::env::temp_dir().join(format!("sluggers-edited-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&p);
        std::fs::create_dir_all(&p).unwrap();
        Folder(p)
    }
    fn put(&self, name: &str, b: &[u8]) {
        let p = self.0.join(name);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, b).unwrap();
    }
    fn export(&self, n: usize) {
        for (name, b) in voices(n).unwrap().export().1 {
            self.put(&format!("{}/sounds/{name}", sluggers::export::key(n)), &b);
        }
    }
    fn read(&self, chosen: &[usize]) -> Result<Edited, Fail> {
        read(&self.0, chosen, &voices)
    }
}
impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
fn mono(x: &[i16]) -> Vec<u8> {
    file(1, 1, 32000, 16, &bytes(x, i16::to_le_bytes))
}

#[test]
fn only_changed_files_count() {
    let f = Folder::new("changed");
    [74, 76, 78].iter().for_each(|n| f.export(*n));
    f.put("74_funky_kong/74_funky_kong.json", b"{}");
    f.put("74_funky_kong/sounds/._throw.wav", b"what macOS leaves behind");
    let e = f.read(&[74, 76, 78]).unwrap();
    assert_eq!((e.same, e.waves.len(), e.code(), e.notes.len()), (12 + 15 + 15, 0, None, 0));

    // the same sound saved in another form is still the original
    let old = voices(74).unwrap().waves[4].unpack();
    f.put("74_funky_kong/sounds/throw.wav", &file(3, 1, 32000, 32, &bytes(&old, |v| (v as f32 / 32768.0).to_le_bytes())));
    assert_eq!(f.read(&[74]).unwrap().same, 42);

    // one changed voice, one iron bat, one that the older game never plays; Funky Kong is written big
    let new = tone(3001, 9000);
    f.put("74_funky_kong/sounds/throw.wav", &mono(&new));
    f.put("78_red_kritter/sounds/iron_bat_hit.wav", &mono(&new[..2000]));
    f.put(&format!("74_funky_kong/sounds/{}.wav", VOICES[11].1), &mono(&new));
    let e = f.read(&[74, 78]).unwrap();
    assert_eq!(e.waves.keys().copied().collect::<Vec<_>>(), [(3, 4), (9, 13)]);
    assert!(e.notes.iter().any(|n| n.contains("was changed, but Mario Superstar Baseball never plays")), "{:?}", e.notes);
    assert_eq!(e.code().as_deref(), Some("4B31F9B9"), "this computer calculates differently");
    let (mut kritter, mut funky) = (voices(76).unwrap(), voices(74).unwrap());
    e.put(&mut kritter);
    e.put(&mut funky);
    assert_eq!((kritter.bat[1].samples, kritter.waves[4].samples, funky.waves[4].samples), (2000, 2795, 3001));
    assert_eq!((&funky.waves[4].name[..], funky.waves[4].data.len(), funky.waves[2].data == voices(74).unwrap().waves[2].data), ("x_v4", 215 * 8, true));

    // not in the mod
    let e = f.read(&[76]).unwrap();
    assert!(e.waves.len() == 1 && e.notes.iter().any(|n| n.contains("throw.wav was changed, but this character is not in the mod")));

    // the same change in two colours is fine, two different ones are not
    f.put("76_kritter/sounds/iron_bat_hit.wav", &mono(&new[..2000]));
    assert_eq!(f.read(&[76, 78]).unwrap().waves.len(), 1);
    f.put("76_kritter/sounds/iron_bat_hit.wav", &mono(&new[..1999]));
    let m = message(f.read(&[76, 78]));
    assert!(m.contains("76_kritter/sounds/iron_bat_hit.wav and 78_red_kritter/sounds/iron_bat_hit.wav are different"), "{m}");
}

#[test]
fn notes_and_ends() {
    let f = Folder::new("notes");
    let say = |x: &[i16]| {
        f.put("74_funky_kong/sounds/win.wav", &mono(x));
        let e = f.read(&[74]).unwrap();
        (e.notes.join(" "), e.waves[&(3, 6)].clone())
    };
    assert!(say(&[0; 4000]).0.contains("is silent"));
    assert!(say(&tone(4000, 300)).0.contains("much quieter than the original"));
    // one sample: silence is added, and nothing breaks
    let one = say(&[1000]).1;
    assert_eq!((one.samples, one.data.len()), (448, 256));
    // full height from the first to the last sample: faded in and out
    let (m, w) = say(&[30000; 4000]);
    assert!(m.contains("much louder"), "{m}");
    let y = w.unpack();
    assert!(y[0].abs() < 50 && (y[2000] - 30000).abs() < 50 && y[3999].abs() < 200, "{} {} {}", y[0], y[2000], y[3999]);
}

#[test]
fn wrong_names_get_a_hint() {
    let f = Folder::new("names");
    let x = mono(&tone(2000, 9000));
    assert!(message(f.read(&[74])).contains("There are no .wav files"));
    f.put("74_funky_kong/sounds/throw (1).wav", &x);
    assert!(message(f.read(&[74])).contains("Did you mean 74_funky_kong/sounds/throw.wav?"));
    assert!(message(read(&f.0.join("74_funky_kong"), &[74], &voices)).contains("no voice has this name"));
    let one = |name: &str| {
        let f = Folder::new("one");
        f.put(name, &x);
        f.read(&[74])
    };
    assert!(message(one("sounds/throw.wav")).contains("not a folder inside it"));
    assert!(message(one("throw.wav")).contains("not a folder inside it"));
    assert!(message(one("my export/74_funky_kong/sounds/throw.wav")).contains("choose the folder my export inside"));
    assert!(message(one("74_funky_kong/sounds/throw.mp3")).contains("only files with the ending .wav"));
    assert!(message(one("something else entirely.wav")).contains("Names look like"));
    assert!(message(one("74_funky_kong/sounds/iron_bat_hit.wav")).contains("no voice has this name"));
    assert_eq!(one("74_Funky_Kong/sounds/Throw.WAV").unwrap().waves.len(), 1);
    let m = message(read(Path::new("/there is no such folder"), &[74], &voices));
    assert!(m.contains("Cannot read"), "{m}");
}

/// The names here and in `Voices::export` must be the same.
#[test]
fn names_as_the_export_writes_them() {
    let v = voices(76).unwrap();
    let ours: Vec<String> = places(76, &v).into_iter().map(|p| p.file).collect();
    let theirs: Vec<String> = v.export().1.into_iter().map(|f| format!("76_kritter/sounds/{}", f.0)).collect();
    assert_eq!(ours, theirs);
}

/// With the real archive: BRSAR=.../MY2.brsar cargo test --release --test edited -- --ignored --nocapture
#[test]
#[ignore = "needs the sound archive of the disc"]
fn all_real_voices_are_recognised() {
    let a = Archive::read(std::fs::read(std::env::var("BRSAR").expect("BRSAR is not set")).unwrap()).unwrap();
    let mut n = 0;
    for family in ["funky", "kurittar", "Kk", "babydk", "babyda", "babype", "tiny", "ges", "wiggler", "yossy"] {
        for v in VOICES {
            let w = a.find(&format!("{family}_v{}", v.0)).unwrap();
            assert_eq!(samples(&wav(&w.wav()).unwrap(), w.rate), (w.unpack(), 0), "{}", w.name);
            n += 1;
        }
    }
    for i in ["bb_hit_iron_b", "bb_hit_iron_m", "bb_hit_iron_l"] {
        let w = a.find(i).unwrap();
        println!("{i}: {} per second, {} samples", w.rate, w.samples);
        assert_eq!(samples(&wav(&w.wav()).unwrap(), w.rate).0, w.unpack());
    }
    println!("{n} voices");
}
