"""What the run needs of Linux (spec §6.4.6): for each start of the app a home, a screen and a session bus of its own, the
hand that moves the pointer there, another program that gives files away, and a desktop whose every program is a stand-in
that notes what it was to open. Places are pixels from the upper left corner of the screen."""
import contextlib
import ctypes
import os
import pathlib
import subprocess
import time
import urllib.parse

WIDE, HIGH = 1280, 860
# As the session bus of the system, but without a word on where services lie. So it starts none: the desktop of this
# machine would answer the app.
BUS = """<busconfig><type>session</type><listen>unix:tmpdir=/tmp</listen><policy context="default">
<allow send_destination="*" eavesdrop="true"/><allow eavesdrop="true"/><allow own="*"/></policy></busconfig>"""
KINDS = ("inode/directory", "text/plain", "text/csv", "text/tab-separated-values", "text/html", "x-scheme-handler/http",
         "x-scheme-handler/https")
VP, UL, I, U = ctypes.c_void_p, ctypes.c_ulong, ctypes.c_int, ctypes.c_uint


class Image(ctypes.Structure):
    _fields_ = [("size", I * 4), ("data", VP)]  # what follows in an XImage is not needed


X, T = ctypes.CDLL("libX11.so.6"), ctypes.CDLL("libXtst.so.6")
for call, gives, *takes in (
        (X.XOpenDisplay, VP, ctypes.c_char_p), (X.XDefaultRootWindow, UL, VP), (X.XCloseDisplay, I, VP),
        (X.XSync, I, VP, I), (X.XGetImage, ctypes.POINTER(Image), VP, UL, I, I, U, U, UL, I), (X.XFree, I, VP),
        (X.XTranslateCoordinates, I, VP, UL, UL, I, I, VP, VP, VP), (X.XFetchName, I, VP, UL, VP),
        (X.XSetErrorHandler, VP, VP), (T.XTestFakeMotionEvent, I, VP, I, I, I, UL),
        (T.XTestFakeButtonEvent, I, VP, U, I, UL)):
    call.restype, call.argtypes = gives, takes
OVERHEARD = ctypes.CFUNCTYPE(I, VP, VP)(lambda display, error: 0)
X.XSetErrorHandler(OVERHEARD)  # a window may be gone before it is asked, and Xlib would end this program for it


def prepare(folder):
    """Builds the program that gives files away."""
    gtk = subprocess.run(["pkg-config", "--cflags", "--libs", "gtk+-3.0"], capture_output=True, text=True, check=True)
    source = pathlib.Path(__file__).with_name("giver.c")
    subprocess.run(["cc", "-Wall", "-o", folder / "giver", source, *gtk.stdout.split()], check=True)


