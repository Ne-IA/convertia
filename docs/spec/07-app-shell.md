# 07 — App Shell (ConvertIA as a running desktop app)

> Everything *around* the conversion pipeline: how the app starts, lives, stores
> (or deliberately doesn't store) state, logs, and updates. Origin: SSOT
> *Portable, no installation*, *Local/private/offline*, *Fail clearly*, *Never
> harm the original*. This file exists because the pipeline (§1) and guarantees
> (§2) reference an app/instance model that must be defined somewhere.
>
> **Read together with [00-architecture](00-architecture.md)** — the process
> model there depends on the instance/run-identity model defined here (§7.1).
>
> **Ownership.** This file OWNS: instance & run identity (§7.1), startup &
> first-launch technicals (§7.2), window/app lifecycle (§7.3), persistence posture
> (§7.4), local logging/diagnostics (§7.5), update posture (§7.6), the concrete
> OS shell-out operations (§7.7), and the OS intake/integration posture incl.
> explicit negatives (§7.8). It REFERENCES (does not restate): the IPC contract
> (§0.4), the capabilities/CSP allowlist (§0.10), the concurrency degree (§0.9),
> the intake/freeze flow (§1.1/§2.4), temp ownership & cross-volume atomicity
> (§2.6/§2.14), the app-fault model & "no stack traces" (§2.13), privacy
> invariants (§2.11), the sidecar arg construction (§3.5), and the UI states/
> About/OpenActions (§5.2/§5.3/§5.9).
>
> Decision tags follow the spec [README](README.md) *Tag glossary*.

---

## 7.1 Instance & run identity `[REC]`

> SSOT origin: *Never harm the original* ("a second app instance",
> "another instance's in-progress file", "outputs landing in a source folder do
> not expand or restart the batch"). Load-bearing for §2.6 (per-run/instance temp
> ownership), §2.4 (frozen source set), §2.14 (scratch), §0.9 (subprocess pool).

### 7.1.1 Single-instance policy `[REC: single-instance, hand-off]`

**Recommendation: ConvertIA runs as a single GUI instance per OS user session,**
using the official **`tauri-plugin-single-instance`** (v2) (the per-OS-user scope holds on **Windows/Linux**; **macOS** is machine-global — see the macOS caveat below + §0.11 **T13**). Rationale:

- The SSOT no-clobber guarantee is "absolute" and evaluated on the *resolved real
  file* with an exclusive create-new-or-fail final write (§2.1). That guarantee
  is correct even with two independent processes — but a single instance makes
  per-run temp ownership (§2.6) and the "cleanup on next run never touches another
  instance's in-progress file" rule **dramatically simpler to reason about and
  test**, and avoids two WebView processes + two LibreOffice headless profiles
  (LibreOffice headless is **not safely parallel under one user profile** — §0.9).
- A second launch (double-clicking the portable binary again, or an OS
  "Open with" hand-off, §7.8) must **not** spin up a competing converter.

**Mechanism (Rust, `src-tauri/`):**

```rust
// registered FIRST in the Builder so it wins before any window is created
.plugin(tauri_plugin_single_instance::init(|app, argv, cwd| {
    // Running in the EXISTING (primary) instance. The second process has
    // already exited. Re-focus the window and forward any launch-time paths.
    let _ = app.get_webview_window("main").map(|w| { let _ = w.set_focus(); });
    // origin = SecondInstance; the §7.8.1 funnel enforces the refuse-busy gate (below).
    forward_launch_argv(app, &argv, &cwd, IntakeOrigin::SecondInstance); // → §7.8 → §1.1 intake
}))
// then the app's own plugin and the remaining §0.8 ones are registered in the same Builder chain:
//   .plugin(own_page_plugin())             // §0.10 the window goes to no address but its own
//   .plugin(tauri_plugin_dialog::init())   // §0.4.1 C2a/C2b native pickers via DialogExt
//   .plugin(tauri_plugin_opener::init())   // §7.7 open-folder/file/url via OpenerExt
//   .plugin(tauri_plugin_log::Builder::new()...build())      // §7.5 rotating log
```

**Plugin registration order `[DECIDED]`:** `tauri-plugin-single-instance` is registered
**first** (it must win before any window is created); the app's own `own-page` (§0.10; no
crate, no command, no grant) and the remaining §0.8 plugins —
`tauri-plugin-dialog` (the C2a/C2b native pickers, called Rust-side via `DialogExt`, §0.4.1),
`tauri-plugin-opener` (§7.7) and `tauri-plugin-log` (§7.5) —
follow in the same Builder chain. `tauri_plugin_dialog::init()` is **required** for
`app.dialog().file().pick_file(..)` / `.pick_folder(..)` to exist in the C2a/C2b handlers
(without it both pickers fail to compile).

- On **Windows/Linux** this is the only way a second launch (and any OS-passed
  file argv, §7.8) reaches the primary instance — without it the OS spawns a new
  process. On **macOS** the OS already routes a second open to the running app via
  the open-documents AppleEvent (§7.8); single-instance is kept for parity and to
  cover direct binary re-execution of the portable build. **`[REC]` macOS
  single-instance behaviour is a §6.6 verification item** — `tauri-plugin-single-
  instance`'s macOS path is the least-mature of the three (the AppleEvent route does
  most of the work there), so the §6.6 macOS walkthrough must confirm a second launch
  / Open-with re-focuses the running instance and hands paths off, rather than starting
  a competing converter.
