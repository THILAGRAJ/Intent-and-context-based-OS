#!/bin/sh
# Build the Fabric Android app (arm64) without Gradle: the NDK links the Rust core, aapt2
# packs the manifest, apksigner signs it. Needs ANDROID_HOME (SDK with build-tools and a
# platform) and ANDROID_NDK_HOME (or ANDROID_NDK_LATEST_HOME, as on GitHub runners).
# Output: target/android/fabric.apk
set -eu
here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../.." && pwd)
sdk=${ANDROID_HOME:-${ANDROID_SDK_ROOT:?set ANDROID_HOME}}
ndk=${ANDROID_NDK_HOME:-${ANDROID_NDK_LATEST_HOME:?set ANDROID_NDK_HOME}}
api=26
tools=$(ls -d "$sdk"/build-tools/* | sort -V | tail -1)
jar=$(ls -d "$sdk"/platforms/android-* | sort -V | tail -1)/android.jar
export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER="$ndk/toolchains/llvm/prebuilt/linux-x86_64/bin/aarch64-linux-android$api-clang"
cargo build --release -p fabric-android --target aarch64-linux-android --manifest-path "$root/Cargo.toml"

out=$root/target/android
rm -rf "$out" && mkdir -p "$out/apk/lib/arm64-v8a"
cp "$root/target/aarch64-linux-android/release/libfabric_android.so" "$out/apk/lib/arm64-v8a/"
"$tools/aapt2" link -o "$out/unsigned.apk" -I "$jar" --manifest "$here/AndroidManifest.xml" \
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
echo "built $out/fabric.apk"
