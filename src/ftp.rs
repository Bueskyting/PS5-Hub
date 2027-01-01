//! Files on the PS5, over FTP (ftpsrv, port 2121).
use crate::ps5::connect;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::time::Duration;

const PORT: u16 = 2121;
const BLOCK: usize = 256 << 10;

/// Called with the bytes just moved. An error stops the copy.
pub type Tick<'a> = &'a mut dyn FnMut(u64) -> Result<(), String>;

#[derive(Debug, Clone, PartialEq)]
pub struct Item {
    pub name: String,
    pub dir: bool,
    pub size: u64,
    /// Seconds since 1970, UTC.
    pub time: u64,
}

pub struct Ftp {
    control: BufReader<TcpStream>,
    host: String,
}

impl Ftp {
    pub fn open(host: &str) -> Result<Ftp, String> {
        Ftp::open_on(host, PORT)
    }

    fn open_on(host: &str, port: u16) -> Result<Ftp, String> {
        let stream = connect(host, port, Duration::from_secs(3)).map_err(|_| "The PS5's file server (ftpsrv) isn't running.".to_string())?;
        // After a big file, the PS5 answers only once it is on its disk.
        stream.set_read_timeout(Some(Duration::from_secs(60))).map_err(|e| e.to_string())?;
        let mut ftp = Ftp { control: BufReader::new(stream), host: host.into() };
        ftp.expect(&["220"])?;
        if ftp.send("USER anonymous", &["230", "331"])?.starts_with("331") {
            ftp.send("PASS hub", &["230"])?;
        }
        ftp.send("TYPE I", &["200"])?;
        // ftpsrv unpacks program files on the way out unless this is switched off; then a copy isn't the file any more.
        // The command only flips the setting, and its answer says what it is now. Other servers don't know it.
        for _ in 0..2 {
            if !ftp.send("SELF", &["2", "5"])?.contains("enabled") {
                break;
            }
        }
        Ok(ftp)
    }

    fn expect(&mut self, codes: &[&str]) -> Result<String, String> {
        loop {
            let mut line = Vec::new();
            if self.control.read_until(b'\n', &mut line).map_err(|e| e.to_string())? == 0 {
                return Err("The PS5 closed the connection.".into());
            }
            // "230-text" announces more lines; "230 text" is the last one.
            if line.len() < 4 || line[3] == b'-' || !line[..3].iter().all(u8::is_ascii_digit) {
                continue;
            }
            let line = String::from_utf8_lossy(&line).trim().to_string();
            let good = codes.iter().any(|c| line.starts_with(c));
            return if good { Ok(line) } else { Err(format!("The PS5 answered: {line}")) };
        }
    }

    fn send(&mut self, command: &str, codes: &[&str]) -> Result<String, String> {
        if command.contains(['\r', '\n', '\0']) {
            return Err("A file name has a line break in it.".into());
        }
        self.control.get_mut().write_all(format!("{command}\r\n").as_bytes()).map_err(|e| e.to_string())?;
        self.expect(codes)
    }

    fn data(&mut self) -> Result<TcpStream, String> {
        let port = passive_port(&self.send("PASV", &["227"])?).ok_or("The PS5 gave no data port.")?;
        let stream = connect(&self.host, port, Duration::from_secs(3)).map_err(|e| e.to_string())?;
        let wait = Some(Duration::from_secs(30));
        stream.set_read_timeout(wait).and_then(|_| stream.set_write_timeout(wait)).map_err(|e| e.to_string())?;
        Ok(stream)
    }

    /// What is in a folder; None if there is no such folder.
    pub fn list(&mut self, path: &str) -> Result<Option<Vec<Item>>, String> {
        let mut data = self.data()?;
        let answer = self.send(&format!("MLSD {path}"), &["150", "125", "550"])?;
        if answer.starts_with("550") {
            // 550 also stands for a folder that is there but can't be read, which must not pass for an empty one.
            return if answer.contains("No such file") { Ok(None) } else { Err(format!("{path} can't be read on the PS5: {}", answer[3..].trim())) };
        }
        let mut bytes = Vec::new();
        data.read_to_end(&mut bytes).map_err(|e| e.to_string())?;
        drop(data);
        self.expect(&["226", "250"])?;
        let text = String::from_utf8(bytes).map_err(|_| format!("A name in {path} can't be read."))?;
        Ok(Some(text.lines().filter_map(item).collect()))
    }

