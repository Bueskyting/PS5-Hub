//! PS1, PS2 and PS3 games from this PC to the folders of PSXS5, PS5SX2 and PS5SX3, and a BIOS for PS5SX2.
//! A game is copied to a folder of its own first, read back and compared, and only then moved to the others, so an
//! emulator never sees half a game.
use crate::ftp::Ftp;
use crate::jobs::{Compare, Progress, STOPPED};
use serde::Serialize;
use std::collections::HashMap;
use std::fs;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

const STAGE: &str = "/data/ps5-hub-upload";
/// Space to leave free on the PS5.
const SPARE: u64 = 3_000_000_000;
const DISCS: [&str; 8] = ["cue", "chd", "pbp", "iso", "img", "mdf", "ccd", "m3u"];
/// PS5SX2's folder, which comes with it.
const PS2: &str = "/data/PCSX2";
/// A CD holds less, so a bigger image isn't a PS1 game.
const CD: u64 = 1_000_000_000;
const JUNK: [&str; 3] = ["thumbs.db", "desktop.ini", ".ds_store"];

#[derive(Serialize, Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    #[serde(rename = "PS1")]
    Ps1,
    #[serde(rename = "PS2")]
    Ps2,
    #[serde(rename = "PS3")]
    Ps3,
}

impl Kind {
    fn folder(self) -> &'static str {
        match self {
            Kind::Ps1 => "/data/PSXS5/games",
            Kind::Ps2 => "/data/PCSX2/games",
            Kind::Ps3 => "/data/homebrew/PPSA99303/rpcs3/games",
        }
    }

    fn emulator(self) -> &'static str {
        match self {
            Kind::Ps1 => "PSXS5",
            Kind::Ps2 => "PS5SX2",
            Kind::Ps3 => "PS5SX3",
        }
    }
}

struct File {
    from: PathBuf,
    /// Path inside the game's folder, with /.
    to: String,
    size: u64,
}

#[derive(Serialize)]
pub struct Game {
    pub kind: Kind,
    pub title: String,
    pub size: u64,
    pub note: String,
    /// The game's own folder or disc image, to find it again.
    pub path: PathBuf,
    /// A PS2 BIOS, not a game.
    pub bios: bool,
    /// A CD in a .chd doesn't show whether it's for PS1 or PS2, so the player can say.
    pub either: bool,
    #[serde(skip)]
    files: Vec<File>,
    /// A PS2 or PS3 disc image goes straight into the games folder, without one of its own.
    #[serde(skip)]
    bare: bool,
}

impl Game {
    fn new(kind: Kind, path: &Path, title: String, files: Vec<File>, bare: bool, note: String) -> Result<Game, String> {
        if title.trim().is_empty() || title.contains(['/', '\\']) || title.starts_with('.') {
            return Err("This folder's name can't be used for a game. Rename it first.".into());
        }
        Ok(Game { kind, title, size: files.iter().map(|f| f.size).sum(), note, path: path.into(), bios: false, either: false, files, bare })
    }

    /// The player says it's a PS2 game.
    pub fn for_ps2(self) -> Game {
        Game { kind: Kind::Ps2, bare: self.files.len() == 1, ..self }
    }

    /// Where it goes on the PS5.
    fn home(&self) -> &'static str {
        if self.bios { "/data/PCSX2/bios" } else { self.kind.folder() }
    }

    /// What the game is called in the emulator's folder.
    fn place(&self) -> &str {
        if self.bare { &self.files[0].to } else { &self.title }
    }

    fn stage(&self) -> String {
        format!("{STAGE}/{:?} {}", self.kind, self.title)
    }
}

/// The games in what was dropped (a game's folder, a folder of games, or a disc image), and what is wrong with others.
pub fn find(path: &Path) -> (Vec<Game>, Vec<String>) {
    let mut found = (vec![], vec![]);
    if path.is_file() {
        keep(&mut found, one_file(path));
    } else {
        search(path, true, &mut found);
        if found.0.is_empty() && found.1.is_empty() {
            let shown = path.file_name().unwrap_or(path.as_os_str()).to_string_lossy();
            found.1.push(format!("“{shown}” doesn’t look like a PS1, PS2 or PS3 game. A PS1 game is a folder with a .cue and .bin (or .chd, .pbp, .iso), a PS2 game an .iso, .chd, .cso or .zso, a PS3 game a folder with PS3_GAME in it, or an .iso."));
        }
    }
    found
}

type Found = (Vec<Game>, Vec<String>);

fn keep(found: &mut Found, game: Result<Game, String>) {
    match game {
        Ok(g) => found.0.push(g),
        Err(e) => found.1.push(e),
    }
}