class Desk:
    """A computer of its own for one start of the app. What was started on it ends with `ends`."""

    def __init__(self, folder):
        self.folder, self.documents, self.talk = folder, folder / "home/Documents", folder / "talk"
        for new in (self.documents, folder / "home/Downloads", self.talk, folder / "runtime"):
            new.mkdir(mode=0o700, parents=True)
        entry = f"Type=Application\nName=stand-in\nExec={folder}/stand-in %u\nMimeType={';'.join(KINDS)};\n"
        defaults = "".join(f"{kind}=stand-in.desktop\n" for kind in KINDS)
        for name, text in {
                "bus.xml": BUS,
                "stand-in": f"#!/bin/sh\nprintf '%s\\n' \"$*\" >> '{folder}/opened'\n",
                "home/.local/share/applications/stand-in.desktop": "[Desktop Entry]\n" + entry,
                "home/.config/mimeapps.list": "[Default Applications]\n" + defaults,
                "home/.config/user-dirs.dirs": 'XDG_DOCUMENTS_DIR="$HOME/Documents"\nXDG_DOWNLOAD_DIR="$HOME/Downloads"\n',
        }.items():
            (folder / name).parent.mkdir(parents=True, exist_ok=True)
            (folder / name).write_text(text)
        (folder / "stand-in").chmod(0o755)
        self.env = {"PATH": os.environ["PATH"], "LANG": "C.UTF-8", "HOME": f"{folder}/home",
                    "XDG_RUNTIME_DIR": f"{folder}/runtime"}
        self.pointer, self.let_go = (60, 300), 0.0
        with contextlib.ExitStack() as self.ends:
            screen = "-screen", "0", f"{WIDE}x{HIGH}x24", "-nolisten", "tcp"
            self.env["DISPLAY"] = ":" + self.ready("Xvfb", "-displayfd", "{fd}", *screen)
            bus = f"--config-file={folder}/bus.xml", "--nofork", "--print-address={fd}"
            self.env["DBUS_SESSION_BUS_ADDRESS"] = self.ready("dbus-daemon", *bus)
            self.display = X.XOpenDisplay(self.env["DISPLAY"].encode())
            assert self.display, "the X server lets nobody in"
            self.ends.callback(X.XCloseDisplay, self.display)
            self.root = X.XDefaultRootWindow(self.display)
            self.ends = self.ends.pop_all()

    def run(self, *command, out, **how):
        """Starts a program. What it prints goes into the file `out` of this desk."""
        with open(self.folder / out, "ab") as file:
            how = {"env": self.env, "cwd": self.folder / "home", "stdout": file, "stderr": file} | how
            process = subprocess.Popen(command, **how)
        self.ends.callback(process.wait)
        self.ends.callback(process.kill)
        return process

    def ready(self, *command):
        """Starts a program that says one line on the channel {fd} once it is ready. That line."""
        reads, writes = os.pipe()
        with open(reads, encoding="ascii") as channel:
            self.run(*(word.replace("{fd}", str(writes)) for word in command), out=command[0], pass_fds=[writes])
            os.close(writes)
            line = channel.readline().strip()
        assert line, f"{command[0]} did not start: {self.said(command[0])}"
        return line

    def said(self, name):
        """What is written in a file of this desk so far."""
        file = self.folder / name
        return file.read_text(encoding="utf-8", errors="replace") if file.exists() else ""

    def take(self):
        """The whole screen, four bytes a pixel: blue, green, red and one that means nothing."""
        got = X.XGetImage(self.display, self.root, 0, 0, WIDE, HIGH, 0xffffffff, 2)
        data = ctypes.string_at(got.contents.data, WIDE * HIGH * 4)
        X.XFree(got.contents.data)
        X.XFree(got)
        return data

    def whose(self, x, y):
        """The title of the window that lies on top at this place, or nothing."""
        window, title, unused = UL(), ctypes.c_char_p(), ctypes.byref(I())
        X.XTranslateCoordinates(self.display, self.root, self.root, x, y, unused, unused, ctypes.byref(window))
        if not window.value or not X.XFetchName(self.display, window, ctypes.byref(title)):
            return ""
        said = title.value.decode(errors="replace")
        X.XFree(title)
        return said

    def go(self, x, y, steps=8):
        """The pointer walks there, as a hand does."""
        a, b = self.pointer
        for i in range(1, steps + 1):
            there = round(a + (x - a) * i / steps), round(b + (y - b) * i / steps)
            T.XTestFakeMotionEvent(self.display, -1, *there, 0)
            X.XSync(self.display, 0)
            time.sleep(0.03)
        self.pointer = x, y

    def button(self, down):
        T.XTestFakeButtonEvent(self.display, 1, down, 0)
        X.XSync(self.display, 0)

    def press(self, x, y):
        """One press. Within half a second and 16 px of the last one it would count as the second half of a double click,
        which does nothing on a new screen (spec §5.2), so the hand takes its time."""
        self.go(x, y)
        time.sleep(max(0.05, self.let_go + 0.6 - time.monotonic()))
        self.button(True)
        time.sleep(0.05)
        self.button(False)
        self.let_go = time.monotonic()

    def drag(self, files, x, y):
        """Pulls files together out of the window of another program and lets them go at this place. What that program hears
        goes into the file `heard`."""
        giver = self.folder.parent / "giver", *(file.as_uri() for file in files)
        self.run(*giver, out="heard", stderr=subprocess.DEVNULL)
        end = time.monotonic() + 10
        while self.whose(65, 25) != "giver":
            assert time.monotonic() < end, "the window that gives the files does not come"
            time.sleep(0.02)
        self.go(65, 25)
        self.button(True)
        self.go(95, 40, steps=5)
        self.go(x, y)
        time.sleep(0.15)
        self.button(False)

    def opened(self):
        """What the desktop was asked to open so far. The address of a file counts as its path."""
        lines = self.said("opened").splitlines()
        plain = (urllib.parse.unquote(line[7:]) if line.startswith("file://") else line for line in lines)
        return [os.path.normpath(path) if path.startswith("/") else path for path in plain]
