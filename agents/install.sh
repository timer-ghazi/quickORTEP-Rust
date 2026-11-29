#!/usr/bin/env bash
# Build quickortep and install it for the current user, together with the
# "quickortep" agent skill (Claude Code, Codex and other agents that read
# ~/.agents/skills).
#
#   agents/install.sh            build, install binary and skill
#   QUICKORTEP_BIN_DIR=DIR ...   install the binary into DIR (default: ~/bin)
#
# Safe to re-run: it only overwrites the quickortep binary and the skill's
# own SKILL.md.
set -euo pipefail

repo="$(cd "$(dirname "$0")/.." && pwd)"
bin_dir="${QUICKORTEP_BIN_DIR:-$HOME/bin}"
skill_src="$repo/agents/skills/quickortep/SKILL.md"

cargo build --release --manifest-path "$repo/Cargo.toml"

# Cargo puts the binary under CARGO_TARGET_DIR when that is set.
built="${CARGO_TARGET_DIR:-$repo/target}/release/quickortep"
if [ ! -x "$built" ]; then
  echo "error: built binary not found at $built" >&2
  exit 1
fi

mkdir -p "$bin_dir"
install -m 755 "$built" "$bin_dir/quickortep"
echo "binary: $bin_dir/quickortep ($("$bin_dir/quickortep" --version))"

case ":$PATH:" in
  *":$bin_dir:"*) ;;
  *) echo "note: $bin_dir is not on PATH" ;;
esac

# Install the skill for every agent that has a home directory here
# (its skills/ folder is created if missing).
installed=0
for home in "$HOME/.claude" "$HOME/.codex" "$HOME/.agents"; do
  if [ -d "$home" ]; then
    mkdir -p "$home/skills/quickortep"
    cp "$skill_src" "$home/skills/quickortep/SKILL.md"
    echo "skill:  $home/skills/quickortep/SKILL.md"
    installed=$((installed + 1))
  fi
done
if [ "$installed" -eq 0 ]; then
  echo "note: no agent home (~/.claude, ~/.codex, ~/.agents) found; skill not installed."
  echo "      Copy $skill_src into your agent's skills/quickortep/ folder."
fi