/// One game, or several with loose disc images and, if `deep`, folders of their own.
fn search(path: &Path, deep: bool, found: &mut Found) {
    let shown = path.file_name().unwrap_or(path.as_os_str()).to_string_lossy().into_owned();
    if path.join("PS3_GAME").is_dir() {
        return keep(found, ps3_folder(path).map_err(|e| format!("{shown}: {e}")));
    }
    let list = match entries(path) {
        Ok(l) => l,
        Err(e) => return found.1.push(e),
    };
    let mut inside = (vec![], vec![]);
    if deep {
        list.iter().filter(|(_, _, dir)| *dir).for_each(|(_, folder, _)| search(folder, false, &mut inside));
    }
    // What a .cue names belongs to it, and isn't a game of its own.
    let cues = list.iter().filter(|(n, _, dir)| !dir && ending(n) == "cue");
    let parts: Vec<String> = cues.filter_map(|(_, p, _)| parts(p).ok()).flat_map(|(names, _)| names).collect();
    let loose = list.iter().filter(|(n, _, dir)| !dir && !parts.contains(n));
    let (ps2, other): (Vec<_>, Vec<_>) = loose.map(|f| (f, ps2_file(&f.1))).partition(|(_, game)| game.is_some());
    let lone_bin = other.iter().any(|((n, ..), _)| ending(n) == "bin");
    // A list of PS2 discs isn't for PS5SX2, which finds them by itself.
    let discs = other.into_iter().map(|(f, _)| f).filter(|(n, ..)| DISCS.contains(&ending(n).as_str()) && (ps2.is_empty() || ending(n) != "m3u"));
    let (ps3, ps1): (Vec<_>, Vec<_>) = discs.partition(|(n, p, _)| ending(n) == "iso" && is_ps3(p));
    let alike = ps1.iter().all(|(n, ..)| without_disc(n) == without_disc(&ps1[0].0));
    if !ps1.is_empty() && (ps1.iter().any(|(n, ..)| ending(n) == "m3u") || alike && ps2.is_empty() && ps3.is_empty() && inside.0.is_empty()) {
        return keep(found, ps1_folder(path).map_err(|e| format!("{shown}: {e}")));
    }
    if ps1.is_empty() && ps2.is_empty() && ps3.is_empty() && inside.0.is_empty() && lone_bin {
        found.1.push(format!("{shown}: this PS1 game has a .bin but no .cue file, which the emulator needs."));
    }
    ps1.into_iter().chain(ps3).for_each(|(_, disc, _)| keep(found, one_file(disc)));
    ps2.into_iter().filter_map(|(_, game)| game).for_each(|game| keep(found, game));
    found.0.append(&mut inside.0);
    found.1.append(&mut inside.1);
}

/// "Riven (Disc 2).cue" and "Riven (Disc 1).chd" are both "riven".
fn without_disc(name: &str) -> String {
    let name = name.rsplit_once('.').map_or(name, |(n, _)| n).to_lowercase();
    let mut end = name.len();
    for word in ["disc", "disk", "cd"] {
        for (at, _) in name.match_indices(word) {
            let own = !name[..at].ends_with(char::is_alphanumeric);
            if own && name[at + word.len()..].trim_start_matches([' ', '-', '_']).starts_with(|c: char| c.is_ascii_digit()) {
                end = end.min(at);
            }
        }
    }
    name[..end].trim_end_matches(|c: char| !c.is_alphanumeric() && c != ')').to_string()
}

/// Name, path and whether it's a folder. Links are left out.
fn entries(folder: &Path) -> Result<Vec<(String, PathBuf, bool)>, String> {
    let fail = |e: std::io::Error| format!("{} can’t be read: {e}", folder.display());
    let mut list = vec![];
    for e in fs::read_dir(folder).map_err(fail)? {
        let e = e.map_err(fail)?;
        let kind = e.file_type().map_err(fail)?;
        let name = e.file_name().into_string().map_err(|n| format!("The name {n:?} can’t be used on the PS5."))?;
        if (kind.is_dir() || kind.is_file()) && !JUNK.contains(&name.to_lowercase().as_str()) {
            list.push((name, e.path(), kind.is_dir()));
        }
    }
    list.sort();
    Ok(list)
}

fn collect(folder: &Path, below: &str, files: &mut Vec<File>) -> Result<(), String> {
    for (name, path, dir) in entries(folder)? {
        let to = format!("{below}{name}");
        if dir {
            collect(&path, &format!("{to}/"), files)?;
        } else {
            files.push(file(&path, to)?);
        }
    }
    Ok(())
}

fn file(path: &Path, to: String) -> Result<File, String> {
    let size = fs::metadata(path).map_err(|e| format!("{} can’t be read: {e}", path.display()))?.len();
    Ok(File { from: path.into(), to, size })
}

fn ending(name: &str) -> String {
    name.rsplit_once('.').map(|(_, e)| e.to_lowercase()).unwrap_or_default()
}

fn title(path: &Path) -> Result<String, String> {
    path.file_name().and_then(|n| n.to_str()).map(str::to_string).ok_or("this name can’t be used on the PS5.".into())
}

fn ps3_folder(path: &Path) -> Result<Game, String> {
    let mut start = [0; 4];
    let known = fs::File::open(path.join("PS3_GAME/PARAM.SFO")).and_then(|mut f| f.read_exact(&mut start)).is_ok();
    if !known || !path.join("PS3_GAME/USRDIR/EBOOT.BIN").is_file() {
        return Err("this PS3 game is incomplete: PARAM.SFO or EBOOT.BIN is missing.".into());
    }
    if &start != b"\0PSF" {
        return Err("this PS3 game is still encrypted, so PS5SX3 can’t play it.".into());
    }
    let mut files = vec![];
    collect(path, "", &mut files)?;
    Game::new(Kind::Ps3, path, title(path)?, files, false, String::new())
}

fn ps1_folder(path: &Path) -> Result<Game, String> {
    let mut note = String::new();
    for (_, cue, _) in entries(path)?.iter().filter(|(n, _, dir)| !dir && ending(n) == "cue") {
        let (_, warning) = parts(cue)?;
        if !warning.is_empty() {
            note = warning;
        }
    }
    let mut files = vec![];
    collect(path, "", &mut files)?;
    let mut discs = files.iter().filter(|f| DISCS.contains(&ending(&f.to).as_str()));
    let either = discs.all(|f| ending(&f.to) == "chd");
    Ok(Game { either, ..Game::new(Kind::Ps1, path, title(path)?, files, false, note)? })
}

