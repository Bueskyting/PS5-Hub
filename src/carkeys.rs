//! The part of the GTA 6 key layouts that the PS5 can't do. ProsperoSunshine's Caps Lock car mode only changes W A S D,
//! Space and Ctrl and eases gas and steering in over 0.2 s, and one key presses one button. With instant driving that mode
//! stays off: Caps Lock is kept from the PS5 and all of driving happens here. So while Moonlight's stream is in front, inputs that should do
//! something else are turned into keys that do it (see `keys::maps`). The hooks exist only while the stream is in front.
//! Nothing is recorded.
use crate::keys::{self, Map, Maps, Turn, KEYS as TABLE};
use std::sync::{atomic::{AtomicBool, Ordering::Relaxed}, RwLock};
use std::time::{Duration, Instant};
use std::{cell::RefCell, mem::zeroed, ptr::null_mut};
use windows_sys::Win32::Foundation::{CloseHandle, HWND, LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Threading::*;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

static ON: AtomicBool = AtomicBool::new(false);
/// Counts from the next stream on, because the PS5 can be in its car mode now.
static INSTANT: AtomicBool = AtomicBool::new(true);
static MAPS: RwLock<Maps> = RwLock::new(Maps::new());

/// How long the app holds a key that it only taps, and the pause after it.
const TAP: Duration = Duration::from_millis(60);
const CAPS_LOCK: u16 = 0x3A;

pub fn enable(on: bool, instant: bool) {
    ON.store(on, Relaxed);
    INSTANT.store(instant, Relaxed);
}

pub fn set_maps(maps: Maps) {
    *MAPS.write().unwrap() = maps;
}

#[derive(Clone, Copy, PartialEq, Debug, Default)]
enum Held {
    #[default]
    No,
    /// Holds a key: its own, or another one instead.
    Key(usize),
    /// Holds nothing; its release stays here too.
    Nothing,
    /// Moonlight saw it go down, but it no longer counts.
    Loose,
}

/// What happens to an input: whether Moonlight may see it, and which keys are pressed (true) or released instead.
#[derive(PartialEq, Debug, Default)]
struct Outcome {
    swallow: bool,
    send: Vec<(usize, bool)>,
    /// Hold the first key, press the second after this many milliseconds.
    both: Option<(usize, usize, u16)>,
}

struct CarKeys {
    car: bool,
    /// Driving without the PS5's car mode, which then doesn't hear of a switch.
    instant: bool,
    caps: bool,
    /// Alt is down: the player reaches for a Moonlight shortcut such as Ctrl+Alt+Shift+Q, so keys are themselves.
    alt: bool,
    held: [Held; TABLE.len()],
    /// How many inputs hold each key.
    count: [u8; TABLE.len()],
}

impl Default for CarKeys {
    fn default() -> Self {
        CarKeys { car: false, instant: false, caps: false, alt: false, held: [Held::No; TABLE.len()], count: [0; TABLE.len()] }
    }
}

impl CarKeys {
    fn caps_lock(&mut self, down: bool) -> Vec<(usize, bool)> {
        let send = if down && !self.caps { self.switch() } else { vec![] };
        self.caps = down;
        send
    }

    fn map<'a>(&self, maps: &'a Maps) -> &'a Map {
        match (self.car, self.instant) {
            (false, _) => &maps.foot,
            (true, false) => &maps.car,
            (true, true) => &maps.instant,
        }
    }

    /// Walking to driving or back. The PS5 lets everything go at that moment, and so does this.
    fn switch(&mut self) -> Vec<(usize, bool)> {
        self.car = !self.car;
        let mut send = self.let_go(false);
        if self.instant {
            // The PS5 doesn't know, so it has to be told. Mouse buttons go up when the player lets go.
            for input in (0..TABLE.len()).filter(|i| TABLE[*i].1 != 0) {
                if self.held[input] == Held::Loose {
                    self.held[input] = Held::Nothing;
                    send.push((input, false));
                }
            }
        }
        send
    }

    fn alt(&mut self, down: bool) -> Vec<(usize, bool)> {
        let send = if down && !self.alt { self.let_go(true) } else { vec![] };
        self.alt = down;
        send
    }

    /// Releases every key that is held in place of another. With modifiers, Ctrl and Shift become themselves again.
    fn let_go(&mut self, modifiers: bool) -> Vec<(usize, bool)> {
        let mut send = vec![];
        for input in 0..TABLE.len() {
            let held = self.held[input];
            if let Held::Key(key) = held {
                self.count[key] -= 1;
                if key != input && self.count[key] == 0 {
                    send.push((key, false));
                }
            }
            self.held[input] = match held {
                Held::No | Held::Loose => held,
                Held::Key(key) if key == input => Held::Loose,
                _ if modifiers && matches!(TABLE[input].0, "Shift" | "Ctrl") => {
                    send.push((input, true));
                    Held::Loose
                }
                _ => Held::Nothing,
            };
        }
        send
    }

    fn input(&mut self, input: usize, down: bool, maps: &Maps) -> Outcome {
        let pass = Outcome::default();
        if !down {
            return match std::mem::take(&mut self.held[input]) {
                Held::No | Held::Loose => pass,
                Held::Nothing => Outcome { swallow: true, ..pass },
                Held::Key(key) => {
                    self.count[key] -= 1;
                    let last = self.count[key] == 0;
                    let own = key == input;
                    Outcome { swallow: !(own && last), send: if last && !own { vec![(key, false)] } else { vec![] }, both: None }
                }
            };
        }
        match self.held[input] {
            Held::No => {}
            // The keyboard repeats a held key.
            Held::Loose => return pass,
            Held::Key(key) => return Outcome { swallow: key != input, ..pass },
            Held::Nothing => return Outcome { swallow: true, ..pass },
        }
        let turn = if self.alt { Turn::Itself } else { self.map(maps)[input] };
        let key = match turn {
            Turn::Itself => input,
            Turn::Into(key) => key,
            Turn::Nothing | Turn::Both(..) => {
                self.held[input] = Held::Nothing;
                let both = if let Turn::Both(hold, press, wait) = turn { Some((hold, press, wait)) } else { None };
                return Outcome { swallow: true, both, ..pass };
            }
        };
        self.held[input] = Held::Key(key);
        self.count[key] += 1;
        let first = self.count[key] == 1;
        Outcome { swallow: !(key == input && first), send: if first && key != input { vec![(key, true)] } else { vec![] }, both: None }
    }
}

