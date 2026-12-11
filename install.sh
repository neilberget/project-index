#!/bin/sh
# Rebuild and install the binary and shell integrations. Leave the index alone.
set -eu
cd "$(dirname "$0")"
bin="$HOME/.local/bin"
fish="$HOME/.config/fish"
mkdir -p "$bin" "$fish/functions" "$fish/completions" "$HOME/.config/p"
rustc --edition=2021 -O -C strip=symbols -o "$bin/p.new" p.rs
mv -f "$bin/p.new" "$bin/p"
install -m 644 p.fish "$fish/functions/p.fish"
install -m 644 completions.fish "$fish/completions/p.fish"
install -m 644 p.zsh "$HOME/.config/p/p.zsh"
hook='[[ -r "$HOME/.config/p/p.zsh" ]] && source "$HOME/.config/p/p.zsh"'
if ! grep -Fqx "$hook" "$HOME/.zshrc" 2>/dev/null; then
    printf '\n# Project shortcuts\n%s\n' "$hook" >> "$HOME/.zshrc"
fi
