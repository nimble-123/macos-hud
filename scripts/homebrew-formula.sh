#!/usr/bin/env bash
# Prints the Homebrew formula for a release archive:
#   scripts/homebrew-formula.sh hud|hud-app <url> <sha256>
set -euo pipefail

name="$1" url="$2" sha="$3"
homepage="https://github.com/nimble-123/macos-hud"

case "$name" in
  hud)
    cat <<EOF
class Hud < Formula
  desc "Heads-up display for your developer machine in the terminal"
  homepage "$homepage"
  url "$url"
  sha256 "$sha"
  license :cannot_represent

  depends_on arch: :arm64
  depends_on :macos

  def install
    bin.install "hud"
  end

  test do
    assert_match "hud #{version}", shell_output("#{bin}/hud --version")
  end
end
EOF
    ;;
  hud-app)
    # A formula, not a cask: without notarisation macOS blocks an app that a
    # cask installs, while formulae are not quarantined.
    # Homebrew's sandbox keeps formulae out of /Applications, so the command
    # hud-app adds the link. It leaves anything already there alone and opens
    # the app even if the folder is not writable.
    cat <<EOF
class HudApp < Formula
  desc "Heads-up display for your developer machine as a macOS app"
  homepage "$homepage"
  url "$url"
  sha256 "$sha"
  license :cannot_represent

  depends_on arch: :arm64
  depends_on :macos

  def install
    prefix.install "hud.app"
    (bin/"hud-app").write <<~SH
      #!/bin/bash
      link="/Applications/hud.app"
      if [ ! -e "\$link" ] && [ ! -L "\$link" ]; then
        ln -s "#{opt_prefix}/hud.app" "\$link" 2>/dev/null &&
          echo "Added hud to your Applications folder"
      fi
      exec /usr/bin/open "#{opt_prefix}/hud.app"
    SH
  end

  def caveats
    <<~TEXT
      Open the app with:
        hud-app
      The first start also adds it to your Applications folder.
      After uninstalling, remove that link with:
        rm /Applications/hud.app
    TEXT
  end

  test do
    system "/usr/bin/codesign", "--verify", "--strict", prefix/"hud.app"
    assert_match version.to_s, (prefix/"hud.app/Contents/Info.plist").read
  end
end
EOF
    ;;
  *)
    echo "unknown formula: $name" >&2
    exit 1
    ;;
esac
