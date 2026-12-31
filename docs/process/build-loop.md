# How we build ConvertIA

> For the leading session. Read it at the start and after every compaction, then go on where the state file says.
> [`CLAUDE.md`](../../CLAUDE.md) holds the rules for everybody, [`box-file.md`](box-file.md) the page every box starts
> from, [`when-something-breaks.md`](when-something-breaks.md) what to do then. The last section is for old references
> alone.

## 1. Who does what

The **leading session** picks the work, writes the orders, sorts the findings, decides, lands and talks to the owner. It
reads summaries and evidence, not everything, so that its memory lasts. The session may do a word or a line itself when
that is quicker than an order; somebody else still looks at it.

- [Scout](roles/scout.md): makes a large box ready and writes its page
- [Sceptic](roles/sceptic.md): attacks that page before anything is built
- [Builder](roles/builder.md): tests first, then the code, then the checks
- [Reviewer](roles/reviewer.md): one look each (build-loop §6)
- [User](roles/user.md): the running app, with only the promise in hand
- [Prover](roles/prover.md): reproduces or refutes with a run
- [Maintainer](roles/maintainer.md): the monthly round, urgent advisories

Every order goes to a **fresh** subagent and names: card, look, box file, commit and base (a first Builder: the base;
the User gets only what its card says), a working copy and a container of its own, result file and folder for evidence.
With it goes the **sheet of the machine**, one for all boxes and outside the repo (the User has its own): every call
ready to paste, where a subagent may write, what the machine cannot bear. An order repeats neither card nor sheet. Two
things go back to the same agent: the Builder fixes its own box, and whoever raised a finding confirms exactly that fix
and tries once to get round it. If that agent is gone, a fresh Prover does it with the evidence in the file. Nobody
reviews what they built.

## 2. Start and resume

1. **The lock.** The machine itself refuses to run repo code on the host and to write to GitHub except through the
   landing tool. Ask it with the probe word on its sheet: only its refusal proves that the lock lives; at anything else,
   stop.
2. **The state file** lies outside the repo and stays under 9,000 characters, because the `SessionStart` hook prints no
   more. One block per open box; per order: look, agent, status, result file. Write it *before* an order goes out and
   when it comes back. What is sorted or landed leaves it; the folder of the box keeps it.
3. **The traffic light**, at the start, once a day and before every landing: the last `ci` on `main`; every scheduled
   run switched on, green and on time (a daily one within two days, a weekly one within eight); Dependabot's jobs; open
   advisories, alerts and issues; announced ends of runner images. A watcher that failed or did not run is red. A red
   `ci` on `main` holds every landing but its repair; any other red watcher gets its box the same day and holds nothing.

Before a longer pause push every branch but a hole's (build-loop §7); work still red goes to its pull request as a
patch.

## 3. Which box is next

A red `main`; a hole (build-loop §7); an advisory for what we ship or build with, or one that keeps pull requests from
turning green; the unfinished box; the monthly round, a month after the last (see the state file); then the box
`plan-lint --next` names, its open prerequisites first. The plan stands in the order of work: known defects of weight 1
and 2, the worst first, then the next product box, the other defects last, before the sweep box. Until P4.112 has landed
the plan stays as it stands, and a new defect goes right behind P4.112, by its weight, unless the owner wants it sooner.

