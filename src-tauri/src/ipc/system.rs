//! `crate::ipc::system` — the §0.4.1 OS shell-out + app-info command group (C9 / C10 / C11 / C12): reveal /
//! open a recorded output, open the canonical project page, surface app info, and report engine health. P2.21
//! registered these as the §0.4.1 command-surface interface shells; C9 `open_path`'s typed request/response
//! CONTRACT is authored by P2.32 (this file) and RE-KEYED at P3.79 to the `{ target: OpenTarget }` id form,
//! C10's by P2.33, C11's by P2.34, and C12's wired by P2.113. Each command's `crate::orchestrator`/`OpenerExt`
//! delegation BODY is its own named fill-box (for C9 the id-resolution LOGIC — `resolve_open_target`, which
//! folds the former `OpenKind`→`OpenerOp` mapping + the §7.7.3 membership gate into ONE `OpenTarget`→`OpenerOp`
//! resolution over the `RunResultStore` paths — is this box P3.79, and only the live `AppHandle` +
//! `State<RunResultStore>` + `OpenerExt` reveal/open wire is P3.51). Thin by design (§0.7): the handler
//! validates, delegates, and maps the `Result` onto the §0.4.3 `IpcError`. No `opener:*` WebView grant exists
//! — every shell-out is Rust-side, via `OpenerExt` but for the reveal on macOS (§7.7.1, §0.10).

// §0.4 / T10: unchecked arithmetic on an untrusted wire field must be a compile error in every IPC handler
// (the `crate::ipc` arithmetic-overflow deny cascades here; restated at the T10 boundary). The C9 contract
// handler below + the remaining C10/C11/C12 shells do no arithmetic; the deny bites the fill-bodies.
#![deny(clippy::arithmetic_side_effects)]

use std::env::consts::OS;
use std::path::{Path, PathBuf};

use tauri::{AppHandle, Manager};
use tauri_plugin_opener::OpenerExt;

use crate::domain::OpenTarget;
use crate::engines::{AppInfo, EngineHealth};
use crate::isolation::reveal_in_finder;
use crate::orchestrator::{as_the_system_reads_it, RunResultPaths, RunResultStore};
use crate::outcome::{ConversionErrorKind, IpcError};

/// **C9 `open_path`** (§0.4.1) — the DoD "one-click open-folder / open-file" action: reveal or open a recorded
/// output in the OS file manager / default app. The WebView names an **`OpenTarget` id — never a filesystem
/// path** (the 2026-07-06 core-owned-paths owner ruling); the handler **resolves that id against the current
/// run's `State<RunResultStore>`** (§0.4.4) to the core's OWN recorded `PathBuf` — membership IS successful
/// resolution, an unresolvable id is the §7.7.3 refusal (§7.7.2: no WebView path exists to validate,
/// canonicalize or race) — then calls the opener plugin's `OpenerExt` internally (`reveal_item_in_dir` /
/// `open_path`, §7.7.1). There is **no `opener:*` WebView capability** (§0.10) — the Rust-side id-resolution,
/// not a static scope, is the real gate (§7.7.2: beside-source outputs routinely fall outside any OS-known
/// root, so a glob scope could never cover them). This box (P3.79) RE-KEYS the typed §0.4.1 wire CONTRACT — the
/// `{ target } -> Result<(), IpcError>` door (the §0.4 universal error shape) — so the generated `bindings.ts`
/// mirrors the C9 surface, pulling `OpenTarget` onto the wire and retiring `OpenKind` + the WebView `path`.
///
/// - `target` — the §0.6 `OpenTarget` (`CommonRoot` | `DivertRoot` | `Item(ItemId)` | `Residue(ItemId)`)
///   naming which recorded location to surface: a run ROOT (folder browse), a recorded OUTPUT file (launch), or
///   an item's cleanup-residue location (reveal). The §7.7.3 resolution admits only what the run recorded.
///
/// [Build-Session-Entscheidung: P3.51] **Live wire (the P2↔P3 §7.7 build-vs-wire split, Co-Pilot Option ①).**
/// The wire re-key + the `resolve_open_target` id-resolution are P3.79; THIS box makes the handler live.
/// It is AppHandle-coupled boot-glue (§1.1a; G28 signature-exempt — this crate ships no `tauri::test` mock BY
/// DECISION): it injects the `AppHandle`, which reaches the §7.7.1 opener and the §0.4.4 `RunResultStore`,
/// delegates the resolve/refuse DECISION to [`resolve_open_request`] (fetch the current run's paths →
/// `resolve_open_target` → `Ok(OpenerOp)`, or the §7.7.3-refused + §7.5-logged `Err`), and on a resolved
/// `OpenerOp` invokes `OpenerExt` — `reveal_item_in_dir` (a `Residue` reveal), `open_path` (an `Item`
/// file-launch) or one of the two (a root folder-browse), §7.7.1; on macOS a program of its own reveals
/// (`isolation::reveal_in_finder`). Both steps run in `off_the_runtime`. A failure the
/// opener reports maps to `Err(IpcError{ InternalError })` (§2.13 catch-all, the C10 precedent), else `Ok(())`: on
/// Linux a plain open reports none once its launcher has started, a missing file manager included. The refuse/log
/// DECISION is unit-tested over a real `RunResultStore` (no mock, the C8 `resolve_run_summary` precedent); the
/// handler's `AppHandle` injection, its way to the store and the `OpenerExt` invoke are
/// SOURCE-SCAN-pinned (the C10 pattern), and the runtime shell-out through the real window is the §1.6 E2E /
/// §6.6 walkthrough. Two facts stay owned by their boxes: (a) the §2.8 catalog owns the FINAL messages — the
/// strings below are PROVISIONAL neutral English; (b) `kind` is the CONCRETE `ConversionErrorKind`, not the
/// `ErrorKind` alias (the P2.19 convention). `open_path` for an `Item` uses `to_string_lossy` because the
/// §7.7.1 `OpenerExt::open_path` takes `impl Into<String>` (a plugin API constraint); `reveal_item_in_dir`
/// keeps the exact `&Path` (byte-preserving), so a root whose path is no text is revealed.
#[tauri::command]
#[specta::specta]
pub async fn open_path(app: AppHandle, target: OpenTarget) -> Result<(), IpcError> {
    let opener = app.clone();
    off_the_runtime(
        move || resolve_open_request(&app.state::<RunResultStore>(), &target),
        move |op| match op {
            OpenerOp::RevealItemInDir(path) => opener.opener().reveal_item_in_dir(&path).ok(),
            OpenerOp::RevealInFinder(path) => reveal_in_finder(&path).then_some(()),
            OpenerOp::OpenPath(path) => opener
                .opener()
                .open_path(path.to_string_lossy(), None::<&str>)
                .ok(),
        },
    )
    .await
}

/// The look at the disk, then the call, on a blocking thread (§1.1): a drive that has stopped answering holds
/// that thread and no worker of the async runtime, which every command of the app needs.
async fn off_the_runtime(
    look: impl FnOnce() -> Result<OpenerOp, IpcError> + Send + 'static,
    call: impl FnOnce(OpenerOp) -> Option<()> + Send + 'static,
) -> Result<(), IpcError> {
    let failed = || open_error("Could not open the requested location.");
    let work = move || call(look()?).ok_or_else(failed);
    let done = tauri::async_runtime::spawn_blocking(work).await;
    done.unwrap_or_else(|_join| Err(failed()))
}

/// The C9 resolve/refuse DECISION (§7.7.2 / §7.7.3, P3.51) — fetch the CURRENT run's off-wire
/// `RunResultPaths` from the §0.4.4 `RunResultStore` and resolve the `OpenTarget` id to a concrete §7.7.1
/// `OpenerOp` on the core's OWN recorded path, or the §7.7.3 refusal. Separated from the AppHandle-coupled
/// `#[tauri::command]` handler so the decision is directly unit-testable over a real `RunResultStore` (no
/// `tauri::test` mock — the C8 `resolve_run_summary` precedent). Two refusal cases, each LOGGED at `warn`
/// (§7.5): no terminal run retained, and a `target` that does not resolve ([`resolve_open_target`]). The log is
/// PATH-FREE by construction — it records only the `OpenTarget` (a variant tag + an `ItemId` u32 index), never
/// a path, so the §7.5.3 default-level "structural facts only, never a full path" stance holds with NO
/// redaction needed (the id-keyed wire carries no path to leak). [Build-Session-Entscheidung: P3.51]
pub(crate) fn resolve_open_request(
    store: &RunResultStore,
    target: &OpenTarget,
) -> Result<OpenerOp, IpcError> {
    let Some(paths) = store.current_paths() else {
        tauri_plugin_log::log::warn!(
            "C9 open_path refused: no terminal run is retained (target {target:?})"
        );
        return Err(open_error("Could not open the requested location."));
    };
    resolve_open_target(target, &paths).ok_or_else(|| {
        tauri_plugin_log::log::warn!(
            "C9 open_path refused: the current run recorded no {target:?}, or no folder lies there any more"
        );
        open_error("Could not open the requested location.")
    })
}

