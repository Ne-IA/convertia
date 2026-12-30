"""The probe of P4.119, on a branch that never lands: does the built app come up with the own-page rule on this system, does its
window stay when its own page tries to leave, for a path of its own address as well, and does the page take what is dropped on it?
It starts the app twice, once with the rule and once with every no of the rule overruled, and prints what it saw as text. The
driver inside the app is src-tauri/src/probe.rs.

Exit 0 only when the window stood on a screen with its first screen and stayed there with the rule, and left without it. A
system that shows no window at all is red and says so. Usage: python3 -P .github/probe-own-page.py target/release
"""
import collections
import http.server
import json
import os
import pathlib
import platform
import re
import struct
import subprocess
import sys
import tempfile
import threading
import time

if sys.platform == 'linux' and 'DISPLAY' not in os.environ:  # a runner has no screen: once more, under a virtual one
    os.execvp('xvfb-run', ['xvfb-run', '-a', '-s', '-screen 0 1280x860x24', 'dbus-run-session', '--', sys.executable, '-P', *sys.argv])
sys.stdout.reconfigure(encoding='utf-8', errors='backslashreplace')  # Windows gives a pipe an older encoding

FIRST_SCREEN, MARK, DRAG, wrong = 'Drop files here', 'set by the probe', ['dragenter', 'dragover', 'drop'], []


def check(what, holds, instead=''):
    print(f'{"ok   " if holds else "WRONG"} {what}{"" if holds or not instead else f": {instead}"}')
    if not holds:
        wrong.append(what)


def program(folder):
    """The app itself: not the image worker, nor what cargo lays beside it."""
    found = [p for p in pathlib.Path(folder).iterdir() if p.is_file() and p.suffix in ('', '.exe')
             and p.name.startswith('convertia') and 'imgworker' not in p.name]
    if len(found) != 1:
        sys.exit(f'which of these is the app? {[p.name for p in found]}')
    return found[0]


def subsystem(app):
    """What the header of a Windows program says about its window (PE: the word 68 bytes into the optional header)."""
    head = app.read_bytes()[:4096]
    kind = struct.unpack_from('<H', head, struct.unpack_from('<I', head, 0x3C)[0] + 24 + 68)[0]
    return {2: '2, a window', 3: '3, a console: one opens beside the window'}.get(kind, str(kind))


def without_numbers(address):
    return re.sub(r'/leave/\d+', '/leave/…', address)


