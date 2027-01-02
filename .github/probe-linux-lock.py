"""The probe of P4.121, on a branch that never lands: what does the lock of the app do to a foreign program, on each Ubuntu and in each
place a file can lie, and with which few rights does a real program still do its work?

The app starts a foreign program behind three things (src-tauri/src/platform/mod.rs): a network of its own with nothing in it, Landlock for
the files, and a filter for a few system calls. They are set here again, one by one, so that a single piece can be changed. Nothing is
judged: each line says what was tried and what came of it.

Usage: python3 -P .github/probe-linux-lock.py <part> ...
Parts: system calls rules links programs places around delivered; get-programs, get-places, get-around and get-machines fetch what they need
"""
import base64
import ctypes
import grp
import hashlib
import json
import os
import pathlib
import platform
import pwd
import re
import shutil
import signal
import socket
import struct
import subprocess
import sys
import tempfile
import time
import urllib.request

sys.stdout.reconfigure(encoding='utf-8', errors='backslashreplace', line_buffering=True)
ME = pathlib.Path(globals().get('__file__', '/dev/null')).resolve()  # inside a Flatpak or a Snap it comes in over the standard input
HOME = pathlib.Path.home() / 'probe'
LIBC = ctypes.CDLL(None, use_errno=True)
LIBC.syscall.restype = ctypes.c_long
NEW_USER, NEW_NET = 0x10000000, 0x40000000
TRIED = []


def group(title):
    print(f'::group::{title}' if os.environ.get('GITHUB_ACTIONS') else f'\n##### {title}')


def end():
    if os.environ.get('GITHUB_ACTIONS'):
        print('::endgroup::')


def run(*command, seconds=120, root=False, **more):
    """(exit code, what it printed). Never raises: a program that is missing or hangs is an answer too."""
    command = [str(c) for c in command]
    if root and os.geteuid() != 0:
        command = ['sudo', '-n', *command]
    try:
        done = subprocess.run(command, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, timeout=seconds, encoding='utf-8', errors='replace', **more)
    except (OSError, subprocess.TimeoutExpired) as error:
        return -1, f'{type(error).__name__}: {error}'
    return done.returncode, done.stdout.strip()


def get(*packages):
    """Installs packages of the system. A mirror can be slow, so more than one try."""
    group('get ' + ' '.join(packages))
    for n in range(4):
        code, said = run('sh', '-c', 'apt-get update -qq && DEBIAN_FRONTEND=noninteractive apt-get install -y -qq --no-install-recommends ' + ' '.join(packages), root=True, seconds=900)
        if code == 0:
            break
        print(f'  try {n + 1}: exit {code} {said[-400:]}')
        time.sleep(15 * (n + 1))
    end()


def read(path):
    try:
        return pathlib.Path(path).read_text(encoding='utf-8', errors='replace').strip()
    except OSError as error:
        return f'({error.strerror})'


def broke_off(error):
    """Where a part stopped, in one line per step of this script."""
    step = error.__traceback__
    while step:
        if step.tb_frame.f_code.co_filename.endswith(ME.name) or step.tb_frame.f_code.co_filename == '<stdin>':
            print(f'  broke off in {step.tb_frame.f_code.co_name}, line {step.tb_lineno}')
        step = step.tb_next
    print(f'  {why(error)}')


def why(error):
    return error.strerror if isinstance(error, OSError) and error.strerror else f'{type(error).__name__}: {error}'


# ------------------------------------------------------------------------------------------------------------------ the three things
EXECUTE, WRITE_FILE, READ_FILE, READ_DIR = 1, 2, 4, 8
READ = EXECUTE | READ_FILE | READ_DIR
RIGHTS = {0: 0, 1: 13, 2: 14, 3: 15, 4: 15}  # how many rights over files each version of Landlock knows; from the fifth on it is 16
ON_A_FILE = EXECUTE | WRITE_FILE | READ_FILE | 1 << 14 | 1 << 15
NODES = 1 << 6 | 1 << 11  # making device files: nobody converts with that
SYSTEM = ('/usr', '/lib', '/lib64', '/bin', '/sbin', '/etc')
DENIED = {
    'x86_64': (0xC000003E, [101, 155, 165, 166, 246, 248, 249, 250, 298, 308, 310, 311, 320, 321]),
    'aarch64': (0xC00000B7, [39, 40, 41, 104, 117, 217, 218, 219, 241, 268, 270, 271, 280, 294]),
}


class Program(ctypes.Structure):
    _fields_ = [('len', ctypes.c_ushort), ('filter', ctypes.c_void_p)]


def call(number, *args):
    got = LIBC.syscall(ctypes.c_long(number), *args)
    if got < 0:
        raise OSError(ctypes.get_errno(), os.strerror(ctypes.get_errno()))
    return got


def landlock_version():
    try:
        return call(444, None, ctypes.c_size_t(0), ctypes.c_uint(1))
    except OSError as error:
        return f'none ({error.strerror})'


def known(version):
    return (1 << RIGHTS.get(version, 16)) - 1


def fence(grants, version=99):
    """A set of Landlock rules, made before the start as the app makes it. None where this kernel has no Landlock."""
    have = landlock_version()
    if not isinstance(have, int):
        return None
    version = min(version, have)
    rights = known(version)
    limits = struct.pack('<QQQ', rights, 0, 3 if version >= 6 else 0)
    rules = call(444, ctypes.c_char_p(limits), ctypes.c_size_t(24 if version >= 6 else 8), ctypes.c_uint(0))
    for path, access in grants:
        try:
            place = os.open(path, os.O_PATH | os.O_CLOEXEC)
        except FileNotFoundError:
            continue
        access &= rights if os.path.isdir(path) else rights & ON_A_FILE
        call(445, ctypes.c_int(rules), ctypes.c_int(1), ctypes.c_char_p(struct.pack('<Qi', access, place)), ctypes.c_uint(0))
        os.close(place)
    return rules


def sieve():
    """The filter: the listed system calls answer "not permitted", every other one goes through."""
    machine, numbers = DENIED[platform.machine()]
    steps = [(0x20, 0, 0, 4), (0x15, 1, 0, machine), (0x06, 0, 0, 0x7FFF0000), (0x20, 0, 0, 0)]
    steps += [(0x15, len(numbers) - n, 0, number) for n, number in enumerate(numbers)]
    steps += [(0x06, 0, 0, 0x7FFF0000), (0x06, 0, 0, 0x00050000 | 1)]
    code = ctypes.create_string_buffer(b''.join(struct.pack('<HBBI', *step) for step in steps))
    return code, Program(len(steps), ctypes.addressof(code))


def main_grants(program, cwd):
    """What the app gives on main: neither the source nor the result."""
    everything = (1 << 13) - 1
    return [(cwd, everything), ('/dev', READ | WRITE_FILE), ('/proc', READ), (os.path.dirname(program), READ)] + [(p, READ) for p in SYSTEM]


