//! Sets a PS5 up for the hub: adds the missing tools to Payload Manager, lets them start by themselves in an order that
//! works, and gives nexHEN the kstuff that system software 14.xx needs. What is on the PS5 already stays as it is.
use crate::ftp::Ftp;
use crate::jobs::{Compare, Progress, STOPPED};
use crate::ps5::{self, Stored};
use crate::updates;
use serde::{Deserialize, Serialize};
use std::io::Read;
use std::thread::sleep;
use std::time::Duration;

/// The list that Payload Manager can read too. A build for a fork or a test can use another one.
const LIST: &str = match option_env!("PS5_HUB_LIST") {
    Some(url) => url,
    None => "https://raw.githubusercontent.com/Bueskyting/PS5-Hub/main/payloads.json",
};
/// nexHEN starts the kstuff.elf in this folder instead of its own one.
const SERVICES: &str = "/data/nexHEN/assets/services";
const KSTUFF: &str = "kstuff-14xx";
const LOG: &str = "/data/nexHEN/logs/bootstrapper.txt";
/// The same from the start before, which nexHEN keeps.
const LOG_BEFORE: &str = "/data/nexHEN/logs/previous/bootstrapper.txt";
/// nexHEN stops these when it starts: how their processes' names begin, and what they are called.
const OTHER_HENS: [(&str, &str); 2] = [("etaHEN", "etaHEN"), ("onion_", "onionHEN")];

struct Tool {
    /// Its name in the list, and in Payload Manager.
    id: &'static str,
    /// What its own releases call it, if that is something else.
    also: &'static str,
    name: &'static str,
    /// For those that start by themselves: the pause before, in milliseconds. nexHEN needs up to 19 seconds.
    pause: Option<u32>,
}

/// Those that start by themselves come in the order in which they start.
const TOOLS: [Tool; 6] = [
    Tool { id: "nexhen", also: "", name: "nexHEN", pause: Some(0) },
    Tool { id: "shadowmountplus", also: "", name: "ShadowMountPlus", pause: Some(20_000) },
    Tool { id: "ps5-web-file-manager", also: "web-file-mgr", name: "File Manager", pause: Some(10_000) },
    Tool { id: "garlic-savemgr", also: "", name: "Save Manager", pause: Some(10_000) },
    Tool { id: "gta6-trainer", also: "", name: "GTA 6 Trainer", pause: None },
    Tool { id: "controller-battery", also: "", name: "Controller Battery", pause: None },
];

impl Tool {
    fn is(&self, key: &str) -> bool {
        key == self.id || !self.also.is_empty() && key == self.also
    }

    fn of<'a>(&self, stored: &'a [Stored]) -> Option<&'a Stored> {
        stored.iter().find(|s| s.id == self.id || self.is(&ps5::key(&s.file)))
    }
}

/// Programs that must not start next to nexHEN, because it brings its own or takes their place.
fn clashes(key: &str) -> bool {
    matches!(key, "elfldr" | "ftpsrv") || is_kstuff(key) || is_hen(key)
}

fn is_kstuff(key: &str) -> bool {
    key.contains("kstuff")
}

fn is_hen(key: &str) -> bool {
    ["etahen", "onionhen", "pizza-hen", "pizzahen"].iter().any(|h| key.starts_with(h))
}

#[derive(Deserialize, Clone)]
pub struct Item {
    id: String,
    filename: String,
    url: String,
    checksum: String,
}

/// The way to a PS5. Tests put stand-ins here.
#[derive(Clone, Copy)]
pub struct Ps5<'a> {
    pub host: &'a str,
    pub manager: u16,
    pub ftp: &'a dyn Fn() -> Result<Ftp, String>,
    /// Reads a page or a file from the internet.
    pub web: &'a dyn Fn(&str, &mut Progress) -> Result<Vec<u8>, String>,
    /// Between two looks at something that is still starting.
    pub pause: Duration,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Step {
    id: &'static str,
    /// "done", "todo", "now", "ask" for something the player decides, or "bad".
    state: &'static str,
    text: String,
}

fn step(id: &'static str, state: &'static str, text: impl Into<String>) -> Step {
    Step { id, state, text: text.into() }
}

const OFFLINE: &str = "Payload Manager doesn’t answer. Turn on homebrew on the PS5, open Payload Manager there, and check the PS5’s address in Settings.";

fn names(tools: &[&Tool]) -> String {
    tools.iter().map(|t| t.name).collect::<Vec<_>>().join(", ")
}

fn missing(stored: &[Stored]) -> Vec<&'static Tool> {
    TOOLS.iter().filter(|t| t.of(stored).is_none()).collect()
}

/// The programs in a start order, without the pauses: what each one is, and how the order calls it.
fn entries<'a>(list: &'a str, stored: &[Stored]) -> Vec<(String, &'a str)> {
    let programs = list.split(',').map(str::trim).filter(|e| !e.is_empty() && !e.starts_with('!'));
    programs.map(|e| {
        let known = stored.iter().find(|s| s.slot == e || s.path == e);
        let key = known.map_or_else(|| ps5::key(e.rsplit('/').next().unwrap_or(e)), |s| ps5::key(&s.file));
        // One from a list is known by its id, whatever its file is called.
        (known.and_then(|s| TOOLS.iter().find(|t| t.id == s.id)).map_or(key, |t| t.id.to_string()), e)
    }).collect()
}

#[derive(Debug, PartialEq)]
enum Order {
    Empty,
    Right,
    /// Right, but Payload Manager doesn't use it.
    Off,
    /// The player's own one.
    Own(Vec<String>),
}

