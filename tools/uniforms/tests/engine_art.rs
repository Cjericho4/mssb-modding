//! Uploaded pictures, templates and saved designs. Needs no game.
use image::{ExtendedColorType, ImageEncoder, codecs::jpeg::JpegEncoder};
use uniform_maker::engine::*;

fn starter(id: &str) -> Design {
    Design {
        starter: Some(Chosen {
            id: id.into(),
            colors: vec![],
        }),
        ..Design::default()
    }
}
fn with(art: Art) -> Design {
    Design {
        art: Some(art),
        ..Design::default()
    }
}
fn png(w: u32, h: u32, px: &[u8]) -> Vec<u8> {
    let mut out = vec![];
    image::codecs::png::PngEncoder::new(&mut out)
        .write_image(px, w, h, ExtendedColorType::Rgba8)
        .unwrap();
    out
}
fn jpeg(w: u32, h: u32, px: &[u8]) -> Vec<u8> {
    let rgb: Vec<u8> = px
        .chunks(4)
        .flat_map(|p| {
            [0, 1, 2].map(|c| ((p[c] as u32 * p[3] as u32 + 255 * (255 - p[3] as u32)) / 255) as u8)
        })
        .collect();
    let mut out = vec![];
    JpegEncoder::new_with_quality(&mut out, 92)
        .encode(&rgb, w, h, ExtendedColorType::Rgb8)
        .unwrap();
    out
}
/// Mean difference of the used areas.
fn differ(a: &[u8], b: &[u8]) -> f64 {
    let (mut s, mut n) = (0u64, 0u64);
    for y in 0..1984 {
        for x in 0..2048 {
            if y >= 1472 && x >= 1024 {
                break;
            }
            let o = (y * 2048 + x) * 4;
            s += (0..3)
                .map(|c| a[o + c].abs_diff(b[o + c]) as u64)
                .sum::<u64>();
            n += 3;
        }
    }
    s as f64 / n as f64
}

