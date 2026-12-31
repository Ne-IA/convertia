//! The driver inside the app for the probe of P4.108, on a branch that never lands. `.github/probe-open-folder.py` starts the app
//! with a file, tells it by environment what to do and reads what it wrote, one JSON object a line, into the file `PROBE_OUT`
//! names. The driver converts the file as a person does, waits until the script has changed the disk, and presses "Open folder".

use std::cell::Cell;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{mpsc, OnceLock};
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

static BEGAN: OnceLock<Instant> = OnceLock::new();
static CALLS: AtomicUsize = AtomicUsize::new(0);
thread_local! {
    /// The number of the call this thread is busy with, and when it began.
    static CALL: Cell<(usize, f64)> = const { Cell::new((0, 0.0)) };
}

/// Seconds since the app has started.
fn now() -> f64 {
    BEGAN.get_or_init(Instant::now).elapsed().as_secs_f64()
}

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

/// The system the marking is told it runs on: "blocking" keeps it off the main thread of macOS, as it was before.
pub(crate) fn system(os: &'static str) -> &'static str {
    if told("PROBE_FORM") == "blocking" {
        "any"
    } else {
        os
    }
}

/// The call into the plugin begins, on this thread.
pub(crate) fn marks() {
    let main = std::thread::current().name() == Some("main");
    say(&json!({ "marks": now(), "main": main }));
}

/// The call is back.
pub(crate) fn answered(answer: &str) {
    let (number, began) = CALL.get();
    say(&json!({ "answer": answer, "n": number, "took": now() - began }));
}

/// Between the look and the call: says what is handed over, and gives the script time to swap what lies there.
pub(crate) fn looked(call: &str) {
    let number = CALLS.fetch_add(1, Ordering::Relaxed) + 1;
    CALL.set((number, now()));
    say(&json!({ "call": call, "n": number, "at": now() }));
    let swapped = told("PROBE_SWAP");
    if !swapped.is_empty() {
        until(60, || Path::new(&swapped).exists());
    }
}

pub(crate) fn init() -> tauri::plugin::TauriPlugin<Wry> {
    tauri::plugin::Builder::new("probe")
        .setup(|app, _api| {
            let app = app.clone();
            now();
            std::thread::spawn(move || {
                if !told("PROBE_DO").is_empty() {
                    ticks(app.clone());
                    obey(&app);
                }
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

/// Says each time when the main thread took nothing for more than a quarter of a second, and for how long.
fn ticks(app: AppHandle) {
    std::thread::spawn(move || loop {
        let (tell, heard) = mpsc::channel();
        let asked = Instant::now();
        let tick = move || {
            tell.send(()).ok();
        };
        if app.run_on_main_thread(tick).is_err() {
            return;
        }
        if heard.recv_timeout(Duration::from_millis(250)).is_err() {
            say(&json!({ "stands": now() }));
            if heard.recv().is_err() {
                return;
            }
            say(&json!({ "stood": asked.elapsed().as_secs_f64(), "at": now() }));
        }
        std::thread::sleep(Duration::from_millis(50));
    });
}

/// Does what the script writes into the file PROBE_DO, one JSON object a line, and says what came of it: "js" is asked in the page,
/// again and again until it gives "until", for "seconds" at most; "close" closes the window as its red button does.
fn obey(app: &AppHandle) -> ! {
    let mut done = 0;
    loop {
        let text = std::fs::read_to_string(told("PROBE_DO")).unwrap_or_default();
        let whole = text.matches('\n').count();
        for line in text.lines().take(whole).skip(done) {
            let order: Value = serde_json::from_str(line).unwrap_or_default();
            let mut value = Value::Null;
            if let Some(script) = order["js"].as_str() {
                until(order["seconds"].as_u64().unwrap_or(1), || {
                    value = ask(app, script);
                    order["until"].is_null() || value == order["until"]
                });
            }
            if order["close"] == json!(true) {
                if let Some(window) = app.get_webview_window("main") {
                    window.close().ok();
                }
            }
            say(&json!({ "id": order["id"], "value": value, "at": now() }));
        }
        done = whole;
        std::thread::sleep(Duration::from_millis(20));
    }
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
