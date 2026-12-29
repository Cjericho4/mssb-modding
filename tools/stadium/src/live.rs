//! "See it in the game": plays a private, offline demo in the user's own Project Rio and keeps pictures of
//! the park from set camera spots. Everything happens in a throwaway folder that is deleted afterwards.
use mssb_clone_core::{
    Error, Result,
    custom_textures::{decode_png, rgba_png},
};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    fmt::Write as _,
    fs,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    time::{Duration, Instant, SystemTime},
};

fn err<T>(message: impl Into<String>) -> Result<T> {
    Err(Error::new(message.into()))
}

/// `tour.s`, assembled by `tour.sh`.
#[rustfmt::skip]
const CODE: [u32; 94] = [
    0x9421ffe0, 0x7c0802a6, 0x90010024, 0x93e1001c, 0x48000019, 0x00000000, 0x00000000, 0x00000000,
    0x00000000, 0x00000000, 0x7fe802a6, 0x3c60800f, 0xa003877c, 0x2c000005, 0x40820128, 0x3c608089,
    0x88032ab5, 0x2c000000, 0x41820118, 0x809f0004, 0x80bf0008, 0x7c042800, 0x41810108, 0x41800010,
    0x38040001, 0x901f0004, 0x480000ec, 0x80df0000, 0x800d8140, 0x2c000001, 0x4182001c, 0x2c060000,
    0x418200e0, 0x38c00000, 0x90df0000, 0x64845042, 0x480000c8, 0x38c60001, 0x80bf0010, 0x7c062800,
    0x41800010, 0x38c00000, 0x38040001, 0x901f0004, 0x90df0000, 0x54852834, 0x7ca5fa14, 0x38a50164,
    0x80e50000, 0x70e00001, 0x41820044, 0x3d00803c, 0x6108639c, 0x80050004, 0x90080070, 0x80050008,
    0x90080074, 0x8005000c, 0x90080078, 0x80050010, 0x9008007c, 0x80050014, 0x90080080, 0x80050018,
    0x90080084, 0x8005001c, 0x900800a4, 0x70e00002, 0x3d204bfd, 0x6129dafd, 0x41820008, 0x3d206000,
    0x3d00800b, 0x610824bc, 0x80080000, 0x7c004800, 0x41820018, 0x91280000, 0x7c00406c, 0x7c0004ac,
    0x7c0047ac, 0x4c00012c, 0x801f000c, 0x7c060000, 0x40820010, 0x64845041, 0x3c60cc00, 0x90837abc,
    0x80010024, 0x7c0803a6, 0x83e1001c, 0x38210020, 0x9421ffd0, 0x48000004,
];
/// Word positions in `CODE` that the editor fills in.
const VIEWS: usize = 7;
const SETTLE: usize = 8;
const HOLD: usize = 9;

/// Frames before a view is announced, long enough for fades and one-frame effects to pass.
const SETTLE_FRAMES: u32 = 30;
/// Frames a view stays up.
const HOLD_FRAMES: u32 = 96;
/// Longest wait for the game to start and finish.
const LIMIT: Duration = Duration::from_secs(300);

/// A camera in the game's own terms: X right, Y **down**, Z outfield, home plate at the origin.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Camera {
    /// Where it stands.
    pub eye: [f32; 3],
    /// What it looks at.
    pub target: [f32; 3],
    /// 1 is the batting camera's normal lens. Smaller is wider.
    pub zoom: f32,
}

/// One picture to take.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Shot {
    /// File name without extension.
    pub id: String,
    /// Shown to people.
    pub name: String,
    /// `None` keeps the game's own camera and its score display.
    pub camera: Option<Camera>,
}

const fn at(eye: [f32; 3], target: [f32; 3], zoom: f32) -> Option<Camera> {
    Some(Camera { eye, target, zoom })
}

/// Where the game itself stands while a batter waits, measured in a running game.
pub const AT_BAT: Camera = Camera {
    eye: [0.0, -6.0, -10.6],
    target: [0.0, -0.1, 8.5],
    zoom: 0.63,
};

