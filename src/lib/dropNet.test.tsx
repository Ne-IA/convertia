import { fireEvent, render } from "@testing-library/react";
import { beforeAll, beforeEach, describe, expect, it, vi } from "vitest";

import { DropZone } from "../components/DropZone";
import { installDropNet } from "./dropNet";

// §6.4.6 unit (G15): the net for drops in the page (§0.10). That the WebView then really opens nothing, only a drop on the
// built app shows.
const TAKEN = ["dragenter", "dragover", "drop"];

/** Sends `target` what a drag sends, and says whether the page took it. */
function taken(type: string, target: EventTarget): boolean {
  return !target.dispatchEvent(new Event(type, { bubbles: true, cancelable: true }));
}

describe("installDropNet — the page takes every drop (§0.10)", () => {
  let place: HTMLElement;

  beforeAll(installDropNet);
  beforeEach(() => {
    place = document.body.appendChild(document.createElement("div"));
  });

  it.each(TAKEN)("takes a %s anywhere in the window", (type) => {
    for (const target of [place, document.body, document.documentElement, document]) {
      expect(taken(type, target)).toBe(true);
    }
  });

  it.each(TAKEN)("takes a %s that a component keeps for itself", (type) => {
    const keep = (event: Event): void => {
      event.stopImmediatePropagation();
    };
    place.addEventListener(type, keep, true);
    expect(taken(type, place)).toBe(true);
  });

  it.each(TAKEN)("leaves a %s to the component it was meant for", (type) => {
    const hear = vi.fn();
    place.addEventListener(type, hear);
    taken(type, place);
    expect(hear).toHaveBeenCalledTimes(1);
  });

  it("lets the drop area light up and go out as before (§5.4)", () => {
    const { container } = render(<DropZone />);
    const area = container.querySelector("[data-drag-active]") as HTMLElement;
    fireEvent.dragEnter(area);
    expect(area.getAttribute("data-drag-active")).toBe("true");
    fireEvent.dragLeave(area);
    expect(area.getAttribute("data-drag-active")).toBe("false");
    fireEvent.dragOver(area);
    expect(area.getAttribute("data-drag-active")).toBe("true");
    fireEvent.drop(area);
    expect(area.getAttribute("data-drag-active")).toBe("false");
  });

  it("leaves every other event alone", () => {
    expect(taken("click", place)).toBe(false);
    expect(taken("dragleave", place)).toBe(false);
  });
});
