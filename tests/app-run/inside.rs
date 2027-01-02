//! The half of the run that sits in the app (spec §6.4.6). `run.py` lays it into the tree for one
//! more build and takes it out again, so what users get never holds it. It puts to the page what
//! the run asks and says where the page lies on the screen. Every press and every judgement lies
//! outside.

use std::path::Path;
use std::sync::mpsc;
use std::time::Duration;

use tauri::{AppHandle, Manager, Wry};

/// The variable that names the folder of the questions. By this name `run.py` tells the two
/// programs apart.
const NAME: &str = "CONVERTIA_APP_RUN";

/// Registered last: a second start of the app ends before it comes here.
pub(crate) fn init() -> tauri::plugin::TauriPlugin<Wry> {
    tauri::plugin::Builder::new("app-run")
        .setup(|app, _api| {
            if let Some(folder) = std::env::var_os(NAME) {
                let app = app.clone();
                std::thread::spawn(move || serve(&app, Path::new(&folder)));
            }
            Ok(())
        })
        .build()
}

/// Question after question: the run lays `1.ask`, the answer is `1.said`. Both get their name when
/// they are whole.
fn serve(app: &AppHandle, folder: &Path) {
    for number in 1_u32.. {
        let question = loop {
            match std::fs::read_to_string(folder.join(format!("{number}.ask"))) {
                Ok(question) => break question,
                Err(_) => std::thread::sleep(Duration::from_millis(4)),
            }
        };
        let half = folder.join(format!("{number}.half-said"));
        let answer = answer(app, &question).unwrap_or_else(|| "null".into());
        std::fs::write(&half, answer).ok();
        std::fs::rename(&half, folder.join(format!("{number}.said"))).ok();
    }
}

/// `[what the expression gives in the page, x, y]`, x and y the place of the page's upper left
/// corner on the screen. Nothing while there is no window, or no page that answers.
fn answer(app: &AppHandle, question: &str) -> Option<String> {
    let window = app.get_webview_window("main")?;
    let (tell, heard) = mpsc::channel();
    window
        .eval_with_callback(question, move |value| {
            tell.send(value).ok();
        })
        .ok()?;
    let value = heard.recv_timeout(Duration::from_secs(2)).ok()?;
    let value = if value.is_empty() { "null" } else { &value };
    let at = window.inner_position().ok()?;
    Some(format!("[{value}, {}, {}]", at.x, at.y))
}