/// Build the §0.4.3 `IpcError` for a C9 refusal or a failed `OpenerExt` shell-out — the §2.13 `InternalError`
/// catch-all (the C9 shell / C10 precedent) carrying a PROVISIONAL neutral message (the §2.8 catalog owns the
/// final string). No path is ever placed in the error (the id-keyed wire has none — the display-only
/// `path_display`/`residue_display` legs stay `None`). [Build-Session-Entscheidung: P3.51]
fn open_error(message: &str) -> IpcError {
    IpcError {
        kind: ConversionErrorKind::InternalError,
        message: message.into(),
        path_display: None,
        residue_display: None,
    }
}

/// The concrete §7.7.1 `OpenerExt` operation a resolved `OpenTarget` maps to — a PURE descriptor that SELECTS
/// the shell-out call (and carries the core's OWN recorded path) without performing it. The live invocation
/// (`app.opener()` + the `OpenerExt` method, the §0.10 no-`opener:*`-grant Rust-side path) is the P3.51 wire
/// box; this box owns only the resolution.
///
/// Three variants, because §7.7.1 has two concrete methods, `reveal_item_in_dir` (reveal-with-select) and
/// `open_path(_, None)` (open a file in its default app OR a directory in the file manager), and one call of its
/// own that reveals on macOS. An OUTPUT file (`Item`, file launch) maps to `OpenPath`, a `Residue` to a reveal
/// (`mark`; never a launch, §7.7.1), and a run ROOT (`CommonRoot`/`DivertRoot`, folder browse) to the one of the
/// two that starts nothing (`show_folder`). They are constructed by `resolve_open_target` and consumed by the
/// P3.51 live handler.
/// [Build-Session-Entscheidung: P3.79]
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum OpenerOp {
    /// `OpenerExt::reveal_item_in_dir(path)` — open the OS file manager with `path` selected/highlighted.
    RevealItemInDir(PathBuf),
    /// The same on macOS, by a program of its own ([`reveal_in_finder`]).
    RevealInFinder(PathBuf),
    /// `OpenerExt::open_path(path, None)` — open `path` (a file in its OS default app, or a directory in the
    /// file manager) with no explicit program override.
    OpenPath(PathBuf),
}

// [Test-Change: P3.79 — old-obsolete+new-correct, §7.7.2] the removed `opener_op_for` (P2.100 mapping) +
// `open_path_member` (P2.101–103 path-membership gate) — incl. their `#[cfg_attr(not(test), expect(dead_code))]`
// attributes — are FOLDED into `resolve_open_target` below: the 2026-07-06 core-owned-paths ruling re-keys the
// WebView-supplied-path validation to an `OpenTarget` id-resolution (the §0.4.1 C9 row + the §0.4 SUPERSEDED
// note), so the mapping+membership pair is obsolete and the single fold is correct (the removal is intentional,
// not a suppressed assertion — the FP is G70's `expect(`/`assert(`-token scan over the production removal).
/// Resolve a C9 `OpenTarget` id against the current run's OFF-WIRE `RunResultPaths` to the concrete §7.7.1
/// `OpenerExt` op on the core's OWN recorded path — `Some(op)` when the target names something the run
/// recorded, `None` when it does not (the §7.7.3 refusal the P3.51 wire logs, §7.5). This is the 2026-07-06
/// core-owned-paths RE-KEY of the P2.100–103 build-vs-wire split: it FOLDS the former `OpenKind`→`OpenerOp`
/// mapping (P2.100) and the path-membership gate (P2.101–103) into ONE id-resolution — "membership IS
/// successful resolution" (§7.7.2) — so the anti-TOCTOU / canonicalization surface of the old
/// validate-a-given-path gate dissolves: no WebView path exists to validate, canonicalize or race, the only
/// path in play is the core's own recorded one. No `AppHandle` and no `OpenerExt` invoke here — the live wire
/// (which fetches the paths from `State<RunResultStore>::current_paths` and calls the mapped `OpenerOp`) is
/// P3.51 (`resolve_open_request` + the handler); the disk is asked for a folder browse alone. The §7.7.3
/// resolution rules, one per variant:
/// - **File launch** (`Item(id)`) resolves ONLY into the run's recorded OUTPUT files (`item_outputs`, §1.12 /
///   §2.1) — never a source, never an engine intermediate (neither is in the recorded output set); an
///   unknown / output-less id does not resolve. Opens via `OpenPath` (launch in the OS default app).
/// - **Folder browse** (`CommonRoot` / `DivertRoot`) resolves to a run ROOT — `common_root` and, for a
///   split-output batch, `divert_root` (§2.7.3 / §7.7.3) — while a folder lies there; a `DivertRoot` on an
///   undiverted run does not resolve. When a batch splits, BOTH roots resolve, so §5.3 `OpenActions` renders TWO
///   open-folder buttons (§7.7.1). `show_folder` picks the call.
/// - **Reveal** (`Residue(id)`) resolves to the item's recorded §2.6.4 cleanup-residue location
///   (`item_residues`); a residue-free id does not resolve. Reveals (never launches), see `mark`.
///
/// The `match` is wildcard-free, so a future `OpenTarget` variant fails to compile here until it is resolved
/// (the §0.6 / §0.7 exhaustive-dispatch discipline). [Build-Session-Entscheidung: P3.79]
// [Test-Change: P3.51 — old-obsolete+new-correct, §7.7.1] resolve_open_target is now PROD-LIVE — the P3.51
// handler routes through resolve_open_request into here — so its dead-until-P3.51 not-test dead-code lint
// attribute is removed: the fn is genuinely used in the production build now, so the dead-code lint no longer
// fires and a leftover lint-expectation would be UNFULFILLED under -D warnings. The removed attribute line is
// G70's token-scan FP over a production attribute removal, not a suppressed test assertion.
pub(crate) fn resolve_open_target(target: &OpenTarget, paths: &RunResultPaths) -> Option<OpenerOp> {
    let files = may_be_marked(paths, OS);
    match target {
        // Folder browse: a run ROOT (§7.7.1). DivertRoot resolves only on a split-output run (§2.7.3) — else
        // the §7.7.3 refusal.
        OpenTarget::CommonRoot => show_folder(&paths.common_root, files, OS),
        OpenTarget::DivertRoot => show_folder(paths.divert_root.as_deref()?, files, OS),
        // File launch: only a recorded OUTPUT file (§7.7.3 — never a source/intermediate); an unknown id does
        // not resolve. The real output PathBufs live off-wire in RunResultPaths.item_outputs (§2.10.1).
        OpenTarget::Item(id) => paths.item_outputs.get(id).cloned().map(OpenerOp::OpenPath),
        // Reveal: the item's recorded §2.6.4 cleanup-residue location, reveal-only (§7.7.1); a residue-free id
        // does not resolve.
        OpenTarget::Residue(id) => Some(mark(paths.item_residues.get(id)?.clone(), OS)),
    }
}

/// What may be marked in a folder of the run: what was made, and on macOS, where nothing was, a dropped file. What is
/// marked is selected: in Finder the next Return renames it, elsewhere the next Enter can start it, and what was
/// dropped can be a stranger's program. So without a result the folder itself is marked there, in the window above.
fn may_be_marked<'a>(paths: &'a RunResultPaths, os: &str) -> impl Iterator<Item = &'a PathBuf> {
    let made = paths.item_outputs.values();
    let dropped = (os == "macos").then_some(&paths.dropped);
    made.chain(dropped.into_iter().flatten())
}

/// How something is marked in the file manager. On macOS a program of its own asks Finder: the plugin does it inside
/// the app, where it can be called in two ways: with one of them two quick presses ended the app, with the other a
/// Finder that hung held the window (§7.7.1). On Linux nothing comes where no file manager answers. Whoever lifts the
/// plugin sees to it that this stays so: a way of its own that opens the folder then would start what is only to be
/// marked.
fn mark(path: PathBuf, os: &str) -> OpenerOp {
    match os {
        "macos" => OpenerOp::RevealInFinder(path),
        _ => OpenerOp::RevealItemInDir(path),
    }
}

/// How a folder of the run comes to the screen without a program being started (§7.7.3), decided right before
/// the call. `None` when no folder lies there any more: an opener would take whatever has that name now. The
/// folder is opened where that shows a folder and nothing else. Elsewhere the file manager marks what in it leads
/// to the first of the files, so that the folder's own window comes up; when none of them lies in it the folder itself
/// is marked, in the window above.
fn show_folder<'a>(
    folder: &Path,
    files: impl IntoIterator<Item = &'a PathBuf>,
    os: &str,
) -> Option<OpenerOp> {
    if !folder.is_absolute() {
        return None;
    }
    // No dropped path holds a `..` (§1.1). The Downloads folder can, as it stands in the person's settings (§2.7.3),
    // and an opener that reads the text can go another way there than the system.
    let folder = &as_the_system_reads_it(folder).ok()?;
    if !folder.is_dir() {
        return None;
    }
    if opens_only_as_a_folder(folder, os) {
        // On Linux some openers take a path with a separator at its end for nothing but a folder: what takes its
        // place after the look has less time then (§7.7.3).
        let path = match os {
            "windows" => folder.to_path_buf(),
            _ => folder.join(""),
        };
        return Some(OpenerOp::OpenPath(path));
    }
    // Off macOS no link: on Linux the plugin makes a path real before it marks it, so the window of another folder
    // would come. On macOS one that leads somewhere: `open` marks the link itself, but looks through it first.
    let there = |step: &Path| (os == "macos" || !step.is_symlink()) && step.exists();
    Some(mark(what_to_mark(folder, files, there)?, os))
}

