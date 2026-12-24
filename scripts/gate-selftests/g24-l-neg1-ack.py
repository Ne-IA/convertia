#!/usr/bin/env python3
"""g24-l-neg1-ack.py - G24 self-test for check-l-neg1-ack (P0.2.14, G71).

Proves the L(-1)-ack change-control gate: (1) the glob matcher caging the right paths (a wrong glob
is a cage GAP), (2) that the trailer is the ONLY escape - there is NO check-off / `[!extern]`
exemption, so a check-off / `[!extern]` commit that touches an L(-1) file still REQUIRES the ack
(security-concept §2; the §2-vs-plan conflict resolves to §2), (3) the ACK trailer regex, (4) the
end-to-end verdict in a REAL temp git repo - an L(-1)-touching commit WITHOUT the trailer fails under
--enforce (fail-soft without), WITH the trailer passes; a check-off / `[!extern]` commit OVER an
L(-1) file FAILS (no exemption), while a non-L(-1) commit (incl. a plan-only check-off) passes the
TRAILER audit (the P1.66 base-resolution hardening legs live here too) - (5) the P4.56.1
cage-liveness audit: dead / stale-declared / orphan-declared globs each red the gate (unit + E2E,
incl. the CWD-independence and non-ASCII-path legs), so a clean tip can still exit 1 on a sick cage
- and (6) the `scripts/**` cage with its `[[loop_tool]]` escapes: every scripts/ path but a declared
escape is caged, a gate-shaped / nested / extension-bearing escape is refused and stays caged, a
dead or orphan escape reds the gate, a malformed escape table makes the cage unreadable, and in a
real temp repo an escape edit needs no ack while a new scripts/ file does - and (7) the `[[monotone]]`
rule: the real cage guards exactly the two §0.8 floor tables the supply-chain gates read, a raised or
added row needs no ack while a lowered or removed row, a removed or unreadable table and a deleted
file each need it (unit + E2E, per commit, JSON and TOML, from a subdirectory too), a refused, dead or
malformed entry reds the gate, and the three semver comparator copies agree - and (8) the input model:
a caged path stays caged whatever character its name holds, an escape and an audit's target are exact
spellings, a merge's own change, a root commit and an ignored submodule entry are listed, a root commit
that holds a ratchet's file needs the ack, and a commit or a tracked list git cannot give fails closed
(unit + E2E, no odd name written as a file).
stdlib-only. Exit 0 = all held; 1 = a self-test failed.
"""
import contextlib
import importlib.machinery
import importlib.util
import io
import os
import subprocess
import sys
import tempfile
from pathlib import Path
for _stream in (sys.stdout, sys.stderr):          # the console's codepage is not this script's concern (G9 invariant i)
    if hasattr(_stream, "reconfigure"):
        _stream.reconfigure(encoding="utf-8", errors="replace")
# A git hook exports GIT_* variables (an absolute GIT_DIR in a linked worktree): under them, a git run from this
# file in a temp directory - its own, a gate's or a tool's - acts on the hooked repository. All but GIT_EXEC_PATH go.
for _k in [k for k in os.environ if k.startswith("GIT_") and k != "GIT_EXEC_PATH"]:
    os.environ.pop(_k)

SCRIPT = Path(__file__).resolve().parents[2] / "scripts" / "check-l-neg1-ack"
_loader = importlib.machinery.SourceFileLoader("clna", str(SCRIPT))
_spec = importlib.util.spec_from_loader("clna", _loader)
m = importlib.util.module_from_spec(_spec)
_loader.exec_module(m)


def _load_gate(name: str):
    ldr = importlib.machinery.SourceFileLoader(name.replace("-", "_"), str(SCRIPT.parent / name))
    mod = importlib.util.module_from_spec(importlib.util.spec_from_loader(ldr.name, ldr))
    ldr.exec_module(mod)
    return mod


CSC = _load_gate("check-supply-chain")        # the Rust floor reader (G18)
CJS = _load_gate("check-js-supply-chain")     # the JS floor reader (G18c)

# the REAL committed cage (the gate's DEFAULT_CAGE) - so the glob matcher is tested against production
REGEXES = m.load_patterns(m.DEFAULT_CAGE)
CAGE = m._read_cage(m.DEFAULT_CAGE)
ESCAPES = m.honoured_escapes(CAGE.loop_tools) if CAGE is not None else frozenset()
# Every fixture cage below carries every AUDIT_DECLARED_TARGETLESS glob: the set is a module constant that applies
# to whichever cage the gate runs, so a fixture cage without one would trip the orphan leg.
_DECL = sorted(m.AUDIT_DECLARED_TARGETLESS)
_DECLARED = ", ".join(f'"{p}"' for p in _DECL)
results: list[tuple[str, bool]] = []


def record(name: str, ok: bool) -> None:
    results.append((name, ok))
    print(f"[{'PASS' if ok else 'FAIL'}] {name}")


# --- glob matcher / is_l_neg1: POSITIVES (caged) ----------------------------------------------
record("cage loaded (non-empty)", isinstance(REGEXES, list) and len(REGEXES) > 0)
record("cage loaded with its [[loop_tool]] escapes (non-empty)", CAGE is not None and len(ESCAPES) > 0)
# [Test-Change: G71 scripts/** shape — old-obsolete+new-correct, security-concept §2] scripts/helper.py
# and scripts/gen.sh moved from the NEGATIVES: the old cage caged only gate-shaped scripts/ names, the
# `scripts/**` cage cages every scripts/ path but a declared [[loop_tool]] escape.
for p in ("lefthook.yml", "scripts/check-l-neg1-ack", "scripts/check-branch-protection",
          "scripts/fastpath-docs-only", "scripts/run-gate-selftests", "scripts/install-gate-tools",
          "scripts/setup-dev", "scripts/gate-selftests/g24-l-neg1-ack.py", "scripts/gate-planes.toml",
          "scripts/l-neg1-files.toml", ".github/workflows/ci.yml", ".github/allowed_signers",
          "deny.toml", ".gitleaks.toml", "supply-chain/config.toml", "supply-chain/imports.lock",
          ".gitattributes", ".lfsconfig", "requirements-ci.txt", "src-tauri/capabilities/default.json",
          "rust-toolchain.toml", "src-tauri/engines.lock", "docs/security/build-gates.md",
          "docs/security/security-concept.md", "docs/process/build-loop.md",
          "scripts/helper.py", "scripts/gen.sh",       # any scripts/ file, not only a gate-shaped name
          "scripts/newtool",                           # a future top-level tool is caged until declared
          "scripts/stage-corpus", "scripts/plan-lint", "scripts/doc-fingerprints.toml",
          "scripts/semgrep-rules/project/x.yaml", "scripts/deep/nested/file",
          "scripts/stage-engines.py",                  # an escape is an EXACT path: a sibling spelling stays caged
          "scripts/Stage-Engines"):                    # ...and so does a case variant (git paths are case-sensitive)
    record(f"L(-1) POSITIVE: {p}", m.is_l_neg1(p, REGEXES, ESCAPES))

# --- lefthook's other config names (push 5 e2) -----------------------------------------------
# [Test-Change: G71 lefthook config names — new-test:the cage names lefthook's 39 other config names, which the
# pinned lefthook 2.1.9 merges over lefthook.yml or reads without it, security-concept §3 (g)] Spelled here
# independently of the gate's LEFTHOOK_OTHER_CONFIGS, so a name dropped from either side reds a leg.
_LH_OTHER = [f"{d}{s}.{e}" for d in ("", ".config/")
             for s in ("lefthook", ".lefthook", "lefthook-local", ".lefthook-local")
             for e in ("yml", "yaml", "json", "jsonc", "toml") if f"{d}{s}.{e}" != "lefthook.yml"]
record("lefthook: 39 other config names, each once", len(_LH_OTHER) == 39 == len(set(_LH_OTHER)))
for p in _LH_OTHER:
    record(f"L(-1) POSITIVE (a lefthook config name): {p}", m.is_l_neg1(p, REGEXES, ESCAPES))
record("lefthook: the REAL cage names exactly lefthook.yml and the 39 others, each as its exact path",
       CAGE is not None and sorted(p for p in CAGE.patterns if "lefthook" in p) == sorted(_LH_OTHER + ["lefthook.yml"]))
record("lefthook: the gate declares exactly the 39 target-less, beside .lfsconfig and .config",
       m.LEFTHOOK_OTHER_CONFIGS == frozenset(_LH_OTHER)
       and m.AUDIT_DECLARED_TARGETLESS == frozenset(_LH_OTHER) | {".lfsconfig", ".config"})
record("lefthook: a config name below the root is NOT caged (lefthook reads the root and .config/ only)",
       not m.is_l_neg1("src/lefthook-local.yml", REGEXES, ESCAPES)
       and not m.is_l_neg1("docs/.config/lefthook.toml", REGEXES, ESCAPES))
# [Test-Change: G71 .config — new-test:the cage names the exact path .config, because lefthook 2.1.9 reads
# .config/lefthook-local.<ext> through a tracked .config symlink whose target no pattern names,
# security-concept §3 (g)]
record("lefthook: the REAL cage names .config as its exact path (no glob character)",
       CAGE is not None and ".config" in CAGE.patterns and m.glob_to_regex(".config").pattern == r"^\.config$")
record("lefthook: a tracked .config that is no folder is caged, the target of a symlink there is NOT",
       m.is_l_neg1(".config", REGEXES, ESCAPES) and not m.is_l_neg1("cfgx/lefthook-local.yml", REGEXES, ESCAPES))
