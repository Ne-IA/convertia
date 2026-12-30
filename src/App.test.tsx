import { describe, it, expect, vi, beforeEach, afterEach } from "vitest";
import { act, cleanup, createEvent, fireEvent, render, screen } from "@testing-library/react";

// §6.4.6 unit (G15) — §7.2.1 step 8 (P2.106.8): App is the terminal "hand to UI empty/idle state (§5.2)" step
// of the ordered startup sequence (the src-tauri `main()` spine, P2.106). After the Rust core reveals the
// window (step 6) and feeds launch intake (step 7), control passes to this React shell, which (a) renders the
// §5.2 `Idle` empty state — the `<main>` landmark — and (b) completes the readiness handshake via
// `useLaunchDrain` (C1 `drainPending` → core `mark_ready`, P2.60/P2.61). Mock the §5.8 IPC façade so the mount
// effect stays hermetic under jsdom (no Tauri runtime — the real Channel/invoke throws; the fix from the
// P1.35/ee362ce mount-side-effect note). The drain CALL contract is `lib/ipc/events.test.ts`; the hook's
// gate/once semantics are `useLaunchDrain.test.tsx`; this pins the App-level STEP-8 contract (idle landmark +
// ready handshake fires, gated on listener-registration COMPLETION). [Build-Session-Entscheidung: P2.106.8]
//
// [Test-Change: P3.55 — old-obsolete+new-correct, §5.8] The mount handshake now fires the CONSUMING
// `consumeMountDrain` (routes the `CollectedSet` into the §5.2 machine) rather than the bare
// `drainPendingIntake`; the STEP-8 contract (idle landmark + ready handshake once, gated on registration) is
// unchanged — only the mocked façade name. The `advanceToTargets`/`cancelIntakeCollect` stubs feed the
// statically-imported ConfirmScreen (3) / CollectingScreen (2) router arms P3.55 added — Idle renders the
// DropZone, so they never run here.
//
// [Build-Session-Entscheidung: P3.60] The `subscribeAppEvents` stub now FORWARDS its `handlers` argument (it
// previously dropped it): App supplies the §5.8 `onFault` handler from this box on, so the seam's contract is
// only assertable if the spy sees what App passed.
const consumeMountDrain = vi.fn<() => Promise<void>>();
const subscribeAppEvents = vi.fn<(handlers?: AppEventHandlers) => Promise<() => void>>();
const cancelOrOpen = vi.fn<() => Promise<void>>();
vi.mock("./lib/ipc/events", () => ({
  consumeMountDrain: () => consumeMountDrain(),
  subscribeAppEvents: (handlers?: AppEventHandlers) => subscribeAppEvents(handlers),
  // The §5.8 `app://fault` consumption App wires into the handler set (P3.60) — a plain dispatch, stubbed here
  // so this suite stays hermetic; its dispatch contract is `lib/ipc/events.test.ts`'s.
  consumeAppFault: () => undefined,
  // The §5.2 Idle screen (the P3.54 DropZone, rendered by App) imports the C2a `pickForIntake` façade; stub it
  // so the Idle render stays hermetic (it fires only when somebody uses the DropZone, which no test here does).
  pickForIntake: () => Promise.resolve(),
  // The P3.55 Collecting (2) / Confirm (3) router arms are statically imported by App; stub their façade calls
  // (unused in the Idle render this suite exercises).
  advanceToTargets: () => Promise.resolve(),
  cancelIntakeCollect: () => Promise.resolve(),
  // The P3.56 Targets (4/5) router arm (TargetsScreen) is statically imported by App; stub its façade calls
  // (fired only on a user action, so unused in the render-only router legs).
  replanOutput: () => Promise.resolve(),
  pickAndSetDestination: () => Promise.resolve(),
  runConversion: () => Promise.resolve(),
  // The C7 façade behind Cancel (Converting) and the C9 one behind "Open folder" (Summary).
  cancelConversionRun: () => cancelOrOpen(),
  openResultTarget: () => cancelOrOpen(),
}));
// The Confirm (3) router arm renders the ConfirmScreen → BatchSummary, which announces on mount; stub the
// announcer so the router render stays hermetic (its own announce contract is BatchSummary.test.tsx's).
vi.mock("./a11y/announcer", () => ({ announce: () => undefined }));

import { App } from "./App";
import { useAppStore } from "./state/store";
import type { Planned, SingleSet, State } from "./state/machine";
import type { RunResult, Target } from "./lib/ipc/commands";
// Type-only: erased at runtime, so it reads the REAL module's types while `vi.mock` replaces its runtime.
import type { AppEventHandlers } from "./lib/ipc/events";

