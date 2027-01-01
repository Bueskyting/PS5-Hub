//! What PS5SX3 has on the PS5. It has no page of its own like the other tools, so the hub shows this instead.
use crate::ftp::Ftp;
use crate::saves::{png, sfo_title, small};
use serde::Serialize;

const APP: &str = "/data/homebrew/PPSA99303";

#[derive(Serialize)]
pub struct Ps3 {
    installed: bool,
    /// Sony's PS3 software, which every game needs.
    software: Option<String>,
    games: Vec<Game>,
}

#[derive(Serialize, Debug, PartialEq)]
pub struct Game {
    title: String,
    /// What it's called in PS5SX3's games folder.
    name: String,
    image: bool,
    size: u64,
}

pub fn look(ftp: &mut Ftp) -> Result<Ps3, String> {
    let installed = ftp.list(APP)?.is_some_and(|all| all.iter().any(|i| i.name == "eboot.bin"));
    let software = small(ftp, &format!("{APP}/rpcs3/dev_flash/vsh/etc/version.txt")).and_then(|b| version(&String::from_utf8_lossy(&b)));
    let home = format!("{APP}/rpcs3/games");
    let mut games = vec![];
    for i in ftp.list(&home)?.unwrap_or_default() {
        let is_iso = |name: &str| name.to_lowercase().ends_with(".iso");
        if !i.dir {
            if is_iso(&i.name) {
                games.push(Game { title: i.name[..i.name.len() - 4].into(), image: true, size: i.size, name: i.name });
            }
            continue;
        }
        let files = ftp.tree(&format!("{home}/{}", i.name))?;
        let image = files.iter().any(|f| is_iso(&f.name) && !f.name.contains('/'));
        if !image && !files.iter().any(|f| f.name == "PS3_GAME/PARAM.SFO") {
            continue;
        }
        let title = small(ftp, &format!("{home}/{}/PS3_GAME/PARAM.SFO", i.name)).and_then(|b| sfo_title(&b));
        games.push(Game { title: title.unwrap_or_else(|| i.name.clone()), image, size: files.iter().map(|f| f.size).sum(), name: i.name });
    }
    games.sort_by_key(|g| g.title.to_lowercase());
    Ok(Ps3 { installed, software, games })
}

/// The picture of one of the games above.
pub fn picture(ftp: &mut Ftp, name: &str) -> Result<Option<String>, String> {
    if name.contains('/') || name.starts_with('.') || name.chars().any(char::is_control) {
        return Ok(None);
    }
    let folder = format!("{APP}/rpcs3/games/{name}/PS3_GAME");
    let there = ftp.list(&folder)?.is_some_and(|all| all.iter().any(|i| i.name == "ICON0.PNG"));
    there.then(|| png(ftp, &format!("{folder}/ICON0.PNG"))).transpose()
}

/// "release:04.9300:" is 4.93.
fn version(text: &str) -> Option<String> {
    let number = text.split("release:").nth(1)?.split(':').next()?;
    let (most, least) = number.split_once('.')?;
    Some(format!("{}.{}", most.parse::<u8>().ok()?, least.get(..2)?))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ftp::tests::{folder, open_test, server};
    use crate::saves::tests::{sfo, write};

    #[test]
    fn lists_the_games() {
        let ps5 = folder("ps3-ps5");
        let mut ftp = open_test(server(&ps5));
        let none = look(&mut ftp).unwrap();
        assert!(!none.installed && none.software.is_none() && none.games.is_empty());
        let app = &APP[1..];
        write(&ps5, &[
            (&format!("{app}/eboot.bin"), b"SELF"),
            (&format!("{app}/rpcs3/dev_flash/vsh/etc/version.txt"), b"release:04.9300:\nbuild:68500"),
            (&format!("{app}/rpcs3/games/Skate (BLUS30464)/PS3_GAME/PARAM.SFO"), &sfo("Skate 3")),
            (&format!("{app}/rpcs3/games/Skate (BLUS30464)/PS3_GAME/ICON0.PNG"), b"png"),
            (&format!("{app}/rpcs3/games/Broken/PS3_GAME/PARAM.SFO"), b"x"),
            (&format!("{app}/rpcs3/games/Disc.ISO"), b"12345"),
            (&format!("{app}/rpcs3/games/Disc.dkey"), b"k"),
            (&format!("{app}/rpcs3/games/Own folder/a.iso"), b"123"),
            (&format!("{app}/rpcs3/games/Empty/readme.txt"), b"x"),
            (&format!("{app}/rpcs3/games/Put games here.txt"), b""),
        ]);
        let all = look(&mut ftp).unwrap();
        assert_eq!((all.installed, all.software.as_deref()), (true, Some("4.93")));
        let seen: Vec<_> = all.games.iter().map(|g| (g.title.as_str(), g.name.as_str(), g.image, g.size)).collect();
        assert_eq!(seen, [("Broken", "Broken", false, 1), ("Disc", "Disc.ISO", true, 5), ("Own folder", "Own folder", true, 3), ("Skate 3", "Skate (BLUS30464)", false, sfo("Skate 3").len() as u64 + 3)]);
        assert_eq!(picture(&mut ftp, "Skate (BLUS30464)").unwrap().as_deref(), Some("data:image/png;base64,cG5n"));
        for no in ["Broken", "Disc.ISO", "../games/Skate (BLUS30464)", ".."] {
            assert_eq!(picture(&mut ftp, no).unwrap(), None, "{no}");
        }
        assert_eq!((version("release:04.9300:"), version("release:x"), version("")), (Some("4.93".into()), None, None));
        std::fs::remove_dir_all(ps5).unwrap();
    }

    #[test]
    #[ignore = "reads the real PS5"]
    fn real_ps3() {
        let (mut ftp, time) = (Ftp::open(&crate::ftp::tests::real_host()).unwrap(), std::time::Instant::now());
        let all = look(&mut ftp).unwrap();
        println!("{:?} in {:?}", all.games, time.elapsed());
        assert!(all.installed && !all.games.is_empty() && picture(&mut ftp, &all.games[0].name).unwrap().is_some());
    }
}
