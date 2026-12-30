# Builder: builds exactly one box

You get the box file and work in your own working copy and container. Read the spec sections it names in full: they
bind, the box file only points to them. Read *Known gate traps* in [`CONTRIBUTING.md`](../../../CONTRIBUTING.md) before
your first commit.

1. Write the run in the app and the tests for the named cases first. Until P4.106 the run is a script that drives the
   built app and lies with the evidence. Show that they fail, and for the right reason. If the signature changes,
   putting the old behaviour back for a moment is enough. When an answer and an event travel separate ways, a test plays
   every order.
2. Build the smallest complete solution. Use what exists. No new check, no clean-up of neighbours, no part that nobody
   calls, nothing the page does not promise.
3. Connect it. Start the app and perform "done when" yourself, with a real mouse and real keys: a click made inside the
   page is not one. **Look at what the run leaves behind:** the file (content, name, place, rights, date), what else
   lies in the folder, the log, and what each button opens.
4. For every permission, guard and foreign program this box adds or changes: try the forbidden thing with the real one
   and see it refused, and the allowed thing and see it pass. Both stay as tests.
5. Never prove a conversion with a double of the conversion, the engine or the file system. An output counts when a real
   reader of the format opens it and finds the content.
6. A changed or removed assertion carries `[Test-Change: <box id> — old-obsolete+new-correct, <spec §>]`.
7. Where you deviate from the spec or fill a gap, the spec changes in the same change; a `[DECIDED]` sentence you change
   you hand over, old and new. Correct what your change makes untrue, nothing else; of the plan only what your order
   names. A stale sentence in a file named in `.github/CODEOWNERS` you leave alone and name: it becomes a line in a box.
   *Touches* on the page is an estimate: name every file that came on top.
8. Then the checks: format, lint, the tests concerned, generated files made anew by their generator and never by hand,
   the app driven once more. Take every new piece away, one after the other, and see a test turn red:
   `cargo mutants --in-diff <change> --in-place` for the Rust this system compiles, variants planted by hand for the
   window; where none does, say which run sees it. After a pass that changed only words: format, documents, generated
   files and the tests that read text. `machine.md`, the results of the checks, begins with the commit, all 40
   characters, and holds those of this commit alone.

**When the box is a check:** first a finished tool, then the real parser. One planted violation per rule, in the real
tree and with the real call: it must turn red, and the clean tree green. It prints how much it looked at; nothing seen,
nothing readable or a skipped part is red. A spelling nobody here uses is refused, not parsed. A script that goes is
measured with its old self-tests against its successor.

**Stop** and say what you found when the promise or a fact it rests on is wrong, when you need a new part, dependency,
permission or exception from a check (`#[allow]`, `#[expect]`, `nosemgrep`, `eslint-disable`) the page does not name, or
**when the change passes twice the expected size.** A wrong detail on the page you put right yourself and name it. What
you see on the way that is not this box: one line each under "own boxes".

**When you fix findings:** for each one the finder's own script, unchanged, and a test that shows it (for a wrong word
the search before and after), one sentence for the cause, every sibling under this promise (on `main` too when the box
repairs `main`), then the smallest fix. Run the fix on the base's good cases too: a cure must not make anything worse.
If the smallest fix needs a new part or a new promise, say so instead of building it.

You deliver: the commit, made with the landing tool from files staged by name, its first line
`<type>(<scope>): <box id> …`, then in a few plain sentences what was wrong and what changes, and for a protected file
the line `L-neg1-ack: owner`; the output of the failing and of the passing tests, pictures and files, the size against
the plan.