/// The first thing in the folder that leads to one of the files and is still there, else the folder itself. The path
/// of a file tells whether it lies in the folder: it begins with the folder as it was dropped or chosen, or as the
/// disk spells it, which is how a copy beside its source is recorded. The disk is asked for that first step alone,
/// never for a file further down or elsewhere: its drive may have stopped answering. After fifty steps that are gone
/// it is not asked any more: on a slow drive each takes its time.
fn what_to_mark<'a>(
    folder: &Path,
    files: impl IntoIterator<Item = &'a PathBuf>,
    there: impl Fn(&Path) -> bool,
) -> Option<PathBuf> {
    let real = dunce::canonicalize(folder).ok()?;
    let leads_to = |file: &PathBuf| {
        let inside = file.strip_prefix(folder);
        let inside = inside.or_else(|_| file.strip_prefix(&real)).ok()?;
        Some(folder.join(inside.components().next()?))
    };
    let mut steps = files.into_iter().filter_map(leads_to).take(50);
    let marked = steps.find(|step| there(step));
    Some(marked.unwrap_or_else(|| folder.to_path_buf()))
}

/// Not on macOS, where opening starts a folder that is a program package, and no name tells which one is. On Linux
/// not with an `AppRun` in it, which makes it a program for some file managers, not with an ending that makes it one
/// for GNUstep's opener, and not with a control character or a backslash in its path: an opener script may read such
/// a name as something else. Windows asks no script.
fn opens_only_as_a_folder(folder: &Path, os: &str) -> bool {
    folder.to_str().is_some_and(|path| match os {
        "macos" => false,
        "windows" => true,
        _ => {
            // Only "there is none" counts as none. At the limit of a path's length, or on a drive that fails, the
            // disk does not say it.
            let look = folder.join("AppRun").symlink_metadata();
            let none = look.is_err_and(|error| error.kind() == std::io::ErrorKind::NotFound);
            // The three `gopen` starts. Like there, separators at the end do not count, and no other spelling does.
            let ending = folder.extension().and_then(std::ffi::OsStr::to_str);
            let program = matches!(ending, Some("app" | "debug" | "profile"));
            none && !program && !path.contains(|sign: char| sign.is_control() || sign == '\\')
        }
    })
}

/// The compiled-in canonical Ne-IA GitHub Releases URL C10 opens in the default browser (§7.6.2 / §7.7.2) —
/// the single authentic-builds origin (SSOT *Distribution & download trust*). Compiling the URL in, rather
/// than taking one as a WebView argument, IS the §7.7.2 C10 gate: the command carries no `url` wire parameter,
/// so there is no URL-injection surface — the one permitted, user-initiated network origin is this fixed
/// `https` constant and nothing else. [Build-Session-Entscheidung: P2.104]
const PROJECT_PAGE_URL: &str = "https://github.com/Ne-IA/convertia/releases";

/// **C10 `open_project_page`** (§0.4.1) — the **only** permitted, user-initiated network action: opens the
/// fixed compiled-in canonical Ne-IA GitHub Releases URL (the `PROJECT_PAGE_URL` constant, §7.6.2) in the
/// default browser via `OpenerExt::open_url` (§7.7.1). The WebView supplies **no URL** — the handler opens the
/// compiled-in constant, so there is no URL-injection surface (§7.7.2); there is **no `opener:*` WebView
/// capability** (§0.10 — a Rust-internal `OpenerExt` call is not capability-gated), and no fetch/parse of the
/// page itself (§7.6.1 no phone-home). The typed §0.4.1 wire CONTRACT (`{} -> Result<(), IpcError>`, the §0.4
/// universal error shape) was authored by P2.33; the generated `bindings.ts` mirrors the **arg-less** C10
/// surface — the `AppHandle` is a Tauri-injected arg, NOT part of the wire signature.
///
/// [Build-Session-Entscheidung: P2.33 → filled P2.104] **The body now performs the real shell-out.** P2.33
/// authored the typed contract with an honest `Err(InternalError)` shell — returning `Ok(())` from a shell that
/// opened nothing would falsely claim the page opened (the fabricated success CLAUDE §5 forbids). **P2.104
/// replaces that shell** with the real open: the handler binds an `AppHandle`, so it is AppHandle-coupled
/// boot-glue (§1.1a; G28 signature-exempt — its wiring is source-scan-pinned, this crate ships no `tauri::test`
/// mock BY DECISION), and hands the compiled-in constant to the §7.7.1 opener — `Ok(())` on a successful
/// shell-out, `Err(IpcError{ kind: InternalError, … })` on a genuine `OpenerExt` failure (no browser / OS
/// error). Two facts stay owned by their named boxes: (a) the §2.8 catalog box owns the FINAL message — the
/// string below is a PROVISIONAL neutral English one — and must add a COMMAND-level string (the §2.8 catalog is
/// item-scoped); (b) `kind` is the CONCRETE `ConversionErrorKind`, not the `ErrorKind` alias (the P2.19
/// convention).
#[tauri::command]
#[specta::specta]
pub async fn open_project_page(app: AppHandle) -> Result<(), IpcError> {
    app.opener()
        .open_url(PROJECT_PAGE_URL, None::<&str>)
        .map_err(|_err| IpcError {
            kind: ConversionErrorKind::InternalError,
            message: "Could not open the project page.".into(),
            path_display: None,
            residue_display: None,
        })
}

/// **C11 `get_app_info`** (§0.4.1) — version, build id, platform, and the §3.7 third-party-licenses / NOTICE
/// data for the §5.9 About screen (§7.2.3); no network — every field is gathered in-process / in-bundle. This
/// box (P2.34) authors the typed §0.4.1 wire CONTRACT — the `{} -> Result<AppInfo, IpcError>` door (the §0.4
/// universal error shape; the §0.4.1 table Response column `AppInfo` is the success `T`, wrapped in `Result`
/// like every command) — so the generated `bindings.ts` mirrors the C11 surface and **pulls the §7.2.3
/// `AppInfo` graph (and its embedded §3.2.2 `Platform`) onto the wire** via this return: the §0.6
/// defer-registration-to-the-consumer pattern (the `EngineId`/`ScanProgress`/`ConversionEvent` precedent),
/// the first consumer of the `AppInfo`/`Platform` types authored at P2.112/P2.132.
///
/// [Build-Session-Entscheidung: P2.34 → filled P2.98] **The body now assembles a real `Ok(AppInfo)`.** P2.34
/// authored the typed `{} -> Result<AppInfo, IpcError>` contract with an honest `Err` shell — `AppInfo` has
/// no honest zero value, so fabricating an `Ok(AppInfo)` with an empty `version`/`build_id` would LIE that
/// real app info exists (CLAUDE §5; the §5.9 About screen would render blanks). **P2.98 replaced that shell**
/// with `Ok(AppInfo::gather())` — the §7.2.3 producer in `crate::engines` gathering all four fields in-process
/// / in-bundle with NO network (§2.11): `version` (`CARGO_PKG_VERSION`), `build_id` (the `build.rs` §6
/// producer), `platform` (the running §3.2.2 target), and `third_party_notice` (the bundled §3.7 notice). C11
/// stays `AppHandle`-free — `version` via `CARGO_PKG_VERSION` is identical to `app.package_info().version`
/// (`tauri.conf.json` omits `version`, so Tauri inherits the Cargo version; §7.6.2 offers either) — so it
/// remains a pure, unit-testable command. It cannot fail: `get_app_info` returns `Ok` unconditionally (the
/// `Result` wrapper is the §0.4 universal command shape, not a runtime error path here).
#[tauri::command]
#[specta::specta]
pub async fn get_app_info() -> Result<AppInfo, IpcError> {
    Ok(AppInfo::gather())
}

