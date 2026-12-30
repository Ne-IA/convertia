// src/lib/dropNet.ts — the page opens nothing that is dropped on it (§0.10, §5.4).

// WebKit offers the page a drop only if the page took the movement before it, and the movement that reaches an element
// comes as a `dragenter`, not as a `dragover`.
const TAKEN = ["dragenter", "dragover", "drop"] as const;

/**
 * What the page does not take when it is dropped, the WebView opens, and a link leads the window away. So the page takes
 * everything and does nothing with it; real files reach the core on a way of their own (§5.4). The listeners sit at the
 * window in the capture phase: no component can keep an event from them, and every component still gets its own.
 */
export function installDropNet(): void {
  for (const type of TAKEN) {
    window.addEventListener(
      type,
      (event) => {
        event.preventDefault();
      },
      true,
    );
  }
}
