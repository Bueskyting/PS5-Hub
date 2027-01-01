//! The PS5's screen inside the hub. Moonlight itself draws it, in its own window: this starts Moonlight, takes the frame
//! off that window and keeps it over the hub's stage. So the picture, the sound and the mouse are as quick as in
//! Moonlight alone, and the car keys work as they do there.
use crate::{carkeys, config::*, ps5};
use std::os::windows::{io::AsRawHandle, process::CommandExt};
use std::process::{Child, Command, Stdio};
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};
use std::{ptr::null_mut, thread};
use windows_sys::Win32::Foundation::{HWND, LPARAM, POINT, RECT};
use windows_sys::Win32::Graphics::Gdi::{ClientToScreen, GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST};
use windows_sys::Win32::System::JobObjects::*;
use windows_sys::Win32::System::Threading::CREATE_NO_WINDOW;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

const HOST_PORT: u16 = 47989;
const HOST_OFF: &str = "The PS5 isn't streaming yet. Open ProsperoSunshine on the PS5, choose Start host, then try again.";
/// How long Moonlight may take before its own window is shown, which then says what is wrong.
const PATIENCE: Duration = Duration::from_secs(12);
const POLL: Duration = Duration::from_millis(150);

/// ProsperoSunshine puts a space in front to sort it first, and Moonlight only starts the exact name.
const PS5_SCREEN: &str = " PS5 Screen";

/// What the hub's page is told.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum State {
    On,
    /// No picture yet, and Moonlight's own window shows why.
    Stuck,
    Ended { seen: bool },
}

/// Places on the screen, as left, top, width and height.
type Place = (i32, i32, i32, i32);

struct Screen {
    /// Set from the start of Moonlight until it has ended.
    moonlight: Option<Child>,
    hub: usize,
    stream: usize,
    /// The stage, inside the hub's window. None while the hub shows something else.
    stage: Option<Place>,
    /// The user ended it, so there is nothing to explain.
    stopped: bool,
}

static SCREEN: Mutex<Screen> = Mutex::new(Screen { moonlight: None, hub: 0, stream: 0, stage: None, stopped: false });

fn screen() -> MutexGuard<'static, Screen> {
    SCREEN.lock().unwrap_or_else(|e| e.into_inner())
}

fn arguments(config: &Config) -> Vec<String> {
    let mode = if config.start_full_screen { "borderless" } else { "windowed" };
    let bitrate = (config.bitrate_mbps * 1000).to_string();
    // The least delay: H.264, which works on 14.42, and nothing that waits for the monitor.
    ["stream", &config.host, PS5_SCREEN, "--1080", "--fps", "60", "--bitrate", &bitrate, "--video-codec", "H.264", "--no-vsync", "--no-frame-pacing", "--display-mode", mode]
        .map(String::from)
        .into()
}

pub fn hub() -> isize {
    screen().hub as isize
}

pub fn set_hub(window: isize) {
    screen().hub = window as usize;
}

/// Starts the stream, or goes back to it if it is open. `tell` hears how it goes on.
pub fn play(config: &Config, tell: impl Fn(State) + Send + 'static) -> Result<(), String> {
    let mut now = screen();
    if now.moonlight.is_some() {
        if now.stream != 0 {
            unsafe { SetForegroundWindow(now.stream as HWND) };
            tell(State::On);
        }
        return Ok(());
    }
    if carkeys::stream_window().is_some() {
        return Err("Moonlight is already open outside the hub. Close it first, then press Play again.".into());
    }
    let folder = app_dir().join(&config.moonlight);
    let exe = folder.join("Moonlight.exe");
    if !exe.is_file() {
        return Err(format!("Moonlight.exe isn't in {}. Set its folder in Settings.", folder.display()));
    }
    if !ps5::is_open(&config.host, HOST_PORT) {
        return Err(HOST_OFF.into());
    }
    // Portable Moonlight looks for its settings and pairing in the folder it starts in.
    let child = Command::new(exe).current_dir(folder).args(arguments(config)).creation_flags(CREATE_NO_WINDOW).stdout(Stdio::null()).stderr(Stdio::null()).spawn();
    let child = child.map_err(|e| format!("Moonlight didn't start: {e}"))?;
    end_with_app(&child);
    let id = child.id();
    (now.moonlight, now.stream, now.stopped) = (Some(child), 0, false);
    drop(now);
    thread::spawn(move || watch(id, tell));
    Ok(())
}

