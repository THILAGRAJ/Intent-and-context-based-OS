# Fabric device images (stage D5)

A Fabric device runs nothing but Fabric. Each image is a Linux kernel (ADR 0001: Linux for
now, replaceable later) plus a small initramfs that holds:

- `fabric-init`, the first and only long-running system program (`demo/init`). It mounts
  the basics, loads the drivers for the hardware it finds, joins Wi-Fi and keeps the
  Fabric screen (and, on the hub, the Fabric hub) running.
- `fabric-device`, which draws Fabric straight to the display (DRM/KMS) and reads touch
  and keys (evdev); `fabric-demo-hub` on the hub.
- Drivers and firmware for that machine, and a few small tools (busybox, wpa_supplicant).

There is no Android, no desktop, no browser and no login prompt or shell on the screen:
fabric-init starts no getty, and `fabric-device` takes each input device for itself
(EVIOCGRAB), so keys never reach a console.

| Target     | Hardware                         | Output                       |
|------------|----------------------------------|------------------------------|
| `oneplus6` | OnePlus 6 and 6T                 | `boot-enchilada.img` (6), `boot-fajita.img` (6T), `data.img` |
| `laptop`   | x86-64 laptop with UEFI          | `fabric.img` for a USB stick  |
| `hub`      | mini PC (the hub), wired network | `fabric.img` for a USB stick or its disk |
| `tv-pi5`   | Raspberry Pi 5 on the TV's HDMI  | `fabric.img` for a microSD card |
| `qemu`     | virtual TV, for the CI boot test | `vmlinuz`, `initramfs.gz`     |

## Building

On an x86-64 Linux machine with Rust (rustup) and Docker:

```sh
FABRIC_HUB=192.168.1.20:7879 FABRIC_WIFI_SSID=home FABRIC_WIFI_PSK=secret \
    images/build.sh oneplus6
```

`FABRIC_HUB` is the hub's address on your network (give the mini PC a fixed address in
your router). **An image built with `FABRIC_WIFI_PSK` holds the Wi-Fi password in plain
text** (in `/etc/fabric/device.conf`), so never share or upload a built image.

The phone image also uses packages from postmarketOS; their signing key is committed in
`images/keys/`, and apk refuses any package not signed by it.
CI builds every target on each pull request and boots the `qemu` image to check that its
screen joins a hub (`images/qemu-test.sh`).

### Pairing

Every device is paired with your hub before it can join: the link between them is
authenticated and encrypted (Noise IK over X25519 and ChaCha20-Poly1305), and the hub
answers only devices on its paired list. The first build makes the hub's keyring in
`target/keyring`; each device image is paired as it is built. **Build the hub image last**
(or again) so it knows every device, and keep `target/keyring` private and backed up: it
holds the keys, and losing it means re-flashing every device. The hub image holds the hub's secret key, so never share a built hub image either. Unpairing a device (removing its line from `target/keyring/paired` and rebuilding the hub image) takes effect the next time that device connects.

## Installing

**Warning.** These steps erase the device. Unlocking a phone's bootloader voids most
warranties and wipes the phone. Back up anything you need first.

### OnePlus 6 / 6T

1. Update the phone to the last official OxygenOS (Android 11) first: the newer firmware
   underneath is what the mainline kernel expects.
2. Enable developer options, then OEM unlocking and USB debugging.
3. Reboot to the bootloader (hold volume up and power) and run `fastboot oem unlock`.
4. Flash Fabric:

   ```sh
   fastboot flash userdata data.img
   fastboot flash boot boot-enchilada.img   # boot-fajita.img on a 6T
   fastboot reboot
   ```

The phone starts straight into Fabric. To go back, flash OxygenOS with the OnePlus MSM
download tool.

### Laptop and hub

Write `fabric.img` to a USB stick (`dd if=fabric.img of=/dev/sdX bs=4M`, or a tool such as
balenaEtcher). In the firmware settings turn Secure Boot off and boot from USB. For the hub,
write the image to its internal disk the same way once it works from USB.

### TV (Raspberry Pi 5)

Write `fabric.img` to a microSD card the same way, put it in the Pi and connect HDMI.

## What is not done yet

- Pairing happens when images are built; pairing a new device by showing a code on screen
  comes later.
- Images are not signed and there is no Secure Boot or over-the-air update yet.
- The phone image is built in CI but has not yet run on a real OnePlus 6; the first boot on
  real hardware may need driver fixes.
- Calls, mobile data and the camera are not set up.
- The watch (PineTime) gets its own firmware in D11.
