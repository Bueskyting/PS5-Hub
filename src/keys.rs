//! The GTA 6 key layouts. The one for walking is the [gta6] profile in ProsperoSunshine's keyboard_profiles.txt on the PS5;
//! everything else in that file stays exactly as it is. The one for driving, and the keys that press two buttons, are
//! this app's own: it turns those inputs into keys the PS5 knows (carkeys.rs).
use serde::{Deserialize, Serialize};

pub const FILE: &str = "/data/prosperosunshine/keyboard_profiles.txt";
const TITLE: &str = "PPSA01547";
const SECTION: &str = "gta6";

/// A controller button, its sign, and what it does in GTA 6's Default control scheme on foot and in a car.
#[derive(Serialize)]
pub struct Control(pub &'static str, pub &'static str, pub &'static str, pub &'static str);

pub const CONTROLS: &[Control] = &[
    Control("left-up", "L↑", "Move forward", "Lean forward"),
    Control("left-down", "L↓", "Move back", "Lean back"),
    Control("left-left", "L←", "Move left", "Steer left"),
    Control("left-right", "L→", "Move right", "Steer right"),
    Control("l3", "L3", "Run / sprint", "Horn / nitrous"),
    Control("half", "½", "Walk slowly", "Half gas, half steering"),
    Control("cross", "✕", "Jump / climb", "Handbrake"),
    Control("circle", "○", "Crouch / rest (hold)", "Headlights / duck (hold)"),
    Control("triangle", "△", "Interact / get in", "Get out"),
    Control("square", "□", "Melee / reload", "Melee / kick"),
    Control("r2", "R2", "Shoot", "Gas"),
    Control("l2", "L2", "Aim", "Brake / reverse"),
    Control("r1", "R1", "Cover", "Shoot"),
    Control("l1", "L1", "Holster / weapons (hold)", "Holster / weapons (hold)"),
    Control("r3", "R3", "Zoom / look behind (hold)", "Yell / look behind (hold)"),
    Control("dpad-up", "↑", "Phone", "Phone"),
    Control("dpad-down", "↓", "Show minimap", "Show minimap"),
    Control("dpad-left", "←", "Radio / other shoulder", "Left signal / radio (hold)"),
    Control("dpad-right", "→", "Detonate / partner (hold)", "Right signal / partner (hold)"),
    Control("touchpad", "Pad", "Map", "Map"),
    Control("options", "Opt", "Pause", "Pause"),
    Control("create", "Cre", "Create button", "Create button"),
    Control("ps", "PS", "PS button", "PS button"),
    // Without names these stay out of the list; their keys are kept.
    Control("right-up", "R↑", "", ""),
    Control("right-down", "R↓", "", ""),
    Control("right-left", "R←", "", ""),
    Control("right-right", "R→", "", ""),
];

/// Two buttons on one key: the first is held, then the second is pressed. Empty names keep one out of that layout.
#[derive(Serialize)]
pub struct Combo {
    pub name: &'static str,
    pub sign: &'static str,
    pub foot: &'static str,
    pub car: &'static str,
    #[serde(skip)]
    pub hold: &'static str,
    #[serde(skip)]
    pub press: &'static str,
    /// Milliseconds between the two: a menu needs time to open.
    #[serde(skip)]
    pub wait: u16,
}

const fn combo(name: &'static str, sign: &'static str, [foot, car]: [&'static str; 2], [hold, press]: [&'static str; 2], wait: u16) -> Combo {
    Combo { name, sign, foot, car, hold, press, wait }
}

pub const COMBOS: &[Combo] = &[
    combo("switch", "→+R1", ["Switch character", "Switch character"], ["dpad-right", "r1"], 450),
    combo("camera", "↓+□", ["Change camera", "Change camera"], ["dpad-down", "square"], 450),
    combo("cinematic", "↓+Opt", ["", "Cinematic camera"], ["dpad-down", "options"], 450),
    combo("focus", "L3+R3", ["Focus", ""], ["l3", "r3"], 20),
    combo("heal", "L1+□", ["Heal (Zombix)", ""], ["l1", "square"], 450),
    combo("adrenaline", "L1+△", ["Use adrenaline", ""], ["l1", "triangle"], 450),
];

