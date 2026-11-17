# ADR 0005: Fabric is built, tested, deployed and monitored by AI

- Status: Accepted
- Date: 2026-11-17
- Decided by: Thilagraj Rajakrishan

## Context

Fabric will be built, tested, deployed and monitored by AI agents, with the person deciding direction and reviewing at checkpoints. The process has to stay safe and correct without a human reading every line, and it has to use the fact that AI agents can work on many specs at once.

## Decision

### 1. Work is split into parallel workstreams by spec

Each spec (ADR 0003) is one workstream with its own branch, spec document, Rust implementation, Zig second implementation and tests. Workstreams run in parallel once the specs they depend on are stable. Dependencies are explicit in `spec/README.md`, and a workstream only builds on another spec's merged, versioned text, never on its unmerged code.

### 2. Every change passes the same gates, in order

1. **Spec first.** A new spec or a spec change is a Fabric Enhancement Proposal (FEP). An AI spec reviewer, separate from the author, checks it for gaps, ambiguity, security issues and conflicts with other specs before code is written.
2. **Strict CI is the source of truth.** Nothing merges without green CI. CI runs formatting, lints with warnings as errors, unit and property tests, spec conformance and test vectors (Rust and Zig must agree), the dependency allow-list, the kernel-independence check, policy tests, scenario tests, fuzz smoke runs and documentation builds. CI rules are only loosened through an ADR, never to make a change pass.
3. **AI code review.** A reviewer agent that did not write the change reviews every pull request for correctness, security, spec conformance and simplicity. Blocking findings must be fixed before merge.
4. **Security gates.** Changes to cryptography, the handshake, identity, the VM sandbox or the Check policy engine also need a dedicated AI security review and an updated formal model where one exists. An external human security review is still required before the preview ships (ADR 0003).
5. **Merge.** Squash-merge to `main` with a message that names the spec version and FEP.

No agent may skip a test, weaken a gate or merge its own unreviewed work.

### 3. The person reviews at checkpoints, not every change

The person sees a short demo note and decides at each checkpoint: devices pair over Fabric's own protocol, an app runs in the Fabric VM, generated screens run across devices, and the preview release. Between checkpoints, AI agents work and report progress in the project thread.

### 4. Deployment is staged and automatic

Releases go nightly, then canary (a few opted-in hubs), then preview. Each stage holds until health checks pass for a set time. A failing health check rolls the hub back to the previous version automatically (Fabric Update Format, FUF).

### 5. AI monitoring and incident loop

- Hubs that opt in send **health signals only**: version, crash signatures, resource use, latency against the design targets, failed updates. Never content, screens, Vault data or anything personal. The person can switch it off at any time, and nothing is sent by default.
- A monitoring agent watches these signals and the CI history. On a regression it opens an incident, pauses the rollout, rolls affected hubs back, writes a failing test that reproduces the problem, and opens a fix pull request that goes through the same gates.
- Every incident gets a short written review in `docs/incidents/` and, where useful, a new test or CI rule so it cannot recur.

## Consequences

- Throughput comes from parallel workstreams, so the plan is re-estimated (PLAN.md): about 24 weeks to the preview instead of 50.
- CI becomes the most important code in the repository; it is built in P0 and grows with every spec.
- Human time goes to direction, checkpoint demos and the external security review.