#[derive(Default)]
struct Hooked {
    keys: CarKeys,
    /// Mouse buttons to release inside Moonlight, which reads the mouse directly and sees also the clicks kept from it.
    cancel: Vec<usize>,
    /// Keys to press (true) or release later, in order.
    taps: Vec<(Instant, usize, bool)>,
    f10: bool,
    /// Part of a wheel step so far; fine wheels report less than a whole one (120).
    wheel: i32,
}

impl Hooked {
    /// Lets go of tapped keys, and forgets those not pressed yet.
    fn stop_taps(&mut self) -> Vec<(usize, bool)> {
        let mut send = vec![];
        for (i, (_, key, down)) in self.taps.iter().enumerate() {
            let pressed = !down && !self.taps[..i].iter().any(|t| t.1 == *key && t.2);
            if pressed {
                self.keys.count[*key] = self.keys.count[*key].saturating_sub(1);
                send.extend((self.keys.count[*key] == 0).then_some((*key, false)));
            }
        }
        self.taps.clear();
        send
    }

    fn switch_or(&mut self, change: impl FnOnce(&mut CarKeys) -> Vec<(usize, bool)>) -> Vec<(usize, bool)> {
        let before = (self.keys.car, self.keys.alt);
        let mut send = change(&mut self.keys);
        if before != (self.keys.car, self.keys.alt) {
            send.extend(self.stop_taps());
        }
        send
    }
}

