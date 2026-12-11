#!/bin/sh
# Link the companion skill without rebuilding p or modifying the index.
set -eu
cd "$(dirname "$0")"
source_dir="$(pwd -P)/skills/project-index"
case "${1:-codex}" in
    codex) skills="${CODEX_HOME:-$HOME/.codex}/skills" ;;
    claude) skills="${CLAUDE_CONFIG_DIR:-$HOME/.claude}/skills" ;;
    *) echo "Usage: sh install-skill.sh [codex|claude]" >&2; exit 2 ;;
esac
target="$skills/project-index"
mkdir -p "$skills"
if [ -L "$target" ] && [ "$(readlink "$target")" = "$source_dir" ]; then
    echo "Already linked $target"
elif [ -e "$target" ] || [ -L "$target" ]; then
    echo "Refusing to replace an existing skill at $target" >&2
    exit 1
else
    ln -s "$source_dir" "$target"
    echo "Linked $target to $source_dir"
fi
