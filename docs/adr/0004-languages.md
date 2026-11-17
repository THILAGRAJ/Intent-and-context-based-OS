# ADR 0004: Which language each part of Fabric is built in, and why

- Status: Accepted
- Date: 2026-11-17
- Decided by: Thilagraj Rajakrishan

## Context

Fabric is built from first principles (ADR 0003) and must run from a watch to a hub, on Linux now and on other kernels later (ADR 0001). The language choice decides safety, speed and how much code can be shared across all of those.

Every choice must be the fastest and lightest option that is still modern, safe and likely to be well supported for the next decade.

The rule: **one language for everything Fabric itself runs (Rust)**, our **own languages where Fabric needs to express something new** (screens, apps), and **platform languages only where a platform forces them** (Android, Apple, browsers).

## Language map

| Module | Language | Why |
| --- | --- | --- |
| Fabric Core: platform layer, async executor, encoding, identity, handshake, wire protocol, discovery, store, sync, capability runtime, scheduler, Timeline | Rust | Memory safety without a garbage collector, predictable latency, and one codebase that compiles for x86, ARM and RISC-V, servers down to small chips |
| Fabric VM (app sandbox) | Rust | The sandbox is the security boundary for every app, so it must itself be memory-safe |
| Screen composer and anticipator | Rust | Runs on every hub and phone in the same process as the core, with deterministic output for testing |
| Screen language (currently "Weft") | Our own language; its compiler, checker, formatter and language server are written in Rust | Fabric needs to describe meaning (data, actions, importance, what can never be hidden), which no existing UI language does; one Rust compiler is shared by hubs, tools and the browser |
| App SDK, first | Rust, compiled to Fabric VM bytecode | Gives developers a working SDK immediately with the same safety as the core |
| App SDK, later | Our own Fabric app language, compiled by a Rust compiler to Fabric VM bytecode | Lets app authors write in terms of intents, capabilities and data classes instead of general-purpose code |
| Browser presenter | Rust compiled to WebAssembly, with minimal TypeScript glue | The same renderer code as the native presenter; TypeScript is limited to the few calls browsers only expose to JavaScript (events, audio, windows), with no logic in it. WebAssembly here is just the browser's format at the edge, not Fabric's app model |
| Native renderer | Rust | Shares layout, text and motion code with the browser presenter; draws through the platform layer's Display trait |
| Future Fabric kernel | Rust (`no_std`) with minimal assembly | Safety in the most privileged code; assembly only for boot, context switches and interrupts |
| Firmware for watches, rings, sensors | Rust (`no_std`) | The same protocol code as the hub, down to microcontrollers |
| Android companion app and shell | Kotlin, thin shell only, over the Rust core | Android's system APIs and store require it; all logic stays in Rust |
| iOS, macOS, watchOS apps (later) | Swift, thin shell only, over the Rust core | Apple's platforms require it; all logic stays in Rust |
| Model interface (FMI) and the Ollama adapter | Rust | Same process model and safety as the core; models are hosted on Ollama, not run on devices (ADR 0006) |
| Model training and evaluation research | Python, offline only | The training ecosystem lives there; it stays in research tooling and is never part of the product, any device or any release |
| Second implementations of each spec | Zig | A different language proves a spec is complete from its text alone; Zig is as fast and light as C, modern, and exercises the spec at the byte level without sharing any Rust code |
| Specs | Markdown plus Fabric Encoding schema files; Tamarin or ProVerif for formal models | Readable by people, checkable by machines |
| Build and CI tooling | Rust (`cargo xtask`) | Portable across developer machines, no shell-script drift |

## Why Rust for the product: the alternatives compared

| Language | Speed | Footprint | Safety | Future-proofing | Verdict |
| --- | --- | --- | --- | --- | --- |
| **Rust** | Native, on par with C and C++ | Small binaries, no garbage collector or runtime; runs `no_std` on microcontrollers | Memory and thread safety checked by the compiler | Stable 1.x with editions; used in the Linux and Windows kernels, Android and browsers; strong growth | **Chosen** for everything Fabric runs |
| C / C++ | Native, the baseline | Smallest | No memory safety; most serious security bugs in systems code come from this | Mature but being moved away from for new systems code | Rejected: unsafe for a system holding a person's whole life |
| Zig | Native, on par with C | Very small, no hidden runtime | Safer than C (bounds checks in safe builds) but no compile-time memory safety | Modern and promising, but not yet 1.0, so the language still changes | Used for the second spec implementations only |
| Go | Fast, below Rust | Garbage collector and runtime add memory and pauses; not suited to microcontrollers or kernels | Memory-safe | Stable and widely used for servers | Rejected: pauses and footprint hurt real-time screens and small devices |
| Swift / Kotlin | Fast on their own platforms | Runtime (reference counting or a JVM-style runtime) | Memory-safe | Tied to Apple and Android | Thin platform shells only |
| Mojo | Aims for native speed for AI code | Young toolchain | Partly | Early-stage and focused on AI, with a limited ecosystem outside it | Not used; models are hosted, not run by Fabric (ADR 0006) |

## Consequences

- Most engineers work in Rust; Kotlin and Swift work is limited to thin shells; a small Zig effort keeps the specs honest.
- Our own two languages (screen language and app language) need compilers, error messages and editor support; this is planned in P5 and after the preview.
- A memory bug in Fabric Core is far less likely, which matters for a system that holds a person's whole life.
