# Try the Fabric phone app

Fabric runs on your Nokia 5.4 as an ordinary Android app. Android stays on the phone. You can try the app first in a pretend phone (an Android emulator) on your computer before putting it on the real one.

## The app itself

Download link (always the latest version): https://github.com/THILAGRAJ/Intent-and-context-based-OS/releases/download/phone-app/fabric.apk

Every time the code changes, GitHub builds the app, runs it in an Android 11 emulator, and checks that it connects to a Fabric hub. A copy is published only if that check passes. The release page also has `phone.png`, a picture of the app taken in the emulator during that check: https://github.com/THILAGRAJ/Intent-and-context-based-OS/releases/tag/phone-app

The app shows Fabric's screens only when it is connected to a hub, which is the computer that runs Fabric's brain. Without a hub, it shows an empty background and waits.

## Try it in an emulator on your computer

This works on a Mac or a Linux computer (not Windows yet; see the note at the end).

**1. Install Android Studio.** Download it from https://developer.android.com/studio and install it with its normal settings. It includes the Android emulator and a tool called `adb` that talks to it.

**2. Make a pretend phone.**
1. Open Android Studio and choose **More Actions → Virtual Device Manager**.
2. Click **Create device** and pick **Pixel 4**, which is close to the Nokia's screen.
3. For the system image, pick **R** (Android 11, API 30, x86_64, Google APIs), and download it if asked.
4. Finish, then press the play button. A phone appears on your screen.

**3. Let your terminal find `adb`.** Open the Terminal app and paste the line for your computer:

- On a Mac: `export PATH="$PATH:$HOME/Library/Android/sdk/platform-tools"`
- On Linux: `export PATH="$PATH:$HOME/Android/Sdk/platform-tools"`

Then run `adb devices`. It should list one `emulator-...` line.

**4. Install Rust**, which Fabric's hub is written in. Paste this into the same Terminal window and accept the defaults:

```sh
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
. "$HOME/.cargo/env"
```

**5. Get Fabric and the app, and start everything.** In the same Terminal window:

```sh
git clone https://github.com/THILAGRAJ/Intent-and-context-based-OS
cd Intent-and-context-based-OS
curl -fLo fabric.apk https://github.com/THILAGRAJ/Intent-and-context-based-OS/releases/download/phone-app/fabric.apk
FABRIC_APK=fabric.apk FABRIC_TEST_KEEP=1 demo/android/emulator-test.sh
```

The first run takes a few minutes while the hub is built. The script then does four things:
1. Starts a hub on your computer playing a recorded morning cab ride. Only the inputs are recorded; Fabric composes every screen live.
2. Installs the app on the pretend phone.
3. Pairs the phone with the hub, so the link between them is encrypted and only works between those two.
4. Waits until the hub says `device joined: phone`.

When you see `ok`, the app is showing Fabric on the pretend phone.

**6. Play with it.** Tap a task to make it the focus. Tap **Ask or say something** at the bottom, type "read my update" and press Enter. The screen changes over the next minutes as the recorded ride goes on. When you are done, press **Ctrl+C** in the Terminal window to stop the hub.

**Windows:** the hub does not run on Windows yet, and the usual workarounds (WSL) do not let the emulator reach it reliably. On a Windows computer, use the picture GitHub takes on every build (the `phone.png` link above), or try it on a Mac or Linux computer.

## On the real Nokia 5.4

1. Open the download link above on the phone. When Android asks, allow your browser to install unknown apps, then tap **Install**.
2. Open Fabric once.
3. The phone then needs its pairing and the hub's address. Today these are copied over from a computer with a USB cable (see [demo/README.md](../demo/README.md#run-it)). An easier way to pair, by typing a short code on the phone, is planned.
4. Until GitHub has a permanent signing key for the app, uninstall the old Fabric before installing a newer one.
