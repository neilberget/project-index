---
name: project-index
description: Keep the local p project index (~/.projects) current. Use whenever creating, scaffolding, initializing or cloning a lasting local project, repository, app, game or tool, even if indexing was not mentioned. Also use for explicit project registration, description updates or lookup. Skip routine edits and temporary checkouts.
---

# Project index

Before finishing a new project, register its permanent local root once it has
real files. Include standalone projects nested inside larger workspaces, even
without Git. Skip plans, dependencies, generated output, scratch directories,
linked worktrees, deployment copies and ordinary new features.

On the machine holding the checkout, set `root` to the absolute project
directory and run a command like

```sh
p register "$root" --desc "Offline trail atlas with elevation profiles"
```

Describe what the project does in a few searchable words drawn from the
task or README. Use one line without tabs or secrets. Omit `--desc` if
the purpose is unclear. Registration fills a blank description and leaves
existing text intact. Use `p describe NAME "New text"` for an explicit edit.

When the user asks for a new project by name without saying where it
goes, let the index place it. `p new NAME --in GROUP --desc "..."` creates
the folder under that group's scan root, registers it and prints the
absolute path. Take the group from the user's request or from the
prefixes in `p list`, or pass a parent folder to `--in`. Without `--in`
it picks the root around the current directory, which may not be what
the user meant. Use the printed path as `root` and skip the separate
registration.

If `p` is missing from PATH, try `~/.local/bin/p` or `~/.cargo/bin/p`. Registration reuses an
existing name for the same directory or adds one using the local scan
rules. It prints the name and absolute path separated by a tab.

Verify that `p path "returned-name"` prints the intended project root, then
include the verified jump command in the handoff. When a name is occupied
by another project, preserve that entry and pass a distinct name as the
second argument, for example `p register "$root" work/garden-web`.
If registration fails or the right name is unclear, mention what remains
unregistered. Avoid removing mappings, editing the file directly or
running a global scan to register one project.

For lookups, use `p path QUERY` and inspect `p find QUERY --json` for
names, paths and descriptions when ambiguous. Check the absolute paths
before treating two results as the same project.
