# Fabric build plan: implementation, testing, deployment

_As of 2026-11-17. Source design: [design/fabric-design.md](design/fabric-design.md). Concept scenes: [design/scenes.md](design/scenes.md)._

We build the design doc's first roadmap stage, the **Software preview**, from first principles. Fabric defines its own protocols, formats and models as open specs, the way MCP was designed, then implements them. The preview has ten phases (P0 to P9) over about 24 weeks. Fabric is built, tested, deployed and monitored by AI agents working in parallel workstreams, one per spec, with the person reviewing at checkpoints ([ADR 0005](adr/0005-ai-development-model.md)). Each phase ships as pull requests containing the spec, its reference implementation and its tests.

At the end, a developer or home-lab user installs Fabric on a mini PC, pairs phones, laptops, TVs and watches over Fabric's own protocol, sees screens generated for the moment across those devices, and asks the Companion to act through checked capabilities.

## Stage 0: demo first (current priority)

Before the deeper from-scratch work, Fabric is shown working end to end with existing services, generating its own screens from live context. The concept videos are references for the feel, not targets to copy. Work goes in daily stages of at most about 1000 lines of code (tests not counted), each one pull request that merges only after an independent AI review approves it.

**Real devices, not browser windows.** The phone is a Nokia 5.4. Its bootloader cannot be unlocked, so Android stays on it, and Fabric runs as a thin Android app (`demo/android`). Android's own NativeActivity hands Fabric a window and touches, and everything else is the same Rust device core and renderer the other devices run; there is no Java or Kotlin code. The laptop and TV have their original OS removed and run Fabric as the only program, drawing straight to the display through DRM/KMS and reading touch through evdev, with Linux access only inside the platform layer ([ADR 0001](adr/0001-kernel-agnostic-platform-layer.md)). A phone with Android wiped (the OnePlus 6/6T image in `images/`) stays possible later on unlockable hardware, because the core is shared. The hub runs the Fabric hub on Linux. Hub and phone talk over Fabric's own link protocol. The browser page from D1 and D2 stays only as a developer simulator that shows the Rust-rendered frames; it holds no logic of its own.

**Every device runs the same Fabric core.** The laptop, TV, watch and hub get a "Fabric image" (a minimal base plus Fabric as the only program); the phone gets the Fabric app on Android. All share one Rust renderer and the same secure link to the hub.