- **Multi-user / fast-user-switching:** the lock is **per OS user**, not
  machine-global (the plugin's default lock scope), so two different logged-in
  users may each run their own instance — acceptable because their temp/scratch
  (§2.14) and output locations are user-scoped anyway. **macOS caveat `[DECIDED]`:**
  this per-OS-user scope holds on **Windows** (per-Session `CreateMutexW`) and
  **Linux** (session D-Bus) but is **NOT achievable on macOS** with this plugin (its
  socket is machine-global `/tmp`) — see the accepted-limitation note below + the
  §0.11 **T13** threat class.

**`[DECIDED]` second-launch hand-off while mid-conversion = refuse-busy (option b).**
When the primary instance is **mid-conversion**, a second launch's paths are
**refused**, never silently queued as a deferred drop; the user-visible signal is the
re-focused window (below). This keeps the freeze
point (§2.4) and the one-batch-at-a-time model (§1.3) unambiguous and avoids a hidden
queue the user can't see. (Adopting the standing [REC].) When **idle**, a second
launch's paths start a fresh drop normally. **The single-instance callback is the
PRIMARY refuse-busy gate `[DECIDED]`:** when busy the hand-off dies at the §7.8.1
funnel — **no `PendingIntake` stash, no `app://intake` nudge** (and per the 2026-07-06
owner ruling (core-owned paths) the event is a **payload-less nudge** in any case: it
never carries paths, busy or idle, so no path can ever reach the UI). The §5.8 UI
guard (a nudge arriving in a state that cannot take fresh intake renders the
`BusyNotice`, §5.4) is **defence-in-depth**, not the primary gate. **UI surface = the `BusyNotice` Banner (§5.3), rendered under the
`AppHeader`** when that defence-in-depth guard fires (§5.5 app-chrome layout); it is a
passive non-modal notice, never a modal. **The primary busy SIGNAL is the window
re-focus itself `[DECIDED]`:** the single-instance callback **re-focuses the running
window** (the OS brings ConvertIA forward) — that re-focus, landing the user back on the
live `Converting` screen, IS the sufficient primary "we're busy" feedback. **Mid-run, the
`BusyNotice` text is shown ONLY on the defence-in-depth path** (if/when a nudge somehow
reaches the UI mid-run despite the core-side gate — and it carries nothing, so it could
not set-swap even then; the §5.4 non-intake states outside a run have their own Banner
trigger, §5.8). The implementation must **not** add
a new event/toast to announce busy-ness — re-focus + the (rare) defence-in-depth Banner
are the whole surface, so the §0.4.2 three-`app://`-event invariant is not expanded.

**macOS unsigned two-copies edge case = accepted v1 limitation `[DECIDED]`.** Per the §6.6
macOS sub-test, on **unsigned builds launched from two *separately-extracted* copies of the
`.app`** (e.g. the user unzipped the download twice into different folders), the
`tauri-plugin-single-instance` macOS path may **not recognise both as one instance** (the
plugin's macOS single-instance is the least-mature leg, §7.1.1 [REC] above). This is an
**accepted v1 edge case — documented, not a code fix**: it only arises from the unusual
"two separate extracted copies" action; the **normal single-`.app` AppleEvent path is
single-instance-correct** (Open-with / re-launch of the one installed copy re-focuses the
running instance, §7.8.1). v1 does **not** add defensive bundle-ID locking code to chase
this corner — it is recorded here so the implementation does not build unnecessary hardening for it.
The §6.6 walkthrough confirms the normal one-`.app` path; the two-copies case is noted as a
known limitation on the download page if it proves to matter.

**macOS multi-user machine-global single-instance = accepted v1 limitation `[DECIDED]`.**
`tauri-plugin-single-instance`'s macOS path hard-codes its single-instance socket at
**`/tmp/{id}_si.sock`** (the plugin source; `/tmp` is world-writable + machine-global on
macOS), so the **"per OS user, not machine-global" scope above is NOT achievable on macOS with
this plugin** (Windows = per-Session `CreateMutexW`, Linux = session D-Bus, are per-user; macOS
is the sole gap — the plugin exposes no API to relocate the socket). On a **multi-user Mac** two
logged-in users share `/tmp/{id}_si.sock` (which carries the launch `cwd`+`argv`): the second
user may not get their own instance, and the shared socket is a **local cross-user surface** (a
different user can pre-bind to receive this user's launch paths, inject paths into the intake, or
squat to break single-instance). **Accepted for v1, documented as threat class §0.11 T13 (not a
code fix):** a local logged-in second macOS user is out of the offline-converter threat model;
the injection half is bounded by the same §2.4 freeze re-validation as T2b (a substituted path
only converts an A-readable file to an output beside it, no-clobber + link-safe); the leaked data
is **user-visible launch PATHS**, not file contents; single-user Macs are the dominant config; and
the **macOS PRIMARY single-instance path is the AppleEvent (§7.8)**, unaffected — the plugin's
/tmp socket covers only direct-binary re-exec (the least-mature leg). v1 does **not** add a
per-user-`$TMPDIR` macOS socket (the §0.11 T13 row records that option as the heavier path not
taken); the §6.6 macOS walkthrough confirms the normal single-`.app` AppleEvent path is
single-instance-correct.

**Fallback paths, read at source 2026-10-29** in the lockfile-pinned
**`tauri-plugin-single-instance` 2.5.5** (the Co-Pilot Tauri 2.12 re-land); the no-clobber guarantee
holds with two processes (the first bullet above). **Linux:** a launch whose D-Bus session address
is invalid, or whose session-bus connection fails other than by the name being taken, starts
normally without the lock, so the per-OS-user rule above does not hold for it (2.4.5 did the same
on a failed connection and panicked on an invalid address); a second launch whose D-Bus call to the
primary fails now stops with that error, `main` returning the plugin's setup error (2.4.5 ignored
the failed call and exited 0). **Windows:** a second launch polls up to 1 s for the primary's
message window, sends its `cwd` and `argv` NUL-separated (`dwData` 1543) through
`SendMessageTimeoutW` with a 10 s timeout and exits 0 either way, logging a warning when no window
appeared or the send failed (2.4.5 sent them `|`-joined through `SendMessageW` and started normally
when it found no window); the primary still accepts the `|`-joined payload (`dwData` 1542) of
older plugin versions. **macOS:** unchanged, a launch whose socket notify fails other than by
`NotFound` or `ConnectionRefused` starts normally. On every OS an `argv` or `cwd` that is not valid
Unicode now arrives with U+FFFD replacements (2.4.5's `std::env::args` panicked on such an `argv`).

### 7.1.2 `InstanceId` and `RunId` model `[DECIDED]`

These two ids are the entities §0.6 lists as "defined in §7.1". Both are
**process-local, never persisted, never networked** (§2.11).

| Id | Type | Scope / lifetime | Derivation | Purpose |
|----|------|------------------|------------|---------|
| `InstanceId` | `Uuid` (v4) — opaque 128-bit | One running process, created once in `setup` | Random at launch | Names the per-instance scratch root (§2.14) and stamps temp artifacts so startup cleanup (§2.6) can tell *this* instance's residue from a *different* instance's still-running temp |
| `RunId` | `Uuid` (v4) | One "drop → … → summary" cycle (one `Batch`); a new drop after a summary starts a new `RunId` | Random when **`start_conversion` (C6) accepts the batch** (§0.4.1 C6 / §0.4.4); the §2.4 freeze produces the **`CollectedSetId`** (the pre-run identity), **not** the `RunId` — the `RunId` is minted only when CONVERT begins — the one exception is the scratch-dir identity of the §7.2 startup probes (the §7.2.3 smoke probe and the §7.2.1 step-5 writability probe): a probe-scoped `run-<RunId>/` minted, locked and reclaimed like any run dir, carrying no `Batch`, event or summary (Co-Pilot 2026-09-15) — so the per-run scratch `run-<RunId>/` (§2.6.1) never exists before a RunId is minted | Owns the per-run temp subdir; cancellation/cleanup (§2.6), progress events (§0.4) and the end-of-batch summary (§1.12) are all keyed by it |

Pseudo-types (mirrored to TS via the §0.4.5 mechanism — not re-decided here):

```rust
pub struct InstanceId(pub Uuid);   // app-managed singleton via app.manage(...)
pub struct RunId(pub Uuid);        // field of `Batch`/`RunResult` (§0.6)
```

**Scratch-root naming (the load-bearing detail §2.6/§2.14 depend on):** the
per-instance scratch root is named with **both** the `InstanceId` **and the OS
PID**, e.g. `…/convertia/scratch/<InstanceId>.<pid>/`. Per-run subdirs live under it
as `…/<InstanceId>.<pid>/run-<RunId>/`. (Exact path policy is owned by §2.14; this
section only fixes the *identity* embedded in it.)

> **Liveness predicate — the advisory lock is authoritative, the PID is a label
> `[DECIDED]`.** The PID in the dir name is a **human-readable hint / fast
> pre-filter only**; it is **not** the liveness test, because PIDs are reused (a dead
> instance's PID may now belong to an unrelated live process → false "alive", or a
> wrapped/re-execed process changes PID → false "dead"). The **single authoritative
> liveness predicate** is the **§2.6.3 advisory lock** (`run-<RunId>/.lock` held via
> Unix `flock`/`fcntl` / Windows `LockFileEx` for the run's lifetime): lock-held ⇒
> live ⇒ never reclaimed; lock-free/stale ⇒ dead ⇒ reclaimable. §2.6.3 owns the
> mechanism; §7.1 only supplies the identity it locks. So PID-alive is **never** used
> as the predicate (reuse race); the held-lock is.

---

## 7.2 Startup sequence & first launch (technical) `[DECIDED + REC]`

> SSOT origin: *Portable, no installation*; *v1 Definition of Done* (offline
> floor, observable no-network). Distinct from the UI empty-state (§5.2): this is
> what the **core** does before the first frame; §5.2 is what the user then sees.

### 7.2.1 Ordered startup sequence

1. **Single-instance guard** (§7.1.1) — registered first; a second launch hands
   off and this process exits before doing anything else.
2. **Establish `InstanceId`** (§7.1.2) and resolve base paths via the Tauri path
   API (`app.path()`): config dir, local-data/scratch dir (§2.14), log dir
   (§7.5). Resolve **the two §3.3.3 program roots** in the same step — the
   app-executable dir every `externalBin` sidecar resolves beside (from
   `current_exe()?.parent()`, **not** `app.path()` — §3.3.3 is explicit that
   `BaseDirectory::Resource` is wrong for a sidecar) and the
   `BaseDirectory::Resource` root the resource-tree binaries hang off (from
   `app.path()`). Both are resolved ONCE and published for the rest of the run,
   so step 3's presence/integrity check and the §1.7 spawn path read the SAME
   paths and cannot diverge; an unresolvable root means the portable folder is not
   intact and is a `BundleDamaged` app-level fault (§2.13), reported through the
   same readiness path as steps 3–5. No directory is *created* yet.
3. **Engine presence + integrity verification** (§7.2.3) — the bundled sidecars
   must exist and be intact; a failure here is an **app-level fault** (§2.13),
   not a per-item failure. The §7.2.3 *smoke* leg, the check of "runnable", is not
   part of this step — it runs after step 5 (§7.2.3 Placement).
4. **Executable-permission setup** on the engine binaries for the portable build
   (§7.2.4). **Verdict `[DECIDED — Co-Pilot ruling 2026-09-07]`:** a failure of this setup is
   the `EngineMissing` app-level fault (§2.13): a binary that cannot be made executable is
   unrunnable (§3.1 *Startup-fault classification*), and a mode bit is not byte damage, so it
   is never `BundleDamaged`. **Absent binary `[DECIDED — Co-Pilot ruling 2026-09-15]`:** the
   step is presence-agnostic, because presence is step 3's finding: a path that does not exist
   (`io::ErrorKind::NotFound`) is skipped at the step-4 call site, never inside the §7.2.4
   helper, with a debug-level §7.5 line naming the bare sidecar name, never a path; every other
   failure keeps the verdict.
5. **Scratch + log dir creation** with the per-instance root (§7.1.2). Reclaim
   orphaned scratch roots (§7.2.5, owned by §2.6), then probe writability: create the
   per-instance root, write and delete a probe file inside a lock-held probe run dir
   (§7.1.2); a failure is `ScratchUnavailable` (§2.13.5), while a sweep error stays
   best-effort.
6. **WebView window create** and frontend load (the WebView runtime floor is
   §0.3.1). An old or broken WebView is a §7.2/§2.13 startup fault **where the core can
   observe it** (macOS WKWebView / Linux WebKitGTK init failures the Rust core sees);
   the **Windows WebView2-*absent* portable case and the Linux missing-`libwebkit2gtk-4.1`
   case are the honest exceptions** (§0.3.1) — the loader fails before the core runs, so
   there is no in-app fault to show and the "fail clearly" substitute is the §6.2.4
   download-page prerequisite note, not a dialog.
7. **Process launch-time intake** (§7.8): if the app was opened *with* file paths
   (OS open-doc / argv), feed them through the §7.8.1 funnel (stashed core-side; the
   frontend's mount-time C1 drain collects them into §1.1 once the window is ready).
8. Hand to UI empty/idle state (§5.2).

Steps 3–5 (and, off macOS, the §7.2.3 smoke leg) run in the Rust core during `setup`/just
after; the window is only shown once they succeed, so a hard fault is shown as a clean fault
screen (§2.13), never a half-broken UI. **Mechanism `[DECIDED]` (P2.106.6 / P2.109):** the
single `main` window is config-declared **`visible: false`** in `tauri.conf.json`
(created hidden, not by a programmatic builder — §7.3.1), and the core reveals it
(`get_webview_window("main")` → `.show()`) **only on the readiness-gate success path**
(steps 3–5 `Ok`, plus the §7.2.3 smoke leg off macOS — a required-engine smoke failure takes
this readiness channel); a readiness fault instead skips this normal reveal and hands the
app-level `AppFault` to the §2.13.3 presentation.

**WebView-init detection `[DECIDED]`:** the core arms `FRONTEND_READY_TIMEOUT` (v1 value
60 s; a cold first launch on the §0.3.1 floor machine with an on-access scan stays far below
it) at the step-6 reveal; the first C1 call of the root-shell mount drain (§5.8) sets
`frontend_ready` and disarms it. On expiry the core logs (§7.5) and shows the §2.13.5
`WebviewFault` line on a native non-blocking message dialog. The watchdog never exits the
app while `frontend_ready` can still arrive in a visible window: while the main window is
visible, neither the expiry nor closing the dialog ends the app — a slow launch then
continues normally — and the user quits by closing the window (§7.3); only with no window
visible does closing the dialog exit the app. The `get_webview_window` `None` arm is no
detection seam (the runtime registers the window even when the web view fails).
Realizability probe at the box that builds it: the dialog shows, and the main window's
visibility reads back, over a forced web-view init failure on macOS and Linux. If it fails,
the line goes to stderr and the §7.5 log, and at expiry the app exits only when no window
is visible, without escalation.

**Which surface a startup fault renders on is `[DECIDED]` by the WebView's own health
(P2.109) — the fault channel splits in two:**

- **Readiness faults (steps 3–5 + the §7.2.3 smoke): `EngineMissing` / `BundleDamaged` /
  `ScratchUnavailable`** leave the WebView itself healthy, so they present over the **built**
  §0.4.2 `app://fault` event → the §5.8 WebView fault screen. Because such a fault can fire
  **before** the §5.8 listener is registered (the same first-frame race the §7.8.1
  launch-intake buffer closes), it is replayed through a **`PendingFault` buffer** on
  listener-ready. The `app://fault` emit + `PendingFault` buffer body lands with the
  readiness verifier bodies (**P4**), not P2.109.
- **The WebView-init fault (step 6): `WebviewFault`** — the web view never reported ready
  (the watchdog above) — makes an `app://fault`→WebView emit **impossible** (there is no
  working WebView to render it), so it presents on that watchdog's native non-blocking
  message dialog (§2.13.3). The Windows WebView2-*absent* case and the Linux
  missing-`libwebkit2gtk-4.1` case are **not** this: each fails **before** the core runs
  (§0.3.1 honest exceptions), so the core never observes them.

`present_startup_fault` is the mechanism-independent §2.13.3 entry point both channels
route through; it records the fault locally (§7.5) now, and the two presentation bodies
above are P4.

### 7.2.2 Offline assertion at startup `[DECIDED]`

ConvertIA performs **no** network call at startup (or ever, as a result of its own
behaviour — §2.11): no update check (§7.6), no license/telemetry beacon, no font/
asset fetch (all assets are bundled; CSP forbids remote origins — §0.10). This is
an *observable* property and a §6.5/§2.11 release gate; §7 asserts only that the
shell adds **zero** startup network activity.

### 7.2.3 Sidecar/engine presence & integrity verification `[REC]`

Engines are **bundled** as separate invoked binaries (§3.3/§3.6) — never fetched
(SSOT *Local/private/offline*). At startup the core verifies the engine set is
present and usable:

- **Presence (out-of-band — iterates the BINARY list, NOT the `trait Engine`
  registry) `[DECIDED]`:** the presence/integrity loop iterates the **§3.3.1 expected
  bundled-binary list** (the `bundle.externalBin` sidecars — `ffmpeg`, `ffprobe`,
  `pdftotext`, `pandoc`, `convertia-imgworker` — plus LibreOffice's resource-tree program,
  §3.3.3), resolving each path (under the Tauri resource dir / sidecar location, §0.7) and
  confirming the file exists. It does **NOT** iterate the §3.2.3 `trait Engine` registry
  and does **NOT**
  call `descriptor()` — so an engine `EngineId` that has **no `trait Engine` impl** (the
  non-trait variants `FFprobe` and `ImageMagick`, §0.6) is reached purely through this
  binary list, never through `descriptor()`. The authoritative *list* of expected binaries
  per platform is owned by §3.1/§3.3; §7.2 only consumes it. **The binary name per
  `EngineId` comes from the §3.3.1 externalBin entry** (e.g. `EngineId::FFprobe` →
  `binaries/ffprobe`; LibreOffice's is its §3.3.3 per-OS `rel`), not from any trait method.
  - **Names are BARE runtime names, NOT target-triple-suffixed `[DECIDED]`.** The presence
    loop checks the sidecars' **bare runtime names** — `ffmpeg`, `ffprobe`, `pdftotext`,
    `pandoc`, `convertia-imgworker` — matching the §3.3.3 `current_exe().parent()` resolution
    (Tauri strips the `-<target-triple>` suffix at bundle time; the suffix is a build/stage
    artifact only). **On Windows append `.exe`** to each. Checking the suffixed
    `ffmpeg-x86_64-unknown-linux-gnu` name at runtime would **always report missing** — the
    loop must use the stripped names that actually ship beside the app exe. LibreOffice's
    program is checked at its §3.3.3 per-OS `rel` under the resource directory.
  - **`FFprobe` presence-checked, health rolled into FFmpeg `[DECIDED]`.** `ffprobe`
    ships alongside `ffmpeg` (same upstream, same GPL build, §3.1 row 2 / §3.3.1) and is
    the video two-phase probe binary (§3.2.1). It is **presence + integrity checked as its
    own binary** (`binaries/ffprobe`) via this out-of-band loop, but — like ImageMagick —
    it has **no standalone `EngineStatus` row in the C12 surface**: its availability is
    rolled into the FFmpeg engine's status (a missing `ffprobe` makes the FFmpeg
    `EngineStatus.runnable = Some(false)`, since no video job can probe without it, and a
    corrupt one its `integrity_ok = false`). Its
    `EngineId::FFprobe` appears in the SBOM/NOTICE layer (§3.7) and this binary
    presence/integrity loop, never in the §3.2.3 registry.
- **Integrity `[DECIDED]`:** verify each engine binary against a **build-time
  manifest of expected hashes** shipped in-bundle (the same SBOM/checksum data
  §3.7/§6.2 produce). This is a *local* tamper/corruption check (a partially
  extracted portable archive, a truncated download, AV quarantine that gutted a
  file) — **not** a security trust anchor (signing/notarization is out of scope,
  SSOT). **Strategy `[DECIDED]` (adopting the [REC]): hash-on-first-launch, then
  cache a marker; on warm launches do presence + a cheap size/header check**, not a
  full re-hash of the heavy office engine each time (avoids startup latency). A full
  re-hash is triggered only when the marker is absent (first launch / post-update).
  **First-launch hash-cache deliverable `[DECIDED]`:** the cache is a **small JSON marker
  file `engine-integrity.json` in the OS config dir next to the prefs blob** (Tauri
  `app_config_dir()`, e.g. `~/.config/dev.ne-ia.convertia/` — a **separate file**, not
  merged into the 3-key prefs blob, so a prefs reset never forces a re-hash). It records
  one entry per bundled FILE — `{ path, engine, check, expected_hash, expected_size }`,
  mirroring the in-bundle manifest rows — plus `app_version` once `[CORRECTED 2026-09-15
  — the P4 pre-fill audit: "per engine" was the illustrative literal; this §'s own checks
  below are per file]`. **Warm-launch
  validation:** if the marker is present **and its `app_version` matches the running
  build**, do presence + the cheap size/header check only; if the marker is **absent or
  `app_version` differs** (first launch or post-update), re-hash all engines and rewrite
  the marker; a size/header mismatch on a warm launch forces a re-hash of that engine.
  **The "cheap size/header check" is concrete `[DECIDED]`:** **(a) file size equals the
  marker's `expected_size`** AND **(b) the first N bytes match the expected executable
  magic for the platform** — **ELF `0x7F 45 4C 46`** (Linux), **PE `MZ` (`0x4D 5A`)**
  (Windows), **Mach-O / fat `0xCA FE BA BE` (fat) or `0xCF FA ED FE` (64-bit thin)**
  (macOS). **The magic-byte check (b) applies ONLY to the EXECUTABLE sidecars `[DECIDED]`**
  (the §3.3.1 `externalBin` binaries — `ffmpeg`/`ffprobe`/`pdftotext`/`pandoc`/
  `convertia-imgworker` — and LibreOffice's §3.3.3 program). **LibreOffice's program takes the
  standard magic `[DECIDED]`:** on **Linux** `soffice.bin` is an **ELF**, on **macOS**
  `LibreOffice.app/Contents/MacOS/soffice` a **Mach-O**, on **Windows** `soffice.exe` a PE.
  Only where the §3.3.3 realizability probe puts the Linux `program/soffice` **`#!`
  shell-script wrapper** in its place does that file take a **shebang check (`0x23 0x21` =
  `#!`)** instead (an ELF check on it would always fail), its `soffice.bin` then counting as
  an ordinary program-tree file (size-only warm check + first-launch full re-hash). All
  other executable sidecars use the standard per-platform magic. **Non-binary bundled
  resources (the bundled fonts §3.9, the
  LibreOffice program-tree data files, NOTICE/licence text) have NO single executable magic**,
  so for them the warm-launch check is **size-only** (size equals `expected_size`); their
  full content is covered by the **first-launch / version-change full re-hash** like every
  other resource. This catches truncation/AV-gutting/partial-extract cheaply without a full
  re-hash; it does **not** catch same-size in-place corruption (only the full re-hash on
  first-launch / version-change does — an accepted limitation, since runtime is not a
  tamper anchor, §0.11 T3). Owner: §7.2 with §3.3.
- **Smoke probe `[DECIDED]`:** a fast `--version`-style invocation per
  critical engine through the §3.5/§2.12 wrapper to confirm it *runs* on this OS
  (catches a glibc/arch mismatch a hash can't). Kept cheap; gated behind verbose
  mode (§7.5) on warm launches. **Placement `[DECIDED]` (Co-Pilot 2026-09-15):** off macOS the
  smoke leg runs **after §7.2.1 step 5** and before the step-6 reveal — never at step 3,
  where a spawn would precede the §7.2.4 `+x` setup and any scratch dir. Its §2.12.3(a)
  cwd is a probe-scoped, `.lock`-held `run-<RunId>/` (§7.1.2), so the §2.6 reclaim paths
  cover a crash mid-probe; the `soffice` probe keeps its §3.5.2 profile inside it, and
  the spawn runs under the §1.7 watchdog. Presence and integrity stay in step 3; the macOS
  caveat below applies on top.
- **Build-window posture `[DECIDED — Co-Pilot ruling 2026-09-15, owner-ratified]`:**
  the presence and integrity roster is the engine programs this build DECLARES (its
  `bundle.externalBin` entries and engine `bundle.resources` trees, read from the compiled
  config), not every row of the §3.3.3 program table, so a build that does not ship an
  engine yet neither checks it nor offers its pairs; a structural test binds every
  registered engine's program to a declared entry. A declared engine that is absent, damaged
  or non-runnable stays startup-required (§3.1). The committed placeholder in-bundle
  manifest carries `"placeholder": true`, which the generator never writes: a debug
  build (`debug_assertions`) reads it as the dev posture (the integrity leg is skipped with a log line and `integrity_ok` stays `true`; presence and the smoke still run), and a release build reads it as
  `BundleDamaged`, so no shipped binary accepts it.

**`EngineHealth` — the C12 return (defined here; §0.4.1 C12 references it).** The cached
result of this startup probe. Its `unavailable_targets` set mirrors the C3 offer (§5.2
renders from C3 `Target.availability`), and the result feeds the §7.2.4 startup-fault
surface. Owned by §7.2:

```rust
struct EngineHealth {
    engines: Vec<EngineStatus>,        // one per declared engine (the Build-window roster above:
                                       //   FFmpeg, LibreOffice, Poppler, Pandoc, ImageCore) plus the
                                       //   NativeCsvTsv row synthesized below. The non-trait
                                       //   delegate/probe binaries (FFprobe, ImageMagick) get NO
                                       //   standalone row — their presence/integrity (checked via
                                       //   the §7.2.3 out-of-band binary loop) is rolled into the
                                       //   owning engine's status (FFprobe→FFmpeg, ImageMagick→
                                       //   ImageCore).
                                       // NativeCsvTsv is NOT in the §3.3.1 binary list (it is
                                       //   InProcessNative, §3.5.6 — no sidecar file to resolve),
                                       //   so the §7.2.3 presence/integrity LOOP does not produce
                                       //   its row. Its EngineStatus is SYNTHESIZED `[DECIDED]`:
                                       //   `{ present: true, integrity_ok: true, runnable: Some(true) }`
                                       //   (always-available-in-core, pure-Rust, nothing to verify)
                                       //   — appended after the loop, never from it.
    unavailable_targets: Vec<TargetId>,// every target unavailable here: the §3.4 patent gap or a §3.1 degradable
                                       // failure (the reason text rides C3 `Target.availability`)
    all_critical_ok: bool,             // derived: every §3.1 required engine present + integrity_ok + not
                                       // smoke-failed (a delegate-absent record degrades, never clears it)
}

struct EngineStatus {
    id: EngineId,                      // §0.6
    present: bool,                     // file resolved at its expected path
    integrity_ok: bool,               // matched the build-time hash manifest (§7.2.3)
    runnable: Option<bool>,            // Some(result) if the smoke probe ran; None if skipped or
                                       //   quarantine-blocked (the macOS caveat below)
}
```

> **ImageMagick has no standalone `EngineStatus`, but its delegate IS smoke-probed
> `[DECIDED]`.** ImageMagick is a libvips
> **delegate linked inside the image-worker** (§3.1 row 1d), not a sidecar with its own
> file to resolve, so it gets **no per-engine `EngineStatus` row**; its availability is
> rolled into the image-worker's (`EngineId::ImageCore`) health. Its `EngineId::ImageMagick`
> appears **only** in the SBOM/NOTICE layer (§3.7), never in the §3.2.3 registry or this
> presence-check loop — consistent with §3.1's "delegate, not a registry engine".
> **BUT** ImageMagick is **REQUIRED for BMP load+save** (§3.1 row 1d — not a
> fallback), so a present-but-broken/missing delegate would otherwise fail **every BMP
> conversion silently at first use at runtime**, not at startup. (**ICO save** is the
> worker's ICONDIR assembler and does **not** depend on the ImageMagick delegate; an ICO
> source's DIB entries load through it, §3.5.5.) To surface
> a missing BMP delegate at startup (a §3.1 degrade, never an app-level fault) instead, the
> image-worker smoke probe (§7.2.3 above) **MUST include a BMP delegate exercise
> `[DECIDED]`** — e.g. a tiny
> `magicksave`/`magickload` BMP round-trip **or** a `vips`/ImageMagick `--list-formats`-style
> check verifying **BMP is a registered delegate** (and ICO, the route of an ICO source's DIB
> entries) — so a missing/corrupt ImageMagick delegate makes the `ImageCore`
> `EngineStatus.runnable = Some(false)` (and BMP targets show as unavailable, §5.2) at
> startup, never a silent per-item failure on the first BMP job.

**`AppInfo` — the C11 return (defined here; §0.4.1 C11 references it; §5.9 displays
it; the licence/NOTICE data is generated by §3.7).** No network; all data is
in-bundle:

```rust
struct AppInfo {
    version: String,                   // semver, e.g. "1.0.0"
    build_id: String,                  // CI build identifier (§6)
    platform: Platform,                // §3.2 (Win | MacOS | Linux)
    third_party_notice: String,        // the §3.7 THIRD-PARTY-LICENSES.txt contents (bundled)
}
```
  - **macOS ordering caveat `[DECIDED]`:** on macOS Sequoia a quarantined/Gatekeeper-
    blocked bundled binary (§7.2.4 — builds are unsigned, and **each sidecar is
    independently quarantined**) makes the spawn itself fail. So on macOS the smoke and
    BMP-delegate checks run after the step-6 reveal and update the health cache C3 reads;
    a still-quarantined sidecar fails its item with **`QuarantinedByOs`** (§2.8) at
    conversion time, guiding the user to Privacy & Security → "Open Anyway", **never** a
    blank window; a quarantine-blocked probe records `runnable = None` (not a degraded
    target), distinct from a genuinely missing/corrupt engine (`EngineMissing`/`BundleDamaged`).

**Outcome of a failure:** a missing, corrupt, or non-runnable **required** engine
is an **app-level startup fault** (§2.13) presented as the §2.13.5 `EngineMissing` line
(`BundleDamaged` for an integrity mismatch, §3.1), with the §7.7 user-initiated link,
**never** a stack trace. A failure of a sub-component inside a present engine that only affects
*some* formats (today the §3.1 row 1d BMP delegate) degrades to "those formats
unavailable" rather than refusing the whole app: mark the affected targets
unavailable in the picker with the §2.8.2 `degraded_component` line as the reason, distinct
from the §3.4 patent gap (it rides C3
`Target.availability`, §0.6; §5.2 renders it) and
keep the rest working. The required-vs-degradable roster is §3.1's **Startup-fault
classification**, surfaced here.

### 7.2.4 Executable-permission setup (portable build) `[REC]`

On **macOS/Linux**, files extracted from a portable archive may lack the execute
bit; a bundled sidecar that isn't `+x` cannot be spawned. On first launch (idem-
potent on every launch) the core ensures each engine binary is executable:

```rust
#[cfg(unix)]
fn ensure_executable(p: &Path) -> io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    let mut perm = fs::metadata(p)?.permissions();
    if perm.mode() & 0o111 == 0 { perm.set_mode(perm.mode() | 0o755); fs::set_permissions(p, perm)?; }
    Ok(())
}
```

- **macOS quarantine (`com.apple.quarantine`) — Sequoia reality `[DECIDED]`:**
  because builds are **not** notarized/signed (out of scope, SSOT), Gatekeeper
  quarantines the bundle and blocks both the app and **each independently-quarantined
  bundled sidecar** (FFmpeg, LibreOffice's `soffice`, pdftotext, pandoc, the image
  worker). On **macOS Sequoia (15.x) the old Control-click "Open" bypass was removed**:
  the user must, on a blocked launch, go to **System Settings → Privacy & Security →
  "Open Anyway"**. Critically, **approving the app does not approve the sidecars** — so
  even after ConvertIA opens, the **first conversion can fail** when a still-quarantined
  sidecar refuses to spawn, and each blocked sidecar may need its own "Open Anyway".
  ConvertIA does **not** silently strip the quarantine xattr (a misleading security
  gesture). Instead this is surfaced honestly as the distinct **`QuarantinedByOs`**
  error kind (§2.8) — distinguished from `EngineMissing`/`BundleDamaged` — whose copy
  tells the user to use Privacy & Security → "Open Anyway" and retry (§2.8.2 row).
  **Canonical `QuarantinedByOs` message `[DECIDED]` (plain language, NO stack trace, MUST name
  the specific blocked sidecar):** *"Could not launch {engine name} — blocked by macOS
  security. Open System Settings → Privacy & Security and click \"Open Anyway\" next to
  {engine name}, then try again."* The `{engine name}` is the friendly sidecar name (e.g.
  "FFmpeg", "LibreOffice", "pandoc") so the user knows **which** "Open Anyway" to click; the
  §2.8 catalog owns the string (this is the fixed text it carries). *(Reconciled
  2026-09-07, Co-Pilot ruling, owner-ratified: the §2.8.2 row carried a sidecar-LESS
  string with no substitution, so the cross-claim in the previous sentence did not hold;
  the ruling kept §2.8's ownership and this section's wording, and §2.8.2 now carries this
  literal with the `{engine name}` substitution. No normative content of this section
  changed.)* The Sequoia
  final-confirmation step (the OS shows a final "click **Open** to confirm" dialog after
  "Open Anyway") is part of the §6.2.4 step-by-step.
  The §7.2.3 macOS-ordering caveat ensures this surfaces **in a window**, not as a
  silent pre-window hang. The user-facing download-page steps (blocked-on-first-launch
  → Privacy & Security → Open Anyway → sidecars may each need it) are owned by §6.2.4;
  the §6.6 macOS walkthrough must **specifically test+pass this on Sequoia** (the
  unsigned-build usability floor depends on it). The *technical fact* (no
  auto-unquarantine; per-sidecar quarantine is real) is owned here.
  - **`QuarantinedByOs` → retry-flow mapping (per-sidecar, no auto-retry) `[DECIDED]`:**
    when a conversion fails because a sidecar is still quarantined, the item fails with
    `QuarantinedByOs` (§2.8) and **ConvertIA does NOT auto-retry** — there is no watcher
    that re-spawns the sidecar when the user approves it. The recovery loop is: the §2.8
    plain-language message tells the user to approve **that sidecar** in **System Settings
    → Privacy & Security → "Open Anyway"**, then **re-convert** (re-drop / re-pick and
    Convert again). Because each sidecar is quarantined independently, a batch using
    multiple engines (e.g. FFmpeg then pandoc) can surface `QuarantinedByOs` **more than
    once** — once per not-yet-approved sidecar — until every sidecar the user's conversions
    touch has been approved; after a sidecar is approved its quarantine xattr is cleared by
    macOS and a subsequent spawn succeeds (the kind no longer fires for it). v1 does not
    pre-warm or batch-approve sidecars; the §5.2 `QuarantinedByOs` surface is the per-item
    fail row with the approve-then-re-convert guidance.
- **Windows:** no execute-bit concept; bundled `.exe` sidecars run as-is. SmartScreen
  prompts are the analogous unsigned-build friction (out of scope, surfaced on the
  download page per SSOT, not here).

### 7.2.5 First temp-dir creation & orphan reclamation

The per-instance scratch root (§7.1.2 naming) is probed at startup through a
probe-scoped run dir (§7.2.1 step 5, which also creates the log dir, §7.5); per-run
subdirs are created on first need. **Startup cleanup** — removing residue from a *previous* crashed/
force-quit run (SSOT *Never harm the original*: "cleaned up on next run") — runs
here but its **mechanism is owned by §2.6** (which roots it must touch, the
per-instance/PID safety check so it never removes a concurrent instance's live
temp). §7.2 only states *when* it runs (step 5, before the window shows) and that
a cleanup that **can't** complete must never let a stale item be reported as a
clean success (it is logged, §7.5, and surfaced per §2.6).

### 7.2.6 macOS TCC file-access prompts `[DECIDED + REC]`

The SSOT default writes output **beside each source** (§2.7), so ConvertIA reads
and writes the user's **Desktop / Documents / Downloads / removable volumes** —
exactly the directories macOS 10.15+ TCC-protects even for **non-sandboxed** apps.
Two concrete facts shape the design:

1. **Usage-description strings are required to *get* a prompt.** For a non-sandboxed
   app, `Info.plist` keys (`NSDesktopFolderUsageDescription`,
   `NSDocumentsFolderUsageDescription`, `NSDownloadsFolderUsageDescription`,
   `NSRemovableVolumesUsageDescription`) must be present so macOS can show the
   one-time "ConvertIA would like to access files in your Desktop folder" dialog.
   These strings ship in the macOS bundle config (Tauri `tauri.conf.json` →
   `bundle.macOS` / `infoPlist`); the **exact phrasing is owned here** as a §7.2
   deliverable (English, SSOT Principle 11) and must read honestly (local
   conversion only). **The canonical v1 strings `[DECIDED]`:**

   | Info.plist key | English usage-description string |
   |----------------|----------------------------------|
   | `NSDesktopFolderUsageDescription` | *"ConvertIA needs access to your Desktop to read files you convert there and save the results next to them. Everything stays on your Mac."* |
   | `NSDocumentsFolderUsageDescription` | *"ConvertIA needs access to your Documents to read files you convert there and save the results next to them. Everything stays on your Mac."* |
   | `NSDownloadsFolderUsageDescription` | *"ConvertIA needs access to your Downloads to read files you convert there and save the results next to them. Everything stays on your Mac."* |
   | `NSRemovableVolumesUsageDescription` | *"ConvertIA needs access to removable drives (USB sticks, SD cards) to read files you convert from them. Everything stays on your Mac."* |

   (Honest-disclosure wording: local conversion only, nothing uploaded — consistent
   with §2.11. These are the §7.2 deliverable; §5 may refine UI-chrome wording, not
   these OS-level strings.)
2. **Do not rely on the responsible-process chain holding for spawned engines.** A
   separately-spawned sidecar engine (our copyleft-isolation model, §3.6) that opens
   a protected path *can* hit a TCC denial in some chain-break edge cases. (Note:
   macOS tracks a **responsible-process chain**, so a child usually *does* inherit
   the parent's grant — the earlier "children never inherit the grant" framing was
   overstated; the mitigation is sound as **defence-in-depth** against the cases
   where the chain breaks, not because inheritance never happens.) **`[REC]`
   Mitigation (READ side): the Rust core (which holds the TCC grant) is the **only**
   process that first *reads* a TCC-protected source — it copies the source into the
   app-owned per-job scratch (§2.14 kind-2, the §3.5.0 macOS source-staging copy) and
   hands the engine the **scratch path**, never a raw protected user path.** Engines
   therefore never *read* from a protected location directly, so a TCC chain-break on
   the read side can never block a conversion. **Scope note (WRITE side) `[DECIDED]`:**
   this absolute is **scoped to READS only**. The §2.14.1 publish temp (`out_tmp/.part`)
   is a sibling dotfile **inside the destination dir**, and on the SSOT-default
   beside-source path that destination dir *is* itself a TCC-protected location
   (Desktop/Documents/Downloads/removable). The core (not the engine) is also the
   process that first *creates* that `.part` and performs the §2.1 exclusive publish,
   so the first write is still core-initiated — but a write into a beside-source
   destination dir **can** still be TCC-gated, and a denial there **fails that item**
   per §2.8 (the unreadable-or-denied kinds — `Unreadable` on the read side,
   `WriteFailed` on the publish side; NOT `QuarantinedByOs`, which the §2.8.2 row
   scopes to a bundled *sidecar* Gatekeeper blocked from spawning and whose
   reconciled message names that sidecar — there is none at a folder-permission
   denial. Corrected 2026-09-07 alongside that reconcile) while the batch
   continues. There is therefore **no claim that "a TCC chain-break can never block a
   conversion" on the write side** — only that engines never *touch* a protected path
   directly (read via staged scratch, write via the core's publish). This dovetails
   with the §2.14 cross-volume strategy and the §2.12 isolation wrapper. The *engine
   arg/handle plumbing* is owned by **§3.5** (see §3.5's macOS source-staging
   subsection); §7.2 owns the *requirement* that engines never be the process that
   first reads a TCC-protected path, and that beside-source output writes are the
   core's (never the engine's).

**Timing:** the first read of a protected location triggers the prompt; ConvertIA
does **not** pre-prompt at launch (no files yet) — the prompt appears naturally at
the first beside-source read/write, which the visible-progress/fail-clearly model
(§1.11/§2.8) already tolerates (a TCC denial maps to the "unreadable / denied
permission" error kind in §2.8, batch continues). **Windows/Linux:** no TCC
equivalent; ordinary filesystem ACL denials map to the same §2.8 error kind.

---

## 7.3 Window & app lifecycle `[DECIDED + REC]`

> SSOT origin: *How It Feels to Use* (visible, cancellable progress), *Never harm
> the original* (no truncated file across an ungraceful end).

### 7.3.1 Window model `[REC]`

- **Single main window**, created by Tauri at startup; label `"main"` (referenced
  by §7.1.1 focus hand-off and §5). No secondary windows in v1; the About screen
  (§5.9) is an in-app view/route, not an OS window.
- **No tray icon, no background/agent mode** in v1 `[REC]`. ConvertIA is a
  foreground tool: closing the window quits the app (it does not lurk in the
  tray). This matches "portable, no installation, no system pollution" — a tray
  resident is closer to an installed service. Closing → quit is the §7.3.3 path.
- **Recorded posture (P2.77) `[DECIDED]`.** The *no-tray*, *no-background/agent*, and
  *closing → quit* legs above are recorded as ONE standing v1 negative — the SSOT
  *portable, no installation, no system pollution* posture — enforced by ABSENCE: the
  v2 `app.trayIcon` config key is absent from `tauri.conf.json`, and no tray / agent /
  login-item API is called anywhere in the codebase (there is no tray or
  background-mode code to register on the Tauri `Builder`). The **P1.16 `window_model`
  scan** structurally asserts the CONFIG side of this — exactly one `main` window,
  `app.trayIcon` absent, and no programmatic window-builder in the production source
  (the broader "no tray/agent API anywhere" is a plain code absence, not a positive
  scan assertion). The same `window_model` module also carries the **§7.2.1-step-6
  `visible: false` reveal-gating assertion** (P2.106.6) — a startup-sequence fact
  (the window ships hidden and the core reveals it only after readiness), distinct
  from this no-tray posture, homed there because both are config-declared window facts. The closing → quit leg is the §7.3.2 `CloseRequested` → §7.3.3
  confirm-guard → `RunEvent::Exit` lifecycle (P2.78–P2.82); the release-time
  no-system-pollution proof is the §6.10 row-21 gate (P10). No box adds a tray, a
  background/agent mode, a login-item, or a persisted window (§7.4) in the v1 line.
- **Window size/position:** see §7.4 — **not** persisted in v1 `[REC]`; the window
  opens at a sensible default size each launch.

### 7.3.2 Lifecycle event wiring (Rust)

Two complementary hooks own the lifecycle (per Tauri v2):

- **`WindowEvent::CloseRequested { api, .. }`** — fires when the user clicks the
  window's close control. Registered via **`Builder::on_window_event(|window, event| …)`**
  (the builder hook). **In Tauri v2 the closure takes TWO arguments** —
  `(window: &Window, event: &WindowEvent)`. (The v1 single-argument
  `&GlobalWindowEvent` form — with `event.window()` / `event.event()` — was removed
  in v2.) ConvertIA inspects *converter state* and may `api.prevent_close()`
  to run the §7.3.3 guard. The v2 frontend equivalent is listening for
  **`tauri://close-requested`** (e.g.
  `getCurrentWindow().listen('tauri://close-requested', …)` /
  `onCloseRequested(e => e.preventDefault())`). **`[REC]` do the decision in Rust**
  (the core owns batch state) and only use the JS side to render the confirm UI
  (§5.2), to avoid a split-brain "is it converting?" check.
- **`RunEvent::ExitRequested { api, .. }`** and **`RunEvent::Exit`** — handled by the
  closure passed to **`App::run`** (i.e. `builder.build(ctx)?.run(|app, event| …)` —
  the run-event handler is on the built `App`, **not** on `Builder`). `ExitRequested`
  is the last chance to `api.prevent_exit()`; `Exit` is the final cleanup point (flush
  logs, best-effort scratch cleanup). **`best_effort_scratch_cleanup` IS the idempotent
  §2.6.3 `sweep_stale` path `[DECIDED, mechanism CORRECTED 2026-07-21 — see below]`** — not a
  separate cleanup implementation: it invokes the §2.6.3 central-scratch sweep (`sweep_stale`
  reclaims the discardable `run-<RunId>/` dirs of DEAD runs across every instance dir under the
  launch's scratch base, held-lock-gated so a concurrent LIVE instance is never touched),
  **best-effort and non-blocking** (a bounded synchronous sweep whose lock probe is a
  NON-blocking try-lock, so it never waits on a live run's lock — the real stall risk; the FS
  walk is bounded I/O over this launch's small per-run scratch dirs). If a **wedged descendant** still holds a `.part` at
  exit (§1.7 group-kill timed out), that temp is **deferred to the same §2.6.3 sweep next
  launch** — exit never blocks waiting on it.
  > **[Mechanism CORRECTED 2026-07-21 (Co-Pilot P3.74 ruling — literal→reachable).]** This
  > block originally named the per-run **`cleanup_run`** path. That is structurally
  > uncallable from `RunEvent::Exit`: `cleanup_run` consumes a `RunScratch` by value, and the
  > §1.9/P3.48 C6 conductor OWNS the live run's `RunScratch` inside its spawned `run_conversion`
  > future — which cleans it **per-run** through `finish_run` there — so no `RunScratch` is ever
  > reachable from an `&AppHandle` at exit (no app-managed State holds one). Only the
  > **mechanism** name changes; every intent clause stands and `sweep_stale` fulfils each
  > verbatim (it IS §2.6.3 machinery, so "not a separate implementation" holds). **Honest
  > residual:** this central sweep does not touch a **destination-resident** `.part` (a
  > lingering output temp) — that is the §2.6.3 (b) opportunistic reclaim's surface (`P3.24`
  > `reclaim_dest_parts_in`); and the normal **per-run** cleanup is unchanged (`finish_run` →
  > `cleanup_run`, §2.6.2). The §7.3.3 confirmed-quit cancel→cleanup→exit flow (which is where a
  > mid-run scratch would exist) is **P4.67.1**; today `RunEvent::Exit` is reached only while idle
  > (the busy guard blocks a busy quit), so this backstop mainly reclaims a **prior/foreign**
  > crashed run's scratch — an early run of the same §2.6.3 sweep the next launch would do.

```rust
.on_window_event(|window, event| {                 // v2: two args (&Window, &WindowEvent)
    if let WindowEvent::CloseRequested { api, .. } = event {
        if converter_is_busy(window.app_handle()) {   // run-level state (§1.9)
            api.prevent_close();
            // Payload: use serde_json::Value::Null (or a Serialize+Clone unit struct) —
            // NOT the bare `()` literal, which does not serialize reliably across all
            // Tauri v2 versions for emit. §0.4-owned event → §5.2 confirm UI.
            window.emit("app://close-requested", serde_json::Value::Null).ok();
        }
    }
})
// …
// the run-event handler lives on the built App, not Builder:
builder
    .build(tauri::generate_context!())?
    .run(|app, event| match event {
        // §7.3.3 QUIT-leg guard [DECIDED]: busy-gated prevent_exit + the SAME confirm signal as the
        // window-close guard above (macOS app-menu Quit / Cmd+Q raises ExitRequested with NO per-window
        // CloseRequested, so the window-close guard alone under-delivers there). `code: None` only —
        // a PROGRAMMATIC `app.exit(code)` is never blocked (see the §7.3.3 programmatic-exit exemption).
        RunEvent::ExitRequested { api, code, .. } if code.is_none() => {
            if converter_is_busy(app) {
                api.prevent_exit();
                app.emit("app://close-requested", serde_json::Value::Null).ok();
            }
        }
        // Open-with [DECIDED] — RunEvent::Opened is a `#[cfg(any(target_os = "macos",
        // target_os = "ios", target_os = "android"))]` enum VARIANT in Tauri v2: it does
        // NOT exist on Windows/Linux (their intake is argv/single-instance). The `.run()`
        // closure REGISTRATION is unconditional (one funnel), but the Opened match ARM
        // carries the variant's SAME cfg — where the variant is absent it is compiled out
        // (an unconditional arm would NOT compile on Win/Linux). Of ConvertIA's shipped
        // DESKTOP triples (no mobile build) the arm is reachable only on macOS — not a
        // second cross-platform intake path. Distinct from the §7.1.1 argv callback. MUST
        // route through the SAME funnel so the §7.1.1 refuse-busy gate is enforced here too
        // (a mid-conversion Open-with otherwise bypasses the PRIMARY gate — it never goes
        // through the argv callback on macOS). origin = LaunchArg on a first-launch Opened
        // (app not yet ready → buffered), SecondInstance otherwise.
        #[cfg(any(target_os = "macos", target_os = "ios", target_os = "android"))]
        RunEvent::Opened { urls } => {
            let paths: Vec<PathBuf> = urls.iter().filter_map(|u| u.to_file_path().ok()).collect();
            let origin = if frontend_ready(app) { IntakeOrigin::SecondInstance } else { IntakeOrigin::LaunchArg };
            forward_launch_intake(app, paths, origin); // → §7.8.1 funnel → busy gate + §1.1
        }
        RunEvent::Exit => { flush_logs(app); best_effort_scratch_cleanup(app); /* §2.6.3 sweep_stale */ }
        _ => {}
    });
```

### 7.3.3 Quit-while-converting `[REC: confirm → cancel cleanly]`

When a batch is **Running** (§1.9) and the user tries to close/quit:

1. The core blocks the close (`prevent_close`) and asks the UI to show a calm,
   keyboard-operable confirm (§5.2/§5.10): **"A conversion is in progress. Quit
   anyway? Files already finished are kept; the one in progress will be
   discarded."** — mirroring the SSOT cancel semantics exactly.
2. **Quit confirmed →** Quit invokes C15 `confirm_quit` (§0.4.1): the app performs a
   **cancel** of the in-flight run using
   the §1.7 cancellation/kill mechanism (process-group kill of the live engine),
   then the §2.6 cleanup (discard the in-progress item's temp, keep finished
   outputs, never touch originals), then exits. This is the *same* code path as an
   in-UI Cancel (§1.11) — quitting is just "cancel + exit". **No new file may
   appear after this point** and at most a discardable temp artifact may remain
   (reclaimed next launch, §7.2.5).
3. **Quit cancelled →** stays open, batch continues.

This guarantee holds **even on an ungraceful end** (OS kill, power loss): the §2.1
atomic-write contract (write-to-temp → atomic rename) means the visible output is
never a truncated file; whatever was mid-flight is at most an orphaned temp under
the per-run scratch dir, reclaimed by §7.2.5. **`[REC]`** the idle state quits
immediately with no prompt (nothing to lose).

**Programmatic-exit exemption `[DECIDED]`:** the §7.3.2 quit-leg guard applies only
to the **user/OS quit request** (`RunEvent::ExitRequested { code: None }` — app-menu
Quit, Cmd+Q, an OS shutdown request). A **programmatic** `app.exit(code)` (which
raises `ExitRequested` with `code: Some(..)`) is **never blocked** — it is exactly
the sanctioned exit step 2's confirmed quit performs after the cancel + cleanup, so
the confirm flow can never deadlock against its own guard. Both guard legs
(window-close `prevent_close`, quit-leg `prevent_exit`) share the ONE §7.3.2 busy
predicate and the ONE `app://close-requested` confirm signal.

### 7.3.4 In-flight queue on close `[DECIDED]`

There is **no persistent queue** and **no resume across launches** (consistent
with §7.4 "persist nothing"): a pending/running queue (§1.9) exists only in memory
for the lifetime of the process. Quitting discards Pending items (they were never
written) and cancels the Running one (§7.3.3). On next launch the user re-drops.
(Resumable batches would require persisting source/target/settings and re-checking
the frozen set — out of v1, parked alongside presets.)

---

## 7.4 Persistence & app state `[DECIDED: v1 persists only a 3-key cosmetic/diagnostic blob]`

> SSOT origin: *Local, private & offline* (no accounts, no telemetry), *Portable,
> no installation* (no system pollution), *Future Ideas (Parked)* (presets,
> remembered settings are explicitly parked).

### 7.4.1 Decision

**Recommendation: v1 persists *no user data* and *no cross-session conversion
state*.** Specifically, ConvertIA does **not** persist, by design:

- **No history / no recent-files / no recent-destinations list** — explicit SSOT
  negative (no accounts; presets parked). The end-of-batch summary (§1.12) is
  **session-only**, gone when the window closes.
- **No remembered per-format settings / presets** — parked by SSOT.
- **No window size/position** `[REC]` — opens at a default each launch (a portable
  tool that "leaves nothing behind" is more faithful to the SSOT than remembering
  geometry; cheap to add later if wanted).
- **No resumable queue** (§7.3.4).

**The single, optional exception `[REC]`:** a *tiny* preferences blob holding **at
most** the three purely-cosmetic/convenience/diagnostic values below — never anything
derived from the user's files:

| Key | Type | Default | Why it's defensible |
|-----|------|---------|---------------------|
| `theme` | `"system" \| "light" \| "dark"` | `"system"` | UI preference, not user data; re-asking every launch is annoying. §5.5 owns the theme itself. |
| `lastDestinationMode` | `"beside-source" \| "<absolute path>"` | `"beside-source"` | Re-uses a *chosen* destination (§2.7) across launches; **stores a folder path the user explicitly picked, never a source path or filename**. |
| `verboseLog` | `bool` | `false` | The §7.5.3/§5.9 diagnostic-logging opt-in; persisting it spares the user re-enabling it each session when chasing a bug. A pure on/off flag, no user data. §7.5 owns the logging behaviour. |

**`[DECIDED]`: ship the 3-key blob.** It stays inside "no user data / no history",
improves everyday feel, and is trivially inspectable — adopting the standing [REC].
(Dropping it would cost nothing functionally — theme → always `system`, destination →
always `beside-source`, verbose → always `false` — so this is a low-stakes default, not
a load-bearing call.)
**A `lastDestinationMode` path is always re-validated as writable at use time** (§2.7
per-location fallback applies if it has since become read-only/gone) — it is a
*hint*, never a guarantee. **`lastDestinationMode` writer `[DECIDED]`:** the core writes
it, best-effort, after C6 `start_conversion` accepts a run: `ChosenRoot(id)` → the absolute
path the §0.4.4 picked-roots registry resolves `id` to — a root the user picked via C2b this
session, or the persisted root C14 re-validated — so the stored value is a folder the user
explicitly picked, by construction; `BesideSource` → `"beside-source"`. A resolved path that
is not valid Unicode cannot be stored as a JSON string without loss, so the writer stores
`"beside-source"` and logs one static line (a lossy string could name a folder the user never
picked). The write never delays or fails C6, and the WebView cannot set the key (§7.4.2).
The blob's location/mechanism is §7.4.2; it is
**core-owned** — the WebView holds no `store:` grant (§0.10) and never reads or writes the file.

### 7.4.2 Where it lives & how — core-owned `[DECIDED]`

- **Mechanism `[DECIDED 2026-09-29]`:** `crate::prefs` owns `settings.json` directly
  (`std::fs` + `serde_json`, no plugin). **Read:** the file at
  `app.path().app_config_dir()/settings.json` (an absolute path), at most 64 KiB; an absent
  file yields the §7.4.1 defaults silently (first launch); an unreadable, oversize or
  non-object document yields the defaults plus one log line (§7.5); each key narrows on its
  own (a wrong-typed key falls back to its default). **Write:** one key per write,
  read-modify-write under one process-local lock — load the current object as above (unknown
  keys kept; a non-object document is replaced by a fresh object), serialise, write a sibling
  file in the config dir, flush it (`sync_all`) and rename it over `settings.json` (an atomic
  replace on all three OS), creating the config dir first. Realizability probe at the box
  that builds the writer: the rename over an existing `settings.json` on all three OS (a
  `tempfile` leg). If a platform refuses it, the writer falls back to an in-place
  truncate-write-`sync_all` of `settings.json`, without escalation — the blob is
  best-effort. (SUPERSEDED `[DECIDED 2026-09-29]`:
  `tauri-plugin-store` and the former 'or a hand-rolled equivalent — either is fine' `[REC]`.
  Measured against the then-pinned 2.4.5 source: every mutating `Store` call
  (`set`/`delete`/`clear`/`reset`) emits a `store://change` event carrying the store's absolute
  path and the new value to every webview, which a page may `listen` for under `core:default`,
  so a core write of `lastDestinationMode` would put an absolute path on an event — the §0.10
  no-path rule forbids it.)
- **Core-owned `[DECIDED 2026-09-29]`:** the WebView holds no `store:` permission (§0.10);
  `crate::prefs` alone reads and writes `settings.json`; the WebView reaches
  `theme`/`verboseLog` only through typed core IPC commands that carry no path, store name
  or free-form key (§0.4.1) — never `lastDestinationMode`. (SUPERSEDED: the
  `store:default` grant, which let a compromised WebView write any path — §0.10.)
- **The WebView door `[DECIDED]`:** C17 `get_ui_prefs` → `UiPrefs`; C18
  `set_ui_pref { pref: UiPref }` → `()` (§0.4.1). Both return `Ok` on every path, a failed
  blocking task included: a read degrades to the §7.4.1 defaults, a failed write is logged
  (§7.5). Blocking file work runs off the async runtime (`spawn_blocking`, as C14 does).
  `UiPref` rides the externally tagged camelCase form (`{ theme: "dark" }` /
  `{ verboseLog: true }`), as `DestinationChoice` does:
  ```rust
  pub enum Theme { System, Light, Dark }                         // wire: "system" | "light" | "dark" (§7.4.1)
  pub struct UiPrefs { pub theme: Theme, pub verbose_log: bool } // C17 return, outbound only
  pub enum UiPref { Theme(Theme), VerboseLog(bool) }             // C18 argument, inbound only; no lastDestinationMode variant
  ```
- **Location (per-OS, via Tauri `app.path().app_config_dir()`):**
  - Windows: `%APPDATA%\dev.ne-ia.convertia\settings.json`
  - macOS: `~/Library/Application Support/dev.ne-ia.convertia/settings.json`
  - Linux: `$XDG_CONFIG_HOME/dev.ne-ia.convertia/settings.json` (→ `~/.config/…`)
- **Reconciling with SSOT Principle 2 "portable / no system pollution":** this single
  tiny cosmetic file in the OS-standard **per-user** config dir is **not a registry write,
  not system-wide, not next to the binary, not a service/LaunchAgent/daemon**, holds no user
  data, and is **trivially removable** (delete the one folder). That is the honest reading of
  Principle 2 — a per-user preference file is not "system pollution" (no installer, no
  scattered system state); the §6.10 row 21 Procmon/fsusage/strace gate explicitly permits
  writes to the OS config/log dir and the user's chosen output, and nothing else.
  **Config-dir location `[DECIDED]`:** `settings.json` lives in
  the **OS per-user config dir** (adopting the `[REC]`), **not** beside the executable — a
  beside-binary file breaks when the portable app runs from a read-only medium (USB/DMG),
  and the OS config dir is the cross-platform-correct, writable home regardless of where the
  binary sits.
- **Failure tolerance:** persistence is **best-effort and never load-bearing** —
  if `settings.json` is unreadable/corrupt/unwritable, ConvertIA logs it (§7.5)
  and runs with defaults; a persistence failure **never** blocks a conversion or
  surfaces as an error to the user. No guarantee (§2) depends on it.

---

## 7.5 Logging & diagnostics (local-only, no telemetry) `[REC]`

> SSOT origin: *Local, private & offline* ("no telemetry", "nothing leaves the
> machine"), *Fail clearly* (no stack traces to the user). Reconcile with §2.11
> (privacy invariant) and §2.13 (fault model). Feeds §6.8 SECURITY/bug-report
> path and the §6.5 reliability gate.

### 7.5.1 Decision: a local, opt-in-verbosity log exists `[DECIDED]`

**`[DECIDED]` ship a local, on-disk log, default level `warn`/`info`,** using
the official **`tauri-plugin-log`** (Rust + a thin JS bridge so frontend errors
also land in the same file). It is **purely local** — written to disk, never
transmitted (no network sink; CSP/allowlist forbid it, §0.10/§2.11). It exists
because §2.13 (app faults), §7.2.3 (engine startup faults), §2.6 (cleanup
failures) and §6.5 (reproducing a one-platform corpus failure) all need a place to
record *what actually happened* without showing the user a stack trace.

### 7.5.2 Targets, location, rotation

- **Targets:** a **rotating file** (the primary diagnostic record) + **stderr** in
  dev. The webview console is *not* a persistence target.
- **Location (per-OS, Tauri `app.path().app_log_dir()`):**
  - Windows: `%LOCALAPPDATA%\dev.ne-ia.convertia\logs\`
  - macOS: `~/Library/Logs/dev.ne-ia.convertia/`
  - Linux: Tauri **`app_log_dir()`** → `~/.config/dev.ne-ia.convertia/logs/`
    (Tauri v2 resolves `app_log_dir()` on Linux via the **config** dir —
    `${configDir}/${bundleIdentifier}/logs`, `configDir = $XDG_CONFIG_HOME`, default
    `~/.config`. This deviates from the strict XDG `$XDG_STATE_HOME` (`~/.local/state`)
    where logs would "officially" live — we follow Tauri's `app_log_dir()` for
    cross-platform consistency, not raw XDG)
- **Rotation/retention `[DECIDED]`:** `tauri-plugin-log` `.max_file_size(5_000_000)`
  (bytes) with **`RotationStrategy::KeepOne`** (the bounded-footprint choice). **API fact
  (verified against `tauri-apps/plugins-workspace` `plugins/log/src/lib.rs` on the `v2`
  branch):** `RotationStrategy` has **three** variants — **`KeepAll`**, **`KeepOne`**, and
  **`KeepSome(usize)`** (there is **no** `KeepN`). We choose **`KeepOne`** for a bounded
  single-file footprint; **`KeepSome(n)`** is the available alternative if a small rolling
  history is later wanted. **Footprint bound — re-verified at source `[DECIDED]`:** the
  `KeepOne` rotation arm is literally `fs::remove_file(&self.path)?` — it **deletes** the
  old file (it does **not** rename it to a `.bak`/`.log.old` backup, unlike `KeepAll`/
  `KeepSome`, which call `rename_file_to_dated()`), so on reaching `max_file_size` the
  on-disk maximum is **~1× `max_file_size` (≈5 MB)**, NOT ~2×. (This was re-checked against
  the pinned plugin version's source specifically because a single-file disk bound is
  load-bearing for the "leave nothing behind / no system pollution" budget; if a future
  plugin version ever changes `KeepOne` to rename-to-backup, do **NOT** switch to
  `KeepSome(0)` — that still calls `rename_file_to_dated()` on rotation, briefly
  producing a dated file alongside the new one and so **breaking** the single-file ~1×
  bound. Instead implement a **manual rotate: delete the existing log file before the
  plugin opens the new one** (or vendor a `KeepOne`-delete variant). `KeepSome(0)` does
  **not** preserve the single-file footprint.)
  `KeepOne` keeps the log from ever silently growing (consistent with "leave nothing
  behind" and "no system pollution"). The concrete crate version is pinned in the lockfile
  + SBOM per the §0.8 no-hardcoded-digits policy. **Audit trail `[DECIDED]`:** the
  `KeepOne == fs::remove_file` (≈1× `max_file_size`) source-verification above is recorded
  against the **exact pinned `tauri-plugin-log` version/commit in the lockfile** — so the
  ~1×-footprint claim is auditable, and a version bump triggers a re-check of the `KeepOne`
  rotation arm before the bound is re-asserted (`[DEFER: verify-on-bump]`). **Concrete audit
  (P2.92):** the source-verification above was re-run against the lockfile-pinned
  **`tauri-plugin-log` 2.8.0** — confirmed the `KeepOne` arm is `fs::remove_file(&self.path)?`
  (a delete, not `rename_file_to_dated()`) and `max_file_size` is a `u128` byte cap, so the
  ~1× single-file bound (≈5 MB) holds for this pin; the standing verify-on-bump trigger above
  re-runs it on the next version bump. **Re-verified 2026-09-24** against the lockfile-pinned
  **`tauri-plugin-log` 2.9.2** (the Co-Pilot dependency refresh): the `KeepOne` arm is unchanged
  (`fs::remove_file(&self.path)?`) and `max_file_size` is still a `u128` byte cap — the ~1× bound
  stands for this pin.
  **Re-verified 2026-10-29** against the lockfile-pinned **`tauri-plugin-log` 2.10.1** (the
  Co-Pilot Tauri 2.12 re-land): the `KeepOne` arm is unchanged (`fs::remove_file(&self.path)?`)
  and `max_file_size` is still a `u128` byte cap — the ~1× bound stands for this pin.
  **Re-verified 2026-12-22** against the lockfile-pinned **`tauri-plugin-log` 2.10.2** (the
  Co-Pilot Tauri 2.13 re-land): the `KeepOne` arm is unchanged (`fs::remove_file(&self.path)?`)
  and `max_file_size` is still a `u128` byte cap — the ~1× bound stands for this pin.

### 7.5.3 Redaction stance — reconciling diagnostics with privacy `[DECIDED + REC]`

A log that recorded file **paths** or **contents** would dent the §2.11 privacy
invariant (paths can contain a username, project names, the user's directory
structure). Stance:

- **NEVER logged:** file **contents/bytes**; any decoded data; the **full path** of
  user files at the default level.
- **Default level (`info`/`warn`):** log **structural** facts only — `RunId`/
  `InstanceId`, detected format + count, target + settings, engine name + exit
  code, error **kind** (the §2.8 taxonomy variant), durations, output **basename
  only** (e.g. `vacation.jpg`, never its directory). This is enough to diagnose a
  corpus reliability failure (§6.5) without leaking where the user keeps files.
- **Verbose / "diagnostic" mode (off by default) `[DECIDED]`:** an explicit user
  opt-in (a toggle reachable from About §5.9, or an env var / `--verbose` launch
  flag) that *additionally* records **full paths** and the **exact engine command
  line** (§3.5) for reproduction. Turning it on shows a one-line notice that the
  log will now include file paths and is **still purely local** (nothing is sent).
  This is the deliberate, disclosed trade: privacy by default, full reproducibility
  on demand — and it never changes the no-network property.
  - **Effect timing `[DECIDED — read-at-startup, effective next launch]`:**
    ConvertIA **resolves the verbose level once at startup** (the app's setup stage): the
    `verboseLog` prefs key (§7.4) is read via `prefs::load` — the log plugin is registered on the
    Builder before any AppHandle exists, so the persisted pref is applied in setup, not at the
    plugin's own init — OR-combined with the `--verbose` flag and applied via `log::set_max_level`
    (a `convertia_core`-scoped `Debug` `level_for` ceiling keeps verbose output to ConvertIA's own
    records); flipping the About §5.9
    toggle persists the new value but **takes effect on the next launch**, consistent with
    the env-var / launch-flag framing. The About toggle therefore shows an **"applies after
    restart"** note (§5.9) so the user is never misled that mid-session logging changed.
- **No automatic upload, ever.** The §6.8 `SECURITY`/bug-report flow asks the user
  to *attach* the log file **manually** to a report; ConvertIA neither reads it
  back nor transmits it. "Phone home" stays impossible (§2.11).
- **Recorded stance (P2.96) `[DECIDED]`.** The *no automatic upload, ever* leg above is
  recorded as ONE standing v1 negative — the SSOT *Local, private & offline* posture (§2.11)
  applied to the diagnostic log — enforced **structurally, by absence**, not by policy:
  ConvertIA's core opens no socket for any log or bug-report path (there is no upload /
  transmit / "send report" code anywhere — the §2.11.1 **T9a** half), the WebView cannot
  originate the request either (the §0.10 CSP `connect-src 'self' ipc:` + the capabilities
  allowlist grant it no HTTP/fetch surface, §2.11.1), and no telemetry or crash-reporter
  transmits (§2.11.2 — the local log is local-only and never sent). The §6.8 `SECURITY.md`
  bug-report flow is therefore the user **manually attaching** a default-redacted (§7.5.3)
  log to a private advisory; the frontend-error JS-bridge (P2.95) and verbose mode
  (P2.94/P2.94.1) only *write* to that same local file, neither adds a transmit path. The
  observable proof is the §2.11.4/§6.7.3 offline-egress gate — zero outbound packets across
  a full conversion (P9); no box in the v1 line adds an upload, auto-attach, or transmit path.

### 7.5.4 Dev-facing diagnostics (makes §6.5 operable)

In verbose mode the log additionally captures: the exact spawned argv per engine
(§3.5), engine `stderr` (captured-and-classified by §2.13, here also persisted),
the resolved scratch/temp paths (§2.14), per-item timing, and the chosen
output-plan decisions (§1.8) incl. any per-location divert. This is what lets a
maintainer reproduce a "fails only on Linux for this PDF" corpus item (§6.4/§6.5)
from a user-supplied log without remote access.

---

## 7.6 Update posture (no auto-updater) `[DECIDED: no phone-home]`

> SSOT origin: *Local, private & offline* ("does **not** check for updates or
> phone home"; "any future update check would be opt-in and disclosed, never
> silent"), *Distribution & download trust* (canonical GitHub Releases).

### 7.6.1 The Tauri updater is explicitly absent `[DECIDED]`

Concrete spec items (each an implementation checklist line, asserted by §6.5/§2.11):

- **`tauri-plugin-updater` is NOT added** to `Cargo.toml` / the Builder. There is
  no updater endpoint, no update manifest, no pubkey in `tauri.conf.json`, no
  `updater` bundle config. Its *absence* is the implementation.
- **No background/startup version check** of any kind (§7.2.2): the shell makes
  zero network calls. There is no "you're up to date" banner, no silent fetch.
- **CSP / capabilities (§0.10)** allow **no remote origins** and the HTTP/updater
  permissions are not granted, so even an accidental fetch is blocked at the
  WebView boundary — defense in depth behind the policy decision.
- **Recorded stance (P2.97) `[DECIDED]`.** Bullets 1–3 above are recorded as ONE standing
  v1 negative — the SSOT *Local, private & offline* "does not check for updates or phone
  home" posture applied to startup — enforced **structurally, by absence** (bullet 1's
  missing updater dependency / endpoint / manifest / pubkey) behind the §0.10 CSP and the
  ungranted HTTP/updater capabilities (bullet 3), not by policy. The **only** version
  signal is the user-initiated About→Releases link (§7.6.2), a §7.7 shell-out ConvertIA
  never fetches or parses itself. The observable proof is the §2.11.4/§6.7.3 offline-egress
  gate run with zero-startup-network in the same window (a §6.5/§2.11 release gate, P9); the
  §7.2.2 runtime zero-startup-network assertion is the P2.107 leg. A future opt-in check
  stays parked, not present in v1 (§7.6.3).

### 7.6.2 How the user learns of a new release `[DECIDED]`

- The current version (from the build, `app.package_info().version` / Cargo
  `CARGO_PKG_VERSION`) is **displayed** in the About screen (§5.9; §7 supplies the
  value, §5.9 renders it).
- About offers a **user-initiated** link to the canonical Ne-IA GitHub Releases
  page (the only authentic source, SSOT). Clicking it is a §7.7 shell-out (open
  URL in the default browser) — the *only* permitted, *explicitly* user-triggered
  network action. ConvertIA does not fetch or parse that page itself.

### 7.6.3 Future opt-in check (parked) `[DEFER]`

If a future version ever adds an update check it must be **opt-in, disclosed, and
visible** (SSOT). The §7.4 persistence design leaves room for a single future
`updateCheckOptIn: boolean` key (default `false`); it is **not** present in v1.

- **Recorded stance (P2.99) `[DECIDED]`.** The parked `updateCheckOptIn` is recorded as ONE standing
  v1 negative — the SSOT "any future update check would be opt-in and disclosed, never silent" posture —
  enforced **structurally, by absence**: the §7.4.1 persistence blob is a CLOSED 3-key set (`theme` /
  `lastDestinationMode` / `verboseLog`), so no `updateCheckOptIn` key exists to read or toggle in v1 (a
  4th key would break the §7.4.1 closed-3-key decision). It is the persisted-state companion to the P2.97
  no-startup/background version-check stance (§7.6.1) and the §2.11.2 no-phone-home invariant: v1 has
  **no** update-check surface at all, opt-in or otherwise. Adding the key later stays gated on the SSOT
  opt-in/disclosed/visible bar — a deliberate future decision, not a v1 gap.

---

## 7.7 OS shell-out (open-folder / open-file / open project page) `[REC]`

> **Single owner** of the concrete shell-out operations behind the DoD core-UX
> gate (one-click open-folder/file) and the only permitted network (user-initiated
> open-project-page). On the §0.10 capabilities allowlist (opener scope). §2.7
> fixes *which* path; this owns *how* the shell-out works. §1.12 produces the
> output→source mapping it consumes; UI entry via §5.3 `OpenActions`.

### 7.7.1 Mechanism: `tauri-plugin-opener` `[DECIDED]`

All shell-out but one call on macOS (below) goes through the official
**`tauri-plugin-opener`** (the v2 successor to the old `shell.open` allowlist).
**`[DECIDED]` the WebView does NOT call
the opener plugin directly** — the three operations are ConvertIA's **own** typed IPC
commands (C9/C10, §0.4.1), and their **Rust handlers call the plugin's `OpenerExt`
methods internally**. A Rust-internal `OpenerExt` call is **not** capability-gated
(capabilities gate only what the WebView may invoke), so the §0.10 manifest carries
**no `opener:*` grant** at all. Three operations (canonical command names/payloads
enumerated by §0.4 — **C9 takes an `OpenTarget` id, never a path** (the 2026-07-06
owner ruling, core-owned paths); its Rust handler **resolves the id against the run's
`RunResultStore`** — the core-side registry holding the terminal run's recorded real
paths (§1.12) — then calls the `OpenerExt` method on the resolved path):

Every `OpenTarget` variant maps to a concrete resolution + `OpenerExt` call (the C9
`target` argument selects the row; no `OpenTarget` is undefined):

| C9 `OpenTarget` / C10 | Resolves to (`RunResultStore`, §1.12) | `OpenerExt` method (Rust, called internally) | Used by |
|-----------|-----------|-----------|---------|
| **`OpenTarget::CommonRoot`** | the run's recorded `common_root` (the beside-source root, §2.7) | folder browse (§7.7.3). Windows: `app.opener().reveal_item_in_dir(..)` (JS API name `revealItemInDir`) where a single subject output exists to highlight (Explorer `/select,`), else `open_path(dir, None)` (JS API name `openPath`) on the root itself. Linux: the plain folder-open (no reliable cross-distro select), its path with a separator at the end, which some openers take for nothing but a folder. macOS: a reveal (`open -R`, below) of what in the root leads to the first output that is still there, or else to the first dropped file, so that the root's own window comes up in Finder, and of the root itself when neither lies in it or the first fifty are gone; opening would start a folder that is a program package. Windows and Linux take the way of macOS for a path that is no text, Linux also for one with a control character or a backslash, which an opener script may read as something else, for a folder that GNUstep's opener takes for a program by the ending of its name, and for one with an `AppRun` in it, which some of its file managers take for a program, or when the disk cannot say that there is none; they reveal no dropped file (§7.7.3), and no link in it, for on Linux the plugin would bring the folder of its target. When the root itself is a link there and nothing in it is left to reveal, the window above its target comes. **The primary "Open folder" affordance** (§5.3 OpenActions) — safer than a file launch (nothing is executed, §7.7.3). | C9 → "Open folder" / "Open source folder" (§5.3) |
| **`OpenTarget::DivertRoot`** | the run's recorded `divert_root` (present only for a split-output batch, §1.12) | the same folder browse on the divert root | C9 → "Open saved-to folder" (§5.3) |
| **`OpenTarget::Item(ItemId)`** | that item's recorded OUTPUT file | `app.opener().open_path(path, None)` (JS API name `openPath`) — opens the converted **file** in the OS default app for its type (single-output "Open file") | C9 → "Open file" (§5.3) |
| **`OpenTarget::Residue(ItemId)`** | that item's recorded cleanup-residue location (§2.6.4) | `app.opener().reveal_item_in_dir(residue)`, on macOS `open -R` (below) — reveal only, never a launch | C9 → the "reveal residue" link (§5.3 ResultSummary) |
| **(C10, no `OpenTarget`)** | — (no resolution; the URL is a compiled-in constant) | `app.opener().open_url(URL, None)` (JS API name `openUrl`) — opens the canonical Ne-IA URL in the default browser | C10 → About link (§5.9 / §7.6.2) |

**One exception `[DECIDED]`:** on macOS every reveal runs the system's own
`/usr/bin/open -R -- <path>`, a program of its own for each press
(`crate::isolation::reveal_in_finder`: no shell, an absolute path or no call, an empty
environment, no input, no output). The plugin
asks Finder inside our process, and it can be called there in two ways. In the probes two
quick presses ended the app with one of them, in 30 of 80 fresh starts on macOS 15 and 26;
with the other none did, but a Finder that hung held our window for up to 58 seconds and put
a message box of the system in front of it.

**"Open folder" target (per SSOT *How It Feels* 8):** `OpenTarget::CommonRoot`
resolves to the **common root of the dropped selection** (the mapping is owned by
§1.12/§2.7); for a chosen-destination it is that destination root. On Windows the reveal
API additionally highlights the specific output when a single file is the subject, on
macOS always what the row above names; Linux file managers vary, so the **`[REC]`**
fallback is "open the containing directory" (no reliable cross-distro select).

**Split-output (divert) → TWO open-folder targets `[DECIDED]`.** When a batch's
outputs split between beside-source and a divert root, the `RunResultStore` records
**both** roots and the wire `RunResult` mirrors them as **`commonRootDisplay`** +
**`divertRootDisplay?`** (§0.6/§1.12); the §7.7.3 resolution set covers both. The §5.3
`OpenActions` therefore renders **two open-folder buttons** in that case — "Open
[beside-source]" → C9 `{ target: OpenTarget::CommonRoot }` and "Open
[Downloads/Documents]" → C9 `{ target: OpenTarget::DivertRoot }`; when
`divertRootDisplay` is absent it renders only the single common-root button. A single
root target could not represent both roots, which is exactly why the model splits
them — a one-button Summary would leave a returning-to-Downloads user with no
navigation to the diverted half.

### 7.7.2 Where the gate lives (no static opener scope) `[DECIDED]`

Because the WebView calls **only** ConvertIA's C9/C10 commands — never the opener
plugin directly — the opener-path gate is **not** a static capability scope (§0.10
carries no `opener:*` grant). This is deliberate and necessary: the §2.7 default writes
output **beside the source** (Desktop, USB, arbitrary project folders), routinely
**outside** any OS-known root like `$DOWNLOAD`/`$DOCUMENT`, so a static glob scope could
**never** cover the common case — it would only silently break the open-folder/open-file
DoD gate. The **real, sufficient gate is Rust-side**:

- **Open-target resolution (C9):** the WebView **cannot name a path at all** — C9's
  argument is an **`OpenTarget` id** (the 2026-07-06 owner ruling, core-owned paths),
  and the Rust handler **resolves it against the current run's `RunResultStore`**
  (recorded outputs + roots + residue locations, §1.12/§7.7.3) **before** calling
  `OpenerExt` — works for *arbitrary* beside-source destinations, not just OS roots.
  An id that does not resolve is refused (and logged, §7.5): an unknown `ItemId`, no
  terminal run, `DivertRoot` on an undiverted run, `Residue` on a residue-free item, a root
  where no folder lies any more (§7.7.3).
  Membership is **total by construction** — an id can only ever denote something the
  run recorded — so the pre-revision "validate the WebView-supplied path against the
  recorded set" check, and its compare-two-paths anti-TOCTOU/canonicalization
  questions, dissolve: no WebView path exists to validate, canonicalize or race; the
  only path in play is the core's own recorded one. A membership rule like this is
  exactly what a static glob could never express. (When outputs split between
  beside-source and a divert root, **both** roots are open-folder targets and **both**
  resolve — a single `common_root` could not represent the diverted half, §0.6.)
- **Open-url (C10):** the command takes **no URL argument** from the WebView; the Rust
  handler opens a **compiled-in canonical Ne-IA URL constant**, eliminating any
  URL-injection surface. (A capability allow-list, even if present, can only
  further-restrict an outer bound applied *before* the handler — it could never widen
  to cover beside-source outputs, which is exactly why the load-bearing check is the
  Rust-side `RunResultStore` id-resolution, not a manifest scope.)

### 7.7.3 Open-file safety `[DECIDED + REC]`

Launching an **external** application on a **fresh, possibly-untrusted** artifact
is security-relevant (§0.11 maps this threat to §7.7). Constraints:

- **Per-FILE launch vs per-ROOT folder-browse — two distinct resolution rules
  `[DECIDED]`.** The "never a source" claim is scoped to the **file-launch** target,
  not the folder-browse targets:
  - **File launch** (`OpenTarget::Item(ItemId)` — hand the artifact to its OS default
    app): the id resolves **only into the current `RunResultStore`'s recorded OUTPUT
    files** (§1.12) — never an arbitrary WebView-named path (none exists on this wire,
    2026-07-06 owner ruling), never a *source* file, never an engine intermediate
    (neither is in the resolvable output set). An id that does not resolve is refused
    (and logged, §7.5). This makes *file launch* structurally unable to
    **execute/hand-off** anything other than a file the user just chose to create.
  - **Folder browse** (`OpenTarget::CommonRoot` / `OpenTarget::DivertRoot` /
    `OpenTarget::Residue(ItemId)` — open/reveal in the OS file manager): these resolve
    to the run's **roots** — `common_root` (beside-source) and, for a split-output
    batch, `divert_root` (§1.12/§7.7.3) — or to the item's recorded cleanup-residue
    location (§2.6.4). **Opening a root is intentionally allowed even though, on a
    beside-source batch, `common_root` is a directory that *contains the user's
    sources*** — this is a folder *browse*, **no handler is executed on any file**
    (the OS just shows the directory, with an output highlighted where the reveal API
    supports it), so it cannot launch a source. For the two roots the core sees to that
    itself: right before the call it makes the path whole as §1.1 does, for the Downloads
    folder can stand with a `..` in the person's settings (§2.7.3), looks whether a folder
    still lies there and refuses when one of the two fails, and it hands nothing to an opener
    that could start it as a program or misread its path (§7.7.1). Where a folder is only
    revealed, macOS selects an output in it or else a dropped file, and there the next Return
    renames it. Elsewhere the next Enter can start what is selected, and what was dropped can
    be a stranger's program: there it is an output or the folder itself. What remains is the
    time until the file manager itself has looked: what takes the folder's place in it, or
    makes the folder a program, is still opened, on Windows and on Linux. Look and call run on
    a blocking thread (`spawn_blocking`, as C4 does), and only the folder and what lies directly
    in it are asked for: on a drive that has stopped answering only a press for what lies there
    waits, or for a folder in which the first output, or on macOS without one the first dropped
    file, lies on that drive, mounted there or behind a link, unless 512 of them wait at once.
    The resolution rule therefore admits a *root / residue location* for the browse targets and
    an *output file* for the file-launch target; it does **not** treat the source-containing
    root as forbidden.
    "Never a source" means **no source file is ever handed to a default app**, not
    "the folder holding sources is never browsable".
- **It hands off to the OS default app** (we do not pick the program, except the
  browser-for-URL case) — ConvertIA is not in the business of choosing handlers;
  the output's *type* is one the user explicitly converted *to*, so opening it is
  expected. There is **no auto-open**: the file is opened **only** on an explicit
  click of "Open file" (§5.3) — never automatically at end-of-batch — so the user
  consciously chooses to launch a freshly produced artifact.
- **Reveal-in-folder is preferred as the default affordance `[REC]`:** "Open
  folder" (reveal, which does **not** execute the file) is the safer primary
  action; "Open file" is offered but secondary. This keeps the common, safe path
  one click away while making the act-of-launching deliberate.
- **Recorded stance (P2.105) `[DECIDED]`.** The open-file-safety constraints above are recorded
  as ONE standing v1 posture — SSOT *How It Feels to Use* (one-click open-folder) balanced against
  the §0.11 threat of launching an external app on a fresh, possibly-untrusted artifact (mapped to
  §7.7): **(a) no auto-open** (explicit "Open file" click only, §5.3 — never at end-of-batch),
  **(b) reveal-in-folder is the preferred/primary affordance `[REC]`** ("Open file" secondary),
  and **(c) the OS picks the handler** (ConvertIA chooses no program except the C10 browser-for-URL
  case, §7.7.1). Enforced by the §7.7.2/§7.7.3 Rust-side `RunResult` membership gate (C9,
  P2.100–103, unit-tested G15 — file-launch admits only a recorded OUTPUT file, folder-browse only
  a run ROOT); the no-auto-open behaviour + the affordance ordering are exercised by the §6.4.6 E2E
  / §6.6 walkthrough. It is the open-side companion to the §7.6.1 no-phone-home stance: v1 launches
  nothing the user did not just create and did not explicitly click.
  - **Supersede-note `[the 2026-07-06 owner ruling (core-owned paths)]`.** The
    P2.105-recorded gate above was formulated as a **path-membership** test (a
    WebView-supplied C9 `path` validated against the run's recorded set — built
    P2.100–103, G15-unit-tested). The ruling re-cuts the C9 wire to **`OpenTarget` ids
    resolved against the `RunResultStore`** (§7.7.1/§7.7.2): identical force — only
    what the run recorded can be opened, legs (a)–(c) unchanged — in a simpler form
    (no WebView path exists, so the validate/canonicalize/compare surface is gone).
    The P3 wire-revision boxes own the code change; the P2.100–103 mapping + gate
    LOGIC carry over as the membership core of the id resolution.

---

## 7.8 OS intake & integration posture (Open-with / launch args; explicit negatives) `[REC]`

> SSOT origin: *How It Feels to Use* (intake), *Future Ideas (Parked)* (drag-out
> parked), *Local, private & offline*. Mirrors the §7.4 explicit-negatives stance.
> Feeds §1.1 (intake) and binds to §7.1 (single-instance) and §2.4 (freeze point).

### 7.8.1 Launch-time / OS open-file intake `[REC: accept, route through §1.1]`

ConvertIA **accepts** paths that arrive via OS launch entry points and routes them
into the **same** intake path as a drop/picker — so the frozen-source-set (§2.4)
and one-batch-at-a-time (§1.3) rules apply identically. The entry points:

- **macOS:** the open-documents AppleEvent (the OS delivers files to the running
  app), surfaced by Tauri v2 as **`RunEvent::Opened { urls: Vec<Url> }`** handled in the
  `App::run(...)` closure — this is the **sole** macOS file-open mechanism for ConvertIA.
  **NOT `tauri-plugin-deep-link` / `on_open_url` `[DECIDED]`:** that plugin handles
  **custom-scheme deep links** (`myapp://…`), a *different* OS intent; it does **not** fire
  for the Open-With / double-click open-documents AppleEvent that delivers `file://` URLs,
  so using it for file intake would silently never trigger. ConvertIA registers **no** URL
  scheme (§7.8.2 negative), so `on_open_url` is irrelevant here. The payload is
  **`Vec<Url>` (`file://` URLs), not paths** — each is converted via
  `Url::to_file_path()` before §1.1. This is the **launch/open-with** hook, **distinct**
  from the single-instance second-launch hand-off (§7.1.1, the `argv`/cwd callback); the
  single-instance plugin (§7.1.1) ensures both land in the one instance. **The
  `RunEvent::Opened` handler routes through the same `forward_launch_intake` funnel
  (below), so the §7.1.1 refuse-busy gate is enforced on a mid-conversion Open-with too**
  — a macOS Open-with against a running, busy app is refused (paths dropped), not merged
  into the frozen set (§2.4). Without this, Open-with would bypass the PRIMARY gate on
  macOS (it never goes through the argv callback there). **`RunEvent::Opened` is a cfg-gated Tauri-v2 VARIANT (API fact) `[DECIDED]`:**
  in Tauri v2 `RunEvent::Opened` is a **`#[cfg(any(target_os = "macos", target_os = "ios",
  target_os = "android"))]` enum variant** — it does **not exist** on Windows or Linux. Of
  ConvertIA's shipped **desktop** triples (macOS/Windows/Linux; no mobile build) it is
  therefore reachable **only on macOS**, so **Win/Linux intake correctness rests entirely
  on the argv / single-instance path**, never on `Opened`. The `App::run` **closure
  registration is unconditional** (one funnel, no `cfg` around the `.run(...)` call), but
  the **`RunEvent::Opened` match ARM carries the variant's same `cfg`** (the full
  `target_os` triple above): an unconditional arm would **fail to compile** on
  Win/Linux (the variant is absent), so where the variant is absent the arm is compiled out
  — a no-op for Open-with rather than a second intake path. (There is **no** "may also fire
  cross-platform" claim — that would be a wrong Tauri-v2 API fact.)
- **Windows:** files passed as **`argv`** to the process. Captured in the
  single-instance callback (§7.1.1) for a second launch, and read at first launch
  in `setup` (`std::env::args_os`).
- **Linux:** the desktop-entry **`%F`/`%U`** field expansion → `argv`, handled the
  same as Windows.
- **A relative path** of either is joined onto the folder it was typed in, and nothing more; a
  drive letter without a backslash (`C:a.csv`) passes through as it is (below). Where a `..` or
  such a letter leads is asked at the freeze (§1.1), on its blocking thread. Asked here, a drive
  that does not answer would hold the window or the second start.
- **Native window drop (all platforms) `[DECIDED — the 2026-07-06 owner ruling
  (core-owned paths)]`:** the §5.4 drop — **`WindowEvent::DragDrop`** on the main
  window, handled **core-side** (the WebView renders drag-over styling from DOM drag
  events only; the dropped paths never enter it). Not a *launch* entry point, but it
  **joins this same funnel** (origin `Drop`), so the refuse-busy gate, the
  `PendingIntake` stash and the `app://intake` nudge are ONE mechanism for every
  intake source — drop, launch-arg, second-instance, Open-with, and the C2a picker's
  picked set (§0.4.1 C2a).

```rust
// One funnel for EVERY intake source → the core-side PendingIntake buffer. The
// single-instance argv/cwd callback (§7.1.1), the macOS RunEvent::Opened handler
// (§7.3.2), the native window drop (WindowEvent::DragDrop, §5.4) and the C2a picker
// all call THIS, so the refuse-busy gate (§7.1.1), the stash and the nudge are
// enforced once, at the single funnel — not duplicated per hook.
fn forward_launch_intake(app: &AppHandle, paths: Vec<PathBuf>, origin: IntakeOrigin) {
    if paths.is_empty() { return; }
    // §7.1.1 PRIMARY refuse-busy gate, enforced HERE for ALL intake hooks: a
    // mid-conversion hand-off / drop must NOT reach §1.1 (it would violate the §2.4
    // freeze). When busy: DROP the paths — no stash, no nudge. (No new app:// event:
    // the §0.4.2 three-event invariant holds. The §5.8 BusyNotice Banner is the
    // defence-in-depth surface if a nudge ever leaks mid-run; the primary gate's job
    // is to never let it leak — incl. via Opened and the drop.)
    if converter_is_busy(app) {                  // run-level state (§1.9), same predicate as §7.3.2
        return;
    }
    // Not busy: ALWAYS stash. PendingIntake is the single hand-off buffer for every
    // source; the real PathBufs + the IntakeOrigin stay HERE, core-side — no path
    // ever crosses the wire or an app:// event (the 2026-07-06 owner ruling). A
    // stash over a still-undrained set APPENDS to it and keeps the FIRST stash's
    // origin (the P2.58 no-loss accumulation — a superseding replace would drop
    // the earlier launch's paths; prose below). ORDER MATTERS
    // (no-loss): stash BEFORE reading the ready flag — paired with the drain's
    // mark-ready-BEFORE-take, every stash is either taken by a drain or sees
    // ready == true and nudges (prose below).
    stash_pending_intake(app, paths, origin);
    // Nudge iff the frontend is ready: `app://intake` is PAYLOAD-LESS — a pure
    // "come and drain" signal (§0.4.2). Not-ready (first launch): no nudge required —
    // the root-shell mount ALWAYS drains once (§5.8), which collects this stash.
    if frontend_ready(app) {
        app.emit("app://intake", serde_json::Value::Null).ok();
    }
}

// The native drop enters the SAME funnel (§5.4): the WebView renders drag-over
// styling from DOM drag events only and never sees the dropped paths.
.on_window_event(|window, event| {
    if let WindowEvent::DragDrop(DragDropEvent::Drop { paths, .. }) = event {
        forward_launch_intake(window.app_handle(), paths.clone(), IntakeOrigin::Drop);
    }
    // (the §7.3.2 CloseRequested arm lives in this same handler)
})

// Caller at the single-instance hook (§7.1.1) resolves argv → paths, origin = SecondInstance;
// the first-launch setup reader uses origin = LaunchArg; the macOS RunEvent::Opened handler
// converts urls → paths and uses LaunchArg (first launch) / SecondInstance (already running).
// parse_path_args classification rules [DECIDED]: argv[0] is skipped; a `-`-leading token is
// a launch switch (never a path); an EMPTY token is DROPPED (never cwd-joined — a join would
// make the launching directory itself an ingest root); a Windows drive-relative token
// (`C:file.txt`) passes through unchanged and resolves against the per-drive cwd at freeze
// time, where a missing file fails clearly (§2.8).
fn forward_launch_argv(app: &AppHandle, argv: &[String], cwd: &str, origin: IntakeOrigin) {
    forward_launch_intake(app, parse_path_args(argv, cwd), origin);
}
```

**`PendingIntake` — the single hand-off buffer; `app://intake` — a payload-less nudge
`[DECIDED — the 2026-07-06 owner ruling (core-owned paths)]`.** Every non-busy intake —
drop, launch-arg, second-instance, Open-with, the C2a-picked set — lands in the managed
`State<PendingIntake>` (real `PathBuf`s + the stored `IntakeOrigin`, held core-side; no
path ever crosses the wire), and `app://intake` carries **nothing** — a pure "come and
drain" signal. The consumption is **C1 `drain_intake { collectingId, onScan, discard } →
CollectedSet`** (§0.4.1): the handler **consumes `PendingIntake` exactly once per call**
using the stored `origin` (the real one — a first-launch buffered set drains as
`LaunchArg`, never a hard-coded `SecondInstance`), freezes the buffered set (§1.1/§2.4)
and returns its `CollectedSet`; a drain that finds **nothing pending** returns
`CollectedSet::NothingPending` (§0.6) and the UI stays in, or returns to, its pre-drain
state (the ordinary no-files mount drain, or a nudge whose stash a concurrent drain
already consumed). The frontend issues
the drain **on every `app://intake` nudge and once on root-shell mount** (a §5.4
non-intake state drains with `discard`) — the mount
drain fires only after the `app://intake` listener registration has **settled**
(completion, not merely call order) and collects a first-launch / Open-with set that was
buffered before any listener existed (the documented Tauri first-frame timing pitfall a
bare emit would lose); the buffered set returns via the C1 command **response**, never
via an event, so nothing depends on the listener for the drain itself. The drain
therefore runs **multiple times per session** (once per nudge + once on mount);
**consume-once per CALL still holds**. **No-loss ordering — two rules replace the former
lock dance:** the funnel **stashes before it reads the ready flag**, and the drain
**marks ready before it takes** — so every stash either precedes a take (consumed by
that drain) or follows the mark (its ready-read sees `true` and emits the nudge that
triggers its own drain); a nudge that races an already-run drain merely produces a
harmless `NothingPending` drain. A stash over a still-undrained set **APPENDS** to it and keeps the
FIRST stash's `origin` (the P2.58 no-loss accumulation — a superseding replace would
silently drop the earlier launch's paths, the exact loss this section's guarantee
forbids); the next drain consumes the merged set. There is **no
separate `take_pending_intake` command/accessor**, so the §0.4.1 command table
stays complete and the codegen/drift check covers the whole drain path; **no
4th `app://` event** is added (the §0.4.2 three-event invariant holds).

> **Supersede-note `[the 2026-07-06 owner ruling (core-owned paths)]`.** The
> pre-revision funnel split **Emit-vs-Buffer** — emit `app://intake { paths, origin }`
> when frontend-ready, else buffer into `PendingIntake` — and closed the first-launch
> listener race with the P2.137 `stash_or_route`/`RouteToEmit` no-loss re-route (the
> fused `take_marking_ready` + the stash's under-lock ready re-check, recorded
> 2026-07-06). Both **collapse into stash+nudge**: with no payload-carrying emit arm
> there is nothing to hand back for a "live emit", so `RouteToEmit` and the
> pending-slot lock dance are structurally unnecessary — the residual interleavings
> are covered by the two-rule no-loss ordering above, and the worst outcome of any
> race is a harmless empty drain, never a stranded or double-ingested set. The former
> drain-once-per-mount framing (a monotonic ready flag guarding a single drain) widens
> to **drain-per-nudge + drain-on-mount** (consume-once per call unchanged; the
> `drainPending: true` C1 flag is retired with the `ingest_paths` shape — every
> `drain_intake` call IS a drain, §0.4.1). The P3 wire-revision boxes own the code
> change.

**Interaction with single-instance + freeze (§7.1.1 / §2.4):** at first launch the
paths seed the idle state as if dropped (via the stash + mount-drain above). A *second*
launch's paths arrive via the single-instance callback; if the primary instance is
mid-conversion, the §7.1.1 `[REC]` (refuse with "busy") applies — the new paths are
**not** silently merged into the frozen set of a running batch (that would violate §2.4
"files appearing after the freeze are never ingested"). When idle, they start a fresh drop.

### 7.8.2 Explicit negatives (mirroring §7.4) `[DECIDED]`

ConvertIA deliberately does **not**, in v1:

- **Register any file associations / default-handler claims.** ConvertIA never
  installs itself as the handler for `.heic`, `.docx`, etc. — it is a portable,
  no-installation tool (SSOT) and claiming handlers is system pollution that
  outlives the app. "Open with → ConvertIA" works only if the *user* chooses it
  ad-hoc via the OS; we publish no association. (This also avoids the unsigned-app
  default-handler friction on Windows/macOS — out of scope, SSOT.)
- **Register any URL scheme / deep link** (no `convertia://`). No deep-linking
  plugin. (The single-instance plugin is used purely for instance dedup + path
  hand-off, §7.1.1, not for scheme handling.)
- **Provide drag-out / "drag a finished result into another app".** SSOT parks
  drag-out under *Future Ideas*. The WebView cannot originate a real
  filesystem-path drag anyway (§0.4); v1 does not attempt it.
- **Provide clipboard export of results** (copy file / copy image to clipboard).
  Not in scope for v1; the only output OS-integration is the §7.7
  open-folder/open-file actions.
- **Run as a service / login item / scheduled task / shell-extension** (no Explorer
  "Convert with ConvertIA" context-menu, no Quick Action). All are installed,
  persistent OS integrations contrary to "portable, no installation, no system
  pollution".

These negatives are intentional scope boundaries, not gaps: output OS-integration
is **exactly** §7.7 (reveal-in-folder / open-file), input is **exactly** drop +
picker + keyboard (§1.1/§5) plus the ad-hoc launch-time intake above (§7.8.1).