record("lefthook: an unrelated file of a real .config/ folder is NOT caged and does not stale the .config declaration",
       not m.is_l_neg1(".config/some-tool.toml", REGEXES, ESCAPES)
       and m.stale_declarations([".config"], [".config/some-tool.toml"]) == [])

# --- is_l_neg1: NEGATIVES (NOT caged) ---------------------------------------------------------
for p in ("README.md", "src/main.rs", "src/ui.ts", "Cargo.toml", "Cargo.lock", "package.json",
          "docs/plan/P0-build-and-security.md",        # the plan is NOT L(-1) (only security/process docs are)
          "docs/SINGLE-SOURCE-OF-TRUTH.md",            # the SSOT is NOT under security/process
          "scripts/stage-engines", "scripts/fetch-engine-assets",
          "scripts/compile-engine-asset",              # the declared [[loop_tool]] escapes (the Loop's build tools)
          "engines.lock",                              # patterns match ROOT-ANCHORED: the cage names the §3.7.2 home `src-tauri/engines.lock` (P4.56.1); a repo-root spelling matches no spec-sanctioned path
          ".githubfoo/x", "docs/securityfoo/x", "scriptsfoo/x", "tests/scripts/x", ""):   # prefix-confusion / anchoring / empty
    record(f"NOT-caged NEGATIVE: {p!r}", not m.is_l_neg1(p, REGEXES, ESCAPES))

# --- the input model: any character git records in a name (push 8 p8-2) -----------------------
# [Test-Change: push 8 p8-2 — new-test:G71 reads its path lists NUL-separated and decides a path by its exact
# spelling, the INPUT MODEL of check-l-neg1-ack, security-concept §2]
_ODD = {"a quote": '"', "a backslash": "\\", "a tab": "\t", "a line feed": "\n", "a carriage return": "\r",
        "a delete character": "\x7f", "U+0085": "\x85", "U+2028": "\u2028", "a non-ASCII letter": "\u00fc",
        "a byte that is no UTF-8": "\udcff"}
for _what, _ch in _ODD.items():
    record(f"input model: a name holding {_what} is caged under scripts/ and .github/, not under notes/",
           m.is_l_neg1(f"scripts/a{_ch}b", REGEXES, ESCAPES)
           and m.is_l_neg1(f".github/workflows/a{_ch}b.yml", REGEXES, ESCAPES)
           and not m.is_l_neg1(f"notes/a{_ch}b", REGEXES, ESCAPES))
for p in ("scripts/stage-engines ", "scripts/stage-engines\n", "scripts/stage-engines\u00a0", " scripts/stage-engines",
          "scripts\\stage-engines"):
    record(f"input model: an escape is its exact spelling only, so {ascii(p)} is caged", m.is_l_neg1(p, REGEXES, ESCAPES))
for p in (" scripts/x", "scripts\\x", "lefthook.yml ", "lefthook.yml\n", "\tdeny.toml", ".github\\workflows\\ci.yml"):
    record(f"input model: the trimmed spelling is caged too: {ascii(p)}", m.is_l_neg1(p, REGEXES, ESCAPES))
record("input model: another case, or a dot at the end, makes another name, which no glob matches",
       not m.is_l_neg1("Lefthook.yml", REGEXES, ESCAPES) and not m.is_l_neg1("lefthook.yml.", REGEXES, ESCAPES))
record("input model: the exact spelling is matched too (a backslash in a name ends no segment of `*`)",
       m.is_l_neg1("a/b\\c", [m.glob_to_regex("a/*")], ()) and not m.is_l_neg1("a/b/c", [m.glob_to_regex("a/*")], ()))
record("input model: a line separator in a name starts no second path",
       not m.is_l_neg1("docs/x\u2028lefthook.yml", REGEXES, ESCAPES))
record("input model: `*` and `?` match a line feed but no slash",
       bool(m.glob_to_regex("a/*?.b").fullmatch("a/x\ny.b")) and not m.glob_to_regex("a/*.b").fullmatch("a/x/y.b"))


def _paths(rc: int, data: bytes) -> tuple:
    """(what _git_paths makes of `data`, the git arguments it asked with), git replaced by a stand-in."""
    asked: list[tuple] = []

    def _fake(*args: str) -> tuple[int, bytes]:
        asked.append(args)
        return rc, data

    real, m._git_bytes = m._git_bytes, _fake
    try:
        return m._git_paths("ls-files", "--full-name"), asked
    finally:
        m._git_bytes = real


record("path list: read with -z, split at NUL only, every byte kept",
       _paths(0, b'a"b\0c\\d\0e\nf\0g\rh\0i\xc2\x85j\0\xff\0')
       == (['a"b', "c\\d", "e\nf", "g\rh", "i\x85j", "\udcff"], [("ls-files", "-z", "--full-name")]))
record("path list: no output -> no path; a git that fails -> None", _paths(0, b"")[0] == [] and _paths(128, b"a\0")[0] is None)
record("report: a plain name prints as it is, any other as its escaped literal",
       [m._shown(p) for p in ("scripts/a b", "docs/\u00fc.md", "a\nb", "a ", "a\u2028b", "a\udcff")]
       == ["scripts/a b", "docs/\u00fc.md", "'a\\nb'", "'a '", "'a\\u2028b'", "'a\\udcff'"])

# --- cage-liveness audit (P4.56.1 - the dead-glob class) --------------------------------------
# dead_globs is pure (patterns x tracked-paths in, dead patterns out), so the shapes are driven
# directly; the last leg runs the audit over the REAL committed cage + the REAL tracked tree, so
# a dead glob in production reds this self-test too, not only the gate run.
_TRACKED = ["lefthook.yml", "src-tauri/engines.lock", "scripts/check-l-neg1-ack", ".github/workflows/ci.yml"]
record("audit: an all-live pattern set has no dead globs",
       m.dead_globs(["lefthook.yml", "src-tauri/engines.lock", ".github/**"], _TRACKED) == [])
record("audit: a root-anchored mis-spelling IS dead (the bare-engines.lock bug shape)",
       m.dead_globs(["engines.lock"], _TRACKED) == ["engines.lock"])
record("audit: a glob whose target is absent is dead",
       m.dead_globs(["deny.toml"], _TRACKED) == ["deny.toml"])
record("audit: a declared AUDIT_DECLARED_TARGETLESS entry is skipped, not dead",
       m.dead_globs([".lfsconfig"], _TRACKED) == [])
record("audit: a declared glob whose target LANDED is a stale declaration",
       m.stale_declarations([".lfsconfig"], _TRACKED + [".lfsconfig"]) == [".lfsconfig"])
record("audit: a declared glob with no landed target is NOT stale",
       m.stale_declarations([".lfsconfig"], _TRACKED) == [])
record("audit: an undeclared live glob is neither dead nor stale",
       m.dead_globs(["lefthook.yml"], _TRACKED) == [] and m.stale_declarations(["lefthook.yml"], _TRACKED) == [])
# [Test-Change: G71 lefthook config names — old-obsolete+new-correct, security-concept §2] the declared set grew
# from .lfsconfig alone to .lfsconfig, .config and the 39 lefthook names, so a cage naming lefthook.yml alone now
# orphans all 41: the legs keep their exact shape with every other declared glob present.
record("audit: a declaration whose GLOB left the cage is an orphan",
       m.orphan_declarations(["lefthook.yml", *(p for p in _DECL if p != ".lfsconfig")]) == [".lfsconfig"])
record("audit: a declaration whose glob is present is NOT an orphan",
       m.orphan_declarations(["lefthook.yml", *_DECL]) == [])
_ls = subprocess.run(["git", "ls-files", "-z"], capture_output=True, cwd=SCRIPT.parents[1])
_real_tracked = [n.decode("utf-8", "surrogateescape") for n in _ls.stdout.split(b"\0") if n]
_real_pats = CAGE.patterns if CAGE is not None else []
record("audit: the REAL committed cage is fully live over the REAL tracked tree",
       _ls.returncode == 0 and m.dead_globs(_real_pats, _real_tracked) == [])
record("audit: the REAL cage carries no stale and no orphan declarations",
       _ls.returncode == 0
       and m.stale_declarations(_real_pats, _real_tracked) == []
       and m.orphan_declarations(_real_pats) == [])
record("audit: a glob only a look-alike spelling matches is dead (the target is the exact path)",
       m.dead_globs(["deny.toml"], ["deny.toml ", " deny.toml", "deny.toml\n"]) == ["deny.toml"])
record("audit: a tracked path a declared glob cages by its trimmed spelling is a landed target",
       m.stale_declarations([".lfsconfig"], [".lfsconfig "]) == [".lfsconfig"])

# --- the [[loop_tool]] escape audit (the scripts/** cage) -------------------------------------
# The real cage first: every declared escape is honoured, tracked and caged by a pattern, and the
# escapes are exactly the tracked scripts/ files the cage leaves uncaged (the escape list and the
# real uncaged set cannot drift apart unnoticed).
_real_tools = CAGE.loop_tools if CAGE is not None else {}
record("escape: the REAL cage refuses none of its escapes (all honoured)",
       CAGE is not None and m.escape_refusals(_real_tools) == [] and ESCAPES == frozenset(_real_tools))
record("escape: the REAL cage has no dead and no orphan escape over the REAL tracked tree",
       _ls.returncode == 0 and m.dead_escapes(_real_tools, _real_tracked) == []
       and m.orphan_escapes(_real_tools, _real_pats) == [])
