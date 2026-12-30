//! The driver inside the app for the probe of P4.119, on a branch that never lands. `.github/probe-own-page.py` starts the
//! app, tells it by environment what to do and reads what it wrote, one JSON object a line, into the file `PROBE_OUT` names.

use std::io::Write;
use std::sync::mpsc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde_json::{json, Value};
use tauri::{AppHandle, Manager, Wry};

/// Each kind of event is sent to the page from inside, and the ones it prevents are named. A click is there to show that the
/// page does not simply prevent everything.
const LOOK: &str = "JSON.stringify([location.href, window.__mark || null, \
    ((document.querySelector('main') || document.body || {}).innerText || '').replace(/\\s+/g, ' ').slice(0, 90), \
    ['dragenter', 'dragover', 'drop', 'click'].filter((type) => \
        !document.dispatchEvent(new Event(type, { bubbles: true, cancelable: true })))])";

fn told(name: &str) -> String {
    std::env::var(name).unwrap_or_default()
}

/// One line in one write: the window and the driver write from two threads.
fn say(what: &Value) {
    if let Ok(mut out) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(told("PROBE_OUT"))
    {
        out.write_all(format!("{what}\n").as_bytes()).ok();
    }
}

/// Writes down what the rule was asked, what it held against that and what it said, and overrules a no when told to.
pub(crate) fn asked(own: Option<&tauri::Url>, url: &tauri::Url, yes: bool) -> bool {
    say(&json!({ "asked": url.as_str(), "own": own.map(tauri::Url::as_str), "yes": yes }));
    yes || told("PROBE_RULE") == "overruled"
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

/// What stands in the window: its address, the mark, the text and the events the page prevents. A window without a page never
/// answers.
fn look(app: &AppHandle) -> Value {
    let (answer, answered) = mpsc::channel();
    let sent = app.get_webview_window("main").map(|window| {
        window.eval_with_callback(LOOK, move |value| {
            answer.send(value).ok();
        })
    });
    if !matches!(sent, Some(Ok(()))) {
        return json!("there is no window");
    }
    answered
        .recv_timeout(Duration::from_secs(5))
        .ok()
        .and_then(|value| serde_json::from_str::<String>(&value).ok())
        .and_then(|value| serde_json::from_str(&value).ok())
        .unwrap_or_else(|| json!("the window does not answer"))
}

fn run(app: &AppHandle, script: String) {
    if let Some(window) = app.get_webview_window("main") {
        window.eval(script).ok();
    }
}

fn drive(app: &AppHandle) {
    let (began, first) = (Instant::now(), told("PROBE_FIRST_SCREEN"));
    let stands = |seen: &Value| seen[2].as_str().is_some_and(|text| text.contains(&first));
    let mut seen = look(app);
    while !stands(&seen) && began.elapsed() < Duration::from_secs(60) {
        std::thread::sleep(Duration::from_millis(50));
        seen = look(app);
    }
    let now = SystemTime::now().duration_since(UNIX_EPOCH);
    let window = app.get_webview_window("main");
    let screen = window
        .as_ref()
        .and_then(|window| window.current_monitor().ok().flatten())
        .map(|screen| [screen.size().width, screen.size().height]);
    say(&json!({
        "look": "at the start",
        "seen": seen,
        "time": now.map_or(0.0, |now| now.as_secs_f64()),
        "visible": window.and_then(|window| window.is_visible().ok()),
        "screen": screen,
    }));
    if !stands(&seen) {
        return;
    }
    run(app, "window.__mark = 'set by the probe'".to_owned());
    let ways: Vec<(String, Vec<String>)> =
        serde_json::from_str(&told("PROBE_WAYS")).unwrap_or_default();
    for (what, addresses) in ways {
        for to in addresses {
            run(app, format!("location.href = {to}"));
            std::thread::sleep(Duration::from_millis(150));
        }
        std::thread::sleep(Duration::from_secs(2));
        say(&json!({ "look": what, "seen": look(app) }));
    }
    run(app, "location.reload()".to_owned());
    std::thread::sleep(Duration::from_secs(3));
    say(&json!({ "look": "after a reload", "seen": look(app) }));
}