// Unmount each render (this file did not previously auto-clean; the §5.2 router legs below re-render <App/> per
// machine state, so cleanup keeps their document-scoped role queries from tripping over an accumulated tree).
afterEach(cleanup);

// Drain enough microtask turns that a settled subscribe propagates through useAppEvents' ready deferred into
// useLaunchDrain's gate and the drain invoke lands (three chained `.then` hops; eight turns is safe margin).
async function flushMicrotasks(): Promise<void> {
  for (let i = 0; i < 8; i += 1) {
    await Promise.resolve();
  }
}

describe("App — §7.2.1 step 8 (hand to the §5.2 Idle UI)", () => {
  beforeEach(() => {
    consumeMountDrain.mockReset();
    subscribeAppEvents.mockReset();
    consumeMountDrain.mockResolvedValue(undefined);
    subscribeAppEvents.mockResolvedValue(() => {});
  });

  // [Test-Change: P3.81 — old-obsolete+new-correct, §5.4] the `subscribeNativeDragDrop` mount-effect assertion
  // is removed with the retired P2.121 interim listener: App no longer mounts a Tauri window drag-event
  // subscription — the P3.54 DropZone owns the §5.4 DOM drag affordance (DropZone.test.tsx covers it), so the
  // remaining mount effects are the `app://` subscribe + the gated §7.8.1 drain, asserted below.
  it("renders the §5.2 Idle `main` landmark and fires the §5.8 mount effects", async () => {
    const { container } = render(<App />);
    // §5.2 Idle empty-state: the `<main>` landmark boots (the step-8 handoff surface; the §5.7 reassurance copy
    // + the per-state screens land P3–P8, so the landmark is the P2 contract).
    expect(container.querySelector("main")).not.toBeNull();
    // §5.8: App subscribes the three `app://` listeners (P2.120) directly on mount, and — once the subscription
    // settles — fires the §7.8.1 readiness drain (P2.60/P2.61), each exactly once.
    expect(subscribeAppEvents).toHaveBeenCalledTimes(1);
    await flushMicrotasks();
    // [Test-Change: P3.55 — old-obsolete+new-correct, §5.8] drainPendingIntake→consumeMountDrain rename.
    expect(consumeMountDrain).toHaveBeenCalledTimes(1);
  });

  // [Test-Change: P2.137 — old-obsolete+new-correct, §7.8.1] The former invocation-ORDER pin
  // (subscribeAppEvents called before consumeMountDrain in the same synchronous flush) is obsolete: §7.8.1
  // mandates the drain fire "later than listener-registration, so it closes the race" (07-app-shell.md
  // §7.8.1), and mount order alone still let the drain's C1 invoke overtake the three PENDING async `listen`
  // registrations — the core flipped `FrontendReady` while the WebView listeners may not exist, so a second
  // launch in that window was emitted into an unregistered listener and dropped. The correct pin is
  // COMPLETION granularity: no drain while the subscribe is pending; exactly one once it settles.
  it("gates the §7.8.1 drain on listener-registration COMPLETION — no drain while the subscribe is pending", async () => {
    let resolveSubscribe: (cleanup: () => void) => void = () => undefined;
    subscribeAppEvents.mockImplementation(
      () =>
        new Promise<() => void>((resolve) => {
          resolveSubscribe = resolve;
        }),
    );
    render(<App />);
    await flushMicrotasks();
    // The three `listen` registrations are still PENDING: the drain C1 invoke must not have been issued
    // (this is exactly the §7.8.1 unregistered-listener window the gate closes).
    expect(subscribeAppEvents).toHaveBeenCalledTimes(1);
    // [Test-Change: P3.55 — old-obsolete+new-correct, §5.8] drainPendingIntake→consumeMountDrain rename.
    expect(consumeMountDrain).not.toHaveBeenCalled();
    resolveSubscribe(() => {});
    await flushMicrotasks();
    expect(consumeMountDrain).toHaveBeenCalledTimes(1);
  });

  it("still drains exactly once when the subscribe REJECTS — the buffered set is never stranded", async () => {
    // The drain's buffered set returns via the C1 command RESPONSE, not via an event, so draining after a
    // failed subscribe still loses nothing (§7.8.1) — the reject leg opens the same gate, exactly once.
    subscribeAppEvents.mockRejectedValue(new Error("listen failed"));
    render(<App />);
    await flushMicrotasks();
    expect(consumeMountDrain).toHaveBeenCalledTimes(1);
    // [Test-Change: P2.137 — old-obsolete+new-correct, §7.8.1] the synchronous invocation-ORDER pin that
    // closed this file is superseded by the two COMPLETION-granularity tests above (order alone never
    // closed the §7.8.1 race — see the tag block above the gating test).
  });
});

