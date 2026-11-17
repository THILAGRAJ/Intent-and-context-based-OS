# Fabric build plan: implementation, testing, deployment

_As of 2026-11-17. Source design: [design/fabric-design.md](design/fabric-design.md)._

We build the first roadmap stage from the design doc, the **Software preview**, in nine phases (P0 to P8) over about 28 weeks. Each phase ships as its own pull request (or a few) with tests. At the end, a developer or home-lab user can install Fabric Core on a mini PC, pair a phone or laptop browser, see an adaptive Canvas, and ask the Companion to do things through checked capabilities.

- **Starting point:** the repository held only a README and the Apache-2.0 licence, so everything is new code.
- **Stack, as the design doc says:** Rust (tokio) for Fabric Core, Protocol Buffers over QUIC, Noise XX pairing, CRDT sync with BLAKE3 blobs and SQLite, WebAssembly components for apps, Weft for screens.
- **Kernel: Linux now, replaceable later.** Every OS call goes through a platform abstraction layer (Rust traits) with a Linux implementation first; no Linux-specific code outside it, and apps stay WebAssembly against Fabric APIs. Any kernel port must pass a conformance suite. See [ADR 0001](adr/0001-kernel-agnostic-platform-layer.md).
- **Screens are generated, not cards.** Fabric composes each whole screen on the fly from what the person is doing, their context and what they will likely need next. Weft parts are building blocks for that composer, never fixed cards or app-drawn layouts. See [ADR 0002](adr/0002-generative-screen-composition.md) and the five concept scenes in [design/scenes.md](design/scenes.md).
- **One recommended change:** the first Presenter is a web presenter in TypeScript (the doc's "any browser, universal fallback"), so every device works from P4. The native Rust + wgpu Presenter follows after the preview.
- **Out of this plan:** paid features, own hardware, thin OS images, firmware and legacy app streaming (listed below so nothing is lost).

## Scope: now vs later

| Design doc component | In the preview (P0 to P8) | Later stage |
| --- | --- | --- |
| Platform abstraction layer | Traits for process and sandbox, storage, network, devices and input, display and audio, power, keystore and crypto, clock, update; Linux implementation; conformance suite | Other kernel ports, Fabric microkernel (research track) |
| Trust and identity, Transport | Device keys, QR pairing (Noise XX), QUIC links, mDNS discovery, `Hello` handshake | BLE and UWB discovery, Flick, tunnel home |
| Vault and Sync engine | CRDT documents, BLAKE3 blobs, SQLite index, data classes | Partial replication across many nodes, encrypted cloud backup |
| Weft, Screen composer (the doc's Surface engine) | Weft building blocks (typed parts, actions, reshape rules, tags), Lenses, Spaces; Moment model; rule-based anticipation; composer that generates a full screen per moment and device; Surface trees and patches with cause | Language server, Companion-written Lenses, learned layout models |
| Context and anticipation | Simulated signals in P3; habits and calendar prediction with pre-fetch in P7 | Real phone sensors, wellbeing signals (opt-in) |
| Presenter and Shell | Web presenter: Canvas (Core, Orbit, Horizon), Ask, Moments, depth style | Native Rust + wgpu presenter, Android and iOS shells, watch and glasses |
| Capability registry, Runtime host | Manifests checked against JSON Schema, Wasm components in wasmtime | Developer store, signed publishing |
| Companion | Text Asks; Understand, Plan, Check, Run, Show, Remember; OpenAI-compatible AI endpoint on the hub | Local speech, camera input, on-phone small model |
| Placement scheduler, Context engine | Cost function, data-class filters, Spaces from simulated signals | Edge and cloud placement, real phone sensors |
| Timeline | Every action logged, undo handles | Phone mirror |
| Update service | Signed releases, container and binary installs | A/B OS image with automatic rollback |
| Federation, legacy apps, thin OS, firmware, hardware | Not in the preview | Paid software, Own hardware, Thin devices stages |

## Implementation plan

Each phase ends with something runnable, and each later phase builds only on merged earlier ones. Paths follow the monorepo layout in section 10.18 of the design doc.

| Phase | Weeks | What gets built | Done when |
| --- | --- | --- | --- |
| **P0 Foundations** | 0–2 | Monorepo skeleton (`spec/`, `core/`, `weft/`, `presenter/`, `tools/`, `docs/adr/`), Rust workspace, GitHub Actions CI (fmt, clippy, tests, audit), first ADRs; `core/platform` traits, `core/platform-linux`, `tools/conformance` skeleton, and a CI check that bans kernel-specific code outside platform crates | CI green; `cargo run -p fabric-hub` prints its version; conformance suite passes on Linux; a deliberate `libc` call in a core crate fails CI |
| **P1 Trust and Transport** | 2–5 | Device identity keys and certificates, QR pairing with Noise XX, QUIC with mutual TLS and separate streams, mDNS discovery, `Hello` handshake, hub tables `people` and `nodes` | Two fake devices pair with a hub, exchange `Hello`, and survive a network drop |
| **P2 Vault and Sync** | 5–8 | Automerge CRDT documents, BLAKE3 content-addressed blobs, SQLite `vault_index`, data classes (Health, Finance, Personal, Work), slice grants | Two nodes edit offline and merge with no conflicts; a duplicate file is stored once |
| **P3 Weft and Screen composer** | 8–13 | Weft parser, checker and formatter for building blocks (typed parts with data, actions, reshape rules, tags), Lenses and Spaces; manifest JSON Schema. **Moment model:** every live task with its intent, deadline, data class, last touch and cause. **Context model** from simulated signals (place, time, motion, connected devices, calendar). **Anticipator interface** with a first rule-based version (deadlines, calendar, next step of an active Thread) returning predicted next needs with confidence. **Composer:** scores each task for relevance now and soon, picks exactly one leading task, places and sizes the rest by depth, light and countdown, and generates a full `SurfaceTree` for the device's size, inputs and Lens. **Device ensemble:** composes all of the person's active devices together and assigns each task to the best one (TV plus watch, laptop plus phone). **Break-point Gate:** holds non-urgent items until a natural break (step done, lap break, meeting end). **Entity links** between tasks that mention the same thing. Emits `Patch` messages tagged with their cause (touch, voice, time, place) | All five concept scenes in `docs/design/scenes.md` (cab ride, office, evening at home, gaming, airport) are reproduced from scripted data on both of their devices: for example the same four cab-ride tasks give a different full screen at minutes 14, 11, 8 and arrival, and the homework question waits until the simmer step settles. The same Ask gives different screens for different contexts and predicted next steps, and on watch vs phone vs TV. Exactly one task leads, deadlines always show a bar, nothing disappears, fixed parts and confirmations survive every composition and Lens |
| **P4 Web presenter and Shell** | 13–17 | Browser presenter that draws composed screens with no boxes: depth, ambient light colour per task, countdown bars and watch-rim arcs; transitions that soften the screen into blur tinted with the incoming task's light and sharpen on the new composition, with a ripple from the cause; item-by-item flowing motion for smaller changes; audio focus (duck music, read aloud); several browser windows acting as the devices of one ensemble (phone, watch, TV, laptop); Ask always one tap away; the Gate sorting alerts into Now, Soon, Later; offline last-screen cache | Each concept scene plays live across two browser windows (for example TV and watch) and side-by-side review against the concept videos signs it off; motion starts from its cause; stale data is marked when the hub is gone |
| **P5 Capabilities, Runtime host, Timeline** | 17–20 | Capability registry, wasmtime component host, two sample apps (notes, mock ride service), consent tokens, Timeline with undo handles, tables `capabilities` and `timeline` | A sample app's action runs sandboxed and the Timeline shows it with a working undo |
| **P6 Companion and AI endpoint** | 20–24 | OpenAI-compatible endpoint on the hub over Ollama / llama.cpp; pipeline Understand → Plan (typed capability graph) → Check (deterministic policy code) → Run → Show → Remember; confirmation screens; **screen wording** written by the Companion for each moment (personal comparisons, speaking order, summaries such as "11 more summarised", suggested replies) with deterministic fallbacks | "Book a ride to the office" produces a plan, Check asks for confirmation before cost; the model alone can never spend or send; generated wording never changes a price, fixed part or confirmation |
| **P7 Anticipation, Scheduler, Spaces** | 24–26 | Placement scheduler with data-class filters and the cost formula from 10.11, priority classes, `jobs` table; learned anticipation from Timeline habits and calendar feeding the composer: pre-loading Drive before an 8:40 departure, sending the deck to the room screen on arrival, downloading documents before a flight, fitting content to the time left; Space rules (Home, Work, Drive, Focus) with one-tap undo banners | A Health-tagged job is never placed off the hub; connecting "Car-BT" switches to Drive within 2 s; on recorded day traces the anticipator's top prediction is right often enough to pre-compose the next screen |
| **P8 Preview release** | 26–28 | Installer and container image, signed releases, update check, developer docs and app template, onboarding by conversation (first version) | A new user installs on a mini PC in under 15 minutes from the docs and pairs a phone browser |

**Gates you can try yourself:** devices pair (week 5) · live generated screens in a browser (week 17) · installable preview, protocol v1 (week 28).

Durations assume one developer working with Claude. With more people, P3 to P5 can run in parallel and the preview lands around week 20.

**Later research track (outside this plan):** a capability-based Fabric microkernel in Rust for our own devices, and legacy app compatibility on non-Linux kernels (Windows apps via Wine or Proton, Android apps via containers, streaming from the hub as the universal fallback). See ADR 0001.

After P8, the next plan covers the Paid software stage: remote access tunnel, encrypted backup, legacy app streaming, admin UI and the Android shell.

## Testing plan

Every pull request must pass the CI gates below before merge, and every phase adds tests for its own "done when" line. The safety rules (fixed parts, confirmations, data classes) get their own tests because a bug there breaks the product's promise.

| Layer | What it checks | Tools | Runs |
| --- | --- | --- | --- |
| Unit tests | Each crate's logic | `cargo test` | Every PR |
| Property tests | CRDT merges converge in any order; a `Patch` applied to an old tree equals the new tree | `proptest` | Every PR |
| Composition scenario tests | The five concept scenes in `docs/design/scenes.md` scripted as timed context, task and prediction events; each moment checked on every device in the scene for the expected leader, what is held at the Gate, which device shows what, and snapshotted per device | `insta` plus a scenario runner in `tools/scenarios` | Every PR |
| Composer invariant tests | For random tasks, contexts, predictions, device ensembles and Lenses: exactly one leader per device, every task placed on some device, non-urgent items never shown before a break point, nothing dropped, every deadline has a bar, fixed parts and confirmations present, layout fits the screen, same input gives the same screen | `proptest` | Every PR |
| Concept-video review | Keyframes of each scripted scene beside the matching moments of the concept videos, reviewed by a person (not a pixel match) | Scenario runner exports a side-by-side page | End of P4 and before release |
| Anticipation evals | Recorded and synthetic day traces; top prediction accuracy and how often pre-composed screens were used | `tools/evals` | Nightly from P7 |
| Fuzzing | Weft parser, protobuf decoding, pairing messages never crash | `cargo-fuzz` | Nightly, 30 min |
| Protocol compatibility | `.proto` changes never break older nodes | `buf breaking` | PRs touching `spec/` |
| Multi-node simulation | Hub plus fake phone, laptop and car nodes on a simulated network with drops and delays | `tools/fakes` harness | Every PR |
| Platform conformance | Every PAL implementation meets the trait contracts; a whole node on the port pairs, syncs, renders and runs a Wasm app; sandboxed apps cannot reach ungranted files, sockets or devices | `tools/conformance` | Every PR (Linux); required for any new kernel port |
| Kernel-independence check | No `libc`, `nix`, `rustix`, `/proc`, `/sys` or `cfg(target_os)` outside platform crates | `cargo-deny` bans plus a lint script | Every PR |
| Policy tests | Money, messages, deletions and new-party sharing always need confirmation; Health never leaves the hub; fixed parts cannot be hidden | Table-driven Rust tests | Every PR |
| Companion evals | 100+ written Asks scored for correct plans; zero unchecked actions allowed | `tools/evals` with a local model | Nightly and before release |
| Browser end-to-end | Pairing, live re-composition across several browser windows, focus-pull transitions and motion from the cause, Ask, confirmation screens, offline stale view | Playwright plus screenshot comparison | PRs touching `presenter/` |
| Performance | Version 1 targets from section 9.9 | `criterion` benches, load tests | Nightly, with trend |
| Security | Vulnerable crates, licence rules, secret scanning, threat-model review per phase | `cargo-audit`, `cargo-deny`, GitHub secret scanning | Every PR; review at phase end |

Performance targets checked from P6 onward (section 9.9):

- Ask to first response at home: under 1 second for simple requests.
- Space switch on arrival: under 2 seconds.
- Surface patch from hub to browser on the home network: under 300 ms.
- Re-composing a screen after a context change: under 100 ms on the hub (proposed target, not in the design doc).
- 10 to 15 connected devices per hub without slowing interactive jobs.

## Deployment plan

The preview ships as software people install on hardware they already own ("software first"). Nothing runs in a hosted cloud for the preview, so there is no server to operate yet.

| Environment | What runs there | Who uses it |
| --- | --- | --- |
| Local dev | `docker compose up`: one hub, fake devices, a browser presenter | Developers |
| CI | Every test layer above, on GitHub Actions (Linux x86_64 and ARM64) | Every pull request |
| Test kit | Mini PC hub, an Android phone browser, a laptop browser (section 10.19, preview subset) | End-of-phase demos |
| Nightly channel | Builds from `main` every night | Early testers |
| Preview channel | Tagged releases after each phase from P5 on | Developers and home-lab users |

Release flow:

1. Merge to `main` only through a pull request with green CI.
2. Tag `vX.Y.Z`; a release workflow cross-compiles the hub for x86_64 and ARM64 Linux and builds the web presenter.
3. Artifacts are signed (Sigstore), then published as a GitHub Release and a container image on GitHub Container Registry.
4. Installed hubs check the release feed, verify the signature, and keep the previous version so one command rolls back.
5. Release notes list protocol and Weft versions; a hub refuses a node whose protocol version it cannot speak, and says so.

Install paths for the preview: container image (`docker run`), a static binary with a systemd unit, and a one-line install script. The read-only OS image with A/B updates (section 10.1) comes in the Own hardware stage. No telemetry unless the person switches it on.

## Decisions needed

- [x] Kernel: Linux first, kernel-agnostic through a platform layer (decided 2026-11-17, ADR 0001).
- [ ] Approve the plan and start P0. _Recommended: yes._
- [ ] First Presenter: web (TypeScript) or native Rust + wgpu? _Recommended: web first; native after the preview._
- [ ] Local AI runtime for the Companion. _Recommended: Ollama for the preview, behind one Rust interface so llama.cpp or vLLM can swap in._
- [ ] Test hub hardware: which mini PC or desktop, and does it have a GPU? This sets model size for P6.
- [ ] Code at the repository root or under `fabric/`. _Recommended: repository root, with the folder names from section 10.18._
