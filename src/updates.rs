//! Compares the PS5's tools with their newest releases on GitHub. It never installs anything.
use crate::ftp::Ftp;
use crate::{clock, ps5};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::time::Duration;
use std::{ptr::null, thread};
use windows_sys::Win32::Security::Cryptography::{BCryptHash, BCRYPT_SHA256_ALG_HANDLE};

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

const TOOLS: [Tool; 11] = [
    tool("kstuff", "Fenix46/kstuff-ng-14.xx", Source::Program("/data/nexHEN/assets/services/kstuff.elf")),
    tool("nexHEN", "ItsJokerZz/nexHEN", Source::Text("/data/nexHEN/logs/shellui.txt", "[ShellUI] v")),
    tool("ElNino autoloader", "eymenhuda/elnino-autoloader", Source::Text("/user/app/ELNA00001/sce_sys/param.json", "Fork v")),
    tool("Payload Manager", "itsPLK/ps5-payload-manager", Source::Manager),
    tool("ShadowMountPlus", "drakmor/ShadowMountPlus", Source::Text("/data/shadowmount/debug.log", "ShadowMount+ v")),
    tool("ProsperoSunshine", "Darkatek7/ProsperoSunshine", Source::Text("/data/prosperosunshine/host_diag.log", "host version=")),
    tool("PSXS5 (PS1)", "SynoPiia/PSXS5", Source::Text("/data/PSXS5/logs/psxs5.log", "PSXS5 ")),
    tool("PS5SX3 (PS3)", "Swordpdf/PS5SX3", Source::Text("/data/homebrew/PPSA99303/rpcs3/logs/boot.log", "PS5SX3 ")),
    tool("File Manager", "owendswang/ps5-web-file-manager", Source::Payload("ps5-web-file-manager")),
    tool("Save Manager", "earthonion/garlic-savemgr", Source::Payload("garlic-savemgr")),
    tool("ps5upload", "phantomptr/ps5upload", Source::Payload("ps5upload")),
];

#[derive(Deserialize, Clone, Default)]
struct Release {
    tag_name: String,
    published_at: Option<String>,
    #[serde(default)]
    prerelease: bool,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    assets: Vec<Asset>,
}

#[derive(Deserialize, Clone, Default)]
struct Asset {
    digest: Option<String>,
}

#[derive(Serialize)]
pub struct Report {
    title: String,
    url: String,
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
    error: String,
}

#[derive(Serialize)]
pub struct Check {
    firmware: String,
    /// False if the PS5 didn't answer, so only the newest versions are known.
    ps5: bool,
    rows: Vec<Row>,
}

/// "v2.0.8-sdk-src", "elnino-v1.0.5" and "1.0.5 (x)" without what isn't the version.
fn plain(version: &str) -> String {
    version.trim_start_matches(|c: char| !c.is_ascii_digit()).split([' ', ',', '"', '(', ')']).next().unwrap_or_default().trim().to_lowercase()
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

fn github(path: &str) -> Result<Value, String> {
    let answer = web(20).get(format!("https://api.github.com/{path}")).header("User-Agent", "release-check").header("Accept", "application/vnd.github+json").call();
    let text = answer.and_then(|mut r| r.body_mut().with_config().limit(20 << 20).read_to_string()).map_err(|e| match e {
        ureq::Error::StatusCode(403 | 429) => "GitHub allows only so many checks an hour. Try again later.".to_string(),
        ureq::Error::StatusCode(code) => format!("GitHub answered with error {code}."),
        e => format!("GitHub can’t be reached: {e}"),
    })?;
    serde_json::from_str(&text).map_err(|e| e.to_string())
}

/// Open reports about anything newer than what is installed. GitHub allows ten searches a minute.
fn reports(repo: &str, firmware: &str, since: &str) -> Result<(Vec<Report>, u64), String> {
    let found = github(&format!("search/issues?q=repo:{repo}+is:issue+is:open+%22{firmware}%22+created:%3E%3D{since}&sort=created&per_page=3"))?;
    let list: Vec<Report> = found["items"].as_array().into_iter().flatten().filter_map(|i| {
        let url = i["html_url"].as_str().filter(|u| u.starts_with("https://github.com/"))?;
        let (title, most) = (i["title"].as_str()?, 120);
        let cut = if title.chars().count() > most { "…" } else { "" };
        Some(Report { title: format!("{}{cut}", title.chars().take(most).collect::<String>().trim_end()), url: url.into() })
    }).collect();
    let more = found["total_count"].as_u64().unwrap_or(0).saturating_sub(list.len() as u64);
    Ok((list, more))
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

pub fn check(host: &str) -> Check {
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
    let rows = thread::scope(|s| {
        let all: Vec<_> = TOOLS.iter().zip(known).map(|(t, (version, program))| {
            let firmware = &firmware;
            s.spawn(move || row(t, version, program, firmware))
        }).collect();
        all.into_iter().filter_map(|r| r.join().ok()).collect()
    });
    Check { firmware, ps5, rows }
}

fn row(t: &Tool, version: Option<String>, program: Option<String>, firmware: &str) -> Row {
    let url = format!("https://github.com/{}/releases", t.repo);
    let releases = github(&format!("repos/{}/releases?per_page=30", t.repo)).and_then(|v| serde_json::from_value(v).map_err(|e| e.to_string()));
    let (releases, mut error) = match releases {
        Ok(r) => (r, String::new()),
        Err(e) => (vec![], e),
    };
    let v = judge(version, program.as_deref(), releases);
    let (reports, more) = match &v.since {
        Some(day) => reports(t.repo, firmware, day).unwrap_or_else(|e| {
            error = format!("Problem reports couldn’t be read. {e}");
            (vec![], 0)
        }),
        None => (vec![], 0),
    };
    Row { name: t.name, url, installed: v.installed, latest: v.latest, out: v.out, state: v.state, reports, more, error }
}

#[cfg(test)]
mod tests {
    use super::*;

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

    /// cargo test -- --ignored --nocapture real_check
    #[test]
    #[ignore = "asks the real PS5 and GitHub"]
    fn real_check() {
        let check = check(&crate::ftp::tests::real_host());
        println!("{}", serde_json::to_string_pretty(&check).unwrap());
        assert!(check.ps5 && check.rows.iter().all(|r| r.installed.is_some() && r.error.is_empty()));
    }
}
