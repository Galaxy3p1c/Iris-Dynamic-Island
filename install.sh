#!/usr/bin/env bash
# Iris — one-command installer.
#
#   curl -fsSL https://raw.githubusercontent.com/Galaxy3p1c/Iris-Dynamic-Island/main/install.sh | bash
#
# or, from a clone:   ./install.sh
#
# Options:
#   --no-autostart   don't start the island automatically on login
#   --uninstall      remove everything this script installed
#
# Environment:
#   ISLAND_BRANCH    git branch to install when not run from a clone (default: main)
#   ISLAND_PREFIX    install prefix (default: ~/.local)
set -euo pipefail

REPO_URL="https://github.com/Galaxy3p1c/Iris-Dynamic-Island.git"
BRANCH="${ISLAND_BRANCH:-main}"
PREFIX="${ISLAND_PREFIX:-$HOME/.local}"
SRC_DIR="$HOME/.local/src/iris"
APP_ID="io.github.galaxy3p1c.Iris"
LEGACY_APP_ID="com.macdock.island"
LAYER_SHELL_TAG="v1.0.4"
MIN_RUST="1.82"

AUTOSTART=1
UNINSTALL=0
for arg in "$@"; do
    case "$arg" in
        --no-autostart) AUTOSTART=0 ;;
        --uninstall) UNINSTALL=1 ;;
        -h|--help) sed -n '2,17p' "$0" 2>/dev/null || true; exit 0 ;;
        *) echo "Unknown option: $arg" >&2; exit 1 ;;
    esac
done

bold() { printf '\033[1m%s\033[0m\n' "$*"; }
info() { printf '\033[1;34m==>\033[0m %s\n' "$*"; }
warn() { printf '\033[1;33m!!\033[0m %s\n' "$*" >&2; }
die()  { printf '\033[1;31mxx\033[0m %s\n' "$*" >&2; exit 1; }

BIN="$PREFIX/bin/iris"
DESKTOP="$PREFIX/share/applications/$APP_ID.desktop"
ICON="$PREFIX/share/icons/hicolor/scalable/apps/$APP_ID.svg"
AUTOSTART_FILE="${XDG_CONFIG_HOME:-$HOME/.config}/autostart/$APP_ID.desktop"

# Removes an install made before the project was renamed (MacDock).
remove_legacy() {
    pkill -x macdock 2>/dev/null || true
    rm -f "$PREFIX/bin/macdock" \
        "$PREFIX/share/applications/$LEGACY_APP_ID.desktop" \
        "$PREFIX/share/icons/hicolor/scalable/apps/$LEGACY_APP_ID.svg" \
        "${XDG_CONFIG_HOME:-$HOME/.config}/autostart/$LEGACY_APP_ID.desktop"
}

if [ "$UNINSTALL" = 1 ]; then
    pkill -x iris 2>/dev/null || true
    remove_legacy
    rm -f "$BIN" "$DESKTOP" "$ICON" "$AUTOSTART_FILE"
    info "Uninstalled. Your tasks and basket are kept in ~/.local/share/iris and ~/.cache/iris."
    exit 0
fi

[ "$(uname -s)" = Linux ] || die "This installer only supports Linux."
[ "$(id -u)" != 0 ] || warn "Running as root: the island will be installed for root only. Prefer your normal user."

SUDO=""
if command -v sudo >/dev/null 2>&1; then SUDO="sudo"; fi

# Evita diálogos interactivos de apt (p. ej. needrestart en Kali/Debian/Ubuntu),
# que bloquean la instalación cuando el terminal no reenvía las teclas.
APT_ENV=(env DEBIAN_FRONTEND=noninteractive NEEDRESTART_MODE=a NEEDRESTART_SUSPEND=1)

