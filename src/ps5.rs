//! Talking to the PS5: open ports, free space and Payload Manager.
use crate::battery::Pad;
use serde::Serialize;
use serde_json::Value;
use std::net::{TcpStream, ToSocketAddrs};
use std::time::Duration;

pub const MANAGER: u16 = 8084;
const FILES: u16 = 8888;
pub const TRAINER: u16 = 6172;
pub const BATTERY: u16 = 6173;

pub fn is_open(host: &str, port: u16) -> bool {
    connect(host, port, Duration::from_millis(1500)).is_ok()
}

pub fn connect(host: &str, port: u16, wait: Duration) -> std::io::Result<TcpStream> {
    let address = (host, port).to_socket_addrs()?.next().ok_or(std::io::ErrorKind::NotFound)?;
    let stream = TcpStream::connect_timeout(&address, wait)?;
    stream.set_read_timeout(Some(Duration::from_secs(8)))?;
    stream.set_write_timeout(Some(Duration::from_secs(8)))?;
    stream.set_nodelay(true)?;
    Ok(stream)
}

fn agent(seconds: u64) -> ureq::Agent {
    ureq::Agent::config_builder().timeout_global(Some(Duration::from_secs(seconds))).proxy(None).build().into()
}

fn get(host: &str, port: u16, path: &str) -> Result<Value, String> {
    let text = agent(6)
        .get(format!("http://{host}:{port}{path}"))
        .header("X-PLDMGR-Request", "1")
        .call()
        .and_then(|mut r| r.body_mut().read_to_string())
        .map_err(|e| e.to_string())?;
    serde_json::from_str(&text).map_err(|e| e.to_string())
}

#[derive(Serialize)]
pub struct Space {
    pub free: u64,
    pub total: u64,
}

pub fn space(host: &str) -> Option<Space> {
    space_in(&get(host, FILES, "/api/space").ok()?)
}

fn space_in(data: &Value) -> Option<Space> {
    let disk = data["spaces"].as_array()?.iter().find(|s| s["path"] == "/data")?;
    let (free, total) = (disk["free"].as_u64()?, disk["total"].as_u64()?);
    (total > 0 && free <= total).then_some(Space { free, total })
}

#[derive(Serialize, Debug, PartialEq)]
pub struct Payload {
    pub name: String,
    pub version: String,
    pub about: String,
    pub path: String,
    pub running: bool,
    #[serde(skip)]
    file: String,
}

pub fn payloads(host: &str) -> Result<Vec<Payload>, String> {
    let offline = |_| "Payload Manager isn't answering. Turn on homebrew on the PS5 and wait for it.".to_string();
    let mut items = payloads_in(&get(host, MANAGER, "/list_payloads").map_err(offline)?);
    let processes = get(host, MANAGER, "/processes_list").unwrap_or_default();
    let names: Vec<&str> = processes["processes"].as_array().into_iter().flatten().filter_map(|p| p["name"].as_str()).collect();
    for item in &mut items {
        // These run under names that say nothing; their pages give them away.
        item.running = match key(&item.file).as_str() {
            "garlic-savemgr" => is_open(host, 8082),
            "ps5-web-file-manager" | "web-file-mgr" => is_open(host, FILES),
            "gta6-trainer" => is_open(host, TRAINER),
            "controller-battery" => is_open(host, BATTERY),
            _ => runs_as(&item.name, &names) || runs_as(&item.file, &names),
        };
    }
    Ok(items)
}

/// A program's name without version or console, as Payload Manager files it: "web-file-mgr-v1.19.elf" is "web-file-mgr".
pub fn key(file: &str) -> String {
    let name = file.to_lowercase();
    let name = name.strip_suffix(".elf").or(name.strip_suffix(".bin")).unwrap_or(&name);
    let sep = |c: char| "-_. ".contains(c);
    let digit = |s: &str| s.starts_with(|c: char| c.is_ascii_digit());
    let end = name.match_indices(sep).map(|(i, _)| i).find(|&i| digit(&name[i + 1..]) || name[i + 1..].strip_prefix('v').is_some_and(digit));
    let name = &name[..end.unwrap_or(name.len())];
    let short = name.strip_suffix("ps5").or(name.strip_suffix("ps4")).and_then(|n| n.strip_suffix(sep));
    short.filter(|n| !n.is_empty()).unwrap_or(name).to_string()
}

