# Fabric demo

The demo-first track from [PLAN.md](../docs/PLAN.md) (Stage 0). Every device runs Fabric itself; until the device images exist (D4, D5), a device runs on a development machine and shows its screen in a browser simulator. The simulator page only displays frames the Rust device drew and forwards touches and keys; it has no logic of its own.

## Crates

- `link`: the Fabric link, framed messages between the hub and devices.
- `hub`: the hub. It holds the Moment, composes a screen for every linked device, and applies inputs.
- `render`: the Rust software renderer. It is shared by every device and draws phone, tablet, laptop, TV and round watch screens, with the embedded Inter font (drawn at 1x to 3x so phone text is sharp). Phones and tablets lay out each task by its `form` (trip, product, media, agenda, audio, message). `cargo run -p fabric-render --example preview DIR` draws sample phone screens to PPM files.
- `platform-linux`: the only demo crate that talks to Linux directly (ADR 0001). It provides the DRM/KMS panel (one mapped dumb buffer) and evdev touch and keys.
- `secure`: the secure link. Pairing keys, the Noise IK handshake and encrypted records, built only on audited primitives; `fabric-keys` makes and pairs keys.
- `android`: the phone app for Android (the Nokia 5.4): a thin NativeActivity shell around the shared device core, with no Java or Kotlin. `build-apk.sh` builds it without Gradle.
- `device`: the device core and program. It links to the hub, draws, animates leader changes (blur and refocus) and touch ripples, and sends input back.

## Run it

```sh
# Once: a hub keyring and three paired devices.
cargo run -p fabric-secure --bin fabric-keys -- hub keys
for d in phone watch tv; do cargo run -p fabric-secure --bin fabric-keys -- pair keys $d; done

FABRIC_KEYS=keys FABRIC_SCENE=morning cargo run -p fabric-demo-hub
FABRIC_KEYS=keys/devices/phone FABRIC_KIND=phone FABRIC_SIM=127.0.0.1:7880 cargo run -p fabric-device
FABRIC_KEYS=keys/devices/watch FABRIC_KIND=watch FABRIC_SIM=127.0.0.1:7881 cargo run -p fabric-device
FABRIC_KEYS=keys/devices/tv    FABRIC_KIND=tv    FABRIC_SIM=127.0.0.1:7882 cargo run -p fabric-device
```

Open http://127.0.0.1:7880/ (and :7881, :7882). Tap an item to make it the focus, or type "read my update" and press Enter. The simulator only answers to its own address and localhost.

On a machine with a display and no desktop running (a laptop, a mini PC on a TV, later the phone image), the device draws on the panel itself:

```sh
FABRIC_DISPLAY=native FABRIC_KIND=laptop FABRIC_HUB=<hub-ip>:7879 fabric-device
```

It needs read and write access to `/dev/dri/card0` and read access to `/dev/input/event*`. These are root, or the `video` and `input` groups. The logical screen is scaled up evenly to the panel and centred.

On the phone (Android stays in place), install the app. To try it first in an Android emulator, follow [docs/try-the-phone-app.md](../docs/try-the-phone-app.md). Every change to master publishes it at https://github.com/THILAGRAJ/Intent-and-context-based-OS/releases/download/phone-app/fabric.apk: open that link on the phone, allow your browser to install unknown apps when Android asks, and tap Install. Or build it yourself. (Until the repository has its `FABRIC_APK_KEYSTORE` and `FABRIC_APK_KEYSTORE_PASS` secrets, each published build has its own signing key, so uninstall the old app before installing a newer one.) Then pair it with the hub by typing a one-time code:

```sh
demo/android/build-apk.sh            # needs ANDROID_HOME and ANDROID_NDK_HOME; CI builds it too
cargo run -p fabric-secure --bin fabric-keys -- invite keys phone   # prints a code, valid 5 minutes
```

Open Fabric on the phone, tap the bar at the bottom, type the code and press Enter. On the same Wi-Fi the phone finds the hub by itself (a broadcast on UDP port 7878); otherwise type the hub's address, a space, then the code. The code is used with SPAKE2 (ristretto255), so someone watching the network cannot test guesses offline, and each invite allows one attempt. Then both sides swap public keys over that channel, the phone keeps its secret key in its private folder, and it links to the hub (port 7879) and shows its screens full screen. Android's back button leaves it. The old way still works: push a pairing made by `fabric-keys pair` to `/sdcard/Android/data/<app id>/files/keys` (the app id is `dev.fabric.phone.latest` for the latest build) and the hub's address to `.../files/hub`. Fabric then moves the keys into its private folder and deletes the shared copy.

**Network safety:** every link is authenticated and encrypted (Noise IK, `Noise_IK_25519_ChaChaPoly_SHA256`). The hub answers only devices on its paired list, a device talks only to the hub whose key it was paired with, and every record is checked, so a tampered or replayed one ends the link. The handshake code is checked byte for byte against an independent Noise implementation in the tests. Keep `keys/` private.

## Done so far