record("escape: the REAL uncaged scripts/ files are exactly the declared escapes",
       _ls.returncode == 0 and REGEXES is not None
       and sorted(p for p in _real_tracked
                  if p.startswith("scripts/") and not m.is_l_neg1(p, REGEXES, ESCAPES)) == sorted(_real_tools))
record("escape: every escape carries its reason",
       all(isinstance(r, str) and r.strip() for r in _real_tools.values()))
# The refusal shapes: nested, extension-bearing, non-slug, outside scripts/, a trailing newline (the
# `$`-matches-before-`\n` trap a fullmatch closes), and every gate-shaped name.
for p in ("scripts/sub/tool", "scripts/tool.py", "scripts/Tool", "scripts/-tool", "tools/x",
          "scripts/tool\n", "scripts/", "scripts/check-foo", "scripts/run-foo", "scripts/fastpath-foo",
          "scripts/plan-lint", "scripts/install-gate-tools", "scripts/setup-dev", "scripts/stage-corpus"):
    record(f"escape: {p!r} is REFUSED", [q for q, _ in m.escape_refusals({p: "r"})] == [p])
record("escape: a top-level, extension-less, non-gate name is NOT refused",
       m.escape_refusals({"scripts/stage-engines": "r", "scripts/build-tool2": "r"}) == [])
record("escape: a refused escape is not honoured, so its path stays caged",
       m.honoured_escapes({"scripts/check-x": "r", "scripts/tool": "r"}) == frozenset({"scripts/tool"})
       and m.is_l_neg1("scripts/check-x", [m.glob_to_regex("scripts/**")],
                       m.honoured_escapes({"scripts/check-x": "r"})))
record("escape: an honoured escape is uncaged, its caged neighbour is not",
       not m.is_l_neg1("scripts/tool", [m.glob_to_regex("scripts/**")], frozenset({"scripts/tool"}))
       and m.is_l_neg1("scripts/tool2", [m.glob_to_regex("scripts/**")], frozenset({"scripts/tool"})))
record("escape: an untracked escape is DEAD",
       m.dead_escapes({"scripts/gone": "r", "scripts/tool": "r"}, ["scripts/tool", "lefthook.yml"])
       == ["scripts/gone"])
# [Test-Change: push 8 p8-2 — old-obsolete+new-correct, the INPUT MODEL of check-l-neg1-ack] git separates the
# segments of a listed path with `/` on every OS, so a backslash or an outer space in one is part of the name, and an
# audit compares exact spellings.
record("escape: a tracked escape is not dead", m.dead_escapes({"scripts/tool": "r"}, ["scripts/tool"]) == [])
record("escape: an escape only a look-alike spelling is tracked for is DEAD",
       m.dead_escapes({"scripts/tool": "r"}, ["scripts\\tool", "scripts/tool ", "scripts/tool\n"]) == ["scripts/tool"])
record("escape: an escape no pattern matches is an ORPHAN",
       m.orphan_escapes({"scripts/tool": "r"}, ["lefthook.yml", "docs/security/**"]) == ["scripts/tool"])
record("escape: an escape a pattern matches is not an orphan",
       m.orphan_escapes({"scripts/tool": "r"}, ["lefthook.yml", "scripts/**"]) == [])


def _cage_from(text: str) -> "m.Cage | None":
    with tempfile.TemporaryDirectory() as ctd:
        p = Path(ctd) / "cage.toml"
        p.write_bytes(text.encode("utf-8"))
        return m._read_cage(p)


_PATS = 'patterns = ["scripts/**"]\n'
_LT = '\n[[loop_tool]]\npath = "{p}"\nreason = "{r}"\n'
_ok = _cage_from(_PATS + _LT.format(p="scripts/a", r="ra") + _LT.format(p="scripts/b", r="rb"))
record("cage: two well-formed [[loop_tool]] tables parse to {path: reason}",
       _ok is not None and _ok.loop_tools == {"scripts/a": "ra", "scripts/b": "rb"}
       and _ok.patterns == ["scripts/**"])
_none = _cage_from(_PATS)
record("cage: no [[loop_tool]] table parses to no escapes", _none is not None and _none.loop_tools == {})
for label, body in (
        ("a missing reason", '\n[[loop_tool]]\npath = "scripts/a"\n'),
        ("a missing path", '\n[[loop_tool]]\nreason = "r"\n'),
        ("an empty path", _LT.format(p="", r="r")),
        ("a whitespace-only reason", _LT.format(p="scripts/a", r="  ")),
        ("a non-string path", '\n[[loop_tool]]\npath = 7\nreason = "r"\n'),
        ("a non-string reason", '\n[[loop_tool]]\npath = "scripts/a"\nreason = 7\n'),
        ("an unknown key (a misspelled reason)", '\n[[loop_tool]]\npath = "scripts/a"\nreasons = "r"\n'),
        ("an extra key beside path and reason", _LT.format(p="scripts/a", r="r") + 'note = "x"\n'),
        ("a duplicate path", _LT.format(p="scripts/a", r="r1") + _LT.format(p="scripts/a", r="r2")),
        ("a single [loop_tool] table, not an array", '\n[loop_tool]\npath = "scripts/a"\nreason = "r"\n')):
    record(f"cage: {label} in [[loop_tool]] -> malformed (None)", _cage_from(_PATS + body) is None)

# --- the [[monotone]] rule (uncaged ratchets whose values may only rise) --------------------------
# The real cage first: it guards exactly the two §0.8 floor tables the supply-chain gates read (the
# binding: a table renamed in a gate but not in the cage, or the reverse, reds here), none refused,
# none dead over the REAL tracked tree.
_real_mono = CAGE.monotone if CAGE is not None else []
record("monotone: the REAL cage guards exactly the two floor tables the G18 / G18c gates read",
       {(e.file, e.table) for e in _real_mono}
       == {(CSC.FLOORS_MANIFEST.name, ".".join(CSC.FLOORS_TABLE)),
           (CJS.PACKAGE_JSON.name, ".".join(CJS.FLOORS_KEY_PATH))}
       and len(_real_mono) == 2
       and all((e.direction, e.comparator) == ("raise-only", "semver") for e in _real_mono))
_real_blobs = {}
for _e in _real_mono:
    _b = subprocess.run(["git", "cat-file", "blob", f":{_e.file}"], capture_output=True, cwd=SCRIPT.parents[1])
    _real_blobs[_e.file] = _b.stdout if _b.returncode == 0 else None
record("monotone: the REAL cage has no refused and no dead entry over the REAL tracked tree",
       _ls.returncode == 0 and _real_mono != []
       and m.monotone_refusals(_real_mono, _real_pats, ESCAPES) == []
       and m.dead_monotones(_real_mono, _real_tracked, _real_blobs) == [])

_MT = m.Monotone("f.toml", "a.floors", "raise-only", "semver")
_MJ = m.Monotone("p.json", "c.floors", "raise-only", "semver")


def _t(**rows: str) -> bytes:
    return ("[a.floors]\n" + "".join(f'{k} = "{v}"\n' for k, v in rows.items())).encode("utf-8")


def _weak(before: "bytes | None", after: "bytes | None", entry=_MT) -> list:
    return m.monotone_weakenings(entry, before, after)


# monotone_table: the file states
record("monotone table: a TOML table -> ok", m.monotone_table("f.toml", "a.floors", _t(x="1.0.0")) == ("ok", {"x": "1.0.0"}))
record("monotone table: a JSON object -> ok",
       m.monotone_table("p.json", "c.floors", b'{"c": {"floors": {"x": "1.0.0"}}}') == ("ok", {"x": "1.0.0"}))
record("monotone table: no file -> absent", m.monotone_table("f.toml", "a.floors", None) == ("absent", None))
for _label, _entry, _data in (("broken TOML", _MT, b"[a.floors\n"), ("broken JSON", _MJ, b'{"c": '),
                              ("non-UTF-8 bytes", _MT, b"\xff[a.floors]\n"),
                              ("the table missing", _MT, b"[a.other]\nx = 1\n"),
                              ("the table a string", _MT, b'[a]\nfloors = "x"\n'),
                              ("a parent a string", _MJ, b'{"c": "floors"}'),
                              ("a JSON top-level array", _MJ, b"[1]")):
    record(f"monotone table: {_label} -> unreadable",
           m.monotone_table(_entry.file, _entry.table, _data) == ("unreadable", None))

# monotone_weakenings: the strengthening direction is free
record("weakening: a raised value -> none", _weak(_t(x="1.2.0"), _t(x="1.3.0")) == [])
record("weakening: an added key -> none", _weak(_t(x="1.2.0"), _t(x="1.2.0", y="0.1.0")) == [])
record("weakening: an unchanged table -> none", _weak(_t(x="1.2.0"), _t(x="1.2.0")) == [])
record("weakening: a build-metadata-only change (equal precedence) -> none",
       _weak(_t(x="1.2.0"), _t(x="1.2.0+b1")) == [])
record("weakening: the file edited outside the table -> none",
       _weak(_t(x="1.2.0"), b"# note\n" + _t(x="1.2.0") + b"[other]\nq = 1\n") == [])
record("weakening: a pre-release raised (rc.2 -> rc.25, numeric not lexical) -> none",
       _weak(_t(x="2.0.0-rc.2"), _t(x="2.0.0-rc.25")) == [])
