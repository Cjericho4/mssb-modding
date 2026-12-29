//! Krita's own files (.kra) and OpenRaster (.ora). Both are zip files with a list of layers and the finished picture, `mergedimage.png`.
use super::art::Image;
use super::layers::{About, Pile, Sheet, chosen};
use super::{Result, bad, psd::MOST};
use std::io::{Cursor, Read};

type Zip<'a> = zip::ZipArchive<Cursor<&'a [u8]>>;
/// Most bytes that one part of a file may unpack to: as much as the largest picture needs.
const LARGEST: u64 = MOST as u64 * 4 + (1 << 20);
/// Side of a tile in Krita's layers.
const TILE: usize = 64;

pub fn is(bytes: &[u8]) -> bool {
    bytes.starts_with(b"PK\x03\x04")
}
fn broken<T>(_: T) -> super::Error {
    bad(
        "This file is damaged or cut short. Please save it again. If that does not help, save it as PSD or PNG.",
    )
}
/// Unpack one part of the file, and never more than `most` bytes, whatever the file claims.
fn part(zip: &mut Zip, name: &str, most: u64) -> Result<Vec<u8>> {
    let mut out = vec![];
    let file = zip.by_name(name).map_err(broken)?;
    file.take(most + 1).read_to_end(&mut out).map_err(broken)?;
    if out.len() as u64 > most {
        return Err(bad(
            "This picture is too large. Please make it 8000 pixels wide or less.",
        ));
    }
    Ok(out)
}
/// The finished picture.
pub fn read(bytes: &[u8]) -> Result<Image> {
    let mut zip = Zip::new(Cursor::new(bytes)).map_err(broken)?;
    let kind = part(&mut zip, "mimetype", 100).unwrap_or_default();
    if !kind.starts_with(b"application/x-kr") && !kind.starts_with(b"image/openraster") {
        return Err(bad(
            "This file is not a picture that the app can read. Please use a PSD, PNG, JPEG, KRA or ORA file.",
        ));
    }
    if zip.index_for_name("mergedimage.png").is_none() {
        return Err(bad(
            "There is no finished picture in this file. Please save it as PSD or PNG and use that.",
        ));
    }
    Image::plain(&part(&mut zip, "mergedimage.png", LARGEST)?)
}
/// See `layers::own`.
pub fn own_layers(
    bytes: &[u8],
    w: usize,
    h: usize,
    below: &str,
    above: &str,
) -> Result<Option<Vec<u8>>> {
    let mut zip = Zip::new(Cursor::new(bytes)).map_err(broken)?;
    let krita = zip.index_for_name("maindoc.xml").is_some();
    let list = part(
        &mut zip,
        if krita { "maindoc.xml" } else { "stack.xml" },
        16 << 20,
    )?;
    let Some((size, mut list)) = layers(&String::from_utf8_lossy(&list), krita) else {
        return Ok(None);
    };
    if size != (w, h) {
        return Ok(None);
    }
    // the files name the top layer first
    list.reverse();
    let about: Vec<About> = list.iter().map(|l| l.about.clone()).collect();
    let Some(mine) = chosen(&about, below, above) else {
        return Ok(None);
    };
    let names: Vec<String> = (0..zip.len())
        .filter_map(|i| Some(zip.name_for_index(i)?.ok()?.into_owned()))
        .collect();
    let mut pile = Pile::new(w, h);
    // a small file can unpack to very much, again and again
    let mut left = LARGEST * 2;
    for l in mine.into_iter().map(|i| &list[i]) {
        let sheet = if krita {
            let end = format!("/layers/{}", l.file);
            let Some(name) = names.iter().find(|n| n.ends_with(&end)) else {
                return Ok(None);
            };
            let data = part(&mut zip, name, LARGEST.min(left))?;
            left -= data.len() as u64;
            let empty = part(&mut zip, &format!("{name}.defaultpixel"), 100).unwrap_or_default();
            let Some(px) = tiles(&data, &empty, w, h, l.x, l.y) else {
                return Ok(None);
            };
            Sheet { x: 0, y: 0, w, px }
        } else {
            let data = part(&mut zip, &l.file, LARGEST.min(left))?;
            let i = Image::plain(&data)?;
            left = left.saturating_sub(i.px.len() as u64);
            Sheet {
                x: l.x,
                y: l.y,
                w: i.w,
                px: i.px,
            }
        };
        pile.add(&sheet, l.about.opacity);
    }
    Ok(Some(pile.done()))
}

