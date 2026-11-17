# ADR 0004: Which language each part of Fabric is built in, and why

- Status: Accepted
- Date: 2026-11-17
- Decided by: Thilagraj Rajakrishan

## Context

Fabric is built from first principles (ADR 0003) and must run from a watch to a hub, on Linux now and on other kernels later (ADR 0001). The language choice decides safety, speed and how much code can be shared across all of those.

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
| Browser presenter | Rust compiled to WebAssembly, with a thin TypeScript shell | The same renderer code as the native presenter; TypeScript only where browsers require JavaScript (events, audio, windows). WebAssembly here is just the browser's format at the edge, not Fabric's app model |
| Native renderer | Rust | Shares layout, text and motion code with the browser presenter; draws through the platform layer's Display trait |
| Future Fabric kernel | Rust (`no_std`) with minimal assembly | Safety in the most privileged code; assembly only for boot, context switches and interrupts |
| Firmware for watches, rings, sensors | Rust (`no_std`) | The same protocol code as the hub, down to microcontrollers |
| Android companion app and shell | Kotlin, over the Rust core | Android's system APIs and store require it; all logic stays in Rust |
| iOS, macOS, watchOS apps (later) | Swift, over the Rust core | Apple's platforms require it; all logic stays in Rust |
| Model interface (FMI) and our own inference engine | Rust | Runs in the core's process model on hubs and phones, with no Python on any device |
| Model training and evaluation research | Python | The research ecosystem for training lives there; never shipped on a device |
| Second implementations of each spec | TypeScript (and Python where useful) | A different language proves a spec is complete from its text alone; the TypeScript one also serves browser tooling |
| Specs | Markdown plus Fabric Encoding schema files; Tamarin or ProVerif for formal models | Readable by people, checkable by machines |
| Build and CI tooling | Rust (`cargo xtask`) | Portable across developer machines, no shell-script drift |

## Consequences

- Most engineers work in Rust; Kotlin and Swift work is limited to thin shells.
- Our own two languages (screen language and app language) need compilers, error messages and editor support; this is planned in P5 and after the preview.
- A memory bug in Fabric Core is far less likely, which matters for a system that holds a person's whole life.