def new_grants(program, cwd, source, result):
    """What it could give instead: the two files, and less of the rest."""
    grants = [(cwd, 0xFFFF & ~EXECUTE & ~NODES), (os.path.dirname(program), READ), ('/proc', READ_FILE | READ_DIR)]
    grants += [('/dev/null', READ_FILE | WRITE_FILE), ('/dev/zero', READ_FILE), ('/dev/random', READ_FILE), ('/dev/urandom', READ_FILE)]
    grants += [(p, READ if p != '/etc' else READ_FILE | READ_DIR) for p in SYSTEM]
    return grants + both(source, result)


def both(source, result):
    return ([(source, READ_FILE)] if source else []) + ([(result, READ_FILE | WRITE_FILE | 1 << 14)] if result else [])


def number_lines():
    return [('setgroups', 'deny'), ('uid_map', f'{os.getuid()} {os.getuid()} 1\n'), ('gid_map', f'{os.getgid()} {os.getgid()} 1\n')]


def write_numbers(pid):
    """Gives the locked program the user's own number instead of 65534. As on main, a refusal is let go; here it is told."""
    said = []
    for name, text in number_lines() if isinstance(pid, str) else pid[1]:
        try:
            with open(f'/proc/{pid if isinstance(pid, str) else pid[0]}/{name}', 'w', encoding='ascii') as file:
                file.write(text)
        except OSError as error:
            said.append(f'{name}: {error.strerror}')
    return said


def locked(do, rules=None, shape='bare', filtered=True, between=None, seconds=90):
    """Runs do(wait) in a child behind the lock and gives back what it returned.
    shape: 'main' one call for user and network, then the child writes its own numbers, as on main; 'bare' the one call alone;
    'parent' the one call, and the program that started it writes the numbers from outside; 'two' the two in a call each; 'none'.
    between: what the starter does while the child waits in wait()."""
    answer, tell = os.pipe()
    ready, say = os.pipe()
    go, start = os.pipe()
    lines = number_lines()
    code, program = sieve()
    sys.stdout.flush()
    pid = os.fork()
    if pid == 0:
        result = {'numbers': []}
        try:
            for fd in (answer, ready, start):
                os.close(fd)

            def wait():
                os.write(say, b'.')
                os.read(go, 1)

            if shape != 'none':
                first = NEW_USER if shape == 'two' else NEW_USER | NEW_NET
                if LIBC.unshare(first) != 0:
                    result['unshare'] = os.strerror(ctypes.get_errno())
                elif shape == 'main':
                    result['numbers'] = write_numbers('self')
                if shape == 'two' and LIBC.unshare(NEW_NET) != 0:
                    result['unshare'] = 'second call: ' + os.strerror(ctypes.get_errno())
                if shape == 'parent':
                    wait()
            if rules is not None:
                LIBC.prctl(38, 1, 0, 0, 0)
                call(446, ctypes.c_int(rules), ctypes.c_uint(0))
            if filtered:
                LIBC.prctl(38, 1, 0, 0, 0)
                if LIBC.prctl(22, 2, ctypes.byref(program), 0, 0) != 0:
                    result['filter'] = os.strerror(ctypes.get_errno())
            result['did'] = do(wait)
        except BaseException as error:  # the child must never go on into the code of its parent
            result['error'] = why(error)
        try:
            os.write(tell, json.dumps(result).encode())
        finally:
            os._exit(0)
    del code
    for fd in (tell, say, go):
        os.close(fd)
    outside = []
    if shape == 'parent' and os.read(ready, 1):
        outside = write_numbers((pid, lines))
        os.write(start, b'.')
    if between and os.read(ready, 1):
        between()
        os.write(start, b'.')
    signal.signal(signal.SIGALRM, lambda *_: os.kill(pid, signal.SIGKILL))
    signal.alarm(seconds)
    said = b''
    while part := os.read(answer, 65536):
        said += part
    signal.alarm(0)
    os.waitpid(pid, 0)
    for fd in (answer, ready, start):
        os.close(fd)
    found = json.loads(said) if said else {'error': f'nothing came back within {seconds} s'}
    found['numbers'] = found.get('numbers', []) + outside
    return found


def trying(*tries):
    """{what: 'yes' or the reason}, each try on its own."""
    found = {}
    for what, do in tries:
        try:
            said = do()
            found[what] = 'yes' if said is None else str(said)
        except Exception as error:  # noqa: BLE001 - whatever comes is the answer
            found[what] = why(error)
    return found


def table(title, columns):
    """columns: {name: {row: cell}}"""
    print(f'\n{title}')
    rows = list(dict.fromkeys(row for column in columns.values() for row in column))
    widths = [max(len(name), *(len(str(column.get(row, '-'))) for row in rows)) for name, column in columns.items()]
    left = max(map(len, rows))
    print('  ' + ' ' * left + ''.join(f' | {name:{w}}' for name, w in zip(columns, widths)))
    for row in rows:
        print(f'  {row:{left}}' + ''.join(f' | {str(column.get(row, "-")):{w}}' for column, w in zip(columns.values(), widths)))


# ------------------------------------------------------------------------------------------------------------------------- the system
def system():
    group('system')
    print('kernel', platform.release(), platform.machine(), '|', dict(line.split('=', 1) for line in read('/etc/os-release').splitlines() if '=' in line).get('PRETTY_NAME'))
    for name in ('kernel/apparmor_restrict_unprivileged_userns', 'kernel/apparmor_restrict_unprivileged_unconfined', 'kernel/unprivileged_userns_clone', 'user/max_user_namespaces', 'kernel/overflowuid'):
        print(f'  /proc/sys/{name}: {read("/proc/sys/" + name)}')
    print('  security modules:', read('/sys/kernel/security/lsm'), '| the profile Ubuntu has for this:', 'there' if os.path.exists('/etc/apparmor.d/unprivileged_userns') else 'not there')
    print('  Landlock version:', landlock_version())
    status = dict(line.split(':\t', 1) for line in read('/proc/self/status').splitlines() if ':\t' in line)
    print('  this process: uid', os.getuid(), '| label', read('/proc/self/attr/current') or '-', '| NoNewPrivs', status.get('NoNewPrivs'), '| Seccomp', status.get('Seccomp'), '| filters', status.get('Seccomp_filters'), '| CapEff', status.get('CapEff'))
    end()


def own_address():
    with socket.socket(socket.AF_INET, socket.SOCK_DGRAM) as s:
        s.connect(('192.0.2.1', 9))
        return s.getsockname()[0]


def kernel_log():
    return run('dmesg', root=True)[1].splitlines()


