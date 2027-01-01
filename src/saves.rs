//! Saves on the PS5, and one backup of each on this PC.
//! A backup replaces the one before only after every file has been read from the PS5 twice with the same result, and
//! the save's list of files is still the same. Until then the one before isn't touched.
use crate::ftp::{Ftp, Item};
use crate::jobs::{Compare, Progress};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

const PS1: &str = "/data/PSXS5/saves";
/// The first two cards are here, and those made in PS5SX2's settings in `memcards`.
const PS2: &str = "/data/PCSX2";
const PS3: &str = "/data/homebrew/PPSA99303/rpcs3/dev_hdd0/home/00000001/savedata";
const NOTE: &str = "backup.json";
const CHANGED: &str = "The save changed during the copy, so the backup before is kept. Close the game and try again.";
/// Endings of the hub's working folders: a copy that isn't complete yet, and a backup that is just being replaced.
const PART: &str = " (copying)";
const OLD: &str = " (being replaced)";
/// Where the pictures of the saves listed last are, by key.
static ICONS: Mutex<Vec<(String, String)>> = Mutex::new(vec![]);

#[derive(Serialize)]
pub struct Save {
    /// Says which save this is, also in the backup's note.
    pub key: String,
    pub name: String,
    pub kind: &'static str,
    pub size: u64,
    pub time: u64,
    /// When the backup on this PC was made.
    pub backup: Option<u64>,
    #[serde(skip)]
    files: Vec<Item>,
    #[serde(skip)]
    icon: Option<String>,
}

#[derive(Serialize, Deserialize)]
struct Note {
    key: String,
    name: String,
    /// The backup's folder. A copy of it that the player made has another name, and is theirs.
    folder: String,
    made: u64,
    files: usize,
}

/// "PPSA01547" and the like.
fn is_title(name: &str) -> bool {
    let name = name.as_bytes();
    name.len() == 9 && name[..4].iter().all(u8::is_ascii_uppercase) && name[4..].iter().all(u8::is_ascii_digit)
}

/// Everything below a folder, with full paths.
fn whole(ftp: &mut Ftp, folder: &str) -> Result<Vec<Item>, String> {
    let mut files = ftp.tree(folder)?;
    files.iter_mut().for_each(|i| i.name = format!("{folder}/{}", i.name));
    Ok(files)
}

fn save(key: String, name: String, kind: &'static str, files: Vec<Item>, icon: Option<String>) -> Save {
    let data = files.iter().filter(|f| !f.name.contains("_meta/"));
    Save { key, name, kind, size: files.iter().map(|f| f.size).sum(), time: data.map(|f| f.time).max().unwrap_or(0), backup: None, files, icon }
}

