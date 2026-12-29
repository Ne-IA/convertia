// src/hooks/usePressSeries.ts — keeps the second click of a double click on the screen it began on (§5.2).
import { useRef, type MouseEvent, type PointerEvent } from "react";

import type { State } from "../state/machine";

// The usual double click of Windows and macOS takes no longer, and by then the next screen has been seen.
const SERIES_MS = 500;
// More than a hand trembles, less than the way from one button to the next.
const SERIES_PX = 16;

/**
 * A run can be over between the two clicks of a double click, and the second one then lands on the next screen. There
 * it presses nothing: a press that goes on with a series keeps the screen on which that series began. The handlers
 * belong on an element as large as the window, or they miss the presses beside it.
 */
export function usePressSeries(screen: State["tag"]) {
  const series = useRef({ screen, at: -Infinity, x: 0, y: 0, pressed: false });

  return {
    onPointerDownCapture: ({ timeStamp: at, clientX: x, clientY: y }: PointerEvent): void => {
      const last = series.current;
      const goesOn = at - last.at <= SERIES_MS && Math.hypot(x - last.x, y - last.y) <= SERIES_PX;
      series.current = { screen: goesOn ? last.screen : screen, at, x, y, pressed: true };
    },
    // The next screen comes when the button is let go, so time and place count from there. A release whose press
    // began outside the window changes nothing.
    onPointerUpCapture: ({ timeStamp: at, clientX: x, clientY: y }: PointerEvent): void => {
      if (series.current.pressed) {
        series.current = { ...series.current, at, x, y };
      }
    },
    // A click uses its press up, and one without a press passes. So does 0, a key, even after a press on a disabled
    // button, which gets no click.
    onClickCapture: (event: MouseEvent): void => {
      const { screen: begunOn, pressed } = series.current;
      series.current.pressed = false;
      if (event.detail > 0 && pressed && begunOn !== screen) {
        event.preventDefault();
        event.stopPropagation();
      }
    },
  };
}