/// Set camera spots, the same for every park so pictures can be compared: ID, name, camera.
const SPOTS: [(&str, &str, Option<Camera>); 10] = [
    (
        "home",
        "From home plate",
        at([-9.0, -7.0, -20.0], [4.0, -6.0, 60.0], 0.6),
    ),
    ("bat", "At bat", None),
    (
        "outfield",
        "Outfield",
        at([0.0, -42.0, -5.0], [0.0, -2.0, 82.0], 0.6),
    ),
    (
        "homerun",
        "Home run",
        at([0.0, -10.0, 50.0], [0.0, -9.0, 100.0], 0.6),
    ),
    (
        "infield",
        "Back to home plate",
        at([6.0, -16.0, 96.0], [0.0, -3.0, 0.0], 0.6),
    ),
    (
        "left",
        "Left field",
        at([10.0, -10.0, 30.0], [-60.0, -6.0, 60.0], 0.6),
    ),
    (
        "right",
        "Right field",
        at([-10.0, -10.0, 30.0], [60.0, -6.0, 60.0], 0.6),
    ),
    (
        "backstop",
        "Behind home plate",
        at([0.0, -8.0, 28.0], [0.0, -10.0, -60.0], 0.7),
    ),
    (
        "sky",
        "Looking up",
        at([0.0, -5.0, -5.0], [0.0, -42.0, 85.0], 0.6),
    ),
    (
        "overhead",
        "Overhead",
        at([0.0, -165.0, 28.0], [0.0, 0.0, 66.0], 0.6),
    ),
];

/// The set camera spots of a park.
pub fn views(park: &crate::catalog::Park) -> Vec<Shot> {
    SPOTS
        .iter()
        .map(|&(id, name, mut camera)| {
            // Peach's castle stands where the others have open air.
            if let (4, "infield", Some(c)) = (park.stadium, id, &mut camera) {
                c.eye[2] = 82.0;
            }
            Shot {
                id: id.into(),
                name: name.into(),
                camera,
            }
        })
        .collect()
}

/// What to photograph.
#[derive(Clone, Debug)]
pub struct Job {
    /// The game's stadium ID.
    pub stadium: usize,
    /// 1 is the night version of Mario Stadium.
    pub variant: usize,
    /// Pictures to take, in order.
    pub shots: Vec<Shot>,
    /// Texture pack files, or none for the original park.
    pub pack: BTreeMap<String, Vec<u8>>,
}

fn code(address: u32, words: &[u32]) -> String {
    let mut words = words.to_vec();
    if words.len().is_multiple_of(2) {
        words.push(0x6000_0000);
    }
    words.push(0);
    let mut out = format!("C2{:06X} {:08X}\n", address & 0xff_ffff, words.len() / 2);
    for w in words.as_chunks::<2>().0 {
        let _ = writeln!(out, "{:08X} {:08X}", w[0], w[1]);
    }
    out
}

/// Rio's code file for one tour: skip the title, start the attract-mode demo in the chosen park, then
/// move the camera. The disc and every file on it stay untouched.
fn codes(job: &Job) -> String {
    let mut words = CODE.to_vec();
    words[VIEWS] = job.shots.len() as u32;
    words[SETTLE] = SETTLE_FRAMES;
    words[HOLD] = HOLD_FRAMES;
    let last = words.len() - 1;
    words[last] = 0x4800_0000 | (4 + 32 * job.shots.len() as u32);
    for s in &job.shots {
        let c = s.camera.unwrap_or(Camera {
            eye: [0.0; 3],
            target: [0.0; 3],
            zoom: 1.0,
        });
        words.push(if s.camera.is_some() { 3 } else { 0 });
        words.extend(
            [c.eye, c.target]
                .concat()
                .iter()
                .chain([&c.zoom])
                .map(|v| v.to_bits()),
        );
    }
    // selectRandomStadium in main.dol becomes "use this park".
    let pick = [
        0x3c60_800e,
        0x6063_86fc,
        0x3800_0000 | job.stadium as u32,
        0x9803_0009,
        0x3800_0000 | job.variant as u32,
        0x9803_000a,
        0x4e80_0020,
    ];
    let mut out = String::from("[Gecko]\n$Park demo [Park Editor]\n");
    for (i, w) in pick.iter().enumerate() {
        let _ = writeln!(out, "04{:06X} {w:08X}", 0x0671fc + 4 * i);
    }
    // Rio opens the main menu, so changeScreenVariables in menus.rel sends that request to the title instead.
    // Only while that module is loaded and unpatched.
    out.push_str(
        "20640238 38000000\nC2640238 00000003\n2C030005 40820008\n38600001 38000000\n60000000 00000000\nE2000001 00000000\n",
    );
    // The title, in main.dol: open without the logos, keep loading its sounds, do not wait for its music, and always pick the demo.
    out.push_str("00366181 00000002\n0406B68C 60000000\n0406B470 60000000\n0406B47C 60000000\n");
    out.push_str("$Park camera [Park Editor]\n");
    out.push_str(&code(0x8005_2968, &words));
    out.push_str("[Gecko_Enabled]\n$Park demo\n$Park camera\n");
    out
}