**One product box is always in work.** A product box brings new program lines to the app, every other one is a tool box.
Between two product boxes there is room for one tool box; until P4.112 the order of the plan wins. A tool box names the
product box that is stuck without it, or the planted violation that shows the gap; the worst gap first. Before the
landing tool marks a pull request ready it counts the new program lines of the last landing; at zero it holds back the
next tool change. What the text of the pull request names on a line of its own, `Landing-Exception: …`, it neither holds
back nor counts: `main-red` (a repair once the last run on `main` is red), `advisory` (while it is still green),
`blocks-app` (a check that wrongly blocks product boxes, as every advisory does until P4.120, or a tool box every open
product box waits for), `monthly-round`, `step-7` (the tool's name for P4.124).

Our old check scripts are frozen: none is extended, except to close a gap that a planted violation shows and its box
names; one that is in the way goes when a finished tool stops the same planted violations. Three boxes at most run side
by side, when they share no function and no type. A box may start on the branch of one it needs once that one is through
its last pass. One that waits never stops the others.

## 4. The way of a box

**A box is one promise:** one thing a user can do afterwards, in one sentence, with at most five everyday cases. It
names its cases and says "always" or "never" only where it can keep its word. Siblings of its defect belong to the box
when they have the same cause. Product work that shows a user nothing is a step of the box that needs it; a frame for
several cases is built when the second real case exists.

**Small or large.** Small: the cause is known, one visible result, no new part, program, dependency or permission,
roughly under 100 lines of program. Everything else is large. In doubt take small. Above roughly 400 new lines, tests
included, a large box has steps, each through 2 to 6 on the same branch.

**1. Ready.** *Small:* the leading session writes the page itself, tries what the page rests on or lets the Builder try
that first, and reads page and order once more as the one who gets them. *Large:* the Scout writes it, a Sceptic attacks
it, the leading session decides every objection. A box that cannot be built without the owner goes on his list.

**2. Tests first, 3. Build.** The Builder's card says how. At twice the expected size the Builder stops, and the box is
cut; where no part can stand alone the page says why.

**4. Checks.** First in the container, by the same card. Then the change is held against `.github/CODEOWNERS` and what
`CLAUDE.md` §10 keeps for the owner: what it touches there goes on the page, under *For the owner*, or back out. Before
every push and every text at the pull request somebody who did not write it, the leading session at least, reads it for
what `CLAUDE.md` §5 keeps out of public and for what a changed workflow or script would do on GitHub. Then the branch
goes out as a **draft** pull request and `ci` runs on three systems. Both green, then the readers start; while `main` is
red for a reason that is not this box, the container alone is enough. A test that is red only sometimes is a defect.

**5. First pass.** All looks of build-loop §6, each blind to the others, as many at once as the machine bears. While
they are out, neither the commit nor the page changes. A suspicion that would hold the box, or a report that contradicts
itself, goes to the Prover. What only another system can show is tried there before the box lands, by a test in `ci` or
by a probe: a branch `probe/<name>` with its own workflow and a draft pull request that never lands and is closed after
the run; what it saw stands in its log as text. A reader that crashed or ran nothing has not reviewed.

**6. Sort, then fix.** What the page or build-loop §5 has taken out has its own box already and holds this one only when
it may be worse than on `main`, or when a look shows it heavier or easier to reach than the page says. Every other
finding gets the two questions (`CLAUDE.md` §2); what is wrong in the box this one stands on is fixed there, before that
one lands. What the User's first list names is a yes, unless the page has it as an own box. A yes that breaks only the
bare sentence, none of the cases, may be settled by narrowing the sentence and naming the other box. The leading session
may make a yes of a no; only a fresh Prover, with a run, turns a finder's yes into a no or lowers a weight 1 or 2. Two
noes: its own box; weight 3 or 4 may be a line in a box not yet begun that builds that very place. Own boxes enter the
plan with the next commit of this one, one pull request at a time.

Everything that stays is fixed in one go and confirmed. A cure that needs a new part, dependency or promise is no cure:
take the smaller way, or give the case its own box. **The cure has to pass the same two questions.** A case that is
worse than on `main` may leave the box only when it is not of weight 1 and the change as a whole still leaves users
better off; then the page names it, what gets worse and its own box (build-loop §3). Otherwise what causes it goes out
again. Then 4 again, and on to 7.

**7. Last pass, fresh eyes.** New readers, who are not told what was found before, look at the whole box and what it
touches. The box is through when a last pass proves nothing that belongs to it and leaves no suspicion that would hold
it (step 5); where **attack** applies to program code, two in a row, each of them whole. They may run at the same time,
for versions and lists even beside the first pass: what counts is the final commit.

**After every pass, and after every confirmation that found something new,** the leading session ends its sorting with
one line: how many findings belong to this box, how many of those lie in what a fix after an earlier pass wrote, size
against plan. When the second number is half the first or more, and more than one, the newest part goes out again and
becomes its own box, or the page says why the promise cannot stand without it. Before the next order goes out the page
is up to date: files, facts, own boxes. A pass in which a case of the promise leaves was not empty.

**8. Land** (build-loop §7). Before the last pass the leading session ticks the box and the smaller old ones it
completed, and enters what the plan still lacks. What the last pass itself finds follows in one last commit where
build-loop §7 allows it. The rest, and the own boxes of a repair of versions, wait in the state file for the next pull
request, which enters them; a hole that must not be public yet stays there, and the owner hears of it at once.

**9. Show.** The owner gets one or two sentences and, for anything visible, a picture, and always hears what the promise
lost, what got worse, which `[DECIDED]` changed, every new defect of weight 1, and which box was closed unbuilt.

## 5. Findings

- **A defect** is wrong behaviour, a broken promise, or a guard that stays green on a violation. What a user reads, a
  rule, a spec sentence somebody builds from, a licence text and a comment that switches a check off are behaviour. A
  wrong word is put right and confirmed; it opens no pass. A simpler way that changes no behaviour is taken at once in
  the first pass; otherwise it becomes its own box. A finding with two noes that the spec wants exactly so and that
  harms nobody gets no box: answer with that sentence.
- **Weight:** the harm decides, not the letter of a rule, guardrails aside. Weight 3 and 4 are bundled per screen, at
  most five to a box.
- **A guess** about what a file is can be right for one reading only. The more common one wins, the page names the other
  as an own box, and the window has to say what it took.
- **The attacker** is whoever made the file, the name, the link, the archive or the foreign program. A case that needs
  somebody, the user included, to change the folders in the meantime is its own box at most, unless it is one of this
  box's own cases, it may be worse than on `main`, or our own writing is concerned (guardrail 2).
- **A rule is tested by following it:** a fresh agent does a small real task by the text alone.
- **Our own files, and what a checksum already on `main` fixes, are checked for slips only.**

## 6. Who looks

| Look | When | First pass | Last pass |
|---|---|---|---|
| **promise**, **failure**, **tests** with simplicity | always | large: one reader each · small: two readers, promise with failure, tests with failure | two fresh readers, one per model, all questions |
| **user**: only the promise and the running app | always | yes | a fresh one, when what the window shows or does changed since the last User |
| **attack** | writing, deleting, naming or cleaning up files; starting programs; isolation; network; permissions; the IPC boundary; foreign input; a dependency, lock file, engine or accepted advisory; a check, rule, `ci`, key or release | yes | a fresh one, for this alone |
| **guard** | a file named in [`.github/CODEOWNERS`](../../.github/CODEOWNERS), lowered or not | yes | within all questions |
| **words** | after the last pass, where build-loop §7 allows it, or words only (below) | no | one fresh reader |

What the change touches decides. In doubt the line applies. Every pass has two Claude models, today Opus and Sonnet; a
model of another maker needs the owner's word. Three kinds of change need less. **Words only** (nothing build-loop §5
counts as behaviour, no protected file; plan lines are words): the checks and one reader. **Only versions and lists:**
the proof that nothing else moved, attack and tests. **Only checks, `ci`, rules or documents that are behaviour:**
attack and guard, no user look. The last two end with two empty passes in a row, one fresh reader each, another model
each time, for all questions and **attack**.

