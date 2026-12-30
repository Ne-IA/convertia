// src/lib/dropNet.ts — the page opens nothing that is dropped on it, and takes a copy or nothing (§0.10, §5.4).

// WebKit offers the page a drop only if the page took the movement before it, and the movement that reaches an element
// comes as a `dragenter`, not as a `dragover`.
const TAKEN = ["dragenter", "dragover", "drop"] as const;

// What `types` calls a list of files or addresses: the first is WebKitGTK's name for both, the second the standard's for files.
const LIST = ["text/uri-list", "Files"];

/**
 * What the page does not take when it is dropped, the WebView opens, and a link leads the window away. So the page takes
 * everything and does nothing with it; real files reach the core on a way of their own (§5.4). The listeners sit at the
 * window in the capture phase: no component can keep an event from them, and every component still gets its own.
 *
 * The answer is always named. Left open, WebKit says "moved" wherever the program that drags allows it, and such a program
 * may then delete at home what was dragged.
 */
export function installDropNet(): void {
  for (const type of TAKEN) {
    window.addEventListener(
      type,
      (event) => {
        event.preventDefault();
        const data = event.dataTransfer;
        if (data) {
          data.dropEffect = LIST.some((name) => data.types.includes(name)) ? "copy" : "none";
        }
      },
      true,
    );
  }
}