struct Layer {
    about: About,
    file: String,
    x: i64,
    y: i64,
}
/// Size of the canvas and all layers, the top one first. None when it is not such a list, or when it holds a mask on a group.
fn layers(xml: &str, krita: bool) -> Option<((usize, usize), Vec<Layer>)> {
    let mut size = None;
    let mut list: Vec<Layer> = vec![];
    // the groups around the current spot: (visible, plain)
    let mut groups: Vec<(bool, bool)> = vec![];
    // Krita: the layer that is open now, for its masks and the layers of a group
    let mut open: Vec<(bool, bool, Option<usize>)> = vec![];
    for t in Tags(xml) {
        let get = |k: &str| t.get(k);
        let number = |k: &str| get(k).and_then(|v| v.parse::<f64>().ok());
        if t.name.eq_ignore_ascii_case("image") && !t.end && size.is_none() {
            let (w, h) = if krita {
                ("width", "height")
            } else {
                ("w", "h")
            };
            size = Some((number(w)? as usize, number(h)? as usize));
        }
        let (all_shown, all_plain) = groups.last().copied().unwrap_or((true, true));
        let shown = if krita {
            get("visible").as_deref() != Some("0")
        } else {
            get("visibility").as_deref() != Some("hidden")
        };
        let opacity = number("opacity").unwrap_or(if krita { 255. } else { 1. })
            / if krita { 255. } else { 1. };
        let mode = get(if krita { "compositeop" } else { "composite-op" });
        let mut plain = mode.is_none_or(|m| m == "normal" || m == "svg:src-over");
        let mut add = |group: bool, plain: bool| {
            let at = |k: &str| number(k).unwrap_or(0.).clamp(-1e6, 1e6) as i64;
            list.push(Layer {
                about: About {
                    name: get("name").unwrap_or_default(),
                    show: shown && all_shown && !group,
                    empty: false,
                    plain: plain && all_plain,
                    opacity: opacity.clamp(0., 1.) as f32,
                },
                file: get(if krita { "filename" } else { "src" }).unwrap_or_default(),
                x: at("x"),
                y: at("y"),
            });
        };
        match (krita, t.name) {
            (false, "stack") if t.end => {
                groups.pop();
            }
            // the outermost stack is the picture itself
            (false, "stack") if !t.empty => {
                groups.push((shown && all_shown, plain && opacity >= 1. && all_plain));
            }
            (false, "layer") if !t.end => add(false, plain),
            (true, "layer") if t.end => {
                open.pop();
            }
            (true, "layer") => {
                let kind = get("nodetype").unwrap_or_default();
                let group = kind == "grouplayer";
                plain &= group || kind == "paintlayer" && get("colorspacename")? == "RGBA";
                // some channels switched off
                plain &= !get("channelflags").is_some_and(|f| f.contains('0'));
                add(group, plain);
                if !t.empty {
                    let inside = (shown && all_shown, plain && opacity >= 1. && all_plain);
                    open.push((inside.0, inside.1, (!group).then_some(list.len() - 1)));
                }
            }
            (true, "layers") if t.end => {
                groups.pop();
            }
            (true, "layers") if !t.empty => {
                groups.push(open.last().map_or((true, true), |o| (o.0, o.1)));
            }
            // masks and filters on a layer; on a group they change everything in it
            (true, "mask") if !t.end => match open.last() {
                Some((_, _, Some(l))) => list[*l].about.plain = false,
                _ => return None,
            },
            _ => {}
        }
    }
    Some((size?, list))
}