#[derive(Clone, Serialize, Deserialize, PartialEq, Debug)]
pub struct Bind {
    pub key: String,
    pub button: String,
}

pub fn binds(list: &[(&str, &str)]) -> Vec<Bind> {
    list.iter().map(|(key, button)| Bind { key: key.to_string(), button: button.to_string() }).collect()
}

/// Every input a layout can use, with its place on the keyboard (a scan code; 0xE000 marks the extended ones). Places,
/// not letters, because Moonlight sends places too, so any Windows keyboard language works. The first of a name counts
/// when the app presses it. The mouse comes last.
pub const KEYS: [(&str, u16); 94] = [
    ("A", 0x1E), ("B", 0x30), ("C", 0x2E), ("D", 0x20), ("E", 0x12), ("F", 0x21), ("G", 0x22), ("H", 0x23), ("I", 0x17),
    ("J", 0x24), ("K", 0x25), ("L", 0x26), ("M", 0x32), ("N", 0x31), ("O", 0x18), ("P", 0x19), ("Q", 0x10), ("R", 0x13),
    ("S", 0x1F), ("T", 0x14), ("U", 0x16), ("V", 0x2F), ("W", 0x11), ("X", 0x2D), ("Y", 0x15), ("Z", 0x2C),
    ("1", 0x02), ("2", 0x03), ("3", 0x04), ("4", 0x05), ("5", 0x06), ("6", 0x07), ("7", 0x08), ("8", 0x09), ("9", 0x0A), ("0", 0x0B),
    ("Space", 0x39), ("Enter", 0x1C), ("Esc", 0x01), ("Tab", 0x0F), ("Backspace", 0x0E), ("Shift", 0x2A), ("Shift", 0x36),
    ("Ctrl", 0x1D), ("Ctrl", 0xE01D), ("Up", 0xE048), ("Down", 0xE050), ("Left", 0xE04B), ("Right", 0xE04D),
    ("Insert", 0xE052), ("Delete", 0xE053), ("Home", 0xE047), ("End", 0xE04F), ("PageUp", 0xE049), ("PageDown", 0xE051),
    (";", 0x27), (",", 0x33), ("-", 0x0C), (".", 0x34), ("/", 0x35), ("\\", 0x2B), ("`", 0x29), ("[", 0x1A), ("]", 0x1B), ("'", 0x28),
    ("Num0", 0x52), ("Num1", 0x4F), ("Num2", 0x50), ("Num3", 0x51), ("Num4", 0x4B), ("Num5", 0x4C), ("Num6", 0x4D), ("Num7", 0x47),
    ("Num8", 0x48), ("Num9", 0x49),
    ("F1", 0x3B), ("F2", 0x3C), ("F3", 0x3D), ("F4", 0x3E), ("F5", 0x3F), ("F6", 0x40), ("F7", 0x41), ("F8", 0x42), ("F9", 0x43),
    ("F11", 0x57), ("F12", 0x58), ("Alt", 0x38),
    ("Mouse1", 0), ("Mouse2", 0), ("Mouse3", 0), ("Mouse4", 0), ("Mouse5", 0), ("WheelUp", 0), ("WheelDown", 0),
];

pub fn by_code(code: u16) -> Option<usize> {
    KEYS.iter().position(|k| k.1 == code && code != 0)
}

pub fn by_name(name: &str) -> Option<usize> {
    let name = if name.eq_ignore_ascii_case("escape") { "Esc" } else { name };
    KEYS.iter().position(|k| k.0.eq_ignore_ascii_case(name))
}

fn is_mouse(key: usize) -> bool {
    KEYS[key].1 == 0
}

fn is_wheel(key: usize) -> bool {
    KEYS[key].0.starts_with("Wheel")
}

