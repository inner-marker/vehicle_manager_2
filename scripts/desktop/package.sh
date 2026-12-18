#!/usr/bin/env sh
# Makes this computer's desktop package (phaseplan-6.md 10c, decision #097), as the Desktop
# packages workflow does on each system:
#
#   scripts/desktop/package.sh macos     a .dmg (Apple Silicon)
#   scripts/desktop/package.sh windows   an NSIS setup .exe
#   scripts/desktop/package.sh linux     a .deb (built on Ubuntu 22.04 in the workflow)
#   scripts/desktop/package.sh fedora    an .rpm (built on Fedora 45 in the workflow)
#
# The .rpm is built on Fedora itself: built on Ubuntu, it asked for libraries Fedora 45 no longer
# has (libxdo 3, which the Dioxus desktop library needs; Fedora 45 has only libxdo 4).
#
# Each holds the app, the server program for standalone mode (#094), and the place data. The
# place data is the file in $GEODATA_FILE, else the newest in .geodata/out
# (scripts/geodata/fetch.sh). Needs dx 0.7.10. The packages end in target/package/packages/,
# named with the version and the system.
#
# **Signing (macOS, phaseplan-6.md 10d):** dx signs and notarizes the package when these are set
# (docs/releasing.md says how to make them): APPLE_CERTIFICATE and APPLE_CERTIFICATE_PASSWORD
# (the Developer ID certificate), and APPLE_API_KEY, APPLE_API_ISSUER and APPLE_API_KEY_PATH (the
# App Store Connect key). Without them the package is unsigned. Never run dx here with
# `--verbose`: it would log its commands, which carry the certificate's password.
set -eu

# dx counts a variable that's set but empty as given, and fails on it; GitHub sets a secret that
# doesn't exist (a pull request, a run without the `release` environment) to empty.
for variable in APPLE_CERTIFICATE APPLE_CERTIFICATE_PASSWORD APPLE_API_KEY APPLE_API_ISSUER \
    APPLE_API_KEY_PATH; do
    eval "value=\${$variable:-}"
    [ -n "$value" ] || unset "$variable"
done
unset value

cd "$(dirname "$0")/../.."
root="$PWD"
platform="${1:-}"
stage="$root/target/package"
case "$platform" in
    macos | windows | linux | fedora) ;;
    *)
        echo "usage: $0 macos|windows|linux|fedora" >&2
        exit 2
        ;;
esac

rm -rf "$stage"
mkdir -p "$stage/out" "$stage/packages"

# 1. The server program: the same one the Docker image runs (`app` with the `server` feature).
# Copied at once: dx's own build below may use the same target folder.
cargo build -p app --no-default-features --features server --release --locked
suffix=""
[ "$platform" = windows ] && suffix=".exe"
cp "target/release/vehiclemanager$suffix" "$stage/vehiclemanager-server$suffix"
# On Linux it goes in as dx's `external_bin`, which dx finds by this computer's target triple
# (Dioxus.toml says why).
if [ "$platform" = linux ] || [ "$platform" = fedora ]; then
    triple=$(rustc -vV | sed -n 's/^host: //p')
    mv "$stage/vehiclemanager-server" "$stage/vehiclemanager-server-$triple"
fi

# 2. The place data, under a name `server::places` looks for (`geodata-*.gpkg`).
geodata="${GEODATA_FILE:-}"
if [ -z "$geodata" ]; then
    geodata=$(ls .geodata/out/geodata-*.gpkg 2>/dev/null | sort | tail -n 1 || true)
fi
if [ -z "$geodata" ] || [ ! -f "$geodata" ]; then
    echo "error: no place data; set GEODATA_FILE or run scripts/geodata/fetch.sh" >&2
    exit 1
fi
cp "$geodata" "$stage/geodata-bundled.gpkg"

version=$(scripts/release/workspace-version.sh)
name="vehicle-manager-$version"

# 3. The package, made by dx from crates/app (Dioxus.toml names the staged files).
cd crates/app
# Copies each made package of `pattern` to packages/ as `target_name`.
collect() {
    pattern="$1"
    target_name="$2"
    found=$(find "$stage/out" -name "$pattern" | head -n 1)
    if [ -z "$found" ]; then
        echo "error: dx made no $pattern" >&2
        exit 1
    fi
    cp "$found" "$stage/packages/$target_name"
}
case "$platform" in
    macos)
        dx bundle --macos --release --package-types dmg --out-dir "$stage/out"
        collect "*.dmg" "$name-macos-arm64.dmg"
        ;;
    windows)
        dx bundle --windows --release --package-types nsis --out-dir "$stage/out"
        collect "*.exe" "$name-windows-x64-setup.exe"
        ;;
    linux)
        dx bundle --linux --release --package-types deb --out-dir "$stage/out"
        collect "*.deb" "$name-linux-amd64.deb"
        ;;
    fedora)
        # The .rpm reads [bundle.deb]'s dependencies, so they're swapped for Fedora's names for
        # this run, and Dioxus.toml put back however it ends. Built on Fedora, the app uses the
        # same libraries these packages hold.
        cp Dioxus.toml "$stage/Dioxus.toml.saved"
        trap 'cp "$stage/Dioxus.toml.saved" Dioxus.toml' EXIT
        sed 's/^depends = .*/depends = ["webkit2gtk4.1", "gtk3", "openssl-libs", "libxdo"]/' \
            "$stage/Dioxus.toml.saved" > Dioxus.toml
        dx bundle --linux --release --package-types rpm --out-dir "$stage/out"
        collect "*.rpm" "$name-linux-x86_64.rpm"
        ;;
esac
ls -l "$stage/packages"