const PACK: &str = "Park Editor preview";

/// Fill the throwaway Rio folder. No account, no players, no update track, no sound.
fn user_folder(user: &Path, job: &Job) -> Result<()> {
    let file = |name: &str, text: &str| -> Result<()> {
        let path = user.join(name);
        fs::create_dir_all(path.parent().unwrap_or(user))?;
        Ok(fs::write(path, text)?)
    };
    file(
        "Config/Dolphin.ini",
        "[General]\nUseDiscordPresence = False\nHotkeysRequireFocus = True\n[Core]\nCPUThread = False\nFastDiscSpeed = True\nEmulationSpeed = 1.0\nEnableCheats = True\nSIDevice0 = 0\nSIDevice1 = 0\nSIDevice2 = 0\nSIDevice3 = 0\nSlotA = 255\nSlotB = 255\n[Movie]\nDumpFrames = True\nDumpFramesSilent = True\n[Display]\nRenderToMain = False\nFullscreen = False\nRenderWindowWidth = 960\nRenderWindowHeight = 720\n[Interface]\nConfirmStop = False\nUsePanicHandlers = False\nOnScreenDisplayMessages = False\n[DSP]\nBackend = No Audio Output\n[Analytics]\nPermissionAsked = True\nEnabled = False\n[AutoUpdate]\nUpdateTrack =\n",
    )?;
    file(
        "Config/GFX.ini",
        &format!(
            "[Settings]\nInternalResolution = 2\nMSAA = 0x00000004\nHiresTextures = True\nDumpFramesAsImages = True\nInternalResolutionFrameDumps = True\nPNGCompressionLevel = 0\nTexturePacksActiveBaseball = {PACK}\n"
        ),
    )?;
    file(
        "Config/Logger.ini",
        "[Logs]\nMI = True\nVideo = True\n[Options]\nVerbosity = 3\nWriteToFile = True\nWriteToConsole = False\nWriteToWindow = False\n",
    )?;
    file("GameSettings/GYQE01.ini", &codes(job))?;
    let pack = user.join("TexturePacks").join(PACK);
    fs::create_dir_all(&pack)?;
    for (name, bytes) in &job.pack {
        fs::write(pack.join(name), bytes)?;
    }
    Ok(())
}

/// The program inside a Mac application folder, or the path itself.
fn program(path: &Path) -> Result<PathBuf> {
    let inner = path.join("Contents/MacOS");
    if inner.is_dir()
        && let Some(file) = fs::read_dir(&inner)?
            .flatten()
            .map(|e| e.path())
            .find(|p| p.is_file())
    {
        return Ok(file);
    }
    if !path.is_file() {
        return err("Choose the Project Rio program itself.");
    }
    Ok(crate::paths::real(path)?)
}

/// Stops Rio and removes the folder however the run ends.
struct Run {
    child: Child,
    user: tempfile::TempDir,
}

impl Drop for Run {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        // A process that Rio started may still be writing for a moment.
        for _ in 0..30 {
            if fs::remove_dir_all(self.user.path()).is_ok() || !self.user.path().exists() {
                break;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    }
}

/// Frame pictures on disk, oldest first, by Rio's own numbering.
fn frames(dir: &Path) -> Vec<(u64, PathBuf)> {
    let mut out: Vec<_> = fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().into_string().ok()?;
            let n = name
                .strip_prefix("framedump_")?
                .strip_suffix(".png")?
                .parse()
                .ok()?;
            Some((n, e.path()))
        })
        .collect();
    out.sort();
    out
}

