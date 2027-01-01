#![cfg_attr(not(test), windows_subsystem = "windows")]
//! The window: one web view for the hub's own page, and one per PS5 tool, made when the tool is first opened.
//! Only the hub's page can call the commands below; tool pages can't.
mod battery;
mod carkeys;
mod clock;
mod config;
mod ftp;
mod jobs;
mod keys;
mod moonlight;
mod ps3;
mod ps5;
mod report;
mod saves;
mod setup;
mod updates;
mod upload;

use config::Config;
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::num::NonZeroIsize;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Arc, Mutex, RwLock};
use std::{borrow::Cow, ptr::null_mut, thread, time::Duration};
use tao::dpi::{LogicalSize, PhysicalPosition, PhysicalSize};
use tao::event::{Event, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder, EventLoopProxy, EventLoopWindowTarget};
use tao::platform::windows::{IconExtWindows, WindowBuilderExtWindows, WindowExtWindows};
use tao::window::{Icon, Theme, Window, WindowBuilder};
use windows_sys::Win32::Foundation::{GetLastError, ERROR_ALREADY_EXISTS};
use windows_sys::Win32::System::Threading::CreateMutexW;
use windows_sys::Win32::UI::Shell::ShellExecuteW;
use windows_sys::Win32::UI::WindowsAndMessaging::{FindWindowW, MessageBoxW, SetForegroundWindow, ShowWindow, MB_DEFBUTTON2, MB_ICONWARNING, MB_YESNO, SW_RESTORE, SW_SHOWNOACTIVATE, SW_SHOWNORMAL};
use wry::dpi::{LogicalPosition, LogicalSize as WebSize, PhysicalPosition as WebPosition, PhysicalSize as WebPhysical};
use wry::http::Response;
use wry::raw_window_handle::{DisplayHandle, HandleError, HasDisplayHandle, HasWindowHandle, Win32WindowHandle, WindowHandle};
use wry::{DragDropEvent, NewWindowResponse, Rect, WebContext, WebView, WebViewBuilder, WebViewBuilderExtWindows};

const PAGE: &str = include_str!("../ui/index.html");
const NOTICE: &str = include_str!("../ui/notice.html");
/// How long a notice stays.
const NOTICE_TIME: Duration = Duration::from_secs(12);
const CLASS: &str = "PS5HubApp";

enum Message {
    /// Script for the hub's page: the answer to one of its calls.
    Script(String),
    Show { port: Option<u16>, stream: bool, area: Area },
    Reload(u16),
    Forget,
    Ready,
    /// A controller's battery is down to this many percent.
    Low(u8),
    EndNotice(u32),
}

#[derive(Deserialize, Clone, Copy, Default)]
struct Area {
    x: f64,
    y: f64,
    w: f64,
    h: f64,
}

impl Area {
    fn rect(self) -> Rect {
        Rect { position: LogicalPosition::new(self.x, self.y).into(), size: WebSize::new(self.w.max(1.0), self.h.max(1.0)).into() }
    }
}

#[derive(Deserialize)]
struct Call {
    id: u64,
    cmd: String,
    #[serde(default)]
    args: Value,
}

pub type Shared = Arc<RwLock<Config>>;

