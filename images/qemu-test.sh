#!/bin/sh
# Boot test: start the hub here, boot the qemu image (a virtual TV) and pass once its
# Fabric screen has joined the hub over the network. Needs images/build.sh qemu first.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
repo=$(dirname "$here")
out="$repo/target/images/qemu"
. "$here/targets/qemu.env"
cargo build --release --locked --manifest-path "$repo/Cargo.toml" -p fabric-demo-hub
FABRIC_KEYS="${FABRIC_KEYRING:-$repo/target/keyring}" FABRIC_OFFLINE=1 FABRIC_LINK_ADDR=0.0.0.0:7879 "$repo/target/release/fabric-demo-hub" >"$out/hub.log" 2>&1 &
hub=$!
accel=tcg
[ -w /dev/kvm ] && accel=kvm
qemu-system-x86_64 -accel "$accel" -m 1024 -nographic -no-reboot \
    -kernel "$out/vmlinuz" -initrd "$out/initramfs.gz" -append "$CMDLINE" \
    -device virtio-gpu-pci -device virtio-keyboard-pci -device virtio-tablet-pci \
    -nic user,model=virtio-net-pci >"$out/console.log" 2>&1 &
vm=$!
joined=no
for _ in $(seq 300); do
    if grep -q "device joined: tv" "$out/hub.log"; then
        joined=yes
        break
    fi
    sleep 1
done
kill "$vm" "$hub" 2>/dev/null || true
if [ "$joined" = yes ]; then
    echo "boot test passed: the TV image joined the hub"
else
    echo "boot test failed; last console lines:" >&2
    tail -n 80 "$out/console.log" >&2
    exit 1
fi