# --------------------------------------------------------------- packages
HAVE_LAYER_SHELL_PKG=0
install_packages() {
    if command -v apt-get >/dev/null 2>&1; then
        info "Installing build dependencies (apt)…"
        $SUDO "${APT_ENV[@]}" apt-get update -qq
        $SUDO "${APT_ENV[@]}" apt-get install -y -q build-essential pkg-config git curl \
            libgtk-4-dev libadwaita-1-dev
        if apt-cache show libgtk4-layer-shell-dev >/dev/null 2>&1; then
            $SUDO "${APT_ENV[@]}" apt-get install -y -q libgtk4-layer-shell-dev && HAVE_LAYER_SHELL_PKG=1
        else
            $SUDO "${APT_ENV[@]}" apt-get install -y -q meson ninja-build libwayland-dev wayland-protocols || true
        fi
    elif command -v dnf >/dev/null 2>&1; then
        info "Installing build dependencies (dnf)…"
        $SUDO dnf install -y gcc gcc-c++ make pkgconf-pkg-config git curl \
            gtk4-devel libadwaita-devel
        $SUDO dnf install -y gtk4-layer-shell-devel && HAVE_LAYER_SHELL_PKG=1 || true
    elif command -v pacman >/dev/null 2>&1; then
        info "Installing build dependencies (pacman)…"
        $SUDO pacman -S --needed --noconfirm base-devel pkgconf git curl \
            gtk4 libadwaita gtk4-layer-shell && HAVE_LAYER_SHELL_PKG=1
    elif command -v zypper >/dev/null 2>&1; then
        info "Installing build dependencies (zypper)…"
        $SUDO zypper --non-interactive install gcc gcc-c++ make pkg-config git curl \
            gtk4-devel libadwaita-devel
        $SUDO zypper --non-interactive install gtk4-layer-shell-devel && HAVE_LAYER_SHELL_PKG=1 || \
            $SUDO zypper --non-interactive install meson ninja wayland-devel wayland-protocols-devel || true
    else
        warn "Unknown package manager: install GTK4 (>= 4.10), libadwaita (>= 1.4), pkg-config and git yourself."
    fi
}

# Builds gtk4-layer-shell from source when the distribution doesn't ship it
# (e.g. Ubuntu 24.04). Installs into /usr/local.
build_layer_shell() {
    if pkg-config --exists gtk4-layer-shell-0 2>/dev/null; then return 0; fi
    if ! command -v meson >/dev/null 2>&1 || ! command -v ninja >/dev/null 2>&1; then return 1; fi
    info "Building gtk4-layer-shell $LAYER_SHELL_TAG from source…"
    local tmp; tmp="$(mktemp -d)"
    git -c advice.detachedHead=false clone -q --depth 1 --branch "$LAYER_SHELL_TAG" https://github.com/wmww/gtk4-layer-shell.git "$tmp/gls" || return 1
    (
        cd "$tmp/gls" &&
        meson setup build --prefix=/usr/local -Dintrospection=false -Dvapi=false \
            -Dexamples=false -Ddocs=false -Dtests=false >/dev/null &&
        ninja -C build >/dev/null &&
        $SUDO ninja -C build install >/dev/null
    ) || { rm -rf "$tmp"; return 1; }
    $SUDO ldconfig 2>/dev/null || true
    rm -rf "$tmp"
    export PKG_CONFIG_PATH="/usr/local/lib/x86_64-linux-gnu/pkgconfig:/usr/local/lib64/pkgconfig:/usr/local/lib/pkgconfig:${PKG_CONFIG_PATH:-}"
    pkg-config --exists gtk4-layer-shell-0
}

# ------------------------------------------------------------------- rust
version_ge() { [ "$(printf '%s\n%s\n' "$2" "$1" | sort -V | head -1)" = "$2" ]; }

