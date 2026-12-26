//! For tests: writes the finished files of some characters into folders. parts KEYS ISO FOLDER OUT
use sluggers::{baseball, make, sluggers as wii};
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
    println!("{{\n{},\n  \"voices\": {{\n{}\n  }}\n}}", sums.join(",\n"), voices.join(",\n"));
}
