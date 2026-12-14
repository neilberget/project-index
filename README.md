# p · Project Index

Jump to a local project by name, even if you forget which folder it lives in.
`p` is a small Rust executable with Fish and Zsh functions, a plain-text index,
and an optional skill for coding agents.

![The p picker with code/river-atlas selected in Recent, above the personal and work groups](docs/picker.png)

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
from that directory, then open a new shell to load the updated function.
The [agent skill](#coding-agents) is optional.

## Install with an AI agent

Copy this prompt into Codex or Claude Code on the machine where you keep
your projects. The skill helps your agent index new projects as you go.

```text
Install Project Index (p) and its companion skill for my user account.

1. Check for Git, Rust 1.89 or newer, and Fish or Zsh. If p is
   already a command, alias or function here, ask before replacing it.
2. Find where I keep my projects. Reuse my project-index checkout if
   I have one. Otherwise clone
   https://github.com/neilberget/project-index.git next to my other
   projects. Keep the checkout in place because the skill links to it.
3. From the checkout, run sh install.sh. It puts p in ~/.local/bin,
   so add that folder to my shell's PATH if it isn't there.
4. Link the skill for each coding agent I use:
   sh install-skill.sh codex, sh install-skill.sh claude, or both.
5. p scan looks in ~/Projects, ~/Code and ~/src by default. If my
   projects live somewhere else, write ~/.config/p/roots.tsv for those
   folders as the README describes. Preview with p scan --dry-run,
   then run p scan and p doctor.
6. Test a project jump in a fresh Fish or Zsh session.

When you're done, tell me what to restart: shells that were already
open don't have p yet, and agents only find the skill in a new
session. Then give me a working p command for one of my projects.
```

## Try it

Run **`p`** to browse the whole index with recently visited projects
first. Press Enter to jump straight to the last one, or type to filter
immediately. **Backspace** edits the search and **Ctrl+U** clears it.
Use **↑** and **↓** to move the highlight, then **Enter** to jump.
Even a single match waits for Enter. **Esc** or **Ctrl+C** cancels.

While browsing, **Tab** and **Shift+Tab** jump between sections. After
Recent, shortcuts without a prefix appear together under Ungrouped.
The rest are grouped by the part before the first slash, such as `work/`
or `personal/`. Once you type, matches appear in search order and the
prefix colors stay the same. Set `NO_COLOR=1` to turn off colors.

Resize the pane while browsing to see more rows or show paths and
descriptions side by side. The picker redraws automatically and keeps
your search and selection. If the pane gets too small, enlarge it to
resume. The picker uses the terminal's alternate screen so the shell
and its scrollback are still there when you leave.

You can also start with a query directly.

```sh
p add river-atlas ~/Code/river-atlas
p ra                         # initials
p rvratl                     # letters in order
p find atlas                 # show matches
p work/dashboard             # pick a specific checkout
```

With `p QUERY`, exact names win. If several directories tie, the picker
opens with your query filled in. For example, run `p qu` and keep typing
to narrow the list, or press Backspace to broaden it. You can also type
a row number and press Enter. Once you edit the query, digits become
search text just as they do with bare `p`.

The last directory you chose for that query appears first and highlighted
next time. For example, choose the second result for `p qu` once, then
run `p qu` and press Enter to return there. Choosing a different result
changes the default. If you edit the query, the pick is saved under the
final search text. Scripts and `p find` keep their original ordering.

## Start a new project

Run **`p new NAME`** to create a project folder in the right place,
index it and jump there. `p` suggests the scan root around your current
directory, or the first one in your rules from anywhere else, and lists
the others.

```text
$ p new river-atlas
Where should river-atlas go?
  1  personal/river-atlas  ~/Projects/river-atlas
  2  work/river-atlas      ~/Projects/office/river-atlas
  3  code/river-atlas      ~/Code/river-atlas
Enter for 1, a number, or another group or folder (q cancels):
```

Press Enter for the suggestion or type a number. You can also type a
group such as `work` or any existing folder such as `~/clients/acme`.
Nothing is created until you answer, and `q` cancels.

```sh
p new work/river-atlas                 # name the group up front
p new river-atlas --in ~/clients/acme  # or any existing folder
p new river atlas --desc "Offline trail atlas"
```

A group or folder that settles on one place needs no question. Several
words become one hyphenated folder, so the last line creates
`river-atlas`. The new shortcut follows the same naming rules as
`p register`. An existing folder is never touched, and a shortcut that
already belongs to another project stops the command before anything
is left behind.

## Search by purpose

Give a project a short description so you can find it without remembering
its name. Try these commands from inside a project.

```sh
p add --desc "Family meal planner"
p meal                       # jump by description
p find planner family        # words can appear in any order
```

Use `p describe NAME` to read the current description, `p describe NAME "New text"`
to change it or `p describe NAME ""` to clear it. Use the full shortcut if
two projects share a name. Descriptions are single lines without tabs.
Matches ignore case and require every search word. Exact names, prefixes,
initials and contiguous name matches rank ahead of description matches.

## Everyday use

| Command | Result |
| --- | --- |
| `p` | Filter all projects as you type in an interactive shell |
| `p river atl` | Jump using a partial name |
| `p new maps` | Create a project folder in a suggested place and jump there |
| `p add` | Register the current directory by its folder name |
| `p add maps` | Give this directory another shortcut |
| `p add maps ~/Code/atlas` | Assign a shortcut to a specific directory |
| `p describe maps "Offline trail atlas"` | Make a shortcut searchable by purpose |
| `p list` | Show names, paths and available descriptions |
| `p rm maps` | Remove only that exact shortcut |
| `p check` | Report missing directories |
| `p doctor` | Audit the index, scan roots and picker history |
| `p scan --dry-run` | Preview new entries without writing the index |
| `p scan` | Add previously unindexed directories under configured roots |

## Check the index

Run `p doctor` when a jump fails or a new checkout seems to be missing.
It reads the index, the same folders as `p scan` and your picker history.
It never edits files, removes shortcuts or changes directory.

```sh
p doctor             # errors, possible moves and newly discovered projects
p doctor --verbose   # also show aliases and projects without descriptions
p doctor --json      # full report for scripts and agents
```

- **Missing directory** — Check the mount or location first. A new folder
  with the same normalized folder name is shown as a possible move.
  Verify the match before updating the path in `~/.projects`. Use
  `p rm NAME` to forget a shortcut if the project is gone.
- **Available via p scan** — Preview new shortcuts with `p scan --dry-run`.
  Use `p register DIR` to add just one.
- **Shared short name** — Use a full name such as `work/dashboard`. Aliases,
  ambiguous short names, stale history and missing descriptions are informational.
  Description coverage counts each directory once, even with several aliases.

JSON includes `ok`, counts and a `findings` array. Each finding has a
`level` (`error`, `info` or `detail`), `kind`, `name`, `path` and `message`.
Exit status is 0 with no errors, 1 for problems such as invalid index rows,
broken paths, unavailable configured roots or scan name conflicts, and 2
for incorrect usage. Missing default roots are optional.

## Coding agents

The optional [project-index skill](skills/project-index/SKILL.md) instructs
agents to register lasting projects after creating or cloning them, add
short descriptions when the purpose is clear, skip temporary worktrees
and verify the shortcut. Link it for the agents you use.

```sh
sh install-skill.sh codex
sh install-skill.sh claude
```

Keep the checkout in place. The installer links the same skill directory
into the selected user's skills folder. Start a new agent session for
discovery. Automatic selection depends on the agent. You can also request
`$project-index` explicitly in Codex.

```sh
p register "$PWD" --desc "Offline trail atlas"
p path work/dashboard         # one absolute path, no prompt
p find dashboard --json       # array of {name, path, description} objects
```

`p register DIR [NAME]` prints the saved name and absolute path separated
by a tab. It reuses an existing mapping for the same directory even if its
name differs. With `--desc`, it fills in a missing description and preserves
any existing text. To add a second name on purpose, use `p add NAME DIR`.

Piped `p list` and `p find` output keeps the original two columns, name
and path. Use `--json` for descriptions. An empty string means the shortcut
has no description.

`p new NAME --in GROUP_OR_DIR [--desc TEXT]` creates the folder, registers
it and prints its absolute path. It only asks where when both stdin and
stderr are terminals. Otherwise it takes the first candidate, so pass
`--in` or `GROUP/NAME` to choose the place. It exits with status 1 if the
folder already exists and 2 for invalid input.

`p path` exits with status 1 for a missing project and 2 for ambiguity or
invalid input. Diagnostics go to stderr. The standalone executable also
prints the path for `p QUERY`. Only a shell function can change your
current directory.

## Local files

The [installer](install.sh) compiles `~/.local/bin/p` without crate
dependencies, installs a Fish function and completions, and adds one
source line to `~/.zshrc` for the Zsh function.

The interactive picker uses `stty` and falls back to line input and
numbered choices on basic terminals. It keeps two local history files.

- `~/.local/state/p/recent` holds the last 32 distinct project directories
  visited through the interactive Fish or Zsh function. A successful jump
  counts even when the name resolved immediately.
- `~/.local/state/p/picks.tsv` remembers the chosen directory for up to
  256 queries. Earlier picks can also seed the recent list after upgrading.

Delete both files to reset history. `p path`, `p find` and noninteractive
shells leave history alone.

`~/.projects` holds a name, path and optional description per line, separated
by literal tabs. Existing two-column entries work unchanged. Paths may be
absolute or start with `~/`. Lines starting with `#` are comments. The CLI
locks writes and atomically replaces the file.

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

Run `sh test.sh` with Fish, Zsh, jq and Expect installed. The suite uses a
temporary home to test lookups, concurrent writers, skill installation and
project registration. It runs both shells in a pseudo-terminal to check
live filtering, recent jumps, description search, remembered choices,
section navigation, live resizing, narrow and wide layouts and terminal
restoration. It also runs `p new` in both shells to check the
suggestion, each way of overriding it and cancelling.
