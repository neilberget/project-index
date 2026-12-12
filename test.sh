#!/bin/sh
# Test against an isolated home with a mix of checkouts and plain directories.
set -eu
cd "$(dirname "$0")"
scratch="$(mktemp -d)"
trap 'rm -rf "$scratch"' EXIT
rustc --edition=2021 -O -D warnings -o "$scratch/p" p.rs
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
    "$@" > "$HOME/out" 2> "$HOME/err" || result=$?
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
# Skill installation is repeatable, with existing files protected.
sh install-skill.sh
sh install-skill.sh
sh install-skill.sh claude
cmp skills/project-index/SKILL.md "$CODEX_HOME/skills/project-index/SKILL.md"
cmp skills/project-index/SKILL.md "$CLAUDE_CONFIG_DIR/skills/project-index/SKILL.md"
mkdir -p "$HOME/other/skills/project-index"
(CODEX_HOME="$HOME/other"; export CODEX_HOME; expect_failure 1 sh install-skill.sh)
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

rmdir "$HOME/Space & Quotes"
expect_failure 1 p path spacequotes
if p check > /dev/null 2>&1; then exit 1; fi
printf 'invalid entry\n' >> "$HOME/.projects"
cp "$HOME/.projects" "$HOME/original"
expect_failure 2 p add more "$HOME"
cmp "$HOME/.projects" "$HOME/original"
echo "All checks passed."
