#!/usr/bin/env sh
# Checks a signed and notarized Mac package (phaseplan-6.md 10d, decision #097), as a Mac
# opening it would: the .dmg and the app inside are signed with the Developer ID, every program
# in the app too (the server program for standalone mode), with the hardened runtime; Gatekeeper
# accepts both; and each carries its notarization ticket, so it opens with no warning even
# offline. Fails on an unsigned package, so a release can't ship one by mistake.
#
#   scripts/desktop/verify-macos.sh <package.dmg>
set -eu

dmg="${1:-}"
if [ -z "$dmg" ] || [ ! -f "$dmg" ]; then
    echo "usage: $0 <package.dmg>" >&2
    exit 2
fi

echo "== the .dmg"
codesign --verify --strict --verbose=2 "$dmg"
spctl --assess --type open --context context:primary-signature --verbose=2 "$dmg"
xcrun stapler validate "$dmg"

# Opened read-only where Finder doesn't show it, and closed however the checks end.
mount_point=$(mktemp -d)
hdiutil attach -nobrowse -readonly -mountpoint "$mount_point" "$dmg" >/dev/null
trap 'hdiutil detach -quiet "$mount_point"; rmdir "$mount_point"' EXIT

app=$(find "$mount_point" -maxdepth 1 -name '*.app' | head -n 1)
if [ -z "$app" ]; then
    echo "error: no app in $dmg" >&2
    exit 1
fi

echo "== the app"
codesign --verify --deep --strict --verbose=2 "$app"
spctl --assess --type execute --verbose=2 "$app"
xcrun stapler validate "$app"

# Each program inside: signed by the same team, with the hardened runtime and a secure timestamp
# (notarization needs all three).
for program in "$app"/Contents/MacOS/*; do
    details=$(codesign --display --verbose=2 "$program" 2>&1)
    name=$(basename "$program")
    case "$details" in
        *"(runtime)"* | *",runtime)"* | *"runtime,"*) ;;
        *)
            echo "error: $name lacks the hardened runtime" >&2
            exit 1
            ;;
    esac
    case "$details" in
        *"Timestamp="*) ;;
        *)
            echo "error: $name has no secure timestamp" >&2
            exit 1
            ;;
    esac
    case "$details" in
        *"TeamIdentifier=not set"* | *"Signature=adhoc"*)
            echo "error: $name isn't signed with the Developer ID" >&2
            exit 1
            ;;
    esac
    echo "$name: signed, hardened runtime, timestamped"
done
echo "the package is signed and notarized"
