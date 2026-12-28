//! The music of a stadium, on made-up tones. Nothing here comes from a game.
use sluggers::{bytes::*, music};

/// A tone, louder and softer in turn, on both sides differently.
fn tones(n: usize) -> [Vec<i16>; 2] {
    [0.031, 0.047].map(|k| (0..n).map(|i| (libm::sin(i as f64 * k) * (9000.0 + 5000.0 * libm::sin(i as f64 * 0.0007))) as i16).collect())
}
/// A BRSTM file whose numbers are the samples themselves, in steps of 16.
fn file(sides: [&[i8]; 2], again: Option<usize>) -> Vec<u8> {
    let (size, count) = (64, 112);
    let n = sides[0].len();
    let (blocks, last) = (n.div_ceil(count), (n - 1) % count + 1);
    let room = (last.div_ceil(14) * 8).next_multiple_of(32);
    let mut o = Out::default();
    o.bytes(b"RSTM");
    o.zeros(12);
    o.w(0x40);
    o.zeros(0x2C);
    // the head at 0x40: three references, the description, two sides with their factors
    o.bytes(b"HEAD");
    o.w(0);
    for r in [0x20, 0, 0x60] {
        o.w(0x01000000).w(r);
    }
    o.zeros(0x48 + 0x20 - o.len());
    o.b(2).b(again.is_some() as usize).b(2).b(0).h(32000).h(0).w(again.unwrap_or(0)).w(n);
    for x in [0x200, blocks, size, count, last.div_ceil(14) * 8, last, room, 0, 0] {
        o.w(x);
    }
    o.zeros(0x48 + 0x60 - o.len());
    o.w(2 << 24).w(0x01000000).w(0x80).w(0x01000000).w(0x90);
    o.zeros(0x48 + 0x80 - o.len());
    o.w(0x01000000).w(0xA0).w(0).w(0).w(0x01000000).w(0xA0);
    o.zeros(0x200 - o.len());
    for b in 0..blocks {
        for s in sides {
            let part = &s[b * count..n.min(b * count + count)];
            let from = o.len();
            for f in part.chunks(14) {
                o.b(4);
                (0..7).for_each(|i| {
                    let v = |k: usize| (f.get(k).copied().unwrap_or(0) & 15) as usize;
                    o.b(v(2 * i) << 4 | v(2 * i + 1));
                });
            }
            let full = if b + 1 == blocks { room } else { size };
            o.zeros(from + full - o.len());
        }
    }
    o.0
}

#[test]
fn a_music_file_is_read() {
    let sides = [3, 5].map(|k| (0..300).map(|i| (i * k % 16) as i8 - 8).collect::<Vec<_>>());
    let f = file([&sides[0], &sides[1]], Some(100));
    let m = music::read(&f).unwrap();
    assert_eq!((m.rate, m.again), (32000, Some(100)));
    for (a, b) in m.sides.iter().zip(&sides) {
        assert_eq!(a, &b.iter().map(|v| *v as i16 * 16).collect::<Vec<_>>());
    }
    // cut off, or something else
    for n in [0, 3, 0x50, 0x90, 0x1F0, f.len() - 40] {
        assert!(music::read(&f[..n]).is_err(), "{n}");
    }
    assert!(music::read(&vec![0; 5000]).is_err());
}
#[test]
fn the_stream_is_the_music() {
    let m = music::Music { sides: tones(70_000), rate: 32000, again: Some(20_000) };
    let size = 0x8000 * 14;
    let s = music::stream(&m, size).unwrap();
    assert_eq!(s.len(), size);
    assert!(s.as_chunks::<32>().0.iter().all(|f| f[0] == f[2] && f[1] == f[3] && f[0] >> 4 < 4 && f[0] & 15 < 13));
    let back = music::unpack(&s);
    let end = back[0].len() - 6 * music::RATE;
    // every third new sample lies on an old one. The loudness is the same everywhere
    let (mut sum, mut miss) = (0.0, 0.0);
    let old = |side: usize, i: usize| m.sides[side][if i < 70_000 { i } else { 20_000 + (i - 20_000) % 50_000 }] as f64;
    let (mut top, mut low) = (0.0, 0.0);
    for (side, new) in back.iter().enumerate() {
        for n in (0..end).step_by(3) {
            (top, low) = (top + old(side, n / 3 * 2) * new[n] as f64, low + old(side, n / 3 * 2).powi(2));
        }
    }
    let gain = top / low;
    for (side, new) in back.iter().enumerate() {
        // not at the seam: the tones do not fit together there
        for n in (0..end).step_by(3).filter(|n| (n / 3 * 2 + 40) % 50_000 > 20_080 || n / 3 * 2 < 60_000) {
            let want = gain * old(side, n / 3 * 2);
            (sum, miss) = (sum + want * want, miss + (want - new[n] as f64).powi(2));
        }
    }
    assert!((0.5..=1.0).contains(&gain) && sum / miss > 3000.0, "gain {gain}, {} to 1", sum / miss);
    // it ends in silence
    assert!(back.iter().all(|x| x[x.len() - 100..].iter().all(|v| v.abs() < 60)));
    // the same bytes on every computer
    assert_eq!(&sha(&s)[..16], "512ee988143b89d1");
    assert!(music::stream(&music::Music { rate: 44100, ..m }, size).is_err());
}