// §6.4.6 unit (G15): the §5.2 screen router (P3.55). The Idle → DropZone arm is exercised by the step-8 suite
// above; these legs pin the Collecting (2) + Confirm (3) arms the consumption seam drives into, and that a
// not-yet-built slice state renders the empty `<main>` workspace (never a dead screen). [Build-Session-Entscheidung: P3.55]
describe("App — §5.2 screen router (P3.55)", () => {
  const singleSet: SingleSet = {
    id: "cs1",
    instance: "inst-1",
    format: "csv",
    items: [],
    count: 2,
    skipped: [],
    totalBytes: 10,
    rootsDisplay: ["/drop"],
    encodingHint: null,
    delimiterHint: null,
    notes: [],
  };

  const id = { format: "tsv" } as const;
  const tsv: Target = { id, label: "TSV", lossy: null, availability: "available", options: [] };
  const preflight = { estTotalOutputBytes: 0, estTotalScratchBytes: 0, upFrontFail: null };
  const plan: Planned = {
    set: singleSet,
    offer: { set: "cs1", targets: [tsv], defaultTarget: id },
    selected: id,
    options: {},
    destination: "besideSource",
    preview: { set: "cs1", finalDirDisplay: "/drop", diverted: null, rerun: null, preflight },
    persistedFallback: false,
  };
  const result: RunResult = {
    collectedSetId: "cs-1",
    runId: "run-1",
    items: [{ item: 0, outputDisplay: "a.tsv", state: "succeeded", reason: null }],
    totals: { succeeded: 1, failed: 0, cancelled: 0, skipped: 0 },
    cleanupIncomplete: [],
    commonRootDisplay: "/drop",
    divertRootDisplay: null,
    summaryLineDisplay: "All 1 files converted.",
  };

  afterEach(() => {
    useAppStore.setState({ machine: { tag: "idle" } });
  });

  it("routes Collecting (2) → the CollectingScreen status region", () => {
    useAppStore.setState({ machine: { tag: "collecting", collectingId: "c1", scanned: null } });
    const { getByRole } = render(<App />);
    expect(getByRole("status")).not.toBeNull();
  });

  it("routes Confirm (3) → the ConfirmScreen", () => {
    useAppStore.setState({ machine: { tag: "confirm", set: singleSet } });
    const { getByRole } = render(<App />);
    expect(getByRole("button", { name: "Continue" })).not.toBeNull();
  });

  it("routes Targets (4/5) → the TargetsScreen (P3.56)", () => {
    useAppStore.setState({ machine: { tag: "targets", plan } });
    const { getByRole } = render(<App />);
    expect(getByRole("button", { name: "Convert" })).not.toBeNull();
  });

  it("routes RerunPrompt (6) → the RerunScreen modal (P3.57)", () => {
    const plan: Planned = {
      set: singleSet,
      offer: {
        set: "cs1",
        targets: [
          {
            id: { format: "tsv" },
            label: "TSV",
            lossy: null,
            availability: "available",
            options: [],
          },
        ],
        defaultTarget: { format: "tsv" },
      },
      selected: { format: "tsv" },
      options: {},
      destination: "besideSource",
      preview: {
        set: "cs1",
        finalDirDisplay: "/drop",
        diverted: null,
        rerun: { equivalentCount: 2 },
        preflight: { estTotalOutputBytes: 0, estTotalScratchBytes: 0, upFrontFail: null },
      },
      persistedFallback: false,
    };
    useAppStore.setState({ machine: { tag: "rerunPrompt", plan, rerun: { equivalentCount: 2 } } });
    const { getByRole } = render(<App />);
    expect(
      getByRole("alertdialog", { name: "Already converted with these settings" }),
    ).not.toBeNull();
    expect(getByRole("button", { name: "Skip" })).not.toBeNull();
  });

  it("routes Converting (7) → the ConvertingScreen (P3.58)", () => {
    useAppStore.setState({
      machine: { tag: "converting", runId: "run-1", cancelling: false, set: singleSet },
      progress: { 0: { sourceDisplay: "/a.csv", status: "running", fraction: 0.5, reason: null } },
      batchProgress: { done: 0, total: 1 },
    });
    const { getByRole } = render(<App />);
    expect(getByRole("heading", { name: "Converting" })).not.toBeNull();
    expect(getByRole("button", { name: "Cancel" })).not.toBeNull();
    // reset the reducer-touched fields the other router legs don't seat.
    useAppStore.setState({ progress: {}, batchProgress: null });
  });

  it("routes Summary (8) → the SummaryScreen (P3.59)", () => {
    useAppStore.setState({ machine: { tag: "summary", set: singleSet, result } });
    const { getByRole, getByText } = render(<App />);
    expect(getByRole("heading", { name: "Results" })).not.toBeNull();
    // The §1.12 batch line + the §7.7 OpenActions + the §5.2 row-8 exit all reach the router arm.
    expect(getByText("All 1 files converted.")).not.toBeNull();
    expect(getByRole("button", { name: "Open folder" })).not.toBeNull();
    expect(getByRole("button", { name: "Convert more" })).not.toBeNull();
  });

  // [Test-Change: P3.60 — old-obsolete+new-correct, §5.2] The removed leg pinned "a not-yet-built slice state
  // renders the empty `<main>`", using `mixedDropRefusal` as its specimen. (1) OLD OBSOLETE: P3.60 builds the
  // last three slice screens (9/10/12), so `mixedDropRefusal` now renders the refusal — and no "not-yet-built
  // slice state" specimen remains at all: the router is exhaustive over the P3.53 slice machine, and its null
  // fallback is retired for a compile-time `assertNever` (the P3.60 box + §5.2 rows 9/10/12; state 11 is not a
  // slice state — it joins with P4.78/P4.67.1). The assertion is therefore unrepresentable, not merely
  // failing. (2) NEW CORRECT: verified against §5.2/§5.3 by rendering each arm and reading back its
  // spec-named surface — the row-9 formats-found line, the row-10 variant copy, the row-12 verbatim
  // `AppFault.message` — rather than by re-running the old shape until green.
  it("routes MixedDropRefusal (9) → the refusal + its active re-drop DropZone (P3.60)", () => {
    useAppStore.setState({
      machine: { tag: "mixedDropRefusal", found: [["jpg", 30]] },
    });
    const { getByRole, getByText } = render(<App />);
    expect(getByRole("heading", { name: "More than one kind of file" })).not.toBeNull();
    expect(getByText("Found 30 JPG")).not.toBeNull();
    expect(getByRole("button", { name: /Drop files here/ })).not.toBeNull();
    expect(getByRole("button", { name: "Dismiss" })).not.toBeNull();
  });

  it("routes Unsupported (10) → the UnsupportedNotice variant copy (P3.60)", () => {
    useAppStore.setState({
      machine: { tag: "unsupported", reason: { kind: "unsupported", detected: "PDF" } },
    });
    const { getByRole } = render(<App />);
    expect(
      getByRole("heading", { name: "Can't convert this type — detected: PDF" }),
    ).not.toBeNull();
    expect(getByRole("button", { name: "Dismiss" })).not.toBeNull();
  });

  it("routes AppFault (12) → the AppFaultNotice rendering the wire message verbatim (P3.60)", () => {
    const message = "ConvertIA is missing one of its built-in tools.";
    useAppStore.setState({
      machine: { tag: "appFault", fault: { kind: "engineMissing", message } },
    });
    const { getByRole, getByText } = render(<App />);
    expect(getByRole("heading", { name: "Something went wrong" })).not.toBeNull();
    expect(getByText(message)).not.toBeNull();
    expect(getByRole("button", { name: "Start over" })).not.toBeNull();
  });

  // A run can be over between the two clicks of a double click, so the second one can land on the next screen (§5.2).
  describe("a series of presses", () => {
    const screens = {
      confirm: { tag: "confirm", set: singleSet },
      targets: { tag: "targets", plan },
      rerunPrompt: { tag: "rerunPrompt", plan, rerun: { equivalentCount: 2 } },
      converting: { tag: "converting", runId: "run-1", cancelling: false, set: singleSet },
      cancelling: { tag: "converting", runId: "run-1", cancelling: true, set: singleSet },
      summary: { tag: "summary", result, set: singleSet },
    } satisfies Record<string, State>;

    const show = (name: keyof typeof screens) =>
      act(() => useAppStore.setState({ machine: screens[name] }));
    // The browser tells of the pointer at this time (ms). What lies there keeps it for itself, the window sees it anyway.
    const tell = (to: Element, event: Event, at: number) => {
      to.addEventListener(event.type, (own) => own.stopPropagation(), { once: true });
      fireEvent(to, Object.defineProperty(event, "timeStamp", { value: at }));
    };
    // A press on a button, held for so many ms while the hand slides as many px; a disabled button gets no `click`.
    // `detail` 0 is a key: it has no press. Returns whether the click may act.
    const press = (name: string, at: number, x = 100, y = 100, detail = 1, held = 0): boolean => {
      const button = screen.getByRole<HTMLButtonElement>("button", { name });
      if (detail) {
        tell(button, createEvent.pointerDown(button, { clientX: x - held, clientY: y }), at);
        tell(button, createEvent.pointerUp(button, { clientX: x, clientY: y }), at + held);
      }
      return !button.disabled && fireEvent.click(button, { detail });
    };
    // What lies under the pointer beside and below the content.
    const ground = document.documentElement;
    const done = () => [useAppStore.getState().machine.tag, cancelOrOpen.mock.calls.length];

    // The first button is held for 0.6 s while the hand slides, so that only the release is near enough. Each row ends
    // with the press that works at once: a later one, one that lies elsewhere, a key.
    it.each([
      ["rerunPrompt", "Skip", "summary", "Convert more", 7001, 127, 139, 1],
      ["rerunPrompt", "Skip", "summary", "Open folder", 6501, 143, 140, 1],
      ["targets", "Convert", "converting", "Cancel", 6501, 127, 139, 0],
      ["cancelling", "Cancelling…", "summary", "Open folder", 7001, 127, 139, 1],
    ] as const)(
      "begun on %s by %s, on %s does not press %s",
      (from, first, to, next, at, x, y, detail) => {
        render(<App />);
        show(from);
        // Nothing was pressed yet, and this click has no press of its own.
        expect(fireEvent.click(screen.getByText(first), { detail: 1 })).toBe(true);
        [3400, 4400].forEach((time) => press(first, time, 100, 100, 1, 600));
        show(to);
        const before = done();
        for (const n of [1, 2, 3]) {
          expect(press(next, 5000 + n * 500, 100 + n * 9, 100 + n * 13)).toBe(false);
          // For the browser a hand that moves makes single clicks, and one that rests goes on counting.
          expect(press(next, 5000 + n * 500, 100 + n * 9, 100 + n * 13, n + 1)).toBe(false);
          expect(done()).toEqual(before);
        }
        // Let go over the window, but pressed outside.
        tell(ground, createEvent.pointerUp(ground, { clientX: 127, clientY: 139 }), 6501);
        expect(press(next, at, x, y, detail)).toBe(true);
        expect(done()).not.toEqual(before);
      },
    );

    it("works on the screen it began on, a key and a click without a press on the next one too", () => {
      render(<App />);
      show("confirm");
      press("Show 0 files", 10, 0, 0);
      press("Hide 0 files", 150, 0, 0);
      press("Show 0 files", 300, 0, 0);
      expect(screen.getByRole("button", { name: "Hide 0 files" })).not.toBeNull();
      show("cancelling");
      press("Cancelling…", 5000);
      // The right button, whose menu takes the release. No click has used up either of the two.
      tell(ground, createEvent.pointerDown(ground, { clientX: 109, clientY: 113 }), 5400);
      show("summary");
      expect(press("Open folder", 5401, 100, 100, 0)).toBe(true);
      expect(fireEvent.click(screen.getByText("Open folder"), { detail: 1 })).toBe(true);
      expect(press("Open folder", 5800, 118, 126)).toBe(false);
    });
  });
});

