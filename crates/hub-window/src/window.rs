//! The window itself.
use crate::engine::{self, Engine};
use hub_actions::{ActionBackend, ActionKind};
use hub_autostart::{InstanceError, SingleInstanceGuard};
use hub_win32::console_window;
use serde_json::{json, Value};
use std::cell::Cell;
use std::rc::Rc;
use std::time::{Duration, Instant};
use tao::dpi::{LogicalSize, PhysicalPosition, PhysicalSize};
use tao::event::{Event, StartCause, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder};
use tao::platform::windows::{IconExtWindows, WindowBuilderExtWindows, WindowExtWindows};
use tao::window::{Icon, Theme, Window, WindowBuilder};
use wry::{NewWindowResponse, WebContext, WebViewBuilder};

/// The page answers at once if it can. If it cannot, the window closes and the engine goes on.
const ANSWER: Duration = Duration::from_secs(2);
/// Longer than the engine may take.
const APPEARING: Duration = Duration::from_secs(40);
const SMALLEST: LogicalSize<f64> = LogicalSize::new(760.0, 560.0);
const USUAL: LogicalSize<f64> = LogicalSize::new(1440.0, 940.0);
/// The background of the page, so that nothing flashes before it is there.
const DARK: (u8, u8, u8, u8) = (24, 24, 28, 255);

/// What the page says with `masterhubWindow.tell(…)`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Said {
    /// It has heard of the closing and takes care of it.
    Busy,
    Close,
    Start,
}

impl Said {
    fn from(text: &str) -> Option<Self> {
        match text {
            "busy" => Some(Self::Busy),
            "close" => Some(Self::Close),
            "start" => Some(Self::Start),
            _ => None,
        }
    }
}

/// Only the page of the engine is shown here. Everything else belongs in the browser.
fn is_own(url: &str, own: &str) -> bool {
    url.starts_with(own) || url.starts_with(&format!("blob:{own}")) || url == "about:blank"
}

fn in_browser(url: String) {
    // Refuses everything but websites.
    let _ = hub_win32::Win32ActionBackend.execute(&ActionKind::OpenUrl { url });
}

/// Proof that this is the only window for the port. Without it, the other one has been shown.
/// A window takes a moment to appear, and two clicks can be faster than that.
fn only_window(port: u16) -> Option<Result<SingleInstanceGuard, InstanceError>> {
    let since = Instant::now();
    loop {
        if console_window::show(port) {
            return None;
        }
        match SingleInstanceGuard::acquire_named(&console_window::class(port)) {
            Err(InstanceError::AlreadyRunning) if since.elapsed() < APPEARING => {
                std::thread::sleep(Duration::from_millis(100));
            }
            // It still asks its first question, or waits for the engine.
            Err(InstanceError::AlreadyRunning) => return None,
            held => return Some(held),
        }
    }
}

