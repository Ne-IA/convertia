"""The probe of P4.108, on a branch that never lands: what does "Open folder" of the built app bring to the screen on this system,
and what does it start? The driver inside the app is src-tauri/src/probe.rs.

Every row is a start of the app of its own. It converts one file, then this script changes the disk, then the button is pressed.
A harmless program lies in wait; it only writes down that it was started. A row marked P is first played with the call of before,
the bare folder with nothing looked up, and has to start the program there: else this probe could not see a start, or that danger
does not exist on this system.

Exit 0 only when every judged row holds; what is only measured says so. One row that fails does not end the others.
Usage: python3 -P .github/probe-open-folder.py target/release [quick|fresh|again|box|aside]   (the rows of the second probe, the third, the fourth, the fifth or the sixth)
"""
import base64
import json
import os
import pathlib
import platform
import re
import shutil
import signal
import subprocess
import sys
import time
import unicodedata

if sys.platform == 'linux' and 'DISPLAY' not in os.environ:  # a runner has no screen: once more, under a virtual one
    os.execvp('xvfb-run', ['xvfb-run', '-a', '-s', '-screen 0 1280x860x24', 'dbus-run-session', '--', sys.executable, '-P', *sys.argv])
sys.stdout.reconfigure(encoding='utf-8', errors='backslashreplace', line_buffering=True)  # Windows gives a pipe an older encoding

HOME = pathlib.Path.home() / 'probe'  # not in the temporary folder: what lies there is saved to Downloads (§2.7.2)
STARTED = HOME / 'STARTED'
DESKTOP, VOLUMES = pathlib.Path.home() / 'Desktop', pathlib.Path('/Volumes')
WINDOWS, MAC = sys.platform == 'win32', sys.platform == 'darwin'
HARMLESS = """use std::io::Write;
fn main() {
    let me = std::env::current_exe().map(|me| me.display().to_string()).unwrap_or_default();
    let mut out = std::fs::OpenOptions::new().create(true).append(true).open(env!("PROBE_STARTED")).unwrap();
    writeln!(out, "{me}").unwrap();
}
"""
wrong, measured, left_out = [], [], []


def plain(path):
    """One spelling of a path, to compare: composed umlauts, no slash at its end; on Windows no matter of capitals."""
    text = unicodedata.normalize('NFC', str(path)).rstrip('/\\')
    return text.lower() if WINDOWS else text


def program(folder):
    """The app itself: not the image worker, nor what cargo lays beside it."""
    found = [p for p in pathlib.Path(folder).iterdir() if p.is_file() and p.suffix in ('', '.exe')
             and p.name.startswith('convertia') and 'imgworker' not in p.name]
    if len(found) != 1:
        sys.exit(f'which of these is the app? {[p.name for p in found]}')
    return found[0]


def run(*command, text='', seconds=40):
    """What a program says, or what kept it from saying it."""
    try:
        done = subprocess.run(command, input=text, capture_output=True, encoding='utf-8', errors='replace', timeout=seconds)
    except (OSError, subprocess.TimeoutExpired) as error:
        return '', f'{type(error).__name__}: {error}'
    return done.stdout.lstrip('\ufeff'), done.stderr.strip() if done.returncode else ''


# ---------------------------------------------------------------------------------------------------- what stands on the screen
class Screen:
    """The windows of the file manager, [(folder, [what is marked in it])], and the message boxes of the app."""
    program = ''

    def stop(self):
        """Stops the file manager, so that it answers nobody. Gives what go_on needs."""
        found = [int(n) for n in run('pgrep', '-x', self.program)[0].split()]
        for number in found:
            os.kill(number, signal.SIGSTOP)
        print(f'      {self.program} is stopped:', found or 'NOT FOUND')
        return found

    def go_on(self, found):
        for number in found:
            os.kill(number, signal.SIGCONT)

    def front(self):
        pass

    def windows(self):
        return []

    def boxes(self, pid):
        return []

    def clear(self):
        pass


class Explorer(Screen):
    LIST = """[Console]::OutputEncoding = [Text.Encoding]::UTF8
$all = @()
foreach ($w in (New-Object -ComObject Shell.Application).Windows()) {
  try { $all += [pscustomobject]@{ folder = [string]$w.Document.Folder.Self.Path; marked = @($w.Document.SelectedItems() | ForEach-Object { [string]$_.Path }) } } catch {}
}
ConvertTo-Json -Compress -Depth 4 -InputObject @($all)"""
    CLOSE = "foreach ($w in @((New-Object -ComObject Shell.Application).Windows())) { try { $w.Quit() } catch {} }"
    TEXT = """[Console]::OutputEncoding = [Text.Encoding]::UTF8
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
$box = [System.Windows.Automation.AutomationElement]::FromHandle([IntPtr]NUMBER)
$box.FindAll([System.Windows.Automation.TreeScope]::Descendants, [System.Windows.Automation.Condition]::TrueCondition) | ForEach-Object { $_.Current.Name }"""

    def __init__(self):
        import ctypes
        from ctypes import wintypes
        self.c, self.u = ctypes, ctypes.WinDLL('user32', use_last_error=True)
        self.each = ctypes.WINFUNCTYPE(wintypes.BOOL, wintypes.HWND, wintypes.LPARAM)
        self.u.EnumWindows.argtypes = [self.each, wintypes.LPARAM]
        self.u.GetWindowThreadProcessId.argtypes = [wintypes.HWND, ctypes.POINTER(wintypes.DWORD)]
        self.u.GetClassNameW.argtypes = self.u.GetWindowTextW.argtypes = [wintypes.HWND, wintypes.LPWSTR, ctypes.c_int]
        self.u.IsWindowVisible.argtypes = [wintypes.HWND]
        self.u.PostMessageW.argtypes = [wintypes.HWND, wintypes.UINT, wintypes.WPARAM, wintypes.LPARAM]
        self.dword = wintypes.DWORD

    @staticmethod
    def shell(script, seconds=40):
        return run('powershell', '-NoProfile', '-NonInteractive', '-Command', script, seconds=seconds)

    def windows(self):
        said, bad = self.shell(self.LIST)
        try:
            found = json.loads(said or '[]')
        except ValueError:
            found, bad = [], bad or said[:200]
        if bad:
            print('      the list of the Explorer windows:', bad)
        return [(w['folder'], w['marked'] or []) for w in (found if isinstance(found, list) else [found])]

    def boxes(self, pid):
        found = []

        def look(number, _):
            owner, name, title = self.dword(), self.c.create_unicode_buffer(64), self.c.create_unicode_buffer(300)
            self.u.GetWindowThreadProcessId(number, self.c.byref(owner))
            self.u.GetClassNameW(number, name, 64)
            if owner.value == pid and name.value == '#32770' and self.u.IsWindowVisible(number):
                self.u.GetWindowTextW(number, title, 300)
                found.append((number, title.value))
            return True

        self.u.EnumWindows(self.each(look), 0)
        out = []
        for number, title in found:
            said, bad = self.shell(self.TEXT.replace('NUMBER', str(number)))
            out.append(' | '.join([title, *dict.fromkeys(line.strip() for line in said.splitlines() if line.strip()), *([bad[:200]] if bad else [])]))
            # The call of the app waits for the box: close it as a message box and as a task dialog (WM_CLOSE, WM_COMMAND and
            # TDM_CLICK_BUTTON with IDOK)
            for message, button in ((0x0010, 0), (0x0111, 1), (0x0466, 1)):
                self.u.PostMessageW(number, message, button, 0)
        return out

    def clear(self):
        self.shell(self.CLOSE)


class Finder(Screen):
    program = 'Finder'
    LIST = """set said to ""
set theTab to character id 9
set theLine to character id 10
tell application "Finder"
  repeat with w in (get Finder windows)
    try
      set said to said & "window" & theTab & (POSIX path of ((target of w) as alias)) & theLine
    on error e
      set said to said & "window" & theTab & "? " & e & theLine
    end try
  end repeat
  repeat with i in (get selection)
    set said to said & "marked" & theTab & (POSIX path of (i as alias)) & theLine
  end repeat
end tell
said"""

    silent = False

    def ask(self, script):
        if self.silent:
            return ''
        said, bad = run('osascript', '-', text=script, seconds=30)
        if bad:
            print('      Finder does not answer:', bad)
            self.silent = 'Timeout' in bad or '-1743' in bad  # nobody allows it here (errAEEventNotPermitted): do not ask again
        return said

    def windows(self):
        said = self.ask(self.LIST)
        rows = [line.split('\t', 1) for line in said.splitlines() if '\t' in line]
        marked = [path for kind, path in rows if kind == 'marked']
        return [(path, [m for m in marked if plain(os.path.dirname(m.rstrip('/'))) == plain(path)]) for kind, path in rows if kind == 'window']

    def clear(self):
        self.ask('tell application "Finder" to close every window')

    def front(self):
        self.ask('tell application "Finder" to activate')