// §6.4.6 unit (G15): the §5.8 `app://fault` handler App supplies (P3.60). The seam P2.120 authored is now
// SUPPLIED — App passes `consumeAppFault` — and the handler object must be MODULE-stable, because
// `useAppEvents` keys its subscribe effect on it: an inline object would re-subscribe the three listeners on
// every render and re-open the §7.8.1 registration race. [Build-Session-Entscheidung: P3.60]
describe("App — the §5.8 app://fault handler (P3.60)", () => {
  beforeEach(() => {
    subscribeAppEvents.mockReset();
    subscribeAppEvents.mockResolvedValue(() => {});
    consumeMountDrain.mockReset();
    consumeMountDrain.mockResolvedValue(undefined);
  });

  it("supplies onFault to subscribeAppEvents (the P2.120 seam is no longer unset)", () => {
    render(<App />);
    expect(subscribeAppEvents).toHaveBeenCalledTimes(1);
    const handlers = subscribeAppEvents.mock.calls[0]?.[0];
    expect(typeof handlers?.onFault).toBe("function");
    // state 11 (QuitConfirm) is P4.67.1's — its seam stays deliberately unset here.
    expect(handlers?.onCloseRequested).toBeUndefined();
  });

  it("passes a STABLE handler identity across re-renders (no re-subscribe, §7.8.1)", () => {
    const { rerender } = render(<App />);
    rerender(<App />);
    expect(subscribeAppEvents).toHaveBeenCalledTimes(1);
  });
});
