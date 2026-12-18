//! Build local model comparisons for the three-player native DK experiment.
use mssb_clone_core::{Result, binary::Dol, disc::Disc, jersey::Jersey, texture::Gpc};
use std::{env, fs, path::PathBuf};

fn main() -> Result<()> {
    let [image, output] = env::args_os()
        .skip(1)
        .map(PathBuf::from)
        .collect::<Vec<_>>()
        .try_into()
        .expect("native_dk <retail.iso> <new-directory>");
    let disc = Disc::iso(image)?;
    let dol = Dol::new(disc.system("main.dol")?)?;
    let near = disc.load_subfile(&dol, 38)?;
    let far = disc.load_subfile(&dol, 39)?;
    assert_eq!(
        near.as_slice(),
        disc.effective_body(&dol, 2)?.as_slice(),
        "unexpected ARAM copy"
    );
    let kits = [
        ("07", [78, 28, 147], [233, 179, 40]),
        ("42", [174, 14, 32], [18, 38, 90]),
        ("99", [5, 105, 53], [230, 161, 36]),
    ];
    fs::create_dir(&output)?;
    for (view, bytes) in [("near", near), ("far", far)] {
        let src = Gpc::new(bytes)?;
        fs::write(output.join(format!("original.{view}")), &src.data)?;
        for (roster, (number, primary, secondary)) in kits.into_iter().enumerate() {
            let mut model = src.clone();
            Jersey {
                home: true,
                primary,
                secondary,
                number: number.into(),
            }
            .apply(2, &mut model)?;
            assert_eq!(model.data.len(), src.data.len());
            assert_eq!(model.data[..20], src.data[..20]);
            println!(
                "roster {roster} #{number} {view} {:x}",
                md5::compute(&model.data)
            );
            fs::write(output.join(format!("0-{roster}.{view}")), model.data)?;
        }
    }
    Ok(())
}
