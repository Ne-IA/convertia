//! The driver inside the app for the probe of P4.108, on a branch that never lands. `.github/probe-open-folder.py` starts the app
//! with a file, tells it by environment what to do and reads what it wrote, one JSON object a line, into the file `PROBE_OUT`
//! names. The driver converts the file as a person does, waits until the script has changed the disk, and presses "Open folder".

use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use serde_json::{json, Value};
use tauri::{AppHandle, Manager, Wry};

const TEXT: &str = "(document.querySelector('main') || {}).innerText || ''";
/// Presses the button with this text from inside the page, once it is there and can be pressed.
const PRESS: &str = "(() => { const b = [...document.querySelectorAll('button')].find((b) => \
    b.textContent.trim() === NAME && !b.disabled && !b.closest('[inert]')); if (b) b.click(); return !!b; })()";
const ABOVE: &str = "(() => { const b = [...document.querySelectorAll('button')].find((b) => \
    b.textContent.trim() === NAME); \
    return b ? document.getElementById(b.getAttribute('aria-describedby')).textContent : null; })()";
/// The window drops the answer of the button, so it is caught where it ends.
const LISTEN: &str = "(() => { window.addEventListener('unhandledrejection', (e) => { \
    window.__told = (e.reason && e.reason.message) || String(e.reason); }); return true; })()";

fn told(name: &str) -> String {
    std::env::var(name).unwrap_or_default()
}

/// One line in one write: the window and the driver write from two threads.
pub(crate) fn say(what: &Value) {
    if let Ok(mut out) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(told("PROBE_OUT"))
    {
        out.write_all(format!("{what}\n").as_bytes()).ok();
    }
}

/// What the button handed over before the change, with nothing looked up: the bare folder, or the same with a separator behind it.
/// `None` when the change is to decide.
pub(crate) fn unlooked(folder: &Path) -> Option<PathBuf> {
    match told("PROBE_CALL").as_str() {
        "bare" => Some(folder.to_path_buf()),
        "ended" => Some(folder.join("")),
        _ => None,
    }
}

/// The path the change hands over, with a separator behind it where the script asks for that.
pub(crate) fn ended(path: &mut PathBuf) {
    if told("PROBE_CALL") == "look-ended" {
        *path = path.join("");
    }
}

/// Between the look and the call: says what is handed over, and gives the script time to swap what lies there.
pub(crate) fn looked(call: &str) {
    say(&json!({ "call": call }));
    let swapped = told("PROBE_SWAP");
    if !swapped.is_empty() {
        until(60, || Path::new(&swapped).exists());
    }
}

pub(crate) fn init() -> tauri::plugin::TauriPlugin<Wry> {
    tauri::plugin::Builder::new("probe")
        .setup(|app, _api| {
            let app = app.clone();
            std::thread::spawn(move || {
                drive(&app);
                app.exit(0);
            });
            Ok(())
        })
        .build()
}

/// The value of a script in the page. A window that is not there yet, or has no page, gives null.
fn ask(app: &AppHandle, script: &str) -> Value {
    let (answer, answered) = mpsc::channel();
    if let Some(window) = app.get_webview_window("main") {
        window
            .eval_with_callback(script, move |value| {
                answer.send(value).ok();
            })
            .ok();
    }
    answered
        .recv_timeout(Duration::from_secs(5))
        .ok()
        .and_then(|value| serde_json::from_str(&value).ok())
        .unwrap_or(Value::Null)
}

fn until(seconds: u64, mut there: impl FnMut() -> bool) -> bool {
    let began = Instant::now();
    while began.elapsed() < Duration::from_secs(seconds) {
        if there() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    false
}

fn press(app: &AppHandle, name: &str) -> bool {
    let script = PRESS.replace("NAME", &json!(name).to_string());
    until(90, || ask(app, &script) == json!(true))
}

fn drive(app: &AppHandle) {
    for name in ["Continue", "Convert"] {
        if !press(app, name) {
            say(&json!({ "stuck": name, "window": ask(app, TEXT) }));
            return;
        }
    }
    let results = || {
        ask(app, TEXT)
            .as_str()
            .is_some_and(|text| text.starts_with("Results"))
    };
    if !until(60, results) {
        say(&json!({ "stuck": "Results", "window": ask(app, TEXT) }));
        return;
    }
    let button = told("PROBE_BUTTON");
    let above = ABOVE.replace("NAME", &json!(button).to_string());
    say(&json!({ "window": ask(app, TEXT), "above": ask(app, &above) }));
    let there = |name: &str| Path::new(&told(name)).exists();
    if !until(120, || there("PROBE_GO")) {
        return;
    }
    ask(app, LISTEN);
    let mut pressed = true;
    for _ in 0..told("PROBE_TIMES").parse().unwrap_or(1) {
        pressed &= press(app, &button);
    }
    say(&json!({ "pressed": pressed }));
    let mut heard = Value::Null;
    until(120, || {
        let now = ask(app, "window.__told || null");
        if now != heard {
            heard = now;
            say(&json!({ "told": heard }));
        }
        there("PROBE_END")
    });
}
