"""The run through the window of the built app (spec §6.4.6): plays the flows of tests/app-flows/ as a person does them.

  python3 -P tests/app-run/run.py                            every flow once, as in each pull request
  python3 -P tests/app-run/run.py --flow NAME --rounds 30    one flow, so many times
  python3 -P tests/app-run/run.py --breaks                   each fault of breaks.py behind a switch: red at its look

First `pnpm build` and `pnpm tauri build --no-bundle` lay the program users get into target/release. The run builds the app
once more with inside.rs in it, so that its page can be asked, and plays each flow with that program. Then it plays it with
the one users get, which nobody can ask: the same words have to look the same at the same places, under the same presses.

A flow is tables, acts and looks in a straight line and nothing else. The looks below an act see what comes of it. Each has
to say no right before the act and yes after it: one that says yes before proves nothing and is red.

  name = table(file, separator, rows)    lies in the folder of the tables before the app starts; `folder` is its path
  start()                                starts the app
  drag(table, ..., onto=word)            pulls files together out of another program and lets them go on the word
  press(word)                            presses on the word with the pointer of the screen
  sees(word)                             the window says it, and the screen has changed there and is not of one colour
  hears(answer)                          what the program that gave the files was told
  cells(file, separator, table)          Python's csv finds every cell of the table in the file
  holds(table or file, ...)              the folder holds these and nothing else, each table byte for byte as it was laid
  opened(path)                           the desktop was asked for this and for nothing else, once

It ends with 0 only when every flow is green, the tree is as it was and target/release holds the program users get.
"""
import argparse
import ast
import base64
import collections
import csv
import functools
import hashlib
import io
import itertools
import json
import math
import os
import pathlib
import shutil
import struct
import subprocess
import sys
import time
import zlib

sys.path.append(str(pathlib.Path(__file__).resolve().parent))
from breaks import BREAKS, REFUSED
from linux import HIGH, WIDE, Desk, prepare

TREE = pathlib.Path(__file__).resolve().parents[2]
PLAIN = TREE / "target/release/convertia-core"
WORK = TREE / "target/app-run"  # below `target`, or Tauri would not look for the files of the app beside it
NAME = "CONVERTIA_APP_RUN"  # as in inside.rs
GRACE = 2.5  # where nothing more may come: what starts two seconds late is still seen
ACTS, LOOKS = ("start", "drag", "press"), ("sees", "hears", "cells", "holds", "opened")
FIND = """(() => {
  const says = (element) => element.textContent.trim() === WORD;
  const found = [...document.querySelectorAll('button')].find((b) => says(b) && !b.disabled && !b.closest('[inert]'))
    ?? [...document.querySelectorAll('main h2, main p')].find(says);
  if (!found) return null;
  const letters = document.createRange();
  letters.selectNodeContents(found);
  const { left, top, right, bottom } = letters.getBoundingClientRect();
  return [left, top, right, bottom];
})()"""

Table = collections.namedtuple("Table", "name separator rows")
Step = collections.namedtuple("Step", "line text word given named")
Flow = collections.namedtuple("Flow", "folder tables acts")  # acts: each with the looks below it
make = functools.partial(subprocess.run, cwd=TREE, check=True)


class No(Exception):
    """What there is to see is not, or not yet, what has to be there."""


def read(name, text):
    """A flow, read by Python's own parser. Whatever is no table, act or look in a straight line is refused."""
    flow = Flow(WORK / name, [], [])
    known = {"folder": f"{flow.folder}/home/Documents"}

    def value(part):
        return known[part.id] if isinstance(part, ast.Name) else ast.literal_eval(part)

    for node in ast.parse(text).body:
        said = ast.get_source_segment(text, node)
        try:
            new = [target.id for target in node.targets] if isinstance(node, ast.Assign) else []
            given = [value(part) for part in node.value.args]
            named = {part.arg: value(part.value) for part in node.value.keywords}
            step = Step(node.lineno, said, node.value.func.id, given, named)
            if step.word == "table" and len(new) == 1 and new[0] not in (*known, *ACTS, *LOOKS):
                known[new[0]] = Table(*given, **named)
                flow.tables.append(known[new[0]])
            elif step.word in ACTS and isinstance(node, ast.Expr):
                flow.acts.append((step, []))
            elif step.word in LOOKS and isinstance(node, ast.Expr):
                flow.acts[-1][1].append(step)
            else:
                raise ValueError
        except (AttributeError, IndexError, KeyError, ValueError):
            raise ValueError(f"{name}, line {node.lineno}: this is no table, act or look, or not in its place: {said}") from None
    if not flow.acts or not all(looks for _, looks in flow.acts):
        raise ValueError(f"{name}: no act, or one without a look below it")
    return flow


