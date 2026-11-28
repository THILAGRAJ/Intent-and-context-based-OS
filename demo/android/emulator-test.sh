#!/bin/sh
# Check the phone app end to end on a running Android emulator (or a phone on USB): start a
# hub on this machine playing the recorded morning, install the app, pair it by typing a
# one-time code, and wait until the hub says the phone joined. Then watches the reel (the
# shoe in it joins the video's scene), buys the shoe from there, asks for the standup
# update, and watches the scene rearrange itself as the ride nears the drop-off and ends,
# and the club feed that waited takes its place. Saves a screenshot to
# target/emulator/phone.png.
# Needs adb, and the app: FABRIC_APK, or target/android/fabric.apk (demo/android/build-apk.sh).
# FABRIC_TEST_KEEP=1 keeps the hub running afterwards, to try the app by hand.
set -eu
root=$(cd "$(dirname "$0")/../.." && pwd)
work=$root/target/emulator
rm -rf "$work" && mkdir -p "$work"
cargo build -q -p fabric-demo-hub -p fabric-secure --manifest-path "$root/Cargo.toml"
bin=$root/target/debug
"$bin/fabric-keys" hub "$work/keys" >/dev/null

# The emulator reaches this machine at 10.0.2.2. (A real phone needs this machine's
# address on the Wi-Fi instead: set FABRIC_TEST_HUB.) The pairing port is 7878.
FABRIC_KEYS=$work/keys FABRIC_LINK_ADDR=0.0.0.0:7879 FABRIC_SCENE=morning FABRIC_OFFLINE=1 \
    "$bin/fabric-demo-hub" >"$work/hub.log" 2>&1 &
hub=$!
trap 'kill $hub 2>/dev/null || true' EXIT

adb install -r "${FABRIC_APK:-$root/target/android/fabric.apk}"
# The app id the build was made with (build-apk.sh), else the latest test build's.
id=${FABRIC_APK_ID:-$(cat "$root/target/android/id" 2>/dev/null || echo dev.fabric.phone.latest)}
# The person would allow these on Android's own prompt; the test allows them up front.
for p in READ_CALENDAR ACCESS_FINE_LOCATION ACCESS_COARSE_LOCATION; do
    adb shell pm grant $id android.permission.$p
done
adb shell am start -W -n $id/android.app.NativeActivity
sleep 5 # the pairing prompt
# Pair the way a person does: the hub shows a one-time code, which is typed on the phone
# after the hub's address (the emulator cannot see the hub's discovery broadcast).
pair() {
    code=$("$bin/fabric-keys" invite "$work/keys" phone | awk '{print $NF}')
    adb shell input text "${FABRIC_TEST_HUB:-10.0.2.2}%s$code"
    adb shell input keyevent 66
}
pair
files=/sdcard/Android/data/$id/files

i=0
until grep -q "device joined: phone" "$work/hub.log"; do
    # Typed keys can get lost on a busy emulator: a person would just try again.
    if [ "$i" = 15 ] && ! grep -q "device paired: phone" "$work/hub.log"; then
        echo "not paired yet; typing a new code"
        # Clear anything left in the field from the first try.
        adb shell input keyevent $(printf '67 %.0s' $(seq 30))
        pair
    fi
    if [ "$i" = 30 ] && ! grep -q "device paired: phone" "$work/hub.log"; then
        echo "the phone did not pair by code"
        cat "$work/hub.log"
        adb logcat -d -s fabric
        exit 1
    fi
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

# Use the app like a person, for the recording: each tap goes to where the app says that
# thing is on screen now, so it follows whatever layout Fabric composed.
# Only the latest set of targets: older ones may have left the screen.
targets() {
    adb logcat -d -s fabric | awk '/targets now:/ { n = 0 } { l[n++] = $0 } END { for (i = 0; i < n; i++) print l[i] }'
}
# Fabric must stay on screen: a tap that lands on Android's own buttons would leave it.
on_screen() {
    if ! adb shell dumpsys window | grep mCurrentFocus | grep -q "$id"; then
        echo "Fabric is no longer on screen ($1)"
        adb shell dumpsys window | grep mCurrentFocus || true
        exit 1
    fi
}
# Wait up to $2 seconds until something is (or with $3 = gone, is no longer) on screen.
until_shown() {
    for _ in $(seq "$2"); do
        on_screen "waiting for $1"
        if targets | grep -q " target $1 "; then
            [ "${3:-}" = gone ] || return 0
        elif [ "${3:-}" = gone ]; then
            return 0
        fi
        sleep 1
    done
    echo "the screen did not change as expected: $1 ${3:-shown}"
    adb logcat -d -s fabric
    exit 1
}
tap() {
    at=$(targets | grep " target $1 " | tail -n 1 | awk '{print $(NF-2), $(NF-1)}')
    if [ -z "$at" ]; then
        echo "nothing to tap for $1 on the screen"
        adb logcat -d -s fabric
        exit 1
    fi
    echo "tap $1 at $at"
    adb shell input tap $at
    sleep 1
    on_screen "after tapping $1"
}
# The activity holding the most of the screen: the one that leads.
leader() {
    targets | awk '/ target touch:/ { if ($NF > best) { best = $NF; id = $(NF - 3) } } END { print id }'
}
tap touch:reel # watch the reel: it takes the scene, and the shoe in it joins
sleep 5
# A small activity the person touches leads at once.
if [ "$(leader)" != touch:reel ]; then
    echo "touching the reel did not bring it forward: $(leader) leads"
    adb logcat -d -s fabric
    exit 1
fi
tap act:shoe:Buy # buy the shoe from the video: Fabric asks first, showing the price
sleep 5
tap act:confirm:Confirm
sleep 6
if targets | grep -q " target act:confirm:"; then
    echo "the purchase was not confirmed: the question is still on screen"
    exit 1
fi
sleep 4
tap ask # ask Fabric for the standup update
sleep 2
adb shell input text "read%smy%supdate"
adb shell input keyevent 66
sleep 8
# Fabric rearranges the screen on its own: the ride grows as the drop-off nears, then
# steps aside when it ends (about two minutes into the scene). The club feed arrives
# while the phone is full and too small a share to say anything, so it waits, counted,
# and takes the room the ride leaves.
until_shown touch:ride 150 gone
until_shown touch:feed 30
adb logcat -d -s fabric
# The phone answered the hub's calls on its own calendar and alarms (offline, they are the
# only live apps). Only the status is logged, never what the calendar holds.
for tool in calendar.today alarm.next; do
    if ! grep -q "phone tool $tool: 200" "$work/hub.log"; then
        echo "the phone did not answer $tool"
        grep "phone tool" "$work/hub.log" || true
        exit 1
    fi
done
# The app must still be running, and no keys may sit in the shared folder.
adb shell pidof "$id"
if adb shell ls "$files/keys" >/dev/null 2>&1; then
    echo "keys were left in the shared folder"
    exit 1
fi
echo "ok: screenshot in $work/phone.png"
if [ "${FABRIC_TEST_KEEP:-}" = 1 ]; then
    echo "The hub keeps running: try the app now. Press Ctrl+C here to stop."
    wait "$hub"
fi