def calls():
    """Which way of asking for the network lock works, and who the program is then."""
    group('calls: the network lock and the number of the user')
    listen = socket.create_server(('0.0.0.0', 0))
    port = listen.getsockname()[1]
    goals = [('127.0.0.1', '127.0.0.1', port)]
    for name, find in (('this computer, by its address in the network', own_address), ('another computer', lambda: socket.gethostbyname('github.com'))):
        try:
            goals.append((name, find(), port if 'this' in name else 443))
        except OSError as error:
            print(f'  {name}: not to be had here ({why(error)})')
    room = pathlib.Path(tempfile.mkdtemp(dir=fresh('calls')))
    (room / 'mine').write_text('x', encoding='utf-8')
    (room / 'mine').chmod(0o600)

    def reach(address, to):
        with socket.create_connection((address, to), timeout=8):
            return 'CONNECTED'

    def do(_):
        status = dict(line.split(':\t', 1) for line in read('/proc/self/status').splitlines() if ':\t' in line)

        def person():
            return pwd.getpwuid(os.getuid()).pw_name + ', home ' + pwd.getpwuid(os.getuid()).pw_dir

        return {
            'uid, gid': f'{os.getuid()}, {os.getgid()}', 'network': os.readlink('/proc/self/ns/net'), 'label': read('/proc/self/attr/current') or '-',
            'Seccomp, filters': f'{status.get("Seccomp")}, {status.get("Seccomp_filters")}',
            **trying(('is, by the list of users', person), ('its own file belongs to', lambda: os.stat(room / 'mine').st_uid), ('a file of root belongs to', lambda: os.stat('/etc/passwd').st_uid),
                     ('reads its own file (0600)', lambda: (room / 'mine').read_text() and None), ('makes a file in its own folder (0700)', lambda: (room / f'new-{os.getpid()}').write_text('x') and None),
                     *((name, lambda a=address, p=to: reach(a, p)) for name, address, to in goals)),
        }

    columns = {}
    for shape in ('none', 'main', 'bare', 'parent', 'two'):
        before = kernel_log()
        got = locked(do, shape=shape, filtered=shape != 'none')
        time.sleep(0.3)
        news = [line for line in kernel_log() if line not in before and 'apparmor' in line]
        column = got.get('did') or {}
        column['network'] = 'its own' if column.get('network') not in (None, os.readlink('/proc/self/ns/net')) else 'the common one'
        column['asking for it'] = got.get('unshare', 'yes' if shape != 'none' else '-')
        column['writing its number'] = '; '.join(got['numbers']) or ('yes' if shape in ('main', 'parent') and 'unshare' not in got else '-')
        column['the filter'] = got.get('filter', 'set' if shape != 'none' else '-')
        column['lines in the kernel log'] = len(news)
        if 'error' in got:
            column['error'] = got['error']
        columns[shape] = column
        for line in news[:6]:
            print(f'    {shape}: ' + re.sub(r'^\[.*?\] |audit: type=\S+ audit\(\S+\): |pid=\d+ ', '', line)[:230])
    table('none = no lock; main = one call, then the numbers from inside; bare = the one call alone; parent = the numbers from outside; two = two calls', columns)
    listen.close()
    end()


# ------------------------------------------------------------------------------------------------------------------- the rules for files
def fresh(name):
    place = HOME / name
    if place.exists():
        run('chmod', '-R', 'u+rwX', place)
        shutil.rmtree(place, ignore_errors=True)
    place.mkdir(parents=True)
    return place


def furnish(folder):
    """A folder as people have it: the source, the file beside it, and the result the app has begun."""
    folder = pathlib.Path(folder)
    (folder / 'Notiz für Oma.md').write_text('# Notiz\n\nLiebe Grüße\n', encoding='utf-8')
    (folder / 'Kontoauszug.txt').write_text('nobody asked for this one\n', encoding='utf-8')
    part = folder / '.convertia-a-b-0-x.part'
    os.close(os.open(part, os.O_WRONLY | os.O_CREAT | os.O_EXCL, 0o600))
    return folder / 'Notiz für Oma.md', folder / 'Kontoauszug.txt', part


def write(path, text):
    with open(os.open(path, os.O_WRONLY | os.O_CREAT | os.O_TRUNC, 0o666), 'w', encoding='utf-8') as file:
        file.write(text)


def rules():
    """What the rules let through: those of main, those of main with the two files, and the narrower ones."""
    group('rules: the source, the result and the file beside them')
    columns = {}
    app = fresh('App')
    (app / 'program').write_text('x', encoding='utf-8')
    for name in ('no lock', 'as on main', 'main and the two files', 'narrower'):
        source, beside, part = furnish(fresh('Omas Rezepte'))
        cwd = fresh('scratch')
        grants = {'as on main': main_grants(app / 'program', cwd), 'main and the two files': main_grants(app / 'program', cwd) + both(source, part), 'narrower': new_grants(app / 'program', cwd, source, part)}.get(name)

        def do(_, source=source, beside=beside, part=part, cwd=cwd):
            def order():
                (cwd / 'a').mkdir()
                (cwd / 'b').mkdir()
                (cwd / 'a/file').write_text('x')
                os.rename(cwd / 'a/file', cwd / 'b/file')
                shutil.rmtree(cwd / 'b')

            return trying(
                ('reads the source', lambda: source.read_text() and None), ('writes the result', lambda: write(part, 'done')), ('reads the result again', lambda: part.read_text() and None),
                ('working folder: makes, moves, deletes', order), ('own folder: reads', lambda: (app / 'program').read_text() and None), ('own folder: writes', lambda: write(app / 'program', 'y')),
                ('beside: reads', lambda: beside.read_text() and None), ('beside: writes', lambda: write(beside, 'y')), ('beside: deletes', lambda: beside.unlink()),
                ('beside: makes a new file', lambda: write(source.parent / 'new.txt', 'y')), ('lists the folder', lambda: os.listdir(source.parent) and None), ('changes the source', lambda: write(source, 'y')),
                ('/dev/null, /dev/urandom', lambda: (write('/dev/null', 'x'), open('/dev/urandom', 'rb').read(4)) and None), ('starts /bin/sh', lambda: 'no' if run('/bin/sh', '-c', 'exit 0')[0] else None))

        got = locked(do, fence(grants, 99 if name == 'narrower' else 1) if grants else None, shape='none' if name == 'no lock' else 'bare', filtered=name != 'no lock')
        columns[name] = got.get('did') or {'error': got.get('error')}
    table('yes = it can; else what the system says to it', columns)
    end()


