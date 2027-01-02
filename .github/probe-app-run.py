"""The probe for P4.106, on a branch that never lands: can GitHub's Ubuntu 24.04 use the built app as a person does, with a drag out of another
program and three presses of the pointer, and read the result back? Ten questions, each answered with YES or NO at the end.

  probe-app-run.py build         the program users get, then the same tree once more with the half inside (probe-inside.rs), and the C programs
  probe-app-run.py look          questions 1 to 9, ten turns each (the ninth has 25); what does not depend on each other runs side by side
  probe-app-run.py <n>           question 10 on machine n: thirty rounds of the everyday run, with the driven program and with the plain one
  probe-app-run.py lane <name>   one lane of them alone

A word counts when the page says it, the screen has changed where it stands since the act, and it is not of one colour there. Right before the
act the page must not say it. What makes a row say NO stands above it, and every row shows its NO once. Behind a NO the log holds what there
was to see: the screen in signs, its windows, the words of the page and what the app wrote; the first one of a lane also the picture itself.

Exit 0 only when every row says YES.
"""
import base64
import collections
import contextlib
import csv
import ctypes
import http.server
import io
import json
import math
import mmap
import os
import pathlib
import platform
import re
import shutil
import signal
import struct
import subprocess
import sys
import threading
import time
import traceback
import zlib
from urllib.parse import unquote

sys.stdout.reconfigure(encoding='utf-8', errors='backslashreplace', line_buffering=True)

HERE = pathlib.Path(__file__).resolve().parent
TREE, ROOT = HERE.parent, pathlib.Path.home() / 'app-run'  # below the user's folder: out of a temporary one the results go to Downloads (§2.7.2)
PLAIN, DRIVEN, TOOLS = ROOT / 'plain/target/release', ROOT / 'driven/target/release', ROOT / 'tools'
ANCHOR = '.build(tauri::generate_context!())'
MARK = re.search(r'const MARK: &str = "([^"]+)"', (HERE / 'probe-inside.rs').read_text(encoding='utf-8'))[1]
LANE = sys.argv[2] if sys.argv[1:2] == ['lane'] else ''
TURNS = int(os.environ.get('APP_RUN_TURNS', '10'))  # fewer for a dry run
MINUTES = float(os.environ.get('APP_RUN_MINUTES', '13'))  # what is not done by then is a NO and is named
WIDE, HIGH = 1280, 860
DARK = bytes(WIDE * HIGH * 4)  # a screen on which nothing stands yet
REST = 60, 300  # the pointer waits here, beside the window
MOVED = 260, 130  # where the window is moved to
GRACE = 2.5  # where nothing (more) may come: a stand-in that starts two seconds late is still seen
SOFTWARE = {'LIBGL_ALWAYS_SOFTWARE': '1', 'WEBKIT_DISABLE_DMABUF_RENDERER': '1'}  # every start of ours so far had these two, no user has them
FIRST = 'Drop files here, or click to choose files'
TABLES = {
    'Umsätze 2026.csv': [['Kunde', 'Ort', 'Summe'], ['Müller', 'Köln', '12.50'], ['Groß; Söhne', 'Münster', '7.00'], ['Yılmaz', 'Öhringen', '100.25']],
    'Kunden.csv': [['Name', 'Straße', 'Nummer'], ['Anna Weiß', 'Am Brühl', '12'], ['José Peña', 'Hauptstraße; Hof', '3'], ['Zoë', 'Gärtnerweg', '45']],
}
QUESTIONS = {
    '1a': 'the window is drawn without the two variables',
    '1b': 'the window is drawn with them',
    '2': 'two files out of a window that allows copy and move arrive, and it hears "copy"',
    '3': 'it hears "move" when the answer of the page is planted away',
    '4': 'three presses arrive, csv finds every cell, the desktop is asked once, for the folder the window names',
    '5': 'inner_position() says what the X server says, also after a move',
    '6': 'the program users get lacks the name, answers nobody and converts under the same presses, every picture alike',
    '7': 'on a bus that starts no service nobody else wakes, the app comes as fast, and a second start hands its file over',
    '8': 'after the look at a web link let go in the middle the window still converts',
    '9': 'sixty presses that waited for a silent drive go on at once, each folder comes and the window lives',
}


class Wrong(Exception):
    """What there is to see is not what has to be there."""


class Left(Exception):
    """A play ended in a NO that is told already."""


class Enough(Exception):
    """Three plays of a row ended so. They are enough to read."""


def until(there, seconds, every=0.02):
    """What `there` gives as soon as it gives something, else what it gave last."""
    end = time.time() + seconds
    while not (got := there()) and time.time() < end:
        time.sleep(every)
    return got


def ready(command, env, out):
    """Starts a program that says one line on the channel {fd} once it is ready. The program, and the line."""
    reads, writes = os.pipe()
    with open(out, 'ab') as log:
        process = subprocess.Popen([word.replace('{fd}', str(writes)) for word in command], env=env, stdout=log, stderr=log, pass_fds=[writes])
    os.close(writes)
    with open(reads, encoding='ascii') as channel:
        line = channel.readline().strip()
    if not line:
        raise Wrong(f'{command[0]} did not start: {out.read_text(errors="replace")[-600:]}')
    return process, line


def stop(process):
    if process.poll() is None:
        process.terminate()
        try:
            process.wait(5)
        except subprocess.TimeoutExpired:
            process.kill()
            process.wait()


def program(folder):
    """The app itself: not the image worker, nor what cargo lays beside it."""
    found = [p for p in folder.iterdir() if p.is_file() and not p.suffix and p.name.startswith('convertia') and 'imgworker' not in p.name]
    if len(found) != 1:
        sys.exit(f'which of these is the app? {[p.name for p in found]}')
    return found[0]


