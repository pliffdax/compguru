# Why it is so

A new decision gets the next number. An old one is not rewritten; the new one names it.

**1. Calculations live in Rust, the page only shows.** A rule that exists twice comes apart.

**2. A project is one file.** People double-click it, mail it, hand it in. Inside, one file for each
circuit keeps changes apart.

**3. Everything is known by an ID, not by name or path.** Elsewhere a renamed file breaks a project,
and a changed library changes finished circuits.

**4. MIT.** Short, known, and lets anybody use the crates. So nothing under the GPL can come in.

**5. Checks run on our computers.** One command, `./check`, works everywhere and answers at once.
GitHub Actions are off. If they come, then as one workflow for pull requests.