/// `keep`: the kstuff that runs now comes from somewhere else, perhaps from this very order, so it may start before nexHEN.
fn order(on: bool, list: &str, stored: &[Stored], keep: bool) -> Order {
    let entries = entries(list, stored);
    if entries.is_empty() {
        return Order::Empty;
    }
    let at: Vec<Option<usize>> = TOOLS.iter().filter(|t| t.pause.is_some()).map(|t| entries.iter().position(|(key, _)| t.is(key))).collect();
    // nexHEN has to come first; the others can be in any order.
    let right = at.iter().all(Option::is_some) && at.iter().all(|i| *i >= at[0]);
    let clash = entries.iter().enumerate().any(|(i, (key, _))| clashes(key) && !(keep && is_kstuff(key) && Some(i) < at[0]));
    match (right && !clash, on) {
        (true, true) => Order::Right,
        (true, false) => Order::Off,
        _ => Order::Own(entries.into_iter().map(|(key, _)| TOOLS.iter().find(|t| t.is(&key)).map_or(key, |t| t.name.to_string())).collect()),
    }
}

/// The suggested start order, then what else was in the old one, and what had to be left out.
fn suggested(list: &str, stored: &[Stored], keep: bool) -> (String, Vec<String>) {
    let (mut new, mut out) = (Vec::<String>::new(), vec![]);
    let mut add = |program: &str, pause: u32| {
        new.extend((!new.is_empty()).then(|| format!("!{}", pause.max(10_000))));
        new.push(program.to_string());
    };
    let old = entries(list, stored);
    for (_, entry) in old.iter().filter(|(key, _)| keep && is_kstuff(key)) {
        add(entry, 0);
    }
    for tool in &TOOLS {
        if let (Some(pause), Some(program)) = (tool.pause, tool.of(stored)) {
            add(&program.slot, pause);
        }
    }
    for (key, entry) in old {
        if clashes(&key) {
            if !(keep && is_kstuff(&key)) {
                out.push(key);
            }
        } else if !TOOLS.iter().any(|t| t.is(&key) && t.pause.is_some()) {
            add(entry, 0);
        }
    }
    (new.join(","), out)
}

fn order_step(on: bool, list: &str, stored: &[Stored], keep: bool) -> Step {
    match order(on, list, stored, keep) {
        Order::Empty => step("order", "todo", "Nothing starts by itself yet."),
        Order::Right => step("order", "done", "nexHEN and the tools start by themselves, in the right order."),
        Order::Off => step("order", "ask", "The order is right, but autoload is switched off in Payload Manager."),
        Order::Own(names) => {
            let out = suggested(list, stored, keep).1;
            let out = if out.is_empty() { String::new() } else { format!(", without {}: that doesn’t go together with nexHEN", out.join(" and ")) };
            step("order", "ask", format!("The PS5 has its own start order: {}. With the suggested one, nexHEN and the tools start first and the rest follows{out}.", names.join(", ")))
        }
    }
}

/// The last line in nexHEN's log about its own kstuff: the PS5's system software, and what nexHEN did about it.
fn firmware(log: &str) -> Option<(String, &str)> {
    let rest = log.lines().rev().find_map(|l| l.split_once("Firmware ").filter(|(_, r)| r.starts_with(|c: char| c.is_ascii_digit())))?.1;
    let end = rest.find(|c: char| !c.is_ascii_digit() && c != '.').unwrap_or(rest.len());
    Some((rest[..end].to_string(), &rest[end..]))
}

/// Whether the kstuff in the tool list is made for this system software: 14.00 to 14.42.
fn in_range(version: &str) -> bool {
    version.split_once('.').is_some_and(|(major, minor)| major == "14" && minor.len() == 2 && minor <= "42")
}

/// What to do about kstuff, and whether the one that runs now comes from somewhere else, so that a new start order must
/// not lose it. None while nexHEN hasn't got that far.
fn kstuff(ps5: &Ps5, ftp: &mut Ftp, own: Option<&str>) -> Result<Option<(Step, bool)>, String> {
    let done = |text: String| Ok(Some((step("kstuff", "done", text), false)));
    if ftp.list(SERVICES)?.unwrap_or_default().iter().any(|i| i.name == "kstuff.elf") {
        return done("In place. Its version stays as it is.".into());
    }
    let mut read = |path| updates::end(ftp, path).map(|log| String::from_utf8_lossy(&log).into_owned());
    let Some(mut log) = read(LOG) else { return Ok(None) };
    if firmware(&log).is_none() && log.contains("handled by an earlier load") {
        log = read(LOG_BEFORE).unwrap_or_default() + &log;
    }
    if let Some((version, did)) = firmware(&log) {
        let unknown = did.contains("not supported");
        return match own {
            _ if !unknown && (did.contains("using kstuff-ng") || !in_range(&version)) => done(format!("Not needed: nexHEN has the right one for {version}.")),
            Some(own) => done(format!("Left to your own start order, which has {own}. If homebrew apps don’t open, use the suggested order.")),
            None if in_range(&version) => Ok(Some((step("kstuff", "todo", format!("{version} needs another kstuff than the one in nexHEN.")), false))),
            None => Ok(Some((step("kstuff", "bad", format!("nexHEN has no kstuff for {version}, and PS5 Hub knows none either. Look for a newer nexHEN.")), true))),
        };
    }
    // With kstuff running already, nexHEN starts none and says nothing about it. Its daemon comes after that.
    let running = ps5::running(ps5.host, ps5.manager)?.iter().any(|n| n.starts_with("nexHEN Daemon"));
    Ok(running.then(|| (step("kstuff", "done", "Something else brought it before nexHEN started. That works, too."), true)))
}

const LATER: &str = "Checked as soon as nexHEN runs.";

/// What is there and what is missing. Changes nothing.
pub fn look(ps5: &Ps5) -> Vec<Step> {
    look_now(ps5).unwrap_or_else(|e| {
        let rest = ["tools", "nexhen", "kstuff", "order"].map(|id| step(id, "todo", ""));
        [step("manager", "bad", e)].into_iter().chain(rest).collect()
    })
}