fn main() {
    if already_open() {
        return;
    }
    if let Err(e) = run() {
        let text = wide(&format!("PS5 Hub couldn't start.\n\n{e}"));
        unsafe { MessageBoxW(null_mut(), text.as_ptr(), wide("PS5 Hub").as_ptr(), 0x10) };
    }
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let shared: Shared = Arc::new(RwLock::new(Config::load()));
    let events = EventLoopBuilder::<Message>::with_user_event().build();
    let proxy = events.create_proxy();
    let window = WindowBuilder::new()
        .with_title("PS5 Hub")
        .with_window_classname(CLASS)
        .with_window_icon(Icon::from_resource(1, None).ok())
        .with_theme(Some(Theme::Dark))
        .with_inner_size(LogicalSize::new(1360.0, 860.0))
        .with_min_inner_size(LogicalSize::new(760.0, 560.0))
        .with_visible(false)
        .build(&events)?;
    moonlight::set_hub(window.hwnd());
    window.set_taskbar_icon(Icon::from_resource(1, None).ok());

    let mut context = WebContext::new(Some(config::app_dir().join("data")));
    let whole = |size: PhysicalSize<u32>| Rect { position: WebPosition::new(0, 0).into(), size: WebPhysical::new(size.width.max(1), size.height.max(1)).into() };
    let page = WebViewBuilder::new_with_web_context(&mut context)
        .with_bounds(whole(window.inner_size()))
        .with_background_color((35, 35, 39, 255))
        .with_custom_protocol("hub".into(), |_, _| {
            Response::builder().header("Content-Type", "text/html; charset=utf-8").header("Cache-Control", "no-store").body(Cow::Borrowed(PAGE.as_bytes())).unwrap()
        })
        .with_browser_accelerator_keys(false) // F5 would throw away unsaved keys
        .with_navigation_handler(|url| url.starts_with("http://hub.localhost") || url.starts_with("hub://"))
        .with_new_window_req_handler(|_, _| NewWindowResponse::Deny)
        .with_drag_drop_handler({
            let proxy = proxy.clone();
            move |event| {
                if let DragDropEvent::Drop { paths, .. } = event {
                    let _ = proxy.send_event(Message::Script(format!("dropped({})", json!(paths))));
                }
                true
            }
        })
        .with_ipc_handler({
            let (shared, proxy) = (shared.clone(), proxy.clone());
            move |request| answer(request.body(), &shared, &proxy)
        })
        .with_url("hub://localhost/")
        .build_as_child(&window)?;

    {
        let config = shared.read().unwrap();
        carkeys::enable(config.car_keys, config.instant_driving);
    }
    carkeys::start();
    thread::spawn({
        let shared = shared.clone();
        move || drop(load_keys(&shared))
    });

    battery::watch(shared.clone(), {
        let proxy = proxy.clone();
        move |news| {
            let _ = proxy.send_event(match news {
                battery::News::Now(pads) => Message::Script(format!("batteryIs({})", json!(pads))),
                battery::News::Low(level) => Message::Low(level),
            });
        }
    });

    let mut tools: HashMap<u16, WebView> = HashMap::new();
    let (mut notice, mut notices) = (vec![], 0); // at most one; it goes when it is dropped
    events.run(move |event, target, flow| {
        *flow = ControlFlow::Wait;
        match event {
            Event::WindowEvent { window_id, .. } if window_id != window.id() => {} // a notice, which only shows something
            Event::UserEvent(Message::Low(level)) => {
                notices += 1;
                notice.clear();
                notice.extend(show_notice(target, &window, &mut context, level));
                let (proxy, this) = (proxy.clone(), notices);
                thread::spawn(move || {
                    thread::sleep(NOTICE_TIME);
                    let _ = proxy.send_event(Message::EndNotice(this));
                });
            }
            Event::UserEvent(Message::EndNotice(which)) => {
                if which == notices {
                    notice.clear();
                }
            }
            Event::WindowEvent { event: WindowEvent::CloseRequested, .. } => {
                if jobs::busy() && !sure(window.hwnd(), "A copy is still running. Close PS5 Hub anyway?\n\nA game upload can go on later: upload the same game again.") {
                    return;
                }
                window.set_visible(false);
                tools.clear();
                notice.clear();
                moonlight::close();
                *flow = ControlFlow::Exit;
            }
            Event::WindowEvent { event: WindowEvent::Resized(size), .. } if size.width > 0 && size.height > 0 => {
                let _ = page.set_bounds(whole(size));
            }
            Event::WindowEvent { event: WindowEvent::Moved(_), .. } => moonlight::hub_moved(),
            Event::WindowEvent { event: WindowEvent::Focused(true), .. } => moonlight::hub_in_front(),
            Event::UserEvent(Message::Script(script)) => drop(page.evaluate_script(&script)),
            Event::UserEvent(Message::Ready) => {
                // Automated tests open the window off screen, without taking the keyboard from what's in front.
                if std::env::var_os("PS5_HUB_TEST").is_some_and(|v| v == "1") {
                    window.set_outer_position(PhysicalPosition::new(-6000, 0));
                    unsafe { ShowWindow(window.hwnd() as _, SW_SHOWNOACTIVATE) };
                } else {
                    window.set_visible(true);
                    window.set_focus();
                }
            }
            Event::UserEvent(Message::Reload(port)) => {
                if let Some(tool) = tools.get(&port) {
                    let _ = tool.reload();
                }
            }
            Event::UserEvent(Message::Forget) => tools.clear(),
            Event::UserEvent(Message::Show { port, stream, area }) => {
                let real = |v: f64| (v * window.scale_factor()).round() as i32;
                moonlight::set_stage(stream.then(|| (real(area.x), real(area.y), real(area.w), real(area.h))));
                for (_, tool) in tools.iter().filter(|(p, _)| Some(**p) != port) {
                    let _ = tool.set_visible(false);
                }
                let Some(port) = port else { return };
                if let Some(tool) = tools.get(&port) {
                    let _ = tool.set_bounds(area.rect());
                    let _ = tool.set_visible(true);
                    return;
                }
                let address = format!("http://{}:{port}/", shared.read().unwrap().host);
                let tool = WebViewBuilder::new_with_web_context(&mut context)
                    .with_bounds(area.rect())
                    .with_background_color((13, 15, 23, 255))
                    .with_clipboard(true)
                    .with_new_window_req_handler(|url, _| {
                        open_in_browser(&url);
                        NewWindowResponse::Deny
                    })
                    .with_url(address)
                    .build_as_child(&window);
                if let Ok(tool) = tool {
                    tools.insert(port, tool);
                }
            }
            _ => {}
        }
    })
}