/// **C12 `get_engine_health`** (§0.4.1) — the cached §7.2.3 startup self-check (which bundled engines are
/// present/runnable, which §3.4 patent-gated targets are available on this platform), feeding §5.2
/// (disable/omit unavailable targets) and the §7.2.4 startup-fault surface. This box (P2.113) WIRES the typed
/// §0.4.1 wire CONTRACT — the `{} -> Result<EngineHealth, IpcError>` door (the §0.4 universal error shape; the
/// §0.4.1 table Response column `EngineHealth` is the success `T`, wrapped in `Result` like every command) —
/// so the generated `bindings.ts` mirrors the C12 surface and **pulls the §7.2.3 `EngineHealth` graph
/// (`EngineHealth` → `EngineStatus` → `EngineId`, + the embedded §0.6 `TargetId`) onto the wire** via this
/// return: the §0.6 defer-registration-to-the-consumer pattern (the `AppInfo`/`Platform`-via-C11 precedent),
/// this being the first consumer of the `EngineStatus`/`EngineHealth` types authored at P2.110/P2.111.
///
/// [Build-Session-Entscheidung: P2.113] **Honest `Err` shell — the C3/C4/C5/C6/C8/C9 shell branch, NOT a
/// fabricated `Ok`.** The cached `EngineHealth` is produced by the §7.2.3 startup ENGINE PROBE, which is P4.45
/// (the §7.2.1 step-3 verifier body); with no probe having populated the cache, there is no honestly-probed
/// `EngineHealth` to return — fabricating an `Ok(EngineHealth{ … })` here would CLAIM a startup self-check
/// result that never ran (the fabricated success CLAUDE §5 forbids; the identical reason C11's P2.34 shell
/// returned `Err` before P2.98 assembled the real `AppInfo`). So the shell returns the genuine
/// `Err(IpcError{ kind: InternalError, … })` (§2.13 catch-all, the C9 shell precedent), and **P4.45 replaces
/// this shell with the real cached `Ok(EngineHealth)`** (populate the C12 contract from the startup probe —
/// the build-vs-wire split, the C9 → P3.51 precedent). Two facts stay owned by their named boxes: (a) the §2.8
/// catalog box owns the FINAL message — the string below is a PROVISIONAL neutral English one — and must add a
/// COMMAND-level string (the §2.8 catalog is item-scoped); (b) `kind` is the CONCRETE `ConversionErrorKind`,
/// not the `ErrorKind` alias (the P2.19 convention).
#[tauri::command]
#[specta::specta]
pub async fn get_engine_health() -> Result<EngineHealth, IpcError> {
    Err(IpcError {
        kind: ConversionErrorKind::InternalError,
        message: "Engine health is unavailable.".into(),
        path_display: None,
        residue_display: None,
    })
}

#[cfg(test)]
mod c9_contract {
    //! §6.4.1 unit (G15): the P3.51 C9 `open_path` LIVE WIRE. The handler is AppHandle-coupled boot-glue (§1.1a;
    //! no `tauri::test` mock BY DECISION), so its resolve/refuse DECISION lives in `resolve_open_request`
    //! — unit-tested here over a REAL `RunResultStore` (the C8 `resolve_run_summary` precedent) — while the
    //! handler's `AppHandle` injection, its way to the store and the §7.7.1 `OpenerExt` invoke are
    //! SOURCE-SCAN-pinned (the C10 `open_project_page` pattern); the runtime shell-out is the §1.6 E2E / §6.6
    //! walkthrough.
    //!
    //! [Test-Change: P3.51 — old-obsolete+new-correct, §0.4.1] the P3.79 shell contract test
    //! (`block_on(open_path(OpenTarget::CommonRoot))` → the honest pre-wire `Err(InternalError)`) is OBSOLETE: the
    //! shell it exercised no longer exists (this box injects the `AppHandle` + `State<RunResultStore>` and does the
    //! real resolve+invoke), so the handler is uninvocable without a Tauri runtime (§1.1a — no mock). It is
    //! REPLACED by the `resolve_open_request` decision test (STRICTLY STRONGER — it asserts the RESOLVE leg the
    //! shell never had, over a real store) + the handler source-scan (the C10/C8 boot-glue stratification), NOT a
    //! dropped assertion. [Build-Session-Entscheidung: P3.51]
    use super::*;
    use crate::domain::{CollectedSetId, ItemId, RunId};
    use crate::orchestrator::{RunResult, Totals};
    use std::collections::BTreeMap;

    /// Retain a minimal terminal run in `store` for the resolve tests: one recorded output keyed by `ItemId` 0,
    /// the given roots, no residues — enough to exercise `resolve_open_request` (the §1.12 projection is tested
    /// in `crate::orchestrator`; here we test the store fetch → resolve/refuse). Mirrors the C8 `a_retained_run`
    /// helper. The retained `RunResult`'s own `run_id` is irrelevant — `current_paths` is run-id-free (§7.7.2).
    fn retain_run(store: &RunResultStore, common: &str, divert: Option<&str>) {
        let run_id = serde_json::from_str::<RunId>(r#""77777777-7777-4777-8777-777777777777""#)
            .expect("RunId deserializes from a uuid string");
        let collected_set_id =
            serde_json::from_str::<CollectedSetId>(r#""77777777-7777-4777-8777-777777777776""#)
                .expect("CollectedSetId deserializes from a uuid string");
        let result = RunResult {
            collected_set_id,
            run_id,
            items: vec![],
            totals: Totals {
                succeeded: 0,
                failed: 0,
                cancelled: 0,
                skipped: 0,
            },
            cleanup_incomplete: vec![],
            // The §1.12 batch line is irrelevant here (this fixture exercises the store re-serve, not the
            // projection that assembles it — see this helper's doc). [Build-Session-Entscheidung: P3.59]
            summary_line_display: String::new(),
            common_root_display: common.to_string(),
            divert_root_display: divert.map(str::to_string),
        };
        let mut item_outputs = BTreeMap::new();
        item_outputs.insert(
            ItemId::from_index(0),
            PathBuf::from(format!("{common}/data.tsv")),
        );
        let paths = RunResultPaths {
            common_root: PathBuf::from(common),
            divert_root: divert.map(PathBuf::from),
            item_outputs,
            item_residues: BTreeMap::new(),
            dropped: Vec::new(),
        };
        store.retain(result, paths);
    }

    // §6.4.1 unit (G15): the P3.51 resolve/refuse DECISION over a real `RunResultStore` (no tauri::test mock, the
    // C8 precedent) — an EMPTY store (no terminal run) refuses (§7.7.3, InternalError); a retained run resolves
    // CommonRoot while its folder is there and a recorded Item to its output launch; an unknown Item id
    // refuses. This is the RESOLVE leg the pre-wire shell never had. The refusal is also LOGGED (§7.5) — the
    // pathless `log::warn!` is structurally pinned by the handler source-scan below (§1.1a: the log runs under no
    // installed logger in this unit, so its effect, not its emission, is what the decision test asserts).
    #[test]
    fn resolve_open_request_resolves_a_recorded_target_else_refuses() {
        let store = RunResultStore::default();
        // No terminal run retained → the §7.7.3 refusal (InternalError catch-all).
        assert_eq!(
            resolve_open_request(&store, &OpenTarget::CommonRoot)
                .expect_err("an empty store has no run to resolve against")
                .kind,
            ConversionErrorKind::InternalError,
            "§7.7.3: with no terminal run retained, every target is refused (the InternalError catch-all)"
        );
        let dir = tempfile::tempdir().expect("a folder");
        retain_run(&store, dir.path().to_str().expect("text"), None);
        assert!(
            resolve_open_request(&store, &OpenTarget::CommonRoot).is_ok(),
            "§7.7.3: a retained run resolves its common root"
        );
        retain_run(&store, "/out", None);
        // [Test-Change: P4.108 — old-obsolete+new-correct, §7.7.3] the old check wanted `/out` handed over as a
        // folder, and none lies there: a root is looked up right before the call.
        assert_eq!(
            resolve_open_request(&store, &OpenTarget::CommonRoot)
                .expect_err("no folder lies there")
                .kind,
            ConversionErrorKind::InternalError,
            "§7.7.3: a root where no folder lies is refused"
        );
        assert_eq!(
            resolve_open_request(&store, &OpenTarget::Item(ItemId::from_index(0)))
                .expect("the recorded item resolves to its output launch"),
            OpenerOp::OpenPath(PathBuf::from("/out/data.tsv")),
            "§7.7.3: a recorded Item resolves to its output file (launch via OpenPath)"
        );
        assert_eq!(
            resolve_open_request(&store, &OpenTarget::Item(ItemId::from_index(9)))
                .expect_err("an unrecorded item id does not resolve")
                .kind,
            ConversionErrorKind::InternalError,
            "§7.7.3: an Item id absent from the recorded outputs is refused"
        );
    }

    // Both may wait: `block_on` panics on a worker of any runtime and does nothing on a blocking thread. A handler
    // that no longer goes through `off_the_runtime` leaves it unused, and that is red as well.
    #[tokio::test]
    async fn the_look_and_the_call_leave_the_runtime_free() {
        let waits = || tokio::runtime::Handle::current().block_on(async {});
        // Two thread ids that differ would not say it: a task of its own runs on a worker as well, on another one.
        let look = move || {
            waits();
            Ok(OpenerOp::OpenPath(PathBuf::from("/a")))
        };
        let call = move |_op| {
            waits();
            Some(())
        };
        assert_eq!(off_the_runtime(look, call).await, Ok(()));
    }

    #[tokio::test]
    async fn a_refusal_a_failed_call_and_a_panic_all_come_back_as_the_error() {
        let found = || Ok(OpenerOp::OpenPath(PathBuf::from("/a")));
        let refuses = || Err(open_error("refused"));
        let breaks = || Ok(std::hint::black_box(None::<OpenerOp>).unwrap());
        let opens = |_op| Some(());
        let refused = off_the_runtime(refuses, opens).await;
        assert_eq!(refused, Err(open_error("refused")));
        let failed = Err(open_error("Could not open the requested location."));
        assert_eq!(off_the_runtime(found, |_op| None).await, failed);
        assert_eq!(off_the_runtime(breaks, opens).await, failed);
    }

    /// The production prefix of `system.rs` (everything before the FIRST `#[cfg(test)]`), so a needle declared
    /// here never self-matches — the C10 `production_system_source` pattern (each contract module keeps its own).
    fn production_system_source() -> &'static str {
        let full = include_str!("system.rs");
        full.split_once(concat!("#[cfg", "(test)]"))
            .map_or(full, |(prefix, _)| prefix)
    }

    // §6.4.1 unit (G15): the C9 handler is AppHandle-coupled boot-glue (§1.1a) — a source-scan pins that it binds
    // an `AppHandle`, reaches the `RunResultStore`, delegates to `resolve_open_request`, and invokes BOTH §7.7.1
    // `OpenerExt` methods (`reveal_item_in_dir` for a Residue reveal, `open_path` for an Item launch). The
    // C10 pattern: the runtime shell-out is the §1.6 E2E; here the WIRING is structurally pinned. Needles
    // `concat!`-assembled (self-match avoidance — the tokens appear only in the handler body, never the prose).
    // [Build-Session-Entscheidung: P3.51]
    // [Test-Change: P4.108 — old-obsolete+new-correct, §7.7.3] the store is no argument of the handler any more:
    // it is fetched where the look runs, in the closure that leaves the runtime.
    // [Test-Change: P4.108 — old-obsolete+new-correct, §7.7.3] each call stands with the answer it belongs to: with
    // two of them exchanged what is to be marked would be opened. Read without spaces, so a new line breaks nothing.
    #[test]
    fn open_path_handler_binds_the_apphandle_state_and_invokes_the_opener() {
        let src: String = production_system_source().split_whitespace().collect();
        for needle in [
            concat!("app:App", "Handle"),
            concat!(
                "move||resolve_open_",
                "request(&app.state::<RunResultStore>()"
            ),
            concat!(
                "RevealItemInDir(path)=>",
                "opener.opener().reveal_item_in_dir(&path)"
            ),
            concat!("RevealInFinder(path)=>", "reveal_in_finder(&path)"),
            concat!(
                "OpenPath(path)=>",
                "opener.opener().open_path(path.to_string_lossy"
            ),
            // What was left behind is marked as a folder is, on macOS by that program too.
            concat!("Some(mark(paths.", "item_residues.get(id)?.clone(),OS))"),
        ] {
            assert!(
                src.contains(needle),
                "§7.7.1/§1.1a: the C9 handler must bind AppHandle + State<RunResultStore>, delegate to \
                 resolve_open_request, and invoke both OpenerExt methods (missing `{needle}`)"
            );
        }
    }
}

// [Test-Change: P3.79 — old-obsolete+new-correct, §7.7.2] the P2.100 `c9_opener_op` `OpenKind`→`OpenerOp`
// mapping module AND the P2.101/P2.102/P2.103/P2.137 `c9_membership` module BOTH stood here and are DELETED,
// REPLACED by the `c9_resolution` module at the end of this file: they validated a WebView-SUPPLIED `path` (the
// `opener_op_for` mapping + the `open_path_member` gate incl. the anti-TOCTOU `..`-perturbation /
// benign-lexical-no-op property). Under the 2026-07-06 core-owned-paths ruling the WebView can no longer NAME a
// path (the §0.4.1 C9 row + the §0.4 SUPERSEDED note), so there is NO WebView path to validate, canonicalize or
// race (§7.7.2) — the whole path-perturbation surface DISSOLVES. The new expectation (id → recorded `OpenerOp`,
// total by construction) is verified in `c9_resolution` by reading back each variant against a real
// `RunResultPaths` (test-strategy §0.2). This single tombstone justifies the whole deleted two-module block.

#[cfg(test)]
mod c10_contract {
    //! §6.4.1 unit (G15): the §0.4.1 C10 `open_project_page` shell-out body (P2.104). The handler now binds an
    //! `AppHandle` (to reach the §7.7.1 opener and open the compiled-in URL), so it is AppHandle-coupled
    //! boot-glue (the §1.1a pattern — NOT cargo-test-invocable; this crate ships no `tauri::test` mock BY
    //! DECISION, G28 signature-exempt). The PURE part — the compiled-in `PROJECT_PAGE_URL` value — is
    //! unit-tested here; the handler WIRING (bind the AppHandle, open the compiled-in constant via the opener)
    //! is source-scan-pinned; the runtime open is the §1.6 E2E / §6.6 walkthrough. [Build-Session-Entscheidung: P2.104]
    //!
    //! [Test-Change: P2.104 — old-obsolete+new-correct, §7.7.2/§7.6.2] the P2.33 direct
    //! `block_on(open_project_page())` contract test is OBSOLETE — P2.104 filled the body and the handler now
    //! binds an `AppHandle`, uninvocable without a Tauri runtime (none in cargo-test, §1.1a). It is REPLACED by
    //! the `PROJECT_PAGE_URL` constant unit test (the pure value, read back directly) + the handler source-scan
    //! — the sanctioned boot-glue stratification (the C1 `drain_intake` P2.60 / C13 `cancel_ingest` P2.71
    //! precedent), NOT a dropped assertion.
    use super::*;

