"""The second probe of P4.108, on a branch that never lands: what do `/usr/bin/open -R <entry>`, as the change calls it, and `/usr/bin/open <folder>`,
as `main` calls it, do on this Mac when something that lies in the folder cannot answer? No app is built for it. It only measures, nothing is judged.

A drive in the network (NFS, of this machine itself) is mounted at /Volumes, beside a healthy one, and a folder of this disk holds a link to it. It
falls silent, one call is made, and then: is the call back, does Finder still answer anybody, which windows are there, what does the screen look like?
Then the drive answers again: does the window come by itself?
Usage: python3 -P .github/probe-finder.py
"""
import base64
import os
import pathlib
import platform
import subprocess
import sys
import time

sys.stdout.reconfigure(encoding='utf-8', line_buffering=True)
HOME, SHARE, VOLUMES = pathlib.Path.home() / 'probe', pathlib.Path('/private/tmp/probe-share'), pathlib.Path('/Volumes')
DEAD, WELL = VOLUMES / 'Tot', VOLUMES / 'Lebt'  # two drives, the first of them the one that falls silent
LINKS = HOME / 'Link'  # a folder of this disk, with a link to that drive, one whose drive is not there any more, and a folder of its own
LIST = """set said to ""
tell application "Finder"
  repeat with w in (get Finder windows)
    try
      set said to said & "window " & (POSIX path of ((target of w) as alias)) & character id 10
    on error
      set said to said & "window named '" & (name of w) & "'" & character id 10
    end try
  end repeat
  repeat with i in (get selection)
    try
      set said to said & "marked " & (POSIX path of (i as alias)) & character id 10
    on error
      set said to said & "marked '" & (name of i) & "'" & character id 10
    end try
  end repeat
end tell
said"""
waiting = []


def call(*command, seconds=10, text=None):
    """Starts a program and looks whether it is back. One that hangs is not waited for: the drive may hold it. (seconds or None, exit, its words)"""
    began = time.time()
    p = subprocess.Popen([str(c) for c in command], stdin=subprocess.PIPE if text else subprocess.DEVNULL, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, start_new_session=True)
    if text:
        p.stdin.write(text.encode())
        p.stdin.close()
    while p.poll() is None and time.time() - began < seconds:
        time.sleep(0.02)
    if p.poll() is None:
        waiting.append((' '.join(map(str, command))[:90], p, began))
        return None, None, ''
    return time.time() - began, p.returncode, p.stdout.read().decode(errors='replace').strip()


def told(*command, seconds=10):
    took, code, words = call(*command, seconds=seconds)
    return f'NOT BACK within {seconds} s' if took is None else f'back after {took:.2f} s, exit {code}{": " + words[-160:] if words else ""}'


def finder():
    took, _, words = call('osascript', '-', text=LIST, seconds=8)
    return 'FINDER ANSWERS NOBODY for 8 s' if took is None else f'answers after {took:.1f} s; ' + (', '.join(words.splitlines()) or 'no window')


def picture(name):
    """The screen, small, as text in the log: no action to upload it is pinned in this repository."""
    file = HOME / f'{name}.jpg'
    call('screencapture', '-x', '-t', 'jpg', file)
    call('sips', '-Z', '1000', '-s', 'formatOptions', '40', file)
    text = base64.b64encode(file.read_bytes()).decode() if file.exists() else ''
    for at in range(0, len(text), 4000):
        print(f'PICTURE {name}: {text[at:at + 4000]}')


def lay(path):
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text('Name\tSum\nMiller\t12.50\n', encoding='utf-8')


def silent():
    call('sudo', 'pfctl', '-E', '-f', '-', text='block drop quick proto tcp from any to any port 2049\nblock drop quick proto udp from any to any port 2049\n')
    time.sleep(5)  # what the system still knows of the drive is a second old at most (actimeo), as with one that has been gone for a while


def back():
    """The drive answers again. How long until Finder does, and what stands on the screen then?"""
    call('sudo', 'pfctl', '-d')
    began, said = time.time(), ''
    while time.time() - began < 120:
        said = finder()
        if not said.startswith('FINDER'):
            break
    print(f'      the drive answers again, {time.time() - began:.0f} s later Finder: {said}')
    for what, p, since in list(waiting):
        if p.poll() is not None:
            waiting.remove((what, p, since))
            print(f'        came back in the end, after {time.time() - since:.0f} s, exit {p.returncode}: {what}')


