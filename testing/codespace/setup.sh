#!/bin/sh
# Testing only. Runs once when the Codespace is created: builds the hub, installs the
# Android emulator (only if this machine can run it) and downloads the latest phone app.
set -eu
[ -e /dev/kvm ] && sudo chmod 666 /dev/kvm
root=$(cd "$(dirname "$0")/../.." && pwd)
sudo apt-get update -q && sudo apt-get install -y -q nginx-light openjdk-17-jre-headless unzip
cargo build -q --release -p fabric-demo-hub -p fabric-secure -p fabric-device --manifest-path "$root/Cargo.toml"

if [ ! -w /dev/kvm ]; then
    echo "No hardware acceleration here: the phone will open as a browser screen instead."
    exit 0
fi
sdk=$HOME/android-sdk
mkdir -p "$sdk/cmdline-tools"
curl -fsSLo /tmp/tools.zip https://dl.google.com/android/repository/commandlinetools-linux-11076708_latest.zip
unzip -q -o /tmp/tools.zip -d "$sdk/cmdline-tools" && rm -rf "$sdk/cmdline-tools/latest"
mv "$sdk/cmdline-tools/cmdline-tools" "$sdk/cmdline-tools/latest" && rm /tmp/tools.zip
yes | "$sdk/cmdline-tools/latest/bin/sdkmanager" --licenses >/dev/null
"$sdk/cmdline-tools/latest/bin/sdkmanager" emulator platform-tools \
    "system-images;android-30;google_apis;x86_64" >/dev/null
# Android 11, like the Nokia 5.4, on a Pixel 4 sized screen.
echo no | "$sdk/cmdline-tools/latest/bin/avdmanager" create avd -f -n fabric -d pixel_4 \
    -k "system-images;android-30;google_apis;x86_64"
curl -fsSLo "$sdk/fabric.apk" \
    https://github.com/THILAGRAJ/Intent-and-context-based-OS/releases/download/phone-app/fabric.apk
