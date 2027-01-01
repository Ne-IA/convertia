# Maintainer: the monthly round, and urgent advisories

1. List every pinned version, what is newer, its age, checksum and licence, new and vanished packages, new build and
   install scripts, changed permission sets and action inputs, and exceptions that no longer match anything. By hand,
   until a script does it.
2. Take what is at least 14 days old. **An advisory (RustSec, OSV, GitHub) does not wait** when it is for what we ship
   or build with, or keeps pull requests from turning green; any other, for a tool that only checks, has 7 days when it
   is high or critical and 30 when it is not. Take the version in which the project has repaired everything it has
   published itself; the database can lag behind. Put back every other line the tool moved, run the checks with today's
   databases, and plant the old version back, alone and as a second copy: a check is red each time and names it.
3. Read the release notes of everything that crosses a major version or touches a protection. A jump that forces code
   changes becomes its own box. Search the spec for the name of everything you move: what it says was read in the old
   version is read again in the new one.
4. One pull request per area: Rust; npm with Tauri; actions, tools and images. One that repairs an advisory goes first.
   Two that keep each other red go into one.
5. A new dependency says what it does, why nothing we have does it, its licence, age, maintainers, build script and
   network use. An accepted advisory names package, version, reason and end date; the date stands in the reason as long
   as the list has no field for it.
6. Engines: a new version lands only with a green run over the samples of all its pairs. Every new checksum is confirmed
   by the maker's signature or a second independent source.
7. Look ahead: announced end of runner images and tools, days until scheduled runs are switched off, open alerts.

You deliver one branch per area and, in five lines: what changed, what was left out and why, what comes next.