**When it does not get quiet.** The second finding of the same kind, here or somewhere else: close it at its source, not
at the next place. If the third last pass still proves something in the same part, the shape is wrong: back to step 1,
smaller.

## 7. Landing

- Every change is a pull request from a branch, made by the landing tool. It lives on the session's machine; its manual,
  read before the first landing, names the files it wants in the folder of the box. A yes that is neither refuted nor
  repaired there stops the landing. When the pull request is ready, one comment names every pass (look, model that ran,
  commit) and every finding with its result.
- The tool commits exactly the files staged by name, searches them for secrets and pushes from a fresh repository. **A
  pushed branch is public at once**, and so is everything at the pull request.
- Every required check must be green, on Windows, macOS and Linux. A skipped job is red, except the two that have no
  engine to build.
- **A pull request stays a draft until its last pass is clean for exactly that commit.** Any later commit, a conflict
  resolution included, makes it a draft again and needs a new last pass. A green `ci` is enough when only the base
  moved, or when only plan lines came in or sentences were corrected that tell what the program does, and a fresh
  reader, who held each against the program or the measurement, found nothing more. Not for a rule, anything
  `[DECIDED]`, a protected file, a box of documents or a spec sentence that no run or outside source proves wrong: there
  even a wrong word needs the new pass.