/// All saves, the newest first.
pub fn list(ftp: &mut Ftp, backups: &Path) -> Result<Vec<Save>, String> {
    let mut saves = vec![];
    for user in ftp.list("/user/home")?.unwrap_or_default().into_iter().filter(|u| u.dir) {
        for (kind, folder) in [("PS5", "savedata_prospero"), ("PS4", "savedata")] {
            let home = format!("/user/home/{}", user.name);
            for game in ftp.list(&format!("{home}/{folder}"))?.unwrap_or_default().into_iter().filter(|g| g.dir && is_title(&g.name)) {
                let mut files = whole(ftp, &format!("{home}/{folder}/{}", game.name))?;
                if files.is_empty() {
                    continue;
                }
                let more = whole(ftp, &format!("{home}/{folder}_meta/user/{}", game.name))?;
                let icon = more.iter().filter(|f| f.name.ends_with("_icon0.png")).max_by_key(|f| f.time).map(|f| f.name.clone());
                files.extend(more);
                let name = title(ftp, &game.name).unwrap_or_else(|| game.name.clone());
                saves.push(save(format!("{kind}/{}/{}", user.name, game.name), name, kind, files, icon));
            }
        }
    }
    let cards = whole(ftp, PS1)?;
    if !cards.is_empty() {
        saves.push(save("PS1".into(), "PS1 memory cards".into(), "PS1", cards, None));
    }
    let mut cards = vec![];
    for folder in [PS2.to_string(), format!("{PS2}/memcards")] {
        for i in ftp.list(&folder)?.unwrap_or_default().into_iter().filter(|i| i.name.to_lowercase().ends_with(".ps2")) {
            let name = format!("{folder}/{}", i.name);
            // A card can also be a folder with the saves in it.
            if i.dir { cards.extend(whole(ftp, &name)?) } else { cards.push(Item { name, ..i }) }
        }
    }
    if !cards.is_empty() {
        saves.push(save("PS2".into(), "PS2 memory cards".into(), "PS2", cards, None));
    }
    let mut games: HashMap<String, Vec<String>> = HashMap::new();
    for folder in ftp.list(PS3)?.unwrap_or_default().into_iter().filter(|f| f.dir) {
        let game = folder.name.get(..9).filter(|g| is_title(g)).unwrap_or(&folder.name).to_string();
        games.entry(game).or_default().push(format!("{PS3}/{}", folder.name));
    }
    for (game, folders) in games {
        let (mut files, mut name) = (vec![], None);
        for folder in folders {
            files.extend(whole(ftp, &folder)?);
            if name.is_none() {
                name = small(ftp, &format!("{folder}/PARAM.SFO")).and_then(|b| sfo_title(&b));
            }
        }
        if !files.is_empty() {
            let icon = files.iter().filter(|f| f.name.ends_with("/ICON0.PNG")).max_by_key(|f| f.time).map(|f| f.name.clone());
            saves.push(save(format!("PS3/{game}"), name.unwrap_or_else(|| game.clone()), "PS3", files, icon));
        }
    }
    let made = notes(backups);
    for s in &mut saves {
        s.backup = made.iter().filter(|(_, n)| n.key == s.key).map(|(_, n)| n.made).max();
    }
    saves.sort_by(|a, b| b.time.cmp(&a.time).then(a.key.cmp(&b.key)));
    *ICONS.lock().unwrap() = saves.iter().filter_map(|s| Some((s.key.clone(), s.icon.clone()?))).collect();
    Ok(saves)
}

pub fn small(ftp: &mut Ftp, path: &str) -> Option<Vec<u8>> {
    let (folder, name) = path.rsplit_once('/')?;
    ftp.list(folder).ok()??.iter().find(|i| i.name == name)?;
    ftp.end_of(path, 0, 0).ok()
}

/// The game's name, which the PS5 only keeps while the game is installed.
fn title(ftp: &mut Ftp, id: &str) -> Option<String> {
    let folder = format!("/user/appmeta/{id}");
    if let Some(json) = small(ftp, &format!("{folder}/param.json")) {
        let v: serde_json::Value = serde_json::from_slice(json.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(&json)).ok()?;
        let names = &v["localizedParameters"];
        return names[names["defaultLanguage"].as_str()?]["titleName"].as_str().map(str::to_string);
    }
    sfo_title(&small(ftp, &format!("{folder}/param.sfo"))?)
}

/// TITLE in a PARAM.SFO, the small table PS3 and PS4 keep names in.
pub fn sfo_title(b: &[u8]) -> Option<String> {
    let int = |at: usize| Some(u32::from_le_bytes(b.get(at..at + 4)?.try_into().ok()?) as usize);
    let short = |at: usize| Some(u16::from_le_bytes(b.get(at..at + 2)?.try_into().ok()?) as usize);
    if !b.starts_with(b"\0PSF") {
        return None;
    }
    let (keys, values) = (int(8)?, int(12)?);
    for n in 0..int(16)?.min(256) {
        let at = 20 + n * 16;
        if b.get(keys + short(at)?..)?.starts_with(b"TITLE\0") {
            let from = values + int(at + 12)?;
            let text = String::from_utf8_lossy(b.get(from..from.checked_add(int(at + 4)?)?)?).trim_end_matches('\0').replace(['\r', '\n'], " ");
            return (!text.trim().is_empty()).then(|| text.trim().to_string());
        }
    }
    None
}

