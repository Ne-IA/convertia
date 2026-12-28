#!/usr/bin/env python3
"""g24-branch-protection.py - G24 self-test for check-branch-protection (P0.2.8, G56a).

Drives main() over GitHub's answers with a stand-in for `gh`: the settings `main` is to have are green, each state
that opens a way around them is red with exit 1 and names its finding, and so is an answer that cannot be read.
Proves the transient-retry classifier, api_json under the gate plane's network retry policy (scripts/net-retry, with
a fake `gh` and a fake clock), and that main() handles a missing repo per posture. Sub-check (f) is retired (plan-lint
check 21 asserts the G29 rule-(i) file). stdlib-only. Exit 0 = all held; 1 = a self-test failed.
"""
import contextlib
import importlib.machinery
import importlib.util
import io
import json
import subprocess
import sys
from pathlib import Path
from unittest import mock
for _stream in (sys.stdout, sys.stderr):          # the console's codepage is not this script's concern (G9 invariant i)
    if hasattr(_stream, "reconfigure"):
        _stream.reconfigure(encoding="utf-8", errors="replace")

SCRIPT = Path(__file__).resolve().parents[2] / "scripts" / "check-branch-protection"
_loader = importlib.machinery.SourceFileLoader("cbp", str(SCRIPT))
_spec = importlib.util.spec_from_loader("cbp", _loader)
m = importlib.util.module_from_spec(_spec)
_loader.exec_module(m)

results: list[tuple[str, bool]] = []


def record(name: str, ok: bool, detail: str = "") -> None:
    results.append((name, ok))
    print(f"[{'PASS' if ok else 'FAIL'}] {name}{(' - ' + detail) if detail else ''}")


# [Test-Change: G56a sub-check (f) retired — old-obsolete+new-correct, build-gates §6 item 21] the (f) taint
# OR-gate (CodeQL default setup or a Semgrep `mode: taint` file) and its Semgrep-dir probe are gone from the
# script: plan-lint check 21 asserts the G29 rule-(i) file (its comment-decoy legs moved there) and CodeQL is
# not adopted for v1 (gate-status.md), so the taint_or_gate and semgrep_taint_ruleset_present legs retire.

# --- api_json transient-retry classification (the spurious-red-main guard, G56a) --------------
# A transient gh/network failure (TLS/connection hiccup, 5xx/429) is retried before the gate
# fail-CLOSES; a 404 / non-transient HTTP error (403/auth) is NOT (it returns on the first try).
record("transient: TLS handshake timeout -> retried",
       bool(m._TRANSIENT_RE.search("Post https://api.github.com: net/http: TLS handshake timeout")))
record("transient: 502 Bad Gateway -> retried", bool(m._TRANSIENT_RE.search("HTTP 502: Bad Gateway")))
record("transient: 503 Service Unavailable -> retried", bool(m._TRANSIENT_RE.search("HTTP 503: Service Unavailable")))
record("transient: connection reset -> retried", bool(m._TRANSIENT_RE.search("read tcp: connection reset by peer")))
record("transient: 429 secondary rate limit -> retried",
       bool(m._TRANSIENT_RE.search("HTTP 429: too many requests (secondary rate limit)")))
record("non-transient: 404 NOT retried", not m._TRANSIENT_RE.search("HTTP 404: Not Found"))
record("non-transient: 403 forbidden NOT retried", not m._TRANSIENT_RE.search("HTTP 403: Forbidden (token lacks scope)"))


# --- api_json under the gate plane's one network retry policy (scripts/net-retry, build-gates §0) --------------
# Driven with a fake `run_bounded` of the gate's own policy module (patched only inside the context manager) and a
# fake-clock Retrier from it, so no leg waits: the pauses are the policy's (2 s doubling to a 60 s cap, until 300 s
# after the first failure) - a gate back on its own fixed pauses reds here. gh's status is read from its status line
# only (`gh_status`), so a `404` inside a request path names no status.
class _Clock:
    def __init__(self) -> None:
        self.now = 0.0
        self.pauses: list[float] = []

    def clock(self) -> float:
        return self.now

    def sleep(self, seconds: float) -> None:
        self.pauses.append(seconds)
        self.now += seconds


_BOUNDS_SEEN: list[float] = []      # the wall-clock bound of every gh run the fake answered