    /// Every file below a folder, with its path from there. Nothing if the folder isn't there.
    pub fn tree(&mut self, path: &str) -> Result<Vec<Item>, String> {
        let (mut files, mut folders) = (vec![], vec![String::new()]);
        while let Some(folder) = folders.pop() {
            let list = self.list(&format!("{path}/{folder}"))?;
            if list.is_none() && !folder.is_empty() {
                return Err(format!("{path}/{folder} disappeared while it was read."));
            }
            for mut i in list.unwrap_or_default() {
                i.name = format!("{folder}{}", i.name);
                if i.dir {
                    folders.push(i.name + "/");
                } else {
                    files.push(i);
                }
            }
        }
        files.sort_by(|a, b| a.name.cmp(&b.name));
        Ok(files)
    }

    /// Reads a file from `start` on. Returns how many bytes came.
    pub fn get(&mut self, path: &str, start: u64, to: &mut dyn Write, tick: Tick) -> Result<u64, String> {
        let mut data = self.data()?;
        if start > 0 {
            self.send(&format!("REST {start}"), &["350"])?;
        }
        self.send(&format!("RETR {path}"), &["150", "125"])?;
        let (mut block, mut all) = (vec![0; BLOCK], 0);
        loop {
            let n = data.read(&mut block).map_err(|e| e.to_string())?;
            if n == 0 {
                break;
            }
            to.write_all(&block[..n]).map_err(|e| e.to_string())?;
            all += n as u64;
            tick(n as u64)?;
        }
        drop(data);
        self.expect(&["226", "250"])?;
        Ok(all)
    }

    pub fn put(&mut self, path: &str, from: &mut dyn Read, tick: Tick) -> Result<u64, String> {
        let mut data = self.data()?;
        self.send(&format!("STOR {path}"), &["150", "125"])?;
        let (mut block, mut all) = (vec![0; BLOCK], 0);
        loop {
            let n = from.read(&mut block).map_err(|e| e.to_string())?;
            if n == 0 {
                break;
            }
            data.write_all(&block[..n]).map_err(|e| e.to_string())?;
            all += n as u64;
            tick(n as u64)?;
        }
        drop(data);
        self.expect(&["226", "250"])?;
        Ok(all)
    }

    /// Makes a folder and those above it. One that is there already is fine.
    pub fn make_folder(&mut self, path: &str) -> Result<(), String> {
        for (end, _) in path.match_indices('/').skip(1).chain([(path.len(), "")]) {
            let part = &path[..end];
            if let Err(e) = self.send(&format!("MKD {part}"), &["257", "250"]) {
                if self.list(part)?.is_none() {
                    return Err(e);
                }
            }
        }
        Ok(())
    }

    pub fn rename(&mut self, from: &str, to: &str) -> Result<(), String> {
        self.send(&format!("RNFR {from}"), &["350"])?;
        self.send(&format!("RNTO {to}"), &["250"]).map(|_| ())
    }

    pub fn delete_file(&mut self, path: &str) -> Result<(), String> {
        self.send(&format!("DELE {path}"), &["250"]).map(|_| ())
    }

    pub fn delete_folder(&mut self, path: &str) -> Result<(), String> {
        for i in self.list(path)?.unwrap_or_default() {
            let inside = format!("{path}/{}", i.name);
            if i.dir { self.delete_folder(&inside)? } else { self.delete_file(&inside)? }
        }
        self.send(&format!("RMD {path}"), &["250"]).map(|_| ())
    }

    /// The last part of a file, at most `most` bytes.
    pub fn end_of(&mut self, path: &str, size: u64, most: u64) -> Result<Vec<u8>, String> {
        let mut bytes = Vec::new();
        // A log can grow meanwhile, but not without end.
        let mut room = most + (8 << 20);
        self.get(path, size.saturating_sub(most), &mut bytes, &mut |n| {
            room = room.checked_sub(n).ok_or("The file is too big.")?;
            Ok(())
        })?;
        Ok(bytes)
    }
}

