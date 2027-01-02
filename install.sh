#!/bin/sh
set -eu

REPO="uyg7x/8DoTs"

say() { printf '\n%s\n' "$*"; }
die() { printf 'install.sh: %s\n' "$*" >&2; exit 1; }
have() { command -v "$1" >/dev/null 2>&1; }

fetch() { # fetch <url> <outfile>
    if have curl; then curl -fsSL "$1" -o "$2"
    elif have wget; then wget -qO "$2" "$1"
    else die "need curl or wget to download"; fi
}

fetch_stdout() {
    if have curl; then curl -fsSL "$1"
    elif have wget; then wget -qO- "$1"
    else die "need curl or wget to download"; fi
}

# --- 1. Detect OS + arch -----------------------------------------------------
OS=$(uname -s)
ARCH=$(uname -m)
case "$OS" in
    Linux) os_name="linux" ;;
    Darwin) os_name="macos" ;;
    MINGW*|MSYS*|CYGWIN*) die "Windows detected: run install.ps1 instead (PowerShell)." ;;
    *) die "unsupported OS: $OS" ;;
esac
case "$ARCH" in
    x86_64|amd64) arch_name="amd64" ;;
    aarch64|arm64) arch_name="arm64" ;;
    *) die "unsupported architecture: $ARCH" ;;
esac
asset="dol8-${os_name}-${arch_name}"

# --- 2. Latest release tag (prereleases included) ----------------------------
say "Fetching latest dol8 release from github.com/$REPO ..."
tag=$(fetch_stdout "https://api.github.com/repos/$REPO/releases?per_page=1" \
      | grep -m1 '"tag_name"' | sed 's/.*"tag_name": *"\([^"]*\)".*/\1/')
[ -n "$tag" ] || die "could not determine the latest release tag"
say "Latest release: $tag ($os_name-$arch_name)"

# --- 3. Download + verify checksum BEFORE executing --------------------------
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
base="https://github.com/$REPO/releases/download/$tag"
say "Downloading $asset and checksums.txt ..."
fetch "$base/$asset" "$tmp/$asset"
fetch "$base/checksums.txt" "$tmp/checksums.txt"

cd "$tmp"
if have sha256sum; then
    grep " $asset\$" checksums.txt | sha256sum -c - >/dev/null 2>&1 \
        || { echo "$asset checksum mismatch against checksums.txt" >&2; exit 1; }
elif have shasum; then
    grep " $asset\$" checksums.txt | shasum -a 256 -c - >/dev/null 2>&1 \
        || { echo "$asset checksum mismatch against checksums.txt" >&2; exit 1; }
else
    die "need sha256sum or shasum to verify the download"
fi
say "sha256 verified: $asset matches checksums.txt"

# --- 4. Install location (never sudo silently) -------------------------------
case "$os_name" in
    linux) install_dir="${HOME}/.local/bin" ;;
    macos) install_dir="/usr/local/bin" ;;
esac
mkdir -p "$install_dir" 2>/dev/null || true
if [ ! -w "$install_dir" ]; then
    printf 'install.sh: writing to %s needs elevated permissions. Install there anyway? [y/N] ' "$install_dir"
    read -r answer
    case "$answer" in
        y|Y) have sudo || die "sudo not available; cannot write to $install_dir"
             sudo install -m 0755 "$asset" "$install_dir/dol8" ;;
        *)   install_dir="${HOME}/.local/bin"
             mkdir -p "$install_dir"
             install -m 0755 "$asset" "$install_dir/dol8"
             say "Installed to $install_dir (add it to PATH if needed)." ;;
    esac
else
    install -m 0755 "$asset" "$install_dir/dol8"
fi

# --- 5. Doctor: show what this machine can measure ---------------------------
say "Installed dol8 ($tag) at $install_dir/dol8"
say "Running dol8 doctor to show what this machine can measure:"
"$install_dir/dol8" doctor || true
