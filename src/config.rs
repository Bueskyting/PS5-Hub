//! Settings, kept in settings.json next to the program.
use crate::keys::{self, Bind};
use crate::ps5;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Clone, Serialize, Deserialize, PartialEq, Debug)]
pub struct Tool {
    pub name: String,
    pub port: u16,
}

#[derive(Clone, Serialize, Deserialize, PartialEq, Debug)]
#[serde(default)]
pub struct Config {
    /// The PS5's address. Empty until the player has entered it on the first start.
    pub host: String,
    pub tools: Vec<Tool>,
    /// Folder that holds Moonlight.exe.
    pub moonlight: PathBuf,
    /// Folder for backups of saves.
    pub backups: PathBuf,
    /// Folder for crash reports.
    pub reports: PathBuf,
    pub bitrate_mbps: u32,
    /// Say so when a controller's battery is down to this many percent. 0: never.
    pub battery_warning: u8,
    /// Whether PS5SX2's page was put in `tools` once. Settings from before the hub knew PS2 games don't have this.
    pub ps2_tool: bool,
    /// Start in full screen instead of inside the hub.
    pub start_full_screen: bool,
    pub car_keys: bool,
    /// Gas, brake and steering at full at once, instead of over 0.2 s.
    pub instant_driving: bool,
    /// GTA 6 keys for driving.
    pub car_layout: Vec<Bind>,
    /// GTA 6 keys for walking, as last seen: the PS5 has them too, except those that press two buttons. Empty before that.
    pub foot_layout: Vec<Bind>,
}

fn ps2() -> Tool {
    Tool { name: "PS5SX2 (PS2)".into(), port: 8844 }
}

impl Default for Config {
    fn default() -> Self {
        let tool = |name: &str, port| Tool { name: name.into(), port };
        Config {
            host: String::new(),
            tools: vec![
                tool("Payload Manager", 8084),
                tool("File Manager", 8888),
                tool("Save Manager", 8082),
                tool("PSXS5 (PS1)", 8095),
                ps2(),
                tool("Package Installer", 9090),
                tool("GTA 6 Trainer", ps5::TRAINER),
            ],
            moonlight: "Moonlight".into(),
            backups: "Save backups".into(),
            reports: "Crash reports".into(),
            bitrate_mbps: 40,
            battery_warning: 20,
            ps2_tool: true,
            start_full_screen: false,
            car_keys: true,
            instant_driving: true,
            car_layout: keys::suggested_car(),
            foot_layout: vec![],
        }
    }
}

impl Config {
    /// What is wrong with the settings, if anything.
    pub fn check(&self) -> Result<(), String> {
        let ok = |c: char| c.is_ascii_alphanumeric() || c == '.' || c == '-';
        if self.host.len() > 253 || !self.host.chars().all(ok) || self.host.starts_with(['.', '-']) {
            return Err("Enter the PS5 address without http:// or a port, for example 192.168.1.50.".into());
        }
        if self.tools.is_empty() {
            return Err("Add at least one tool.".into());
        }
        for (i, t) in self.tools.iter().enumerate() {
            if t.name.trim().is_empty() {
                return Err(format!("Give the tool on port {} a name.", t.port));
            }
            if t.port == 0 {
                return Err(format!("{} needs a port from 1 to 65535.", t.name));
            }
            if self.tools[..i].iter().any(|o| o.port == t.port) {
                return Err(format!("Port {} is listed twice.", t.port));
            }
        }
        if !(1..=150).contains(&self.bitrate_mbps) {
            return Err("The bitrate goes from 1 to 150 Mbit/s.".into());
        }
        if self.battery_warning > 95 {
            return Err("The battery warning goes from 0 (never) to 95 percent.".into());
        }
        Ok(())
    }

