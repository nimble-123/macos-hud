#!/usr/bin/env bash
# Builds target/hud.app from the release binary of hud-app and signs it ad hoc,
# so macOS starts it. Needs macOS. CARGO_BUILD_TARGET is respected.
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
target="${CARGO_TARGET_DIR:-$root/target}"
app="$target/hud.app"
version="$(cd "$root" && cargo pkgid -p hud-app | sed 's/.*[#@]//')"

(cd "$root" && cargo build --release --locked -p hud-app)

rm -rf "$app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
cp "$target/${CARGO_BUILD_TARGET:+$CARGO_BUILD_TARGET/}release/hud-app" "$app/Contents/MacOS/hud-app"
cp "$root/crates/hud-app/assets/hud.icns" "$app/Contents/Resources/hud.icns"
cat > "$app/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleName</key><string>hud</string>
  <key>CFBundleDisplayName</key><string>hud</string>
  <key>CFBundleIdentifier</key><string>io.github.nimble-123.hud</string>
  <key>CFBundleExecutable</key><string>hud-app</string>
  <key>CFBundleIconFile</key><string>hud</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>$version</string>
  <key>CFBundleVersion</key><string>$version</string>
  <key>CFBundleDevelopmentRegion</key><string>en</string>
  <key>CFBundleLocalizations</key><array><string>en</string><string>de</string></array>
  <key>LSApplicationCategoryType</key><string>public.app-category.developer-tools</string>
  <key>NSHighResolutionCapable</key><true/>
</dict>
</plist>
PLIST
codesign --force --sign - "$app"
echo "$app"