def written(table):
    """The bytes of a table as an everyday program writes it."""
    text = io.StringIO()
    csv.writer(text, delimiter=table.separator).writerows(table.rows)
    return text.getvalue().encode()


def cut(picture, box):
    """The piece of a picture of the screen in the box (left, top, right, bottom), without the byte that means nothing."""
    left, top, right, bottom = box
    piece = bytearray(b"".join(picture[(y * WIDE + left) * 4:(y * WIDE + right) * 4] for y in range(top, bottom)))
    piece[3::4] = bytes(len(piece) // 4)
    return bytes(piece)


def middle(box):
    return (box[0] + box[2]) // 2, (box[1] + box[3]) // 2


def show(picture):
    """Prints a picture of the screen, a PNG as base64. It is for people alone, nothing hangs on it."""
    rows = bytearray(WIDE * HIGH * 3)
    rows[0::3], rows[1::3], rows[2::3] = picture[2::4], picture[1::4], picture[0::4]
    lines = b"".join(b"\0" + rows[at:at + WIDE * 3] for at in range(0, len(rows), WIDE * 3))
    parts = (b"IHDR", struct.pack(">IIBBBBB", WIDE, HIGH, 8, 2, 0, 0, 0)), (b"IDAT", zlib.compress(lines)), (b"IEND", b"")
    framed = (struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data)) for kind, data in parts)
    png = base64.encodebytes(b"\x89PNG\r\n\x1a\n" + b"".join(framed)).decode()
    print(f"::group::the last screen, a PNG as base64\n{png}::endgroup::")