ensure_rust() {
    [ -f "$HOME/.cargo/env" ] && . "$HOME/.cargo/env"
    if command -v cargo >/dev/null 2>&1; then
        local v; v="$(rustc --version | awk '{print $2}')"
        if version_ge "$v" "$MIN_RUST"; then return; fi
        if command -v rustup >/dev/null 2>&1; then
            info "Updating Rust ($v < $MIN_RUST)…"
            rustup update stable
            return
        fi
        warn "Rust $v is older than $MIN_RUST; installing a newer toolchain with rustup."
    fi
    info "Installing Rust (rustup)…"
    curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal
    . "$HOME/.cargo/env"
}

# ----------------------------------------------------------------- source
find_source() {
    local here
    here="$(cd "$(dirname "${BASH_SOURCE[0]:-$0}")" 2>/dev/null && pwd || true)"
    if [ -n "$here" ] && [ -f "$here/Cargo.toml" ] && grep -q 'name = "iris"' "$here/Cargo.toml"; then
        echo "$here"
        return
    fi
    if [ -d "$SRC_DIR/.git" ]; then
        info "Updating sources in $SRC_DIR…" >&2
        git -C "$SRC_DIR" fetch -q origin "$BRANCH" >&2
        git -C "$SRC_DIR" checkout -q -B "$BRANCH" FETCH_HEAD >&2
    else
        info "Downloading sources into $SRC_DIR…" >&2
        mkdir -p "$(dirname "$SRC_DIR")"
        git clone -q --branch "$BRANCH" "$REPO_URL" "$SRC_DIR" >&2
    fi
    echo "$SRC_DIR"
}

# ------------------------------------------------------------------- main
bold "Iris installer"
install_packages
command -v git >/dev/null 2>&1 || die "git is required."
command -v pkg-config >/dev/null 2>&1 || die "pkg-config is required."
pkg-config --exists gtk4 || die "GTK4 development files not found."
pkg-config --exists libadwaita-1 || die "libadwaita development files not found."

FEATURES=""
if [ "$HAVE_LAYER_SHELL_PKG" = 1 ] || build_layer_shell; then
    info "Wayland layer-shell support: enabled"
else
    warn "gtk4-layer-shell unavailable: building without Wayland overlay support (X11 still works)."
    FEATURES="--no-default-features --features x11"
fi

ensure_rust
SRC="$(find_source)"

info "Building (this can take a few minutes the first time)…"
# shellcheck disable=SC2086
(cd "$SRC" && cargo build --release --locked $FEATURES 2>/dev/null || cargo build --release $FEATURES)

info "Installing into $PREFIX…"
pkill -x iris 2>/dev/null || true
remove_legacy
install -Dm755 "$SRC/target/release/iris" "$BIN"
install -Dm644 "$SRC/data/$APP_ID.svg" "$ICON"
mkdir -p "$(dirname "$DESKTOP")"
sed "s|^Exec=.*|Exec=$BIN|" "$SRC/data/$APP_ID.desktop" > "$DESKTOP"
command -v update-desktop-database >/dev/null 2>&1 && update-desktop-database -q "$(dirname "$DESKTOP")" || true
command -v gtk-update-icon-cache >/dev/null 2>&1 && gtk-update-icon-cache -qtf "$PREFIX/share/icons/hicolor" 2>/dev/null || true

if [ "$AUTOSTART" = 1 ]; then
    mkdir -p "$(dirname "$AUTOSTART_FILE")"
    { cat "$DESKTOP"; echo "X-GNOME-Autostart-enabled=true"; } > "$AUTOSTART_FILE"
    info "Autostart on login: enabled (disable with --no-autostart)"
fi

# Start it now if there's a graphical session.
if [ -n "${WAYLAND_DISPLAY:-}${DISPLAY:-}" ]; then
    (nohup "$BIN" >/dev/null 2>&1 &) || true
fi

bold "Done! Run 'iris' (or open \"Iris\" from your app menu)."
case ":$PATH:" in
    *":$PREFIX/bin:"*) ;;
    *) warn "$PREFIX/bin is not in your PATH; add it to run 'iris' from a terminal." ;;
esac
