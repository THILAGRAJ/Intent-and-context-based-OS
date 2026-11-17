# Fabric build plan: implementation, testing, deployment

_As of 2026-11-17. Source design: [design/fabric-design.md](design/fabric-design.md). Concept scenes: [design/scenes.md](design/scenes.md)._

We build the design doc's first roadmap stage, the **Software preview**, from first principles. Fabric defines its own protocols, formats and models as open specs, the way MCP was designed, then implements them. The preview has ten phases (P0 to P9) over about 50 weeks. Each phase ships as pull requests containing the spec, its reference implementation and its tests.

At the end, a developer or home-lab user installs Fabric on a mini PC, pairs phones, laptops, TVs and watches over Fabric's own protocol, sees screens generated for the moment across those devices, and asks the Companion to act through checked capabilities.

## Ground rules (decided)

- **First principles, specs first** ([ADR 0003](adr/0003-first-principles-specs.md)). Fabric owns its wire protocol, identity, sync, storage, capability protocol, app model, screen language and model interface. Every spec lives in `spec/` with examples, test vectors and a conformance suite, and changes through Fabric Enhancement Proposals (FEPs). Reuse and speed to market are not the goal.
- **No home-made cryptography.** Our handshake and identity protocols are our own designs, built only from audited primitives (X25519, Ed25519, ChaCha20-Poly1305, BLAKE3, HKDF), formally modelled and externally reviewed before release.
- **Compatibility only at the edges.** Adapters connect Fabric to existing apps and services (HTTP services, MCP servers, AI model APIs, Matter and Home Assistant, file shares, browsers, later Android and Windows apps). Nothing from them shapes the core.
- **Kernel-agnostic on Linux** ([ADR 0001](adr/0001-kernel-agnostic-platform-layer.md)). All OS access goes through Fabric's platform layer, with Linux first and a conformance suite for any other kernel.
- **Screens are generated, not cards** ([ADR 0002](adr/0002-generative-screen-composition.md)). A composer builds whole screens per moment across the person's devices, from what they are doing, their context and what they will likely need next.
- **Product first.** The design doc is AI-generated input, not a spec. Names, components and flows in it can be changed whenever the person's experience calls for it, and every phase ends in something a person can see or feel, not only an internal milestone.
- **Languages** ([ADR 0004](adr/0004-languages.md)): Rust for everything Fabric runs (core, VM, composer, renderer, model interface, future kernel and firmware); our own screen language and, later, our own app language, both with Rust compilers; a Rust app SDK first; the browser presenter in Rust compiled to WebAssembly with minimal TypeScript glue; Kotlin and Swift only as thin Android and Apple shells; Python only for offline model research, never in the product; Zig for the second, independent implementation of each spec. Chosen for speed, small footprint, safety and long-term support; the comparison is in the ADR.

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
| Weft (screen language) and Moment model | How apps describe their pieces (data, actions, importance, what can never be hidden), Lenses, Spaces, tasks, context, predictions; the name is a working name | P5 |
| FSP: Surface Protocol | Composed screens, patches, transitions, causes, device ensembles | P6 |
| FIP: Intent and Plan | Asks to intent graphs to checked plans; the Check policy language | P7 |
| FMI: Model Interface | How Fabric talks to any AI model: structured inputs and outputs, streaming, privacy class, cost | P7 |
| FUF: Update Format | Signed, staged updates of system and apps with rollback | P9 |

## Implementation plan

Each phase delivers its specs, a reference implementation in Rust, a minimal second implementation of the key formats (to prove the spec is complete), and the tests listed. Later phases build only on merged earlier ones.