class Run:
    """A flow, played once with one program. `shown` has for each line of the flow the place of its word and how it looks
    there: the program that can be asked fills it, the other one is held against it."""

    def __init__(self, desk, flow, program, shown, asks, fault):
        self.desk, self.flow, self.program, self.shown, self.asks, self.fault = desk, flow, program, shown, asks, fault
        self.app, self.step, self.before, self.boxes, self.asked = None, flow.acts[0][0], None, {}, 0

    def play(self):
        for table in self.flow.tables:
            (self.desk.documents / table.name).write_bytes(written(table))
        for act, looks in self.flow.acts:
            self.step = act
            word, hand = getattr(self, act.word)(*act.given, **act.named)
            place = middle(self.wait(lambda: self.still(word))) if word else ()
            if self.fault and self.app:
                self.ask(f"window.appRunFault = {json.dumps(self.fault)}")
            picture, self.before = self.keep(), None
            for self.step in looks:
                try:
                    self.look()
                except No:
                    continue
                raise No("it says yes right before the act, so it proves nothing after it")
            self.before = picture
            hand(*place)
            for self.step in looks:
                self.wait(self.look, 60 if act.word == "start" else 10)
        self.keep()
        if self.app.poll() is not None or not self.asks and os.listdir(self.desk.talk) != ["1.ask"]:
            raise No("at the end the app has gone, or somebody in the program users get answers")

    def look(self):
        getattr(self, self.step.word)(*self.step.given, **self.step.named)

    def wait(self, look, seconds=10):
        """What a look gives as soon as it does not say no any more; its last no when that does not happen."""
        end = time.monotonic() + seconds
        while True:
            try:
                return look()
            except No:
                if time.monotonic() > end or self.app and self.app.poll() is not None:
                    raise
            time.sleep(0.02)

    def keep(self):
        """The screen as it stands now. How the words found since the last time look on it goes into `shown`."""
        picture = self.desk.take()
        if self.asks:
            self.shown |= {key: (box, cut(picture, box)) for key, box in self.boxes.items()}
        self.boxes = {}
        return picture

    def ask(self, question):
        """What the expression gives in the page, and where the page lies on the screen."""
        if not self.app:
            raise No("the app does not run yet")
        self.asked += 1
        half, said = self.desk.talk / f"{self.asked}.half-ask", self.desk.talk / f"{self.asked}.said"
        half.write_text(question, encoding="utf-8")
        half.rename(self.desk.talk / f"{self.asked}.ask")
        end = time.monotonic() + 10
        while not said.exists():
            if self.app.poll() is not None or time.monotonic() > end:
                raise No("nobody in the app answers, or it has ended")
            time.sleep(0.003)
        answer = json.loads(said.read_text(encoding="utf-8"))
        if not answer:
            raise No("there is no window yet, or no page in it")
        return answer

    def where(self, word):
        """The box of a word on the screen. The window of the app has to lie on top there."""
        if self.asks:
            found, x, y = self.ask(FIND.replace("WORD", json.dumps(word)))
            if not found:
                raise No("the page does not say it")
            box = x + math.floor(found[0]), y + math.floor(found[1]), x + math.ceil(found[2]), y + math.ceil(found[3])
        else:
            box, piece = self.shown[self.step[:2]]
            if cut(self.desk.take(), box) != piece:
                raise No("it does not look there as in the program that was asked")
        if self.desk.whose(*middle(box)) != "ConvertIA":
            raise No("the window of the app does not lie on top there")
        self.boxes[self.step[:2]] = box
        return box

    def still(self, word):
        """The same once it stands still, for the hand."""
        box = self.where(word)
        piece = cut(self.desk.take(), box)
        time.sleep(0.04)
        if self.where(word) != box or cut(self.desk.take(), box) != piece:
            raise No("it does not stand still")
        return box

    # The acts: the word the hand goes to, and what it does there.
    def start(self):
        def hand():
            if not self.asks:
                (self.desk.talk / "1.ask").write_text("1")
            self.desk.env |= {NAME: str(self.desk.talk), f"{NAME}_FAULT": self.fault}
            self.app = self.desk.run(self.program, out="printed")
        return None, hand

    def drag(self, *tables, onto):
        return onto, lambda x, y: self.desk.drag([self.desk.documents / table.name for table in tables], x, y)

    def press(self, word):
        return word, self.desk.press

    # The looks: a No, or nothing.
    def sees(self, word):
        box = self.where(word)
        if self.asks and self.before:
            piece = cut(self.desk.take(), box)
            if piece == cut(self.before, box) or len(set(memoryview(piece).cast("I"))) == 1:
                raise No("the page says it, but the screen has not changed there or is of one colour")

    def hears(self, answer):
        if self.desk.said("heard").split() != [answer]:
            raise No(f"it heard {self.desk.said('heard').split()}")

    def cells(self, file, separator, table):
        try:
            with open(self.desk.documents / file, encoding="utf-8", newline="") as result:
                rows = list(csv.reader(result, delimiter=separator))
        except (OSError, UnicodeError, csv.Error) as why:
            raise No(f"csv does not read it: {why}") from None
        if rows != table.rows:
            raise No(f"csv finds {rows}")

    def holds(self, *things):
        tables = [thing for thing in things if isinstance(thing, Table)]
        there = sorted(os.listdir(self.desk.documents))
        if there != sorted(thing.name if thing in tables else thing for thing in things):
            raise No(f"there lie {there}")
        for table in tables:
            if (self.desk.documents / table.name).read_bytes() != written(table):
                raise No(f"{table.name} is not as it was laid")

    def opened(self, path):
        # The grace is for a second opening behind the first. The look right before the act needs none: there the first one is
        # already a yes, and with it red.
        asked = self.desk.opened()
        if asked == [path] and self.before:
            time.sleep(GRACE)
            asked = self.desk.opened()
        if asked != [path]:
            raise No(f"the desktop was asked for {asked}")

    def tell(self):
        """What somebody needs who cannot see this machine: the words of the page, what was printed, the log of the app."""
        try:
            page = self.ask("document.querySelector('main').innerText")[0] if self.asks else "cannot be asked"
        except No as why:
            page = why
        logs = [str(log.relative_to(self.desk.folder)) for log in self.desk.folder.rglob("*.log")]
        for name, text in [("the page", str(page)), *((n, self.desk.said(n)) for n in ("printed", "heard", "opened", *logs))]:
            print(f"  --- {name}:", *text.splitlines()[-30:], sep="\n")


def play(flow, program, shown, asks, fault="", at=None, picture=False):
    """Plays a flow once. The line at which it turned red, or None. What is not as `at` says tells all there is to know."""
    if flow.folder.exists():  # each start at the same path, so that two of them look alike to the last letter
        flow.folder.rename(f"{flow.folder}-{time.time_ns()}")
    desk, red = Desk(flow.folder), None
    with desk.ends:
        run = Run(desk, flow, program, shown, asks, fault)
        try:
            run.play()
        except No as why:
            red = run.step.text
            print(f"  red at line {run.step.line}, {red}: {why}")
        if red != at:
            run.tell()
        if red != at or picture:
            show(desk.take())
    return red


