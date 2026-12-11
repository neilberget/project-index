# p · Project Index

Jump to a local project by name, even if you forget which folder it lives in.
`p` is a small Rust executable with Fish and Zsh functions, a plain-text index,
and an optional skill for coding agents.

## Quick install

You'll need Git, Rust 1.89+ and `~/.local/bin` on your PATH. Check that
the shortcut `p` is free.

**Copy this line** and run it in Fish or Zsh from the folder where you
keep your projects.

```sh
git clone https://github.com/neilberget/project-index.git && cd project-index && sh install.sh && ~/.local/bin/p scan
```

This creates a `project-index` checkout, installs `p` and indexes projects
under `~/Projects`, `~/Code` and `~/src` by default. Existing entries are
preserved. Fish loads the jump command automatically. In Zsh, open a new
shell or run `source ~/.config/p/p.zsh`.

To update an existing checkout, run `git pull --ff-only && sh install.sh`
from that directory. The [agent skill](#coding-agents) is optional.

## Try it

```sh
p add river-atlas ~/Code/river-atlas
p ra                         # initials
p rvratl                     # letters in order
p find atlas                 # show matches
p work/dashboard             # pick a specific checkout
```

Exact names win. If several directories tie, the interactive shell offers a
numbered choice. Press Enter to cancel. Scripts can request one unambiguous
path or a JSON list of matches.

## Everyday use

| Command | Result |
| --- | --- |
| `p` | Prompt for a project in an interactive shell |
| `p river atl` | Jump using a partial name |
| `p add` | Register the current directory by its folder name |
| `p add maps` | Give this directory another shortcut |
| `p add maps ~/Code/atlas` | Assign a shortcut to a specific directory |
| `p list` | List every name and absolute path |
| `p rm maps` | Remove only that exact shortcut |
| `p check` | Report missing directories |
| `p scan --dry-run` | Preview new entries without writing the index |
| `p scan` | Add previously unindexed directories under configured roots |

## Coding agents

The optional [project-index skill](skills/project-index/SKILL.md) instructs
agents to register lasting projects after creating or cloning them, skip
temporary worktrees and verify the resulting shortcut. Link it for the
agents you use.

```sh
sh install-skill.sh codex
sh install-skill.sh claude
```

Keep the checkout in place. The installer links the same skill directory
into the selected user's skills folder. Start a new agent session for
discovery. Automatic selection depends on the agent. You can also request
`$project-index` explicitly in Codex.

```sh
p register "$PWD"             # reuse the existing shortcut or create one
p path work/dashboard         # one absolute path, no prompt
p find dashboard --json       # array of {name, path} objects
```

`p register DIR [NAME]` prints the saved name and absolute path separated
by a tab. It reuses an existing mapping for the same directory even if its
name differs. To add a second name on purpose, use `p add NAME DIR`.

`p path` exits with status 1 for a missing project and 2 for ambiguity or
invalid input. Diagnostics go to stderr. The standalone executable also
prints the path for `p QUERY`. Only a shell function can change your
current directory.

## Local files

The [installer](install.sh) compiles `~/.local/bin/p` without crate
dependencies, installs a Fish function and completions, and adds one
source line to `~/.zshrc` for the Zsh function.

`~/.projects` holds one name and path per line, separated by a literal tab.
Paths may be absolute or start with `~/`. Lines starting with `#` are
comments. The CLI locks writes and atomically replaces the file. Lookups
read the index and check just the selected directory.

By default, `p scan` looks one level below `~/Projects`, `~/Code` and `~/src`.
It skips hidden directories, symlinks, linked worktrees and folders with
no visible files or directories. A later scan can rediscover a removed
shortcut if its directory still exists.

To replace the defaults, create `~/.config/p/roots.tsv`. Each line has a
group, directory, optional comma-separated exclusions and optional required
file. Separate fields with tabs. Prefix a name with `=` to index the
directory itself.

```text
personal	~/Projects	office,archive
work	~/Projects/office
code	~/Code	target,dist	Cargo.toml
=office	~/Projects/office
```

With these rules, `p register ~/Projects/office/dashboard` chooses
`work/dashboard` because the most specific parent wins. Exclusions and
required files apply to discovery. Explicit registration can add a
project anywhere.

## Tests

Run `sh test.sh` with Fish, Zsh and jq installed. The suite uses a temporary
home directory to test fuzzy lookup, ambiguous names, concurrent writers,
skill installation and idempotent project registration.