thread_local!(static STATE: RefCell<Hooked> = RefCell::default());

fn press(key: usize, down: bool) {
    press_code(TABLE[key].1, down);
}

fn press_code(code: u16, down: bool) {
    unsafe {
        let mut input: INPUT = zeroed();
        input.r#type = INPUT_KEYBOARD;
        input.Anonymous.ki.wScan = code & 0xFF;
        input.Anonymous.ki.dwFlags = KEYEVENTF_SCANCODE | if code > 0xFF { KEYEVENTF_EXTENDEDKEY } else { 0 } | if down { 0 } else { KEYEVENTF_KEYUP };
        SendInput(1, &input, size_of::<INPUT>() as i32);
    }
}

/// One of Moonlight's own shortcuts: Ctrl+Alt+Shift and a key.
pub fn shortcut(key: &str) {
    let codes = [0x1D, 0x38, 0x2A, TABLE[keys::by_name(key).unwrap()].1];
    for (down, order) in [(true, [0, 1, 2, 3]), (false, [3, 2, 1, 0])] {
        order.iter().for_each(|i| press_code(codes[*i], down));
    }
}

fn press_all(keys: Vec<(usize, bool)>) {
    keys.into_iter().for_each(|(key, down)| press(key, down));
}

fn release_button(input: usize) {
    let (flag, data) = match TABLE[input].0 {
        "Mouse1" => (MOUSEEVENTF_LEFTUP, 0),
        "Mouse2" => (MOUSEEVENTF_MIDDLEUP, 0),
        "Mouse3" => (MOUSEEVENTF_RIGHTUP, 0),
        "Mouse4" => (MOUSEEVENTF_XUP, 1),
        _ => (MOUSEEVENTF_XUP, 2),
    };
    unsafe {
        let mut input: INPUT = zeroed();
        input.r#type = INPUT_MOUSE;
        input.Anonymous.mi.dwFlags = flag;
        input.Anonymous.mi.mouseData = data as _;
        SendInput(1, &input, size_of::<INPUT>() as i32);
    }
}

/// True when the input must not reach Moonlight.
fn handle(input: usize, down: bool) -> bool {
    let outcome = STATE.with_borrow_mut(|s| {
        let outcome = s.keys.input(input, down, &MAPS.read().unwrap());
        if let (Some((hold, press, wait)), true) = (outcome.both, s.taps.is_empty()) {
            let now = Instant::now();
            let press_at = now + Duration::from_millis(wait as u64);
            s.taps.extend([(now, hold, true), (press_at, press, true), (press_at + 2 * TAP, press, false), (press_at + 3 * TAP, hold, false)]);
            unsafe { PostThreadMessageW(GetCurrentThreadId(), WM_APP, 0, 0) };
        }
        outcome
    });
    press_all(outcome.send);
    outcome.swallow
}

/// Input that programs make is left alone, this app's own above all. Debug builds take a test's marked input.
fn from_player(injected: bool, mark: usize) -> bool {
    !injected || (cfg!(debug_assertions) && mark == 0x505335)
}