    /// The production prefix of `system.rs` (everything before the FIRST `#[cfg(test)]`), so a needle declared
    /// in this test can never self-match — mirroring the intake.rs `c1_contract`/`c13_contract` helpers (each
    /// contract module keeps its own copy, the established per-module test-helper pattern).
    fn production_system_source() -> &'static str {
        let full = include_str!("system.rs");
        full.split_once(concat!("#[cfg", "(test)]"))
            .map_or(full, |(prefix, _)| prefix)
    }

    // §6.4.1 unit (G15): the compiled-in §7.6.2 URL is the canonical Ne-IA GitHub Releases page over https — the
    // single authentic-builds origin. Read-back proof (test-strategy §0.2): the exact literal is asserted, plus
    // the two security invariants the §7.7.2 no-injection posture rests on — https (never a downgradeable http)
    // and the canonical Ne-IA/convertia host (never an arbitrary origin).
    #[test]
    fn project_page_url_is_the_canonical_https_ne_ia_releases_page() {
        assert_eq!(
            PROJECT_PAGE_URL, "https://github.com/Ne-IA/convertia/releases",
            "§7.6.2: C10 opens the canonical Ne-IA GitHub Releases page"
        );
        assert!(
            PROJECT_PAGE_URL.starts_with("https://"),
            "§7.7.2: the only permitted network action opens an https origin, never a downgradeable http one"
        );
        assert!(
            PROJECT_PAGE_URL.starts_with("https://github.com/Ne-IA/convertia"),
            "§7.6.2: the origin is the canonical Ne-IA/convertia GitHub project, not an arbitrary host"
        );
    }

    // §6.4.1 unit (G15): the C10 handler is AppHandle-coupled boot-glue — a source-scan pins that it binds an
    // `AppHandle` and opens the compiled-in `PROJECT_PAGE_URL` constant via `OpenerExt::open_url` (the §7.7.2
    // no-WebView-URL / no-injection wiring), rather than the P2.33 `Err` shell. Needles `concat!`-assembled
    // (self-match avoidance); the literal call form appears only in the handler body, never the doc prose, so
    // the scan pins the CALL, not a comment. [Build-Session-Entscheidung: P2.104]
    #[test]
    fn open_project_page_handler_opens_the_compiled_in_url_via_the_opener() {
        let src = production_system_source();
        for needle in [
            concat!("open_project_page(app: App", "Handle"),
            concat!("open_", "url(PROJECT_PAGE_URL"),
        ] {
            assert!(
                src.contains(needle),
                "§7.7.1/§7.7.2: C10 must bind an AppHandle and open the compiled-in PROJECT_PAGE_URL via \
                 OpenerExt::open_url (missing `{needle}`)"
            );
        }
    }
}

#[cfg(test)]
mod c11_contract {
    //! §6.4.1 unit (G15): the §0.4.1 C11 `get_app_info` typed CONTRACT (P2.34) + its filled body (P2.98). The
    //! handler returns `{} -> Result<AppInfo, IpcError>` (the §0.4 universal shape; `AppInfo` is the §0.4.1
    //! Response `T` pulled onto the wire via this return), so the P2.21 all-shells `block_on(get_app_info())`
    //! invocation in `crate::ipc` (mod.rs) lives here (mirroring the C2b/C10 move). P2.98 filled the body — it
    //! now assembles a real `Ok(AppInfo)` — so this test asserts the assembled payload's four fields, not the
    //! former `Err` shell. [Build-Session-Entscheidung: P2.34 → filled P2.98]
    use super::*;
    use tauri::async_runtime::block_on;