- **D1, hub and simulated devices.**
- **D2, Moment model and composer:** a deterministic composer that gives every device exactly one leader and places every live task. Held items are counted, not shown, and inputs change the leader along with their cause.
- **D4, native display and touch:** a DRM/KMS panel and evdev input with no external crates. The screen is scaled to any panel, touches map back to logical pixels, and US keyboard text works. The device program builds for arm64 (the phone) in CI. The simulator is hardened against DNS rebinding.
- **D5, device images:** `fabric-init` (PID 1: mounts, finds drivers without udev, Wi-Fi, keeps Fabric running with backoff restarts) and image recipes for the OnePlus 6/6T, laptop, hub mini PC and Raspberry Pi 5 TV box, with Fabric's own Android boot image writer. CI builds every image and boots a virtual TV that must join a hub. See [images/README.md](../images/README.md) for flashing.
- **D6, screens and motion:** the leader sits forward on a frosted pane lit by its own task light; items further back are receding panes (narrower and dimmer with depth) with a dot of their task light; the laptop gets a wide layout. Countdown bars and rings tick every second on the device between hub updates, and items moving behind the leader cross-fade. The Gate lets held messages in at a natural break (no touch for 45 s, nothing falling due within a minute, and the current step over).
- **D7, app connections:** the hub feeds tasks from apps, each described by an app description (FAD) that a fixed validator checks first (an action's effect can only get stricter than its capability's; unknown effects always ask). Weather comes from Open-Meteo, the ride's drive time from OSRM and tonight's recipe from TheMealDB; the ride's driver and fare and the grocery delivery are mocks. Only coarse places (about 1 km) leave the hub, over HTTPS via curl. Settings: `FABRIC_FROM` and `FABRIC_TO` ("lat,lon"), `FABRIC_OFFLINE=1` to stay offline.
- **Secure link:** pairing keys (`fabric-keys`), the Noise IK handshake and encrypted records replace the plaintext link; image builds pair each device with the hub automatically.
- **D8, actions:** pressing an action sends `act:<task>:<action>`. Fixed rules decide: the task must really offer it, its effect comes from the validated app description (unknown counts as Unknown), and anything other than no effect asks first, only on the device where it was pressed, with the task's facts unchanged; the question expires after a minute. Everything that runs goes into the Timeline and can be undone for five minutes.
- **D9, context replay:** the hub starts empty and is fed only recorded inputs from `hub/scenes/*.events` (apps announcing, updating and ending tasks, activity, touches). There are no pre-built screens: the engine composes every screen live, and tests play each whole scene second by second across several devices and check that it stays sensible (one leader per device, interruptions wait for a break, a call breaks through everywhere, nothing goes missing, same inputs give the same screens). `FABRIC_SCENE` picks a scene for a demo (`cab-ride`, `evening` or `morning`); by default a hub replays nothing. D8 follow-ups: a yes counts only for the facts it showed, only the exact device that asked can answer, and a sent message or share offers no undo.
- **D3, device link and Rust renderer:** the Fabric link replaces the browser protocol. The renderer is Rust. Expired deadlines step aside, and a held Now-level task still breaks through.
- **Phone app on Android:** the Nokia 5.4 keeps Android, so the phone runs Fabric as an app: Android's NativeActivity gives the shared Rust core a window, touches and keys, and tapping Ask opens the on-screen keyboard. Each change to master publishes the APK as the `phone-app` release. The hub now replays a recorded scene only when `FABRIC_SCENE` asks, and a device removed from the paired list loses its live link within seconds.
- **D9b, one shared phone screen:** the hub gives every activity a share of the screen (`hub/src/space.rs`): weight from urgency and deadline, a boost for the leader, at most five on a phone, finished ones shrink for 15 s and then step aside, and hidden ones come back when their weight rises. The phone split its screen by those shares (small activities paired up side by side; this rectangle-splitting layout was later replaced by the shape engine), and each activity draws its own live view sized to its space: a map with the car for a trip, a play ring for media, the price and Buy for a product, posts for a feed, level bars for audio. When shares change, every surface glides to its new place over 0.7 s. `FABRIC_SCENE=morning` shows it: the feed arrives, the ride grows as the drop-off nears, then leaves.
- **D9c, the phone as one scene:** the screen is one picture, not boxes. The hub gives each activity its part (`hub/src/scene.rs`): the leader's visual fills the background, and the others float on it as a few lines, one line, a mark and a word, or a quiet line for music. What the leader features joins its view. Fabric writes lines linking them from fixed rules (`hub/src/weave.rs`), such as "The shoe in this video." and "Lowered while 10K pacing plays". Apps' pictures travel once per device as QOI images. A slow phone drops glow and blur by itself. `cargo run -p fabric-demo-hub -- snapshot morning DIR 0 25=touch:reel 30` draws what a phone shows at those seconds, with no device. See [phone-scene.md](../docs/design/phone-scene.md).
- **D10, AI composer (optional):** with `FABRIC_OLLAMA` set to a hosted Ollama address (https; plus `FABRIC_OLLAMA_MODEL` and, if needed, `FABRIC_OLLAMA_KEY`), the hub asks the model every 30 s which task should lead on each device. The model only sees task ids, titles, importance and timing, never prices, messages or plates, and its key goes to curl on stdin. Fixed rules keep only suggestions for linked devices and live tasks that fit, never a pending question; a Now-level task or anything the person touched in the last two minutes wins, and a suggestion expires after 90 s, leaving the rule-based composer in charge. Task titles come from apps and messages, so a title could try to steer the model; the fixed rules are what limit the harm, since the model can only pick a leader among tasks that are already allowed on that device.
