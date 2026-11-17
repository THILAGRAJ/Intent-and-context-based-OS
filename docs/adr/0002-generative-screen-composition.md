# ADR 0002: Screens are generated per moment, not built from cards

- Status: Accepted
- Date: 2026-11-17
- Decided by: Thilagraj Rajakrishan

## Context

Fabric is not a card UI. It creates whole dynamic screens from what the person is doing now, what they will likely need next, and their context (place, time, devices, Space, calendar, Lens, style).

The design doc already points this way in section 6: "no app grid and no cards on screen", one continuous surface, exactly one leading task, and the rest placed by depth, light and countdown. But sections 4.1, 4.3, 10.2 and 10.4 still describe apps declaring cards with a fixed `layout` per device class (`layout watch { balance }`, `layout phone { ... }`). This ADR settles the difference in favour of generated screens.

## Decision

1. **The unit apps provide is a building block, not a screen.** Each app states facts about itself in an app description (ADR 0007, which replaces the Weft language planned here): data, importance, liveness, must-show items and actions. Apps provide no layouts.
2. **A Screen composer generates every screen.** It replaces the design doc's "Surface engine", which built screens from cards; nothing in Fabric builds cards. Its inputs are:
   - the **Moment model**: every live task with its intent, deadline, data class, last touch and cause;
   - the **context model**: place, time, motion, connected devices, calendar, active Space, Lens, style;
   - the **anticipator**: predicted next needs with confidence, from deadlines, calendar, Thread steps and (from P8) learned habits;
   - the **device**: from its `Hello` (size, shape, inputs, renderer).
   Its output is a full `SurfaceTree` for that device, plus `Patch` messages tagged with their cause.
3. **The composer must keep the screen rules from section 6.11:** exactly one task leads; deadlines always show a draining bar; nothing disappears, it moves back; every change starts from its cause; Ask is one tap or word away; Companion actions show undo.
4. **Safety rules stay deterministic.** Must-show items (ADR 0007), prices before payment and confirmation steps appear in every composition and cannot be removed by a Lens, a prediction or a model.
5. **The composer works on the person's whole device ensemble, not one screen.** In every concept video ([scenes.md](../design/scenes.md)) two devices show complementary parts of the same moment, for example the TV running the race while the watch shows the delivery countdown. The composer assigns each task to the best device and composes all screens together. A device may point to another ("Aanya's homework is on the kitchen tablet").
6. **Interruptions are timed to natural breaks.** The Gate holds a task until a break point the composer can see: a recipe step settles, a lap ends, a meeting finishes, focus ends. Now-level alerts (family, fraud, leave-now) still break through.
7. **Anticipation fills and fits the screen.** Predictions place prepared items (deck on the room screen, contract downloaded for the flight) and fit content to the time available (a 35 s video for the last minute of a ride).
8. **Tasks are linked by the things they mention.** When two tasks refer to the same entity (the shoe in the reel and the shoe being considered), the composer shows the link.
9. **Screen wording is generated for the moment** ("40 g lighter than yours", "you speak third, after Priya and Dev", "11 more summarised"). The Companion writes it; each block has a plain deterministic fallback, and generated wording can never change prices, must-show items or confirmation steps.
10. **Audio and haptics are part of the composition.** The music is lowered while a reel plays, the update is read into earbuds, and the watch taps at the right moment.
11. **Transitions pull focus.** When the leader changes, the screen softens into blur tinted with the incoming task's light and sharpens on the new composition. Light blooms from the cause (a ripple at a touch). Each task carries its own ambient colour.
12. **A rule-based, deterministic composer is always available** (same inputs give the same screen) and is the fallback; ADR 0007 adds an AI composer whose proposals must pass a deterministic validator before they are shown.

## Consequences

- Apps cannot rely on a pixel layout; they describe meaning and the composer decides placement.
- Testing moves from "card X looks like this" to scenario tests (the design doc's scenes 6.5 to 6.9) and invariant tests over random inputs.
- The Moment model holds every live task of the person across all their devices, so the composer can split one moment across a TV and a watch.
- The anticipator becomes a first-class component from P5, not only part of the Space switcher.