record("weakening: a pre-release floor promoted to its release (2.0.0-rc.25 -> 2.0.0) -> none",
       _weak(_t(x="2.0.0-rc.25"), _t(x="2.0.0")) == [])
# ... a parent without a readable table constrains nothing
record("weakening: no parent file (the file is added) -> none, whatever the commit holds",
       _weak(None, b"garbage") == [] and _weak(None, None) == [])
record("weakening: a parent without the table (the table is introduced) -> none",
       _weak(b"[a.other]\nq = 1\n", _t(x="0.0.1")) == [])
record("weakening: an unreadable parent -> none (the commit that broke it was a weakening itself)",
       _weak(b"[a.floors\n", _t(x="0.0.1")) == [])
# ... the weakening direction needs the ack
record("weakening: a lowered value -> caught and named",
       _weak(_t(x="1.2.0"), _t(x="1.1.9")) == ["f.toml [a.floors]: `x` lowered 1.2.0 -> 1.1.9"])
record("weakening: a pre-release lowered (rc.25 -> rc.2) -> caught",
       any("lowered" in w for w in _weak(_t(x="2.0.0-rc.25"), _t(x="2.0.0-rc.2"))))
record("weakening: a release floor lowered to its own pre-release (2.0.0 -> 2.0.0-rc.25) -> caught",
       any("lowered" in w for w in _weak(_t(x="2.0.0"), _t(x="2.0.0-rc.25"))))
record("weakening: a removed key -> caught and named",
       _weak(_t(x="1.2.0", y="3.0.0"), _t(x="1.2.0")) == ["f.toml [a.floors]: `y` removed (was '3.0.0')"])
record("weakening: every weakened key is named (a lowered and a removed key -> two lines)",
       len(_weak(_t(x="1.2.0", y="3.0.0"), _t(x="1.0.0"))) == 2)
record("weakening: the table removed -> caught",
       any("removed or unreadable" in w for w in _weak(_t(x="1.2.0"), b"[a.other]\nx = \"1.2.0\"\n")))
record("weakening: the table emptied -> caught (every row removed)",
       any("`x` removed" in w for w in _weak(_t(x="1.2.0"), b"[a.floors]\n")))
record("weakening: the file deleted -> caught", any("deleted" in w for w in _weak(_t(x="1.2.0"), None)))
record("weakening: the file made unparseable -> caught",
       any("removed or unreadable" in w for w in _weak(_t(x="1.2.0"), b"[a.floors\nx = ")))
record("weakening: a value changed to a non-semver string -> caught (cannot be shown to rise)",
       any("not a semver pair" in w for w in _weak(_t(x="1.2.0"), _t(x="latest"))))
record("weakening: a value changed from a non-semver string -> caught (either side unparseable)",
       any("not a semver pair" in w for w in _weak(_t(x="latest"), _t(x="9.0.0"))))
record("weakening: a value changed to a non-string -> caught",
       any("not a semver pair" in w for w in _weak(_t(x="1.2.0"), b"[a.floors]\nx = 2\n")))
record("weakening (JSON): a lowered value -> caught; a raised one -> none",
       _weak(b'{"c": {"floors": {"z": "5.0.14"}}}', b'{"c": {"floors": {"z": "5.0.13"}}}', _MJ)
       == ["p.json [c.floors]: `z` lowered 5.0.14 -> 5.0.13"]
       and _weak(b'{"c": {"floors": {"z": "5.0.14"}}}', b'{"c": {"floors": {"z": "5.1.0"}}}', _MJ) == [])
record("weakening (JSON): a removed key and a removed object -> caught",
       any("removed" in w for w in _weak(b'{"c": {"floors": {"z": "5.0.14"}}}', b'{"c": {"floors": {}}}', _MJ))
       and any("removed or unreadable" in w for w in _weak(b'{"c": {"floors": {"z": "5.0.14"}}}', b'{"c": {}}', _MJ)))

# the three semver comparator copies (this gate, check-supply-chain, check-js-supply-chain) agree
_PAIRS = [("1.2.3", "1.2.3"), ("1.2.4", "1.2.3"), ("1.2.2", "1.2.3"), ("2.0.0", "1.99.99"), ("0.9.0", "1.0.0"),
          ("2.0.0-rc.25", "2.0.0-rc.25"), ("2.0.0-rc.26", "2.0.0-rc.25"), ("2.0.0-rc.3", "2.0.0-rc.25"),
          ("2.0.0", "2.0.0-rc.25"), ("2.0.0-rc.25", "2.0.0"), ("1.0.0-alpha", "1.0.0-1"), ("1.0.0-1", "1.0.0-alpha"),
          ("1.0.0-rc.1.2", "1.0.0-rc.1"), ("1.0.0+build.9", "1.0.0"), ("1.0.0", "1.0.0+build.9"),
          ("latest", "1.0.0"), ("1.0.0", "1.0"), ("1.0.x", "1.0.0"), ("", "1.0.0"), (" 1.2.3 ", "1.2.3")]
record("parity: the three _version_ge copies return the same verdict on every pair",
       all(m._version_ge(a, b) == CSC._version_ge(a, b) == CJS._version_ge(a, b) for a, b in _PAIRS))
record("parity: the pair table is not vacuous (True, False and None verdicts all occur)",
       {m._version_ge(a, b) for a, b in _PAIRS} == {True, False, None})

# the [[monotone]] table shape
_MONO = '\n[[monotone]]\nfile = "{f}"\ntable = "{t}"\ndirection = "{d}"\ncomparator = "{c}"\n'
_mono_ok = _cage_from(_PATS + _MONO.format(f="Cargo.toml", t="w.m.c.pf", d="raise-only", c="semver")
                      + _MONO.format(f="package.json", t="c.pf", d="raise-only", c="semver"))
record("cage: two well-formed [[monotone]] tables parse to entries",
       _mono_ok is not None and [(e.file, e.table) for e in _mono_ok.monotone]
       == [("Cargo.toml", "w.m.c.pf"), ("package.json", "c.pf")])
record("cage: no [[monotone]] table parses to no entries", _none is not None and _none.monotone == [])
for label, body in (
        ("a missing comparator", '\n[[monotone]]\nfile = "a.toml"\ntable = "t"\ndirection = "raise-only"\n'),
        ("an extra key", _MONO.format(f="a.toml", t="t", d="raise-only", c="semver") + 'note = "x"\n'),
        ("a lower-only direction", _MONO.format(f="a.toml", t="t", d="lower-only", c="semver")),
        ("a numeric comparator", _MONO.format(f="a.toml", t="t", d="raise-only", c="numeric")),
        ("a .yaml file", _MONO.format(f="a.yaml", t="t", d="raise-only", c="semver")),
        ("an empty table segment", _MONO.format(f="a.toml", t="a..b", d="raise-only", c="semver")),
        ("an empty table", _MONO.format(f="a.toml", t="", d="raise-only", c="semver")),
        ("a padded file", _MONO.format(f=" a.toml", t="t", d="raise-only", c="semver")),
        ("a non-string table", '\n[[monotone]]\nfile = "a.toml"\ntable = 7\ndirection = "raise-only"\ncomparator = "semver"\n'),
        ("a duplicate file and table", _MONO.format(f="a.toml", t="t", d="raise-only", c="semver") * 2),
        ("a single [monotone] table, not an array",
         '\n[monotone]\nfile = "a.toml"\ntable = "t"\ndirection = "raise-only"\ncomparator = "semver"\n')):
    record(f"cage: {label} in [[monotone]] -> malformed (None)", _cage_from(_PATS + body) is None)
record("cage: one file with two different tables is two entries (not a duplicate)",
       _cage_from(_PATS + _MONO.format(f="a.toml", t="t1", d="raise-only", c="semver")
                  + _MONO.format(f="a.toml", t="t2", d="raise-only", c="semver")) is not None)

# the liveness audit over monotone entries
_m_caged = m.Monotone("deny.toml", "bans", "raise-only", "semver")
record("monotone audit: an entry on a CAGED file is refused (a caged file needs the ack for any edit)",
       [e for e, _ in m.monotone_refusals([_m_caged, _MT], ["deny.toml", "scripts/**"], frozenset())] == [_m_caged])
record("monotone audit: an entry on an uncaged file is not refused",
       m.monotone_refusals([_MT], ["deny.toml"], frozenset()) == [])
record("monotone audit: an untracked file is DEAD, named as untracked (even with readable content at hand)",
       [(e, "not tracked" in why) for e, why in m.dead_monotones([_MT], ["other.toml"], {"f.toml": _t(x="1.0.0")})]
       == [(_MT, True)])
_M_NESTED = m.Monotone("sub/f.toml", "a.floors", "raise-only", "semver")
# [Test-Change: push 8 p8-2 — old-obsolete+new-correct, the INPUT MODEL of check-l-neg1-ack] a backslash is part of the
# name, so the monotone audit compares exact spellings.
record("monotone audit: a tracked file with the table is live, and only by its exact spelling",
       m.dead_monotones([_MT], ["f.toml"], {"f.toml": _t(x="1.0.0")}) == []
       and m.dead_monotones([_M_NESTED], ["sub/f.toml"], {"sub/f.toml": _t(x="1.0.0")}) == []
       and [e for e, _ in m.dead_monotones([_M_NESTED], ["sub\\f.toml"], {"sub/f.toml": _t(x="1.0.0")})] == [_M_NESTED])
record("monotone audit: a tracked file WITHOUT the table is DEAD (a mis-spelled table guards nothing)",
       [e for e, _ in m.dead_monotones([_MT], ["f.toml"], {"f.toml": b"[a.other]\n"})] == [_MT])