/// A program in Payload Manager.
#[derive(Debug, Clone, Default)]
pub struct Stored {
    /// Its place there, which the start order uses: "local/nexhen".
    pub slot: String,
    /// Only for programs that Payload Manager installed from a list.
    pub id: String,
    pub file: String,
    pub path: String,
}

pub fn stored(host: &str, port: u16) -> Result<Vec<Stored>, String> {
    let list = get(host, port, "/list_payloads")?;
    let items = list["items"].as_array().ok_or("Payload Manager’s list can’t be read. It may be an old version: update it first.")?;
    let text = |v: &Value| v.as_str().unwrap_or_default().to_string();
    Ok(items.iter().map(|p| Stored { slot: text(&p["slot"]), id: text(&p["id"]), file: text(&p["filename"]), path: text(&p["path"]) }).collect())
}

/// Gives Payload Manager a new program. It refuses one whose place is taken, so nothing on the PS5 is replaced.
pub fn add_payload(host: &str, port: u16, file: &str, program: &[u8]) -> Result<(), String> {
    let sent = agent(180).post(format!("http://{host}:{port}/manage:upload?filename={}&mode=new", encode(file))).header("X-PLDMGR-Request", "1").send(program);
    sent.map(|_| ()).map_err(|e| format!("Payload Manager didn’t take {file}: {e}"))
}

/// Whether Payload Manager starts programs by itself, and which: "local/nexhen,!20000,local/shadowmountplus".
pub fn start_order(host: &str, port: u16) -> Result<(bool, String), String> {
    let config = get(host, port, "/get_config")?;
    let list = config["AUTOLOAD_LIST"].as_str().ok_or("Payload Manager’s start order can’t be read.")?;
    Ok((config["AUTOLOAD_ENABLED"] == true, list.to_string()))
}

pub fn set_start_order(host: &str, port: u16, list: &str) -> Result<(), String> {
    let body = serde_json::json!({ "AUTOLOAD_ENABLED": true, "AUTOLOAD_LIST": list }).to_string();
    let sent = agent(20).post(format!("http://{host}:{port}/set_config")).header("X-PLDMGR-Request", "1").header("Content-Type", "application/json").send(body);
    sent.map_err(|e| format!("Payload Manager didn’t take the start order: {e}"))?;
    if start_order(host, port)? != (true, list.to_string()) {
        return Err("Payload Manager shows another start order than the one it was given. Check it under Autoload there.".into());
    }
    Ok(())
}

/// Whether a game or an app is open. None if Payload Manager doesn't answer.
pub fn app_open(host: &str) -> Option<bool> {
    let list = get(host, MANAGER, "/processes_list").ok()?;
    Some(has_app(&list))
}

/// The names of what runs on the PS5.
pub fn running(host: &str, port: u16) -> Result<Vec<String>, String> {
    let list = get(host, port, "/processes_list")?;
    Ok(list["processes"].as_array().into_iter().flatten().filter_map(|p| Some(p["name"].as_str()?.to_string())).collect())
}

/// The streaming host keeps an empty shell of 0.1 MB open, which isn't a game.
fn has_app(list: &Value) -> bool {
    list["processes"].as_array().into_iter().flatten().any(|p| p["name"] == "eboot.bin" && p["memory"].as_f64().is_none_or(|mb| mb >= 5.0))
}

pub fn processes(host: &str) -> Result<Value, String> {
    get(host, MANAGER, "/processes_list")
}

pub fn payload_list(host: &str) -> Result<Value, String> {
    get(host, MANAGER, "/list_payloads")
}

fn plain(name: &str) -> String {
    let name = name.to_lowercase();
    let name = name.trim_end_matches(".elf").trim_end_matches(".bin").trim_end_matches(" daemon");
    name.chars().filter(char::is_ascii_alphanumeric).collect()
}