    pub fn load() -> Config {
        let path = app_dir().join("settings.json");
        fs::read(&path).ok().and_then(|b| Config::read(&b)).unwrap_or_else(|| {
            // The app writes the file by itself later, so one it can't read is kept for the player to repair.
            let _ = fs::copy(&path, app_dir().join("settings-unreadable.json"));
            Config::default()
        })
    }

    fn read(bytes: &[u8]) -> Option<Config> {
        let bytes = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes); // Notepad's mark
        let given: serde_json::Value = serde_json::from_slice(bytes).ok()?;
        let mut config: Config = serde_json::from_value(given.clone()).ok()?;
        if given["tools"].is_array() && given["ps2_tool"].is_null() && !config.tools.iter().any(|t| t.port == ps2().port) {
            let after = config.tools.iter().position(|t| t.port == 8095).map_or(config.tools.len(), |i| i + 1);
            config.tools.insert(after, ps2());
        }
        config.check().is_ok().then_some(config)
    }

    pub fn save(&self) -> Result<(), String> {
        self.check()?;
        write(&app_dir().join("settings.json"), self).map_err(|e| format!("The settings couldn't be saved: {e}"))
    }
}

/// Writes a new file first, so a crash can't leave half of one.
pub fn write(path: &Path, value: &impl Serialize) -> std::io::Result<()> {
    let new = path.with_extension("json.new");
    fs::write(&new, serde_json::to_vec_pretty(value)?)?;
    fs::rename(&new, path)
}

pub fn app_dir() -> PathBuf {
    std::env::current_exe().ok().and_then(|p| p.parent().map(Into::into)).unwrap_or_default()
}

/// A folder from the settings; one without a drive starts at the program's own.
pub fn place(folder: &Path) -> PathBuf {
    let path = app_dir().join(folder);
    std::path::absolute(&path).unwrap_or(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_are_valid_and_bad_values_are_refused() {
        let good = Config::default();
        assert_eq!(good.check(), Ok(()));
        for host in ["http://1.2.3.4", "1.2.3.4:80", "a b", "x/y", "-a"] {
            assert!(Config { host: host.into(), ..good.clone() }.check().is_err(), "{host}");
        }
        let mut twice = good.clone();
        twice.tools.push(twice.tools[0].clone());
        assert!(twice.check().unwrap_err().contains("twice"));
        assert!(Config { bitrate_mbps: 0, ..good.clone() }.check().is_err());
        assert!(Config { battery_warning: 96, ..good.clone() }.check().is_err());
        assert!(Config { tools: vec![], ..good }.check().is_err());
    }

    #[test]
    fn settings_from_an_older_version_get_new_defaults() {
        let old: Config = serde_json::from_str(r#"{"host":"10.0.0.5"}"#).unwrap();
        assert_eq!((old.host.as_str(), old.bitrate_mbps, old.battery_warning, old.tools.len()), ("10.0.0.5", 40, 20, 7));
    }

    #[test]
    fn ps2_joins_the_list_once() {
        let ports = |text: &str| Config::read(text.as_bytes()).unwrap().tools.iter().map(|t| t.port).collect::<Vec<_>>();
        let list = r#""host":"10.0.0.5","tools":[{"name":"PSXS5","port":8095},{"name":"File Manager","port":8888}]"#;
        assert_eq!(ports(&format!("{{{list}}}")), [8095, 8844, 8888]);
        assert_eq!(ports(&format!("{{{list},\"ps2_tool\":true}}")), [8095, 8888]); // removed by the player
        assert_eq!(ports(r#"{"host":"10.0.0.5","tools":[{"name":"My PS2","port":8844}]}"#), [8844]);
    }

    #[test]
    fn reads_notepads_files_and_refuses_broken_ones() {
        assert_eq!(Config::read(b"\xEF\xBB\xBF{\"bitrate_mbps\":77}").unwrap().bitrate_mbps, 77);
        assert!(Config::read(br#"{"bitrate_mbps":77,}"#).is_none() && Config::read(br#"{"bitrate_mbps":0}"#).is_none());
    }
}