record("monotone audit: a tracked file git cannot read is DEAD",
       [e for e, _ in m.dead_monotones([_MT], ["f.toml"], {"f.toml": None})] == [_MT])

# --- ACK trailer regex ------------------------------------------------------------------------
record("ack regex: 'L-neg1-ack: owner' line -> match",
       bool(m.ACK_RE.search("subject\n\nbody\nL-neg1-ack: owner\nCo-Authored-By: x")))
record("ack regex: tab spacing tolerated", bool(m.ACK_RE.search("L-neg1-ack:\towner")))
record("ack regex: 'owner ' trailing ws tolerated", bool(m.ACK_RE.search("L-neg1-ack: owner ")))
record("ack regex: wrong value 'L-neg1-ack: co-pilot' -> no match",
       not m.ACK_RE.search("L-neg1-ack: co-pilot"))
record("ack regex: inline (not line-start) -> no match",
       not m.ACK_RE.search("see L-neg1-ack: owner here"))

# --- base resolution hardening (P1.66): an all-zeros / absent github.event.before must route to the
# tip-only fallback, NOT fatal-red under --enforce (the ^{commit}-peel + strip('0'), mirroring the
# sibling check-dual-review). Unit here; proven end-to-end in the temp repo below.
record("base: an all-zeros 40-hex base does NOT resolve (peeled to ^{commit})", m._resolves("0" * 40) is False)
record("base: HEAD still resolves (the peel does not break a real ref)", m._resolves("HEAD") is True)
record("base: resolve_base(all-zeros) -> None (strip('0') short-circuits before any rev-list)",
       m.resolve_base("0" * 40) is None)


# --- end-to-end in a REAL temp git repo -------------------------------------------------------
def _git(repo: Path, *args: str) -> str:
    return subprocess.run(["git", "-C", str(repo), *args], capture_output=True, text=True, encoding="utf-8", errors="replace",
                          check=True).stdout.strip()


def _commit(repo: Path, rel: str, content: str, message: str) -> str:
    f = repo / rel
    f.parent.mkdir(parents=True, exist_ok=True)
    f.write_text(content, encoding="utf-8")
    _git(repo, "add", "-A")
    _git(repo, "commit", "-q", "-m", message)   # the fresh temp repo has core.hooksPath set to an empty dir
    return _git(repo, "rev-parse", "HEAD")


def run_gate(repo: Path, base: str, head: str, *, enforce: bool, cage: Path | None = None,
             subdir: str | None = None) -> int:
    """Run check-l-neg1-ack inside `repo` (the gate uses git in CWD), against the temp repo's OWN
    mini cage — hermetic against the production cage's CONTENT (P4.56.1: the cage-liveness audit
    measures every glob against `git ls-files`, so the real 35-glob cage would be almost entirely
    dead inside the throwaway repo; before the audit the coupling was latent, now it is load-bearing)."""
    cwd = os.getcwd()
    os.chdir(repo / subdir if subdir else repo)
    try:
        argv = ["--base", base, "--head", head, "--cage", str(cage if cage is not None else repo / "cage.toml")]
        if enforce:
            argv.append("--enforce")
        return m.main(argv)
    finally:
        os.chdir(cwd)


