#!/bin/sh
# Build a Fabric device image. Run from anywhere, on an x86-64 Linux machine with Rust
# (rustup) and Docker:
#
#   images/build.sh qemu|laptop|hub|tv-pi5|oneplus6
#
# Optional settings, baked into the image's /etc/fabric/device.conf:
#   FABRIC_HUB=192.168.1.20:7879   where the hub is (device images)
#   FABRIC_WIFI_SSID=... FABRIC_WIFI_PSK=...
#
# Output goes to target/images/<target>/ (see images/README.md for what to do with it).
set -eu
target=${1:-}
here=$(cd "$(dirname "$0")" && pwd)
repo=$(dirname "$here")
if [ ! -f "$here/targets/$target.env" ]; then
    echo "usage: images/build.sh qemu|laptop|hub|tv-pi5|oneplus6" >&2
    exit 2
fi
set -a
. "$here/targets/$target.env"
set +a
out="$repo/target/images/$target"
rm -rf "$out"
mkdir -p "$out/root/usr/bin" "$out/root/etc/fabric" "$out/root/usr/share/fabric"

# 1. Fabric's own programs, as static binaries that need nothing else on the device.
triple="$ARCH-unknown-linux-musl"
rustup target add "$triple" >/dev/null
linker_var="CARGO_TARGET_$(echo "$triple" | tr 'a-z-' 'A-Z_')_LINKER"
env "$linker_var=rust-lld" cargo build --release --locked --target "$triple" \
    --manifest-path "$repo/Cargo.toml" -p fabric-init -p fabric-device -p fabric-demo-hub
bin="$repo/target/$triple/release"
cp "$bin/fabric-init" "$out/root/init"
cp "$bin/fabric-device" "$bin/fabric-demo-hub" "$out/root/usr/bin/"
cp "$here/files/udhcpc.script" "$out/root/usr/share/fabric/udhcpc.script"
chmod 0755 "$out/root/init" "$out/root/usr/share/fabric/udhcpc.script"

# 2. The settings file. Values are checked again by fabric-init when the device starts.
{
    cat "$here/targets/$target.conf"
    [ -n "${FABRIC_HUB:-}" ] && echo "hub = $FABRIC_HUB"
    [ -n "${FABRIC_WIFI_SSID:-}" ] && echo "wifi_ssid = $FABRIC_WIFI_SSID"
    [ -n "${FABRIC_WIFI_PSK:-}" ] && echo "wifi_psk = $FABRIC_WIFI_PSK"
    true
} >"$out/root/etc/fabric/device.conf"

# 3. Kernel, drivers, firmware and a few small tools, from Alpine Linux (and
#    postmarketOS for the phone), assembled inside a throwaway container.
docker run --rm -v "$out:/out" -v "$here:/images:ro" \
    -e ARCH -e ALPINE -e KERNEL_PKG -e PACKAGES -e PMOS -e FORMAT -e CMDLINE -e DTBS \
    -e HOST_ID="$(id -u):$(id -g)" \
    "alpine:$ALPINE" sh /images/pack.sh

# 4. Phones want an Android boot image; Fabric writes that itself.
if [ "$FORMAT" = android ]; then
    cargo build --release --locked --manifest-path "$repo/Cargo.toml" -p fabric-bootimg
    for k in "$out"/kernel-*; do
        name=${k##*/kernel-}
        "$repo/target/release/fabric-bootimg" "$k" "$out/initramfs.gz" "$CMDLINE" \
            "$out/boot-$name.img"
        size=$(wc -c <"$out/boot-$name.img")
        # The OnePlus 6/6T boot partition holds 64 MiB.
        if [ "$size" -gt 67108864 ]; then
            echo "boot-$name.img is $size bytes, too big for the boot partition" >&2
            exit 1
        fi
    done
fi
echo "Fabric $target image: $out"
ls -l "$out"
