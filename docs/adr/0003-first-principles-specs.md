# ADR 0003: Build Fabric from first principles, with our own specs

- Status: Accepted
- Date: 2026-11-17
- Decided by: Thilagraj Rajakrishan

## Context

Fabric is a next-generation product meant to remove the limits of today's systems, not to repackage them. The earlier plan assembled Fabric from existing standards and libraries (QUIC, Noise, Protocol Buffers, Automerge, SQLite, WebAssembly, OpenAI-compatible APIs, mDNS). That would make Fabric inherit their assumptions: app-centric screens, request/response APIs, device-centric identity.

The person wants Fabric to define its own protocols, formats and models, the way Anthropic designed the Model Context Protocol (MCP): a clear open specification first, then reference implementations. Time to market and reuse are not the main goals.

## Decision

1. **Specs first.** Every protocol, format and model is written as a versioned specification in `spec/` before or with its first implementation. Each spec has examples, test vectors and a conformance suite. Changes go through Fabric Enhancement Proposals (FEPs) in `spec/fep/`.
2. **Fabric defines its own core.** The specs we own:

   | Spec | Replaces in the old plan | What it defines |
   | --- | --- | --- |
   | Fabric Encoding (FE) | Protocol Buffers | Schema language, binary and text encodings, versioning rules, code generator |
   | Fabric Identity and Trust (FIT) | X.509 certificates, ad hoc pairing | People, devices, hubs and places; identity documents, delegation, revocation, the pairing ceremony |
   | Fabric Handshake (FH) | Noise XX, TLS | Mutual authentication and key agreement between nodes, built only from audited primitives (point 4) |
   | Fabric Wire Protocol (FWP) | QUIC | Framing, multiplexed streams with priorities, reliability, congestion control, connection migration across networks, session resumption |
   | Fabric Discovery (FD) | mDNS | Finding nodes on a local network and nearby, and announcing capabilities |
   | Fabric Data Model and Sync (FDM) | Automerge, SQLite | Typed living documents, our own conflict-free merge model, data classes, slices, the sync protocol |
   | Fabric Store Format (FSF) | SQLite, ad hoc blobs | On-disk log, content-addressed objects, indexes, encryption at rest |
   | Fabric Capability Protocol (FCP) | JSON Schema manifests, OpenAI tools, MCP | Describing, discovering and invoking actions; streaming results; consent tokens; confirmation; undo; idempotency |
   | Fabric App Model (FAM) | WebAssembly components | App package, permissions, the app interface (ABI), and the Fabric VM that runs apps in a sandbox |
   | Fabric App Description (FAD) and the Moment model | (was the Weft language; see ADR 0007) | Facts each app states (data, importance, liveness, must-show items, actions); the person's Lens and Space rules; tasks, context, predictions |
   | Fabric Surface Protocol (FSP) | (was already ours) | Composed screens, patches, transitions, causes, device ensembles |
   | Fabric Intent and Plan (FIP) | OpenAI-compatible endpoint | How Asks become intent graphs and checked plans; the policy language used by Check |
   | Fabric Model Interface (FMI) | OpenAI-compatible endpoint | How Fabric talks to any AI model: inputs, structured outputs, streaming, cost and privacy class |
   | Fabric Update Format (FUF) | Sigstore and container images | Signed, staged system and app updates with rollback |

3. **Dependency policy.** Fabric Core uses the Rust language, its standard library, and only the third-party code allowed below. CI enforces an allow-list (`cargo-deny`), so anything new needs an FEP.
   - Allowed: audited cryptographic primitives (point 4), and test-only tools (fuzzers, property testing, benchmarks).
   - Built in-house: the async executor (inside the platform layer, see ADR 0001), encoding, transport, storage, sync, VM, renderer, app-description validator, composer, scheduler.
   - At the edges only: adapters to existing apps and services (point 5) may use any library, and they live outside `core/`.
4. **We do not invent cryptography.** Our handshake, identity and storage-encryption protocols are our own designs, but they are built only from established, audited primitives: X25519, Ed25519, ChaCha20-Poly1305, BLAKE3 and HKDF, taken from implementations that have had a public security audit; each chosen crate's audit is recorded next to it in `deps.allow`, and a primitive without one needs an FEP. Cryptographic code takes its randomness only from the platform layer's `Random` trait. Writing our own ciphers, curves or hash functions is a real security risk, and we will not do it. Our protocol designs get formal analysis (for example Tamarin or ProVerif models in `spec/`) and an external security review before the preview ships.
5. **Compatibility lives at the edges.** Adapters let Fabric work with the existing world without that world shaping the core: HTTP and REST services, MCP servers, AI model APIs, Matter and Home Assistant devices, file shares, browsers (the first presenter runs in a browser through an adapter), and later Android, Windows and Linux apps. Each adapter maps the outside system into FCP capabilities, FDM documents or FSP screens.
6. **Honest limits.** Some things stay out of reach to build from scratch in this stage:
   - AI models. We define FMI; models are hosted on Ollama and reached through an FMI adapter, and none run on Fabric devices (ADR 0006).
   - Kernels and drivers stay Linux for now (ADR 0001).
   - Browsers are used as a presenter target through an adapter until our native renderer is ready.

## Consequences

- The Software preview takes longer: about 50 weeks instead of 28 with one developer; re-estimated to about 24 weeks with parallel AI workstreams in ADR 0005 (see PLAN.md).
- Each spec needs a second, independent minimal implementation (in Zig, see ADR 0004) to prove the spec can be implemented from the text alone.
- Owning the specs lets other companies build Fabric devices and apps from the specs, as the design doc's "open protocol, many makers" principle asks.
- More security work: our own transport and handshake must be fuzzed, formally modelled and externally reviewed.