# ---------------------------------------------------------------------------------------------------- pictures
def cut(picture, box):
    """The piece of a picture of the screen at box = (left, top, wide, high), without the fourth byte of a pixel, which means nothing."""
    left, top, wide, high = box
    right, low = min(left + wide, WIDE), min(top + high, HIGH)
    left, top = max(left, 0), max(top, 0)
    piece = bytearray(b''.join(picture[(y * WIDE + left) * 4:(y * WIDE + right) * 4] for y in range(top, low)) if right > left else b'')
    piece[3::4] = bytes(len(piece) // 4)
    return bytes(piece)


def colours(piece):
    return len(set(memoryview(piece).cast('I')))


def middle(box):
    return box[0] + box[2] // 2, box[1] + box[3] // 2


def letters(picture):
    """The screen in signs, one for 16 x 32 pixels: '#' where nothing stands, a blank for one colour, and '.' to '@' the more there is in it."""
    pixels = memoryview(cut(picture, (0, 0, WIDE, HIGH))).cast('I')
    for top in range(0, HIGH, 32):
        line = ''
        for left in range(0, WIDE, 16):
            field = collections.Counter(v for y in range(top, min(top + 32, HIGH)) for v in pixels[y * WIDE + left:y * WIDE + left + 16])
            (common, n), = field.most_common(1)
            other = 1 - n / field.total()
            line += ('#' if not common else ' ') if not other else '.:-=+*%@'[min(7, int(other * 16))]
        yield line.rstrip()


def png(picture):
    """The same picture as a file everybody can open."""
    rows = bytearray(WIDE * HIGH * 3)
    for colour, at in enumerate((2, 1, 0)):  # the X server says blue first
        rows[colour::3] = picture[at::4]
    lines = b''.join(b'\0' + rows[y * WIDE * 3:(y + 1) * WIDE * 3] for y in range(HIGH))
    parts = (b'IHDR', struct.pack('>IIBBBBB', WIDE, HIGH, 8, 2, 0, 0, 0)), (b'IDAT', zlib.compress(lines, 9)), (b'IEND', b'')
    return b'\x89PNG\r\n\x1a\n' + b''.join(struct.pack('>I', len(data)) + kind + data + struct.pack('>I', zlib.crc32(kind + data)) for kind, data in parts)


# ---------------------------------------------------------------------------------------------------- the screen and the pointer
X, T = ctypes.CDLL('libX11.so.6'), ctypes.CDLL('libXtst.so.6')
VP, UL, L, I, U = ctypes.c_void_p, ctypes.c_ulong, ctypes.c_long, ctypes.c_int, ctypes.c_uint


class Image(ctypes.Structure):
    _fields_ = [('width', I), ('height', I), ('xoffset', I), ('format', I), ('data', VP), ('byte_order', I), ('unit', I), ('bit_order', I), ('pad', I),
                ('depth', I), ('line', I), ('bits', I)]


class Attributes(ctypes.Structure):
    _fields_ = [('x', I), ('y', I), ('width', I), ('height', I), ('border', I), ('depth', I), ('visual', VP), ('root', UL), ('kind', I), ('bits', I),
                ('gravity', I), ('store', I), ('planes', UL), ('pixel', UL), ('under', I), ('map', UL), ('installed', I), ('state', I), ('all', L),
                ('yours', L), ('never', L), ('redirect', I), ('screen', VP)]


X.XOpenDisplay.argtypes, X.XOpenDisplay.restype = [ctypes.c_char_p], VP
X.XDefaultRootWindow.argtypes, X.XDefaultRootWindow.restype = [VP], UL
X.XGetImage.argtypes, X.XGetImage.restype = [VP, UL, I, I, U, U, UL, I], ctypes.POINTER(Image)
X.XQueryTree.argtypes = [VP, UL, VP, VP, VP, VP]
X.XGetWindowAttributes.argtypes = [VP, UL, VP]
X.XSetInputFocus.argtypes = [VP, UL, I, UL]
X.XMoveWindow.argtypes = [VP, UL, I, I]
X.XSync.argtypes = [VP, I]
X.XFree.argtypes = X.XCloseDisplay.argtypes = [VP]
T.XTestFakeMotionEvent.argtypes = [VP, I, I, I, UL]
T.XTestFakeButtonEvent.argtypes = [VP, U, I, UL]
OVERHEARD = ctypes.CFUNCTYPE(I, VP, VP)(lambda display, error: 0)  # a window may be gone before it is asked; Xlib would end this program for it
X.XSetErrorHandler.argtypes, X.XSetErrorHandler.restype = [VP], VP
X.XSetErrorHandler(ctypes.cast(OVERHEARD, VP))


class Screen:
    """An X server of its own, which nobody sees: its pixels, its windows, its pointer. Places are pixels from the upper left corner."""

    def __init__(self, folder):
        command = ['Xvfb', '-displayfd', '{fd}', '-screen', '0', f'{WIDE}x{HIGH}x24', '-nolisten', 'tcp']
        self.server, number = ready(command, dict(os.environ), folder / 'screen.out')
        self.name, self.pointer, self.let_go = f':{number}', (WIDE // 2, HIGH // 2), 0.0
        self.d = X.XOpenDisplay(self.name.encode())
        if not self.d:
            raise Wrong(f'the X server {self.name} lets nobody in')
        self.root = X.XDefaultRootWindow(self.d)

    def end(self):
        X.XCloseDisplay(self.d)
        stop(self.server)

    def take(self):
        """The whole screen, four bytes a pixel."""
        got = X.XGetImage(self.d, self.root, 0, 0, WIDE, HIGH, 0xffffffffffffffff, 2)
        if not got:
            raise Wrong('the X server gives no picture')
        data = ctypes.string_at(got.contents.data, got.contents.line * HIGH)
        X.XFree(got.contents.data)
        X.XFree(ctypes.cast(got, VP))
        return data

    def windows(self):
        """Every window that stands on the screen, the lowest first: (number, left, top, wide, high)."""
        root, above, inner, count, out = UL(), UL(), ctypes.POINTER(UL)(), U(), []
        X.XQueryTree(self.d, self.root, ctypes.byref(root), ctypes.byref(above), ctypes.byref(inner), ctypes.byref(count))
        for number in inner[:count.value] if count.value else ():
            of = Attributes()
            there = X.XGetWindowAttributes(self.d, number, ctypes.byref(of)) and of.state == 2 and of.kind == 1  # viewable, and something to draw on
            # GTK keeps helpers of one pixel far outside after a drag
            if there and of.x < WIDE and of.y < HIGH and of.x + of.width > 0 and of.y + of.height > 0:
                out.append((number, of.x, of.y, of.width, of.height))
        if inner:
            X.XFree(ctypes.cast(inner, VP))
        return out

    def app(self):
        """The window of the app, which is never narrower than 640 pixels; None while it does not stand on the screen."""
        return next((window for window in self.windows() if window[3] >= 640), None)

    def under(self, x, y):
        """The number of the window that lies on top at this place."""
        return next((n for n, left, top, wide, high in reversed(self.windows()) if left <= x < left + wide and top <= y < top + high), None)

    def focus(self, number):
        """What a window manager does for a new window."""
        X.XSetInputFocus(self.d, number, 1, 0)
        X.XSync(self.d, 0)

    def shift(self, number, x, y):
        X.XMoveWindow(self.d, number, x, y)
        X.XSync(self.d, 0)

    def jump(self, x, y):
        T.XTestFakeMotionEvent(self.d, -1, round(x), round(y), 0)
        X.XSync(self.d, 0)
        self.pointer = x, y

    def walk(self, x, y, steps=8, pause=0.02):
        a, b = self.pointer
        for i in range(1, steps + 1):
            self.jump(a + (x - a) * i / steps, b + (y - b) * i / steps)
            time.sleep(pause)

    def button(self, down):
        T.XTestFakeButtonEvent(self.d, 1, down, 0)
        X.XSync(self.d, 0)

    def press(self, x, y):
        """One press. Within half a second and 16 px of the last one it would count as the second half of a double click, which does nothing on a
        new screen (§5.2, usePressSeries.ts), so the hand takes its time."""
        self.walk(x, y)
        time.sleep(max(0.05, self.let_go + 0.6 - time.time()))
        self.button(True)
        time.sleep(0.05)
        self.button(False)
        self.let_go = time.time()

    def drum(self, x, y, times):
        """So many presses on one spot, as fast as they go."""
        self.walk(x, y)
        for _ in range(times):
            self.button(True)
            time.sleep(0.01)
            self.button(False)
            time.sleep(0.01)


# ---------------------------------------------------------------------------------------------------- a home, a screen, a bus, a desktop
PROGRAMS = {
    'files': ('inode/directory', '%U'), 'browser': ('text/html;x-scheme-handler/http;x-scheme-handler/https', '%u'),
    'sheet': ('text/csv;text/tab-separated-values', '%f'), 'editor': ('text/plain', '%f'),
}
SILENT_BUS = """<busconfig>
  <type>session</type>
  <listen>unix:tmpdir=/tmp</listen>
  <policy context="default">
    <allow send_destination="*" eavesdrop="true"/>
    <allow eavesdrop="true"/>
    <allow own="*"/>
  </policy>
</busconfig>
"""  # as the session bus of the system, without a word on where services lie


class Stage:
    """A home, a screen and a session bus of its own, and a desktop of which every program is a stand-in that only notes its start."""

    def __init__(self, name, services=False):
        self.folder, self.app, self.helpers = ROOT / 'rows' / name, None, []
        self.home, self.talk, self.noted = self.folder / 'home', self.folder / 'talk', self.folder / 'started'
        self.docs, applications = self.home / 'Documents', self.home / '.local/share/applications'
        for folder in (self.docs, self.home / 'Downloads', self.home / '.config', applications, self.folder / 'programs', self.talk):
            folder.mkdir(parents=True)
        (self.folder / 'runtime').mkdir(mode=0o700)
        (self.home / '.config/user-dirs.dirs').write_text('XDG_DOCUMENTS_DIR="$HOME/Documents"\nXDG_DOWNLOAD_DIR="$HOME/Downloads"\n')
        defaults = ['[Default Applications]']
        for program_name, (kinds, holder) in PROGRAMS.items():
            path = self.stand_in(program_name)
            (applications / f'{program_name}.desktop').write_text(
                f'[Desktop Entry]\nType=Application\nName={program_name}\nExec={path} {holder}\nMimeType={kinds};\n')
            defaults += [f'{kind}={program_name}.desktop' for kind in kinds.split(';')]
        (self.home / '.config/mimeapps.list').write_text('\n'.join(defaults) + '\n')
        self.screen = Screen(self.folder)
        self.env = {name: os.environ[name] for name in ('PATH', 'XDG_DATA_DIRS') if name in os.environ}
        self.env |= {'HOME': str(self.home), 'LANG': 'C.UTF-8', 'DISPLAY': self.screen.name, 'XDG_RUNTIME_DIR': str(self.folder / 'runtime'),
                     'APP_RUN': str(self.talk)}
        rules = self.folder / 'bus.xml'
        rules.write_text(SILENT_BUS)
        command = ['dbus-daemon', '--session' if services else f'--config-file={rules}', '--nofork', '--print-address={fd}']
        bus, self.env['DBUS_SESSION_BUS_ADDRESS'] = ready(command, self.env, self.folder / 'bus.out')
        self.helpers.append(bus)

    def __enter__(self):
        return self

    def __exit__(self, *_):
        for process in ([self.app.process] if self.app else []) + self.helpers[::-1]:
            stop(process)
        self.screen.end()

    def stand_in(self, name):
        """A program that writes down what it was started with, in one piece, and does nothing else."""
        path = self.folder / 'programs' / name
        path.write_text(f'#!/bin/sh\nprintf \'{name}\\t%s\\n\' "$*" >> \'{self.noted}\'\n')
        path.chmod(0o755)
        return path

    def started(self):
        """Every start of a stand-in so far: (its name, what it was to open, a path or a file address alike)."""
        lines = self.noted.read_text(encoding='utf-8').splitlines() if self.noted.exists() else []
        words = [line.split('\t', 1) for line in lines]
        return [(name, os.path.normpath(unquote(what[7:]) if what.startswith('file://') else what)) for name, what in words]

    def services(self):
        """The programs this bus has started and that run."""
        mine, out = b'DBUS_STARTER_ADDRESS=' + self.env['DBUS_SESSION_BUS_ADDRESS'].split(',')[0].encode(), set()
        for process in pathlib.Path('/proc').glob('[0-9]*'):
            with contextlib.suppress(OSError):  # the process of somebody else, or one that is gone
                if any(word.startswith(mine) for word in (process / 'environ').read_bytes().split(b'\0')):
                    out.add((process / 'comm').read_text().strip())
        return out

    def log(self):
        return ''.join(p.read_text(errors='replace') for p in sorted((self.home / '.local/share').rglob('*.log')))


# ---------------------------------------------------------------------------------------------------- the app and the program that gives
PLACE = """(() => {
  const word = WORD;
  const shown = [...document.querySelectorAll('button')].find((b) => b.textContent.trim() === word && !b.disabled && !b.closest('[inert]'))
    ?? [...document.querySelectorAll('main h2, main p')].find((e) => e.textContent.trim() === word);
  if (!shown) return null;
  const letters = document.createRange();
  letters.selectNodeContents(shown);
  return [shown, letters].map((e) => { const r = e.getBoundingClientRect(); return [r.x, r.y, r.width, r.height]; });
})()"""
ABOVE = """(() => {
  const button = [...document.querySelectorAll('button')].find((b) => b.textContent.trim() === 'Open folder');
  return button ? document.getElementById(button.getAttribute('aria-describedby')).textContent : null;
})()"""


class App:
    """The app, started. Its page is asked through the half inside, everything else is done and seen from outside."""

    def __init__(self, stage, folder, *files, more=None):
        self.stage, self.screen, self.program, self.steps, self.asked = stage, stage.screen, program(folder), [], 0
        self.env = stage.env | (more or {})
        self.out, self.began = stage.folder / 'app.out', time.time()
        with open(self.out, 'ab') as out:
            self.process = subprocess.Popen([self.program, *files], env=self.env, cwd=stage.home, stdout=out, stderr=out)
        stage.app = self

    def ask(self, question, seconds=10):
        """What the half inside answers; nothing while nobody is there."""
        if self.process.poll() is not None:
            raise Wrong(f'the app has ended with {self.process.returncode}')
        talk = self.stage.talk
        if not (talk / 'inside').exists():
            return {}
        self.asked += 1
        half, said = talk / f'{self.asked}.half-ask', talk / f'{self.asked}.said'
        half.write_text(question, encoding='utf-8')
        half.rename(talk / f'{self.asked}.ask')
        return json.loads(said.read_text(encoding='utf-8')) if until(said.exists, seconds, 0.003) else {}

    def js(self, script, seconds=10):
        return self.ask(script, seconds).get('value')

    def says(self, word):
        """Two boxes in the page, that of the button or line and the tight one of its letters. Nothing when the page does not say the word."""
        return self.js(PLACE.replace('WORD', json.dumps(word)))

    def place(self, word):
        """The same two boxes in whole pixels of the screen. The X server says where the window stands, so that question 5 stands by itself."""
        said, window = self.says(word), self.screen.app()
        if not said or not window:
            return None
        return [(window[1] + math.floor(x), window[2] + math.floor(y), math.ceil(x + w) - math.floor(x), math.ceil(y + h) - math.floor(y)) for x, y, w, h in said]

    def see(self, word, before):
        """Does the page say the word, and does the screen show something where its letters stand that was not there before?"""
        place = self.place(word)
        if not place:
            return False
        now = cut(self.screen.take(), place[1])
        return colours(now) > 1 and now != cut(before, place[1])

    def first(self, word=FIRST, seconds=60, meanwhile=lambda: None):
        """The first screen: seconds from the start until the page said the word and until the screen showed it."""
        said = None
        while time.time() - self.began < seconds:
            if said is None and self.says(word):
                said = time.time() - self.began
            if said is not None and self.see(word, DARK):
                shown = time.time() - self.began
                self.screen.focus(self.screen.app()[0])
                return said, shown
            meanwhile()
            time.sleep(0.02)
        raise Wrong(f'within {seconds} s ' + ('the page never said its first words' if said is None else f'the page said its first words after {said:.1f} s, '
                    f'the screen never showed them'))

    def after(self, act, *words, seconds=10):
        """Does something as a person does it and waits for one of the words that have to come of it. What the act gave, and how long it took."""
        for word in words:
            if self.says(word):
                raise Wrong(f'the page says "{word}" before the act, so it proves nothing after it')
        before = self.screen.take()
        got, done = act(), time.time()
        if not until(lambda: any(self.see(word, before) for word in words), seconds):
            why = 'the page says it, the screen shows nothing new there' if any(map(self.says, words)) else 'the page does not say it'
            raise Wrong(f'"{" or ".join(words)}" is not there {seconds} s after the act: {why}')
        return got, time.time() - done

    def still(self, name, seconds=10):
        """The place of a button and its picture, once both stand still."""
        end, last = time.time() + seconds, None
        while time.time() < end:
            place = self.place(name)
            now = (place[0], cut(self.screen.take(), place[0])) if place else None
            if now and now == last:
                return now
            last = now
            time.sleep(0.04)
        raise Wrong(f'no button "{name}" within {seconds} s')

    def press(self, name):
        """Presses a button with the pointer of the screen. Its place and its picture are kept for the program nobody can ask."""
        box, piece = self.still(name)
        self.steps.append(('press', box, piece))
        if not until(lambda: self.screen.under(*middle(box)) == self.screen.app()[0], 2):
            raise Wrong(f'another window lies over "{name}"')
        self.screen.press(*middle(box))

    def running(self):
        """How many processes of this program run in this home. Its name stands first in the command line, behind the emulator where there is one."""
        home, name, n = f'HOME={self.stage.home}'.encode(), os.fsencode(self.program), 0
        for process in pathlib.Path('/proc').glob('[0-9]*'):
            with contextlib.suppress(OSError):
                n += name in (process / 'cmdline').read_bytes().split(b'\0')[:3] and home in (process / 'environ').read_bytes().split(b'\0')
        return n


class Giver:
    """A small window of another program in the upper left corner, out of which the pointer pulls files or a link (probe-giver.c)."""

    def __init__(self, stage, kind, *addresses):
        self.screen, self.out = stage.screen, stage.folder / 'giver.out'
        with open(self.out, 'ab') as out:
            stage.helpers.append(subprocess.Popen([TOOLS / 'giver', kind, *addresses], env=stage.env, stdout=out, stderr=subprocess.DEVNULL))
        if not until(lambda: self.screen.under(60, 25), 10):
            raise Wrong('the small window that gives files does not come')
        time.sleep(0.2)

    def pull(self, x, y):
        """Pulls out of it to a place of the screen and lets go there. What the program was told: "copy", "move" or "nothing"."""
        lines = lambda: self.out.read_text().splitlines()  # noqa: E731
        known, windows = len(lines()), len(self.screen.windows())
        self.screen.jump(60, 25)
        time.sleep(0.05)
        self.screen.button(True)
        for i in range(1, 6):
            self.screen.jump(60 + i * 6, 25 + i * 3)
            time.sleep(0.03)
        self.screen.walk(x, y, 8, 0.04)
        time.sleep(0.15)
        self.screen.button(False)
        until(lambda: any(line.startswith('end') for line in lines()[known:]), 5)
        until(lambda: len(self.screen.windows()) <= windows, 2)  # the small picture on the pointer is a window as well
        new = lines()[known:]
        said = {'end 0': 'nothing', 'end 2': 'copy', 'end 4': 'move'}.get(new[-1] if new else '', f'no end, only {new}')
        return said + (', and to delete what was pulled out' if 'DELETE' in new else '')


# ---------------------------------------------------------------------------------------------------- what a row has seen
class Book:
    """The rows of a lane: how many of their turns were good, and what has to hold for a row as a whole."""

    def __init__(self, owed):
        self.owed, self.good, self.failed, self.lost, self.told = owed, dict.fromkeys(owed, 0), {}, 0, False

    def mark(self, row, good, said, counted=True):
        self.good[row] += bool(good and counted)
        print(f'  {"NO " if not good else "yes" if counted else "   "} {row}  {said}')

    def must(self, row, holds, said):
        """Something without which the row as a whole is a NO, above all that it can say NO."""
        print(f'  {"   " if holds else "NO "} {row}  {said}')
        if not holds:
            self.failed.setdefault(row, said)

    @contextlib.contextmanager
    def turn(self, row, stage, counted=True):
        """One turn of a row. Whatever goes wrong in it is a NO, told with all there is to see, and ends the play. One that is not counted only
        shows or measures something."""
        said = []
        try:
            yield said
        except Exception as why:  # noqa: BLE001  (also a slip of this script: it has to be seen, and the other rows have to go on)
            self.mark(row, False, str(why) if isinstance(why, Wrong) else f'{type(why).__name__}: {why}')
            tell(stage, whole=not self.told)
            self.told = True
            raise Left from None
        self.mark(row, True, '; '.join(said), counted)

    @contextlib.contextmanager
    def play(self):
        """One start of the app with all its rows."""
        try:
            yield
        except Left:
            self.lost += 1
            if self.lost == 3:
                raise Enough from None

    def close(self):
        for row, owed in self.owed.items():
            print('@@ ' + json.dumps({'row': row, 'good': self.good[row], 'of': owed, 'failed': self.failed.get(row)}))


def tell(stage, whole):
    """All that somebody needs who cannot see this machine."""
    show = lambda text, lines: [print('      |', line) for line in text.splitlines()[-lines:]]  # noqa: E731
    try:
        picture = stage.screen.take()
        print(f'      | the screen: {WIDE} x {HIGH}, {colours(cut(picture, (0, 0, WIDE, HIGH)))} colours; its windows, the lowest first:',
              [window[1:] for window in stage.screen.windows()])
        for line in letters(picture):
            print('      |', line)
        if stage.app:
            end = stage.app.process.poll()
            print('      | the app:', 'runs' if end is None else f'has ended with {end}')
            if end is None:
                print('      | its window says it is visible:', stage.app.ask('shown').get('value'), '- the words of the page:')
                show(stage.app.js("document.querySelector('main')?.innerText ?? null") or 'nobody answers', 40)
            print('      | its log:')
            show(stage.log() or 'empty', 30)
            print('      | what it printed:')
            show(stage.app.out.read_text(errors='replace') or 'nothing', 30)
        started = [f'{n} x {name} {what}' for (name, what), n in collections.Counter(stage.started()).items()]
        print('      | the stand-ins that were started:', started or 'none')
        if whole:
            data = png(picture)
            print(f'-----BEGIN PICTURE {LANE} {len(data)} bytes, a PNG as base64-----')
            text = base64.b64encode(data).decode()
            print(*(text[i:i + 120] for i in range(0, len(text), 120)), sep='\n')
            print('-----END PICTURE-----')
    except Exception as why:  # noqa: BLE001  (telling must never hide the NO it tells of)
        print('      | more cannot be told:', type(why).__name__, why)


# ---------------------------------------------------------------------------------------------------- the rows
def way():
    """How this machine draws the window: without the two variables where that works, as users have it. Every lane finds out by itself."""
    with Stage(f'{LANE}-way') as stage:
        try:
            App(stage, DRIVEN).first(seconds=30)
            return {}
        except Wrong as why:
            print(f'  without the two variables {why}; from here on with them')
            return SOFTWARE


def drawn(book):
    """1 says NO when the page has not said its first words within 60 s, or the screen has one colour where they stand.
    Shown once: the window is taken off the screen. The page goes on saying its words, and the screen has one colour there."""
    for row, more in (('1a', {}), ('1b', SOFTWARE)):
        book.lost = 0
        with contextlib.suppress(Enough):
            for n in range(TURNS):
                with Stage(f'{LANE}-{row}-{n:02}') as stage, book.play(), book.turn(row, stage) as said:
                    app = App(stage, DRIVEN, more=more)
                    said.append('the page said it after {:.1f} s, the screen showed it after {:.1f} s'.format(*app.first()))
                    if not n:
                        box = app.place(FIRST)[1]
                        app.ask('hide')
                        until(lambda: not stage.screen.app(), 3)
                        says, there = bool(app.says(FIRST)), colours(cut(stage.screen.take(), box))
                        book.must(row, says and there == 1, f'shown once: taken off the screen, the page still says its words: {says}; colours there: {there}')


def lay(stage):
    """The two tables: `;` between the cells, umlauts in a name and in cells, a cell with a `;` of its own in quotes."""
    for name, rows in TABLES.items():
        text = io.StringIO()
        csv.writer(text, delimiter=';').writerows(rows)
        (stage.docs / name).write_bytes(text.getvalue().encode())
    return {stage.docs / name: (stage.docs / name).read_bytes() for name in TABLES}


def read_back(stage, sources):
    """The results, read by a reader that is not ours; the sources; and nothing else in the folder."""
    wanted = sorted([p.name for p in sources] + [p.with_suffix('.tsv').name for p in sources])
    if (there := sorted(os.listdir(stage.docs))) != wanted:
        raise Wrong(f'in the folder lies {there}')
    for source, was in sources.items():
        with open(source.with_suffix('.tsv'), encoding='utf-8-sig', newline='') as result:
            if (rows := list(csv.reader(result, delimiter='\t'))) != TABLES[source.name]:
                raise Wrong(f'{source.name} reads back as {rows}')
        if source.read_bytes() != was:
            raise Wrong(f'the source {source.name} is not what it was')


def opened(stage):
    """The desktop was asked for the folder of the tables, once, and for nothing else."""
    if not until(stage.started, 10):
        raise Wrong('nobody was asked for the folder within 10 s')
    time.sleep(GRACE)
    if (asked := stage.started()) != [('files', str(stage.docs))]:
        raise Wrong(f'the desktop was asked for {asked}')


def stands(book, app, show):
    """5 says NO when the place and the size the window gives are not those of the X server, before and after a move.
    Shown once: the place of before the move does not pass for the one after it."""
    server = lambda: app.screen.app()[1:]  # noqa: E731
    window = lambda: tuple(app.ask('where').get('value') or ())  # noqa: E731
    said, truth = window(), server()
    app.screen.shift(app.screen.app()[0], *MOVED)
    until(lambda: server()[:2] == MOVED and window() == server(), 3)
    then, true_then = window(), server()
    good = said == truth and then == true_then and true_then[:2] == MOVED
    book.mark('5', good, f'the window says {said}, the X server {truth}; after the move {then} and {true_then}')
    if show:
        book.must('5', said != true_then, 'shown once: the place of before the move does not pass for the one after it')


def driven(book, stage, more, look, show):
    """2 says NO when "2 CSV files" does not come within 5 s of letting go, or the giving program hears anything but "copy".
    Shown once: let go on the bare screen beside the window, the files do not arrive and it hears "nothing".
    4 says NO when a word does not come after its press, csv misses a cell, something else lies in the folder, a source is changed, or the
    desktop is not asked once for the folder the window names. Shown once, when nothing is left to compare: a press beside "Convert more"
    does not bring the first screen, one on it does."""
    sources = lay(stage)
    with book.turn('2', stage) as said:
        app = App(stage, DRIVEN, more=more)
        said.append(f'first screen after {app.first()[1]:.1f} s')
        if look:
            stands(book, app, show)
        giver = Giver(stage, 'files', *(p.as_uri() for p in sources))
        if show:
            heard, came = giver.pull(*REST), until(lambda: app.says('2 CSV files'), 1)
            book.must('2', heard == 'nothing' and not came, f'shown once: let go beside the window it hears "{heard}", and the files arrive: {bool(came)}')
        stage.screen.jump(*REST)
        box, piece = app.still(FIRST)
        app.steps.append(('pull', box, piece))
        heard, took = app.after(lambda: giver.pull(*middle(box)), '2 CSV files', seconds=5)
        if heard != 'copy':
            raise Wrong(f'the files arrive, but the giving program hears "{heard}"')
        said.append(f'"2 CSV files" {took:.1f} s after the drop was answered, with "{heard}"')
    with book.turn('4', stage) as said:
        times = [app.after(lambda: app.press('Continue'), 'Convert to')[1]]
        if any(p.with_suffix('.tsv').exists() for p in sources):
            raise Wrong('a result lies there before the press')
        times.append(app.after(lambda: app.press('Convert'), 'Results')[1])
        named = app.js(ABOVE)
        if stage.started() or named != str(stage.docs):
            raise Wrong(f'before the press the desktop was asked for {stage.started()}, and the window names {named}')
        app.press('Open folder')
        opened(stage)
        read_back(stage, sources)
        said.append('"Convert to" after {:.2f} s, "Results" after {:.2f} s, the folder once, every cell'.format(*times))
        steps = app.steps[:]
        if show:
            _, left, top, _, high = stage.screen.app()
            stage.screen.press(left + 20, top + high - 20)
            nothing = not until(lambda: app.says(FIRST), 1)
            app.after(lambda: app.press('Convert more'), FIRST)
            book.must('4', nothing, f'shown once: a press beside "Convert more" brings nothing: {nothing}; one on it brings the first screen')
    return steps


def plain(book, stage, more, steps, look):
    """6 says NO when a picture of the driven run does not come, pixel by pixel, where it stood there; when a later picture stands there before
    the act that brings it; when the results, the sources or the folder are not right; or when somebody inside answers."""
    with book.turn('6', stage) as said:
        sources, screen = lay(stage), stage.screen
        shows = lambda step: cut(screen.take(), step[1]) == step[2]  # noqa: E731
        if shows(steps[0]):
            raise Wrong('the first picture stands on the bare screen')
        App(stage, PLAIN, more=more)
        if not (window := until(screen.app, 60)):
            raise Wrong('no window within 60 s')
        if look:
            screen.shift(window[0], *MOVED)
        giver = Giver(stage, 'files', *(p.as_uri() for p in sources))
        screen.jump(*REST)
        for n, (how, box, piece) in enumerate(steps):
            if not until(lambda: shows(steps[n]), 10 if n else 60):
                now = cut(screen.take(), box)
                apart = sum(now[i:i + 4] != piece[i:i + 4] for i in range(0, len(piece), 4))
                raise Wrong(f'step {n + 1}, a {how} at {box}: {apart} of {len(piece) // 4} pixels are not as under the driven program')
            if not n:
                screen.focus(window[0])  # at the same moment as in the driven run
            if n + 1 < len(steps) and shows(steps[n + 1]):
                raise Wrong(f'the picture of step {n + 2} stands there before step {n + 1}')
            if how == 'press':
                screen.press(*middle(box))
            elif (heard := giver.pull(*middle(box))) != 'copy':
                raise Wrong(f'the giving program hears "{heard}"')
        opened(stage)
        read_back(stage, sources)
        (stage.talk / '1.ask').write_text('1 + 1')
        time.sleep(1)
        if (spoken := sorted(os.listdir(stage.talk))) != ['1.ask']:
            raise Wrong(f'somebody inside has spoken: {spoken}')
        said.append(f'{len(steps)} pictures alike, every cell, the folder once, nobody answers')


def everyday(book):
    """Rows 2, 4, 5 and 6, and the rounds of question 10, in which 5 and the moved window are left out."""
    look, more = LANE == 'everyday', way()
    if look:
        held = {which: MARK.encode() in program(folder).read_bytes() for which, folder in (('driven', DRIVEN), ('plain', PLAIN))}
        book.must('6', held == {'driven': True, 'plain': False}, f'the name stands in the program: {held}; shown with it: the search can find it')
    for n in range(TURNS):
        began, steps = time.time(), None
        with Stage(f'{LANE}-d{n:02}') as stage, book.play():
            steps = driven(book, stage, more, look, show=look and not n)
        if steps:
            with Stage(f'{LANE}-p{n:02}') as stage, book.play():  # a path as long as the other one, so that no line breaks elsewhere
                plain(book, stage, more, steps, look)
        print(f'  turn {n} took {time.time() - began:.0f} s')


def answer(book):
    """3 says NO when the giving program hears anything but "move" though nobody in the page names an answer any more.
    Shown once: before that is planted it hears "copy"."""
    with Stage(LANE) as stage:
        source = next(iter(lay(stage)))
        app = App(stage, DRIVEN, more=way())

        def pull():
            heard, _ = app.after(lambda: giver.pull(*middle(app.still(FIRST)[0])), '1 CSV file', seconds=5)
            app.after(lambda: app.press('Cancel'), FIRST)
            return heard
        with book.play(), book.turn('3', stage, counted=False) as said:
            app.first()
            giver = Giver(stage, 'files', source.as_uri())
            heard = pull()
            said.append(f'shown once: before the planting it hears "{heard}"')
            book.must('3', heard == 'copy', 'so this row can say NO')
            app.js("Object.defineProperty(DataTransfer.prototype, 'dropEffect', { configurable: true, get: () => 'none', set: () => {} }); 1")
        for _ in range(TURNS):
            with book.play(), book.turn('3', stage) as said:
                if not (heard := pull()).startswith('move'):
                    raise Wrong(f'with the answer planted away it hears "{heard}"')
                said.append(f'with the answer planted away it hears "{heard}"')


def bus(book):
    """7 says NO when the bus has started anybody, when the first screen takes two seconds longer than on the ordinary bus of this machine, or
    when a second start does not end with 0, does not bring its file into the window or stays beside the first.
    Shown once: the ordinary bus wakes others for the app."""
    more, woken, ordinary = way(), set(), []
    for n in range(3):
        with Stage(f'{LANE}-o{n}', services=True) as stage:
            try:
                ordinary.append(App(stage, DRIVEN, more=more).first(meanwhile=lambda: woken.update(stage.services()))[1])
                until(lambda: woken.update(stage.services()), 1)
            except Wrong as why:
                print(f'      on the ordinary bus {why}')
    times = ', '.join(f'{t:.1f}' for t in ordinary)
    book.must('7', woken and ordinary, f'shown once: on the ordinary bus the app wakes {sorted(woken) or "nobody"}; first screen after {times} s')
    for n in range(TURNS):
        with Stage(f'{LANE}-n{n:02}') as stage, book.play(), book.turn('7', stage) as said:
            others, file = set(), next(iter(lay(stage)))
            app = App(stage, DRIVEN, more=more)
            _, took = app.first(meanwhile=lambda: others.update(stage.services()))

            def again():
                end = subprocess.run([app.program, file], env=app.env, cwd=stage.home, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, timeout=30).returncode
                if end:
                    raise Wrong(f'the second start ended with {end}')
            _, came = app.after(again, '1 CSV file')
            until(lambda: others.update(stage.services()), 1)
            if others or app.running() != 1 or took > max(ordinary, default=0) + 2:
                raise Wrong(f'the bus woke {sorted(others) or "nobody"}, {app.running()} of the app run, first screen after {took:.1f} s')
            said.append(f'nobody woken, first screen after {took:.1f} s, the file of the second start after {came:.1f} s, one process')


class Server:
    """A small server on this machine that counts who comes."""

    def __init__(self):
        self.came = came = []

        class Page(http.server.BaseHTTPRequestHandler):
            def setup(self):
                came.append(time.time())
                super().setup()

            def do_GET(self):
                self.send_response(200)
                self.end_headers()
                self.wfile.write(b'<h2>The page of a stranger</h2>')

            def log_message(self, *_):
                pass

        server = http.server.ThreadingHTTPServer(('127.0.0.1', 0), Page)
        threading.Thread(target=server.serve_forever, daemon=True).start()
        self.address = f'http://127.0.0.1:{server.server_port}/'


def long_table(path, lines):
    """Numbered lines of twenty cells, nineteen of them in quotes, which take the core the longest (as in the run of P4.107)."""
    ends = [''.join(f',"é ""{n * k % 100}"""' for k in range(1, 20)) + '\n' for n in range(1000)]
    path.parent.mkdir(parents=True, exist_ok=True)
    with open(path, 'w', encoding='utf-8') as out:
        out.writelines(f'{n}{ends[n % 1000]}' for n in range(lines))
    return path


def long(book):
    """8 says NO when the window says anything but "Converting" at the end of the look at a web link that was let go right after "Convert", or
    when the link leads the window away. The look is the pull and the grace. The table is as long as this machine needs it: it grows until the
    run lasts half as long again as the look. Shown once: with a table of two lines the run is over before the look is."""
    more, server = way(), Server()

    def once(stage, table):
        file = stage.docs / 'Long.csv'
        os.link(table, file)
        app = App(stage, DRIVEN, file, more=more)
        app.first('1 CSV file')
        giver = Giver(stage, 'link', server.address)
        app.js("window.__mark = 'set by the probe'; 1")
        app.after(lambda: app.press('Continue'), 'Convert to')
        app.after(lambda: app.press('Convert'), 'Converting', 'Results')
        _, left, top, wide, high = stage.screen.app()
        began = time.time()
        heard = giver.pull(left + wide // 2, top + high - 40)
        time.sleep(GRACE)
        mark, heading = app.js('[window.__mark ?? null, document.querySelector("main h2")?.textContent ?? null]') or (None, None)
        looked = time.time() - began
        if mark is None or server.came:
            raise Wrong(f'the link led the window away: mark {mark}, heading {heading}, the server was asked {len(server.came)} times')
        ran = until(lambda: app.says('Results'), 90) and time.time() - began
        file.with_suffix('.tsv').unlink(missing_ok=True)  # as large as the table
        file.unlink()
        if not ran:
            raise Wrong('no "Results" within 90 s of the look')
        return heading, ran > 1.5 * looked, f'the link hears "{heard}", the look takes {looked:.1f} s, the run {ran:.1f} s from there'

    for lines in (2, 2_000_000, 4_000_000, 8_000_000):
        began, heading, enough = time.time(), 'nothing, it broke off', False
        table = long_table(ROOT / f'tables/{lines}.csv', lines)
        size, free = table.stat().st_size / 1e6, shutil.disk_usage(ROOT).free / 1e9
        print(f'      a table of {lines} lines, {size:.0f} MB, laid in {time.time() - began:.0f} s; {free:.0f} GB are free on the disk')
        with Stage(f'{LANE}-with-{lines}') as stage, book.play(), book.turn('8', stage, counted=False) as said:
            heading, enough, told = once(stage, table)
            said.append(f'{told}; after the look the window says "{heading}"')
        if lines == 2:
            book.must('8', heading == 'Results', f'shown once: with two lines the window says "{heading}" after the look')
        elif enough:
            break
        table.unlink()
    else:
        raise Wrong('not even the longest table keeps this machine busy for as long as the look and half of it')
    print(f'      the length for (b): {lines} lines')
    for n in range(TURNS):
        with Stage(f'{LANE}-{n:02}') as stage, book.play(), book.turn('8', stage) as said:
            heading, _, told = once(stage, table)
            if heading != 'Converting':
                raise Wrong(f'the window says "{heading}" after the look: {told}')
            said.append(told)


def threads(pid):
    """What the threads of the app wait for, the most common first."""
    seen = collections.Counter()
    for task in pathlib.Path(f'/proc/{pid}/task').iterdir():
        words = []
        for what in ('comm', 'wchan', 'syscall'):
            try:
                words.append((task / what).read_text().split(' ')[0].strip() or '-')
            except OSError as why:
                words.append(type(why).__name__)
        seen[' '.join(words) + (' (the main thread)' if task.name == str(pid) else '')] += 1
    return [f'{n:4} x {what}' for what, n in seen.most_common(12)]


def burst(book):
    """9 says NO when the window has not answered within 8 s after sixty presses on "Open folder" that had waited for a silent drive went on at
    once, or when fewer than sixty folders came. Every turn shows the NO: while the drive is silent no folder comes, though it was pressed.
    Beside it the same calls without the app (probe-spawn.c), only measured: if they stand still as well, it is not the app."""
    presses, share, more = 60, ROOT / 'rows' / f'{LANE}-share', way()
    share.mkdir(parents=True)
    drive = ROOT / 'rows' / f'{LANE}-drive'
    drive.write_bytes(bytes(8192))
    with open(drive, 'r+b') as file:
        state = mmap.mmap(file.fileno(), 8192)
    state[12:4012] = os.fsencode(share).ljust(4000, b'\0')
    silent = lambda yes: state.__setitem__(slice(0, 4), struct.pack('<i', yes))  # noqa: E731
    waiting = lambda: struct.unpack('<i', state[4:8])[0]  # noqa: E731
    for n in range(book.owed['9']):
        with Stage(f'{LANE}-{n:02}') as stage, book.play(), book.turn('9', stage) as said:
            file = share / f'{n}/a.csv'
            file.parent.mkdir()
            file.write_text(f'Name;Sum\nMiller;{n}.50\n')
            stage.stand_in('xdg-open')  # the launcher itself, so that sixty of them cost little
            path = f'{stage.folder / "programs"}:{stage.env["PATH"]}'
            app = App(stage, DRIVEN, file, more=more | {'LD_PRELOAD': str(TOOLS / 'drive.so'), 'DRIVE': str(drive), 'PATH': path})
            app.first('1 CSV file')
            app.after(lambda: app.press('Continue'), 'Convert to')
            app.after(lambda: app.press('Convert'), 'Results')
            place = middle(app.still('Open folder')[0])
            silent(True)
            try:
                stage.screen.drum(*place, presses)
                until(lambda: waiting() >= presses, 15)
                held, early = waiting(), len(stage.started())
            finally:
                silent(False)
            began = time.time()
            until(lambda: len(stage.started()) >= presses, 15)
            came, took = len(stage.started()), time.time() - began
            began = time.time()
            lives = until(lambda: app.js('1 + 1', 2) == 2, 8)
            if not lives or held < presses or early or came != presses:
                print(*(f'      {line}' for line in threads(app.process.pid)), sep='\n')
                raise Wrong(f'{held} presses waited, {early} folders came meanwhile and {came} in the end; the window answers: {bool(lives)}')
            said.append(f'{held} waited, none came meanwhile, all {came} within {took:.1f} s after it, the window answers after {time.time() - began:.2f} s')
    for _ in range(3):
        try:
            done = subprocess.run([TOOLS / 'spawn', str(presses), str(presses), '/bin/true'], capture_output=True, text=True, timeout=60)
            print('      measured, the same calls without the app:', done.stdout.strip() or f'it ended with {done.returncode}')
        except subprocess.TimeoutExpired:
            print('      measured, the same calls without the app: NOT DONE within 60 s')


# ---------------------------------------------------------------------------------------------------- lanes side by side, and the answers
LANES = {
    'everyday': (everyday, dict.fromkeys(('2', '4', '5', '6'), TURNS)),
    'drawn': (drawn, {'1a': TURNS, '1b': TURNS}),
    'bus': (bus, {'7': TURNS}),
    'answer': (answer, {'3': TURNS}),
    'long': (long, {'8': TURNS}),
    'burst': (burst, {'9': 25 if TURNS == 10 else TURNS}),
    **{f'rounds-{name}': (everyday, dict.fromkeys(('2', '4', '6'), TURNS)) for name in 'abc'},
}


def lane():
    play, owed = LANES[LANE]
    book = Book(owed)
    try:
        play(book)
    except Enough:
        print('  three plays ended in a NO, the rest of this lane is left out')
    except Exception:  # noqa: BLE001  (its rows are short of turns then, and so a NO)
        traceback.print_exc(file=sys.stdout)
    book.close()


def side_by_side(waves):
    """Plays the lanes, at most three at once, each in a process of its own; what a lane says comes out in one piece. What its rows saw."""
    began, results = time.time(), []
    for lanes in waves:
        waiting, running = list(lanes), {}
        while waiting or running:
            late = time.time() > began + MINUTES * 60
            if late and waiting:
                print(f'\n######## OUT OF TIME, not played: {waiting}')
                waiting = []
            while waiting and len(running) < 3:
                name = waiting.pop(0)
                out = open(ROOT / f'{name}.out', 'w+b')  # noqa: SIM115
                command = [sys.executable, '-P', str(HERE / 'probe-app-run.py'), 'lane', name]
                running[name] = subprocess.Popen(command, stdout=out, stderr=out, start_new_session=True), out, time.time()
            for name, (process, out, since) in list(running.items()):
                if process.poll() is None and not late:
                    continue
                how = f'ended with {process.returncode}' if process.returncode is not None else 'OUT OF TIME, stopped'
                with contextlib.suppress(ProcessLookupError):
                    os.killpg(process.pid, signal.SIGKILL)  # what the lane may have left behind as well
                process.wait()
                del running[name]
                out.seek(0)
                lines = out.read().decode(errors='backslashreplace').splitlines()
                out.close()
                print(f'\n######## {name}: {time.time() - since:.0f} s, {how}', *(line for line in lines if not line.startswith('@@ ')), sep='\n')
                results += [json.loads(line[3:]) for line in lines if line.startswith('@@ ')]
            time.sleep(0.1)
    print(f'\nall lanes: {time.time() - began:.0f} s')
    return results


def overview(rows, results):
    """The answers, one line each. Which rows say YES."""
    yes = {}
    print()
    for row in rows:
        seen = [r for r in results if r['row'] == row]
        good, of = sum(r['good'] for r in seen), sum(r['of'] for r in seen)
        failed = next((r['failed'] for r in seen if r['failed']), None if seen else 'its lane said nothing')
        yes[row] = bool(of) and good == of and not failed
        print(f'{"YES" if yes[row] else "NO "}  {row:2}  {good:2} of {of:2}  {QUESTIONS[row]}' + (f'  <- {failed}' if failed else ''))
    return yes


def machine():
    """What this machine is, for whoever compares two runs."""
    cpu, memory = pathlib.Path('/proc/cpuinfo').read_text(), pathlib.Path('/proc/meminfo').read_text()
    print(platform.platform(), *re.findall(r'model name\s*: (.*)', cpu)[:1], f'{os.cpu_count()} cores', *re.findall(r'MemTotal:\s*(.*)', memory), sep=' | ')
    names = ['libwebkit2gtk-4.1-0', 'libgtk-3-0t64', 'xvfb', 'dbus-daemon', 'xdg-utils', 'xdg-desktop-portal*', 'fonts-*']
    said = subprocess.run(['dpkg-query', '-W', '-f', '${Package} ${Version}\n', *names], capture_output=True, text=True).stdout
    print(*(line for line in said.splitlines() if ' ' in line.strip()), sep=' | ')
    print(f'{TURNS} turns a row, {MINUTES:g} minutes for all of them')


def look():
    machine()
    yes = overview(QUESTIONS, side_by_side([['everyday', 'drawn', 'bus', 'answer'], ['burst'], ['long']]))
    first = (yes['1a'] or yes['1b']) and yes['2'] and yes['4']
    print(f'\nFor the first half of P4.106 this machine says {"YES" if first else "NO"} (1, 2 and 4). Question 10 stands in the other ten jobs.')
    sys.exit(0 if all(yes.values()) else 1)


def rounds(number):
    machine()
    results = side_by_side([['rounds-a', 'rounds-b', 'rounds-c']])
    yes = overview(('2', '4', '6'), results)
    whole = sum(r['good'] for r in results if r['row'] == '6')  # the last row of a round: it is played when the ones before it are good
    said = 'YES' if all(yes.values()) else 'NO '
    print(f'\n{said}  10  on machine {number}: {whole} of {3 * TURNS} rounds are green, from the first screen to the folder of the plain program')
    sys.exit(0 if all(yes.values()) else 1)


# ---------------------------------------------------------------------------------------------------- the two programs
def tools():
    """The three small C programs: the one that gives files, the drive that can fall silent, and the calls without the app."""
    TOOLS.mkdir(parents=True)
    gtk = subprocess.run(['pkg-config', '--cflags', '--libs', 'gtk+-3.0'], capture_output=True, text=True, check=True).stdout.split()
    for out, name, *flags in (('giver', 'giver', *gtk), ('drive.so', 'drive', '-shared', '-fPIC', '-ldl'), ('spawn', 'spawn', '-pthread')):
        subprocess.run(['cc', '-O1', '-Wall', '-o', TOOLS / out, HERE / f'probe-{name}.c', *flags], check=True)


def build():
    """First the program users get, with nothing laid in. Then the same tree with the half inside, and the tree is what it was."""
    def made(what, *command):
        began = time.time()
        subprocess.run(command, cwd=TREE, check=True)
        print(f'######## {what}: {time.time() - began:.0f} s')

    def keep(folder):
        """The program and the files beside it. Under a folder `target` and with cargo's own mark Tauri looks for the files of the app there."""
        folder.mkdir(parents=True)
        for p in (TREE / 'target/release').iterdir():
            if p.is_file() and p.suffix not in ('.d', '.rlib'):
                shutil.copy2(p, folder)
        print(f'######## kept in {folder}: {sorted(p.name for p in folder.iterdir())}, {program(folder).stat().st_size / 1e6:.1f} MB')

    made('the window', 'pnpm', 'build')
    made('the program users get', 'pnpm', 'tauri', 'build', '--no-bundle')
    keep(PLAIN)
    source, inside = TREE / 'src-tauri/src/lib.rs', TREE / 'src-tauri/src/probe_inside.rs'
    was = source.read_text(encoding='utf-8')
    if was.count(ANCHOR) != 1:
        sys.exit(f'the half inside does not find its place: {ANCHOR} stands {was.count(ANCHOR)} times in lib.rs')
    try:
        source.write_text(was.replace(ANCHOR, '.plugin(crate::probe_inside::init())\n        ' + ANCHOR) + '\nmod probe_inside;\n', encoding='utf-8')
        shutil.copy(HERE / 'probe-inside.rs', inside)
        made('the same with the half inside', 'pnpm', 'tauri', 'build', '--no-bundle')
    finally:
        source.write_text(was, encoding='utf-8')
        inside.unlink(missing_ok=True)
    keep(DRIVEN)
    tools()
    print('######## the tree afterwards:', subprocess.run(['git', 'status', '--short'], cwd=TREE, capture_output=True, text=True, check=True).stdout or 'as it was')


if __name__ == '__main__':
    what = sys.argv[1] if len(sys.argv) > 1 else ''
    if what in ('build', 'look', 'lane'):
        {'build': build, 'look': look, 'lane': lane}[what]()
    elif what.isdigit():
        rounds(int(what))
    else:
        sys.exit(__doc__)