/// The save's picture, to tell games apart whose name the PS5 doesn't know any more.
pub fn picture(ftp: &mut Ftp, key: &str) -> Result<Option<String>, String> {
    let Some(icon) = ICONS.lock().unwrap().iter().find(|(k, _)| k == key).map(|(_, path)| path.clone()) else { return Ok(None) };
    png(ftp, &icon).map(Some)
}

/// A picture on the PS5, as the page takes it.
pub fn png(ftp: &mut Ftp, path: &str) -> Result<String, String> {
    Ok(format!("data:image/png;base64,{}", base64(&ftp.end_of(path, 0, 0)?)))
}

fn base64(bytes: &[u8]) -> String {
    const LETTERS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut text = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for part in bytes.chunks(3) {
        let n = part.iter().fold(0u32, |n, b| n << 8 | *b as u32) << (8 * (3 - part.len()));
        for i in 0..4 {
            text.push(if i > part.len() { '=' } else { LETTERS[(n >> (18 - 6 * i)) as usize & 63] as char });
        }
    }
    text
}

/// The hub's own backups: folders with its note in them that are still called what it called them.
fn notes(backups: &Path) -> Vec<(PathBuf, Note)> {
    let folders = fs::read_dir(backups).into_iter().flatten().flatten().map(|e| e.path());
    let read = |p: PathBuf| {
        let note: Note = serde_json::from_slice(&fs::read(p.join(NOTE)).ok()?).ok()?;
        let called = p.file_name()?.to_str()?;
        (called.strip_suffix(OLD).unwrap_or(called) == note.folder).then_some((p, note))
    };
    folders.filter_map(read).collect()
}

/// Finishes what a crash of the PC or the hub cut off while a backup was being replaced.
fn recover(backups: &Path) -> std::io::Result<()> {
    for old in fs::read_dir(backups).into_iter().flatten().flatten().map(|e| e.path()) {
        let Some(name) = old.file_name().and_then(|n| n.to_str()).and_then(|n| n.strip_suffix(OLD)) else { continue };
        let name = backups.join(name);
        if name.join(NOTE).is_file() {
            fs::remove_dir_all(&old)?; // the new one made it
        } else if !name.exists() && old.join(NOTE).is_file() {
            fs::rename(&old, &name)?;
        }
    }
    Ok(())
}

/// A folder name that Windows takes.
fn folder_name(s: &Save) -> String {
    let name: String = s.name.chars().map(|c| if c.is_control() || "<>:\"/\\|?*".contains(c) { ' ' } else { c }).collect();
    let name: String = name.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(60).collect();
    let mut key: Vec<&str> = s.key.split('/').collect();
    key.dedup();
    match key.last() {
        Some(id) if key.len() > 1 && *id != name => format!("{} {name} ({id})", s.kind),
        Some(id) if key.len() > 1 => format!("{} {id}", s.kind),
        _ => name,
    }
}

