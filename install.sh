#!/bin/sh
# Install or update Sonydy on Linux (x86_64 or aarch64).
#
# Usage:
#   curl -fsSL https://raw.githubusercontent.com/LambertMondo/Sonydy/main/install.sh | sh
#   curl -fsSL https://raw.githubusercontent.com/LambertMondo/Sonydy/main/install.sh | sh -s -- --default-audio
#   ./install.sh --source        # from a clone: build with Cargo instead of downloading
#
# Options:
#   --default-audio  Also make Sonydy this user's default audio player
#   --source         Build from the clone this script belongs to (add --debug for a debug build)
#   --uninstall      Remove Sonydy (keeps your library and settings)
#
# Environment:
#   SONYDY_VERSION      Release tag to install, e.g. v0.1.0 (default: latest release)
#   SONYDY_INSTALL_DIR  Destination folder (default: ~/.local/bin)

set -eu

REPO="LambertMondo/Sonydy"
APP_ID="io.github.LambertMondo.Sonydy"
INSTALL_DIR="${SONYDY_INSTALL_DIR:-$HOME/.local/bin}"
DATA_HOME="${XDG_DATA_HOME:-$HOME/.local/share}"
BIN_TARGET="$INSTALL_DIR/sonydy"
ICON_DIR="$DATA_HOME/icons/hicolor/scalable/apps"
DESKTOP_DIR="$DATA_HOME/applications"

say() {
    printf '%s\n' "$*"
}

err() {
    printf 'error: %s\n' "$*" >&2
    exit 1
}

need_cmd() {
    command -v "$1" >/dev/null 2>&1 || err "required command not found: $1"
}

usage() {
    say "Install Sonydy into \$SONYDY_INSTALL_DIR (default: ~/.local/bin)."
    say ""
    say "Options:"
    say "  --default-audio  Also make Sonydy your default audio player"
    say "  --source         Build from this clone with Cargo (add --debug for a debug build)"
    say "  --uninstall      Remove Sonydy, keep your library and settings"
    say ""
    say "Environment:"
    say "  SONYDY_VERSION      Release tag to install (default: latest release)"
    say "  SONYDY_INSTALL_DIR  Install folder (default: \$HOME/.local/bin)"
}

if [ "${1:-}" = "--uninstall" ]; then
    rm -f "$BIN_TARGET" "$ICON_DIR/$APP_ID.svg" "$ICON_DIR/$APP_ID-tray.svg" "$DESKTOP_DIR/$APP_ID.desktop"
    if command -v update-desktop-database >/dev/null 2>&1; then
        update-desktop-database "$DESKTOP_DIR" >/dev/null 2>&1 || true
    fi
    say "Sonydy removed from $INSTALL_DIR."
    say "Your library and settings stay in ~/.config/sonydy and ~/.local/share/sonydy."
    exit 0
fi

SOURCE=no
PROFILE=release
DEFAULT_AUDIO=no
for option in "$@"; do
    case "$option" in
        --source) SOURCE=yes ;;
        --debug) PROFILE=debug ;;
        --default-audio) DEFAULT_AUDIO=yes ;;
        -h|--help) usage; exit 0 ;;
        *) usage >&2; err "unknown option: $option" ;;
    esac
done
[ "$PROFILE" = debug ] && [ "$SOURCE" = no ] && err "--debug only works with --source"

[ "$(uname -s)" = Linux ] || err "Sonydy currently runs on Linux only. See https://github.com/$REPO"

TMP_DIR="$(mktemp -d)"
trap 'rm -rf "$TMP_DIR"' EXIT INT HUP TERM

if [ "$SOURCE" = yes ]; then
    SCRIPT_DIR="$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)"
    [ -f "$SCRIPT_DIR/Cargo.toml" ] && [ -d "$SCRIPT_DIR/src" ] \
        || err "--source must run from a clone: git clone https://github.com/$REPO && cd Sonydy && ./install.sh --source"
    need_cmd cargo
    cd "$SCRIPT_DIR"
    if [ "$PROFILE" = release ]; then
        say "Building Sonydy (release)..."
        cargo build --release --locked
    else
        say "Building Sonydy (debug)..."
        cargo build --locked
    fi
    NEW_BIN="$SCRIPT_DIR/target/$PROFILE/sonydy"