unsafe extern "system" fn keyboard(code: i32, message: WPARAM, data: LPARAM) -> LRESULT {
    let key = &*(data as *const KBDLLHOOKSTRUCT);
    // Windows lifts Shift by itself around number pad keys, marked by this bit. The game should not notice.
    if code == HC_ACTION as i32 && key.scanCode & 0x200 != 0 && matches!(key.vkCode as u16, VK_SHIFT | VK_LSHIFT | VK_RSHIFT) {
        return 1;
    }
    if code == HC_ACTION as i32 && from_player(key.flags & LLKHF_INJECTED != 0, key.dwExtraInfo) {
        let down = matches!(message as u32, WM_KEYDOWN | WM_SYSKEYDOWN);
        let swallow = match key.vkCode as u16 {
            VK_CAPITAL => {
                press_all(STATE.with_borrow_mut(|s| s.switch_or(|k| k.caps_lock(down))));
                STATE.with_borrow(|s| s.keys.instant)
            }
            VK_LMENU | VK_RMENU => {
                press_all(STATE.with_borrow_mut(|s| s.switch_or(|k| k.alt(down))));
                false
            }
            VK_F10 => {
                let first = STATE.with_borrow_mut(|s| !std::mem::replace(&mut s.f10, down) && down);
                if first && STATE.with_borrow(|s| s.keys.instant) {
                    // Only the PS5 can be out of step here, if it heard a Caps Lock before the app listened.
                    press_code(CAPS_LOCK, true);
                    press_code(CAPS_LOCK, false);
                } else if first {
                    press_all(STATE.with_borrow_mut(|s| s.switch_or(CarKeys::switch)));
                }
                true
            }
            other => {
                // Windows marks right Shift as an extended key here, which it isn't.
                let extended = key.flags & LLKHF_EXTENDED != 0 && other != VK_RSHIFT;
                keys::by_code(key.scanCode as u16 & 0xFF | if extended { 0xE000 } else { 0 }).is_some_and(|k| handle(k, down))
            }
        };
        if swallow {
            return 1;
        }
    }
    CallNextHookEx(null_mut(), code, message, data)
}

unsafe extern "system" fn mouse(code: i32, message: WPARAM, data: LPARAM) -> LRESULT {
    // Movement comes up to thousands of times a second, so it leaves first.
    if code == HC_ACTION as i32 && message as u32 != WM_MOUSEMOVE {
        let event = &*(data as *const MSLLHOOKSTRUCT);
        let side = (event.mouseData >> 16) as i16;
        let button = match message as u32 {
            _ if !from_player(event.flags & LLMHF_INJECTED != 0, event.dwExtraInfo) => None,
            WM_LBUTTONDOWN => Some(("Mouse1", true)),
            WM_LBUTTONUP => Some(("Mouse1", false)),
            WM_MBUTTONDOWN => Some(("Mouse2", true)),
            WM_MBUTTONUP => Some(("Mouse2", false)),
            WM_RBUTTONDOWN => Some(("Mouse3", true)),
            WM_RBUTTONUP => Some(("Mouse3", false)),
            WM_XBUTTONDOWN => Some((if side == 1 { "Mouse4" } else { "Mouse5" }, true)),
            WM_XBUTTONUP => Some((if side == 1 { "Mouse4" } else { "Mouse5" }, false)),
            WM_MOUSEWHEEL if side != 0 => {
                wheel(side as i32);
                None
            }
            _ => None,
        };
        if let Some((name, down)) = button {
            let input = keys::by_name(name).unwrap();
            // While Moonlight shows the pointer, a click is for its window: it takes the mouse back.
            if (!down || !pointer_shows()) && handle(input, down) {
                if down {
                    STATE.with_borrow_mut(|s| s.cancel.push(input));
                    PostThreadMessageW(GetCurrentThreadId(), WM_APP, 0, 0);
                }
                return 1;
            }
        }
    }
    CallNextHookEx(null_mut(), code, message, data)
}

fn pointer_shows() -> bool {
    unsafe {
        let mut info: CURSORINFO = zeroed();
        info.cbSize = size_of::<CURSORINFO>() as u32;
        GetCursorInfo(&mut info) != 0 && info.flags & CURSOR_SHOWING != 0 && !info.hCursor.is_null()
    }
}