| Device | Suggested hardware | Fabric image | Known limits |
| --- | --- | --- | --- |
| Phone | Nokia 5.4 (the person's phone; bootloader locked) | The Fabric Android app: a NativeActivity shell around the shared Rust core, full screen, touch, secure link over Wi-Fi | Android stays underneath, so its notifications and system bars can still appear. Later, on an unlockable phone (OnePlus 6/6T), the wiped-phone image in `images/` |
| Laptop | Any x86 laptop | Same minimal Linux image as the hub, DRM/KMS display, keyboard and touchpad through evdev | Fingerprint readers and some Wi-Fi chips may need extra firmware |
| TV | Raspberry Pi 5 or a mini PC on HDMI; the TV is only a display | Same image; HDMI-CEC for the TV remote later | Hardware video decoding comes later |
| Watch | PineTime (nRF52, fully open) | Rust `no_std` Fabric firmware, linked to the phone or hub over Bluetooth LE; draws a reduced screen | Small screen and memory, so the hub sends a compact watch screen. An AsteroidOS-capable watch is a fallback. Not part of the demo (the person's call, 2026-11-19); the firmware comes in P6 |
| Hub | CPU-only mini PC | Minimal Linux plus the Fabric hub | None for the demo |

Existing services used: Open-Meteo (weather, free, no key), OSRM (route and ETA, free), TheMealDB (recipes, free), and mock ride and grocery-delivery services (no free real APIs exist).

| Stage | What you can see when it is done |
| --- | --- |
| D1 Hub and simulated devices (done) | A hub you start with one command; simulator windows join as devices and get live updates |
| D2 Moment model and composer (done) | The hub picks one leading task per device and pushes whole screens |
| D3 Device link and Rust renderer (done) | A `fabric-device` program connects to the hub over Fabric's own link and draws each screen with a Rust software renderer; the simulator only shows its frames. Review follow-ups (Origin check, expired deadlines step aside) |
| D4 Native display and touch (done) | The renderer draws through DRM/KMS and reads touch through evdev on any Linux machine with a display, so it is ready for the phone |
| D5 Device images (done, first real-phone boot pending) | Build recipes for the phone, laptop and TV images (one shared Linux base) that boot straight into Fabric and join the hub; watch firmware moved to P6 |
| D6 Screens and motion (done) | Screens have depth, task light, countdown bars and rings, blur-and-refocus transitions, watch and TV layouts, the Gate releasing at a natural break |
| D7 App connections (done) | Weather, route ETA and recipe data come from the real services; ride and groceries from mocks, each described by an app description |
| Secure link (done) | Devices are paired with the hub; every link is authenticated and encrypted (Noise IK over X25519, ChaCha20-Poly1305 and SHA-256) before any Fabric message crosses it |
| D8 Actions with confirmation (done) | Buy, tip, unlock and rebook go through the Check rules: money always asks first, every action lands in a Timeline with undo |
| D9 Context replay and scene checks (done) | Nothing about the screens is scripted or pre-built. A replay feeds the hub only recorded inputs (time, place, messages, app data, the person's touches), and Fabric's engine decides and composes every screen live, as it does on real devices. Tests check that the engine's decisions are sensible for the context: one clear leader per device, interruptions wait for a natural break, urgent things break through, nothing goes missing. Any engine gap the checks find is fixed in the engine, never by special-casing a scene |
| D9a Phone app on Android (done, first run on the Nokia pending) | The Nokia 5.4 cannot run a Fabric image, so the phone runs Fabric as a thin Android app around the shared device core: full-screen frames, touch, typing through the on-screen keyboard, and the secure link with pairing. Every change to master publishes the APK as a GitHub release |
| D9b One shared phone screen (done) | Not a list of notifications: the 4 to 6 activities running at once (a ride, a shop, a reel, a feed, music) each draw their own live view, and all of them are stitched into one screen. Moment to moment the hub decides which activities appear at all, which leads, and how much of the screen each one gets, from urgency, deadlines, what the person touched and what is finished. As a drop-off nears the ride grows and the rest shrink around it; a finished activity steps aside and the next one takes its space. Changes animate smoothly |
| D9c Phone as one scene (agreed, not started) | The D9b screen still read as a grid of boxes. Redraw it as one scene: the leading activity's visual fills the background, others float on it as text or small forms Fabric picks in the moment, with real images, glow and blur, and Fabric-written lines linking activities. See [phone-scene.md](design/phone-scene.md) |
| D10 AI composer (optional; done, waiting for the Ollama address) | With an Ollama endpoint set, the AI proposes arrangements; the validator gates them and the rule-based composer stays as fallback |

After the demo, the phases below (P0 to P9) follow, each split into mini-stages of the same size.

## Ground rules (decided)

- **First principles, specs first** ([ADR 0003](adr/0003-first-principles-specs.md)). Fabric owns its wire protocol, identity, sync, storage, capability protocol, app model, app description format and model interface. Every spec lives in `spec/` with examples, test vectors and a conformance suite, and changes through Fabric Enhancement Proposals (FEPs). Reuse and speed to market are not the goal.
- **No home-made cryptography.** Our handshake and identity protocols are our own designs, built only from audited primitives (X25519, Ed25519, ChaCha20-Poly1305, BLAKE3, HKDF), formally modelled and externally reviewed before release.
- **Compatibility only at the edges.** Adapters connect Fabric to existing apps and services (HTTP services, MCP servers, AI model APIs, Matter and Home Assistant, file shares, browsers, later Android and Windows apps). Nothing from them shapes the core.
- **Kernel-agnostic on Linux** ([ADR 0001](adr/0001-kernel-agnostic-platform-layer.md)). All OS access goes through Fabric's platform layer, with Linux first and a conformance suite for any other kernel.
- **Screens are generated, not cards** ([ADR 0002](adr/0002-generative-screen-composition.md)), and **apps describe facts, not screens** ([ADR 0007](adr/0007-app-descriptions-not-a-screen-language.md)): AI writes descriptions for existing apps and composes screens, while fixed Rust rules validate every description and screen and gate every action. A composer builds whole screens per moment across the person's devices, from what they are doing, their context and what they will likely need next.
- **Product first.** The design doc is AI-generated input, not a spec. Names, components and flows in it can be changed whenever the person's experience calls for it, and every phase ends in something a person can see or feel, not only an internal milestone.
- **Languages** ([ADR 0004](adr/0004-languages.md)): Rust for everything Fabric runs (core, VM, composer, renderer, model interface, future kernel and firmware); app descriptions as data checked by a fixed Rust validator (there is no screen language); later, our own app language with a Rust compiler; a Rust app SDK first; one native Rust renderer on every device (the browser is only a developer simulator with no logic); Kotlin and Swift only as thin Android and Apple shells; Python only for offline model research, never in the product; Zig for the second, independent implementation of each spec. Chosen for speed, small footprint, safety and long-term support; the comparison is in the ADR.

## How it is built: the AI development model

Decided in [ADR 0005](adr/0005-ai-development-model.md):

- **Parallel workstreams, one per spec.** After P0 and the encoding spec, identity and wire, data and sync, apps and VM, and the screen composer run side by side. A workstream builds only on other specs' merged text, never their unmerged code.
- **Gates for every change:** spec review by a separate AI reviewer (for spec changes) → strict CI as the source of truth → AI code review by an agent that did not write the change → extra AI security review for crypto, identity, the VM sandbox and the Check engine → merge. No agent skips a test, weakens a gate or merges its own unreviewed work.
- **The person reviews at checkpoints** (below), with a short demo note at each.
- **Staged deployment** (nightly → canary → preview) with automatic rollback, and an **AI monitoring and incident loop** that works only from opt-in health signals (never personal content): it pauses rollouts, rolls back, writes a reproducing test and opens a fix PR through the same gates.

## Fabric specs

| Spec | What it defines | Phase |
| --- | --- | --- |
| FE: Fabric Encoding | Schema language, binary and text encodings, versioning, code generator | P1 |
| FIT: Identity and Trust | People, devices, hubs, places; identity documents, delegation, revocation, pairing ceremony | P1 |
| FH: Fabric Handshake | Mutual authentication and key agreement from audited primitives | P1 |
| FWP: Wire Protocol | Framing, prioritised streams, reliability, congestion control, network migration, resumption | P2 |
| FD: Discovery | Finding and announcing nodes on local networks and nearby | P2 |
| FDM: Data Model and Sync | Typed living documents, Fabric's own conflict-free merge model, data classes, slices, sync protocol | P3 |
| FSF: Store Format | On-disk log, content-addressed objects, indexes, encryption at rest | P3 |
| FCP: Capability Protocol | Describing, discovering and invoking actions; streaming results; consent; confirmation; undo; idempotency | P4 |
| FAM: App Model | App package, permissions, app interface (ABI), the Fabric VM sandbox | P4 |
| FAD: App Description, and the Moment model | Structured facts each app states (data and data classes, importance, liveness, must-show items, actions and their effect classes; no layout, no code); the person's Lens and Space rules; tasks, context, predictions (ADR 0007) | P5 |
| FSP: Surface Protocol | Composed screens, patches, transitions, causes, device ensembles | P6 |
| FIP: Intent and Plan | Asks to intent graphs to checked plans; the Check policy language | P7 |
| FMI: Model Interface | How Fabric talks to any AI model: structured inputs and outputs, streaming, privacy class, cost | P7 |
| FUF: Update Format | Signed, staged updates of system and apps with rollback | P9 |

## Implementation plan

Each phase delivers its specs, a reference implementation in Rust, an independent second implementation of the spec in Zig (in `zig/`, to prove the spec is complete from its text alone), and the tests listed. Later phases build only on merged earlier ones.

| Phase | Weeks | What gets built | Done when |
| --- | --- | --- | --- |
| **P0 Foundations** | 0–2 | Monorepo (`spec/`, `core/`, `presenter/`, `adapters/`, `zig/`, `tools/`, `docs/adr/`); spec template and FEP process; CI with the dependency allow-list; platform layer traits plus the Linux implementation, including Fabric's own async executor; conformance suite skeleton | CI green; a forbidden dependency or a `libc` call in a core crate fails CI; the executor runs timers and sockets through the platform layer on Linux |
| **P1 Encoding, Identity, Handshake** | 2–6 (FE first, weeks 2–3) | FE spec, encoder, decoder and code generator; FIT spec with identity documents and the QR or tap pairing ceremony; FH spec with a formal model, built on audited primitives; key storage through the platform keystore | Two fake devices pair with a hub and agree keys; FE test vectors decode the same in Rust and in the second implementation; the handshake model proves mutual authentication and forward secrecy |
| **P2 Wire Protocol and Discovery** | 4–9 | FWP spec and implementation over UDP: streams with priorities (control, screen patches, media, data), reliability, congestion control, migration between Wi-Fi and mobile networks, resumption; FD spec and implementation | Devices find the hub without setup; a large file never delays a tap; a connection survives switching networks; FWP passes loss, reorder and delay simulation |
| **P3 Data Model, Store, Sync** | 4–10 | FDM spec: typed living documents and Fabric's own merge model; FSF store with content addressing and encryption at rest; sync protocol with slices; data classes (Health, Finance, Personal, Work) | Two nodes edit offline and converge in any order; a duplicate file is stored once; a Health slice can never be synced to a node not allowed for Health |
| **P4 Capabilities, App Model, Timeline** | 4–12 | FCP spec and runtime (describe, discover, invoke, stream, consent tokens, confirm, undo, idempotency); FAM spec, app package format and the Fabric VM (interpreter first) running apps in a sandbox; Timeline; two sample apps (notes, mock ride service); first edge adapters (HTTP service, MCP server) | A sample app runs in the Fabric VM and its action appears in the Timeline with a working undo; an MCP server's tools appear as Fabric capabilities through the adapter; an app cannot read data it was not granted |
| **P5 App descriptions and Screen composer** | 4–11 | FAD spec and its validator in the Check engine (fixed Rust rules: effect classes, must-show items, stricter-wins); AI description generator for existing apps from their APIs, notifications and screens (edge adapter); Moment model (live tasks, deadlines, causes, data classes); context model from simulated signals; rule-based anticipator; AI composer through FMI that arranges whole screens across the person's devices, a deterministic screen validator, and a rule-based composer as the always-available fallback; break-point Gate; entity links | All five concept scenes in `docs/design/scenes.md` are reproduced on both of their devices by the rule-based composer, and by the AI composer when a model is reachable; every AI proposal passes the validator or falls back; must-show items and confirmations survive every composition; an AI-generated description can never loosen a confirmation |
| **P6 Surface Protocol and device presenters** | 10–15 | FSP spec (composed screens, patches, transitions, causes, ensembles) replacing the demo link; the native Rust presenter in every device image (phone, laptop, TV) drawing composed screens with depth, task light, focus-pull transitions, ripples from the cause and audio focus; PineTime watch firmware; offline last-screen cache | Fabric composes sensible screens live across two real devices (for example TV and watch) from real context; stale data is clearly marked when the hub is gone |
| **P7 Companion** | 11–17 | FIP spec: Asks to intent graphs to plans; Check policy language and its deterministic engine; FMI spec with an Ollama adapter (hosted endpoint, configurable URL, key and models; no local models, ADR 0006); Check filters every model call by data class (Health never sent; Finance withheld or redacted by default; HTTPS required); Remember; screen wording written per moment with deterministic fallbacks | "Book a ride to the office" becomes a checked plan that asks before cost; the model alone can never spend, send or delete; no Health data ever reaches a model, Finance only minimised under the person's rules, model traffic is always encrypted, and every model call shows in the Timeline; generated wording never changes a price, fixed part or confirmation |
| **P8 Anticipation, Scheduler, Spaces** | 15–19 | Placement scheduler (data-class filters, cost rule from design doc 10.11, priority classes); learned anticipation from Timeline habits and calendar (pre-loading Drive, deck on the room screen, downloads before a flight, content fitted to time left); Spaces with one-tap undo | Health jobs never leave the hub; connecting "Car-BT" switches to Drive within 2 s; on recorded day traces the next screen is pre-composed often enough to be useful |
| **P9 Integration and preview release** | 19–24 | FUF spec and signed updates with rollback; installer; developer kit (FAD, FCP, FAM templates and a simulator); spec set frozen as v1; external security review of FH, FWP, FIT, FSF storage encryption and FUF update verification | A new user installs on a mini PC from the docs and pairs a phone; the security review has no open high-severity findings; all specs are published as v1 |

**Checkpoints you review:** devices pair over Fabric's own protocol (week 9) · an app runs in the Fabric VM (week 12) · live generated screens across devices (week 15) · installable preview with spec v1 (week 24).

Durations assume AI workstreams running in parallel (ADR 0005). P1's encoding spec (FE) is the one shared dependency, so P2 to P5 start once it is stable in week 4. The external human security review in P9 is the step most likely to move the date.

**Later research track (outside this plan):** a native Fabric renderer replacing the browser adapter; a capability-based Fabric microkernel for our own devices; legacy app compatibility (Android apps in containers, Windows apps through Wine or Proton, streaming from the hub as the universal fallback); training or hosting Fabric's own models.

## Testing plan

Every pull request passes the CI gates below before merge. Each spec carries its own conformance suite and test vectors, and every phase adds tests for its "done when" line.

| Layer | What it checks | Tools | Runs |
| --- | --- | --- | --- |
| Spec conformance | Each implementation passes its spec's suite and test vectors; the second implementation agrees with the reference on every vector | `tools/conformance`, per-spec vectors in `spec/` | Every PR |
| Unit and property tests | Crate logic; merges converge in any order; a patch applied to an old screen equals the new one; encode then decode is lossless | `cargo test`, property tests | Every PR |
| Fuzzing | Every parser and decoder (FE, FH, FWP, FDM, FAD, app packages) never crashes or over-reads | `cargo-fuzz` | Nightly, 30 min each |
| Formal models | FH and FIT properties (mutual authentication, secrecy, forward secrecy, revocation); FUF update verification | Tamarin or ProVerif models in `spec/` | On every change to those specs |
| Network simulation | FWP and sync under loss, reordering, delay, network switches, many nodes | `tools/netsim` | Every PR touching `core/` |
| Platform conformance | Platform layer contracts; a whole node on a port pairs, syncs, renders and runs an app; sandboxed apps cannot reach ungranted resources | `tools/conformance` | Every PR (Linux); required for any kernel port |
| Dependency and kernel checks | Only allow-listed dependencies in `core/`; no kernel-specific code outside platform crates | `cargo xtask check` | Every PR |
| Policy tests | Money, messages, deletes and new-party sharing always need confirmation; Health never leaves the hub, including in model calls; every FMI call path is filtered by data class; the API key and non-public data are never sent over plain HTTP; fixed parts cannot be hidden | Table-driven tests | Every PR |
| Composition scenario tests | Recorded context and events (no scripted screens) replayed into the engine; each moment checked on every device for a sensible leader, Gate holds and device assignment | `tools/scenarios` | Every PR |
| Composer and validator invariants | For random tasks, contexts, predictions, ensembles and Lenses: the rule-based composer always passes the validator (one leader per device, every task placed, nothing shown before its break point, deadlines shown, must-show items present) and gives the same screen for the same input; the validator rejects every mutated screen that breaks a rule; random AI-style descriptions never loosen an effect class | Property tests | Every PR |
| Screen review | Screens the engine generated from replayed context, reviewed by a person for whether they make sense | Review page from `tools/scenarios` | End of P6 and before release |
| Companion and anticipation evals | 100+ Asks scored for correct plans with zero unchecked actions; prediction accuracy on day traces | `tools/evals` | Nightly from P7 and P8 |
| Device end-to-end | Pairing, live re-composition across devices, transitions, Ask, confirmation, offline view, using the real device program with simulated displays | Rust test harness | PRs touching the presenter or device crates |
| Security | Threat-model review per phase; secret scanning; external review before release | Reviews, GitHub secret scanning | Every PR; each phase end; P9 |

Performance targets (design doc 9.9), measured but not optimised before P9: Ask to first response under 1 s at home (a goal only, since model calls go over the network to Ollama, ADR 0006); Space switch under 2 s; screen patch hub to device under 300 ms; 10 to 15 devices per hub.

## Deployment plan

The preview ships as software people install on hardware they already own. Nothing runs in a hosted cloud for the preview.

| Environment | What runs there | Who uses it |
| --- | --- | --- |
| Local dev | One command starts a hub and device programs with simulated displays (a browser page that only shows their frames) | Developers |
| CI | All test layers on GitHub Actions, Linux x86_64 and ARM64 | Every pull request |
| Simulated devices | Until real hardware is chosen, every device is simulated: a hub process plus simulated phones, watches, TVs and laptops, each shown in a browser window | All demos so far |
| Test kit | CPU-only mini PC hub, the Nokia 5.4 phone running the Fabric Android app, an x86 laptop, a Raspberry Pi 5 or mini PC driving the TV, and a PineTime watch; all but the phone have their original OS removed and run their Fabric image | End-of-phase demos |
| Nightly channel | Builds from `main`, developer-only, marked "unreviewed cryptography" until the P9 external review | Developers |
| Canary channel | From P9: a few opted-in hubs get each release first; it holds until health checks pass | Testers who opt in |
| Preview channel | From P9, after the external security review and canary | Developers and home-lab users |

Release flow:

1. Merge to `main` only through a pull request with green CI.
2. Tag `vX.Y.Z`; the release workflow builds the hub and the device images (phone, laptop, TV) for x86_64 and ARM64, and the watch firmware.
3. The release is signed with Fabric's release key (Ed25519) and, from P9, packaged in Fabric's own update format (FUF); before P9 there are only nightly builds, signed with the nightly key and installed by hand. It is also published as a GitHub Release.
   - **Key custody:** the release signing key is kept offline on a hardware security key held by the person. AI agents build and stage releases; publishing to canary or preview needs the person's approval of the tag. Nightly builds are signed only with a separate, lower-trust nightly key held by CI; hubs accept it only when the person opts in to nightly, and never for canary or preview.
4. Releases go nightly → canary → preview. Installed hubs fetch updates, verify them, stage them, and roll back automatically if the new version fails its health check.
5. Every release lists the spec versions it implements; a node refuses a peer whose spec versions it cannot speak, and says so.

Install paths: a single static binary with a service unit and a one-line install script; a container image as an edge convenience. The read-only system image with A/B slots comes with the Own hardware stage. No telemetry unless the person switches it on.

Monitoring: an AI monitoring agent watches CI history and opt-in hub health signals (version, crash signatures, resource use, latency, failed updates; never personal content). On a regression it pauses the rollout, rolls hubs back, writes a reproducing test, opens a fix PR through the normal gates, and records the incident in `docs/incidents/`.

## Decisions

- [x] Kernel: Linux first, kernel-agnostic through the platform layer (ADR 0001).
- [x] Screens generated per moment across devices, not cards (ADR 0002).
- [x] First principles: own specs, audited crypto primitives only, adapters at the edges (ADR 0003).
- [x] Languages: Rust for the product, Zig for second implementations (ADR 0004).
- [x] Built, tested, deployed and monitored by AI, person reviews at checkpoints (ADR 0005). Plan approved 2026-11-17.
- [x] App runtime: our own Fabric VM, interpreter first.
- [x] Hub hardware: CPU-only; no GPU needed, because no models run on hubs or devices.
- [x] AI models: hosted on Ollama (hosted service or a server the person runs), reached through FMI; nothing runs locally (ADR 0006).
- [x] Merging: AI merges pull requests to `main` once strict CI and an independent AI review pass (decided 2026-11-17); the person reviews at checkpoints.
