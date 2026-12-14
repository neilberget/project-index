#!/bin/sh
# Test against an isolated home with a mix of checkouts and plain directories.
set -eu
cd "$(dirname "$0")"
scratch="$(mktemp -d)"
trap 'rm -rf "$scratch"' EXIT
RUSTFLAGS="-D warnings" cargo build --release --locked --quiet --target-dir "$scratch/target"
cp "$scratch/target/release/p" "$scratch/p"
export PATH="$scratch:$PATH"
HOME="$(cd "$scratch" && pwd -P)"
export HOME
export CODEX_HOME="$HOME/.codex" CLAUDE_CONFIG_DIR="$HOME/.claude"
# The first registration works without an index or user-specific scan rules.
mkdir -p "$HOME/Code/Sample Tool"
test "$(p register "$HOME/Code/Sample Tool")" = "$(printf 'code/sample-tool\t%s' "$HOME/Code/Sample Tool")"
mv "$HOME/.projects" "$HOME/first-index"
mkdir -p "$HOME/.config/p"
printf 'personal\t~/Projects\toffice\nwork\t~/Projects/office\n=office\t~/Projects/office\n' > "$HOME/.config/p/roots.tsv"
mkdir -p "$HOME/Projects/office" "$HOME/Projects/dashboard" \
    "$HOME/Projects/office/dashboard" "$HOME/Projects/office/dashboard-wt" \
    "$HOME/Projects/office/paper-trail" "$HOME/Projects/River Atlas"
