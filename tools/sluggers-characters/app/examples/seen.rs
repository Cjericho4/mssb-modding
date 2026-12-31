//! seen MSSB.iso SLUGGERS.rvz FILE: looks at all stadiums from every place of the cameras and writes data/seen.json, see `sight::find`. Needed
//! again when something changes that the answer depends on; the program would look by itself until then. Takes about five minutes.
use sluggers::{baseball, pages, sluggers as wii, stadium};
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let b = baseball::Disc::open(a[1].as_ref()).unwrap();
    let s = wii::Disc::open(a[2].as_ref()).unwrap();
    let all: Vec<&stadium::Stadium> = stadium::ALL.iter().collect();
    let mut out = vec![];
    for (p, night) in pages::versions(&all, true) {
        let name = format!("{}{}", p.id, if night { " at night" } else { "" });
        println!("{name}");
        out.push(format!("\"{name}\": {}", stadium::looked_at(p, night, &s, &b).unwrap()));
    }
    std::fs::write(&a[3], format!("{{\n{}\n}}\n", out.join(",\n"))).unwrap();
}