/// Follows one run of Moonlight from its start to its end.
fn watch(id: u32, tell: impl Fn(State)) {
    let start = Instant::now();
    let (mut seen, mut stuck, mut size, mut front) = (false, false, (0, 0), 0);
    let mut hidden: Vec<HWND> = vec![];
    loop {
        let mut now = screen();
        if !matches!(now.moonlight.as_mut().map(|m| m.try_wait()), Some(Ok(None))) {
            (now.moonlight, now.stream) = (None, 0);
            let (hub, seen) = (now.hub as HWND, seen || now.stopped);
            drop(now);
            if seen && unsafe { GetForegroundWindow() }.is_null() {
                unsafe { SetForegroundWindow(hub) };
            }
            return tell(State::Ended { seen });
        }
        let hub = now.hub as HWND;
        if now.stream != 0 && unsafe { IsWindow(now.stream as HWND) } == 0 {
            now.stream = 0; // Moonlight is closing
        }
        if now.stream == 0 {
            let (stream, menus) = windows_of(id);
            if let Some(stream) = stream {
                now.stream = stream as usize;
                drop(now);
                unsafe {
                    // Not a program of its own on the taskbar and in Alt+Tab: it belongs to the hub.
                    let more = GetWindowLongPtrW(stream, GWL_EXSTYLE);
                    SetWindowLongPtrW(stream, GWL_EXSTYLE, more & !(WS_EX_APPWINDOW as isize) | WS_EX_TOOLWINDOW as isize);
                }
                fit(true);
                if unsafe { GetForegroundWindow() } == hub || menus.contains(&unsafe { GetForegroundWindow() }) {
                    unsafe { SetForegroundWindow(stream) };
                }
                seen = true;
                tell(State::On);
                continue;
            }
            drop(now);
            if !seen && !stuck {
                stuck = start.elapsed() > PATIENCE;
                if !stuck {
                    menus.iter().for_each(|m| unsafe {
                        ShowWindowAsync(*m, SW_HIDE);
                    });
                    hidden.extend(menus);
                } else {
                    hidden.sort();
                    hidden.dedup();
                    hidden.iter().for_each(|m| unsafe {
                        ShowWindowAsync(*m, SW_SHOWNORMAL);
                    });
                }
                if stuck {
                    tell(State::Stuck);
                }
            }
            thread::sleep(if seen || stuck { POLL } else { Duration::from_millis(20) });
            continue;
        }
        let stream = now.stream as HWND;
        // While the hub is being resized Moonlight would set up its picture again and again, so that waits for a stop.
        let wanted = now.stage.map_or((0, 0), |s| (s.2, s.3));
        drop(now);
        fit(size == wanted);
        size = wanted;
        let was = std::mem::replace(&mut front, unsafe { GetForegroundWindow() } as usize);
        if front == stream as usize && was != front && !is_full(stream) {
            // A click on the picture brings the hub around it forward too.
            unsafe { SetWindowPos(hub, stream, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS) };
        }
        thread::sleep(POLL);
    }
}

/// Moonlight's stream, and its other windows that show.
fn windows_of(id: u32) -> (Option<HWND>, Vec<HWND>) {
    unsafe extern "system" fn each(window: HWND, found: LPARAM) -> i32 {
        let found = &mut *(found as *mut (u32, Option<HWND>, Vec<HWND>));
        let mut id = 0;
        GetWindowThreadProcessId(window, &mut id);
        if id == found.0 && IsWindowVisible(window) != 0 {
            if carkeys::is_stream(window) { found.1 = Some(window) } else { found.2.push(window) }
        }
        1
    }
    let mut found = (id, None, vec![]);
    unsafe { EnumWindows(Some(each), &mut found as *mut _ as LPARAM) };
    (found.1, found.2)
}

fn place_of(window: HWND) -> Place {
    let mut r: RECT = unsafe { std::mem::zeroed() };
    unsafe { GetWindowRect(window, &mut r) };
    (r.left, r.top, r.right - r.left, r.bottom - r.top)
}

/// Moonlight's own full screen: its window covers a whole monitor.
fn is_full(stream: HWND) -> bool {
    unsafe {
        let mut info: MONITORINFO = std::mem::zeroed();
        info.cbSize = size_of::<MONITORINFO>() as u32;
        GetMonitorInfoW(MonitorFromWindow(stream, MONITOR_DEFAULTTONEAREST), &mut info);
        let m = info.rcMonitor;
        place_of(stream) == (m.left, m.top, m.right - m.left, m.bottom - m.top)
    }
}