/// Backs one save up. Returns the folder.
pub fn back_up(ftp: &mut Ftp, backups: &Path, key: &str, p: &mut Progress) -> Result<PathBuf, String> {
    let disk = |e: std::io::Error| format!("The backup can’t be written: {e}");
    recover(backups).map_err(disk)?;
    let made = crate::clock::now();
    let find = |ftp: &mut Ftp| Ok::<_, String>(list(ftp, backups)?.into_iter().find(|s| s.key == key));
    let save = find(ftp)?.ok_or("This save isn’t on the PS5 any more.")?;
    let before = notes(backups);
    let mine = |folder: &Path| before.iter().any(|(path, n)| path == folder && n.key == save.key);
    // Two players can have a save of the same game.
    let (short, user) = (folder_name(&save), key.split('/').nth(1).filter(|_| key.split('/').count() == 3));
    let mut names = vec![short.clone()];
    names.extend(user.map(|u| format!("{short} {u}")));
    let name = names.into_iter().find(|n| mine(&backups.join(n)) || !backups.join(n).exists()).ok_or(format!("There is another folder called “{short}” in {}. Rename or move it first.", backups.display()))?;
    let (target, part, old) = (backups.join(&name), backups.join(format!("{name}{PART}")), backups.join(format!("{name}{OLD}")));
    if part.exists() {
        fs::remove_dir_all(&part).map_err(disk)?;
    }
    p.name(save.name.clone());
    p.stage("Copying", save.size * 2);
    let copied = copy(ftp, &save, &part, p).and_then(|_| {
        if find(ftp)?.is_none_or(|now| now.files != save.files) {
            return Err(CHANGED.into());
        }
        let note = Note { key: save.key.clone(), name: save.name.clone(), folder: name.clone(), made, files: save.files.len() };
        fs::write(part.join(NOTE), serde_json::to_vec_pretty(&note).map_err(|e| e.to_string())?).map_err(disk)
    });
    // Moving a folder fails if a file in it is open, and then nothing has changed yet.
    let swapped = copied.and_then(|_| {
        let busy = |e| format!("The backup before is in use on this PC, so it was kept and the new one dropped. Close “{name}” and try again. ({e})");
        if target.exists() {
            fs::rename(&target, &old).map_err(busy)?;
        }
        fs::rename(&part, &target).map_err(|e| {
            let _ = fs::rename(&old, &target);
            disk(e)
        })
    });
    if let Err(e) = swapped {
        let _ = fs::remove_dir_all(&part);
        return Err(e);
    }
    // The new one is in place. The ones before go, also one from when the PS5 still knew the game's name.
    let _ = fs::remove_dir_all(&old);
    for (path, _) in before.iter().filter(|(path, n)| n.key == save.key && *path != target && path.exists()) {
        fs::remove_dir_all(path).map_err(|e| format!("The new backup is complete, but the one before can’t be removed: {} ({e})", path.display()))?;
    }
    Ok(target)
}