/// Moonlight can't be kept from seeing the wheel, so in a car it can only do something when it does nothing on foot.
fn wheel(delta: i32) {
    let step = STATE.with_borrow_mut(|s| {
        s.wheel = if s.wheel.signum() == -delta.signum() { delta } else { s.wheel + delta };
        let step = s.wheel / 120;
        s.wheel %= 120;
        step
    });
    let input = keys::by_name(if step > 0 { "WheelUp" } else { "WheelDown" }).unwrap();
    if step == 0 {
        return;
    }
    let Turn::Into(key) = STATE.with_borrow(|s| CarKeys { car: true, instant: s.keys.instant, ..CarKeys::default() }.map(&MAPS.read().unwrap())[input]) else { return };
    STATE.with_borrow_mut(|s| {
        if s.keys.car && !s.keys.alt && s.taps.len() < 8 {
            let start = s.taps.last().map_or(Instant::now(), |t| t.0 + TAP);
            s.taps.extend([(start, key, true), (start + TAP, key, false)]);
        }
    });
    unsafe { PostThreadMessageW(GetCurrentThreadId(), WM_APP, 0, 0) };
}

/// Presses and releases what is due. Returns how long to sleep, in milliseconds.
fn due() -> u32 {
    let (cancel, send, wait) = STATE.with_borrow_mut(|s| {
        let now = Instant::now();
        let ready = s.taps.iter().take_while(|t| t.0 <= now).count();
        let mut send = vec![];
        for (_, key, down) in s.taps.drain(..ready).collect::<Vec<_>>() {
            // A key that something else holds stays as it is.
            let count = &mut s.keys.count[key];
            if down {
                *count += 1;
                send.extend((*count == 1).then_some((key, true)));
            } else {
                *count = count.saturating_sub(1);
                send.extend((*count == 0).then_some((key, false)));
            }
        }
        let wait = s.taps.first().map_or(250, |t| t.0.saturating_duration_since(now).as_millis() as u32 + 1);
        (std::mem::take(&mut s.cancel), send, wait)
    });
    cancel.into_iter().for_each(release_button);
    press_all(send);
    wait.min(250)
}

fn process_name(window: HWND) -> String {
    unsafe {
        let mut id = 0;
        GetWindowThreadProcessId(window, &mut id);
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, id);
        if process.is_null() {
            return String::new();
        }
        let (mut name, mut length) = ([0u16; 1024], 1024);
        let ok = QueryFullProcessImageNameW(process, 0, name.as_mut_ptr(), &mut length);
        CloseHandle(process);
        let path = String::from_utf16_lossy(&name[..if ok != 0 { length as usize } else { 0 }]);
        path.rsplit('\\').next().unwrap_or_default().to_lowercase()
    }
}

/// Moonlight's menus are a different kind of window than its stream.
pub fn is_stream(window: HWND) -> bool {
    let mut class = [0u16; 16];
    let length = unsafe { GetClassNameW(window, class.as_mut_ptr(), 16) };
    String::from_utf16_lossy(&class[..length.max(0) as usize]) == "SDL_app" && process_name(window) == "moonlight.exe"
}

/// Moonlight's open stream, if there is one.
pub fn stream_window() -> Option<HWND> {
    unsafe extern "system" fn each(window: HWND, found: LPARAM) -> i32 {
        if IsWindowVisible(window) != 0 && is_stream(window) {
            *(found as *mut HWND) = window;
            return 0;
        }
        1
    }
    let mut found: HWND = null_mut();
    unsafe { EnumWindows(Some(each), &mut found as *mut HWND as LPARAM) };
    (!found.is_null()).then_some(found)
}

