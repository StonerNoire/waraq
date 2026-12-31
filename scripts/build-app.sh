#!/bin/bash
# Builds build/Waraq.app on a Mac. Needs only Apple's Command Line Tools (xcode-select --install).
# It calls the Swift compiler directly: "swift build" fails on some Command Line Tools for macOS 12,
# which come without the PackageDescription module.
set -euo pipefail
cd "$(dirname "$0")/.."
# One app for Intel and Apple silicon. ARCHS=x86_64 builds only the Intel half, which is quicker.
ARCHS="${ARCHS:-x86_64 arm64}"
T="$(mktemp -d)"
echo "Tools: $(xcode-select -p)"
swiftc --version 2>&1

# Try the default SDK, then any other installed one, optimized first and then plain.
build() { # sdk, optimization, processor
  local ARCH="$3" T="$T/$3" MIN=10.15
  [ "$ARCH" = arm64 ] && MIN=11.0 # the first macOS for Apple silicon
  mkdir -p "$T"
  local flags=(-sdk "$1" -target "$ARCH-apple-macosx$MIN" -module-cache-path "$T/cache" -swift-version 5 "$2" -wmo -suppress-warnings)
  swiftc "${flags[@]}" -parse-as-library -module-name WaraqCore -emit-module -emit-module-path "$T/WaraqCore.swiftmodule" \
    -c Sources/WaraqCore/*.swift -o "$T/WaraqCore.o" &&
  swiftc "${flags[@]}" -parse-as-library -module-name Waraq -I "$T" -c Sources/Waraq/*.swift -o "$T/Waraq.o" &&
  # Linked on its own, without -wmo: with it, Apple's swiftc 5.7.2 reads the .o files as source code.
  swiftc -sdk "$1" -target "$ARCH-apple-macosx$MIN" "$T/WaraqCore.o" "$T/Waraq.o" -o "$T/Waraq"
}
DONE=""; SEEN=" "
for o in -O -Onone; do
  for s in "$(xcrun --sdk macosx --show-sdk-path 2>/dev/null || true)" "$(xcode-select -p)"/SDKs/MacOSX*.sdk; do
    [ -d "$s" ] || continue
    s="$(cd "$s" && pwd -P)"
    case "$s" in */MacOSX10.*|*/MacOSX11.*) continue ;; esac # too old for the app
    case "$SEEN" in *" $o$s "*) continue ;; esac
    SEEN="$SEEN$o$s "
    echo "Trying $s $o"
    ok=1; parts=()
    for a in $ARCHS; do
      echo "Building for $a"
      if build "$s" "$o" "$a"; then parts+=("$T/$a/Waraq"); else ok=""; break; fi
    done
    if [ -n "$ok" ] && lipo -create "${parts[@]}" -output "$T/Waraq"; then DONE=1; break 2; fi
  done
done
[ -n "$DONE" ] || { echo "error: Waraq could not be built with any of Apple's kits on this Mac."; exit 1; }

APP=build/Waraq.app
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
cp "$T/Waraq" "$APP/Contents/MacOS/Waraq"
cp Resources/Info.plist "$APP/Contents/"
cp -R Resources/Fonts Resources/Icons Resources/ar.lproj Resources/en.lproj Resources/Waraq.icns LICENSE "$APP/Contents/Resources/"
codesign --force --sign - "$APP"
echo "Runs on: $(lipo -archs "$APP/Contents/MacOS/Waraq")"
echo "Built $APP"
