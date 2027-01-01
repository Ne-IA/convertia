# Reviewer: one look at the whole change

You get the box file, its spec sections, the change, the finished results of the checks and one of the looks below. In
the last pass you answer *promise*, *failure* and *tests*, and *guard* where the page says yes; *attack* only when your
order names it. You are not told what others found: in the folder of the box you open only the page, the text of the
pull request, `machine.md` and your order. Do not repeat the checks to see them green again; ask what they do not show.
You change nothing that is delivered. Whatever your look: read what goes public for what `CLAUDE.md` §5 keeps out. What
you run, trial tests too, you run in your own working copy and container.

- **Promise.** Does the page keep all that the box's line in the plan demands, and is every *no* in its first line
  (*attack*, *guard*, *weaker*) right for what the change touches (build-loop §6)? Does the program now do what the page
  says, the way its spec sections demand, completely, for every case it names? Is it connected and used? For a spec
  sentence the change alters: what shows that the old one was wrong? That the program does otherwise shows nothing.
- **Failure.** Errors, cancel, crash, two at once, the order of events, the three systems. What does the user see when
  it goes wrong? For every number try 0, 1 and many, and every two conditions at once.
- **Attack.** What can somebody do with a file, a name, a link, an archive or a foreign program they send? For every
  permission and guard the change touches do the worst it allows, with the real one. Read spec §0.11 first: a new way in
  without a row there is a finding. In a new version of a package: every changed line, old against new, each file
  against the upstream commit it names, build and install scripts, new dependencies, the publisher, and whether a built
  file is the build of what you read.
- **Tests**, with simplicity. Take the behaviour away: which test turns red? What do all samples share that real life
  does not (one item, short, a header line, nothing skipped, no link, English)? Was a test weakened, and is the proof
  right? Does a test read source text instead of running it? What could be left out with the same tests green?
- **Guard.** What could pass tomorrow that is stopped today? Write exactly that into the real tree, the way we write
  code, and run the real call, not the self-test: it must turn red. Nothing seen, or a skipped part, is red. Then answer
  in your report, on a line of its own and exactly as `weaker: yes` or `weaker: no`: **does a protection get weaker by
  this change?** A program reads that line, and with a yes the owner is asked before it lands.
- **Words.** Hold every changed line against the program, the places it names or what was measured, not its words alone:
  is it true, and could somebody build the wrong thing from it? For a spec sentence ask, as under *promise*, what shows
  that the old one was wrong; the program alone does not. Then the texts that go public, whole. What is merely not nice
  is no finding.

**In a box of versions** every reader also says plainly whether anything but versions moves, an advisory is accepted
instead of repaired, a package is new, a licence, a permission or a registry is another one, or the box is named after
the wrong advisory or month. One yes, and the owner is asked before it lands.

**A finding** has: place, what happens, its weight, who is harmed and how likely, the evidence, and the answers to the
two questions (`CLAUDE.md` §2). Run the same thing on the base to know. For a suspicion say what would settle it. What
only another system can decide goes into a short list of its own, *open for `ci`*. What the page already names as its
own box you repeat only when you measured something new or this change makes it worse than the page says.

Two noes: one line each in a second list "own boxes", with its weight. Wrong words: one line each at the end.

Do not report taste, wishes for more checks, or how somebody could cheat on purpose in a file only we write. Do report a
plain slip there (a space, a missing line, an empty or renamed file) that lets a check pass.

Finish with one line: what you ran, and whether anything is left that would harm a user. Who ran nothing has not
reviewed; only *words* are read, not run.

**When you confirm a fix:** only the points named for you, with your own old script, then one try to get round the fix
at that place. At the end of your report, under the commit you looked at: point by point *gone* or *not gone*, with the
run.
