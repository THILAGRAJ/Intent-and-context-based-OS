#!/bin/sh
# Runs inside an Alpine container (started by build.sh): fills /out/root with the kernel,
# drivers, firmware and tools for $ARCH, packs it as an initramfs, then makes the
# bootable output for $FORMAT. Package scripts from the repositories are never run.
set -eu
apk add --no-cache -q cpio gzip kmod mtools dosfstools sfdisk e2fsprogs grub grub-efi >/dev/null
root=/out/root
mirror=https://dl-cdn.alpinelinux.org/alpine
repos="-X $mirror/v$ALPINE/main -X $mirror/v$ALPINE/community"
mkdir -p /tmp/keys
cp /usr/share/apk/keys/"$ARCH"/*.pub /tmp/keys/
if [ -n "${PMOS:-}" ]; then
    repos="-X https://mirror.postmarketos.org/postmarketos/$PMOS $repos"
    # The postmarketOS signing key is committed in images/keys; apk checks every package
    # against it, so a changed key or mirror cannot slip packages in.
    cp /images/keys/*.pub /tmp/keys/
fi
# shellcheck disable=SC2086 # word splitting is wanted for the lists
apk add -q --root "$root" --arch "$ARCH" --initdb --no-scripts --no-cache \
    --keys-dir /tmp/keys $repos busybox kmod $KERNEL_PKG $PACKAGES

# Busybox tools are normally linked in by a package script; link the few Fabric uses.
for tool in bin/sh bin/mount bin/ls bin/cat bin/dmesg bin/ps bin/kill bin/sleep \
    sbin/ip sbin/udhcpc sbin/reboot sbin/poweroff; do
    [ -e "$root/$tool" ] || ln -s /bin/busybox "$root/$tool"
done
[ -e "$root/sbin/modprobe" ] || ln -s /bin/kmod "$root/sbin/modprobe"

# Driver index, normally built by a package script.
for kver in "$root"/lib/modules/*; do
    depmod -b "$root" "${kver##*/}"
done

# The kernel and boot files leave the initramfs; package bookkeeping is dropped.
mkdir -p /out/boot
mv "$root"/boot/* /out/boot/ 2>/dev/null || true
rm -rf "$root/boot" "$root/lib/apk" "$root/var/cache" "$root/etc/apk"
kernel=$(find /out/boot -maxdepth 1 -name 'vmlinuz*' | head -n 1)

# Phone firmware is too big for the boot partition: it goes to its own data partition,
# which fabric-init mounts at /data (firmware_class.path in the phone's CMDLINE).
if [ "$FORMAT" = android ]; then
    mkdir -p /out/data
    mv "$root/lib/firmware" /out/data/firmware
    mkfs.ext4 -q -L fabric-data -d /out/data /out/data.img \
        "$(( $(du -sm /out/data | cut -f1) + 64 ))M"
fi

(cd "$root" && find . | cpio -o -H newc -R 0:0 --quiet | gzip -9) >/out/initramfs.gz

fat_image() { # fat_image FILE MIB: an empty FAT file system
    mkfs.vfat -C "$1" $(($2 * 1024)) >/dev/null
}
size_mib() { du -sm "$@" | awk '{ s += $1 } END { print s + 64 }'; }

case "$FORMAT" in
kernel)
    cp "$kernel" /out/vmlinuz
    ;;
efi)
    cat >/tmp/grub.cfg <<CFG
search --no-floppy --file --set=root /fabric/vmlinuz
linux /fabric/vmlinuz $CMDLINE
initrd /fabric/initramfs.gz
boot
CFG
    grub-mkstandalone -O x86_64-efi -o /tmp/BOOTX64.EFI \
        --modules="part_gpt fat search linux gzio" "boot/grub/grub.cfg=/tmp/grub.cfg"
    mib=$(size_mib "$kernel" /out/initramfs.gz)
    fat_image /tmp/esp.img "$mib"
    mmd -i /tmp/esp.img ::/EFI ::/EFI/BOOT ::/fabric
    mcopy -i /tmp/esp.img /tmp/BOOTX64.EFI ::/EFI/BOOT/BOOTX64.EFI
    mcopy -i /tmp/esp.img "$kernel" ::/fabric/vmlinuz
    mcopy -i /tmp/esp.img /out/initramfs.gz ::/fabric/initramfs.gz
    truncate -s $((mib + 2))M /out/fabric.img
    printf 'label: gpt\nstart=2048, type=uefi\n' | sfdisk -q /out/fabric.img
    dd if=/tmp/esp.img of=/out/fabric.img bs=1M seek=1 conv=notrunc status=none
    ;;
rpi)
    cat >/out/boot/config.txt <<CFG
arm_64bit=1
kernel=${kernel##*/}
initramfs initramfs.gz followkernel
dtoverlay=vc4-kms-v3d
disable_overscan=1
CFG
    echo "$CMDLINE" >/out/boot/cmdline.txt
    cp /out/initramfs.gz /out/boot/
    mib=$(size_mib /out/boot)
    fat_image /tmp/boot.img "$mib"
    mcopy -s -i /tmp/boot.img /out/boot/* ::/
    truncate -s $((mib + 2))M /out/fabric.img
    printf 'label: dos\nstart=2048, type=c, bootable\n' | sfdisk -q /out/fabric.img
    dd if=/tmp/boot.img of=/out/fabric.img bs=1M seek=1 conv=notrunc status=none
    ;;
android)
    # Bootloaders of this era want a gzip kernel with the board's device tree after it.
    if [ "$(head -c 2 "$kernel" | od -An -tx1 | tr -d ' ')" = 1f8b ]; then
        cp "$kernel" /tmp/Image.gz
    else
        gzip -9 -c "$kernel" >/tmp/Image.gz
    fi
    for dtb in $DTBS; do
        name=${dtb##*/}
        name=${name%.dtb}
        cat /tmp/Image.gz "$(find /out/boot -name "${dtb##*/}" | head -n 1)" >"/out/kernel-${name##*-}"
    done
    ;;
*)
    echo "unknown FORMAT $FORMAT" >&2
    exit 1
    ;;
esac
rm -rf /out/boot /out/data
chown -R "$HOST_ID" /out
