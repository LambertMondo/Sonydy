#!/bin/sh
# Local Sonydy install (binary in ~/.local/bin/sonydy + logo and .desktop entry)
#
# Usage :
#   ./install.sh             # Build with --release and install `sonydy` into ~/.local/bin
#   ./install.sh --debug     # Build and install the debug binary
#   ./install.sh --uninstall # Remove the binary and desktop entries (keeps settings and library)

set -eu

SCRIPT_DIR="$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)"
APP_ID="io.github.LambertMondo.Sonydy"
INSTALL_DIR="${SONYDY_INSTALL_DIR:-$HOME/.local/bin}"
DATA_HOME="${XDG_DATA_HOME:-$HOME/.local/share}"
BIN_TARGET="$INSTALL_DIR/sonydy"
ICON_DIR="$DATA_HOME/icons/hicolor/scalable/apps"
ICON_TARGET="$ICON_DIR/${APP_ID}.svg"
DESKTOP_DIR="$DATA_HOME/applications"
DESKTOP_TARGET="$DESKTOP_DIR/${APP_ID}.desktop"

say() {
    printf '%s\n' "$*"
}

if [ "${1:-}" = "--uninstall" ]; then
    rm -f "$BIN_TARGET" "$ICON_TARGET" "$DESKTOP_TARGET"
    say "Sonydy removed from $INSTALL_DIR (settings stay in ~/.config/sonydy and ~/.local/share/sonydy)."
    exit 0
fi

PROFILE="release"
if [ "${1:-}" = "--debug" ]; then
    PROFILE="debug"
fi

cd "$SCRIPT_DIR"
if [ "$PROFILE" = "release" ]; then
    say "Building Sonydy (release)..."
    cargo build --release
    SRC_BIN="$SCRIPT_DIR/target/release/sonydy"
else
    say "Building Sonydy (debug)..."
    cargo build
    SRC_BIN="$SCRIPT_DIR/target/debug/sonydy"
fi

mkdir -p "$INSTALL_DIR" "$ICON_DIR" "$DESKTOP_DIR"

# Atomic replace, safe while Sonydy is running
cp "$SRC_BIN" "$INSTALL_DIR/.sonydy.tmp.$$"
chmod 755 "$INSTALL_DIR/.sonydy.tmp.$$"
mv -f "$INSTALL_DIR/.sonydy.tmp.$$" "$BIN_TARGET"

# Logo and .desktop launcher (window icon on Wayland/GNOME)
cp "$SCRIPT_DIR/assets/brand/sonydy-bleu-nuit.svg" "$ICON_TARGET"

cat > "$DESKTOP_TARGET" <<EOF
[Desktop Entry]
Type=Application
Name=Sonydy
GenericName=Music Player
GenericName[fr]=Lecteur de musique
Comment=Native glassy music player built with Rust and GPUI
Comment[fr]=Lecteur de musique natif glassy en Rust et GPUI
Exec=$BIN_TARGET %F
Icon=$ICON_TARGET
Terminal=false
Categories=AudioVideo;Audio;Player;Music;
Keywords=music;audio;player;flac;mp3;opus;sonydy;
Keywords[fr]=musique;audio;lecteur;flac;mp3;opus;sonydy;
StartupNotify=true
StartupWMClass=$APP_ID
EOF

if command -v update-desktop-database >/dev/null 2>&1; then
    update-desktop-database "$DESKTOP_DIR" >/dev/null 2>&1 || true
fi
if command -v gtk-update-icon-cache >/dev/null 2>&1; then
    gtk-update-icon-cache -f -t "$DATA_HOME/icons/hicolor" >/dev/null 2>&1 || true
fi

say "Sonydy installed."
say "  Binary:  $BIN_TARGET"
say "  Logo:    $ICON_TARGET"
say "  Desktop: $DESKTOP_TARGET"
say ""
say "Run it from any terminal with:"
say "  sonydy"