fn look_now(ps5: &Ps5) -> Result<Vec<Step>, String> {
    let stored = ps5::stored(ps5.host, ps5.manager).map_err(offline)?;
    let (on, list) = ps5::start_order(ps5.host, ps5.manager)?;
    let missing = missing(&stored);
    let mut ftp = (ps5.ftp)().ok();
    let running = ps5::running(ps5.host, ps5.manager).unwrap_or_default();
    let own = own_kstuff(on, &list, &stored);
    let (kstuff, keep) = ftp.as_mut().and_then(|ftp| kstuff(ps5, ftp, own.as_deref()).ok()?).unwrap_or_else(|| (step("kstuff", "todo", LATER), true));
    Ok(vec![
        step("manager", "done", "It answers."),
        if missing.is_empty() { step("tools", "done", "All there.") } else { step("tools", "todo", format!("Missing: {}.", names(&missing))) },
        match (nexhen_runs(&running), ftp.is_some(), other_hen(&running)) {
            (true, true, _) => step("nexhen", "done", "It runs, and its file server answers."),
            (true, false, _) => step("nexhen", "todo", "It runs, but its file server doesn’t answer yet."),
            (_, _, Some(other)) => step("nexhen", "todo", format!("It doesn’t run. {other} runs in its place.")),
            _ => step("nexhen", "todo", "It doesn’t run yet."),
        },
        kstuff,
        order_step(on, &list, &stored, keep),
    ])
}

fn nexhen_runs(running: &[String]) -> bool {
    running.iter().any(|n| n.to_lowercase().starts_with("nexhen"))
}

fn other_hen(running: &[String]) -> Option<&'static str> {
    OTHER_HENS.iter().find(|(process, _)| running.iter().any(|n| n.starts_with(process))).map(|(_, name)| *name)
}

/// The kstuff that the player's own start order starts.
fn own_kstuff(on: bool, list: &str, stored: &[Stored]) -> Option<String> {
    entries(list, stored).into_iter().map(|(key, _)| key).find(|key| on && is_kstuff(key))
}

fn offline(error: String) -> String {
    if error.starts_with("Payload Manager") { error } else { OFFLINE.into() }
}

#[derive(Serialize, Debug, PartialEq, Default)]
pub struct Done {
    /// The PS5 has to restart before everything works.
    restart: bool,
    /// Some tools couldn't be added.
    missing: bool,
    /// Which kstuff the PS5 needs shows only after the restart.
    again: bool,
}

/// Does what is missing. An error belongs to the last step that was told. Everything done so far stays, and the next run
/// goes on from there. The start order comes last, so that it never starts less than what works now.
pub fn run(ps5: &Ps5, replace: bool, p: &mut Progress, tell: &dyn Fn(Step)) -> Result<Done, String> {
    let (host, port) = (ps5.host, ps5.manager);
    let mut items = None;
    let mut done = Done::default();

    tell(step("manager", "now", ""));
    let mut stored = ps5::stored(host, port).map_err(offline)?;
    let (on, mut list) = ps5::start_order(host, port)?;
    tell(step("manager", "done", "It answers."));

    tell(step("tools", "now", ""));
    let wanted = missing(&stored);
    let mut failed = vec![];
    for (i, tool) in wanted.iter().enumerate() {
        tell(step("tools", "now", format!("Adding {} ({} of {})…", tool.name, i + 1, wanted.len())));
        p.name(tool.name.into());
        read_items(ps5, &mut items, p)?;
        let mut add = || {
            let item = item(&items, tool.id)?;
            let program = download(ps5, item, p)?;
            p.stage("Sending", program.len() as u64);
            ps5::add_payload(host, port, &item.filename, &program)?;
            p.add(program.len() as u64)
        };
        match add() {
            // Nothing works without nexHEN. Any other tool can wait.
            Err(e) if e == STOPPED || tool.id == TOOLS[0].id => return Err(e),
            Err(e) => failed.push(format!("{}: {e}", tool.name)),
            Ok(()) => (),
        }
    }
    if !wanted.is_empty() {
        stored = ps5::stored(host, port)?;
    }
    let still = missing(&stored);
    done.missing = !still.is_empty();
    tell(if !failed.is_empty() {
        step("tools", "bad", failed.join(" "))
    } else if !still.is_empty() {
        step("tools", "bad", format!("Payload Manager took them, but doesn’t list {}. Restart Payload Manager and try again.", names(&still)))
    } else if wanted.is_empty() {
        step("tools", "done", "All there.")
    } else {
        step("tools", "done", format!("Added: {}.", names(&wanted)))
    });

    tell(step("nexhen", "now", ""));
    let running = ps5::running(host, port)?;
    if !nexhen_runs(&running) {
        if let Some(other) = other_hen(&running) {
            let listed = entries(&list, &stored).iter().any(|(key, _)| is_hen(key));
            if !(listed && replace) {
                let how = if listed { "tick “Use the suggested start order” and press the button again" } else { "restart the PS5 without it and press the button again" };
                return Err(format!("{other} is running, and nexHEN would stop it: only one of them can run. To switch to nexHEN, {how}."));
            }
        }
        tell(step("nexhen", "now", "Starting nexHEN. The PS5’s menu may reload…"));
        let path = &TOOLS[0].of(&stored).ok_or("nexHEN isn’t in Payload Manager.")?.path;
        ps5::start_on(host, port, path)?;
        done.restart = true;
    }
    p.name("nexHEN".into());
    p.stage("Waiting for its file server", 0);
    let mut ftp = wait(ps5, p, 90, &mut || (ps5.ftp)().ok())?
        .ok_or("nexHEN was started, but its file server doesn’t answer. On the PS5, open Settings > nexHEN Toolbox > Configuration > Services, turn on FTP and try again.")?;
    tell(step("nexhen", "done", "It runs, and its file server answers."));

    tell(step("kstuff", "now", ""));
    // With the suggested order, the player's own kstuff doesn't count: it gets left out.
    let own = own_kstuff(on, &list, &stored).filter(|_| !replace);
    let mut failed = None;
    let found = wait(ps5, p, 30, &mut || kstuff(ps5, &mut ftp, own.as_deref()).unwrap_or_else(|e| {
        failed = Some(e);
        None
    }))?;
    let (found, keep) = found.ok_or_else(|| failed.unwrap_or_else(|| "nexHEN’s log doesn’t say yet which kstuff the PS5 needs. Wait a minute and try again.".into()))?;
    match found.state {
        "bad" => return Err(found.text),
        "todo" => {
            tell(step("kstuff", "now", "Adding it…"));
            p.name("kstuff".into());
            read_items(ps5, &mut items, p)?;
            let program = download(ps5, item(&items, KSTUFF)?, p)?;
            // A connection that has waited for the download may be closed by now.
            place(&mut (ps5.ftp)()?, &program, p)?;
            done.restart = true;
            tell(step("kstuff", "done", "Added for 14.xx, and read back to check it."));
        }
        _ => tell(found),
    }

    tell(step("order", "now", ""));
    let found = order(on, &list, &stored, keep);
    if TOOLS.iter().any(|t| t.pause.is_some() && t.of(&stored).is_none()) {
        tell(step("order", "todo", "Comes once all tools are there."));
    } else if found == Order::Empty || replace && found != Order::Right {
        let (new, out) = suggested(&list, &stored, keep);
        ps5::set_start_order(host, port, &new)?;
        list = new;
        done.restart = true;
        let out = if out.is_empty() { String::new() } else { format!(" Left out: {}.", out.join(", ")) };
        tell(step("order", "done", format!("Set. From the next start on, nexHEN and the tools start by themselves.{out}")));
    } else {
        tell(order_step(on, &list, &stored, keep));
    }
    done.again = done.restart && keep && own_kstuff(true, &list, &stored).is_none();
    Ok(done)
}

