#!/usr/bin/env sh
# Builds the server program for standalone mode in development (phaseplan-6.md 7c, #094):
# the desktop app starts it beside itself when "This computer only" is chosen.
#
#   scripts/desktop/standalone-server.sh            a debug build
#   scripts/desktop/standalone-server.sh --release  a release build
#
# It's the same program the Docker image runs (`app` with the `server` feature), copied to
# target/standalone/vehiclemanager-server (.exe on Windows). Then start the desktop app with
#
#   VEHICLEMANAGER_STANDALONE_SERVER="$PWD/target/standalone/vehiclemanager-server" \
#       dx serve --platform desktop
#
# from crates/app. Packages put it beside the app's own executable instead (milestone 10).
set -eu

cd "$(dirname "$0")/../.."
profile=debug
if [ "${1:-}" = "--release" ]; then
    profile=release
fi

if [ "$profile" = release ]; then
    cargo build -p app --no-default-features --features server --release
else
    cargo build -p app --no-default-features --features server
fi

suffix=""
case "$(uname -s)" in
    MINGW* | MSYS* | CYGWIN*) suffix=".exe" ;;
esac
mkdir -p target/standalone
cp "target/$profile/app$suffix" "target/standalone/vehiclemanager-server$suffix"
echo "server program: $PWD/target/standalone/vehiclemanager-server$suffix"