pub fn run(engine: Engine) {
    let Some(only) = only_window(engine.port) else {
        return;
    };
    if let Err(trouble) = first_time(engine).and_then(|()| engine.make_sure()) {
        if !trouble.0.is_empty() {
            console_window::say(&trouble.0, false);
        }
        std::process::exit(1);
    }
    let Ok(_only) = only else {
        // Without the lock nothing keeps a second window away, and `--quit` could not see this one.
        return in_browser(engine.url());
    };
    let mut events = EventLoopBuilder::<Said>::with_user_event();
    let events = events.build();
    let own = engine::base().map(|base| base.join("window"));
    let places = own.as_ref().map(|own| own.join("window.json"));
    // The title takes the small icon and the taskbar the large one, each drawn for its size.
    let scale = events.primary_monitor().map_or(1.0, |m| m.scale_factor());
    let icon = |side: f64| {
        let side = (side * scale).round() as u32;
        Icon::from_resource(1, Some(PhysicalSize::new(side, side))).ok()
    };
    let mut builder = WindowBuilder::new()
        .with_title("Starlatch")
        .with_theme(Some(Theme::Dark))
        .with_background_color(DARK)
        .with_min_inner_size(SMALLEST)
        .with_window_icon(icon(16.0))
        .with_taskbar_icon(icon(32.0))
        // The page has its own, for the modules and for pictures.
        .with_drag_and_drop(false)
        .with_window_classname(console_window::class(engine.port));
    let monitors: Vec<_> = events
        .available_monitors()
        .map(|m| (m.position(), m.size()))
        .collect();
    let before = places.as_ref().and_then(|path| std::fs::read(path).ok());
    let before = before.and_then(|raw| Place::read(&raw));
    builder = match before.filter(|place| place.is_seen(&monitors)) {
        Some(place) => builder
            .with_position(place.position)
            .with_inner_size(place.size)
            .with_maximized(place.maximized),
        None => {
            let room = events.primary_monitor().map(|m| {
                let room: LogicalSize<f64> = m.size().to_logical(m.scale_factor());
                LogicalSize::new(room.width * 0.92, room.height * 0.86)
            });
            let room = room.unwrap_or(USUAL);
            builder.with_inner_size(LogicalSize::new(
                USUAL.width.min(room.width).max(SMALLEST.width),
                USUAL.height.min(room.height).max(SMALLEST.height),
            ))
        }
    };
    let Ok(window) = builder.build(&events) else {
        return in_browser(engine.url());
    };
    // The engine ends, and the window with it, also while it still loads.
    let ends = events.create_proxy();
    let loaded = Rc::new(Cell::new(false));
    let is_loaded = loaded.clone();
    let hears = console_window::on_close(window.hwnd(), move || {
        if !is_loaded.get() {
            // The event would wait until the browser part is made, which can take longer than an
            // update waits. There is nothing to keep yet.
            std::process::exit(0);
        }
        let _ = ends.send_event(Said::Close);
    });
    if !hears {
        // It would stay open when the engine ends.
        drop(window);
        return in_browser(engine.url());
    }
    let mut context = WebContext::new(own.map(|own| own.join("webview")));
    let proxy = events.create_proxy();
    let (url, linked) = (engine.url(), engine.url());
    let view = WebViewBuilder::new_with_web_context(&mut context)
        .with_url(engine.url())
        .with_background_color(DARK)
        .with_initialization_script_for_main_only(
            "window.masterhubWindow = { tell: said => window.ipc.postMessage(said) };",
            true,
        )
        .with_ipc_handler(move |message| {
            let from_own_page = is_own(&message.uri().to_string(), &url);
            if let Some(said) = Said::from(message.body()).filter(|_| from_own_page) {
                let _ = proxy.send_event(said);
            }
        })
        .with_navigation_handler(move |to| {
            let own = is_own(&to, &linked);
            if !own {
                in_browser(to);
            }
            own
        })
        .with_new_window_req_handler(|to, _| {
            in_browser(to);
            NewWindowResponse::Deny
        })
        .with_hotkeys_zoom(true)
        .build(&window);
    let Ok(view) = view else {
        // Windows without WebView2.
        drop(window);
        return in_browser(engine.url());
    };
    loaded.set(true);
    window.set_focus();

    let mut asked: Option<Instant> = None;
    events.run(move |event, _, flow| {
        let mut close = false;
        match event {
            Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                ..
            } => {
                // Whoever clicks again does not want to wait.
                close |= asked.is_some()
                    || view
                        .evaluate_script("window.masterhubWindow?.closing?.()")
                        .is_err();
                asked = Some(Instant::now());
            }
            Event::UserEvent(Said::Busy) => asked = None,
            Event::UserEvent(Said::Close) => close = true,
            Event::UserEvent(Said::Start) => {
                std::thread::spawn(move || {
                    if let Err(trouble) = engine.make_sure() {
                        console_window::say(&trouble.0, false);
                    }
                });
            }
            Event::NewEvents(StartCause::ResumeTimeReached { .. }) => {
                close |= asked.is_some_and(|asked| asked.elapsed() >= ANSWER);
            }
            _ => (),
        }
        *flow = match asked {
            Some(asked) => ControlFlow::WaitUntil(asked + ANSWER),
            None => ControlFlow::Wait,
        };
        if close {
            if let Some(path) = places.as_ref().filter(|_| !window.is_minimized()) {
                let _ = std::fs::write(path, Place::of(&window).to_string());
            }
            *flow = ControlFlow::Exit;
        }
    });
}