/// A small window of the app's own, in the corner of the screen the hub is on. It stays above everything, also above the
/// PS5's picture in full screen, and takes neither the keyboard nor the mouse from the game.
fn show_notice(target: &EventLoopWindowTarget<Message>, hub: &Window, context: &mut WebContext, level: u8) -> Result<(WebView, Window), Box<dyn std::error::Error>> {
    let screen = hub.current_monitor().or_else(|| hub.primary_monitor()).ok_or("no screen")?;
    let real = |v: f64| (v * screen.scale_factor()) as i32;
    let (width, height, edge) = (real(330.0), real(88.0), real(24.0));
    let (at, all) = (screen.position(), screen.size());
    let place = if std::env::var_os("PS5_HUB_TEST").is_some() { PhysicalPosition::new(-6000, 1200) } else { PhysicalPosition::new(at.x + all.width as i32 - width - edge, at.y + edge) };
    let window = WindowBuilder::new()
        .with_title("PS5 Hub notice")
        .with_inner_size(PhysicalSize::new(width, height))
        .with_position(place)
        .with_decorations(false)
        .with_resizable(false)
        .with_always_on_top(true)
        .with_focused(false)
        .with_skip_taskbar(true)
        .with_visible(false)
        .build(target)?;
    window.set_ignore_cursor_events(true)?;
    let page = WebViewBuilder::new_with_web_context(context)
        .with_bounds(Rect { position: WebPosition::new(0, 0).into(), size: WebPhysical::new(width as u32, height as u32).into() })
        .with_background_color((35, 35, 39, 255))
        .with_focused(false)
        .with_html(NOTICE.replace("LEVEL", &level.to_string()))
        .build_as_child(&window)?;
    unsafe { ShowWindow(window.hwnd() as _, SW_SHOWNOACTIVATE) };
    Ok((page, window))
}

/// Answers a call from the hub's page. Anything that waits for the PS5 or the disk runs on its own thread, so the window
/// never freezes.
fn answer(body: &str, shared: &Shared, proxy: &EventLoopProxy<Message>) {
    let Ok(call) = serde_json::from_str::<Call>(body) else { return };
    let send = |message| drop(proxy.send_event(message));
    match call.cmd.as_str() {
        "ready" => return send(Message::Ready),
        "show" => {
            let area = serde_json::from_value(call.args["area"].clone()).unwrap_or_default();
            return send(Message::Show { port: port(&call.args), stream: call.args["stream"] == true, area });
        }
        "reload" => return port(&call.args).map(Message::Reload).map(send).unwrap_or_default(),
        _ => {}
    }
    let (shared, proxy) = (shared.clone(), proxy.clone());
    thread::spawn(move || {
        let result = command(&call.cmd, call.args, &shared, &proxy);
        let (ok, value) = match result {
            Ok(value) => (true, value),
            Err(e) => (false, json!(e)),
        };
        let _ = proxy.send_event(Message::Script(format!("answered({},{ok},{value})", call.id)));
    });
}

fn port(args: &Value) -> Option<u16> {
    args["port"].as_u64().and_then(|p| p.try_into().ok())
}