    // §6.4.1 unit (G15): the C11 contract is invocable with no args ({}) and, since P2.98 filled the body,
    // returns a real `Ok(AppInfo)` (§7.2.3) — the four fields assembled by `AppInfo::gather()`. Read-back proof
    // (test-strategy §0.2): version is CARGO_PKG_VERSION, build_id is the non-empty §6 build.rs id, platform is
    // the running target, and the §3.7 notice is embedded. [Test-Change: P2.98 — the old Err-shell expectation
    // is obsolete (P2.98 landed the real Ok(AppInfo) assembly per §7.2.3 / the P2.34 shell note), the new Ok
    // expectation is correct (verified by reading back the four real fields), §7.2.3]
    #[test]
    fn c11_get_app_info_contract_is_invocable_and_typed() {
        let out: Result<AppInfo, IpcError> = block_on(get_app_info());
        let info = out.expect(
            "§7.2.3/P2.98: C11 now assembles a real Ok(AppInfo) (version/build_id/platform/notice) — no \
             AppHandle, so it cannot fail; the typed Result<AppInfo, IpcError> signature is the §0.4 shape",
        );
        assert_eq!(
            info.version,
            env!("CARGO_PKG_VERSION"),
            "§7.2.3: version is the crate CARGO_PKG_VERSION (== app.package_info().version)"
        );
        assert!(
            !info.build_id.is_empty(),
            "§7.2.3: build_id is the §6 build.rs producer, never empty"
        );
        assert_eq!(
            info.platform,
            crate::engines::current_platform(),
            "§7.2.3: platform is the running compile target"
        );
        assert!(
            info.third_party_notice.contains("ConvertIA"),
            "§3.7: the bundled notice rides thirdPartyNotice"
        );
    }
}

#[cfg(test)]
mod c12_contract {
    //! §6.4.1 unit (G15): the §0.4.1 C12 `get_engine_health` typed CONTRACT (P2.113). The handler returns
    //! `{} -> Result<EngineHealth, IpcError>` (the §0.4 universal shape; `EngineHealth` is the §0.4.1 Response
    //! `T` pulled onto the wire via this return, registering the §7.2.3 `EngineHealth`/`EngineStatus`/`EngineId`
    //! graph (plus the embedded `TargetId`) into `bindings.ts`), so the P2.21 all-shells
    //! `block_on(get_engine_health())` invocation in `crate::ipc` (the now-removed `command_surface` mod — C12
    //! was its last bare shell) is
    //! REPLACED here by C12's own typed-contract test, completing the P2.21-scheduled per-command move. The
    //! shell returns the genuine §7.2.3 pre-probe `Err(InternalError)` (no populated cache to read — the §7.2.1
    //! step-3 probe is P4.45); SHAPE is asserted, NOT the provisional message (owned by the §2.8 catalog box);
    //! P4.45 replaces the shell with the real cached `Ok(EngineHealth)`. [Build-Session-Entscheidung: P2.113]
    //!
    //! [Test-Change: P2.113 — old-obsolete+new-correct, §0.4.1] the P2.21 `command_surface` all-shells
    //! `every_registered_command_shell_is_invocable` exerciser is REMOVED: it existed to invoke the still-bare
    //! `()` interface shells, and with C12 filled here there are ZERO bare shells left (all 14 commands carry
    //! their own typed-contract test — the P2.22–P2.35/P2.98/P2.104 per-command moves), so the all-bare-shells
    //! exerciser is obsolete (old-obsolete). Its invocability coverage is fully subsumed by the 14 per-command
    //! contract tests (new-correct — verified: C12's line moves here). Not a dropped assertion — the removed
    //! test carried a bare `block_on(...)` statement, no assertion.
    use super::*;
    use tauri::async_runtime::block_on;

    // §6.4.1 unit (G15): the C12 contract is invocable with no args ({}) and returns a `Result<EngineHealth,
    // IpcError>` (the §0.4 universal error shape). The shell has no populated §7.2.3 cache to read (the step-3
    // startup probe is P4.45), so it returns the genuine pre-probe `Err(InternalError)` — the same honest-shell
    // branch as C3/C4/C5/C6/C8/C9 (no fabricated Ok). SHAPE asserted (kind == InternalError), NOT the
    // provisional message (owned by the §2.8 catalog box); P4.45 replaces the shell with the real cached
    // `Ok(EngineHealth)`. [Build-Session-Entscheidung: P2.113]
    #[test]
    fn c12_get_engine_health_contract_is_invocable_and_typed() {
        let out: Result<EngineHealth, IpcError> = block_on(get_engine_health());
        let err = out.expect_err(
            "§0.4.1/§7.2.3: the C12 shell has no populated cache to read (the step-3 startup probe is P4.45), \
             so the §7.2.3 self-check returns the genuine pre-probe Err(InternalError); the typed \
             Result<EngineHealth, IpcError> signature is the P2.113 deliverable",
        );
        assert_eq!(
            err.kind,
            ConversionErrorKind::InternalError,
            "§2.13: the pre-probe shell outcome is the InternalError catch-all — SHAPE asserted, NOT the \
             provisional message (the §2.8 catalog box owns the final string)"
        );
    }
}

#[cfg(test)]
mod c9_resolution {
    //! §6.4.1 unit (G15): the P3.79 C9 `resolve_open_target` id-resolution — resolution of an `OpenTarget`
    //! id against the off-wire `&RunResultPaths` to a concrete §7.7.1 `OpenerExt` op (no AppHandle /
    //! OpenerExt; the live wire is P3.51). It FOLDS the former P2.100 `OpenKind`→`OpenerOp` mapping and the
    //! P2.101–103 path-membership gate into ONE resolution — "membership IS successful resolution" (§7.7.2).
    //! Covers the §7.7.3 rules the old gate covered (output-file launch, root folder-browse incl. split-output,
    //! residue reveal) PLUS the refusal cases the id form introduces (unknown id, undiverted `DivertRoot`,
    //! residue-free `Residue`, disjoint launch/reveal tables). [Build-Session-Entscheidung: P3.79]
    //! [Test-Change: P3.79 — old-obsolete+new-correct, §7.7.2] this module REPLACES the deleted `c9_opener_op`
    //! (P2.100 mapping) + `c9_membership` (P2.101–103 path-membership incl. the P2.137 anti-traversal property):
    //! the 2026-07-06 core-owned-paths ruling retires the WebView path (the §0.4.1 C9 row), so the
    //! path-perturbation surface those covered dissolves and id-resolution is the correct successor.
    use super::*;
    use crate::domain::ItemId;

    /// A `RunResultPaths` builder for the resolution tests: outputs + residues keyed by explicit `ItemId`
    /// index, the two roots given directly. Shared by the cases below.
    fn paths_with(
        outputs: &[(u32, &str)],
        common_root: &str,
        divert_root: Option<&str>,
        residues: &[(u32, &str)],
    ) -> RunResultPaths {
        RunResultPaths {
            common_root: PathBuf::from(common_root),
            divert_root: divert_root.map(PathBuf::from),
            item_outputs: outputs
                .iter()
                .map(|(i, p)| (ItemId::from_index(*i), PathBuf::from(p)))
                .collect(),
            item_residues: residues
                .iter()
                .map(|(i, p)| (ItemId::from_index(*i), PathBuf::from(p)))
                .collect(),
            dropped: Vec::new(),
        }
    }

    // [Test-Change: P4.108 — old-obsolete+new-correct, §7.7.3] the old checks wanted `/out` and `/dl` handed over
    // as folders, and none lies there: a root is looked up right before the call, so the folders below are real.
    #[test]
    fn a_folder_of_the_run_is_opened_and_on_macos_what_leads_to_a_result_is_marked() {
        let dir = tempfile::tempdir().expect("a folder");
        let folder = dir.path().join("Dr. Müller 12.2026");
        std::fs::create_dir_all(folder.join("deeper/still")).expect("folders");
        let elsewhere = dir.path().join("elsewhere.tsv");
        let elsewhere = elsewhere.to_str().expect("text");
        for file in ["b.tsv", "deeper/still/c.tsv", elsewhere] {
            std::fs::write(folder.join(file), b"x").expect("a file");
        }
        for (names, marked) in [
            (&["b.tsv"][..], "b.tsv"),
            (&["gone.tsv", "b.tsv"], "b.tsv"),
            (&["deeper/still/c.tsv", "b.tsv"], "deeper"),
            (&[elsewhere], ""),
            (&["gone.tsv"], ""),
            (&[], ""),
        ] {
            let results: Vec<PathBuf> = names.iter().map(|name| folder.join(name)).collect();
            let shown = |os| show_folder(&folder, &results, os).expect("the folder is there");
            // Linux is not asked here: it opens no path with a backslash, and a real one on Windows has them. The
            // table of names below holds Linux.
            let opened = OpenerOp::OpenPath(folder.clone());
            assert_eq!(shown("windows"), opened, "{names:?}");
            let marked = OpenerOp::RevealInFinder(folder.join(marked));
            assert_eq!(shown("macos"), marked, "{names:?}");
        }
    }

    // Marked is every folder on macOS, and on Linux one with a line break in its name.
    #[cfg(unix)]
    #[test]
    fn what_is_marked_is_the_result_of_the_run_itself() {
        let dir = tempfile::tempdir().expect("a folder");
        let folder = dir.path().join("a\nb");
        std::fs::create_dir(&folder).expect("the folder");
        let result = folder.join("b.tsv");
        std::fs::write(&result, b"x").expect("the result");
        let [folder, file] = [&folder, &result].map(|path| path.to_str().expect("text"));
        let paths = paths_with(&[(0, file)], folder, Some(folder), &[]);
        for target in [OpenTarget::CommonRoot, OpenTarget::DivertRoot] {
            let marked = Some(mark(result.clone(), OS));
            assert_eq!(resolve_open_target(&target, &paths), marked);
        }
    }

