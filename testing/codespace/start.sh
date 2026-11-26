#!/bin/sh
# Testing only. Starts (or restarts, replaying the morning from the beginning) a hub and a
# phone paired with it. With hardware acceleration the phone is the real app in Android's
# emulator, shown on port 6080; otherwise it is Fabric's own browser screen on port 8080,
# drawn by the same device code the app uses.
set -eu
[ -e /dev/kvm ] && sudo chmod 666 /dev/kvm
root=$(cd "$(dirname "$0")/../.." && pwd)
# The fast (release) build: a slow debug build would make the phone drop its light and
# depth to keep up, which is not what Fabric looks like.
bin=$root/target/release
work=$root/target/codespace
# Always try the newest Fabric: fetch the latest code, then restart this script from the
# fetched copy (sh reads a script as it runs, so it must not carry on with a changed file).
if [ -z "${FABRIC_UPDATED:-}" ]; then
    git -C "$root" pull -q --ff-only || echo "Could not update Fabric; using the copy already here."
    FABRIC_UPDATED=1 exec "$0" "$@"
fi
cargo build -q --release -p fabric-demo-hub -p fabric-secure -p fabric-device --manifest-path "$root/Cargo.toml"
pkill -x fabric-demo-hub || true
pkill -x fabric-device || true
[ -f "$work/nginx.pid" ] && kill "$(cat "$work/nginx.pid")" 2>/dev/null || true
rm -rf "$work" && mkdir -p "$work"
"$bin/fabric-keys" hub "$work/keys" >/dev/null
FABRIC_KEYS=$work/keys FABRIC_LINK_ADDR=0.0.0.0:7879 FABRIC_SCENE=morning FABRIC_OFFLINE=1 \
    setsid "$bin/fabric-demo-hub" >"$work/hub.log" 2>&1 </dev/null &
sleep 1

if [ ! -w /dev/kvm ] || [ ! -f "$HOME/android-sdk/fabric.apk" ]; then
    "$bin/fabric-keys" pair "$work/keys" phone >/dev/null
    FABRIC_KEYS=$work/keys/devices/phone FABRIC_KIND=phone FABRIC_SIM=127.0.0.1:7880 \
        setsid "$bin/fabric-device" >"$work/phone.log" 2>&1 </dev/null &
    # The browser screen answers only to its own address, so a small local relay passes
    # the Codespace's forwarded web address on to it as that address.
    sed -e "s|WORK|$work|g" -e "s|CODESPACE|${CODESPACE_NAME:-none}|g" "$(dirname "$0")/nginx.conf" >"$work/nginx.conf"
    mkdir -p "$work/tmp"
    /usr/sbin/nginx -q -e "$work/nginx.log" -c "$work/nginx.conf" -p "$work"
    echo "Fabric is running. Open the PORTS tab and click the globe next to port 8080."
    exit 0
fi

sdk=$HOME/android-sdk
export PATH="$sdk/platform-tools:$sdk/emulator:$PATH"
if ! adb devices | grep -q emulator; then
    DISPLAY=:1 setsid emulator -avd fabric -no-audio -no-boot-anim -no-snapshot-save \
        >"$work/emulator.log" 2>&1 </dev/null &
fi
echo "Starting the pretend phone (about a minute)..."
adb wait-for-device
until [ "$(adb shell getprop sys.boot_completed | tr -d '\r')" = 1 ]; do sleep 2; done
curl -fsSLo "$sdk/fabric.apk" \
    https://github.com/THILAGRAJ/Intent-and-context-based-OS/releases/download/phone-app/fabric.apk ||
    echo "Could not fetch the newest app; using the one already here."
adb install -r "$sdk/fabric.apk" >/dev/null
# The latest build installs as its own app; older downloads are still dev.fabric.phone.
id=dev.fabric.phone.latest
adb shell pm path "$id" 2>/dev/null | grep -q package: || id=dev.fabric.phone
adb shell pm clear "$id" >/dev/null # forget the hub from any earlier start
adb shell am start -W -n "$id/android.app.NativeActivity" >/dev/null
sleep 5
# Pair the way a person does: the hub's address, then a one-time code (10.0.2.2 is this
# machine as the emulator sees it).
for _ in 1 2 3; do
    code=$("$bin/fabric-keys" invite "$work/keys" phone | awk '{print $NF}')
    adb shell input text "10.0.2.2%s$code" && adb shell input keyevent 66
    sleep 10
    if grep -q "device joined: phone" "$work/hub.log"; then
        echo "Fabric is running. Open the PORTS tab and click the globe next to port 6080."
        exit 0
    fi
    adb shell input keyevent $(printf '67 %.0s' $(seq 30)) # clear the field, try again
done
echo "The phone did not connect. Run testing/codespace/start.sh to try again."
exit 1
