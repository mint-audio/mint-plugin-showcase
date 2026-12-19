#!/bin/sh
# Makes the programs for both kinds of Linux servers and puts them into source/, which any web server can hand out.
# Not for Windows and macOS: a plugin that is a feature keeps its data on the server and never runs at volunteers.
# It needs Rust (https://rustup.rs), zig, cargo-zigbuild and Mint's command.
#
#   ./build.sh              everything
#   ./build.sh --programs   stops before signing
#   ./build.sh --here       only for this kind of computer, without zig: enough to try it out
#
# MINT is the command of Mint, if it isn't `mint`. It has to be one that knows plugins which are features, because it
# writes into the list what this one asks for.
# The key of this source is ~/.config/mint/showcase-source.key, or the file that MINT_PLUGIN_KEY names. The first build
# makes it. Keep it private, and keep a copy: without it nobody who has this source gets updates.
set -eu
cd "$(dirname "$0")"
name=mint-plugin-showcase
version=$(sed -n 's/^version = "\(.*\)"$/\1/p' Cargo.toml | head -1)
grep -q "\"version\": \"$version\"" plugin.json || { echo "plugin.json and Cargo.toml have different versions" >&2; exit 1; }
export MINT_PLUGIN_KEY="${MINT_PLUGIN_KEY:-$HOME/.config/mint/showcase-source.key}"

# The programs shouldn't tell where on this computer they were made.
export RUSTFLAGS="--remap-path-prefix=${CARGO_HOME:-$HOME/.cargo}=/cargo --remap-path-prefix=$PWD=/source"
if [ "${1:-}" = --here ]; then
    case $(uname -s)-$(uname -m) in
        Linux-x86_64) kinds=linux-x86_64: ;;
        Linux-aarch64) kinds=linux-aarch64: ;;
        *) echo "Mint's servers run on Linux" >&2; exit 1 ;;
    esac
else
    # Static programs run on any Linux, however old.
    kinds="linux-x86_64:x86_64-unknown-linux-musl linux-aarch64:aarch64-unknown-linux-musl"
fi
for kind in $kinds; do
    target=${kind#*:}
    if [ -n "$target" ]; then
        rustup target add "$target"
        cargo zigbuild --release --locked --target "$target"
    else
        cargo build --release --locked
    fi
    to=bin/${kind%%:*}
    mkdir -p "$to"
    cp "${CARGO_TARGET_DIR:-target}/${target:+$target/}release/$name" "$to/$name"
done
[ "${1:-}" = --programs ] && exit

"${MINT:-mint}" source build source --plugin . --name "Song Garden" --description "One plugin that shows everything a Mint plugin can do."
