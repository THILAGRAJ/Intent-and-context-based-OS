# Status, open work and next steps (as of 2026-12-10)

Master is at `3c98d5c` (PR #47). About 21,000 lines of Rust in `demo/`.

## Done

| Area | PRs | Notes |
| --- | --- | --- |
| Plan, design doc, ADRs 0001-0007 | #1 | [docs/PLAN.md](../PLAN.md), [docs/adr/](../adr/) |
| Demo stages D1-D10 | #2-#18 | Hub, Moment model and composer, link and Rust renderer, DRM/KMS + evdev, device images, screens and motion, app connections, actions with Confirm and Undo, scene replay from recorded inputs, AI composer (waits for an Ollama address) |
| Secure link and pairing | #12, #19 | Noise IK (X25519, ChaCha20-Poly1305, SHA-256); pairing by typed one-time code (SPAKE2, port 7878) |
| Android phone app | #15-#17, #23 | NativeActivity shell, APK built without Gradle, emulator test, typing |
| Phone screen rounds | #20-#26, #32-#35 | See [design-history.md](design-history.md). #33 shape engine, #34 light and depth, #35 closer to the videos = **Stage 1** |
| Codespace testing | #27, #29-#31, #44 | Retired: the person deleted the Codespace. Files remain in `testing/codespace/` and `.devcontainer/` (could be removed) |
| Stage 1 release + cleanup workflow | #36 | Release `stage-1` (3bd2949) kept forever; `cleanup.yml` hand-run |
| Real apps research | #37 | [docs/integrations/real-apps.md](../integrations/real-apps.md) |
| Live apps engine | #38-#43 | One engine reads apps as data files (`demo/hub/apps/*.json`), sealed sign-ins, phone calendar and alarms (JNI), OpenStreetMap places and routes, YouTube, Twitch, in-Fabric player, MCP client, Telegram via TDLib |
| Emulator test fix | #45 | Waits for the ride to end before the feed |
| Live phone in a browser | #46, #47 | `try-phone-live` workflow, with a `real_apps` option taking sign-ins only from GitHub secrets |

## Threads in the old project at handoff

All work threads were finished. Nothing was mid-PR.

- **Build final multitasking phone demo** (transcript 01): finished at Stage 1. The daily scheduled run ("Fabric daily mini-stage", 9:37 AM IST) was **paused** on 2026-11-24, waiting for the person's feedback on the demo. Its last plan: Confirm's Cancel never dropped, 44 px touch targets, Calm per device, Hello protocol version, find why emulator pairing retries.
- **Review each demo PR before merge** (02): the independent reviewer. Its open follow-ups are below.
- **Connect real apps to Fabric** (06): finished at #43. Remaining: Swiggy, libtdjson in the hub image, real TDLib check.
- **Set up free live emulator in browser** (09): finished at #47. One optional nit open.
- **Write full handoff into the repo**: this PR.

## Waiting on the person

- **Ollama** address and key as GitHub secrets `FABRIC_OLLAMA`, `FABRIC_OLLAMA_KEY` (optional `FABRIC_OLLAMA_MODEL`). Without them, typed requests are not understood and the AI composer stays off.
- **App sign-ins** as secrets: `FABRIC_SIGNIN_SPLITWISE`, `FABRIC_SIGNIN_YOUTUBE`, `FABRIC_SIGNIN_TWITCH` (Twitch: Client ID, a space, then Client Secret).
- **APK signing** secrets `FABRIC_APK_KEYSTORE` and `FABRIC_APK_KEYSTORE_PASS` are not set, so each build gets a one-off key and installing over an older "Fabric latest" needs an uninstall first.
- **Swiggy:** production MCP access is invite-only; the person must apply (Builders Club form: redirect URIs, static IPs, privacy declaration). OAuth 2.1 PKCE, India only.
- **Telegram:** the person must create their own `api_id` at my.telegram.org. Never bulk-send. App name can't say "Telegram" unless "Unofficial".
- **Hardware:** the person is getting a 16 GB mini PC for the hub; until then, simulated devices and the emulator.
- **Feedback on Stage 1 / latest build** before new visual work.

## Open review follow-ups (from the reviewer)

Screens and engine:
- Shape engine (#33): pieces still read as a top leader plus two columns in some moments; make shapes visibly distinct per app, curved borders, words follow both edges, vary the leader's spot, measure `share()` cost on a real phone, fill the leader's piece (empty room under Buy).
- Confirm's Cancel can be dropped when narrow (`actions()`); link touch targets about 43 px (want 44+); Calm's `last_activity` is shared across devices (should be per device).
- Keyboard covers the Ask row while typing; status bar and landscape insets.

Protocol and security:
- **Hello link protocol version handshake** is overdue (Item gained form, share, role, pieces, heat).
- Secure link minors: Noise fixed-key test vector, zeroize secrets, hub images.
- Sealed sign-in field must open Android's keyboard as password / no suggestions once there is a Kotlin or Java input path (#38).
- `set_alarm` should ask first (#39).
- Tell the person that location goes to OSM/OSRM public servers (first-run text) and attach a real-route render (#40).
- In-app video player: playback and look unverified on a real device (#43).
- Live phone: hide or relabel the "Sign in to …" spots when `FABRIC_SIGN_INS` is set (#47, optional).

Small: `mkfont.py` u8 asserts; APK +2.5 MB font; device-side image cache; sha256 pin for Android cmdline-tools in the old Codespace setup; Telegram needs `libtdjson` in the hub image and a test against real TDLib.

## Suggested next steps

1. Ask the person for feedback on the latest build (they can run `try-phone-live`, with `real_apps` if secrets are set).
2. Do the Hello version handshake and the Confirm/Cancel and touch-target fixes (small, safe, overdue).
3. Visual work only as structural engine changes, checked against the videos (see design-history.md).
4. Then the plan's phases P0-P9 ([PLAN.md](../PLAN.md)), in daily mini-stages of about 1000 lines.