/// What ProsperoSunshine's shooter profile, which [gta6] starts from, does with a key.
const SHOOTER: &[(&str, &str)] = &[
    ("W", "left-up"), ("S", "left-down"), ("A", "left-left"), ("D", "left-right"), ("Shift", "l3"), ("Space", "cross"), ("Enter", "cross"),
    ("C", "circle"), ("Ctrl", "circle"), ("Backspace", "circle"), ("R", "square"), ("E", "square"), ("F", "square"), ("Q", "l1"), ("G", "r1"),
    ("V", "r3"), ("1", "l2"), ("3", "r2"), ("Up", "dpad-up"), ("Down", "dpad-down"), ("Left", "dpad-left"), ("Right", "dpad-right"),
    ("Tab", "touchpad"), ("Esc", "options"), ("F1", "ps"), ("F2", "create"), ("I", "right-up"), ("K", "right-down"), ("J", "right-left"),
    ("L", "right-right"), ("Mouse1", "r2"), ("Mouse2", "r3"), ("Mouse3", "l2"), ("Mouse4", "l1"), ("Mouse5", "r1"), ("WheelUp", "triangle"),
    ("WheelDown", "triangle"),
];

/// What its Caps Lock car mode does with a key, whatever the profile says.
const CAR_MODE: &[(&str, &str)] =
    &[("W", "r2"), ("S", "l2"), ("A", "left-left"), ("D", "left-right"), ("Space", "r1"), ("Ctrl", "half")];

/// Keys like in GTA V on a PC, as far as GTA 6 has the same actions.
pub fn suggested_foot() -> Vec<Bind> {
    binds(&[
        ("W", "left-up"), ("Num8", "left-up"), ("S", "left-down"), ("Num5", "left-down"), ("A", "left-left"), ("D", "left-right"),
        ("Shift", "l3"), ("]", "l3"), ("Space", "cross"), ("Enter", "cross"), ("Ctrl", "circle"), ("H", "circle"), ("Backspace", "circle"), ("E", "triangle"),
        ("F", "triangle"), ("R", "square"), ("Mouse1", "r2"), ("3", "r2"), ("Mouse3", "l2"), ("1", "l2"), ("Q", "r1"), ("Mouse5", "r1"),
        ("Tab", "l1"), ("Mouse4", "l1"), ("C", "r3"), ("Mouse2", "r3"), ("Up", "dpad-up"), ("Down", "dpad-down"), ("Z", "dpad-down"),
        ("Left", "dpad-left"), ("Right", "dpad-right"), ("G", "dpad-right"), ("M", "touchpad"), ("Esc", "options"), ("P", "options"), ("F2", "create"), ("F1", "ps"),
        ("[", "half"), ("I", "right-up"), ("K", "right-down"), ("J", "right-left"), ("L", "right-right"), ("T", "switch"), ("V", "camera"), ("X", "focus"),
        ("4", "heal"), ("5", "adrenaline"),
    ])
}

pub fn suggested_car() -> Vec<Bind> {
    binds(&[
        ("W", "r2"), ("S", "l2"), ("A", "left-left"), ("D", "left-right"), ("Num8", "left-up"), ("Num5", "left-down"), ("Ctrl", "half"),
        ("Space", "cross"), ("Mouse1", "r1"), ("Tab", "l1"), ("E", "l3"), ("Shift", "l3"), ("C", "r3"), ("Mouse2", "r3"), ("H", "circle"),
        ("X", "circle"), ("F", "triangle"), ("R", "square"), ("Up", "dpad-up"), ("Down", "dpad-down"), ("Z", "dpad-down"), ("Q", "dpad-left"),
        ("Left", "dpad-left"), ("Right", "dpad-right"), ("M", "touchpad"), ("Esc", "options"), ("P", "options"), ("F2", "create"), ("F1", "ps"), ("T", "switch"),
        ("V", "camera"), ("B", "cinematic"),
    ])
}

fn content(line: &str) -> &str {
    line.split('#').next().unwrap_or("").trim()
}

fn header(line: &str) -> Option<String> {
    Some(content(line).strip_prefix('[')?.strip_suffix(']')?.trim().to_ascii_lowercase())
}

fn is_title(line: &str) -> bool {
    content(line).split_once('=').is_some_and(|(left, _)| left.trim() == TITLE)
}

fn button_of<'a>(list: &'a [Bind], key: &str) -> Option<&'a str> {
    list.iter().find(|b| b.key.eq_ignore_ascii_case(key)).map(|b| b.button.as_str())
}

