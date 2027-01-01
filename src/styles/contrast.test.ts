import { describe, expect, it } from "vitest";

// §6.4.6 unit (G15): every text can be read on every ground, in both themes (§5.5, §5.6). jsdom draws nothing, so the colours
// are held against each other here, wherever they will meet.
//
// The names of the colours come out of the source files of the window, read as plain text, so a comment or a string counts
// like a class. Whatever stands there behind `text-` or `bg-` is held as a colour in use, and one without a value fails.
//
// What stays green here although it may be wrong: a ground, an opacity or a colour that our `@theme` does not name, in a
// `style` or in a property in brackets; such a colour behind another prefix (`fill-`, `from-`); a filter or a blend mode;
// a class in `index.html`; a name put together out of pieces; a colour of its own for something inside of a button in the
// accent; a class marked as important that takes the ring of the keyboard away; a sheet that nobody imports any more.
// These, and what the window really draws, only a run of the built app sees.
const source = Object.values(
  import.meta.glob<string>(
    // The generated bindings hold names and prose of the core alone.
    ["../**/*.{ts,tsx}", "!../**/*.test.{ts,tsx}", "!../lib/ipc/bindings.ts"],
    { query: "?raw", import: "default", eager: true },
  ),
)
  .join("\n")
  // The one veil lies over a page that is out of use.
  .replace("bg-black/40", "");

// The set-up of these tests empties every sheet that is imported (`css: false`), so the two are read as files.
type Files = { readFileSync(path: string, encoding: "utf8"): string };
const { readFileSync } = (await import("node:fs" as string)) as Files;
const tokens = readFileSync("design/tokens.css", "utf8");
// To the parser of the DOM the block of Tailwind's `@theme` is one more `:root`.
const app = readFileSync("src/styles/app.css", "utf8").replace("@theme {", ":root {");
const sheet = document.head.appendChild(document.createElement("style"));

/** The page under a system with this theme. jsdom knows no such system, so the query for the dark one is answered here. */
function under(theme: string): CSSStyleDeclaration {
  const answered = tokens.replace("(prefers-color-scheme: dark)", "all");
  sheet.textContent = (theme === "dark" ? answered : tokens) + app;
  return getComputedStyle(document.documentElement);
}

/** Tailwind's own names behind the two prefixes that bring no colour: sizes, sides, ways to wrap, the place of a picture. */
const colourless = {
  text: /^((xs|sm|base|lg|\d?xl)(\/.+)?|left|center|right|justify|start|end|wrap|nowrap|balance|pretty|ellipsis|clip|inherit|current)$/,
  bg: /^(none|transparent|inherit|auto|cover|contain|center|fixed|local|scroll|((no-)?repeat|top|bottom|left|right|clip|origin|blend|size|position)\b.*)$/,
};

/** What stands behind `text-` or `bg-` in this piece of the source and is a colour, or was meant as one. */
function behind(prefix: keyof typeof colourless, piece = source): string[] {
  const found = piece.matchAll(new RegExp(`(?<![\\w-])${prefix}-([^\\s"'\`!]*)`, "g"));
  return Array.from(found, ([, name = ""]) => name).filter(
    (name) => !colourless[prefix].test(name),
  );
}

// The page is a ground as well, and what a text without a class takes from it is a text. The accent has a text of its own.
const grounds = new Set(["bg", ...behind("bg")]);
grounds.delete("accent");
const texts = new Set(["text", ...behind("text")]);
texts.delete("accent-contrast");
// Behind any other prefix a colour of ours counts as a text, too. A line around or between things may be faint (WCAG
// 1.4.11), and behind the last four `border` is a word of Tailwind's own, the edge of a box.
const ours = app.match(/(?<=--color-)[\w-]+/g)?.join("|");
const elsewhere = new RegExp(
  `(?<=(?<!\\b(?:bg|text|divide|border(?:-\\w\\w?)?|box|clip|origin|transform))-)(?:${ours})(?![\\w-])`,
  "g",
);
source.match(elsewhere)?.forEach((name) => texts.add(name));

