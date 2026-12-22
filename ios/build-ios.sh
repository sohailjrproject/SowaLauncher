#!/usr/bin/env bash
# One-command Sowa iOS build+install with xtool.
# Usage: ./build-ios.sh /path/to/Xcode.xip [--ipa-only]
# Prereqs: Swift 6.4 toolchain on PATH, xtool on PATH (or ~/workspace/tools/xtool.AppImage),
# usbmuxd (Linux), iPhone plugged in via USB and trusted (for install).
set -euo pipefail
cd "$(dirname "$0")"
XIP="${1:?Usage: ./build-ios.sh /path/to/Xcode.xip [--ipa-only]}"
XTOOL="${XTOOL:-xtool}"
command -v "$XTOOL" >/dev/null || XTOOL="$HOME/workspace/tools/xtool.AppImage --appimage-extract-and-run"
command -v swift >/dev/null || { echo "Swift toolchain missing: https://swift.org/install/linux"; exit 1; }
swift --version
if ! $XTOOL sdk status | grep -qi installed; then
  echo "Installing iOS SDK from $XIP (one time)..."
  $XTOOL sdk install "$XIP"
fi
$XTOOL sdk status
if [ "${2:-}" = "--ipa-only" ]; then
  $XTOOL dev build --ipa
  echo "IPA built:"; ls -lh xtool/*.ipa ./*.ipa 2>/dev/null || find . -name '*.ipa' -mmin -5
else
  echo "Logging in to Apple (free Apple ID works, 7-day expiry) + building + installing..."
  $XTOOL auth login || true
  $XTOOL dev
  echo "Done. On iPhone: Settings > General > VPN & Device Management > trust your certificate."
fi
