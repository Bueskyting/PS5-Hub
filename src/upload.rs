//! PS1 and PS3 games from this PC to the folders of PSXS5 and PS5SX3.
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
const JUNK: [&str; 3] = ["thumbs.db", "desktop.ini", ".ds_store"];

#[derive(Serialize, Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    #[serde(rename = "PS1")]
    Ps1,
    #[serde(rename = "PS3")]
    Ps3,
}

impl Kind {
    fn folder(self) -> &'static str {
        match self {
            Kind::Ps1 => "/data/PSXS5/games",
            Kind::Ps3 => "/data/homebrew/PPSA99303/rpcs3/games",
        }
    }

    fn emulator(self) -> &'static str {
        match self {
            Kind::Ps1 => "PSXS5",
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
    #[serde(skip)]
    files: Vec<File>,
    /// A PS3 disc image goes straight into the games folder, without one of its own.
    #[serde(skip)]
    bare: bool,
}

impl Game {
    fn new(kind: Kind, path: &Path, title: String, files: Vec<File>, bare: bool, note: String) -> Result<Game, String> {
        if title.trim().is_empty() || title.contains(['/', '\\']) || title.starts_with('.') {
            return Err("This folder's name can't be used for a game. Rename it first.".into());
        }
        Ok(Game { kind, title, size: files.iter().map(|f| f.size).sum(), note, path: path.into(), files, bare })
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
            found.1.push(format!("“{shown}” doesn’t look like a PS1 or PS3 game. A PS1 game is a folder with a .cue and .bin (or .chd, .pbp, .iso), a PS3 game a folder with PS3_GAME in it, or an .iso."));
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
    let discs: Vec<_> = list.iter().filter(|(n, _, dir)| !dir && DISCS.contains(&ending(n).as_str()) && !parts.contains(n)).collect();
    let (ps3, ps1): (Vec<_>, Vec<_>) = discs.into_iter().partition(|(n, p, _)| ending(n) == "iso" && is_ps3(p));
    let alike = ps1.iter().all(|(n, ..)| without_disc(n) == without_disc(&ps1[0].0));
    if !ps1.is_empty() && (ps1.iter().any(|(n, ..)| ending(n) == "m3u") || alike && ps3.is_empty() && inside.0.is_empty()) {
        return keep(found, ps1_folder(path).map_err(|e| format!("{shown}: {e}")));
    }
    if ps1.is_empty() && ps3.is_empty() && inside.0.is_empty() && list.iter().any(|(n, _, dir)| !dir && ending(n) == "bin") {
        found.1.push(format!("{shown}: this PS1 game has a .bin but no .cue file, which the emulator needs."));
    }
    ps1.into_iter().chain(ps3).for_each(|(_, disc, _)| keep(found, one_file(disc)));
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
    Game::new(Kind::Ps1, path, title(path)?, files, false, note)
}

fn one_file(path: &Path) -> Result<Game, String> {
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
        "chd" | "pbp" | "iso" => Game::new(Kind::Ps1, path, title, files, false, String::new()),
        "bin" | "img" | "mdf" | "ccd" | "m3u" => Err(format!("“{name}” is one part of a game. Give the game its own folder and drop that.")),
        _ => Err(format!("“{name}” isn’t a PS1 or PS3 game.")),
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
    let (home, stage) = (game.kind.folder(), game.stage());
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
