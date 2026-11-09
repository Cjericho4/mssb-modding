//! Optional retail model oracle. Generated game data stays under gitignored .scratch/.
use mssb_clone_core::gpc;
use std::{fs, path::Path, process::Command};

fn scratch_dir() -> tempfile::TempDir {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../.scratch");
    fs::create_dir_all(&root).unwrap();
    tempfile::tempdir_in(root).unwrap()
}

#[test]
fn every_character_gpc_roundtrip() {
    let Ok(disc) = std::env::var("MSSB_DISC") else {
        eprintln!("skipped retail model parity: set MSSB_DISC");
        return;
    };
    let tmp = scratch_dir();
    let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let output = Command::new("python3")
        .current_dir(&repo)
        .args([
            "-c",
            r#"
import sys
from pathlib import Path
sys.path.insert(0, 'tools/datamap')
import disc, catalog, gpc
with_disc = disc.Disc(sys.argv[1])
cat = catalog.Catalog(with_disc)
rows=[]
for f,kind in gpc.character_files(cat):
    if kind != 'model': continue
    data=cat.data(f)
    assert gpc.encode(gpc.decode(data)) == data, f.id
    name=str(len(rows))+'.gpc'
    (Path(sys.argv[2])/name).write_bytes(data)
    rows.append(f.id+' '+name)
(Path(sys.argv[2])/'models.txt').write_text('\n'.join(rows))
with_disc.close()
"#,
        ])
        .arg(disc)
        .arg(tmp.path())
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let manifest = fs::read_to_string(tmp.path().join("models.txt")).unwrap();
    let mut count = 0;
    for line in manifest.lines() {
        let (id, file) = line.split_once(' ').unwrap();
        let bytes = fs::read(tmp.path().join(file)).unwrap();
        let model = gpc::decode(&bytes).unwrap_or_else(|e| panic!("{id}: {e}"));
        let encoded = gpc::encode(&model).unwrap_or_else(|e| panic!("{id}: {e}"));
        assert_eq!(encoded.len(), bytes.len(), "{id}: length");
        assert!(
            encoded == bytes,
            "{id}: first difference {:?}",
            encoded.iter().zip(&bytes).position(|(a, b)| a != b)
        );
        count += 1;
    }
    assert_eq!(count, 469);
    eprintln!(
        "{count} distinct retail bodies and sub-items match Python and retail bytes (all 54 characters)"
    );
}

