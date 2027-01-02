//! The half inside of the probe for P4.106, on a branch that never lands. `.github/probe-app-run.py build` lays this file into
//! the tree for one more build and takes it out again. It puts to the page what the run asks, and says where the window stands.
//! Every press and every judgement lies outside.

use std::path::Path;
use std::sync::mpsc;
use std::time::Duration;

use serde_json::{json, Value};
use tauri::{AppHandle, Manager, Wry};

/// Written into the folder of the run at the start, so the program has to hold it in one piece. What users get must not hold it.
const MARK: &str = "app-run: the half inside, never in what users get";

/// Registered last: a second start of the app ends before it comes here.
pub(crate) fn init() -> tauri::plugin::TauriPlugin<Wry> {
    tauri::plugin::Builder::new("app-run")
        .setup(|app, _api| {
            if let Some(folder) = std::env::var_os("APP_RUN") {
                let app = app.clone();
                std::thread::spawn(move || serve(&app, Path::new(&folder)));
            }
            Ok(())
        })
        .build()
}

/// Question after question: the run lays `1.ask`, the answer is `1.said`. Both get their name when they are whole.
fn serve(app: &AppHandle, folder: &Path) {
    std::fs::write(folder.join("inside"), MARK).ok();
    for number in 1_u32.. {
        let asked = folder.join(format!("{number}.ask"));
        let question = loop {
            match std::fs::read_to_string(&asked) {
                Ok(question) => break question,
                Err(_) => std::thread::sleep(Duration::from_millis(4)),
            }
        };
        let half = folder.join(format!("{number}.half-said"));
        std::fs::write(&half, reply(app, &question).to_string()).ok();
        std::fs::rename(&half, folder.join(format!("{number}.said"))).ok();
    }
}

/// `{"value": …}`, or `{}` while there is no window or no page. Three words are for the window, everything else is a question to the
/// page: what the expression gives.
fn reply(app: &AppHandle, question: &str) -> Value {
    let Some(window) = app.get_webview_window("main") else {
        return json!({});
    };
    match question {
        "hide" => json!({ "value": window.hide().is_ok() }),
        "shown" => json!({ "value": window.is_visible().ok() }),
        "where" => match (window.inner_position(), window.inner_size()) {
            (Ok(at), Ok(size)) => json!({ "value": [at.x, at.y, size.width, size.height] }),
            _ => json!({}),
        },
        script => {
            let (tell, heard) = mpsc::channel();
            window
                .eval_with_callback(script, move |value| {
                    tell.send(value).ok();
                })
                .ok();
            heard
                .recv_timeout(Duration::from_secs(5))
                .ok()
                .and_then(|value| serde_json::from_str::<Value>(&value).ok())
                .map_or_else(|| json!({}), |value| json!({ "value": value }))
        }
    }
}
