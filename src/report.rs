//! After a crash: the PS5's logs in one folder on this PC, with a summary.
use crate::ftp::Ftp;
use crate::{clock, ps5};
use serde::Serialize;
use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};

const KEEP: usize = 5;
const MOST: u64 = 2 << 20;
const ERRORS: &str = "/system_data/priv/error/history";
/// Folder on the PS5, folder in the report, endings to take, and how many of the newest files.
const LOGS: [(&str, &str, &[&str], usize); 9] = [
    ("/data", "kstuff", &["kstuff_p3.log"], 1),
    ("/data/nexHEN/logs", "nexHEN", &[".txt", ".log"], 6),
    ("/data/nexHEN/logs/previous", "nexHEN before the last start", &[".txt", ".log"], 6),
    ("/data/shadowmount", "ShadowMountPlus", &[".log", ".log.1"], 2),
    ("/data/PSXS5/logs", "PSXS5", &[".log", ".txt"], 3),
    ("/data/PCSX2/logs", "PS5SX2", &["boot.log", "boot.1.log", "emulog.txt", "stderr.log"], 4),
    ("/data/homebrew/PPSA99303/rpcs3/logs", "PS5SX3", &["boot.log", "hang.log", "logger.log", "RPCS3.log"], 4),
    ("/data/homebrew/PPSA99303/rpcs3/logs/sessions", "PS5SX3 sessions", &[".log"], 3),
    ("/data/prosperosunshine", "ProsperoSunshine", &[".log", ".log.1", "stream_history.txt"], 5),
];

#[derive(Serialize, Debug, PartialEq)]
pub struct Problem {
    pub code: String,
    pub text: String,
    pub app: String,
    pub time: u64,
}

#[derive(Serialize)]
pub struct Report {
    pub folder: PathBuf,
    /// What the PS5 itself noted, the newest first.
    pub problems: Vec<Problem>,
    pub files: usize,
    /// Logs that are there but couldn't be read.
    pub missed: Vec<String>,
}

/// One entry of the PS5's error history. It counts microseconds from the year 1.
fn problem(json: &[u8]) -> Option<Problem> {
    let v: Value = serde_json::from_slice(json.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(json)).ok()?;
    let text = |key: &str| v[key].as_str().unwrap_or_default().trim().replace(['\r', '\n'], " ");
    let time = (v["tick"].as_u64()? / 1_000_000).checked_sub(62_135_596_800)?;
    Some(Problem { code: text("shortError"), text: text("messageBuffer"), app: text("titleId"), time })
}

#[derive(Default)]
struct Found {
    files: usize,
    missed: Vec<String>,
    /// The logs, for the summary.
    list: String,
    problems: Vec<Problem>,
}

fn disk(e: std::io::Error) -> String {
    format!("The report can’t be written: {e}")
}

fn collect(ftp: &mut Ftp, host: &str, folder: &Path, found: &mut Found) -> Result<(), String> {
    for (from, to, ends, most) in LOGS {
        let mut logs = match ftp.list(from) {
            Ok(l) => l.unwrap_or_default(),
            Err(_) => {
                found.missed.push(to.into());
                *ftp = Ftp::open(host)?;
                continue;
            }
        };
        logs.retain(|i| !i.dir && i.size > 0 && ends.iter().any(|e| i.name.ends_with(e)) && !i.name.contains(['\\', ':', '*', '?', '"', '<', '>', '|']));
        logs.sort_by(|a, b| b.time.cmp(&a.time));
        for i in logs.into_iter().take(most) {
            match ftp.end_of(&format!("{from}/{}", i.name), i.size, MOST) {
                Ok(bytes) => {
                    fs::create_dir_all(folder.join(to)).map_err(disk)?;
                    fs::write(folder.join(to).join(&i.name), bytes).map_err(disk)?;
                    found.files += 1;
                    let cut = if i.size > MOST { ", only the last 2 MB" } else { "" };
                    found.list += &format!("{}  {to}/{} ({} KB{cut})\r\n", clock::local(i.time), i.name, i.size.div_ceil(1000));
                }
                Err(_) => {
                    found.missed.push(format!("{to}/{}", i.name));
                    *ftp = Ftp::open(host)?; // the old connection may be stuck halfway
                }
            }
        }
    }
    let mut history = ftp.list(ERRORS)?.unwrap_or_default();
    history.sort_by(|a, b| b.time.cmp(&a.time));
    for i in history.iter().filter(|i| !i.dir && i.name.ends_with(".json")).take(15) {
        found.problems.extend(problem(&ftp.end_of(&format!("{ERRORS}/{}", i.name), i.size, MOST)?));
    }
    Ok(())
}