#[test]
fn mario_mesh_matches_python() {
    let Ok(disc) = std::env::var("MSSB_DISC") else {
        eprintln!("skipped Mario import parity: set MSSB_DISC");
        return;
    };
    let tmp = scratch_dir();
    let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let export = Command::new("python3")
        .current_dir(&repo)
        .args([
            "tools/datamap/export_gltf.py",
            "--disc",
            &disc,
            "--character",
            "mario",
            "--no-attachments",
            "--bank",
            "10",
            "--sequence",
            "2",
            "--out",
        ])
        .arg(tmp.path().join("mario.gltf"))
        .output()
        .unwrap();
    assert!(
        export.status.success(),
        "{}",
        String::from_utf8_lossy(&export.stderr)
    );
    let oracle = Command::new("python3")
        .current_dir(&repo)
        .args([
            "-c",
            r#"
import sys
from pathlib import Path
sys.path.insert(0,'tools/datamap')
import import_model as im, import_anim as ia, mssb_files
root=Path(sys.argv[2])
d,cat=mssb_files.open_catalog(sys.argv[1])
doc,blob=ia.load_gltf(root/'mario.gltf')
neutral=im.neutral_mesh(doc,blob,cat.data(cat.find('subfile.0')))
# Check the strengthened Python retail invariants as well as Rust/Python byte parity.
import unittest, gpc
from test_import_model import semantic, resolved_draws, compare
retail=cat.data(cat.find('subfile.0'))
for case in ('unchanged', 'edited'):
    if case == 'edited':
        # New directions and nonretail byte ratios exercise truncation and largest remainder;
        # reverse the triangles to force command reconstruction away from export ordering.
        neutral['skin'].reverse()
        for _,corners,*draw in neutral['skin']:
            for c in corners:
                c['pos'] = (c['pos'][0] * 1.01, c['pos'][1], c['pos'][2])
                c['nrm'] = (2 / 7, 3 / 7, 6 / 7)
                if len(c['influences']) == 2:
                    c['influences'] = [(c['influences'][0][0], .3), (c['influences'][1][0], .7)]
    for track in (0,1):
        src=cat.data(cat.find('subfile.%d'%track))
        (root/('template%d.gpc'%track)).write_bytes(src)
        data,notes,used=im.build_body(src,neutral,'subfile.%d'%track,exported=track==0)
        (root/('%s-expected%d.gpc'%(case,track))).write_bytes(data)
        (root/('%s-notes%d.txt'%(case,track))).write_text('\n'.join(notes))
        if case == 'unchanged' and track == 0:
            compare(unittest.TestCase(), semantic(retail), semantic(data), normal_tol=0, weight_tol=0)
            assert resolved_draws(retail) == resolved_draws(data)
            assert len(data) <= len(retail)
            old,new = gpc.decode(retail),gpc.decode(data)
            assert old['morph'] == new['morph']
            assert old['geo']['descriptors'][1] == new['geo']['descriptors'][1]
cat.disc.close()
"#,
        ])
        .arg(&disc)
        .arg(tmp.path())
        .output()
        .unwrap();
    assert!(
        oracle.status.success(),
        "{}",
        String::from_utf8_lossy(&oracle.stderr)
    );
    let (doc, blob) = mssb_clone_core::gltf::mesh::load(&tmp.path().join("mario.gltf")).unwrap();
    let hi = fs::read(tmp.path().join("template0.gpc")).unwrap();
    let mut neutral = mssb_clone_core::import_model::neutral_mesh(&doc, &blob, &hi).unwrap();
    for case in ["unchanged", "edited"] {
        if case == "edited" {
            neutral.skin.reverse();
            for tri in &mut neutral.skin {
                for c in &mut tri.corners {
                    c.pos[0] *= 1.01;
                    c.nrm = Some([2.0 / 7.0, 3.0 / 7.0, 6.0 / 7.0]);
                    if c.influences.len() == 2 {
                        c.influences[0].1 = 0.3;
                        c.influences[1].1 = 0.7;
                    }
                }
            }
        }
        for track in 0..2 {
            let src = fs::read(tmp.path().join(format!("template{track}.gpc"))).unwrap();
            let built = mssb_clone_core::import_model::build_body(
                &src,
                &neutral,
                &format!("subfile.{track}"),
                track == 0,
            )
            .unwrap();
            let expected =
                fs::read(tmp.path().join(format!("{case}-expected{track}.gpc"))).unwrap();
            assert_eq!(
                built.data.len(),
                expected.len(),
                "{case} track {track} length"
            );
            assert!(
                built.data == expected,
                "{case} track {track}: first difference {:?}",
                built.data.iter().zip(&expected).position(|(a, b)| a != b)
            );
            assert_eq!(
                built.notes.join("\n"),
                fs::read_to_string(tmp.path().join(format!("{case}-notes{track}.txt"))).unwrap()
            );
            if track == 0 {
                assert_eq!(built.workspace, 0x5260);
            }
            eprintln!(
                "Mario {case} track {track}: {} bytes identical to Python",
                built.data.len()
            );
        }
    }
}

fn compare_tree(a: &Path, b: &Path) {
    let mut names: Vec<_> = fs::read_dir(a)
        .unwrap()
        .map(|e| e.unwrap().file_name())
        .collect();
    let mut other: Vec<_> = fs::read_dir(b)
        .unwrap()
        .map(|e| e.unwrap().file_name())
        .collect();
    names.sort();
    other.sort();
    assert_eq!(names, other, "directory {}", a.display());
    for name in names {
        let aa = a.join(&name);
        let bb = b.join(name);
        if aa.is_dir() {
            compare_tree(&aa, &bb);
            continue;
        }
        compare_files(&aa, &bb);
    }
}

fn compare_files(a: &Path, b: &Path) {
    use std::io::Read;
    assert_eq!(
        fs::metadata(a).unwrap().len(),
        fs::metadata(b).unwrap().len(),
        "{} length",
        a.display()
    );
    let mut x = fs::File::open(a).unwrap();
    let mut y = fs::File::open(b).unwrap();
    let (mut ab, mut ba) = (vec![0; 1 << 20], vec![0; 1 << 20]);
    loop {
        let n = x.read(&mut ab).unwrap();
        if n == 0 {
            break;
        }
        y.read_exact(&mut ba[..n]).unwrap();
        assert!(ab[..n] == ba[..n], "{} differs", a.display());
    }
}