/// "ShadowMountPlus_1.17beta13b.elf" runs as "shadowmountplus.elf", "nexHEN-PS5.elf" as "nexHEN Daemon".
fn runs_as(payload: &str, processes: &[&str]) -> bool {
    let payload = plain(payload);
    processes.iter().map(|p| plain(p)).any(|p| p.len() > 4 && p != "eboot" && p != "payload" && (payload.contains(&p) || p.contains(&payload)))
}

fn payloads_in(list: &Value) -> Vec<Payload> {
    let text = |v: &Value| v.as_str().unwrap_or_default().to_string();
    let mut items: Vec<Payload> = list["items"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|p| Payload {
            name: if p["name"].as_str().unwrap_or("").is_empty() { text(&p["filename"]) } else { text(&p["name"]) },
            version: text(&p["version"]),
            about: text(&p["description"]),
            path: text(&p["path"]),
            file: text(&p["filename"]),
            running: false,
        })
        .filter(|p| p.path.starts_with('/'))
        .collect();
    items.sort_by_key(|p| p.name.to_lowercase());
    items
}

/// The controllers that are connected to the PS5. None if our program for that doesn't run there.
pub fn pads(host: &str) -> Option<Vec<Pad>> {
    pads_in(&get(host, BATTERY, "/").ok()?)
}

fn pads_in(data: &Value) -> Option<Vec<Pad>> {
    let pads: Vec<Pad> = serde_json::from_value(data["pads"].clone()).ok()?;
    pads.iter().all(|p| p.level <= 100 && p.state <= 2).then_some(pads)
}

/// Starts one of our own programs by the end of its path, if Payload Manager has it.
pub fn start_named(host: &str, file: &str) -> Result<(), String> {
    let list = payloads_in(&payload_list(host)?);
    let path = &list.iter().find(|p| p.path.ends_with(file)).ok_or("It isn't in Payload Manager.")?.path;
    start_payload(host, path)
}

/// Starts a payload that Payload Manager lists; nothing else can be started from here.
pub fn start_payload(host: &str, path: &str) -> Result<(), String> {
    start_on(host, MANAGER, path)
}

pub fn start_on(host: &str, port: u16, path: &str) -> Result<(), String> {
    let list = get(host, port, "/list_payloads").map_err(|_| "Payload Manager isn't answering.".to_string())?;
    if !payloads_in(&list).iter().any(|p| p.path == path) {
        return Err("That payload isn't on the PS5 any more. Refresh the list.".into());
    }
    let sent = agent(20)
        .post(format!("http://{host}:{port}/loadpayload:{}", encode(path)))
        .header("X-PLDMGR-Request", "1")
        .send_empty();
    match sent {
        Ok(_) => Ok(()),
        Err(ureq::Error::StatusCode(code)) => Err(format!("The PS5 refused to start it (error {code}).")),
        Err(e) => Err(format!("The PS5 didn't confirm the start: {e}")),
    }
}