fn command(name: &str, args: Value, shared: &Shared, proxy: &EventLoopProxy<Message>) -> Result<Value, String> {
    let config = shared.read().unwrap().clone();
    let text = |key: &str| args[key].as_str().unwrap_or_default().to_string();
    match name {
        "state" => Ok(json!({
            "config": config, "defaults": Config::default(), "version": env!("CARGO_PKG_VERSION"),
            "controls": keys::CONTROLS, "combos": keys::COMBOS, "pads": battery::last(),
        })),
        "status" => Ok(status(&config)),
        "check" => Ok(json!(port(&args).is_some_and(|p| ps5::is_open(&config.host, p)))),
        "stop" => {
            moonlight::stop();
            Ok(Value::Null)
        }
        "fullScreen" => {
            moonlight::full_screen();
            Ok(Value::Null)
        }
        "save" => {
            let _one = KEYS.lock().unwrap();
            let config = shared.read().unwrap().clone();
            let mut new: Config = serde_json::from_value(args["config"].clone()).map_err(|_| "Some of these settings aren't valid.".to_string())?;
            // The key layouts have a screen of their own.
            (new.car_layout, new.foot_layout) = (config.car_layout, config.foot_layout);
            if new.host.is_empty() {
                return Err("Enter the PS5 address, for example 192.168.1.50.".into());
            }
            new.save()?;
            carkeys::enable(new.car_keys, new.instant_driving);
            if new.host != config.host || new.tools != config.tools {
                let _ = proxy.send_event(Message::Forget);
            }
            *shared.write().unwrap() = new;
            Ok(Value::Null)
        }
        "find" => {
            let paths = args["paths"].as_array().cloned().unwrap_or_default();
            Ok(json!(paths.iter().filter_map(|p| p.as_str()).map(|p| {
                let (games, wrong) = upload::find(Path::new(p));
                json!({ "games": games, "wrong": wrong })
            }).collect::<Vec<_>>()))
        }
        "pick" => {
            let dialog = rfd::FileDialog::new().set_title("Choose a PS1, PS2 or PS3 game").set_parent(&Hub(moonlight::hub()));
            let picked = if args["file"] == true { dialog.add_filter("Disc images and PS2 BIOS", &["iso", "chd", "pbp", "cue", "cso", "zso", "bin", "img"]).pick_file() } else { dialog.pick_folder() };
            Ok(json!(picked))
        }
        "upload" => {
            let (path, title) = (text("path"), text("title"));
            let game = upload::find(Path::new(&path)).0.into_iter().find(|g| g.path == Path::new(&path) && g.title == title).ok_or("The game’s files have changed on this PC. Add it again.")?;
            let game = if game.either && args["ps2"] == true { game.for_ps2() } else { game };
            let free = ps5::space(&config.host).ok_or("The PS5’s free space can’t be read. Start File Manager from Payloads first.")?.free;
            let open = || ftp::Ftp::open(&config.host);
            jobs::run(&progress(proxy), |p| {
                p.name(game.title.clone());
                upload::send(&open, free, &game, p).map_err(|e| upload::after(&open, &game, e))
            })?;
            Ok(Value::Null)
        }
        "stopCopy" => {
            jobs::stop();
            Ok(Value::Null)
        }
        "leftovers" => Ok(json!(if jobs::busy() { vec![] } else { upload::leftovers(&mut ftp::Ftp::open(&config.host)?)? })),
        "deleteLeftover" => jobs::run(&|_| (), |_| upload::delete_leftover(&mut ftp::Ftp::open(&config.host)?, &text("name"))).map(|_| Value::Null),
        "saves" => saves::list(&mut ftp::Ftp::open(&config.host)?, &config::place(&config.backups)).map(|s| json!(s)),
        "picture" => saves::picture(&mut ftp::Ftp::open(&config.host)?, &text("key")).map(|p| json!(p)),
        "ps3" => ps3::look(&mut ftp::Ftp::open(&config.host)?).map(|p| json!(p)),
        "ps3Picture" => ps3::picture(&mut ftp::Ftp::open(&config.host)?, &text("name")).map(|p| json!(p)),
        "backUp" => {
            // An open game may be writing to its save right now.
            if args["anyway"] != true {
                match ps5::app_open(&config.host) {
                    Some(false) => {}
                    Some(true) => return Ok(json!({ "ask": "A game or app is open on the PS5. Close it first, or the backup may catch it in the middle of saving." })),
                    None => return Ok(json!({ "ask": "Payload Manager doesn’t answer, so the hub can’t tell whether a game is open. Close all games first." })),
                }
            }
            let mut ftp = ftp::Ftp::open(&config.host)?;
            jobs::run(&progress(proxy), |p| saves::back_up(&mut ftp, &config::place(&config.backups), &text("key"), p)).map(|folder| json!({ "folder": folder }))
        }
        "report" => report::make(&config.host, &config::place(&config.reports), &text("what")).map(|r| json!(r)),
        "updates" => Ok(json!(updates::check(&config.host, &config::app_dir().join("updates.json")))),
        "setupLook" | "setup" => {
            let open = || ftp::Ftp::open(&config.host);
            let ps5 = setup::Ps5 { host: &config.host, manager: ps5::MANAGER, ftp: &open, web: &setup::web, pause: Duration::from_secs(2) };
            if name == "setupLook" {
                return Ok(json!(setup::look(&ps5)));
            }
            let tell = |step| drop(proxy.send_event(Message::Script(format!("setupStep({})", json!(step)))));
            jobs::run(&progress(proxy), |p| setup::run(&ps5, args["replace"] == true, p, &tell)).map(|done| json!(done))
        }
        "openFolder" => {
            let name = text("name");
            let base = config::place(if text("place") == "backups" { &config.backups } else { &config.reports });
            let folder = if name.is_empty() || name.contains(['/', '\\', ':']) || name == ".." { base } else { base.join(name) };
            if !folder.is_dir() {
                return Err("Nothing has been saved there yet.".into());
            }
            open_outside(&folder.to_string_lossy());
            Ok(Value::Null)
        }
        "openPage" => {
            let url = text("url");
            if url.starts_with("https://github.com/") {
                open_in_browser(&url);
            }
            Ok(Value::Null)
        }
        "payloads" => ps5::payloads(&config.host).map(|p| json!(p)),
        "start" => ps5::start_payload(&config.host, &text("path")).map(|_| Value::Null),
        "play" => {
            let page = proxy.clone();
            moonlight::play(&config, move |state| {
                let (name, seen) = match state {
                    moonlight::State::On => ("on", true),
                    moonlight::State::Stuck => ("stuck", false),
                    moonlight::State::Ended { seen } => ("ended", seen),
                };
                let _ = page.send_event(Message::Script(format!("streamIs({name:?},{seen})")));
            })?;
            let loaded = load_keys(shared);
            Ok(json!(match loaded {
                _ if !config.car_keys => String::new(),
                Err(_) if config.foot_layout.is_empty() => "Car keys and two-button keys don't work yet: the PS5's file server (ftpsrv) doesn't answer.".to_string(),
                Ok(foot) if !ready(&foot, &config.car_layout) => "Some car keys need one save first: open GTA 6 keys and press Save to PS5.".to_string(),
                _ => String::new(),
            }))
        }
        "keys" => load_keys(shared).map(|foot| {
            let car = shared.read().unwrap().car_layout.clone();
            let ready = ready(&foot, &car);
            json!({ "foot": foot, "car": car, "ready": ready, "suggested": { "foot": keys::suggested_foot(), "car": keys::suggested_car() } })
        }),
        "saveKeys" => {
            let layout = |name: &str| serde_json::from_value::<Vec<keys::Bind>>(args[name].clone()).map_err(|_| "This layout isn't valid.".to_string());
            let (foot, car) = (layout("foot")?, layout("car")?);
            keys::check(&foot, &car)?;
            let foot = keys::complete(foot, &car)?;
            let _one = KEYS.lock().unwrap();
            let old = ftp::read_file(&config.host, keys::FILE)?;
            let new = keys::replace(&old, &foot);
            // The PS5 reads the file again only when another app comes to the front, so say when that is needed.
            static CHANGED_BEFORE: AtomicBool = AtomicBool::new(false);
            let (changed, before) = (new != old, CHANGED_BEFORE.load(Relaxed));
            if changed {
                std::fs::write(config::app_dir().join("previous-keys.txt"), &old).map_err(|e| e.to_string())?;
                CHANGED_BEFORE.store(true, Relaxed);
                ftp::write_file(&config.host, keys::FILE, &new)?;
            }
            carkeys::set_maps(keys::maps(&foot, &car));
            let saved = Config { car_layout: car, foot_layout: foot, ..shared.read().unwrap().clone() };
            saved.save()?;
            *shared.write().unwrap() = saved;
            Ok(json!(match (changed, before) {
                (true, _) => "Saved. Switch from GTA 6 to another app and back, so the PS5 loads it.",
                (_, true) => "Saved. If you haven't left GTA 6 since your last change, switch to another app and back once.",
                _ => "Saved.",
            }))
        }
        _ => Err("Unknown command.".into()),
    }
}