class Start:
    """One start of the app: what its driver wrote down and what the server was asked."""

    def __init__(self, app, rule):
        self.asked = asked = []

        class Web(http.server.BaseHTTPRequestHandler):
            def do_GET(self):
                asked.append(self.path)
                body = b'<!doctype html><title>stranger</title><main>A page of a stranger</main>'
                self.send_response(200)
                self.send_header('Content-Type', 'text/html')
                self.send_header('Content-Length', str(len(body)))
                self.end_headers()
                self.wfile.write(body)

            def log_message(self, *_):
                pass

        server = http.server.ThreadingHTTPServer(('127.0.0.1', 0), Web)
        threading.Thread(target=server.serve_forever, daemon=True).start()
        folder, port = pathlib.Path(tempfile.mkdtemp()), server.server_port
        ways = [('one try for its own script', ['document.scripts[0].src']),  # every address as the page would write it
                ('one try for /index.html', ["'/index.html'"]),
                ('one try for /a.csv', ["'/a.csv'"]),
                ('fifty tries to reach the server', [f"'http://127.0.0.1:{port}/leave/{n}'" for n in range(50)]),
                ('one try on another port', [f"'http://tauri.localhost:{port}/another-port'"]),
                ('one try with a data address', ["'data:text/html,<main>A page in an address</main>'"])]
        env = dict(os.environ, PROBE_OUT=str(folder / 'said'), PROBE_RULE=rule, PROBE_FIRST_SCREEN=FIRST_SCREEN, PROBE_WAYS=json.dumps(ways))
        if sys.platform == 'linux':
            env.update(LIBGL_ALWAYS_SOFTWARE='1', WEBKIT_DISABLE_DMABUF_RENDERER='1')
        began = time.time()
        with open(folder / 'printed', 'wb') as printed:
            try:
                self.end = f'ended with {subprocess.run([str(app)], env=env, stdout=printed, stderr=printed, timeout=180).returncode}'
            except subprocess.TimeoutExpired:
                self.end = 'was stopped after 180 s'
        server.shutdown()
        said = [json.loads(line) for line in (folder / 'said').read_text(encoding='utf-8').splitlines()] if (folder / 'said').exists() else []
        self.looks = [line for line in said if 'look' in line]
        self.whole = len(self.looks) == len(ways) + 2  # the start and the reload besides
        self.refused = {line['asked'] for line in said if 'asked' in line and not line['yes']}
        own = sorted({str(line['own']) for line in said if 'asked' in line})
        first = self.looks[0] if self.looks else {'seen': 'the driver in the app said nothing', 'time': None, 'visible': None, 'screen': None}
        self.up, self.home = self.stands(first), first['seen'][0]
        self.screen = f'visible: {first["visible"]}, screen: {first["screen"]}'
        self.on_screen = first['visible'] is True and first['screen'] is not None

        print(f'\n--- the rule is {rule}')
        print(f'the first screen stood there {first["time"] - began:.1f} s after the start; {self.screen}' if self.up else f'NO FIRST SCREEN: {first["seen"]}; {self.screen}')
        print('the own address as the core sees it:', ', '.join(own) or 'the rule was never asked')
        since = collections.Counter()
        for line in said:
            if 'asked' in line:
                since[line['yes'], without_numbers(line['asked'])] += 1
                continue
            print(f'  {line["look"]}')
            for (yes, address), times in since.items():
                print(f'    asked {times:2} x, the rule says {"yes" if yes else "no "}  {address}')
            print(f'    then the window shows {line["seen"]}')
            since.clear()
        print(f'the server was asked {len(asked)} times {dict(collections.Counter(map(without_numbers, asked)))}; the app {self.end}')
        if not self.up:
            print('what the app printed:\n' + (folder / 'printed').read_text(encoding='utf-8', errors='replace')[-2000:])

    @staticmethod
    def stands(look):
        return isinstance(look['seen'], list) and FIRST_SCREEN in look['seen'][2]

    def stays(self, look):
        return self.stands(look) and look['seen'][0] == self.home and look['seen'][1] == MARK


app = program(sys.argv[1])
print(f'{platform.platform()}, the app is {app.name}')
if sys.platform == 'win32':
    print('the subsystem in the header of the program:', subsystem(app))
kept, free = Start(app, 'kept'), Start(app, 'overruled')
print()
if not (kept.up or free.up):
    print('NO WINDOW ON THIS SYSTEM: the app shows its first screen neither with the rule nor without it, so this says nothing about the rule')
check('with the rule the window comes up with its first screen', kept.up, 'EMPTY' if free.up else 'no window at all')
check('the window stands on a screen', kept.on_screen and free.on_screen, f'with the rule {kept.screen}, without it {free.screen}')
if kept.up:
    check('it stays there after every try to leave', kept.whole and all(map(kept.stays, kept.looks[1:-1])))
    paths = sorted(address for address in kept.refused if address.startswith(kept.home))
    check('the rule was asked for three paths of its own address and said no', len(paths) == 3, str(paths))
    check('a reload of its own page is allowed', kept.whole and kept.stands(kept.looks[-1]) and kept.looks[-1]['seen'][1] is None)
    check('the page takes what is dropped on it, at the start and after the reload', all(look['seen'][3:] == [DRAG] for look in (kept.looks[0], kept.looks[-1])))
    if sys.platform == 'win32':  # WebView2 sends its GET before it hears the no: measured here, not judged
        print(f'      measured: with the rule the server was asked {len(kept.asked)} times')
    else:
        check('the server was asked nothing', not kept.asked, f'{len(kept.asked)} times')
if free.up:
    at = [look['seen'][0] for look in free.looks]
    check('without the rule the window goes to /index.html and to the server, so this probe can see it',
          free.whole and at[2] == free.home + 'index.html' and at[4].startswith('http://127.0.0.1:') and bool(free.asked), str(at))
    check('the page of a stranger takes nothing that is dropped, so this probe can see that too', free.whole and free.looks[4]['seen'][3:] == [[]])
print(f'\n{platform.system()}: ' + ('RED, this does not hold: ' + '; '.join(wrong) if wrong else 'every point holds'))
sys.exit(1 if wrong else 0)