/// Everything the keys do on foot: the shooter profile with the changes of [gta6]. None without such a profile, or with
/// one that starts from another profile than this app's do.
pub fn parse(text: &str) -> Option<Vec<Bind>> {
    let (mut inside, mut found) = (false, false);
    let mut all = binds(SHOOTER);
    for line in text.lines() {
        if let Some(name) = header(line) {
            inside = name == SECTION;
            found |= inside;
        } else if let (true, Some((key, button))) = (inside, content(line).split_once('=')) {
            let button = button.trim().to_ascii_lowercase();
            if key.trim().eq_ignore_ascii_case("base") && button != "shooter" {
                return None;
            }
            if let (Some(key), true) = (by_name(key.trim()), button == "none" || CONTROLS.iter().any(|c| c.0 == button)) {
                all.retain(|b| !b.key.eq_ignore_ascii_case(KEYS[key].0));
                all.push(Bind { key: KEYS[key].0.into(), button });
            }
        }
    }
    all.retain(|b| b.button != "none");
    found.then_some(all)
}

fn is_combo(button: &str) -> bool {
    COMBOS.iter().any(|c| c.name == button)
}

/// What is wrong with the layouts, if anything.
pub fn check(foot: &[Bind], car: &[Bind]) -> Result<(), String> {
    for (list, place) in [(foot, "on foot"), (car, "in a car")] {
        for (i, b) in list.iter().enumerate() {
            let Some(key) = by_name(&b.key) else { return Err(format!("“{}” can't be used as a key.", b.key)) };
            let known = CONTROLS.iter().any(|c| c.0 == b.button)
                || COMBOS.iter().any(|c| c.name == b.button && !if place == "in a car" { c.car } else { c.foot }.is_empty());
            if !known {
                return Err(format!("{} has no action {place}.", b.key));
            }
            if list[..i].iter().any(|o| o.key.eq_ignore_ascii_case(&b.key)) {
                return Err(format!("{} is used twice {place}.", b.key));
            }
            if b.key == "Alt" {
                return Err("Alt is kept free for Moonlight's own shortcuts.".into());
            }
            if is_combo(&b.button) && is_mouse(key) {
                return Err(format!("{} can't press two buttons. Use a key on the keyboard.", b.key));
            }
        }
    }
    for wheel in ["WheelUp", "WheelDown"] {
        if let (Some(on_foot), other) = (button_of(foot, wheel), button_of(car, wheel)) {
            if other != Some(on_foot) {
                return Err("The mouse wheel has to do the same on foot and in a car, or nothing on foot.".into());
            }
        }
    }
    Ok(())
}

/// The part of the walking layout that the PS5 does itself.
fn on_ps5(foot: &[Bind]) -> Vec<Bind> {
    foot.iter().filter(|b| !is_combo(&b.button)).cloned().collect()
}

/// The part of the walking layout that this app does.
pub fn combos(foot: &[Bind]) -> Vec<Bind> {
    foot.iter().filter(|b| is_combo(&b.button)).cloned().collect()
}

/// Keys that ProsperoSunshine knows and the editor doesn't show. Their lines stay as they are.
fn is_other_key(line: &str) -> bool {
    let key = content(line).split('=').next().unwrap_or("").trim();
    ["WheelLeft", "WheelRight", "F10"].iter().any(|k| key.eq_ignore_ascii_case(k))
}

/// The file with a new [gta6] profile, switched on for GTA 6.
pub fn replace(text: &str, foot: &[Bind]) -> String {
    let foot = on_ps5(foot);
    let mut section = vec!["[gta6]                     # GTA 6's Default control scheme, written by PS5 Hub".to_string(), "base = shooter".into()];
    for b in &foot {
        if SHOOTER.iter().any(|(key, button)| key.eq_ignore_ascii_case(&b.key) && *button == b.button) {
            continue;
        }
        let about = CONTROLS.iter().find(|c| c.0 == b.button).map_or("", |c| c.2);
        section.push(format!("{:<26} # {}", format!("{} = {}", b.key, b.button), about.to_lowercase()).trim_end_matches(" # ").into());
    }
    for (key, _) in SHOOTER.iter().filter(|(key, _)| button_of(&foot, key).is_none()) {
        section.push(format!("{key} = none"));
    }
    let (mut out, mut inside, mut done, mut on) = (Vec::<String>::new(), false, false, false);
    for line in text.lines() {
        if let Some(name) = header(line) {
            inside = name == SECTION;
            if inside {
                if !std::mem::replace(&mut done, true) {
                    out.append(&mut section);
                }
                continue;
            }
        }
        if is_title(line) {
            // A choice for the game counts wherever it stands, also inside a profile.
            if !std::mem::replace(&mut on, true) {
                out.push(format!("{TITLE} = {SECTION}         # Grand Theft Auto VI, with the profile below; Caps Lock in a car"));
            }
        } else if !inside || line.trim().is_empty() || line.trim_start().starts_with('#') || is_other_key(line) {
            out.push(line.into());
        }
    }
    if !on {
        out.extend(["".into(), format!("{TITLE} = {SECTION}")]);
    }
    if !done {
        out.push("".into());
        out.append(&mut section);
    }
    out.join("\n") + "\n"
}