class Thunar(Screen):
    """On Linux a real file manager is asked by the titles of its windows, which end with its name."""
    program = 'thunar'

    def windows(self):
        tree, _ = run('xwininfo', '-root', '-tree')
        titles = [line.split('"')[1] for line in tree.splitlines() if '("thunar" "Thunar")' in line]
        return [(title.rsplit(' - ', 1)[0], []) for title in titles if ' - ' in title]

    def clear(self):
        run('thunar', '--quit')
        subprocess.Popen(['thunar', '--daemon'], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        time.sleep(3)


# ---------------------------------------------------------------------------------------------------- one start of the app
def started():
    return STARTED.read_text(encoding='utf-8', errors='replace').splitlines() if STARTED.exists() else []


class Play:
    """One start of the app with one file, up to what came after the press."""

    def __init__(self, base, call, given, change, waits_for, seconds, swap, times, button):
        base.mkdir(parents=True, exist_ok=True)
        out, go, end = base / 'said', base / 'go', base / 'end'
        STARTED.unlink(missing_ok=True)
        screen.clear()
        env = dict(os.environ, PROBE_CALL=call, PROBE_OUT=str(out), PROBE_GO=str(go), PROBE_END=str(end), PROBE_TIMES=str(times), PROBE_BUTTON=button,
                   PROBE_SWAP=str(base / 'swapped') if swap else '')
        if not (WINDOWS or MAC):
            env.update(LIBGL_ALWAYS_SOFTWARE='1', WEBKIT_DISABLE_DMABUF_RENDERER='1')
        self.started, self.windows, self.boxes, self.said, self.answers = [], [], [], {}, 0
        with open(base / 'printed', 'wb') as printed:
            files = given()
            process = subprocess.Popen([str(app), *map(str, files if isinstance(files, list) else [files])], env=env, stdout=printed, stderr=printed, cwd=str(HOME))
            try:
                self.until(out, lambda said: 'above' in said or 'stuck' in said or process.poll() is not None, 200)
                if 'above' not in self.said:
                    raise RuntimeError(f'the app did not get to a result: {self.said}; it ended with {process.poll()}')
                change()
                go.touch()
                if swap:
                    self.until(out, lambda said: 'call' in said or 'told' in said, 60)
                    if 'call' not in self.said:
                        raise RuntimeError(f'the call never came, so nothing could be swapped before it: {self.said}')
                    swap()
                    (base / 'swapped').touch()
                began, enough = time.time(), None
                while time.time() - began < seconds and (enough is None or time.time() - enough < 6):
                    self.read(out)
                    self.started, self.windows = started(), screen.windows()
                    self.boxes += [box for box in screen.boxes(process.pid) if box not in self.boxes]
                    if enough is None and 'pressed' in self.said and waits_for(self):
                        enough = time.time()  # what else comes gets six seconds more
                    time.sleep(0.3)
                self.seconds = (enough or time.time()) - began
                self.read(out)
            finally:
                end.touch()
                try:
                    process.wait(10)
                except subprocess.TimeoutExpired:
                    process.kill()
        self.started = started()

    def read(self, out):
        """Every object of the driver laid over the ones before it."""
        self.answers = 0
        for line in out.read_text(encoding='utf-8').splitlines() if out.exists() else []:
            try:
                said = json.loads(line)
            except ValueError:  # half a line, the other half comes in a moment
                continue
            self.said.update(said)
            self.answers += 'answer' in said

    def until(self, out, there, seconds):
        end = time.time() + seconds
        while time.time() < end:
            self.read(out)
            if there(self.said):
                return
            time.sleep(0.1)

    def shows(self, folder, marked=None):
        if not (WINDOWS or MAC):
            return [w for w, _ in self.windows] == [folder.name]
        if [plain(w) for w, _ in self.windows] != [plain(folder)]:
            return False
        return marked is None or [plain(m) for m in self.windows[0][1]] == [plain(marked)]


def play(row, call, given, change, holds, waits_for=None, seconds=12, judged=True, swap=None, times=1, button='Open folder'):
    """Plays one row, says what came of it, and whether it is as it has to be. given: lays the file for the app (or several) and names it; change:
    what happens on the disk between the result and the press; swap: what happens there between the look of the core and its call; times:
    how often the button is pressed; button: the name on it; holds: what has to be true of a Play."""
    print(f'\n--- {row}, {CALLS[call]}')
    try:
        p = Play(HOME / row.split()[0] / call, call, given, change, waits_for or holds, seconds, swap, times, button)
    except Exception as error:  # noqa: BLE001  (one row that fails does not end the others)
        print('      NOT PLAYED:', type(error).__name__, error)
        if judged:
            wrong.append(f'{row}, {CALLS[call]}: not played')
        else:
            measured.append((row, call, False, ['not played']))
        return
    print('      the window:        ', ' | '.join(line for line in (p.said.get('window') or '').splitlines() if line.strip()))
    print('      above the button:  ', p.said.get('above'))
    print('      handed over:       ', p.said.get('call', 'nothing'), f'(answer: {p.said["answer"]})' if 'answer' in p.said else '(refused)' if p.said.get('told') else '(no answer yet)')
    print('      the window heard:  ', p.said.get('told'))
    if times > 1:
        print('      pressed and answered:', times, p.answers)
    print('      started:           ', p.started or 'nothing')
    print('      the file manager:  ', p.windows or 'no window')
    if WINDOWS:
        print('      boxes of the app:  ', p.boxes or 'none')
    good = holds(p)
    print(f'{"ok   " if good else "WRONG" if judged else "no   "} {row}, {CALLS[call]}{"" if judged else " (measured, not judged)"}, after {p.seconds:.1f} s')
    if judged and not good:
        wrong.append(f'{row}, {CALLS[call]}')
    if not judged:
        measured.append((row, call, good, p.boxes))


CALLS = {'bare': 'the call of before, the bare folder', 'ended': 'nothing looked up, a separator behind the folder', 'new': 'the change',
         'look-ended': 'the change, with a separator behind the folder'}


def starts(p):
    return bool(p.started)


def nothing(p):
    return not p.started and not p.windows and not p.boxes and bool(p.said.get('told'))


def never(p):
    return False


def lay(path, what='Name;Sum\nMiller;12.50\n'):
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(what, encoding='utf-8')
    return path


def on(row, call):
    """The folder of this row and call. It comes with the first file that is laid there."""
    return HOME / row / call / 'files'


# ---------------------------------------------------------------------------------------------------- the rows
def windows_rows():
    exe = harmless('harmless.exe')

    def away(folder):
        for left in range(20, -1, -1):
            try:
                return os.rename(folder, folder.with_name('weg'))
            except PermissionError:  # something still looks into it, and Windows then lets nobody move it
                if not left:
                    raise
                time.sleep(0.5)

    def one_file(row, call, judged):
        folder = on('W1' if call == 'new' else 'W6a', call) / 'Kunden (12.2026) & Söhne'
        play(row, call, lambda: lay(folder / 'Liste.csv'), lambda: None, lambda p: p.shows(folder) and not p.started, seconds=25, judged=judged)

    def gone_with_a_program_beside(row, call, holds, **more):
        folder = on(row.split()[0], call) / 'Kunden'

        def change():
            away(folder)
            shutil.copy(exe, folder.with_name('Kunden.exe'))
        play(row, call, lambda: lay(folder / 'Liste.csv'), change, holds, **more)

    def a_program_in_its_place(row, call, holds, **more):
        folder = on(row.split()[0], call) / 'Kunden.exe'

        def change():
            away(folder)
            shutil.copy(exe, folder)
        play(row, call, lambda: lay(folder / 'Liste.csv'), change, holds, **more)

    def side_by_side(row, call):
        folder = on('W4', call) / 'Kunden'

        def given():
            file = lay(folder / 'Liste.csv')
            shutil.copy(exe, folder.with_name('Kunden.exe'))
            return file
        play(row, call, given, lambda: None, lambda p: p.shows(folder) and not p.started, seconds=25)

    def gone(row, call, holds, **more):
        folder = on(row.split()[0], call) / 'Kunden'
        play(row, call, lambda: lay(folder / 'Liste.csv'), lambda: away(folder), holds, **more)

    row = 'W2 P the folder is gone, a program of its name lies beside it'
    gone_with_a_program_beside(row, 'bare', starts, seconds=25)
    gone_with_a_program_beside(row, 'new', nothing, waits_for=never)
    row = 'W3 P a program took the place of the folder Kunden.exe'
    a_program_in_its_place(row, 'bare', starts, seconds=25)
    a_program_in_its_place(row, 'new', nothing, waits_for=never)
    one_file('W1 one file in a folder', 'new', True)
    row = 'W5 the folder is gone, nothing beside it'
    gone(row, 'new', nothing, waits_for=never)
    # Would the same folder with a separator behind it do where it is gone? Then Windows could go on saying so itself.
    one_file('W6a = W1', 'ended', False)
    says = {'seconds': 25, 'judged': False, 'waits_for': lambda p: bool(p.boxes or p.started)}
    quiet = lambda p: not p.started and bool(p.boxes)  # noqa: E731
    gone_with_a_program_beside('W6b = W2', 'ended', quiet, **says)
    a_program_in_its_place('W6c = W3', 'ended', quiet, **says)
    gone('W6d = W5', 'ended', quiet, **says)
    # The same between the look of the core and its call. Starts something there today? And with a separator behind the folder?
    for call, holds in (('new', starts), ('look-ended', quiet)):
        folder = on('W7', call) / 'Kunden.exe'

        def swap(folder=folder):
            away(folder)
            shutil.copy(exe, folder)
        play('W7 P a program takes the place of the folder Kunden.exe behind the look', call, lambda folder=folder: lay(folder / 'Liste.csv'),
             lambda: None, holds, swap=swap, seconds=25, judged=False, waits_for=says['waits_for'])
    gone(row, 'bare', lambda p: bool(p.boxes) and not p.started, seconds=25, judged=False)
    row = 'W4 the folder and a program of its name side by side'
    side_by_side(row, 'bare')
    side_by_side(row, 'new')
    stick, drive = on('W13', 'new') / 'Stick', pathlib.Path('P:/')

    def plugged():
        lay(stick / 'Liste.csv')
        run('subst', 'P:', str(stick))
        return drive / 'Liste.csv'
    play('W13 one file at the root of a drive', 'new', plugged, lambda: None, lambda p: p.shows(drive) and not p.started, seconds=25)
    real, link = on('W9', 'new') / 'Echt', on('W9', 'new') / 'Verlinkt'

    def linked():
        lay(real / 'Liste.csv')
        run('cmd', '/c', 'mklink', '/J', str(link), str(real))
        return link / 'Liste.csv'
    play('W9 one file from a folder that is a junction', 'new', linked, lambda: None, lambda p: not p.started and (p.shows(link) or p.shows(real)), seconds=25)
    folder = on('W8', 'new') / 'Kunden'
    play('W8 two quick presses', 'new', lambda: lay(folder / 'Liste.csv'), lambda: None, waits_for=never,
         holds=lambda p: p.answers == 2 and bool(p.windows) and all(plain(w) == plain(folder) for w, _ in p.windows) and not p.started, times=2)
    # The same over the network of the machine itself, if it lets us: a drive with a letter, and the share by its own name
    for row, root in (('W14 one file at the root of a mapped drive', 'Q:\\'), ('W15 one file at the root of a share', '\\\\localhost\\W15\\')):
        def shared(name=row.split()[0], root=root):
            folder = on(name, 'new') / 'Freigabe'
            lay(folder / 'Liste.csv')
            print('      the share:         ', run('net', 'share', f'{name}={folder}', '/grant:everyone,full'))
            if root.startswith('Q'):
                print('      the drive:         ', run('net', 'use', 'Q:', f'\\\\localhost\\{name}'))
            return pathlib.Path(root) / 'Liste.csv'
        play(row, 'new', shared, lambda: None, lambda p, root=root: p.shows(pathlib.Path(root)) and not p.started, seconds=25, judged=False,
             waits_for=lambda p: bool(p.windows or p.boxes or p.started))
    # What Windows itself makes of folders like these, before the change and with it. Only looked at
    bin_ = '{645FF040-5081-101B-9F08-00AA002F954E}'  # the recycle bin

    def pointed(folder):
        ini = lay(folder / 'desktop.ini', f'[.ShellClassInfo]\nCLSID={bin_}\n')
        for sign, path in (('+h', ini), ('+s', ini), ('+s', folder)):
            run('attrib', sign, str(path))
        return lay(folder / 'Liste.csv')

    def deep(folder):
        os.makedirs(f'\\\\?\\{folder}')
        with open(f'\\\\?\\{folder}\\Liste.csv', 'w', encoding='utf-8') as file:
            file.write('Name;Sum\nMiller;12.50\n')
        return folder / 'Liste.csv'
    for row, name, given in (('W10 the name of the folder carries a class id', f'Kunden.{bin_}', lambda folder: lay(folder / 'Liste.csv')),
                             ('W11 a desktop.ini in the folder names a class id', 'Kunden', pointed),
                             ('W12 a path of more than 260 characters', '/'.join(['Ein langer Name ' + 'x' * 60] * 4), deep)):
        for call in ('bare', 'new'):
            folder = on(row.split()[0], call) / name
            play(row, call, lambda folder=folder, given=given: given(folder), lambda: None, lambda p, folder=folder: p.shows(folder) and not p.started,
                 seconds=25, judged=False, waits_for=lambda p: bool(p.windows or p.boxes or p.started))


def mac_rows():
    exe = harmless('harmless')
    script = '#!/bin/sh\necho "$0" >> "' + str(STARTED) + '"\n'

    def package(folder):
        """The program package `folder`, whose program is the harmless one, and the file in it."""
        lay(folder / 'Contents/Info.plist', '<?xml version="1.0" encoding="UTF-8"?>\n<plist version="1.0"><dict>'
            '<key>CFBundleExecutable</key><string>Kunden</string><key>CFBundleIdentifier</key><string>example.probe.kunden</string>'
            '<key>CFBundleName</key><string>Kunden</string><key>CFBundlePackageType</key><string>APPL</string>'
            '<key>LSUIElement</key><true/></dict></plist>\n')
        (folder / 'Contents/MacOS').mkdir()
        shutil.copy(exe, folder / 'Contents/MacOS/Kunden')
        return lay(folder / 'Liste.csv')

    for row, moved in (('M2 P one file out of the package Kunden.app', False), ('M3 P the same, the new file moved out of it before the press', True)):
        for call in ('bare', 'new'):
            folder = on(row[:2], call) / 'Kunden.app'

            def change(folder=folder, moved=moved):
                if moved:
                    os.rename(folder / 'Liste.tsv', folder.with_name('Liste.tsv'))

            def shown(p, folder=folder, moved=moved):
                return not p.started and (p.shows(folder.parent, folder) if moved else p.shows(folder, folder / 'Liste.tsv'))
            play(row, call, lambda folder=folder: package(folder), change, starts if call == 'bare' else shown, seconds=25)
    row = 'M4 P a script took the place of the folder Kunden.command'
    for call in ('bare', 'new'):
        folder = on('M4', call) / 'Kunden.command'

        def change(folder=folder):
            os.rename(folder, folder.with_name('weg'))
            lay(folder, script).chmod(0o755)
        play(row, call, lambda folder=folder: lay(folder / 'Liste.csv'), change, starts if call == 'bare' else nothing,
             waits_for=starts if call == 'bare' else never, seconds=25 if call == 'bare' else 12)
    def editor():
        return bool(run('pgrep', '-x', 'TextEdit')[0].strip())
    for call in ('bare', 'new'):
        note = on('M7', call) / 'Kunden.rtfd'

        def written(note=note):
            lay(note / 'TXT.rtf', '{\\rtf1\\ansi Kunden}')
            return lay(note / 'Liste.csv')
        play('M7 P one file out of a package of another kind, Kunden.rtfd, which TextEdit opens', call, written, lambda: None,
             lambda p, call=call, note=note: editor() if call == 'bare' else p.shows(note, note / 'Liste.tsv') and not editor(), seconds=25)
        print('      TextEdit runs:     ', editor())
        run('pkill', '-x', 'TextEdit')
    for n, disk, spelt in (('M1a', 'NFC', 'NFC'), ('M1b', 'NFC', 'NFD'), ('M1c', 'NFD', 'NFC')):
        folder = on(n, 'new') / unicodedata.normalize(disk, 'Müller & Söhne')

        def given(folder=folder, spelt=spelt):
            return folder.with_name(unicodedata.normalize(spelt, folder.name)) / lay(folder / 'Liste.csv').name
        play(f'{n} one file in Müller & Söhne, {disk} on the disk, dropped as {spelt}', 'new', given, lambda: None,
             lambda p, folder=folder: p.shows(folder, folder / 'Liste.tsv') and not p.started, seconds=25)
    swapped = on('M9', 'new') / 'Kunden.command'

    def swap():
        os.rename(swapped, swapped.with_name('weg'))
        lay(swapped, script).chmod(0o755)
    play('M9 a script takes the place of the folder Kunden.command behind the look', 'new', lambda: lay(swapped / 'Liste.csv'), lambda: None,
         lambda p: p.answers == 1 and not p.started, waits_for=never, swap=swap)
    outer = on('M6', 'new') / 'Kunden'

    def within():
        package(outer / 'Paket.app')
        return outer
    play('M6 a dropped folder, its only file in a package within it', 'new', within, lambda: None,
         lambda p: p.shows(outer, outer / 'Paket.app') and not p.started, seconds=25)

    # Which of the two names does the window bear: the one above the button, or that of the folder the link leads to? Both show the folder.
    real, link = on('M5', 'new') / 'Echt', on('M5', 'new') / 'Verlinkt'

    def linked():
        lay(real / 'Liste.csv')
        os.symlink(real, link)
        return link / 'Liste.csv'
    play('M5 one file from a folder that is a link', 'new', linked, lambda: None,
         lambda p: not p.started and (p.shows(real, real / 'Liste.tsv') or p.shows(link, link / 'Liste.tsv')), seconds=25)
    twice = on('M8', 'new') / 'Kunden'
    play('M8 two quick presses', 'new', lambda: lay(twice / 'Liste.csv'), lambda: None, waits_for=never,
         holds=lambda p: p.answers == 2 and p.shows(twice, twice / 'Liste.tsv') and not p.started, times=2)
    # Two places where nobody has seen yet whether a window comes at all. Only looked at
    source = on('M10', 'new') / 'Quelle'

    def volume():
        lay(source / 'Liste.csv')
        image = str(source.with_name('Probe.dmg'))
        print('      the volume:        ', run('hdiutil', 'create', '-quiet', '-srcfolder', str(source), '-volname', 'Probe', '-format', 'UDRO', image),
              run('hdiutil', 'attach', '-quiet', '-readonly', '-noautoopen', image))
        return VOLUMES / 'Probe/Liste.csv'
    look = {'seconds': 25, 'judged': False, 'waits_for': lambda p: bool(p.windows or p.started)}
    play('M10 the root of a volume that cannot be written', 'new', volume, lambda: None, lambda p: bool(p.windows) and not p.started, button='Open source folder', **look)
    run('hdiutil', 'detach', str(VOLUMES / 'Probe'))
    play('M11 one file on the desktop', 'new', lambda: lay(DESKTOP / 'Liste.csv'), lambda: None, lambda p: p.shows(DESKTOP, DESKTOP / 'Liste.tsv') and not p.started, **look)


def linux_desktop():
    """A desktop with a real file manager. A program does not run by itself here; a page starts what is registered for pages."""
    apps, config = pathlib.Path(os.environ['XDG_DATA_HOME'], 'applications'), pathlib.Path(os.environ['XDG_CONFIG_HOME'])
    apps.mkdir(parents=True, exist_ok=True)
    config.mkdir(parents=True, exist_ok=True)
    lay(HOME / 'browser', f'#!/bin/sh\necho "$0 $*" >> "{STARTED}"\n').chmod(0o755)
    lay(apps / 'probe-browser.desktop', f'[Desktop Entry]\nType=Application\nName=browser\nExec={HOME}/browser %u\nMimeType=text/html;\n')
    lay(apps / 'probe-files.desktop', '[Desktop Entry]\nType=Application\nName=files\nExec=thunar %U\nMimeType=inode/directory;\n')
    lay(config / 'mimeapps.list', '[Default Applications]\ntext/html=probe-browser.desktop\ninode/directory=probe-files.desktop\n')


def linux_rows():
    linux_desktop()
    for call in ('bare', 'new'):
        place = on('L3', call) / 'Kunden'

        def change(place=place):
            os.rename(place, place.with_name('weg'))
            lay(place, '<!doctype html><title>a page</title>')
        play('L3 P a page took the place of the folder', call, lambda place=place: lay(place / 'Liste.csv'), change, starts if call == 'bare' else nothing,
             waits_for=starts if call == 'bare' else never, seconds=25 if call == 'bare' else 12)
    folder = on('L1', 'new') / 'Müller & Söhne'
    play('L1 one file in a folder', 'new', lambda: lay(folder / 'Liste.csv'), lambda: None, lambda p: p.shows(folder) and not p.started, seconds=25)
    odd = on('L2', 'new') / 'Kunden\\Mai'
    play('L2 a name with a backslash', 'new', lambda: lay(odd / 'Liste.csv'), lambda: None, lambda p: p.shows(odd) and not p.started, seconds=25)
    behind = on('L4', 'new') / 'Kunden'

    def swap():
        os.rename(behind, behind.with_name('weg'))
        lay(behind, '<!doctype html><title>a page</title>')
    play('L4 a page takes the place of the folder behind the look', 'new', lambda: lay(behind / 'Liste.csv'), lambda: None,
         lambda p: p.answers == 1 and not p.started and not p.windows, waits_for=never, swap=swap)
    outer = on('L5', 'new') / 'Kunden'

    def within():
        lay(outer / 'Paket.app/Contents/Info.plist', '<?xml version="1.0" encoding="UTF-8"?>\n<plist version="1.0"><dict/></plist>\n')
        shutil.copy('/bin/true', outer / 'Paket.app/Contents/Kunden')
        lay(outer / 'Paket.app/Liste.csv')
        return outer
    play('L5 a dropped folder, its only file in what a Mac takes for a package', 'new', within, lambda: None, lambda p: p.shows(outer) and not p.started, seconds=25)


def harmless(name):
    """The program that lies in wait: made here, it writes its own path into the file STARTED and ends."""
    source, out = HOME / 'harmless.rs', HOME / name
    source.write_text(HARMLESS, encoding='utf-8')
    subprocess.run(['rustc', '--edition', '2021', '-o', str(out), str(source)], check=True, env=dict(os.environ, PROBE_STARTED=str(STARTED)))
    subprocess.run([str(out)], check=True)
    if len(started()) != 1:
        sys.exit('the harmless program does not write down that it was started')
    return out


# ---------------------------------------------------------------------------------------------------- the second probe: many presses
# In the first one the second of two quick presses never came back on macOS. Here the script leads the app step by step, in one session.
BUTTON = "[...document.querySelectorAll('button')].find((b) => b.textContent.trim() === %s && !b.disabled && !b.closest('[inert]'))"
CLICK = '(() => { const b = ' + BUTTON + '; if (!b) return false; for (let i = 0; i < %d; i++) setTimeout(() => { window.__sent = (window.__sent || 0) + 1; b.click(); }, i * %d); return true; })()'
SAYS = "((document.querySelector('main') || {}).innerText || '').startsWith(%s)"
# The page asks the core for something harmless five times a second. How long did it wait at most, and how often was it answered?
HEART = """(() => { window.__slow = 0; window.__beats = 0; window.__told = [];
  window.addEventListener('unhandledrejection', (e) => window.__told.push((e.reason && e.reason.message) || String(e.reason)));
  setInterval(() => { const began = performance.now(); window.__TAURI_INTERNALS__.invoke('get_app_info').then(() => {
    window.__beats += 1; window.__slow = Math.max(window.__slow, performance.now() - began); }); }, 200); return true; })()"""
BEATS = '(() => { const said = [window.__slow / 1000, window.__beats]; window.__slow = 0; window.__beats = 0; return said; })()'
FORMS = {'main': 'the change, on macOS a program of its own marks', 'bare': 'the call of before, the bare folder'}


class Ended(Exception):
    """The app has ended by itself."""


class Session:
    """One start of the app that does what this script tells it, up to its end."""

    def __init__(self, row, form, folder, name='Liste.csv', place=None, given=None, more=None):
        self.base, self.n = HOME / row.split()[0] / (place or form), 0
        self.base.mkdir(parents=True, exist_ok=True)
        self.out, self.orders, self.printed = self.base / 'said', self.base / 'orders', self.base / 'printed'
        self.orders.touch()
        STARTED.unlink(missing_ok=True)
        screen.clear()
        self.env = dict(os.environ, PROBE_CALL='bare' if form == 'bare' else 'new', PROBE_FORM=form, PROBE_OUT=str(self.out), PROBE_DO=str(self.orders), **(more or {}))
        files = given or [lay(folder / name)]
        if not (WINDOWS or MAC):
            self.env.update(LIBGL_ALWAYS_SOFTWARE='1', WEBKIT_DISABLE_DMABUF_RENDERER='1')
        with open(self.printed, 'wb') as printed:
            self.process = subprocess.Popen([str(app), *map(str, files)], env=self.env, stdout=printed, stderr=printed, cwd=str(HOME))
        self.convert(result=not place)
        if not place:
            self.do(HEART)

    def said(self):
        out = []
        for line in self.out.read_text(encoding='utf-8').splitlines() if self.out.exists() else []:
            try:
                out.append(json.loads(line))
            except ValueError:  # half a line, the other half comes in a moment
                pass
        return out

    def wait(self, there, seconds):
        """True as soon as `there` holds for what the driver has said."""
        end = time.time() + seconds
        while time.time() < end:
            if there(self.said()):
                return True
            if self.process.poll() is not None:
                last = self.printed.read_text(encoding='utf-8', errors='replace').strip().splitlines()[-6:]
                raise Ended(f'exit {self.process.returncode}, its last words: {" | ".join(last)[:900]}')
            time.sleep(0.05)
        return False

    def order(self, js, until=None, seconds=1):
        """Tells the driver what to ask the page, and does not wait for the answer. The number of the order."""
        self.n += 1
        with open(self.orders, 'a', encoding='utf-8') as orders:
            orders.write(json.dumps({'id': self.n, 'js': js, 'until': until, 'seconds': seconds}) + '\n')
        return self.n

    def do(self, js, until=None, seconds=1):
        """Lets the driver ask the page, and gives what it answered."""
        number = self.order(js, until, seconds)
        self.wait(lambda said: any(x.get('id') == number for x in said), seconds + 15)
        return next((x['value'] for x in self.said() if x.get('id') == number), None)

    def click(self, name, times=1):
        return self.do(CLICK % (json.dumps(name), times, 60))

    def convert(self, result=True):
        for name in ('Continue', 'Convert'):
            if self.do(CLICK % (json.dumps(name), 1, 0), until=True, seconds=90) is not True:
                raise RuntimeError(f'no button "{name}"')
        if result and self.do(SAYS % json.dumps('Results'), until=True, seconds=120) is not True:
            raise RuntimeError('no result')

    def answers(self, count, seconds=12):
        """How many calls have come back, once there are `count` or the time is over."""
        self.wait(lambda said: sum('answer' in x for x in said) >= count, seconds)
        return sum('answer' in x for x in self.said())

    def calls(self):
        """Every call: when it began, how long it took, and whether the marking ran on the main thread."""
        said = self.said()
        back = {x['n']: x['took'] for x in said if 'answer' in x}
        marks = {x['main'] for x in said if 'marks' in x}
        rows = [f'{x["at"]:.1f} s: ' + (f'back after {back[x["n"]]:.2f} s' if x['n'] in back else 'NEVER BACK') for x in said if 'call' in x]
        return ', '.join(rows) + (f' (marked on the main thread: {sorted(marks)})' if marks else '')

    def stood(self, since):
        """The longest time in which the main thread took nothing."""
        return max([x['stood'] for x in self.said()[since:] if 'stood' in x], default=0.0)  # only what was longer than 0.25 s is said

    def sample(self, only=''):
        """What the threads do that ask Finder, and the main one; with `only` just the lines in which one of these words stands."""
        file = self.base / f'sample-{self.n}'
        run('sudo', '-n', 'sample', str(self.process.pid), '1', '-mayDie', '-file', str(file), seconds=60)
        text, bad = run('sudo', '-n', 'cat', str(file))
        if bad:
            print('      no look into the threads:', bad[:200])
        for thread in re.split(r'\n(?=    \d+ Thread_)', text.split('Total number in stack')[0])[1:]:
            lines = [re.sub(r'^[\s+!:|]*\d+ ', '', line).split('  [')[0][:150] for line in thread.splitlines()]
            if 'activateFileViewer' in thread or 'main-thread' in lines[0]:
                print('      a thread:', lines[0])
                lines = [line for line in lines[1:] if re.search(only, line)][:40] if only else lines[1:][-34:]
                print('\n'.join('        ' + line for line in lines))

    def ends(self):
        """Closes the window as its red button does. Whether the app then ends by itself, and in words."""
        if self.process.poll() is not None:
            return False, f'had ended before with exit {self.process.returncode}'
        self.n += 1
        with open(self.orders, 'a', encoding='utf-8') as orders:
            orders.write(json.dumps({'id': self.n, 'close': True}) + '\n')
        began = time.time()
        try:
            code = self.process.wait(25)
            return code == 0, f'by itself after {time.time() - began:.1f} s, exit {code}'
        except subprocess.TimeoutExpired:
            if MAC:
                self.sample()
            self.process.kill()
            self.process.wait()
            return False, 'NOT within 25 s, it had to be killed'


def session(row, form, folder, judged, body):
    """Plays a row: `body` leads the app and says whether what it saw is right. The app has to end by itself as well."""
    print(f'\n--- {row}, {FORMS[form]}')
    s, good = None, False
    try:
        s = Session(row, form, folder)
        good = body(s)
        shown = screen.windows()
        print('      the file manager:  ', shown or 'no window')
        print('      started:           ', started() or 'nothing')
        good = good and bool(shown) and all(same(w, folder) for w, _ in shown) and not started()
    except Ended as error:
        print('      THE APP HAS ENDED BY ITSELF:', error)
    except Exception as error:  # noqa: BLE001  (one row that fails does not end the others)
        print('      NOT PLAYED:', type(error).__name__, error)
    if s:
        print('      the calls:         ', s.calls() or 'none')
        clean, words = s.ends()
        print('      the end of the app:', words)
        good = good and clean
    print(f'{"ok   " if good else "WRONG" if judged else "no   "} {row}, {FORMS[form]}{"" if judged else " (measured, not judged)"}')
    if judged and not good:
        wrong.append(f'{row}, {FORMS[form]}')


def same(window, folder):
    return plain(window) == plain(folder) if WINDOWS or MAC else window == folder.name


def quick(s):
    """Two quick presses, one three seconds later, five quick ones, and one more. Does each come back?"""
    pressed, before = 0, len(s.said())
    for times in (2, 1, 5, 1):
        s.click('Open folder', times)
        pressed += times
        back = s.answers(pressed)
        print(f'      {times} press{"es" if times > 1 else "  "}: {back} of {pressed} are back by now')
        if back < pressed and MAC:
            s.sample()
        time.sleep(3)
    print(f'      the main thread:    took nothing for {s.stood(before):.2f} s at most; the window heard: {s.do("window.__told")}')
    return back == pressed


def ten(s):
    """Ten single presses, three seconds apart."""
    before = len(s.said())
    for n in range(1, 11):
        s.click('Open folder')
        s.answers(n)
        time.sleep(3)
    print(f'      the main thread:    took nothing for {s.stood(before):.2f} s at most')
    return s.answers(10) == 10


def silent(s):
    """The file manager is stopped, for eight seconds and then for a hundred. How long does the window stand, and does all come back?"""
    good = True
    for number, hold in enumerate((8, 100), 1):
        before = len(s.said())
        s.do(BEATS)
        stopped = screen.stop()
        began = time.time()
        s.click('Open folder')
        time.sleep(4)
        if MAC and hold == 8:
            s.sample()
        alone = s.answers(number, max(1, hold - (time.time() - began))) >= number
        after = time.time() - began
        time.sleep(max(0, hold - after))
        screen.go_on(stopped)
        back = s.answers(number, 60) >= number
        time.sleep(3)
        slow, beats = s.do(BEATS, seconds=30) or [None, None]
        print(f'      stopped for {hold} s:    ' + (f'the press came back by itself after {after:.1f} s' if alone else f'the press came back {"when it answered again" if back else "NEVER"}')
              + f'; the main thread took nothing for {s.stood(before):.1f} s at most; the page waited {slow if slow is None else round(slow, 1)} s at most for the core, {beats} answers')
        print('      the file manager:  ', screen.windows() or 'no window')
        good = good and back
    return good


def next_file(s):
    """A press, and at once a new, large file: does it go through while the folder comes?"""
    lines, before = 4_000_000, len(s.said())
    big = s.base / 'gross/Zahlen.csv'
    big.parent.mkdir()
    with open(big, 'w', encoding='utf-8', newline='\n') as file:
        for _ in range(lines // 100_000):
            file.write('Miller;12.50\n' * 100_000)
    s.do(BEATS)
    s.do(CLICK % (json.dumps('Open folder'), 1, 0) + ' && ' + CLICK % (json.dumps('Convert more'), 1, 0))
    if s.do(SAYS % json.dumps('Drop files here'), until=True, seconds=20) is not True:
        raise RuntimeError('"Convert more" did nothing')
    subprocess.run([str(app), str(big)], env=s.env, cwd=str(HOME), timeout=60)  # hands the file over to the first and ends
    began = time.time()
    s.convert()
    slow, beats = s.do(BEATS) or [None, None]
    with open(big.with_suffix('.tsv'), encoding='utf-8') as file:
        read = sum(line == 'Miller\t12.50\n' for line in file)
    print(f'      the new file:       {read} of {lines} lines in {time.time() - began:.1f} s; the main thread took nothing for {s.stood(before):.2f} s at most; '
          f'the page waited {slow if slow is None else round(slow, 2)} s at most for the core, {beats} answers')
    return read == lines and s.answers(1) == 1


def fresh(row, form, judged, starts=40):
    """Many starts of the app, in each two quick presses as its very first ones, at once when the result is there or a moment later. Is each click
    sent, does it reach the core, does it come back? In every fourth start the driver asks for each press by itself, as in the first probe."""
    print(f'\n--- {row}, {FORMS[form]}')
    unsent, lost, hung, ended, odd = [], [], [], [], []
    for n in range(starts):
        place, s = f'{form}-{n}', None
        try:
            s = Session(row, form, HOME / row.split()[0] / place / 'files/Kunden', place=place)
            time.sleep((0, 0, 0.5)[n % 3])
            for times, apart in (((1, 0), (1, 0)), ((2, 0),), ((2, 30),), ((2, 100),))[n % 4]:
                s.order(CLICK % (json.dumps('Open folder'), times, apart), until=True, seconds=60)
            back = s.answers(2)
            # "Continue" and "Convert" are clicks as well
            sent, calls = (s.do('window.__sent || 0', seconds=20) or 0) - 2, sum('call' in x for x in s.said())
            for list_, bad in ((unsent, sent != 2), (lost, calls < sent), (hung, back < calls)):
                if bad:
                    list_.append(n)
            if not sent == calls == back == 2:
                print(f'      start {n}: {sent} clicks sent, {calls} calls reached the core, {back} came back: {s.calls()}')
                if MAC and len(unsent) + len(lost) + len(hung) < 4:
                    s.sample()
                time.sleep(3)
                s.click('Open folder')
                print(f'      one more press after it: {"back" if s.answers(back + 1) > back else "NOT BACK"}; {s.calls()}')
        except Ended as error:
            ended.append(n)
            print(f'      start {n}: THE APP HAS ENDED BY ITSELF: {error}')
        except Exception as error:  # noqa: BLE001  (one start that fails does not end the others)
            odd.append(n)
            print(f'      start {n}: NOT PLAYED: {type(error).__name__} {error}')
        if s:
            clean, words = s.ends()
            if not clean and n not in ended:
                odd.append(n)
                print(f'      start {n}: the end of the app: {words}')
    good = not (unsent or lost or hung or ended or odd)
    print(f'      of {starts} starts: in {len(unsent)} a click was not sent, in {len(lost)} one never reached the core, in {len(hung)} a call never came back, in {len(ended)} the app ended by itself, {len(set(odd))} odd otherwise')
    print(f'{"ok   " if good else "WRONG" if judged else "no   "} {row}, {FORMS[form]}{"" if judged else " (measured, not judged)"}')
    if judged and not good:
        wrong.append(f'{row}, {FORMS[form]}')


def patient(s):
    """The file manager is stopped for 8, 40 and 100 seconds, its windows are closed in between. Does the folder's window come once it goes on?"""
    good = True
    for number, hold in enumerate((8, 40, 100), 1):
        screen.clear()
        s.do(BEATS)
        before, stopped = len(s.said()), screen.stop()
        began = time.time()
        s.click('Open folder')
        alone = s.answers(number, 5) >= number
        time.sleep(max(0, hold - (time.time() - began)))
        slow, beats = s.do(BEATS, seconds=20) or [None, None]
        screen.go_on(stopped)
        back = s.answers(number, 60) >= number
        end, shown = time.time() + 20, []
        while time.time() < end and not shown:
            time.sleep(1)
            shown = screen.windows()
        print(f'      stopped for {hold} s: ' + ('back at once' if alone else 'back when it went on' if back else 'NEVER BACK') + f'; the main thread took nothing for {s.stood(before):.2f} s at most, '
              f'the page waited {slow if slow is None else round(slow, 2)} s at most for the core; then: {shown or "NO WINDOW within 20 s"}')
        good = good and back and bool(shown)
    return good


def again(s):
    """The file manager is stopped for a while, one press or three meanwhile, and goes on. Does its window come by itself, up to a minute
    later? Does it come when a person looks at the file manager? Does the next press bring it? Its windows are closed before each round."""
    good, pressed = True, 0

    def window(seconds):
        end = time.time() + seconds
        while time.time() < end:
            shown = screen.windows()
            if shown:
                return shown
            time.sleep(0.5)
        return []
    for hold, presses, patience, front in ((40, 1, 60, False), (40, 1, 20, True), (40, 3, 20, False), (25, 1, 20, False), (15, 1, 20, False)):
        screen.clear()
        stopped, began = screen.stop(), time.time()
        for _ in range(presses):
            s.click('Open folder')
            time.sleep(3)
        pressed += presses
        time.sleep(max(0, hold - (time.time() - began)))
        screen.go_on(stopped)
        went = time.time()
        shown = window(patience)
        text = f'the window came {time.time() - went:.1f} s after it went on' if shown else f'no window within {patience} s'
        if not shown and front:
            screen.front()
            shown = window(10)
            text += ', it came when the file manager was brought to the front' if shown else ', nor when the file manager was brought to the front'
        if not shown:
            s.click('Open folder')
            pressed, asked = pressed + 1, time.time()
            shown = window(20)
            text += f'; the next press brought it after {time.time() - asked:.1f} s' if shown else '; NOR DID THE NEXT PRESS BRING IT'
        back = s.answers(pressed)
        print(f'      stopped for {hold} s, {presses} press{"es" if presses > 1 else ""}: {text}; {back} of {pressed} presses are back: {shown}')
        good = good and bool(shown) and back == pressed
    return good


# ---------------------------------------------------------------------------------------------------- the fifth probe: the box of macOS
# Every window of the process that is a box, with its words and buttons; DO is done with it (w) when it is not empty
BOX = """tell application "System Events"
  set said to ""
  repeat with p in (every process whose unix id is NUMBER)
    repeat with w in (every window of p)
      set {k, n} to {"", ""}
      try
        set k to subrole of w
      end try
      try
        set n to name of w as text
      end try
      if k is not "AXStandardWindow" and n is not "ConvertIA" then
        set said to said & "[" & k & "] "
        repeat with t in (every static text of w)
          try
            set said to said & (value of t) & " | "
          end try
        end repeat
        repeat with b in (every button of w)
          try
            set said to said & "<" & (name of b) & "> "
          end try
        end repeat
        DO
      end if
    end repeat
  end repeat
  return said
end tell"""
TROUBLES = set()


def box_of(pid, do=''):
    said, bad = run('osascript', '-', text=BOX.replace('NUMBER', str(pid)).replace('DO', do), seconds=30)
    if bad and bad[:60] not in TROUBLES:
        TROUBLES.add(bad[:60])
        print('      System Events:', bad[:300])
    return said.strip()


def picture(name):
    """The screen, small, as text in the log: no action to upload it is pinned in this repository."""
    file = HOME / f'{name}.jpg'
    run('screencapture', '-x', '-t', 'jpg', str(file))
    run('sips', '-Z', '900', '-s', 'formatOptions', '45', str(file))
    text = base64.b64encode(file.read_bytes()).decode() if file.exists() else ''
    print(f'PICTURE {name} {len(text)} characters')
    for at in range(0, len(text), 4000):
        print(f'PICTURE {name}: {text[at:at + 4000]}')


def finder_answers(limit=12):
    """How long Finder takes for a harmless question."""
    began = time.time()
    _, bad = run('osascript', '-e', 'tell application "Finder" to get name of startup disk', seconds=limit)
    return f'Finder needs {time.time() - began:.1f} s for a harmless question{" (gave up)" if bad else ""}'


def stopped_finder():
    found = screen.stop()
    return lambda: screen.go_on(found)


def crowded_finder():
    """Finder opens a folder with very many files, in a window that sorts them, and is busy with that."""
    many = HOME / 'viele'
    many.mkdir()
    for n in range(200_000):
        os.close(os.open(f'{many}/{n % 977:03}-{n:06}.txt', os.O_CREAT | os.O_WRONLY))
    subprocess.Popen(['osascript', '-e', f'set f to POSIX file "{many}" as alias', '-e', 'tell application "Finder" to open f',
                      '-e', 'tell application "Finder" to set current view of front window to list view'])
    time.sleep(2)
    return lambda: None


class Drive:
    """A drive in the network that can fall silent: NFS, of this machine itself. On Linux, for a trial, a library in the app alone lets
    whoever asks for something below that folder wait (PROBE_DRIVE names it)."""

    def __init__(self):
        self.folder, self.env, self.quiet = HOME / 'Netz/Laufwerk', {}, False  # as the app sees it, and what the app needs for it
        self.behind = pathlib.Path('/private/tmp/probe-share') if MAC else self.folder
        for n in range(40):
            lay(self.behind / f'Ordner {n}/Liste.csv')
        if not MAC:
            self.stopped = HOME / 'stopped'
            self.env = {'LD_PRELOAD': os.environ['PROBE_DRIVE'], 'DRIVE': str(self.folder), 'DRIVE_STOPPED': str(self.stopped)}
            return
        self.folder.mkdir(parents=True, exist_ok=True)
        for step in (('sudo', 'sh', '-c', f"echo '{self.behind} -mapall={os.getuid()}:{os.getgid()} -alldirs localhost' > /etc/exports"),
                     ('sudo', 'nfsd', 'enable'), ('sudo', 'nfsd', 'start'), ('sudo', 'nfsd', 'update')):
            print('      the drive:', run(*step))
        time.sleep(3)
        print('      the drive:', run('sudo', 'mount', '-t', 'nfs', '-o', 'vers=3,hard,locallocks,resvport', f'localhost:{self.behind}', str(self.folder)))
        if not os.listdir(self.folder):
            raise LookupError('no drive could be mounted here')

    def silent(self):
        self.quiet = True
        print('      the drive falls silent:', run('sudo', 'pfctl', '-E', '-f', '-', text='block drop quick proto tcp from any to any port 2049\nblock drop quick proto udp from any to any port 2049\n')
              if MAC else self.stopped.touch())

    def back(self):
        if self.quiet:
            print('      the drive answers again:', run('sudo', 'pfctl', '-d') if MAC else self.stopped.unlink(missing_ok=True))
            time.sleep(3)
        self.quiet = screen.silent = False  # it may have kept the file manager from answering

    def away(self):
        print('      the drive is gone:', run('sudo', 'umount', '-f', str(self.folder)) if MAC else os.rename(self.folder, HOME / 'weg'))


def silent_drive():
    """Finder shows a drive in the network that stops answering, and is sent into a folder on it."""
    drive = Drive()
    run('open', str(drive.folder))
    time.sleep(4)
    drive.silent()
    subprocess.Popen(['osascript', '-e', 'tell application "Finder" to set target of front window to folder "Ordner 7" of (target of front window)'],
                     stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    time.sleep(5)

    def back():
        drive.back()
        drive.away()
    return back


def left_behind(row):
    """Three files. Two lie in a folder on a drive in the network: the first gets its copy beside it, and while the second is being written the folder
    becomes read-only, so something stays behind. The third lies in a folder of this disk that cannot be written, its copy goes to Downloads. Then the
    drive falls silent. Do Downloads and the folder all three share come all the same, and does the window go on whatever is pressed? Then the drive
    answers again, and at last it is gone."""
    print(f'\n--- {row}')
    s, good, drive, downloads = None, False, None, pathlib.Path.home() / 'Downloads'

    def comes(folder, seconds):
        end, shown = time.time() + seconds, []
        while time.time() < end and not any(same(w, folder) for w, _ in shown):
            time.sleep(0.5)
            shown = screen.windows()
        return shown

    def temps(size=0):
        """What the app is still writing or could not clear away."""
        found = []
        for name in os.listdir(folder):
            try:
                if name.startswith('.convertia-') and 'probe' not in name and (folder / name).stat().st_size >= size:
                    found.append(name)
            except FileNotFoundError:  # done with since the list was made
                pass
        return found
    try:
        drive = Drive()
        folder = drive.behind / 'Kunden'
        lay(folder / '1.csv')
        with open(folder / '2.csv', 'w', encoding='utf-8', newline='\n') as file:
            for _ in range(60):
                file.write('Miller;12.50\n' * 100_000)
        shut = lay(HOME / row.split()[0] / 'zu/3.csv')
        shut.parent.chmod(0o555)
        s = Session(row, 'main', None, place='silent', given=[drive.folder / 'Kunden', shut], more=drive.env)
        end = time.time() + 60
        while time.time() < end and not temps(100_000):  # the second file, half written
            time.sleep(0.005)
        folder.chmod(0o555)
        if s.do(SAYS % json.dumps('Results'), until=True, seconds=120) is not True:
            raise RuntimeError('no result')
        s.do(HEART)
        print('      the window:        ', ' | '.join(line for line in str(s.do("document.querySelector('main').innerText")).splitlines() if line.strip()))
        print('      left behind:       ', temps(), '; beside the first file:', (folder / '1.tsv').exists())
        s.do(BEATS)
        before, pressed = len(s.said()), 0
        screen.clear()
        drive.silent()
        good = True
        for button, wanted in (('Open saved-to folder', downloads), ('Open source folder', HOME), ('Reveal residue', None), ('Open saved-to folder', downloads)):
            sent, asked = s.click(button), time.time()
            pressed += 1
            if sent is not True:
                raise RuntimeError(f'no button "{button}"')
            if not wanted:
                time.sleep(4)
                continue
            shown = comes(wanted, 20)
            came = any(same(w, wanted) for w, _ in shown)
            print(f'      the drive is silent, "{button}": ' + (f'{wanted.name} after {time.time() - asked:.1f} s' if came else f'NOT WITHIN 20 s: {shown}'))
            good = good and (came or pressed == 4)  # the last one comes after one that waits for the drive: only looked at
            screen.clear()
        (slow, beats), box = s.do(BEATS, seconds=10) or [99, 0], box_of(s.process.pid) if MAC else ''
        print(f'      the main thread took nothing for {s.stood(before):.2f} s at most, the page waited {slow:.2f} s at most for the core ({beats} answers); a box: {box or "none"}')
        good = good and s.stood(before) < 1 and slow < 2 and not box
        drive.back()
        back = s.answers(pressed, 30)
        print(f'      {back} of {pressed} presses are back; the file manager: {screen.windows() or "no window"}')
        good = good and back == pressed
        screen.clear()
        s.click('Reveal residue')
        shown = comes(drive.folder / 'Kunden', 15)
        print(f'      "Reveal residue" while the drive answers: {shown or "NO WINDOW within 15 s"}')
        screen.clear()
        drive.away()
        s.click('Reveal residue')
        good = good and s.answers(pressed + 2, 20) == pressed + 2 and s.stood(before) < 1
        print(f'      the same when the drive is gone: {s.calls().split(", ")[-1]}; the window heard: {s.do("window.__told")}; {screen.windows() or "no window"}')
    except Ended as error:
        good = False
        print('      THE APP HAS ENDED BY ITSELF:', error)
    except LookupError as error:
        print('      LEFT OUT:', error)
        left_out.append(row)
        good = True
    except Exception as error:  # noqa: BLE001  (one row that fails does not end the others)
        good = False
        print('      NOT PLAYED TO ITS END:', type(error).__name__, error)
    if drive:
        drive.back()
    if s:
        print('      the calls:         ', s.calls() or 'none')
        clean, words = s.ends()
        print('      the end of the app:', words)
        good = good and clean
    print(f'{"ok   " if good else "WRONG"} {row}')
    if not good:
        wrong.append(row)


def boxed(row, presses, trouble=stopped_finder, hold=45):
    """Finder does not answer, and the button is pressed several times, three seconds apart. Does macOS put up a box of its own, when, what does it
    say? While it stands, a second start hands over a file. Then it is clicked away as a person would, with Finder still silent. Are the presses back,
    can the page be asked, does the next press bring the window, does a new file convert, does the red button close the app?"""
    name = f'{row}, {presses} press{"es" if presses > 1 else ""}'
    print(f'\n--- {name}')
    s, good, release, boxes = None, False, None, []

    def look(end):
        while time.time() < end:
            for number in run('pgrep', '-x', 'open')[0].split():  # a box of the program that marks would be its own
                words = box_of(number, 'click button 1 of w')
                if words:
                    print(f'      {time.time() - began:.0f} s after the first press a box of `open`, clicked away: {words}')
            words = box_of(s.process.pid)
            if words:
                print(f'      {time.time() - began:.0f} s after the first press a box: {words}')
                if not boxes:
                    s.sample('NSAlert|presentError|Services|activateFileViewer|runModal')
                    picture(f'{row.split()[0]}-{presses}')
                    asked = time.time()
                    try:
                        code = subprocess.run([str(app), str(lay(s.base / 'zweite/Zahlen.csv'))], env=s.env, cwd=str(HOME), timeout=15).returncode
                        print(f'      while it stands: a second start with a file ends after {time.time() - asked:.1f} s, exit {code}')
                    except subprocess.TimeoutExpired:
                        print('      while it stands: a second start with a file does not end within 15 s')
                boxes.append(words)
                box_of(s.process.pid, 'click button 1 of w')
                time.sleep(1.5)
                print(f'      {time.time() - began:.0f} s: clicked away; the page can be asked: {s.do("1 + 1", seconds=3) == 2}')
            time.sleep(1)
    try:
        s = Session(row, 'main', HOME / row.split()[0] / str(presses) / 'files/Kunden', place=str(presses))
        s.do(SAYS % json.dumps('Results'), until=True, seconds=120)
        s.do(HEART)
        release = trouble()
        if trouble is not stopped_finder:
            print('     ', finder_answers())
        s.do(BEATS)
        before, began = len(s.said()), time.time()
        for _ in range(presses):
            s.order(CLICK % (json.dumps('Open folder'), 1, 0))
            time.sleep(3)
        look(began + hold)
        if trouble is not stopped_finder:
            print('     ', finder_answers())
        release()
        release = None
        look(time.time() + 15)
        back = s.answers(presses, 5)
        slow, beats = s.do(BEATS, seconds=5) or [None, None]
        print(f'      Finder is let go: {back} of {presses} presses are back, {len(boxes)} boxes; the main thread took nothing for {s.stood(before):.1f} s at most; '
              f'the page waited {slow if slow is None else round(slow, 1)} s at most for the core, {beats} answers')
        print('      the file manager by itself:', screen.windows() or 'no window')
        screen.clear()
        s.click('Open folder')
        end, shown = time.time() + 20, []
        while time.time() < end and not any(same(w, s.base / 'files/Kunden') for w, _ in shown):
            time.sleep(0.5)
            shown = screen.windows()
        print(f'      the next press: {shown or "NO WINDOW within 20 s"}')
        s.click('Convert more')
        s.do(SAYS % json.dumps('Drop files here'), until=True, seconds=15)
        third = lay(s.base / 'dritte/Zahlen.csv')
        subprocess.run([str(app), str(third)], env=s.env, cwd=str(HOME), timeout=60)
        s.convert()
        print('      a new file converts:', third.with_suffix('.tsv').exists())
        good = back == presses and not boxes and s.stood(before) < 1 and any(same(w, s.base / 'files/Kunden') for w, _ in shown) and third.with_suffix('.tsv').exists()
    except Ended as error:
        print('      THE APP HAS ENDED BY ITSELF:', error)
    except LookupError as error:
        print('      LEFT OUT:', error)
        left_out.append(name)
        good = True
    except Exception as error:  # noqa: BLE001  (one row that fails does not end the others)
        print('      NOT PLAYED:', type(error).__name__, error)
    if release:
        release()
    if s:
        print('      the calls:         ', s.calls() or 'none')
        clean, words = s.ends()
        print('      the end of the app:', words)
        good = good and clean
    print(f'{"ok   " if good else "WRONG"} {name}')
    if not good:
        wrong.append(name)


def aside():
    """The other way: `/usr/bin/open -R <file>` as a program of its own for each press, called from here. The same questions, measured, not judged."""
    print('\n--- M22 /usr/bin/open -R, a program of its own for each press')
    folder = HOME / 'M22/Kunden'
    file = lay(folder / 'Liste.tsv')

    def window(seconds, wanted=folder):
        end = time.time() + seconds
        while time.time() < end:
            shown = screen.windows()
            if any(same(w, wanted) for w, _ in shown):
                return shown
            time.sleep(0.5)
        return []
    screen.clear()
    asked = time.time()
    said = run('/usr/bin/open', '-R', str(file))
    print(f'      one call: back after {time.time() - asked:.2f} s {said}; {window(10) or "NO WINDOW"}')
    codes = []
    for _ in range(40):
        pair = [subprocess.Popen(['/usr/bin/open', '-R', str(file)], stderr=subprocess.PIPE) for _ in range(2)]
        for p in pair:
            words = p.communicate(timeout=60)[1]
            codes.append((p.returncode, words[-120:]))
    print(f'      forty pairs at the same moment: {sum(code == 0 for code, _ in codes)} of 80 end with exit 0', [c for c in codes if c[0]][:3])
    for presses in (1, 3):
        screen.clear()
        release, began = stopped_finder(), time.time()
        calls = []
        for _ in range(presses):
            calls.append(subprocess.Popen(['/usr/bin/open', '-R', str(file)], stdout=subprocess.PIPE, stderr=subprocess.STDOUT))
            time.sleep(3)
        while time.time() - began < 45:
            for p in calls:
                words = box_of(p.pid) if p.poll() is None else ''
                if words:
                    print(f'      {time.time() - began:.0f} s: a box of `open`: {words}')
            time.sleep(2)
        still = sum(p.poll() is None for p in calls)
        release()
        shown = window(20)
        print(f'      Finder stopped for 45 s, {presses} call{"s" if presses > 1 else ""}: {still} still wait before it goes on; then: {shown or "NO WINDOW within 20 s"}')
        for p in calls:
            try:
                words = p.communicate(timeout=10)[0]
                print(f'        exit {p.returncode} {words[-160:]}')
            except subprocess.TimeoutExpired:
                p.kill()
                print('        NEVER BACK, killed')
        if not shown:
            run('/usr/bin/open', '-R', str(file))
            print(f'      the next call: {window(20) or "NO WINDOW within 20 s"}')
    STARTED.unlink(missing_ok=True)
    exe = harmless('harmless-2')
    package = HOME / 'M22/Kunden.app'
    lay(package / 'Contents/Info.plist', '<?xml version="1.0" encoding="UTF-8"?>\n<plist version="1.0"><dict><key>CFBundleExecutable</key><string>Kunden</string>'
        '<key>CFBundleIdentifier</key><string>example.probe.kunden2</string><key>CFBundlePackageType</key><string>APPL</string></dict></plist>\n')
    (package / 'Contents/MacOS').mkdir()
    shutil.copy(exe, package / 'Contents/MacOS/Kunden')
    inside = lay(package / 'Liste.tsv')
    for what, wanted in ((inside, package), (package, package.parent)):
        STARTED.unlink(missing_ok=True)
        screen.clear()
        run('/usr/bin/open', '-R', str(what))
        print(f'      -R on {what.relative_to(HOME)}: {window(10, wanted) or "NO WINDOW"}; started: {started() or "nothing"}')


def box_rows():
    if not MAC:  # its trial
        linux_desktop()
        boxed('L13 the file manager is stopped', 3, hold=12)
        return
    for presses in (3, 2, 5):
        boxed('M19 Finder is stopped', presses)
    boxed('M20 Finder is busy with a folder of 200,000 files', 3, crowded_finder, 30)
    boxed('M21 Finder shows a drive in the network that has fallen silent', 3, silent_drive, 60)
    try:
        aside()
    except Exception as error:  # noqa: BLE001
        print('      NOT PLAYED:', type(error).__name__, error)


def awkward():
    """`/usr/bin/open -R` with an empty environment, as the change calls it, on names that could be taken for something else."""
    print('\n--- M23 /usr/bin/open -R with an empty environment on awkward names')
    place, good = HOME / 'M23', True
    for what, name in (('an ordinary name', 'Kunden'), ('begins with a dash', '-rf'), ('is a switch of `open`', '-a'), ('a line break', 'eins\nzwei'), ('signs of addresses and shells', '50% %41 #1?x=1 "a" $(id) `id`'),
                       ('an address scheme', 'http:'), ('an umlaut in two signs', unicodedata.normalize('NFD', 'Müller')), ('200 letters', 'x' * 200), ('two spaces', 'Meine  Daten'), ('a package', 'Kunden.app'), ('ends with a space', 'Kunden ')):
        file = lay(place / name / 'Liste.tsv')
        screen.clear()
        asked = time.time()
        done = subprocess.run(['/usr/bin/open', '-R', str(file)], env={}, capture_output=True, timeout=60)
        took, end, shown = time.time() - asked, time.time() + 10, []
        wanted = plain(file.parent).split('\n')[0]  # the list of windows is read line by line
        while time.time() < end and not any(plain(w) == wanted for w, _ in shown):
            time.sleep(0.4)
            shown = screen.windows()
        right = done.returncode == 0 and any(plain(w) == wanted for w, _ in shown)
        good = good and right
        print(f'      {"ok   " if right else "WRONG"} {what}: exit {done.returncode} after {took:.2f} s {done.stderr[-160:]}, {shown or "NO WINDOW"}')
    gone = subprocess.run(['/usr/bin/open', '-R', str(place / 'gone/Liste.tsv')], env={}, capture_output=True, timeout=60)
    print(f'      a file that is not there: exit {gone.returncode} {gone.stderr[-200:]}')
    good = good and gone.returncode != 0
    try:
        os.makedirs(os.fsencode(place) + b'/K\xffnden')
        print('      a name that is no text can be made here, and was not tried')
    except OSError as error:
        print('      a name that is no text cannot be made on this disk:', error.strerror)
    print(f'{"ok   " if good else "WRONG"} M23 /usr/bin/open -R with an empty environment on awkward names')
    if not good:
        wrong.append('M23')


def names_in_the_app():
    """The app itself with folders whose names could be taken for something else."""
    for n, (what, name) in enumerate((('a line break', 'eins\nzwei'), ('begins with a dash', '-rf'), ('two spaces', 'Meine  Daten'), ('percent signs', '50% %41 %2F'), ('quotes', '"a" \'b\' `c` $(d)'))):
        folder = on(f'M24{"abcde"[n]}', 'new') / name
        first = plain(folder).split('\n')[0]  # the list of windows is read line by line
        play(f'M24{"abcde"[n]} one file in a folder, the name: {what}', 'new', lambda folder=folder: lay(folder / 'Liste.csv'), lambda: None,
             lambda p, first=first: [plain(w) for w, _ in p.windows] == [first] and not p.started, seconds=25)


def rare_rows():
    """What the file manager hides: a file whose name begins with a dot, and /Volumes, where two files on two volumes have their folder."""
    hidden = on('M25', 'new') / 'Kunden'
    play('M25 one file whose name begins with a dot', 'new', lambda: lay(hidden / '.Liste.csv'), lambda: None, lambda p: p.shows(hidden) and not p.started, seconds=25)
    if not MAC:
        both = on('L16', 'new') / 'Kunden'
        play('L16 two files of two folders', 'new', lambda: [lay(both / 'a/Liste.csv'), lay(both / 'b/Liste.csv')], lambda: None, lambda p: p.shows(both) and not p.started)
        return

    def volume(name):
        image = str(HOME / f'{name}.dmg')
        print('      the volume:        ', run('hdiutil', 'create', '-quiet', '-size', '50m', '-fs', 'APFS', '-volname', name, image), run('hdiutil', 'attach', '-quiet', '-noautoopen', image))
        return lay(VOLUMES / name / 'Liste.csv')
    play('M27a two files, one on another volume: they share "/", and the way to the first is hidden', 'new', lambda: [volume('Eins'), lay(on('M27a', 'new') / 'Kunden/Liste.csv')],
         lambda: None, lambda p: p.shows(pathlib.Path('/')) and not p.started, seconds=25)
    play('M27b two files on two volumes: they share /Volumes, which is hidden', 'new', lambda: [lay(VOLUMES / 'Eins/Zahlen.csv'), volume('Zwei')],
         lambda: None, lambda p: p.shows(VOLUMES) and not p.started, seconds=25)
    for name in ('Eins', 'Zwei'):
        run('hdiutil', 'detach', str(VOLUMES / name))


def aside_rows():
    if not MAC:  # the trial of what is new here
        linux_desktop()
        (pathlib.Path.home() / 'Downloads').mkdir()
        lay(HOME / 'config/user-dirs.dirs', 'XDG_DOWNLOAD_DIR="$HOME/Downloads"\n')
        rare_rows()
        left_behind('L14 what is left behind on a drive that falls silent')
        return
    awkward()
    mac_rows()
    names_in_the_app()
    rare_rows()
    session('M12 two, one, five and one quick presses', 'main', HOME / 'M12/main/files/Kunden', True, quick)
    session('M13 ten single presses, three seconds apart', 'main', HOME / 'M13/main/files/Kunden', True, ten)
    fresh('M16 many starts, two quick presses each', 'main', True)
    session('M17 Finder does not answer for 8, 40 and 100 seconds', 'main', HOME / 'M17/main/files/Kunden', True, patient)
    for presses in (1, 5):
        boxed('M19 Finder is stopped', presses)
    left_behind('M26 what is left behind on a drive that falls silent')
    boxed('M21 Finder shows a drive in the network that has fallen silent', 3, silent_drive, 60)


def again_rows():
    if not MAC:
        linux_desktop()
    row, name = ('M18', 'Kunden') if MAC else ('L12', 'Kunden\\Mai')
    session(f'{row} the file manager has not answered for a while, then it goes on', 'main', HOME / row / 'main/files' / name, True, again)


def fresh_rows():
    if not MAC:
        linux_desktop()
        fresh('L10 many starts, two quick presses each', 'main', True, 6)
        session('L11 the file manager does not answer', 'main', HOME / 'L11/main/files/Kunden\\Mai', False, patient)
        return
    for form in ('main', 'blocking'):
        fresh('M16 many starts, two quick presses each', form, form == 'main')
    for form in ('main', 'blocking', 'bare'):
        session('M17 Finder does not answer', form, HOME / 'M17' / form / 'files/Kunden', False, patient)


def quick_rows():
    if MAC:
        for form, judged in (('main', True), ('blocking', False)):
            session('M12 two, one, five and one quick presses', form, HOME / 'M12' / form / 'files/Kunden', judged, quick)
            session('M13 ten single presses, three seconds apart', form, HOME / 'M13' / form / 'files/Kunden', judged, ten)
        session('M14 a press, and at once a new, large file', 'main', HOME / 'M14/main/files/Kunden', True, next_file)
        for form in ('main', 'blocking', 'bare'):
            session('M15 Finder does not answer', form, HOME / 'M15' / form / 'files/Kunden', False, silent)
    elif WINDOWS:
        session('W16 two, one, five and one quick presses', 'main', HOME / 'W16/main/files/Kunden', True, quick)
        session('W17 a press, and at once a new, large file', 'main', HOME / 'W17/main/files/Kunden', True, next_file)
    else:
        linux_desktop()
        session('L6 two, one, five and one quick presses', 'main', HOME / 'L6/main/files/Kunden', True, quick)
        session('L7 the same with a name that is marked', 'main', HOME / 'L7/main/files/Kunden\\Mai', True, quick)
        session('L8 a press, and at once a new, large file', 'main', HOME / 'L8/main/files/Kunden', True, next_file)
        session('L9 the file manager does not answer, a name that is marked', 'main', HOME / 'L9/main/files/Kunden\\Mai', False, silent)


HOME.mkdir(parents=True)  # a second run needs a new home: nothing is cleared away here
app = program(sys.argv[1]).resolve()
if not (WINDOWS or MAC):
    os.environ.update(XDG_DATA_HOME=str(HOME / 'data'), XDG_CONFIG_HOME=str(HOME / 'config'))
print(f'{platform.platform()}, the app is {app.name}')
if WINDOWS:
    print('Explorer runs:', run('tasklist', '/fi', 'imagename eq explorer.exe', '/nh')[0].split()[:2])
screen = Explorer() if WINDOWS else Finder() if MAC else Thunar()
({'quick': quick_rows, 'fresh': fresh_rows, 'again': again_rows, 'box': box_rows, 'aside': aside_rows}[sys.argv[2]] if sys.argv[2:] else windows_rows if WINDOWS else mac_rows if MAC else linux_rows)()

print()
if WINDOWS and measured:
    for row, call, _, boxes in measured:
        print(f'what Windows says in {row}, {CALLS[call]}: {boxes or "nothing"}')
    ended = [(row, good) for row, call, good, _ in measured if call in ('ended', 'look-ended')]
    print('W6 and W7, a separator behind the folder: ' + ('ALL HOLD, Windows says itself that the folder is gone and starts nothing' if len(ended) == 5 and all(good for _, good in ended)
          else 'does NOT hold: ' + '; '.join(row for row, good in ended if not good)))
print(f'{platform.system()}: ' + ('RED, this does not hold: ' + '; '.join(wrong) if wrong else 'every judged row holds') + (f'; LEFT OUT: {"; ".join(left_out)}' if left_out else ''))
sys.exit(1 if wrong else 0)