/// Looks again and again, for about `seconds`, until there is an answer.
fn wait<T>(ps5: &Ps5, p: &mut Progress, seconds: u32, look: &mut dyn FnMut() -> Option<T>) -> Result<Option<T>, String> {
    for _ in 0..seconds / 2 {
        if let Some(found) = look() {
            return Ok(Some(found));
        }
        p.add(0)?;
        sleep(ps5.pause);
    }
    Ok(None)
}

/// Gets the tool list, which happens only when something is needed from it.
fn read_items(ps5: &Ps5, items: &mut Option<Vec<Item>>, p: &mut Progress) -> Result<(), String> {
    if items.is_none() {
        *items = Some(read_list(&(ps5.web)(LIST, p)?)?);
    }
    Ok(())
}

fn item<'a>(items: &'a Option<Vec<Item>>, id: &str) -> Result<&'a Item, String> {
    items.iter().flatten().find(|i| i.id == id).ok_or_else(|| format!("The tool list has no usable entry for {id}. Get the newest PS5 Hub, or try again tomorrow."))
}

/// Keeps only entries that lead to GitHub, have a checksum and a plain file name.
fn read_list(text: &[u8]) -> Result<Vec<Item>, String> {
    let list: serde_json::Value = serde_json::from_slice(text).map_err(|e| format!("The tool list can’t be read: {e}"))?;
    let good = |i: &Item| {
        i.url.starts_with("https://github.com/")
            && i.checksum.len() == 64
            && i.checksum.bytes().all(|b| b.is_ascii_hexdigit())
            && i.filename.ends_with(".elf")
            && !i.filename.starts_with('.')
            && i.filename.bytes().all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
    };
    Ok(list["payloads"].as_array().into_iter().flatten().filter_map(|i| serde_json::from_value(i.clone()).ok()).filter(good).collect())
}

fn download(ps5: &Ps5, item: &Item, p: &mut Progress) -> Result<Vec<u8>, String> {
    let program = (ps5.web)(&item.url, p)?;
    if updates::sha256(&program) != Some(format!("sha256:{}", item.checksum.to_lowercase())) {
        return Err(format!("{} from GitHub isn’t the file that the tool list describes, so it wasn’t used. Try again tomorrow.", item.filename));
    }
    Ok(program)
}

/// Puts kstuff where nexHEN looks for it, once the copy has been read back from the PS5.
fn place(ftp: &mut Ftp, program: &[u8], p: &mut Progress) -> Result<(), String> {
    let (part, all) = (format!("{SERVICES}/kstuff.part"), program.len() as u64);
    ftp.make_folder(SERVICES)?;
    p.stage("Sending", all);
    ftp.put(&part, &mut &program[..], &mut |n| p.add(n))?;
    p.stage("Checking", all);
    let mut compare = Compare::with(program);
    ftp.get(&part, 0, &mut compare, &mut |n| p.add(n))?;
    if !compare.same() {
        let _ = ftp.delete_file(&part);
        return Err("The copy on the PS5 doesn’t match, so it wasn’t used. Try again.".into());
    }
    ftp.rename(&part, &format!("{SERVICES}/kstuff.elf"))
}