/// What the app does with an input.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Turn {
    Itself,
    Nothing,
    Into(usize),
    /// Hold the first key, press the second after this many milliseconds.
    Both(usize, usize, u16),
}

pub type Map = [Turn; KEYS.len()];

/// What the app does with every input, on foot and in a car. For the car there are two ways: with ProsperoSunshine's car
/// mode, where gas, brake and steering take 0.2 s to reach full, or instantly, while the PS5 stays in its walking mode.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Maps {
    pub foot: Map,
    pub car: Map,
    pub instant: Map,
}

impl Maps {
    pub const fn new() -> Maps {
        Maps { foot: [Turn::Itself; KEYS.len()], car: [Turn::Itself; KEYS.len()], instant: [Turn::Itself; KEYS.len()] }
    }
}

/// What the PS5 does with a key, in its walking or its car mode.
fn ps5_does<'a>(foot: &'a [Bind], key: usize, car: bool) -> Option<&'a str> {
    let name = KEYS[key].0;
    let mode = CAR_MODE.iter().find(|(k, _)| car && *k == name).map(|(_, button)| *button);
    mode.or_else(|| button_of(foot, name).filter(|b| !is_combo(b)))
}

/// A key that presses a button on the PS5. Not one that means something else while the player holds Ctrl, Shift or Alt:
/// Ctrl+Backspace changes the pad's user on the PS5, and Ctrl+Esc opens the Start menu. Not Shift itself either: Windows
/// lifts and presses it by itself around number pad keys.
fn key_for(foot: &[Bind], button: &str, car: bool) -> Option<usize> {
    let usable = |k: &usize| !is_mouse(*k) && !["Alt", "Ctrl", "Shift", "Backspace", "Esc", "F4"].contains(&KEYS[*k].0) && ps5_does(foot, *k, car) == Some(button);
    (0..KEYS.len()).filter(usable).min_by_key(|k| KEYS[*k].0.starts_with("Num"))
}

/// Buttons the app has to press that no key presses on the PS5, on foot or in a car, either way of driving.
fn missing(foot: &[Bind], car: &[Bind]) -> Option<&'static str> {
    [(foot, false, false), (car, true, true), (car, true, false)].into_iter().find_map(|(list, in_car, car_mode)| {
        let wanted = list.iter().flat_map(|b| match COMBOS.iter().find(|c| c.name == b.button) {
            Some(c) => vec![c.hold, c.press],
            None if in_car && by_name(&b.key).is_some_and(|k| ps5_does(foot, k, car_mode) != Some(&b.button)) => {
                CONTROLS.iter().filter(|c| c.0 == b.button).map(|c| c.0).collect()
            }
            None => vec![],
        });
        wanted.into_iter().find(|button| key_for(foot, button, car_mode).is_none())
    })
}

/// The walking layout with spare keys for buttons that the app has to press but no key does.
pub fn complete(mut foot: Vec<Bind>, car: &[Bind]) -> Result<Vec<Bind>, String> {
    const SPARE: &[&str] = &[
        "]", "[", "'", ";", "`", "\\", "-", "/", "F12", "F11", "F9", "F8", "F7", "F6", "F5", "F3", "Num0", "Num1", "Num2", "Num3", "Num4",
        "Num5", "Num6", "Num7", "Num8", "Num9",
    ];
    while let Some(button) = missing(&foot, car) {
        let free = SPARE.iter().find(|key| button_of(&foot, key).is_none() && button_of(car, key).is_none());
        let key = free.ok_or("Too many keys are in use. Remove some that you don't need.")?;
        foot.push(Bind { key: key.to_string(), button: button.into() });
    }
    Ok(foot)
}

