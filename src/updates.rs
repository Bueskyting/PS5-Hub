//! Compares the PS5's tools with their newest releases on GitHub. It never installs anything.
use crate::ftp::Ftp;
use crate::{clock, config, ps5};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::Path;
use std::time::Duration;
use std::{fs, ptr::null, thread};
use windows_sys::Win32::Security::Cryptography::{BCryptHash, BCRYPT_SHA256_ALG_HANDLE};

/// Another address for tests can be given when building.
const GITHUB: &str = match option_env!("PS5_HUB_GITHUB") {
    Some(address) => address,
    None => "https://api.github.com",
};

/// Where a tool's version can be read.
enum Source {
    /// Payload Manager's list, by id.
    Payload(&'static str),
    Manager,
    /// The number after these words, the last time they are in this file.
    Text(&'static str, &'static str),
    /// The program itself: GitHub lists the checksum of every release.
    Program(&'static str),
}

struct Tool {
    name: &'static str,
    repo: &'static str,
    source: Source,
}

const fn tool(name: &'static str, repo: &'static str, source: Source) -> Tool {
    Tool { name, repo, source }
}

const TOOLS: [Tool; 12] = [
    tool("kstuff", "Fenix46/kstuff-ng-14.xx", Source::Program("/data/nexHEN/assets/services/kstuff.elf")),
    tool("nexHEN", "ItsJokerZz/nexHEN", Source::Text("/data/nexHEN/logs/shellui.txt", "[ShellUI] v")),
    tool("ElNino autoloader", "eymenhuda/elnino-autoloader", Source::Text("/user/app/ELNA00001/sce_sys/param.json", "Fork v")),
    tool("Payload Manager", "itsPLK/ps5-payload-manager", Source::Manager),
    tool("ShadowMountPlus", "drakmor/ShadowMountPlus", Source::Text("/data/shadowmount/debug.log", "ShadowMount+ v")),
    tool("ProsperoSunshine", "Darkatek7/ProsperoSunshine", Source::Text("/data/prosperosunshine/host_diag.log", "host version=")),
    tool("PSXS5 (PS1)", "SynoPiia/PSXS5", Source::Text("/data/PSXS5/logs/psxs5.log", "PSXS5 ")),
    tool("PS5SX2 (PS2)", "Swordpdf/PS5SX2", Source::Text("/data/homebrew/PPSA99203/sce_sys/param.json", "\"masterVersion\": \"")),
    tool("PS5SX3 (PS3)", "Swordpdf/PS5SX3", Source::Text("/data/homebrew/PPSA99303/rpcs3/logs/boot.log", "PS5SX3 ")),
    tool("File Manager", "owendswang/ps5-web-file-manager", Source::Payload("ps5-web-file-manager")),
    tool("Save Manager", "earthonion/garlic-savemgr", Source::Payload("garlic-savemgr")),
    tool("ps5upload", "phantomptr/ps5upload", Source::Payload("ps5upload")),
];

#[derive(Serialize, Deserialize, Clone, Default)]
struct Release {
    tag_name: String,
    #[serde(default, skip_serializing)]
    name: Option<String>,
    published_at: Option<String>,
    #[serde(default)]
    prerelease: bool,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    assets: Vec<Asset>,
}

#[derive(Serialize, Deserialize, Clone, Default)]
struct Asset {
    digest: Option<String>,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct Report {
    title: String,
    url: String,
}

/// Open problem reports since a day that name a firmware.
#[derive(Serialize, Deserialize, Clone)]
struct Reports {
    time: u64,
    since: String,
    firmware: String,
    list: Vec<Report>,
    more: u64,
}

/// What GitHub said about a tool, kept in a file: it answers only 60 questions an hour.
#[derive(Serialize, Deserialize, Clone)]
struct Saved {
    time: u64,
    releases: Vec<Release>,
    reports: Option<Reports>,
}

enum Refusal {
    /// Too many questions from this connection. The time is when GitHub answers again.
    Limit(u64),
    Other(String),
}

#[derive(Serialize)]
pub struct Row {
    name: &'static str,
    url: String,
    installed: Option<String>,
    latest: Option<String>,
    /// When the newest one came out.
    out: Option<u64>,
    /// "current", "newer" or "unknown".
    state: &'static str,
    /// Open problem reports since then that name the PS5's firmware.
    reports: Vec<Report>,
    more: u64,
    /// Whether anything is known about such reports.
    reports_read: bool,
    /// When GitHub said this; earlier than the check itself if it's the last known answer.
    checked: Option<u64>,
    error: String,
}

#[derive(Serialize)]
pub struct Check {
    time: u64,
    /// Set if GitHub allows no more questions until then.
    until: Option<u64>,
    /// Why GitHub couldn't be asked at all.
    problem: String,
    firmware: String,
    /// False if the PS5 didn't answer, so only the newest versions are known.
    ps5: bool,
    rows: Vec<Row>,
}

/// "v2.0.8-sdk-src", "elnino-v1.0.5", "02.62" and "1.0.5 (x)" without what isn't the version.
fn plain(version: &str) -> String {
    let version = version.trim_start_matches(|c: char| !c.is_ascii_digit());
    let short = version.trim_start_matches('0');
    let version = if short.starts_with(|c: char| c.is_ascii_digit()) { short } else { version };
    version.split([' ', ',', '"', '(', ')']).next().unwrap_or_default().trim().to_lowercase()
}

/// 1.17beta13b is [1, 17, 13]: enough to see whether one version is lower than another.
fn numbers(version: &str) -> Vec<u64> {
    plain(version).split(|c: char| !c.is_ascii_digit()).filter_map(|n| n.parse().ok()).collect()
}

/// Whether a release's tag is a version, unlike "deps-radv-7b59ef27".
fn is_version(tag: &str) -> bool {
    let v = plain(tag);
    let digits = v.trim_start_matches(|c: char| c.is_ascii_digit());
    !v.is_empty() && (digits.is_empty() || digits.strip_prefix('.').is_some_and(|r| r.starts_with(|c: char| c.is_ascii_digit())))
}

/// The version after the last `words` that are followed by a number.
fn after(text: &str, words: &str) -> Option<String> {
    let at = text.rmatch_indices(words).map(|(i, _)| i + words.len()).find(|i| text[*i..].starts_with(|c: char| c.is_ascii_digit()))?;
    let version = plain(text[at..].lines().next()?);
    (!version.is_empty() && version.len() < 40).then_some(version)
}

struct Verdict {
    state: &'static str,
    installed: Option<String>,
    latest: Option<String>,
    out: Option<u64>,
    /// The day the first release newer than the installed one came out.
    since: Option<String>,
}

/// `program` is the checksum of the installed program, where that is how its version is known.
fn judge(installed: Option<String>, program: Option<&str>, mut releases: Vec<Release>) -> Verdict {
    let side = |tag: &str| ["android", "ios", "test"].iter().any(|w| tag.to_lowercase().starts_with(w));
    releases.retain(|r| !r.draft && r.published_at.is_some() && !side(&r.tag_name) && is_version(&r.tag_name));
    // GitHub's dates sort like text.
    releases.sort_by(|a, b| b.published_at.cmp(&a.published_at));
    let mine = releases.iter().find(|r| match (program, &installed) {
        (Some(sum), _) => r.assets.iter().any(|a| a.digest.as_deref() == Some(sum)),
        (None, Some(v)) => plain(&r.tag_name) == plain(v),
        _ => false,
    });
    let installed = mine.filter(|_| program.is_some()).map(|r| plain(&r.tag_name)).or(installed);
    // A late fix for an older line, 1.9.5 after 2.0.0, isn't news for someone who has the newer line. Between releases
    // of one line the date decides, because these tools' version numbers aren't always in order.
    let line = |v: &str| numbers(v).first().copied();
    let finished: Vec<&Release> = releases.iter().filter(|r| !r.prerelease && installed.as_ref().is_none_or(|v| line(&r.tag_name) >= line(v))).collect();
    let Some(latest) = finished.first().copied().or(releases.first()) else {
        return Verdict { state: "unknown", installed, latest: None, out: None, since: None };
    };
    let same = installed.as_ref().is_some_and(|v| plain(v) == plain(&latest.tag_name));
    let newer: Vec<&&Release> = finished.iter().filter(|r| mine.is_none_or(|m| r.published_at > m.published_at)).collect();
    // A version that isn't on GitHub, such as one that was withdrawn, has no date to go by.
    let ahead = mine.is_none() && installed.as_ref().is_some_and(|v| numbers(v) > numbers(&latest.tag_name));
    let state = match () {
        _ if same || ahead || mine.is_some_and(|m| m.published_at >= latest.published_at) => "current",
        _ if installed.is_none() => "unknown",
        _ => "newer",
    };
    // Without the installed release's date, only the newest one counts.
    let first = if mine.is_some() { newer.last().map(|r| &r.published_at) } else { Some(&latest.published_at) };
    let since = first.cloned().flatten().and_then(|d| d.get(..10).map(str::to_string)).filter(|_| state == "newer");
    Verdict { state, installed, latest: Some(plain(&latest.tag_name)), out: latest.published_at.as_deref().and_then(clock::from_digits), since }
}

/// For pages on the internet, with Windows' own certificates.
pub fn web(seconds: u64) -> ureq::Agent {
    let tls = ureq::tls::TlsConfig::builder().provider(ureq::tls::TlsProvider::NativeTls).root_certs(ureq::tls::RootCerts::PlatformVerifier).build();
    ureq::Agent::config_builder().timeout_global(Some(Duration::from_secs(seconds))).tls_config(tls).build().into()
}

fn github(api: &str, path: &str) -> Result<Value, Refusal> {
    let lost = |e: ureq::Error| Refusal::Other(format!("GitHub can’t be reached: {}.", e.to_string().trim_end_matches('.')));
    let ask = web(20).get(format!("{api}/{path}")).config().http_status_as_error(false).build();
    let mut answer = ask.header("User-Agent", "release-check").header("Accept", "application/vnd.github+json").call().map_err(lost)?;
    let number = |name: &str| answer.headers().get(name)?.to_str().ok()?.parse::<u64>().ok();
    let wait = number("retry-after").map(|s| clock::now().saturating_add(s)).or(number("x-ratelimit-reset").filter(|_| number("x-ratelimit-remaining") == Some(0)));
    let code = answer.status().as_u16();
    let text = answer.body_mut().with_config().limit(20 << 20).read_to_string().map_err(lost)?;
    match code {
        200..=299 => serde_json::from_str(&text).map_err(|e| Refusal::Other(format!("GitHub’s answer can’t be read: {e}"))),
        // Without a time, GitHub asks to wait a minute.
        403 | 429 if wait.is_some() || text.contains("rate limit") => Err(limit(wait.unwrap_or(clock::now() + 60))),
        _ => Err(Refusal::Other(format!("GitHub answered with error {code}."))),
    }
}

/// GitHub counts by the hour, so a later time only means that this PC's clock is wrong.
fn limit(until: u64) -> Refusal {
    let now = clock::now();
    Refusal::Limit(until.clamp(now, now + 3600))
}

/// Whether there are questions left this hour. This one is free.
fn questions_left(api: &str) -> Result<(), Refusal> {
    let answer = github(api, "rate_limit")?;
    let core = &answer["resources"]["core"];
    match (core["remaining"].as_u64(), core["reset"].as_u64()) {
        (Some(0), Some(reset)) => Err(limit(reset)),
        _ => Ok(()),
    }
}

/// PS5SX2's tags count builds, like "vk-285-355". The version is in the release's name.
fn by_name(r: &mut Release) {
    let version = r.name.as_deref().filter(|_| r.tag_name.starts_with("vk-")).and_then(|n| after(n, "PS5SX2 "));
    if let Some(version) = version {
        r.tag_name = version;
    }
}

fn releases(api: &str, t: &Tool) -> Result<Vec<Release>, Refusal> {
    let answer = github(api, &format!("repos/{}/releases?per_page=30", t.repo))?;
    let mut all: Vec<Release> = serde_json::from_value(answer).map_err(|e| Refusal::Other(format!("GitHub’s answer can’t be read: {e}")))?;
    all.iter_mut().for_each(by_name);
    if !matches!(t.source, Source::Program(_)) {
        all.iter_mut().for_each(|r| r.assets.clear());
    }
    Ok(all)
}

/// Open reports about anything newer than what is installed. GitHub allows ten searches a minute.
fn reports(api: &str, repo: &str, firmware: &str, since: &str) -> Result<Reports, Refusal> {
    let found = github(api, &format!("search/issues?q=repo:{repo}+is:issue+is:open+%22{firmware}%22+created:%3E%3D{since}&sort=created&per_page=3"))?;
    let list: Vec<Report> = found["items"].as_array().into_iter().flatten().filter_map(|i| {
        let url = i["html_url"].as_str().filter(|u| u.starts_with("https://github.com/"))?;
        let (title, most) = (i["title"].as_str()?, 120);
        let cut = if title.chars().count() > most { "…" } else { "" };
        Some(Report { title: format!("{}{cut}", title.chars().take(most).collect::<String>().trim_end()), url: url.into() })
    }).collect();
    let more = found["total_count"].as_u64().unwrap_or(0).saturating_sub(list.len() as u64);
    Ok(Reports { time: clock::now(), since: since.into(), firmware: firmware.into(), list, more })
}

pub fn sha256(bytes: &[u8]) -> Option<String> {
    let mut sum = [0u8; 32];
    let size = bytes.len().try_into().ok()?;
    let status = unsafe { BCryptHash(BCRYPT_SHA256_ALG_HANDLE, null(), 0, bytes.as_ptr(), size, sum.as_mut_ptr(), 32) };
    (status == 0).then(|| format!("sha256:{}", sum.iter().map(|b| format!("{b:02x}")).collect::<String>()))
}

/// The end of a file on the PS5; logs name the version at each start, so the last one counts.
pub fn end(ftp: &mut Ftp, path: &str) -> Option<Vec<u8>> {
    let (folder, name) = path.rsplit_once('/')?;
    let size = ftp.list(folder).ok()??.iter().find(|i| i.name == name)?.size;
    ftp.end_of(path, size, 6 << 20).ok()
}

fn from_payloads(list: &Value, id: &str) -> Option<String> {
    let file = |p: &Value| p["filename"].as_str().unwrap_or_default().to_string();
    let items = list["items"].as_array()?;
    let item = items.iter().find(|p| p["id"] == id).or_else(|| items.iter().find(|p| ps5::key(&file(p)) == id))?;
    // A program that was uploaded has its version only in its name: "garlic-savemgr_v2.0.21.elf".
    let version = item["version"].as_str().map(str::to_string).or_else(|| {
        let file = file(item);
        let rest = file.get(id.len()..)?.to_lowercase();
        Some(rest.trim_end_matches(".elf").trim_end_matches(".bin").to_string())
    });
    version.map(|v| plain(&v)).filter(|v| !v.is_empty())
}

/// `file` keeps what GitHub said, for when it can't be asked.
pub fn check(host: &str, file: &Path) -> Check {
    let payloads = ps5::payload_list(host).unwrap_or_default();
    let mut ftp = Ftp::open(host).ok();
    let ps5 = ftp.is_some();
    let mut text = |path: &str| ftp.as_mut().and_then(|f| end(f, path));
    let firmware = text("/data/nexHEN/logs/bootstrapper.txt")
        .and_then(|b| after(&String::from_utf8_lossy(&b), "Firmware "))
        .filter(|v| v.chars().all(|c| c.is_ascii_digit() || c == '.'))
        .unwrap_or_else(|| "14.42".into());
    let known: Vec<(Option<String>, Option<String>)> = TOOLS.iter().map(|t| match &t.source {
        Source::Payload(id) => (from_payloads(&payloads, id), None),
        Source::Manager => (payloads["self"]["running_version"].as_str().map(plain), None),
        Source::Text(path, words) => (text(path).and_then(|b| after(&String::from_utf8_lossy(&b), words)), None),
        Source::Program(path) => (None, text(path).and_then(|b| sha256(&b))),
    }).collect();
    Check { ps5, ..compare(GITHUB, firmware, known, file) }
}

/// `known` has the version and the checksum of each tool, as far as the PS5 gave them.
fn compare(api: &str, firmware: String, known: Vec<(Option<String>, Option<String>)>, file: &Path) -> Check {
    let time = clock::now();
    let mut saved: BTreeMap<String, Saved> = fs::read(file).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    let (mut until, problem) = match questions_left(api) {
        Ok(()) => (None, String::new()),
        Err(Refusal::Limit(t)) => (Some(t), String::new()),
        Err(Refusal::Other(e)) => (None, e),
    };
    let api = (until.is_none() && problem.is_empty()).then_some(api);
    let answers: Vec<_> = thread::scope(|s| {
        let all: Vec<_> = TOOLS.iter().zip(known).map(|(t, (version, program))| {
            let (firmware, old) = (&firmware, saved.get(t.repo).cloned());
            s.spawn(move || row(api, t, version, program, firmware, old))
        }).collect();
        all.into_iter().map(|r| r.join().ok()).collect()
    });
    let mut rows = vec![];
    for (t, answer) in TOOLS.iter().zip(answers) {
        let Some((row, now, limit)) = answer else { continue };
        until = until.max(limit);
        saved.extend(now.map(|s| (t.repo.to_string(), s)));
        rows.push(row);
    }
    if api.is_some() {
        // Without the file, only the next check without GitHub has less to show.
        let _ = config::write(file, &saved);
    }
    Check { time, until, problem, firmware, ps5: false, rows }
}

/// Without `api`, or if GitHub refuses, `old` counts. Also returns what to keep, and when GitHub answers again if it's too much.
fn row(api: Option<&str>, t: &Tool, version: Option<String>, program: Option<String>, firmware: &str, old: Option<Saved>) -> (Row, Option<Saved>, Option<u64>) {
    let (mut until, mut error) = (None, String::new());
    let old_reports = old.as_ref().and_then(|s| s.reports.clone());
    let mut saved = match api.map(|api| releases(api, t)) {
        Some(Ok(releases)) => Some(Saved { time: clock::now(), releases, reports: None }),
        Some(Err(Refusal::Limit(t))) => {
            until = Some(t);
            old
        }
        Some(Err(Refusal::Other(e))) => {
            error = e;
            old
        }
        None => old,
    };
    let v = judge(version, program.as_deref(), saved.as_ref().map(|s| s.releases.clone()).unwrap_or_default());
    let found = v.since.as_ref().and_then(|day| {
        let kept = old_reports.clone().filter(|r| r.since == *day && r.firmware == firmware);
        match api.map(|api| reports(api, t.repo, firmware, day)) {
            Some(Ok(r)) => Some(r),
            Some(Err(Refusal::Other(e))) if kept.is_none() && error.is_empty() => {
                error = format!("Problem reports couldn’t be read. {e}");
                None
            }
            _ => kept,
        }
    });
    let checked = saved.as_ref().map(|s| found.as_ref().map_or(s.time, |r| r.time.min(s.time)));
    if let Some(s) = &mut saved {
        s.reports = found.clone().or(old_reports);
    }
    let reports_read = found.is_some();
    let (reports, more) = found.map(|r| (r.list, r.more)).unwrap_or_default();
    let url = format!("https://github.com/{}/releases", t.repo);
    let row = Row { name: t.name, url, installed: v.installed, latest: v.latest, out: v.out, state: v.state, reports, more, reports_read, checked, error };
    (row, saved, until)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::sync::{atomic::{AtomicUsize, Ordering::Relaxed}, Arc};

    fn release(tag: &str, day: &str, prerelease: bool) -> Release {
        Release { tag_name: tag.into(), published_at: Some(format!("2026-12-{day}T10:00:00Z")), prerelease, ..Default::default() }
    }

    fn state(installed: &str, releases: &[(&str, &str, bool)]) -> (&'static str, Option<String>, Option<String>) {
        let v = judge(Some(installed.into()), None, releases.iter().map(|(t, d, p)| release(t, d, *p)).collect());
        (v.state, v.latest, v.since)
    }

    #[test]
    fn finds_versions_in_text() {
        assert_eq!(after("[02:15:12] ShadowMount+ v1.17beta13b exFAT/UFS", "ShadowMount+ v").as_deref(), Some("1.17beta13b"));
        assert_eq!(after("PSXS5 2.1.0 starting\nPSXS5 2.2.0 starting, root\nabout PSXS5 folders", "PSXS5 ").as_deref(), Some("2.2.0"));
        assert_eq!(after("[BUILD] PS5SX3 1.0 (a build; PS5SX3 TEST BUILD 27)", "PS5SX3 ").as_deref(), Some("1.0"));
        assert_eq!(after(r#""titleName": "ElNino eymenhuda's Fork v1.0.5""#, "Fork v").as_deref(), Some("1.0.5"));
        assert_eq!(after("host version=1.0.0-rc.5 commit=4db", "host version=").as_deref(), Some("1.0.0-rc.5"));
        assert_eq!(after("Firmware 14.42, using /user", "Firmware ").as_deref(), Some("14.42"));
        assert_eq!((after("nothing", "x"), after("PSXS5 é", "PSXS5 ")), (None, None));
        assert_eq!(after("  \"contentVersion\": \"02.620.000\",\n  \"masterVersion\": \"02.62\",", "\"masterVersion\": \"").as_deref(), Some("2.62"));
        assert_eq!((plain("v0.1.6"), plain("02.60"), plain("0")), ("0.1.6".into(), "2.60".into(), "0".into()));
        let named = |tag: &str, name: &str| {
            let mut r: Release = serde_json::from_str(&format!(r#"{{"tag_name":"{tag}","name":"{name}"}}"#)).unwrap();
            by_name(&mut r);
            r.tag_name
        };
        assert_eq!((named("vk-285-355", "PS5SX2 2.62"), named("v1.0", "PS5SX2 9")), ("2.62".into(), "v1.0".into()));
        assert!(!is_version(&named("vk-285-112", "PS5SX2 vk-285-112")));
    }

    #[test]
    fn judges_versions() {
        let text = |s: &str| Some(s.to_string());
        assert_eq!(state("2.2.0", &[("v2.2.0", "09", false), ("v2.1.1", "07", false)]), ("current", text("2.2.0"), None));
        assert_eq!(state("1.0.5", &[("elnino-v1.0.7", "27", false), ("elnino-v1.0.6", "26", false), ("elnino-v1.0.5", "25", false)]), ("newer", text("1.0.7"), text("2026-12-26")));
        assert_eq!(state("1.0.0-rc.5", &[("test-1.0.0-x", "30", false), ("v1.0.0", "29", false), ("v1.0.0-rc.5", "24", true)]), ("newer", text("1.0.0"), text("2026-12-29")));
        assert_eq!(state("2.0.8-sdk-src", &[("v2.0.16", "30", false), ("android-v2.0.2", "31", false), ("v2.0.8-sdk-src", "25", false), ("v2.0.8", "19", false)]), ("newer", text("2.0.16"), text("2026-12-30")));
        // Newer than the newest finished release, and a preview that came after it.
        assert_eq!(state("1.1-rc", &[("1.1-rc", "20", true), ("1.0", "10", false)]).0, "current");
        assert_eq!(state("1.17beta13b", &[("1.7beta14a", "24", true), ("1.17beta13b", "23", false)]).0, "current");
        assert_eq!(state("2.0.0", &[("v1.9.5", "29", false), ("v2.0.0", "20", false)]), ("current", text("2.0.0"), None));
        assert_eq!(state("2.0.1", &[("v2.0.0", "20", false)]).0, "current");
        assert_eq!(state("2.2.0", &[("deps-radv-7b59ef27", "30", false), ("v2.2.0", "20", false)]), ("current", text("2.2.0"), None));
        assert_eq!(state("0.1.6", &[("v0.1.10", "29", false), ("v0.1.9", "20", false)]).1, text("0.1.10"));
        assert_eq!(state("0.9", &[("v2", "20", false), ("v1", "10", false)]), ("newer", text("2"), text("2026-12-20")));
        assert_eq!(judge(None, None, vec![release("v1", "10", false)]).state, "unknown");
        assert_eq!(judge(text("1"), None, vec![]).state, "unknown");
    }

    #[test]
    fn knows_a_program_by_its_checksum() {
        let sum = sha256(b"abc").unwrap();
        assert_eq!(sum, "sha256:ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
        let mut old = release("v0.1.6", "27", false);
        old.assets = vec![Asset { digest: None }, Asset { digest: Some(sum.clone()) }];
        let v = judge(None, Some(&sum), vec![release("v0.1.9", "30", false), old.clone()]);
        assert_eq!((v.state, v.installed.as_deref(), v.since.as_deref()), ("newer", Some("0.1.6"), Some("2026-12-30")));
        assert_eq!(judge(None, Some("sha256:other"), vec![old]).state, "unknown");
    }

    #[test]
    fn reads_payload_managers_list() {
        let list = serde_json::json!({ "items": [{ "id": "ps5upload", "version": "v14.0.10" }, { "id": "x", "version": "" }] });
        assert_eq!((from_payloads(&list, "ps5upload").as_deref(), from_payloads(&list, "x"), from_payloads(&Value::Null, "x")), (Some("14.0.10"), None, None));
        let uploaded = serde_json::json!({ "items": [{ "filename": "garlic-savemgr_v2.0.21.elf" }, { "filename": "ps5upload.elf" }] });
        assert_eq!((from_payloads(&uploaded, "garlic-savemgr").as_deref(), from_payloads(&uploaded, "ps5upload")), (Some("2.0.21"), None));
    }

    /// A pretend GitHub: `answer` gives the status, more header lines and the text for a path.
    fn pretend(answer: impl Fn(&str) -> (u16, String, String) + Send + 'static) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("http://{}", listener.local_addr().unwrap());
        thread::spawn(move || {
            for stream in listener.incoming() {
                let (mut stream, mut head) = (stream.unwrap(), vec![]);
                let mut byte = [0];
                while !head.ends_with(b"\r\n\r\n") && stream.read(&mut byte).unwrap_or(0) == 1 {
                    head.push(byte[0]);
                }
                let head = String::from_utf8(head).unwrap();
                let (code, more, text) = answer(head.split(' ').nth(1).unwrap_or_default());
                let _ = write!(stream, "HTTP/1.1 {code} x\r\n{more}Content-Length: {}\r\nConnection: close\r\n\r\n{text}", text.len());
            }
        });
        address
    }

    fn quota(left: u64, reset: u64) -> (u16, String, String) {
        (200, String::new(), format!(r#"{{"resources":{{"core":{{"limit":60,"remaining":{left},"reset":{reset}}}}}}}"#))
    }

    const V2: &str = r#"[{"tag_name":"v2.0","published_at":"2026-12-30T10:00:00Z"},{"tag_name":"v1.0","published_at":"2026-12-20T10:00:00Z"}]"#;
    const BUG: &str = r#"{"total_count":4,"items":[{"title":"Crash on 14.42","html_url":"https://github.com/a/b/issues/1"}]}"#;

    #[test]
    fn keeps_the_last_answers() {
        let folder = std::env::temp_dir().join(format!("ps5hub-updates-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        let file = folder.join("updates.json");
        let look = |api: &str, file: &Path| compare(api, "14.42".into(), vec![(Some("1.0".into()), None); TOOLS.len()], file);
        let refused = |reset: u64| (403, format!("X-RateLimit-Remaining: 0\r\nX-RateLimit-Reset: {reset}\r\n"), "API rate limit exceeded".to_string());
        let soon = clock::now() + 900;

        // Nothing is kept yet, and GitHub allows no questions: only the free one is asked.
        let asked = Arc::new(AtomicUsize::new(0));
        let count = asked.clone();
        let full = pretend(move |path| {
            count.fetch_add(1, Relaxed);
            if path == "/rate_limit" { quota(0, soon) } else { refused(soon) }
        });
        let c = look(&full, &file);
        assert_eq!((c.until, c.problem.as_str(), c.rows.len(), asked.load(Relaxed)), (Some(soon), "", TOOLS.len(), 1));
        assert!(c.rows.iter().all(|r| r.installed.as_deref() == Some("1.0") && r.latest.is_none() && r.checked.is_none() && r.error.is_empty()) && !file.exists());

        // GitHub answers.
        let good = pretend(move |path| match path {
            "/rate_limit" => quota(60, soon),
            p if p.starts_with("/search/") => (200, String::new(), BUG.into()),
            _ => (200, String::new(), V2.into()),
        });
        let c = look(&good, &file);
        assert!(c.until.is_none() && c.problem.is_empty() && file.exists());
        assert!(c.rows.iter().all(|r| r.state == "newer" && r.latest.as_deref() == Some("2.0") && r.reports.len() == 1 && r.more == 3 && r.reports_read && r.checked >= Some(c.time)));

        // Later it doesn't, or can't be reached: the same result, with its time.
        let mut saved: BTreeMap<String, Saved> = serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
        saved.values_mut().for_each(|s| s.time = 1000);
        config::write(&file, &saved).unwrap();
        let before = fs::read(&file).unwrap();
        for (api, until) in [(full.as_str(), Some(soon)), ("http://127.0.0.1:1", None)] {
            let c = look(api, &file);
            assert_eq!((c.until, c.problem.starts_with("GitHub can’t be reached")), (until, until.is_none()));
            assert!(c.rows.iter().all(|r| r.state == "newer" && r.latest.as_deref() == Some("2.0") && r.reports.len() == 1 && r.reports_read && r.checked == Some(1000) && r.error.is_empty()));
            // Another version on the PS5 counts at once; its reports aren't known.
            let c = compare(api, "14.42".into(), vec![(Some("2.0".into()), None); TOOLS.len()], &file);
            assert!(c.rows.iter().all(|r| r.state == "current" && r.reports.is_empty() && r.checked == Some(1000)));
            let c = compare(api, "14.00".into(), vec![(Some("1.0".into()), None); TOOLS.len()], &file);
            assert!(c.rows.iter().all(|r| r.state == "newer" && !r.reports_read && r.error.is_empty()));
        }
        assert_eq!(fs::read(&file).unwrap(), before);

        // The last question of the hour is used up halfway, searches are refused too, and one page fails.
        let half = pretend(move |path| match path {
            "/rate_limit" => quota(3, soon),
            p if p.contains("ItsJokerZz") => (200, String::new(), V2.replace("v2.0", "v3.0")),
            p if p.contains("SynoPiia") => (502, String::new(), "no".into()),
            p if p.starts_with("/search/") => (429, "Retry-After: 30\r\n".into(), "slow down".into()),
            _ => refused(soon),
        });
        let c = look(&half, &file);
        let row = |repo: &str| c.rows.iter().find(|r| r.url.contains(repo)).unwrap();
        assert_eq!((c.until, c.problem.as_str()), (Some(soon), ""));
        assert!(row("ItsJokerZz").latest.as_deref() == Some("3.0") && row("ItsJokerZz").reports_read);
        assert!(row("SynoPiia").error == "GitHub answered with error 502." && row("SynoPiia").latest.as_deref() == Some("2.0") && row("SynoPiia").checked == Some(1000));
        assert!(row("phantomptr").error.is_empty() && row("phantomptr").latest.as_deref() == Some("2.0") && row("phantomptr").checked == Some(1000));
        let saved: BTreeMap<String, Saved> = serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
        assert!(saved["ItsJokerZz/nexHEN"].time > 1000 && saved["phantomptr/ps5upload"].time == 1000 && saved.len() == TOOLS.len());

        // A damaged file counts as none, and a refusal that has nothing to do with the limit is told.
        fs::write(&file, "{half").unwrap();
        let closed = pretend(move |path| if path == "/rate_limit" { quota(60, soon) } else { (403, String::new(), "Repository access blocked".into()) });
        let c = look(&closed, &file);
        assert!(c.until.is_none() && c.rows.iter().all(|r| r.error == "GitHub answered with error 403." && r.latest.is_none()));
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn limits_end_within_an_hour() {
        let now = clock::now();
        for (given, least, most) in [(now + 60, now + 60, now + 60), (now + 90_000, now + 3600, now + 3602), (5, now, now + 2)] {
            assert!(matches!(limit(given), Refusal::Limit(t) if (least..=most).contains(&t)));
        }
    }

    /// cargo test -- --ignored --nocapture real_check
    #[test]
    #[ignore = "asks the real PS5 and GitHub"]
    fn real_check() {
        let file = std::env::temp_dir().join("ps5hub-real-updates.json");
        let _ = fs::remove_file(&file);
        let check = check(&crate::ftp::tests::real_host(), &file);
        println!("{}", serde_json::to_string_pretty(&check).unwrap());
        assert!(check.ps5 && check.until.is_none() && check.problem.is_empty() && check.rows.iter().all(|r| r.installed.is_some() && r.error.is_empty()));
        fs::remove_file(file).unwrap();
    }
}