/// The latest message from the tour in Rio's log: how many there were, and the view that is ready.
fn latest(log: &Path) -> (usize, Option<usize>) {
    let bytes = fs::read(log).unwrap_or_default();
    let text = String::from_utf8_lossy(&bytes);
    let mut calls = text.lines().filter_map(|l| {
        l.split_once("(addr=0c007abc, val=")
            .and_then(|(_, v)| v.get(..8))
    });
    let count = calls.clone().count();
    let ready = calls
        .next_back()
        .and_then(|v| usize::from_str_radix(v.strip_prefix("5041")?, 16).ok());
    (count, ready)
}

/// Rio's frame in the shape a television shows it, 4 by 3, without its leftover transparency.
fn picture(png: &[u8]) -> Result<Vec<u8>> {
    let (w, h, px) = decode_png(png, "The game picture")?;
    let nw = h * 4 / 3;
    let mut out = Vec::with_capacity(nw * h * 4);
    for y in 0..h {
        for x in 0..nw {
            let at = ((x as f32 + 0.5) * w as f32 / nw as f32 - 0.5).clamp(0.0, (w - 1) as f32);
            let (left, part) = (at as usize, at.fract());
            let (a, b) = (4 * (y * w + left), 4 * (y * w + (left + 1).min(w - 1)));
            out.extend(
                [0, 1, 2].map(|k| {
                    (px[a + k] as f32 * (1.0 - part) + px[b + k] as f32 * part + 0.5) as u8
                }),
            );
            out.push(255);
        }
    }
    rgba_png(nw, h, &out)
}