with tempfile.TemporaryDirectory() as td:
    repo = Path(td)
    _git(repo, "init", "-q", "-b", "main")
    _git(repo, "config", "user.email", "t@t.t")
    _git(repo, "config", "user.name", "t")
    (repo / ".nohooks").mkdir()
    _git(repo, "config", "core.hooksPath", str(repo / ".nohooks"))   # no hooks fire in the throwaway repo
    # the mini cage + every cage-target file land in the base commit, so the cage-liveness audit is
    # green inside the fixture from the start; the legs below then EDIT these files (diff semantics
    # identical - is_l_neg1 is add-vs-modify agnostic). Every fixture cage ALSO carries every
    # declared glob (_DECLARED: `.lfsconfig`, `.config` and lefthook's 39 other config names):
    # AUDIT_DECLARED_TARGETLESS is a module constant that applies to whichever cage the gate runs, so a
    # fixture cage WITHOUT a declared glob would trip the orphan leg.
    # The mini cage mirrors the production shape: `scripts/**` plus one [[loop_tool]] escape
    # (scripts/buildtool), with a gate-shaped scripts/check-x tracked beside it, and two [[monotone]]
    # ratchets over uncaged data (floors.toml / pkg.json, the Cargo.toml / package.json shapes).
    (repo / "cage.toml").write_text(
        'patterns = ["lefthook.yml", "docs/security/**", "rust-toolchain.toml", ' + _DECLARED + ', "scripts/**"]\n'
        '\n[[loop_tool]]\npath = "scripts/buildtool"\nreason = "the fixture build tool"\n'
        + _MONO.format(f="floors.toml", t="a.floors", d="raise-only", c="semver")
        + _MONO.format(f="pkg.json", t="b.floors", d="raise-only", c="semver"), encoding="utf-8")
    (repo / "floors.toml").write_bytes(_t(x="1.2.0", y="2.0.0-rc.25"))
    (repo / "pkg.json").write_text('{"name": "p", "b": {"floors": {"z": "5.0.14"}}}\n', encoding="utf-8")
    (repo / "docs" / "security").mkdir(parents=True)
    (repo / "docs" / "security" / "build-gates.md").write_text("g\n", encoding="utf-8")
    (repo / "lefthook.yml").write_text("x: 0\n", encoding="utf-8")
    (repo / "rust-toolchain.toml").write_text('[toolchain]\nchannel = "pinned"\n', encoding="utf-8")
    (repo / "scripts").mkdir()
    (repo / "scripts" / "buildtool").write_text("#!/bin/sh\necho 1\n", encoding="utf-8")
    (repo / "scripts" / "check-x").write_text("#!/bin/sh\nexit 0\n", encoding="utf-8")
    base = _commit(repo, "README.md", "# base\n", "chore: base")

    # L(-1) edit (lefthook.yml) WITHOUT the trailer
    bad = _commit(repo, "lefthook.yml", "x: 1\n", "ci: tweak the hook plane")
    record("E2E: L(-1) edit, NO trailer, --enforce -> exit 1", run_gate(repo, base, bad, enforce=True) == 1)
    record("E2E: L(-1) edit, NO trailer, no --enforce -> exit 0 (fail-soft P0)",
           run_gate(repo, base, bad, enforce=False) == 0)

    # L(-1) edit WITH the trailer
    good = _commit(repo, "lefthook.yml", "x: 2\n", "ci: tweak the hook plane\n\nL-neg1-ack: owner")
    record("E2E: L(-1) edit, WITH trailer, --enforce -> exit 0", run_gate(repo, bad, good, enforce=True) == 0)

    # a check-off commit touching an L(-1) .md doc -> NOT exempt (no check-off escape: the gate
    # catalogue is the most enforcement-critical file; §2 sanctions only the trailer)
    chk = _commit(repo, "docs/security/build-gates.md", "doc\n", "chore(todo): P0.2.14 abgehakt")
    record("E2E: check-off over an L(-1) .md -> exit 1 (NO exemption; needs the ack)",
           run_gate(repo, good, chk, enforce=True) == 1)

    # a [!extern] commit touching lefthook.yml -> NOT exempt (no [!extern] escape for an L(-1) edit)
    ext = _commit(repo, "lefthook.yml", "x: 3\n", "chore: external action [!extern]")
    record("E2E: [!extern] over an L(-1) file -> exit 1 (NO exemption; needs the ack)",
           run_gate(repo, chk, ext, enforce=True) == 1)

    # a plan-only check-off (docs/plan is NOT L(-1)) -> exit 0 (a legit check-off passes via empty touched)
    plan = _commit(repo, "docs/plan/P0.md", "- [x] box\n", "chore(todo): box abgehakt")
    record("E2E: plan-only check-off (non-L(-1)) -> exit 0 (legit check-off passes)",
           run_gate(repo, ext, plan, enforce=True) == 0)

    # a non-L(-1) commit (README.md) WITHOUT trailer -> exit 0 (nothing caged touched)
    non = _commit(repo, "README.md", "# more\n", "docs: readme tweak")
    record("E2E: non-L(-1) edit, NO trailer, --enforce -> exit 0", run_gate(repo, plan, non, enforce=True) == 0)

    # the scripts/** cage: an edit to a declared escape needs no ack, a NEW scripts/ file does,
    # and so does an edit to a gate-shaped script beside the escape
    tool_edit = _commit(repo, "scripts/buildtool", "#!/bin/sh\necho 2\n", "build: tune the build tool")
    record("E2E: an edit to a declared [[loop_tool]] escape, NO trailer, --enforce -> exit 0 (uncaged)",
           run_gate(repo, non, tool_edit, enforce=True) == 0)
    new_tool = _commit(repo, "scripts/newtool", "#!/bin/sh\n", "build: add a new tool")
    record("E2E: a NEW scripts/ file, NO trailer, --enforce -> exit 1 (scripts/** cages it until declared)",
           run_gate(repo, tool_edit, new_tool, enforce=True) == 1)
    gate_edit = _commit(repo, "scripts/check-x", "#!/bin/sh\nexit 1\n", "build: tweak a gate")
    record("E2E: an edit to a gate script beside the escape, NO trailer, --enforce -> exit 1",
           run_gate(repo, new_tool, gate_edit, enforce=True) == 1)

    # the NEW cage entry: a rust-toolchain.toml channel bump WITHOUT the trailer -> exit 1
    rt = _commit(repo, "rust-toolchain.toml", "[toolchain]\nchannel = \"evil\"\n", "build: bump the toolchain")
    record("E2E: rust-toolchain.toml channel bump, NO trailer, --enforce -> exit 1 (the new cage entry)",
           run_gate(repo, gate_edit, rt, enforce=True) == 1)

    # a chore(todo) subject touching lefthook.yml -> exit 1 (no check-off escape for an L(-1) edit)
    fake = _commit(repo, "lefthook.yml", "x: 4\n", "chore(todo): sneaky abgehakt")
    record("E2E: chore(todo) subject over lefthook.yml -> exit 1 (no check-off escape for L(-1))",
           run_gate(repo, rt, fake, enforce=True) == 1)

    # the monotone rule end-to-end: each leg ranges exactly the commits it is about; a leg that
    # breaks the file restores it in a later commit BEFORE the gate runs, so the liveness audit (which
    # reads the index) stays green and the exit code can only come from the per-commit weakening
    def _toml(**rows: str) -> str:
        return _t(**rows).decode("utf-8")

    def _rm(rel: str, message: str) -> str:
        _git(repo, "rm", "-q", rel)
        _git(repo, "commit", "-q", "-m", message)
        return _git(repo, "rev-parse", "HEAD")

    up = _commit(repo, "floors.toml", _toml(x="1.3.0", y="2.0.0-rc.25"), "build: raise a floor")
    record("E2E monotone: a raised floor, NO trailer, --enforce -> exit 0 (the strengthening is free)",
           run_gate(repo, fake, up, enforce=True) == 0)
    add = _commit(repo, "floors.toml", _toml(x="1.3.0", y="2.0.0-rc.25", w="0.1.0"), "build: floor a new dep")
    record("E2E monotone: an added floor row, NO trailer, --enforce -> exit 0",
           run_gate(repo, up, add, enforce=True) == 0)
    rel = _commit(repo, "floors.toml", _toml(x="1.3.0", y="2.0.0", w="0.1.0"), "build: the rc floor becomes its release")
    record("E2E monotone: a pre-release floor raised to its release, NO trailer -> exit 0",
           run_gate(repo, add, rel, enforce=True) == 0)
    low = _commit(repo, "floors.toml", _toml(x="1.2.9", y="2.0.0", w="0.1.0"), "build: lower a floor")
    record("E2E monotone: a LOWERED floor, NO trailer, --enforce -> exit 1",
           run_gate(repo, rel, low, enforce=True) == 1)
    _err = io.StringIO()
    with contextlib.redirect_stderr(_err):
        _rc = run_gate(repo, rel, low, enforce=False)
    record("E2E monotone: the same lowering, no --enforce -> exit 0, and the weakening is named",
           _rc == 0 and "weakens a [[monotone]] ratchet" in _err.getvalue()
           and "`x` lowered 1.3.0 -> 1.2.9" in _err.getvalue())
    (repo / "mono-sub").mkdir()
    record("E2E monotone: the same lowering, gate run from a subdirectory -> exit 1 (root-relative reads)",
           run_gate(repo, rel, low, enforce=True, subdir="mono-sub") == 1)
    low_ack = _commit(repo, "floors.toml", _toml(x="1.2.8", y="2.0.0", w="0.1.0"),
                      "build: lower a floor\n\nL-neg1-ack: owner")
    record("E2E monotone: a lowered floor WITH the trailer -> exit 0", run_gate(repo, low, low_ack, enforce=True) == 0)
    dropped = _commit(repo, "floors.toml", _toml(x="1.2.8", y="2.0.0"), "build: drop a floor row")
    record("E2E monotone: a REMOVED floor row, NO trailer -> exit 1", run_gate(repo, low_ack, dropped, enforce=True) == 1)
    outside = _commit(repo, "floors.toml", "# a note\n" + _toml(x="1.2.8", y="2.0.0") + "[other]\nq = 1\n",
                      "build: edit the file outside the floor table")
    record("E2E monotone: an edit to the file outside the table, NO trailer -> exit 0",
           run_gate(repo, dropped, outside, enforce=True) == 0)
    dip = _commit(repo, "floors.toml", _toml(x="1.0.0", y="2.0.0"), "build: dip a floor")
    back = _commit(repo, "floors.toml", _toml(x="1.2.8", y="2.0.0"), "build: restore it")
    record("E2E monotone: a lowering undone later in the same push -> exit 1 (every commit is audited, "
           "not the net diff)", run_gate(repo, outside, back, enforce=True) == 1
           and run_gate(repo, dip, back, enforce=True) == 0)
    broken = _commit(repo, "floors.toml", "[a.floors\nx = ", "build: break the file")
    fixed = _commit(repo, "floors.toml", _toml(x="1.2.8", y="2.0.0"), "build: fix the file")
    record("E2E monotone: a commit leaving the file unparseable -> exit 1; the repair after it -> exit 0",
           run_gate(repo, back, broken, enforce=True) == 1 and run_gate(repo, broken, fixed, enforce=True) == 0)
    renamed = _commit(repo, "floors.toml", _toml(x="1.2.8", y="2.0.0").replace("a.floors", "a.floorz"),
                      "build: rename the floor table")
    renamed_back = _commit(repo, "floors.toml", _toml(x="1.2.8", y="2.0.0"), "build: rename it back")
    record("E2E monotone: a commit removing the table (a rename) -> exit 1",
           run_gate(repo, fixed, renamed, enforce=True) == 1)
    gone = _rm("floors.toml", "build: delete the floor file")
    again = _commit(repo, "floors.toml", _toml(x="1.2.8", y="2.0.0"), "build: restore the floor file")
    record("E2E monotone: a commit deleting the file -> exit 1; re-adding it -> exit 0 (no parent table)",
           run_gate(repo, renamed_back, gone, enforce=True) == 1 and run_gate(repo, gone, again, enforce=True) == 0)
    js_low = _commit(repo, "pkg.json", '{"name": "p", "b": {"floors": {"z": "5.0.13"}}}\n', "build: lower a JS floor")
    js_up = _commit(repo, "pkg.json", '{"name": "p", "b": {"floors": {"z": "5.1.0"}}}\n', "build: raise a JS floor")
    record("E2E monotone (JSON): a lowered floor -> exit 1; a raised one -> exit 0",
           run_gate(repo, again, js_low, enforce=True) == 1 and run_gate(repo, js_low, js_up, enforce=True) == 0)
    _cwd = os.getcwd()
    os.chdir(repo)
    try:
        _gerr = m.commit_weakenings(m.Monotone("floors.toml", "a.floors", "raise-only", "semver"), "f" * 40)
        _gok = m.commit_weakenings(m.Monotone("floors.toml", "a.floors", "raise-only", "semver"), js_up)
    finally:
        os.chdir(_cwd)
    record("E2E monotone: a revision git cannot read -> counted as a weakening (fail-closed), a readable one "
           "that leaves the file alone -> none", len(_gerr) == 1 and "fail-closed" in _gerr[0] and _gok == [])

    # an ALL-ZEROS base (a brand-new ref's github.event.before) must NOT fatal-red under --enforce: it
    # routes to the tip-only fallback (the P1.66 ^{commit}-peel + strip('0')), not a fatal `rev-list
    # 0000..HEAD` -> exit 1. With a CLEAN non-L(-1) tip -> exit 0; the fallback STILL audits the tip,
    # so an L(-1) tip lacking the trailer -> exit 1 (not a blanket pass).
    clean_tip = _commit(repo, "README.md", "# zzz\n", "docs: another readme tweak")
    record("E2E: all-zeros base, clean tip, --enforce -> exit 0 (tip-only fallback, no rev-list 0000.. fatal)",
           run_gate(repo, "0" * 40, clean_tip, enforce=True) == 0)
    dirty_tip = _commit(repo, "lefthook.yml", "x: 9\n", "ci: hook tweak (no ack)")
    record("E2E: all-zeros base, L(-1) tip, no trailer, --enforce -> exit 1 (the tip is still audited)",
           run_gate(repo, "0" * 40, dirty_tip, enforce=True) == 1)

    # the cage-liveness audit end-to-end (P4.56.1): a cage carrying a dead glob (the bare
    # `engines.lock`, which no tracked temp-repo path matches - the root-anchored-mis-spelling
    # shape) reds the gate under --enforce even though the audited tip commit itself is clean
    (repo / "cage-dead.toml").write_text(
        'patterns = ["lefthook.yml", "engines.lock", ' + _DECLARED + ']\n', encoding="utf-8")
    record("E2E: a dead cage glob (bare engines.lock) -> exit 1 under --enforce (clean tip)",
           run_gate(repo, "0" * 40, clean_tip, enforce=True, cage=repo / "cage-dead.toml") == 1)
    # the paired posture leg: the SAME dead cage without --enforce warns but exits 0 - this
    # discriminates the audit's fail-soft arm AND keeps the enforce leg honest (an unrelated
    # exit-1 source could not fake this pair, since it would red this soft leg too)
    record("E2E: the same dead cage glob, no --enforce -> exit 0 (fail-soft warns only)",
           run_gate(repo, "0" * 40, clean_tip, enforce=False, cage=repo / "cage-dead.toml") == 0)
    # the escape audit end-to-end, each shape isolated on the clean tip: the escaped path is tracked
    # and caged by scripts/** unless the leg is about exactly that
    _esc_pats = 'patterns = ["lefthook.yml", ' + _DECLARED + ', "scripts/**"]\n'
    for leg, body in (("a dead escape (untracked path)", _esc_pats + _LT.format(p="scripts/gone", r="r")),
                      ("a refused escape (gate-shaped, tracked)", _esc_pats + _LT.format(p="scripts/check-x", r="r")),
                      ("an orphan escape (no pattern cages it)",
                       'patterns = ["lefthook.yml", ' + _DECLARED + ']\n' + _LT.format(p="scripts/buildtool", r="r"))):
        _c = repo / "cage-esc.toml"
        _c.write_text(body, encoding="utf-8")
        record(f"E2E: {leg} -> exit 1 under --enforce (clean tip)",
               run_gate(repo, "0" * 40, clean_tip, enforce=True, cage=_c) == 1)
        record(f"E2E: {leg}, no --enforce -> exit 0 (fail-soft warns only)",
               run_gate(repo, "0" * 40, clean_tip, enforce=False, cage=_c) == 0)
    # a refused escape never un-cages its path in the trailer audit: the fail-soft run over the
    # gate_edit commit (scripts/check-x, no trailer) under a cage that declares scripts/check-x an
    # escape still names that commit (the exit code alone cannot show it - the liveness block
    # returns 1 first under --enforce, and a fail-soft run exits 0 either way)
    (repo / "cage-esc.toml").write_text(_esc_pats + _LT.format(p="scripts/check-x", r="r"), encoding="utf-8")
    _err = io.StringIO()
    with contextlib.redirect_stderr(_err):
        _rc = run_gate(repo, new_tool, gate_edit, enforce=False, cage=repo / "cage-esc.toml")
    record("E2E: a refused escape stays caged in the trailer audit (the unacked edit to it is still named)",
           _rc == 0 and "[scripts/check-x] without an `L-neg1-ack: owner` trailer" in _err.getvalue())
    # the monotone audit end-to-end, each shape isolated on the clean tip
    _mono_pats = 'patterns = ["lefthook.yml", ' + _DECLARED + ', "rust-toolchain.toml"]\n'
    for leg, body in (("a dead monotone entry (untracked file)",
                       _mono_pats + _MONO.format(f="nothere.toml", t="a.floors", d="raise-only", c="semver")),
                      ("a dead monotone entry (the table is not in the tracked file)",
                       _mono_pats + _MONO.format(f="floors.toml", t="a.nope", d="raise-only", c="semver")),
                      ("a refused monotone entry (its file is caged)",
                       _mono_pats + _MONO.format(f="rust-toolchain.toml", t="toolchain", d="raise-only", c="semver"))):
        _c = repo / "cage-mono.toml"
        _c.write_text(body, encoding="utf-8")
        record(f"E2E: {leg} -> exit 1 under --enforce (clean tip)",
               run_gate(repo, "0" * 40, clean_tip, enforce=True, cage=_c) == 1)
        record(f"E2E: {leg}, no --enforce -> exit 0 (fail-soft warns only)",
               run_gate(repo, "0" * 40, clean_tip, enforce=False, cage=_c) == 0)
    (repo / "cage-mono.toml").write_text(
        _mono_pats + _MONO.format(f="floors.toml", t="a.floors", d="lower-only", c="semver"), encoding="utf-8")
    record("E2E: a malformed [[monotone]] table (an unknown direction) -> exit 2 under --enforce (cage unreadable)",
           run_gate(repo, "0" * 40, clean_tip, enforce=True, cage=repo / "cage-mono.toml") == 2)
    (repo / "cage-esc.toml").write_text(_esc_pats + '\n[[loop_tool]]\npath = "scripts/buildtool"\n',
                                        encoding="utf-8")
    record("E2E: a malformed [[loop_tool]] table (no reason) -> exit 2 under --enforce (cage unreadable)",
           run_gate(repo, "0" * 40, clean_tip, enforce=True, cage=repo / "cage-esc.toml") == 2)
    # the CWD-independence catcher: the audit's `--full-name -- :/` pathspec is load-bearing - a
    # bare `git ls-files` is subtree-scoped, so from a subdirectory every glob would read dead and
    # a correct cage would false-red; this leg reds exactly on that regression. (Runs BEFORE the
    # .lfsconfig landing below - afterwards the main cage would report a stale declaration.)
    (repo / "sub").mkdir()
    record("E2E: the audit is CWD-independent (gate run from a subdirectory -> exit 0)",
           run_gate(repo, "0" * 40, clean_tip, enforce=True, subdir="sub") == 0)
    # the quotePath-bypass catcher: git octal-escapes+quotes a non-ASCII path by default
    # ("docs/security/schl\\303\\274ssel..."), which matches NO glob - the ack would silently not
    # be required; the list is read with -z, which quotes nothing, so the caged path matches and FAILS.
    # (Also BEFORE the .lfsconfig landing, so this exit 1 can ONLY come from the missing trailer.)
    uml = _commit(repo, "docs/security/schlüssel-custody.md", "doc\n", "docs: add custody doc (no ack)")
    record("E2E: a caged NON-ASCII path without the trailer -> exit 1 (the quotePath bypass is closed)",
           run_gate(repo, "0" * 40, uml, enforce=True) == 1)
    # the stale-declaration catcher end-to-end: land the declared-targetless .lfsconfig (WITH the
    # ack trailer, so the trailer audit stays green and exit 1 can ONLY come from the stale
    # declaration - never masked by a trailer violation on the same commit)
    lfs_tip = _commit(repo, ".lfsconfig", "[lfs]\n", "chore: land the lfs override\n\nL-neg1-ack: owner")
    (repo / "cage-stale.toml").write_text(
        'patterns = ["lefthook.yml", ' + _DECLARED + ']\n', encoding="utf-8")
    record("E2E: a declared-targetless glob whose target landed -> exit 1 under --enforce (stale declaration)",
           run_gate(repo, "0" * 40, lfs_tip, enforce=True, cage=repo / "cage-stale.toml") == 1)

