# ADR 0001: Run on Linux now, behind a kernel-agnostic platform layer

- Status: Accepted
- Date: 2026-11-17
- Decided by: Thilagraj Rajakrishan

## Context

The design doc says never to start with a new kernel (the Fuchsia lesson), and to use Linux on hubs and thin devices today (section 10.1). It also plans a Rust microkernel for our own devices later. Fabric must therefore ship on Linux first without tying itself to Linux, so a different kernel can replace it with no change to Fabric Core, apps or the protocol.

## Decision

1. **Linux is the first and only target for the Software preview.**
2. **All OS access goes through one Platform Abstraction Layer (PAL)**: the crate `core/platform` defines Rust traits, and each kernel gets its own implementation crate. Linux is first: `core/platform-linux`.
3. **No kernel-specific code outside a platform crate.** Fabric Core crates may not depend on `libc`, `nix`, `rustix`, `procfs`, `/proc` or `/sys` paths, `ioctl`, or `cfg(target_os = ...)` branches. CI enforces this with `cargo xtask check`, which scans sources for kernel-specific code and checks every direct dependency against `deps.allow` (for example, only `fabric-platform-linux` may use `libc`).
4. **Apps never see the kernel.** Apps run in the Fabric VM and call only Fabric APIs defined by the Fabric App Model (ADR 0003). Porting Fabric to a new kernel needs no app changes.
5. **The protocols are kernel-neutral.** Fabric's own specs (encoding, wire protocol, app descriptions, capability protocol) carry no OS-specific types.
6. **Every port must pass a conformance suite** (`tools/conformance`) before it is supported.

## The PAL traits (first version)

| Trait | What it covers | Linux implementation |
| --- | --- | --- |
| `ProcessHost` and `Sandbox` | Start, stop and limit Fabric services and app hosts; CPU, memory and I/O limits; isolation | Processes, cgroups v2, namespaces, seccomp |
| `Storage` | Durable files, atomic writes, fsync, free space, encrypted volumes | ext4/btrfs files, fscrypt or LUKS |
| `Network` | UDP and TCP sockets for the Fabric Wire Protocol, interface list and change events, multicast for Fabric Discovery | Kernel sockets and epoll through Fabric's own executor, netlink |
| `Devices` and `Input` | Discover devices, hotplug, Bluetooth, USB, input events, sensors | udev, BlueZ, evdev |
| `Display` and `Audio` | Surfaces to draw on, refresh rate, audio out and in | DRM/KMS or Wayland, PipeWire |
| `Power` | Battery state, on-AC, sleep and wake, thermal state | UPower, sysfs via the platform crate only |
| `Keystore` and `Crypto` | Hardware-backed keys, sealing, secure random, attestation | TPM 2.0 (Fabric's own command client), kernel keyring; audited crypto primitives |
| `Random` | Cryptographically secure random bytes; the only source of randomness for Fabric's cryptography | `getrandom` system call |
| `Clock` and `Timers` | Wall and monotonic time, timers | std time and Fabric's own executor timers |
| `Update` | Install a new system image, mark good, roll back | A/B slots (later); package swap in the preview |

The traits are async where the operation can block, return Fabric error types (never `errno`), and carry a capability description so the hub can report what a node supports in its `Hello` message.

## What a kernel port must provide

- A Rust target that compiles Fabric Core: Rust `std` (native or through a shim) plus the platform layer's executor hooks (wake-ups, timers, I/O readiness). Fabric's async executor is our own (ADR 0003), so no third-party runtime has to be ported.
- An implementation crate for every PAL trait, or a declared "not supported" for optional ones (for example `Display` on a headless hub).
- A green run of the conformance suite.

## Conformance suite (`tools/conformance`)

One test suite, written only against the PAL traits and run against any implementation:

- Contract tests per trait: atomic write survives a simulated crash, sandbox limits are enforced, a key sealed to the device cannot be read without it, network change events arrive.
- Whole-node tests: a node built on the port pairs with a Linux hub, syncs a Vault slice, renders a screen and runs a Fabric app.
- Security tests: a sandboxed app cannot reach files, sockets or devices it was not granted.

The Linux implementation runs this suite on every PR from P0 onward.

## Later research track (not in the preview plan)

- A Fabric microkernel in Rust (capability-based, glasses and own hardware first), as the design doc plans for own devices.
- Legacy app compatibility on non-Linux kernels: Windows apps through Wine or Proton, Android apps through containers, and the streaming path from the hub as the universal fallback.
- Porting Fabric Core's `std` and async-runtime needs to the new kernel.

## Consequences

- Slightly more work in P0 and P1 to define traits before using them.
- Linux-only tricks stay inside one crate, so they are easy to find and replace.
- The conformance suite becomes the definition of "Fabric runs on this kernel".