def _api(outcomes: list, fresh: bool = True) -> tuple[tuple, int, _Clock]:
    """api_json('repos/o/r') over a scripted gh: each entry is (returncode, stdout, stderr); the last entry repeats.
    `fresh` installs a new fake-clock Retrier first. Returns (the api_json result, the number of gh runs, the fake
    clock); every run's bound is kept in _BOUNDS_SEEN."""
    fc = _Clock()
    if fresh:
        m._RETRY = m._NET.Retrier("G56a", clock=fc.clock, sleep=fc.sleep, rng=lambda: 1.0, log=lambda _msg: None)
    calls = {"n": 0}

    def fake_run_bounded(cmd, seconds, *, env=None):
        _BOUNDS_SEEN.append(seconds)
        step = outcomes[min(calls["n"], len(outcomes) - 1)]
        calls["n"] += 1
        return subprocess.CompletedProcess(cmd, step[0], step[1], step[2])

    with mock.patch.object(m._NET, "run_bounded", fake_run_bounded):
        result = m.api_json("repos/o/r")
    return result, calls["n"], fc


_REAL_RETRY = m._RETRY
_GH_502 = (1, "", "gh: HTTP 502: Bad Gateway (https://api.github.com/repos/o/r)")
res, n, fc = _api([_GH_502, _GH_502, (0, '{"a": 1}', "")])
record("api_json retry: a transient 502 is retried with the policy's pauses (2 s, 4 s) until the read succeeds",
       res == ("ok", {"a": 1}, "") and n == 3 and fc.pauses == [2.0, 4.0])
res, n, fc = _api([(1, "", "gh: Not Found (HTTP 404)")])
record("api_json retry: a 404 returns 'notfound' on the first read (no pause)", res[0] == "notfound" and n == 1
       and fc.pauses == [])
res, n, fc = _api([(1, "", "gh: HTTP 403: Resource not accessible by integration")])
record("api_json retry: a 403 returns 'error' on the first read (no pause)", res[0] == "error" and n == 1
       and fc.pauses == [])
res, n, fc = _api([(124, "", "gh: timed out - no result within the 60 s bound of one attempt"), (0, "[]", "")])
record("api_json retry: a read past its wall-clock bound is a transient timeout, retried",
       res == ("ok", [], "") and n == 2 and fc.pauses == [2.0])
res, n, fc = _api([(1, "", "gh: HTTP 502 (https://api.github.com/repos/o/r/commits/a404b8e/check-runs)"),
                   (0, "{}", "")])
record("api_json retry: a 502 whose request path holds `404` is retried, never read as 'notfound' (the status "
       "comes from gh's status line)", res == ("ok", {}, "") and n == 2 and fc.pauses == [2.0])
res, n, fc = _api([(1, "", "gh: You have exceeded a secondary rate limit (HTTP 403)"), (0, "{}", "")])
record("api_json retry: a 403 naming a secondary rate limit is retried", res == ("ok", {}, "") and n == 2)
res, n, fc = _api([(1, "", 'Post "https://api.github.com/graphql": dial tcp 140.82.112.6:443: connect: '
                           "connection refused"), (0, "{}", "")])
record("api_json retry: a request that got no answer (a refused connection) is retried",
       res == ("ok", {}, "") and n == 2)
record("gh_status: gh's two status-line forms and none", (m.gh_status("gh: Not Found (HTTP 404)"),
       m.gh_status("gh: HTTP 502"), m.gh_status("error: path a404b/HTTP 404x")) == (404, 502, None))
res, n, fc = _api([_GH_502])
record("api_json retry: a transient that outlasts the 300 s window returns 'error' (fail-closed under --enforce)",
       res[0] == "error" and "502" in res[2] and n == 10 and fc.now == 300.0)
res, n, fc = _api([(0, "{}", "")], fresh=False)
record("api_json retry: after a read spent the window, the run's next read is not attempted ('error')",
       res[0] == "error" and "not attempted" in res[2] and n == 0)
record("api_json: every gh read runs under the module's wall-clock bound (_GH_ATTEMPT_TIMEOUT_S, 60 s)",
       bool(_BOUNDS_SEEN) and all(s == m._GH_ATTEMPT_TIMEOUT_S == 60 for s in _BOUNDS_SEEN),
       f"bounds seen {sorted(set(_BOUNDS_SEEN))}")
m._RETRY = _REAL_RETRY

# --- main() over GitHub's answers ---------------------------------------------------------------------------------
# [Test-Change: P0.2.8 — old-obsolete+new-correct, build-gates G56a row] the legs on the single evaluators are now
# states of GitHub driven through main(), so a finding main() drops reds here too. Obsolete: that the admin may bypass
# the required checks (a change reaches `main` only as a pull request), that this script reads a ruleset's patterns
# (GitHub names the rules that reach `main`), and a soft (g) while the signers file is missing (it is there).
# The answers are GitHub's own, from a trial repository that holds these settings, cut to the fields that count.
AT = "repos/o/r"
CHECKS = ("gate-tooling (ubuntu-24.04)", "gate-tooling (macos-26)", "gate-tooling (windows-2022)", "workflow-security",
          "sast", "compile-sanity (ubuntu-24.04)", "compile-sanity (macos-26)", "compile-sanity (windows-2022)")