/** The relative luminance of WCAG 2.1 of `#rgb` or `#rrggbb`; NaN for everything else. */
function luminance(colour: string): number {
  const long = colour.replace(/^#(.)(.)(.)$/, "#$1$1$2$2$3$3");
  const [r = NaN, g = NaN, b = NaN] = (/^#[\da-f]{6}$/.test(long) ? [1, 3, 5] : []).map((at) => {
    const part = parseInt(long.slice(at, at + 2), 16) / 255;
    return part <= 0.04045 ? part / 12.92 : ((part + 0.055) / 1.055) ** 2.4;
  });
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}

function contrast(one: string, other: string): number {
  const both = [luminance(one), luminance(other)];
  return (Math.max(...both) + 0.05) / (Math.min(...both) + 0.05);
}

describe.each(["light", "dark"])("the %s theme", (theme) => {
  /** Those of the pairs that stay below `wanted`. What has no value stays below everything. */
  function below(wanted: number, upper: Iterable<string>, lower: Iterable<string>): string[] {
    const page = under(theme);
    const value = (name: string): string => page.getPropertyValue(`--color-${name}`);
    const found: string[] = [];
    for (const text of upper) {
      for (const ground of lower) {
        const is = contrast(value(text), value(ground));
        if (!(is >= wanted)) found.push(`${text} on ${ground}: ${is.toFixed(2)}`);
      }
    }
    return found;
  }

  it("lets every text be read on every ground", () => {
    expect(below(4.5, texts, grounds)).toEqual([]);
    expect(below(4.5, ["accent-contrast"], ["accent"])).toEqual([]);
  });

  it("shows where the keyboard stands and how full a bar is", () => {
    expect(below(3, ["accent"], [...grounds, "border"])).toEqual([]);
  });

  it("is known to the browser", () => {
    expect(under(theme).colorScheme).toBe(theme);
  });
});

it("puts its own text on the accent, no other there and that one nowhere else", () => {
  const parted = source.split(/["'`\n]/).filter((classes) => {
    const [ground, text] = [behind("bg", classes), behind("text", classes)];
    const concerned = ground.includes("accent") || text.includes("accent-contrast");
    return concerned && `${ground} ${text}` !== "accent accent-contrast";
  });
  expect(parted).toEqual([]);
});

it("fades by a class only what is switched off", () => {
  const faded = source.match(/[^\s"'`]*\bopacity-[^\s"'`]*/g);
  expect(new Set(faded)).toEqual(new Set(["disabled:opacity-50"]));
});

it("draws the page, the ring of the keyboard and the bars in our colours", () => {
  under("light");
  const rules = Array.from(sheet.sheet?.cssRules ?? [], (rule) => rule.cssText);
  expect(rules.slice(-5)).toEqual([
    "body { background-color: var(--bg); color: var(--text); }",
    ":focus-visible { outline: 2px solid var(--accent); outline-offset: 2px; }",
    "progress { border: 1px solid var(--accent); }",
    "progress::-webkit-progress-bar { background-color: var(--border); }",
    "progress::-webkit-progress-value { background-color: var(--accent); }",
  ]);
});

it("knows every block of every sheet", () => {
  // The light values, the query with the dark ones, the names, and the five rules above. Whatever comes on top would be a
  // theme or a colour that nobody measures here.
  expect((tokens + app).match(/\{/g)).toHaveLength(9);
  expect(Object.keys(import.meta.glob("/{design,src}/**/*.css"))).toEqual([
    "/design/tokens.css",
    "/src/styles/app.css",
  ]);
});

it("reckons as WCAG does", () => {
  expect(contrast("#000", "#fff")).toBeCloseTo(21, 5);
  expect(contrast("#777", "#ffffff")).toBeCloseTo(4.48, 2);
});