fn copy(ftp: &mut Ftp, save: &Save, to: &Path, p: &mut Progress) -> Result<(), String> {
    let disk = |e: std::io::Error| format!("The backup can’t be written: {e}");
    for f in &save.files {
        let mut path = to.to_path_buf();
        for part in f.name.split('/').filter(|part| !part.is_empty()) {
            if part.contains(['\\', ':', '*', '?', '"', '<', '>', '|']) || part.chars().any(char::is_control) || part.ends_with(['.', ' ']) {
                return Err(format!("Windows can’t save a file called “{part}”."));
            }
            path.push(part);
        }
        fs::create_dir_all(path.parent().unwrap_or(to)).map_err(disk)?;
        // Windows sees "a" and "A" as the same file, so one would replace the other.
        let mut file = fs::File::create_new(&path).map_err(|e| if path.exists() { format!("Windows can’t save “{}”: another file differs only in capital letters.", f.name) } else { disk(e) })?;
        let got = ftp.get(&f.name, 0, &mut file, &mut |n| p.add(n))?;
        file.sync_all().map_err(disk)?;
        let mut compare = Compare::with(std::io::BufReader::new(fs::File::open(&path).map_err(disk)?));
        ftp.get(&f.name, 0, &mut compare, &mut |n| p.add(n))?;
        if got != f.size || !compare.same() {
            return Err(CHANGED.into());
        }
    }
    Ok(())
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::ftp::tests::{folder, open_test, server};
    use crate::jobs::tests::quiet;

    pub fn sfo(title: &str) -> Vec<u8> {
        let mut b = b"\0PSF\x01\x01\0\0".to_vec();
        let keys = b"CATEGORY\0TITLE\0\0";
        let value = [title.as_bytes(), b"\0\0\0"].concat();
        for n in [52u32, 52 + keys.len() as u32, 2] {
            b.extend(n.to_le_bytes());
        }
        for (key, len, at) in [(0u16, 3u32, 0u32), (9, title.len() as u32 + 1, 4)] {
            b.extend(key.to_le_bytes());
            b.extend([4, 2]);
            b.extend(len.to_le_bytes());
            b.extend(len.to_le_bytes());
            b.extend(at.to_le_bytes());
        }
        [b, keys.to_vec(), b"SD\0\0".to_vec(), value].concat()
    }

    pub fn write(root: &Path, files: &[(&str, &[u8])]) {
        for (name, bytes) in files {
            let path = root.join(name);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, bytes).unwrap();
        }
    }

    #[test]
    fn small_parts() {
        assert_eq!(sfo_title(&sfo("Skate 3\nx")).as_deref(), Some("Skate 3 x"));
        for cut in 0..90 {
            let _ = sfo_title(&sfo("Skate 3")[..cut.min(sfo("Skate 3").len())]); // never panics
        }
        assert_eq!((base64(b"").as_str(), base64(b"M").as_str(), base64(b"Ma").as_str(), base64(b"Man!").as_str()), ("", "TQ==", "TWE=", "TWFuIQ=="));
        assert!(is_title("PPSA01547") && !is_title("sce_backup") && !is_title("PPSA0154é") && !is_title("Poké1234"));
        let named = |key: &str, name: &str, kind| folder_name(&save(key.into(), name.into(), kind, vec![], None));
        assert_eq!(named("PS5/1d/PPSA00001", "A: B/C?", "PS5"), "PS5 A B C (PPSA00001)");
        assert_eq!(named("PS4/1d/CUSA00001", "CUSA00001", "PS4"), "PS4 CUSA00001");
        assert_eq!(named("PS1", "PS1 memory cards", "PS1"), "PS1 memory cards");
    }

    #[test]
    fn lists_and_keeps_one_backup() {
        let (ps5, pc) = (folder("saves-ps5"), folder("saves-pc"));
        let home = "user/home/1aaaaaaa";
        write(&ps5, &[
            (&format!("{home}/savedata_prospero/PPSA00001/sdimg_A"), b"first"),
            (&format!("{home}/savedata_prospero_meta/user/PPSA00001/A_icon0.png"), b"png"),
            (&format!("{home}/savedata/sce_backup4/x"), b"x"),
            (&format!("{home}/savedata/CUSA00002/sdimg_B"), b"four"),
            ("user/appmeta/PPSA00001/param.json", br#"{"localizedParameters":{"defaultLanguage":"en-US","en-US":{"titleName":"Game: One"}}}"#),
            ("data/PSXS5/saves/sub/card.mcd", b"card"),
            ("data/PCSX2/Mcd001.ps2", b"one"),
            ("data/PCSX2/gs.ini", b"not a card"),
            ("data/PCSX2/memcards/Big.ps2", b"two"),
            ("data/PCSX2/memcards/Folder.ps2/BASLUS-20973/save", b"three"),
            (&format!("{}/BLUS30464-A/PARAM.SFO", &PS3[1..]), &sfo("Skate 3")),
            (&format!("{}/BLUS30464-B/DATA", &PS3[1..]), b"data"),
        ]);
        write(&pc, &[("mine/keep.txt", b"not the hub's")]);
        let mut ftp = open_test(server(&ps5));
        let all = list(&mut ftp, &pc).unwrap();
        let mut seen: Vec<_> = all.iter().map(|s| (s.key.as_str(), s.name.as_str(), s.files.len(), s.backup)).collect();
        seen.sort();
        assert_eq!(seen, [("PS1", "PS1 memory cards", 1, None), ("PS2", "PS2 memory cards", 3, None), ("PS3/BLUS30464", "Skate 3", 2, None), ("PS4/1aaaaaaa/CUSA00002", "CUSA00002", 1, None), ("PS5/1aaaaaaa/PPSA00001", "Game: One", 2, None)]);
        let key = "PS5/1aaaaaaa/PPSA00001";
        assert_eq!(picture(&mut ftp, key).unwrap().as_deref(), Some("data:image/png;base64,cG5n"));
        assert_eq!(picture(&mut ftp, "PS1").unwrap(), None);

        let first = back_up(&mut ftp, &pc, key, &mut quiet()).unwrap();
        assert_eq!(first, pc.join("PS5 Game One (PPSA00001)"));
        let file = |of: &Path| fs::read(of.join(home).join("savedata_prospero/PPSA00001/sdimg_A")).unwrap();
        assert_eq!(file(&first), b"first");
        // Once the game is deleted its name is gone too, but the backup is still the same save's.
        fs::remove_dir_all(ps5.join("user/appmeta")).unwrap();
        write(&ps5, &[(&format!("{home}/savedata_prospero/PPSA00001/sdimg_A"), b"second")]);
        let second = back_up(&mut ftp, &pc, key, &mut quiet()).unwrap();
        assert_eq!((second.file_name().unwrap().to_str().unwrap(), file(&second)), ("PS5 PPSA00001", b"second".to_vec()));
        assert!(!first.exists() && pc.join("mine/keep.txt").exists());
        assert!(list(&mut ftp, &pc).unwrap().iter().find(|s| s.key == key).unwrap().backup.is_some());
        // The player's own copy of a backup is theirs.
        write(&pc, &[("My editing copy/backup.json", &fs::read(second.join(NOTE)).unwrap())]);
        // A copy that fails leaves the backup before alone, even one whose replacing was cut off.
        fs::rename(&second, pc.join("PS5 PPSA00001 (being replaced)")).unwrap();
        assert!(list(&mut ftp, &pc).unwrap().iter().find(|s| s.key == key).unwrap().backup.is_some());
        write(&ps5, &[(&format!("{home}/savedata_prospero/PPSA00001/sdimg_A"), b"third")]);
        crate::jobs::tests::stopped(|p| assert!(back_up(&mut ftp, &pc, key, p).is_err()));
        assert_eq!((file(&second), fs::read_dir(&pc).unwrap().count()), (b"second".to_vec(), 3));
        let mut ftp = open_test(server(&ps5)); // like the hub: a stopped copy's connection isn't used again
        // So does one that can't make way because a file in it is open.
        let open = fs::File::open(second.join(NOTE)).unwrap();
        let busy = back_up(&mut ftp, &pc, key, &mut quiet()).unwrap_err();
        assert!(busy.contains("in use"), "{busy}");
        assert_eq!((file(&second), fs::read_dir(&pc).unwrap().count()), (b"second".to_vec(), 3));
        drop(open);
        assert_eq!(file(&back_up(&mut ftp, &pc, key, &mut quiet()).unwrap()), b"third");
        assert_eq!(fs::read_dir(&pc).unwrap().count(), 3);

        // Another player's save of the same game gets its own folder, and neither removes the other.
        write(&ps5, &[("user/home/2aaaaaaa/savedata_prospero/PPSA00001/sdimg_A", b"other")]);
        let other = back_up(&mut ftp, &pc, "PS5/2aaaaaaa/PPSA00001", &mut quiet()).unwrap();
        assert_eq!(other, pc.join("PS5 PPSA00001 2aaaaaaa"));
        assert_eq!((back_up(&mut ftp, &pc, key, &mut quiet()).unwrap(), other.exists()), (second.clone(), true));

        // Something new in the save during the copy.
        let extra = ps5.join(home).join("savedata_prospero/PPSA00001/sdimg_new");
        let tell = |_| drop(fs::write(&extra, "new"));
        let changed = crate::jobs::tests::watched(&tell, |p| back_up(&mut ftp, &pc, key, p));
        assert!(changed.unwrap_err().contains("changed during"));
        assert_eq!(file(&second), b"third");
        back_up(&mut ftp, &pc, key, &mut quiet()).unwrap();
        assert!(second.join(home).join("savedata_prospero/PPSA00001/sdimg_new").exists());

        // A folder of the player's with the name the hub would use.
        write(&pc, &[("PS4 CUSA00002/mine.txt", b"mine"), ("PS4 CUSA00002 1aaaaaaa/mine.txt", b"mine")]);
        assert!(back_up(&mut ftp, &pc, "PS4/1aaaaaaa/CUSA00002", &mut quiet()).unwrap_err().contains("another folder"));
        assert!(back_up(&mut open_test(server(&ps5)), &pc, "PS5/../x", &mut quiet()).is_err());
        fs::remove_dir_all(ps5).unwrap();
        fs::remove_dir_all(pc).unwrap();
    }
}
