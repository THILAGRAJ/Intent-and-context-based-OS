#!/bin/sh
# Testing only. Run by the try-phone-live workflow on a GitHub computer: starts a hub playing
# the recorded morning, the latest Fabric app (release phone-app) on an Android 11
# emulator paired with it, and shows the phone's screen as a web page (noVNC) behind a
# password, reachable through a free Cloudflare link. Everything keeps running after this
# script ends; the workflow's next step keeps the computer up until the time runs out.
# Needs: /dev/kvm, the password in $RUNNER_TEMP/password, and $ANDROID_HOME (GitHub's
# ubuntu computers have the Android SDK installed).
set -eu
root=$(cd "$(dirname "$0")/../.." && pwd)
work=$root/target/live
rm -rf "$work" && mkdir -p "$work"
sdk=$ANDROID_HOME
# One place for the pretend phone, for both the tool that makes it and the emulator.
export ANDROID_AVD_HOME="$work/avd"
mkdir -p "$ANDROID_AVD_HOME"
export PATH="$sdk/platform-tools:$sdk/emulator:$sdk/cmdline-tools/latest/bin:$PATH"
# Run a program in the background, detached from this step, its output in $work/$1.log.
bg() {
    name=$1
    shift
    setsid nohup "$@" >"$work/$name.log" 2>&1 </dev/null &
}

echo "::group::Tools"
# Never wait on a question or on another installer; give up on a stuck download and retry.
apt() {
    sudo DEBIAN_FRONTEND=noninteractive NEEDRESTART_MODE=a timeout 300 \
        apt-get -q -o DPkg::Lock::Timeout=120 "$@"
}
apt update || apt update
apt install -y --no-install-recommends xvfb x11vnc novnc websockify scrcpy ||
    apt install -y --no-install-recommends xvfb x11vnc novnc websockify scrcpy
curl -fsSLo "$work/cloudflared" \
    https://github.com/cloudflare/cloudflared/releases/latest/download/cloudflared-linux-amd64
chmod +x "$work/cloudflared"
yes | sdkmanager --licenses >/dev/null || true
sdkmanager --install emulator platform-tools "system-images;android-30;google_apis;x86_64" >/dev/null
echo no | avdmanager create avd -f -n fabric -d pixel_4 -k "system-images;android-30;google_apis;x86_64"
emulator -list-avds | grep -qx fabric || { echo "::error::Could not make the pretend phone"; exit 1; }
echo "::endgroup::"

# Start the phone booting while the hub builds.
bg emulator emulator -avd fabric -no-window -no-audio -no-boot-anim -no-snapshot \
    -gpu swiftshader_indirect -camera-back none -camera-front none

echo "::group::Hub"
cargo build -q -p fabric-demo-hub -p fabric-secure --manifest-path "$root/Cargo.toml"
bin=$root/target/debug
"$bin/fabric-keys" hub "$work/keys" >/dev/null
bg hub env FABRIC_KEYS="$work/keys" FABRIC_LINK_ADDR=0.0.0.0:7879 FABRIC_SCENE=morning \
    FABRIC_OFFLINE=1 "$bin/fabric-demo-hub"
echo "::endgroup::"

echo "::group::Phone"
if ! timeout 300 adb wait-for-device; then
    echo "::error::The pretend phone did not start"
    emulator -accel-check || true
    cat "$work/emulator.log"
    exit 1
fi
i=0
until [ "$(adb shell getprop sys.boot_completed 2>/dev/null | tr -d '\r')" = 1 ]; do
    i=$((i + 1))
    if [ "$i" -gt 150 ]; then
        echo "::error::The pretend phone did not start"
        tail -n 50 "$work/emulator.log"
        exit 1
    fi
    sleep 2
done
curl -fsSLo "$work/fabric.apk" \
    https://github.com/THILAGRAJ/Intent-and-context-based-OS/releases/download/phone-app/fabric.apk