/// "type=file;size=12;modify=20261231002734;UNIX.mode=0777; the name"
fn item(line: &str) -> Option<Item> {
    let (facts, name) = line.trim_end_matches(['\r', '\n']).split_once(' ')?;
    let fact = |key: &str| facts.split(';').filter_map(|f| f.split_once('=')).find(|(k, _)| k.eq_ignore_ascii_case(key)).map(|(_, v)| v);
    let kind = fact("type")?;
    let dir = kind.eq_ignore_ascii_case("dir");
    if !dir && !kind.eq_ignore_ascii_case("file") || name.is_empty() || name == "." || name == ".." || name.contains('/') {
        return None; // the folder itself, the one above, or a link
    }
    Some(Item { name: name.into(), dir, size: fact("size").and_then(|s| s.parse().ok()).unwrap_or(0), time: fact("modify").and_then(crate::clock::from_digits).unwrap_or(0) })
}

fn passive_port(reply: &str) -> Option<u16> {
    let inside = reply.split_once('(')?.1.split_once(')')?.0;
    let parts: Vec<u16> = inside.split(',').filter_map(|n| n.trim().parse::<u8>().ok().map(Into::into)).collect();
    (parts.len() == 6).then(|| parts[4] * 256 + parts[5])
}

pub fn read_file(host: &str, path: &str) -> Result<String, String> {
    String::from_utf8(read_bytes(host, path)?).map_err(|_| "The file isn't plain text.".into())
}

pub fn read_bytes(host: &str, path: &str) -> Result<Vec<u8>, String> {
    Ftp::open(host)?.end_of(path, 0, 0)
}