#[test]
fn a_template_comes_back_as_it_was() {
    let d = starter("sash");
    let want = flat(&d).unwrap().2;
    for psd in [true, false] {
        let a = Art::read("t", template(Some(&d), psd).unwrap()).unwrap();
        assert_eq!(a.r#use, ImageUse::Template);
        assert_eq!(differ(&flat(&with(a)).unwrap().2, &want), 0.);
    }
    // saved as JPEG, and made smaller
    let (w, h, px) = Art::read("t", template(Some(&d), false).unwrap())
        .unwrap()
        .picture()
        .unwrap();
    let a = Art::read("t.jpg", jpeg(w, h, &px)).unwrap();
    assert_eq!(a.r#use, ImageUse::Template);
    assert!(differ(&flat(&with(a)).unwrap().2, &want) < 3.);
    let half = image::imageops::resize(
        &image::RgbaImage::from_raw(w, h, px).unwrap(),
        w / 2,
        h / 2,
        image::imageops::FilterType::Triangle,
    );
    let a = Art::read("t.png", png(w / 2, h / 2, &half)).unwrap();
    assert_eq!(a.r#use, ImageUse::Template);
    assert!(differ(&flat(&with(a)).unwrap().2, &want) < 6.);
    // the bare form
    let a = Art::read("t.png", png(2048, 2048, &want)).unwrap();
    assert_eq!(a.r#use, ImageUse::Template);
}
#[test]
fn an_empty_template_gives_a_plain_uniform() {
    for psd in [true, false] {
        let a = Art::read("t", template(None, psd).unwrap()).unwrap();
        assert_eq!(a.r#use, ImageUse::Template);
        let f = flat(&with(a)).unwrap().2;
        assert!(f[3] == 255 && f[(1500 * 2048 + 40) * 4 + 3] == 255);
    }
}
#[test]
fn the_same_picture_guesses_its_use() {
    let mut tile = vec![];
    let mut mark = vec![];
    let mut photo = vec![];
    for y in 0..600u32 {
        for x in 0..600u32 {
            if x < 64 && y < 64 {
                tile.extend(if (x / 32 + y / 32) % 2 == 0 {
                    [250, 240, 220, 255]
                } else {
                    [230, 80, 30, 255]
                });
            }
            mark.extend(
                if (x as i32 - 300).pow(2) + (y as i32 - 300).pow(2) < 200 * 200 {
                    [200, 20, 40, 255]
                } else {
                    [255, 255, 255, 255]
                },
            );
            photo.extend([(x / 3) as u8, (y / 3) as u8, ((x * y) / 1500) as u8, 255]);
        }
    }
    let of = |b: Vec<u8>| Art::read("x", b).unwrap().r#use;
    assert_eq!(of(png(64, 64, &tile)), ImageUse::Fabric);
    assert_eq!(of(jpeg(600, 600, &mark)), ImageUse::Fabric);
    assert_eq!(of(jpeg(600, 600, &photo)), ImageUse::Fabric);
    let clear: Vec<u8> = mark
        .chunks(4)
        .flat_map(|p| [p[0], p[1], p[2], if p[1] == 255 { 0 } else { 255 }])
        .collect();
    assert_eq!(of(png(600, 600, &clear)), ImageUse::Logo);
    // every use of every picture gives a complete uniform
    for (w, px) in [(64, &tile), (600, &mark), (600, &photo)] {
        for u in [
            ImageUse::Template,
            ImageUse::Fabric,
            ImageUse::Front,
            ImageUse::Logo,
        ] {
            let mut a = Art::read("x", png(w, w, px)).unwrap();
            a.r#use = u;
            let f = flat(&with(a)).unwrap().2;
            assert!(
                (0..1472 * 2048).all(|i| f[i * 4 + 3] == 255),
                "{u:?} left a hole"
            );
        }
    }
    let one = Art::read("dot.png", png(1, 1, &[200, 10, 10, 255])).unwrap();
    flat(&with(one)).unwrap();
}
#[test]
fn unusable_files_say_what_to_do() {
    let say = |b: &[u8]| Art::read("x", b.to_vec()).unwrap_err().message;
    assert!(say(b"hello").contains("PSD, PNG, JPEG, KRA or ORA"));
    let head = |depth: u16, mode: u16| {
        let mut v = b"8BPS\0\x01\0\0\0\0\0\0\0\x03\0\0\0\x02\0\0\0\x02".to_vec();
        v.extend(depth.to_be_bytes());
        v.extend(mode.to_be_bytes());
        v
    };
    assert!(say(&head(16, 3)).contains("8 Bits/Channel"));
    assert!(say(&head(8, 4)).contains("RGB Color"));
    // Photoshop's note that the file has no finished picture
    let mut v = head(8, 3);
    v.extend([0; 4]);
    v.extend(18u32.to_be_bytes());
    v.extend(b"8BIM\x04\x21\0\0\0\0\0\x05\0\0\0\x01\0\0");
    assert!(say(&v).contains("Maximize PSD"));
}
#[test]
fn a_design_survives_saving() {
    let mut d = starter("camo");
    d.art = Some(Art::read("a.png", png(1, 1, &[1, 2, 3, 255])).unwrap());
    d.own.insert(
        14,
        Own {
            look: Some("bold".into()),
            touch_ups: vec![],
        },
    );
    assert_eq!(Design::from_json(&d.to_json().unwrap()).unwrap(), d);
    assert!(Design::from_json("{}").is_err());
    assert!(
        Design::from_json(r#"{"version":2}"#)
            .unwrap_err()
            .message
            .contains("newer")
    );
}
#[test]
fn starters_are_complete() {
    let s = starters();
    assert!((8..=12).contains(&s.len()));
    for s in s {
        assert!((3..=4).contains(&s.colors.len()));
        let f = flat(&starter(s.id)).unwrap().2;
        assert!((0..1472 * 2048).all(|i| f[i * 4 + 3] == 255));
    }
}