| Phase | Weeks | What gets built | Done when |
| --- | --- | --- | --- |
| **P0 Foundations** | 0–3 | Monorepo (`spec/`, `core/`, `weft/`, `presenter/`, `adapters/`, `tools/`, `docs/adr/`); spec template and FEP process; CI with the dependency allow-list; platform layer traits plus the Linux implementation, including Fabric's own async executor; conformance suite skeleton | CI green; a forbidden dependency or a `libc` call in a core crate fails CI; the executor runs timers and sockets through the platform layer on Linux |
| **P1 Encoding, Identity, Handshake** | 3–8 | FE spec, encoder, decoder and code generator; FIT spec with identity documents and the QR or tap pairing ceremony; FH spec with a formal model, built on audited primitives; key storage through the platform keystore | Two fake devices pair with a hub and agree keys; FE test vectors decode the same in Rust and in the second implementation; the handshake model proves mutual authentication and forward secrecy |
| **P2 Wire Protocol and Discovery** | 8–14 | FWP spec and implementation over UDP: streams with priorities (control, screen patches, media, data), reliability, congestion control, migration between Wi-Fi and mobile networks, resumption; FD spec and implementation | Devices find the hub without setup; a large file never delays a tap; a connection survives switching networks; FWP passes loss, reorder and delay simulation |
| **P3 Data Model, Store, Sync** | 14–20 | FDM spec: typed living documents and Fabric's own merge model; FSF store with content addressing and encryption at rest; sync protocol with slices; data classes (Health, Finance, Personal, Work) | Two nodes edit offline and converge in any order; a duplicate file is stored once; a Health slice can never be synced to a node not allowed for Health |
| **P4 Capabilities, App Model, Timeline** | 20–27 | FCP spec and runtime (describe, discover, invoke, stream, consent tokens, confirm, undo, idempotency); FAM spec, app package format and the Fabric VM (interpreter first) running apps in a sandbox; Timeline; two sample apps (notes, mock ride service); first edge adapters (HTTP service, MCP server) | A sample app runs in the Fabric VM and its action appears in the Timeline with a working undo; an MCP server's tools appear as Fabric capabilities through the adapter; an app cannot read data it was not granted |
| **P5 Weft and Screen composer** | 27–33 | Weft language spec, compiler and checker; Moment model (live tasks, deadlines, causes, data classes); context model from simulated signals; rule-based anticipator; composer that picks one leader and generates whole screens for every device in the person's ensemble; break-point Gate; entity links | All five concept scenes in `docs/design/scenes.md` are reproduced from scripted data on both of their devices; exactly one task leads, deadlines always show, nothing disappears; fixed parts and confirmations survive every composition |
| **P6 Surface Protocol and presenters** | 33–38 | FSP spec (screen trees, patches, transitions, causes, ensembles); browser presenter through an edge adapter, drawing composed screens with depth, task light, focus-pull transitions, ripples from the cause and audio focus; offline last-screen cache; first native renderer research spike | Each concept scene plays live across two browser windows (for example TV and watch) and is signed off against the concept videos; stale data is clearly marked when the hub is gone |
| **P7 Companion** | 38–43 | FIP spec: Asks to intent graphs to plans; Check policy language and its deterministic engine; FMI spec with an adapter to open-weight models and our own small-model runtime; Remember; screen wording written per moment with deterministic fallbacks | "Book a ride to the office" becomes a checked plan that asks before cost; the model alone can never spend, send or delete; generated wording never changes a price, fixed part or confirmation |
| **P8 Anticipation, Scheduler, Spaces** | 43–46 | Placement scheduler (data-class filters, cost rule from design doc 10.11, priority classes); learned anticipation from Timeline habits and calendar (pre-loading Drive, deck on the room screen, downloads before a flight, content fitted to time left); Spaces with one-tap undo | Health jobs never leave the hub; connecting "Car-BT" switches to Drive within 2 s; on recorded day traces the next screen is pre-composed often enough to be useful |
| **P9 Preview release** | 46–50 | FUF spec and signed updates with rollback; installer; developer kit (Weft, FCP, FAM templates and a simulator); spec set frozen as v1; external security review of FH, FWP and FIT | A new user installs on a mini PC from the docs and pairs a phone; the security review has no open high-severity findings; all specs are published as v1 |

**Gates you can try yourself:** devices pair over Fabric's own protocol (week 14) · an app runs in the Fabric VM (week 27) · live generated screens across devices (week 38) · installable preview with spec v1 (week 50).

Durations assume one developer working with Claude. With more people, P3, P4 and P5 can run in parallel after P2, bringing the preview to around week 36.

**Later research track (outside this plan):** a native Fabric renderer replacing the browser adapter; a capability-based Fabric microkernel for our own devices; legacy app compatibility (Android apps in containers, Windows apps through Wine or Proton, streaming from the hub as the universal fallback); training Fabric's own small models.

## Testing plan

Every pull request passes the CI gates below before merge. Each spec carries its own conformance suite and test vectors, and every phase adds tests for its "done when" line.