/// A PS2 game or BIOS. Only a look inside tells its files from others.
fn ps2_file(path: &Path) -> Option<Result<Game, String>> {
    let name = path.file_name()?.to_str()?;
    let stem = |name: &str| name.rsplit_once('.').map_or(name, |(t, _)| t).to_string();
    let game = |title, image: &Path, to: &str, note: &str| Game::new(Kind::Ps2, path, title, vec![file(image, to.into())?], true, note.into());
    let image = |title, image: &Path, to: &str, note: &str| match boot(image)? {
        text if text.is_empty() => Some(Err(format!("“{to}” is incomplete: the file ends before the disc does. Make or copy it again."))),
        text => text.windows(5).any(|w| w.eq_ignore_ascii_case(b"BOOT2")).then(|| game(title, image, to, note)),
    };
    match ending(name).as_str() {
        // PS5SX2 reads the image itself, and no .cue.
        "cue" => {
            let (images, _) = parts(path).ok()?;
            let first = images.first()?;
            let note = if images.len() > 1 { "Only the first track is copied, because PS5SX2 reads one file per game. Music from the disc may be missing." } else { "" };
            image(stem(first), &path.with_file_name(first), first, note)
        }
        "iso" | "img" => image(stem(name), path, name, ""),
        "bin" => match bios(path) {
            Some(title) => Some(game(title, path, name, "").map(|g| Game { bios: true, ..g })),
            None => image(stem(name), path, name, ""),
        },
        "chd" => is_dvd(path).then(|| game(stem(name), path, name, "")),
        "cso" | "zso" => {
            let mut mark = [0; 4];
            let known = fs::File::open(path).and_then(|mut f| f.read_exact(&mut mark)).is_ok() && [b"CISO", b"ZISO"].contains(&&mark);
            known.then(|| game(stem(name), path, name, ""))
        }
        _ => None,
    }
}

/// SYSTEM.CNF from a disc image; empty if the disc lists it and the file ends before it.
/// On a PS2 disc it names the program to start as BOOT2, on a PS1 disc as BOOT.
fn boot(path: &Path) -> Option<Vec<u8>> {
    let mut image = fs::File::open(path).ok()?;
    let number = |b: &[u8], at: usize| u32::from_le_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]]);
    // Bytes per sector, and where the data starts in it: a plain image, then the two kinds of raw ones.
    [(2048, 0), (2352, 24), (2352, 16)].into_iter().find_map(|(sector, skip)| {
        let mut read = |first: u32, size: u32| {
            let mut data = vec![];
            for n in 0..size.div_ceil(2048) as u64 {
                let mut part = [0; 2048];
                image.seek(SeekFrom::Start((first as u64 + n) * sector + skip)).ok()?;
                image.read_exact(&mut part).ok()?;
                data.extend(part);
            }
            Some(data)
        };
        let volume = read(16, 2048).filter(|v| &v[1..6] == b"CD001")?;
        let folder = read(number(&volume, 158), number(&volume, 166).min(1 << 18))?;
        // The name is 33 bytes into its entry.
        let entry = folder.windows(10).position(|w| w.eq_ignore_ascii_case(b"SYSTEM.CNF"))?.checked_sub(33)?;
        Some(read(number(&folder, entry + 2), number(&folder, entry + 10).clamp(1, 2048)).unwrap_or_default())
    })
}

/// A .chd says how big its disc is, and how big a sector: 2048 bytes on a DVD, 2448 on a CD.
fn is_dvd(path: &Path) -> bool {
    let mut head = [0; 64];
    let read = fs::File::open(path).and_then(|mut f| f.read_exact(&mut head)).is_ok();
    let number = |at: usize, size: usize| head[at..at + size].iter().fold(0u64, |n, b| n << 8 | *b as u64);
    read && &head[..8] == b"MComprHD" && number(12, 4) == 5 && (number(60, 4) == 2048 || number(32, 8) > CD)
}

/// What a PS2 BIOS is called here. It has its version, region and date as text, such as 0200EC20040614.
fn bios(path: &Path) -> Option<String> {
    if fs::metadata(path).ok()?.len() != 4 << 20 {
        return None;
    }
    let bytes = fs::read(path).ok()?;
    bytes.windows(6).position(|w| w == b"ROMDIR")?;
    let digits = |b: &[u8]| b.iter().all(u8::is_ascii_digit);
    let text = bytes.windows(14).find(|w| digits(&w[..4]) && w[4..6].iter().all(u8::is_ascii_uppercase) && digits(&w[6..]))?;
    let region = match text[4] {
        b'A' => "USA",
        b'E' => "Europe",
        b'J' => "Japan",
        b'H' => "Asia",
        b'C' => "China",
        _ => "other region",
    };
    let version = std::str::from_utf8(&text[..4]).ok()?;
    Some(format!("PS2 BIOS ({region}, v{}.{})", version[..2].trim_start_matches('0'), &version[2..]))
}

fn one_file(path: &Path) -> Result<Game, String> {
    if let Some(game) = ps2_file(path) {
        return game;
    }
    let name = path.file_name().and_then(|n| n.to_str()).ok_or("This file’s name can’t be used on the PS5.")?;
    let title = name.rsplit_once('.').map(|(t, _)| t).unwrap_or(name).to_string();
    let mut files = vec![file(path, name.into())?];
    match ending(name).as_str() {
        "iso" if is_ps3(path) => {
            let key = format!("{title}.dkey");
            let there = path.with_file_name(&key).is_file();
            if there {
                files.push(file(&path.with_file_name(&key), key)?);
            }
            let note = if there { "" } else { "If this image is encrypted, it also needs its .dkey file next to it." };
            Game::new(Kind::Ps3, path, title, files, true, note.into())
        }
        "cue" => {
            let (more, note) = parts(path)?;
            for part in more.into_iter().chain(["sbi", "sub"].map(|e| format!("{title}.{e}"))) {
                let from = path.with_file_name(&part);
                if from.is_file() && !files.iter().any(|f| f.to == part) {
                    files.push(file(&from, part)?);
                }
            }
            Game::new(Kind::Ps1, path, title, files, false, note)
        }
        "iso" if files[0].size > CD => Err(format!("“{name}” is too big for a PS1 game, and isn’t a PS2 or PS3 disc.")),
        end @ ("chd" | "pbp" | "iso") => Ok(Game { either: end == "chd", ..Game::new(Kind::Ps1, path, title, files, false, String::new())? }),
        "bin" | "img" | "mdf" | "ccd" | "m3u" => Err(format!("“{name}” is one part of a game. Give the game its own folder and drop that.")),
        _ => Err(format!("“{name}” isn’t a PS1, PS2 or PS3 game.")),
    }
}

