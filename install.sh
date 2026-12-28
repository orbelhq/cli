#!/bin/sh
# Installs the orbel command on Linux and macOS:
#   curl -fsSL https://raw.githubusercontent.com/orbelhq/cli/main/install.sh | sh
# ORBEL_VERSION=1.0.0 installs that version, instead of the latest one.
# ORBEL_INSTALL_DIR changes the folder, which is ~/.orbel/bin.
set -eu

page=https://github.com/orbelhq/cli/releases

stop() {
    echo "$1" >&2
    exit 1
}

fetch() {
    curl --fail --silent --show-error --location --proto =https --max-time 300 --output "$1" "$page/$2" ||
        stop "Cannot read $page/$2. Nothing was installed."
}

fingerprint() {
    if command -v sha256sum > /dev/null; then
        sha256sum "$1"
    else
        shasum -a 256 "$1"
    fi | cut -d ' ' -f 1
}

# Everything is in a function, so that a script that is received in part does nothing.
install() {
    case "$(uname -s)" in
        Linux) system=linux ;;
        Darwin) system=macos ;;
        *) stop 'orbel runs on Linux and macOS. On Windows, use WSL.' ;;
    esac

    case "$(uname -m)" in
        x86_64 | amd64) machine=x86_64 ;;
        arm64 | aarch64) machine=aarch64 ;;
        *) stop "There is no orbel for a $(uname -m) processor." ;;
    esac

    name=orbel-$system-$machine
    folder=${ORBEL_INSTALL_DIR:-$HOME/.orbel/bin}
    place=latest/download
    [ -z "${ORBEL_VERSION:-}" ] || place=download/v${ORBEL_VERSION#v}

    mkdir -p "$folder"
    # In the same folder, so that the last step replaces an older orbel at once.
    received=$(mktemp -d "$folder/.orbel-XXXXXX")
    trap 'rm -rf "$received"' EXIT

    fetch "$received/SHA256SUMS" "$place/SHA256SUMS"
    fetch "$received/orbel" "$place/$name"

    expected=$(sed -n "s/  $name\$//p" "$received/SHA256SUMS")
    [ -n "$expected" ] || stop "This version has no $name. Nothing was installed."
    [ "$(fingerprint "$received/orbel")" = "$expected" ] ||
        stop "The file $name that was received is not the one that was published. Nothing was installed. Try again."

    chmod 755 "$received/orbel"
    mv -f "$received/orbel" "$folder/orbel"
    echo "orbel is installed: $folder/orbel"

    case ":$PATH:" in
        *":$folder:"*) ;;
        *) echo "Add its folder to your PATH, in the settings of your shell: export PATH=\"$folder:\$PATH\"" ;;
    esac
}

install