def scene(name, what, *command, dead=True):
    print(f'\n--- {name} {what}{", the drive silent" if dead else ""}\n      {" ".join(map(str, command))}')
    call('osascript', '-e', 'tell application "Finder" to close every window')
    if dead:
        silent()
    print('      the call:', told(*command))
    print('      Finder at once:', finder())
    time.sleep(8)
    print('      8 s later:', finder())
    picture(name)
    if dead:
        back()


print(platform.platform(), platform.mac_ver()[0])
for n in range(3):
    lay(SHARE / f'Kunden/{n}.tsv')
lay(LINKS / 'Hier/a.tsv')
os.symlink(DEAD / 'Kunden', LINKS / 'Verweis')
os.symlink(VOLUMES / 'gibt es nicht/Kunden', LINKS / 'Leer')
print('the healthy drive:', told('hdiutil', 'create', '-quiet', '-size', '50m', '-fs', 'APFS', '-volname', WELL.name, HOME / 'gut.dmg', seconds=60),
      told('hdiutil', 'attach', '-quiet', '-noautoopen', HOME / 'gut.dmg', seconds=60))
lay(WELL / 'Kunden/b.tsv')
for step in (('sudo', 'sh', '-c', f"echo '{SHARE} -mapall={os.getuid()}:{os.getgid()} -alldirs localhost' > /etc/exports"), ('sudo', 'nfsd', 'enable'),
             ('sudo', 'nfsd', 'start'), ('sudo', 'nfsd', 'update'), ('sudo', 'mkdir', DEAD)):
    print('the drive:', told(*step))
for n in range(1, 25):  # its helper for locks needs a while after the first start
    time.sleep(4)
    said = told('sudo', 'mount', '-t', 'nfs', '-o', 'vers=3,hard,locallocks,resvport,actimeo=1', f'localhost:{SHARE}', DEAD)
    if 'exit 0' in said:
        break
print(f'the drive, try {n}: {said}; in it: {os.listdir(DEAD)}')

scene('A1', 'a link to a folder on the drive', '/usr/bin/open', '-R', LINKS / 'Verweis', dead=False)
scene('A2', 'a link whose drive is not there any more', '/usr/bin/open', '-R', LINKS / 'Leer', dead=False)
scene('A3', 'the first of two drives', '/usr/bin/open', '-R', DEAD, dead=False)
scene('A4', 'the folder of all drives, as main opens it', '/usr/bin/open', VOLUMES, dead=False)
scene('A5', 'two dashes before the path', '/usr/bin/open', '-R', '--', LINKS / 'Hier', dead=False)

print('\n--- Q what the core could ask while the drive is silent')
silent()
for what, command in (('the link itself (symlink_metadata)', ('stat', '-f', '%N', LINKS / 'Verweis')), ('through the link (exists)', ('stat', '-L', '-f', '%N', LINKS / 'Verweis')),
                      ('the drive itself (symlink_metadata)', ('stat', '-f', '%N', DEAD)), ('the names beside the drive', ('ls', '-1f', VOLUMES)), ('the names beside the link', ('ls', '-1f', LINKS))):
    print(f'      {what}: {" | ".join(told(*command, seconds=6).splitlines())}')
back()

scene('K1a', 'the neighbour of the link', '/usr/bin/open', '-R', LINKS / 'Hier')
scene('K1b', 'the folder with the link, as main opens it', '/usr/bin/open', LINKS)
scene('K1c', 'the link', '/usr/bin/open', '-R', LINKS / 'Verweis')
scene('K5a', 'the healthy drive beside it', '/usr/bin/open', '-R', WELL)
scene('K5b', 'the folder of both drives, as main opens it', '/usr/bin/open', VOLUMES)
scene('K5c', 'the silent drive', '/usr/bin/open', '-R', DEAD)
print('\nstill waiting:', [what for what, p, _ in waiting if p.poll() is None] or 'nothing')
print(told('sudo', 'umount', '-f', DEAD))