#[test]
fn mario_disc_and_cli_match_python() {
    let Ok(disc) = std::env::var("MSSB_DISC") else {
        eprintln!("skipped disc write parity: set MSSB_DISC");
        return;
    };
    let tmp = scratch_dir();
    let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let gltf = tmp.path().join("mario.gltf");
    let export = Command::new("python3")
        .current_dir(&repo)
        .args([
            "tools/datamap/export_gltf.py",
            "--disc",
            &disc,
            "--character",
            "mario",
            "--no-attachments",
            "--bank",
            "10",
            "--sequence",
            "2",
            "--out",
        ])
        .arg(&gltf)
        .output()
        .unwrap();
    assert!(
        export.status.success(),
        "{}",
        String::from_utf8_lossy(&export.stderr)
    );
    // Exercise unchanged retail-shaped output and a tiny edit that also updates lo.
    for case in ["unchanged", "small"] {
        if case == "small" {
            let mut doc: serde_json::Value =
                serde_json::from_slice(&fs::read(&gltf).unwrap()).unwrap();
            let indices: Vec<_> = doc["meshes"]
                .as_array()
                .unwrap()
                .iter()
                .flat_map(|m| {
                    m["primitives"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .map(|p| p["indices"].as_u64().unwrap() as usize)
                })
                .collect();
            for i in indices {
                doc["accessors"][i]["count"] = serde_json::json!(3);
            }
            fs::write(&gltf, serde_json::to_vec(&doc).unwrap()).unwrap();
        }
        let py = tmp.path().join(format!("python-{case}"));
        let rust = tmp.path().join(format!("rust-{case}"));
        let expected = Command::new("python3")
            .current_dir(&repo)
            .args(["tools/datamap/import_model.py", "--disc", &disc, "--gltf"])
            .arg(&gltf)
            .args(["--character", "mario", "--out"])
            .arg(&py)
            .output()
            .unwrap();
        assert!(
            expected.status.success(),
            "{}",
            String::from_utf8_lossy(&expected.stderr)
        );
        let actual = Command::new(env!("CARGO_BIN_EXE_mssb-clone"))
            .args(["import-model", "--disc", &disc, "--gltf"])
            .arg(&gltf)
            .args(["--character", "mario", "--out"])
            .arg(&rust)
            .output()
            .unwrap();
        assert!(
            actual.status.success(),
            "{}",
            String::from_utf8_lossy(&actual.stderr)
        );
        let expected_text = String::from_utf8(expected.stdout)
            .unwrap()
            .replace(&py.to_string_lossy().to_string(), "OUTPUT");
        let actual_text = String::from_utf8(actual.stdout).unwrap();
        let actual_text = actual_text
            .lines()
            .filter(|s| !s.starts_with("copying "))
            .collect::<Vec<_>>()
            .join("\n")
            + "\n";
        assert_eq!(
            actual_text.replace(&rust.to_string_lossy().to_string(), "OUTPUT"),
            expected_text
        );
        compare_tree(&py, &rust);
        if case == "unchanged" && std::env::var("MSSB_MODEL_ISO").as_deref() == Ok("1") {
            let py_iso = tmp.path().join("python.iso");
            let rust_iso = tmp.path().join("rust.iso");
            let expected = Command::new("python3")
                .current_dir(&repo)
                .args(["tools/datamap/import_model.py", "--disc", &disc, "--gltf"])
                .arg(&gltf)
                .args(["--character", "mario", "--out"])
                .arg(&py_iso)
                .output()
                .unwrap();
            assert!(
                expected.status.success(),
                "{}",
                String::from_utf8_lossy(&expected.stderr)
            );
            let actual = Command::new(env!("CARGO_BIN_EXE_mssb-clone"))
                .args(["import-model", "--disc", &disc, "--gltf"])
                .arg(&gltf)
                .args(["--character", "mario", "--out"])
                .arg(&rust_iso)
                .output()
                .unwrap();
            assert!(
                actual.status.success(),
                "{}",
                String::from_utf8_lossy(&actual.stderr)
            );
            compare_files(&py_iso, &rust_iso);
            eprintln!(
                "Mario ISO: all {} bytes match Python",
                fs::metadata(&py_iso).unwrap().len()
            );
            fs::remove_file(py_iso).unwrap();
            fs::remove_file(rust_iso).unwrap();
        }
        eprintln!("Mario {case}: complete disc folder and report match Python\n{expected_text}");
        fs::remove_dir_all(&py).unwrap();
        fs::remove_dir_all(&rust).unwrap();
    }
}

/// Broader optional audit: every unchanged export the Python importer supports, plus refusals.
#[test]
fn all_character_imports_match_python() {
    let Ok(disc) = std::env::var("MSSB_DISC") else {
        return;
    };
    let tmp = scratch_dir();
    let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let output=Command::new("python3").current_dir(&repo).args(["-c",r#"
import sys,subprocess,json
from pathlib import Path
sys.path.insert(0,'tools/datamap')
import import_model as im, import_anim as ia, mssb_files
root=Path(sys.argv[2])
d,cat=mssb_files.open_catalog(sys.argv[1])
dol=bytes(cat.disc.dol.data)
rows=[]
for c in range(54):
    problems=im.body_entries(cat,dol,c)[3]
    if problems:
        try: im.plan_import(cat,dol,{},b'',c)
        except im.ModelError as e: rows.append({'c':c,'error':str(e),'shared':True})
        continue
    path=root/('%d.gltf'%c)
    subprocess.run([sys.executable,'tools/datamap/export_gltf.py','--disc',sys.argv[1],'--character',str(c),'--no-attachments','--bank','10','--sequence','2','--out',str(path)],check=True,capture_output=True)
    doc,blob=ia.load_gltf(path)
    try: files,report=im.plan_import(cat,dol,doc,blob,c)
    except im.ModelError as e:
        rows.append({'c':c,'error':str(e)})
        continue
    for fid,data in files.items(): (root/('%d-%s.gpc'%(c,fid))).write_bytes(data)
    rows.append({'c':c,'files':list(files),'summary':im.summary(report)})
(root/'grid.json').write_text(json.dumps(rows))
cat.disc.close()
"#]).arg(&disc).arg(tmp.path()).output().unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let input = if Path::new(&disc).is_file() {
        mssb_clone_core::disc::Disc::iso(&disc)
    } else {
        mssb_clone_core::disc::Disc::folder(&disc)
    }
    .unwrap();
    let dol = mssb_clone_core::binary::Dol::new(input.system("main.dol").unwrap()).unwrap();
    let rows: serde_json::Value =
        serde_json::from_slice(&fs::read(tmp.path().join("grid.json")).unwrap()).unwrap();
    let (mut passed, mut refused) = (Vec::new(), Vec::new());
    for row in rows.as_array().unwrap() {
        let c = row["c"].as_u64().unwrap() as usize;
        let (doc, blob) = if row["shared"] == true {
            (serde_json::json!({}), vec![])
        } else {
            mssb_clone_core::gltf::mesh::load(&tmp.path().join(format!("{c}.gltf"))).unwrap()
        };
        let actual = mssb_clone_core::import_model::plan_import(
            &input,
            &dol,
            &doc,
            &blob,
            c,
            mssb_clone_core::import_model::LoMode::Auto,
        );
        if let Some(error) = row["error"].as_str() {
            assert_eq!(actual.unwrap_err().message, error, "character {c}");
            refused.push(c);
            continue;
        }
        let plan = actual.unwrap_or_else(|e| panic!("character {c}: {e}"));
        assert_eq!(
            plan.report.summary(),
            row["summary"].as_str().unwrap(),
            "character {c} summary"
        );
        assert_eq!(
            plan.files
                .iter()
                .map(|(id, _)| id.as_str())
                .collect::<Vec<_>>(),
            row["files"]
                .as_array()
                .unwrap()
                .iter()
                .map(|id| id.as_str().unwrap())
                .collect::<Vec<_>>(),
            "character {c} file IDs"
        );
        for (id, data) in &plan.files {
            let expected = fs::read(tmp.path().join(format!("{c}-{id}.gpc"))).unwrap();
            assert_eq!(data.len(), expected.len(), "{c} {id}: length");
            assert!(
                *data == expected,
                "{c} {id}: first difference {:?}",
                data.iter().zip(&expected).position(|(a, b)| a != b)
            );
        }
        passed.push(c);
    }
    assert_eq!(passed.len() + refused.len(), 54);
    eprintln!(
        "Import grid: {} exact characters {passed:?}; {} matching refusals {refused:?}",
        passed.len(),
        refused.len()
    );
}
