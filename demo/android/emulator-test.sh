#!/bin/sh
# Check the phone app end to end on a running Android emulator (or a phone on USB): start a
# hub on this machine playing the recorded cab ride, install the app, pair it, and wait
# until the hub says the phone joined. Saves a screenshot to target/emulator/phone.png.
# Needs adb, and the app: FABRIC_APK, or target/android/fabric.apk (demo/android/build-apk.sh).
# FABRIC_TEST_KEEP=1 keeps the hub running afterwards, to try the app by hand.
set -eu
root=$(cd "$(dirname "$0")/../.." && pwd)
work=$root/target/emulator
rm -rf "$work" && mkdir -p "$work"
cargo build -q -p fabric-demo-hub -p fabric-secure --manifest-path "$root/Cargo.toml"
bin=$root/target/debug
"$bin/fabric-keys" hub "$work/keys" >/dev/null
"$bin/fabric-keys" pair "$work/keys" phone >/dev/null

# The emulator reaches this machine at 10.0.2.2. (A real phone needs this machine's
# address on the Wi-Fi instead: set FABRIC_TEST_HUB.)
FABRIC_KEYS=$work/keys FABRIC_LINK_ADDR=0.0.0.0:7879 FABRIC_SCENE=cab-ride FABRIC_OFFLINE=1 \
    "$bin/fabric-demo-hub" >"$work/hub.log" 2>&1 &
hub=$!
trap 'kill $hub 2>/dev/null || true' EXIT

adb install -r "${FABRIC_APK:-$root/target/android/fabric.apk}"
adb shell am start -W -n dev.fabric.phone/android.app.NativeActivity
files=/sdcard/Android/data/dev.fabric.phone/files
# Since Android 11 the adb shell may not write into another app's folder. Emulators let
# adb run as root, which can; on a phone without root this is skipped.
printf '%s\n' "${FABRIC_TEST_HUB:-10.0.2.2:7879}" >"$work/hub"
if adb root 2>/dev/null | grep -qv "cannot"; then
    sleep 2
    adb wait-for-device
    # As root, write below the storage layer and hand the files to the app's user.
    app=$(adb shell stat -c %u /data/data/dev.fabric.phone | tr -d '\r')
    lower=/data/media/0/Android/data/dev.fabric.phone/files
    adb shell mkdir -p "$lower"
    adb push "$work/hub" "$lower/hub"
    adb push "$work/keys/devices/phone" "$lower/keys"
    adb shell chown -R "$app:1078" "$lower"
else
    adb shell mkdir -p "$files"
    adb push "$work/hub" "$files/hub"
    adb push "$work/keys/devices/phone" "$files/keys"
fi

i=0
until grep -q "device joined: phone" "$work/hub.log"; do
    i=$((i + 1))
    if [ "$i" -gt 60 ]; then
        echo "the phone did not join the hub"
        cat "$work/hub.log"
        adb logcat -d -s fabric
        exit 1
    fi
    sleep 1
done
echo "the phone joined the hub"
sleep 8 # the first screens and their transition
adb exec-out screencap -p >"$work/phone.png"
adb logcat -d -s fabric
# The app must still be running, and the shared copy of the keys must be gone.
adb shell pidof dev.fabric.phone
if adb shell ls "$files/keys" >/dev/null 2>&1; then
    echo "the keys were not moved into the app's private folder"
    exit 1
fi
echo "ok: screenshot in $work/phone.png"
if [ "${FABRIC_TEST_KEEP:-}" = 1 ]; then
    echo "The hub keeps running: try the app now. Press Ctrl+C here to stop."
    wait "$hub"
fi