/// Reads from the internet, at most 64 MB.
pub fn web(url: &str, p: &mut Progress) -> Result<Vec<u8>, String> {
    let mut answer = updates::web(180).get(url).header("User-Agent", "release-check").call().map_err(|e| match e {
        ureq::Error::StatusCode(code) => format!("GitHub answered with error {code}. Try again later."),
        e => format!("This PC can’t reach GitHub: {e}"),
    })?;
    p.stage("Downloading", answer.body().content_length().unwrap_or(0));
    let (mut all, mut block) = (vec![], vec![0; 64 << 10]);
    let mut from = answer.body_mut().with_config().limit(64 << 20).reader();
    loop {
        let n = from.read(&mut block).map_err(|e| format!("The download broke off: {e}"))?;
        if n == 0 {
            return Ok(all);
        }
        all.extend_from_slice(&block[..n]);
        p.add(n as u64)?;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ftp::tests::{folder, open_test, server};
    use crate::jobs::tests::{quiet, stopped};
    use serde_json::{json, Value};
    use std::cell::RefCell;
    use std::io::{BufRead, BufReader, Write};
    use std::net::TcpListener;
    use std::path::Path;
    use std::sync::{Arc, Mutex};

    /// What the stand-in for Payload Manager knows.
    #[derive(Default)]
    struct Manager {
        items: Vec<Value>,
        on: bool,
        order: String,
        processes: Vec<&'static str>,
        started: Vec<String>,
        sent: Vec<Vec<u8>>,
    }

    impl Manager {
        fn add(&mut self, slot: &str, file: &str) {
            self.items.push(json!({ "slot": slot, "filename": file, "path": format!("/data/pldmgr/payloads/{slot}/{file}") }));
        }

        fn answer(&mut self, line: &str, body: Vec<u8>) -> Option<String> {
            let (method, path) = line.split_once(' ')?;
            let path = path.split(' ').next()?;
            Some(match (method, path) {
                ("GET", "/list_payloads") => json!({ "items": self.items }).to_string(),
                ("GET", "/get_config") => json!({ "AUTOLOAD_ENABLED": self.on, "AUTOLOAD_LIST": self.order }).to_string(),
                ("GET", "/processes_list") => json!({ "processes": self.processes.iter().map(|n| json!({ "name": n })).collect::<Vec<_>>() }).to_string(),
                ("POST", "/set_config") => {
                    let new: Value = serde_json::from_slice(&body).ok()?;
                    self.on = new["AUTOLOAD_ENABLED"].as_bool()?;
                    self.order = new["AUTOLOAD_LIST"].as_str()?.into();
                    "OK".into()
                }
                ("POST", _) if path.starts_with("/manage:upload?") => {
                    let file = path.split_once("filename=")?.1.strip_suffix("&mode=new")?;
                    let slot = format!("local/{}", ps5::key(file));
                    if self.items.iter().any(|i| i["slot"] == slot) {
                        return None;
                    }
                    self.add(&slot, file);
                    self.sent.push(body);
                    "OK".into()
                }
                ("POST", _) => {
                    self.started.push(path.strip_prefix("/loadpayload:")?.into());
                    self.processes.push("nexHEN Daemon");
                    "OK".into()
                }
                _ => return None,
            })
        }
    }

    fn serve(manager: Arc<Mutex<Manager>>) -> u16 {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let mut stream = BufReader::new(stream.unwrap());
                let (mut head, mut body) = (String::new(), vec![]);
                while !head.ends_with("\r\n\r\n") && stream.read_line(&mut head).unwrap() > 0 {}
                let lower = head.to_lowercase();
                if let Some(size) = lower.split("content-length: ").nth(1).and_then(|s| s.lines().next()?.parse().ok()) {
                    body.resize(size, 0);
                    stream.read_exact(&mut body).unwrap();
                }
                // Without this header, the real one refuses everything that changes something.
                let good = lower.contains("x-pldmgr-request: 1");
                let answer = good.then(|| manager.lock().unwrap().answer(&head, body)).flatten();
                let (code, text) = answer.map_or(("500 Error", String::new()), |t| ("200 OK", t));
                write!(stream.get_mut(), "HTTP/1.1 {code}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{text}", text.len()).unwrap();
            }
        });
        port
    }

    fn program(id: &str) -> Vec<u8> {
        id.repeat(9000).into_bytes()
    }

    /// The internet: the list, and for each entry a file.
    fn page(url: &str) -> Result<Vec<u8>, String> {
        if url != LIST {
            return Ok(program(url.rsplit('/').next().unwrap()));
        }
        let all = TOOLS.iter().map(|t| (t.id, format!("{}_v1.5.elf", t.id))).chain([(KSTUFF, "kstuff.elf".to_string())]);
        let items: Vec<Value> = all.map(|(id, file)| {
            let sum = updates::sha256(&program(id)).unwrap();
            json!({ "id": id, "filename": file, "url": format!("https://github.com/x/{id}"), "checksum": sum.trim_start_matches("sha256:") })
        }).collect();
        Ok(json!({ "name": "x", "payloads": items }).to_string().into_bytes())
    }

    struct Ran {
        result: Result<Done, String>,
        steps: Vec<Step>,
        asked: Vec<String>,
    }

    impl Ran {
        fn last(&self, id: &str) -> &Step {
            self.steps.iter().rfind(|s| s.id == id).unwrap()
        }
    }

    fn go(manager: &Arc<Mutex<Manager>>, root: &Path, replace: bool) -> Ran {
        let (port, files) = (serve(manager.clone()), server(root));
        let (steps, asked) = (RefCell::new(vec![]), RefCell::new(vec![]));
        let result = run(&Ps5 {
            host: "127.0.0.1", manager: port, ftp: &|| Ok(open_test(files)), pause: Duration::ZERO,
            web: &|url, _| { asked.borrow_mut().push(url.to_string()); page(url) },
        }, replace, &mut quiet(), &|s| steps.borrow_mut().push(s));
        Ran { result, steps: steps.into_inner(), asked: asked.into_inner() }
    }

    fn view(manager: &Arc<Mutex<Manager>>, root: &Path) -> Vec<(&'static str, &'static str)> {
        let (port, files) = (serve(manager.clone()), server(root));
        look(&Ps5 { host: "127.0.0.1", manager: port, ftp: &|| Ok(open_test(files)), pause: Duration::ZERO, web: &|_, _| panic!("looking needs no internet") })
            .into_iter().map(|s| (s.id, s.state)).collect()
    }

    /// A PS5 on which nexHEN has written its log.
    fn disk(name: &str, line: &str) -> std::path::PathBuf {
        let root = folder(name);
        std::fs::create_dir_all(root.join(&LOG_BEFORE[1..]).parent().unwrap()).unwrap();
        log(&root, line);
        root
    }

    fn log(root: &Path, line: &str) {
        std::fs::write(root.join(&LOG[1..]), format!("[Boot] nexHEN v1.50\n{line}\n[Boot] Ready\n")).unwrap();
    }

    const UNSUPPORTED: &str = "[Boot] Firmware 14.42 is not supported by kstuff-ng";
    const DONE: Done = Done { restart: true, missing: false, again: false };

    const ORDER: &str = "local/nexhen,!20000,local/shadowmountplus,!10000,local/ps5-web-file-manager,!10000,local/garlic-savemgr";

    #[test]
    fn sets_up_an_empty_ps5_once() {
        let (manager, root) = (Arc::new(Mutex::new(Manager::default())), disk("setup-new", UNSUPPORTED));
        let todo = ["tools", "nexhen", "kstuff", "order"].map(|id| (id, "todo"));
        assert_eq!(view(&manager, &root), [vec![("manager", "done")], todo.to_vec()].concat());

        let ran = go(&manager, &root, false);
        assert_eq!(ran.result, Ok(DONE), "{:?}", ran.steps);
        {
            let m = manager.lock().unwrap();
            assert_eq!((m.on, m.order.as_str()), (true, ORDER));
            assert_eq!(m.sent, TOOLS.iter().map(|t| program(t.id)).collect::<Vec<_>>());
            assert_eq!(m.started, ["/data/pldmgr/payloads/local/nexhen/nexhen_v1.5.elf"]);
        }
        let services = root.join(&SERVICES[1..]);
        assert_eq!(std::fs::read(services.join("kstuff.elf")).unwrap(), program(KSTUFF));
        assert_eq!(std::fs::read_dir(&services).unwrap().count(), 1);
        assert_eq!(ran.asked.iter().filter(|u| *u == LIST).count(), 1);

        // A second time nothing is left to do, and nothing is asked of the internet.
        let all = ["manager", "tools", "nexhen", "kstuff", "order"].map(|id| (id, "done"));
        assert_eq!(view(&manager, &root), all);
        let again = go(&manager, &root, true);
        assert_eq!((again.result, again.asked.len()), (Ok(Done::default()), 0));
        let m = manager.lock().unwrap();
        assert_eq!((m.sent.len(), m.started.len(), m.order.as_str()), (6, 1, ORDER));
        std::fs::remove_dir_all(root).unwrap();
    }

    /// Programs under their own releases' names, or installed by Payload Manager from a list, count as there.
    fn lived_in() -> Manager {
        let mut m = Manager { on: true, processes: vec!["nexHEN Daemon", "kstuff.elf"], ..Default::default() };
        m.add("local/nexhen", "nexHEN-PS5.elf");
        m.add("local/shadowmountplus", "ShadowMountPlus_1.17beta13b.elf");
        m.add("local/web-file-mgr", "web-file-mgr-v1.18.elf");
        m.add("local/elfldr", "elfldr-ps5.elf");
        m.add("local/ps5upload", "ps5upload.elf");
        m.add("local/gta6-trainer", "gta6-trainer.elf");
        m.add("local/controller-battery", "controller-battery.elf");
        m.items.push(json!({ "slot": "repo/garlic-savemgr@1234abcd", "id": "garlic-savemgr", "filename": "x.elf", "path": "/data/pldmgr/payloads/repo/garlic-savemgr@1234abcd/x.elf" }));
        m
    }

    #[test]
    fn leaves_an_own_start_order_until_asked() {
        let own = "local/elfldr,!5000,local/nexhen,local/ps5upload,/data/mine/Other_v2.elf";
        let (manager, root) = (Arc::new(Mutex::new(Manager { order: own.into(), ..lived_in() })), disk("setup-own", "[Boot] Firmware 13.60, using kstuff-ng"));
        let ran = go(&manager, &root, false);
        assert_eq!(ran.result, Ok(Done::default()), "{:?}", ran.steps);
        assert_eq!((ran.asked.len(), ran.last("order").state, manager.lock().unwrap().order.as_str()), (0, "ask", own));
        assert!(ran.last("order").text.contains("elfldr, nexHEN, ps5upload, other") && ran.last("order").text.contains("without elfldr"), "{}", ran.last("order").text);
        assert!(ran.last("kstuff").text.contains("Not needed"));

        let ran = go(&manager, &root, true);
        assert_eq!(ran.result, Ok(DONE));
        assert!(ran.last("order").text.ends_with("Left out: elfldr."));
        let want = "local/nexhen,!20000,local/shadowmountplus,!10000,local/web-file-mgr,!10000,repo/garlic-savemgr@1234abcd,!10000,local/ps5upload,!10000,/data/mine/Other_v2.elf";
        assert_eq!(manager.lock().unwrap().order, want);
        assert_eq!(go(&manager, &root, true).result, Ok(Done::default()));
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn judges_start_orders() {
        let stored: Vec<Stored> = lived_in().items.iter().map(|i| {
            let text = |k: &str| i[k].as_str().unwrap_or_default().to_string();
            Stored { slot: text("slot"), id: text("id"), file: text("filename"), path: text("path") }
        }).collect();
        let mine = "local/nexhen, !9000,repo/garlic-savemgr@1234abcd,local/web-file-mgr,local/shadowmountplus,local/ps5upload";
        let judge = |on, list: &str| order(on, list, &stored, false);
        assert_eq!(judge(true, mine), Order::Right);
        assert_eq!(judge(false, mine), Order::Off);
        assert_eq!(judge(false, " ,!500,"), Order::Empty);
        assert!(matches!(judge(true, &mine.replace("local/nexhen, !9000,", "")), Order::Own(_)));
        assert!(matches!(judge(true, &format!("local/shadowmountplus,{mine}")), Order::Own(_)), "nexHEN has to be first");
        // Nothing that gets in nexHEN's way, not even when everything else is there.
        for other in ["/data/kstuff-lite.elf", "/data/etaHEN-2.5b.bin", "local/elfldr"] {
            assert!(matches!(judge(true, &format!("{mine},{other}")), Order::Own(_)), "{other}");
            assert!(matches!(order(true, &format!("{mine},{other}"), &stored, true), Order::Own(_)), "{other}");
        }
        // Only a kstuff that runs already may stay, before nexHEN.
        let first = format!("/data/kstuff.elf,{mine}");
        assert!(matches!(judge(true, &first), Order::Own(_)));
        assert_eq!(order(true, &first, &stored, true), Order::Right);
    }

    #[test]
    fn reads_what_nexhen_says_about_kstuff() {
        assert_eq!(firmware("[1] Firmware 12.00, using kstuff-ng\nx\n[2] [Boot] Firmware 14.42 is not supported by kstuff-ng\nFirmware x"), Some(("14.42".into(), " is not supported by kstuff-ng")));
        assert_eq!((firmware(""), firmware("Firmware")), (None, None));
        for (version, want) in [("14.00", true), ("14.42", true), ("14.43", false), ("14.60", false), ("15.00", false), ("13.60", false), ("1.00", false), ("14", false), ("14.4", false)] {
            assert_eq!(in_range(version), want, "{version}");
        }
        let root = folder("setup-says");
        let manager = Arc::new(Mutex::new(Manager { order: ORDER.into(), ..lived_in() }));
        std::fs::create_dir_all(root.join(&LOG_BEFORE[1..]).parent().unwrap()).unwrap();
        let skipped = "[Boot] kstuff was handled by an earlier load; skipping it";
        for (line, before, state, text) in [
            ("[Boot] Firmware 9.00, using kstuff-ng", "", "done", "Not needed"),
            ("[Boot] Firmware 14.42, using kstuff-ng", "", "done", "Not needed"),
            (UNSUPPORTED, "", "todo", "14.42 needs"),
            ("[Boot] Firmware 14.20, using /data/nexHEN/assets/services/kstuff.elf", "", "todo", "14.20 needs"),
            ("[Boot] Firmware 15.00 is not supported by kstuff-ng", "", "bad", "no kstuff for 15.00"),
            // Kernel patches that were there before: nexHEN says nothing.
            ("", "", "done", "Something else"),
            (skipped, "", "done", "Something else"),
            (skipped, "[Boot] Firmware 9.00, using kstuff-ng", "done", "right one for 9.00"),
        ] {
            log(&root, line);
            std::fs::write(root.join(&LOG_BEFORE[1..]), before).unwrap();
            let (port, files) = (serve(manager.clone()), server(&root));
            let steps = look(&Ps5 { host: "127.0.0.1", manager: port, ftp: &|| Ok(open_test(files)), pause: Duration::ZERO, web: &|_, _| panic!("looking needs no internet") });
            let found = steps.iter().find(|s| s.id == "kstuff").unwrap();
            assert!(found.state == state && found.text.contains(text), "{line} {before}: {found:?}");
        }
        // For a system software without a kstuff, the setup stops before it changes the start order.
        log(&root, "[Boot] Firmware 15.00 is not supported by kstuff-ng");
        manager.lock().unwrap().order = "/data/kstuff-x.elf,local/nexhen".into();
        let ran = go(&manager, &root, true);
        assert!(ran.result.is_err_and(|e| e.contains("15.00")) && manager.lock().unwrap().order.starts_with("/data/kstuff-x"));
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn leaves_kstuff_that_is_there_or_starts_by_itself() {
        let (manager, root) = (Arc::new(Mutex::new(lived_in())), disk("setup-kstuff", ""));
        let own = "/data/kstuff.elf,local/nexhen";
        manager.lock().unwrap().order = own.into();
        // It ran before nexHEN, so nobody knows whether the PS5 does without it: it stays in front.
        let ran = go(&manager, &root, true);
        assert!(ran.result == Ok(DONE) && ran.last("order").state == "done", "{:?}", ran.steps);
        assert!(manager.lock().unwrap().order.starts_with("/data/kstuff.elf,!10000,local/nexhen,!20000,local/shadowmountplus,"));
        assert_eq!(go(&manager, &root, true).result, Ok(Done::default()));

        // Here it didn't help. Without the tick it is still the player's business.
        log(&root, UNSUPPORTED);
        manager.lock().unwrap().order = own.into();
        let ran = go(&manager, &root, false);
        assert!(ran.last("kstuff").text.contains("your own start order, which has kstuff") && ran.last("order").state == "ask", "{:?}", ran.steps);
        let file = root.join(&SERVICES[1..]).join("kstuff.elf");
        assert!(!file.exists() && manager.lock().unwrap().order == own);
        // With autoload off it never starts, so it doesn't count.
        manager.lock().unwrap().on = false;
        assert_eq!(view(&manager, &root)[3], ("kstuff", "todo"));
        manager.lock().unwrap().on = true;
        // With the tick, the right one comes first and then the order without the old one.
        let ran = go(&manager, &root, true);
        assert!(ran.result == Ok(DONE) && ran.last("order").text.contains("Left out: kstuff"), "{:?}", ran.steps);
        assert_eq!(std::fs::read(&file).unwrap(), program(KSTUFF));
        assert!(manager.lock().unwrap().order.starts_with("local/nexhen,!20000,"));
        // One that the player put into nexHEN's folder stays.
        std::fs::write(&file, "mine").unwrap();
        manager.lock().unwrap().order = own.into();
        assert!(go(&manager, &root, true).last("kstuff").text.contains("stays as it is"));
        assert_eq!(std::fs::read(&file).unwrap(), b"mine");
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn asks_before_it_takes_another_hens_place() {
        let (manager, root) = (Arc::new(Mutex::new(Manager { processes: vec!["etaHEN Daemon"], ..lived_in() })), disk("setup-other", ""));
        assert!(go(&manager, &root, true).result.unwrap_err().contains("restart the PS5 without it"));
        manager.lock().unwrap().order = "/data/etaHEN-2.5b.bin,local/ps5upload".into();
        assert!(go(&manager, &root, false).result.unwrap_err().contains("tick “Use the suggested start order”"));
        assert!(manager.lock().unwrap().started.is_empty());
        let ran = go(&manager, &root, true);
        // It brought the kstuff that runs now, so only the next start shows what nexHEN needs.
        assert_eq!(ran.result, Ok(Done { again: true, ..DONE }), "{:?}", ran.steps);
        assert!(ran.last("order").text.ends_with("Left out: etahen.") && !manager.lock().unwrap().order.contains("etaHEN"));
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn goes_on_without_a_tool_that_cannot_be_had() {
        let (manager, root) = (Arc::new(Mutex::new(Manager::default())), disk("setup-part", UNSUPPORTED));
        let (port, files) = (serve(manager.clone()), server(&root));
        let told = RefCell::new(vec![]);
        let without = |name: &'static str| {
            let web = move |url: &str, _: &mut Progress| if url.ends_with(name) { Err("gone".into()) } else { page(url) };
            let ps5 = Ps5 { host: "127.0.0.1", manager: port, ftp: &|| Ok(open_test(files)), pause: Duration::ZERO, web: &web };
            told.borrow_mut().clear();
            run(&ps5, false, &mut quiet(), &|s| told.borrow_mut().push(s))
        };
        assert_eq!(without("nexhen").unwrap_err(), "gone");
        assert!(manager.lock().unwrap().items.is_empty());
        assert_eq!(without("garlic-savemgr"), Ok(Done { missing: true, ..DONE }));
        assert!(told.borrow().contains(&step("tools", "bad", "Save Manager: gone")) && told.borrow().last().unwrap().state == "todo");
        assert!(manager.lock().unwrap().order.is_empty() && root.join(&SERVICES[1..]).join("kstuff.elf").exists());
        // The next time, the rest comes.
        assert_eq!(without("nothing"), Ok(DONE));
        assert_eq!(manager.lock().unwrap().order, ORDER);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn says_what_went_wrong() {
        let root = disk("setup-wrong", UNSUPPORTED);
        let manager = Arc::new(Mutex::new(Manager::default()));
        let (port, files) = (serve(manager.clone()), server(&root));
        let ps5 = Ps5 { host: "127.0.0.1", manager: port, ftp: &|| Ok(open_test(files)), pause: Duration::ZERO, web: &|url, _| page(url) };
        let told = RefCell::new(vec![]);
        let fails = |ps5: &Ps5| {
            told.borrow_mut().clear();
            let result = run(ps5, false, &mut quiet(), &|s| told.borrow_mut().push(s));
            (told.borrow().last().unwrap().id, result.expect_err(&format!("{:?}", told.borrow())))
        };
        let closed = 1;
        assert_eq!(fails(&Ps5 { manager: closed, ..ps5 }), ("manager", OFFLINE.to_string()));
        assert_eq!(look(&Ps5 { manager: closed, ..ps5 })[0], step("manager", "bad", OFFLINE));
        // A file that isn't the one in the list never reaches the PS5.
        let (at, e) = fails(&Ps5 { web: &|url, _| page(url).map(|mut b| { if url != LIST { b.push(0) } b }), ..ps5 });
        assert!(at == "tools" && e.contains("isn’t the file") && manager.lock().unwrap().items.is_empty(), "{e}");
        let (at, e) = fails(&Ps5 { ftp: &|| Err("closed".into()), ..ps5 });
        assert!(at == "nexhen" && e.contains("turn on FTP"), "{at} {e}");
        manager.lock().unwrap().processes = vec!["nexHEN_v1.50.elf"];
        log(&root, "nothing yet");
        let (at, e) = fails(&ps5);
        assert!(at == "kstuff" && e.contains("doesn’t say yet"), "{at} {e}");
        stopped(|p| {
            manager.lock().unwrap().items.clear();
            assert_eq!(run(&ps5, false, p, &|_| ()).unwrap_err(), crate::jobs::STOPPED);
        });
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn takes_only_safe_entries() {
        let good = json!({ "id": "a", "filename": "a_v1.elf", "url": "https://github.com/a/b", "checksum": "0".repeat(64), "more": 1 });
        let with = |key: &str, value: &str| {
            let mut i = good.clone();
            i[key] = value.into();
            i
        };
        let list = json!({ "payloads": [good, with("url", "http://github.com/a"), with("url", "https://github.com.evil.example/a"), with("checksum", ""), with("filename", "../a.elf"),
            with("filename", "a&mode=replace.elf"), with("filename", ".a.elf"), with("filename", "a.exe"), { "id": "b" }, 7] });
        assert_eq!(read_list(list.to_string().as_bytes()).unwrap().len(), 1);
        assert!(read_list(b"<html>").is_err() && read_list(b"{}").unwrap().is_empty());
    }

    /// The list in this project has everything the setup needs.
    #[test]
    fn the_project_s_list_is_complete() {
        let items = read_list(include_bytes!("../payloads.json")).unwrap();
        for tool in &TOOLS {
            let item = items.iter().find(|i| i.id == tool.id).unwrap_or_else(|| panic!("{}", tool.id));
            assert!(tool.is(&ps5::key(&item.filename)), "{}", item.filename);
        }
        assert!(items.iter().any(|i| i.id == KSTUFF && i.filename == "kstuff.elf"));
    }

    /// Asks the real PS5, changing nothing: cargo test -- --ignored real_setup_look --nocapture
    #[test]
    #[ignore]
    fn real_setup_look() {
        let host = crate::ftp::tests::real_host();
        let open = || Ftp::open(&host);
        for s in look(&Ps5 { host: &host, manager: ps5::MANAGER, ftp: &open, pause: Duration::ZERO, web: &|_, _| panic!("looking needs no internet") }) {
            println!("{:8} {:5} {}", s.id, s.state, s.text);
        }
    }
}