| Layer | What it checks | Tools | Runs |
| --- | --- | --- | --- |
| Spec conformance | Each implementation passes its spec's suite and test vectors; the second implementation agrees with the reference on every vector | `tools/conformance`, per-spec vectors in `spec/` | Every PR |
| Unit and property tests | Crate logic; merges converge in any order; a patch applied to an old screen equals the new one; encode then decode is lossless | `cargo test`, property tests | Every PR |
| Fuzzing | Every parser and decoder (FE, FH, FWP, FDM, Weft, app packages) never crashes or over-reads | `cargo-fuzz` | Nightly, 30 min each |
| Formal models | FH and FIT properties: mutual authentication, secrecy, forward secrecy, revocation | Tamarin or ProVerif models in `spec/` | On every change to those specs |
| Network simulation | FWP and sync under loss, reordering, delay, network switches, many nodes | `tools/netsim` | Every PR touching `core/` |
| Platform conformance | Platform layer contracts; a whole node on a port pairs, syncs, renders and runs an app; sandboxed apps cannot reach ungranted resources | `tools/conformance` | Every PR (Linux); required for any kernel port |
| Dependency and kernel checks | Only allow-listed dependencies in `core/`; no kernel-specific code outside platform crates | `cargo-deny` and a lint script | Every PR |
| Policy tests | Money, messages, deletes and new-party sharing always need confirmation; Health never leaves the hub; fixed parts cannot be hidden | Table-driven tests | Every PR |
| Composition scenario tests | The five concept scenes scripted as timed events; each moment checked on every device for leader, Gate holds and device assignment, and snapshotted | `tools/scenarios` | Every PR |
| Composer invariants | For random tasks, contexts, predictions, ensembles and Lenses: one leader per device, every task placed, nothing shown before its break point, deadlines shown, safety parts present, same input gives the same screen | Property tests | Every PR |
| Concept-video review | Keyframes of each scripted scene beside the concept videos, reviewed by a person | Side-by-side page from `tools/scenarios` | End of P6 and before release |
| Companion and anticipation evals | 100+ Asks scored for correct plans with zero unchecked actions; prediction accuracy on day traces | `tools/evals` | Nightly from P7 and P8 |
| Browser end-to-end | Pairing, live re-composition across windows, transitions, Ask, confirmation, offline view | Playwright | PRs touching `presenter/` |
| Security | Threat-model review per phase; secret scanning; external review before release | Reviews, GitHub secret scanning | Every PR; each phase end; P9 |

Performance targets (design doc 9.9), measured but not optimised before P9: Ask to first response under 1 s at home; Space switch under 2 s; screen patch hub to device under 300 ms; 10 to 15 devices per hub.

## Deployment plan

The preview ships as software people install on hardware they already own. Nothing runs in a hosted cloud for the preview.

| Environment | What runs there | Who uses it |
| --- | --- | --- |
| Local dev | One command starts a hub, simulated devices and browser presenters | Developers |
| CI | All test layers on GitHub Actions, Linux x86_64 and ARM64 | Every pull request |
| Test kit | Mini PC hub, Android phone, laptop, TV browser (design doc 10.19, preview subset) | End-of-phase demos |
| Nightly channel | Builds from `main` | Early testers |
| Preview channel | Tagged releases from P4 on | Developers and home-lab users |

Release flow:

1. Merge to `main` only through a pull request with green CI.
2. Tag `vX.Y.Z`; the release workflow builds the hub for x86_64 and ARM64 Linux and the browser presenter.
3. The release is packaged in Fabric's own update format (FUF) and signed with Fabric release keys (Ed25519); it is also published as a GitHub Release.
4. Installed hubs fetch updates, verify them, stage them, and roll back automatically if the new version fails its health check.
5. Every release lists the spec versions it implements; a node refuses a peer whose spec versions it cannot speak, and says so.

Install paths: a single static binary with a service unit and a one-line install script; a container image as an edge convenience. The read-only system image with A/B slots comes with the Own hardware stage. No telemetry unless the person switches it on.

## Decisions

- [x] Kernel: Linux first, kernel-agnostic through the platform layer (ADR 0001).
- [x] Screens generated per moment across devices, not cards (ADR 0002).
- [x] First principles: own specs, audited crypto primitives only, adapters at the edges (ADR 0003).
- [ ] Approve this plan and start P0.
- [ ] App runtime: our own Fabric VM (interpreter first) as in ADR 0003, or WebAssembly as the app instruction format under our own app model? _Recommended: our own VM, as decided; it is the larger build._
- [ ] AI models: open-weight models through the FMI adapter for the preview, with our own small-model runtime. _Recommended: yes; training our own large model is out of scope._
- [ ] Test hub hardware: which mini PC or desktop, and does it have a GPU?