/// A PS3 disc says so in its second sector.
fn is_ps3(path: &Path) -> bool {
    let mut mark = [0; 12];
    fs::File::open(path).and_then(|mut f| f.seek(SeekFrom::Start(0x800)).and_then(|_| f.read_exact(&mut mark))).is_ok() && &mark == b"PlayStation3"
}

/// The files a .cue names, and a warning if the PS5 might not find one: there, big and small letters differ.
fn parts(cue: &Path) -> Result<(Vec<String>, String), String> {
    let bytes = fs::read(cue).map_err(|e| e.to_string())?;
    let list = entries(cue.parent().unwrap_or(cue))?;
    let (mut names, mut note) = (vec![], String::new());
    for line in String::from_utf8_lossy(&bytes).trim_start_matches('\u{feff}').lines() {
        let line = line.trim();
        if !line.get(..5).is_some_and(|w| w.eq_ignore_ascii_case("FILE ")) {
            continue;
        }
        let rest = line[5..].trim();
        let name = match rest.strip_prefix('"') {
            Some(quoted) => quoted.split('"').next().unwrap_or_default(),
            None => rest.rsplit_once(' ').map_or(rest, |(n, _)| n),
        };
        let shown = cue.file_name().unwrap_or_default().to_string_lossy();
        match list.iter().find(|(n, _, dir)| !dir && n.to_lowercase() == name.to_lowercase()) {
            None => return Err(format!("{shown} needs “{name}”, which isn’t in the folder.")),
            Some((real, ..)) => {
                if real != name {
                    note = format!("{shown} says “{name}”, but the file is called “{real}”. Give them the same capital letters if the game doesn’t start.");
                }
                names.push(real.clone());
            }
        }
    }
    Ok((names, note))
}

fn gb(bytes: u64) -> String {
    format!("{:.1} GB", bytes as f64 / 1e9)
}

/// Copies one game. `free` is the PS5's free space.
pub fn send(open: &dyn Fn() -> Result<Ftp, String>, free: u64, game: &Game, p: &mut Progress) -> Result<(), String> {
    let mut ftp = open()?;
    let (home, stage) = (game.home(), game.stage());
    if game.kind == Kind::Ps2 {
        ftp.list(PS2)?.ok_or(format!("PS5SX2 isn’t set up on the PS5 yet: the folder {PS2} is missing."))?;
        ftp.make_folder(home)?;
    }
    vacant(&mut ftp, game, home)?;
    // What an earlier try left behind doesn't need to go again; the check below reads it like the rest.
    let staged: HashMap<String, u64> = ftp.tree(&stage)?.into_iter().map(|i| (i.name, i.size)).collect();
    let (have, missing): (Vec<&File>, Vec<&File>) = game.files.iter().partition(|f| staged.get(&f.to) == Some(&f.size));
    let need: u64 = missing.iter().map(|f| f.size).sum();
    if need + SPARE > free {
        return Err(format!("{} needs {}, and the PS5 has {} free. The hub leaves {} free for the PS5 itself.", game.title, gb(need), gb(free), gb(SPARE)));
    }
    ftp.make_folder(&stage)?;
    for old in staged.keys().filter(|s| !game.files.iter().any(|f| &f.to == *s)) {
        ftp.delete_file(&format!("{stage}/{old}"))?;
    }
    let mut folders: Vec<&str> = game.files.iter().filter_map(|f| f.to.rsplit_once('/')).map(|(folder, _)| folder).collect();
    folders.sort();
    folders.dedup();
    for folder in folders {
        ftp.make_folder(&format!("{stage}/{folder}"))?;
    }
    p.stage("Copying", game.size);
    p.add(have.iter().map(|f| f.size).sum())?;
    for f in missing {
        put(&mut ftp, &stage, f, p)?;
    }
    p.stage("Checking", game.size);
    for f in &game.files {
        if !same(&mut ftp, &stage, f, &mut |n| p.add(n))? {
            put(&mut ftp, &stage, f, &mut *p)?;
            if !same(&mut ftp, &stage, f, &mut |_| p.add(0))? {
                return Err(format!("{} arrived damaged twice.", f.to));
            }
        }
    }
    vacant(&mut ftp, game, home)?; // the check may be hours old by now
    if game.bare {
        // The key goes first: an image without it wouldn't start, and looks complete.
        for f in game.files.iter().rev() {
            ftp.rename(&format!("{stage}/{}", f.to), &format!("{home}/{}", f.to))?;
        }
        ftp.delete_folder(&stage)?;
    } else {
        ftp.rename(&stage, &format!("{home}/{}", game.title))?;
    }
    let now = ftp.list(home)?.unwrap_or_default();
    if !now.iter().any(|i| i.name == game.place()) {
        return Err(format!("{} was copied, but the PS5 doesn’t show it in {home}.", game.title));
    }
    tidy(&mut ftp);
    Ok(())
}