def links():
    """A path that leads over a link, and a source that is saved anew between the rule and the opening."""
    group('links')
    columns = {}
    for name in ('the source is a link', 'the folder is a link', 'saved anew meanwhile'):
        folder = fresh('Omas Rezepte')
        source, beside, part = furnish(folder)
        other = fresh('Links')
        if name == 'the source is a link':
            (other / 'Notiz.md').symlink_to(source)
            source = other / 'Notiz.md'
        elif name == 'the folder is a link':
            (other / 'Rezepte').symlink_to(folder)
            source, beside, part = (other / 'Rezepte' / p.name for p in (source, beside, part))
        cwd = fresh('scratch')

        def anew(source=source):
            (source.parent / 'new').write_text('saved anew', encoding='utf-8')
            os.replace(source.parent / 'new', source)

        def do(wait, source=source, beside=beside, part=part):
            wait()
            return trying(('reads the source', lambda: source.read_text() and None), ('writes the result', lambda: write(part, 'done')), ('beside: reads', lambda: beside.read_text() and None))

        got = locked(do, fence(new_grants('/bin/sh', cwd, source, part)), between=anew if name.startswith('saved') else lambda: None)
        columns[name] = got.get('did') or {'error': got.get('error')}
    table('the narrower rules', columns)
    end()


# ------------------------------------------------------------------------------------------------------------------------ real programs
PANDOC = 'https://github.com/jgm/pandoc/releases/download/3.2/pandoc-3.2-linux-amd64.tar.gz'
PANDOC_SHA256 = 'ea3f96dde56ae1577c81184694b8576d8efec52e168ce49a6e7df1441f428289'


def pandoc():
    """pandoc 3.2 in a folder of its own, its bytes checked."""
    place = HOME / 'App' / 'pandoc'
    if not place.exists():
        archive = HOME / 'pandoc.tar.gz'
        HOME.mkdir(parents=True, exist_ok=True)
        code, said = run('curl', '-fsSL', '--retry', '4', '-o', archive, PANDOC, seconds=300)
        found = hashlib.sha256(archive.read_bytes()).hexdigest() if code == 0 else said
        if found != PANDOC_SHA256:
            raise RuntimeError(f'pandoc is not what it should be: {found}')
        run('tar', '-xzf', archive, '-C', HOME)
        place.parent.mkdir(parents=True, exist_ok=True)
        shutil.move(HOME / 'pandoc-3.2/bin/pandoc', place)
    return place


def pdf(text):
    """The smallest page with words on it."""
    parts = [b'<</Type/Catalog/Pages 2 0 R>>', b'<</Type/Pages/Kids[3 0 R]/Count 1>>', b'<</Type/Page/Parent 2 0 R/MediaBox[0 0 300 200]/Contents 4 0 R/Resources<</Font<</F 5 0 R>>>>>>', None, b'<</Type/Font/Subtype/Type1/BaseFont/Helvetica>>']
    stream = f'BT /F 18 Tf 20 100 Td ({text}) Tj ET'.encode()
    parts[3] = b'<</Length %d>>stream\n%s\nendstream' % (len(stream), stream)
    out, places = b'%PDF-1.4\n', []
    for n, part in enumerate(parts, 1):
        places.append(len(out))
        out += b'%d 0 obj%s endobj\n' % (n, part)
    start = len(out)
    out += b'xref\n0 6\n0000000000 65535 f \n' + b''.join(b'%010d 00000 n \n' % p for p in places)
    return out + b'trailer<</Size 6/Root 1 0 R>>\nstartxref\n%d\n%%%%EOF\n' % start


def samples(folder):
    folder.mkdir(parents=True, exist_ok=True)
    (folder / 'Notiz für Oma.md').write_text('# Notiz für Oma\n\nLiebe Grüße, **bis Sonntag**.\n\n| Zutat | Menge |\n|---|---|\n| Äpfel | 5 |\n| Süßrahm | 200 g |\n', encoding='utf-8')
    (folder / 'Seite.pdf').write_bytes(pdf('Hallo Lissabon'))
    (folder / 'Brief.rtf').write_text('{\\rtf1\\ansi\\deff0{\\fonttbl{\\f0 Times New Roman;}}\\f0\\fs24 Liebe Gr\\u252?\\u223?e aus Lissabon\\par}', encoding='ascii')
    quiet = ('ffmpeg', '-nostdin', '-hide_banner', '-loglevel', 'error', '-y')
    for made in ((*quiet, '-f', 'lavfi', '-i', 'sine=440:d=3', folder / 'Ton.wav'), (*quiet, '-f', 'lavfi', '-i', 'testsrc=d=3:s=320x240:r=25', '-f', 'lavfi', '-i', 'sine=440:d=3', '-c:v', 'libx264', '-pix_fmt', 'yuv420p', '-c:a', 'aac', folder / 'Film.mkv'),
                 (*quiet, '-f', 'lavfi', '-i', 'testsrc=s=1600x1200', '-frames:v', '1', folder / 'Bild.jpg')):
        code, said = run(*made)
        if code:
            print('  a sample is missing:', said[:200])


def commands():
    """name: (program, words before the paths, where source and result stand, source, more environment)."""
    ff = ['-nostdin', '-hide_banner', '-loglevel', 'error', '-y', '-protocol_whitelist', 'file,pipe', '-i', '{source}']
    office = shutil.which('soffice.bin') or '/usr/lib/libreoffice/program/soffice.bin'
    return {
        'pandoc MD to HTML': (str(pandoc()), ['--sandbox', '-f', 'gfm', '-t', 'html', '--standalone', '--embed-resources', '--wrap=preserve', '--resource-path', '{cwd}', '-o', '{result}', '{source}'], 'Notiz für Oma.md'),
        'pandoc, who has an own template': (str(pandoc()), ['--sandbox', '-f', 'gfm', '-t', 'html', '--standalone', '--embed-resources', '-o', '{result}', '{source}'], 'Notiz für Oma.md'),
        'ffprobe': ('/usr/bin/ffprobe', ['-v', 'error', '-print_format', 'json', '-show_streams', '-show_format', '{source}'], 'Film.mkv'),
        'FFmpeg WAV to MP3': ('/usr/bin/ffmpeg', [*ff, '-c:a', 'libmp3lame', '-q:a', '2', '-f', 'mp3', '{result}'], 'Ton.wav'),
        'FFmpeg MKV to MP4 (faststart)': ('/usr/bin/ffmpeg', [*ff, '-c', 'copy', '-movflags', '+faststart', '-f', 'mp4', '{result}'], 'Film.mkv'),
        'FFmpeg MKV to GIF': ('/usr/bin/ffmpeg', [*ff, '-vf', 'fps=12,scale=240:-1,split[a][b];[a]palettegen[p];[b][p]paletteuse', '-f', 'gif', '{result}'], 'Film.mkv'),
        'vips JPG to PNG': ('/usr/bin/vips', ['pngsave', '{source}', '{result}'], 'Bild.jpg'),
        'vips JPG to TIFF': ('/usr/bin/vips', ['tiffsave', '{source}', '{result}'], 'Bild.jpg'),
        'vips JPG to WEBP': ('/usr/bin/vips', ['webpsave', '{source}', '{result}'], 'Bild.jpg'),
        'pdftotext': ('/usr/bin/pdftotext', ['-enc', 'UTF-8', '-eol', 'unix', '{source}', '{result}'], 'Seite.pdf'),
        'LibreOffice, its socket in the working folder': (os.path.realpath(office), ['--headless', '--norestore', '--nolockcheck', '--nodefault', '--nofirststartwizard', '-env:UserInstallation=file://{cwd}/profile', '-env:OSL_SOCKET_PATH={cwd}', '--convert-to', 'pdf:writer_pdf_Export', '--outdir', '{cwd}/out', '{source}'], 'Brief.rtf'),
        'LibreOffice RTF to PDF': (os.path.realpath(office), ['--headless', '--norestore', '--nolockcheck', '--nodefault', '--nofirststartwizard', '-env:UserInstallation=file://{cwd}/profile', '--convert-to', 'pdf:writer_pdf_Export', '--outdir', '{cwd}/out', '{source}'], 'Brief.rtf'),
    }


