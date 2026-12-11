---
name: project-index
description: Keep the local p project index (~/.projects) current. Use whenever creating, scaffolding, initializing or cloning a lasting local project, repository, app, game or tool, even if indexing was not mentioned. Also use for explicit project registration or lookup. Skip routine edits and temporary checkouts.
---

# Project index

Before finishing a new project, register its permanent local root once it has
real files. Include standalone projects nested inside larger workspaces, even
without Git. Skip plans, dependencies, generated output, scratch directories,
linked worktrees, deployment copies and ordinary new features.

Run `p register "/absolute/path/to/project"` on the machine holding the
checkout. If `p` is missing from PATH, try `~/.local/bin/p`. This command
reuses an existing name for the same directory or adds one using the local
scan rules. It prints the name and absolute path separated by a tab.

Verify that `p path "returned-name"` prints the intended project root, then
include the verified jump command in the handoff. When a name is occupied
by another project, preserve that entry and pass a distinct name as the
second argument, for example `p register "$root" work/garden-web`. If
registration fails or the right name is unclear, mention what remains
unregistered. Avoid removing mappings, editing the file directly or
running a global scan to register one project.

For lookups, use `p path QUERY` and inspect `p find QUERY --json` when
ambiguous. A fuzzy match alone does not establish that two directories
are the same.