/// Replaces a file only once the new one is whole on the PS5, so a cut-off copy changes nothing.
pub fn write_file(host: &str, path: &str, text: &str) -> Result<(), String> {
    let new = format!("{path}.new");
    let mut ftp = Ftp::open(host)?;
    ftp.put(&new, &mut text.as_bytes(), &mut |_| Ok(()))?;
    if read_file(host, &new)? != text {
        return Err("The copy on the PS5 doesn't match what was sent, so nothing was changed.".into());
    }
    ftp.rename(&new, path)
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use std::net::TcpListener;
    use std::path::{Path, PathBuf};

    /// For the tests that are only run by hand, with a PS5: set PS5_HOST to its address first.
    pub fn real_host() -> String {
        std::env::var("PS5_HOST").expect("PS5_HOST: the address of your PS5")
    }

    /// A small FTP server over a folder, that behaves like ftpsrv. Tests never need the console.
    pub fn server(root: &Path) -> u16 {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let root = root.to_path_buf();
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let root = root.clone();
                std::thread::spawn(move || serve(stream.unwrap(), root));
            }
        });
        port
    }

    fn serve(stream: TcpStream, root: PathBuf) -> Option<()> {
        let mut control = BufReader::new(stream);
        let (mut passive, mut rest, mut from, mut unpack) = (None::<TcpListener>, 0u64, PathBuf::new(), true);
        write!(control.get_mut(), "220-Welcome\r\n220 ready\r\n").ok()?;
        loop {
            let mut line = String::new();
            if control.read_line(&mut line).ok()? == 0 {
                return None;
            }
            let (word, arg) = line.trim_end().split_once(' ').unwrap_or((line.trim_end(), ""));
            let path = root.join(arg.trim_start_matches('/'));
            let done = |ok: bool| if ok { "250 done".to_string() } else { "550 No such file or directory".to_string() };
            let answer = match word {
                "USER" => "230 in".into(),
                "TYPE" => "200 I".into(),
                "SELF" => {
                    unpack = !unpack;
                    format!("200 SELF transfer mode {}", if unpack { "enabled" } else { "disabled" })
                }
                "PASV" => {
                    let l = TcpListener::bind("127.0.0.1:0").unwrap();
                    let p = l.local_addr().unwrap().port();
                    passive = Some(l);
                    format!("227 Entering Passive Mode (127,0,0,1,{},{}).", p / 256, p % 256)
                }
                "REST" => {
                    rest = arg.parse().unwrap();
                    "350 REST OK".into()
                }
                "MLSD" | "RETR" if !path.exists() => done(false),
                "MLSD" | "RETR" | "STOR" => {
                    let mut data = passive.take()?.accept().ok()?.0;
                    write!(control.get_mut(), "150 Opening data transfer\r\n").ok()?;
                    match word {
                        "MLSD" => {
                            write!(data, "type=cdir;size=1;modify=20261231002734;UNIX.mode=0777; .\r\n").ok()?;
                            for e in std::fs::read_dir(&path).unwrap() {
                                let (e, m) = (e.as_ref().unwrap().file_name(), e.as_ref().unwrap().metadata().unwrap());
                                let kind = if m.is_dir() { "dir" } else { "file" };
                                write!(data, "type={kind};size={};modify=20261231002734;UNIX.mode=0777; {}\r\n", m.len(), e.to_str().unwrap()).ok()?;
                            }
                        }
                        "RETR" => {
                            let bytes = std::fs::read(&path).unwrap();
                            data.write_all(&bytes[std::mem::take(&mut rest) as usize..]).ok()?;
                        }
                        _ => drop(std::io::copy(&mut data, &mut std::fs::File::create(&path).unwrap()).ok()?),
                    }
                    "226 Transfer completed".into()
                }
                "MKD" => match std::fs::create_dir(&path) {
                    Ok(_) => "257 made".into(),
                    Err(_) => "550 File exists".into(),
                },
                "RNFR" => {
                    from = path;
                    "350 go on".into()
                }
                "RNTO" => done(std::fs::rename(&from, &path).is_ok()),
                "DELE" => done(std::fs::remove_file(&path).is_ok()),
                "RMD" => done(std::fs::remove_dir(&path).is_ok()),
                _ => "502 Command not recognized".into(),
            };
            write!(control.get_mut(), "{answer}\r\n").ok()?;
        }
    }

    pub fn open_test(port: u16) -> Ftp {
        Ftp::open_on("127.0.0.1", port).unwrap()
    }

    /// An empty folder of its own for one test.
    pub fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("ps5-hub-test-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn reads_what_the_server_says() {
        assert_eq!(passive_port("227 Entering Passive Mode (192,168,0,174,195,80)."), Some(195 * 256 + 80));
        assert_eq!(passive_port("227 (1,2,3)"), None);
        let i = item("type=file;size=25481888;modify=20261226131550;UNIX.mode=0777; Tony Hawk's (v1.1); x.bin\r").unwrap();
        assert_eq!((i.name.as_str(), i.dir, i.size, i.time), ("Tony Hawk's (v1.1); x.bin", false, 25481888, 1798290950));
        assert!(item("type=cdir;size=1;modify=1; .").is_none() && item("type=dir;size=1;modify=1; ..").is_none() && item("nonsense").is_none());
        assert!(item("type=dir;size=1;modify=1; ../x").is_none());
    }

    #[test]
    fn moves_files_and_folders() {
        let root = folder("ftp");
        let mut ftp = open_test(server(&root));
        assert_eq!(ftp.list("/none").unwrap(), None);
        ftp.make_folder("/a/b c").unwrap();
        ftp.make_folder("/a/b c").unwrap();
        let big: Vec<u8> = (0..700_000u32).map(|n| n as u8).collect();
        let mut seen = 0;
        assert_eq!(ftp.put("/a/b c/big", &mut big.as_slice(), &mut |n| Ok(seen += n)).unwrap(), 700_000);
        assert_eq!(seen, 700_000);
        ftp.put("/a/small", &mut &b"abc"[..], &mut |_| Ok(())).unwrap();
        let tree: Vec<_> = ftp.tree("/a").unwrap().into_iter().map(|i| (i.name, i.size)).collect();
        assert_eq!(tree, [("b c/big".to_string(), 700_000), ("small".to_string(), 3)]);
        assert_eq!(ftp.end_of("/a/b c/big", 700_000, 10).unwrap(), &big[699_990..]);
        assert_eq!(ftp.end_of("/a/small", 3, 10).unwrap(), b"abc");
        assert!(ftp.send("DELE x\r\nDELE y", &["250"]).is_err());
        ftp.rename("/a/b c", "/a/d").unwrap();
        ftp.delete_folder("/a").unwrap();
        assert_eq!(ftp.list("/a").unwrap(), None);
        std::fs::remove_dir_all(root).unwrap();
    }

    /// Run by hand: cargo test -- --ignored real_console. Leaves nothing behind.
    #[test]
    #[ignore = "writes small files to the real PS5 and deletes them"]
    fn real_console_replaces_a_file() {
        let (host, path) = (&real_host(), "/data/ps5-hub-test.txt");
        for text in ["one\n", "two, longer\n", "3"] {
            write_file(host, path, text).unwrap();
            assert_eq!(read_file(host, path).unwrap(), text);
        }
        assert!(read_file(host, &format!("{path}.new")).is_err());
        Ftp::open(host).unwrap().delete_file(path).unwrap();
        assert!(read_file(host, path).is_err());
    }
}