/// What the app has to do so that every input does what the layouts say.
pub fn maps(foot: &[Bind], car: &[Bind]) -> Maps {
    let mut maps = Maps::new();
    for key in (0..KEYS.len()).filter(|k| KEYS[*k].0 != "Alt") {
        let Maps { foot: on_foot, car: with_car_mode, instant } = &mut maps;
        for (list, map, in_car, car_mode) in [(foot, on_foot, false, false), (car, with_car_mode, true, true), (car, instant, true, false)] {
            let (wanted, now) = (button_of(list, KEYS[key].0), ps5_does(foot, key, car_mode));
            let turn = match wanted {
                Some(button) if is_combo(button) => COMBOS.iter().find(|c| c.name == button).and_then(|c| {
                    Some(Turn::Both(key_for(foot, c.hold, car_mode)?, key_for(foot, c.press, car_mode)?, c.wait))
                }),
                _ if wanted == now || !in_car || (is_wheel(key) && now.is_some()) => Some(Turn::Itself),
                Some(button) => key_for(foot, button, car_mode).map(Turn::Into),
                None => Some(Turn::Nothing),
            };
            // Without a key for it yet, an input in a car does nothing rather than something else.
            map[key] = turn.unwrap_or(if in_car { Turn::Nothing } else { Turn::Itself });
        }
    }
    maps
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEXT: &str = "# notes\n# Mouse1 = r2\n\nPPSA01547 = gta6   # GTA\n# PPSA97510 = standard\n\n[gta6]   # old\nbase = shooter\nShift = l3  # sprint\nX = cross\nF = triangle\n# my note\nWheelUp = none\n\n[kart]\nbase = driving\nSpace = r1\n";

    fn sorted(mut list: Vec<Bind>) -> Vec<Bind> {
        list.sort_by(|a, b| a.key.cmp(&b.key));
        list
    }

    #[test]
    fn tables_agree() {
        for (key, button) in SHOOTER.iter().chain(CAR_MODE) {
            assert!(by_name(key).is_some() && CONTROLS.iter().any(|c| c.0 == *button), "{key} {button}");
        }
        for (i, k) in KEYS.iter().enumerate() {
            assert!(k.1 == 0 || by_code(k.1) == Some(i), "{} shares its code", k.0);
        }
        assert_eq!(check(&suggested_foot(), &suggested_car()), Ok(()));
        assert_eq!(complete(suggested_foot(), &suggested_car()).unwrap(), suggested_foot());
    }

    #[test]
    fn reads_the_whole_layout() {
        let foot = parse(TEXT).unwrap();
        for (key, button) in [("X", Some("cross")), ("F", Some("triangle")), ("WheelUp", None), ("WheelDown", Some("triangle")), ("W", Some("left-up")), ("Space", Some("cross"))] {
            assert_eq!(button_of(&foot, key), button, "{key}");
        }
        assert_eq!(parse("# nothing\n[kart]\nSpace = r1\n"), None);
    }

    #[test]
    fn writes_only_the_gta_profile_and_reads_it_back() {
        for foot in [suggested_foot(), parse(TEXT).unwrap(), binds(&[("G", "r2"), ("[", "ps")]), vec![]] {
            let new = replace(TEXT, &foot);
            assert_eq!(sorted(parse(&new).unwrap()), sorted(on_ps5(&foot)));
            assert!(new.starts_with("# notes\n# Mouse1 = r2\n\nPPSA01547 = gta6 "));
            assert!(new.ends_with("\n[kart]\nbase = driving\nSpace = r1\n") && new.contains("# my note\n") && new.contains("# PPSA97510 = standard\n"));
            assert_eq!(new.matches("[gta6]").count(), 1);
            assert_eq!(replace(&new, &foot), new);
        }
        let tilt = replace("[gta6]\nbase = shooter\nWheelLeft = none\nF10 = ps\nQ = r1\n[kart]\n", &[]);
        assert!(tilt.contains("\nWheelLeft = none\nF10 = ps\n[kart]") && !tilt.contains("Q = r1"));
        assert_eq!(parse("[gta6]\nbase = action\n"), None);
        let new = replace("# PPSA01547 = shooter   # Grand Theft Auto VI\n", &suggested_foot());
        assert!(new.contains("\nPPSA01547 = gta6") && !new.contains("T = "));
    }

    #[test]
    fn refuses_bad_layouts() {
        let bad = |foot: &[(&str, &str)], car: &[(&str, &str)]| check(&binds(foot), &binds(car)).unwrap_err();
        assert!(bad(&[("Q", "r1"), ("q", "l1")], &[]).contains("twice"));
        for key in ["", "CapsLock", "F10", "F13", "Mouse6", "a = b", "x\ny", "é", "#", "Num10"] {
            assert!(check(&binds(&[(key, "r1")]), &[]).is_err(), "{key:?}");
        }
        assert!(bad(&[], &[("Q", "jump")]).contains("no action") && bad(&[], &[("Q", "heal")]).contains("no action"));
        assert!(bad(&[], &[("Alt", "r1")]).contains("Alt") && bad(&[("Mouse4", "heal")], &[]).contains("two buttons"));
        assert!(bad(&[("WheelUp", "r1")], &[]).contains("wheel"));
        assert_eq!(check(&binds(&[("WheelUp", "r1")]), &binds(&[("WheelUp", "r1"), ("WheelDown", "l1")])), Ok(()));
    }

    #[test]
    fn car_inputs_become_keys_that_do_it() {
        let maps = maps(&suggested_foot(), &suggested_car());
        let car = |name: &str| maps.car[by_name(name).unwrap()];
        let into = |name: &str| Turn::Into(by_name(name).unwrap());
        assert_eq!((car("W"), car("A"), car("F"), car("Mouse2")), (Turn::Itself, Turn::Itself, Turn::Itself, Turn::Itself));
        assert_eq!((car("Mouse1"), car("Mouse3"), car("Q")), (into("Q"), Turn::Nothing, into("Left")));
        assert_eq!((car("Space"), car("E"), car("4")), (into("Enter"), into("]"), Turn::Itself));
        assert_eq!((car("H"), car("X"), car("B")), (Turn::Itself, into("H"), Turn::Both(by_name("Z").unwrap(), by_name("P").unwrap(), 450)));
        assert!(matches!(car("V"), Turn::Both(..)) && maps.foot[by_name("W").unwrap()] == Turn::Itself);
        assert!(maps.foot.iter().filter(|t| matches!(t, Turn::Both(..))).count() == 5);
    }

    #[test]
    fn instant_driving_presses_walking_keys() {
        let id = |name: &str| by_name(name).unwrap();
        let maps = maps(&suggested_foot(), &suggested_car());
        let car = |name: &str| maps.instant[id(name)];
        assert_eq!((car("W"), car("S"), car("Ctrl")), (Turn::Into(id("3")), Turn::Into(id("1")), Turn::Into(id("["))));
        assert_eq!((car("A"), car("D"), car("Space"), car("Num8")), (Turn::Itself, Turn::Itself, Turn::Itself, Turn::Itself));
        assert_eq!((car("Mouse1"), car("Mouse3"), car("3")), (Turn::Into(id("Q")), Turn::Nothing, Turn::Nothing));
        // A layout from before 1.3 has no key for half: Ctrl must not become the headlights.
        let old: Vec<Bind> = suggested_foot().into_iter().filter(|b| b.button != "half").collect();
        assert_eq!(super::maps(&old, &suggested_car()).instant[id("Ctrl")], Turn::Nothing);
        assert!(complete(old, &suggested_car()).unwrap().iter().any(|b| b.button == "half"));
    }

    #[test]
    fn spare_keys_fill_the_gaps() {
        let (foot, car) = (binds(&[("W", "left-up")]), binds(&[("Up", "left-up"), ("Mouse1", "touchpad")]));
        let full = complete(foot, &car).unwrap();
        assert_eq!(full[1..], binds(&[("]", "left-up"), ("[", "touchpad")]));
        assert!(matches!(maps(&full, &car).car[by_name("Up").unwrap()], Turn::Into(_)));
    }
}