/// Watches for the stream. Low-level hooks run on the thread that set them, so it gets one of its own, at high priority.
pub fn start() {
    std::thread::spawn(|| unsafe {
        SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_HIGHEST);
        let (mut hooks, mut stream): (Option<[HHOOK; 2]>, HWND) = (None, null_mut());
        let mut last: HWND = null_mut();
        let mut last_is_stream = false;
        loop {
            let front = GetForegroundWindow();
            if front != last {
                (last, last_is_stream) = (front, is_stream(front));
            }
            let wanted = ON.load(Relaxed) && last_is_stream;
            if wanted && hooks.is_none() {
                if front != stream {
                    stream = front;
                    STATE.with_borrow_mut(|s| *s = Hooked { keys: CarKeys { instant: INSTANT.load(Relaxed), ..CarKeys::default() }, ..Hooked::default() }); // the PS5 starts each stream on foot
                }
                let module = GetModuleHandleW(null_mut());
                hooks = Some([SetWindowsHookExW(WH_KEYBOARD_LL, Some(keyboard), module, 0), SetWindowsHookExW(WH_MOUSE_LL, Some(mouse), module, 0)]);
            } else if !wanted {
                if let Some(set) = hooks.take() {
                    set.into_iter().filter(|h| !h.is_null()).for_each(|h| {
                        UnhookWindowsHookEx(h);
                    });
                    STATE.with_borrow_mut(|s| {
                        let mut send = s.keys.let_go(false);
                        send.extend(s.stop_taps());
                        s.keys = CarKeys { car: s.keys.car, instant: s.keys.instant, ..CarKeys::default() };
                        (s.f10, s.wheel) = (false, 0);
                        press_all(send);
                    });
                }
            }
            MsgWaitForMultipleObjects(0, null_mut(), 0, due(), QS_ALLINPUT);
            let mut message: MSG = zeroed();
            while PeekMessageW(&mut message, null_mut(), 0, 0, PM_REMOVE) != 0 {
                DispatchMessageW(&message);
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::keys::by_name;

    fn id(name: &str) -> usize {
        by_name(name).unwrap()
    }

    /// Left button shoots with G, right does nothing, E is the horn (Shift), Shift and Ctrl crouch (H), Q is also Shift.
    fn map() -> Maps {
        let mut maps = Maps::new();
        for (from, to) in [("Mouse1", "G"), ("E", "Shift"), ("Q", "Shift"), ("Ctrl", "H"), ("Shift", "H")] {
            maps.car[id(from)] = Turn::Into(id(to));
        }
        maps.car[id("Mouse3")] = Turn::Nothing;
        maps.foot[id("T")] = Turn::Both(id("Right"), id("G"), 450);
        maps
    }

    fn driving() -> CarKeys {
        let mut k = CarKeys::default();
        for down in [true, true, false] {
            assert_eq!(k.caps_lock(down), []);
        }
        assert!(k.car);
        k
    }

    fn turned(key: &str, down: bool) -> Outcome {
        Outcome { swallow: true, send: vec![(id(key), down)], both: None }
    }

    const QUIET: Outcome = Outcome { swallow: true, send: vec![], both: None };
    const PASS: Outcome = Outcome { swallow: false, send: vec![], both: None };

    #[test]
    fn on_foot_only_two_button_keys_change() {
        let mut k = CarKeys::default();
        let both = Some((id("Right"), id("G"), 450));
        assert_eq!(k.input(id("T"), true, &map()), Outcome { swallow: true, both, ..PASS });
        assert_eq!((k.input(id("T"), true, &map()), k.input(id("T"), false, &map())), (QUIET, QUIET));
        for input in (0..TABLE.len()).filter(|i| *i != id("T")) {
            assert_eq!((k.input(input, true, &map()), k.input(input, false, &map())), (PASS, PASS));
        }
    }

    #[test]
    fn in_a_car() {
        let (mut k, m) = (driving(), map());
        assert_eq!((k.input(id("Mouse1"), true, &m), k.input(id("Mouse1"), false, &m)), (turned("G", true), turned("G", false)));
        assert_eq!((k.input(id("Mouse3"), true, &m), k.input(id("Mouse3"), false, &m)), (QUIET, QUIET));
        assert_eq!((k.input(id("F"), true, &m), k.input(id("F"), false, &m)), (PASS, PASS));
        assert_eq!((k.input(id("E"), true, &m), k.input(id("E"), true, &m)), (turned("Shift", true), QUIET));
    }

    #[test]
    fn two_inputs_with_one_effect_release_it_together() {
        let (mut k, m) = (driving(), map());
        assert_eq!(k.input(id("E"), true, &m), turned("Shift", true));
        assert_eq!(k.input(id("Q"), true, &m), QUIET);
        assert_eq!(k.input(id("E"), false, &m), QUIET);
        assert_eq!(k.input(id("Q"), false, &m), turned("Shift", false));
        // The same with a key that is itself: H held by Ctrl, then pressed as H.
        assert_eq!(k.input(id("Ctrl"), true, &m), turned("H", true));
        assert_eq!(k.input(id("H"), true, &m), QUIET);
        assert_eq!(k.input(id("Ctrl"), false, &m), QUIET);
        assert_eq!(k.input(id("H"), false, &m), PASS);
    }

    #[test]
    fn switching_while_holding() {
        let (mut k, m) = (CarKeys::default(), map());
        assert_eq!(k.input(id("Mouse1"), true, &m), PASS);
        assert_eq!(k.caps_lock(true), []);
        assert_eq!(k.input(id("Mouse1"), false, &m), PASS);
        k.caps_lock(false);
        k.input(id("Mouse1"), true, &m);
        assert_eq!(k.caps_lock(true), [(id("G"), false)]);
        assert_eq!(k.input(id("Mouse1"), false, &m), QUIET);
        assert!(k.count.iter().all(|c| *c == 0));
    }

    #[test]
    fn instant_driving_tells_the_ps5_what_to_let_go() {
        let mut m = map();
        m.instant[id("W")] = Turn::Into(id("3"));
        let mut k = CarKeys { instant: true, ..CarKeys::default() };
        assert_eq!((k.input(id("W"), true, &m), k.input(id("Mouse1"), true, &m)), (PASS, PASS));
        assert_eq!(k.caps_lock(true), [(id("W"), false)]);
        // W is still down: its repeats and its release stay here, and pressed again it is the gas.
        assert_eq!((k.input(id("W"), true, &m), k.input(id("W"), false, &m), k.input(id("Mouse1"), false, &m)), (QUIET, QUIET, PASS));
        assert_eq!(k.input(id("W"), true, &m), turned("3", true));
        k.caps_lock(false);
        assert_eq!((k.caps_lock(true), k.input(id("W"), false, &m)), (vec![(id("3"), false)], QUIET));
        assert!(!k.car && k.count.iter().all(|c| *c == 0));
    }

    #[test]
    fn moonlight_shortcuts_work_in_a_car() {
        let (mut k, m) = (driving(), map());
        k.input(id("Ctrl"), true, &m);
        // Ctrl was held as H; with Alt it is Ctrl again, and Shift and Q are themselves.
        assert_eq!(k.alt(true), [(id("H"), false), (id("Ctrl"), true)]);
        assert_eq!((k.input(id("Shift"), true, &m), k.input(id("Q"), true, &m)), (PASS, PASS));
        for key in ["Q", "Shift", "Ctrl"] {
            assert_eq!(k.input(id(key), false, &m), PASS);
        }
        assert_eq!(k.alt(false), []);
        assert_eq!(k.input(id("Q"), true, &m), turned("Shift", true));
    }

    #[test]
    fn a_switch_stops_tapped_keys() {
        let mut s = Hooked::default();
        let (now, right, g) = (Instant::now(), id("Right"), id("G"));
        s.keys.count[right] = 1; // Right is down, G still to come
        s.taps = vec![(now, g, true), (now, g, false), (now, right, false)];
        assert_eq!(s.switch_or(|k| k.caps_lock(true)), [(right, false)]);
        assert!(s.taps.is_empty() && s.keys.count.iter().all(|c| *c == 0));
        s.taps = vec![(now, g, true), (now, g, false)];
        assert_eq!((s.switch_or(|k| k.caps_lock(false)), s.taps.len()), (vec![], 2));
    }
}
