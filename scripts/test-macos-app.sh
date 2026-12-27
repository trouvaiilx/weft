#!/bin/bash
# Installs Weft from a .dmg, opens documents with it in both ways, removes it, and checks what
# each step leaves. For a Mac without Weft: it stops when it finds one.
#
#   scripts/test-macos-app.sh Weft_0.4.0_universal.dmg
set -euo pipefail
app=/Applications/Weft.app
data="$HOME/Library/Application Support/io.weft.desktop"
failed=0
check() {
  if "${@:2}" > /dev/null 2>&1; then echo "  ok    $1"; else echo "  FAIL  $1"; failed=1; fi
}
document() { ls "$data/workspace/docs" | grep .; }
if [ -e "$app" ] || [ -e "$data" ]; then
  echo "Weft is installed or has documents here. This test is for a Mac without it." >&2
  exit 2
fi

echo "Install from $(basename "$1")"
volume=$(mktemp -d)
hdiutil attach -quiet -nobrowse -readonly -mountpoint "$volume" "$1"
check "the window has a way to Applications" test -L "$volume/Applications"
cp -R "$volume/Weft.app" "$app"
hdiutil detach -quiet "$volume"
check "its signature is whole" codesign --verify --deep --strict "$app"
check "the licences came with it" test -f "$app/Contents/Resources/THIRD-PARTY-LIBRARIES.txt"
check "the icon for .weft files came with it" test -f "$app/Contents/Resources/document.icns"
# Without these, macOS 26 shows icon.icns and the icon does not follow light and dark mode.
check "the icon for light and dark mode came with it" test -f "$app/Contents/Resources/Assets.car"
check "and macOS is told its name" /usr/libexec/PlistBuddy -c "Print CFBundleIconName" "$app/Contents/Info.plist"
echo "        for $(lipo -archs "$app/Contents/MacOS/weft-desktop")"

echo "Open a document"
if node scripts/smoke.mjs "$app/Contents/MacOS/weft-desktop"; then echo "  ok    as an argument"; else failed=1; fi
rm -rf "$data/workspace/docs"
# As Finder does it: with an event, not an argument.
open -a "$app" samples/campus-hackathon-plan.weft
for _ in $(seq 60); do document > /dev/null 2>&1 && break; sleep 1; done
check "from Finder" document
osascript -e 'quit app "Weft"' || pkill -x weft-desktop || true
for _ in $(seq 20); do pgrep -x weft-desktop > /dev/null || break; sleep 1; done
check "it can be quit" bash -c "! pgrep -x weft-desktop"

echo "Remove"
rm -rf "$app"
check "the document is still there" document
rm -rf "$data"
[ $failed = 0 ] && echo "All checks passed"
exit $failed
