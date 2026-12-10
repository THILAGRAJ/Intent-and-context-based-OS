# Architecture and code map

## Decisions (read the ADRs in [docs/adr/](../adr/))

| ADR | Decision |
| --- | --- |
| [0001](../adr/0001-kernel-agnostic-platform-layer.md) | Linux now, kernel-agnostic: all OS access through platform traits; only `platform-linux` touches Linux |
| [0002](../adr/0002-generative-screen-composition.md) | Not a card UI. A composer generates whole screens per moment across the person's devices |
| [0003](../adr/0003-first-principles-specs.md) | First principles, own specs (FE, FIT, FH, FWP, FD, FDM, FSF, FCP, FAM, FAD, FSP, FIP, FMI, FUF); only audited crypto primitives; existing services only through edge adapters |
| [0004](../adr/0004-languages.md) | Rust everywhere; Zig for second spec implementations; thin Kotlin/Swift shells only; Python offline only; browser is a logic-free simulator |
| [0005](../adr/0005-ai-development-model.md) | Built, tested, deployed and monitored by AI; independent review gates; person reviews at checkpoints |
| [0006](../adr/0006-hosted-models-via-ollama.md) | No local models; Ollama-hosted over HTTPS; Health never sent to a model, Finance withheld, Personal minimised |
| [0007](../adr/0007-app-descriptions-not-a-screen-language.md) | No screen language ("Weft" dropped). Apps are described as data (FAD); AI composes; fixed Rust rules validate and gate |

The full roadmap is in [docs/PLAN.md](../PLAN.md): Stage 0 (demo, done) then phases P0-P9 (foundations, encoding/identity/handshake, wire and discovery, data and sync, capabilities and the Fabric VM, app descriptions and composer, surface protocol and presenters, Companion, anticipation and scheduler, preview release).

## How a moment flows

1. Inputs reach the **hub**: app data (live apps or recorded `.events`), time, place, touches from devices.
2. `moment.rs` keeps every live task. `space.rs` gives each a share of the screen by urgency, deadline, touch and done-ness (max 4 on a phone). `calm.rs` keeps layout steady (hysteresis, focus lock); `gate.rs` holds interruptions for a natural break.
3. `scene.rs` decides each shown activity's part and pieces; `weave.rs` writes the linking lines from fixed rules; `compose.rs` is the deterministic rule-based composer; `ai.rs` optionally asks an Ollama model for an arrangement, which the validator gates.
4. The hub sends a small screen description over the encrypted **link** (`link`, `secure`) to each device.
5. The **device** core (`device`, and `android` on the phone) paints it with the shared **renderer** (`render`): `scene.rs` draws one scene, `shape.rs` divides the screen into flowing shapes whose areas match importance, `scene/fit.rs` fits each activity's pieces into its shape, `image.rs` draws app pictures (QOI). Weak devices drop glow and blur while things move.
6. Touches and typed asks go back to the hub. Actions go through `actions.rs`: Confirm for Money/messages/deletes, a Timeline with Undo.

## Crates in `demo/` (one Cargo workspace)

| Crate | Role |
| --- | --- |
| `hub` (`fabric-demo-hub`) | The brain: Moment, space, calm, gate, scene, weave, compose, AI, actions, pairing, replay, snapshot. `apps/` = app descriptions (FAD) and the old D7 services; `live/` = the real-apps engine: `described.rs` (any web API from a data file), `mcp.rs` (MCP client), `td.rs` (Telegram TDLib via dlopen). App files: `hub/apps/*.json`. Recorded scenes: `hub/scenes/*.events` (cab-ride, morning, evening) |
| `render` | Shared software painter with embedded Inter font; draws phone, tablet, laptop, TV and watch |
| `device` | Device core and the Linux device program (DRM/KMS panel or browser simulator) |
| `android` | Nokia app: NativeActivity shell, JNI bridge for calendar/alarms (`tools.rs`), in-Fabric video player; `build-apk.sh` builds without Gradle |
| `link` | Framed messages hub ↔ devices |
| `secure` | Keys, Noise IK handshake, SPAKE2 code pairing, `fabric-keys` tool |
| `platform-linux` | The only crate that talks to Linux (DRM/KMS, evdev) |
| `init` | Init for the Fabric device images |

Other folders: `images/` (device image recipes, pinned keys), `testing/live-emulator/` (live phone), `testing/codespace/` (retired), `docs/design/media/` (design doc pictures), `docs/design/videos/` (the five reference videos).

Secrets at runtime are sealed in the hub's vault; a sign-in typed on a device is sealed before it leaves the device; the AI never sees keys.