def own_template(there):
    """The template of somebody who uses pandoc themselves, in their home folder."""
    place = pathlib.Path(pwd.getpwuid(os.getuid()).pw_dir) / '.local/share/pandoc/templates'
    if there:
        place.mkdir(parents=True, exist_ok=True)
        (place / 'default.html5').write_text(run(pandoc(), '-D', 'html5')[1].replace('</body>', '<p>MY OWN TEMPLATE</p></body>'), encoding='utf-8')
    elif (place / 'default.html5').exists():
        (place / 'default.html5').unlink()


def play(name, how, grants_of=new_grants, shape='bare', change=None):
    """One real program, once. how: 'free' or 'locked'. Gives (what came of it, sha of the result)."""
    own_template('own template' in name)
    program, words, wanted = commands()[name]
    if not os.path.exists(program):
        return 'not on this system', ''
    place, cwd = fresh('Omas Rezepte'), fresh('scratch')
    source = place / wanted
    shutil.copy(HOME / 'samples' / wanted, source)
    result = place / '.convertia-a-b-0-x.part'
    os.close(os.open(result, os.O_WRONLY | os.O_CREAT | os.O_EXCL, 0o600))
    (cwd / 'out').mkdir()
    argv = [program] + [w.format(source=source, result=result, cwd=cwd) for w in words]
    env = {'TMPDIR': str(cwd), 'LC_ALL': 'C.UTF-8'}
    if 'Office' in name:
        env['HOME'] = str(cwd)
    grants = grants_of(program, cwd, source, result) if grants_of is new_grants else grants_of(program, cwd)
    if change:
        grants = change(grants, program)
    with open('/dev/null', 'rb') as nothing, open(HOME / 'out.txt', 'wb') as out, open(HOME / 'err.txt', 'wb') as err:
        def do(_):
            os.chdir(cwd)
            process = subprocess.Popen(argv, env=env, stdin=nothing, stdout=out, stderr=err, start_new_session=True)
            try:
                return process.wait(45)
            except subprocess.TimeoutExpired:
                os.killpg(process.pid, signal.SIGKILL)
                return 'hangs'

        got = locked(do, None if how == 'free' else fence(grants, 1 if grants_of is main_grants else 99), shape='none' if how == 'free' else shape, filtered=how != 'free')
    if 'Office' in name:
        found = sorted((cwd / 'out').glob('*.pdf'))
        data = found[0].read_bytes() if found else b''
    elif 'probe' in name:
        data = (HOME / 'out.txt').read_bytes()
    else:
        data = result.read_bytes()
    first = next((line for line in read(HOME / 'err.txt').splitlines() if line.strip()), '')
    exit_code = got.get('did', got.get('error'))
    if exit_code == 0 and data:
        return f'works, {len(data)} bytes' + (', with the own template' if b'MY OWN TEMPLATE' in data else ''), hashlib.sha256(data).hexdigest()
    return f'FAILS ({exit_code}, {len(data)} bytes) {first}'[:150], ''


def without(prefix):
    return lambda grants, program: [(p, a) for p, a in grants if not str(p).startswith(prefix)]


def starts_nothing_else(grants, program):
    """The system's folders are there to read; only the program itself and what loads it may be started."""
    loader = next((os.path.realpath(p) for p in ('/lib64/ld-linux-x86-64.so.2', '/lib/ld-linux-aarch64.so.1') if os.path.exists(p)), None)
    grants = [(p, a & ~EXECUTE if p in SYSTEM else a) for p, a in grants]
    grants = [(p, a & ~EXECUTE if str(p) == os.path.dirname(program) and str(p).startswith('/usr') else a) for p, a in grants]
    return grants + [(program, READ_FILE | EXECUTE)] + ([(loader, READ_FILE | EXECUTE)] if loader else [])


def programs():
    """The programs we mean to bundle, in the versions this system has (pandoc: ours), behind each lock."""
    group('programs: do they still do their work')
    samples(HOME / 'samples')
    names = list(commands())
    ways = {'locked as on main': dict(grants_of=main_grants, shape='main'), 'narrower, as 65534': dict(shape='bare'), 'narrower, own number': dict(shape='parent')}
    cuts = {'no /proc': without('/proc'), 'no /etc': without('/etc'), 'no device': without('/dev'), 'starts nothing else': starts_nothing_else,
            'no system folder': lambda grants, program: [(p, a) for p, a in grants if p not in SYSTEM]}
    free, columns, narrower, log = {}, {way: {} for way in ways}, {cut: {} for cut in cuts}, {}
    for name in names:
        said, free[name] = play(name, 'free')
        if not free[name]:
            print(f'  {name}: without any lock: {said}')
            continue
        for way, more in ways.items():
            before = kernel_log()
            said, sha = play(name, 'locked', **more)
            for line in kernel_log():
                if line not in before and 'apparmor' in line:
                    found = re.search(r'apparmor="(\w+)" operation="(\w+)"(?:.*?(capname="\w+"))?', line)
                    key = way + ': ' + (' '.join(filter(None, found.groups())) if found else line[:120])
                    log[key] = log.get(key, 0) + 1
            columns[way][name] = said + (', the same bytes' if sha and sha == free[name] else ', other bytes' if sha else '')
        for cut, change in cuts.items():
            said, sha = play(name, 'locked', change=change)
            narrower[cut][name] = 'works' if sha else said[:70]
    table('against the same run without any lock (other bytes: the program writes the time into its file)', columns)
    table('the narrower lock with one thing less', narrower)
    print('\nwhat the kernel wrote into its log meanwhile:', '; '.join(f'{k} ({n})' for k, n in sorted(log.items())) or 'nothing')
    end()
    group('programs: what they open besides their two files, their own folder and the working folder; how they open the result')
    for name in names:
        opened(name)
    end()