/// Checks every tool and the free space at the same time, so the slowest answer sets the pace, not the sum.
fn status(config: &Config) -> Value {
    thread::scope(|s| {
        let tools: Vec<_> = config.tools.iter().map(|t| (t.port, s.spawn(|| ps5::is_open(&config.host, t.port)))).collect();
        let space = s.spawn(|| ps5::space(&config.host));
        let tools: serde_json::Map<String, Value> = tools.into_iter().map(|(p, t)| (p.to_string(), json!(t.join().unwrap_or(false)))).collect();
        json!({ "tools": tools, "space": space.join().unwrap_or(None) })
    })
}

/// After an update, some driving keys may need others that the PS5 doesn't have yet.
fn ready(foot: &Option<Vec<keys::Bind>>, car: &[keys::Bind]) -> bool {
    foot.as_ref().is_some_and(|f| keys::complete(f.clone(), car).is_ok_and(|full| full == *f))
}

/// One reading or saving of the key layouts at a time.
static KEYS: Mutex<()> = Mutex::new(());

/// Puts the last known layouts to use, then those on the PS5. Returns the one for walking: what the PS5 does, and the
/// keys that press two buttons. None if the PS5 has none that this app can read.
fn load_keys(shared: &Shared) -> Result<Option<Vec<keys::Bind>>, String> {
    let _one = KEYS.lock().unwrap();
    let config = shared.read().unwrap().clone();
    if !config.foot_layout.is_empty() {
        carkeys::set_maps(keys::maps(&config.foot_layout, &config.car_layout));
    }
    let Some(mut foot) = keys::parse(&ftp::read_file(&config.host, keys::FILE)?) else { return Ok(None) };
    let combos = keys::combos(&config.foot_layout);
    foot.retain(|b| !combos.iter().any(|c| c.key.eq_ignore_ascii_case(&b.key)));
    foot.extend(combos);
    carkeys::set_maps(keys::maps(&foot, &config.car_layout));
    if foot != config.foot_layout {
        let mut now = shared.write().unwrap();
        now.foot_layout = foot.clone();
        let _ = now.save(); // only a copy for when the PS5 doesn't answer
    }
    Ok(Some(foot))
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

fn open_in_browser(url: &str) {
    if url.starts_with("http://") || url.starts_with("https://") {
        open_outside(url);
    }
}

fn open_outside(what: &str) {
    unsafe { ShellExecuteW(null_mut(), wide("open").as_ptr(), wide(what).as_ptr(), null_mut(), null_mut(), SW_SHOWNORMAL) };
}

/// The hub's window, for a dialog that belongs in front of it.
struct Hub(isize);

impl HasWindowHandle for Hub {
    fn window_handle(&self) -> Result<WindowHandle<'_>, HandleError> {
        let window = NonZeroIsize::new(self.0).ok_or(HandleError::Unavailable)?;
        // The window lives until the program ends.
        Ok(unsafe { WindowHandle::borrow_raw(Win32WindowHandle::new(window).into()) })
    }
}