pub fn make(host: &str, reports: &Path, what: &str) -> Result<Report, String> {
    let mut ftp = Ftp::open(host).map_err(|_| "The PS5 doesn’t answer. After a crash, start it, turn on homebrew and wait for the tools, then try again. The logs from before the crash are still there.".to_string())?;
    let now = clock::now();
    let name = clock::local(now).replace(':', ".");
    let folder = (1..).map(|n| reports.join(if n == 1 { name.clone() } else { format!("{name} ({n})") })).find(|p| !p.exists()).ok_or("")?;
    fs::create_dir_all(&folder).map_err(disk)?;
    let mut found = Found::default();
    // If the PS5 goes away halfway, what is here so far is still a report.
    if let Err(e) = collect(&mut ftp, host, &folder, &mut found) {
        found.missed.push(format!("the rest ({e})"));
    }
    let Found { files, missed, list, mut problems } = found;
    problems.sort_by(|a, b| b.time.cmp(&a.time));
    let pretty = |v: Result<Value, String>| v.and_then(|v| serde_json::to_string_pretty(&v).map_err(|e| e.to_string())).unwrap_or_else(|e| e);
    fs::write(folder.join("running programs.json"), pretty(ps5::processes(host))).map_err(disk)?;
    fs::write(folder.join("payloads.json"), pretty(ps5::payload_list(host))).map_err(disk)?;
    let space = ps5::space(host).map(|s| format!("{} of {} GB free", s.free / 1_000_000_000, s.total / 1_000_000_000)).unwrap_or_else(|| "unknown".into());
    let errors: String = problems.iter().map(|p| format!("{}  {}  {}  {}\r\n", clock::local(p.time), p.code, p.app, p.text)).collect();
    let summary = format!(
        "PS5 crash report, {}\r\nPS5 Hub {}\r\n\r\nWhat happened:\r\n{}\r\n\r\nSpace on the PS5: {space}\r\n\r\nErrors the PS5 noted, the newest first (this PC's time):\r\n{errors}\r\nLogs, with the time of their last line:\r\n{list}{}",
        clock::local(now),
        env!("CARGO_PKG_VERSION"),
        if what.trim().is_empty() { "(nothing written)" } else { what.trim() },
        if missed.is_empty() { String::new() } else { format!("\r\nCouldn't be read: {}\r\n", missed.join(", ")) },
    );
    fs::write(folder.join("summary.txt"), summary).map_err(disk)?;
    clean(reports);
    problems.truncate(5);
    Ok(Report { folder, problems, files, missed })
}

/// Keeps the newest reports. Only touches folders named like one, with a summary in them.
fn clean(reports: &Path) {
    let dated = |name: &str| name.len() >= 16 && name[..16].bytes().zip(*b"0000-00-00 00.00").all(|(b, like)| if like == b'0' { b.is_ascii_digit() } else { b == like });
    let mut all: Vec<_> = fs::read_dir(reports).into_iter().flatten().flatten().map(|e| e.path())
        .filter(|p| p.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.is_ascii() && dated(n)) && p.join("summary.txt").is_file())
        .collect();
    all.sort_by_key(|p| fs::metadata(p.join("summary.txt")).and_then(|m| m.modified()).ok());
    for old in all.iter().take(all.len().saturating_sub(KEEP)) {
        let _ = fs::remove_dir_all(old);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_ps5s_errors() {
        let json = "\u{feff}{\"messageBuffer\":\"Can't start the game or app.\",\"shortError\":\"CE-105773-3\",\"titleId\":\"NPXS40087\",\"tick\":63934082728953000}";
        let p = problem(json.as_bytes()).unwrap();
        assert_eq!((p.code.as_str(), p.app.as_str(), p.time), ("CE-105773-3", "NPXS40087", 1_798_485_928));
        assert!(problem(b"{}").is_none() && problem(b"{\"tick\":5}").is_none() && problem(b"x").is_none());
    }

    #[test]
    fn keeps_the_newest_reports() {
        let dir = crate::ftp::tests::folder("reports");
        for n in 0..7 {
            let one = dir.join(format!("2026-12-3{n} 02.40"));
            fs::create_dir_all(&one).unwrap();
            fs::write(one.join("summary.txt"), "x").unwrap();
            std::thread::sleep(std::time::Duration::from_millis(15));
        }
        for other in ["my own folder with a long name", "2026-12-01 01.01"] {
            fs::create_dir_all(dir.join(other)).unwrap(); // no summary, or not a date
        }
        fs::write(dir.join("my own folder with a long name/summary.txt"), "x").unwrap();
        clean(&dir);
        let mut left: Vec<_> = fs::read_dir(&dir).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
        left.sort();
        assert_eq!(left, ["2026-12-01 01.01", "2026-12-32 02.40", "2026-12-33 02.40", "2026-12-34 02.40", "2026-12-35 02.40", "2026-12-36 02.40", "my own folder with a long name"]);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    #[ignore = "reads the real PS5's logs"]
    fn real_report() {
        let dir = crate::ftp::tests::folder("real-report");
        let r = make(&crate::ftp::tests::real_host(), &dir, "only a test").unwrap();
        println!("{}\n{} files, missed {:?}", fs::read_to_string(r.folder.join("summary.txt")).unwrap(), r.files, r.missed);
        assert!(r.files > 5 && r.missed.is_empty() && !r.problems.is_empty());
        fs::remove_dir_all(dir).unwrap();
    }
}