ADMIN = {"actor_id": 5, "actor_type": "RepositoryRole", "bypass_mode": "always"}
SCANS = {"secret_scanning": {"status": "enabled"}, "secret_scanning_push_protection": {"status": "enabled"}}
PERMS = {"default_workflow_permissions": "read", "can_approve_pull_request_reviews": False}


def ruleset(number, name, *rules, **changed):
    return {"id": number, "name": name, "target": "branch", "enforcement": "active", "rules": rules, "bypass_actors": [],
            "conditions": {"ref_name": {"include": ["refs/heads/main"], "exclude": []}}, **changed}


def checks(*names):
    required = [{"context": name, "integration_id": 15368} for name in names]
    return {"type": "required_status_checks", "parameters": {"required_status_checks": required}}


def pull_request(**methods):
    return {"type": "pull_request", "parameters": {"required_approving_review_count": 0, **methods}}


HISTORY = ruleset(1, "main-protect-history", {"type": "non_fast_forward"}, {"type": "deletion"})
SIGNATURES = ruleset(2, "main-required-signatures", {"type": "required_signatures"})
SQUASH = pull_request(allowed_merge_methods=["squash"])
WAY_IN = ruleset(3, "main-required-status-checks", checks(*CHECKS), SQUASH)
TAGS = ruleset(4, "release-tags-v-protect", {"type": "creation"}, target="tag", bypass_actors=[ADMIN],
               conditions={"ref_name": {"include": ["refs/tags/v*"], "exclude": []}})


def github(*named, beside=()):
    """{path: GitHub's answer} while the rulesets `named` reach `main` and those `beside` do not. A list is a list of
    pages, and each ruleset's rules stand on a page of their own. The plain list of rulesets holds the ones beside as
    well, as GitHub's does: a script that went back to it would count them."""
    every = (*named, *beside)
    return {f"{AT}/rules/branches/main": [[{**rule, "ruleset_id": rs["id"]} for rule in rs["rules"]] for rs in named] or [[]],
            f"{AT}/rulesets": [every], **{f"{AT}/rulesets/{rs['id']}": rs for rs in every},
            AT: {"security_and_analysis": SCANS}, f"{AT}/actions/permissions/workflow": PERMS}


def state(name, wanted, given, enforce=True):
    """Records that main() brings exactly the findings `wanted` (a part of each, in order) and the exit code they call for,
    while `gh` answers from `given` (a number: that HTTP status, a string: that body), every page only with both flags."""
    def fake_run_bounded(cmd, seconds, *, env=None):
        answer = given.get(cmd[-1], 404)
        if isinstance(answer, int):
            return subprocess.CompletedProcess(cmd, 1, "", f"gh: refused (HTTP {answer})")
        if isinstance(answer, list) and not {"--paginate", "--slurp"} <= set(cmd):
            answer = answer[0]
        return subprocess.CompletedProcess(cmd, 0, answer if isinstance(answer, str) else json.dumps(answer), "")

    fc, said = _Clock(), io.StringIO()
    m._RETRY = m._NET.Retrier("G56a", clock=fc.clock, sleep=fc.sleep, rng=lambda: 1.0, log=lambda _msg: None)
    with mock.patch.object(m._NET, "run_bounded", fake_run_bounded), contextlib.redirect_stderr(said), \
            contextlib.redirect_stdout(io.StringIO()):
        code = m.main(["--repo", "o/r"] + ["--enforce"] * enforce)
    found = [line for line in said.getvalue().splitlines() if "FAILED (enforced)" not in line]
    record(f"main: {name}", code == (1 if wanted and enforce else 0) and len(found) == len(wanted)
           and all(part in line for part, line in zip(wanted, found)), f"exit {code}, {found}")


OPEN = "(c) ruleset 'main-required-status-checks' has a bypass actor"
NO_CHECKS, NO_PULL_REQUEST = "(a) required status checks not all", "(g) no rule makes a pull request"
GOOD = github(HISTORY, WAY_IN)

# the changeover to pull requests, in order
BEFORE = github(HISTORY, SIGNATURES, {**WAY_IN, "rules": [checks(*CHECKS)], "bypass_actors": [ADMIN]}, beside=[TAGS])
state("before the changeover (the admin bypasses the checks, no pull-request rule)", [OPEN, NO_PULL_REQUEST], BEFORE)
state("the same without --enforce: printed, exit 0", [OPEN, NO_PULL_REQUEST], BEFORE, enforce=False)
state("the new settings, signature rule still on", [], github(HISTORY, SIGNATURES, WAY_IN, beside=[TAGS]))
state("the new settings, signature rule off", [],
      github(HISTORY, WAY_IN, beside=[{**SIGNATURES, "enforcement": "disabled", "bypass_actors": [ADMIN]}, TAGS]))