impl HasDisplayHandle for Hub {
    fn display_handle(&self) -> Result<DisplayHandle<'_>, HandleError> {
        Ok(DisplayHandle::windows())
    }
}

/// Sends a copy's progress to the page.
fn progress(proxy: &EventLoopProxy<Message>) -> impl Fn(Value) {
    let proxy = proxy.clone();
    move |p| drop(proxy.send_event(Message::Script(format!("progress({p})"))))
}

fn sure(window: isize, question: &str) -> bool {
    const YES: i32 = 6;
    let look = MB_YESNO | MB_ICONWARNING | MB_DEFBUTTON2;
    unsafe { MessageBoxW(window as _, wide(question).as_ptr(), wide("PS5 Hub").as_ptr(), look) == YES }
}

/// A second start brings the open window to the front instead.
fn already_open() -> bool {
    if std::env::var_os("PS5_HUB_TEST").is_some() {
        return false; // a test may run next to the real one
    }
    unsafe {
        CreateMutexW(null_mut(), 0, wide("PS5HubApp").as_ptr()); // held until the program ends
        if GetLastError() != ERROR_ALREADY_EXISTS {
            return false;
        }
        let window = FindWindowW(wide(CLASS).as_ptr(), null_mut());
        if !window.is_null() {
            ShowWindow(window, SW_RESTORE);
            SetForegroundWindow(window);
        }
        true
    }
}
