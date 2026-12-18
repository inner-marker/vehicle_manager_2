#!/usr/bin/env sh
# The Linux packages' smoke test (plan §Linux desktop packaging, phaseplan-6.md 10c): installs a
# .deb or .rpm on a current system (run as root, in a fresh container), checks the server program
# and the place data are where the app looks, and starts the app on a virtual display. It passes
# if the app is still running 15 seconds later.
#
#   scripts/desktop/smoke-linux.sh <package.deb|package.rpm>
set -eu

package="$1"
case "$package" in
    *.deb)
        apt-get update
        DEBIAN_FRONTEND=noninteractive apt-get install -y "./$package" xvfb
        ;;
    *.rpm)
        dnf install -y "./$package" xorg-x11-server-Xvfb
        ;;
    *)
        echo "usage: $0 <package.deb|package.rpm>" >&2
        exit 2
        ;;
esac

# Each check says what it found, so a failed run shows which one it was.
ls -l /usr/bin/vehiclemanager /usr/bin/vehiclemanager-server /usr/lib/Vehiclemanager/ || true
for program in /usr/bin/vehiclemanager /usr/bin/vehiclemanager-server; do
    if [ ! -x "$program" ]; then
        echo "error: $program is missing or can't be run" >&2
        exit 1
    fi
done
if ! ls /usr/lib/Vehiclemanager/geodata-*.gpkg >/dev/null 2>&1; then
    echo "error: no place data in /usr/lib/Vehiclemanager/" >&2
    exit 1
fi

Xvfb :99 &
export DISPLAY=:99
sleep 2
set +e
timeout 15 vehiclemanager
code=$?
set -e
if [ "$code" -ne 124 ]; then
    echo "error: the app stopped within 15 seconds (exit $code)" >&2
    exit 1
fi
echo "the app installed and kept running"
