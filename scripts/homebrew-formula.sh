#!/bin/sh
# Prints the Homebrew formula of orbel for a release, from its downloaded binaries:
#   sh scripts/homebrew-formula.sh 0.1.0 dist > Formula/orbel.rb
set -eu

version="$1"
folder="$2"
url="https://github.com/orbelhq/cli/releases/download/v$version"

sha() {
    sha256sum "$folder/$1" | cut -d ' ' -f 1
}

binary() {
    printf '      url "%s/%s"\n      sha256 "%s"\n' "$url" "$1" "$(sha "$1")"
}

cat <<FORMULA
class Orbel < Formula
  desc "Create Orbel API projects and run their commands"
  homepage "https://github.com/orbelhq/cli"
  version "$version"
  license "MIT"

  on_macos do
    on_arm do
$(binary orbel-macos-aarch64)
    end
    on_intel do
$(binary orbel-macos-x86_64)
    end
  end

  on_linux do
    on_arm do
$(binary orbel-linux-aarch64)
    end
    on_intel do
$(binary orbel-linux-x86_64)
    end
  end

  def install
    bin.install Dir["orbel-*"].first => "orbel"
  end

  test do
    assert_match "Orbel CLI #{version}", shell_output("#{bin}/orbel --version")
  end
end
FORMULA