    // Nothing was made there: after "Skip", when every file failed or was cancelled, or when the results went
    // elsewhere. Marked is every folder on macOS, and on Linux one with a tab in its name or an `AppRun` in it.
    #[cfg(unix)]
    #[test]
    fn where_nothing_was_made_macos_alone_marks_a_dropped_file() {
        let dir = tempfile::tempdir().expect("a folder");
        let folder = dir.path().join("a\tb");
        std::fs::create_dir_all(folder.join("deeper")).expect("folders");
        for file in ["AppRun", "a.csv", "b.tsv", "deeper/c.tsv"] {
            std::fs::write(folder.join(file), b"x").expect("a file");
        }
        std::os::unix::fs::symlink("deeper", folder.join("link")).expect("the link");
        let in_it = |names: &[&str]| -> Vec<PathBuf> {
            names.iter().map(|name| folder.join(name)).collect()
        };
        for (made, dropped, on_macos, on_linux) in [
            (&["b.tsv"][..], &["AppRun"][..], "b.tsv", "b.tsv"),
            (&[], &["AppRun", "a.csv"], "AppRun", ""),
            // Nobody can write there, so the copy went to Downloads.
            (&["/Downloads/a.tsv"], &["AppRun"], "AppRun", ""),
            // What was made is gone, or the way to it became a link after the run.
            (&["gone.tsv"], &["AppRun"], "AppRun", ""),
            (&["link/c.tsv"], &["AppRun"], "link", ""),
            (&[], &["deeper/c.csv", "a.csv"], "deeper", ""),
            (&[], &["gone.csv", "a.csv"], "a.csv", ""),
            (&[], &["gone.csv"], "", ""),
            // A chosen folder: what was dropped lies elsewhere.
            (&[], &["/elsewhere/a.csv"], "", ""),
        ] {
            let paths = RunResultPaths {
                item_outputs: (0..).map(ItemId::from_index).zip(in_it(made)).collect(),
                dropped: in_it(dropped),
                ..paths_with(&[], folder.to_str().expect("text"), None, &[])
            };
            let by = |os| show_folder(&folder, may_be_marked(&paths, os), os);
            for (os, marked) in [("macos", on_macos), ("linux", on_linux)] {
                let wanted = Some(mark(folder.join(marked), os));
                assert_eq!(by(os), wanted, "{made:?} {dropped:?} on {os}");
            }
            // Windows marks a folder whose path is no text, and there Enter can start a program too.
            assert!(may_be_marked(&paths, "windows").eq(paths.item_outputs.values()));
            let shown = resolve_open_target(&OpenTarget::CommonRoot, &paths);
            let wanted = by(OS);
            assert_eq!(shown, wanted, "{made:?} {dropped:?}");
        }
    }

    // Elsewhere, and further down as well, may be a drive that has stopped answering.
    #[test]
    fn only_what_lies_in_the_folder_is_asked_for() {
        let dir = tempfile::tempdir().expect("a folder");
        let elsewhere = PathBuf::from("/elsewhere/a.tsv");
        let [gone, deeper, later] =
            ["gone.tsv", "deeper", "z.tsv"].map(|name| dir.path().join(name));
        let asked = std::cell::RefCell::new(vec![]);
        let there = |path: &Path| {
            asked.borrow_mut().push(path.to_path_buf());
            path != gone
        };
        let results = [&elsewhere, &gone, &deeper.join("b.tsv"), &later];
        let marked = what_to_mark(dir.path(), results, there);
        assert_eq!(marked, Some(deeper.clone()));
        assert_eq!(asked.into_inner(), [gone, deeper]);
    }

    #[test]
    fn after_fifty_that_are_gone_the_folder_itself_is_marked() {
        let dir = tempfile::tempdir().expect("a folder");
        let gone: Vec<_> = (0..60).map(|n| dir.path().join(format!("{n}"))).collect();
        let asked = std::cell::Cell::new(0);
        let there = |_: &Path| {
            asked.set(asked.get() + 1);
            false
        };
        let marked = what_to_mark(dir.path(), &gone, there);
        assert_eq!(marked.as_deref(), Some(dir.path()));
        assert_eq!(asked.get(), 50);
    }

    // Its drive was unplugged, say. macOS does not mark such a link, and nothing at all would come.
    #[cfg(unix)]
    #[test]
    fn a_link_that_leads_nowhere_is_not_marked() {
        let dir = tempfile::tempdir().expect("a folder");
        let link = dir.path().join("link");
        std::os::unix::fs::symlink("/nowhere", &link).expect("the link");
        let marked = Some(OpenerOp::RevealInFinder(dir.path().to_path_buf()));
        let result = link.join("a.tsv");
        assert_eq!(show_folder(dir.path(), [&result], "macos"), marked);
    }

    #[cfg(unix)]
    #[test]
    fn a_link_in_the_folder_is_marked_on_macos_alone() {
        let dir = tempfile::tempdir().expect("a folder");
        let [program, result, link] = ["AppRun", "b.tsv", "link"].map(|name| dir.path().join(name));
        for file in [&program, &result] {
            std::fs::write(file, b"x").expect("a file");
        }
        std::os::unix::fs::symlink(dir.path(), &link).expect("the link");
        let results = [link.join("b.tsv"), result.clone()];
        for (os, marked) in [
            ("macos", OpenerOp::RevealInFinder(link)),
            ("linux", OpenerOp::RevealItemInDir(result)),
        ] {
            let shown = show_folder(dir.path(), &results, os);
            assert_eq!(shown, Some(marked), "{os}");
        }
    }

    #[test]
    fn macos_alone_marks_with_a_program_of_its_own() {
        let path = PathBuf::from("/a");
        let aside = OpenerOp::RevealInFinder(path.clone());
        assert_eq!(mark(path.clone(), "macos"), aside);
        for os in ["windows", "linux"] {
            let plugin = OpenerOp::RevealItemInDir(path.clone());
            assert_eq!(mark(path.clone(), os), plugin, "{os}");
        }
    }

    // Dropped over a link the folder is named in other words than the results in it, chosen over one in the same.
    #[cfg(unix)]
    #[test]
    fn a_result_is_found_in_a_folder_that_is_a_link() {
        let dir = tempfile::tempdir().expect("a folder");
        let (real, link) = (dir.path().join("real"), dir.path().join("link"));
        std::fs::create_dir(&real).expect("the folder");
        std::fs::write(real.join("b.tsv"), b"x").expect("a file");
        std::os::unix::fs::symlink(&real, &link).expect("the link");
        let real = real.canonicalize().expect("as a run records it");
        let result = [&real, &link].map(|folder| folder.join("b.tsv"));
        for (results, marked) in [(&result[..1], "b.tsv"), (&result[1..], "b.tsv"), (&[], "")] {
            let marked = OpenerOp::RevealInFinder(link.join(marked));
            assert_eq!(show_folder(&link, results, "macos"), Some(marked));
        }
    }

    // Held as text: for Rust `/a` and `/a/` are the same path.
    #[cfg(unix)]
    #[test]
    fn linux_alone_gets_a_folder_with_a_separator_at_its_end() {
        let dir = tempfile::tempdir().expect("a folder");
        let bare = dir.path().display().to_string();
        for (folder, os, text) in [
            (dir.path(), "linux", format!("{bare}/")),
            (dir.path(), "windows", bare),
            (Path::new("/"), "linux", "/".to_owned()),
        ] {
            let shown = show_folder(folder, &[], os);
            let opened = format!("Some(OpenPath({text:?}))");
            assert_eq!(format!("{shown:?}"), opened, "{os}");
        }
    }

    #[test]
    fn nothing_is_handed_over_where_no_folder_lies() {
        let dir = tempfile::tempdir().expect("a folder");
        let (gone, file) = (dir.path().join("gone"), dir.path().join("file"));
        std::fs::write(&file, b"x").expect("a file in its place");
        // The tests run in src-tauri, so a folder lies at the relative path `src`.
        for nothing in [&gone, &file, Path::new("src"), Path::new("")] {
            for os in ["linux", "windows", "macos"] {
                assert_eq!(show_folder(nothing, &[], os), None, "{nothing:?} on {os}");
            }
        }
    }

    // The Downloads folder can stand with a `..` in the person's settings (§2.7.3).
    #[cfg(unix)]
    #[test]
    fn a_folder_with_dot_dot_in_its_path_is_shown_as_the_system_reads_it() {
        let dir = tempfile::tempdir().expect("a folder");
        for name in [
            "here/Kunden.app/deeper",
            "here/Kunden",
            "there/deep",
            "there/Kunden",
        ] {
            std::fs::create_dir_all(dir.path().join(name)).expect("a folder");
        }
        let link = dir.path().join("here/link");
        std::os::unix::fs::symlink("../there/deep", link).expect("the link");
        let shown = |name| {
            let folder = dir.path().join(name);
            ["linux", "macos", "windows"].map(|os| show_folder(&folder, &[], os))
        };
        for (written, folder) in [
            ("here/Kunden.app/deeper/..", "here/Kunden.app"),
            ("here/link/../Kunden", "there/Kunden"),
        ] {
            assert_eq!(shown(written), shown(folder), "{written}");
        }
    }

