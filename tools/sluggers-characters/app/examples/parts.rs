//! For tests: writes the finished files of some characters into folders. parts KEYS ISO FOLDER OUT
use sluggers::{baseball, make, sluggers as wii};
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let (b, s) = (baseball::Disc::open(a[2].as_ref()).unwrap(), wii::Disc::open(a[3].as_ref()).unwrap());
    let mut sums = vec![];
    for key in make::pick(&a[1]).unwrap() {
        let p = make::character(key, &b, &s).unwrap();
        let d = std::path::Path::new(&a[4]).join(key);
        std::fs::create_dir_all(&d).unwrap();
        for (n, b) in &p {
            std::fs::write(d.join(n), b).unwrap();
        }
        sums.push(format!("  \"{key}\": \"{}\"", make::digest(&p)));
    }
    println!("{{\n{}\n}}", sums.join(",\n"));
}
