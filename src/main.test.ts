import { expect, it } from "vitest";

// §6.4.6 unit (G15): the entry of the page. This document has no #root, so main.tsx stops before React mounts: what holds
// afterwards was set before that, and so on every screen, the fault screen included (§0.10).
it("main.tsx sets the net for drops before it mounts the app", async () => {
  await expect(import("./main")).rejects.toThrow("#root");
  const drop = new Event("drop", { bubbles: true, cancelable: true });
  document.body.dispatchEvent(drop);
  expect(drop.defaultPrevented).toBe(true);
});