/// Asks before the modules are switched over for the first time.
fn first_time(engine: Engine) -> Result<(), engine::Trouble> {
    let known = engine.folder().is_some_and(|folder| folder.exists());
    if !engine.native || known || engine.runs() {
        return Ok(());
    }
    let text = [
        hub_lang::tr("第一次使用。Starlatch 會把 15 鍵螢幕和螢幕旋鈕切到由電腦控制，並送出圖示、燈光和亮度。"),
        hub_lang::tr("畫面會先黑一下，這是正常的。不會更新韌體，也不會永久改寫裝置；結束時會還給裝置自己。"),
        hub_lang::tr("請先關掉原廠軟體。"),
    ];
    if console_window::say(&text.join("\n\n"), true) {
        Ok(())
    } else {
        Err(engine::Trouble(String::new()))
    }
}

/// Where the window was.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Place {
    position: PhysicalPosition<i32>,
    size: PhysicalSize<u32>,
    maximized: bool,
}

impl Place {
    fn of(window: &Window) -> Self {
        Self {
            position: window.outer_position().unwrap_or_default(),
            size: window.inner_size(),
            maximized: window.is_maximized(),
        }
    }

    fn read(raw: &[u8]) -> Option<Self> {
        let saved: Value = serde_json::from_slice(raw).ok()?;
        let number = |name: &str| i32::try_from(saved[name].as_i64()?).ok();
        let length = |name: &str| u32::try_from(saved[name].as_u64()?).ok();
        Some(Self {
            position: PhysicalPosition::new(number("x")?, number("y")?),
            size: PhysicalSize::new(length("width")?, length("height")?),
            maximized: saved["maximized"].as_bool()?,
        })
    }

    /// Whether the title can still be reached: the monitor may be gone, and a minimized window lies
    /// far outside.
    fn is_seen(&self, monitors: &[(PhysicalPosition<i32>, PhysicalSize<u32>)]) -> bool {
        let x = self.position.x + (self.size.width / 2) as i32;
        let y = self.position.y + 20;
        self.size.width >= 200
            && self.size.height >= 200
            && monitors.iter().any(|(at, size)| {
                (at.x..at.x + size.width as i32).contains(&x)
                    && (at.y..at.y + size.height as i32).contains(&y)
            })
    }
}

impl std::fmt::Display for Place {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let Self {
            position,
            size,
            maximized,
        } = self;
        json!({"x": position.x, "y": position.y, "width": size.width, "height": size.height,
            "maximized": maximized})
        .fmt(f)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_page_of_the_engine_is_shown() {
        let own = "http://127.0.0.1:17890/";
        for url in [own, "http://127.0.0.1:17890/?lang=de", "about:blank"] {
            assert!(is_own(url, own), "{url}");
        }
        assert!(is_own("blob:http://127.0.0.1:17890/1-2", own));
        for url in [
            "http://127.0.0.1:178901/",
            "http://127.0.0.1:17890.example.com/",
            "https://example.com/?http://127.0.0.1:17890/",
            "file:///C:/",
        ] {
            assert!(!is_own(url, own), "{url}");
        }
    }

    #[test]
    fn comes_back_where_it_was_if_that_can_be_seen() {
        let place = Place {
            position: PhysicalPosition::new(-1500, 40),
            size: PhysicalSize::new(1200, 800),
            maximized: false,
        };
        assert_eq!(Place::read(place.to_string().as_bytes()), Some(place));
        let main = (PhysicalPosition::new(0, 0), PhysicalSize::new(1920, 1080));
        let left = (
            PhysicalPosition::new(-1920, 0),
            PhysicalSize::new(1920, 1080),
        );
        assert!(place.is_seen(&[main, left]));
        assert!(!place.is_seen(&[main]));
        let minimized = Place {
            position: PhysicalPosition::new(-32000, -32000),
            ..place
        };
        assert!(!minimized.is_seen(&[main, left]));
        assert_eq!(Place::read(b"{}"), None);
    }
}