/// Lays the picture over the stage, unless it is in full screen. Without `whole` it only moves, which never waits for
/// Moonlight.
fn fit(whole: bool) {
    let now = screen();
    let (hub, stream, stage) = (now.hub as HWND, now.stream as HWND, now.stage);
    drop(now);
    if stream.is_null() || is_full(stream) {
        return;
    }
    unsafe {
        let stage = stage.filter(|_| IsIconic(hub) == 0);
        let Some((x, y, width, height)) = stage else {
            if IsWindowVisible(stream) != 0 {
                ShowWindowAsync(stream, SW_HIDE);
            }
            return;
        };
        let mut corner = POINT { x, y };
        ClientToScreen(hub, &mut corner);
        let mut how = SWP_NOZORDER | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS;
        let has = place_of(stream);
        let mut wanted = (corner.x, corner.y, width, height);
        if whole {
            let style = GetWindowLongPtrW(stream, GWL_STYLE);
            let plain = style & !((WS_CAPTION | WS_THICKFRAME | WS_SYSMENU | WS_MINIMIZEBOX | WS_MAXIMIZEBOX) as isize);
            if style != plain {
                SetWindowLongPtrW(stream, GWL_STYLE, plain);
                how |= SWP_FRAMECHANGED;
            }
        } else {
            (wanted.2, wanted.3) = (has.2, has.3);
        }
        if has != wanted || how & SWP_FRAMECHANGED != 0 {
            SetWindowPos(stream, null_mut(), wanted.0, wanted.1, wanted.2, wanted.3, how);
        }
        if IsWindowVisible(stream) == 0 {
            ShowWindowAsync(stream, SW_SHOWNOACTIVATE);
            raise();
        }
    }
}

/// Where the hub shows the picture now, or None.
pub fn set_stage(stage: Option<Place>) {
    screen().stage = stage;
    fit(false);
}

pub fn hub_moved() {
    fit(false);
}

/// The hub came to the front: the picture goes over it again, and in full screen it gets the keyboard back.
pub fn hub_in_front() {
    let stream = screen().stream as HWND;
    if !stream.is_null() && is_full(stream) {
        unsafe { SetForegroundWindow(stream) };
    } else {
        raise();
    }
}

fn raise() {
    let stream = screen().stream as HWND;
    if !stream.is_null() {
        unsafe { SetWindowPos(stream, HWND_TOP, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS) };
    }
}

/// Full screen and back, as Moonlight does it itself with Ctrl+Alt+Shift+X.
pub fn full_screen() {
    let stream = screen().stream as HWND;
    if !stream.is_null() && unsafe { SetForegroundWindow(stream) } != 0 {
        thread::sleep(Duration::from_millis(150));
        if unsafe { GetForegroundWindow() } == stream {
            carkeys::shortcut("X");
        }
    }
}

/// Ends the stream the way Moonlight's own close button does.
pub fn stop() {
    let mut now = screen();
    now.stopped = true;
    if now.stream != 0 {
        unsafe { PostMessageW(now.stream as HWND, WM_CLOSE, 0, 0) };
    } else if let Some(moonlight) = now.moonlight.as_mut() {
        let _ = moonlight.kill();
    }
}

/// Ends the stream and waits a moment, so that the PS5 hears of it. The job ends whatever is left.
pub fn close() {
    stop();
    let start = Instant::now();
    while screen().moonlight.is_some() && start.elapsed() < Duration::from_secs(3) {
        thread::sleep(Duration::from_millis(20));
    }
}

/// Windows closes this job when the app ends, however it ends, and Moonlight with it.
fn end_with_app(child: &Child) {
    unsafe {
        let job = CreateJobObjectW(std::ptr::null(), std::ptr::null()); // open until the app ends
        let mut limits: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
        limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        SetInformationJobObject(job, JobObjectExtendedLimitInformation, &limits as *const _ as _, size_of_val(&limits) as u32);
        AssignProcessToJobObject(job, child.as_raw_handle() as _);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn moonlight_gets_the_settings() {
        let line = arguments(&Config { host: "192.168.1.50".into(), bitrate_mbps: 25, ..Config::default() }).join(" ");
        assert_eq!(line, "stream 192.168.1.50  PS5 Screen --1080 --fps 60 --bitrate 25000 --video-codec H.264 --no-vsync --no-frame-pacing --display-mode windowed");
    }
}