/// Refuses to replace anything in the emulator's folder.
fn vacant(ftp: &mut Ftp, game: &Game, home: &str) -> Result<(), String> {
    let there = ftp.list(home)?.ok_or(format!("{} has no games folder on the PS5 yet. Open {0} there once first.", game.kind.emulator()))?;
    let taken = |name: &str| there.iter().any(|i| i.name.eq_ignore_ascii_case(name));
    if taken(game.place()) {
        return Err(format!("{} is already on the PS5. To replace it, delete it there first.", game.title));
    }
    // A key may be left from a try that broke off between the two files.
    for key in game.files.iter().skip(1).filter(|f| game.bare && taken(&f.to)) {
        if !same(ftp, home, key, &mut |_| Ok(()))? {
            return Err(format!("There is another {} on the PS5. Delete it there first.", key.to));
        }
    }
    Ok(())
}

fn put(ftp: &mut Ftp, stage: &str, f: &File, p: &mut Progress) -> Result<(), String> {
    let mut from = fs::File::open(&f.from).map_err(|e| format!("{} can’t be read: {e}", f.from.display()))?;
    let sent = ftp.put(&format!("{stage}/{}", f.to), &mut from, &mut |n| p.add(n))?;
    if sent == f.size { Ok(()) } else { Err(format!("{} changed on this PC during the copy.", f.to)) }
}

/// Reads a file back from the PS5 and compares it with the one on this PC.
fn same(ftp: &mut Ftp, stage: &str, f: &File, tick: crate::ftp::Tick) -> Result<bool, String> {
    let from = fs::File::open(&f.from).map_err(|e| format!("{} can’t be read: {e}", f.from.display()))?;
    let mut compare = Compare::with(std::io::BufReader::with_capacity(1 << 20, from));
    ftp.get(&format!("{stage}/{}", f.to), 0, &mut compare, tick)?;
    Ok(compare.same())
}

/// What to say, and what to clean up, when a copy didn't end well.
pub fn after(open: &dyn Fn() -> Result<Ftp, String>, game: &Game, error: String) -> String {
    let left = |ftp: &mut Ftp| ftp.list(&game.stage()).is_ok_and(|l| l.is_some());
    if error != STOPPED {
        let kept = open().is_ok_and(|mut ftp| left(&mut ftp));
        return if kept { format!("{error} What was copied so far is kept: upload the game again to go on.") } else { error };
    }
    let gone = open().and_then(|mut ftp| {
        if left(&mut ftp) {
            ftp.delete_folder(&game.stage())?;
        }
        tidy(&mut ftp);
        Ok(())
    });
    match gone {
        Ok(()) => "Stopped. Nothing of this game is left on the PS5.".into(),
        Err(_) => "Stopped. Part of the game is still on the PS5; the hub offers to delete it next time.".into(),
    }
}

/// Removes the hub's own folder once nothing is in it.
fn tidy(ftp: &mut Ftp) {
    if ftp.list(STAGE).is_ok_and(|l| l.is_some_and(|l| l.is_empty())) {
        let _ = ftp.delete_folder(STAGE);
    }
}

#[derive(Serialize)]
pub struct Left {
    name: String,
    size: u64,
}

/// Uploads that never finished.
pub fn leftovers(ftp: &mut Ftp) -> Result<Vec<Left>, String> {
    let mut list = vec![];
    for i in ftp.list(STAGE)?.unwrap_or_default() {
        let size = if i.dir { ftp.tree(&format!("{STAGE}/{}", i.name))?.iter().map(|f| f.size).sum() } else { i.size };
        list.push(Left { name: i.name, size });
    }
    Ok(list)
}

