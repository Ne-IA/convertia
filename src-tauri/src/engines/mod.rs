//! `crate::engines` — the §3.2 engine registry + `Engine` trait + selection, the §1.7 generic
//! invocation lifecycle (spawn / progress / cancel / timeout / error-map), the §3.5 per-engine
//! argument construction, the §3.3.3 program-path resolution (`program`), and the §3.7.2
//! `engines.lock` build-manifest schema (`lock`). Every spawn routes through `crate::isolation` and the §0.9 pool.
//!
//! P2.13 authors the §3.2 engine-seam descriptor TYPES here — `EngineId` / `EngineKind` /
//! `EngineDescriptor` (§0.6) — ahead of the registry / selection BEHAVIOUR, which P4.4 fills (the full
//! §3.2.2 `trait Engine` surface landed at P4.1, homed in `engines/registry.rs`). The descriptor types are
//! the seam vocabulary the P4.4 registry + the §0.9 pool + the §7.2 `EngineHealth` contract key on.
//!
//! This module is ALSO the §0.7 home of the §7.2.3 C-return DTO cluster — the app-info / engine-health wire
//! types the C11 `get_app_info` / C12 `get_engine_health` handlers return: `Platform` (P2.132) and `AppInfo`
//! (P2.112) here, `EngineStatus` / `EngineHealth` at P2.110 / P2.111. They are homed here because they EMBED
//! the engine-layer leaves (`Platform` / `EngineId`) and so cannot sit in the tier-3 `domain` leaf (a §0.7
//! tier-3 → tier-2 edge is forbidden), `crate::ipc` is thin and DEFINES no DTOs (every C-return type is
//! imported there, never declared), and they are not the outcome-referencing lifecycle/result types
//! `crate::orchestrator` homes (§0.7 ‡). [Build-Session-Entscheidung: P2.112]
//!
//! P3.4 additionally homes the §1.7 invocation-dispatch cluster + its transitively-embedded §3.2.2 plan-seam
//! hull (the P3.4 ↔ P4.2/P4.3/P4.6 reconcile): the `EngineInvocation` envelope + `InvocationResult` (§1.7),
//! the `Invocation`/`EngineProgram`/`StdinPlan`/`TempPath`/`PlanError`/`ProgressModel` plan-seam types
//! (§3.2.2 — `ProbeOutput` authored at P4.2), and the `dispatch` fn (the exhaustive `EngineProgram` routing). All
//! are core-INTERNAL (no `serde`/`specta`): the §1.9 FSM maps `InvocationResult` onto the wire `ErrorKind`
//! at P3.46, so nothing in this cluster crosses the IPC door.

// [Build-Session-Entscheidung: P2.13] dead_code expect — the §3.2 seam descriptor types are authored as
// CONTRACTS before their consumers exist: the registry/selection is P4.4 (the full §3.2.2 `trait Engine`
// landed at P4.1 in `registry.rs`), the §0.9 pool
// reads `EngineDescriptor.serialised_only` then, and `EngineId`'s wire registration rides the §7.2
// `EngineHealth` (C12) consumer (a later P2 box). So `EngineId`/`EngineKind`/`EngineDescriptor` are dead in
// the PRODUCTION build until consumed; the cfg(test) tests below construct them, so the TEST build is
// dead-code-clean. P2.110/P2.111 added the §7.2.3 `EngineStatus` + `EngineHealth` wire DTOs; P2.113 wired the
// C12 `get_engine_health` return `Result<EngineHealth, IpcError>`, which REGISTERS the whole graph into
// `bindings.ts` — but its honest `Err` shell CONSTRUCTS neither, so they stay dead (fields never read) until
// the P4.45 startup probe assembles the real `Ok(EngineHealth)` (their wire-form tests below construct them,
// so the test build stays clean). The §3.2.2 `Platform` leaf (P2.132) + its `AppInfo` (P2.112) embedder are now LIVE:
// P2.98 wired the C11 `get_app_info` to assemble a real `Ok(AppInfo)` (`AppInfo::gather()` below), which
// constructs `Platform` via `current_platform()` (and `AppInfo` rides into `bindings.ts`); the P4
// `capabilities(platform)` consumers construct `Platform` further. `expect` (not `allow`) auto-flags the
// moment the remaining seam types' consumers land — matching `crate::domain`/`crate::outcome`/
// `crate::orchestrator`.
#![cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "of the §3.2 engine-seam descriptor types EngineId/EngineKind/EngineDescriptor + the §7.2.3 EngineStatus/EngineHealth wire DTOs (P2.110/P2.111): the P4.4/P4.5 registry build is live on the conductor's path (engine_registry() calls descriptor()+capabilities() and pre-computes the §0.9 serialised-flag map), but the EngineDescriptor.kind field-read stays dead with NO nameable box, which is itself the finding: no P4-P11 box declares a production read of it (verified by sweeping the plan), because every dispatch decision that could have keyed on it keys on the richer Invocation.program instead (the exhaustive EngineProgram match in dispatch) - so kind is a declared 0.6 contract field whose only readers are cfg(test): the P4.19 2.12.4 per-EngineId EngineKind classification and the descriptor shape tests. If a production consumer is ever added, name its box here; and EngineStatus/EngineHealth until the P4.45 startup probe assembles the real Ok(EngineHealth). The serialised_flags() accessor also stays dead, and P4.22 is the box that SETTLED why: the §0.9 single-permit enforcement it built consumes the flag map INSIDE EngineRegistry::build (as the SerialisedLanes allocation input, so flag and lane share one descriptor() walk) and the live §1.7 path then reads the LANES accessor, never this one - so serialised_flags() is a test-and-diagnostics surface, not a pending prod consumer. The C12 get_engine_health return (P2.113) REGISTERS EngineStatus/EngineHealth into bindings.ts via its Result<EngineHealth, IpcError> signature, but its honest Err shell constructs neither, so their fields stay unread (dead) until the P4.45 probe assembles the real Ok(EngineHealth). AppInfo (P2.112) + the §3.2.2 Platform leaf (P2.132) are now LIVE — P2.98's C11 get_app_info assembles a real Ok(AppInfo) (AppInfo::gather()), constructing Platform via current_platform(); the P4 capabilities(platform) consumers construct Platform further. The P3.4 §3.2.2 plan-seam hull (Invocation/EngineProgram/StdinPlan/TempPath/PlanError/ProgressModel) + the §1.7 EngineInvocation/InvocationResult + the dispatch fn — plus the Engine trait + PlanOutcome return (P3.5-minimal, expanded to the full §3.2.2 surface and homed in engines/registry.rs at P4.1) and the NativeCsvTsvEngine impl — are authored ahead of their consumers: the P4.4 §3.2.3 registry constructs the native engine, P3.44/P3.45 extend the P3.43 dispatch InProcessNative arm (cooperative cancel / wall-clock timeout — P3.45 adds the bounded_lane wall-clock wrapper, dead until dispatch is a live root), P4.13 authors crate::isolation::run_confined, P4.7 authors the §1.7 generic subprocess lane run_subprocess routing through it (the engines-side §1.7 seam P4.8/P4.9/P4.12 extend; which stayed dead until P4.32), and P4.32 DID rewrite the subprocess arms to call run_subprocess on the §3.3.3-resolved binary path — so run_subprocess, the dispatch fn and the plan-seam hull are ALL LIVE [Corrected by P4.32] - the P3.48 conductor calls dispatch on the C6 path (start_conversion -> run_conversion -> convert_item -> dispatch) (the cfg(test) tests below construct + exercise them — the native engine's plan() is called there — so the test build is dead-code-clean). The P3.41 §3.5.6 native transform (csv_tsv_transform / transform_bytes / CsvTsvTarget / TransformError / delimiter_byte) + its P3.44 cooperative-cancel TransformStatus + run_native_csv_tsv are WIRED by the P3.43 dispatch InProcessNative arm onto crate::pool::run_in_core and are LIVE, because P3.48 made dispatch a live root. The rustc rule this clause was built around still holds and is worth keeping: liveness does NOT propagate through a dead-but-present caller to its callees (a pub fn in a private module of a bin crate is not itself a root), which is exactly WHY the whole InProcessNative chain (dispatch -> run_native_csv_tsv -> the transform + run_in_core) went live as ONE unit the moment the conductor became that root. [Corrected by P4.23]: both clauses above read 'stay dead ... until the P3.46 conductor' in the present tense long after P3.48 had made them live, while crate::pool's sibling reason string correctly listed run_in_core as LIVE - two contract maps in one crate disagreeing about the same subject. The module-level expect(dead_code) could not catch the rot, because OTHER clauses of this same reason (EngineDescriptor.kind, EngineStatus/EngineHealth, run_subprocess) are still genuinely dead, so the lint stayed fulfilled while one clause decayed. The P3.42 §3.5.6 CSV-injection literal-preservation checker (assert_injection_cells_preserved / InjectionCellNotPreserved) is production-dead BY DESIGN — a test-side output-validity reader whose only callers are cfg(test): the transform_tests and, since P3.62, the §6.4.3 per-pair corpus binding (a test caller never flips production dead-ness; the old clause bounded the dead-ness by P3.62, the wrong shape as well as stale — corrected by the G7 check-29 calibration, Co-Pilot 2026-08-30). The P4.2-authored §3.2.2 ProbeOutput (the parsed §3.2.1 probe result) is constructed by an engine's parse_probe seam (P4.9, registry.rs) and read by run_probe_then_encode (which hands it to plan_encode) — dead in the PRODUCTION build until the P6.10 ffprobe adapter overrides parse_probe/plan_encode to construct + read it (every registered v1 engine before P6 is single-step, so both seams hit the InternalError default); its cfg(test) shape test + the P4.9 synthetic-probe-engine suite construct + read all four fields, keeping the test build dead-code-clean. The P4.3-authored §3.2.2 leaf types (Direction / PatentDisposition / CodecPosture / EngineCapability + the SourceFmt/TargetFmt aliases) are NAMED by the P4.1 trait signatures (capabilities(platform, patents)) and the native engine's capability row, and their construction sites are LIVE since P4.4: engine_registry() calls capabilities(platform, patents) in production (registry.rs) and resolved_patent_disposition() constructs the honest all-Available PatentDisposition/CodecPosture (P4.40 owns the engines.lock re-cut of that resolver); their cfg(test) shape tests additionally construct + read every field (corrected by the G7 check-29 calibration, Co-Pilot 2026-08-30: the clause still read the construction sites as dead-bounded-by-P4.4 after P4.4 landed). P4.8 adds ProgressModel::progress_fraction + fraction_of (the §1.7 per-ProgressModel line->fraction parse) and the ConfinedRun captured-stream outcome (failed/cancelled/hung ctors + the stdout/stderr buffers the P4.9 probe-parse / P4.12 stderr-classify consume, plus the P4.12-added ConfinedRun.exit raw ExitStatus the P4.12 classify_exit reads for the §3.5 classify_failure seam) — constructed/called by crate::isolation::run_confined, which run_subprocess made a LIVE production root at P4.32, so they are LIVE too [Corrected by P4.32]; their cfg(test) unit + real-subprocess tests exercise the parse + the capture, keeping the test build dead-code-clean. P4.12 adds bounded_confined_run (the §1.7 no-progress/wall-clock watchdog over run_confined, shared by BOTH run_subprocess AND run_probe_then_encode so both §1.7 sub-invocations are bounded) + ConfinedRun::hung (its Failed(EngineHang) outcome) + classify_exit (the exit≠0 -> §3.5 classify_failure routing); run_subprocess + run_probe_then_encode now carry the &dyn Engine handle + the per-engine wall_clock/no_progress bounds ; run_subprocess is LIVE since P4.32 wired the dispatch arms onto the §3.3.3 resolved path [Corrected by P4.32], while run_probe_then_encode stays dead until P6.10 — both exercised by the cfg(test) subprocess + probe suites. P4.9 adds the parse_probe Engine trait seam (default InternalError, registry.rs, overridden by the P6.10 ffprobe adapter) and the run_probe_then_encode two-step sequencing (spawn probe via run_confined -> parse_probe -> plan_encode -> the encode Invocation); run_probe_then_encode calls run_confined directly (it needs the &dyn Engine handle the per-invocation run_subprocess lane does not carry) and has NO production caller until P6.10 wires it through the conductor's Probe arm (with the P4.32 EngineProgram->path resolution + the concrete ffprobe engine), so it is dead in the production build — unlike run_subprocess, which P4.32 made live [Corrected by P4.32]; its cfg(test) synthetic-probe-engine suite exercises the whole sequence over a real subprocess, keeping the test build dead-code-clean. P4.18 adds the ConfinedRun.tier field (the §2.12.3 crate::platform::SpawnTier achieved-tier record) + its with_tier builder: crate::isolation::run_confined assembles the record and attaches it on every spawned arm, and the P4.18/P4.18.1 cfg(test) suites read it back, so like every sibling above it is exercised in the test build; P4.32 made the assembling run_confined a LIVE production root [Corrected by P4.32], while this field's only READERS remain those cfg(test) suites. The P4.56.1-authored §3.7.2 engines.lock SCHEMA (crate::engines::lock - EnginesLock/EngineRow/RowKind/Linkage/Acquisition/VerificationTool/FromSourceAnchor/LockViolation + the validate() contract), WIDENED at P4.28 by the (A′) ruling with PrebuiltCorroboration, the EngineRow cache-group accessors (resolved_cache_engine/resolved_cache_version/cache_key), the CacheGroupKey/CacheGroupEntry aliases and the CacheGroupMismatch/PrebuiltAnchorMismatch/InsufficientCorroboration/UnsafeCacheToken violation variants, is dead in the PRODUCTION build by design: it is a data contract whose readers arrive with their own boxes - the §3.4.4a runtime parse->map flow at P4.40 and the cargo xtask sbom merge at P4.56.2 - so nothing production-side opens the manifest yet, and the two P4.28 build scripts read the manifest from PYTHON rather than through this crate. Its cfg(test) fixture suite constructs and reads every field, keeping the test build dead-code-clean."
    )
)]

use std::ffi::OsString;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::ExitStatus;
use std::time::Duration;

use serde::Serialize;
use specta::Type;
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

use crate::detection::{
    classify_delimiter, classify_encoding, Delimiter, DelimiterClass, MAX_HEADER_WINDOW,
};
use crate::domain::{
    Availability, DroppedItem, FormatId, JobId, Target, TargetId, UserFacingFormat,
};
use crate::outcome::ConversionErrorKind;
use crate::pool::{
    EngineParallelism, LaneError, Pool, NATIVE_CSV_TSV_TIMEOUT, NO_PROGRESS_TIMEOUT,
    SUBPROCESS_WALL_CLOCK_DEFAULT, VIDEO_WALL_CLOCK, WATCHDOG_POLL_INTERVAL,
};

// The §3.2 registry seam file (§0.7: `engines/registry.rs` — "Engine trait + selection", P4.1). Re-exported
// so the logical tier-2 path `crate::engines::{Engine, PlanOutcome}` its consumers import is unchanged by
// the physical file split. [Build-Session-Entscheidung: P4.1]
mod registry;
pub use registry::{engine_registry, Engine, PlanOutcome};

// The §3.3.3 program-path resolution file (§0.7: tier-2 `engines/`, P4.32). Only its two BOOT-side items are
// re-exported — the §7.2.1 glue publishes the roots it resolved through the Tauri PathResolver; everything
// else is reached path-qualified from `dispatch` below, so the re-export surface stays exactly that seam.
// [Build-Session-Entscheidung: P4.32]
mod program;
pub use program::{init_program_roots, ProgramRoots};

// The §3.7.2 `engines.lock` build-manifest SCHEMA file (§0.7: tier-2 `engines/`, P4.56.1). Nothing is
// re-exported yet: the schema's consumers arrive with their own boxes — the §3.4.4a runtime parse→map
// flow (P4.40) and the `cargo xtask sbom` merge (P4.56.2) — and each will export exactly what it reads.
// [Build-Session-Entscheidung: P4.56.1]
mod lock;

/// The stable engine discriminant (§0.6 / §3.2) — used in logging / SBOM rows (§3.7), the §3.2.3
/// `(SourceFmt,TargetFmt) → EngineId` registry, the §0.9 pool's `HashMap<EngineId, bool>` serialised-flag
/// map, and the §7.2 `EngineHealth` presence-check. One variant per bundled engine; Ghostscript is NOT
/// shipped v1 (§3.1).
///
/// **Two variants are NON-TRAIT** (no `EngineProgram`, no §3.2.3 registry entry, no `trait Engine` impl) —
/// they exist as an `EngineId` ONLY for SBOM/NOTICE attribution (§3.7), the §7.2 `EngineHealth` presence
/// check, and (for `FFprobe`) the sidecar-path resolver:
/// - `ImageMagick` is a bundled DELEGATE inside the image-worker (libvips `magicksave`/`magickload` for
///   BMP+ICO, §3.5.5), NOT a registry-eligible engine: no `(source,target)` pair maps to it (BMP/ICO route
///   through `ImageCore` = the image-worker). Its presence here prevents a spurious `Engine` impl / row.
/// - `FFprobe` is the video two-phase PROBE binary (`binaries/ffprobe`, §3.3.1), spawned as the §3.5.1
///   probe sub-invocation OF the FFmpeg engine (the FFmpeg `trait Engine` impl owns the pair + returns the
///   ffprobe `Invocation`); its `EngineId` exists so the sidecar-path resolver can locate `binaries/ffprobe`
///   (distinct from `binaries/ffmpeg`) and for SBOM + the §7.2 presence-check.
///
/// [Build-Session-Entscheidung: P2.13] WIRE type — it rides `EngineStatus.id` inside the C12 `EngineHealth`
/// return (§7.2), so it derives `Serialize` + `Type`; OUTBOUND-ONLY (no command takes an `EngineId` arg —
/// C12 takes `{}`), so NO `Deserialize` (mirroring the outbound-only `crate::outcome`/`crate::orchestrator`
/// wire types). `Hash` because §0.9 keys a `HashMap<EngineId, bool>` on it (cf. `UserFacingFormat`, also a
/// registry key); `Copy` is free for a fieldless enum. Registration in `collect_types![]` is DEFERRED to
/// the §7.2 `EngineHealth` (C12) consumer, the established P2.2-P2.12 defer pattern.
///
/// [Derived-Assumption: P2.13 — the wire form is `rename_all = "lowercase"` (`ffmpeg`/`ffprobe`/
/// `libreoffice`/…), derived from the §3.2 `Engine::id()` doc examples ("ffmpeg", "libreoffice", "vips");
/// `camelCase` (the other §0.6 enums' rule) would mangle the FF-prefixed variants to `fFmpeg`/`fFprobe`, so
/// lowercase is both spec-faithful and clean for a stable discriminant.]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Type)]
#[serde(rename_all = "lowercase")]
pub enum EngineId {
    /// FFmpeg — the audio/video engine (§3.5.1); sidecar `binaries/ffmpeg`.
    FFmpeg,
    /// FFprobe — the §3.5.1 probe binary (`binaries/ffprobe`). NON-TRAIT (see above).
    FFprobe,
    /// LibreOffice headless — the office engine (§3.5.2); `serialised_only` (§0.9).
    LibreOffice,
    /// poppler — the PDF text/image engine (§3.5.3).
    Poppler,
    /// pandoc — the markup engine (§3.5.4).
    Pandoc,
    /// ImageMagick — NON-TRAIT delegate inside the image-worker (§3.5.5; see above).
    ImageMagick,
    /// The libvips image-worker (`convertia-imgworker`, §3.5.5) — the registry-eligible image engine.
    ImageCore,
    /// ConvertIA's own MIT in-core CSV/TSV engine (§3.5.6) — `InProcessNative`, no sidecar.
    NativeCsvTsv,
}

/// How an engine runs (§0.6) — mirrors §3.2's `EngineProgram` at the domain level. Every third-party engine
/// (FFmpeg / LibreOffice / poppler / pandoc / ImageMagick + the libvips image-worker) is a `Subprocess`;
/// ONLY ConvertIA's own MIT native CSV/TSV engine (§3.5.6) is `InProcessNative` — there is NO in-process
/// path for any third-party decoder of untrusted bytes (§2.12.4 absolute). The name `InProcessNative` is
/// identical to §3.2 `EngineProgram::InProcessNative` (one canonical name; the earlier `InCoreNative`
/// spelling is retired).
///
/// [Build-Session-Entscheidung: P2.13] INTERNAL (a field of the internal `EngineDescriptor`; never on the
/// wire) — `Debug, Clone, Copy, PartialEq, Eq` (`Copy`, fieldless), NO `serde`/`specta` (mirroring the
/// internal `crate::orchestrator` `Batch`/`ConversionJob`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EngineKind {
    /// Spawned as an isolated subprocess (§2.12) — every third-party engine.
    Subprocess,
    /// ConvertIA's own in-core MIT Rust engine (§3.5.6 native CSV/TSV) — no spawn, no third-party bytes.
    InProcessNative,
}

/// The §0.6 / §3.2 capability descriptor for one engine — NOT a process and NOT the §3.2 `trait Engine`
/// (the registry seam). The name is `EngineDescriptor` precisely to avoid colliding with that trait. The
/// §3.2 `Engine::descriptor()` returns it; its `serialised_only` is the concrete
/// `EngineId → serialised_only` data path §0.9 depends on. **[Corrected by P4.22]** — this sentence used to
/// say the §0.9 pool reads the flag "from a job's resolved `EngineId` BEFORE spawn"; §0.9 took its other
/// option (`[DECIDED — P4.22]` (a)), so the flag is read ONCE at registry-build time, where it allocates
/// that engine's dedicated single-permit lane, and the per-job read is of the LANE, not of this descriptor.
///
/// [Build-Session-Entscheidung: P2.13] INTERNAL (the registry/pool read it core-side; never on the wire) —
/// `Debug, Clone, PartialEq, Eq`, NOT `Copy` (the §0.6 struct convention, cf. `PreflightVerdict`/`Batch`),
/// even though every field is `Copy`; no `serde`/`specta`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EngineDescriptor {
    /// Which engine this describes (§0.6).
    pub id: EngineId,
    /// `true` for an engine the §0.9 pool must run one-at-a-time (LibreOffice headless) — the pool holds a
    /// dedicated single-permit semaphore for it (§0.9).
    pub serialised_only: bool,
    /// Whether the engine runs as a `Subprocess` or `InProcessNative` (§0.6 / §3.2).
    pub kind: EngineKind,
}

// ─── §3.2.2 engine-layer leaf types referenced by the `Engine` trait (defined here, §3.2 is owner) ──
// `Platform` is the SINGLE §3.2 leaf PULLED IN-PHASE to P2 (the rest — `Direction` / `EngineCapability` /
// `PatentDisposition`/`CodecPosture` / the `SourceFmt`/`TargetFmt` aliases — authored at P4.3 below, ahead
// of the P4.1 `Engine`-trait expansion that references them): the C11
// `AppInfo` contract embeds it (`AppInfo.platform: Platform`, §7.2.3 / P2.112), so it is authored here in
// `crate::engines` — its §3.2.2/§0.7 home, NOT the `crate::platform` OS-primitive shim (a false-friend
// name) — to keep the whole C1–C13 surface (and its G23 completeness gate P2.36) inside P2. From P4 the
// `Engine` trait's `capabilities(platform: Platform, …)` and the §3.4 patent disposition consume it; the
// dependency arrow runs Engine→Platform, so `Platform` has zero dependency on P4 and is freely authorable
// now (§3.2.2).

/// The running/target platform. Resolved at build/startup; drives both `capabilities()` and the §3.4
/// patent disposition (§3.2.2). One variant per shipped desktop OS — Windows / macOS / Linux (§1: one
/// artifact per platform; no mobile, web, or CLI build in v1).
///
/// [Build-Session-Entscheidung: P2.132] WIRE type — it rides `AppInfo.platform` into the C11 `get_app_info`
/// return (§7.2.3), so it derives `Serialize` + `Type`; it is exported into `bindings.ts` ONLY
/// TRANSITIVELY via that `AppInfo` embedder once C11 lands (P2.112/P2.34), with NO standalone
/// `collect_types![]` registration — the established defer-to-consumer pattern (`EngineId` via C12,
/// `ScanProgress`/`ConversionEvent` via their channels; `register_ipc_*_types` is only for the
/// consumer-less universal types). OUTBOUND-ONLY — no command TAKES a `Platform` arg (C11 takes `{}`), so
/// NO `Deserialize`, mirroring the outbound-only `EngineId`/`crate::orchestrator` wire types. `Copy` is free
/// for a fieldless enum and the §3.2.2 trait passes it BY VALUE (`capabilities(platform: Platform, …)`);
/// `PartialEq`/`Eq` for the §3.4 disposition branch + the wire-form test. NO `Hash` — nothing keys a map on
/// it (unlike `EngineId`, the §0.9 `HashMap<EngineId, bool>` key).
///
/// [Build-Session-Entscheidung: P2.132] WIRE FORM `camelCase` — the §0.6 wire default (`win`/`macOS`/
/// `linux`; 00-architecture §0.6 "camelCase on the wire") that `AppInfo` (its camelCase embedder) and every
/// §0.6/§7.2 DTO carry. NOT `EngineId`'s `lowercase` deviation — that existed ONLY to stop `camelCase`
/// mangling the FF-prefixed `FFmpeg`/`FFprobe` into `fFmpeg`/`fFprobe`; `Platform`'s variants have no such
/// hazard, so the clean §0.6 default applies (`MacOS` → `macOS`, the canonical Apple spelling).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum Platform {
    /// Windows — the Windows desktop build (§1).
    Win,
    /// macOS — the macOS desktop build (§1; the universal `lipo`-both-slices artifact, §6).
    MacOS,
    /// Linux — the Linux desktop build (§1).
    Linux,
}

impl Platform {
    /// The user-facing OS name that fills the §2.8.2 `PlatformUnavailable` `{platform}` slot — the plain
    /// name a person uses, never the `camelCase` wire form (`win` is a machine identifier). Exhaustive with
    /// no wildcard arm (G4/G14), so a fourth `Platform` fails to compile here. [Build-Session-Entscheidung: P4.33]
    #[must_use]
    pub fn display_name(self) -> &'static str {
        match self {
            Platform::Win => "Windows",
            Platform::MacOS => "macOS",
            Platform::Linux => "Linux",
        }
    }
}

/// Conversion direction of a capability cell (§3.2.2) — matches the §04 matrices' arrows: which way the
/// declaring engine can carry the cell's `(source, target)` pair on this platform.
///
/// [Build-Session-Entscheidung: P4.3] INTERNAL (a field of the internal [`EngineCapability`]; never on the
/// wire) — `Debug, Clone, Copy, PartialEq, Eq` (`Copy`, fieldless), no `serde`/`specta` (mirroring the
/// internal `EngineKind`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    /// The engine reads (decodes) the cell's source format (§3.2.2).
    Decode,
    /// The engine writes (encodes) the cell's target format (§3.2.2).
    Encode,
    /// The engine carries the cell both ways (§3.2.2).
    Both,
}

/// The build-time-resolved patent/ship posture per encumbered codec on THIS platform (§3.2.2 / §3.4).
/// `Available` = shipped & usable; `Unavailable` = honestly gapped — the only legitimate §3.2.3 `select()`
/// miss, surfaced as the §2.8 `PlatformUnavailable`. Built by the §3.4.4a `engines.lock` parse→map flow
/// (P4.40) BEFORE any `capabilities(platform, patents)` call and passed in — the single source of the
/// posture. Additional encumbered codecs join as fields as §3.4 evolves; a royalty-free codec defaults to
/// available and needs no field here (§3.2.2).
///
/// [Build-Session-Entscheidung: P4.3] INTERNAL (read by `capabilities()` / the §3.2.3 registry core-side;
/// never on the wire — the §5.2 disable/omit set rides `EngineHealth.unavailable_targets` as `TargetId`s) —
/// `Debug, Clone, PartialEq, Eq`, NOT `Copy` (the §0.6 struct convention, cf. [`EngineDescriptor`]), no
/// `serde`/`specta`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PatentDisposition {
    /// HEVC encode posture (the HEIC target) on this platform; decode is never gated (§3.4.4a).
    pub heic_hevc: CodecPosture,
    /// AAC encode posture on this platform (§3.4.4a).
    pub aac: CodecPosture,
    /// H.264 encode posture on this platform (§3.4.4a).
    pub h264: CodecPosture,
}

/// One encumbered codec's build-time ship posture on this platform (§3.2.2 / §3.4) — the value each
/// [`PatentDisposition`] field carries.
///
/// [Build-Session-Entscheidung: P4.3] INTERNAL, fieldless — `Debug, Clone, Copy, PartialEq, Eq`, no
/// `serde` (mirroring [`StdinPlan`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CodecPosture {
    /// Shipped & usable on this platform (§3.4).
    Available,
    /// Honestly gapped on this platform (§3.4) — the only legitimate `select()` → `None` (§2.8
    /// `PlatformUnavailable`).
    Unavailable,
}

/// One capability a registered engine declares for a `(source, target)` pair on a platform (§3.2.2) — the
/// row `capabilities(platform, patents)` returns and the §3.2.3 registry is built from. A NAMED struct — it
/// replaces the earlier bare `(SourceFmt, TargetFmt, Direction)` tuple so the registry/codegen surface is
/// unambiguous (§3.2.2).
///
/// [Build-Session-Entscheidung: P4.3] INTERNAL (the §3.2.3 registry reads it core-side; never on the wire)
/// — `Debug, Clone, PartialEq, Eq`, NOT `Copy` (the §0.6 struct convention, cf. [`EngineDescriptor`]), no
/// `serde`/`specta`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EngineCapability {
    /// The user-facing source format of the cell (§1.5 / the §04 matrices).
    pub source: SourceFmt,
    /// The user-facing target of the cell (§1.5).
    pub target: TargetFmt,
    /// Which way the engine carries the cell (§3.2.2).
    pub direction: Direction,
}

/// The §3.2.2 source-format vocabulary alias — the user-facing format set is §0.6-owned
/// ([`UserFacingFormat`]); the engine layer names it `SourceFmt` (§3.2.2). The alias references an
/// EXTERNAL (`crate::domain`) type, so it does not trip the P2.19 within-module forward-declared-alias
/// dead-code interaction. [Build-Session-Entscheidung: P4.3]
pub type SourceFmt = UserFacingFormat;

/// The §3.2.2 target vocabulary alias — the target set is §0.6-owned ([`TargetId`]); the engine layer
/// names it `TargetFmt` (§3.2.2). External-type alias like [`SourceFmt`]. [Build-Session-Entscheidung: P4.3]
pub type TargetFmt = TargetId;

/// **`AppInfo`** — the C11 `get_app_info` return (§7.2.3; §0.4.1 references it, §5.9 About screen displays
/// it). The in-bundle About payload: app version, CI build id, running platform, and the §3.7
/// third-party-licenses / NOTICE text. NO network — every field is gathered in-process by the C11 handler
/// (P2.34): `version` from `app.package_info()` / `CARGO_PKG_VERSION`, `build_id` from the §6 CI build id
/// (deterministic dev fallback; the producer is P2.98), `platform` from the §3.2.2 `Platform` leaf, and
/// `third_party_notice` from the bundled §3.7 THIRD-PARTY-LICENSES.txt resource.
///
/// [Build-Session-Entscheidung: P2.112] WIRE struct — the §0.6 outbound-wire convention shared by every
/// §0.6/§7.2 DTO: `#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]` + `#[serde(rename_all =
/// "camelCase")]` (cf. `PreflightVerdict`/`OutputPlanPreview`/`RunResult` in `crate::orchestrator`). NOT
/// `Copy` (it owns `String` fields). OUTBOUND-ONLY — C11 takes `{}` and no command takes an `AppInfo` arg,
/// so NO `Deserialize` (mirroring the outbound-only orchestrator result types). Registered into
/// `bindings.ts` TRANSITIVELY via the C11 return since P2.34 (the C11 handler), with NO standalone `collect_types![]` —
/// the defer-to-consumer pattern its `Platform` field also rides.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct AppInfo {
    /// The app semver version, e.g. `"1.0.0"` — `app.package_info().version` / `CARGO_PKG_VERSION` (§7.2.3).
    pub version: String,
    /// The §6 CI build identifier (deterministic dev fallback; producer P2.98) — wire key `buildId`.
    pub build_id: String,
    /// The running/target platform (§3.2.2) — rides as its own camelCase discriminant under wire key `platform`.
    pub platform: Platform,
    /// The bundled §3.7 THIRD-PARTY-LICENSES.txt contents for the §5.9 About screen — wire key `thirdPartyNotice`.
    pub third_party_notice: String,
}

/// The §6 CI build identifier for the §7.2.3 `AppInfo.build_id`, injected by `build.rs` as a `rustc-env`
/// (P2.98). Compile-time-guaranteed present (`env!`, never empty — §7.2.3 "neither field may silently ship
/// empty"): `<short-sha>-<run-id>` in a GitHub Actions build, the literal `"dev"` locally.
/// [Build-Session-Entscheidung: P2.98]
const BUILD_ID: &str = env!("CONVERTIA_BUILD_ID");

/// The bundled §3.7 third-party-licenses / NOTICE text for the §7.2.3 `AppInfo.third_party_notice`, embedded
/// at compile time from the canonical repo-root `THIRD-PARTY-LICENSES.txt`. [Build-Session-Entscheidung: P2.98]
/// `include_str!` (a compile-time embed IS "bundled", §7.2.3) of the §3.7/§6.3.2 GENERATED file — the release
/// step regenerates its CONTENTS from `engines.lock` + the SBOM, so C11 needs no code change when the
/// per-engine sections fill (P5-P7) / finalize (P10). **Ordering constraint:** because this is a compile-time
/// embed, the About/embedded copy is frozen at compile, so the release must ensure it matches the shipped §3.7
/// file — the constraint + its two fixes (assert embed == file in the §6.3.3 gate, or re-home the compile
/// after notice generation) are recorded on the owning release box P10.18. In P2 this is the committed
/// placeholder ("no bundled engines recorded yet" — the true state, no engines staged until P4+).
const THIRD_PARTY_NOTICE: &str = include_str!("../../../THIRD-PARTY-LICENSES.txt");

// [Build-Session-Entscheidung: P2.98] The running §3.2.2 platform, resolved from the compile target as a
// `const` per `cfg(target_os)` (§7.2.3; one artifact per OS, §1). A target outside the shipped three fails
// the build with a clear message, keeping the `Platform` enum and the buildable targets in lockstep.
#[cfg(target_os = "windows")]
const CURRENT_PLATFORM: Platform = Platform::Win;
#[cfg(target_os = "macos")]
const CURRENT_PLATFORM: Platform = Platform::MacOS;
#[cfg(target_os = "linux")]
const CURRENT_PLATFORM: Platform = Platform::Linux;
#[cfg(not(any(target_os = "windows", target_os = "macos", target_os = "linux")))]
compile_error!(
    "§1/§3.2.2: ConvertIA ships only Windows / macOS / Linux — no Platform for this target_os"
);

/// The running §3.2.2 `Platform` (§7.2.3), resolved from the compile target. [Build-Session-Entscheidung: P2.98]
pub fn current_platform() -> Platform {
    CURRENT_PLATFORM
}

impl AppInfo {
    /// Assemble the real C11 `get_app_info` payload (§7.2.3, P2.98) — every field gathered in-process /
    /// in-bundle, NO network (§2.11): `version` from the crate `CARGO_PKG_VERSION`; `build_id` from the
    /// `build.rs` §6 producer; `platform` from the running target; `third_party_notice` from the bundled §3.7
    /// notice. [Build-Session-Entscheidung: P2.98] `version` via `CARGO_PKG_VERSION` is identical to
    /// `app.package_info().version` — `tauri.conf.json` omits `version`, so Tauri inherits it from `Cargo.toml`,
    /// and §7.6.2 offers either; reading it here keeps C11 `AppHandle`-free, so `get_app_info` stays a pure,
    /// unit-testable command (this crate ships no `tauri::test` mock harness by decision).
    pub fn gather() -> Self {
        AppInfo {
            version: env!("CARGO_PKG_VERSION").to_owned(),
            build_id: BUILD_ID.to_owned(),
            platform: current_platform(),
            third_party_notice: THIRD_PARTY_NOTICE.to_owned(),
        }
    }
}

/// **`EngineStatus`** — one engine's row in the C12 `EngineHealth` return (§7.2.3; §0.4.1 C12 references
/// `EngineHealth`, which embeds `Vec<EngineStatus>`). The cached result of the §7.2.3 startup presence /
/// integrity / smoke probe for a single **registry-eligible** engine (FFmpeg, LibreOffice, Poppler, Pandoc,
/// ImageCore, NativeCsvTsv). The non-trait delegate/probe binaries get NO standalone row — `FFprobe` rolls
/// into `FFmpeg`, `ImageMagick` into `ImageCore` (§7.2.3); `NativeCsvTsv`'s row is SYNTHESIZED (always
/// available in-core), not produced by the presence loop. This box authors the TYPE; the startup probe that
/// POPULATES it (and the `EngineHealth` roll-up) is P4.
///
/// [Build-Session-Entscheidung: P2.110] WIRE struct — it rides `EngineHealth.engines` into the C12
/// `get_engine_health` return (§7.2.3), so it derives `Serialize` + `Type` (the no-`any` guarantee), with the
/// §0.6 `camelCase` wire default (`id`/`present`/`integrityOk`/`runnable`) shared by every §0.6/§7.2 DTO (cf.
/// `AppInfo`). NOT `Copy` — the §0.6 struct convention (cf. `EngineDescriptor`/`PreflightVerdict`: a §0.6
/// struct is not `Copy` even when every field is). OUTBOUND-ONLY — C12 takes `{}` and no command takes an
/// `EngineStatus` arg, so NO `Deserialize` (mirroring `AppInfo`/`EngineId`/the outbound orchestrator types).
/// Registration into `bindings.ts` is DEFERRED to the C12 `EngineHealth` consumer (P2.111/P2.113) — the
/// established P2.2-P2.12 defer-to-consumer pattern its `id: EngineId` field also rides; nothing CONSTRUCTS an
/// `EngineStatus` in production until the P4 startup probe, so it is dead in the production build until then
/// (the module-level dead-code expectation covers it).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct EngineStatus {
    /// Which engine this row describes (§0.6).
    pub id: EngineId,
    /// The engine binary resolved at its expected §3.3.1 path (the §7.2.3 out-of-band presence check).
    pub present: bool,
    /// The binary matched the build-time hash manifest (or the cheap warm size+magic check), §7.2.3 integrity
    /// — wire key `integrityOk`.
    pub integrity_ok: bool,
    /// The §7.2.3 smoke-probe result: `Some(true|false)` if the probe ran, `None` if it was skipped (the
    /// warm-launch fast path, or the macOS spawn deferred past the window). Wire: `true` / `false` / `null`.
    pub runnable: Option<bool>,
}

/// **`EngineHealth`** — the C12 `get_engine_health` return (§7.2.3; §0.4.1 C12 references it). The cached
/// result of the §7.2.3 startup presence / integrity / smoke probe over the whole engine set. It feeds §5.2
/// (disable / omit unavailable targets) and the §7.2.4 startup-fault surface: a missing / corrupt /
/// non-runnable **required** engine escalates to a §2.13 app-level fault (`EngineMissing` / `BundleDamaged`),
/// not a per-item failure. This box authors the TYPE; the startup probe that POPULATES it is P4.
///
/// [Build-Session-Entscheidung: P2.111] WIRE struct — the C12 return, so `Serialize` + `Type` (the no-`any`
/// guarantee) + the §0.6 `camelCase` wire default (`engines` / `unavailableTargets` / `allCriticalOk`) shared
/// by every §0.6/§7.2 DTO. NOT `Copy` (owns two `Vec`s). OUTBOUND-ONLY — C12 takes `{}` and no command takes
/// an `EngineHealth` arg, so NO `Deserialize` (mirroring `AppInfo`/`EngineStatus`/`EngineId`). Registration
/// into `bindings.ts` is DEFERRED to the C12 `get_engine_health` consumer (P2.113), which pulls the whole
/// graph (`EngineHealth` → `EngineStatus` → `EngineId`, + `TargetId`) into the export — the established
/// P2.2-P2.12 defer-to-consumer pattern; nothing CONSTRUCTS an `EngineHealth` in production until the P4
/// startup probe, so it is dead in the production build until then (the module-level dead-code expectation
/// covers it). It embeds `crate::domain::TargetId` (a tier-3 leaf) — a downward §0.7 tier-2 → tier-3 edge,
/// allowed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct EngineHealth {
    /// One `EngineStatus` per **registry-eligible** engine — FFmpeg, LibreOffice, Poppler, Pandoc, ImageCore,
    /// NativeCsvTsv (§7.2.3). Two §7.2.3 `[DECIDED]` shaping rules govern this vector (the §7.2.3 spec is the
    /// authoritative home; recorded here as the contract the P4 probe must honor):
    ///
    /// - **Non-trait roll-up (P2.111.1):** the non-trait delegate / probe binaries — `FFprobe` and
    ///   `ImageMagick` (§0.6) — get **NO** standalone row. Their presence/integrity (checked by the §7.2.3
    ///   out-of-band binary loop) is **rolled into the owning engine's** `EngineStatus`: `FFprobe` → `FFmpeg`
    ///   (a missing/corrupt `ffprobe` makes FFmpeg's `runnable = Some(false)`, since no video job can probe),
    ///   `ImageMagick` → `ImageCore` (a missing BMP delegate makes ImageCore's `runnable = Some(false)`,
    ///   §7.2.3). Their `EngineId`s appear only in the §3.7 SBOM/NOTICE layer + that binary loop.
    /// - **NativeCsvTsv synthesized (P2.111.2):** `NativeCsvTsv` is `InProcessNative` (§3.5.6) — **not** in
    ///   the §3.3.1 binary list, so the §7.2.3 presence/integrity loop produces no row for it. Its
    ///   `EngineStatus` is **SYNTHESIZED** `{ present: true, integrity_ok: true, runnable: Some(true) }`
    ///   (always-available-in-core, pure-Rust, nothing to verify) and **appended after** the loop, never
    ///   produced from it.
    pub engines: Vec<EngineStatus>,
    /// The §3.4 patent-gapped targets unavailable on THIS platform (→ `PlatformUnavailable`, §2.8) — the §5.2
    /// disable/omit set. Wire key `unavailableTargets`. Populated from the §3.4 disposition matrix by P4.
    pub unavailable_targets: Vec<TargetId>,
    /// Derived — `true` iff every **required** engine is present + runnable (§7.2.3). A `false` here is what
    /// the §7.2.4 startup sequence escalates to a §2.13 app-level fault. Wire key `allCriticalOk`.
    pub all_critical_ok: bool,
}

// ─── §3.2.2 plan-seam hull + §1.7 dispatch envelope/result + the dispatch (P3.4) ──
// The §1.7 `EngineInvocation` envelope transitively embeds the §3.2.2 `Invocation` (via `plan`), and the
// dispatch matches `Invocation.program` (reading `Invocation.progress` is the §1.11 concern P4.8 wires) — so
// P3.4 authors the whole transitive hull here at its §3.2.2/§1.7 literal shape (the P3.4 ↔ P4.2/P4.3/P4.6
// reconcile — CLOSED at P4.2: the five P3.4 types verified against §3.2.2 verbatim, zero residual delta).
// `ProbeOutput` (P4.2-authored, below) is the §3.2.1 two-phase probe leg — P4-only, referenced by neither the
// envelope nor P3.5's `plan()`. All hull types are core-INTERNAL (no `serde`/`specta`): the §1.9 FSM maps
// `InvocationResult` onto the wire `ErrorKind` at P3.46, the ONE conversion. [Build-Session-Entscheidung: P3.4]

/// How the Rust core locates the bundled program to run for one [`Invocation`] (§3.2.2). Engines are spawned
/// Rust-side (§3.3.3), never via the WebView shell. `InProcessNative` is the ONLY non-subprocess variant —
/// ConvertIA's own MIT in-core CSV/TSV engine (§3.5.6); there is NO in-process path for any decoder of
/// untrusted third-party bytes (§2.12.4 absolute). §3.2.2 has **no `Subprocess` variant** — that name is the
/// §0.6 [`EngineKind`] (above); the two subprocess-class programs are `Sidecar` + `ResourceBin`.
///
/// [Build-Session-Entscheidung: P3.4] INTERNAL (a field of the internal [`Invocation`], never on the wire) —
/// `Debug, Clone, PartialEq, Eq`; NOT `Copy` (`ResourceBin.rel: PathBuf` is not `Copy`); no `serde`/`specta`
/// (mirroring the internal `EngineKind`/`EngineDescriptor`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EngineProgram {
    /// An `externalBin` sidecar (§3.3.1) resolved beside the app exe via `current_exe().parent()` (§3.3.3) —
    /// FFmpeg / FFprobe + the libvips image-worker (a separate short-lived subprocess, §3.5.5). The `EngineId`
    /// resolves the bare `<name>[.exe]` Tauri strips the staged triple to at bundle time.
    Sidecar(EngineId),
    /// A binary inside a bundled resources tree (§3.3.1), e.g. LibreOffice `soffice` — `engine` identifies it,
    /// `rel` is its path relative to the resources root.
    ResourceBin { engine: EngineId, rel: PathBuf },
    /// ConvertIA's own MIT in-core Rust engine — native CSV/TSV ONLY (§3.5.6). No spawn, no third-party native
    /// code; the one `EngineKind::InProcessNative` program.
    InProcessNative(EngineId),
}

/// How the engine's stdin is supplied (§3.2.2 / §3.5) — pandoc sometimes reads source bytes on stdin.
/// [Build-Session-Entscheidung: P3.4] INTERNAL, fieldless — `Debug, Clone, Copy, PartialEq, Eq`, no `serde`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StdinPlan {
    /// The engine reads its input from a path argument (the common case).
    None,
    /// The core pipes the source bytes to the engine's stdin (§3.5).
    PipeBytes,
}

/// The per-invocation progress model (§3.2.2). Progress is a **per-invocation** property, NOT a per-engine
/// constant — the one video FFmpeg engine emits a `CoarseSpawnDone` probe `Invocation` and an
/// `FfmpegKeyValue` encode `Invocation` — so the §1.7 dispatch reads it from `Invocation.progress` and §1.11
/// normalises it (no `progress_model()` trait method).
///
/// [Build-Session-Entscheidung: P3.4] INTERNAL — `Debug, Clone, Copy, PartialEq, Eq` (every variant is
/// `Copy`), no `serde`. The per-variant stdout/stderr-handling dispatch landed at P4.8
/// ([`ProgressModel::progress_fraction`] plus the `crate::isolation::run_confined` re-cut); P3's live value is
/// `InProcessFraction` (the native CSV/TSV self-reported fraction, §3.5.6, wired P3.43).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProgressModel {
    /// FFmpeg `-progress` key=value stream; the denominator is the ffprobe `duration_us` (video.md).
    FfmpegKeyValue { duration_us: u64 },
    /// The image-worker marshals libvips' eval-progress callback to stdout `progress=<0..100>` key=value lines
    /// across the worker's process boundary (§3.5.5), parsed by the §1.7 same line reader as `FfmpegKeyValue`.
    VipsStdout,
    /// LibreOffice / pandoc / poppler (and the video PROBE sub-invocation): 0% → spin → 100%, no streamed
    /// fraction — §1.7 dispatches it through the coarse spawn→done path, never the line reader.
    CoarseSpawnDone,
    /// The one in-process engine (`EngineProgram::InProcessNative`, the native CSV/TSV transform, §3.5.6): no
    /// stdout to line-read — it self-reports a real `bytes_processed / source_size` fraction per N-KB chunk
    /// (§1.11) over an in-process `mpsc::Sender<f32>` (the §1.7 `InProcessNative` sub-case, wired P3.43).
    InProcessFraction,
}

impl ProgressModel {
    /// §1.7/§1.11 progress-line parse (P4.8) — map ONE `key=value` stdout line from a **streaming** subprocess
    /// model into a clamped `0.0..=1.0` fraction, or `None` for a non-progress / unparseable line. The two
    /// streaming models share the **identical** cross-process `key=value` wire (§1.11 / §3.5.5), so the §1.7
    /// SAME line reader parses both:
    ///
    /// - [`ProgressModel::FfmpegKeyValue`] — FFmpeg `-progress pipe:1 -nostats` (§3.5.1): `out_time_us=<µs>`
    ///   over the ffprobe `duration_us` denominator (NOT `total_size`, which is an output byte count, §1.11);
    ///   `progress=end` → `1.0`. A `duration_us` of `0` (unknown duration) yields `None`, never a div-by-zero.
    /// - [`ProgressModel::VipsStdout`] — the image-worker's marshalled libvips eval-progress (§3.5.5):
    ///   `progress=<0..100>` → `n / 100`; `progress=end` → `1.0`.
    ///
    /// [`ProgressModel::CoarseSpawnDone`] (the ffprobe probe / LibreOffice·pandoc·poppler coarse path) and
    /// [`ProgressModel::InProcessFraction`] (the in-core native CSV/TSV engine, which self-reports over an
    /// mpsc channel with NO stdout line reader — §1.7 InProcessNative sub-case) never line-parse → always
    /// `None`. Pure + no-panic (`?` / `parse().ok()` / `clamp`, never an index/unwrap). [Build-Session-Entscheidung: P4.8]
    pub(crate) fn progress_fraction(&self, line: &str) -> Option<f32> {
        let (key, value) = line.split_once('=')?;
        let (key, value) = (key.trim(), value.trim());
        match self {
            ProgressModel::FfmpegKeyValue { duration_us } => match key {
                "out_time_us" => {
                    if *duration_us == 0 {
                        // Unknown / not-yet-known duration — no honest fraction (§1.11 reads `Spawning` until
                        // the first real tick); never a division by zero.
                        return None;
                    }
                    let elapsed_us: u64 = value.parse().ok()?;
                    Some(fraction_of(elapsed_us, *duration_us))
                }
                "progress" if value == "end" => Some(1.0),
                _ => None,
            },
            ProgressModel::VipsStdout => {
                if key != "progress" {
                    return None;
                }
                if value == "end" {
                    return Some(1.0);
                }
                let percent: u32 = value.parse().ok()?;
                Some(fraction_of(u64::from(percent.min(100)), 100))
            }
            ProgressModel::CoarseSpawnDone | ProgressModel::InProcessFraction => None,
        }
    }
}

/// A `numer / denom` progress ratio clamped into `0.0..=1.0` as `f32` (P4.8). `denom` is a caller-guaranteed
/// non-zero positive (the `progress_fraction` arms check it), so this is a total, no-panic computation — the
/// `f64` intermediate keeps the ratio precise for large `duration_us` before the final clamp. [Build-Session-Entscheidung: P4.8]
fn fraction_of(numer: u64, denom: u64) -> f32 {
    let ratio = numer as f64 / denom as f64;
    ratio.clamp(0.0, 1.0) as f32
}

/// The §3.2.2 publish-temp the engine writes its output to — `tempfile::TempPath` (a path whose file is
/// deleted on drop, matching the §2.1 "path deleted on drop / never a placeholder" semantics). Picked by
/// `crate::run` inside the destination volume (§2.14.4) and owned by the §1.7 invocation; the §2.1 atomic
/// publish consumes it on item success, so drop is a no-op then. [Build-Session-Entscheidung: P3.4] the §3.2.2
/// named type — this box promotes `tempfile` dev→prod for it (already in `Cargo.lock`, no new package).
pub type TempPath = tempfile::TempPath;

/// The fully-constructed plan for one engine invocation (§3.2.2) — argv / cwd / env / stdin / progress-model /
/// output-temp, the single source of the spawn's shape. Built PURE by `Engine::plan()` (§3.2.2, P3.5), then
/// submitted to the §1.7 lifecycle wrapped in an [`EngineInvocation`]; §3.5 constructs `args`/`env` inside
/// `crate::isolation`. **`out_tmp` is populated by §1.7 at spawn time, never by `plan()`** (the 2026-07-07
/// plan-seam ruling): `Engine::plan()`/`plan_encode()` are Pure and construct the struct with `out_tmp: None`,
/// borrowing the temp only to embed its path in argv; §1.7 — the temp's owner (the §3.2.2 `TempPath`
/// lifecycle) — populates `out_tmp = Some(temp)` on the ENCODE invocation after the call returns. So the
/// SPAWN-TIME shape is `Some` for every encode (the §2.1 publish artifact) and `None` for a read-only
/// sub-invocation with no publish artifact — the video PROBE (`ffprobe`, §3.2.1), which stays `None` for its
/// whole leg; §1.7 atomic-publishes ONLY when `out_tmp.is_some()`.
///
/// [Build-Session-Entscheidung: P3.4] INTERNAL — no `serde`/`specta` (argv / env / a live `TempPath` are
/// core-only, never on the wire). Derives only `Debug`: `out_tmp` holds a `tempfile::TempPath`, which is
/// neither `Clone` nor `PartialEq` (it owns a unique on-disk temp deleted on drop — cloning/comparing it would
/// be wrong), so `Invocation` is moved, never cloned (the `crate::pool::Pool` precedent).
#[derive(Debug)]
pub struct Invocation {
    /// The resolved bundled program to run (§3.2.2).
    pub program: EngineProgram,
    /// The fully-constructed argument vector (§3.5), built inside `crate::isolation`.
    pub args: Vec<OsString>,
    /// The working directory — a per-run scratch dir (§2.14), or `None` to inherit.
    pub cwd: Option<PathBuf>,
    /// The isolated / minimal environment (§3.5 / §2.12) — never the inherited parent env.
    pub env: Vec<(OsString, OsString)>,
    /// How stdin is supplied (§3.5).
    pub stdin: StdinPlan,
    /// The per-invocation progress model (§1.11) the §1.7 dispatch reads.
    pub progress: ProgressModel,
    /// The publish-temp the engine writes to. **Constructed `None` at plan time and populated `Some(temp)` by
    /// §1.7 at spawn time** (the temp's owner; the 2026-07-07 plan-seam ruling) — so the spawn-time shape is
    /// `Some` for an encode, `None` for the read-only probe (§3.2.2); the §2.1 atomic publish consumes it on
    /// item success (drop is a no-op then). Typed with the §3.2.2 `TempPath` alias (= `tempfile::TempPath`) —
    /// the alias references an EXTERNAL type, so it does not trip the P2.19 within-module forward-declared-alias
    /// dead-code interaction.
    pub out_tmp: Option<TempPath>,
}

/// A PURE planning error (§3.2.2, no I/O): `Engine::plan()`/`plan_encode()` cannot build an [`Invocation`] for
/// this job (e.g. an option value out of range). The §1.7 lifecycle maps `kind` (a §2.8 [`ConversionErrorKind`],
/// typically `InternalError`/`UnsupportedPair`) onto the per-item outcome; distinct from a runtime failure.
///
/// [Build-Session-Entscheidung: P3.4] INTERNAL — `Debug, Clone, PartialEq, Eq`; NOT `Copy` (owns a `String`);
/// no `serde` (never on the wire — `kind` is projected onto the wire `ErrorKind` at the §1.9 boundary).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlanError {
    /// The §2.8.1 taxonomy kind this planning failure maps to (§3.2.2).
    pub kind: ConversionErrorKind,
    /// A short internal detail for the §7.5 log — NEVER surfaced raw to the user (SSOT *no stack traces*).
    pub detail: String,
}

/// The parsed result of a probe sub-invocation (§3.2.2, the §3.2.1 two-phase contract), produced by §1.7 via
/// the engine's [`Engine::parse_probe`] seam (registry.rs) from the buffered probe stdout and handed to
/// [`Engine::plan_encode`] (registry.rs) to finalise the encode
/// [`Invocation`]. Engine-layer-internal, like [`Invocation`]. `duration_us` becomes the
/// [`ProgressModel::FfmpegKeyValue`] denominator for the encode — PROVIDED here, never mutated onto a
/// pre-probe struct (§3.2.1's "no placeholder-then-mutate"). Video FFmpeg is the only v1 probe-requiring
/// engine; the shape is FFmpeg-shaped but the contract is generic.
///
/// [Build-Session-Entscheidung: P4.2] INTERNAL — `Debug, Clone, PartialEq, Eq`; NOT `Copy` (owns a `Vec`);
/// no `serde`/`specta` (never on the wire — it lives entirely between §1.7's probe parse and `plan_encode`),
/// mirroring the sibling [`PlanError`] derive set.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProbeOutput {
    /// Total media duration in microseconds — the §1.11 progress denominator (§3.2.2).
    pub duration_us: u64,
    /// The stream codecs — feeds the video.md remux-vs-reencode decision (§3.2.2).
    pub inner_codecs: Vec<String>,
    /// Display rotation in degrees, where flagged — feeds auto-orient (§3.2.2); `None` when unflagged.
    pub rotation_deg: Option<i32>,
    /// Flagged-interlaced — feeds the video.md deinterlace default (§3.2.2); `None` when unflagged.
    pub interlaced: Option<bool>,
}

// `PlanOutcome` — the §3.2.1 two-shape `plan()` return — lives in `engines/registry.rs` beside the trait it
// is authored with (moved at P4.1, the §0.7 file split; re-exported above, so `crate::engines::PlanOutcome`
// is unchanged for its §1.7/§1.9 consumers).

/// The §1.7 dispatch ENVELOPE — NOT a second plan type. It wraps `(JobId, EngineId, Invocation,
/// CancellationToken)` and adds nothing the §3.2.2 [`Invocation`] already carries (no argv/cwd/env
/// re-declaration): the §1.7 lifecycle submits it to the §0.9 pool, dispatches on `plan.program`, and honours
/// `cancel` for the §1.7 group-kill / cooperative cancel.
///
/// [Build-Session-Entscheidung: P3.4] SOLE author of this §1.7 type (the P3.4 ↔ P4.6 reconcile; P4.6 is the
/// P4-side reconcile seat). INTERNAL — no `serde`; derives only `Debug` (embeds the `Debug`-only [`Invocation`]
/// + a `CancellationToken`, which is not `PartialEq`).
#[derive(Debug)]
pub struct EngineInvocation {
    /// The job this invocation runs (§0.6 `JobId` == the item's `ItemId`).
    pub job: JobId,
    /// The engine resolved for the job's pair (§3.2.3) — the §0.6 stable discriminant.
    pub engine: EngineId,
    /// The §3.2.2 plan artifact (program / args / cwd / env / stdin / progress / out_tmp).
    pub plan: Invocation,
    /// The §0.4.4 cancellation handle — tripped by C7 `cancel_run` (a cheap `Arc`-backed clone of the run's token).
    pub cancel: CancellationToken,
}

/// The terminal result of one §1.7 invocation (§1.7). `Failed` carries the Rust-internal §2.8
/// [`ConversionErrorKind`]; the orchestrator (`crate::orchestrator`, §0.7) maps it to the wire `ErrorKind` via
/// `ErrorKind::from(kind)` at the §1.9 Running→Failed transition (the identity under the §2.8.2 option-1
/// alias) and again at the §0.4.3 IPC boundary — one conversion.
///
/// [Build-Session-Entscheidung: P3.4] SOLE author of this §1.7 type. INTERNAL — no `serde`; `Debug, PartialEq,
/// Eq` (the caller matches/maps it, never clones — the `crate::pool::LaneError` precedent); `Succeeded` /
/// `Cancelled` are unit variants.
#[derive(Debug, PartialEq, Eq)]
pub enum InvocationResult {
    /// The invocation exited cleanly and its output verified (§1.7).
    Succeeded,
    /// The invocation failed — the §2.8 kind (spawn error / nonzero exit / hang / internal fault).
    Failed(ConversionErrorKind),
    /// The invocation was cancelled (user cancel → §1.7 group-kill / cooperative cancel).
    Cancelled,
}

/// The full captured outcome of one confined subprocess run (P4.8) — the terminal [`InvocationResult`] plus
/// the child's captured `stdout` / `stderr` bytes the §1.7 lane's downstream steps consume. Produced by the
/// sole spawn site [`crate::isolation::run_confined`]; [`run_subprocess`] returns only `.result` today, and
/// the two buffers become live seams at their consumer boxes:
///
/// - **`stdout`** holds the whole **buffered** stdout of a [`ProgressModel::CoarseSpawnDone`] invocation — the
///   ffprobe single-JSON blob the **P4.9** probe→`ProbeOutput` parse reads (§3.2.1). For a **line-read**
///   streaming model ([`ProgressModel::FfmpegKeyValue`] / [`ProgressModel::VipsStdout`]) it is **empty**: each
///   line was consumed into the `on_progress` sink as a fraction and never buffered (a line reader would
///   fragment a JSON blob, so the two paths are mutually exclusive, §1.7).
/// - **`stderr`** is captured **in full** for every subprocess model — consumed by the **P4.12** exit≠0 →
///   §3.5 `classify_failure` routing, the §7.5 verbose/diagnostic echo, and the §2.13 classify-into-§2.8 (§1.7).
/// - **`exit`** carries the child's raw [`ExitStatus`] on the completed-wait arm (`Some` on a real engine exit —
///   clean OR non-zero; `None` on a mis-built plan / spawn error / reap failure / user cancel, where no engine
///   exit was observed). The **P4.12** classify routing needs the real `ExitStatus` for the §3.5
///   `classify_failure(exit, stderr)` seam — `run_confined` stays the *pure confinement primitive* (it computes
///   only the pre-classification `EngineCrash` floor over `status.success()`) and hands the raw status OUT here
///   so `run_subprocess` (which carries the `&dyn Engine`) refines the floor into the precise §2.8 kind. A
///   `Some(non-success)` status is exactly the input the per-engine §3.5 classifier keys on.
///
/// [Build-Session-Entscheidung: P4.8] INTERNAL — no `serde`; `Debug` only (the buffers are moved to their
/// consumers, never compared/cloned; `ExitStatus` is `Copy`+`Debug`). Homed in the §1.7 invocation cluster
/// beside [`InvocationResult`] because its consumers (P4.9 probe-parse, P4.12 classify) are the engines-side
/// §1.7 lane; `crate::isolation` constructs + returns it exactly as it already returns [`InvocationResult`].
#[derive(Debug)]
pub struct ConfinedRun {
    /// The terminal §1.7 result (`Succeeded` / `Failed(kind)` / `Cancelled`).
    pub result: InvocationResult,
    /// The buffered stdout of a `CoarseSpawnDone` invocation (the P4.9 probe JSON); empty for a line-read model.
    pub stdout: Vec<u8>,
    /// The child's stderr captured in full (the P4.12 exit-classification / §7.5 echo / §2.13 classify input).
    pub stderr: Vec<u8>,
    /// The child's raw exit status on a completed wait (`Some` = the engine ran and exited, clean or non-zero;
    /// `None` = no engine exit was observed — mis-built plan / spawn error / reap fault / user cancel). The
    /// P4.12 exit-classification input for the §3.5 `classify_failure(exit, stderr)` seam.
    pub exit: Option<ExitStatus>,
    /// The §2.12.3 achieved privilege-drop tier of THIS spawn (**P4.18**) — the per-leg record
    /// [`crate::platform::SpawnTier`] the G64 `privilege-drop-coverage.toml` row is the durable projection
    /// of, and the value the P4.18.1 per-spawn tier-APPLIED regression asserts. `Some` on every arm
    /// [`crate::isolation::run_confined`] itself returns after spawning a child — clean exit, crash exit,
    /// reap fault, user cancel — since the tier applies at spawn time and is therefore observable on all of
    /// them. `None` in exactly two shapes: the PRE-spawn arms (a mis-built plan, a spawn error) where no
    /// child ever existed to confine, and the WATCHDOG-HANG arm — where a child very much did exist and was
    /// confined, but [`bounded_confined_run`] reaps by DROPPING the pinned `run_confined` future, which
    /// discards the record along with it and synthesises [`ConfinedRun::hung`] in its place. That second
    /// shape is a real (small) hole in the record's coverage of hung decoders, stated here rather than
    /// papered over: closing it would mean publishing the tier out of the run before the drop, which is a
    /// change to the watchdog's shape, not to this box's record.
    ///
    /// This is the shaping choice `crate::isolation`'s P3.2 contract map and `crate::platform`'s
    /// `LegOutcome` doc both left to P4.18 to make WITH its real consumer: the tier surfaces as the
    /// spawn's OWN per-leg outcome rather than as a global discriminant, because the legs degrade per
    /// spawn (a destination on a FAT/exFAT stick degrades Leg A for that item and no other) — a
    /// process-wide value could not express that.
    pub tier: Option<crate::platform::SpawnTier>,
}

impl ConfinedRun {
    /// A pre-spawn / reap-fault outcome carrying just the §1.7 result and no captured streams / no observed exit
    /// (P4.8) — the mis-built-plan / spawn-error / internal-fault arms of [`crate::isolation::run_confined`].
    pub(crate) fn failed(kind: ConversionErrorKind) -> Self {
        ConfinedRun {
            result: InvocationResult::Failed(kind),
            stdout: Vec::new(),
            stderr: Vec::new(),
            exit: None,
            tier: None,
        }
    }

    /// A user-cancel outcome — the partial output is discarded by the §1.7 caller (§3.2.2), so no streams and no
    /// observed exit are surfaced (P4.8; the engine was group-killed, not waited to completion).
    pub(crate) fn cancelled() -> Self {
        ConfinedRun {
            result: InvocationResult::Cancelled,
            stdout: Vec::new(),
            stderr: Vec::new(),
            exit: None,
            tier: None,
        }
    }

    /// A §1.7 no-progress / wall-clock watchdog HANG outcome (P4.12) — the confined run exceeded its §0.9 bound
    /// and was abandoned by [`bounded_confined_run`] (its future dropped → `GroupKillGuard::Drop` group-killed
    /// the tree); no streams / no observed exit are surfaced. Distinct from [`ConfinedRun::failed`] (a pre-spawn
    /// / reap fault): a hang is the watchdog's OWN verdict, `Failed(EngineHang)` (§2.8). `classify_exit` passes
    /// it through unchanged (`exit` is `None`, so it is never routed to `classify_failure`).
    pub(crate) fn hung() -> Self {
        ConfinedRun {
            result: InvocationResult::Failed(ConversionErrorKind::EngineHang),
            stdout: Vec::new(),
            stderr: Vec::new(),
            exit: None,
            tier: None,
        }
    }

    /// Attach the §2.12.3 achieved-tier record of the spawn that produced this outcome (**P4.18**).
    /// A builder rather than a fourth constructor parameter: the three constructors above are also used on
    /// the PRE-spawn arms, where there is no tier to attach, so the tier is added exactly on the arms that
    /// really spawned a child — `run_confined` reads its per-leg verdicts once, right after the spawn, and
    /// threads the same record onto whichever arm the invocation ends on.
    /// [Build-Session-Entscheidung: P4.18]
    pub(crate) fn with_tier(mut self, tier: crate::platform::SpawnTier) -> Self {
        self.tier = Some(tier);
        self
    }
}

/// The §1.7 dispatch — routes an [`EngineInvocation`] to its execution lane by `Invocation.program` and
/// returns the [`InvocationResult`]. The exhaustive match over [`EngineProgram`] is deny-gated (no `_ =>`
/// catch-all — the `clippy::wildcard_enum_match_arm` deny at the crate root, G4/G14/G29) so a future engine
/// program cannot be silently dropped.
///
/// **`on_progress`** is §1.7's per-fraction sink: the dispatch forwards every self-reported/parsed progress
/// fraction to it (P3.43 wires the `InProcessNative` lane's self-report; the subprocess lanes feed the same
/// sink from the §1.7 per-`ProgressModel` line-reader in `crate::isolation::run_confined`, P4.8 — the P4.32
/// program-path resolution wires their arms to [`run_subprocess`]). It is a plain `f32` callback so `crate::engines` (a §0.7
/// tier-2 module) names **no** orchestrator-homed type: the tier-1 caller (the P3.46 conductor) supplies the
/// closure that wraps each fraction into the §0.4.2 `ItemProgress { runId, itemId, fraction, stage }` and
/// sends it over the channel — the fraction is §1.7's, the wire tick is the conductor's. `+ Send + 'static` so
/// §1.7 can move the sink into the concurrent progress-forwarding task (and the conductor can drive dispatch
/// on a spawned per-item task).
///
/// **Lane state.** The `InProcessNative` lane is authored from P3.43: it runs the §3.5.6 native
/// CSV/TSV transform on `crate::pool::run_in_core` and forwards its self-reported fraction (P3.44 adds the
/// cooperative cancel, P3.45 the wall-clock timeout). It is LIVE since P3.48 made `dispatch` a live root on
/// the C6 path; before that it was dead in the production build, because a `pub fn` in a private module of a
/// bin crate is not itself a root and rustc does not propagate liveness to a dead fn's callees — which is
/// also why the whole chain went live as one unit. [Corrected by P4.23]: this paragraph still read "stays
/// dead … until the P3.46 conductor" in the present tense. The subprocess lanes are
/// unreachable-by-construction (the §3.2.3 registry landed at P4.4, but no SUBPROCESS engine is registered —
/// those are staged in P5–P7; [Corrected by P4.23], which read "the registry + engines land at P4.4").
/// [Corrected by P4.32] They are no longer UNWIRED: P4.32 routes both arms through
/// `crate::isolation::run_confined` (via [`run_subprocess`]) on the §3.3.3 resolved path, so the honest
/// `InvocationResult::Failed(InternalError)` seam (§2.13, the P2.25 unreachable-outcome precedent) now
/// covers the resolution MISSES on that wired path rather than the absence of wiring — the arms stay
/// unreachable at RUNTIME only until P5–P7 register the first subprocess engine.
/// [Build-Session-Entscheidung: P3.4]
///
/// **`parallelism`** is the job's §0.9 engine-table row (P4.21), resolved by the tier-1 caller from the
/// selected engine's `Engine::parallelism(item, target)` and handed down here because dispatch is where a
/// pool slot is taken. It is a per-JOB value, not a per-invocation one: the §3.2.1 two-step probe+encode
/// runs inside ONE slot, so both sub-invocations are governed by the single row the job declared (see
/// `Engine::parallelism` for the full argument). Every lane below acquires by it — the `InProcessNative`
/// lane today, and the P4.32 subprocess arms when they call [`crate::pool::Pool::run_subprocess`].
/// [Build-Session-Entscheidung: P4.21]
pub async fn dispatch(
    invocation: &EngineInvocation,
    pool: &Pool,
    parallelism: EngineParallelism,
    on_progress: impl Fn(f32) + Send + 'static,
) -> InvocationResult {
    // §1.10 (P4.20): a NEW item waits here for memory headroom — BEFORE either lane's §1.7 wall-clock
    // timeout starts, so the throttle is never spent out of the engine's own budget (a pause inside a timed
    // lane could turn a slow-but-progressing conversion into `Failed(EngineHang)`, which §2.12.3's
    // never-break floor forbids). §1.10 pauses DISPATCH of new items; items already running are untouched,
    // which holds by placement: this is the dispatch entry. The pause is CEILED (`MEMORY_PAUSE_MAX`) and an
    // unreadable memory probe imposes none at all.
    //
    // The wait is CANCEL-AWARE (§1.7 cancel ordering / §7.3.3 quit = cancel + exit): C7 `cancel_run` trips
    // the job token but does NOT abort the run task, so a pause that watched only the clock would swallow a
    // user's cancel — and a quit — for up to the whole ceiling, on exactly the low-memory host where the
    // stall is already unexplained. Selecting on the token makes cancel immediate, and the item is terminal
    // `Cancelled` rather than started: nothing ran, so there is no partial to discard (§1.9/§2.1).
    // [Build-Session-Entscheidung: P4.20]
    // `biased` is load-bearing, not a style choice: `select!` picks a RANDOM ready arm by default, so with
    // an already-cancelled token AND immediately-available headroom the cancel arm would win about half the
    // time and terminate an item that never needed to pause — changing (non-deterministically) the
    // pre-existing §1.9 cancel semantics, where the conductor's stop-dequeue and the transform's
    // cooperative chunk-boundary poll decide. Biased ordering polls the gate FIRST: when no pause is due it
    // completes on that first poll and wins outright, so this arm can only fire while genuinely paused.
    tokio::select! {
        biased;
        () = pool.await_dispatch_headroom() => {}
        () = invocation.cancel.cancelled() => return InvocationResult::Cancelled,
    }
    match &invocation.plan.program {
        // The one walking-skeleton lane — the native CSV/TSV engine (§3.5.6): run its transform on the §0.9
        // in-core permit lane, forward its self-reported fraction (P3.43), cooperatively poll the job's
        // cancellation token at each chunk boundary (P3.44), and bound it by the §0.9 native wall-clock timeout
        // (P3.45). [Build-Session-Entscheidung: P3.43]
        EngineProgram::InProcessNative(_) => {
            run_native_csv_tsv(
                &invocation.plan,
                &invocation.cancel,
                pool,
                parallelism,
                on_progress,
                NATIVE_CSV_TSV_TIMEOUT,
            )
            .await
        }
        // The §1.7 SUBPROCESS lanes (P4.32): resolve the §3.2.2 program to its absolute §3.3.3 path, hand
        // that path to the [`run_subprocess`] lane, and wrap the whole run in `pool.run_subprocess(
        // parallelism, …)` — where this job's §0.9 row (P4.21) buys the permit for a spawned engine. This
        // wiring is what makes the whole §1.7 subprocess chain (run_subprocess → bounded_confined_run →
        // crate::isolation::run_confined) reachable from a live root; it stays unreachable at RUNTIME until
        // P5–P7 register the first subprocess engine (the §3.2.3 registry holds only the native one today).
        //
        // Every fallible edge fails THIS ITEM, never the app: an app-level `EngineMissing`/`BundleDamaged`
        // is the §7.2.3 STARTUP probe's verdict and explicitly NOT a per-item conversion row (§2.8.2), so a
        // missing roots publication, an unresolvable program or an unregistered engine is the honest §2.8
        // `InternalError` seam (§2.13, P2.25) — never a panic on this in-core path.
        // [Build-Session-Entscheidung: P4.32]
        EngineProgram::Sidecar(_) | EngineProgram::ResourceBin { .. } => {
            let Ok(roots) = program::program_roots() else {
                return InvocationResult::Failed(ConversionErrorKind::InternalError);
            };
            let Some((engine, path)) = subprocess_target(invocation, roots) else {
                return InvocationResult::Failed(ConversionErrorKind::InternalError);
            };
            let wall_clock = subprocess_wall_clock(parallelism);
            match pool
                .run_subprocess(
                    parallelism,
                    run_subprocess(
                        engine,
                        invocation,
                        &path,
                        on_progress,
                        wall_clock,
                        NO_PROGRESS_TIMEOUT,
                    ),
                )
                .await
            {
                Ok(result) => result,
                // A closed pool fails this ONE item, exactly as the native lane's `LaneError` mapping does.
                Err(_closed) => InvocationResult::Failed(ConversionErrorKind::InternalError),
            }
        }
    }
}

/// The two things `dispatch`'s subprocess arms need before they can run a job: the §3.2.3 engine handle
/// (the §3.5 `classify_failure` classifier is per-engine) and the §3.3.3 absolute program path. `None` if
/// either is unavailable — each is a per-item §2.8 `InternalError` at the call site, never an app-level
/// fault (§2.8.2).
///
/// **This is the ENCODE lane's helper, and the agreement guard is why that scoping is load-bearing.** For
/// an encode the `EngineProgram`'s own `EngineId` must AGREE with `EngineInvocation.engine`: §3.2.3
/// resolves the program and the engine from ONE `select()`, so a disagreement is an internal defect — one
/// engine's binary run under another's `classify_failure` and §0.9 row — refused here rather than trusted.
///
/// That is NOT a universal, and the §3.2.1 PROBE step is the sanctioned counter-example: `Sidecar(EngineId)`
/// names a **binary** — which is the whole reason `FFprobe` is an `EngineId` at all — while
/// `ResourceBin { engine, .. }` names an **engine**. §3.2.1 `[DECIDED]` has the FFmpeg engine's probe
/// `Invocation` carry `program: EngineProgram::Sidecar(EngineId::FFprobe)` ("distinct from
/// `binaries/ffmpeg`") under FFmpeg's own classifier — a deliberate mismatch this guard would refuse. It
/// never arrives here: [`run_probe_then_encode`] takes its `probe_program: &Path` from ITS caller. **P6.10,
/// which wires that leg, must resolve the probe path with `program::resolve_program` directly and NOT
/// through this helper.** [Build-Session-Entscheidung: P4.32 — raised by the dual review]
///
/// Extracted from the arm so both misses are unit-testable with EXPLICIT roots: the arm itself reads the
/// process-wide `PROGRAM_ROOTS`, whose publish state is test-order-dependent, and it cannot run to
/// completion until P5–P7 register a subprocess engine. [Build-Session-Entscheidung: P4.32]
fn subprocess_target(
    invocation: &EngineInvocation,
    roots: &program::ProgramRoots,
) -> Option<(&'static dyn Engine, PathBuf)> {
    let named = match &invocation.plan.program {
        // The `InProcessNative` arm is unreachable from the ONLY caller (dispatch routes it to the
        // native lane one arm earlier); it is here for G4/G14 exhaustiveness, not as a supported route.
        EngineProgram::Sidecar(id) | EngineProgram::InProcessNative(id) => *id,
        EngineProgram::ResourceBin { engine, .. } => *engine,
    };
    if named != invocation.engine {
        return None;
    }
    let path = program::resolve_program(&invocation.plan.program, roots).ok()?;
    engine_registry()
        .ok()?
        .engine(invocation.engine)
        .map(|engine| (engine, path))
}

/// The §0.9 per-engine wall-clock bound for a SUBPROCESS invocation, selected from the job's OWN §0.9
/// parallelism row rather than from an `EngineId` literal — so a P5–P7 engine that declares
/// [`EngineParallelism::VideoReencode`] inherits the generous [`VIDEO_WALL_CLOCK`] budget by construction,
/// and §0.9's "tight for the light engines" [`SUBPROCESS_WALL_CLOCK_DEFAULT`] needs no per-engine table to
/// stay the default. Extracted as a pure fn precisely because the `dispatch` arm that calls it cannot RUN
/// until P5–P7 register the first subprocess engine: the selection is unit-testable on its own.
/// [Build-Session-Entscheidung: P4.32]
const fn subprocess_wall_clock(parallelism: EngineParallelism) -> Duration {
    match parallelism {
        EngineParallelism::VideoReencode => VIDEO_WALL_CLOCK,
        EngineParallelism::UpToGlobalDegree => SUBPROCESS_WALL_CLOCK_DEFAULT,
    }
}

/// The §1.7 generic SUBPROCESS lane (P4.7) — the sole owner of the §1.7 per-item spawn-lifecycle skeleton
/// (spawn → Running → exit / cancel / spawn-error), the engines-side (§0.7: `crate::engines` owns the §1.7
/// invocation lifecycle) counterpart to the [`run_native_csv_tsv`] InProcessNative lane. It routes the
/// invocation THROUGH the §2.12 isolation wrapper: [`crate::isolation::run_confined`] is the SOLE spawn site.
/// This lane constructs NO `Command` of its own — `crate::engines` is **not** excluded from the G29 rule-(c)
/// spawn-outside-isolation ban, so program + argv flow only as DATA (the [`EngineInvocation`] + the resolved
/// absolute `program` path) into the isolation wrapper, which owns the one sanctioned `tokio::process::Command`.
///
/// `run_confined` already realises the whole per-spawn state machine (§2.12.1 process boundary + §2.12.3
/// cheap-tier floor + the exit/cancel/spawn-error mapping, P4.13); this lane is the §1.7 SEAM its siblings
/// EXTEND on top of that primitive: **P4.8** landed the per-`ProgressModel` stdout/stderr handling in the
/// `run_confined` re-cut and threads the `on_progress` sink through to it (streaming models line-read →
/// fractions, `CoarseSpawnDone` buffers stdout, stderr captured in full — see [`ProgressModel::progress_fraction`]
/// and [`ConfinedRun`]); **P4.9** builds the two-step probe-then-encode sequencing as the SIBLING
/// [`run_probe_then_encode`] — NOT a growth of this per-invocation lane, because the two-step interleaves
/// `parse_probe` + `plan_encode` BETWEEN two spawns (a compose-across-invocations shape this single-invocation
/// lane does not have), so it calls [`crate::isolation::run_confined`] directly to consume the buffered
/// [`ConfinedRun::stdout`] for the probe parse; **P4.12** grew both this lane AND that sibling with the two §1.7
/// halves it owns, while `run_confined` stays the pure confinement primitive:
///
/// 1. **the no-progress / wall-clock watchdog → `Failed(EngineHang)`** — homed in [`bounded_confined_run`],
///    which BOTH legs call, so "both sub-invocations are bounded by the same §1.7 cancel/timeout/group-kill
///    machinery" (§1.7) holds. It drives `run_confined` in [`WATCHDOG_POLL_INTERVAL`] slices and, on a bound
///    trip, drops the pinned future → `GroupKillGuard::Drop` group-kills the whole engine tree (P4.10). The
///    per-engine `wall_clock`/`no_progress` bounds are §0.9-owned and passed in (the caller selects
///    [`crate::pool::SUBPROCESS_WALL_CLOCK_DEFAULT`] / [`crate::pool::VIDEO_WALL_CLOCK`] and
///    [`crate::pool::NO_PROGRESS_TIMEOUT`]).
/// 2. **the exit≠0 → §3.5 `classify_failure` routing** — on a completed non-success exit `run_confined` returns
///    the pre-classification `EngineCrash` floor plus the raw [`ConfinedRun::exit`] status and captured
///    [`ConfinedRun::stderr`]; this lane refines the floor into the precise §2.8 kind via the engine's §3.5
///    [`Engine::classify_failure`] ([`classify_exit`]). This is why the lane now carries the `&dyn Engine`
///    handle (P4.12) — the classifier is per-engine.
///
/// The §1.7 exit-output verification is NOT re-implemented here — it is delivered conductor-side
/// (`orchestrator::verify_encode_output`, the P3.48 re-cut) after every `Succeeded`, over the reclaimed publish
/// temp regardless of which dispatch lane produced it. `program` is the RESOLVED absolute binary path; the
/// `EngineProgram → path` resolution is **P4.32**'s (§3.3.3), which then rewrites `dispatch`'s
/// `Sidecar`/`ResourceBin` arms to call this lane (selecting the per-engine `wall_clock`/`no_progress` bounds)
/// — [Corrected by P4.32] that resolution now EXISTS and those arms call this lane, so it is LIVE in the
/// production build; it stays unreachable at RUNTIME only until P5-P7 register the first subprocess engine,
/// and the cfg(test) subprocess suite below exercises it directly. [Build-Session-Entscheidung: P4.7]
async fn run_subprocess(
    engine: &dyn Engine,
    invocation: &EngineInvocation,
    program: &Path,
    on_progress: impl Fn(f32),
    wall_clock: Duration,
    no_progress: Duration,
) -> InvocationResult {
    // Run the confined subprocess under the §1.7 watchdog ([`bounded_confined_run`], shared with the probe
    // leg), then refine: a completed non-zero exit → the §3.5 per-engine classifier (P4.12); a watchdog hang /
    // a success / a cancel passes through `classify_exit` unchanged. [Build-Session-Entscheidung: P4.12]
    let ConfinedRun {
        result,
        stdout: _,
        stderr,
        exit,
        // The P4.18 §2.12.3 achieved-tier record rides the spawn outcome for the G64 record + the P4.18.1
        // per-spawn regression; it is not an input to the §2.8 classification this lane performs.
        tier: _,
    } = bounded_confined_run(invocation, program, on_progress, wall_clock, no_progress).await;
    classify_exit(result, exit, &stderr, engine)
}

/// §1.7 exit classification (P4.12) — refine `run_confined`'s pre-classification `EngineCrash` floor into the
/// precise §2.8 kind via the engine's §3.5 [`Engine::classify_failure`], keyed on the real [`ExitStatus`] +
/// captured stderr. A completed non-success exit is the ONLY case that classifies: [`ConfinedRun::exit`] is
/// `Some` only on a completed wait, and a completed wait yields `Failed` iff the exit was non-zero
/// (`run_confined`'s reap floor), so a `Failed` with `Some(status)` is exactly "the engine ran and exited
/// non-zero — here is its status + stderr". Everything else passes through unchanged: a clean `Succeeded`, a
/// user `Cancelled`, and a no-exit fault (mis-built plan / spawn error / reap failure, `exit` = `None`, whose
/// `InternalError` floor is not an exit-classifiable outcome). Shared by [`run_subprocess`] (encode leg) and
/// [`run_probe_then_encode`] (probe leg). [Build-Session-Entscheidung: P4.12]
fn classify_exit(
    result: InvocationResult,
    exit: Option<ExitStatus>,
    stderr: &[u8],
    engine: &dyn Engine,
) -> InvocationResult {
    match result {
        InvocationResult::Failed(floor) => match exit {
            Some(status) => InvocationResult::Failed(
                engine.classify_failure(status, String::from_utf8_lossy(stderr).as_ref()),
            ),
            None => InvocationResult::Failed(floor),
        },
        InvocationResult::Succeeded => InvocationResult::Succeeded,
        InvocationResult::Cancelled => InvocationResult::Cancelled,
    }
}

/// §1.7 no-progress / wall-clock watchdog (P4.12) — run a confined subprocess under its §0.9 time bounds,
/// returning the FULL [`ConfinedRun`] on completion or a synthesized [`ConfinedRun::hung`]
/// (`Failed(EngineHang)`) when a bound trips. Shared by BOTH §1.7 sub-invocations — [`run_subprocess`] (the
/// encode leg) and [`run_probe_then_encode`] (the probe leg) — so "**both sub-invocations are bounded by the
/// same §1.7 cancel/timeout/group-kill machinery**" (§1.7) holds; `run_confined` stays the pure confinement
/// primitive and this lane owns the timing.
///
/// **Mechanism.** The `on_progress` sink is the liveness signal: wrap it to stamp a `watch` channel on every
/// forwarded fraction, then drive `run_confined` in [`WATCHDOG_POLL_INTERVAL`] slices via `tokio::time::timeout`
/// (NOT `tokio::select!` — the tokio `macros` feature is deliberately dev-only, out of the production closure,
/// Cargo.toml). At each slice the run either completed (return its `ConfinedRun`) or a poll fired: on
/// `elapsed >= wall_clock`, OR — for a STREAMING model only — `idle >= no_progress`, RETURN the hang outcome
/// without awaiting the run, so the pinned `run_confined` future drops and `GroupKillGuard::Drop` group-kills
/// the whole engine tree (P4.10). Every spawn still routes THROUGH the §2.12 isolation wrapper (the sole
/// `Command` site, G29 rule (c)); this lane constructs no `Command`. The hang fails ONE item; the batch continues.
///
/// **The no-progress leg applies ONLY to a STREAMING progress model** (`FfmpegKeyValue` / `VipsStdout`), whose
/// silence genuinely signals a hang. A `CoarseSpawnDone` invocation (the ffprobe probe + a no-native-progress
/// encode) emits **no** ticks through the `run_confined` sink, so its only bound is the wall-clock — a
/// no-progress bound over a no-tick engine would FALSELY reap a live-but-quiet conversion the instant it ran
/// past `no_progress` (e.g. a large LibreOffice `doc→pdf`, since `NO_PROGRESS_TIMEOUT < SUBPROCESS_WALL_CLOCK`).
/// `InProcessFraction` never reaches this lane (the in-core native engine has no subprocess; §1.7). **[FORWARD:
/// output-file growth]** §1.7 / §0.9 name output-file-SIZE growth as a third no-progress
/// signal; monitoring `out_tmp` size for a no-tick encode (or the LibreOffice §1.11 progress heuristic) is a
/// refinement homed with the no-native-progress engines in P5–P7 — until then the wall-clock is the honest
/// bound for a no-tick model, never a spurious `no_progress` reap.
///
/// **Boundary note (cancel vs. watchdog).** During `run_confined`'s own up-to-[`crate::pool::GROUP_CONFIRM_WAIT`]
/// cancel confirm-wait, this poll keeps firing; a bound crossing in that window preempts the user `Cancelled`
/// to `Failed(EngineHang)`. Benign — the item fails/cancels either way and its output is discarded — and rare
/// at the §0.9 baselines (the confirm-wait ≪ the bounds). [Build-Session-Entscheidung: P4.12]
async fn bounded_confined_run(
    invocation: &EngineInvocation,
    program: &Path,
    on_progress: impl Fn(f32),
    wall_clock: Duration,
    no_progress: Duration,
) -> ConfinedRun {
    // A no-progress bound is meaningful ONLY for a streaming model that ticks; a no-tick CoarseSpawnDone
    // invocation is bounded by the wall-clock alone (see the doc above — else a live-but-quiet no-tick encode
    // would be falsely reaped, because NO_PROGRESS_TIMEOUT < SUBPROCESS_WALL_CLOCK_DEFAULT).
    let streaming = matches!(
        invocation.plan.progress,
        ProgressModel::FfmpegKeyValue { .. } | ProgressModel::VipsStdout
    );
    let (tick_tx, tick_rx) = tokio::sync::watch::channel(tokio::time::Instant::now());
    let watched = move |fraction: f32| {
        tick_tx.send_replace(tokio::time::Instant::now());
        on_progress(fraction);
    };
    let mut run = std::pin::pin!(crate::isolation::run_confined(invocation, program, watched));

    let start = tokio::time::Instant::now();
    loop {
        match tokio::time::timeout(WATCHDOG_POLL_INTERVAL, run.as_mut()).await {
            Ok(confined) => return confined,
            Err(_elapsed) => {
                let no_progress_hang = streaming && tick_rx.borrow().elapsed() >= no_progress;
                if no_progress_hang || start.elapsed() >= wall_clock {
                    // Return WITHOUT awaiting `run` → the pinned `run_confined` future drops → `GroupKillGuard`
                    // group-kills the engine tree (P4.10). The hang fails one item; the batch continues.
                    return ConfinedRun::hung();
                }
                // Still progressing / within budget — drive the SAME pinned run for another poll slice.
            }
        }
    }
}

/// The §1.7 two-step probe-then-encode sequencing (P4.9) — the §3.2.1 two-phase contract for a
/// probe-requiring engine, run as ONE composition over the engines-side §1.7 primitives. Given an engine
/// whose `plan()` returned [`PlanOutcome::Probe`], it (1) runs the probe sub-invocation THROUGH the §2.12
/// isolation wrapper ([`crate::isolation::run_confined`], the sole spawn site — this fn builds no `Command`,
/// G29 rule (c)); the probe is a read ([`ProgressModel::CoarseSpawnDone`], §3.2.1), so its stdout is BUFFERED
/// whole (no line reader — a JSON blob) and no progress tick fires (the sink is a no-op). (2) On a clean
/// exit it hands the buffered [`ConfinedRun::stdout`] to the engine's [`Engine::parse_probe`] seam → a typed
/// [`ProbeOutput`] (the concrete `ffprobe`-JSON parser is the §3.5.1 adapter's, wired at P6.10). (3) It calls
/// [`Engine::plan_encode`] with the `ProbeOutput` to finalise the encode [`Invocation`] — `duration_us` built
/// INTO its [`ProgressModel::FfmpegKeyValue`] there, never mutated onto a pre-probe struct (§3.2.1).
///
/// **Returns the finalised encode [`Invocation`] (still `out_tmp: None`) for the §1.7 caller to dispatch.**
/// The tier-1 conductor (§0.7: the orchestrator sequences the leaves — the P3.38 composition rule) populates
/// `out_tmp = Some(temp)` on it (the temp §1.7 HELD across the probe leg) and dispatches it, then runs the
/// §2.1 atomic-publish + §2.6 cleanup — **for the ENCODE leg only**. There is NO publish/cleanup for the
/// probe leg: its `Invocation` carries `out_tmp: None` (§3.2.2 — `ffprobe` writes only stdout JSON, no
/// `*.part` artifact), so this sequencing runs none.
///
/// **Both legs share the §1.7 cancel/timeout/group-kill machinery (P4.12).** The probe runs under
/// [`bounded_confined_run`] — the SAME no-progress/wall-clock watchdog + group-kill the encode leg uses — and
/// the same [`EngineInvocation::cancel`] token `run_confined` honours; a wall-clock overrun trips it to
/// `Failed(EngineHang)` and a cancel to [`InvocationResult::Cancelled`], each returned as `Err` (nothing
/// encoded); the encode leg's own watchdog/cancel/kill rides its subsequent dispatch. The probe is
/// `CoarseSpawnDone` (no ticks), so its no-progress leg is inert and the WALL-CLOCK is its bound (the
/// [`bounded_confined_run`] streaming-only note). `Err` carries the probe leg's terminal [`InvocationResult`]
/// (`Failed(kind)` / `Cancelled`) for the caller to project directly (`Failed` cleans the encode temp,
/// `Cancelled` drops it); a `parse_probe` / `plan_encode` [`PlanError`] maps to `Err(Failed(kind))` — its
/// §2.8 kind, the pure-planning-failure path (matching how the conductor maps a `plan()` `PlanError`). The
/// probe's own `stderr` classification is delivered by P4.12 ([`classify_exit`]: a non-success probe exit is
/// refined via the engine's §3.5 `classify_failure` over the captured stderr, keyed on the raw
/// [`ConfinedRun::exit`]; a clean `Cancelled` passes through), replacing the pre-P4.12 reap-mapped floor.
///
/// **`probe_program` is the RESOLVED absolute probe binary path** (`binaries/ffprobe`, §3.3.3) — the P4.32
/// `EngineProgram → &Path` resolution supplies it, exactly like [`run_subprocess`]'s `program`. No v1
/// probe-requiring engine is registered before P6 (§3.2.2), so this sequencing has no production caller until
/// P6.10 (`needs: P4.9`) wires it through the conductor's `Probe` arm (with the concrete `ffprobe` engine +
/// the P4.32 resolution); it is dead in the production build meanwhile (the module dead-code lint level) —
/// UNLIKE [`run_subprocess`], which P4.32 made live [Corrected by P4.32] — exercised by the cfg(test)
/// synthetic-probe-engine suite below (a real subprocess
/// emitting a synthetic probe line).
///
/// [Derived-Assumption: P4.9 — this fn implements the MIDDLE of the box-title's five steps
/// (spawn probe → parse ProbeOutput → plan_encode), taking the already-planned probe envelope as `probe` and
/// RETURNING the finalised encode `Invocation`. Step 1 (`engine.plan()` → the probe `PlanOutcome`) already
/// runs in the tier-1 conductor (`orchestrator::convert_item`, pre-P4.9) and step 5 (populate `out_tmp` →
/// dispatch the encode → §2.1 publish) is the conductor's existing single-step encode path — both are tier-1
/// leaf-sequencing an engines-tier fn cannot own (§0.7; the P4.7 home-forward-note). So P4.9 builds the
/// engines-tier SEAM (this fn + `parse_probe`); P6.10 (`needs: P4.9`) wires steps 1↔5 around it in the
/// conductor.] [Build-Session-Entscheidung: P4.9]
// [Build-Session-Entscheidung: P4.12] `#[allow(clippy::too_many_arguments)]`: each arg is a distinct §1.7
// composition input — the `&dyn Engine` + the probe envelope + the resolved probe program + the four §3.2.2
// `plan_encode` inputs (dropped/target/input/out_tmp) + the two §0.9 watchdog bounds (wall_clock/no_progress,
// P4.12 added the pair so the probe leg is bounded like the encode leg). Bundling any subset is artificial —
// each is consumed at a different step. The C4/C5 planning-input allows (`ipc/planning.rs`) are the precedent.
#[allow(clippy::too_many_arguments)]
async fn run_probe_then_encode(
    engine: &dyn Engine,
    probe: &EngineInvocation,
    probe_program: &Path,
    dropped: &DroppedItem,
    target: TargetId,
    input: &Path,
    out_tmp: &TempPath,
    wall_clock: Duration,
    no_progress: Duration,
) -> Result<Invocation, InvocationResult> {
    // (1) Run the probe through the §2.12 isolation wrapper UNDER the shared §1.7 watchdog
    // ([`bounded_confined_run`] — the SAME machinery the encode leg uses, so both sub-invocations are bounded,
    // P4.12). CoarseSpawnDone (§3.2.1) → stdout buffered whole (no line reader, a JSON blob), no progress tick →
    // the no-progress leg is inert; the WALL-CLOCK is the probe's bound. `run_confined` (inside the watchdog) is
    // the sole `Command` site (G29 rule (c)); this fn builds none — program + argv flow in as DATA.
    let ConfinedRun {
        result,
        stdout,
        stderr,
        exit,
        // As in `run_subprocess`: the P4.18 tier record is the spawn's, not an input to the probe parse.
        tier: _,
    } = bounded_confined_run(probe, probe_program, |_| {}, wall_clock, no_progress).await;
    // Refine a non-success probe exit through the engine's §3.5 classifier (P4.12, `classify_exit`) over the
    // captured stderr — it passes a clean `Succeeded` and a user `Cancelled` through unchanged and refines the
    // `Failed(EngineCrash)` reap floor into the precise §2.8 kind. Then project: a probe that did not cleanly
    // exit yields nothing to parse, so return its terminal §1.7 result for the caller. Exhaustive (no `_` — the
    // G4/G29 dispatch-enum discipline).
    let result = classify_exit(result, exit, &stderr, engine);
    match result {
        InvocationResult::Succeeded => {}
        InvocationResult::Failed(kind) => return Err(InvocationResult::Failed(kind)),
        InvocationResult::Cancelled => return Err(InvocationResult::Cancelled),
    }
    // (2) Hand the buffered probe stdout to the engine's parser seam → a typed ProbeOutput (the §3.5.1
    // adapter's concrete parse, P6.10). A parse failure is a pure PlanError → its §2.8 kind.
    let probe_output = engine
        .parse_probe(&stdout)
        .map_err(|err| InvocationResult::Failed(err.kind))?;
    // (3) Finalise the encode Invocation from the ProbeOutput — `duration_us` built INTO its FfmpegKeyValue
    // model here, never mutated onto a pre-probe struct (§3.2.1). Still `out_tmp: None` (the plan-time shape);
    // the §1.7 caller populates `Some(temp)` and dispatches it.
    engine
        .plan_encode(dropped, target, input, out_tmp, &probe_output)
        .map_err(|err| InvocationResult::Failed(err.kind))
}

/// The §1.7 `InProcessNative` lane (P3.43) — run the §3.5.6 native CSV/TSV transform on the §0.9 in-core
/// `spawn_blocking` permit lane ([`Pool::run_in_core`]) and forward its self-reported progress.
///
/// **Progress bridge (§1.7 InProcessNative sub-case).** Because this engine has no stdout to line-read, §1.7
/// hands the transform a bounded `mpsc::Sender<f32>` (`progress_tx`, capacity [`PROGRESS_CHANNEL_CAPACITY`])
/// captured inside the `run_in_core` closure; the synchronous transform calls `progress_tx.blocking_send` with
/// its `bytes_processed / source_size` fraction at each [`PROGRESS_CHUNK_BYTES`] chunk boundary (plus a final
/// `1.0`). §1.7 OWNS the matching `Receiver<f32>` in a concurrent forwarding task that hands each fraction to
/// `on_progress`; draining CONCURRENTLY with the blocking worker is what makes the bounded channel's
/// back-pressure a coalesce (a slow consumer parks the worker on a full buffer) rather than a deadlock. When
/// the transform ends it drops `progress_tx`; the forwarder drains to `None` and ends. A lane panic /
/// pool-closure ([`LaneError`]) is ONE item's `Failed(InternalError)`, never a pool-wide fault (§0.9 panic
/// isolation).
///
/// **Why the FORWARDER (not the lane) is `tokio::spawn`ed.** The `run_in_core` lane future is handed to
/// [`bounded_lane`], which awaits it under `tokio::time::timeout` — so on a §1.7 wall-clock timeout the lane
/// future is DROPPED, freeing its §0.9 permit at once (the permit-free-on-drop contract, [`Pool::run_in_core`])
/// while the blocking worker detaches. Spawning the WORKER instead would strand the permit until the abandoned
/// thread finished; spawning only the forwarder (the `rt` feature) lets the progress drain run concurrently
/// with the awaited worker without a `select!`. [`bounded_lane`] drains the forwarder on the within-bound path
/// and aborts it on timeout (so it does not linger waiting on the abandoned thread's `progress_tx`).
///
/// **Cooperative cancel + wall-clock timeout (P3.44 / P3.45).** The blocking closure polls a **child** of the
/// job's [`CancellationToken`] (`deadline_token`, cloned in as `poll_token`) at each chunk boundary. The child
/// trips on the user cancel (parent → child) — stopping the transform mid-stream ([`TransformStatus::Cancelled`]
/// → [`InvocationResult::Cancelled`]), the partial `out_tmp` discarded on drop with no §2.1 publish (§3.2.2) —
/// AND when [`bounded_lane`] trips it on a §1.7 wall-clock `timeout` expiry, so a non-wedged abandoned thread
/// bails at its next boundary WITHOUT the timeout cancelling the whole run. On expiry the item is
/// `Failed(EngineHang)` and the run CONTINUES (the §1.7 InProcessNative timeout sub-case / §2.12.4 bounded
/// in-core path; the wedged-uninterruptible-read residue parks in the pool's bounded headroom). The
/// `timeout` parameter is the §0.9-owned [`NATIVE_CSV_TSV_TIMEOUT`] (`dispatch` supplies it).
/// [Build-Session-Entscheidung: P3.43]
async fn run_native_csv_tsv(
    plan: &Invocation,
    cancel: &CancellationToken,
    pool: &Pool,
    parallelism: EngineParallelism,
    on_progress: impl Fn(f32) + Send + 'static,
    timeout: Duration,
) -> InvocationResult {
    // The transform's two runtime params come from the plan's argv (§3.2.2 / NativeCsvTsvEngine::plan):
    // args[0] = the §3.5.0-resolved engine INPUT path — the §2.3-resolved source off macOS, the core-staged
    // kind-2 scratch copy on macOS (P4.25; staging is scoped by platform, not by engine, §3.5.0 step 2) —
    // and args[1] = the output-format token. Index-free (`first`/`get`) —
    // a mis-built plan is an InternalError, never a panic (the in-core no-index/no-panic path, G4/G14).
    let Some(source) = plan.args.first().map(PathBuf::from) else {
        return InvocationResult::Failed(ConversionErrorKind::InternalError);
    };
    let Some(target) = plan
        .args
        .get(1)
        .and_then(|token| CsvTsvTarget::from_token(token))
    else {
        return InvocationResult::Failed(ConversionErrorKind::InternalError);
    };
    // §1.7 owns + populates `out_tmp` before dispatch (the 2026-07-07 plan-seam ruling); the transform WRITES
    // to it. A missing `out_tmp` on the encode invocation is a mis-wired lifecycle → InternalError.
    let Some(out_path) = plan.out_tmp.as_ref().map(|temp| temp.to_path_buf()) else {
        return InvocationResult::Failed(ConversionErrorKind::InternalError);
    };

    let (progress_tx, mut progress_rx) = mpsc::channel::<f32>(PROGRESS_CHANNEL_CAPACITY);
    // Forward every self-reported fraction to the sink until the transform drops `progress_tx` (recv → None).
    let forwarder = tokio::spawn(async move {
        while let Some(fraction) = progress_rx.recv().await {
            on_progress(fraction);
        }
    });

    // The blocking closure polls a CHILD of the job token (P3.44): it trips on the user cancel (parent →
    // child) AND when `bounded_lane` trips it on a §1.7 wall-clock timeout (P3.45) — the latter WITHOUT
    // cancelling the whole run (tripping the job token itself would). `deadline_token` stays in this frame for
    // `bounded_lane`; `poll_token` (a cheap Arc-sharing clone) crosses into the closure — CancellationToken is
    // Clone + Send + 'static, and the child shares the SAME cancellation state. [Build-Session-Entscheidung: P3.45]
    let deadline_token = cancel.child_token();
    let poll_token = deadline_token.clone();
    // The lane acquires by the job's §0.9 row (P4.21) — `UpToGlobalDegree` for this engine per §0.9's
    // native-CSV/TSV table row, but taken from the caller's resolved value, never assumed here.
    let lane = pool.run_in_core(
        parallelism,
        move || -> Result<TransformStatus, TransformError> {
            // `create` opens the already-exclusively-created (`O_EXCL`, §2.14.1) publish temp for writing;
            // the §2.1 atomic publish CONSUMES it on success, so the engine only writes here (§3.2.2 TempPath).
            let out_file = std::fs::File::create(&out_path).map_err(TransformError::Write)?;
            // The sync loop self-reports through the bounded channel. A closed receiver (only if the forwarder
            // ended early) just stops the flow; in the success path the forwarder is live until the transform
            // drops progress_tx, so every send is delivered.
            let mut report = |fraction: f32| {
                let _ = progress_tx.blocking_send(fraction);
            };
            // The cooperative cancel/timeout poll (P3.44/P3.45): a `true` at a chunk boundary stops the transform.
            let mut should_cancel = || poll_token.is_cancelled();
            csv_tsv_transform(&source, target, out_file, &mut report, &mut should_cancel)
        },
    );

    // Run the lane under the §1.7 wall-clock bound (P3.45): a lane that outruns `timeout` is abandoned (its
    // §0.9 permit freed on drop, the worker detached) → `Failed(EngineHang)`, the run continuing.
    bounded_lane(lane, forwarder, deadline_token, timeout).await
}

/// The terminal outcome of a §1.7 in-core lane before [`bounded_lane`] maps it to an [`InvocationResult`]: the
/// §3.5.6 transform's `Result<`[`TransformStatus`]`, `[`TransformError`]`>` wrapped in the §0.9 pool's
/// `Result<_, `[`LaneError`]`>` (a caught worker panic / closed pool). Named so the `bounded_lane` signature +
/// its tests avoid a `clippy::type_complexity` nesting. [Build-Session-Entscheidung: P3.45]
type LaneOutcome = Result<Result<TransformStatus, TransformError>, LaneError>;

/// Run one §1.7 in-core lane future under the §0.9 wall-clock timeout (P3.45), map its terminal outcome to an
/// [`InvocationResult`], and manage the progress `forwarder` — the §1.7 `InProcessNative` timeout sub-case.
/// Extracted from [`run_native_csv_tsv`] so the wall-clock mapping is unit-testable over a synthetic lane
/// (a never-completing `pending()` for the timeout arm, a `ready(..)` for each terminal arm) without a real hang:
///
/// - **Within the bound** (`timeout` returns `Ok`): drain the `forwarder` (so every buffered fraction reaches
///   the sink before returning), then map the lane outcome — [`TransformStatus::Completed`] →
///   [`InvocationResult::Succeeded`]; the cooperative [`TransformStatus::Cancelled`] (P3.44) →
///   [`InvocationResult::Cancelled`]; a §3.5.6 [`TransformError`] → its §2.8 [`ConversionErrorKind`]; a
///   [`LaneError`] (a caught worker panic / a closed pool, §0.9) → `InternalError` (ONE item's failure, never a
///   pool-wide fault).
/// - **On expiry** (`timeout` returns `Err(Elapsed)`): `tokio::time::timeout` has already DROPPED the lane
///   future, so its §0.9 permit is freed at once and the blocking worker detaches — the §1.7 "wedged-read
///   abandoned, not awaited" design (the thread parks in the pool's bounded headroom, §2.12.4). Trip the
///   cooperative poll (`deadline_token`, a child of the job token) so a still-progressing NON-wedged abandoned
///   thread bails at its next chunk boundary without touching the run, and abort the `forwarder` so it does not
///   linger waiting on the abandoned thread's `progress_tx`. The item is [`InvocationResult::Failed`] with
///   [`ConversionErrorKind::EngineHang`] and the run CONTINUES; a truly wedged uninterruptible read never
///   reaches a boundary — the accepted §1.7 residue, bounded by the pool's headroom.
async fn bounded_lane(
    lane: impl std::future::Future<Output = LaneOutcome>,
    forwarder: tokio::task::JoinHandle<()>,
    deadline_token: CancellationToken,
    timeout: Duration,
) -> InvocationResult {
    match tokio::time::timeout(timeout, lane).await {
        Ok(outcome) => {
            // The lane finished within the bound; drain the forwarder so every buffered fraction is delivered.
            // A forwarder panic (a panicking sink) is the caller's fault, not the lane's — its JoinError is ignored.
            let _ = forwarder.await;
            match outcome {
                Ok(Ok(TransformStatus::Completed)) => InvocationResult::Succeeded,
                // Cooperative cancel (P3.44): the transform stopped mid-stream; the caller drops the partial out_tmp.
                Ok(Ok(TransformStatus::Cancelled)) => InvocationResult::Cancelled,
                Ok(Err(error)) => InvocationResult::Failed(ConversionErrorKind::from(error)),
                Err(LaneError::Panicked | LaneError::PoolClosed) => {
                    InvocationResult::Failed(ConversionErrorKind::InternalError)
                }
            }
        }
        Err(_elapsed) => {
            // §1.7 wall-clock timeout: the lane future is already dropped (§0.9 permit freed, worker detached).
            // Best-effort cooperative stop for a non-wedged abandoned thread, then tear the forwarder down so it
            // does not linger on the abandoned thread's progress_tx.
            deadline_token.cancel();
            forwarder.abort();
            let _ = forwarder.await;
            InvocationResult::Failed(ConversionErrorKind::EngineHang)
        }
    }
}

// ─── §3.2 the native CSV/TSV engine (P3.5; its trait expanded + re-homed to registry.rs at P4.1) ──
// P3.5 authored the §3.2.2 `Engine` registry-seam trait in its minimal `plan()`-only form together with the
// one walking-skeleton engine that impls it: the native CSV/TSV transform (§3.5.6). P4.1 EXPANDED the SAME
// trait (never a second one) to the full §3.2.2 surface — `id()` / `descriptor()` / `capabilities()` /
// `plan_encode()` / `classify_failure()` — and homed it in `engines/registry.rs` (the §0.7 file split;
// re-exported above). The engine impl stays here beside its §3.5.6 transform. [Build-Session-Entscheidung: P3.5]

/// ConvertIA's own MIT in-core CSV/TSV engine (§3.5.6) — the ONE `EngineProgram::InProcessNative` engine and
/// the single engine the P3 walking skeleton runs. It decodes NO third-party bytes (pure memory-safe Rust), so
/// it is the sole sanctioned in-core conversion path (§2.12.4 absolute). The §3.2.3 registry (P4.4) holds one
/// instance.
///
/// [Build-Session-Entscheidung: P3.5] a fieldless unit struct — the engine carries no per-instance state (the
/// transform's parameters come from the job via `plan()`), so there is nothing to store.
pub struct NativeCsvTsvEngine;

impl Engine for NativeCsvTsvEngine {
    /// The stable §0.6 discriminant (§3.2.2).
    fn id(&self) -> EngineId {
        EngineId::NativeCsvTsv
    }

    /// The §0.6 capability descriptor (§3.2.2): the one `InProcessNative` engine (§3.5.6), and NOT
    /// `serialised_only` — the native transform is freely parallel on the §0.9 in-core lane (only
    /// LibreOffice headless is single-permit, §0.9). [Build-Session-Entscheidung: P4.1]
    fn descriptor(&self) -> EngineDescriptor {
        EngineDescriptor {
            id: EngineId::NativeCsvTsv,
            serialised_only: false,
            kind: EngineKind::InProcessNative,
        }
    }

    /// The §0.9 per-engine parallelism row (§3.2.2, P4.21): **"native CSV/TSV (in-Rust, no subprocess) | up
    /// to global degree (worker threads) | trivial cost"** — no per-engine bound at all, so a native job is
    /// bounded only by the global degree and the §1.10 memory factor. `item`/`target` are honestly unused:
    /// the engine owns one pair (`CSV ↔ TSV`) and §0.9 gives that whole pair a single row, so unlike FFmpeg
    /// there is nothing about a particular job that could move it to another row.
    /// [Build-Session-Entscheidung: P4.21]
    fn parallelism(&self, _item: &DroppedItem, _target: TargetId) -> EngineParallelism {
        EngineParallelism::UpToGlobalDegree
    }

    /// The §04/spreadsheets cells this engine owns: exactly `CSV ↔ TSV` (pure text re-delimiting — the
    /// #engines table's own arrow), platform-universal (all three §1 desktop OS) and patent-free (no §3.4
    /// encumbered codec), so both params are honestly unused. [Derived-Assumption: P4.1 — ONE row
    /// `{source: Csv, target: Tsv, direction: Both}` models the table's bidirectional `CSV ↔ TSV` arrow
    /// (§3.2.2: a capability cell "matches the 04 matrices' arrows"; §04/spreadsheets #engines names the
    /// pair `CSV ↔ TSV`); the §3.2.3 registry (P4.4) expands a `Both` row into both `(src,tgt)` orderings
    /// when it populates the `(SourceFmt,TargetFmt) → EngineId` lookup, covering the matrix's two ✓(native)
    /// cells from one declared arrow.]
    fn capabilities(
        &self,
        _platform: Platform,
        _patents: &PatentDisposition,
    ) -> Vec<EngineCapability> {
        vec![EngineCapability {
            source: UserFacingFormat::Csv,
            target: TargetId::Format(FormatId::Tsv),
            direction: Direction::Both,
        }]
    }

    /// Plan the native CSV↔TSV transform (§3.5.6). Pure: maps the chosen `target` to its output format token
    /// and builds the dispatch-ready [`Invocation`] — no I/O, no spawn. Single-step, so it always returns
    /// [`PlanOutcome::Encode`]; `plan_encode` is never reached (§1.7 only calls it after a `Probe`).
    ///
    /// **`args` carries the transform's two runtime parameters** [Build-Session-Entscheidung: P3.5]: the
    /// effective read `input` path (`args[0]`, embedded per the §3.2.2 ownership contract — the transform reads
    /// THIS path, never one derived from `item`; since P4.25 that path is the §3.5.0 core-staged scratch copy
    /// on macOS, this engine included — §3.5.0 step 2 scopes staging by platform, not by engine) and the
    /// **target format token** (`args[1]` ∈ {`csv`, `tsv`},
    /// the canonical §0.6 lowercase name). The P3.41 streamed transform reads `args[0]` as the source path and
    /// `args[1]` as the output format, applying that format's RFC-4180 delimiter + re-quoting rules; the
    /// P3.43-P3.45 executor forwards the same `Invocation`. [Derived-Assumption: P3.5 — the in-core engine
    /// carries `input` in argv like every subprocess engine (§3.2.2 "argv embeds input"), since [`Invocation`]
    /// has no dedicated input field and the §1.7 dispatch envelope holds only the `Invocation`.]
    ///
    /// `item`/`out_tmp` are unused here: the source delimiter is detected at RUNTIME by the transform
    /// (P3.27/P3.28), not planned, and the output temp is read from the `Invocation.out_tmp` §1.7 populates —
    /// not embedded in this in-core engine's argv (unlike a subprocess engine, whose argv names its output path).
    fn plan(
        &self,
        _item: &DroppedItem,
        target: TargetId,
        input: &Path,
        _out_tmp: &TempPath,
    ) -> Result<PlanOutcome, PlanError> {
        // Map the chosen target FORMAT to its canonical token; the P3.41 transform applies that format's
        // RFC-4180 delimiter + re-quoting rules. CSV↔TSV only — the §3.2.3 registry routes no other pair to
        // this engine, so an unexpected target is an InternalError (a mis-routed selection), not a user fault.
        // Compared by value (TargetId is Copy + Eq) rather than matched, to stay off the crate-root
        // `clippy::wildcard_enum_match_arm` deny without spelling out every §0.6 FormatId variant.
        let target_token = if target == TargetId::Format(FormatId::Tsv) {
            "tsv"
        } else if target == TargetId::Format(FormatId::Csv) {
            "csv"
        } else {
            return Err(PlanError {
                kind: ConversionErrorKind::InternalError,
                detail: "native CSV/TSV engine planned for a non-CSV/TSV target".to_owned(),
            });
        };
        Ok(PlanOutcome::Encode(Invocation {
            program: EngineProgram::InProcessNative(EngineId::NativeCsvTsv),
            args: vec![input.as_os_str().to_owned(), OsString::from(target_token)],
            cwd: None,
            env: Vec::new(),
            stdin: StdinPlan::None,
            progress: ProgressModel::InProcessFraction,
            out_tmp: None,
        }))
    }

    /// §3.2.2 exit-classification — unreachable-by-construction for the ONE in-process engine: no
    /// subprocess exists, so no `ExitStatus` is ever produced for it (the §1.7 `InProcessNative` lane maps
    /// `TransformError → ConversionErrorKind` directly, P3.43). Reaching this is a mis-wired lifecycle,
    /// answered with the honest `InternalError` (the P2.25 unreachable-outcome precedent, cf. the dispatch
    /// subprocess arms). [Build-Session-Entscheidung: P4.1]
    fn classify_failure(&self, _exit: ExitStatus, _stderr: &str) -> ConversionErrorKind {
        ConversionErrorKind::InternalError
    }
}

// ─── §1.5 the walking-skeleton target lookup — the SHARED `UserFacingFormat → Target` map (P3.48) ─────────
// [Build-Session-Entscheidung: P3.48] The §1.5 "source → offered target(s)" resolution, homed here in
// `crate::engines` per the ruling (2026-07-12 P3.48 secondary-scope ruling (1)): the C6 conductor validates
// its wire `TargetId` arg through `resolve_slice_target` + build_batch reads the full `Target` it returns
// (§0.6 invariant 1 — one Target per Batch), and P3.49's C3 `get_targets` REUSES `slice_target` (the
// `needs: P3.48` edge on P3.49 is already set) — ONE source of the offer, no synthesized `Target` (a `Target`
// carries `label`/`lossy`/`availability`/`options` — §0.6 data; faking them is the P3.47-class invention).
// The v1 walking-skeleton offer is the CSV↔TSV pair ONLY; P4.4's §3.2.3 registry supplies the full §04
// matrices then (this lookup stays the CSV/TSV slice's authority, reused, not re-derived).

/// The §1.5 offered target for a walking-skeleton source format — `Some(Target)` for the two slice formats
/// (`Csv → TSV`, `Tsv → CSV`, the §04 spreadsheets CSV↔TSV pair, the ONLY diagonal-free pair the P3 slice
/// converts), `None` for every other §0.6 `UserFacingFormat` (offered by the P4.4 registry, not here). The
/// returned `Target` is the COMPLETE §0.6 offer — `id`, the display `label` (`"TSV"`/`"CSV"`, §5-facing),
/// `lossy: None` (a delimiter re-write is not a §2.9 predictable-loss), `availability: Available` (CSV/TSV are
/// platform-universal, no §3.4 patent gap), and an empty `options` (§1.6 — the slice takes no per-conversion
/// option). Compared BY VALUE against the two format ids (an `if`-chain, NOT a `match` — a 46-variant
/// `UserFacingFormat` match would need a `_` arm the crate-root `clippy::wildcard_enum_match_arm` deny
/// forbids, mirroring `NativeCsvTsvEngine::plan`'s target dispatch). [Build-Session-Entscheidung: P3.48]
#[must_use]
pub fn slice_target(source: UserFacingFormat) -> Option<Target> {
    let id = if source == UserFacingFormat::Csv {
        TargetId::Format(FormatId::Tsv)
    } else if source == UserFacingFormat::Tsv {
        TargetId::Format(FormatId::Csv)
    } else {
        return None;
    };
    let label = if id == TargetId::Format(FormatId::Tsv) {
        "TSV"
    } else {
        "CSV"
    };
    Some(Target {
        id,
        label: label.to_owned(),
        lossy: None,
        availability: Availability::Available,
        options: Vec::new(),
    })
}

/// Validate + resolve a wire `TargetId` against the source's §1.5 offer (the C6 `start_conversion` +
/// C3-reuse path) — `Some(Target)` iff `requested` is exactly the source's offered target (so a batch is
/// built only for a genuinely-offered pair, §0.6 invariant 1), `None` for a source with no slice offer OR a
/// `requested` that is not its offered target (a defensive `UnsupportedPair`, which the UI never presents —
/// §0.4.1 C3/§1.5). Filters `slice_target` by identity, so it can never construct a `Target` for an
/// unoffered pair. [Build-Session-Entscheidung: P3.48]
#[must_use]
pub fn resolve_slice_target(source: UserFacingFormat, requested: TargetId) -> Option<Target> {
    slice_target(source).filter(|target| target.id == requested)
}

// ─── §3.5.6 native CSV/TSV streamed transform (P3.41) ──────────────────────────────────────────────────
// [Build-Session-Entscheidung: P3.41] The one in-core §2.12.4-sanctioned conversion body — pure memory-safe
// Rust, no third-party C/C++ decoder. It re-detects the source's encoding + delimiter at RUNTIME via
// `crate::detection` (P3.27/P3.28) — the P3.5 `plan()` contract ("the source delimiter is detected at RUNTIME
// by the transform"), which PRE-SANCTIONED this `engines`->`detection` edge in a committed box. It is a
// same-tier-2 acyclic CONSUME edge: `detection` never imports `engines` (engines strictly consumes detection's
// sniff, so they are NOT mutually-independent), the same class as the existing `engines`->`outcome` edge — so
// it is NOT the forbidden mutually-independent-SIBLING case the P3.38 `run`<->`fs_guard` ruling rejected (both
// are tier-2, so the "down" is by consume-direction, not a tier drop). LIVE in the production build since
// P3.43-P3.45 rewrote the dispatch arm to run it and P3.48 made that dispatch a live root — every
// CSV/TSV conversion executes this body ([Corrected by P4.23]); no-panic (the in-core
// detect/transform path, G4/G14).

/// The §3.5.6 output format the native transform writes — its RFC-4180 field delimiter. Parsed from the plan's
/// `args[1]` token (`csv`/`tsv`, `NativeCsvTsvEngine::plan`, P3.5).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CsvTsvTarget {
    /// Comma-delimited output.
    Csv,
    /// Tab-delimited output.
    Tsv,
}

impl CsvTsvTarget {
    /// The target's field delimiter byte — `,` for CSV, `\t` for TSV.
    const fn delimiter(self) -> u8 {
        match self {
            CsvTsvTarget::Csv => b',',
            CsvTsvTarget::Tsv => b'\t',
        }
    }

    /// Parse the plan's `args[1]` output-format token (`NativeCsvTsvEngine::plan`, P3.5) — `Some` for the two
    /// canonical §0.6 lowercase tokens, `None` for any other (a mis-routed selection → the §1.7 executor's
    /// `InternalError`).
    pub fn from_token(token: &std::ffi::OsStr) -> Option<Self> {
        match token.to_str() {
            Some("csv") => Some(CsvTsvTarget::Csv),
            Some("tsv") => Some(CsvTsvTarget::Tsv),
            _ => None,
        }
    }
}

/// A §3.5.6 native-transform failure — mapped to the §2.8 [`ConversionErrorKind`] by the §1.7 executor
/// (P3.43-P3.45). [Build-Session-Entscheidung: P3.41]
#[derive(Debug)]
pub enum TransformError {
    /// The source is not decodable text (`classify_encoding` declined — a binary / UTF-32 / NUL-bearing input).
    /// The §3.2.3 registry routes only a Recognized CSV/TSV here, so this means the file changed since intake
    /// (or an intake edge) — the §2.10.2 "not text" case.
    NotText,
    /// A mixed / invalid byte sequence in the detected encoding (§2.10.2 "fail clearly, never emit mojibake") —
    /// or the defensive catch for an unexpected `csv` reader fault (the parse loop; not reached in practice, as
    /// the `ByteRecord` + `flexible` reader over an in-memory source parses permissively).
    Malformed,
    /// The source's delimiter is not consistently detectable (`classify_delimiter` → `Ambiguous`) — a
    /// structurally-inconsistent input the transform cannot re-quote faithfully.
    AmbiguousDelimiter,
    /// The source could not be read (an I/O failure at read time — vanished / permission).
    Read(io::Error),
    /// The output temp could not be written (an I/O failure — out of disk, etc.).
    Write(io::Error),
}

impl From<TransformError> for ConversionErrorKind {
    fn from(error: TransformError) -> Self {
        match error {
            // §2.10.2: a not-text / invalid-bytes / structurally-inconsistent input is a Corrupt source — the
            // transform never emits mojibake or a mis-quoted output.
            TransformError::NotText
            | TransformError::Malformed
            | TransformError::AmbiguousDelimiter => ConversionErrorKind::Corrupt,
            // §1.1 turn-time read failure: a source frozen at intake can vanish or lock by convert time —
            // now-missing (`NotFound`) → `Gone`; permission / lock / other IO → `Unreadable`, matching the
            // `outcome::read_failure_to_error_kind` split (the §1.1 invariant).
            TransformError::Read(error) => {
                if error.kind() == io::ErrorKind::NotFound {
                    ConversionErrorKind::Gone
                } else {
                    ConversionErrorKind::Unreadable
                }
            }
            TransformError::Write(_) => ConversionErrorKind::WriteFailed,
        }
    }
}

/// The terminal state of a §3.5.6 native transform pass (P3.44): the pass ran to the end, or the cooperative
/// §1.7 cancel poll stopped it at a chunk boundary. A cancel is NOT a [`TransformError`] (it is no failure) —
/// the §1.7 executor maps it to `InvocationResult::Cancelled`, the "cleanly discards the one in progress"
/// guarantee reached cooperatively (§1.7 InProcessNative sub-case), with the partial `out_tmp` discarded on
/// drop and no §2.1 atomic publish. [Build-Session-Entscheidung: P3.44]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransformStatus {
    /// Every record was written and the writer flushed — the item Succeeded.
    Completed,
    /// The cooperative cancel poll fired, in the look before the pass or at a chunk boundary in it. The `out_tmp`
    /// holds an empty or partial, un-published `.part` temp discarded on drop (no atomic publish runs, §2.1/§3.2.2).
    Cancelled,
}

impl TransformError {
    /// The underlying I/O error for a read/write failure — the §7.5 diagnostic-log detail the §1.7 executor
    /// (P3.43-P3.45) records alongside the surfaced §2.8 kind (which carries no raw detail — SSOT *no stack
    /// traces*). `None` for the content failures (NotText / Malformed / AmbiguousDelimiter), which have no I/O
    /// source. [Build-Session-Entscheidung: P3.41]
    pub fn io_source(&self) -> Option<&io::Error> {
        match self {
            TransformError::Read(error) | TransformError::Write(error) => Some(error),
            TransformError::NotText
            | TransformError::Malformed
            | TransformError::AmbiguousDelimiter => None,
        }
    }
}

/// The N-KB chunk granularity for the §1.7 `InProcessNative` self-reported progress (§1.11): the native
/// CSV/TSV transform emits one `bytes_processed / source_size` fraction each time it crosses a
/// `PROGRESS_CHUNK_BYTES` boundary (P3.44's cooperative cancel will poll the token at the SAME granularity).
/// N = 100 KiB, so this value is ALSO the §1.7 "sub-100-KB → single 1.0 tick" gate: a source whose DECODED
/// text is smaller than one chunk crosses no boundary and emits only the final completion tick,
/// wire-indistinguishable from `CoarseSpawnDone` (the fraction, boundary + gate all share the decoded-text
/// unit — for the dominant UTF-8 case decoded text == source bytes). [Build-Session-Entscheidung: P3.43]
const PROGRESS_CHUNK_BYTES: usize = 100 * 1024;

/// The bounded-channel capacity for the §1.7 `InProcessNative` progress bridge (the InProcessNative sub-case):
/// the transform's `progress_tx.blocking_send` fractions cross from the blocking worker to §1.7's async
/// `Receiver` through this bounded `mpsc` channel, so a slow consumer applies natural back-pressure (the
/// blocking worker parks on a full buffer; fractions coalesce, memory stays bounded) rather than growing
/// unboundedly. Small — the native engine emits few ticks and the async drain keeps up. [Build-Session-Entscheidung: P3.43]
const PROGRESS_CHANNEL_CAPACITY: usize = 16;

/// Run the §3.5.6 native CSV/TSV transform (P3.41): read `source`, re-detect its encoding + delimiter, and
/// stream it to `out` at the `target` delimiter with RFC-4180 re-quoting, self-reporting progress via
/// `on_progress` (P3.43).
///
/// **§3.5.6 record pass:** the source is read into memory + decoded to UTF-8 (no BOM), then each RFC-4180
/// record is parsed at the source delimiter and re-written at the target delimiter — the `csv` writer quotes
/// only fields containing the new delimiter / a quote / a newline (RFC-4180 `QuoteStyle::Necessary`), so every
/// field's VALUE is preserved byte-for-byte (incl. a leading `= + - @` — the CSV-injection-safe literal
/// preservation, §3.5.6, bound by G32 at P3.42). Output line terminator = LF (`\n`)
/// [Build-Session-Entscheidung: P3.41] — deterministic + cross-platform (the P3.61 `sha256` determinism
/// sub-assertion), never the RFC-4180 CRLF.
/// A file that knows no quoting is read without it, line by line ([`knows_no_quoting`]).
///
/// **Progress (§1.7/§1.11 InProcessFraction, P3.43):** the read is **whole-file-buffered** (the §1.10 preflight
/// bounds the size), so the `bytes_processed / source_size` progress fraction is derived from the `csv` reader's
/// decoded-text position — a faithful 0→1 proxy for source-byte progress (exact at both endpoints, monotonic,
/// since processing is linear in both). `on_progress` is called with that fraction each time the reader crosses
/// a [`PROGRESS_CHUNK_BYTES`] boundary, plus a final `1.0` completion tick; a source whose decoded text is below
/// one chunk crosses no boundary and emits ONLY the final `1.0` (§1.7 "sub-100-KB → single tick"). `on_progress`
/// fires only on the
/// success path — a failed OR cancelled transform surfaces no completion tick. And `source` MUST be a
/// regular file: the FIFO / blocking-read pre-open type-check is the P3.49 read-path wiring's job (§2.12.4),
/// and the wall-clock / wedged-read time bound is P3.45 — this pass owns neither.
///
/// **Cooperative cancel (§1.7 InProcessNative sub-case, P3.44):** `should_cancel` is polled at **every chunk
/// boundary** — the same granularity as the progress tick. On a `true` poll the pass stops mid-stream and
/// returns [`TransformStatus::Cancelled`]; the caller drops the partial `out_tmp` (deleted on drop, §3.2.2)
/// and reports `Cancelled` with no §2.1 publish. A completed pass returns [`TransformStatus::Completed`].
/// The look before the pass polls too, at every 1,024th step ([`knows_no_quoting`]). Below one chunk neither does.
pub fn csv_tsv_transform(
    source: &Path,
    target: CsvTsvTarget,
    out: impl Write,
    on_progress: &mut impl FnMut(f32),
    should_cancel: &mut impl FnMut() -> bool,
) -> Result<TransformStatus, TransformError> {
    let bytes = std::fs::read(source).map_err(TransformError::Read)?;
    transform_bytes(&bytes, target, out, on_progress, should_cancel)
}

/// The pure byte→byte core of [`csv_tsv_transform`] (source bytes in, transformed bytes out) — the transform
/// LOGIC, separated from the file read so it is unit-testable over byte literals. Self-reports `bytes_processed
/// / source_size` progress through `on_progress` (P3.43) and polls `should_cancel` at each chunk boundary
/// (P3.44); see [`csv_tsv_transform`] for the fraction basis + the cooperative-cancel contract.
/// `pub(crate)` since P3.87: the crate-root `fuzz_api::csv_tsv_transform` wrapper drives exactly this
/// byte-level entry (the G48 fuzz surface — untrusted bytes, no file read), crate-internal only.
/// [Build-Session-Entscheidung: P3.41]
pub(crate) fn transform_bytes(
    bytes: &[u8],
    target: CsvTsvTarget,
    out: impl Write,
    on_progress: &mut impl FnMut(f32),
    should_cancel: &mut impl FnMut() -> bool,
) -> Result<TransformStatus, TransformError> {
    // Re-detect over the SAME §1.2 bounded header window intake used (`classify_encoding`/`classify_delimiter`
    // sample <= MAX_HEADER_WINDOW), so the transform's re-detection matches the freeze's Recognized verdict.
    // Index-FREE (`get(..).unwrap_or`) — the same defense-in-depth §2.12.4 groups this in-core untrusted-byte
    // transform with the `crate::detection` sniffs: a short source (< the window) uses the whole buffer.
    let header = bytes.get(..MAX_HEADER_WINDOW).unwrap_or(bytes);
    let encoding = classify_encoding(header).ok_or(TransformError::NotText)?;

    // Decode to UTF-8 with the detected encoding. `decode` handles + strips the BOM; `had_errors` is true iff a
    // malformed sequence was replaced with U+FFFD — §2.10.2 "fail clearly, never emit mojibake".
    let (text, _, had_errors) = encoding.decode(bytes);
    if had_errors {
        return Err(TransformError::Malformed);
    }

    let source_delimiter = match classify_delimiter(header, encoding, None) {
        DelimiterClass::Detected(delimiter) => delimiter_byte(delimiter),
        DelimiterClass::Ambiguous => return Err(TransformError::AmbiguousDelimiter),
    };

    // One look over the text comes first: does the file know quoting at all? It asks for a Cancel at every 1,024th
    // step, and below one chunk not at all, like the pass. After a Cancel its answer is worth nothing.
    let (mut asked, mut cancelled) = (0_usize, false);
    let quoting = !knows_no_quoting(&text, char::from(source_delimiter), &mut || {
        asked += 1;
        cancelled |=
            text.len() >= PROGRESS_CHUNK_BYTES && asked.is_multiple_of(1024) && should_cancel();
        cancelled
    });
    if cancelled {
        return Ok(TransformStatus::Cancelled);
    }

    // RFC-4180 read at the source delimiter → write at the target delimiter. `flexible(true)` on BOTH tolerates
    // a ragged field count (a real-world CSV edge, spreadsheets.md) rather than erroring; `has_headers(false)`
    // treats every record uniformly (the header row is data to re-delimit, not a schema). `ByteRecord`
    // preserves field VALUE bytes exactly (the decode above already produced valid UTF-8).
    let mut reader = csv::ReaderBuilder::new()
        .delimiter(source_delimiter)
        .quoting(quoting)
        .has_headers(false)
        .flexible(true)
        .from_reader(text.as_bytes());
    let mut writer = csv::WriterBuilder::new()
        .delimiter(target.delimiter())
        .terminator(csv::Terminator::Any(b'\n'))
        .quote_style(csv::QuoteStyle::Necessary)
        .flexible(true)
        // It grows with the text, so that the time does no more than that, whatever stands in it.
        .buffer_capacity((text.len() / 64).max(8192))
        .from_writer(out);

    // §1.7/§1.11 self-reported progress (P3.43): emit `bytes_processed / source_size` each time the reader
    // crosses a PROGRESS_CHUNK_BYTES boundary. The fraction, the boundary, AND the small-input gate are all
    // measured on the DECODED-TEXT byte position/length (`text_len`) — a faithful 0→1 proxy for source-byte
    // progress (identical for the dominant UTF-8 case, monotonic + endpoint-exact otherwise; and processing
    // time is proportional to the decoded text, not the raw source, so the gate belongs on `text_len`, NOT
    // `bytes.len()`, or a shrinking/expanding encoding would mis-gate — §1.11 "real progress, working not
    // hung"). `report_chunks` gates the intermediate ticks: a sub-chunk decoded text crosses no boundary →
    // only the final 1.0 below (§1.7 "sub-100-KB → single tick"). Ticks are gated `< text_len` (position) and
    // `< 1.0` (value) so the sole 1.0 emitted is the final completion tick, never a duplicate at EOF.
    let text_len = text.len() as u64;
    let report_chunks = text_len >= PROGRESS_CHUNK_BYTES as u64;
    let mut next_boundary = PROGRESS_CHUNK_BYTES as u64;

    let mut record = csv::ByteRecord::new();
    loop {
        // The byte-level invalid-bytes failure is already handled above (`had_errors` → Malformed). The `csv`
        // reader itself parses PERMISSIVELY here (a `ByteRecord` never re-validates UTF-8, and `flexible(true)`
        // suppresses the unequal-field-count error over an in-memory source that cannot I/O-fail), so its `Err`
        // arm is a DEFENSIVE catch for an unexpected reader fault (mapped to `Malformed`), not reached in
        // practice. A write error is an out_tmp I/O failure. Either way the pass stops with no partial publish
        // (the §2.1 temp is discarded on drop).
        match reader.read_byte_record(&mut record) {
            Ok(true) => {
                writer
                    .write_byte_record(&record)
                    .map_err(|error| TransformError::Write(io::Error::other(error)))?;
                if report_chunks {
                    let position = reader.position().byte();
                    if position >= next_boundary && position < text_len {
                        // `< 1.0` guards the rare case where an intermediate rounds up to exactly 1.0f32
                        // (text_len > ~16 MiB with a boundary a few bytes before EOF) — it must never pre-empt
                        // the sole final 1.0. The boundary still advances past `position` either way.
                        let fraction = (position as f64 / text_len as f64) as f32;
                        if fraction < 1.0 {
                            on_progress(fraction);
                        }
                        while next_boundary <= position {
                            next_boundary =
                                next_boundary.saturating_add(PROGRESS_CHUNK_BYTES as u64);
                        }
                        // Cooperative cancel (§1.7 InProcessNative sub-case, P3.44): poll at the SAME chunk
                        // boundary as progress. On cancel, stop mid-stream and return Cancelled — the caller
                        // drops the partial out_tmp (§3.2.2) and runs no §2.1 publish. No final 1.0 tick fires
                        // (the item is Cancelled, not done). A sub-chunk source crosses no boundary, so it is
                        // effectively instant and completes before a cancel is polled.
                        if should_cancel() {
                            return Ok(TransformStatus::Cancelled);
                        }
                    }
                }
            }
            Ok(false) => break,
            Err(_) => return Err(TransformError::Malformed),
        }
    }
    writer.flush().map_err(TransformError::Write)?;
    // The completion tick (§1.11): the sole 1.0, and — for a sub-chunk source — the only tick emitted.
    on_progress(1.0);
    Ok(TransformStatus::Completed)
}

/// The literal delimiter byte a [`Delimiter`] splits on — the source delimiter for the `csv` reader (all four
/// §1.2 candidates are ASCII). [Build-Session-Entscheidung: P3.41]
const fn delimiter_byte(delimiter: Delimiter) -> u8 {
    match delimiter {
        Delimiter::Comma => b',',
        Delimiter::Semicolon => b';',
        Delimiter::Tab => b'\t',
        Delimiter::Pipe => b'|',
    }
}

/// Did whoever wrote `text` know no quoting? Then a `"` at the start of a cell wraps nothing (`"5 inch`), and the
/// RFC-4180 reader would take the rows below it into that cell, without an error. Read without quoting, a cell that
/// somebody did wrap shows its marks, and falls apart where a separator or a line end stands in it. So the look weighs
/// one against the other, as spreadsheets.md has it (*CSV*, *A `"` that wraps nothing*). A complete RFC-4180 file never
/// falls under it.
///
/// The text is a stranger's: nothing is copied, and the work grows with its size alone. At every mark, every line and
/// every separator or line end inside of marks `stop` is asked. Once it has said yes it says so again, as a Cancel
/// does, and the answer is worth nothing.
fn knows_no_quoting<'a>(text: &'a str, separator: char, stop: &mut impl FnMut() -> bool) -> bool {
    // The reader skips a byte order mark that is still there, so a mark behind it opens a cell.
    let text = text.trim_start_matches('\u{feff}');
    let edges = ['\r', '\n', separator];
    let blank = |sign: char| sign.is_whitespace() && !edges.contains(&sign);
    let cell = |text: &'a str| text.split(edges).next().unwrap_or_default().trim();
    let separators = |line: &str| line.matches(separator).count();
    let mut lines = text.split(['\r', '\n']);
    let head = lines.find(|line| !line.is_empty()).unwrap_or_default();
    if head.split(separator).any(|name| name.starts_with('"')) {
        return false;
    }
    // Counted in cells: what the lone marks take, what would fall apart, what keeps its mark and what shows its marks.
    let (mut back, mut torn, mut kept, mut shown) = (0, 0, 0, 0);
    let mut rest = text;
    while let Some((before, held)) = rest.split_once('"') {
        if stop() {
            return false;
        }
        rest = held;
        // Behind an edge it opens a cell. The text itself cannot begin with such a mark: no cell of the first row does.
        if before.ends_with(edges) {
            // On to the next mark that is not doubled.
            let (mut next, mut twice) = (held.split_once('"'), false);
            while let Some(more) = next.and_then(|(_, behind)| behind.strip_prefix('"')) {
                if stop() {
                    return false;
                }
                (next, twice) = (more.split_once('"'), true);
            }
            // The reader goes on behind it, and so does the look.
            let (until, behind) = next.unwrap_or_default();
            rest = behind;
            let inside = held.get(..held.len() - rest.len()).unwrap_or_default();
            let text_follows = !cell(rest).is_empty();
            let lone = text_follows || next.is_none();
            // As many cells end between the two marks. An edge with nothing but white space between it and the one
            // before it ends none: an empty cell or line is no loss, and CR LF is one end. Nor is a cell of marks alone,
            // like `""`, where a lone mark takes it. In a wrapped text it counts: there the marks are text.
            let ends = inside.match_indices(edges).take_while(|_| !stop());
            let cells = ends
                .filter(|&(at, _)| {
                    let before = inside.get(..at).unwrap_or_default();
                    let empty = |sign: char| blank(sign) || (lone && sign == '"');
                    !before.trim_end_matches(empty).ends_with(edges)
                })
                .count();
            if lone {
                // It wraps nothing. The cell keeps its mark, unless one stands at its end, too: a program that wraps
                // every text may have left those inside as they were.
                back += cells;
                kept += usize::from(text_follows && !cell(held).ends_with('"'));
                // The next mark may be the first one of a wrapped cell.
                shown += usize::from(until.ends_with(edges) && cell(rest).ends_with('"'));
            } else {
                // Where an edge stands in it, it falls apart with all it holds, at least into two. Only who knows
                // quoting doubles a mark: such a cell shows its marks twice.
                torn += if cells > 0 { cells.max(2) } else { 0 };
                shown += 1 + usize::from(twice);
            }
        }
    }
    // Marks never outweigh what falls apart, and neither do as many cells: those may be the lines of one damaged text.
    // In two columns with a comma nothing may fall apart at all: there a line like `Salem, OR` passes for a row.
    // The lines come last: a file without a lone mark is through before they are counted.
    let width = separators(head);
    back + kept > 0
        && (torn == 0 || (back > torn && (width, separator) != (1, ',')))
        && back + kept >= torn + shown
        && lines.all(|line| !stop() && (line.is_empty() || separators(line) == width))
}

// ─── §3.5.6 CSV-injection literal-preservation rule — the G31/G32 reader-side check (P3.42) ─────────────
// [Build-Session-Entscheidung: P3.42] The §3.5.6 "leading `= + - @` stay literal text" guarantee is already
// satisfied BY CONSTRUCTION by the P3.41 transform (`ByteRecord` preserves field bytes, and RFC-4180
// re-quoting keeps a delimiter/quote/newline-bearing injection cell one field) — the transform NEVER prefixes
// or mangles an injection cell (the §3.5.6 rule is literal PRESERVATION, NOT OWASP `'`-prefix neutralisation,
// which would alter data + break no-harm). This box makes that rule an ASSERTABLE, reusable READER-SIDE
// primitive: the behaviour the G31 per-format structural-reader clause specifies ("the corpus's leading
// `=`/`+`/`@` injection cells preserved literally as text", build-gates §6) and G32's (b) output-validity leg
// reuses, bound over the §6.4.5 corpus by P3.62 (`needs:` P3.61's injection fixture + this checker). Governed
// BY G31 (+ G32's (b) reuse) — it does NOT author a new gate; the `· G31 G32` markers name the gates this rule
// feeds. Production-dead BY DESIGN under the module dead_code expect — a test-side output-validity reader
// whose only callers are cfg(test): the `transform_tests` and, since P3.62, the §6.4.3 per-pair corpus
// binding below. A test caller never flips production dead-ness, so the old phrasing that bounded the
// dead-ness by P3.62 was the wrong shape as well as stale. [Corrected by the G7 check-29 calibration
// (Co-Pilot, 2026-08-30)]

/// A §3.5.6 CSV-injection literal-preservation violation (P3.42): an expected injection cell — a leading
/// `= + - @` field value — that did NOT survive as a literal field value in the transform OUTPUT.
#[derive(Debug, PartialEq, Eq)]
pub struct InjectionCellNotPreserved {
    /// The source injection cell (a field value) that is absent or mangled in the output.
    pub cell: Vec<u8>,
}

/// Assert the §3.5.6 CSV-injection literal-preservation RULE on a transform OUTPUT — the reader-side rule the
/// G31 per-format structural-reader clause specifies (reused by G32's (b) output-validity leg), bound over the
/// §6.4.5 corpus by P3.62: read `output` with a real RFC-4180 reader at `target_delimiter` and verify each
/// `injection_cell` (a known source `= + - @`-leading value) re-appears as a LITERAL field value — the exact
/// bytes, as ONE field: never split by the new delimiter, merged, re-quoted-away, prefixed, or otherwise
/// re-interpreted ("CSV-injection non-execution on the OUTPUT side", §3.5.6). Reading back with a REAL parser
/// (never a bare field-count parity) is the G31/G32 semantic. Returns `Err` naming the FIRST cell not preserved.
///
/// This is a PRESENCE check (position-independent — the cell survives as SOME literal field), sound because
/// P3.62 composes it with G31's own parseability + `output != input` + size-plausibility legs, and the caller
/// passes distinctive known corpus cells. The P3.41 transform satisfies the rule by construction; this box
/// makes it an assertable primitive, and P3.62 binds it over the injection fixture (P3.61).
/// [Build-Session-Entscheidung: P3.42]
pub fn assert_injection_cells_preserved(
    output: &[u8],
    target_delimiter: u8,
    injection_cells: &[&[u8]],
) -> Result<(), InjectionCellNotPreserved> {
    let mut reader = csv::ReaderBuilder::new()
        .delimiter(target_delimiter)
        .has_headers(false)
        .flexible(true)
        .from_reader(output);
    // Collect every output field's EXACT bytes. A read error means the output is not parseable as RFC-4180 (a
    // separate G31 output-validity failure); here it simply stops collection, so any not-yet-seen injection
    // cell surfaces below as a violation.
    let mut fields: Vec<Vec<u8>> = Vec::new();
    let mut record = csv::ByteRecord::new();
    while reader.read_byte_record(&mut record).unwrap_or(false) {
        fields.extend(record.iter().map(|field| field.to_vec()));
    }
    for &cell in injection_cells {
        if !fields.iter().any(|field| field.as_slice() == cell) {
            return Err(InjectionCellNotPreserved {
                cell: cell.to_vec(),
            });
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    use crate::domain::{complete_kind_list, Confidence, DetectionOutcome, ItemId};

    // §6.4.1 unit (G15): the §0.6/§3.2 `EngineId` WIRE form (P2.13) — the stable discriminant rides
    // `EngineStatus.id` in the C12 `EngineHealth` return (§7.2). Pinned to its lowercase wire string per
    // variant (the §3.2 `id()` "ffmpeg"/"libreoffice" convention). The list is COMPLETE by construction:
    // `complete_kind_list!` generates an exhaustive match from it, so a variant added to `EngineId` and not
    // pinned here is a compile error (the P4.33 class closure — a hand-written list beside a hand-written
    // match could fall behind the enum). A SERIALIZE pin (EngineId is outbound-only — no round-trip).
    // [Test-Change: P4.33 — old-obsolete+new-correct, §3.2: the inline array + separate exhaustive fn were
    // replaced by the list-driven match `complete_kind_list!` generates; the wire pins are unchanged.]
    complete_kind_list!(
        ENGINE_ID_WIRE_NAMES, engine_id_wire_list_is_complete: EngineId = [
            FFmpeg => "ffmpeg",
            FFprobe => "ffprobe",
            LibreOffice => "libreoffice",
            Poppler => "poppler",
            Pandoc => "pandoc",
            ImageMagick => "imagemagick",
            ImageCore => "imagecore",
            NativeCsvTsv => "nativecsvtsv",
        ],
    );

    #[test]
    fn engine_id_wire_form_is_lowercase() {
        let all = ENGINE_ID_WIRE_NAMES;
        assert_eq!(
            all.len(),
            8,
            "§0.6: EngineId is exactly the eight bundled-engine discriminants (Ghostscript not shipped v1)"
        );
        for &(id, wire) in all {
            assert_eq!(
                serde_json::to_string(&id).expect("EngineId serializes"),
                format!("\"{wire}\""),
                "§0.6/§3.2: each EngineId serializes to its lowercase wire discriminant"
            );
        }
    }

    // §6.4.1 unit (G15): `EngineId` is usable as the §0.9 `HashMap<EngineId, bool>` serialised-flag key
    // (the Hash derive's contract) — the path the pool reads `serialised_only` through. Pins that distinct
    // ids are distinct keys and a lookup returns the stored flag.
    #[test]
    fn engine_id_keys_a_serialised_flag_map() {
        let mut serialised: HashMap<EngineId, bool> = HashMap::new();
        serialised.insert(EngineId::LibreOffice, true);
        serialised.insert(EngineId::FFmpeg, false);
        assert_eq!(serialised.get(&EngineId::LibreOffice), Some(&true));
        assert_eq!(serialised.get(&EngineId::FFmpeg), Some(&false));
        assert_eq!(
            serialised.get(&EngineId::Poppler),
            None,
            "§0.9: an unregistered EngineId is absent from the serialised-flag map"
        );
    }

    // §6.4.1 unit (G15): the §0.6/§3.2 `EngineDescriptor` holds its `EngineId` + `serialised_only` +
    // `EngineKind` (P2.13) — exercises the internal descriptor + `EngineKind` so the test build is
    // dead-code-clean. LibreOffice is the `serialised_only` Subprocess; the native CSV/TSV engine is the
    // sole `InProcessNative`.
    #[test]
    fn engine_descriptor_holds_id_serialised_flag_and_kind() {
        let office = EngineDescriptor {
            id: EngineId::LibreOffice,
            serialised_only: true,
            kind: EngineKind::Subprocess,
        };
        assert_eq!(office.id, EngineId::LibreOffice);
        assert!(
            office.serialised_only,
            "§0.9: LibreOffice is the serialised_only engine"
        );
        assert_eq!(office.kind, EngineKind::Subprocess);

        let csv = EngineDescriptor {
            id: EngineId::NativeCsvTsv,
            serialised_only: false,
            kind: EngineKind::InProcessNative,
        };
        assert_eq!(
            csv.kind,
            EngineKind::InProcessNative,
            "§3.5.6/§2.12.4: the native CSV/TSV engine is the sole InProcessNative"
        );
        assert!(!csv.serialised_only);
    }

    // ─── P4.21: the §0.9 per-engine parallelism row (`Engine::parallelism`) ──

    // The COMPILE-TIME §0.9 CLASSIFICATION LOCK: every `EngineId` is mapped to the row(s) §0.9's engine
    // table allows that engine to declare, so a NEW engine variant cannot be added without deciding its
    // §0.9 row here — the no-silent-default discipline the REQUIRED (undefaulted) trait method exists for,
    // and the same compile-time exhaustive-match discipline as the `complete_kind_list!` pins above. FFmpeg is the
    // one id §0.9 gives TWO rows (video re-encode 1–2 vs audio / extract-audio / remux up to the degree),
    // which is precisely why the seam is per-JOB rather than a per-engine descriptor field.
    fn allowed_parallelism_rows(id: EngineId) -> &'static [EngineParallelism] {
        match id {
            // §0.9: "FFmpeg (video re-encode) | low — 1–2" AND "FFmpeg (audio / extract-audio / remux) |
            // up to global degree" — the operation split. A probe-requiring job declares the WORST case.
            EngineId::FFmpeg => &[
                EngineParallelism::VideoReencode,
                EngineParallelism::UpToGlobalDegree,
            ],
            // The §3.2.1 probe binary — a light, short-lived `CoarseSpawnDone` sub-invocation; §0.9 lists no
            // cap for it.
            EngineId::FFprobe => &[EngineParallelism::UpToGlobalDegree],
            // §0.9 serialises LibreOffice through its OWN dedicated single-permit semaphore (P4.22), reached
            // from `descriptor().serialised_only`; on the GLOBAL-degree axis it is an ordinary one-permit
            // job ("non-serialised engines acquire only the global degree permit" ⇒ a serialised one
            // acquires that AND its own). The two axes are orthogonal — see `crate::pool::EngineParallelism`.
            EngineId::LibreOffice => &[EngineParallelism::UpToGlobalDegree],
            // §0.9: "poppler / pandoc | up to global degree | light, short-lived".
            EngineId::Poppler | EngineId::Pandoc => &[EngineParallelism::UpToGlobalDegree],
            // §0.9: "Image core (vips/heif/avif/svg) | up to global degree" — per item, bounded-memory,
            // one short-lived worker per item. ImageMagick is the NON-TRAIT delegate INSIDE that worker
            // (§3.5.5), never dispatched on its own, so it inherits the image core's row.
            EngineId::ImageMagick | EngineId::ImageCore => &[EngineParallelism::UpToGlobalDegree],
            // §0.9: "native CSV/TSV (in-Rust, no subprocess) | up to global degree (worker threads)".
            EngineId::NativeCsvTsv => &[EngineParallelism::UpToGlobalDegree],
        }
    }

    // §6.4.1 unit (G15): the §0.9 row of the ONE engine registered today — "native CSV/TSV (in-Rust, no
    // subprocess) | up to global degree (worker threads) | trivial cost", so a native job is bounded only by
    // the global degree and the §1.10 memory factor. Both orderings of its single `CSV ↔ TSV` pair sit on
    // that row, and the descriptor leg pins the ORTHOGONALITY of the two §0.9 concurrency axes: this engine
    // is neither capped (the per-engine term) nor serialised (the dedicated single-permit semaphore).
    #[test]
    fn the_native_engine_declares_the_0_9_up_to_global_degree_row() {
        let item = csv_dropped_item();
        assert_eq!(
            NativeCsvTsvEngine.parallelism(&item, TargetId::Format(FormatId::Tsv)),
            EngineParallelism::UpToGlobalDegree,
            "§0.9: native CSV/TSV runs up to the global degree — no per-engine cap"
        );
        assert_eq!(
            NativeCsvTsvEngine.parallelism(&item, TargetId::Format(FormatId::Csv)),
            EngineParallelism::UpToGlobalDegree,
            "§0.9: both directions of the one owned pair sit on the same row"
        );
        assert!(
            !NativeCsvTsvEngine.descriptor().serialised_only,
            "§0.9: the per-engine-cap axis and the serialised axis are orthogonal — this engine is on \
             neither"
        );
    }

    // §6.4.1 unit (G15): every engine the §3.2.3 startup registry actually holds declares a row the §0.9
    // table sanctions for its `EngineId`. Walking the registry (rather than a hand-listed set) means a
    // future P5–P7 engine is covered the moment it registers, and the exhaustive `allowed_parallelism_rows`
    // match above is what forces its §0.9 classification to be decided at all.
    #[test]
    fn every_registered_engine_declares_a_0_9_sanctioned_parallelism_row() {
        let registry = engine_registry().expect("§3.2.3: the startup registry builds");
        let item = csv_dropped_item();
        let registered: Vec<EngineId> = registry.serialised_flags().keys().copied().collect();
        assert!(
            !registered.is_empty(),
            "§3.2.3: the startup registry holds at least one engine — an empty walk would pass vacuously"
        );
        for id in registered {
            let engine = registry
                .engine(id)
                .expect("§3.2.3: a registered id resolves to its engine");
            let row = engine.parallelism(&item, TargetId::Format(FormatId::Tsv));
            assert!(
                allowed_parallelism_rows(id).contains(&row),
                "§0.9: {id:?} declared {row:?}, which is not a row §0.9's engine table gives it"
            );
        }
    }

    // ─── P4.23: §1.7's InProcessNative permit model, as ONE assertion over the live paths ──

    // §6.4.1 unit (G15): §1.7's `InProcessNative` sub-case closes with a single sentence about this engine's
    // place in the §0.9 pool — "it runs on the §0.9 pool **up to the global degree**, on dedicated worker
    // threads … It **holds a global-degree permit like any other job**; it has **no** `serialised_only` lane."
    // Each clause is carried by a DIFFERENT live data path, and each is separately regressed elsewhere (the
    // P4.21 row, the P4.22 lanes, the P4.23 pool legs). This test is the one place they are read TOGETHER, so
    // the §1.7 sentence cannot decay by having one of its three halves quietly flipped: it composes those
    // legs rather than re-proving them.
    #[tokio::test]
    async fn the_native_engine_matches_the_1_7_in_process_native_permit_model() {
        let registry = engine_registry().expect("§3.2.3: the startup registry builds");
        let item = csv_dropped_item();

        // (1) "up to the global degree" — no per-engine cap term (§0.9's native-CSV/TSV row, P4.21).
        assert_eq!(
            NativeCsvTsvEngine.parallelism(&item, TargetId::Format(FormatId::Tsv)),
            EngineParallelism::UpToGlobalDegree,
            "§1.7: the in-core engine runs UP TO THE GLOBAL DEGREE — it declares no per-engine cap"
        );
        assert_eq!(
            EngineParallelism::UpToGlobalDegree.per_engine_cap(),
            None,
            "§1.7/§0.9: … and that row really is the absence of a cap, not a cap that happens to equal the \
             degree"
        );

        // (2) "no `serialised_only` lane" — both halves of the §0.9 serialised axis (P4.5 flag, P4.22 lane).
        assert_eq!(
            registry.serialised_flags().get(&EngineId::NativeCsvTsv),
            Some(&false),
            "§1.7: the in-core engine is NOT serialised_only"
        );
        assert!(
            registry
                .serialised_lanes()
                .acquire(&EngineId::NativeCsvTsv)
                .await
                .expect("§0.9: the lane set is open")
                .is_none(),
            "§1.7: … so it has NO dedicated lane to acquire — the second half of §0.9's \
             'non-serialised engines acquire only the global degree permit'"
        );

        // (3) "holds a global-degree permit like any other job" — the two clauses above leave the global
        // permit as the ONE thing this engine takes, which is exactly what makes it ordinary. Asserted as the
        // conjunction rather than a fourth mechanism: an engine with no cap and no lane is, by construction,
        // bounded by the global degree alone (the `crate::pool` legs prove that bound bites on this lane).
        assert_eq!(
            EngineKind::InProcessNative,
            NativeCsvTsvEngine.descriptor().kind,
            "§1.7/§3.5.6: and it is the ONE engine this sub-case is written for — if a second \
             InProcessNative engine ever registers, this whole sentence needs re-reading for it too"
        );
    }

    // §6.4.1 unit (G15): the §3.2.2 `Platform` WIRE form (P2.132) — the leaf rides `AppInfo.platform` in
    // the C11 `get_app_info` return (§7.2.3). Pinned to its camelCase wire string per variant (the §0.6
    // "camelCase on the wire" default its `AppInfo` embedder carries). The list is COMPLETE by construction
    // (`complete_kind_list!`, the P4.33 class closure): a fourth `Platform` variant not pinned here is a
    // compile error at the generated match. A SERIALIZE pin (Platform is outbound-only — no round-trip).
    // [Test-Change: P4.33 — old-obsolete+new-correct, §3.2.2: the inline array + separate exhaustive fn were
    // replaced by the list-driven match `complete_kind_list!` generates; the wire pins are unchanged.]
    complete_kind_list!(
        PLATFORM_WIRE_NAMES, platform_wire_list_is_complete: Platform = [
            Win => "win",
            MacOS => "macOS",
            Linux => "linux",
        ],
    );

    #[test]
    fn platform_wire_form_is_camel_case() {
        let all = PLATFORM_WIRE_NAMES;
        assert_eq!(
            all.len(),
            3,
            "§3.2.2: Platform is exactly the three shipped desktop OSes (no mobile/web/CLI build in v1)"
        );
        for &(platform, wire) in all {
            assert_eq!(
                serde_json::to_string(&platform).expect("Platform serializes"),
                format!("\"{wire}\""),
                "§0.6/§3.2.2: each Platform serializes to its camelCase wire discriminant"
            );
        }
    }

    // §6.4.1 unit (G15): the §7.2.3 `AppInfo` WIRE form (P2.112) — the C11 `get_app_info` return. Pins the
    // camelCase field keys (version / buildId / platform / thirdPartyNotice) + the nested `Platform`
    // discriminant, the §0.6 "camelCase on the wire" convention every §0.6/§7.2 DTO carries; asserts the
    // snake_case keys are ABSENT (only camelCase reaches the wire). A SERIALIZE pin (AppInfo is
    // outbound-only — no round-trip); constructing the full 4-field struct keeps the TEST build
    // dead-code-clean and locks the field set (a field add/remove breaks this constructor at compile time).
    #[test]
    fn app_info_wire_form_is_camelcase() {
        let info = AppInfo {
            version: "1.0.0".to_owned(),
            build_id: "ci-0000000".to_owned(),
            platform: Platform::MacOS,
            third_party_notice: "Third-party licenses.".to_owned(),
        };
        let json = serde_json::to_value(&info).expect("AppInfo serializes");
        assert_eq!(json["version"], "1.0.0", "§7.2.3: version rides verbatim");
        assert_eq!(
            json["buildId"], "ci-0000000",
            "§0.6: build_id → camelCase buildId on the wire"
        );
        assert_eq!(
            json["platform"], "macOS",
            "§3.2.2: the nested Platform rides as its own camelCase discriminant"
        );
        assert_eq!(
            json["thirdPartyNotice"], "Third-party licenses.",
            "§0.6: third_party_notice → camelCase thirdPartyNotice on the wire"
        );
        assert!(
            json.get("build_id").is_none() && json.get("third_party_notice").is_none(),
            "§0.6: snake_case keys are NOT on the wire — camelCase only"
        );
    }

    // §6.4.1 unit (G15): the §3.2.2 `current_platform()` producer (P2.98) resolves the running `Platform` from
    // the compile target — the value that rides `AppInfo.platform` in the C11 `get_app_info` return (§7.2.3).
    // Runs on all three native CI legs (§6.4.4), pinning the per-OS cfg→variant mapping.
    #[test]
    fn current_platform_matches_the_compile_target() {
        let expected = if cfg!(target_os = "windows") {
            Platform::Win
        } else if cfg!(target_os = "macos") {
            Platform::MacOS
        } else {
            Platform::Linux
        };
        assert_eq!(
            current_platform(),
            expected,
            "§7.2.3/§3.2.2: current_platform() reflects the compile target (one artifact per OS, §1)"
        );
    }

    // §6.4.1 unit (G15): the §7.2.3 `AppInfo::gather()` producer (P2.98) assembles the real C11 payload from
    // in-process / in-bundle sources — the RELEASE-BLOCKING version + build_id (neither may ship empty) plus
    // the running platform and the bundled §3.7 notice. Read-back proof (test-strategy §0.2): the four fields
    // carry real values, not an empty shell.
    #[test]
    fn gather_assembles_the_real_appinfo_from_in_bundle_sources() {
        let info = AppInfo::gather();
        assert_eq!(
            info.version,
            env!("CARGO_PKG_VERSION"),
            "§7.2.3: version is the crate CARGO_PKG_VERSION (== app.package_info().version)"
        );
        assert!(
            !info.build_id.is_empty(),
            "§7.2.3: build_id is the §6 build.rs producer, never empty (the \"dev\" fallback locally)"
        );
        assert_eq!(
            info.platform,
            current_platform(),
            "§7.2.3: platform is the running compile target"
        );
        assert!(
            info.third_party_notice.contains("ConvertIA"),
            "§3.7: the bundled THIRD-PARTY-LICENSES.txt is embedded into thirdPartyNotice"
        );
    }

    // §6.4.1 unit (G15): the §7.2.3 `EngineStatus` WIRE form (P2.110) — one engine's row in the C12
    // `EngineHealth` return. Pins the camelCase field keys (id / present / integrityOk / runnable) + the
    // nested `EngineId` discriminant + the `runnable: Option<bool>` wire (Some → bool, None → null), the §0.6
    // "camelCase on the wire" convention every §0.6/§7.2 DTO carries; asserts the snake_case `integrity_ok`
    // key is ABSENT. A SERIALIZE pin (EngineStatus is outbound-only — no round-trip); constructing the full
    // 4-field struct keeps the TEST build dead-code-clean and locks the field set (a field add/remove breaks
    // this constructor at compile time).
    #[test]
    fn engine_status_wire_form_is_camelcase() {
        let probed = EngineStatus {
            id: EngineId::FFmpeg,
            present: true,
            integrity_ok: true,
            runnable: Some(false),
        };
        let json = serde_json::to_value(&probed).expect("EngineStatus serializes");
        assert_eq!(
            json["id"], "ffmpeg",
            "§0.6/§3.2: the nested EngineId rides as its lowercase discriminant"
        );
        assert_eq!(json["present"], true, "§7.2.3: present rides verbatim");
        assert_eq!(
            json["integrityOk"], true,
            "§0.6: integrity_ok → camelCase integrityOk on the wire"
        );
        assert_eq!(
            json["runnable"], false,
            "§7.2.3: runnable Some(false) → false on the wire (the probe ran)"
        );
        assert!(
            json.get("integrity_ok").is_none(),
            "§0.6: snake_case integrity_ok is NOT on the wire — camelCase only"
        );

        // §7.2.3: a skipped smoke probe → runnable None → JSON null, distinct from Some(false).
        let skipped = EngineStatus {
            id: EngineId::LibreOffice,
            present: true,
            integrity_ok: true,
            runnable: None,
        };
        let json = serde_json::to_value(&skipped).expect("EngineStatus serializes");
        assert!(
            json["runnable"].is_null(),
            "§7.2.3: runnable None (probe skipped) → null on the wire, distinct from Some(false)"
        );

        // §7.2.3: the negative/`Some(true)` arm — a missing engine whose smoke probe ran and passed the
        // binary check but is not runnable is impossible, but the field combination pins that `false` bools
        // ride as bare `false` and `runnable: Some(true)` rides as bare `true` (the passthrough arms the two
        // cases above don't cover).
        let missing = EngineStatus {
            id: EngineId::Poppler,
            present: false,
            integrity_ok: false,
            runnable: Some(true),
        };
        let json = serde_json::to_value(&missing).expect("EngineStatus serializes");
        assert_eq!(
            json["present"], false,
            "§7.2.3: present false rides as bare false"
        );
        assert_eq!(
            json["integrityOk"], false,
            "§7.2.3: integrity_ok false rides as bare false under the camelCase key"
        );
        assert_eq!(
            json["runnable"], true,
            "§7.2.3: runnable Some(true) → true on the wire"
        );
    }

    // §6.4.1 unit (G15): the §7.2.3 `EngineHealth` WIRE form (P2.111) — the C12 get_engine_health return.
    // Pins the camelCase field keys (engines / unavailableTargets / allCriticalOk) + the nested EngineStatus
    // rows + the nested externally-tagged TargetId, the §0.6 "camelCase on the wire" convention; asserts the
    // snake_case keys are ABSENT. Also exercises the §7.2.3 `[DECIDED]` NativeCsvTsv-synthesized row shape
    // (P2.111.2: `{ present: true, integrity_ok: true, runnable: Some(true) }`). A SERIALIZE pin
    // (EngineHealth is outbound-only — no round-trip); constructing the full struct locks the field set at
    // compile time (a field add/remove breaks this constructor).
    #[test]
    fn engine_health_wire_form_is_camelcase() {
        use crate::domain::UserFacingFormat;

        let health = EngineHealth {
            engines: vec![
                EngineStatus {
                    id: EngineId::FFmpeg,
                    present: true,
                    integrity_ok: true,
                    runnable: Some(true),
                },
                // §7.2.3/P2.111.2: the synthesized NativeCsvTsv always-available row.
                EngineStatus {
                    id: EngineId::NativeCsvTsv,
                    present: true,
                    integrity_ok: true,
                    runnable: Some(true),
                },
            ],
            unavailable_targets: vec![TargetId::Format(UserFacingFormat::Webp)],
            all_critical_ok: true,
        };
        let json = serde_json::to_value(&health).expect("EngineHealth serializes");
        assert_eq!(
            json["engines"][0]["id"], "ffmpeg",
            "§7.2.3: engines[] carries the per-engine EngineStatus rows"
        );
        assert_eq!(
            json["engines"][1]["id"], "nativecsvtsv",
            "§7.2.3/P2.111.2: the synthesized NativeCsvTsv row rides in engines[]"
        );
        assert_eq!(
            json["engines"][1]["runnable"], true,
            "§7.2.3/P2.111.2: the synthesized NativeCsvTsv row is always-available (runnable Some(true))"
        );
        assert_eq!(
            json["unavailableTargets"][0]["format"], "webp",
            "§0.6: unavailable_targets → camelCase unavailableTargets, each an externally-tagged TargetId"
        );
        assert_eq!(
            json["allCriticalOk"], true,
            "§0.6: all_critical_ok → camelCase allCriticalOk on the wire"
        );
        assert!(
            json.get("unavailable_targets").is_none() && json.get("all_critical_ok").is_none(),
            "§0.6: snake_case keys are NOT on the wire — camelCase only"
        );
    }

    // ─── P3.4: §3.2.2 plan-seam hull + §1.7 dispatch envelope/result + the dispatch ──
    //
    // The not(test) module dead-code expectation does NOT cover cfg(test), so a never-read field/variant would
    // red the TEST build under -D warnings — these tests read every field of every hull type (directly, or via
    // a derived `PartialEq` that reads all fields), so the test build stays dead-code-clean. The hull is LIVE
    // in the production build since P3.48: the conductor calls `Engine::plan()`, resolves the `PlanOutcome`
    // into an `Invocation`, wraps it in an `EngineInvocation` and dispatches it. [Corrected by P4.23]
    // [Corrected by P4.32] The former "still dead" remainder — the SUBPROCESS arms routing through
    // `run_confined` (authored P4.13) — is now WIRED: P4.32 resolves the §3.3.3 program path the arms hand
    // it, so the whole subprocess chain is reachable from the live `dispatch` root. What remains is
    // RUNTIME-unreachable-only: no subprocess engine is registered until P5–P7.

    // A canonical InProcessNative native-CSV/TSV `Invocation` — every field set (read by
    // `invocation_holds_the_seven_plan_seam_fields`).
    fn native_csv_invocation() -> Invocation {
        Invocation {
            program: EngineProgram::InProcessNative(EngineId::NativeCsvTsv),
            args: vec![OsString::from("--delimiter"), OsString::from("tab")],
            cwd: Some(PathBuf::from("scratch/run-0")),
            env: vec![(OsString::from("LC_ALL"), OsString::from("C"))],
            stdin: StdinPlan::None,
            progress: ProgressModel::InProcessFraction,
            out_tmp: None,
        }
    }

    // Wrap an arbitrary `EngineProgram` in a full `EngineInvocation` for the dispatch tests.
    fn engine_invocation(program: EngineProgram) -> EngineInvocation {
        EngineInvocation {
            job: JobId::from_index(0),
            engine: EngineId::NativeCsvTsv,
            plan: Invocation {
                program,
                args: Vec::new(),
                cwd: None,
                env: Vec::new(),
                stdin: StdinPlan::None,
                progress: ProgressModel::InProcessFraction,
                out_tmp: None,
            },
            cancel: CancellationToken::new(),
        }
    }

    // §6.4.1 unit (G15): the §3.2.2 `Invocation` holds its seven plan-seam fields (P3.4). Pins the §3.2.2
    // shape — InProcessNative program, argv, scratch cwd, isolated env, no-stdin, self-reported progress, and
    // `out_tmp: None` (every plan-time Invocation constructs None; §1.7 populates Some(temp) at spawn time for
    // an encode — the 2026-07-07 plan-seam ruling) — and reads every field so the test build is dead-code-clean.
    #[test]
    fn invocation_holds_the_seven_plan_seam_fields() {
        let inv = native_csv_invocation();
        assert!(
            matches!(
                inv.program,
                EngineProgram::InProcessNative(EngineId::NativeCsvTsv)
            ),
            "§3.2.2: the native CSV/TSV plan carries the InProcessNative program"
        );
        assert_eq!(
            inv.args,
            vec![OsString::from("--delimiter"), OsString::from("tab")]
        );
        assert_eq!(inv.cwd, Some(PathBuf::from("scratch/run-0")));
        assert_eq!(
            inv.env,
            vec![(OsString::from("LC_ALL"), OsString::from("C"))]
        );
        assert_eq!(inv.stdin, StdinPlan::None);
        assert_eq!(inv.progress, ProgressModel::InProcessFraction);
        assert!(
            inv.out_tmp.is_none(),
            "§3.2.2: every plan-time Invocation constructs out_tmp None; §1.7 populates Some(temp) at spawn time for an encode (the 2026-07-07 plan-seam ruling)"
        );
    }

    // §6.4.1 unit (G15): the §3.2.2 `EngineProgram` models exactly the three program classes (P3.4) — the two
    // subprocess-class programs (`Sidecar` externalBin, `ResourceBin` inside the resources tree) + the one
    // `InProcessNative`. The equality comparisons read the inner `EngineId`/`rel` via the derived `PartialEq`.
    // There is NO `Subprocess` variant (that name is the §0.6 `EngineKind`).
    #[test]
    fn engine_program_models_the_three_program_classes() {
        assert_eq!(
            EngineProgram::Sidecar(EngineId::FFmpeg),
            EngineProgram::Sidecar(EngineId::FFmpeg)
        );
        assert_eq!(
            EngineProgram::ResourceBin {
                engine: EngineId::LibreOffice,
                rel: PathBuf::from("program/soffice"),
            },
            EngineProgram::ResourceBin {
                engine: EngineId::LibreOffice,
                rel: PathBuf::from("program/soffice"),
            },
            "§3.2.2: ResourceBin carries its owning EngineId + the resources-relative path"
        );
        assert!(matches!(
            EngineProgram::InProcessNative(EngineId::NativeCsvTsv),
            EngineProgram::InProcessNative(EngineId::NativeCsvTsv)
        ));
        assert_ne!(
            EngineProgram::Sidecar(EngineId::FFmpeg),
            EngineProgram::InProcessNative(EngineId::FFmpeg),
            "§3.2.2: the program CLASS is part of the identity (Sidecar != InProcessNative for one EngineId)"
        );
    }

    // §6.4.1 unit (G15): the §3.2.2 `ProgressModel` carries its four per-invocation variants (P3.4).
    // Comparing two `FfmpegKeyValue` values reads the `duration_us` field (the §1.11 denominator); the four
    // variants are pairwise distinct.
    #[test]
    fn progress_model_carries_all_four_variants() {
        assert_ne!(
            ProgressModel::FfmpegKeyValue { duration_us: 1 },
            ProgressModel::FfmpegKeyValue { duration_us: 2 },
            "§3.2.2: duration_us is part of the FfmpegKeyValue identity (the §1.11 progress denominator)"
        );
        let variants = [
            ProgressModel::FfmpegKeyValue { duration_us: 0 },
            ProgressModel::VipsStdout,
            ProgressModel::CoarseSpawnDone,
            ProgressModel::InProcessFraction,
        ];
        for (i, a) in variants.iter().enumerate() {
            for (j, b) in variants.iter().enumerate() {
                assert_eq!(
                    i == j,
                    a == b,
                    "§3.2.2: the four ProgressModel variants are pairwise distinct"
                );
            }
        }
    }

    // §1.7/§1.11 unit (G15, P4.8): the pure per-`ProgressModel` line→fraction parse. The two streaming models
    // share the `key=value` wire (§1.11 / §3.5.5), so the SAME §1.7 reader parses both; the coarse / in-process
    // models never line-parse. No-panic on any input (no `=`, unparseable value, zero denominator).
    #[test]
    fn progress_fraction_parses_the_streaming_key_value_wire() {
        let ffmpeg = ProgressModel::FfmpegKeyValue {
            duration_us: 1_000_000,
        };
        // FFmpeg `-progress`: `out_time_us` over the ffprobe duration; `progress=end` → done.
        assert_eq!(ffmpeg.progress_fraction("out_time_us=500000"), Some(0.5));
        assert_eq!(ffmpeg.progress_fraction("out_time_us=0"), Some(0.0));
        assert_eq!(ffmpeg.progress_fraction("progress=end"), Some(1.0));
        // out_time beyond the duration clamps to 1.0 (never > 1.0).
        assert_eq!(ffmpeg.progress_fraction("out_time_us=9000000"), Some(1.0));
        // Non-progress FFmpeg keys + `progress=continue` carry no fraction (`total_size` is NOT the denominator).
        assert_eq!(ffmpeg.progress_fraction("total_size=4096"), None);
        assert_eq!(ffmpeg.progress_fraction("progress=continue"), None);
        // Whitespace around key/value is tolerated (the reader trims).
        assert_eq!(
            ffmpeg.progress_fraction("  out_time_us = 250000 "),
            Some(0.25)
        );
        // A line with no '=' or an unparseable numerator is None, never a panic.
        assert_eq!(ffmpeg.progress_fraction("not-a-kv-line"), None);
        assert_eq!(ffmpeg.progress_fraction("out_time_us=not-a-number"), None);

        // A zero denominator (unknown duration) yields None, never a division by zero.
        let unknown = ProgressModel::FfmpegKeyValue { duration_us: 0 };
        assert_eq!(unknown.progress_fraction("out_time_us=500000"), None);

        // VipsStdout: `progress=<0..100>` / 100; `progress=end` → done; over-100 clamps to 1.0.
        let vips = ProgressModel::VipsStdout;
        assert_eq!(vips.progress_fraction("progress=50"), Some(0.5));
        assert_eq!(vips.progress_fraction("progress=100"), Some(1.0));
        assert_eq!(vips.progress_fraction("progress=150"), Some(1.0));
        assert_eq!(vips.progress_fraction("progress=end"), Some(1.0));
        assert_eq!(vips.progress_fraction("other=7"), None);
        assert_eq!(vips.progress_fraction("progress=not-a-number"), None);

        // The non-streaming models never line-parse — always None (a JSON blob is buffered, not line-read).
        assert_eq!(
            ProgressModel::CoarseSpawnDone.progress_fraction("progress=50"),
            None
        );
        assert_eq!(
            ProgressModel::InProcessFraction.progress_fraction("out_time_us=1"),
            None
        );
    }

    // §6.4.1 unit (G15): the §3.2.2 `StdinPlan` has exactly the path-arg (`None`) and pipe-bytes cases (P3.4).
    #[test]
    fn stdin_plan_has_none_and_pipe_bytes() {
        assert_ne!(
            StdinPlan::None,
            StdinPlan::PipeBytes,
            "§3.5: reading a path arg (None) is distinct from piping source bytes to stdin (pandoc)"
        );
    }

    // §6.4.1 unit (G15): the §3.2.2 `PlanError` carries a §2.8 kind + an internal detail (P3.4). The
    // equality comparison reads both fields via the derived `PartialEq`.
    #[test]
    fn plan_error_carries_its_kind_and_detail() {
        assert_eq!(
            PlanError {
                kind: ConversionErrorKind::UnsupportedPair,
                detail: "no engine for this pair".to_owned(),
            },
            PlanError {
                kind: ConversionErrorKind::UnsupportedPair,
                detail: "no engine for this pair".to_owned(),
            },
            "§3.2.2: a plan error maps a planning failure to its §2.8 kind + an internal detail string"
        );
    }

    // §6.4.1 unit (G15): the §1.7 `EngineInvocation` wraps `(JobId, EngineId, Invocation, CancellationToken)`
    // and adds nothing the §3.2.2 Invocation already carries (P3.4). Reads every field, and exercises the
    // §0.4.4 cancel handle (un-cancelled → tripped).
    #[test]
    fn engine_invocation_wraps_job_engine_plan_and_cancel() {
        let invocation = engine_invocation(EngineProgram::InProcessNative(EngineId::NativeCsvTsv));
        assert_eq!(
            invocation.job,
            JobId::from_index(0),
            "§1.7: the envelope carries the job's ItemId (§0.6 JobId == ItemId)"
        );
        assert_eq!(
            invocation.engine,
            EngineId::NativeCsvTsv,
            "§1.7: and the resolved EngineId for the pair"
        );
        assert!(
            matches!(
                invocation.plan.program,
                EngineProgram::InProcessNative(EngineId::NativeCsvTsv)
            ),
            "§1.7: the envelope wraps the §3.2.2 Invocation (no argv/cwd/env re-declaration)"
        );
        assert!(
            !invocation.cancel.is_cancelled(),
            "§0.4.4: a fresh cancel token starts un-cancelled"
        );
        invocation.cancel.cancel();
        assert!(
            invocation.cancel.is_cancelled(),
            "§0.4.4: tripping the token cancels the invocation (the C7 cancel_run path)"
        );
    }

    // §6.4.1 unit (G15): the §1.7 `InvocationResult` has the three terminal variants (P3.4); `Failed` carries
    // the Rust-internal §2.8 `ConversionErrorKind`.
    #[test]
    fn invocation_result_has_succeeded_failed_and_cancelled() {
        assert_eq!(InvocationResult::Succeeded, InvocationResult::Succeeded);
        assert_eq!(InvocationResult::Cancelled, InvocationResult::Cancelled);
        assert_eq!(
            InvocationResult::Failed(ConversionErrorKind::EngineCrash),
            InvocationResult::Failed(ConversionErrorKind::EngineCrash),
            "§1.7: Failed carries the §2.8 kind the §1.9 FSM maps to the wire ErrorKind at P3.46"
        );
        assert_ne!(
            InvocationResult::Failed(ConversionErrorKind::EngineCrash),
            InvocationResult::Failed(ConversionErrorKind::EngineHang),
            "§1.7: the carried kind is part of the Failed identity"
        );
        assert_ne!(InvocationResult::Succeeded, InvocationResult::Cancelled);
    }

    // §6.4.1 unit (G15): the §1.7 dispatch — the P3 walking-skeleton contract. The subprocess lanes stay
    // unwired (no subprocess engine is registered; P4.32 routes them through run_confined), so the exhaustive
    // `EngineProgram` match still returns the honest `Failed(InternalError)` seam (§2.13, P2.25) for them.
    // [Test-Change: P3.43 — old-obsolete+new-correct, §1.7] the InProcessNative case was REMOVED from this
    // seam test: P3.43 wires that arm to the real native CSV/TSV lane on crate::pool::run_in_core, so its old
    // "InternalError seam" expectation is obsolete (the arm now succeeds — asserted by the tests below).
    // dispatch is now `async` + takes the pool + progress sink.
    //
    // [Test-Change: P4.32 — old-obsolete+new-correct, §3.3.3] the name and rationale are re-cut, and the
    // engine id is now pinned per case. OLD (obsolete): the arms were UNWIRED, so any subprocess program
    // returned the seam by construction. NEW (verified): P4.32 wires them, so what this pins is the §2.13
    // contract on the wired path — every resolution miss fails THIS ITEM with the honest §2.8 `InternalError`
    // (an app-level `EngineMissing`/`BundleDamaged` is the §7.2.3 startup probe's verdict, NOT a per-item
    // conversion row, §2.8.2) and never panics. The engine id is set to an UNREGISTERED one on purpose: the
    // helper's default `NativeCsvTsv` IS registered, so with the process-wide §3.3.3 roots published by a
    // sibling test (`engines::program::tests`, same test binary) this case would have resolved a path and
    // attempted a real spawn — an order-dependent flake. An unregistered engine misses the registry first,
    // so the outcome is identical whether or not the roots happen to be published. [Build-Session-Entscheidung: P4.32]
    /// §0.9: the generous video budget is bound to the `VideoReencode` row and the tight default to the
    /// other — pinned as a PURE selection, because the `dispatch` arm calling it cannot run until P5–P7
    /// register a subprocess engine. The ordering assertion keeps the leg non-vacuous: if the two budgets
    /// were ever equal, the row selection would be cosmetic and this test would still pass without it.
    /// [Build-Session-Entscheidung: P4.32]
    #[test]
    fn the_subprocess_wall_clock_comes_from_the_parallelism_row() {
        assert_eq!(
            subprocess_wall_clock(EngineParallelism::VideoReencode),
            VIDEO_WALL_CLOCK
        );
        assert_eq!(
            subprocess_wall_clock(EngineParallelism::UpToGlobalDegree),
            SUBPROCESS_WALL_CLOCK_DEFAULT
        );
        assert!(
            SUBPROCESS_WALL_CLOCK_DEFAULT < VIDEO_WALL_CLOCK,
            "§0.9: the light-engine default must be TIGHTER than the video budget"
        );
    }

    /// The two `subprocess_target` misses, driven with EXPLICIT roots so neither leg depends on whether a
    /// sibling test has published the process-wide `PROGRAM_ROOTS` — the order-dependence the P4.32 review
    /// caught in the dispatch seam test below. Covers the legs `dispatch` itself cannot reach until P5–P7
    /// register a subprocess engine. [Build-Session-Entscheidung: P4.32]
    #[test]
    fn subprocess_target_refuses_an_unresolvable_program_and_an_unregistered_engine() {
        let roots = crate::engines::ProgramRoots::new(
            PathBuf::from(if cfg!(windows) { r"C:\app" } else { "/app" }),
            PathBuf::from(if cfg!(windows) {
                r"C:\app\resources"
            } else {
                "/app/resources"
            }),
        );

        // (a) RESOLVE miss: `NativeCsvTsv` IS registered, but §3.3.3 gives it no sidecar name.
        let mut unresolvable = engine_invocation(EngineProgram::Sidecar(EngineId::NativeCsvTsv));
        unresolvable.engine = EngineId::NativeCsvTsv;
        assert!(
            subprocess_target(&unresolvable, &roots).is_none(),
            "§3.3.3: an engine absent from the binary-name table has no spawnable path"
        );

        // (b) REGISTRY miss: the path resolves, but no such engine is registered (P5–P7 stage them).
        let mut unregistered = engine_invocation(EngineProgram::Sidecar(EngineId::Pandoc));
        unregistered.engine = EngineId::Pandoc;
        assert!(
            subprocess_target(&unregistered, &roots).is_none(),
            "§3.2.3: an unregistered engine has no classifier, so the item cannot run"
        );

        // (c) MISMATCH: the program names one engine, the invocation another — refused, never trusted.
        let mut mismatched = engine_invocation(EngineProgram::Sidecar(EngineId::Pandoc));
        mismatched.engine = EngineId::NativeCsvTsv;
        assert!(
            subprocess_target(&mismatched, &roots).is_none(),
            "§3.2.3 resolves program and engine from ONE select(); a disagreement is an internal defect"
        );

        // (d) the SUCCESS shape, without spawning: a registered engine whose program resolves.
        let mut ok = engine_invocation(EngineProgram::ResourceBin {
            engine: EngineId::NativeCsvTsv,
            rel: PathBuf::from("engines/x/bin"),
        });
        ok.engine = EngineId::NativeCsvTsv;
        let (_engine, path) =
            subprocess_target(&ok, &roots).expect("a registered engine with a resolvable program");
        assert!(
            path.starts_with(roots.resource_root()),
            "§3.3.3: a ResourceBin resolves under the resource root"
        );
    }

    #[tokio::test]
    async fn dispatch_fails_the_item_cleanly_when_a_subprocess_program_cannot_be_resolved() {
        let pool = Pool::with_degree(1);
        for (engine, program) in [
            (EngineId::FFmpeg, EngineProgram::Sidecar(EngineId::FFmpeg)),
            (
                EngineId::LibreOffice,
                EngineProgram::ResourceBin {
                    engine: EngineId::LibreOffice,
                    rel: PathBuf::from("program/soffice"),
                },
            ),
        ] {
            // CLASS CATCHER (P4.32 review): this leg's determinism rests on the engine being UNREGISTERED.
            // With the process-wide roots published by a sibling test AND a registered engine, `dispatch`
            // would resolve a path and attempt a REAL spawn from a unit test. Asserting the premise makes
            // the moment P5–P7 registers one of these a LOUD failure carrying the instruction, instead of
            // a silent spawn — the flake class closed forward, not just its instance.
            assert!(
                engine_registry().is_ok_and(|registry| registry.engine(engine).is_none()),
                "{engine:?} is now REGISTERED: re-home this leg onto a still-unregistered engine, or it \
                 will attempt a real spawn instead of pinning the §2.13 seam"
            );
            let mut invocation = engine_invocation(program);
            invocation.engine = engine;
            assert_eq!(
                dispatch(
                    &invocation,
                    &pool,
                    EngineParallelism::UpToGlobalDegree,
                    |_| {}
                )
                .await,
                InvocationResult::Failed(ConversionErrorKind::InternalError),
                "§1.7/§2.13: an unresolvable subprocess invocation fails this item, never the app"
            );
        }
    }

    // Build an InProcessNative `EngineInvocation` for the native CSV/TSV lane: `args = [source, target-token]`
    // (NativeCsvTsvEngine::plan's shape, §3.2.2) and a real publish `out_tmp` the transform writes to.
    fn native_lane_invocation(
        source: &Path,
        target_token: &str,
        out_tmp: TempPath,
    ) -> EngineInvocation {
        EngineInvocation {
            job: JobId::from_index(0),
            engine: EngineId::NativeCsvTsv,
            plan: Invocation {
                program: EngineProgram::InProcessNative(EngineId::NativeCsvTsv),
                args: vec![source.as_os_str().to_owned(), OsString::from(target_token)],
                cwd: None,
                env: Vec::new(),
                stdin: StdinPlan::None,
                progress: ProgressModel::InProcessFraction,
                out_tmp: Some(out_tmp),
            },
            cancel: CancellationToken::new(),
        }
    }

    // §6.4.x (G15): the §1.10 dispatch-entry memory pause is CANCEL-AWARE (P4.20). C7 `cancel_run` trips the
    // job token but does NOT abort the run task, so a pause that watched only the clock would swallow a
    // user's cancel — and, via §7.3.3, a quit — for up to the whole `MEMORY_PAUSE_MAX` ceiling. Driven on a
    // PAUSED clock with a probe pinned permanently below the watermark, so without the cancel arm this test
    // would burn the entire ceiling before returning; with it, the item is terminal `Cancelled` at once and
    // no engine ever runs. The elapsed assertion is what makes it a regression rather than a shape check.
    // [Build-Session-Entscheidung: P4.20]
    #[tokio::test(start_paused = true)]
    async fn a_cancel_during_the_memory_pause_is_honoured_at_once() {
        let dir = tempfile::tempdir().expect("temp dir");
        let source = dir.path().join("data.csv");
        std::fs::write(&source, b"a,b\n1,2\n").expect("write source");
        let out_temp = tempfile::Builder::new()
            .tempfile_in(dir.path())
            .expect("out temp")
            .into_temp_path();
        let out_path = out_temp.to_path_buf();
        let invocation = native_lane_invocation(&source, "tsv", out_temp);
        invocation.cancel.cancel();

        // A pool whose memory reading never rises above the watermark: the gate would otherwise hold this
        // item for the full ceiling.
        let pool = Pool::with_degree_and_memory_for_test(1, crate::pool::below_watermark_for_test);
        let start = tokio::time::Instant::now();
        let result = dispatch(
            &invocation,
            &pool,
            EngineParallelism::UpToGlobalDegree,
            |_| {},
        )
        .await;
        let waited = start.elapsed();

        assert_eq!(
            result,
            InvocationResult::Cancelled,
            "§1.9/§1.7: a cancel observed at the dispatch gate makes the item terminal Cancelled — nothing ran"
        );
        assert_eq!(
            waited,
            Duration::ZERO,
            "§1.7/§7.3.3: the cancel is honoured AT ONCE, not after the {:?} pause ceiling",
            crate::pool::MEMORY_PAUSE_MAX
        );
        assert!(
            !out_path.exists() || std::fs::read(&out_path).is_ok_and(|bytes| bytes.is_empty()),
            "§2.1: no engine ran, so there is no partial output to discard"
        );
    }

    // §6.4.x (G15): the `biased;` on the dispatch gate's `select!` is LOAD-BEARING, and this is its
    // regression. When no pause is due (any pool without a §1.10 memory cap) the gate arm is Ready on its
    // first poll; if the job token is ALSO already cancelled both arms are ready, and an unbiased `select!`
    // picks at random — so ~half the time an item that never needed to pause would terminate at the gate,
    // silently re-deciding the pre-existing §1.9 cancel semantics (the conductor's stop-dequeue plus the
    // transform's cooperative chunk-boundary poll decide, and a sub-chunk item that completes before
    // observing the trip still publishes — the P3.75 sweep finding).
    //
    // The observable that separates the two paths: the LANE path runs the real transform, which for this
    // one-chunk source completes before its first cancel poll and yields `Succeeded`, while the GATE path
    // returns `Cancelled` without running anything. Repeating the dispatch makes the guard a hard one: with
    // `biased` every iteration is deterministically `Succeeded`; without it, surviving all 24 iterations has
    // probability 2^-24 (about 1 in 17 million), so deleting the keyword reddens this test essentially
    // always instead of reappearing as a 1-in-3 flake in an unrelated conductor test — which is how this
    // defect actually surfaced. [Build-Session-Entscheidung: P4.20]
    #[tokio::test]
    async fn the_dispatch_gate_is_biased_so_an_unpaused_cancel_keeps_its_1_9_semantics() {
        const ITERATIONS: usize = 24;
        let dir = tempfile::tempdir().expect("temp dir");
        let source = dir.path().join("data.csv");
        std::fs::write(&source, b"a,b\n1,2\n").expect("write source");

        for iteration in 0..ITERATIONS {
            let out_temp = tempfile::Builder::new()
                .tempfile_in(dir.path())
                .expect("out temp")
                .into_temp_path();
            let invocation = native_lane_invocation(&source, "tsv", out_temp);
            invocation.cancel.cancel();
            // `with_degree` wires the no-cap probe, so the headroom gate is Ready on its first poll — the
            // exact condition under which an unbiased select would start coin-flipping.
            let result = dispatch(
                &invocation,
                &Pool::with_degree(1),
                EngineParallelism::UpToGlobalDegree,
                |_| {},
            )
            .await;
            assert_eq!(
                result,
                InvocationResult::Succeeded,
                "§1.9: with no pause due, an already-cancelled item still takes the LANE path and its \
                 one-chunk transform completes (iteration {iteration}) — a `Cancelled` here means the gate \
                 arm won a race it must not be in"
            );
        }
    }

    // §6.4.1 unit (G15) + §0.1 real-FS: the P3.43 §1.7 InProcessNative lane runs the real §3.5.6 transform on
    // crate::pool::run_in_core, writes the TSV output to out_tmp, returns Succeeded, and forwards the
    // self-reported progress — here a single 1.0 completion tick for the sub-100-KB source (§1.7/§1.11).
    #[tokio::test]
    async fn dispatch_runs_the_native_lane_writes_the_output_and_forwards_the_completion_tick() {
        use std::sync::{Arc, Mutex};

        let dir = tempfile::tempdir().expect("temp dir");
        let source = dir.path().join("data.csv");
        std::fs::write(&source, b"a,b\n1,2\n").expect("write source");
        let out_temp = tempfile::Builder::new()
            .tempfile_in(dir.path())
            .expect("out temp")
            .into_temp_path();
        let out_path = out_temp.to_path_buf();
        let invocation = native_lane_invocation(&source, "tsv", out_temp);

        let ticks = Arc::new(Mutex::new(Vec::new()));
        let sink = Arc::clone(&ticks);
        // [Test-Change: P4.21 — old-obsolete+new-correct, §0.9] the OLD call shape is obsolete (`dispatch`
        // now takes the job's §0.9 `EngineParallelism` row) and the NEW one is correct (`UpToGlobalDegree`
        // is §0.9's own native-CSV/TSV row, pinned by `the_native_engine_declares_the_0_9_up_to_global_
        // degree_row`). rustfmt then re-indented the progress-sink closure body, so the tick-recording line
        // reads as removed-and-re-added in the diff: it is IDENTICAL apart from that re-indentation, and no
        // assertion was removed, relaxed, skipped or flipped red→green here (the P3.43 G70 over-flag
        // precedent).
        let result = dispatch(
            &invocation,
            &Pool::with_degree(1),
            EngineParallelism::UpToGlobalDegree,
            move |fraction| {
                sink.lock().expect("tick lock").push(fraction);
            },
        )
        .await;

        assert_eq!(
            result,
            InvocationResult::Succeeded,
            "§1.7: the native CSV→TSV lane completes successfully"
        );
        assert_eq!(
            std::fs::read(&out_path).expect("read output"),
            b"a\tb\n1\t2\n",
            "§3.5.6: the transform wrote the TSV output to out_tmp"
        );
        assert_eq!(
            ticks.lock().expect("tick lock").as_slice(),
            &[1.0],
            "§1.7/§1.11: a sub-100-KB source emits a single 1.0 completion tick"
        );
    }

    // §6.4.1 unit (G15): a mis-wired InProcessNative plan (no out_tmp / an unknown target token) fails cleanly
    // as Failed(InternalError) — index-free, never a panic (the in-core no-panic path, G4/G14).
    #[tokio::test]
    async fn dispatch_fails_the_native_lane_cleanly_on_a_mis_wired_plan() {
        let dir = tempfile::tempdir().expect("temp dir");
        let source = dir.path().join("data.csv");
        std::fs::write(&source, b"a,b\n1,2\n").expect("write source");

        // (a) no out_tmp on the encode invocation — a mis-wired §1.7 lifecycle.
        let mut no_out_tmp = native_lane_invocation(
            &source,
            "tsv",
            tempfile::Builder::new()
                .tempfile_in(dir.path())
                .expect("out temp")
                .into_temp_path(),
        );
        no_out_tmp.plan.out_tmp = None;
        assert_eq!(
            dispatch(&no_out_tmp, &Pool::with_degree(1), EngineParallelism::UpToGlobalDegree, |_| {}).await,
            InvocationResult::Failed(ConversionErrorKind::InternalError),
            "§1.7: a native encode invocation with no out_tmp is a mis-wired lifecycle → InternalError"
        );

        // (b) an unknown target token — a mis-routed selection (CsvTsvTarget::from_token → None).
        let bad_token = native_lane_invocation(
            &source,
            "xlsx",
            tempfile::Builder::new()
                .tempfile_in(dir.path())
                .expect("out temp")
                .into_temp_path(),
        );
        assert_eq!(
            dispatch(
                &bad_token,
                &Pool::with_degree(1),
                EngineParallelism::UpToGlobalDegree,
                |_| {}
            )
            .await,
            InvocationResult::Failed(ConversionErrorKind::InternalError),
            "§1.7: a non-CSV/TSV target token is a mis-routed selection → InternalError"
        );

        // (c) empty argv — no source path at args[0] (a mis-built plan). Index-free (`first`) → InternalError.
        let mut no_source = native_lane_invocation(
            &source,
            "tsv",
            tempfile::Builder::new()
                .tempfile_in(dir.path())
                .expect("out temp")
                .into_temp_path(),
        );
        no_source.plan.args.clear();
        assert_eq!(
            dispatch(
                &no_source,
                &Pool::with_degree(1),
                EngineParallelism::UpToGlobalDegree,
                |_| {}
            )
            .await,
            InvocationResult::Failed(ConversionErrorKind::InternalError),
            "§1.7: a plan with no source arg is mis-built → InternalError (index-free, no panic)"
        );
    }

    // §6.4.1 unit (G15) + §0.1 real-FS: the native lane maps a real transform FAILURE to its §2.8 kind through
    // crate::pool::run_in_core — the run_in_core `Ok(Err(TransformError))` → `Failed(from)` arm, exercised
    // end-to-end (spawn → transform → classify). An ambiguous-delimiter single-column source (§2.10.2) →
    // Corrupt, with no partial output published and no panic.
    #[tokio::test]
    async fn dispatch_maps_a_native_transform_failure_to_its_conversion_kind() {
        let dir = tempfile::tempdir().expect("temp dir");
        let source = dir.path().join("ambiguous.csv");
        std::fs::write(&source, b"alpha\nbeta\ngamma\n").expect("write source");
        let invocation = native_lane_invocation(
            &source,
            "tsv",
            tempfile::Builder::new()
                .tempfile_in(dir.path())
                .expect("out temp")
                .into_temp_path(),
        );
        assert_eq!(
            dispatch(&invocation, &Pool::with_degree(1), EngineParallelism::UpToGlobalDegree, |_| {}).await,
            InvocationResult::Failed(ConversionErrorKind::Corrupt),
            "§1.7/§2.8: an ambiguous-delimiter source fails the transform → Failed(Corrupt), never a panic"
        );
    }

    // §6.4.1 unit (G15) + §0.1 real-FS: the P3.44 §1.7 cooperative cancel through the dispatch lane. A
    // PRE-cancelled token stops the native transform at the first chunk boundary → InvocationResult::Cancelled
    // — the "cleanly discards the one in progress" guarantee reached cooperatively (no kill step, §1.7).
    #[tokio::test]
    async fn dispatch_cancels_the_native_lane_cooperatively() {
        let dir = tempfile::tempdir().expect("temp dir");
        let source = dir.path().join("big.csv");
        // A multi-chunk source so the transform reaches a chunk boundary (where the cancel poll fires).
        let mut bytes = Vec::new();
        while bytes.len() < PROGRESS_CHUNK_BYTES * 3 {
            bytes.extend_from_slice(b"a,b,c\n");
        }
        std::fs::write(&source, &bytes).expect("write source");
        let invocation = native_lane_invocation(
            &source,
            "tsv",
            tempfile::Builder::new()
                .tempfile_in(dir.path())
                .expect("out temp")
                .into_temp_path(),
        );
        // Cancel BEFORE dispatch: the token is already tripped, so the first chunk-boundary poll observes it.
        invocation.cancel.cancel();
        assert_eq!(
            dispatch(
                &invocation,
                &Pool::with_degree(1),
                EngineParallelism::UpToGlobalDegree,
                |_| {}
            )
            .await,
            InvocationResult::Cancelled,
            "§1.7: a cancelled token stops the native lane cooperatively → Cancelled"
        );
    }

    // §6.4.1 unit (G15) + §0.1 real-FS: the P3.44 §2.1 "no partial leftover" guarantee END-TO-END. A cancelled
    // native lane writes a partial out_tmp, but the §2.1 atomic publish NEVER runs on the cancel path, so
    // dropping the un-consumed invocation (which owns the `TempPath`) deletes the partial `.part` temp (§3.2.2)
    // — the file at the output path never survives. (The pre-dispatch token check + the batch-level end-to-end
    // no-leftover assertion are the P3.46 conductor's, which owns the invocation lifecycle.)
    #[tokio::test]
    async fn a_cancelled_native_lane_leaves_no_partial_output_after_the_invocation_drops() {
        let dir = tempfile::tempdir().expect("temp dir");
        let source = dir.path().join("big.csv");
        let mut bytes = Vec::new();
        while bytes.len() < PROGRESS_CHUNK_BYTES * 3 {
            bytes.extend_from_slice(b"a,b,c\n");
        }
        std::fs::write(&source, &bytes).expect("write source");
        let out_temp = tempfile::Builder::new()
            .tempfile_in(dir.path())
            .expect("out temp")
            .into_temp_path();
        let out_path = out_temp.to_path_buf();
        let invocation = native_lane_invocation(&source, "tsv", out_temp);
        invocation.cancel.cancel();

        let result = dispatch(
            &invocation,
            &Pool::with_degree(1),
            EngineParallelism::UpToGlobalDegree,
            |_| {},
        )
        .await;
        assert_eq!(
            result,
            InvocationResult::Cancelled,
            "the cancelled lane returns Cancelled"
        );
        // The partial temp is still present while the invocation (holding the TempPath) is alive — the §2.1
        // publish did NOT run, so nothing was promoted to a final path.
        assert!(
            out_path.exists(),
            "the un-published partial .part temp exists until the owning invocation drops"
        );
        // Dropping the un-consumed invocation drops the TempPath → the partial temp is deleted (§3.2.2/§2.1).
        drop(invocation);
        assert!(
            !out_path.exists(),
            "§2.1: dropping the un-published invocation deletes the partial temp — no leftover survives"
        );
    }

    // §6.4.2 bound-firing (G16): the §0.9 TIMEOUT-SENTINEL over the REAL transform + the REAL §0.9 lane —
    // `tests/corpus/expansion_sentinel.csv` (P3.61). §0.9 asks for "a deterministic input / a
    // `#[cfg(test)]` sidecar that reliably exceeds the budget or stalls without progress" so the §1.7 reap is
    // "test-covered, not prose"; `NATIVE_CSV_TSV_TIMEOUT`'s own doc names P3.61 as this sentinel's author.
    //
    // WHY A FIXTURE AND NOT ANOTHER `pending()` LANE: the sibling below already covers the mapping over a
    // synthetic lane. This one proves the reap over the code a real file actually drives — `csv_tsv_transform`
    // reading real bytes, on `Pool::run_in_core`, under `bounded_lane` — composed exactly as
    // `run_native_csv_tsv` composes it.
    //
    // WHY IT IS DETERMINISTIC (no stopwatch, no margin): the 120s production bound can never fire on SIZE — the
    // transform is a linear whole-file-buffered re-encode, so its real trigger is a stall, not a big file
    // (`NATIVE_CSV_TSV_TIMEOUT`'s doc says exactly this). So the sentinel STRUCTURALLY stalls: `should_cancel`
    // blocks on a channel whose sender this test holds, so the lane CANNOT complete inside any bound — the
    // `pending()` determinism argument, applied to the real transform. Dropping the sender at test end unblocks
    // the parked worker, so the abandoned thread exits rather than leaking.
    //
    // WHY THE FIXTURE'S SIZE IS LOAD-BEARING: `transform_bytes` gates `should_cancel` behind
    // `report_chunks = text_len >= PROGRESS_CHUNK_BYTES`, so a sub-100-KiB source is never polled and has NO
    // stall point at all. The sentinel is sized past that gate (106510 B, ASCII ⇒ decoded len == byte len; the
    // boundary is first reached by record 3200 at position 102414, with 128 records to spare). The control leg
    // below pins that this size is what arms it: the SAME stall closure over the 58-byte canonical fixture is
    // never polled, so that lane completes — a fixture-inertness tripwire that goes red the moment a shrunk
    // sentinel (or a raised PROGRESS_CHUNK_BYTES) stops crossing the gate.
    //
    // Stated precisely (the G1 opus P3): the ASSERTION is bound-independent — the parked lane can never
    // complete, so `EngineHang` is the only reachable outcome. What the pair of legs cannot separate is
    // ATTRIBUTION on a pathologically slow runner: `spawn_blocking` scheduling alone could outrun the 50 ms
    // bound, so a hypothetically-inert sentinel might still report EngineHang for an unrelated reason. The
    // control leg closes that gap from the other side (an inert fixture completes), which is why both legs
    // exist rather than one.
    #[tokio::test]
    async fn the_timeout_sentinel_fixture_stalls_at_its_chunk_boundary_and_the_wall_clock_bound_reaps_it(
    ) {
        let pool = Pool::with_degree(1);
        let out_dir = tempfile::tempdir().expect("a temp dir for the sentinel's out_tmp");
        let out_path = out_dir.path().join("sentinel.tsv");
        let source = crate::test_corpus::fixture("expansion_sentinel.csv");

        // The §1.7 job token: the run. `bounded_lane` trips only its CHILD on expiry — the run must survive.
        let job = CancellationToken::new();
        let deadline_token = job.child_token();

        // The structural stall: `recv()` parks until this test drops `stall_tx`. Held across the whole await,
        // so the lane cannot finish inside the bound no matter how fast the machine is.
        let (stall_tx, stall_rx) = std::sync::mpsc::channel::<()>();
        let lane = pool.run_in_core(
            EngineParallelism::UpToGlobalDegree,
            move || -> Result<TransformStatus, TransformError> {
                let out_file = std::fs::File::create(&out_path).map_err(TransformError::Write)?;
                let mut report = |_fraction: f32| {};
                let mut should_cancel = || {
                    // Parks at the fixture's first chunk boundary — which its size guarantees is reached.
                    let _ = stall_rx.recv();
                    false
                };
                csv_tsv_transform(
                    &source,
                    CsvTsvTarget::Tsv,
                    out_file,
                    &mut report,
                    &mut should_cancel,
                )
            },
        );
        let forwarder = tokio::spawn(async {});

        let result = bounded_lane(lane, forwarder, deadline_token, Duration::from_millis(50)).await;

        assert_eq!(
            result,
            InvocationResult::Failed(ConversionErrorKind::EngineHang),
            "§0.9/§1.7: the sentinel stalls without progress, so the wall-clock bound reaps it to EngineHang"
        );
        assert!(
            !job.is_cancelled(),
            "§1.7: the reap trips only the CHILD deadline token — the RUN continues (P3.45)"
        );
        drop(stall_tx); // unpark the abandoned worker so it exits instead of leaking
    }

    // The sentinel's fixture-inertness tripwire (G16): the SAME structural stall over a sub-chunk fixture is
    // never polled, so the lane completes well inside the bound. This is what proves the sentinel's SIZE is the
    // thing arming it — without this leg, a future shrink of the sentinel (or a raise of PROGRESS_CHUNK_BYTES)
    // would silently turn it into a file that is loaded and then ignored.
    #[tokio::test]
    async fn a_sub_chunk_fixture_is_never_polled_so_the_same_stall_cannot_arm_the_bound() {
        let pool = Pool::with_degree(1);
        let out_dir = tempfile::tempdir().expect("a temp dir for the control's out_tmp");
        let out_path = out_dir.path().join("control.tsv");
        let source = crate::test_corpus::fixture("canonical.csv");

        let job = CancellationToken::new();
        let deadline_token = job.child_token();

        let (stall_tx, stall_rx) = std::sync::mpsc::channel::<()>();
        let lane = pool.run_in_core(
            EngineParallelism::UpToGlobalDegree,
            move || -> Result<TransformStatus, TransformError> {
                let out_file = std::fs::File::create(&out_path).map_err(TransformError::Write)?;
                let mut report = |_fraction: f32| {};
                let mut should_cancel = || {
                    let _ = stall_rx.recv();
                    false
                };
                csv_tsv_transform(
                    &source,
                    CsvTsvTarget::Tsv,
                    out_file,
                    &mut report,
                    &mut should_cancel,
                )
            },
        );
        let forwarder = tokio::spawn(async {});

        // A generous bound: the point is that the lane finishes, not that it races.
        let result = bounded_lane(lane, forwarder, deadline_token, Duration::from_secs(30)).await;

        assert_eq!(
            result,
            InvocationResult::Succeeded,
            "a sub-PROGRESS_CHUNK_BYTES source crosses no boundary, so `should_cancel` never runs and the \
             identical stall closure cannot arm the bound — the sentinel's SIZE is what makes it a sentinel"
        );
        drop(stall_tx);
    }

    // §6.4.1 unit (G15): the P3.45 §1.7 wall-clock TIMEOUT arm of `bounded_lane`. A never-completing lane (the
    // wedged-uninterruptible-read model, §2.12.4) cannot resolve, so the wall-clock bound alone decides the
    // outcome → Failed(EngineHang) — the run continuing — and the timeout TRIPS the cooperative-cancel poll
    // (the child deadline token) so a non-wedged abandoned thread would bail at its next boundary. Deterministic:
    // a `pending()` lane can never win the race, so the short real bound always elapses (no flake).
    #[tokio::test]
    async fn bounded_lane_abandons_a_wedged_lane_to_engine_hang_and_trips_the_cooperative_poll() {
        let deadline_token = CancellationToken::new();
        let forwarder = tokio::spawn(async {});
        let wedged = std::future::pending::<LaneOutcome>();
        let result = bounded_lane(
            wedged,
            forwarder,
            deadline_token.clone(),
            Duration::from_millis(50),
        )
        .await;
        assert_eq!(
            result,
            InvocationResult::Failed(ConversionErrorKind::EngineHang),
            "§1.7: a lane that outruns its wall-clock bound is abandoned → Failed(EngineHang), the run continuing"
        );
        assert!(
            deadline_token.is_cancelled(),
            "§1.7: the wall-clock timeout trips the cooperative-cancel poll (the child deadline token)"
        );
    }

    // §6.4.1 unit (G15): the P3.45 WITHIN-bound arm of `bounded_lane` maps every terminal lane outcome and
    // leaves the cooperative poll UN-tripped (no timeout fired) — Completed→Succeeded, the cooperative
    // Cancelled→Cancelled (P3.44), a §3.5.6 TransformError→its §2.8 kind, and a §0.9 LaneError→InternalError
    // (one item's failure, never a pool-wide fault). A `ready(..)` lane resolves before the generous bound.
    #[tokio::test]
    async fn bounded_lane_maps_each_within_bound_outcome_without_tripping_the_poll() {
        let generous = Duration::from_secs(30);
        let cases: Vec<(LaneOutcome, InvocationResult)> = vec![
            (
                Ok(Ok(TransformStatus::Completed)),
                InvocationResult::Succeeded,
            ),
            (
                Ok(Ok(TransformStatus::Cancelled)),
                InvocationResult::Cancelled,
            ),
            (
                Ok(Err(TransformError::AmbiguousDelimiter)),
                InvocationResult::Failed(ConversionErrorKind::Corrupt),
            ),
            (
                Err(LaneError::Panicked),
                InvocationResult::Failed(ConversionErrorKind::InternalError),
            ),
            (
                Err(LaneError::PoolClosed),
                InvocationResult::Failed(ConversionErrorKind::InternalError),
            ),
        ];
        for (outcome, want) in cases.into_iter() {
            let deadline_token = CancellationToken::new();
            let forwarder = tokio::spawn(async {});
            let got = bounded_lane(
                std::future::ready(outcome),
                forwarder,
                deadline_token.clone(),
                generous,
            )
            .await;
            assert_eq!(
                got, want,
                "§1.7: the within-bound lane outcome maps to its InvocationResult"
            );
            assert!(
                !deadline_token.is_cancelled(),
                "§1.7: no wall-clock timeout fired, so the cooperative poll is not tripped"
            );
        }
    }

    // §6.4.1 unit (G15): the P3.45 bounded-pool-headroom leg (the Decision note ② §1.7 AND/OR first leg). A real
    // `run_in_core` lane whose worker BLOCKS forever (the wedged-uninterruptible-read model) is abandoned at the
    // wall-clock deadline; because `run_in_core` frees its §0.9 permit ON DROP (P3.3), the detached worker parks
    // in the pool's headroom holding NO permit — so a fresh lane on the SAME degree-1 pool still runs (the run
    // CONTINUES, the pool is not starved). Deterministic: the worker never completes, so the short real bound
    // alone fires the timeout; a std channel the test controls releases the parked worker at teardown.
    #[tokio::test]
    async fn a_timed_out_lane_frees_its_permit_so_the_pool_is_not_starved() {
        let pool = Pool::with_degree(1);
        let (release_tx, release_rx) = std::sync::mpsc::channel::<()>();
        // A lane whose worker blocks on a never-sent channel until teardown (models a wedged read holding the
        // single degree-1 permit's worker slot).
        let wedged = pool.run_in_core(EngineParallelism::UpToGlobalDegree, move || {
            let _ = release_rx.recv();
        });
        let timed_out = tokio::time::timeout(Duration::from_millis(50), wedged).await;
        assert!(
            timed_out.is_err(),
            "§1.7: the wedged lane outruns the wall-clock bound and is abandoned"
        );
        // The permit was freed on drop despite the still-parked worker (bounded-pool-headroom): a fresh lane
        // acquires the single degree-1 permit and runs to completion. The fresh lane is itself wall-clock-bounded
        // so a permit-free-on-drop REGRESSION fails FAST (a clean red) instead of hanging CI forever on a lane
        // that can never acquire the starved permit — the generous bound never bites on the passing path (the
        // trivial closure finishes in microseconds).
        let recovered = tokio::time::timeout(Duration::from_secs(30), pool.run_in_core(EngineParallelism::UpToGlobalDegree, || 7_u32))
            .await
            .expect("§1.7/§0.9: a fresh lane must acquire the freed permit within the bound — a permit-free regression would otherwise hang here")
            .expect("§1.7/§0.9: the abandoned lane freed its permit — the pool is not starved, the run continues");
        assert_eq!(recovered, 7);
        // Release the parked worker so it exits cleanly at teardown (no blocked thread leaks beyond the test).
        drop(release_tx);
    }

    // ─── P4.2: §3.2.2 `ProbeOutput` — the §3.2.1 two-phase probe result ──

    // §6.4.1 unit (G15): the §3.2.2 `ProbeOutput` holds the four parsed probe fields (P4.2) — the typed
    // result §1.7 parses from ffprobe stdout and hands to `plan_encode` (P4.1). Reads every field so the
    // test build is dead-code-clean; `duration_us` is the §1.11 FfmpegKeyValue denominator PROVIDED here,
    // never mutated onto a pre-probe struct (§3.2.1).
    #[test]
    fn probe_output_holds_the_four_probe_fields() {
        let probe = ProbeOutput {
            duration_us: 90_000_000,
            inner_codecs: vec!["h264".to_owned(), "aac".to_owned()],
            rotation_deg: Some(90),
            interlaced: Some(false),
        };
        assert_eq!(
            probe.duration_us, 90_000_000,
            "§3.2.2: duration_us carries the probed media duration — the §1.11 progress denominator"
        );
        assert_eq!(
            probe.inner_codecs,
            vec!["h264".to_owned(), "aac".to_owned()],
            "§3.2.2: inner_codecs carries the stream codecs for the remux-vs-reencode decision"
        );
        assert_eq!(probe.rotation_deg, Some(90));
        assert_eq!(probe.interlaced, Some(false));
    }

    // §6.4.1 unit (G15): the two optional probe facts are honestly absent (`None`) when the probed streams
    // carry no rotation/interlace flag (§3.2.2) — the minimal shape a flag-less source produces; distinct
    // from the flagged shape via the derived `PartialEq` (which reads all four fields).
    #[test]
    fn probe_output_optional_fields_model_unflagged_streams() {
        let unflagged = ProbeOutput {
            duration_us: 1,
            inner_codecs: vec!["pcm_s16le".to_owned()],
            rotation_deg: None,
            interlaced: None,
        };
        assert_eq!(unflagged.rotation_deg, None);
        assert_eq!(unflagged.interlaced, None);
        assert_ne!(
            unflagged,
            ProbeOutput {
                rotation_deg: Some(0),
                ..unflagged.clone()
            },
            "§3.2.2: an absent rotation flag (None) is distinct from an explicit 0° rotation"
        );
    }

    // ─── P4.3: §3.2.2 leaf types — Direction / PatentDisposition / CodecPosture / EngineCapability ──

    // The §3.2.2 `Direction` roster: `complete_kind_list!` generates an exhaustive match from it, so a
    // fourth arrow added to the enum and not listed here is a compile error (the P4.33 class closure -
    // the let-bound array below could fall behind the enum while its pairwise check stayed green).
    // [Test-Change: P4.33 — old-obsolete+new-correct, §3.2.2: the test's inline array is the list-driven
    // roster now; the pairwise-distinctness assertion is unchanged.]
    complete_kind_list!(ALL_DIRECTIONS, direction_list_is_complete: Direction = [Decode, Encode, Both]);

    // §6.4.1 unit (G15): the §3.2.2 `Direction` models the three capability arrows (P4.3) — pairwise
    // distinct, matching the §04 matrices' cell directions.
    #[test]
    fn direction_models_the_three_capability_arrows() {
        for (i, a) in ALL_DIRECTIONS.iter().enumerate() {
            for (j, b) in ALL_DIRECTIONS.iter().enumerate() {
                assert_eq!(
                    i == j,
                    a == b,
                    "§3.2.2: the three Direction variants are pairwise distinct"
                );
            }
        }
    }

    // §6.4.1 unit (G15): the §3.2.2 `EngineCapability` names its (source, target, direction) cell through
    // the §0.6-owned `SourceFmt`/`TargetFmt` aliases (P4.3) — the named struct that replaces the earlier
    // bare tuple. Constructs THROUGH the aliases and asserts against the aliased §0.6 types, proving the
    // aliases are identities (not new types); reads every field so the test build is dead-code-clean.
    #[test]
    fn engine_capability_holds_source_target_direction() {
        let cell = EngineCapability {
            source: SourceFmt::Csv,
            target: TargetFmt::Format(FormatId::Tsv),
            direction: Direction::Both,
        };
        assert_eq!(
            cell.source,
            UserFacingFormat::Csv,
            "§3.2.2/§0.6: SourceFmt IS the §0.6 UserFacingFormat (an alias, not a new type)"
        );
        assert_eq!(
            cell.target,
            TargetId::Format(FormatId::Tsv),
            "§3.2.2/§0.6: TargetFmt IS the §0.6 TargetId (an alias, not a new type)"
        );
        assert_eq!(cell.direction, Direction::Both);
    }

    // §6.4.1 unit (G15): the §3.2.2 `PatentDisposition` carries one `CodecPosture` per encumbered codec
    // (P4.3) — a mixed posture reads all three fields; Available vs Unavailable is the §3.4
    // honest-availability discriminant behind the §2.8 PlatformUnavailable.
    #[test]
    fn patent_disposition_holds_the_three_codec_postures() {
        let patents = PatentDisposition {
            heic_hevc: CodecPosture::Unavailable,
            aac: CodecPosture::Available,
            h264: CodecPosture::Available,
        };
        assert_eq!(patents.heic_hevc, CodecPosture::Unavailable);
        assert_eq!(patents.aac, CodecPosture::Available);
        assert_eq!(patents.h264, CodecPosture::Available);
        assert_ne!(
            CodecPosture::Available,
            CodecPosture::Unavailable,
            "§3.4: the two postures are the honest-availability discriminant"
        );
    }

    // ─── P4.1: the full §3.2.2 Engine trait surface (id / descriptor / capabilities / plan_encode /
    //     classify_failure; the trait itself lives in engines/registry.rs) ──

    // §3.2.2 classify_failure takes a real std `ExitStatus`; std has no portable constructor, so build a
    // nonzero-exit one per-OS from its raw form (Windows: the raw exit code; Unix: the wait status,
    // code << 8).
    fn nonzero_exit_status() -> ExitStatus {
        #[cfg(windows)]
        {
            <ExitStatus as std::os::windows::process::ExitStatusExt>::from_raw(1)
        }
        #[cfg(unix)]
        {
            <ExitStatus as std::os::unix::process::ExitStatusExt>::from_raw(0x100)
        }
    }

    // §6.4.1 unit (G15): the native engine's §3.2.2 identity surface (P4.1) — id() is the stable §0.6
    // discriminant; descriptor() is the concrete §0.9 `EngineId → serialised_only` data path: in-process
    // (§3.5.6) and freely parallel (NOT serialised_only — only LibreOffice headless is single-permit, §0.9).
    #[test]
    fn native_engine_id_and_descriptor_carry_the_spec_facts() {
        let engine = NativeCsvTsvEngine;
        assert_eq!(engine.id(), EngineId::NativeCsvTsv);
        assert_eq!(
            engine.descriptor(),
            EngineDescriptor {
                id: EngineId::NativeCsvTsv,
                serialised_only: false,
                kind: EngineKind::InProcessNative,
            },
            "§3.2.2/§0.9: the native engine is in-process and freely parallel"
        );
    }

    // §6.4.1 unit (G15): capabilities() declares exactly the §04/spreadsheets `CSV ↔ TSV` cell (P4.1) —
    // platform-universal (identical on all three §1 platforms) and patent-independent (identical under a
    // fully-gapped §3.4 disposition: CSV/TSV touches no encumbered codec).
    #[test]
    fn native_engine_capabilities_are_the_csv_tsv_cell_on_every_platform() {
        let engine = NativeCsvTsvEngine;
        let all_gapped = PatentDisposition {
            heic_hevc: CodecPosture::Unavailable,
            aac: CodecPosture::Unavailable,
            h264: CodecPosture::Unavailable,
        };
        let expected = vec![EngineCapability {
            source: UserFacingFormat::Csv,
            target: TargetId::Format(FormatId::Tsv),
            direction: Direction::Both,
        }];
        for platform in [Platform::Win, Platform::MacOS, Platform::Linux] {
            assert_eq!(
                engine.capabilities(platform, &all_gapped),
                expected,
                "§04/spreadsheets: the CSV↔TSV cell is platform-universal and patent-free"
            );
        }
    }

    // §6.4.1 unit (G15): the §3.2.2 plan_encode DEFAULT impl is the single-step-engine seam (P4.1) — §1.7
    // only calls plan_encode after a PlanOutcome::Probe, so the single-step native engine reaching it is a
    // mis-sequenced lifecycle: the spec's InternalError PlanError carrying the spec's detail string.
    #[test]
    fn plan_encode_default_is_the_internal_error_seam() {
        let engine = NativeCsvTsvEngine;
        let item = csv_dropped_item();
        let out_tmp = throwaway_temp_path();
        let probe = ProbeOutput {
            duration_us: 0,
            inner_codecs: Vec::new(),
            rotation_deg: None,
            interlaced: None,
        };
        let err = engine
            .plan_encode(
                &item,
                TargetId::Format(FormatId::Tsv),
                Path::new("in.csv"),
                &out_tmp,
                &probe,
            )
            .expect_err("§3.2.2: a single-step engine has no two-phase plan");
        assert_eq!(err.kind, ConversionErrorKind::InternalError);
        assert_eq!(
            err.detail, "engine has no probe/encode two-phase plan",
            "§3.2.2: the default-impl detail string is the spec's, verbatim"
        );
    }

    // §6.4.1 unit (G15): classify_failure is unreachable-by-construction for the in-process engine (P4.1)
    // — no subprocess, so no ExitStatus is ever produced for it (the §1.7 lane maps TransformError
    // directly, P3.43); its honest answer is InternalError (the P2.25 unreachable-outcome precedent).
    #[test]
    fn native_engine_classify_failure_is_the_honest_internal_error() {
        let engine = NativeCsvTsvEngine;
        assert_eq!(
            engine.classify_failure(nonzero_exit_status(), "unused stderr"),
            ConversionErrorKind::InternalError
        );
    }

    // §6.4.1 unit (G15): the trait is dyn-compatible (P4.1) — the §3.2.3 registry stores engines behind a
    // shared handle (§3.2.2 "registry of capability-declaring engines behind one trait"), so a signature
    // change that breaks object-safety must fail HERE at compile time, not at P4.4.
    #[test]
    fn engine_trait_is_dyn_compatible() {
        let engine: &dyn Engine = &NativeCsvTsvEngine;
        assert_eq!(engine.id(), EngineId::NativeCsvTsv);
    }

    // ─── P3.5: the native CSV/TSV engine's plan() (its trait lives in engines/registry.rs since P4.1) ──

    // A minimal eligible CSV `DroppedItem` for the native-engine plan() tests. plan() ignores `item` (the
    // source delimiter is detected at RUNTIME by the transform, not planned), so any well-formed item serves.
    fn csv_dropped_item() -> DroppedItem {
        DroppedItem {
            item: ItemId::from_index(0),
            display_name: "data.csv".to_string(),
            rel_path_display: None,
            size_bytes: 12,
            detected: DetectionOutcome::Recognized {
                format: FormatId::Csv,
                confidence: Confidence::High,
                dims: None,
            },
        }
    }

    // A throwaway publish-temp for the plan() tests. plan() ignores `out_tmp` (the native engine reads the temp
    // §1.7 populates onto `Invocation.out_tmp`, not its argv), so any live TempPath serves; it is deleted on
    // drop at the end of the test. Rooted in the system temp dir here (a test-only convenience — production
    // picks it in the destination volume, §2.14.4).
    fn throwaway_temp_path() -> TempPath {
        tempfile::NamedTempFile::new()
            .expect("create a temp file for the plan() test")
            .into_temp_path()
    }

    // §6.4.1 unit (G15): the P3.5 native CSV/TSV `Engine::plan()` — Pure, maps a Tsv target to a single-step
    // encode Invocation carrying the InProcessNative program, self-reported InProcessFraction progress, no cwd/
    // env/stdin (an in-core engine spawns nothing), out_tmp None (§1.7 populates at spawn time), and args
    // [input, "tsv"] (the §3.5.6 transform's two runtime params). A Pure, no-I/O logic test (test-strategy §10, item 1).
    #[test]
    fn native_engine_plans_a_tsv_target_as_a_single_step_encode() {
        let engine = NativeCsvTsvEngine;
        let item = csv_dropped_item();
        let temp = throwaway_temp_path();
        let input = Path::new("/data/report.csv");

        let outcome = engine
            .plan(&item, TargetId::Format(FormatId::Tsv), input, &temp)
            .expect("native CSV/TSV plan() succeeds for a TSV target");
        let inv = match outcome {
            PlanOutcome::Encode(inv) => inv,
            // unreachable-by-construction: the single-step native engine plans a single encode and never a
            // probe (§3.2.1) — reaching this arm is a real bug. Allowed in #[cfg(test)] (CLAUDE.md anti-patterns).
            // [Build-Session-Entscheidung: P3.5]
            PlanOutcome::Probe(_) => {
                unreachable!(
                    "§3.2.2: the single-step native CSV/TSV engine returns Encode, never Probe"
                )
            }
        };

        assert!(
            matches!(
                inv.program,
                EngineProgram::InProcessNative(EngineId::NativeCsvTsv)
            ),
            "§3.5.6: the native engine's program is InProcessNative(NativeCsvTsv)"
        );
        assert_eq!(
            inv.progress,
            ProgressModel::InProcessFraction,
            "§3.2.2/§3.5.6: it self-reports a bytes_processed/source_size fraction"
        );
        assert!(
            inv.out_tmp.is_none(),
            "§3.2.2: plan() constructs out_tmp None; §1.7 populates Some(temp) at spawn time"
        );
        assert_eq!(
            inv.stdin,
            StdinPlan::None,
            "§3.5.6: the native engine reads the input path, never stdin"
        );
        assert_eq!(
            inv.cwd, None,
            "§3.5.6: an in-core engine spawns no subprocess, so it needs no working directory"
        );
        assert!(
            inv.env.is_empty(),
            "§3.5.6: an in-core engine spawns no subprocess, so it carries no env"
        );
        assert_eq!(
            inv.args,
            vec![OsString::from("/data/report.csv"), OsString::from("tsv")],
            "§3.2.2/§3.5.6: args carry the embedded input path + the target format token"
        );
    }

    // §6.4.1 unit (G15): the P3.5 native `plan()` maps a Csv target to the args token "csv", and REJECTS any
    // non-CSV/TSV target with an InternalError PlanError — a mis-routed §3.2.3 selection (the registry never
    // sends a non-CSV/TSV pair here), a bug rather than a user fault.
    #[test]
    fn native_engine_plans_csv_and_rejects_a_foreign_target() {
        let engine = NativeCsvTsvEngine;
        let item = csv_dropped_item();
        let temp = throwaway_temp_path();
        let input = Path::new("/data/report.tsv");

        let outcome = engine
            .plan(&item, TargetId::Format(FormatId::Csv), input, &temp)
            .expect("native plan() succeeds for a CSV target");
        let inv = match outcome {
            PlanOutcome::Encode(inv) => inv,
            // unreachable-by-construction (see the TSV test); allowed in #[cfg(test)].
            // [Build-Session-Entscheidung: P3.5]
            PlanOutcome::Probe(_) => {
                unreachable!(
                    "§3.2.2: the single-step native CSV/TSV engine returns Encode, never Probe"
                )
            }
        };
        assert_eq!(
            inv.args,
            vec![OsString::from("/data/report.tsv"), OsString::from("csv")],
            "§3.5.6: a CSV target sets the format token to \"csv\""
        );

        // A foreign target (an image format) is a mis-routed selection → an InternalError PlanError. `.err()`
        // extracts the error without requiring PlanOutcome to be PartialEq (it wraps a live TempPath).
        let rejected = engine.plan(&item, TargetId::Format(FormatId::Webp), input, &temp);
        assert_eq!(
            rejected.err(),
            Some(PlanError {
                kind: ConversionErrorKind::InternalError,
                detail: "native CSV/TSV engine planned for a non-CSV/TSV target".to_owned(),
            }),
            "§3.2.2: a non-CSV/TSV target yields an InternalError PlanError, not a wrong Invocation"
        );
    }

    // §6.4.1 unit (G15): the P3.5 `PlanOutcome` names both plan shapes — Encode (single-step) and Probe (the
    // §3.2.1 ffprobe sub-invocation). Constructing + reading both keeps the test build dead-code-clean; no P3
    // engine returns Probe, so it is dead in the production build (the module-level dead-code expectation
    // covers it).
    #[test]
    fn plan_outcome_names_the_encode_and_probe_shapes() {
        let shapes = [
            PlanOutcome::Encode(native_csv_invocation()),
            PlanOutcome::Probe(native_csv_invocation()),
        ];
        for shape in shapes {
            // Both variants wrap the plan Invocation; read its program via an or-pattern (exhaustive, no
            // wildcard) so both variants and the wrapped field are exercised.
            let program = match shape {
                PlanOutcome::Encode(inv) | PlanOutcome::Probe(inv) => inv.program,
            };
            assert!(
                matches!(
                    program,
                    EngineProgram::InProcessNative(EngineId::NativeCsvTsv)
                ),
                "§3.2.2: both PlanOutcome shapes wrap the plan Invocation"
            );
        }
    }

    // ─── P4.7: the §1.7 generic subprocess lane (run_subprocess) — the seam routes through isolation ──
    //
    // run_subprocess is a pure data-router to crate::isolation::run_confined (the sole spawn site, G29 rule
    // (c); this lane builds NO Command). These tests prove the SEAM: an EngineInvocation + a resolved program
    // path handed to run_subprocess yields the SAME confined §1.7 outcome run_confined produces — over a REAL
    // subprocess + a REAL scratch cwd (the isolation layer is never mocked, test-strategy §0.1). The child is
    // the platform shell at its ABSOLUTE path (the confined env has no PATH). P4.8 added the `on_progress`
    // param + the progress-forwarding test below; the exit/cancel/spawn-error asserts pass `|_| {}` (no
    // outcome expectation changed — a pure signature-param addition, NOT a suppressed assertion, so no
    // [Test-Change] tag is warranted; the return type stays `InvocationResult`).

    #[cfg(windows)]
    fn seam_shell() -> (PathBuf, Vec<OsString>) {
        let system_root = std::env::var_os("SystemRoot").expect("SystemRoot is set on Windows");
        let mut cmd = PathBuf::from(system_root);
        cmd.push("System32");
        cmd.push("cmd.exe");
        (cmd, vec![OsString::from("/d"), OsString::from("/c")])
    }
    #[cfg(unix)]
    fn seam_shell() -> (PathBuf, Vec<OsString>) {
        (PathBuf::from("/bin/sh"), vec![OsString::from("-c")])
    }

    // The minimal env the shell child NEEDS (cmd.exe needs SystemRoot on Windows; /bin/sh needs nothing) —
    // NOT an inherited leak; the env-clearing is proven by isolation::run_confined's own tests.
    #[cfg(windows)]
    fn seam_min_env() -> Vec<(OsString, OsString)> {
        vec![(
            OsString::from("SystemRoot"),
            std::env::var_os("SystemRoot").expect("SystemRoot is set on Windows"),
        )]
    }
    #[cfg(unix)]
    fn seam_min_env() -> Vec<(OsString, OsString)> {
        Vec::new()
    }

    // A confined subprocess EngineInvocation running `script` through the platform shell in `cwd`, plus the
    // resolved absolute program path run_subprocess takes (the P4.32 program-path seam, caller-supplied here).
    fn seam_shell_invocation(script: &str, cwd: PathBuf) -> (EngineInvocation, PathBuf) {
        let (program, mut args) = seam_shell();
        args.push(OsString::from(script));
        let envelope = EngineInvocation {
            job: JobId::from_index(0),
            engine: EngineId::Pandoc,
            plan: Invocation {
                program: EngineProgram::Sidecar(EngineId::Pandoc),
                args,
                cwd: Some(cwd),
                env: seam_min_env(),
                stdin: StdinPlan::None,
                progress: ProgressModel::CoarseSpawnDone,
                out_tmp: None,
            },
            cancel: CancellationToken::new(),
        };
        (envelope, program)
    }

    // A test-only Engine modelling a per-engine §3.5 classifier for the P4.12 exit≠0 routing: a non-zero exit
    // whose stderr contains "locked" → the §2.8 PasswordProtected kind, else the generic EngineError (a clean
    // nonzero exit); this stands in for the real §3.5 stderr-pattern classifiers the P5–P7 adapters ship. Its
    // non-classify methods answer honest InternalError/empty shapes (the seam tests never call plan()).
    struct SeamEngine;
    impl Engine for SeamEngine {
        fn id(&self) -> EngineId {
            EngineId::Pandoc
        }
        fn descriptor(&self) -> EngineDescriptor {
            EngineDescriptor {
                id: EngineId::Pandoc,
                serialised_only: false,
                kind: EngineKind::Subprocess,
            }
        }
        // §0.9: "poppler / pandoc | up to global degree | light, short-lived".
        fn parallelism(&self, _item: &DroppedItem, _target: TargetId) -> EngineParallelism {
            EngineParallelism::UpToGlobalDegree
        }
        fn capabilities(
            &self,
            _platform: Platform,
            _patents: &PatentDisposition,
        ) -> Vec<EngineCapability> {
            Vec::new()
        }
        fn plan(
            &self,
            _item: &DroppedItem,
            _target: TargetId,
            _input: &Path,
            _out_tmp: &TempPath,
        ) -> Result<PlanOutcome, PlanError> {
            Err(PlanError {
                kind: ConversionErrorKind::InternalError,
                detail: "seam test engine plans nothing".to_owned(),
            })
        }
        fn classify_failure(&self, _exit: ExitStatus, stderr: &str) -> ConversionErrorKind {
            if stderr.contains("locked") {
                ConversionErrorKind::PasswordProtected
            } else {
                ConversionErrorKind::EngineError
            }
        }
    }

    // Generous watchdog bounds for the exit/cancel/spawn/progress seam tests — the §0.9 baselines (well above
    // any of these sub-second shell subprocesses), so the P4.12 no-progress/wall-clock watchdog never fires and
    // these tests exercise ONLY the exit/cancel/spawn mapping. Referencing the real consts also keeps them
    // non-dead in the test build.
    const SEAM_WALL_CLOCK: Duration = crate::pool::SUBPROCESS_WALL_CLOCK_DEFAULT;
    const SEAM_NO_PROGRESS: Duration = crate::pool::NO_PROGRESS_TIMEOUT;

    // §1.7/§2.12/§3.5 (G15): the P4.7 subprocess lane routes a clean exit through the §2.12 confinement to
    // Succeeded, and P4.12 routes a nonzero exit through the engine's §3.5 classify_failure (over the captured
    // stderr + raw ExitStatus) into the precise §2.8 kind — no longer the raw EngineCrash floor.
    // [Test-Change: P4.12 — old-obsolete+new-correct, §1.7/§3.5] the exit-3 case formerly asserted the raw
    // reap-mapped `EngineCrash` FLOOR; P4.12's exit≠0 → §3.5 `classify_failure` routing (the box's mandated NEW
    // half) refines that floor into the engine-classified kind, so the old floor expectation is obsolete and the
    // new expectation (SeamEngine's classifier → `EngineError` for a no-stderr nonzero exit) is correct per
    // §1.7's "exit ≠0 / stderr-classified → §2.8 taxonomy via the §3.5 per-engine classify_failure".
    #[tokio::test]
    async fn the_subprocess_lane_routes_a_clean_exit_and_classifies_a_failing_exit() {
        let scratch = tempfile::tempdir().expect("a real scratch dir for the confined cwd");
        let (ok, program) = seam_shell_invocation("exit 0", scratch.path().to_path_buf());
        assert_eq!(
            run_subprocess(&SeamEngine, &ok, &program, |_| {}, SEAM_WALL_CLOCK, SEAM_NO_PROGRESS).await,
            InvocationResult::Succeeded,
            "§1.7: run_subprocess routes a clean exit through run_confined to Succeeded (no classify)"
        );
        let (bad, program) = seam_shell_invocation("exit 3", scratch.path().to_path_buf());
        assert_eq!(
            run_subprocess(&SeamEngine, &bad, &program, |_| {}, SEAM_WALL_CLOCK, SEAM_NO_PROGRESS).await,
            InvocationResult::Failed(ConversionErrorKind::EngineError),
            "§1.7/§3.5 (P4.12): a nonzero exit is refined through classify_failure — SeamEngine maps a \
             no-stderr nonzero exit to EngineError, NOT the raw EngineCrash floor"
        );
    }

    // §1.7/§3.5 (G15, P4.12): the captured stderr genuinely reaches classify_failure — a nonzero exit whose
    // stderr matches the engine's pattern is classified accordingly (SeamEngine: "locked" → PasswordProtected),
    // proving the exit-classification routing feeds BOTH the raw ExitStatus and the full stderr to the §3.5 seam.
    #[tokio::test]
    async fn the_subprocess_lane_feeds_captured_stderr_to_classify_failure() {
        let scratch = tempfile::tempdir().expect("a real scratch dir for the confined cwd");
        #[cfg(windows)]
        let script = "echo locked 1>&2& exit 4";
        #[cfg(unix)]
        let script = "echo locked >&2; exit 4";
        let (bad, program) = seam_shell_invocation(script, scratch.path().to_path_buf());
        assert_eq!(
            run_subprocess(&SeamEngine, &bad, &program, |_| {}, SEAM_WALL_CLOCK, SEAM_NO_PROGRESS).await,
            InvocationResult::Failed(ConversionErrorKind::PasswordProtected),
            "§3.5 (P4.12): the child's stderr ('locked') reaches classify_failure, which maps it to \
             PasswordProtected — not the generic EngineError, proving stderr (not just the exit code) flows through"
        );
    }

    // §1.7/§0.4.4 (G15): a pre-tripped cancel token routed through the lane yields Cancelled — the lane
    // carries run_confined's §0.4.4 cancel semantics (whole-GROUP kill since P4.10, never a fabricated
    // success).
    #[tokio::test]
    async fn the_subprocess_lane_carries_the_confined_cancel_semantics() {
        let scratch = tempfile::tempdir().expect("a real scratch dir for the confined cwd");
        #[cfg(windows)]
        let script = "%SystemRoot%\\System32\\ping.exe -n 30 127.0.0.1 >nul";
        #[cfg(unix)]
        let script = "while :; do :; done";
        let (envelope, program) = seam_shell_invocation(script, scratch.path().to_path_buf());
        envelope.cancel.cancel();
        assert_eq!(
            run_subprocess(&SeamEngine, &envelope, &program, |_| {}, SEAM_WALL_CLOCK, SEAM_NO_PROGRESS).await,
            InvocationResult::Cancelled,
            "§1.7: a tripped cancel token routes through the lane to Cancelled, never a fabricated success"
        );
    }

    // §2.13.1 (G15): a per-item runtime spawn error (a missing binary) routes through the lane to the
    // item-level Failed(InternalError) — the resolved §2.13 per-item answer (the app-level EngineMissing
    // escalation is the §7.2.3 startup probe's, not this path).
    #[tokio::test]
    async fn the_subprocess_lane_maps_a_missing_binary_to_the_item_level_internal_error() {
        let scratch = tempfile::tempdir().expect("a real scratch dir for the confined cwd");
        let (envelope, _) = seam_shell_invocation("exit 0", scratch.path().to_path_buf());
        let missing = scratch.path().join("no-such-engine-binary.exe");
        assert_eq!(
            run_subprocess(&SeamEngine, &envelope, &missing, |_| {}, SEAM_WALL_CLOCK, SEAM_NO_PROGRESS).await,
            InvocationResult::Failed(ConversionErrorKind::InternalError),
            "§2.13.1: a runtime per-item spawn failure is the item-level InternalError (P4.7-resolved); \
             classify_exit passes a no-exit (None) fault through as its floor kind, never mis-classifying it"
        );
    }

    // §1.7/§1.11 (G15, P4.8): run_subprocess FORWARDS the confined child's parsed progress fractions to its
    // `on_progress` sink — a FfmpegKeyValue streaming child's `out_time_us` / `progress=end` stdout lines
    // arrive as fractions through the lane (the sink `crate::isolation::run_confined` drives, threaded through
    // run_subprocess). [Build-Session-Entscheidung: P4.8]
    #[tokio::test]
    async fn the_subprocess_lane_forwards_progress_fractions_to_the_sink() {
        use std::sync::{Arc, Mutex};
        let scratch = tempfile::tempdir().expect("a real scratch dir for the confined cwd");
        #[cfg(windows)]
        let raw = "echo out_time_us=250000&echo progress=end";
        #[cfg(unix)]
        let raw = "printf 'out_time_us=250000\\nprogress=end\\n'";
        let (mut envelope, program) = seam_shell_invocation(raw, scratch.path().to_path_buf());
        // The lane reads the child's stdout per the invocation's ProgressModel (§1.7) — set the streaming
        // FfmpegKeyValue model with a 1,000,000 µs denominator so out_time_us=250000 → 0.25.
        envelope.plan.progress = ProgressModel::FfmpegKeyValue {
            duration_us: 1_000_000,
        };
        let hits = Arc::new(Mutex::new(Vec::<f32>::new()));
        let sink = {
            let hits = hits.clone();
            move |fraction: f32| {
                hits.lock()
                    .expect("progress mutex not poisoned")
                    .push(fraction)
            }
        };
        assert_eq!(
            run_subprocess(
                &SeamEngine,
                &envelope,
                &program,
                sink,
                SEAM_WALL_CLOCK,
                SEAM_NO_PROGRESS
            )
            .await,
            InvocationResult::Succeeded
        );
        let forwarded = hits.lock().expect("progress mutex readable").clone();
        assert_eq!(
            forwarded,
            vec![0.25_f32, 1.0_f32],
            "§1.11: the lane forwards out_time_us=250000/1_000_000 → 0.25, then progress=end → 1.0"
        );
    }

    // ─── P4.12: the §1.7 no-progress / wall-clock watchdog + the exit≠0 → §3.5 classify_failure routing ──

    // §1.7/§2.8 (G15, P4.12): the NO-PROGRESS watchdog reaps a hung STREAMING subprocess to Failed(EngineHang).
    // A sleep-forever shell that emits NO stdout, tagged with a STREAMING progress model (FfmpegKeyValue) whose
    // silence therefore signals a hang, with a TIGHT no_progress bound and a GENEROUS wall_clock, is reaped by
    // the NO-PROGRESS leg (only that leg can fire within the window) — the lane returns EngineHang and, by
    // returning, drops the run_confined future, whose GroupKillGuard tears the engine tree down (the
    // drop→group-kill itself is separately pinned by crate::isolation's drop-backstop test). The streaming tag
    // is load-bearing: the no-progress leg is inert for a no-tick CoarseSpawnDone model (pinned by the sibling
    // `a_no_tick_..._is_not_falsely_reaped` test). A BROKEN watchdog would instead block until the ~10 s sleep
    // exits and return Succeeded, failing this assertion.
    #[tokio::test]
    async fn the_no_progress_watchdog_reaps_a_hung_subprocess_to_engine_hang() {
        let scratch = tempfile::tempdir().expect("a real scratch dir for the confined cwd");
        #[cfg(windows)]
        let script = "%SystemRoot%\\System32\\ping.exe -n 11 127.0.0.1 >nul";
        #[cfg(unix)]
        let script = "sleep 10";
        let (mut hung, program) = seam_shell_invocation(script, scratch.path().to_path_buf());
        // A STREAMING model: its silence (no ticks over `no_progress`) is a genuine hang signal.
        hung.plan.progress = ProgressModel::FfmpegKeyValue {
            duration_us: 1_000_000,
        };
        assert_eq!(
            run_subprocess(
                &SeamEngine,
                &hung,
                &program,
                |_| {},
                Duration::from_secs(30), // wall_clock: generous, so only the no-progress leg can fire
                Duration::from_millis(50), // no_progress: tight — a silent engine is hung within one poll
            )
            .await,
            InvocationResult::Failed(ConversionErrorKind::EngineHang),
            "§1.7: a subprocess making no progress past the no_progress bound is reaped to EngineHang; the \
             batch continues"
        );
    }

    // §1.7/§2.8 (G15, P4.12): the WALL-CLOCK watchdog reaps a still-quiet-but-overrunning subprocess. Same
    // sleep-forever shell, now with a GENEROUS no_progress and a TIGHT wall_clock — so the WALL-CLOCK leg fires
    // (no_progress cannot within the window). Proves the total-runtime bound is independent of the progress leg.
    #[tokio::test]
    async fn the_wall_clock_watchdog_reaps_an_overrunning_subprocess_to_engine_hang() {
        let scratch = tempfile::tempdir().expect("a real scratch dir for the confined cwd");
        #[cfg(windows)]
        let script = "%SystemRoot%\\System32\\ping.exe -n 11 127.0.0.1 >nul";
        #[cfg(unix)]
        let script = "sleep 10";
        let (overrun, program) = seam_shell_invocation(script, scratch.path().to_path_buf());
        assert_eq!(
            run_subprocess(
                &SeamEngine,
                &overrun,
                &program,
                |_| {},
                Duration::from_millis(50), // wall_clock: tight — the total budget is exceeded fast
                Duration::from_secs(30),   // no_progress: generous, so only the wall-clock leg can fire
            )
            .await,
            InvocationResult::Failed(ConversionErrorKind::EngineHang),
            "§1.7: a subprocess exceeding its wall-clock budget is reaped to EngineHang even under a generous \
             no_progress bound"
        );
    }

    // §1.7 (G15, P4.12): a progress tick RESETS the no-progress watchdog, so a slow-but-progressing STREAMING
    // engine is NOT falsely reaped. A shell loop emits a fraction every ~100 ms for ~1.5 s — a total runtime
    // WELL past the 700 ms no_progress bound, but each tick keeps the idle time far under it — so the run
    // completes to Succeeded rather than being reaped. The wide margin (~100 ms tick gap vs 700 ms bound) keeps
    // it robust against a loaded CI runner. Unix-only: the watchdog reset is platform-independent Rust (the
    // watch-channel stamp on every forwarded fraction), so one real timed subprocess suffices; Windows `cmd`
    // has no clean sub-second-delay loop. [Build-Session-Entscheidung: P4.12]
    #[cfg(unix)]
    #[tokio::test]
    async fn a_progress_tick_resets_the_no_progress_watchdog_so_a_slow_progressing_run_completes() {
        let scratch = tempfile::tempdir().expect("a real scratch dir for the confined cwd");
        // 15 ticks at ~100 ms ≈ 1.5 s total; each `out_time_us=100000` line is an FfmpegKeyValue 0.1 fraction.
        let script =
            "i=1; while [ $i -le 15 ]; do echo out_time_us=100000; sleep 0.1; i=$((i+1)); done";
        let (mut slow, program) = seam_shell_invocation(script, scratch.path().to_path_buf());
        slow.plan.progress = ProgressModel::FfmpegKeyValue {
            duration_us: 1_000_000,
        };
        assert_eq!(
            run_subprocess(
                &SeamEngine,
                &slow,
                &program,
                |_| {},
                Duration::from_secs(30),    // wall_clock: generous
                Duration::from_millis(700), // no_progress: SHORTER than the ~1.5 s runtime but >> the ~100 ms tick gap
            )
            .await,
            InvocationResult::Succeeded,
            "§1.7: ticks every ~100 ms keep the idle time far under the 700 ms no_progress bound, so a ~1.5 s \
             progressing run completes to Succeeded — the watchdog does not falsely reap a live engine"
        );
    }

    // §1.7 (G15, P4.12): a NO-TICK CoarseSpawnDone engine is NOT falsely reaped by the no-progress leg — that
    // leg applies ONLY to a STREAMING model (the `bounded_confined_run` streaming gate), so a quiet-but-working
    // no-tick conversion running PAST `no_progress` but UNDER `wall_clock` completes to Succeeded. Without the
    // gate it would be reaped to EngineHang at the first poll (~250 ms), since it emits no ticks and
    // `no_progress` is 50 ms here. This pins the fix for a slow LibreOffice/pandoc/poppler `doc→pdf` (all
    // CoarseSpawnDone, no native progress); P4.32 wired those arms, so the gate is on the live path and this
    // pin now guards a reachable route. Cross-platform (the gate is model-based, not OS-based).
    // [Build-Session-Entscheidung: P4.12]
    #[tokio::test]
    async fn a_no_tick_coarse_spawn_done_engine_is_not_falsely_reaped_by_the_no_progress_leg() {
        let scratch = tempfile::tempdir().expect("a real scratch dir for the confined cwd");
        // A ~1 s no-output subprocess (CoarseSpawnDone, the seam default): emits NO progress ticks.
        // [Test-Change: P4.17 — old-obsolete+new-correct, §2.12.3] the Windows quiet-sleep helper was
        // `ping.exe -n 2 127.0.0.1 >nul`. (1) OBSOLETE: the §2.12.3 Windows tier (the P4.17 ruling) now
        // confines every engine child below Medium, and a child at that level is refused the Medium-labelled
        // device objects a SOCKET needs — so `ping` exits non-zero and the helper no longer models a quiet
        // conversion. (2) CORRECT: `waitfor.exe` is a System32 sleep that opens no socket (measured under the
        // real confinement: a `/t 2` invocation waited the full ~2 s, so its `/t 1` here waits ~1 s) and
        // `exit 0` normalises its ERROR_WAIT_TIMEOUT; the ASSERTION is unchanged, and the added elapsed floor
        // closes the vacuity the swap would otherwise open — `& exit 0` makes the invocation succeed
        // unconditionally, so that floor IS the real proof the child ran and must never be relaxed. The §1.7
        // invariant under test — the
        // no-progress leg is inert for a non-streaming model — is untouched by the tier. The signal name is
        // ALPHANUMERIC-ONLY on purpose: `waitfor` rejects `_`/`-` and returns instantly, which is exactly the
        // silent no-sleep the elapsed floor now catches.
        #[cfg(windows)]
        let script = "%SystemRoot%\\System32\\waitfor.exe /t 1 convertiaquiet >nul 2>&1 & exit 0";
        #[cfg(unix)]
        let script = "sleep 1";
        let (quiet, program) = seam_shell_invocation(script, scratch.path().to_path_buf());
        let started = std::time::Instant::now();
        let result = run_subprocess(
            &SeamEngine,
            &quiet,
            &program,
            |_| {},
            Duration::from_secs(30),   // wall_clock: generous
            Duration::from_millis(50), // no_progress: TINY — would reap at the first poll IF the leg applied
        )
        .await;
        // The RESULT first, so a genuine engine failure reports as itself rather than as a timing failure;
        // the elapsed floor then proves the run was not vacuous.
        assert_eq!(
            result,
            InvocationResult::Succeeded,
            "§1.7: a no-tick CoarseSpawnDone engine's no-progress leg is inert (streaming-only), so a ~1 s \
             quiet-but-working run completes to Succeeded — bounded only by the (generous) wall-clock"
        );
        assert!(
            started.elapsed() >= Duration::from_millis(500),
            "non-vacuity: the quiet child must really have run PAST the 50 ms no_progress bound (ran {:?})",
            started.elapsed()
        );
    }

    // ─── P4.18.3: the process-group / Job-Object REAP regression (the P0.5.9 home) ────────────────────
    //
    // "After a kill, NO orphaned descendant of the engine survives." The kill has three triggers and they
    // fail INDEPENDENTLY, so each is regressed where its mechanism lives: the CANCEL trigger is
    // `crate::isolation`'s `a_cancel_group_kills_the_engines_descendants`, the Windows job-teardown trigger
    // (the memory-cap / kill-on-job-close path) is `crate::platform`'s
    // `dropping_an_armed_job_reaps_the_childs_descendants_too`, and the §1.7 WATCHDOG-TIMEOUT trigger is
    // here — the only one that runs through `bounded_confined_run`, which reaps by DROPPING the pinned
    // `run_confined` future so `GroupKillGuard::Drop` issues the whole-group kill. That indirection is
    // exactly why it needs its own regression: a refactor that awaited the run instead of dropping it would
    // still return `Failed(EngineHang)` and pass every other watchdog test, while quietly leaking the tree.

    // A descendant-leaving engine: it starts a DETACHED grandchild that outlives the launcher's own reap
    // window, then hangs itself so the wall-clock watchdog fires. The grandchild writes an early marker at
    // once (non-vacuity: it really ran), then APPENDS a heartbeat once a second for far longer than the
    // test's own horizon.
    //
    // A HEARTBEAT rather than a single late marker, and that is the whole determinism of this test. A
    // one-shot "the orphan writes `alive.txt` after N seconds" marker makes the assertion depend on TWO
    // wall-clock guesses at once — the descendant must start before the reap fires, AND the test must wait
    // past `descendant_start + N`. Under a full-suite parallel run the first guess is the one that breaks:
    // the descendant had not started when the reap came, so the non-vacuity assertion failed (observed —
    // this test was rebuilt for exactly that). A heartbeat removes the second guess entirely: the parent
    // snapshots the file's LENGTH after the reap, waits a short fixed window, and asserts it did not grow.
    // That is true whenever the descendant started at all, no matter WHEN, so only the first ordering
    // remains — and it is given a generous budget and fails LOUDLY (an absent early marker) rather than
    // silently passing.
    //
    // Windows uses `waitfor.exe` rather than `ping.exe` for the sleeps for the reason the no-tick test above
    // records: under the §2.12.3 Windows tier the engine's children run below Medium and are
    // refused the device objects a socket needs, so a `ping` sleep would return instantly and the heartbeat
    // would spin at full speed. `.\` on the script path is likewise load-bearing (a bare name is not
    // resolved from the current directory on a host with `NoDefaultCurrentDirectoryInExePath` set).
    // [Build-Session-Entscheidung: P4.18.3]
    fn descendant_leaving_script(scratch: &Path) -> String {
        #[cfg(windows)]
        {
            std::fs::write(
                scratch.join("descendant.cmd"),
                "@echo off\r\n\
                 echo x> started.txt\r\n\
                 for /L %%i in (1,1,60) do (\r\n\
                 echo x>> ticks.txt\r\n\
                 %SystemRoot%\\System32\\waitfor.exe /t 1 convertiareaptick >nul 2>&1\r\n\
                 )\r\n",
            )
            .expect("write the descendant script into the scratch dir");
            "start /b cmd /d /c .\\descendant.cmd & \
             %SystemRoot%\\System32\\waitfor.exe /t 90 convertiareaphang >nul 2>&1"
                .to_owned()
        }
        #[cfg(unix)]
        {
            let _ = scratch;
            "( : > started.txt; i=0; while [ $i -lt 60 ]; do echo x >> ticks.txt; sleep 1; \
             i=$((i+1)); done ) & sleep 90"
                .to_owned()
        }
    }

    // Poll for a marker, bounded — the assertion is armed off the EARLY marker, never off a wall-clock guess
    // that could fire before the descendant even existed.
    async fn marker_appeared(marker: &Path, bound: Duration) -> bool {
        let deadline = tokio::time::Instant::now() + bound;
        while tokio::time::Instant::now() < deadline {
            if marker.exists() {
                return true;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        marker.exists()
    }

    // The heartbeat file's length — `0` while it does not exist yet, so a descendant reaped before its
    // first tick reads as "not growing" exactly like one reaped further along.
    fn heartbeat_len(path: &Path) -> u64 {
        std::fs::metadata(path).map(|meta| meta.len()).unwrap_or(0)
    }

    // §1.7/§2.12.3 (G31/G64, P4.18.3): the WALL-CLOCK watchdog's reap tears down the engine's DESCENDANT
    // too. `the_wall_clock_watchdog_reaps_an_overrunning_subprocess_to_engine_hang` above proves the
    // watchdog's VERDICT; this proves its TEARDOWN — the half that leaks in production, where a launcher
    // (`soffice`) re-execs a worker (`soffice.bin`) that a direct-child-only kill would orphan, leaving it
    // holding the scratch file the §2.6.4 cleanup then cannot remove.
    #[tokio::test]
    async fn the_watchdog_reap_leaves_no_orphaned_descendant() {
        let scratch = tempfile::tempdir().expect("a real scratch dir for the confined cwd");
        let script = descendant_leaving_script(scratch.path());
        let (hanging, program) = seam_shell_invocation(&script, scratch.path().to_path_buf());
        let started = scratch.path().join("started.txt");
        let ticks = scratch.path().join("ticks.txt");
        // 10 s of wall clock is the descendant's budget to exist before the reap — five times what a
        // detached grandchild needs on an idle host, so a fully loaded CI runner still clears it. The
        // heartbeat runs 60 s, far past everything this test does.
        let result = bounded_confined_run(
            &hanging,
            &program,
            |_| {},
            Duration::from_secs(10), // wall_clock: the trigger
            SEAM_NO_PROGRESS,        // no_progress: inert for this CoarseSpawnDone model
        )
        .await;
        assert_eq!(
            result.result,
            InvocationResult::Failed(ConversionErrorKind::EngineHang),
            "§1.7: the wall-clock watchdog reaps an overrunning engine to Failed(EngineHang)"
        );
        assert!(
            marker_appeared(&started, Duration::from_secs(5)).await,
            "non-vacuity: the descendant must really have run, or the frozen heartbeat below would prove \
             nothing — it would just be a process that never started"
        );
        // The heartbeat is the observation: a reaped descendant stops appending; an ORPHAN keeps going,
        // whenever it happened to start. A short settle first — an append already in flight when the kill
        // lands may still complete, and reading across that would be a one-off FALSE RED; bounded and
        // one-directional, it can never hide a survivor.
        tokio::time::sleep(Duration::from_millis(250)).await;
        let at_reap = heartbeat_len(&ticks);
        // Several of the descendant's own tick intervals: a survivor appends throughout this window.
        tokio::time::sleep(Duration::from_secs(5)).await;
        assert_eq!(
            heartbeat_len(&ticks),
            at_reap,
            "§1.7/§2.12.3: the watchdog's reap group-killed the engine's DESCENDANT too — a teardown that \
             only killed the immediate child would have left it appending to its heartbeat throughout this \
             window (the `soffice` → `soffice.bin` orphan class)"
        );
    }

    // §1.7/§3.5 (G15, P4.12): the `classify_exit` refinement is exhaustive and correct — a completed nonzero
    // exit is refined via the engine's classify_failure (keyed on BOTH the exit and the stderr); Succeeded, a
    // user Cancelled, and a NO-EXIT fault (exit `None`) pass through unchanged (a no-exit InternalError floor
    // must never be mis-classified as an engine crash).
    #[test]
    fn classify_exit_refines_a_completed_nonzero_exit_and_passes_everything_else_through() {
        let exit = nonzero_exit_status();
        assert_eq!(
            classify_exit(
                InvocationResult::Failed(ConversionErrorKind::EngineCrash),
                Some(exit),
                b"",
                &SeamEngine,
            ),
            InvocationResult::Failed(ConversionErrorKind::EngineError),
            "a completed nonzero exit with unremarkable stderr → SeamEngine's generic EngineError"
        );
        assert_eq!(
            classify_exit(
                InvocationResult::Failed(ConversionErrorKind::EngineCrash),
                Some(exit),
                b"the file is locked",
                &SeamEngine,
            ),
            InvocationResult::Failed(ConversionErrorKind::PasswordProtected),
            "a completed nonzero exit whose stderr matches the engine pattern → the engine-classified kind"
        );
        assert_eq!(
            classify_exit(
                InvocationResult::Failed(ConversionErrorKind::InternalError),
                None,
                b"whatever",
                &SeamEngine,
            ),
            InvocationResult::Failed(ConversionErrorKind::InternalError),
            "a no-exit fault (exit None) keeps its floor kind — classify_failure is never called without an exit"
        );
        assert_eq!(
            classify_exit(
                InvocationResult::Succeeded,
                Some(exit),
                b"locked",
                &SeamEngine
            ),
            InvocationResult::Succeeded,
            "a success is never classified, even if an exit status is present"
        );
        assert_eq!(
            classify_exit(InvocationResult::Cancelled, None, b"", &SeamEngine),
            InvocationResult::Cancelled,
            "a user cancel is never classified"
        );
    }

    // ─── P4.9: the §3.2.1 two-step probe-then-encode sequencing (run_probe_then_encode) ──
    //
    // Exercised via a SYNTHETIC probe engine (no v1 probe-requiring engine exists before P6, §3.2.2) over a
    // REAL subprocess (the platform shell) — the isolation layer is never mocked (test-strategy §0.1). The
    // synthetic engine's parse_probe reads a `duration_us=<n>` line (its stand-in for the §3.5.1 ffprobe JSON
    // parse P6.10 supplies) and its plan_encode builds the encode Invocation carrying FfmpegKeyValue
    // { duration_us } FROM that probe (never a pre-probe struct, §3.2.1). The probe envelope is the
    // CoarseSpawnDone shell sub-invocation `seam_shell_invocation` builds (its stdout is buffered whole, §1.7).

    // A cfg(test)-only probe-requiring engine (the P4.9 synthetic exerciser): parse_probe → ProbeOutput from a
    // `duration_us=<n>` line; plan_encode → the encode Invocation carrying the probe's duration_us as the
    // FfmpegKeyValue denominator when `encode_ok`, else a pure PlanError (the plan_encode-failure leg). The
    // other methods carry the honest fixture shapes (plan() is the mis-sequenced-lifecycle error — never called
    // by the sequencing, which builds the probe envelope directly), exercised by the trait-surface test below.
    // [Build-Session-Entscheidung: P4.9]
    struct SyntheticProbeEngine {
        encode_ok: bool,
    }
    impl Engine for SyntheticProbeEngine {
        fn id(&self) -> EngineId {
            EngineId::FFmpeg
        }
        fn descriptor(&self) -> EngineDescriptor {
            EngineDescriptor {
                id: EngineId::FFmpeg,
                serialised_only: false,
                kind: EngineKind::Subprocess,
            }
        }
        // The §3.2.1 two-step shape this stand-in models is the video FFmpeg one, whose §0.9 row is
        // "FFmpeg (video re-encode) | low — 1–2" — the WORST-CASE row a probe-requiring engine must
        // declare, since the permit is taken before the probe can say whether the item re-encodes.
        fn parallelism(&self, _item: &DroppedItem, _target: TargetId) -> EngineParallelism {
            EngineParallelism::VideoReencode
        }
        fn capabilities(
            &self,
            _platform: Platform,
            _patents: &PatentDisposition,
        ) -> Vec<EngineCapability> {
            Vec::new()
        }
        fn plan(
            &self,
            _item: &DroppedItem,
            _target: TargetId,
            _input: &Path,
            _out_tmp: &TempPath,
        ) -> Result<PlanOutcome, PlanError> {
            Err(PlanError {
                kind: ConversionErrorKind::InternalError,
                detail: "synthetic probe engine is driven via the test-built probe envelope"
                    .to_owned(),
            })
        }
        // The §3.5.1-adapter stand-in: parse the synthetic `duration_us=<n>` probe line into a ProbeOutput.
        // No-panic (lines / strip_prefix / parse().ok(), never an index/unwrap).
        fn parse_probe(&self, stdout: &[u8]) -> Result<ProbeOutput, PlanError> {
            let text = String::from_utf8_lossy(stdout);
            let duration_us = text
                .lines()
                .find_map(|line| line.trim().strip_prefix("duration_us="))
                .and_then(|value| value.trim().parse::<u64>().ok())
                .ok_or_else(|| PlanError {
                    kind: ConversionErrorKind::InternalError,
                    detail: "no duration_us in synthetic probe stdout".to_owned(),
                })?;
            Ok(ProbeOutput {
                duration_us,
                inner_codecs: vec!["h264".to_owned()],
                rotation_deg: None,
                interlaced: None,
            })
        }
        // The encode Invocation carries FfmpegKeyValue { duration_us } built FROM the probe here — never
        // mutated onto a pre-probe struct (§3.2.1); out_tmp None (the plan-time shape; §1.7 populates it).
        fn plan_encode(
            &self,
            _item: &DroppedItem,
            _target: TargetId,
            _input: &Path,
            _out_tmp: &TempPath,
            probe: &ProbeOutput,
        ) -> Result<Invocation, PlanError> {
            if !self.encode_ok {
                return Err(PlanError {
                    kind: ConversionErrorKind::InternalError,
                    detail: "synthetic plan_encode failure".to_owned(),
                });
            }
            Ok(Invocation {
                program: EngineProgram::Sidecar(EngineId::FFmpeg),
                args: vec![OsString::from("-i"), OsString::from("in.mp4")],
                cwd: None,
                env: Vec::new(),
                stdin: StdinPlan::None,
                progress: ProgressModel::FfmpegKeyValue {
                    duration_us: probe.duration_us,
                },
                out_tmp: None,
            })
        }
        // Classifies a nonzero engine exit as EngineError (the generic "clean nonzero exit" §2.8 kind),
        // DELIBERATELY distinct from the InternalError its plan/parse seams use — so the P4.12 probe-leg
        // exit-classification test can OBSERVE that the routing invoked classify_failure (a distinct kind proves
        // it, an InternalError would be ambiguous with the parse/plan-error path). A real §3.5.1 adapter keys on
        // ffprobe stderr patterns.
        fn classify_failure(&self, _exit: ExitStatus, _stderr: &str) -> ConversionErrorKind {
            ConversionErrorKind::EngineError
        }
    }

    // §6.4.1 unit (G15, P4.9): the synthetic fixture is a well-formed §3.2.2 `Engine` — its
    // id/descriptor/capabilities/plan/classify_failure carry the honest fixture shapes the sequencing tests
    // depend on a valid `&dyn Engine` for. `plan()` is the mis-sequenced-lifecycle honest error (§1.7 never
    // calls it on this fixture — the tests build the probe envelope directly). Proves the fixture + keeps its
    // whole trait surface exercised.
    #[test]
    fn synthetic_probe_engine_is_a_well_formed_engine() {
        let engine = SyntheticProbeEngine { encode_ok: true };
        assert_eq!(engine.id(), EngineId::FFmpeg);
        let descriptor = engine.descriptor();
        assert_eq!(descriptor.id, EngineId::FFmpeg);
        assert!(!descriptor.serialised_only);
        assert_eq!(descriptor.kind, EngineKind::Subprocess);
        assert!(
            engine
                .capabilities(
                    Platform::Linux,
                    &PatentDisposition {
                        heic_hevc: CodecPosture::Available,
                        aac: CodecPosture::Available,
                        h264: CodecPosture::Available,
                    },
                )
                .is_empty(),
            "§3.2.2: the synthetic fixture declares no capability rows"
        );
        assert_eq!(
            engine
                .plan(
                    &csv_dropped_item(),
                    TargetId::Format(FormatId::Tsv),
                    Path::new("in.mp4"),
                    &throwaway_temp_path(),
                )
                .expect_err(
                    "§3.2.2: the fixture's plan() is the mis-sequenced-lifecycle honest error"
                )
                .kind,
            ConversionErrorKind::InternalError
        );
        // [Test-Change: P4.12 — old-obsolete+new-correct, §3.5] the fixture's classify_failure was refined from
        // InternalError to EngineError (a distinct "clean nonzero exit" kind, unlike the InternalError its
        // plan/parse seams use) so the P4.12 probe-leg exit-classification test can OBSERVE the classify result;
        // the old InternalError expectation is obsolete, the new EngineError is the fixture's value by construction.
        assert_eq!(
            engine.classify_failure(nonzero_exit_status(), "err"),
            ConversionErrorKind::EngineError
        );
    }

    // §1.7/§3.2.1 (G15): the happy path — a clean probe (CoarseSpawnDone shell echoing `duration_us=1500000`)
    // is buffered, parse_probe reads it into a ProbeOutput, and plan_encode finalises the encode Invocation
    // whose FfmpegKeyValue denominator is the probe's duration_us (built in plan_encode, NOT mutated onto a
    // pre-probe struct, §3.2.1). Over a REAL subprocess through the §2.12 confinement.
    #[tokio::test]
    async fn probe_then_encode_parses_the_probe_stdout_and_finalises_the_encode() {
        let scratch = tempfile::tempdir().expect("a real scratch dir for the confined cwd");
        #[cfg(windows)]
        let raw = "echo duration_us=1500000";
        #[cfg(unix)]
        let raw = "printf 'duration_us=1500000\\n'";
        let (probe, program) = seam_shell_invocation(raw, scratch.path().to_path_buf());
        let out_tmp = throwaway_temp_path();
        let encode = run_probe_then_encode(
            &SyntheticProbeEngine { encode_ok: true },
            &probe,
            &program,
            &csv_dropped_item(),
            TargetId::Format(FormatId::Tsv),
            Path::new("in.mp4"),
            &out_tmp,
            SEAM_WALL_CLOCK,
            SEAM_NO_PROGRESS,
        )
        .await
        .expect("§3.2.1: a clean probe → parse_probe → plan_encode yields the finalised encode Invocation");
        assert_eq!(
            encode.progress,
            ProgressModel::FfmpegKeyValue {
                duration_us: 1_500_000
            },
            "§3.2.1: the encode's FfmpegKeyValue denominator comes FROM the parsed probe, built in plan_encode"
        );
        assert!(
            encode.out_tmp.is_none(),
            "§3.2.2: plan_encode constructs out_tmp None; §1.7 populates Some(temp) at spawn time"
        );
        assert!(
            matches!(encode.program, EngineProgram::Sidecar(EngineId::FFmpeg)),
            "§3.2.1: the finalised leg is the ffmpeg encode Invocation"
        );
    }

    // §1.7/§3.5 (G15, P4.12): a nonzero-exit probe is refined through the engine's classify_failure (the P4.12
    // probe-leg routing, `classify_exit`) and NEVER reaches parse_probe/plan_encode — the caller projects the
    // classified result.
    // [Test-Change: P4.12 — old-obsolete+new-correct, §1.7/§3.5] formerly asserted the raw reap-mapped
    // `EngineCrash` FLOOR; P4.12's `classify_exit` on the probe leg now refines a nonzero probe exit via the
    // engine's §3.5 classify_failure (SyntheticProbeEngine → EngineError), so the old floor expectation is
    // obsolete and the new classified expectation is correct per §1.7 "exit ≠0 → §3.5 classify_failure".
    #[tokio::test]
    async fn a_failed_probe_returns_its_result_and_never_reaches_the_parse_or_encode() {
        let scratch = tempfile::tempdir().expect("a real scratch dir for the confined cwd");
        let (probe, program) = seam_shell_invocation("exit 3", scratch.path().to_path_buf());
        let out_tmp = throwaway_temp_path();
        let err = run_probe_then_encode(
            &SyntheticProbeEngine { encode_ok: true },
            &probe,
            &program,
            &csv_dropped_item(),
            TargetId::Format(FormatId::Tsv),
            Path::new("in.mp4"),
            &out_tmp,
            SEAM_WALL_CLOCK,
            SEAM_NO_PROGRESS,
        )
        .await
        .expect_err("§1.7: a nonzero-exit probe yields no encode");
        assert_eq!(
            err,
            InvocationResult::Failed(ConversionErrorKind::EngineError),
            "§1.7/§3.5 (P4.12): a nonzero probe exit is refined via classify_failure (→ EngineError here), \
             returned for the caller to project — never the raw EngineCrash floor"
        );
    }

    // §1.7/§0.4.4 (G15): a pre-tripped cancel token routed through the probe leg yields Cancelled — never a
    // fabricated encode; the probe carries the same §1.7 cancel semantics run_confined honours.
    #[tokio::test]
    async fn a_cancelled_probe_returns_cancelled_and_never_parses() {
        let scratch = tempfile::tempdir().expect("a real scratch dir for the confined cwd");
        #[cfg(windows)]
        let script = "%SystemRoot%\\System32\\ping.exe -n 30 127.0.0.1 >nul";
        #[cfg(unix)]
        let script = "while :; do :; done";
        let (probe, program) = seam_shell_invocation(script, scratch.path().to_path_buf());
        probe.cancel.cancel();
        let out_tmp = throwaway_temp_path();
        let err = run_probe_then_encode(
            &SyntheticProbeEngine { encode_ok: true },
            &probe,
            &program,
            &csv_dropped_item(),
            TargetId::Format(FormatId::Tsv),
            Path::new("in.mp4"),
            &out_tmp,
            SEAM_WALL_CLOCK,
            SEAM_NO_PROGRESS,
        )
        .await
        .expect_err("§1.7: a cancelled probe yields no encode");
        assert_eq!(
            err,
            InvocationResult::Cancelled,
            "§1.7: a cancelled probe returns Cancelled, never a fabricated encode"
        );
    }

    // §1.7 (G15, P4.12): the PROBE leg is now bounded by the SAME §1.7 watchdog as the encode leg — a hung
    // probe (a wedged ffprobe on a hostile file) is reaped to Err(Failed(EngineHang)) rather than hanging
    // forever, closing the gap where run_probe_then_encode called run_confined directly with no timeout. The
    // probe is CoarseSpawnDone (no ticks), so the WALL-CLOCK is its bound (the no_progress leg is inert); a
    // BROKEN watchdog would instead block until the ~10 s sleep exits, failing this assertion.
    // [Build-Session-Entscheidung: P4.12]
    #[tokio::test]
    async fn a_hung_probe_is_reaped_to_engine_hang_by_the_shared_watchdog() {
        let scratch = tempfile::tempdir().expect("a real scratch dir for the confined cwd");
        #[cfg(windows)]
        let script = "%SystemRoot%\\System32\\ping.exe -n 11 127.0.0.1 >nul";
        #[cfg(unix)]
        let script = "sleep 10";
        let (probe, program) = seam_shell_invocation(script, scratch.path().to_path_buf());
        let out_tmp = throwaway_temp_path();
        let err = run_probe_then_encode(
            &SyntheticProbeEngine { encode_ok: true },
            &probe,
            &program,
            &csv_dropped_item(),
            TargetId::Format(FormatId::Tsv),
            Path::new("in.mp4"),
            &out_tmp,
            Duration::from_millis(50), // wall_clock: tight — the probe's total budget is exceeded fast
            SEAM_NO_PROGRESS,          // no_progress: generous (inert for CoarseSpawnDone anyway)
        )
        .await
        .expect_err("§1.7: a hung probe yields no encode");
        assert_eq!(
            err,
            InvocationResult::Failed(ConversionErrorKind::EngineHang),
            "§1.7 (P4.12): the probe leg's wall-clock watchdog reaps a hung probe to EngineHang — the probe is \
             now bounded by the same machinery as the encode leg, never an unbounded wait"
        );
    }

    // §3.2.1 (G15): a clean probe whose stdout carries no `duration_us=` line makes parse_probe fail — the
    // item fails Failed(kind) (the pure-planning-failure path), never a fabricated encode.
    #[tokio::test]
    async fn an_unparseable_probe_stdout_fails_the_item_without_encoding() {
        let scratch = tempfile::tempdir().expect("a real scratch dir for the confined cwd");
        #[cfg(windows)]
        let raw = "echo no-duration-here";
        #[cfg(unix)]
        let raw = "printf 'no-duration-here\\n'";
        let (probe, program) = seam_shell_invocation(raw, scratch.path().to_path_buf());
        let out_tmp = throwaway_temp_path();
        let err = run_probe_then_encode(
            &SyntheticProbeEngine { encode_ok: true },
            &probe,
            &program,
            &csv_dropped_item(),
            TargetId::Format(FormatId::Tsv),
            Path::new("in.mp4"),
            &out_tmp,
            SEAM_WALL_CLOCK,
            SEAM_NO_PROGRESS,
        )
        .await
        .expect_err("§3.2.1: an unparseable probe fails the item");
        assert_eq!(
            err,
            InvocationResult::Failed(ConversionErrorKind::InternalError),
            "§3.2.1: a parse_probe PlanError maps to Failed(kind), never a fabricated encode"
        );
    }

    // §3.2.1 (G15): a clean probe whose parse SUCCEEDS but whose plan_encode fails (the `encode_ok: false`
    // fixture leg) makes the item fail Failed(kind) — the second pure-planning-failure arm, never a fabricated
    // encode.
    #[tokio::test]
    async fn a_plan_encode_failure_after_a_clean_probe_fails_the_item() {
        let scratch = tempfile::tempdir().expect("a real scratch dir for the confined cwd");
        #[cfg(windows)]
        let raw = "echo duration_us=1000";
        #[cfg(unix)]
        let raw = "printf 'duration_us=1000\\n'";
        let (probe, program) = seam_shell_invocation(raw, scratch.path().to_path_buf());
        let out_tmp = throwaway_temp_path();
        let err = run_probe_then_encode(
            &SyntheticProbeEngine { encode_ok: false },
            &probe,
            &program,
            &csv_dropped_item(),
            TargetId::Format(FormatId::Tsv),
            Path::new("in.mp4"),
            &out_tmp,
            SEAM_WALL_CLOCK,
            SEAM_NO_PROGRESS,
        )
        .await
        .expect_err("§3.2.1: a plan_encode failure after a clean probe fails the item");
        assert_eq!(
            err,
            InvocationResult::Failed(ConversionErrorKind::InternalError),
            "§3.2.1: a plan_encode PlanError maps to Failed(kind), never a fabricated encode"
        );
    }

    // §6.4.1 unit (G15): the §3.2.2 parse_probe DEFAULT impl is the single-step-engine seam (P4.9) — §1.7 only
    // calls parse_probe after a PlanOutcome::Probe, so the single-step native engine reaching it is a
    // mis-sequenced lifecycle: the spec's InternalError PlanError carrying the spec's detail string (the
    // plan_encode-default sibling).
    #[test]
    fn parse_probe_default_is_the_internal_error_seam() {
        let engine = NativeCsvTsvEngine;
        let err = engine
            .parse_probe(b"duration_us=1")
            .expect_err("§3.2.2: a single-step engine has no probe stdout parser");
        assert_eq!(err.kind, ConversionErrorKind::InternalError);
        assert_eq!(
            err.detail, "engine has no probe stdout parser",
            "§3.2.2: the default-impl detail string is the spec's, verbatim"
        );
    }
}

#[cfg(test)]
mod transform_tests {
    //! §6.4.1 unit (G15) for the P3.41 §3.5.6 native CSV/TSV streamed transform. Exercises `transform_bytes`
    //! (the byte->byte core) over crafted inputs + `csv_tsv_transform` over a real temp file. Pins: both
    //! directions (CSV<->TSV); RFC-4180 re-quoting when a field contains the NEW delimiter / a quote / a
    //! newline; CSV-injection literal preservation (leading `= + - @` unchanged); non-UTF-8 -> UTF-8
    //! transcode; BOM stripping; the §2.10.2 fail-clearly on invalid bytes; an ambiguous delimiter -> error;
    //! LF output; determinism; and the `from_token` / error-mapping contracts. (The output-VALIDITY corpus
    //! bar G31/G32 binds these to real reader-read-back at P3.61-P3.63.)
    use super::*;

    /// Run `transform_bytes` and return the produced output bytes (the common test shape). Progress is
    /// discarded here (the content assertions do not depend on it) — the P3.43 progress contract is asserted by
    /// its own `transform_reports_*` tests below via [`transform_collecting_ticks`].
    fn transform(bytes: &[u8], target: CsvTsvTarget) -> Result<Vec<u8>, TransformError> {
        let mut out = Vec::new();
        let status = transform_bytes(bytes, target, &mut out, &mut |_| {}, &mut || false)?;
        assert_eq!(
            status,
            TransformStatus::Completed,
            "the never-cancelling transform runs to completion"
        );
        Ok(out)
    }

    /// Run `transform_bytes`, returning both the output bytes AND the ordered progress fractions `on_progress`
    /// received — the P3.43 self-reported-progress test shape (never cancels).
    fn transform_collecting_ticks(
        bytes: &[u8],
        target: CsvTsvTarget,
    ) -> Result<(Vec<u8>, Vec<f32>), TransformError> {
        let mut out = Vec::new();
        let mut ticks = Vec::new();
        let status = transform_bytes(
            bytes,
            target,
            &mut out,
            &mut |fraction| ticks.push(fraction),
            &mut || false,
        )?;
        assert_eq!(
            status,
            TransformStatus::Completed,
            "the never-cancelling transform runs to completion"
        );
        Ok((out, ticks))
    }

    #[test]
    fn csv_to_tsv_swaps_the_delimiter() {
        let out = transform(b"a,b,c\n1,2,3\n", CsvTsvTarget::Tsv).expect("valid CSV transforms");
        assert_eq!(
            out, b"a\tb\tc\n1\t2\t3\n",
            "§3.5.6: comma source -> tab-delimited output, LF terminator"
        );
    }

    // §3.5.6 / spreadsheets.md "CSV → TSV not lossy" edge cases (P3.75 sweep): a GENUINELY-empty line (zero
    // bytes between two terminators — no fields at all) is NOT an RFC-4180 record and is DROPPED, exactly as
    // every mainstream CSV reader does; but a line with ANY content — here a whitespace-only field — IS a
    // record and is preserved. Pins the disclosed blank-line normalisation so it is reviewed, not accidental.
    #[test]
    fn a_genuinely_empty_line_is_dropped_but_a_content_line_is_kept() {
        let dropped = transform(b"a,b\n\nc,d\n", CsvTsvTarget::Tsv).expect("transforms");
        assert_eq!(
            dropped, b"a\tb\nc\td\n",
            "§3.5.6: a zero-field blank line is not a record and is dropped (universal CSV convention)"
        );
        let kept = transform(b"a,b\n \nc,d\n", CsvTsvTarget::Tsv).expect("transforms");
        assert_eq!(
            kept, b"a\tb\n \nc\td\n",
            "§3.5.6: a whitespace-only line has content → it IS a one-field record and is preserved"
        );
    }

    #[test]
    fn tsv_to_csv_swaps_the_delimiter() {
        let out =
            transform(b"a\tb\tc\n1\t2\t3\n", CsvTsvTarget::Csv).expect("valid TSV transforms");
        assert_eq!(
            out, b"a,b,c\n1,2,3\n",
            "§3.5.6: tab source -> comma-delimited output"
        );
    }

    #[test]
    fn a_field_containing_the_new_delimiter_is_rfc4180_requoted() {
        // A comma-CSV field `b\tc` contains a TAB; converting to TSV the tab is the NEW delimiter, so the field
        // must be RFC-4180 quoted to stay one field.
        let out = transform(b"h1,h2,h3\na,b\tc,d\n", CsvTsvTarget::Tsv).expect("transforms");
        assert_eq!(
            out, b"h1\th2\th3\na\t\"b\tc\"\td\n",
            "§3.5.6: a field containing the NEW (tab) delimiter is re-quoted"
        );
    }

    #[test]
    fn a_field_with_an_embedded_quote_is_requoted_and_doubled() {
        let out = transform(b"col1,col2\n\"a\"\"b\",c\n", CsvTsvTarget::Tsv).expect("transforms");
        assert_eq!(
            out, b"col1\tcol2\n\"a\"\"b\"\tc\n",
            "§3.5.6: a field with an embedded quote is re-quoted, the quote doubled"
        );
    }

    #[test]
    fn a_field_with_an_embedded_newline_is_requoted() {
        let out = transform(b"col1,col2\n\"p\nq\",z\n", CsvTsvTarget::Tsv).expect("transforms");
        assert_eq!(
            out, b"col1\tcol2\n\"p\nq\"\tz\n",
            "§3.5.6: a field with an embedded newline is re-quoted"
        );
    }

    #[test]
    fn a_plain_field_is_never_quoted() {
        let out = transform(b"a,bcd,e\n1,2,3\n", CsvTsvTarget::Tsv).expect("transforms");
        assert_eq!(
            out, b"a\tbcd\te\n1\t2\t3\n",
            "§3.5.6: a plain field (no delimiter/quote/newline) is written bare (QuoteStyle::Necessary)"
        );
    }

    #[test]
    fn leading_formula_chars_are_preserved_literally() {
        // §3.5.6 CSV-injection-safe: a leading `= + - @` field stays LITERAL text — the transform never
        // prefixes or mangles it, and (having no delimiter/quote/newline) it is written bare, its value
        // byte-for-byte. The G32 output-validity reader binds this literal-preservation at P3.42.
        let out = transform(b"=1+1,+2,-3,@cmd\nx,y,z,w\n", CsvTsvTarget::Tsv).expect("transforms");
        assert_eq!(
            out, b"=1+1\t+2\t-3\t@cmd\nx\ty\tz\tw\n",
            "§3.5.6: leading = + - @ stay literal (never re-interpreted / prefixed)"
        );
    }

    #[test]
    fn non_utf8_source_is_transcoded_to_utf8() {
        // A Windows-1252 source (0xE9 = e-acute) -> detected as a single-byte codepage (not valid UTF-8) ->
        // decoded -> UTF-8 output (e-acute = 0xC3 0xA9), §2.10.2.
        let out = transform(b"nom,ville\ncaf\xE9,paris\n", CsvTsvTarget::Tsv).expect("transcodes");
        assert_eq!(
            out,
            "nom\tville\ncafé\tparis\n".as_bytes(),
            "§2.10.2: a Windows-1252 source is transcoded to UTF-8"
        );
    }

    #[test]
    fn a_utf8_bom_is_stripped() {
        // A UTF-8 BOM (EF BB BF) is authoritative for encoding + stripped from the output (§2.10.2 no-BOM).
        let out = transform(b"\xEF\xBB\xBFa,b\n1,2\n", CsvTsvTarget::Tsv).expect("transforms");
        assert_eq!(
            out, b"a\tb\n1\t2\n",
            "§2.10.2: the UTF-8 BOM is stripped (output UTF-8, no BOM)"
        );
    }

    #[test]
    fn invalid_bytes_fail_clearly_never_mojibake() {
        // A source whose header (first MAX_HEADER_WINDOW bytes) is valid UTF-8 CSV but whose BODY carries an
        // invalid UTF-8 byte (0xFF): detected UTF-8 from the header, then `decode` flags had_errors ->
        // Malformed (§2.10.2 "fail clearly, never emit mojibake") — NOT a silent U+FFFD replacement.
        let mut bytes = b"a,b\n".repeat(MAX_HEADER_WINDOW / 4); // >= MAX_HEADER_WINDOW valid UTF-8
        bytes.extend_from_slice(b"x,\xFF\n"); // invalid UTF-8 in the body
        let err = transform(&bytes, CsvTsvTarget::Tsv).expect_err("invalid UTF-8 fails");
        assert!(
            matches!(err, TransformError::Malformed),
            "§2.10.2: invalid bytes -> Malformed, never mojibake"
        );
    }

    #[test]
    fn an_ambiguous_delimiter_fails() {
        // A single-column source with no consistent multi-field delimiter -> classify_delimiter Ambiguous ->
        // the transform declines (it cannot re-quote a structure it cannot parse). Such a file is Uncertain at
        // intake and never routed here; the transform guards defensively.
        let err =
            transform(b"alpha\nbeta\ngamma\n", CsvTsvTarget::Tsv).expect_err("ambiguous fails");
        assert!(
            matches!(err, TransformError::AmbiguousDelimiter),
            "an undetectable delimiter -> AmbiguousDelimiter"
        );
    }

    #[test]
    fn output_uses_lf_not_crlf() {
        let out = transform(b"a,b\n1,2\n", CsvTsvTarget::Tsv).expect("transforms");
        assert!(
            !out.contains(&b'\r'),
            "[P3.41]: the output line terminator is LF, never the RFC-4180 CRLF"
        );
    }

    #[test]
    fn the_transform_is_deterministic() {
        let input = b"a,b\tc,d\n\"x\"\"y\",1,2\n";
        let first = transform(input, CsvTsvTarget::Tsv).expect("transforms");
        let second = transform(input, CsvTsvTarget::Tsv).expect("transforms");
        assert_eq!(
            first, second,
            "§3.5.6 / P3.61: the transform is deterministic (sha256(out1) == sha256(out2))"
        );
    }

    #[test]
    fn csv_tsv_transform_reads_a_real_file() {
        // The path wrapper over a real temp file (real-FS, test-strategy §0.1) — the same core, read from disk.
        let dir = tempfile::tempdir().expect("temp dir");
        let src = dir.path().join("data.csv");
        std::fs::write(&src, b"a,b\n1,2\n").expect("write source");
        let mut out = Vec::new();
        // [Test-Change: P3.43 — old-obsolete+new-correct, §1.7] on_progress (P3.43) + should_cancel (P3.44) args added: the old call form is obsolete, the new call correct, success check unchanged; fmt wrapped the call so G70 --diff over-reads the old line — no expectation relaxed, no regression hidden.
        csv_tsv_transform(&src, CsvTsvTarget::Tsv, &mut out, &mut |_| {}, &mut || {
            false
        })
        .expect("transforms a real file");
        assert_eq!(
            out, b"a\tb\n1\t2\n",
            "§3.5.6: the path wrapper reads + transforms a real source file"
        );
    }

    // §6.4.1 unit (G15): the P3.43 §1.7/§1.11 self-reported progress. A source below one PROGRESS_CHUNK_BYTES
    // chunk crosses no boundary, so the transform emits ONLY the final 1.0 completion tick (§1.7 "sub-100-KB
    // input → single tick", wire-indistinguishable from CoarseSpawnDone).
    #[test]
    fn transform_reports_only_a_final_completion_tick_for_a_sub_chunk_source() {
        let (_out, ticks) =
            transform_collecting_ticks(b"a,b\n1,2\n", CsvTsvTarget::Tsv).expect("transforms");
        assert_eq!(
            ticks.as_slice(),
            &[1.0],
            "§1.7/§1.11: a sub-chunk source emits ONLY the final 1.0 tick"
        );
    }

    // §6.4.1 unit (G15): the P3.43 progress fraction basis. A source spanning several PROGRESS_CHUNK_BYTES
    // chunks emits intermediate `bytes_processed / source_size` ticks — monotonically non-decreasing, each in
    // [0,1) — followed by the sole final 1.0 (§1.7/§1.11).
    #[test]
    fn transform_reports_monotonic_fractions_ending_in_one_for_a_multi_chunk_source() {
        // A CSV a few chunks wide, so the reader crosses several boundaries. Every row is well-formed so the
        // record pass never short-circuits.
        let mut source = Vec::new();
        let mut row = 0u32;
        while source.len() < PROGRESS_CHUNK_BYTES * 3 {
            source.extend_from_slice(format!("{row},value-{row},{row}\n").as_bytes());
            row = row.wrapping_add(1);
        }
        let (out, ticks) =
            transform_collecting_ticks(&source, CsvTsvTarget::Tsv).expect("transforms");
        assert!(!out.is_empty(), "the multi-chunk source produced output");
        assert!(
            ticks.len() >= 2,
            "§1.11: a multi-chunk source emits intermediate ticks plus the final 1.0: {ticks:?}"
        );
        assert_eq!(
            ticks.last().copied(),
            Some(1.0),
            "§1.11: the final tick is the completion 1.0"
        );
        for pair in ticks.windows(2) {
            assert!(
                pair[0] <= pair[1],
                "§1.11: fractions are monotonically non-decreasing: {ticks:?}"
            );
        }
        for &fraction in &ticks[..ticks.len() - 1] {
            assert!(
                (0.0..1.0).contains(&fraction),
                "§1.11: each intermediate fraction is in [0,1): {fraction}"
            );
        }
    }

    // §6.4.1 unit (G15): the P3.43 progress gate is on the DECODED text, NOT the raw source bytes — the
    // discriminating case. A Latin-1 / Windows-1252 source of high-range bytes (0xE9 = 'é' → the 2-byte UTF-8
    // U+00E9) EXPANDS on decode, so a source that is BELOW one chunk on disk but whose DECODED text exceeds one
    // chunk must still report intermediate progress. A source-byte gate would see `< 1 chunk` → single tick
    // (the regression this pins); the `text_len` gate emits real intermediates (§1.11 "working, not hung").
    #[test]
    fn transform_reports_progress_when_a_sub_chunk_source_decodes_past_a_chunk() {
        let mut source = Vec::new();
        // ~75 KiB source (< one 100 KiB chunk) of mostly high-range bytes → the decoded UTF-8 exceeds one chunk.
        while source.len() < PROGRESS_CHUNK_BYTES * 3 / 4 {
            source.extend([0xE9u8; 20]);
            source.push(b',');
            source.extend([0xE9u8; 20]);
            source.push(b'\n');
        }
        assert!(
            source.len() < PROGRESS_CHUNK_BYTES,
            "the source is deliberately below one chunk on disk ({} bytes)",
            source.len()
        );
        let (out, ticks) = transform_collecting_ticks(&source, CsvTsvTarget::Tsv)
            .expect("transforms a high-range single-byte source");
        assert!(!out.is_empty(), "the sub-chunk source produced output");
        assert!(
            ticks.len() >= 2,
            "§1.11: a sub-chunk SOURCE whose decoded text spans chunks still emits intermediate ticks: {ticks:?}"
        );
        assert_eq!(
            ticks.last().copied(),
            Some(1.0),
            "§1.11: the final tick is the completion 1.0"
        );
    }

    // §6.4.1 unit (G15): the P3.44 cooperative cancel. A `should_cancel` firing at the first chunk boundary
    // stops the transform MID-STREAM → TransformStatus::Cancelled, a partial (< full) output, and NO final
    // 1.0 completion tick (§1.7 InProcessNative cancel: "cleanly discards the one in progress").
    #[test]
    fn transform_stops_mid_stream_and_reports_cancelled_when_the_poll_fires() {
        // A multi-chunk source so a boundary is crossed (the poll granularity, PROGRESS_CHUNK_BYTES).
        let mut source = Vec::new();
        while source.len() < PROGRESS_CHUNK_BYTES * 3 {
            source.extend_from_slice(b"a,b,c\n");
        }
        let full = transform(&source, CsvTsvTarget::Tsv).expect("the full transform completes");

        let mut out = Vec::new();
        let mut ticks = Vec::new();
        let status = transform_bytes(
            &source,
            CsvTsvTarget::Tsv,
            &mut out,
            &mut |fraction| ticks.push(fraction),
            &mut || true,
        )
        .expect("a cancelled transform is not an error");
        assert_eq!(
            status,
            TransformStatus::Cancelled,
            "§1.7: a firing cancel poll stops the transform mid-stream → Cancelled"
        );
        assert!(
            out.len() < full.len(),
            "§1.7: the cancelled output is partial (stopped mid-stream): {} < {}",
            out.len(),
            full.len()
        );
        assert_ne!(
            ticks.last().copied(),
            Some(1.0),
            "§1.11: no final 1.0 completion tick fires on cancel: {ticks:?}"
        );
    }

    // §6.4.1 unit (G15): the pass polls the P3.44 cancel ONLY at chunk boundaries (§1.7 InProcessNative sub-case). A
    // sub-chunk source crosses no boundary, so an always-cancelling poll is NEVER reached — the near-instant
    // pass Completes (the §1.7 "cancelling keeps the files already finished" semantics: a tiny file finishes
    // before a cancel could be observed).
    #[test]
    fn a_sub_chunk_transform_completes_even_when_the_poll_would_cancel() {
        let mut out = Vec::new();
        let status = transform_bytes(
            b"a,b\n1,2\n",
            CsvTsvTarget::Tsv,
            &mut out,
            &mut |_| {},
            &mut || true,
        )
        .expect("transforms");
        assert_eq!(
            status,
            TransformStatus::Completed,
            "§1.7: a sub-chunk source crosses no boundary, so the always-true cancel poll is never reached"
        );
        assert_eq!(
            out, b"a\tb\n1\t2\n",
            "the sub-chunk source transformed fully"
        );
    }

    #[test]
    fn from_token_parses_the_two_canonical_tokens() {
        use std::ffi::OsStr;
        assert_eq!(
            CsvTsvTarget::from_token(OsStr::new("csv")),
            Some(CsvTsvTarget::Csv)
        );
        assert_eq!(
            CsvTsvTarget::from_token(OsStr::new("tsv")),
            Some(CsvTsvTarget::Tsv)
        );
        assert_eq!(
            CsvTsvTarget::from_token(OsStr::new("xlsx")),
            None,
            "a non-CSV/TSV token -> None (a mis-routed selection)"
        );
    }

    #[test]
    fn transform_error_maps_to_the_conversion_kind() {
        assert_eq!(
            ConversionErrorKind::from(TransformError::Malformed),
            ConversionErrorKind::Corrupt
        );
        assert_eq!(
            ConversionErrorKind::from(TransformError::NotText),
            ConversionErrorKind::Corrupt
        );
        assert_eq!(
            ConversionErrorKind::from(TransformError::AmbiguousDelimiter),
            ConversionErrorKind::Corrupt
        );
        // §1.1 turn-time read failure: a now-missing source (NotFound) → Gone; permission / lock / other IO →
        // Unreadable (the outcome::read_failure_to_error_kind split).
        assert_eq!(
            ConversionErrorKind::from(TransformError::Read(io::Error::from(
                io::ErrorKind::NotFound
            ))),
            ConversionErrorKind::Gone
        );
        assert_eq!(
            ConversionErrorKind::from(TransformError::Read(io::Error::other("x"))),
            ConversionErrorKind::Unreadable
        );
        assert_eq!(
            ConversionErrorKind::from(TransformError::Write(io::Error::other("x"))),
            ConversionErrorKind::WriteFailed
        );
    }

    #[test]
    fn a_missing_source_is_a_read_error_carrying_the_io_detail() {
        // The path wrapper surfaces a real read failure as `Read(io::Error)`, and `io_source` exposes the io
        // detail for the §7.5 log (the P3.43-P3.45 executor records it). A missing file → NotFound.
        let missing = Path::new("this-convertia-source-does-not-exist.csv");
        let err = csv_tsv_transform(
            missing,
            CsvTsvTarget::Tsv,
            Vec::new(),
            &mut |_| {},
            &mut || false,
        )
        .expect_err("a missing source fails");
        assert!(
            matches!(err, TransformError::Read(_)),
            "a missing source is a Read error"
        );
        assert_eq!(
            err.io_source().map(io::Error::kind),
            Some(io::ErrorKind::NotFound),
            "the missing-file read error carries its NotFound io::Error detail (for the §7.5 log)"
        );
        assert_eq!(
            ConversionErrorKind::from(err),
            ConversionErrorKind::Gone,
            "§1.1: a turn-time-vanished source (NotFound) maps to Gone, not Unreadable"
        );
    }

    #[test]
    fn io_source_is_present_for_io_errors_and_absent_for_content_errors() {
        assert!(
            TransformError::Write(io::Error::other("x"))
                .io_source()
                .is_some(),
            "a write failure carries its io::Error source (for the §7.5 log)"
        );
        assert!(
            TransformError::Malformed.io_source().is_none(),
            "a content failure (Malformed) has no io source"
        );
    }

    // ─── P3.42 §3.5.6 CSV-injection literal-preservation (the G32 reader-side rule) ───────────────────────

    #[test]
    fn output_preserves_leading_formula_injection_cells() {
        // §3.5.6: the four leading `= + - @` cells survive as LITERAL field values when the output is read
        // back with a real RFC-4180 reader (the G32 rule, P3.42) — CSV-injection non-execution on the output.
        let out =
            transform(b"=1+1,+2,-3,@SUM(A1)\nx,y,z,w\n", CsvTsvTarget::Tsv).expect("transforms");
        assert_injection_cells_preserved(&out, b'\t', &[b"=1+1", b"+2", b"-3", b"@SUM(A1)"])
            .expect("all four leading = + - @ cells survive as literal field values");
    }

    #[test]
    fn a_requoted_injection_cell_is_still_preserved() {
        // An injection cell containing the TARGET delimiter (a tab) is RFC-4180 re-quoted to stay ONE field,
        // and still reads back as the literal cell value (the re-quote does not mangle it).
        let out = transform(b"h1,h2\n=a\tb,plain\n", CsvTsvTarget::Tsv).expect("transforms");
        assert_injection_cells_preserved(&out, b'\t', &[b"=a\tb"])
            .expect("a re-quoted injection cell survives as one literal field");
    }

    #[test]
    fn injection_cells_survive_both_directions() {
        let out = transform(b"=x\t@y\n1\t2\n", CsvTsvTarget::Csv).expect("transforms");
        assert_injection_cells_preserved(&out, b',', &[b"=x", b"@y"])
            .expect("injection cells survive TSV→CSV too");
    }

    #[test]
    fn the_injection_checker_catches_a_mangled_output() {
        // Planted-positive (non-vacuity): a hand-crafted TSV output where the `=1+1` cell was SPLIT (a stray
        // tab injected mid-cell) reads back as `=1` / `+1`, NOT a literal `=1+1` field → the checker flags it.
        let mangled = b"=1\t+1\tok\n";
        assert_eq!(
            assert_injection_cells_preserved(mangled, b'\t', &[b"=1+1"]),
            Err(InjectionCellNotPreserved {
                cell: b"=1+1".to_vec()
            }),
            "a split / mangled injection cell is caught — the checker is not vacuous"
        );
    }

    // ─── A `"` that wraps nothing (spreadsheets.md, *CSV*) ───────────────────────────────────────────────

    /// The cells an RFC-4180 reader finds.
    fn by_rfc4180(text: &[u8], separator: u8) -> Vec<Vec<String>> {
        let mut reader = csv::ReaderBuilder::new()
            .delimiter(separator)
            .has_headers(false)
            .flexible(true)
            .from_reader(text);
        let rows = reader.records().map(|row| row.expect("it is UTF-8"));
        rows.map(|row| row.iter().map(str::to_owned).collect())
            .collect()
    }

    /// The cells somebody finds who knows no quoting: a line is a row, a separator stands between two cells.
    fn by_separators_alone(text: &str, separator: char) -> Vec<Vec<String>> {
        let rows = text.split(['\r', '\n']).filter(|row| !row.is_empty());
        rows.map(|row| row.split(separator).map(str::to_owned).collect())
            .collect()
    }

    /// `text` converted, and the new file read by RFC-4180.
    fn converted(text: &str, separator: char) -> Vec<Vec<String>> {
        let target = if separator == '\t' {
            CsvTsvTarget::Csv
        } else {
            CsvTsvTarget::Tsv
        };
        let new = transform(text.as_bytes(), target).expect("the separator is found");
        by_rfc4180(&new, target.delimiter())
    }

    #[test]
    fn a_lone_mark_stays_in_its_cell_and_every_row_below_it_a_row() {
        for separator in ['\t', ';', ',', '|'] {
            let mut lines = vec![format!("part{separator}size{separator}price")];
            lines.extend((2..=532).map(|n| format!("part {n}{separator}{n} mm{separator}{n}")));
            lines[31] = format!("pipe{separator}\"5 inch{separator}10");
            let text = lines.join("\n");
            let rows = converted(&text, separator);
            assert_eq!(rows.len(), 532, "{separator:?}: every line is a row");
            assert_eq!(rows[31], ["pipe", "\"5 inch", "10"], "{separator:?}");
            assert_eq!(rows, by_separators_alone(&text, separator));

            // One row of another length, however far down, and the file is read by RFC-4180 as before.
            let text = format!("{text}\nnut{separator}1{separator}2{separator}3\n");
            assert_eq!(
                converted(&text, separator),
                by_rfc4180(text.as_bytes(), separator as u8)
            );
        }
    }

    #[test]
    fn a_mark_at_the_start_of_a_cell_wraps_it_or_not_as_the_rule_says() {
        // `/` ends a line. True: the marks are signs like any other. False: as an RFC-4180 reader has it.
        for (knows_no_quoting, table) in [
            // Nothing closes the mark: every cell down to the end comes back.
            (true, r#"part;size/pipe;3/"inch;5/nut;4/"#),
            (true, r#"part;size/pipe;3/nut;"5 inch/"#),
            (true, r#"part;size/pipe;3/nut;"/"#),
            (true, r#"part;size/pipe;3/"inch;""/nut;4/"#),
            (false, r#"part;size/pipe;3/nut;"5 inc"#),
            // Text follows the next mark: two cells come back and one keeps its mark, against those that show theirs.
            (true, r#"title;no/"A;1/"B";2/"C";3/"D";4/"#),
            (false, r#"title;no/"A;1/"B";2/"C";3/"D";4/"E";5/"#),
            (true, r#"title;no/"A;1/"B" by C;2/"D";3/"E";4/"F";5/"#),
            (true, r#"title;no/"A;1/B 24" by "C";2/"D";3/"E";4/"F";5/"#),
            (true, r#"title;no/"A" by B;1/"C";2/"#),
            (false, r#"title;no/"A" by B;1/"C";2/"D";3/"#),
            // The cell ends with a mark, too: a program that wraps every text may have forgotten to double those inside.
            (false, r#"note;no/"say "hi" to";1/Ann;2/Bob;3/"#),
            (false, r#"title;no/"A" or "B" ;1/C;2/"#),
            // A wrapped cell counts twice with a doubled mark in it.
            (false, r#"part;no/"A" by B;1/"say ""hi""" ;2/"#),
            // One with a separator or a line end in it would fall apart, with all it holds, at least into two. Only
            // more cells that come back outweigh that: not as many, and no number of kept marks.
            (true, r#"name;town/Ann;"8 Oak/Salem; OR"/b;1/"inch;2/c;3"#),
            (false, r#"name;town/Ann;"8 Oak/Salem; OR"/B;"9 Elm/Ulm; D"#),
            (false, r#"a;b/1;"2/3;4"/5;"6/7;8"x/"#),
            (false, r#"a;b/1;"2/3;4/5;6"/7;"8/9;0/"#),
            (true, r#"a;b/1;"2/3;4/5;6"/7;"8/9;0/1;2/"#),
            (false, r#"a;b/"1;2"/3;"4/5;6"#),
            (false, r#"a;b/1;"2/3;4"/"A" b;5/"C" d;6/"E" f;7/"G" h;8/"#),
            (false, r#"a;b/1;"2/3;4"/"C";5/"D;6/7;8"#),
            // What a mark takes is no loss where nothing or white space and marks alone stand in it: it is empty.
            (false, r#"title;no/"A";1/"B";2/"C";3/"D;4///"#),
            (false, r#"title;no/"A";1/"B";2/"C";3/"D;/;/;/"#),
            (false, r#"title;no/"A";1/"B";2/"C";3/"D;4/ ; / ; /"#),
            (false, r#"title;no/"A";1/"B";2/"C";3/"D;4/"";""/"";""/"#),
            // White space is what Unicode calls so.
            (false, "a;b/\"A\";1/\"B\";2/\"C\";3/\"D;4/\t;\u{a0}/"),
            // In a wrapped text a cell of marks alone counts: with ditto marks it is as large as the hurt one below it.
            (false, r#"a;b/1;"x/y;""/z;"""/2;"p/q;r/s;t"./"#),
            // The mark that closes a lone one opens no cell of its own.
            (false, r#"a;b/"x ""y""";1/"z ""y""";2/"v;"w/3;4/5;6/7;8/"#),
            // A mark in the first row matters where it opens a cell; an empty line is no row.
            (true, r#"part;size in "/pipe;3/"inch;5/nut;4/"#),
            (false, r#"part;"size"/pipe;3/"inch;5/nut;4/"#),
            (true, r#"/part;size//pipe;3/"inch;5/nut;4/"#),
            (false, r#"part;size/pipe;3/"inch;5/nut;4;x/"#),
            // Properly wrapped: white space or the end of the file behind it, marks behind separators inside.
            (false, r#"part;size/"pipe" ;3/nut;4/"#),
            (false, r#"a;b;c/1;2;3/4;"5;6""#),
            (false, r#"a;b;c/1;2;3/"4;""5"" x;""6"" y"/"#),
            // A text of two lines, each like a row of the table: in the first and the last row, in each column.
            (false, r#"a;b;c/"1;2;3/4";5;6/7;8;9/"#),
            (false, r#"a;b;c/1;"2;3/4;5";6/7;8;9/"#),
            (false, r#"a;b;c/1;2;"3/4;5;6"/7;8;9/"#),
            (false, r#"a;b;c/7;8;9/"1;2;3/4";5;6/"#),
            (false, r#"a;b;c/7;8;9/1;"2;3/4;5";6/"#),
            (false, r#"a;b;c/7;8;9/1;2;"3/4;5;6"/"#),
        ] {
            for end in ["\n", "\r\n", "\r"] {
                let table = table.replace('/', end);
                let signs = by_separators_alone(&table, ';');
                let wraps = by_rfc4180(table.as_bytes(), b';');
                assert_ne!(signs, wraps, "{table:?}: the two readings differ");
                let expected = if knows_no_quoting { signs } else { wraps };
                assert_eq!(converted(&table, ';'), expected, "{table:?}");
            }
        }
    }

    /// Proper lists of thirty rows, and what may happen to one: a line written under it by hand, a mark that nobody
    /// closes, an end in the middle of a cell. Read without quoting the addresses would fall apart and the names show
    /// their marks.
    #[test]
    fn one_loose_mark_takes_no_proper_list_apart() {
        let address = |n| format!("Ann {n},\"{n} Oak St\nSalem, OR {n}\"\n");
        let name = |n| format!("{n},\"Ann Lee\"\n");
        let addresses: String = (1..=30).map(address).collect();
        let names: String = (1..=30).map(name).collect();
        for (list, below) in [
            (&addresses, ""),
            (&addresses, "\"Bud\" Young,8 Oak St\n"),
            (&addresses, "Bud Young,\"8 Oak St\n"),
            (&addresses, "Bud Young,\"8 Oak St\nSalem, O"),
            (&names, "31,\"Bud\" Young\n"),
            (&names, "31,\"Bud Young\n"),
            (&names, "31,\"Bud Young\"\u{1a}"),
        ] {
            let text = format!("a,b\n{list}{below}");
            let rows = converted(&text, ',');
            assert_eq!(rows[1..=30], by_rfc4180(list.as_bytes(), b','), "{below:?}");
            assert_eq!(rows.len(), 31 + usize::from(!below.is_empty()), "{below:?}");
        }
    }

    /// Eight recipes, and what may happen to one: a full stop behind its closing mark, an end in the middle of it. And
    /// lists with one line by hand and nothing but empty lines or cells below it. A healthy text counts with all it
    /// holds, and what is empty counts for nothing: read without quoting, the texts would fall apart and the names show
    /// their marks.
    #[test]
    fn neither_one_hurt_text_nor_empty_lines_take_a_proper_list_apart() {
        let list = |rows, row: fn(usize) -> String| -> String { (1..=rows).map(row).collect() };
        let address = |n| format!("Ann {n},\"{n} Oak St\nSalem, OR\"\n");
        let few = list(10, |n| format!("Ann {n},\n")) + &list(2, address);
        let names = list(30, |n| format!("{n},\"Ann Lee\"\n"));
        let flour = "80 g, flour\n".repeat(11);
        let recipes = list(8, |n| format!("Cake {n},\"For 4 people:\nFLOUR1, egg\"\n"));
        let recipes = recipes.replace("FLOUR", &flour);
        for text in [
            recipes.clone(),
            recipes.replacen("egg\"", "egg\".", 1),
            recipes[..recipes.len() - 9].to_owned(),
            list(30, address) + "Bud Young,\"8 Oak St\n" + &"\n".repeat(89),
            few + "Bud Young,\"8 Oak St\n" + &"\n".repeat(5),
            names + "31,\"Bud Young\n" + &",\n".repeat(99),
        ] {
            let text = "a,b\n".to_owned() + &text;
            let wraps = by_rfc4180(text.as_bytes(), b',');
            assert_eq!(converted(&text, ','), wraps, "{text:?}");
        }
    }

    /// In two columns with a comma a line of an address or a recipe passes for a row. So no text may fall apart there,
    /// however many cells come back: a program that leaves the marks inside of its texts as they are hurts many of them
    /// at once. In three columns, and with any other separator, the cells are weighed.
    #[test]
    fn in_two_columns_with_a_comma_no_text_falls_apart() {
        let two = "dish,what\npie,\"jam\n8 g, salt\"\ntea,\"ice\n5 g, salt\n9 g, \"red\" tea\"\n";
        assert_eq!(converted(two, ','), by_rfc4180(two.as_bytes(), b','));
        let three = "a,b,c\npie,\"jam, red\n8 g, salt\",1\n\"inch,5,2\nnut,4,1\nrod,3,7\n";
        assert_eq!(converted(three, ','), by_separators_alone(three, ','));
    }

    #[test]
    fn a_second_byte_order_mark_hides_no_wrapped_cell() {
        let text = "\u{feff}\u{feff}\"a;b\n\"\"c\"\" d;e\"\n1;2\n3;4\n";
        assert_eq!(converted(text, ';')[0], ["a;b\n\"c\" d;e"]);
    }

    /// The drop sees the first lines alone and reads them by RFC-4180. A lone mark in the first line, or in the second
    /// before its last cell, leaves it no two lines that agree.
    #[test]
    fn the_drop_and_the_engine_agree_on_a_lone_mark_in_every_place() {
        for (line, column) in (0..30).flat_map(|line| (0..3).map(move |column| (line, column))) {
            let mut rows: Vec<Vec<String>> = (0..30)
                .map(|n| ["a", "b", "c"].map(|cell| format!("{cell}{n}")).to_vec())
                .collect();
            rows[line][column].insert(0, '"');
            for separator in ['\t', ';', ',', '|'] {
                let text: String = rows
                    .iter()
                    .map(|row| row.join(&separator.to_string()) + "\n")
                    .collect();
                let place = format!("{separator:?}, line {}, cell {}", line + 1, column + 1);
                let taken = matches!(
                    crate::detection::detect(text.as_bytes()),
                    crate::domain::DetectionOutcome::Recognized { .. }
                );
                assert_eq!(taken, line > 1 || (line, column) == (1, 2), "{place}");
                if taken {
                    assert_eq!(converted(&text, separator), rows, "{place}");
                } else {
                    let declined = transform(text.as_bytes(), CsvTsvTarget::Tsv);
                    assert!(
                        matches!(declined, Err(TransformError::AmbiguousDelimiter)),
                        "{place}"
                    );
                }
            }
        }
    }

    /// Complete RFC-4180 files, made where the rule looks closest: whole stretches of an even table, line breaks and marks
    /// included, stand inside of wrapped cells, so that every line holds as many separators as the first.
    #[test]
    fn a_complete_rfc4180_file_is_never_taken_for_one_without_quoting() {
        use proptest::prelude::*;
        use proptest::test_runner::{RngAlgorithm, TestRng, TestRunner};

        // A piece of text, and over how many pieces the cell goes that begins with it (0: it is not wrapped).
        let texts = vec!["", "a", " ", "\"", "\"\"", "a\"", "\"a", "\"a\" b", "24\""];
        let piece = (prop::sample::select(texts), 0..6_usize);
        let table = (
            prop::sample::select(vec!['\t', ';', ',', '|']),
            prop::sample::select(vec!["\n", "\r\n", "\r"]),
            2..5_usize,
            prop::collection::vec(piece, 4..40),
        );
        TestRunner::new_with_rng(
            ProptestConfig::with_cases(4096),
            TestRng::deterministic_rng(RngAlgorithm::ChaCha),
        )
        .run(&table, |(separator, end, width, pieces)| {
            let mut text = vec!["head"; width].join(&separator.to_string()) + end;
            let mut left = 0;
            for line in pieces.chunks_exact(width) {
                for (column, (piece, over)) in line.iter().enumerate() {
                    if column > 0 {
                        text.push(separator);
                    }
                    if left == 0 && (*over > 0 || piece.contains('"')) {
                        text.push('"');
                        left = (*over).max(1);
                    }
                    text.push_str(&piece.replace('"', "\"\""));
                    if left == 1 {
                        text.push('"');
                    }
                    left = left.saturating_sub(1);
                }
                text.push_str(end);
            }
            if left > 0 {
                text.push('"');
            }
            prop_assert!(
                !knows_no_quoting(&text, separator, &mut || false),
                "{text:?}"
            );
            Ok(())
        })
        .unwrap();
    }

    /// A stranger's file full of marks: work that grew faster than the text would take hours here.
    #[test]
    fn a_text_full_of_marks_is_looked_through_in_proportion_to_its_size() {
        for line in ["\"a;b\n", "\"\"a;b\n", "\"a\"\";b\n", "\"\"\"a;b\n"] {
            let text = "a;b\n\"a;b\n".to_owned() + &line.repeat(4_000_000 / line.len());
            let (done, answer) = std::sync::mpsc::channel();
            std::thread::spawn(move || done.send(knows_no_quoting(&text, ';', &mut || false)));
            let answer = answer.recv_timeout(Duration::from_secs(60));
            assert_eq!(answer, Ok(true), "{line:?}: the look is through");
        }
    }

    /// On each of its ways through the text the look asks for a Cancel, and it ends before a row is written. Below one
    /// chunk it does not ask, like the pass.
    #[test]
    fn a_cancel_is_heard_in_the_look_before_a_row_is_written() {
        use std::cell::Cell;

        for (top, row, rows, questions) in [
            // From mark to mark.
            ("a;b\n", "1;\"2\"\n", 30_720, 30),
            // Over the cells that a lone mark takes, then over all lines, whatever ends them.
            ("a;b\n1;2\n\"3;4\n", "5;6\n", 30_720, 90),
            ("a;b\r1;2\r\"3;4\r", "5;6\r", 30_720, 90),
            ("a;b\n1;2\n\"3;4\n", "5;6\n", 25_000, 0),
            // Past doubled marks to the one that closes a cell.
            ("a;b\n1;2\n3;\"", "\"\"", 61_440, 60),
        ] {
            let text = top.to_owned() + &row.repeat(rows);
            let (asked, in_the_look) = (Cell::new(0), Cell::new(None));
            let done = transform_bytes(
                text.as_bytes(),
                CsvTsvTarget::Tsv,
                io::sink(),
                &mut |_| in_the_look.set(in_the_look.get().or(Some(asked.get()))),
                &mut || {
                    asked.set(asked.get() + 1);
                    false
                },
            );
            assert!(matches!(done, Ok(TransformStatus::Completed)), "{top:?}");
            assert_eq!(in_the_look.get(), Some(questions), "{top:?}");

            let mut out = Vec::new();
            let target = CsvTsvTarget::Tsv;
            let done =
                transform_bytes(text.as_bytes(), target, &mut out, &mut |_| {}, &mut || true);
            let heard = matches!(done, Ok(TransformStatus::Cancelled)) && out.is_empty();
            assert_eq!(heard, questions > 0, "{top:?}");
        }
    }

    #[test]
    fn a_new_file_is_written_in_64_pieces_however_large_it_is() {
        struct Pieces(usize);
        impl Write for Pieces {
            fn write(&mut self, piece: &[u8]) -> io::Result<usize> {
                self.0 += 1;
                Ok(piece.len())
            }
            fn flush(&mut self) -> io::Result<()> {
                Ok(())
            }
        }
        let text = "a;b\n".repeat(500_000);
        let (mut out, tsv) = (Pieces(0), CsvTsvTarget::Tsv);
        let done = transform_bytes(text.as_bytes(), tsv, &mut out, &mut |_| {}, &mut || false);
        assert!(matches!(done, Ok(TransformStatus::Completed)));
        assert!((64..66).contains(&out.0), "{} pieces", out.0);
    }

    #[test]
    fn the_sample_with_lone_marks_keeps_every_row_and_every_mark() {
        let sample = std::fs::read_to_string(crate::test_corpus::fixture("lone_quote.tsv"))
            .expect("read the sample");
        assert_eq!(converted(&sample, '\t'), by_separators_alone(&sample, '\t'));
    }
}

#[cfg(test)]
mod csv_tsv_corpus_binding {
    //! §6.4.3 per-pair corpus binding (P3.62) — the FIRST binding of the G31 output-validity readers +
    //! the G32(a) source-unchanged and G32(c) determinism invariants to REAL CSV/TSV corpus data (the
    //! §6.4.5 P3.61 fixtures). The `transform_tests` module above is the §6.4.1 UNIT level (G15) over
    //! crafted byte literals; this module is the corpus-driven reader binding the §6.4.3 output-validity
    //! bar (G31) + §2.5/G32 invariants specify: the produced output is read back by the REAL RFC-4180
    //! `csv` reader (never a magic-sniff / bare field-count), the source bytes are proven byte-identical
    //! before/after (no-harm), and the transform is deterministic. The invariant homes are P0.5.5/P0.5.6
    //! (test-strategy §0.2/§1.4/§2); this box activates them for the native pair, mirroring the P4.59
    //! runner's `needs: P0.5.6` activation pattern for every subsequent engine.
    //!
    //! [Build-Session-Entscheidung: P3.62] The binding drives the ENGINE transform (`csv_tsv_transform` +
    //! the P3.42 `assert_injection_cells_preserved` reader) — the natural level for the OUTPUT-VALIDITY
    //! readers, whose primitives live here (the module dead-code note names P3.62 as the injection
    //! checker's first caller). The FULL drop→…→publish→summary vertical slice + no-clobber + the §6.5
    //! ledger is the SEPARATE P3.63 runner box; the source-unchanged proof at this level (the transform
    //! reads the source, never writes it) is verified against a temp COPY so a committed corpus fixture
    //! can never be mutated by the test.
    use super::*;
    use crate::test_corpus::fixture;

    /// The convertible CSV-source corpus fixtures — each backs the `CSV → TSV` pair (manifest `covers`).
    const CSV_TO_TSV: &[&str] = &[
        "canonical.csv",
        "cp1252.csv",
        "quoted_fields.csv",
        "injection.csv",
        "cjk_rtl.csv",
        "ragged_zero.csv",
        "expansion_sentinel.csv",
        "semicolon_decimal.csv",
        "pipe.csv",
        "utf8_bom.csv",
        "utf16le_bom.csv",
        "utf16be_bom.csv",
    ];
    /// The convertible TSV-source corpus fixtures — each backs the `TSV → CSV` pair (manifest `covers`).
    /// `tsv_as_csv.csv` is a `.csv`-named file that is CONTENT-detected as TSV (§04 CSV rule "content over
    /// name"), so it is a genuine TSV source of the reverse pair.
    const TSV_TO_CSV: &[&str] = &[
        "canonical.tsv",
        "quoted_fields.tsv",
        "tsv_as_csv.csv",
        "lone_quote.tsv",
    ];

    /// The §3.5.6 CSV-injection cells authored in `injection.csv` (its formula column) — the leading
    /// `= + - @` four-token set plus the classic payload. The G31/G32 output-side check asserts every one
    /// survives as a LITERAL field (CSV-injection non-execution on the output side, never `'`-neutralised).
    const INJECTION_CELLS: &[&[u8]] = &[
        b"=1+1",
        b"+1-1",
        b"-2+3",
        b"@SUM(A1)",
        b"=cmd|' /c calc'!A0",
    ];

    /// Stage a corpus fixture as a temp COPY (never the committed corpus file) and return the live temp dir
    /// (the caller keeps `_dir` in scope so it is not deleted) + the staged source path. EVERY test drives
    /// the transform against this copy — the success path and the decline path (`ambiguous.csv`) alike — so
    /// the G32(a) source-unchanged proof is honest AND no test can ever mutate a committed fixture.
    fn stage(name: &str) -> (tempfile::TempDir, std::path::PathBuf) {
        let dir = tempfile::tempdir().expect("create a temp source dir");
        let staged = dir.path().join(name);
        let original = std::fs::read(fixture(name)).expect("read the corpus fixture");
        std::fs::write(&staged, &original).expect("stage the source copy");
        (dir, staged)
    }

    /// Convert a corpus fixture through the native transform (staged via [`stage`]), returning
    /// `(source_before, source_after, output)` for the source-unchanged + output-validity assertions.
    fn convert(name: &str, target: CsvTsvTarget) -> (Vec<u8>, Vec<u8>, Vec<u8>) {
        let (_dir, staged) = stage(name);
        let before = std::fs::read(&staged).expect("read the staged source before");
        let mut output = Vec::new();
        let status = csv_tsv_transform(&staged, target, &mut output, &mut |_| {}, &mut || false)
            .expect("the native transform succeeds on a well-formed corpus source");
        assert_eq!(
            status,
            TransformStatus::Completed,
            "{name}: a never-cancelling transform runs to completion"
        );
        let after = std::fs::read(&staged).expect("read the staged source after");
        (before, after, output)
    }

    /// Read `output` back with the REAL RFC-4180 `csv` reader at `delimiter` (the G31 "real structural
    /// reader" bar — NOT a magic re-detect / bare field-count parity, which pass on mis-quoted or
    /// embedded-newline output that is unparseable). Returns the record count; `expect` fails the test if
    /// the output is not valid RFC-4180.
    fn record_count(output: &[u8], delimiter: u8) -> usize {
        let mut reader = csv::ReaderBuilder::new()
            .delimiter(delimiter)
            .has_headers(false)
            .flexible(true)
            .from_reader(output);
        let mut record = csv::ByteRecord::new();
        let mut records = 0usize;
        while reader
            .read_byte_record(&mut record)
            .expect("the transform output parses as valid RFC-4180")
        {
            records = records.saturating_add(1);
        }
        records
    }

    /// The G31 output-validity bar over one produced output (§6.4.3, reused by G32's (b) leg): parseable by
    /// the real RFC-4180 reader (≥1 record), non-empty, `output != input` (no silent passthrough), and
    /// size-plausible.
    fn assert_output_valid(name: &str, input: &[u8], output: &[u8], delimiter: u8) {
        assert!(
            !output.is_empty(),
            "{name}: the output is non-empty (not an empty/stub file)"
        );
        assert!(
            record_count(output, delimiter) > 0,
            "{name}: the RFC-4180 reader decodes at least one record"
        );
        // G31 sub-assertion (2): where `src_format != tgt_format` the output must differ from the input — a
        // delimiter swap changes the bytes for any multi-column source (every convertible fixture here holds
        // at least one delimiter), so a byte-identical output would be a silent passthrough of the source.
        assert_ne!(
            output, input,
            "{name}: output != input (no silent passthrough of the source bytes)"
        );
        // G31 sub-assertion (1) — size-plausibility. A CSV↔TSV transform re-encodes to UTF-8 (no BOM) and
        // swaps one delimiter, so the output stays within a narrow factor of the source: UTF-16→UTF-8 roughly
        // halves (~0.53×), a Windows-1252 source whose bytes expand to multi-byte UTF-8 can grow (~1.15×), and
        // RFC-4180 re-quoting adds only a bounded per-field overhead. The [0.25×, 4×] band bounds every corpus
        // fixture with margin while still catching a truncated stub (too small) or a runaway (too large).
        // Integer cross-multiplication avoids float rounding. [Build-Session-Entscheidung: P3.62]
        assert!(
            output.len().saturating_mul(4) >= input.len(),
            "{name}: output {} is not implausibly small vs input {}",
            output.len(),
            input.len()
        );
        assert!(
            output.len() <= input.len().saturating_mul(4),
            "{name}: output {} is not implausibly large vs input {}",
            output.len(),
            input.len()
        );
    }

    #[test]
    fn csv_to_tsv_source_unchanged_and_output_valid() {
        for &name in CSV_TO_TSV {
            let (before, after, output) = convert(name, CsvTsvTarget::Tsv);
            // G32(a) SOURCE-UNCHANGED (the no-harm proof, T2/T7). Byte equality is the sha256-equality
            // semantic — equal bytes ⟺ equal sha256, with no collision risk.
            assert_eq!(before, after, "{name}: SOURCE-UNCHANGED (G32(a) no-harm)");
            assert_output_valid(name, &before, &output, b'\t');
        }
    }

    #[test]
    fn tsv_to_csv_source_unchanged_and_output_valid() {
        for &name in TSV_TO_CSV {
            let (before, after, output) = convert(name, CsvTsvTarget::Csv);
            assert_eq!(before, after, "{name}: SOURCE-UNCHANGED (G32(a) no-harm)");
            assert_output_valid(name, &before, &output, b',');
        }
    }

    #[test]
    fn injection_cells_survive_literally_in_the_output() {
        // The G31/G32 CSV-injection output-side check, bound over the §6.4.5 injection fixture (P3.61) — the
        // binding the P3.42 checker's dead-code note names P3.62 as the caller of. Scope: CSV→TSV only —
        // P3.61's set (its 2026-07-17 scope ruling) authored no `injection.tsv`, so the reverse direction has
        // no corpus binding; both directions share the delimiter-parametrised `transform_bytes`, so the gap is
        // low-risk. An `injection.tsv` fixture would extend the check to TSV→CSV.
        let (_, _, output) = convert("injection.csv", CsvTsvTarget::Tsv);
        assert_injection_cells_preserved(&output, b'\t', INJECTION_CELLS)
            .expect("§3.5.6 CSV-injection cells survive as literal fields in the TSV output");
    }

    #[test]
    fn conversion_is_deterministic() {
        // G32(c) determinism — same source + settings twice → byte-identical output (== sha256(out1) ==
        // sha256(out2)). Asserted for BOTH native output-format categories (TSV output AND CSV output) — the
        // ≥1-pair-per-output-category determinism floor for the in-core CSV/TSV engine. The LF terminator +
        // deterministic quoting make the transform reproducible, so §2.5 re-run-equivalence rests on a real
        // property and no embedded timestamp / uninitialised padding can leak into an offline app's output.
        for (name, target) in [
            ("canonical.csv", CsvTsvTarget::Tsv),
            ("canonical.tsv", CsvTsvTarget::Csv),
        ] {
            let (_, _, first) = convert(name, target);
            let (_, _, second) = convert(name, target);
            assert_eq!(first, second, "{name}: deterministic output (G32(c))");
        }
    }

    #[test]
    fn ambiguous_source_declines_and_backs_no_pair() {
        // `ambiguous.csv` has no consistent delimiter, so the transform declines with `AmbiguousDelimiter`
        // rather than emitting a mis-quoted output — which is why it carries NO manifest `covers` (it backs
        // no conversion pair). This guards the corpus partition: the convertible-fixture lists above are the
        // pair-backers, and this decline is principled, not an accidental omission.
        let (_dir, staged) = stage("ambiguous.csv");
        let before = std::fs::read(&staged).expect("read the staged source before");
        let mut output = Vec::new();
        let error = csv_tsv_transform(
            &staged,
            CsvTsvTarget::Tsv,
            &mut output,
            &mut |_| {},
            &mut || false,
        )
        .expect_err("ambiguous.csv has no consistent delimiter to re-quote faithfully");
        assert!(
            matches!(error, TransformError::AmbiguousDelimiter),
            "ambiguous.csv declines to AmbiguousDelimiter, got {error:?}"
        );
        // No-harm holds even on the decline path — the transform reads the source, never writes it.
        let after = std::fs::read(&staged).expect("read the staged source after");
        assert_eq!(
            before, after,
            "ambiguous.csv: SOURCE-UNCHANGED on the decline path"
        );
    }
}
