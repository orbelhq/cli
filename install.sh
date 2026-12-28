#!/bin/sh
# Installs the orbel command from the latest GitHub release:
#   curl -fsSL https://raw.githubusercontent.com/orbelhq/cli/0.x/install.sh | sh
# ORBEL_INSTALL_DIR changes the folder (default: ~/.orbel/bin).
set -eu

case "$(uname -s)" in
    Linux) system=linux ;;
    Darwin) system=macos ;;
    *) echo "Error: this script supports Linux and macOS; on Windows, download orbel-windows-x86_64.exe" >&2; exit 1 ;;
esac

case "$(uname -m)" in
    x86_64 | amd64) machine=x86_64 ;;
    arm64 | aarch64) machine=aarch64 ;;
    *) echo "Error: no orbel binary for the $(uname -m) processor" >&2; exit 1 ;;
esac

folder="${ORBEL_INSTALL_DIR:-$HOME/.orbel/bin}"
url="https://github.com/orbelhq/cli/releases/latest/download/orbel-$system-$machine"

mkdir -p "$folder"
curl -fsSL "$url" -o "$folder/orbel"
chmod +x "$folder/orbel"

echo "orbel is installed in $folder/orbel"

case ":$PATH:" in
    *":$folder:"*) ;;
    *) echo "Add it to your PATH: export PATH=\"$folder:\$PATH\"" ;;
esac
