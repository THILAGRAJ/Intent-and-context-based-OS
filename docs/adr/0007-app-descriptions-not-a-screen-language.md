# ADR 0007: App descriptions replace the Weft screen language; AI composes, fixed rules gate

- Status: Accepted
- Date: 2026-11-17
- Decided by: Thilagraj Rajakrishan
- Supersedes: the Weft language parts of ADRs 0002, 0003 and 0004

## Context

Weft was planned as a declarative language that apps write to describe their pieces. Because screens are generated (ADR 0002), apps do not need a language at all. They need to state facts about themselves. Most apps that matter on day one also already exist and will never be rewritten for Fabric, so those facts must also be producible by AI from what the app already exposes.

## Decision

1. **Fabric App Description (FAD) is a data spec, not a language.** An app description is a structured document in Fabric Encoding (FE) that states facts:
   - **Data:** each field the app offers, with its type and data class (Health, Finance, Personal, Work, Public).
   - **Importance:** how much each item matters by default.
   - **Liveness:** how often each item changes, and any deadline it carries.
   - **Must-show items:** things that can never be hidden or reworded (legal notices, security warnings, the price and recipient before a payment, confirmation steps).
   - **Actions:** each action, the Fabric capability (FCP) it calls, and its **effect class** (none, money, send, delete, share with a new party), which decides the confirmation it needs.
   There is no layout, no code and no screen in a description.
2. **Lenses and Spaces become the person's rule documents** (in the data model, FDM), not language constructs. They are validated by the same fixed rules.
3. **AI writes descriptions for existing apps.** An edge adapter generates a description from what an app already exposes: its APIs, its notifications, its accessibility tree and its screens. The generator's model calls go through the Check engine like any other; apps whose data is Health get descriptions from their schema or API definitions only, never from their screens or content. New Fabric apps ship a description written by their developer (with AI help).
4. **AI output is never trusted for safety.** Every description, whoever wrote it, passes a validator in the Check engine (fixed Rust rules) before use:
   - It must match the FAD schema.
   - Effect classes come from the capability (FCP) the action calls, not only from the description. When they disagree, the stricter one wins.
   - An action whose effect is unknown is treated as money, send, delete and share at once, so it always asks first.
   - An AI-generated description may make safety stricter, never looser, than what Fabric can observe. A must-show item can be added by AI but only removed by a signed developer description.
5. **AI composes screens; fixed rules gate them and every action.** The composer asks a model (through FMI, ADR 0006) to arrange the moment across the person's devices. Each proposed screen goes through a deterministic validator before it is shown: exactly one leader per device, every live task placed, all must-show items present and unaltered, deadlines shown, nothing held at the Gate shown early. A proposal that fails, or no reachable model, falls back to the rule-based composer, which is always available and gives the same output for the same input.
   - **Latency:** the rule-based screen is always shown first, immediately. An AI proposal is applied only if it arrives within a short budget, or otherwise at the next natural break, so the leader never flips twice.
   - **Arrange only:** the AI may only choose, place, size and order items that already exist. Every element in a proposal must reference a real item from an app description or a real FCP action; it cannot add text, buttons or actions. Wording comes only from the separate wording step, which has plain fallbacks.
   - **Never held back:** Now-level alerts (family, fraud, leave-now) are placed by fixed rules and cannot be delayed or hidden by a proposal.
6. **Data-class limits apply to composition too.** Health is never sent to a model (ADR 0006): a moment that contains any Health task is composed entirely by the rule-based composer. Other classes follow the Check engine's filtering.
7. **Actions are gated by fixed rules only.** Whether something runs, and whether it asks first, is decided by the Check engine from the effect class, the person's rules and the consent token. No model output can skip a confirmation.

## Consequences

- There is no screen-language compiler, formatter or language server to build. The P5 work becomes the FAD spec, its validator, the description generator for existing apps, and the AI composer plus validator.
- The rule-based composer and the validator are the safety net, so they get the heaviest testing (scenario tests and invariants).
- Screen quality depends partly on the hosted model. The fallback keeps Fabric usable when the model is slow or unreachable.
- The name Weft is retired.