/// Like JavaScript's encodeURI, which Payload Manager's own page uses.
fn encode(path: &str) -> String {
    path.bytes().fold(String::new(), |mut out, b| {
        if b.is_ascii_alphanumeric() || b"-_.!~*'();/?:@&=+$,#".contains(&b) {
            out.push(b as char);
        } else {
            out += &format!("%{b:02X}");
        }
        out
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{BufRead, BufReader, Write};
    use std::net::TcpListener;

    #[test]
    fn reads_space_and_payloads() {
        let s = space_in(&serde_json::json!({"spaces":[{"path":"/mnt/usb0","free":1,"total":2},{"path":"/data","free":40,"total":67}]})).unwrap();
        assert_eq!((s.free, s.total), (40, 67));
        assert!(space_in(&serde_json::json!({"spaces":[{"path":"/data","free":9,"total":0}]})).is_none());
        let list = serde_json::json!({"items":[{"name":"b","path":"/x/b.elf"},{"filename":"A.elf","path":"/x/A.elf"},{"name":"bad","path":""}]});
        assert_eq!(payloads_in(&list).iter().map(|p| p.name.as_str()).collect::<Vec<_>>(), ["A.elf", "b"]);
    }

    #[test]
    fn reads_controllers() {
        let pads = pads_in(&serde_json::json!({"pads":[{"id":525056,"name":"DualSense","level":75,"state":0}]})).unwrap();
        assert_eq!((pads.len(), pads[0].level, pads[0].state), (1, 75, 0));
        assert_eq!(pads_in(&serde_json::json!({"pads":[]})), Some(vec![]));
        assert!(pads_in(&serde_json::json!({})).is_none() && pads_in(&serde_json::json!({"pads":[{"id":1,"name":"x","level":200,"state":0}]})).is_none());
    }

    #[test]
    fn recognises_running_payloads() {
        let names = ["eboot.bin", "payload.elf", "web-file-mgr.elf", "shadowmountplus.elf", "nexHEN Daemon", "ftpsrv.elf", "kstuff.elf"];
        for on in ["ShadowMountPlus_1.17beta13b.elf", "nexHEN-PS5.elf", "ftpsrv"] {
            assert!(runs_as(on, &names), "{on}");
        }
        for off in ["eymenhuda-elninoautoloader.elf", "ps5upload"] {
            assert!(!runs_as(off, &names), "{off}");
        }
    }

    #[test]
    fn files_programs_like_payload_manager() {
        for (file, want) in [
            ("nexHEN-PS5.elf", "nexhen"), ("nexHEN_v1.50.elf", "nexhen"), ("web-file-mgr-v1.19.elf", "web-file-mgr"), ("ps5-web-file-manager_v1.19.elf", "ps5-web-file-manager"),
            ("ShadowMountPlus_v1.17beta13b.elf", "shadowmountplus"), ("garlic-savemgr_v2.0.21.elf", "garlic-savemgr"), ("gta6-trainer.elf", "gta6-trainer"),
            ("controller-battery.ELF", "controller-battery"), ("elfldr.ps5.1.bin", "elfldr"), ("ps5.elf", "ps5"), ("é-1.elf", "é"), ("", ""),
        ] {
            assert_eq!(key(file), want, "{file}");
        }
    }

    #[test]
    fn tells_games_from_the_streaming_host() {
        let list = |mb: f64| serde_json::json!({ "processes": [{ "name": "ftpsrv.elf", "memory": 40.0 }, { "name": "eboot.bin", "memory": mb }] });
        assert!(has_app(&list(559.1)) && !has_app(&list(0.1)) && !has_app(&Value::Null));
        assert!(has_app(&serde_json::json!({ "processes": [{ "name": "eboot.bin" }] })));
    }

    #[test]
    fn encodes_paths() {
        assert_eq!(encode("/data/a b@c/é.elf"), "/data/a%20b@c/%C3%A9.elf");
    }

    /// A stand-in for Payload Manager, so the test never starts anything on the PS5.
    #[test]
    fn starts_only_listed_payloads() {
        let server = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = server.local_addr().unwrap().port();
        let seen = std::thread::spawn(move || {
            let mut requests = vec![];
            for stream in server.incoming().take(3) {
                let mut stream = BufReader::new(stream.unwrap());
                let mut head = String::new();
                while !head.ends_with("\r\n\r\n") && stream.read_line(&mut head).unwrap() > 0 {}
                let body = if head.starts_with("GET") { r#"{"items":[{"name":"x","path":"/data/x y.elf"}]}"# } else { "ok" };
                requests.push(head);
                write!(stream.get_mut(), "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).unwrap();
            }
            requests
        });
        assert!(start_on("127.0.0.1", port, "/data/other.elf").is_err());
        assert_eq!(start_on("127.0.0.1", port, "/data/x y.elf"), Ok(()));
        let post = seen.join().unwrap().pop().unwrap();
        assert!(post.starts_with("POST /loadpayload:/data/x%20y.elf ") && post.to_lowercase().contains("x-pldmgr-request: 1"));
    }

    /// Reads from the real console: cargo test -- --ignored
    #[test]
    #[ignore]
    fn real_console_read_only() {
        let host = crate::config::Config::default().host;
        assert!(space(&host).is_some());
        assert!(!payloads(&host).unwrap().is_empty());
        assert!(crate::ftp::read_file(&host, crate::keys::FILE).unwrap().contains("[gta6]"));
    }
}