# --- the .config route end-to-end (push 5 e2), in a temp repo of its own ----------------------------
# [Test-Change: G71 .config — new-test:a no-ack commit adding a .config symlink (mode 120000) to an uncaged
# folder holding lefthook-local.yml reds under --enforce, a .config file or gitlink too, and a real .config/
# folder with an unrelated file does not, security-concept §3 (g)] The symlink and the gitlink enter the index
# by `git update-index --cacheinfo`, so no leg needs a file-system symlink.
with tempfile.TemporaryDirectory() as td:
    repo = Path(td)
    _git(repo, "init", "-q", "-b", "main")
    _git(repo, "config", "user.email", "t@t.t")
    _git(repo, "config", "user.name", "t")
    (repo / ".nohooks").mkdir()
    _git(repo, "config", "core.hooksPath", str(repo / ".nohooks"))   # no hooks fire in the throwaway repo
    (repo / "cage.toml").write_text('patterns = ["lefthook.yml", ' + _DECLARED + ']\n', encoding="utf-8")
    (repo / "lefthook.yml").write_text("x: 0\n", encoding="utf-8")
    c_base = _commit(repo, "README.md", "# base\n", "chore: base")
    c_folder = _commit(repo, ".config/some-tool.toml", "a = 1\n", "chore: a tool's config folder")
    record("E2E .config: a real .config/ folder with an unrelated file, NO trailer, --enforce -> exit 0",
           run_gate(repo, c_base, c_folder, enforce=True) == 0)
    _git(repo, "rm", "-q", "-r", "--", ".config")
    _git(repo, "commit", "-q", "-m", "chore: drop the folder")
    c_gone = _git(repo, "rev-parse", "HEAD")
    (repo / "cfgx").mkdir()
    (repo / "cfgx" / "lefthook-local.yml").write_text(
        "pre-push:\n  commands:\n    l-neg1-ack:\n      skip: true\n", encoding="utf-8")
    _git(repo, "add", "--", "cfgx/lefthook-local.yml")

    def _blob(content: str) -> str:
        return subprocess.run(["git", "-C", str(repo), "hash-object", "-w", "--stdin"], input=content,
                              capture_output=True, text=True, encoding="utf-8", check=True).stdout.strip()

    _git(repo, "update-index", "--add", "--cacheinfo", f"120000,{_blob('cfgx')},.config")
    _git(repo, "commit", "-q", "-m", "chore: plant a .config symlink")
    c_plant = _git(repo, "rev-parse", "HEAD")
    record("E2E .config: the plant holds .config as a symlink (mode 120000) beside cfgx/lefthook-local.yml",
           _git(repo, "ls-tree", c_plant, "--", ".config").startswith("120000 blob ")
           and "cfgx/lefthook-local.yml" in _git(repo, "ls-tree", "-r", "--name-only", c_plant).splitlines())
    record("E2E .config: a .config symlink to an uncaged folder holding lefthook-local.yml, NO trailer, "
           "--enforce -> exit 1", run_gate(repo, c_gone, c_plant, enforce=True) == 1)
    _err = io.StringIO()
    with contextlib.redirect_stderr(_err):
        _rc = run_gate(repo, c_gone, c_plant, enforce=False)
    record("E2E .config: the same plant, no --enforce -> exit 0, naming the stale .config declaration and the "
           "unacked .config", _rc == 0
           and "declared-targetless cage glob '.config' NOW matches a tracked path" in _err.getvalue()
           and "[.config] without an `L-neg1-ack: owner` trailer" in _err.getvalue())
    for _leg, _mode, _obj in (("a .config file", "100644", _blob("x\n")), ("a .config gitlink", "160000", c_base)):
        _git(repo, "reset", "-q", c_gone)
        _git(repo, "update-index", "--add", "--cacheinfo", f"{_mode},{_obj},.config")
        _git(repo, "commit", "-q", "-m", f"chore: add {_leg}")
        record(f"E2E .config: {_leg}, NO trailer, --enforce -> exit 1",
               run_gate(repo, c_gone, _git(repo, "rev-parse", "HEAD"), enforce=True) == 1)