state("the new settings, the eight checks spread over two rulesets", [],
      github(HISTORY, ruleset(3, "r", checks(*CHECKS[:4]), SQUASH), ruleset(5, "s", checks(*CHECKS[4:]))))

# an exception for anybody, in any mode, whatever rule it opens
for page, rs in enumerate((HISTORY, SIGNATURES, WAY_IN), 1):
    state(f"the admin bypasses {rs['name']} (its rules stand on page {page})", [f"(c) ruleset {rs['name']!r} has a bypass"],
          github(*({**r, "bypass_actors": [ADMIN]} if r is rs else r for r in (HISTORY, SIGNATURES, WAY_IN))))
for who, mode in (("User", "pull_request"), ("Integration", "exempt")):
    state(f"a {who} bypasses the new ruleset in mode {mode}", [OPEN], github(HISTORY, {
        **WAY_IN, "bypass_actors": [{"actor_id": 42, "actor_type": who, "bypass_mode": mode}]}))
for how, hidden in (("no such field", {k: v for k, v in WAY_IN.items() if k != "bypass_actors"}),
                    ("null", {**WAY_IN, "bypass_actors": None}), ("an empty answer", {})):
    state(f"the token is not shown who bypasses ({how})", ["bypass_actors not readable"], {**GOOD, f"{AT}/rulesets/3": hidden})

# a rule that is gone, too weak, or does not reach `main`
for name in CHECKS:
    state(f"{name} is not required", [f"missing {name}"],
          github(HISTORY, ruleset(3, "r", checks(*(c for c in CHECKS if c != name)), SQUASH)))
for left, open_ in (("deletion", "force-push"), ("non_fast_forward", "branch deletion")):
    state(f"{open_} is open", [f"(b) no rule on the branch blocks {open_}"], github(ruleset(1, "r", {"type": left}), WAY_IN))
for what, rules in (("no pull-request rule", []), ("one that names no merge method (all three)", [pull_request()]),
                    *((f"one for {ways}", [pull_request(allowed_merge_methods=ways)])
                      for ways in (["squash", "merge"], ["squash", "rebase"], ["merge"]))):
    state(f"{what}, signature rule on", [NO_PULL_REQUEST], github(HISTORY, SIGNATURES, ruleset(3, "r", checks(*CHECKS), *rules)))
for what, changed in (("is switched off", {"enforcement": "disabled"}),
                      ("has a pattern that takes `main` out", {"conditions": {"ref_name": {
                          "include": ["refs/heads/main"], "exclude": ["refs/heads/m*"]}}})):
    state(f"the new ruleset {what}", [NO_CHECKS, NO_PULL_REQUEST], github(HISTORY, SIGNATURES, beside=[{**WAY_IN, **changed}]))
state("no ruleset reaches `main`", [NO_CHECKS, "blocks force-push", "blocks branch deletion", NO_PULL_REQUEST], github())

# the settings of the repository itself, and answers that cannot be read
for path, answer, wanted in (
        (AT, {"security_and_analysis": {**SCANS, "secret_scanning": {"status": "disabled"}}}, ["(d) secret-scanning is"]),
        (AT, {"security_and_analysis": {**SCANS, "secret_scanning_push_protection": {}}}, ["(d) secret-scanning push-"]),
        (AT, {}, ["(d) secret-scanning is", "(d) secret-scanning push-"]),
        (f"{AT}/actions/permissions/workflow", {**PERMS, "default_workflow_permissions": "write"}, ["(e) default"]),
        (f"{AT}/actions/permissions/workflow", {**PERMS, "can_approve_pull_request_reviews": True}, ["(e) can_approve"])):
    state(f"{path} answers {answer}", wanted, {**GOOD, path: answer})
for path in (f"{AT}/rules/branches/main", f"{AT}/rulesets/1", AT, f"{AT}/actions/permissions/workflow"):
    for answer in (403, 404, "", "<html>"):
        state(f"{path} answers {answer!r}", [f"could not read {path}:"], {**GOOD, path: answer})
state("GitHub answers nothing but 502, past the retry window", ["could not read"] * 3, dict.fromkeys(GOOD, 502))
m._RETRY = _REAL_RETRY

# --- main() posture on a missing repo (no network needed) -------------------------------------
record("main no-repo, no --enforce -> fail-soft exit 0", m.main(["--repo", ""]) == 0)
record("main no-repo, --enforce -> bad-invocation exit 2", m.main(["--repo", "", "--enforce"]) == 2)

failed = [n for n, ok in results if not ok]
print(f"\n[g24-branch-protection] {len(results) - len(failed)}/{len(results)} assertions passed.")
sys.exit(1 if failed else 0)