def opened(name):
    program, words, wanted = commands()[name]
    if not os.path.exists(program):
        return
    place, cwd = fresh('Omas Rezepte'), fresh('scratch')
    source, result, log = place / wanted, place / '.convertia-a-b-0-x.part', HOME / 'strace.txt'
    shutil.copy(HOME / 'samples' / wanted, source)
    result.touch()
    (cwd / 'out').mkdir()
    argv = [program] + [w.format(source=source, result=result, cwd=cwd) for w in words]
    code, said = run('strace', '-f', '-qq', '-s', '200', '-e', 'trace=%file,ftruncate,fchmod,fchown,socket,connect', '-o', log, *argv, seconds=200, cwd=cwd, env={'TMPDIR': str(cwd), 'LC_ALL': 'C.UTF-8', 'HOME': str(cwd), 'PATH': '/usr/bin'} if 'Office' in name else {'TMPDIR': str(cwd), 'LC_ALL': 'C.UTF-8'})
    lines = read(log).splitlines()
    print(f'\n{name}: exit {code} {said[:120]}')
    many, single, kinds = {}, {}, {}
    for line in lines:
        what = re.match(r'\d+\s+(\w+)\((.*)', line)
        if not what:
            continue
        verb, rest = what.groups()
        kinds[verb] = kinds.get(verb, 0) + 1
        path = re.search(r'"((?:[^"\\]|\\.)*)"', rest)
        path = path.group(1).encode('latin-1', 'backslashreplace').decode('unicode_escape').encode('latin-1', 'replace').decode('utf-8', 'replace') if path else ''
        if path == str(result):
            print('    the result:', re.sub(r'"[^"]*"', '…', line.split(None, 1)[1])[:150])
        elif verb in ('open', 'openat', 'openat2', 'creat', 'execve') and ' = -1' not in line and not path.startswith((str(place), str(cwd), os.path.dirname(program) if 'App' in program else '/none')):
            real = os.path.normpath(path)
            home = next((p for p in ('/usr/lib', '/lib', '/usr/share', '/usr/bin') if real.startswith(p + '/')), None)
            if home:
                key = '/'.join(real.split('/')[:4]) if home == '/usr/share' else home
                many[key] = many.get(key, 0) + 1
            else:
                single[real] = single.get(real, 0) + 1
    print('    many:', ', '.join(f'{k} ({n})' for k, n in sorted(many.items())) or '-')
    print('    single:', ', '.join(sorted(single))[:900] or '-')
    print('    calls that change something:', ', '.join(f'{k} {n}' for k, n in sorted(kinds.items()) if k in ('creat', 'truncate', 'ftruncate', 'unlink', 'unlinkat', 'rename', 'renameat', 'renameat2', 'link', 'linkat', 'symlink', 'symlinkat', 'mkdir', 'mkdirat', 'rmdir', 'chmod', 'fchmod', 'fchmodat', 'fchmodat2', 'chown', 'fchown', 'lchown', 'fchownat', 'utime', 'utimes', 'utimensat', 'futimesat', 'setxattr', 'lsetxattr', 'socket', 'connect', 'mknod', 'mknodat')) or '-')


# ------------------------------------------------------------------------------------------------------------------------ the places
def disk(kind, make, options='', size=600):
    """A file as a disk of that kind, mounted where I may write."""
    def up():
        image, place = HOME / f'{kind}.img', pathlib.Path('/mnt') / f'probe-{kind}'
        run('truncate', '-s', f'{size}M', image)
        code, said = run(*make, image, root=True)
        if code:
            return None, f'{make[0]}: {said[-160:]}'
        run('mkdir', '-p', place, root=True)
        owner = f'uid={os.getuid()},gid={os.getgid()}'
        code, said = run('mount', '-o', ','.join(filter(None, ['loop', options.format(owner=owner)])), *(['-t', kind] if kind != 'ntfs-3g' else ['-t', 'ntfs-3g']), image, place, root=True)
        if code:
            return None, said[-200:]
        run('chown', f'{os.getuid()}:{os.getgid()}', place, root=True)
        return place, ''
    return up


def network_drive(kind, options):
    def up():
        share, place = pathlib.Path('/srv') / f'probe-{kind}', pathlib.Path('/mnt') / f'probe-{kind}{abs(hash(options)) % 1000}'
        run('mkdir', '-p', share, place, root=True)
        run('chown', f'{os.getuid()}:{os.getgid()}', share, root=True)
        if kind == 'nfs':
            run('sh', '-c', f'echo "{share} 127.0.0.1(rw,sync,no_subtree_check,insecure)" > /etc/exports.d/probe.exports || (mkdir -p /etc/exports.d && echo "{share} 127.0.0.1(rw,sync,no_subtree_check,insecure)" > /etc/exports.d/probe.exports)', root=True)
            run('systemctl', 'restart', 'nfs-kernel-server', root=True)
            code, said = run('exportfs', '-ra', root=True)
            code, said = run('mount', '-t', 'nfs', '-o', options, f'127.0.0.1:{share}', place, root=True, seconds=60)
        else:
            user = pwd.getpwuid(os.getuid()).pw_name
            (HOME / 'smb.conf').write_text(f'[global]\nmap to guest = Bad User\nserver min protocol = SMB2\n[probe]\npath = {share}\nguest ok = yes\nread only = no\nforce user = {user}\n', encoding='utf-8')
            run('cp', HOME / 'smb.conf', '/etc/samba/smb.conf', root=True)
            run('systemctl', 'restart', 'smbd', root=True)
            time.sleep(2)
            code, said = run('mount', '-t', 'cifs', '-o', f'guest,uid={os.getuid()},gid={os.getgid()},{options}'.rstrip(','), '//127.0.0.1/probe', place, root=True, seconds=60)
        return (None, said[-200:]) if code else (place, '')
    return up


def bound():
    """A folder shown a second time by a program of the user (FUSE), as sshfs and encrypted folders do it."""
    real, place = fresh('bound-real'), fresh('bound')
    code, said = run('bindfs', real, place)
    return (None, said[-200:]) if code else (place, '')


def memory():
    place = pathlib.Path('/mnt/probe-tmpfs')
    run('mkdir', '-p', place, root=True)
    code, said = run('mount', '-t', 'tmpfs', '-o', f'uid={os.getuid()},gid={os.getgid()}', 'tmpfs', place, root=True)
    return (None, said) if code else (place, '')


def live_stick():
    """The home folder of a system started from a stick: one layer over another."""
    base, place = pathlib.Path('/mnt/probe-layers'), pathlib.Path('/mnt/probe-overlay')
    run('mkdir', '-p', base, place, root=True)
    run('mount', '-t', 'tmpfs', 'tmpfs', base, root=True)
    run('mkdir', '-p', base / 'low', base / 'up', base / 'work', root=True)
    run('chown', '-R', f'{os.getuid()}:{os.getgid()}', base, root=True)
    code, said = run('mount', '-t', 'overlay', '-o', f'lowerdir={base}/low,upperdir={base}/up,workdir={base}/work', 'overlay', place, root=True)
    return (None, said) if code else (place, '')


