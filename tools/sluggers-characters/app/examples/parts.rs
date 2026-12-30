//! For tests: writes the finished files of some characters into folders, and prints all checksums for data/expected.json. With "all" also
//! those of the stadiums, which takes some minutes. parts KEYS ISO FOLDER OUT
use sluggers::{baseball, make, music, pages, sluggers as wii, stadium};
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let (b, s) = (baseball::Disc::open(a[2].as_ref()).unwrap(), wii::Disc::open(a[3].as_ref()).unwrap());
    let archive = s.archive().unwrap();
    let (mut sums, mut voices) = (vec![], std::collections::BTreeMap::new());
    for key in make::pick(&a[1]).unwrap() {
        let p = make::character(key, &b, &s).unwrap();
        let d = std::path::Path::new(&a[4]).join(key);
        std::fs::create_dir_all(&d).unwrap();
        for (n, b) in &p {
            std::fs::write(d.join(n), b).unwrap();
        }
        let v = s.voices(&archive, sluggers::job::recipe(key)["sluggers_folder"].as_u64().unwrap() as usize).unwrap();
        voices.insert(v.word().to_string(), v.digest());
        sums.push(format!("  \"{key}\": \"{}\"", make::digest(&p)));
    }
    let voices: Vec<String> = voices.iter().map(|(w, s)| format!("    \"{w}\": \"{s}\"")).collect();
    let mut parks = vec![];
    for p in stadium::ALL.iter().filter(|_| a[1] == "all") {
        let file = |as_before| stadium::make(p, false, &s, &b, as_before, &|_, _, _| true).unwrap().digest();
        // only Toy Field is another one in the place of Mario Stadium
        let before = if p.id == "toy-field" { format!("\"file_2.2.0\": \"{}\", ", file(true)) } else { String::new() };
        let file = file(false);
        let song = music::stream(&music::read(&s.music(p.music).unwrap()).unwrap(), music::SIZE).unwrap();
        let (song, shot) = (&sluggers::bytes::sha(&song)[..16], pages::digest(&pages::shot(p, false, &s).unwrap()));
        let night = if p.night {
            let file = stadium::make(p, true, &s, &b, false, &|_, _, _| true).unwrap().digest();
            format!(", \"night_file\": \"{file}\", \"night_picture\": \"{}\"", pages::digest(&pages::shot(p, true, &s).unwrap()))
        } else {
            String::new()
        };
        parks.push(format!("    \"{}\": {{ \"file\": \"{file}\", {before}\"music\": \"{song}\", \"picture\": \"{shot}\"{night} }}", p.id));
    }
    let list = |name: &str, l: Vec<String>| format!("  \"{name}\": {{\n{}\n  }}", l.join(",\n"));
    println!("{{\n{},\n{},\n{}\n}}", sums.join(",\n"), list("voices", voices), list("stadiums", parks));
}