    // The system goes up from a folder that is deleted and still open. The path of that cannot be made whole.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_folder_whose_path_cannot_be_made_whole_is_not_shown() {
        use std::os::fd::AsRawFd;
        let dir = tempfile::tempdir().expect("a folder");
        let deleted = dir.path().join("deleted");
        std::fs::create_dir(&deleted).expect("a folder");
        let open = std::fs::File::open(&deleted).expect("a handle on it");
        std::fs::remove_dir(&deleted).expect("delete it");
        let path = PathBuf::from(format!("/proc/self/fd/{}/..", open.as_raw_fd()));
        assert!(path.is_dir(), "the system finds it");
        assert_eq!(show_folder(&path, &[], "linux"), None);
    }

    #[test]
    fn a_folder_whose_name_an_opener_could_misread_is_not_opened() {
        for (path, os, opens) in [
            ("/Dr. Müller 12.2026", "linux", true),
            ("/Kunden 2.0", "linux", true),
            // What GNUstep's opener starts, in these letters alone and as the ending of the folder's own name.
            ("/Kunden.app", "linux", false),
            ("/Kunden.app/", "linux", false),
            ("/Kunden.debug", "linux", false),
            ("/Kunden.profile", "linux", false),
            ("/Kunden.APP", "linux", true),
            ("/Kunden.app/2026", "linux", true),
            ("/a/.app/", "linux", true),
            ("/a/.x.app", "linux", false),
            // No name Windows can look for.
            #[cfg(unix)]
            ("/50% #1?x=1 \"a\" $(id)", "linux", true),
            ("/a\nb", "linux", false),
            ("/a\n", "linux", false),
            ("/a\tb", "linux", false),
            ("/a\u{7f}", "linux", false),
            ("/a\u{85}", "linux", false),
            (r"/a\b", "linux", false),
            (r"C:\a", "windows", true),
            ("/a", "macos", false),
        ] {
            let opened = opens_only_as_a_folder(Path::new(path), os);
            assert_eq!(opened, opens, "{path:?} on {os}");
        }
    }

    #[test]
    fn a_folder_that_some_file_managers_start_is_marked() {
        let dir = tempfile::tempdir().expect("a folder");
        let [program, result] = ["AppRun", "b.tsv"].map(|name| dir.path().join(name));
        for file in [&program, &result] {
            std::fs::write(file, b"x").expect("a file");
        }
        let marked = Some(OpenerOp::RevealItemInDir(result.clone()));
        assert_eq!(show_folder(dir.path(), [&result], "linux"), marked);
    }

    // Here a name too long for the disk. It says so, and not that no `AppRun` lies there.
    #[cfg(unix)]
    #[test]
    fn a_folder_that_cannot_be_looked_into_is_not_opened() {
        let path = PathBuf::from(format!("/{}", "a".repeat(300)));
        assert!(!opens_only_as_a_folder(&path, "linux"));
    }

    // `open_path` takes text alone: the replaced name could be another one's.
    #[cfg(unix)]
    #[test]
    fn a_folder_whose_name_is_no_text_is_not_opened() {
        use std::os::unix::ffi::OsStrExt;
        let path = Path::new(std::ffi::OsStr::from_bytes(b"/a\xff"));
        for os in ["linux", "windows", "macos"] {
            assert!(!opens_only_as_a_folder(path, os), "{os}");
        }
    }

    // §6.4.1 unit (G15): the §7.7.3 DivertRoot rule — resolves to the divert root ONLY on a split-output run
    // (§2.7.3); an undiverted run has no divert root, so the target is the §7.7.3 refusal (`None`). Also pins the
    // split-output "two open-folder targets" (§7.7.1): BOTH roots resolve, each to its own folder. This is the
    // divert disjunct the old P2.103 test covered, re-cut to id-resolution.
    #[test]
    fn divert_root_resolves_only_on_a_split_output_run() {
        // [Test-Change: P4.108 — old-obsolete+new-correct, §7.7.3] `/out` and `/dl` were no folders on the disk, and
        // a root is looked up right before the call: two real ones now, each for its own button.
        let (out, dl) = (tempfile::tempdir(), tempfile::tempdir());
        let (out, dl) = (out.expect("a folder"), dl.expect("a second one"));
        let text = |dir: &tempfile::TempDir| dir.path().to_str().expect("text").to_owned();
        let split = paths_with(&[], &text(&out), Some(&text(&dl)), &[]);
        for (target, dir) in [
            (OpenTarget::CommonRoot, &out),
            (OpenTarget::DivertRoot, &dl),
        ] {
            let shown = if cfg!(target_os = "macos") {
                OpenerOp::RevealInFinder(dir.path().to_path_buf())
            } else {
                OpenerOp::OpenPath(dir.path().to_path_buf())
            };
            assert_eq!(resolve_open_target(&target, &split), Some(shown));
        }
        let undiverted = paths_with(&[(0, "/out/data.tsv")], &text(&out), None, &[]);
        assert_eq!(
            resolve_open_target(&OpenTarget::DivertRoot, &undiverted),
            None,
            "§7.7.3: DivertRoot on an undiverted run does not resolve — the refusal"
        );
    }

    // §6.4.1 unit (G15): the §7.7.3 file-launch rule — Item(id) resolves to that item's recorded OUTPUT file
    // opened via `OpenPath` (launch in the OS default app); an unknown id does not resolve. The lookup is over
    // `item_outputs` ONLY, so a source/intermediate — never recorded there — is structurally unreachable (the
    // WebView cannot even NAME one, §7.7.2 core-owned paths).
    #[test]
    fn item_resolves_to_the_recorded_output_file_launch() {
        let paths = paths_with(
            &[(0, "/out/data.tsv"), (2, "/out/more.tsv")],
            "/out",
            None,
            &[],
        );
        assert_eq!(
            resolve_open_target(&OpenTarget::Item(ItemId::from_index(2)), &paths),
            Some(OpenerOp::OpenPath(PathBuf::from("/out/more.tsv"))),
            "§7.7.3: Item resolves to the recorded output file (file launch via OpenPath)"
        );
        assert_eq!(
            resolve_open_target(&OpenTarget::Item(ItemId::from_index(9)), &paths),
            None,
            "§7.7.3: Item with an id absent from item_outputs does not resolve — the refusal"
        );
    }

    // §6.4.1 unit (G15): the §7.7.3 reveal rule — Residue(id) resolves to that item's recorded §2.6.4
    // cleanup-residue location REVEALED as `mark` says (never a launch, §7.7.1); a residue-free id does
    // not resolve.
    #[test]
    fn residue_resolves_to_the_reveal_of_the_recorded_residue() {
        let paths = paths_with(
            &[(0, "/out/data.tsv")],
            "/out",
            None,
            &[(0, "/out/.convertia-residue")],
        );
        assert_eq!(
            resolve_open_target(&OpenTarget::Residue(ItemId::from_index(0)), &paths),
            Some(mark(PathBuf::from("/out/.convertia-residue"), OS)),
            "§7.7.1/§7.7.3: Residue resolves to a reveal of the recorded residue location (reveal only)"
        );
        assert_eq!(
            resolve_open_target(
                &OpenTarget::Residue(ItemId::from_index(0)),
                &paths_with(&[], "/out", None, &[]),
            ),
            None,
            "§7.7.3: Residue on an item with no recorded residue does not resolve — the refusal"
        );
    }

    // §6.4.1 unit (G15): the §7.7.3 two-rule DISJOINTNESS, re-cut to id-resolution — the file-launch table
    // (`item_outputs`) and the reveal table (`item_residues`) are SEPARATE lookups keyed by the same id space,
    // so an id present ONLY in `item_residues` does not resolve as an Item file-launch (and vice versa). This is
    // the old P2.102 exclusivity ("never a source/root for file-launch") in the id-keyed form: the tables never
    // overlap, and no path can be named to cross them (§7.7.2).
    #[test]
    fn file_launch_and_reveal_tables_are_disjoint_lookups() {
        // Item id 5 has a RESIDUE but no OUTPUT; id 0 has an OUTPUT but no residue.
        let paths = paths_with(
            &[(0, "/out/data.tsv")],
            "/out",
            None,
            &[(5, "/out/.convertia-residue")],
        );
        assert_eq!(
            resolve_open_target(&OpenTarget::Item(ItemId::from_index(5)), &paths),
            None,
            "§7.7.3: an id present only in item_residues does not resolve as an Item file-launch (disjoint tables)"
        );
        assert_eq!(
            resolve_open_target(&OpenTarget::Residue(ItemId::from_index(0)), &paths),
            None,
            "§7.7.3: an id present only in item_outputs does not resolve as a Residue reveal (disjoint tables)"
        );
    }
}
