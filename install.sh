#!/bin/sh
# Build p from this checkout into ~/.local/bin. Leave the index alone.
set -eu
cd "$(dirname "$0")"
bin="$HOME/.local/bin"
cargo build --release --locked --quiet
mkdir -p "$bin"
cp target/release/p "$bin/p.new"
mv -f "$bin/p.new" "$bin/p"
echo "Installed $("$bin/p" --version) in $bin"
# Earlier versions copied the shell function into these files. Keep them
# current so an existing setup keeps working.
fish="$HOME/.config/fish"
[ -f "$fish/functions/p.fish" ] && install -m 644 p.fish "$fish/functions/p.fish"
[ -f "$fish/completions/p.fish" ] && install -m 644 completions.fish "$fish/completions/p.fish"
[ -f "$HOME/.config/p/p.zsh" ] && install -m 644 p.zsh "$HOME/.config/p/p.zsh"
exit 0