adb install -r "$work/fabric.apk"
# The latest build installs as its own app; older ones as dev.fabric.phone.
id=dev.fabric.phone.latest
adb shell pm path "$id" 2>/dev/null | grep -q package: || id=dev.fabric.phone
# The person would allow these on Android's own prompt; allow them up front.
for p in READ_CALENDAR ACCESS_FINE_LOCATION ACCESS_COARSE_LOCATION; do
    adb shell pm grant "$id" android.permission.$p || true
done
adb shell am start -W -n "$id/android.app.NativeActivity" >/dev/null
sleep 5
# Pair the way a person does: the hub's address (10.0.2.2 is this computer as the emulator
# sees it), then a one-time code. Typed keys can get lost on a busy emulator: retry.
joined=
for _ in 1 2 3; do
    code=$("$bin/fabric-keys" invite "$work/keys" phone | awk '{print $NF}')
    adb shell input text "10.0.2.2%s$code" && adb shell input keyevent 66
    sleep 15
    if grep -q "device joined: phone" "$work/hub.log"; then joined=1 && break; fi
    adb shell input keyevent $(printf '67 %.0s' $(seq 30)) # clear the field, try again
done
if [ -z "$joined" ]; then
    echo "::error::The phone did not connect to the hub"
    cat "$work/hub.log"
    exit 1
fi
echo "::endgroup::"

echo "::group::Screen in the browser"
# A screen as tall as the phone's (Pixel 4, at half size), the phone's picture on it
# (scrcpy also turns mouse clicks and keys into touches and typing), shared as a web page.
export DISPLAY=:99
bg xvfb Xvfb :99 -screen 0 540x1140x24
sleep 2
bg scrcpy scrcpy --max-size 1140 --window-borderless --window-x 0 --window-y 0 \
    --window-width 540 --window-height 1140 --render-driver=software
mkdir -p "$work/vnc"
x11vnc -storepasswd "$(cat "$RUNNER_TEMP/password")" "$work/vnc/passwd" >/dev/null 2>&1
bg x11vnc x11vnc -display :99 -rfbauth "$work/vnc/passwd" -forever -shared -localhost -rfbport 5900
bg websockify websockify --web /usr/share/novnc 6080 localhost:5900
# A public link to the page. Cloudflare's free quick links are the first choice; they are
# sometimes refused when many are asked for at once (status 429), so wait and ask again,
# then fall back to localhost.run's free links (over ssh, no account either).
ssh_opts="-T -o StrictHostKeyChecking=accept-new -o ServerAliveInterval=30 -o ExitOnForwardFailure=yes"
url=
for try in 1 2 3 4; do
    pkill -f "cloudflared tunnel" || true
    pkill -f "localhost.run" || true
    if [ "$try" -le 3 ]; then
        echo "Asking Cloudflare for a link (try $try)"
        bg tunnel "$work/cloudflared" tunnel --no-autoupdate --url http://localhost:6080
        pattern='https://[a-z0-9-]*\.trycloudflare\.com'
    else
        echo "Asking localhost.run for a link"
        # shellcheck disable=SC2086
        bg tunnel ssh $ssh_opts -R 80:localhost:6080 nokey@localhost.run
        pattern='https://[a-z0-9-]*\.lhr\.life'
    fi
    for _ in $(seq 30); do
        url=$(grep -o "$pattern" "$work/tunnel.log" | head -n 1 || true)
        [ -n "$url" ] && break 2
        sleep 2
    done
    cat "$work/tunnel.log"
    sleep 20
done
if [ -z "$url" ]; then
    echo "::error::Could not get a public link; run the workflow again in a few minutes"
    exit 1
fi
# A new link works only once it has spread: check it from here, as a browser would.
page="$url/vnc.html?autoconnect=1&resize=scale"
ok=
for _ in $(seq 60); do
    if curl -fs -o /dev/null "$page"; then ok=1 && break; fi
    sleep 5
done
if [ -z "$ok" ]; then
    echo "::error::The link $url does not answer"
    exit 1
fi
pgrep -x scrcpy >/dev/null || { echo "::error::The phone's screen did not open"; cat "$work/scrcpy.log"; exit 1; }
echo "::endgroup::"
echo "$page" >"$work/link"
