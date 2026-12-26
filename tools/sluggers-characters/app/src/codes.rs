//! Finds, in Rio's own settings, a switched-on code that changes the same places of the game as our loader. Only reads.
use serde_json::Value;
use std::{collections::BTreeSet, fs, path::Path};

/// every address the loader hooks or changes, as a code list writes it (without the top bits)
fn ours() -> BTreeSet<u32> {
    let l: Value = serde_json::from_str(include_str!("../data/loader.json")).expect("loader");
    let k = &l["counts"][0];
    let col = |v: &Value, i: usize| v.as_array().unwrap().iter().map(|r| r[i].as_u64().unwrap() as u32 & 0x1FFFFFE).collect::<Vec<_>>();
    let mut s: BTreeSet<u32> = col(&l["pokes"], 0).into_iter().chain(col(&k["sites"], 0)).chain(col(&k["later"], 3)).collect();
    s.insert(l["main"].as_u64().unwrap() as u32 & 0x1FFFFFE);
    s
}

/// Names of the switched-on codes in one settings file that touch our places.
fn in_file(text: &str, ours: &BTreeSet<u32>) -> Vec<String> {
    let (mut section, mut name) = (String::new(), String::new());
    let (mut on, mut codes): (BTreeSet<String>, Vec<(String, Vec<u32>)>) = (BTreeSet::new(), Vec::new());
    let clean = |l: &str| l[1..].split(" [").next().unwrap_or("").trim().to_string();
    for l in text.lines().map(str::trim) {
        if l.starts_with('[') {
            section = l.to_lowercase();
        } else if section == "[gecko_enabled]" && l.starts_with('$') {
            on.insert(clean(l));
        } else if section == "[gecko]" && (l.starts_with('$') || l.starts_with("+$")) {
            if let Some(l) = l.strip_prefix('+') {
                on.insert(clean(l));
            }
            name = clean(l.trim_start_matches('+'));
            codes.push((name.clone(), vec![]));
        } else if section == "[gecko]" && !name.is_empty() {
            let w: Vec<u32> = l.split_whitespace().take(2).filter_map(|x| u32::from_str_radix(x, 16).ok()).collect();
            if let (2, Some(c)) = (w.len(), codes.last_mut()) {
                c.1.extend(w);
            }
        }
    }
    codes.into_iter().filter(|(n, w)| on.contains(n) && touches(w, ours)).map(|(n, _)| n).collect()
}

fn touches(w: &[u32], ours: &BTreeSet<u32>) -> bool {
    let mut i = 0;
    while i + 1 < w.len() {
        let op = w[i] >> 24 & 0xFE;
        if matches!(op, 0x00 | 0x02 | 0x04 | 0x06 | 0xC2 | 0xC6) && ours.contains(&(w[i] & 0x1FFFFFE)) {
            return true;
        }
        i += 2 + match op {
            0xC0 | 0xC2 => 2 * w[i + 1] as usize,
            0x06 => 2 * (w[i + 1] as usize).div_ceil(8),
            _ => 0,
        };
    }
    false
}

/// (name of the code, its settings file) for the first conflict in these Rio folders
pub fn conflict(users: &[std::path::PathBuf]) -> Option<(String, String)> {
    let ours = ours();
    for u in users {
        for f in ["GYQE01.ini", "GYQE01r0.ini", "GYQ.ini"] {
            let p: &Path = &u.join("GameSettings").join(f);
            if let Some(n) = fs::read(p).ok().and_then(|t| in_file(&String::from_utf8_lossy(&t), &ours).into_iter().next()) {
                return Some((n, p.display().to_string()));
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    fn file(code: &str, on: bool) -> String {
        format!("[Gecko]\n$Old one [somebody]\n{code}\n$Other\n04000000 00000000\n[Gecko_Enabled]\n{}$Other\n", if on { "$Old one\n" } else { "" })
    }
    #[test]
    fn finds_only_what_is_on_and_meets_us() {
        let o = ours();
        assert_eq!(o.len(), 26 + 40 + 24 + 2 + 1);
        for c in ["C20092D4 00000001\n60000000 00000000", "04015504 88630253", "C26B41C0 00000001\n60000000 00000000"] {
            assert_eq!(in_file(&file(c, true), &o), ["Old one"], "{c}");
            assert!(in_file(&file(c, false), &o).is_empty());
        }
        // the player tag's place, and our address only as data inside another code
        assert!(in_file(&file("C2017814 00000001\nC20092D4 00000000", true), &o).is_empty());
        assert_eq!(in_file("[Gecko]\r\n+$Old one\r\nC20092D4 00000001\r\n60000000 00000000\r\n", &o), ["Old one"]);
    }
    #[test]
    fn real_lists() {
        let o = ours();
        let read = |v: &str| std::env::var(v).ok().map(|p| fs::read_to_string(p).unwrap());
        if let Some(t) = read("OLD_LIST") {
            assert_eq!(in_file(&file(&t, true), &o).len(), 1);
        }
        if let Some(t) = read("TAG_LIST") {
            assert!(in_file(&file(&t, true), &o).is_empty());
        }
    }
}