else
    case "$(uname -m)" in
        x86_64|amd64) ARCH=x86_64 ;;
        aarch64|arm64) ARCH=aarch64 ;;
        *) err "no prebuilt Sonydy for $(uname -m) yet. Build it from source: https://github.com/$REPO#build-from-source" ;;
    esac
    need_cmd curl
    need_cmd tar

    if [ -n "${SONYDY_VERSION:-}" ]; then
        TAG="v${SONYDY_VERSION#v}"
    else
        LATEST_URL="$(curl -fsSLI -o /dev/null -w '%{url_effective}' "https://github.com/$REPO/releases/latest")" \
            || err "could not reach GitHub to find the latest release"
        TAG="${LATEST_URL##*/}"
        case "$TAG" in
            v*) ;;
            *) err "no published release found at https://github.com/$REPO/releases" ;;
        esac
    fi

    NAME="sonydy-$TAG-$ARCH-linux"
    BASE_URL="https://github.com/$REPO/releases/download/$TAG"
    say "Downloading Sonydy $TAG ($ARCH)..."
    curl -fsSL "$BASE_URL/$NAME.tar.gz" -o "$TMP_DIR/$NAME.tar.gz" \
        || err "download failed: $BASE_URL/$NAME.tar.gz"
    curl -fsSL "$BASE_URL/$NAME.tar.gz.sha256" -o "$TMP_DIR/$NAME.tar.gz.sha256" \
        || err "download failed: $BASE_URL/$NAME.tar.gz.sha256"

    say "Verifying the SHA-256 checksum..."
    if command -v sha256sum >/dev/null 2>&1; then
        (cd "$TMP_DIR" && sha256sum -c "$NAME.tar.gz.sha256" >/dev/null) || err "checksum mismatch for $NAME.tar.gz"
    elif command -v shasum >/dev/null 2>&1; then
        (cd "$TMP_DIR" && shasum -a 256 -c "$NAME.tar.gz.sha256" >/dev/null) || err "checksum mismatch for $NAME.tar.gz"
    else
        err "sha256sum or shasum is required to verify the download"
    fi

    tar -xzf "$TMP_DIR/$NAME.tar.gz" -C "$TMP_DIR"
    NEW_BIN="$TMP_DIR/$NAME/sonydy"
    [ -f "$NEW_BIN" ] || err "the archive does not contain $NAME/sonydy"
fi

mkdir -p "$INSTALL_DIR"
# Atomic replace, safe while Sonydy is running
cp "$NEW_BIN" "$INSTALL_DIR/.sonydy.tmp.$$"
chmod 755 "$INSTALL_DIR/.sonydy.tmp.$$"
mv -f "$INSTALL_DIR/.sonydy.tmp.$$" "$BIN_TARGET"

# Add the launcher and icon, including when an older Sonydy is still running.
if [ "$DEFAULT_AUDIO" = yes ]; then
    "$BIN_TARGET" --default-audio
else
    "$BIN_TARGET" --install-desktop
fi
if command -v gtk-update-icon-cache >/dev/null 2>&1; then
    gtk-update-icon-cache -f -t "$DATA_HOME/icons/hicolor" >/dev/null 2>&1 || true
fi

say "Installed $("$BIN_TARGET" --version 2>/dev/null || echo Sonydy) in $BIN_TARGET"
say "Open it from your applications menu, or run: sonydy"
if [ -n "$(pgrep -x sonydy 2>/dev/null || true)" ]; then
    say "Quit the running Sonydy once to start the new version."
fi
case ":${PATH:-}:" in
    *":$INSTALL_DIR:"*) ;;
    *)
        say ""
        say "$INSTALL_DIR is not in your PATH. To run 'sonydy' from a terminal, add:"
        say "  export PATH=\"$INSTALL_DIR:\$PATH\""
        ;;
esac
