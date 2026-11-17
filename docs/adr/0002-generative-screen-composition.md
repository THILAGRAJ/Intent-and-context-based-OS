# ADR 0002: Screens are generated per moment, not built from cards

- Status: Accepted
- Date: 2026-11-17
- Decided by: Thilagraj Rajakrishan

## Context

Fabric is not a card UI. It creates whole dynamic screens from what the person is doing now, what they will likely need next, and their context (place, time, devices, Space, calendar, Lens, style).

The design doc already points this way in section 6: "no app grid and no cards on screen", one continuous surface, exactly one leading task, and the rest placed by depth, light and countdown. But sections 4.1, 4.3, 10.2 and 10.4 still describe apps declaring cards with a fixed `layout` per device class (`layout watch { balance }`, `layout phone { ... }`). This ADR settles the difference in favour of generated screens.

## Decision

1. **The unit apps provide is a building block, not a screen.** A Weft block declares typed parts (data, actions), their reshape rules (`free`, `filter`, `hide`, `fixed`), tags, importance hints and confirmation rules. Per-device `layout` blocks become optional hints the composer may use, never fixed layouts.
2. **A Screen composer generates every screen.** It is the Surface engine from the design doc, given this job. Its inputs are:
   - the **Moment model**: every live task with its intent, deadline, data class, last touch and cause;
   - the **context model**: place, time, motion, connected devices, calendar, active Space, Lens, style;
   - the **anticipator**: predicted next needs with confidence, from deadlines, calendar, Thread steps and (from P7) learned habits;
   - the **device**: from its `Hello` (size, shape, inputs, renderer).
   Its output is a full `SurfaceTree` for that device, plus `Patch` messages tagged with their cause.
3. **The composer must keep the screen rules from section 6.11:** exactly one task leads; deadlines always show a draining bar; nothing disappears, it moves back; every change starts from its cause; Ask is one tap or word away; Companion actions show undo.
4. **Safety rules stay deterministic.** Fixed parts, prices before payment and `confirm: always` steps appear in every composition and cannot be removed by a Lens, a prediction or a model.
5. **First composer is rule-based and deterministic** (same inputs give the same screen) so it can be tested; learned ranking or layout models can be added behind the same interface later, with the same invariant tests.

## Consequences

- Apps cannot rely on a pixel layout; they describe meaning and the composer decides placement.
- Testing moves from "card X looks like this" to scenario tests (the design doc's scenes 6.5 to 6.9) and invariant tests over random inputs.
- The anticipator becomes a first-class component from P3, not only part of the Space switcher.