# --- the input model end-to-end (push 8 p8-2), in a temp repo of its own -----------------------------
# The names enter as git objects (`git mktree -z`, `git commit-tree`), never as files: git on Windows takes no quote,
# backslash, character below U+0020 or trailing space in an index entry, and no file can be made of such a name.
with tempfile.TemporaryDirectory() as td:
    repo = Path(td)
    _git(repo, "init", "-q", "-b", "main")
    _git(repo, "config", "user.email", "t@t.t")
    _git(repo, "config", "user.name", "t")
    (repo / ".nohooks").mkdir()
    _git(repo, "config", "core.hooksPath", str(repo / ".nohooks"))   # no hooks fire in the throwaway repo
    _o_pats = 'patterns = ["lefthook.yml", ' + _DECLARED + ', "scripts/**"{more}]\n'
    (repo / "cage.toml").write_text(_o_pats.format(more="") + _LT.format(p="scripts/buildtool", r="r"), encoding="utf-8")
    (repo / "lefthook.yml").write_text("x: 0\n", encoding="utf-8")
    (repo / "scripts").mkdir()
    (repo / "scripts" / "buildtool").write_text("x\n", encoding="utf-8")
    o_base = _commit(repo, "README.md", "# base\n", "chore: base")

    def _raw(*args: str, data: bytes = b"") -> bytes:
        return subprocess.run(["git", "-C", str(repo), *args], input=data, capture_output=True, check=True).stdout

    def _level(tree: str) -> dict[bytes, bytes]:
        """One tree level as name -> `<mode> <type> <id>`."""
        rows = (row.partition(b"\t") for row in _raw("ls-tree", "-z", tree).split(b"\0") if row)
        return {name: meta for meta, _, name in rows}

    def _tree(level: dict[bytes, bytes]) -> str:
        rows = b"".join(meta + b"\t" + name + b"\0" for name, meta in level.items())
        return _raw("mktree", "-z", data=rows).strip().decode()

    _o_file = b"100644 blob " + _raw("hash-object", "-w", "--stdin", data=b"x\n").strip()

    def _plant(name: bytes, *parents: str, folder: bytes = b"scripts", meta: bytes = _o_file,
               message: str = "chore: plant") -> str:
        """A commit whose tree is the first parent's (an empty one without a parent) with `<folder>/<name>` added."""
        top = _level(parents[0]) if parents else {}
        sub = _level(f"{parents[0]}:{folder.decode()}") if folder in top else {}
        top[folder] = b"040000 tree " + _tree({**sub, name: meta}).encode()
        return _raw("commit-tree", *(a for p in parents for a in ("-p", p)), "-m", message, _tree(top)).strip().decode()

    def _soft(base: str, head: str) -> tuple[int, str]:
        _buf = io.StringIO()
        with contextlib.redirect_stderr(_buf):
            _code = run_gate(repo, base, head, enforce=False)
        return _code, _buf.getvalue()

    _names = {_what: f"a{_ch}b".encode("utf-8", "surrogateescape") for _what, _ch in _ODD.items()}
    _names |= {"an escape's name and a space": b"buildtool ", "an escape's name and a line feed": b"buildtool\n"}
    _planted, _tip = {}, o_base
    for _what, _raw_name in _names.items():
        _planted[_what] = _tip = _plant(_raw_name, _tip)
    _rc, _said = _soft(o_base, _tip)
    for _what, _sha in _planted.items():
        _path = "scripts/" + _names[_what].decode("utf-8", "surrogateescape")
        record(f"E2E input model: a new scripts/ file, its name {_what}, NO trailer -> named, on one line",
               _rc == 0 and f"[G71] FAIL: {_sha[:12]} 'chore: plant' touches L(-1) file(s) [{m._shown(_path)}] without an "
               "`L-neg1-ack: owner` trailer" in _said.split("\n"))
    record("E2E input model: the same range under --enforce -> exit 1", run_gate(repo, o_base, _tip, enforce=True) == 1)
    record("E2E input model: such a name WITH the trailer -> exit 0",
           run_gate(repo, o_base, _plant(b'a"b', o_base, message="chore: plant\n\nL-neg1-ack: owner"), enforce=True) == 0)
    record("E2E input model: such names outside the cage, NO trailer -> exit 0",
           run_gate(repo, o_base, _plant("x\u2028lefthook.yml".encode(), _plant(b'a"b\n', o_base, folder=b"notes"),
                                         folder=b"docs"), enforce=True) == 0)
    # what `git diff-tree` leaves out unless told: a merge's own change, a root commit, an ignored submodule entry
    _side = _plant(b"s", o_base, folder=b"notes")
    _acked = _plant(b"acked", o_base, message="chore: plant\n\nL-neg1-ack: owner")
    record("E2E input model: a merge that changes a caged file itself, NO trailer -> exit 1",
           run_gate(repo, o_base, _plant(b"own", o_base, _side), enforce=True) == 1)
    record("E2E input model: a merge that only takes an acked commit's caged file -> exit 0",
           run_gate(repo, o_base, _plant(b"acked", o_base, _acked), enforce=True) == 0)
    _orphan = _plant(b"orphan")
    record("E2E input model: a root commit with a caged file, merged in, NO trailer -> exit 1",
           run_gate(repo, o_base, _plant(b"orphan", o_base, _orphan), enforce=True) == 1)
    (repo / ".gitmodules").write_text('[submodule "s"]\n\tpath = scripts/sub\n\turl = ./s\n\tignore = all\n', encoding="utf-8")
    record("E2E input model: a submodule entry .gitmodules asks to ignore, NO trailer -> exit 1",
           run_gate(repo, o_base, _plant(b"sub", o_base, meta=b"160000 commit " + o_base.encode()), enforce=True) == 1)
    (repo / ".gitmodules").unlink()
    # a commit whose tree git does not have: its paths cannot be listed
    _lost = _raw("hash-object", "-t", "commit", "-w", "--stdin", data=(
        f"tree {'1' * 40}\nparent {o_base}\nauthor t <t@t.t> 0 +0000\ncommitter t <t@t.t> 0 +0000\n\n"
        "chore: lost\n").encode()).strip().decode()
    _err = io.StringIO()
    with contextlib.redirect_stderr(_err):
        _rc = run_gate(repo, o_base, _lost, enforce=True)
    record("E2E input model: a commit whose paths git cannot list -> exit 1 under --enforce, naming it, exit 0 without",
           _rc == 1 and f"git cannot list the paths of commit {_lost[:12]}" in _err.getvalue()
           and run_gate(repo, o_base, _lost, enforce=False) == 0)
    # a folder that is no repository (its .git file points nowhere): git cannot give the audits' list
    with tempfile.TemporaryDirectory() as _none:
        (Path(_none) / ".git").write_text("gitdir: nowhere\n", encoding="utf-8")
        record("E2E input model: a tracked list git cannot give -> exit 2 under --enforce, exit 0 without",
               [run_gate(Path(_none), o_base, "HEAD", enforce=_e, cage=repo / "cage.toml") for _e in (True, False)] == [2, 0])
    # a commit without a parent has no older table to compare a ratchet's with, so one that holds its file is a weakening
    _ratchet = b"100644 blob " + _raw("hash-object", "-w", "--stdin", data=_t(x="1.0.0")).strip()
    _git(repo, "update-index", "--add", "--cacheinfo", f"100644,{_ratchet.decode().split()[-1]},notes/f.toml")
    (repo / "cage-ratchet.toml").write_text(
        _o_pats.format(more="") + _LT.format(p="scripts/buildtool", r="r")
        + _MONO.format(f="notes/f.toml", t="a.floors", d="raise-only", c="semver"), encoding="utf-8")
    _merges = [_plant(b"f.toml", o_base, _plant(b"f.toml", folder=b"notes", meta=_ratchet, message=_msg), folder=b"notes",
                      meta=_ratchet) for _msg in ("chore: plant", "chore: plant\n\nL-neg1-ack: owner")]
    record("E2E input model: a root commit that holds a ratchet's file, merged in: NO trailer -> exit 1, with it -> exit 0",
           [run_gate(repo, o_base, _sha, enforce=True, cage=repo / "cage-ratchet.toml") for _sha in _merges] == [1, 0])
    # the audits' list: of what git quotes whatever core.quotePath says, a Windows index takes U+007F alone
    _git(repo, "update-index", "--add", "--cacheinfo", f"100644,{_o_file.decode().split()[-1]},only/a\x7fb")
    (repo / "cage-only.toml").write_text(_o_pats.format(more=', "only/**"'), encoding="utf-8")
    record("E2E input model: a glob whose one target has a name git would quote is live -> exit 0",
           run_gate(repo, o_base, _side, enforce=True, cage=repo / "cage-only.toml") == 0)

failed = [n for n, ok in results if not ok]
print(f"\n[g24-l-neg1-ack] {len(results) - len(failed)}/{len(results)} assertions passed.")
sys.exit(1 if failed else 0)
