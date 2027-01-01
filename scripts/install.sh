#!/bin/sh
# Installs the prebuilt `margincode` CLI, its alias `av` and `margincode-daemon` from a GitHub release:
#
#   curl -fsSL https://open.margincode.dev/install.sh | sh
#   curl -fsSL https://open.margincode.dev/install.sh | sh -s -- start URL CODE   # then av start
#
# MARGINCODE_VERSION   a release tag (`release/0.0.21`, `v0.1.0`); default: the newest release,
#                    pre-releases included
# MARGINCODE_INSTALL_DIR  where the binaries go; default: ~/.local/bin
# MARGINCODE_NO_MODIFY_PATH=1  leaves the shell's start-up file alone; else a line there puts that
#                    directory on PATH when it is not
#
# `av init` in a git repository then starts the daemon with its own Postgres (lite mode).
set -eu

repo=margincode-dev/open-margincode
dir=${MARGINCODE_INSTALL_DIR:-${SCHOLION_INSTALL_DIR:-$HOME/.local/bin}}
case "$dir" in /*) ;; *) dir=$PWD/$dir ;; esac

say() { printf 'margincode install: %s\n' "$*" >&2; }
die() { say "$*"; exit 1; }

command -v curl >/dev/null 2>&1 || die "curl is required"
command -v tar >/dev/null 2>&1 || die "tar is required"

# The targets .github/workflows/release.yml builds.
case "$(uname -s)-$(uname -m)" in
    Linux-x86_64 | Linux-amd64) target=x86_64-unknown-linux-gnu ;;
    Linux-aarch64 | Linux-arm64) target=aarch64-unknown-linux-gnu ;;
    Darwin-arm64) target=aarch64-apple-darwin ;;
    Darwin-x86_64) target=x86_64-apple-darwin ;;
    *) die "no prebuilt binary for $(uname -s) $(uname -m); build from source: cargo build --release -p margincode-cli -p margincode-daemon" ;;
esac

# `/releases/latest` skips pre-releases, so take the first (newest) entry of the list instead.
tag=${MARGINCODE_VERSION:-${SCHOLION_VERSION:-}}
if [ -z "$tag" ]; then
    # GitHub answers this 60 times an hour for one address, which an office or a VPN shares.
    tag=$(curl -fsSL "https://api.github.com/repos/$repo/releases?per_page=1" 2>/dev/null |
        sed -n 's/.*"tag_name": *"\([^"]*\)".*/\1/p' | head -n 1)
    [ -n "$tag" ] || tag=release/0.0.21
fi

# As release.yml names archives: release/0.1.0 -> v0.1.0
ver=${tag#release/}
ver=v${ver#v}
base="https://github.com/$repo/releases/download/$tag"

tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT INT TERM

# Releases up to 0.0.3 were made under the project's earlier name, in vinhqbui/scholion, which
# this script does not read. An archive and binaries that carry that name still install, with
# `margincode` as the name of the CLI.
name="margincode-$ver-$target"
old=
say "downloading $name ($tag)"
if ! curl -fsSL -o "$tmp/$name.tar.gz" "$base/$name.tar.gz"; then
    name="scholion-$ver-$target"
    old=scholion
    curl -fsSL -o "$tmp/$name.tar.gz" "$base/$name.tar.gz" ||
        die "download failed: $base/margincode-$ver-$target.tar.gz"
fi
curl -fsSL -o "$tmp/$name.tar.gz.sha256" "$base/$name.tar.gz.sha256" || die "checksum download failed"

expected=$(cut -d ' ' -f 1 <"$tmp/$name.tar.gz.sha256")
if command -v sha256sum >/dev/null 2>&1; then
    actual=$(sha256sum "$tmp/$name.tar.gz" | cut -d ' ' -f 1)
else
    actual=$(shasum -a 256 "$tmp/$name.tar.gz" | cut -d ' ' -f 1)
fi
[ "$expected" = "$actual" ] || die "checksum mismatch for $name.tar.gz"

tar -xzf "$tmp/$name.tar.gz" -C "$tmp"
mkdir -p "$dir"
for bin in margincode av margincode-daemon; do
    src=$bin
    [ -z "$old" ] || [ "$bin" = av ] || src=$old${bin#margincode}
    cp "$tmp/$name/$src" "$dir/$bin.tmp"
    chmod 0755 "$dir/$bin.tmp"
    # Catches a system whose C library is older than the one the binaries need.
    if [ "$bin" = margincode ] && ! why=$("$dir/$bin.tmp" --version 2>&1); then
        rm -f "$dir/$bin.tmp"
        die "the prebuilt binaries do not run on this system: $why
Docker and building from source: https://github.com/$repo/blob/main/docs/install.md"
    fi
    mv "$dir/$bin.tmp" "$dir/$bin"
done
say "installed margincode, av and margincode-daemon into $dir"

if grep -qis microsoft /proc/sys/kernel/osrelease; then
    say "this is the copy for WSL; Windows has one of its own, which this does not update"
fi

line=
first=$(command -v av || true)
case "$first" in
    "$dir/av") ;;
    *)
        [ -z "$first" ] || say "another av is in $first: this one goes first in a new terminal"
        line="export PATH=\"$dir:\$PATH\""
        rc=
        case "${SHELL:-}" in
            */zsh) rc=${ZDOTDIR:-$HOME}/.zshrc ;;
            */bash)
                rc=$HOME/.bashrc
                # a terminal on a Mac opens a login shell, which reads the first of these alone
                if [ "$(uname -s)" = Darwin ]; then
                    rc=$HOME/.bash_profile
                    for f in "$HOME/.profile" "$HOME/.bash_login" "$HOME/.bash_profile"; do
                        [ ! -f "$f" ] || rc=$f
                    done
                fi
                ;;
        esac
        [ "${MARGINCODE_NO_MODIFY_PATH:-}" != 1 ] || rc=
        if [ -n "$rc" ] && grep -qsxF "$line" "$rc"; then
            say "$rc already puts $dir on PATH: a new terminal finds av"
        elif [ -n "$rc" ] && printf '\n# margincode\n%s\n' "$line" 2>/dev/null >>"$rc"; then
            say "added $dir to PATH in $rc: a new terminal finds av"
        else
            say "$dir is not on PATH: add the line below to your shell's start-up file"
        fi
        ;;
esac
# a script cannot change the terminal it was started from
this_terminal() {
    [ -n "$line" ] || return 0
    say "to use av in this terminal, run this line first:"
    printf '\n    %s\n\n' "$line" >&2
}
if [ "${1:-}" = start ]; then
    this_terminal
    rm -rf "$tmp" # exec runs no trap
    # stdin is this script; av start asks its question at the terminal, and the tool it opens takes
    # it over. By its own name first: macOS cannot watch /dev/tty, where Claude Code, Codex and Grok stop.
    tty=$(tty <&2) || tty=/dev/tty # with no name it prints "not a tty"
    for tty in "$tty" /dev/tty; do
        if (: <"$tty") 2>/dev/null; then exec "$dir/av" "$@" <"$tty"; fi
    done
    exec "$dir/av" "$@"
fi
say "next: if a page gave you this line, go back to it. Otherwise, in your project's folder, run: av init"
say "or, in Claude Code: claude plugin marketplace add margincode-dev/open-margincode && claude plugin install margincode@margincode, then ask Claude to set up Margincode"
say "stuck, or a question? Ask us: https://github.com/margincode-dev/open-margincode/discussions"
say "if Margincode helps, a star helps others find it: https://github.com/margincode-dev/open-margincode"
this_terminal # last, where it is seen