pub fn delete_leftover(ftp: &mut Ftp, name: &str) -> Result<(), String> {
    let list = ftp.list(STAGE)?.unwrap_or_default();
    let i = list.iter().find(|i| i.name == name).ok_or("It isn’t on the PS5 any more.")?;
    let path = format!("{STAGE}/{}", i.name);
    if i.dir { ftp.delete_folder(&path)? } else { ftp.delete_file(&path)? }
    tidy(ftp);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ftp::tests::{folder, open_test, server};
    use crate::jobs::tests::quiet;

    fn write(root: &Path, files: &[(&str, &[u8])]) {
        for (name, bytes) in files {
            let path = root.join(name);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, bytes).unwrap();
        }
    }

    fn names(g: &Game) -> Vec<&str> {
        g.files.iter().map(|f| f.to.as_str()).collect()
    }

    #[test]
    fn recognises_games() {
        let pc = folder("find");
        let mut iso = vec![0; 0x900];
        iso[0x800..0x80c].copy_from_slice(b"PlayStation3");
        write(&pc, &[
            ("many/Driver/Driver.cue", b"\xEF\xBB\xBFFILE \"Driver.bin\" BINARY\r\n  TRACK 01 MODE2/2352"),
            ("many/Driver/Driver.bin", b"12345"),
            ("many/Driver/Driver.sbi", b"1"),
            ("many/Driver/Thumbs.db", b"junk"),
            ("many/Driver/other.txt", b"x"),
            ("many/Skate 3 (BLUS30464)/PS3_GAME/PARAM.SFO", b"\0PSF1234"),
            ("many/Skate 3 (BLUS30464)/PS3_GAME/USRDIR/EBOOT.BIN", b"SCE"),
            ("many/readme.txt", b"x"),
            ("letters/a.cue", b"file A.BIN binary"),
            ("letters/a.bin", b"1"),
            ("lost/a.cue", b"FILE \"gone (Track 1).bin\" BINARY"),
            ("nocue/a.bin", b"1"),
            ("locked/PS3_GAME/PARAM.SFO", b"xxxxxxx"),
            ("locked/PS3_GAME/USRDIR/EBOOT.BIN", b"SCE"),
            ("half/PS3_GAME/PARAM.SFO", b"\0PSF"),
            ("Disc.iso", &iso),
            ("Disc.dkey", b"key"),
            ("One.chd", b"chd"),
            ("photos/a.jpg", b"1"),
        ]);
        let (games, wrong) = find(&pc.join("many"));
        assert!(wrong.is_empty(), "{wrong:?}");
        assert_eq!(games.iter().map(|g| (g.kind, g.title.as_str(), g.size)).collect::<Vec<_>>(), [(Kind::Ps1, "Driver", 5 + 1 + 1 + 50), (Kind::Ps3, "Skate 3 (BLUS30464)", 11)]);
        assert_eq!(names(&games[0]), ["Driver.bin", "Driver.cue", "Driver.sbi", "other.txt"]);
        assert_eq!(names(&games[1]), ["PS3_GAME/PARAM.SFO", "PS3_GAME/USRDIR/EBOOT.BIN"]);
        let one = |p: &str| match find(&pc.join(p)) {
            (mut games, wrong) if games.len() == 1 && wrong.is_empty() => Ok(games.remove(0)),
            (games, wrong) => Err(format!("{} games. {}", games.len(), wrong.join(" "))),
        };
        assert_eq!(names(&one("many/Driver/Driver.cue").unwrap()), ["Driver.cue", "Driver.bin", "Driver.sbi"]);
        let disc = one("Disc.iso").unwrap();
        assert!(disc.bare && disc.kind == Kind::Ps3 && disc.note.is_empty() && names(&disc) == ["Disc.iso", "Disc.dkey"]);
        assert_eq!((one("One.chd").unwrap().kind, one("letters").unwrap().note.contains("“A.BIN”")), (Kind::Ps1, true));
        for (bad, why) in [("lost", "gone (Track 1).bin"), ("nocue", ".cue"), ("locked", "encrypted"), ("half", "incomplete"), ("photos", "doesn’t look"), ("many/Driver/Driver.bin", "one part"), ("Disc.dkey", "isn’t a"), ("none", "")] {
            assert!(one(bad).err().unwrap().contains(why), "{bad}");
        }

        // Folders of disc images, alone or next to games with folders.
        write(&pc, &[
            ("isos/One.iso", &iso), ("isos/Two.iso", &iso), ("isos/Two.dkey", b"k"),
            ("same/A/disc.iso", &iso), ("same/B/disc.iso", &iso), ("same/C/a.bin", b"1"),
            ("chds/A.chd", b"a"), ("chds/B.chd", b"b"), ("chds/Other/C.chd", b"c"),
            ("mix/A.chd", b"a"), ("mix/Other/C.chd", b"c"),
            ("riven/Riven (Disc 1).chd", b"1"), ("riven/Riven (Disc 2).chd", b"2"), ("riven/art/cover.png", b"p"),
            ("list/a.chd", b"1"), ("list/b.chd", b"2"), ("list/all.m3u", b"a.chd"),
            ("img/G.cue", b"FILE \"G.img\" BINARY"), ("img/G.img", b"1"),
        ]);
        let titles = |p: &str| { let (g, w) = find(&pc.join(p)); (g.iter().map(|g| g.title.clone()).collect::<Vec<_>>().join(","), w.len()) };
        assert_eq!(titles("isos"), ("One,Two".into(), 0));
        assert_eq!(titles("same"), ("disc,disc".into(), 1));
        assert_eq!(titles("chds"), ("A,B,C.chd".replace("C.chd", "Other"), 0));
        assert_eq!((titles("mix"), titles("riven"), titles("list"), titles("img")), (("A,Other".into(), 0), ("riven".into(), 0), ("list".into(), 0), ("img".into(), 0)));
        // Every game can be found again by its own path.
        for g in find(&pc.join("same")).0.into_iter().chain(find(&pc.join("chds")).0) {
            let again = find(&g.path).0;
            assert_eq!((again.len(), &again[0].path, names(&again[0])), (1, &g.path, names(&g)));
        }
        fs::remove_dir_all(pc).unwrap();
    }

    /// A small disc image with SYSTEM.CNF on it, in sectors of `size` bytes whose data starts at `skip`.
    fn disc(boot: &str, size: usize, skip: usize) -> Vec<u8> {
        let mut image = vec![0; size * 22];
        let mut put = |sector: usize, at: usize, bytes: &[u8]| image[sector * size + skip + at..][..bytes.len()].copy_from_slice(bytes);
        put(16, 0, b"\x01CD001");
        put(16, 158, &20u32.to_le_bytes());
        put(16, 166, &2048u32.to_le_bytes());
        put(20, 68 + 2, &21u32.to_le_bytes());
        put(20, 68 + 10, &(boot.len() as u32).to_le_bytes());
        put(20, 68 + 33, b"SYSTEM.CNF;1");
        put(21, 0, boot.as_bytes());
        image
    }

    fn chd(sector: u32, size: u64) -> Vec<u8> {
        let mut head = b"MComprHD\0\0\0\x7c\0\0\0\x05".to_vec();
        head.resize(124, 0);
        head[32..40].copy_from_slice(&size.to_be_bytes());
        head[60..64].copy_from_slice(&sector.to_be_bytes());
        head
    }

    fn bios_file(text: &[u8]) -> Vec<u8> {
        let mut b = vec![0; 4 << 20];
        b[0x2700..0x2706].copy_from_slice(b"ROMDIR");
        b[0x3000..0x3000 + text.len()].copy_from_slice(text);
        b
    }

    #[test]
    fn tells_ps2_games_from_ps1_and_ps3() {
        let pc = folder("ps2-pc");
        let (ps2, ps1) = ("BOOT2 = cdrom0:\\SLUS_209.73;1", "BOOT = cdrom:\\SLUS_000.01;1");
        let mut ps3 = vec![7; 0x900];
        ps3[0x800..0x80c].copy_from_slice(b"PlayStation3");
        write(&pc, &[
            ("emu/Champions.iso", &disc(ps2, 2048, 0)), ("emu/us.bin", &bios_file(b"0200AC20040614")), ("emu/eu.bin", &bios_file(b"0220EC20060905")),
            ("emu/us.mec", b"1"), ("emu/us.nvm", b"1"),
            ("one.iso", &disc(ps1, 2048, 0)), ("three.iso", &ps3), ("raw.bin", &disc(ps2, 2352, 24)), ("raw1.img", &disc(ps2, 2352, 16)),
            ("cd/Game.cue", b"FILE \"Game (Track 1).bin\" BINARY\nFILE \"Game (Track 2).bin\" BINARY"), ("cd/Game (Track 1).bin", &disc(ps2, 2352, 24)), ("cd/Game (Track 2).bin", b"music"),
            ("old/Old.cue", b"FILE \"Old.bin\" BINARY"), ("old/Old.bin", &disc(ps1, 2352, 24)),
            ("dvd.chd", &chd(2048, 1 << 30)), ("big.chd", &chd(2448, 4 << 30)), ("cd.chd", &chd(2448, 600 << 20)),
            ("a.cso", b"CISO...."), ("b.zso", b"ZISO...."), ("c.cso", b"junk"), ("half.bin", &[0; 1000]), ("other.bin", &bios_file(b"nothing")),
            ("all/A.iso", &disc(ps2, 2048, 0)), ("all/B.chd", &chd(2048, 1 << 30)), ("all/C.iso", &disc(ps1, 2048, 0)), ("all/D.iso", &ps3), ("all/E/PS3_GAME/PARAM.SFO", b"\0PSF"), ("all/E/PS3_GAME/USRDIR/EBOOT.BIN", b"SCE"),
            ("two/G (Disc 1).iso", &disc(ps2, 2048, 0)), ("two/G (Disc 2).iso", &disc(ps2, 2048, 0)), ("two/G.m3u", b"x"),
        ]);
        let seen = |p: &str| {
            let (games, wrong) = find(&pc.join(p));
            for g in &games {
                let again = find(&g.path).0; // as when it's copied
                assert!(again.iter().any(|a| a.path == g.path && a.title == g.title && names(a) == names(g)), "{}", g.title);
            }
            let all: Vec<_> = games.iter().map(|g| format!("{:?} {}{}", g.kind, g.title, if g.either { "?" } else { "" })).collect();
            (all.join(", "), wrong.len())
        };
        assert_eq!(seen("emu"), ("Ps2 Champions, Ps2 PS2 BIOS (Europe, v2.20), Ps2 PS2 BIOS (USA, v2.00)".into(), 0));
        for (path, game) in [("one.iso", "Ps1 one"), ("three.iso", "Ps3 three"), ("raw.bin", "Ps2 raw"), ("raw1.img", "Ps2 raw1"), ("cd", "Ps2 Game (Track 1)"), ("old", "Ps1 old"), ("dvd.chd", "Ps2 dvd"), ("big.chd", "Ps2 big"), ("cd.chd", "Ps1 cd?"), ("a.cso", "Ps2 a"), ("b.zso", "Ps2 b")] {
            assert_eq!(seen(path), (game.into(), 0), "{path}");
        }
        for path in ["c.cso", "half.bin", "other.bin"] {
            assert_eq!(seen(path), (String::new(), 1), "{path}");
        }
        assert_eq!(seen("all"), ("Ps1 C, Ps3 D, Ps2 A, Ps2 B, Ps3 E".into(), 0));
        assert_eq!(seen("two"), ("Ps2 G (Disc 1), Ps2 G (Disc 2)".into(), 0));
        // A file that stops before the disc does is neither a PS1 nor a PS2 game.
        write(&pc, &[("cut.iso", &disc(ps2, 2048, 0)[..21 * 2048]), ("cut/cut.iso", &disc(ps1, 2048, 0)[..21 * 2048 + 99])]);
        for path in ["cut.iso", "cut"] {
            let (games, wrong) = find(&pc.join(path));
            assert!(games.is_empty() && wrong.len() == 1 && wrong[0].contains("“cut.iso” is incomplete"), "{wrong:?}");
        }
        let track = find(&pc.join("cd")).0.remove(0);
        assert!(names(&track) == ["Game (Track 1).bin"] && track.note.contains("first track"));
        fs::remove_dir_all(pc).unwrap();
    }

    #[test]
    fn copies_ps2_games_and_bios() {
        let (pc, ps5) = (folder("ps2-send-pc"), folder("ps2-send-ps5"));
        let (game, bios) = (disc("BOOT2 = x", 2048, 0), bios_file(b"0200AC20040614"));
        write(&pc, &[("G.iso", &game), ("us.bin", &bios), ("cd.chd", &chd(2448, 600 << 20))]);
        let port = server(&ps5);
        let open = || Ok(open_test(port));
        let found = |name: &str| find(&pc.join(name)).0.remove(0);
        assert!(send(&open, u64::MAX, &found("G.iso"), &mut quiet()).unwrap_err().contains("PS5SX2 isn’t set up"));
        fs::create_dir_all(ps5.join("data/PCSX2")).unwrap();
        for name in ["G.iso", "us.bin"] {
            send(&open, u64::MAX, &found(name), &mut quiet()).unwrap();
            assert!(send(&open, u64::MAX, &found(name), &mut quiet()).unwrap_err().contains("already on the PS5"));
        }
        send(&open, u64::MAX, &found("cd.chd").for_ps2(), &mut quiet()).unwrap();
        let there = |name: &str| fs::read(ps5.join("data/PCSX2").join(name)).unwrap();
        assert!(there("games/G.iso") == game && there("bios/us.bin") == bios && there("games/cd.chd").len() == 124);
        assert!(!ps5.join("data/ps5-hub-upload").exists() && !ps5.join("data/PSXS5").exists());
        fs::remove_dir_all(pc).unwrap();
        fs::remove_dir_all(ps5).unwrap();
    }

    #[test]
    fn copies_checks_and_goes_on_after_a_break() {
        let (pc, ps5) = (folder("send-pc"), folder("send-ps5"));
        let big: Vec<u8> = (0..900_000u32).map(|n| (n / 7) as u8).collect();
        write(&pc, &[("Skate/PS3_GAME/PARAM.SFO", b"\0PSF"), ("Skate/PS3_GAME/USRDIR/EBOOT.BIN", b"SCE"), ("Skate/PS3_GAME/USRDIR/data/big", &big)]);
        let port = server(&ps5);
        let open = || Ok(open_test(port));
        let game = find(&pc.join("Skate")).0.remove(0);
        let free = SPARE + 10_000_000;
        assert!(send(&open, free, &game, &mut quiet()).unwrap_err().contains("Open PS5SX3 there once"));
        let games = ps5.join("data/homebrew/PPSA99303/rpcs3/games");
        fs::create_dir_all(&games).unwrap();
        assert!(send(&open, SPARE, &game, &mut quiet()).unwrap_err().contains("has 3.0 GB free"));
        assert!(!ps5.join("data/ps5-hub-upload").exists());

        // An earlier try left one good file, one damaged file of the right size, and one that isn't part of the game.
        let mut damaged = big.clone();
        damaged[500_000] ^= 1;
        write(&ps5, &[
            ("data/ps5-hub-upload/Ps3 Skate/PS3_GAME/USRDIR/EBOOT.BIN", b"SCE"),
            ("data/ps5-hub-upload/Ps3 Skate/PS3_GAME/USRDIR/data/big", &damaged),
            ("data/ps5-hub-upload/Ps3 Skate/old.txt", b"old"),
        ]);
        let left = leftovers(&mut open_test(port)).unwrap();
        assert_eq!((left[0].name.as_str(), left[0].size), ("Ps3 Skate", 900_006));
        send(&open, free, &game, &mut quiet()).unwrap();
        assert_eq!(fs::read(games.join("Skate/PS3_GAME/USRDIR/data/big")).unwrap(), big);
        assert!(!games.join("Skate/old.txt").exists() && !ps5.join("data/ps5-hub-upload").exists());
        assert!(send(&open, free, &game, &mut quiet()).unwrap_err().contains("already on the PS5"));
        fs::remove_dir_all(pc).unwrap();
        fs::remove_dir_all(ps5).unwrap();
    }

    #[test]
    fn a_disc_image_and_cleaning_up() {
        let (pc, ps5) = (folder("iso-pc"), folder("iso-ps5"));
        let mut iso = vec![7; 0x900];
        iso[0x800..0x80c].copy_from_slice(b"PlayStation3");
        write(&pc, &[("Disc.iso", &iso), ("Disc.dkey", b"key")]);
        write(&ps5, &[("data/homebrew/PPSA99303/rpcs3/games/Other/x", b"1"), ("data/ps5-hub-upload/Ps3 Disc/Disc.iso", b"part"), ("data/keep", b"1")]);
        let port = server(&ps5);
        let open = || Ok(open_test(port));
        let game = find(&pc.join("Disc.iso")).0.remove(0);
        assert!(after(&open, &game, "No luck.".into()).contains("upload the game again"));
        assert_eq!(after(&open, &game, STOPPED.into()), "Stopped. Nothing of this game is left on the PS5.");
        assert!(!ps5.join("data/ps5-hub-upload").exists() && ps5.join("data/keep").exists());
        assert_eq!(after(&open, &game, "No luck.".into()), "No luck.");
        // A key from an earlier try is fine, another one isn't replaced.
        let games = ps5.join("data/homebrew/PPSA99303/rpcs3/games");
        fs::write(games.join("Disc.dkey"), "own").unwrap();
        assert!(send(&open, u64::MAX, &game, &mut quiet()).unwrap_err().contains("another Disc.dkey"));
        fs::write(games.join("Disc.dkey"), "key").unwrap();
        // A game that turns up during the copy isn't replaced either.
        let late = |_| drop(fs::write(games.join("Disc.iso"), "late"));
        assert!(crate::jobs::tests::watched(&late, |p| send(&open, u64::MAX, &game, p)).unwrap_err().contains("already on the PS5"));
        assert_eq!(fs::read(games.join("Disc.iso")).unwrap(), b"late");
        fs::remove_file(games.join("Disc.iso")).unwrap();
        send(&open, u64::MAX, &game, &mut quiet()).unwrap();
        assert!(fs::read(games.join("Disc.iso")).unwrap() == iso && games.join("Disc.dkey").exists() && games.join("Other/x").exists());
        write(&ps5, &[("data/ps5-hub-upload/Ps1 Old/a", b"1")]);
        assert!(delete_leftover(&mut open_test(port), "../keep").is_err());
        delete_leftover(&mut open_test(port), "Ps1 Old").unwrap();
        assert!(!ps5.join("data/ps5-hub-upload").exists() && ps5.join("data/keep").exists());
        fs::remove_dir_all(pc).unwrap();
        fs::remove_dir_all(ps5).unwrap();
    }
}
