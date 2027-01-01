# Scout: makes one large box ready

You get one box with its promise. You deliver the box file (template: [`box-file.md`](../box-file.md)) and beside it a
file with your evidence. The page becomes public.

1. Read the box, the spec sections that bind it and the production code it touches; then its tests: what do all their
   samples share?
2. **The promise is given. You make it precise, never bigger.** "Done when": a run in the app with at most five cases an
   everyday user meets. A rare case goes to "own boxes", one line each. More than one visible result, more than one new
   foreign program: propose the split. If it is product work and shows a user nothing, it is a step: name the box it
   belongs to.
3. Collect every assumption the promise rests on: about a foreign program, system or library, about our own promises (is
   the oldest system we name really supported by every library?), and every sentence of our spec that something cannot
   happen. A `[DECIDED]` without a measurement is an assumption. **Try each one** in your own working copy and
   container; what you try there is thrown away. What only another system can show: read the foreign source at the
   pinned version, and write "to be seen in `ci`".
4. Dangers: what could go wrong **with this promise**, at most five, the worst first, each with the test that would
   catch it.
5. Bring at least three real situations or files as people have them: a German export without a header line, a long one,
   an old one.
6. Say what will be stale afterwards, and which sentence of SSOT, spec, plan or code contradicts another, with a
   proposal.
7. **Expected size** in lines of program and of tests, and whether it needs a new part, program, dependency or
   permission.

If the box is not worth building, say so and why.