def build(faults):
    """Lays the half inside, and the faults, into the tree for one more build, which goes to WORK. Then the tree and
    target/release are what they were."""
    plain = PLAIN.read_bytes()
    files = [*(TREE / "src-tauri/src").rglob("*.rs"), *(TREE / "src").rglob("*.ts*")]
    was = {path: path.read_bytes().decode() for path in files}
    for fault, (_, _, old, _) in BREAKS.items():  # planted or not: who moves such a line is not stopped, but told
        if sum(text.count(old) for text in was.values()) != 1:
            print(f'::warning::breaks.py, "{fault}": its text no longer stands once in the sources of the app: {old}')
    new = dict(was)
    plants = [("", ".build(tauri::generate_context!())", ".plugin(crate::app_run::init())<OLD>")]
    plants += [(fault, old, text) for fault, (_, _, old, text) in faults.items()]
    for fault, old, text in plants:
        found = [path for path in files for _ in range(was[path].count(old))]
        if len(found) != 1:
            sys.exit(f"this has to stand once in the sources of the app, not {len(found)} times: {old}")
        switch = f'(Reflect.get(window, "appRunFault") === "{fault}")'
        if found[0].suffix == ".rs":
            switch = f'std::env::var_os("{NAME}_FAULT").is_some_and(|fault| fault == "{fault}")'
        new[found[0]] = new[found[0]].replace(old, text.replace("<ON>", switch).replace("<OLD>", old))
    new[TREE / "src-tauri/src/lib.rs"] += '\n#[path = "../../tests/app-run/inside.rs"]\nmod app_run;\n'
    changed = [path for path in files if new[path] != was[path]]
    try:
        for path in changed:
            path.write_bytes(new[path].encode())
        make(["pnpm", "build"])
        make(["pnpm", "tauri", "build", "--no-bundle"])
        for path in PLAIN.parent.iterdir():
            if path.is_file() and path.suffix not in (".d", ".rlib"):
                shutil.copy2(path, WORK)
    finally:
        for path in changed:
            path.write_bytes(was[path].encode())
        PLAIN.write_bytes(plain)
    make(["pnpm", "build"])  # so that the window lies there again as users get it


def state():
    """The tree as git sees it, and the program users get."""
    tree = make(["git", "status", "--porcelain"], capture_output=True, text=True).stdout
    return tree, hashlib.sha256(PLAIN.read_bytes()).hexdigest()


def main():
    sys.stdout.reconfigure(line_buffering=True)
    paths = sorted((TREE / "tests/app-flows").glob("*.py"))
    flows = {path.stem: read(path.stem, path.read_text(encoding="utf-8")) for path in paths}
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--flow", choices=flows)
    parser.add_argument("--rounds", type=int, default=1)
    parser.add_argument("--breaks", action="store_true")
    args = parser.parse_args()
    for text in REFUSED:
        try:
            read("refused", f'start()\nsees("Results")\n{text}\n')
        except ValueError:
            continue
        sys.exit(f"a flow may not hold this, and it is not refused: {text}")
    for fault, (name, at, *_) in BREAKS.items():
        if name not in flows or at not in [look.text for _, looks in flows[name].acts for look in looks]:
            sys.exit(f'breaks.py wants "{fault}" to be red in {name} at {at}, which does not stand there')

    before, driven, good = state(), WORK / PLAIN.name, []
    WORK.mkdir(exist_ok=True)
    build(BREAKS if args.breaks else {})
    prepare(WORK)
    if NAME.encode() in PLAIN.read_bytes() or NAME.encode() not in driven.read_bytes():
        sys.exit(f"{NAME} has to stand in the program that can be asked, and not in the one users get")
    if args.breaks:
        for name, fault, at in [(name, "", None) for name in flows] + [(name, f, at) for f, (name, at, *_) in BREAKS.items()]:
            print(f"{name}, fault: {fault or 'none'}")
            good.append(play(flows[name], driven, {}, True, fault, at) == at)
    else:
        for name, n in itertools.product([args.flow] if args.flow else flows, range(args.rounds)):
            began, shown = time.monotonic(), {}
            red = play(flows[name], driven, shown, True, picture=n == 0) or play(flows[name], PLAIN, shown, False)
            good.append(not red)
            looks = sum(len(looks) for _, looks in flows[name].acts)
            print(f"{name}, round {n + 1}: {'red' if red else 'green'}, {looks} looks, {time.monotonic() - began:.1f} s")
    if state() != before:
        sys.exit("the tree or the program users get is not what it was before")
    print(f"{sum(good)} of {len(good)} are as they have to be. The tree: {before[0] or 'clean'}. Program users get: {before[1]}")
    sys.exit(not good or not all(good))


if __name__ == "__main__":
    main()
