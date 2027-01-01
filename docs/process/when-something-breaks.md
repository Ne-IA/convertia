# When something breaks

> Read only when it happens.

- **An agent is gone or answers nothing.** The same order again to a fresh one; a Builder goes on from the last commit.
  Lost three times: the order is wrong or too big, cut it.
- **The session is cut off in the middle.** Nothing is lost, because the state file is written before every order goes
  out. Begin with the orders it lists as running.
- **A job is red without a change of ours.** Read the log. Runner or network: run it again once, and the pull request
  says so. Anything else is a defect and gets its box.
- **Red only on Windows or macOS.** Try it on that system with a probe (build-loop §4). Never guess, never push
  attempts.
- **A check is red for a wrong reason.** Repair it in its own pull request, before the box it blocks. An exception names
  one place, its reason and the box that removes it.
- **An advisory.** For what we ship or build with, or as long as it keeps pull requests from turning green: the next
  box. Any other has a deadline ([`maintainer.md`](roles/maintainer.md), 2).
- **Two branches collide.** The one that lands first wins. The other takes over `main`; build-loop §7 says what it needs
  then.
- **Two readers contradict each other.** A fresh Prover, with a run.
- **A pull request of a stranger or a bot.** It is never merged. A bot's is redone in the monthly round. A stranger's is
  built again as our own box or not at all: with **attack**, with the author's `Co-authored-by` in the commit and
  `Signed-off-by` in the text of the pull request, and onto `main` only by the owner's own click. **Nothing of a
  stranger's is pushed** before the look *attack* has read it whole, workflows, build scripts and tests first: on a
  branch of ours it runs on GitHub with what the repository keeps there. Read it with `gh pr diff`, never check it out
  here. On the stranger's own pull request `ci` starts only on the owner's click, after the same reading. Code that does
  not fit MIT is refused. The owner answers the pull request and closes it.
- **The container engine hangs.** End your own runs, start nothing new, and never restart it yourself. Tell the owner,
  and do what needs no container.
- **GitHub cannot be reached.** Work goes on in the container, and nothing lands. The traffic light counts as unread and
  is looked at first when it is back.
- **The owner is away.** What needs neither his yes nor his click goes on and lands; the rest is finished up to ready.
  One message a week. Before a pause of more than three weeks name the day on which GitHub switches the scheduled runs
  off (after 60 days without activity).
- **A key, login, runner or package may be compromised.** Stop (build-loop §12).
- **`main` is wrong and nobody knows why.** Go back to the last green state by pull request (build-loop §7), then
  search.
