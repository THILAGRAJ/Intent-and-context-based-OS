#!/bin/sh
# Build the Fabric Android app (arm64) without Gradle: the NDK links the Rust core, aapt2
# packs the manifest, apksigner signs it. Needs ANDROID_HOME (SDK with build-tools and a
# platform) and ANDROID_NDK_HOME (or ANDROID_NDK_LATEST_HOME, as on GitHub runners).
# Output: target/android/fabric.apk
#
# Each kind of build installs as its own app, so a newer one never replaces another:
# FABRIC_APK_ID (default dev.fabric.phone.latest, the latest test build) and FABRIC_APK_LABEL
# (its name on the phone). Stage 1 was published as dev.fabric.phone and stays installed.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../.." && pwd)
sdk=${ANDROID_HOME:-${ANDROID_SDK_ROOT:?set ANDROID_HOME}}
ndk=${ANDROID_NDK_HOME:-${ANDROID_NDK_LATEST_HOME:?set ANDROID_NDK_HOME}}
api=26
tools=$(ls -d "$sdk"/build-tools/* | sort -V | tail -1)
jar=$(ls -d "$sdk"/platforms/android-* | sort -V | tail -1)/android.jar
clang=$ndk/toolchains/llvm/prebuilt/linux-x86_64/bin
export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER="$clang/aarch64-linux-android$api-clang"
export CARGO_TARGET_X86_64_LINUX_ANDROID_LINKER="$clang/x86_64-linux-android$api-clang"
out=$root/target/android
id=${FABRIC_APK_ID:-dev.fabric.phone.latest}
label=${FABRIC_APK_LABEL:-Fabric latest}
rm -rf "$out"
# arm64 for phones; x86_64 so the app also runs in an Android emulator on a PC.
for pair in aarch64-linux-android:arm64-v8a x86_64-linux-android:x86_64; do
    target=${pair%%:*} abi=${pair#*:}
    cargo build --release -p fabric-android --target "$target" --manifest-path "$root/Cargo.toml"
    mkdir -p "$out/apk/lib/$abi"
    cp "$root/target/$target/release/libfabric_android.so" "$out/apk/lib/$abi/"
done
case $id in *[!a-z0-9._]*) echo "bad app id $id" >&2; exit 1 ;; esac
sed -e "s/package=\"dev\.fabric\.phone\"/package=\"$id\"/" \
    -e "s/android:label=\"Fabric\"/android:label=\"$(printf '%s' "$label" | tr -cd 'A-Za-z0-9 ._-')\"/" \
    "$here/AndroidManifest.xml" >"$out/AndroidManifest.xml"
grep -q "package=\"$id\"" "$out/AndroidManifest.xml"
"$tools/aapt2" link -o "$out/unsigned.apk" -I "$jar" --manifest "$out/AndroidManifest.xml" \
    --min-sdk-version "$api" --target-sdk-version 34
(cd "$out/apk" && zip -q -r "$out/unsigned.apk" lib)
"$tools/zipalign" -p -f 4 "$out/unsigned.apk" "$out/aligned.apk"

# A signing key kept outside the repo, so updates install over the previous build.
# FABRIC_APK_PASS is its password (in CI, from repository secrets).
ks=${FABRIC_APK_KEYSTORE:-$HOME/.android/fabric.keystore}
pass=${FABRIC_APK_PASS:-android}
if [ ! -f "$ks" ]; then
    mkdir -p "$(dirname "$ks")"
    keytool -genkeypair -keystore "$ks" -storepass "$pass" -keypass "$pass" -alias fabric \
        -keyalg RSA -keysize 2048 -validity 10000 -dname CN=Fabric
fi
FABRIC_APK_PASS=$pass "$tools/apksigner" sign --ks "$ks" --ks-pass env:FABRIC_APK_PASS \
    --out "$out/fabric.apk" "$out/aligned.apk"
echo "$id" >"$out/id"
echo "built $out/fabric.apk ($id, $label)"