/// One `<name a="b">` of an XML text.
struct Tag<'a> {
    name: &'a str,
    /// Everything after the name.
    rest: &'a str,
    /// `</name>`
    end: bool,
    /// `<name/>`
    empty: bool,
}
impl Tag<'_> {
    fn get(&self, key: &str) -> Option<String> {
        let mut s = self.rest;
        loop {
            let (name, after) = s.split_once('=')?;
            let after = after.trim_start();
            let quote = after.chars().next().filter(|c| matches!(c, '"' | '\''))?;
            let (value, more) = after[1..].split_once(quote)?;
            if name.trim() == key {
                return Some(clear(value));
            }
            s = more;
        }
    }
}
/// `&quot;` and its like as letters.
fn clear(s: &str) -> String {
    let mut out = String::new();
    let mut parts = s.split('&');
    out.push_str(parts.next().unwrap_or_default());
    for p in parts {
        let (code, rest) = p.split_once(';').unwrap_or(("", p));
        let number = |t: &str| match t.strip_prefix('x') {
            Some(h) => u32::from_str_radix(h, 16).ok(),
            None => t.parse().ok(),
        };
        match code {
            "quot" => out.push('"'),
            "apos" => out.push('\''),
            "lt" => out.push('<'),
            "gt" => out.push('>'),
            "amp" => out.push('&'),
            c => out.extend(
                c.strip_prefix('#')
                    .and_then(number)
                    .and_then(char::from_u32),
            ),
        }
        out.push_str(rest);
    }
    out
}
/// Goes through the tags of an XML text. Text between them, comments and declarations are left out.
struct Tags<'a>(&'a str);
impl<'a> Iterator for Tags<'a> {
    type Item = Tag<'a>;
    fn next(&mut self) -> Option<Tag<'a>> {
        loop {
            let s = &self.0[self.0.find('<')? + 1..];
            if let Some(c) = s.strip_prefix("!--") {
                self.0 = &c[c.find("-->")?..];
                continue;
            }
            // a > inside quotes does not end the tag
            let mut quote = None;
            let end = s.find(|c| {
                match quote {
                    Some(q) if q == c => quote = None,
                    None if c == '"' || c == '\'' => quote = Some(c),
                    None => return c == '>',
                    _ => {}
                }
                false
            })?;
            self.0 = &s[end + 1..];
            let t = &s[..end];
            if t.starts_with(['?', '!']) {
                continue;
            }
            let (end, t) = t.strip_prefix('/').map_or((false, t), |t| (true, t));
            let (empty, t) = t.strip_suffix('/').map_or((false, t), |t| (true, t));
            let (name, rest) = t.split_once(char::is_whitespace).unwrap_or((t, ""));
            return Some(Tag {
                name,
                rest,
                end,
                empty,
            });
        }
    }
}