- **Protected files** need the owner's approval, for the difference shown. *No* means "Request changes", and only he
  lifts it. Until the session has its own access to GitHub its pull requests run under his name: his yes is that he
  merges one himself, a no he tells the session. He is asked when the branch is up to date and green, in at most five
  German sentences: what changes, what gets worse, which protection is touched, which violation was planted and stopped,
  what a No means. Between his click and the landing nothing else lands. As long as `scripts/l-neg1-files.toml` exists,
  every commit that touches a protected file, and the text of the pull request, carry the line `L-neg1-ack: owner`.
- **Everything else** the session lands with the tool, as long as his standing yes covers the box; where it does not, he
  merges, told what changes, what it costs and what a No means. Lowering a protection is its own pull request. A new
  exception from any check in the code (`#[allow]`, `#[expect]`, `nosemgrep`, `eslint-disable`, `@ts-ignore` and the
  like) counts as a protected file.
- **Strangers and bots.** Their pull requests are never merged and their branches never checked out here:
  [`when-something-breaks.md`](when-something-breaks.md).
- The pull request says in a few plain paragraphs what was wrong, what changes and what it costs. GitHub makes the
  message on `main` of it; its title has at most 91 characters and names the box. Changed, skipped or deleted tests are
  listed with the sentence that made the old expectation obsolete and with what shows that the new one is right.
- After the merge `ci` runs again on `main`, and nothing else lands before it is green. Red because of it: the change is
  taken back by a pull request of its own, which needs no pass but the owner's click, unless a repair is through its
  passes sooner. It comes back with its test.
- **A hole** is a defect with which an attacker (build-loop §5) can harm the user of a released version; what we find
  ourselves before the first release is an ordinary box (`CLAUDE.md` §5 holds all the same). One that is not public yet
  never gets a public pull request: [`vuln-response.md`](vuln-response.md). Whether the maker of a foreign program is
  told of a defect in it, over the owner's login, the owner decides.
- The owner's key signs release tags only, after his own message for exactly that tag, and he pushes it himself.

## 8. Decide or ask

The owner decides what [`CLAUDE.md` §10](../../CLAUDE.md#10-the-owners-own-rules) lists under *What needs me*, and his
standing yes answers none of it; carrying out what SSOT and spec already say is no question. Spec §0.10, §0.11 and §2.12
are on that list and have no lock of their own yet: before a change there lands he has seen the old sentence and the new
one and said yes. Everything else the session decides itself. What the spec marks `[DECIDED]` changes only in the open:
the pull request quotes the old sentence and shows what proves it wrong. Between two contradicting sentences of equal
rank a run decides, and both places are corrected. Questions are collected, each with a recommendation.

## 9. The sweep at the end of a phase

Eight searchers, each with a look of build-loop §6 and a part of the phase, and Provers for what they bring; the app on
every system where that is possible, mutants on the core, every permission and guard at its worst. First a fresh agent
plants two defects in a copy that never leaves this machine, and the searchers get that copy: if nobody finds one of
them, the cards are corrected and the sweep runs again. What builds on a phase needs its sweep box.

## 10. Maintenance

The monthly round and urgent advisories: [`roles/maintainer.md`](roles/maintainer.md).

## 11. Numbers

One number stands first in every message to the owner, the one he asked for; the state file names it. **Three working
days without a landed program line:** what is not product stops, unless build-loop §3 puts it before the unfinished box,
the box is cut smaller, and the owner hears why.

## 12. When the session stops

The owner's stop word; nothing ready to build; no lock; no container, once what needs none is done; the same failure
three times without a new idea; a sign that a key, a login, a runner or a dependency is compromised (then push nothing,
change no key, tell the owner at once). It leaves the state file complete and says in one sentence what it needs.

## Old steps and sections

Only for whoever follows a reference of an older text to this file: step 0 → build-loop §2, step 1 → 3, steps 2 to 4 →
4, step 5 → 5 and 6, step 6 → 7, step 7 → 4 and 7; old §0 → build-loop §1, old §1 → `CLAUDE.md` §2 and §6, old §2 and §9
→ 2, old §4 → 8, old §5 → `CLAUDE.md` §4, old §6 → 12 and `when-something-breaks.md`, old §7 → 8 and 12, old §10 →
`CLAUDE.md` §5; old §8 and §11 have no successor.
