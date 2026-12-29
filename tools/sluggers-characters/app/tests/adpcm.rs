//! Packing sounds, on made-up ones. The checksums were written down on Linux with an Intel/AMD processor: two players of an online game must
//! get the same bytes from the same .wav file.
use sluggers::adpcm::encode;
use sluggers::bytes::sha;
use sluggers::sounds::{Archive, VOICES, Wave};

fn wave(pcm: &[i16], original: &[i16; 16]) -> Wave {
    let (coefficients, data) = encode(pcm, original);
    Wave { name: "x".into(), group: "g".into(), rate: 32000, samples: pcm.len(), coefficients, data }
}
/// Decibels between the sound and the error, rounded down. 200 if there is no error.
fn quality(a: &[i16], b: &[i16]) -> u32 {
    assert_eq!(a.len(), b.len());
    let sound: u128 = a.iter().map(|x| (*x as i64 * *x as i64) as u128).sum();
    let error: u128 = a.iter().zip(b).map(|(x, y)| (*x as i64 - *y as i64).pow(2) as u128).sum();
    if error == 0 {
        return 200;
    }
    let (mut n, mut e) = (0, error << 20);
    while e * 1259 / 1000 <= sound << 20 {
        e = e * 1259 / 1000;
        n += 1;
    }
    n
}
fn dice(seed: u32) -> impl FnMut() -> i16 {
    let mut x = seed;
    move || {
        x = x.wrapping_mul(1664525).wrapping_add(1013904223);
        (x >> 16) as i16
    }
}
/// A tone in whole numbers, without the system's sine.
fn tone(n: usize, height: i64, speed: i64) -> Vec<i16> {
    let (mut a, mut b) = (0i64, height << 16);
    (0..n)
        .map(|_| {
            a += b * speed / 1024;
            b -= a * speed / 1024;
            (a >> 16).clamp(-32768, 32767) as i16
        })
        .collect()
}

#[test]
fn made_up_sounds() {
    let mut d = dice(3);
    let noise: Vec<i16> = (0..5000).map(|_| d() / 4).collect();
    let square: Vec<i16> = (0..5000).map(|i| if i / 40 % 2 == 0 { 32767 } else { -32768 }).collect();
    let voice: Vec<i16> = tone(5000, 9000, 30).iter().zip(tone(5000, 4000, 333)).zip(&noise).map(|((a, b), c)| a + b + c / 16).collect();
    let cases: [(&str, Vec<i16>, u32, &str); 9] = [
        ("tone", tone(5000, 20000, 100), 70, "9d8f2c9c49b8a561"),
        ("high tone", tone(5000, 20000, 900), 48, "87a3eebded64abbb"),
        ("cut off tone", tone(5000, 90000, 60), 56, "8c6d43a945755b44"),
        ("noise", noise, 25, "32373768163b2de9"),
        ("square", square, 25, "cf48b982d98d06b3"),
        ("mixed", voice, 42, "25189343e9c64528"),
        ("silence", vec![0; 5000], 200, "808d2153198f8444"),
        ("one sample", vec![-12345], 46, "2c52c9de1ac4ba07"),
        ("nothing", vec![], 200, "66687aadf862bd77"),
    ];
    for (name, x, least, sum) in cases {
        let w = wave(&x, &[0; 16]);
        assert_eq!(w.data.len(), x.len().div_ceil(14) * 8, "{name}");
        assert!(w.data.chunks(8).all(|f| f[0] < 0x80 && f[0] & 15 <= 12), "{name}: a scale or number that the games never use");
        let mut all: Vec<u8> = w.coefficients.iter().flat_map(|c| c.to_be_bytes()).collect();
        all.extend(&w.data);
        assert!(quality(&x, &w.unpack()) >= least, "{name}: {} decibels", quality(&x, &w.unpack()));
        assert_eq!(&sha(&all)[..16], sum, "{name}: this computer packs differently");
    }
}

/// Somebody changes the end of a voice. The rest must come back without a new error.
#[test]
fn what_was_not_changed_stays() {
    let mut d = dice(8);
    let x: Vec<i16> = tone(6000, 12000, 45).iter().map(|v| v + d() / 40).collect();
    let old = wave(&x, &[0; 16]);
    let mut y = old.unpack();
    assert_eq!(wave(&y, &old.coefficients).unpack(), y);
    y[5000..].iter_mut().for_each(|v| *v /= 2);
    let new = wave(&y, &old.coefficients).unpack();
    assert!(quality(&y[..5000], &new[..5000]) > quality(&x[..5000], &old.unpack()[..5000]) + 10);
}

/// With the real archive: BRSAR=.../MY2.brsar cargo test --release --test adpcm -- --ignored --nocapture
#[test]
#[ignore = "needs the sound archive of the disc"]
fn real_voices() {
    let a = Archive::read(std::fs::read(std::env::var("BRSAR").expect("BRSAR is not set")).unwrap()).unwrap();
    let mut all = vec![];
    for family in ["funky", "kurittar", "Kk", "babydk", "babyda", "babype", "tiny", "ges", "wiggler", "yossy"] {
        for v in VOICES {
            let w = a.find(&format!("{family}_v{}", v.0)).unwrap();
            assert_eq!(wave(&w.unpack(), &w.coefficients).unpack(), w.unpack(), "{}", w.name);
            // a little quieter, and five samples cut off
            let x: Vec<i16> = w.unpack()[5..].iter().map(|v| (*v as i32 * 83 / 100) as i16).collect();
            all.push(quality(&x, &wave(&x, &w.coefficients).unpack()));
        }
    }
    all.sort();
    println!("{} voices, changed: worst {}, middle {} decibels", all.len(), all[0], all[all.len() / 2]);
    assert!(all[0] >= 24 && all[all.len() / 2] >= 37);
}