/// A layer of Krita on a canvas: a few lines of text, then tiles of 64 x 64 with their place, each packed or not. Colors lie as BGRA.
fn tiles(data: &[u8], empty: &[u8], w: usize, h: usize, left: i64, top: i64) -> Option<Vec<u8>> {
    let mut at = 0;
    let mut line = || {
        let n = data.get(at..)?.iter().take(200).position(|b| *b == b'\n')?;
        let s = std::str::from_utf8(&data[at..at + n]).ok()?;
        at += n + 1;
        Some((s, at))
    };
    let mut head = |name: &str, want: Option<usize>| {
        let n = line()?.0.strip_prefix(name)?.trim().parse::<usize>().ok()?;
        want.is_none_or(|w| w == n).then_some(n)
    };
    head("VERSION", Some(2))?;
    head("TILEWIDTH", Some(TILE))?;
    head("TILEHEIGHT", Some(TILE))?;
    head("PIXELSIZE", Some(4))?;
    let count = head("DATA", None)?;
    let first = match empty {
        &[b, g, r, a] => [r, g, b, a],
        _ => [0; 4],
    };
    let mut out = first.repeat(w * h);
    const SIZE: usize = TILE * TILE * 4;
    let mut plain = Vec::with_capacity(SIZE);
    let mut from = at;
    for _ in 0..count {
        let n = data
            .get(from..)?
            .iter()
            .take(200)
            .position(|b| *b == b'\n')?;
        let text = std::str::from_utf8(&data[from..from + n]).ok()?;
        let mut part = text.split(',');
        let x = part.next()?.trim().parse::<i32>().ok()? as i64 + left;
        let y = part.next()?.trim().parse::<i32>().ok()? as i64 + top;
        if part.next()? != "LZF" {
            return None;
        }
        let size = part.next()?.trim().parse::<usize>().ok()?;
        from += n + 1;
        let tile = data.get(from..from.checked_add(size)?)?;
        from += size;
        // packed tiles hold all of one color channel, then all of the next
        let packed = match tile.first()? {
            0 => false,
            1 => true,
            _ => return None,
        };
        let px = if packed {
            unpack(&tile[1..], SIZE, &mut plain)?;
            &plain
        } else {
            &tile[1..]
        };
        if px.len() != SIZE {
            return None;
        }
        for j in 0..TILE * TILE {
            let (x, y) = (x + (j % TILE) as i64, y + (j / TILE) as i64);
            if x < 0 || y < 0 || x >= w as i64 || y >= h as i64 {
                continue;
            }
            let o = (y as usize * w + x as usize) * 4;
            for (c, slot) in [2, 1, 0, 3].into_iter().enumerate() {
                out[o + slot] = px[if packed {
                    c * TILE * TILE + j
                } else {
                    j * 4 + c
                }];
            }
        }
    }
    Some(out)
}
/// LZF as Krita writes it: runs of new bytes, and copies of what came before.
fn unpack(from: &[u8], size: usize, out: &mut Vec<u8>) -> Option<()> {
    out.clear();
    let mut bytes = from.iter().copied();
    while let Some(b) = bytes.next() {
        let b = b as usize;
        if b < 32 {
            for _ in 0..=b {
                out.push(bytes.next()?);
            }
        } else {
            let mut n = b >> 5;
            if n == 7 {
                n += bytes.next()? as usize;
            }
            let back = ((b & 31) << 8) + bytes.next()? as usize + 1;
            let start = out.len().checked_sub(back)?;
            for i in start..start + n + 2 {
                out.push(out[i]);
            }
        }
        if out.len() > size {
            return None;
        }
    }
    (out.len() == size).then_some(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// (name, visible, plain, opacity in percent)
    fn list(xml: &str, krita: bool) -> Option<Vec<(String, bool, bool, u32)>> {
        let (size, l) = layers(xml, krita)?;
        assert_eq!(size, (160, 120));
        let one = |l: Layer| {
            let a = l.about;
            (a.name, a.show, a.plain, (a.opacity * 100.).round() as u32)
        };
        Some(l.into_iter().map(one).collect())
    }
    fn is(name: &str, show: bool, plain: bool, opacity: u32) -> (String, bool, bool, u32) {
        (name.into(), show, plain, opacity)
    }
    #[test]
    fn layers_of_krita_with_groups_and_masks() {
        let paint = r#"colorspacename="RGBA" compositeop="normal" channelflags="" nodetype="paintlayer" x="0" y="0""#;
        let xml = |inside: &str| {
            format!(
                "<?xml version=\"1.0\"?><!DOCTYPE DOC><DOC><IMAGE width=\"160\" height=\"120\" name=\"a > b\"><layers>{inside}</layers></IMAGE></DOC>"
            )
        };
        let text = xml(&format!(
            r#"<layer name="Say &quot;hi&quot; &#38; &lt;go>" filename="layer1" opacity="128" visible="1" {paint}/>
            <!-- <layer name="no"/> -->
            <layer name="Group" nodetype="grouplayer" opacity="255" visible="0" compositeop="normal"><layers>
              <layer name="In" opacity="255" visible="1" {paint}/></layers></layer>
            <layer name="Faded" nodetype="grouplayer" opacity="100" visible="1" compositeop="normal"><layers>
              <layer name="In 2" opacity="255" visible="1" {paint}/></layers></layer>
            <layer name="Masked" opacity="255" visible="1" {paint}><masks><mask name="m" nodetype="transparencymask"/></masks></layer>
            <layer name="Words" opacity="255" visible="1" nodetype="shapelayer" compositeop="normal"/>
            <layer name="Deep" opacity="255" visible="1" {}/>
            <layer name="Dark" opacity="255" visible="1" {}/>"#,
            paint.replace("RGBA", "RGBA16"),
            paint.replace("normal", "multiply"),
        ));
        assert_eq!(
            list(&text, true).unwrap(),
            [
                is("Say \"hi\" & <go>", true, true, 50),
                is("Group", false, true, 100),
                is("In", false, true, 100),
                is("Faded", false, true, 39),
                is("In 2", true, false, 100),
                is("Masked", true, false, 100),
                is("Words", true, false, 100),
                is("Deep", true, false, 100),
                is("Dark", true, false, 100),
            ]
        );
        let group = r#"<layer name="G" nodetype="grouplayer"><masks><mask/></masks></layer>"#;
        assert!(list(&xml(group), true).is_none());
        for broken in [
            "",
            "<",
            "<IMAGE",
            "<IMAGE width=\"160\">",
            "</layers></layer>",
        ] {
            assert!(list(broken, true).is_none(), "{broken}");
        }
    }
    #[test]
    fn layers_of_openraster() {
        let xml = r#"<image w="160" h="120"><stack><stack visibility="hidden"><layer src="a.png" name="A"/></stack>
            <layer src="b.png" name="B" opacity="0.6" composite-op="svg:src-over"/><layer src="c.png" name='C' composite-op="svg:multiply"/></stack></image>"#;
        assert_eq!(
            list(xml, false).unwrap(),
            [
                is("A", false, true, 100),
                is("B", true, true, 60),
                is("C", true, false, 100)
            ]
        );
    }
    #[test]
    fn strange_tiles_are_refused() {
        let head = "VERSION 2\nTILEWIDTH 64\nTILEHEIGHT 64\nPIXELSIZE 4\nDATA 1\n";
        let read = |rest: &[u8]| {
            tiles(
                &[head.as_bytes(), rest].concat(),
                &[1, 2, 3, 4],
                70,
                70,
                0,
                0,
            )
        };
        let px = [9u8, 8, 7, 255].repeat(TILE * TILE);
        let plain = [b"-64,64,LZF,16385\n\0".as_slice(), &px].concat();
        assert_eq!(
            read(&plain).unwrap()[..4],
            [3, 2, 1, 4],
            "a tile outside, on the color of the layer"
        );
        let plain = [b"0,0,LZF,16385\n\0".as_slice(), &px].concat();
        assert_eq!(read(&plain).unwrap()[..4], [7, 8, 9, 255]);
        for bad in [
            &b""[..],
            b"0,0,LZF",
            b"0,0,LZF,99999999999999999999\n",
            b"0,0,LZF,18446744073709551615\n\x01",
            b"0,0,LZF,3\n\x01\xe0\xff",
            b"0,0,LZF,4\n\x01\x20\x05\x00",
            b"0,0,ZIP,1\n\x01",
        ] {
            assert!(read(bad).is_none());
        }
        assert!(tiles(b"VERSION 1\n", &[], 1, 1, 0, 0).is_none());
    }
    #[test]
    fn a_part_never_unpacks_to_more_than_allowed() {
        let file = std::fs::read(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/editors/krita.kra"
        ))
        .unwrap();
        let mut zip = Zip::new(Cursor::new(&file[..])).unwrap();
        let all = part(&mut zip, "maindoc.xml", 1 << 20).unwrap().len() as u64;
        assert!(part(&mut zip, "maindoc.xml", all).is_ok());
        assert!(part(&mut zip, "maindoc.xml", all - 1).is_err());
        assert!(part(&mut zip, "not there", 9).is_err());
    }
}