def places():
    group('places: does a rule for a single file hold where people keep their files')
    HOME.mkdir(parents=True, exist_ok=True)
    kinds = {
        'home folder (ext4)': lambda: (fresh('home'), ''), 'tmpfs': memory, 'overlay (live system)': live_stick, 'btrfs': disk('btrfs', ('mkfs.btrfs', '-q', '-f')), 'xfs': disk('xfs', ('mkfs.xfs', '-q', '-f')),
        'stick, FAT32': disk('vfat', ('mkfs.vfat', '-F', '32'), '{owner}'), 'stick, exFAT': disk('exfat', ('mkfs.exfat',), '{owner}'), 'stick, NTFS (kernel)': disk('ntfs3', ('mkfs.ntfs', '-F', '-Q'), '{owner}'),
        'stick, NTFS (ntfs-3g)': disk('ntfs-3g', ('mkfs.ntfs', '-F', '-Q'), '{owner}'), 'FUSE (bindfs)': bound,
        'NFS 4.2': network_drive('nfs', 'vers=4.2,soft,timeo=50'), 'NFS 3': network_drive('nfs', 'vers=3,soft,timeo=50,nolock'),
        'SMB': network_drive('smb', 'vers=3.1.1'), 'SMB, no numbers from the server': network_drive('smb', 'vers=3.1.1,noserverino'),
    }
    columns = {}
    for name, up in kinds.items():
        place, bad = up()
        if place is None:
            columns[name] = {'kind': 'cannot be set up here'}
            print(f'  {name}: cannot be set up here: ' + re.sub(r'\s+', ' ', bad)[-200:])
            continue
        columns[name] = try_place(place)
    names = list(columns)
    for n in range(0, len(names), 5):
        table('the narrower rules; "later" after the memory of the system was emptied and five seconds have passed', {k: columns[k] for k in names[n:n + 5]})
    end()
    session = pathlib.Path(f'/run/user/{os.getuid()}')
    run('sh', '-c', f'mkdir -p {session} && chown {os.getuid()}:{os.getgid()} {session} && chmod 700 {session}', root=True)
    print(run('dbus-run-session', '--', sys.executable, '-P', ME, 'file-manager', seconds=200, env={**os.environ, 'XDG_RUNTIME_DIR': str(session)})[1])
    group('places: a program folder on a stick, in the home folder and in the mounted file of an AppImage')
    app_places()
    end()


def file_manager():
    """A share as the file manager of GNOME opens it: a folder under /run/user. It wants a session of its own, and the share of `places`."""
    group('places: a share opened in the file manager')
    code, said = run('gio', 'mount', '-a', 'smb://127.0.0.1/probe', seconds=60)
    place = pathlib.Path(os.environ['XDG_RUNTIME_DIR']) / 'gvfs/smb-share:server=127.0.0.1,share=probe'
    for _ in range(20):
        if place.is_dir():
            table('the narrower rules', {'share in the file manager': try_place(place)})
            break
        time.sleep(1)
    else:
        print(f'  not there: exit {code} {said[-300:]}', os.listdir(place.parent) if place.parent.is_dir() else 'and no folder for it')
    run('gio', 'mount', '-u', 'smb://127.0.0.1/probe', seconds=30)
    end()


def try_place(place):
    place = pathlib.Path(place) / 'Omas Rezepte'
    try:
        shutil.rmtree(place, ignore_errors=True)
        place.mkdir()
        source, beside, part = furnish(place)
        rules_here = fence(new_grants('/bin/sh', fresh('scratch'), source, part))
    except OSError as error:
        return {'rules can be made': why(error)}

    def do(wait):
        def again():
            with open(part, 'r+', encoding='utf-8') as file:
                file.seek(0, 2)
                file.write(', twice')

        now = trying(('reads the source', lambda: source.read_text() and None), ('writes the result', lambda: write(part, 'done')), ('reads the result again', lambda: part.read_text() and None),
                     ('beside: reads', lambda: beside.read_text() and None), ('lists the folder', lambda: os.listdir(place) and None), ('beside: makes a new file', lambda: write(place / 'new.txt', 'y')))
        wait()
        later = trying(('later: reads the source', lambda: source.read_text() and None), ('later: opens the result again', again))
        return {**now, **later}

    def pause():
        run('sh', '-c', 'sync; echo 3 > /proc/sys/vm/drop_caches', root=True)
        time.sleep(5)

    got = locked(do, rules_here, between=pause)
    found = got.get('did') or {'error': got.get('error')}
    found['kind'] = run('stat', '-f', '-c', '%T', place)[1][:20]
    found['the starter finds the result'] = read(part) == 'done, twice' or read(part)[:30]
    return found


def app_places():
    real = pandoc()
    samples(HOME / 'samples')

    def squashed():
        code, said = run('mksquashfs', real.parent, HOME / 'app.squashfs', '-noappend', '-quiet', '-comp', 'gzip', '-Xcompression-level', '1', seconds=300)
        place = fresh('mounted-app')
        code, said = run('squashfuse', HOME / 'app.squashfs', place) if code == 0 else (code, said)
        return (None, said[-200:]) if code else (place, '')

    def copied(up):
        def there():
            place, bad = up()
            if place is None:
                return place, bad
            folder = pathlib.Path(place) / 'App'
            shutil.rmtree(folder, ignore_errors=True)
            folder.mkdir()
            shutil.copy(real, folder / 'pandoc')
            (folder / 'pandoc').chmod(0o755)
            return folder, ''
        return there

    rows = {}
    for name, up in {'home folder': lambda: (real.parent, ''), 'mounted AppImage (squashfuse)': squashed, 'stick, FAT32': copied(disk('vfat', ('mkfs.vfat', '-F', '32'), '{owner}')), 'stick, exFAT': copied(disk('exfat', ('mkfs.exfat',), '{owner}')),
                     'stick, NTFS (ntfs-3g)': copied(disk('ntfs-3g', ('mkfs.ntfs', '-F', '-Q'), '{owner}'))}.items():
        run('umount', '-A', '/mnt/probe-vfat', '/mnt/probe-exfat', '/mnt/probe-ntfs-3g', root=True)
        place, bad = up()
        if place is None:
            rows[name] = {'pandoc from there': 'cannot be set up here'}
            print(f'  {name}: cannot be set up here: ' + re.sub(r'\s+', ' ', bad)[-200:])
            continue
        folder, cwd = fresh('Omas Rezepte'), fresh('scratch')
        source, result = folder / 'Notiz für Oma.md', folder / '.convertia-a-b-0-x.part'
        shutil.copy(HOME / 'samples' / 'Notiz für Oma.md', source)
        result.touch()
        program = str(pathlib.Path(place) / 'pandoc')
        grants = new_grants(program, cwd, source, result)

        def do(_, program=program, source=source, result=result, cwd=cwd):
            code, said = run(program, '--sandbox', '-f', 'gfm', '-t', 'html', '-o', result, source, env={'TMPDIR': str(cwd), 'LC_ALL': 'C.UTF-8'})
            return 'works' if code == 0 else f'FAILS ({code}) {said[:80]}'

        got = locked(do, fence(grants))
        rows[name] = {'pandoc from there': str(got.get('did', got.get('error'))), 'bytes of the result': result.stat().st_size}
    table('locked with the narrower rules', rows)