for project in "$HOME"/Projects/* "$HOME"/Projects/office/*; do
    touch "$project/README.md"
done
touch "$HOME/Projects/office/dashboard-wt/.git"
p scan --dry-run > "$HOME/preview"
test ! -e "$HOME/.projects"
p scan > "$HOME/added"
cmp "$HOME/preview" "$HOME/added"
test -z "$(p scan)"
test -z "$(p list | grep dashboard-wt || true)"
test "$(p path pprtrl)" = "$HOME/Projects/office/paper-trail"
test "$(p path 'RIVER-atl')" = "$HOME/Projects/River Atlas"
test "$(p path ra)" = "$HOME/Projects/River Atlas"
test "$(p work dashboard)" = "$HOME/Projects/office/dashboard"
test "$(p path personal/dashboard)" = "$HOME/Projects/dashboard"
expect_failure() {
    expected=$1
    shift
    result=0
    "$@" > "$HOME/out" 2> "$HOME/err" < /dev/null || result=$?
    test "$result" -eq "$expected"
    test ! -s "$HOME/out"
}
expect_failure 2 p path dashboard
expect_failure 1 p path completely-absent
expect_failure 2 p add dashboard "$HOME"
mkdir "$HOME/Space & Quotes"
(cd "$HOME/Space & Quotes" && p add > /dev/null)
test "$(p path spacequotes)" = "$HOME/Space & Quotes"
p add 'my"alias' "$HOME/Space & Quotes" > /dev/null
p find 'my"alias' --json | jq -e '.[0].name == "my\"alias"' > /dev/null
expect_failure 2 p add 'my"alias' "$HOME"
p rm 'my"alias'
test -d "$HOME/Space & Quotes"
# Multiple agents can register projects at the same time.
for i in 1 2 3 4 5 6 7 8; do
    p add "alias-$i" "$HOME" > /dev/null &
done
wait
test "$(p find alias | wc -l | tr -d ' ')" = 8
p --version | grep -Eq '^p [0-9]+\.[0-9]+\.[0-9]+$'
# The shell code printed by p init matches the files the shells source.
p init zsh | cmp - p.zsh
{ cat p.fish; echo; cat completions.fish; } > "$HOME/fish-init"
p init fish | cmp - "$HOME/fish-init"
fish --no-config -c 'p init fish | source; functions -q p; and complete -C "p ini" | grep -q init'
zsh -f -c 'eval "$(p init zsh)"; whence -w p | grep -q function'
expect_failure 2 p init bash
# Skill installation is repeatable and updates earlier installs, with
# anything else at that path left alone.
expect_failure 1 p skill install
mkdir -p "$CODEX_HOME"
p skill install | grep -q '^Installed'
p skill install codex | grep -q '^Already up to date'
p skill install claude codex > "$HOME/out"
grep -q '^Installed' "$HOME/out"
cmp skills/project-index/SKILL.md "$CODEX_HOME/skills/project-index/SKILL.md"
cmp skills/project-index/SKILL.md "$CLAUDE_CONFIG_DIR/skills/project-index/SKILL.md"
echo stale > "$CLAUDE_CONFIG_DIR/skills/project-index/agents/openai.yaml"
p skill install claude | grep -q '^Updated'
cmp skills/project-index/agents/openai.yaml "$CLAUDE_CONFIG_DIR/skills/project-index/agents/openai.yaml"
rm -rf "$CLAUDE_CONFIG_DIR/skills/project-index"
ln -s "$PWD/skills/project-index" "$CLAUDE_CONFIG_DIR/skills/project-index"
p skill install claude | grep -q '^Updated'
test ! -L "$CLAUDE_CONFIG_DIR/skills/project-index"
mkdir -p "$HOME/other/skills/project-index"
(CODEX_HOME="$HOME/other"; export CODEX_HOME; expect_failure 1 p skill install codex)
expect_failure 2 p skill install cursor
expect_failure 2 p skill
# Register exactly one new directory, preserving existing shortcuts.
new="$HOME/Projects/office/Map Notes"
mkdir -p "$new" "$HOME/Projects/Map Notes" "$HOME/Projects/office/sub/Map Notes"
touch "$new/README.md" "$HOME/Projects/Map Notes/README.md"
test "$(p register "$new")" = "$(printf 'work/map-notes\t%s' "$new")"
cp "$HOME/.projects" "$HOME/saved"
p register "$new" other-name > /dev/null
p register "$HOME/Space & Quotes" > /dev/null
expect_failure 2 p register "$HOME/Projects/office/dashboard-wt"
expect_failure 2 p register "$HOME/Projects/office/sub/Map Notes"
expect_failure 1 p register "$HOME/missing"
cmp "$HOME/saved" "$HOME/.projects"
test "$(p path work/map-notes)" = "$new"
p register "$HOME/Projects/Map Notes" > /dev/null
expect_failure 2 p path map-notes
p register "$HOME/Projects/office/sub/Map Notes" work/sub-map > /dev/null
test "$(p path work/sub-map)" = "$HOME/Projects/office/sub/Map Notes"

# Descriptions can be added to an existing index without touching other fields.
cp "$HOME/.projects" "$HOME/old-index"
expect_failure 2 p describe dashboard "Ambiguous"
expect_failure 2 p add --desc
expect_failure 2 p add --desc " " "$new"
expect_failure 2 p register "$new" --desc one --desc two
expect_failure 2 p describe work/map-notes "$(printf 'two\tfields')"
cmp "$HOME/old-index" "$HOME/.projects"
test "$(p register "$new" --desc "Field journal")" = "$(printf 'work/map-notes\t%s' "$new")"
test "$(p describe work/map-notes)" = "Field journal"
p describe work/map-notes 'Hiking "log"'
p register "$new" --desc "Do not replace" > /dev/null
p find hiking --json | jq -e '.[0].description == "Hiking \"log\""' > /dev/null
p describe work/map-notes ""
cmp "$HOME/old-index" "$HOME/.projects"
mkdir "$HOME/pantry" "$HOME/grove"
p add --desc 'Family meal planner' pantry "$HOME/pantry" > /dev/null
test "$(p path MEAL family)" = "$HOME/pantry"
(cd "$HOME/pantry" && p add --desc 'Family meal calendar' > /dev/null)
test "$(p describe pantry)" = "Family meal calendar"
p register "$HOME/grove" --desc="Planting calendar for the pantry" > /dev/null
test "$(p path planting)" = "$HOME/grove"
test "$(p path pantry)" = "$HOME/pantry"
expect_failure 2 p path calendar
p list | awk -F '\t' 'NF != 2 {exit 1}'
p list --json | jq -e '[.[] | select(.description != "")] | length == 2' > /dev/null
p scan > /dev/null
test -z "$(p scan)"
test "$(p describe pantry)" = "Family meal calendar"
p check
fish --no-config -c 'source p.fish; p ra; and test "$PWD" = "$HOME/Projects/River Atlas"; and p path pprtrl > /dev/null'
zsh -f -c 'source p.zsh; p ra && [[ "$PWD" == "$HOME/Projects/River Atlas" ]] && p path pprtrl > /dev/null'

# Exercise the interactive wrappers on a PTY, then verify that the same
# ambiguous query still fails in scripts and that no index rows changed.
for name in quail quick quartz item01 item02 item03 item04 item05 item06 item07 item08 item09 item10 item11 item12; do
    mkdir "$HOME/$name"
    p add "$name" "$HOME/$name" > /dev/null
done
test ! -e "$HOME/.local/state/p/recent"
p add fast "$HOME/quick" > /dev/null
p describe quick 'Sprint stopwatch'
p describe item12 'Last numbered project'
cp "$HOME/.projects" "$HOME/before-picker"
PICKER_LIST_COUNT="$(p list | wc -l | tr -d ' ')" PICKER_TEST_HOME="$HOME" expect -f test-picker.exp
cmp "$HOME/before-picker" "$HOME/.projects"
expect_failure 2 p path qu
test "$(p find qu --json | jq -r '.[0].name')" = quail
test "$(wc -l < "$HOME/.local/state/p/picks.tsv" | tr -d ' ')" = 5
p path quartz > /dev/null
printf '%s\n' "$HOME/quick" "$HOME/quail" "$HOME/quartz" "$HOME/item10" > "$HOME/expected"
cmp "$HOME/expected" "$HOME/.local/state/p/recent"

# Doctor works through both shell wrappers and never changes directories.
fish --no-config -c 'source p.fish; set before $PWD; p doctor --json; and test "$before" = "$PWD"' > "$HOME/doctor.json"
jq -e '.ok and .aliases == 8 and .described == 4 and
    any(.findings[]; .kind == "ambiguous" and .name == "dashboard") and
    any(.findings[]; .kind == "aliases") and
    all(.findings[]; .kind != "unindexed" and .kind != "stale_history")' "$HOME/doctor.json" >/dev/null
zsh -f -c 'source p.zsh; before=$PWD; p doctor -v && [[ $PWD = "$before" ]]' > "$HOME/doctor"
grep -q 'No description' "$HOME/doctor"
grep -q 'Shared directory' "$HOME/doctor"
expect_failure 2 p doctor --bad-option
expect_failure 2 p add doctor "$HOME"

# Diagnose a damaged test home. Include files with quotes, missing roots,
# collisions and move candidates. No writes, lock files or history edits.
(
    export HOME="$HOME/doctor-home"
    mkdir -p "$HOME"
    p doctor --json | jq -e '.ok and .names == 0 and .roots == 0' > /dev/null
    test -z "$(ls -A "$HOME")"
    mkdir -p "$HOME/.config/p" "$HOME/.local/state/p" "$HOME/Code/Atlas" \
        "$HOME/Code/plain" "$HOME/Code/skip" "$HOME/Code/worktree" "$HOME/Code/blocked" "$HOME/elsewhere"
    touch "$HOME/Code/Atlas/app" "$HOME/Code/plain/app" "$HOME/Code/skip/app" \
        "$HOME/Code/worktree/app" "$HOME/Code/worktree/.git" "$HOME/Code/blocked/app" "$HOME/file"
    printf 'code\t~/Code\tskip\nwork\t~/offline\n' > "$HOME/.config/p/roots.tsv"
    printf 'old"atlas\t~/Projects/Atlas\nfile\t~/file\ncode/blocked\t~/elsewhere\n' > "$HOME/.projects"
    printf 'old\t%s\nbad row\n' "$HOME/Projects/Atlas" > "$HOME/.local/state/p/picks.tsv"
    printf '%s\n' "$HOME/no-longer-indexed" > "$HOME/.local/state/p/recent"
    cp -R "$HOME" "$HOME.before"
    result=0
    p doctor --json > "$HOME.json" || result=$?
    test "$result" = 1
    jq -e '(.ok|not) and .names == 3 and .roots == 1 and
      any(.findings[]; .kind == "missing" and .name == "old\"atlas") and
      any(.findings[]; .kind == "possible_move" and .name == "code/atlas") and
      any(.findings[]; .kind == "not_directory") and
      any(.findings[]; .kind == "unavailable_root") and
      any(.findings[]; .kind == "conflict" and .name == "code/blocked") and
      any(.findings[]; .kind == "invalid_history") and
      ([.findings[] | select(.kind == "stale_history")] | length) == 2 and
      [.findings[] | select(.kind == "unindexed") | .name] == ["code/plain"]' "$HOME.json" >/dev/null
    diff -r "$HOME.before" "$HOME"
    printf 'invalid row\nFILE\t~/extra\n' >> "$HOME/.projects"
    printf 'bad root\n' >> "$HOME/.config/p/roots.tsv"
    result=0
    p doctor --json > "$HOME.json" || result=$?
    test "$result" = 1
    jq -e '([.findings[] | select(.kind == "invalid_index")] | length) == 2 and
        any(.findings[]; .kind == "invalid_roots") and any(.findings[]; .kind == "missing")' "$HOME.json" >/dev/null
)
echo "Doctor checks passed."

# p new creates one folder, indexes it and prints its path. Without a
# terminal it takes the best guess: the root around the current directory,
# or else the first rule.
cp -R "$HOME/.local/state/p" "$HOME/state-before-new"
test "$(p new Trail Notes < /dev/null 2> "$HOME/err")" = "$HOME/Projects/Trail-Notes"
grep -q 'created personal/trail-notes in ~/Projects/Trail-Notes' "$HOME/err"
test "$(p path personal/trail-notes)" = "$HOME/Projects/Trail-Notes"
test "$(cd "$HOME/Projects/office/dashboard" && p new ledger --desc 'Expense ledger' < /dev/null 2> /dev/null)" = "$HOME/Projects/office/ledger"
test "$(p describe work/ledger)" = "Expense ledger"
test "$(cd "$HOME/Projects/office" && p new WORK/tide tables < /dev/null 2> /dev/null)" = "$HOME/Projects/office/tide-tables"
test "$(p new ledger --in personal < /dev/null 2> "$HOME/err")" = "$HOME/Projects/ledger"
grep -q 'work/ledger is already at ~/Projects/office/ledger' "$HOME/err"
expect_failure 2 p path ledger
# Any existing folder works, including one outside the scan roots.
test "$(p new almanac --in="$HOME/grove" < /dev/null 2> /dev/null)" = "$HOME/grove/almanac"
test "$(p path almanac)" = "$HOME/grove/almanac"
test "$(cd "$HOME/Projects" && p new 'Field Guide' --in office/sub < /dev/null 2> /dev/null)" = "$HOME/Projects/office/sub/Field Guide"
test "$(p path work/field-guide)" = "$HOME/Projects/office/sub/Field Guide"
# Refusals create nothing and leave the index alone.
cp "$HOME/.projects" "$HOME/before-new"
find "$HOME/Projects" "$HOME/grove" | sort > "$HOME/tree-before"
expect_failure 1 p new ledger --in work
grep -q 'already exists' "$HOME/err"
expect_failure 2 p new
expect_failure 2 p new --in work
expect_failure 2 p new nowhere/thing
expect_failure 2 p new work/thing --in personal
expect_failure 2 p new thing --in work --in personal
expect_failure 2 p new thing --in "$HOME/missing"
expect_failure 2 p new work/sub/thing
expect_failure 2 p new .hidden
expect_failure 2 p new thing --force
expect_failure 2 p new scan --in "$HOME/grove"
expect_failure 2 p new inside --in "$HOME/Projects/office/dashboard-wt"
p add personal/taken "$HOME/grove" > /dev/null
expect_failure 2 p new taken --in personal
p rm personal/taken
find "$HOME/Projects" "$HOME/grove" | sort | cmp - "$HOME/tree-before"
cmp "$HOME/before-new" "$HOME/.projects"
diff -r "$HOME/state-before-new" "$HOME/.local/state/p"
# In an interactive shell p new asks where, then changes directory.
PICKER_TEST_HOME="$HOME" expect -f test-new.exp
test ! -e "$HOME/Projects/nothing"
test "$(p path personal/sketchbook)" = "$HOME/Projects/sketchbook"
test "$(p path work/sketchbook)" = "$HOME/Projects/office/sketchbook"
test "$(p path herbarium)" = "$HOME/grove/herbarium"
test "$(p path work/tally)" = "$HOME/Projects/office/tally"
test "$(head -n 1 "$HOME/.local/state/p/recent")" = "$HOME/Projects/office/tally"
p check

rmdir "$HOME/Space & Quotes"
expect_failure 1 p path spacequotes
if p check > /dev/null 2>&1; then exit 1; fi
printf 'invalid entry\n' >> "$HOME/.projects"
cp "$HOME/.projects" "$HOME/original"
expect_failure 2 p add more "$HOME"
cmp "$HOME/.projects" "$HOME/original"
echo "All checks passed."
