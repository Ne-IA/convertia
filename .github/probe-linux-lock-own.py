"""The other half of the probe of P4.121, on a branch that never lands: the lock of the app itself, as this branch has it, on the machine of `ci`
with Ubuntu's factory setting. First its tests as they are; then one planted break after the other, and each has to turn them red.

Usage: python3 -P .github/probe-linux-lock-own.py
"""
import pathlib
import re
import subprocess
import sys
import time

sys.stdout.reconfigure(encoding='utf-8', errors='backslashreplace', line_buffering=True)
LOCK = pathlib.Path('src-tauri/src/platform/mod.rs')
SETTING = 'kernel.apparmor_restrict_unprivileged_userns'
TESTS = ['timeout', '-k', '10', '600', 'cargo', 'test', '-p', 'convertia-core', '--lib', '--locked', '--', 'isolation::', 'platform::']
SOURCE = 'needed.extend(reach.source.map(|path| (path, AccessFs::ReadFile.into())));'
RESULT = 'needed.extend(reach.result.map(|path| (path, rewrite)));'
BREAKS = {
    'the network in two calls': [('let _ = libc::unshare(libc::CLONE_NEWUSER | libc::CLONE_NEWNET);', 'let _ = libc::unshare(libc::CLONE_NEWUSER);\n            let _ = libc::unshare(libc::CLONE_NEWNET);')],
    'no network lock': [('let _ = libc::unshare(libc::CLONE_NEWUSER | libc::CLONE_NEWNET);', '')],
    'no Landlock': [('let mut ruleset = build_landlock_ruleset(reach);', 'let mut ruleset = build_landlock_ruleset(reach).filter(|_| false);')],
    'no filter': [('let seccomp = build_seccomp_program();', 'let seccomp = build_seccomp_program().filter(|_| false);')],
    'the source is not opened': [(SOURCE, '')],
    'the result is not opened': [(RESULT, '')],
    'neither is, as on main': [(SOURCE, ''), (RESULT, '')],
    'the whole folder of the source is opened': [(SOURCE, 'needed.extend(reach.source.and_then(Path::parent).map(|path| (path, look)));')],
    'its own folder is not opened': [('(reach.program.parent()?, start)]', '(reach.program.parent()?, AccessFs::ReadDir.into())]')],
}


def setting(value):
    subprocess.run(['sudo', 'sysctl', '-w', f'{SETTING}={value}'], check=True)


def test(name):
    """'green', 'red', or 'nothing' when no test ran at all, which proves nothing about the break."""
    done = subprocess.run(TESTS, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, encoding='utf-8', errors='replace')
    failed = sorted(set(re.findall(r'^test (\S+) \.\.\. FAILED', done.stdout, re.M)))
    counts = re.findall(r'^test result: .*', done.stdout, re.M)
    print(f'\n{name}: {"GREEN" if done.returncode == 0 else "RED"} {counts[-1] if counts else "(NO TEST RAN)"}')
    for one in failed:
        print('   ', one)
    if done.returncode and not failed:
        print(f'exit {done.returncode}', done.stdout[-3000:])
    for said in re.findall(r"^thread '(?:isolation|platform)::\S+' .*?panicked at .*?\n((?:.*\n){1,4})", done.stdout, re.M)[:4]:
        print('      ' + ' '.join(said.split())[:420])
    return 'nothing' if not counts else 'green' if done.returncode == 0 else 'red'


def get():
    """What the app needs to be built, as ci.yml has it, and its crates. A mirror can be slow, so more than one try."""
    packages = 'libwebkit2gtk-4.1-dev libgtk-3-dev libsoup-3.0-dev libjavascriptcoregtk-4.1-dev libdbus-1-dev'
    for command in (f'sudo apt-get update -qq && sudo apt-get install -y -qq {packages}', 'cargo fetch --locked'):
        for n in range(4):
            done = subprocess.run(['sh', '-c', command], stdout=subprocess.PIPE, stderr=subprocess.STDOUT, encoding='utf-8', errors='replace')
            if done.returncode == 0:
                break
            print(done.stdout[-600:])
            time.sleep(15 * (n + 1))


get()
print('as the machine comes:', subprocess.run(['sysctl', SETTING], capture_output=True, encoding='utf-8').stdout.strip())
setting(1)
whole = LOCK.read_text(encoding='utf-8')
wrong = [] if test('as this branch has it, factory setting') == 'green' else ['the unbroken lock']
for name, edits in BREAKS.items():
    text = whole
    for old, new in edits:
        if text.count(old) != 1:
            sys.exit(f'{name}: the place to break is there {text.count(old)} times')
        text = text.replace(old, new)
    LOCK.write_text(text, encoding='utf-8')
    if test(name) != 'red':
        wrong.append(name)
LOCK.write_text(whole, encoding='utf-8')
setting(0)
if test('the setting lifted, as `ci` on main does') != 'red':
    wrong.append('the lifted setting')
setting(1)
print('\nnot as expected:', ', '.join(wrong) or 'nothing')
sys.exit(bool(wrong))