# ------------------------------------------------------------------------------------------------------------- where somebody may start it
def around():
    """The same questions inside a container, a Flatpak and a Snap somebody may start the app from."""
    inside = ('python3', '-', 'system', 'calls', 'rules')
    text = ME.read_text(encoding='utf-8')
    group('around: Docker as delivered')
    print(run('docker', 'version', '--format', 'Docker {{.Server.Version}}', root=True)[1])
    print(run('docker', 'run', '--rm', '-i', '--user', '1000:1000', '-e', 'HOME=/tmp', 'python:3.12-slim', *inside, seconds=400, root=True, input=text)[1])
    end()
    group('around: a Flatpak')
    for step in (('flatpak', '--user', 'remote-add', '--if-not-exists', 'flathub', 'https://flathub.org/repo/flathub.flatpakrepo'), ('flatpak', '--user', 'install', '-y', '--noninteractive', 'flathub', 'org.freedesktop.Platform//25.08')):
        code, said = run(*step, seconds=900)
        if code:
            print(' '.join(step), '->', said[-300:])
    for wrapped in ((), ('dbus-run-session', '--')):
        code, said = run(*wrapped, 'flatpak', '--user', 'run', '--share=network', '--filesystem=home', '--command=python3', 'org.freedesktop.Platform//25.08', *inside[1:], seconds=400, input=text)
        print(f'exit {code}\n{said}')
        if code == 0:
            break
    end()
    group('around: a Snap')
    for name, more in (('btop', ()), ('just', ('--classic',))):
        code, said = run('snap', 'install', name, *more, seconds=400, root=True)
        print(f'--- {name} {" ".join(more)}: {said[-200:]}')
        if code == 0:
            print(run('snap', 'run', '--shell', name, '-c', ' '.join(inside), seconds=400, input=text)[1])
    end()


# ------------------------------------------------------------------------------------------------------------------ Ubuntu as delivered
def delivered():
    """The images Ubuntu itself gives out, with their own kernel and their own settings, each started in a machine of its own."""
    for name, code_name in (('22.04', 'jammy'), ('24.04', 'noble'), ('26.04', 'resolute')):
        group(f'delivered: Ubuntu {name}')
        try:
            deliver(code_name)
        except Exception as error:  # noqa: BLE001 - one image that fails does not end the others
            broke_off(error)
        end()


def deliver(code_name):
    room = fresh(f'delivered-{code_name}')
    base, image = f'https://cloud-images.ubuntu.com/{code_name}/current', f'{code_name}-server-cloudimg-amd64.img'
    sums = urllib.request.urlopen(f'{base}/SHA256SUMS', timeout=60).read().decode()
    wanted = next(line.split()[0] for line in sums.splitlines() if line.split()[-1].lstrip('*') == image)
    print(run('curl', '-fsSL', '--retry', '4', '-o', room / image, f'{base}/{image}', seconds=900)[1] or f'{image} {wanted}')
    with open(room / image, 'rb') as file:
        if hashlib.file_digest(file, 'sha256').hexdigest() != wanted:
            print('its checksum is wrong')
            return
    text = base64.b64encode(ME.read_bytes()).decode()
    (room / 'user-data').write_text(f"""#cloud-config
write_files:
  - path: /opt/probe.py
    permissions: '0644'
    encoding: b64
    content: {text}
runcmd:
  - [sh, -c, 'systemctl stop serial-getty@ttyS0; chmod 666 /dev/ttyS0; echo PROBE-BEGINS > /dev/ttyS0; runuser -u ubuntu -- env HOME=/home/ubuntu python3 /opt/probe.py system calls rules links > /dev/ttyS0 2>&1; echo PROBE-ENDS > /dev/ttyS0; poweroff']
""", encoding='utf-8')
    (room / 'meta-data').write_text(f'instance-id: probe-{code_name}\nlocal-hostname: probe\n', encoding='utf-8')
    print(run('cloud-localds', room / 'seed.img', room / 'user-data', room / 'meta-data')[1])
    began = time.time()
    code, said = run('timeout', '-k', '10', '420', 'qemu-system-x86_64', '-enable-kvm', '-cpu', 'host', '-m', '2048', '-smp', '2', '-display', 'none', '-monitor', 'none', '-serial', f'file:{room}/serial.txt', '-nic', 'user,model=virtio-net-pci',
                     '-drive', f'file={room / image},if=virtio,format=qcow2', '-drive', f'file={room}/seed.img,if=virtio,format=raw', '-no-reboot', seconds=460, root=True)
    run('chmod', '644', room / 'serial.txt', root=True)
    text = read(room / 'serial.txt').replace('\r', '')
    print(f'the machine ran {time.time() - began:.0f} s, exit {code} {said[-200:]}')
    print(text.split('PROBE-BEGINS', 1)[-1].split('PROBE-ENDS')[0] if 'PROBE-BEGINS' in text else text[-3000:])


PARTS = {
    'system': system, 'calls': calls, 'rules': rules, 'links': links, 'programs': programs, 'places': places, 'file-manager': file_manager, 'around': around, 'delivered': delivered,
    'get-programs': lambda: get('strace', 'ffmpeg', 'libvips-tools', 'poppler-utils', 'libreoffice-writer'),
    'get-places': lambda: get('btrfs-progs', 'xfsprogs', 'dosfstools', 'exfatprogs', 'ntfs-3g', 'bindfs', 'squashfuse', 'squashfs-tools', 'nfs-kernel-server', 'samba', 'cifs-utils', 'gvfs-backends', 'gvfs-fuse', 'libglib2.0-bin', 'dbus'),
    'get-around': lambda: get('flatpak', 'snapd'), 'get-machines': lambda: get('qemu-system-x86', 'cloud-image-utils'),
}

if __name__ == '__main__':
    for part in sys.argv[1:]:
        try:
            PARTS[part]()
        except Exception as error:  # noqa: BLE001 - one part that fails does not end the others
            broke_off(error)
            end()
            TRIED.append(part)
    print('parts that broke off:', ', '.join(TRIED) or 'none')
    print('groups of this user:', ' '.join(grp.getgrgid(g).gr_name for g in os.getgroups() if g in {e.gr_gid for e in grp.getgrall()}))