/// Play the demo and return one PNG per shot. `say` hears short progress notes and may stop the run.
pub fn photograph(
    rio: &Path,
    disc: &Path,
    job: &Job,
    scratch: &Path,
    say: &mut dyn FnMut(&str) -> bool,
) -> Result<Vec<Vec<u8>>> {
    if job.shots.is_empty() || job.shots.len() > 24 {
        return err("Choose between 1 and 24 camera spots.");
    }
    let rio = program(rio)?;
    let disc = crate::paths::real(&if disc.is_dir() {
        disc.join("sys/main.dol")
    } else {
        disc.to_path_buf()
    })?;
    let user = tempfile::Builder::new()
        .prefix("park-rio-")
        .tempdir_in(scratch)?;
    let user_path = crate::paths::real(user.path())?;
    user_folder(&user_path, job)?;
    let (log, dump) = (
        user_path.join("Logs/dolphin.log"),
        user_path.join("Dump/Frames"),
    );
    let mut command = Command::new(&rio);
    command
        .arg("-u")
        .arg(&user_path)
        .args(["-b", "-e"])
        .arg(&disc)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    // Rio asks for the NetPlay lobby list when it starts. A closed local port keeps this run offline.
    for name in [
        "http_proxy",
        "https_proxy",
        "HTTPS_PROXY",
        "ALL_PROXY",
        "all_proxy",
    ] {
        command.env(name, "http://127.0.0.1:9");
    }
    command.env_remove("no_proxy").env_remove("NO_PROXY");
    let Ok(child) = command.spawn() else {
        return err("Project Rio could not be started. Choose the program you normally open.");
    };
    let mut run = Run { child, user };
    let started = Instant::now();
    let mut found: Vec<Vec<u8>> = Vec::new();
    let mut heard = SystemTime::now();
    let mut count = 0;
    if !say("Starting Project Rio…") {
        return err("Stopped.");
    }
    while found.len() < job.shots.len() {
        std::thread::sleep(Duration::from_millis(40));
        if started.elapsed() > LIMIT {
            return err("The game did not reach the park in time. Nothing was changed.");
        }
        if let Some(status) = run.child.try_wait()? {
            return err(format!("Project Rio closed early ({status})."));
        }
        let (now, ready) = latest(&log);
        if now != count {
            count = now;
            heard = SystemTime::now();
        }
        let files = frames(&dump);
        if ready.is_some_and(|view| view > found.len()) {
            return err(
                "This computer was too slow to keep up with the camera. Close other programs and try again.",
            );
        }
        if ready == Some(found.len()) {
            // The newest file may still be growing, so take the one before it, drawn after the announcement.
            if let [.., (_, file), _] = &files[..]
                && fs::metadata(file)?.modified()? > heard + Duration::from_millis(150)
            {
                let png = fs::read(file)?;
                // The game may have split the screen meanwhile. Then the view comes again.
                if latest(&log).0 != count {
                    continue;
                }
                found.push(picture(&png)?);
                let next = job.shots.get(found.len());
                if !say(&next.map_or("Finishing…".into(), |s| {
                    format!("Taking pictures: {}…", s.name)
                })) {
                    return err("Stopped.");
                }
            }
        }
        // Each frame is about a megabyte, so keep only the last few.
        for (_, old) in files.iter().rev().skip(6) {
            let _ = fs::remove_file(old);
        }
    }
    let warnings = fs::read(&log).unwrap_or_default();
    drop(run);
    let text = String::from_utf8_lossy(&warnings);
    if let Some(line) = text
        .lines()
        .find(|l| l.contains("Custom texture") || l.contains("Invalid custom"))
    {
        say(line);
    }
    Ok(found)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn job(shots: Vec<Shot>) -> Job {
        Job {
            stadium: 3,
            variant: 1,
            shots,
            pack: BTreeMap::new(),
        }
    }

    #[test]
    fn the_tour_code_names_the_park_and_every_camera() {
        let shots = views(&crate::catalog::PARKS[0]);
        let text = codes(&job(shots.clone()));
        assert!(text.contains("04067204 38000003") && text.contains("0406720C 38000001"));
        let words: Vec<u32> = text
            .split("$Park camera [Park Editor]\n")
            .nth(1)
            .unwrap()
            .split("[Gecko_Enabled]")
            .next()
            .unwrap()
            .split_whitespace()
            .map(|w| u32::from_str_radix(w, 16).unwrap())
            .collect();
        assert_eq!(words[0], 0xc205_2968);
        assert_eq!(words[1] as usize * 2, words.len() - 2, "the length matches");
        let body = &words[2..];
        assert_eq!(body[VIEWS] as usize, shots.len());
        assert_eq!(body.last(), Some(&0));
        // The last instruction jumps over the camera list, to the very end.
        let jump = (body[CODE.len() - 1] & 0x03ff_fffc) as usize / 4;
        assert_eq!(jump, 1 + 8 * shots.len());
        let first = shots[0].camera.unwrap();
        assert_eq!(body[CODE.len()], 3);
        assert_eq!(f32::from_bits(body[CODE.len() + 1]), first.eye[0]);
        let own = shots.iter().position(|s| s.camera.is_none()).unwrap();
        assert_eq!(
            body[CODE.len() + 8 * own],
            0,
            "the game keeps its own camera"
        );
    }

    #[test]
    fn the_throwaway_folder_has_no_account_and_only_the_users_pictures() {
        let dir = tempfile::tempdir().unwrap();
        let mut j = job(views(&crate::catalog::PARKS[0]));
        j.pack.insert("tex1_8x8_0_14.png".into(), vec![1, 2, 3]);
        user_folder(dir.path(), &j).unwrap();
        let read = |f: &str| fs::read_to_string(dir.path().join(f)).unwrap();
        assert!(!dir.path().join("Config/LocalPlayers.ini").exists());
        assert!(
            read("Config/Dolphin.ini")
                .contains("[Analytics]\nPermissionAsked = True\nEnabled = False")
        );
        assert!(read("Config/GFX.ini").contains(PACK));
        let pack: Vec<_> = fs::read_dir(dir.path().join("TexturePacks").join(PACK))
            .unwrap()
            .flatten()
            .map(|e| e.file_name())
            .collect();
        assert_eq!(pack, ["tex1_8x8_0_14.png"]);
    }

    #[test]
    fn progress_is_read_from_the_log() {
        let dir = tempfile::tempdir().unwrap();
        let log = dir.path().join("log");
        assert_eq!(latest(&log), (0, None));
        let line = |v: &str| {
            format!(
                "x E[MI]: Trying to write 32 bits to an invalid MMIO (addr=0c007abc, val={v})\n"
            )
        };
        fs::write(&log, line("50410000") + "noise\n" + &line("50410001")).unwrap();
        assert_eq!(latest(&log), (2, Some(1)));
        fs::write(&log, line("50410001") + &line("50420001")).unwrap();
        assert_eq!(latest(&log), (2, None), "taken back when the screen splits");
    }
}
