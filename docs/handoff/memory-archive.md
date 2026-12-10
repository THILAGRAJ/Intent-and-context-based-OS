# Memory archive (old project's working notes)

Copied from the Claude project's memory on 2026-12-10, nearly word for word. These were working notes written by AI sessions: useful context, sometimes outdated. Where they disagree with [rules.md](rules.md), [status.md](status.md) or the code, trust those. "Person" = Thilagraj.

---

## MEMORY.md (the index)

- [[project-fabric-build]] Fabric intent-based OS: ADRs, demo-first D1-D7 stages, status
- AMOEBA (2026-11-24, person's words): "have you heard about amoeba..it changes shape and those shapes dont have any particular pattern..i want the app to behave that way". Then: "i gave the amoeba for reference to make you understand". It's a METAPHOR for behaviour (arrangement keeps changing shape with no fixed pattern: no bands, grids, columns or top-to-bottom ordering rule), NOT a literal blob/amoeba visual.
- HARD RULE (2026-11-24, person's words): "dont make incremental changes ever..make structural changes at appropriate places wherever essential". Fix root causes in the right layer (engine/composer/painter); no per-screen patches or tweaking symptoms. Applies to all threads and reviews.
- HARD RULE (2026-11-24, person's words): "i dont want to see anything like notifications, squares, rectangles, cards..i want to see something flowy, dynamic". Every screen, mockup and PR must pass this; reviewer rejects any rectangular/card/notification look, including layouts that split the screen into rectangular regions side by side. The output should look like the reference videos.
- LAYOUT (2026-11-24): the rectangle-splitting layout engine was rejected. Person rejected orbs; wants layers to show the different activities. The layers engine still stacked top to bottom and was not merged; a structural replacement of the placement engine (shapes pushing against each other, text following curved edges) is proposed.
- LAYOUT RULES (2026-11-24, person; must be STRUCTURAL in the composer/painter, not tuned per screen): space proportional to priority, no dead/empty space, no equal tiny sizes, no column stacking; content scales to fill its area; even small areas use multiple font styles/sizes to convey a message (typographic hierarchy); depth layering (focused front layer sharp; others blurred coloured layers behind, blending, no edges; layers glide on focus change like a camera refocus); layout depends on the situation, no fixed spots; clear focus; slow smooth eased motion.
- NO NEW DESIGNS (2026-11-24 7:36 PM, person: "you dont ever build a new design..looks very ugly"; "just enhance the designs from the sample videos"): never invent styles or hand-drawn concept sketches; video look only; proof pictures only from the running engine.
- DESIGN = SAMPLE VIDEOS (2026-11-24, person, frustrated: "why cant you replicate the sample video design"): replicate the videos' visual DESIGN faithfully in code (coloured room light, never black; hero illustration + big light headline; small coloured app line; white pill + outlined pill buttons; others blur/dim at the edges; camera-refocus motion; time as a glowing ring). Don't invent own styles. Screens are still composed live, not scripted. Person rejected slide-to-buy and the dark/black look.
- Person's rule: keep ALL deliverables (plans, docs, code) in the GitHub repo THILAGRAJ/Intent-and-context-based-OS. No artifacts/cloud storage, nothing on their laptop.
- [[user-preferences]] Keep all deliverables in git via PRs; no artifacts or laptop files
- GITHUB HYGIENE (2026-11-24, person): keep GitHub clean. Delete old videos/releases/assets and stale branches; keep only the latest APK and video.
- CHECKS & BUILDS (2026-11-26, person): "dont use sandbox of github" for checks: run tests locally in the thread and merge on those (after reviewer approval). But "dont do anything on this machine" for installs (no Android toolkit in thread env). APK: "build in github for now if it is available".
- REPO PUBLIC (2026-11-28, person: "okay..make it public"): the private-repo free Actions allowance ran out for November; secrets scan found no keys; person chose to make the repo public so builds are free. Person was upset an earlier reply said builds were free: always warn about costs/limits up front.
- [[live-emulator-testing]] Person tests the APK live in a browser via the try-phone-live workflow (free); Codespace deleted, never suggest it
- TESTING (2026-11-24, superseded 2026-12-08 by live-emulator-testing): person can't install Android Studio. Old browser test env = GitHub Codespace in testing/codespace/. Person tests builds themselves there; no videos wanted. Test as a non-root user with the real hostname before calling anything fixed.
- MOTION FEEDBACK (2026-11-24, person, unhappy with final demo): still stacked one below another, looks like cards/notifications, poor animations, feels like preplanned whole-screen steps. Wants: the important activity GROWS over time; on a priority change ONLY that piece slides/grows in and the lower-priority one slides out (old leader shrinks to whatever its lower priority deserves, no fixed corner); the rest stays steady. Study the reference videos.
- SEPARATION + CLARITY (2026-11-24, person, after PR #28): still looks like cards, not smooth, can't tell buttons from headings, looks like ONE app. Wants visible separation showing the activities come from different apps (but not boxy cards). Buttons and "Ask or say something" must actually work. Gestures should be fun and intuitive.
- TOKEN BUDGET (2026-11-17): person said "don't burn my tokens". ~1000 LOC/day cap (person's final number), one daily scheduled run, short replies. Timeline may slip; person is fine with that. (Person may ask for extra on a given day, e.g. 3000 on 2026-11-18 and 2026-11-19; approved going over on 2026-11-24.)
- Review: separate reviewer thread ("Review each demo PR before merge") must approve each PR before merge.
- PRIORITY: demo first — show Fabric working with 3-4 existing apps, before deep from-scratch protocol work.
- DEMO SCOPE (2026-11-19, person): watch NOT needed for demo; day 11 dropped to later.
- APK (2026-11-19, person): wants downloadable APK for Nokia, tested in emulator first, plus a plain guide to run it in an emulator themselves.
- SCREEN CONCEPT (2026-11-19, person, after repeated frustration): a screen for multitaskers. Today's phones give each app the full screen; Fabric doesn't. Many activities share one seamless screen, sizes changing dynamically. NOT notifications, cards, rows or text summaries, and NOT literal app screens resized and tiled either: Fabric REDRAWS the whole screen, incorporating live elements from multiple apps (moving map, playing reel, product photo/price/Buy, notes, feed posts) for multiple activities, at varying sizes and free shapes (not necessarily square), no hard borders (but see SEPARATION above). Hub decides moment to moment which activities show and their size/shape by urgency; done/irrelevant ones disappear and others take the space. No fixed shrink ladder. Hub decides everything; devices only paint (shared Rust painter; effects degrade on weak devices; hub-drawn frames for very weak devices later). Code must be production-grade foundation, not demo throwaway. Check output against this before sending anything.
- VIDEOS (2026-11-18, person's words): "those videos are for references" — not targets to match moment by moment. No pre-built/scripted scenes; every screen generated dynamically at runtime. Only test inputs (context/events) may be scripted. (See DESIGN = SAMPLE VIDEOS: the visual style should match them.)
- DEVICES (2026-11-17): devices are real, not browser windows (browser = dev simulator only). Laptop/TV/watch plans: Fabric replaces the OS.
- PHONE (2026-11-18, person's choice): NOT buying a OnePlus. Phone is a Nokia 5.4 (bootloader not unlockable). Fabric runs on it as an Android app (thin shell rendering Fabric screens, talking to hub), Android stays. Keep core shared so a wiped-phone image stays possible later.
- Architecture decision (2026-11-17): build on Linux now, but Fabric must be kernel-agnostic (platform abstraction layer) so any kernel can replace Linux.
- Core concept (person's words): Fabric is NOT a card UI. It generates whole dynamic screens from current usage, anticipated future needs and context.
- Philosophy: next-gen, first-principles product; own protocols/specs (like MCP); existing libraries not required. Exception: crypto built on audited primitives.
- Languages: Rust everywhere; Zig for second spec impl; Kotlin thin Android shell now needed for Nokia; Python offline only.
- Fully AI-built/tested/deployed/monitored; "you decide how". Own Fabric VM. Design doc is input, not spec.
- Person chose "AI merges" after CI + AI review; reviews only at checkpoints. Not deeply technical: explain in plain language.
- AI models: do NOT run locally; use Ollama-hosted models over the network (endpoint URL/key TBD; person will provide). Hub needs no GPU.
- Weft language dropped: replaced by an AI-generated "app description" data spec; fixed Rust rules enforce safety.
- Hardware: person is procuring a mini PC (16GB); use simulated devices until then.
- [[fabric-review-process]] How demo PRs are reviewed (APPROVED as review comment) + open review follow-ups

---

## project-fabric-build

Goal: implement "Fabric", the intent/context-based personal OS from Thilagraj's design doc, step by step via PRs in THILAGRAJ/Intent-and-context-based-OS (base branch master; was empty at start).

Where things live (PR #1): docs/PLAN.md, docs/design/fabric-design.md (design doc as Markdown), docs/design/scenes.md + docs/design/videos/ (5 concept videos: cab, office, home, gaming, airport = acceptance scenes), docs/adr/.

Decisions, all 2026-11-17 by Thilagraj:
- ADR 0001: Linux now, kernel-agnostic. All OS access via core/platform traits, Linux impl only in core/platform-linux, conformance suite for ports.
- ADR 0002: NOT a card UI. Composer generates whole screens per moment across the person's device ensemble (context + anticipation + break-point Gate + focus-pull transitions). Design doc card layouts (4.x, 10.2) superseded.
- ADR 0003: first principles, spec-first like MCP. Own specs: FE encoding, FIT identity, FH handshake, FWP wire, FD discovery, FDM data/sync, FSF store, FCP capabilities, FAM app model + own Fabric VM, Weft/Moment, FSP surface, FIP intent/plan, FMI model interface, FUF updates. Only audited crypto primitives (no home-made ciphers). Core deps: Rust std + audited crypto + test tools; own async executor. Existing apps/services (MCP, HTTP, Matter, browsers, open-weight models) only via edge adapters.
- ADR 0004 languages: Rust for core/VM/composer/renderer/FMI/kernel(no_std)/firmware; Rust app SDK first; browser presenter Rust->Wasm + thin TS; Kotlin/Swift thin shells; Python research only; Zig for second spec impls. Criteria: fastest, lightest, modern, future-proof.
- Design doc is AI-generated input, not a spec; think product/user-first, rename freely.

Plan phases P0-P9 are in docs/PLAN.md (after the demo Stage 0).

Later decisions (2026-11-17): ADR 0006 no local models, all models hosted via Ollama (Health never sent to models). ADR 0007 Weft language retired, replaced by Fabric App Description (FAD) data spec; AI composes, fixed Rust rules gate.

Current mode (person's rule, 2026-11-17): DEMO FIRST, then P0-P9. One step per day, ~1000 lines of code (excl. tests), then stop; timeline slip is fine; save tokens, keep daily reports 1-2 lines, don't regenerate big docs. Stage 0 = D1 hub+simulated devices, D2 Moment model+composer, D3 screens+motion, D4 app connections (Open-Meteo, OSRM, TheMealDB, mock ride/groceries), D5 actions+confirm+Timeline undo, D6 cab ride + evening-at-home scenes, D7 optional AI composer via Ollama. DEVICES ARE REAL HARDWARE (person, 2026-11-17): phone/laptop/TV/watch have their original OS removed and run a "Fabric image" (minimal mainline Linux + Fabric as the only program, DRM/KMS + evdev, one shared Rust renderer; watch = PineTime Rust no_std over BLE). Browser page = dev simulator only. Code lives in demo/ (std-only Rust). Daily scheduled task "Fabric daily mini-stage" at 9:37 AM IST (paused since 2026-11-24).
Status (2026-11-18): D1-D7 merged (PRs #2,#3,#5,#7,#8,#9,#10). D5 = images/ + demo/init (CI builds 5 images, boots QEMU TV that joins hub). D7 = demo/hub/src/apps (FAD validator, curl for HTTPS). Secure link (#12) and D8 actions (#13) merged 2026-11-18. D9 (scene replay from recorded inputs in demo/hub/scenes/*.events, scene checks, D8 follow-ups) merged as PR #14. Next after D9: D10 AI composer, D11 PineTime watch. Rule: merge only after review thread posts APPROVED and CI green. pmOS key pinned in images/keys.

Why: person wants a next-gen product, not a reassembly of existing tech, and wants to see it working on 3-4 scenes before foundations. How to apply: AI may merge PRs to master after strict CI + independent AI review pass; person reviews at checkpoints.

Phone plan change (2026-11-18): Nokia 5.4 with Android kept; a thin Android shell app hosts the shared Rust device core and renderer. The OnePlus image recipe stays in repo as an optional future path.
2026-11-19: PR #15 = Android shell (demo/android, NativeActivity via raw NDK FFI, build-apk.sh, CI 'android' job), device core now lib.rs, FABRIC_SCENE default none, unpair closes live links. Carry over: Noise fixed-key vector, zeroize secrets, phone soft-keyboard text.
2026-11-19 later: merged #16 (typing + phone-app release workflow), #17 (emulator test + docs/try-the-phone-app.md), #18 (D10 AI composer, needs person's Ollama URL/key via FABRIC_OLLAMA*). APK published at releases/download/phone-app/fabric.apk. PR #19 = pairing by typed one-time code (SPAKE2, port 7878, `fabric-keys invite`). Watch (D11) dropped from demo. Person asked about online emulators: suggested Appetize.io (can't reach hub) and offered a CI-recorded video.
2026-11-19 (later): #20 recorded demo taps (Buy/Confirm/reel/ask via logged targets), #21 phone visual redesign (Inter font at 1-3x, Task/Item `form` field, render/src/hand.rs). Person had said app looked too simple vs reference videos. Review follow-ups for #21: protocol version in Hello, real OSRM route on map, mkfont u8 asserts, APK +2.5MB font.
2026-11-19: PR #22 (shared screen: hub shares per activity in space.rs, share-based layout + live surfaces, 0.7 s morph, `morning` scene, 150 s emulator video) and PR #23 (stay above Android nav bar via content rect; emulator check fails if app loses focus) merged. Follow-ups: keyboard covers Ask row while typing; status bar/landscape insets.

---

## user-preferences

Keep all deliverables (plans, docs, code) in git in THILAGRAJ/Intent-and-context-based-OS via branch + PR. Do not create Claude Docs/Artifacts or write files to their laptop. Also show plan content as text in chat when asked. Why: said on 2026-11-17: "push everything to git..dont store anything in your cloud or in my laptop". How to apply: write Markdown under docs/ in the repo and open a PR; reply with the PR link.

- 2026-11-17: Person objected to logic in HTML/JS ("why is html and all is still there?"). Browser device screens must be Rust; only a bare HTML shell plus tiny JS glue (no layout/decision logic) is allowed.
- Screens are NEVER pre-built or scripted per scene (person, 2026-11-18). Only context/events may be recorded and replayed for tests; the engine composes every screen at runtime. The concept videos are references for feel only, not acceptance targets; success = sensible screens generated from context.
- 2026-11-24: keep GitHub clean — only the latest APK/video release; delete old CI artifacts/videos and stale branches. Daily run paused (trigger disabled) until person gives feedback on final demo.
- 2026-11-24 (person): "everything should be fluid yet aesthetically placed". Also rejected words drawn left-aligned in an invisible rectangle. Shape engine now: curved borders (flow), arrangement picked by an aesthetic score (scene::beauty), leader can sit anywhere, words centred in their shape.
- 2026-11-26 (person): "dont use sandbox of github" + "but we can merge our code..right?" → don't depend on GitHub Actions runners (billing blocked at the time). Run CI's steps locally (fmt, clippy -D warnings, test, aarch64 device check, android check, images/build.sh link) and merge on those plus reviewer approval. Docker/emulator/APK steps can't run in the cloud sandbox (no docker, KVM or SDK).
- 2026-11-26 (person, when Claude started installing Android tools in the cloud sandbox): "dont do anything on this machine". Don't install/build heavy toolchains in the cloud container. APK build location asked via decision card (GitHub for APK only / person's computer / wait).

---

## code-quality-rule

Person (2026-11-19, "again write the code in a way that this demo could be developed into a full fledged project"): demo code is the foundation of the real Fabric OS. General engines (scene/composition), not scene-specific hacks; clean module boundaries; kernel-agnostic; tests; reviewed PRs. Why: they've said it before ("again"); demo throwaway code wastes the build. How to apply: design each feature as the general mechanism (any activity, any form, any device), keep cab-ride specifics only in recorded inputs/app descriptions.

HARD RULE (2026-11-24, person's words): "dont make incremental changes ever..make structural changes at approprirate places wherver essential". When something looks wrong, find the model or layer that causes it, and change that. Don't patch symptoms one screen at a time. Example: the person rejected the side-by-side tiles ("why is it put side by side like rectangles..is this the most creative you can organize"). The cause is the placement model, which cuts the screen into rectangles. Blur and fit tweaks don't fix it.

---

## fabric-review-process

A separate reviewer thread ("Review each demo PR before merge") reviews every Fabric PR; the builder merges only after it posts APPROVED. GitHub forbids a formal APPROVE (PRs are under THILAGRAJ's own account), so the verdict is a review COMMENT starting "Verdict: APPROVED" or "Verdict: CHANGES NEEDED" (commitID = full SHA). Review = diff only, rebuild + test locally, fit with docs/PLAN.md and ADRs; reply to the person in 1-3 plain lines.

HARD RULE (person, 2026-11-24): phone screens must show NOTHING like notifications, squares, rectangles or cards; must look flowy/dynamic like the reference videos. Reject any visual PR breaking this even if the code is fine. Check renders (release phone.png, preview/snapshot), not just code; straight-edged mosaic tiles count as rectangles. ALSO (2026-11-24, person rejected #33's first layout after reviewer approved it): splitting the screen into side-by-side rectangular regions/columns IS rectangles even if blurred, borderless or softened. Judge the overall arrangement, not just edges. Full-width bands stacked top-to-bottom (a feed) also fail; real layers must overlap with z-order depth. AMOEBA (2026-11-24, person): no fixed pattern; reject bands, columns, stacking, grids, or any repeating placement pattern.

HARD RULE (person, 2026-11-24): never accept incremental/per-screen patches; changes must be structural at the right layer (composer/layout model). Reject tweak-on-tweak PRs.

SECRETS HARD RULE (person, 2026-11-25): no key, password, token or OTP may ever be seen by the AI model, Claude or the phone app; check prompts, logs, screens, cause line, files, git, process list. Live-app prompts must also respect ADR 0006 data classes (no Finance, minimised Personal).

MCP rule: server annotations (readOnlyHint) are never trusted; only the app file's mcp_reads may run without Confirm.

Standing safety checklist for screen PRs: Confirm shows its facts + both Confirm/Cancel; Undo reachable for UNDO_SECS; Tip/Buy go through Confirm (Money); linking lines from fixed rules, never model text; pictures never reach the AI; layout only from Screen data at runtime (no pre-built scenes).

Reviewed and approved: PRs #2-#32, #36-#43, #46, #47. #33 later CHANGES NEEDED (person rejected column layout). EXCEPTION (2026-11-24, person): the amoeba shape-engine PR merged on green CI so the person could test it; reviewed after the merge with follow-ups.

Open follow-ups:
- #38 live apps: sealed sign-in field must open the Android IME as password/no-suggestions when a Kotlin shell lands; #39 set_alarm should ask first; #40: disclose location to OSM/OSRM, attach real-route render. #43 in-app video player: playback + look unverified on device.
- #33 shape engine (merged on green): cells invisible + text in upright inner() rects still reads as top leader + 2 columns; make shapes visible, curved borders, words follow both edges, vary leader spot, share() cost on device.
- Hello link protocol version handshake (Item gained form/share/role/pieces/heat): overdue.
- Secure link minors (Noise test vector, zeroize, hub images).
- APK signing secrets FABRIC_APK_KEYSTORE(+_PASS) not yet added by person; verify Nokia soft keyboard.
- mkfont.py u8 asserts; link() targets ~43px; actions() may drop Cancel when narrow; Calm last_activity shared across devices; device-side image cache; sha256 pin for Android cmdline-tools in Codespace.

---

## fabric-core-ui-concept

Person (2026-11-19): 4-5 tasks/apps run in parallel; each has its own separate live screen (the app's own surface: ride map, playing reel, shop product, feed), and all are stitched together and shown as ONE interface. Space is allocated by context/urgency and changes over time: e.g. as the Uber drop nears it takes a bigger space and the others converge into smaller space around it, in whatever layout fits. When an action is taken / not needed, its surface is removed and the next activity (could be social media) takes that space.

Not everything is shown at once (person, 2026-11-19): Fabric decides moment to moment which activities appear at all, which leads, how many fit and their sizes; others are hidden and brought back when context calls for them.

The person explicitly does NOT want an "expanded notification system" (how the hero + list phone build of PR #21 felt to them).

Gap found 2026-11-19 comparing docs/design/videos/Fabric_cab_ride.mp4 with PR #22's phone: reference has NO tiles/boxes/gutters. The leader's visual (map, video glow, product photo) is a full-bleed backdrop and the other activities are text layers on that one scene, separated by space. It uses real images (shoe, runner, avatar), blurs what is out of focus, and Fabric-written copy that links activities ("the shoe in this video", "run mix lowered while the reel plays"). Shrinking means less detail (one-line strip, thumbnail), not a smaller box. Audio is a footer line.

AGREED DESIGN (person, 2026-11-19, recorded in docs/design/phone-scene.md): dark calm premium look, one large light headline, real images, glow/blur, no boxes/borders/pills; one scene with the leader's visual as background and others floating on it; Fabric-written linking lines; NO fixed shrink ladder; demo focus is the cab ride; videos set the feel, not pixel-perfect. (Later superseded: "black one is ugly", pill buttons from the videos wanted.)

D9c shipped (PR #25) but person (2026-11-19 5 PM IST) still sees 'notifications and cards'. Cause: non-leaders share one row template (icon+title+subtitle+right button) stacked by layout(); backdrop fades to black under the leader; 5-6 items shown. Fix: no rows; secondary items = one written sentence each in its own form placed in the scene; backdrop full-screen; max 3-4 others; button only on the one needing action.
CORRECTION (person, 2026-11-19 5:10 PM IST): not text lines either. Each activity must stay a LIVE APP SCREEN of its own (map, playing video, product page, notes, feed), just smaller, in a free-shaped space (strip, sliver, circle, soft patch — not necessarily square), blended into one screen without borders, sized by urgency.
REFINED (person, 2026-11-19 5:14 PM IST): NOT literal resized app screens either. Fabric redraws the WHOLE screen, composing ELEMENTS taken from multiple apps (map, video frame, product photo+price+Buy, notes, posts) for multiple activities at multiple sizes, changing over time into one seamless screen for multitaskers. Unlike phones where one app owns the full screen.
PLAN sent 2026-11-19 5:15 PM IST: app descriptions list "pieces" by importance (ride: ETA, map, driver, plate, Call; shoe: photo, price, Buy, facts); space share decides how many pieces and how big; one canvas with the map/leader glow behind everything; pieces placed freely; motion; check 4 moments (shoe, reel, standup, Gate 2) against reference frames; test fails if activities line up as a list.
LIMIT (person, 2026-11-19): human can't multitask 16 things; phone shows at most 4 activities (by screen size + human attention); rest stay ranked but hidden, return when priority rises.
CALM (person asked 2026-11-19): screen must not change every second. Priority computed each second, but layout changes only in steps — size changes only past a clear threshold, order swaps only when the newcomer stays clearly ahead for some seconds, all changes animate. Immediate only for touch, Now-level alert, arrival.
EMPHASIS + HUMAN WINS (person, 2026-11-19): between layout steps, show rising priority IN PLACE (countdown ticks, car moves, glow brightens, colour warms, bar fills) without moving layout. A deliberate touch on a small item makes it leader at once and protects it while in use; only Now-level breaks in, via the Gate.
GENERAL RULE (2026-11-19): scheduler gives each activity a continuous urgency 0-1 + a coarse level (lead / large / small / hidden, with hysteresis). Engine draws urgency the same way for ANY activity (glow strength, colour warmth, text weight; a time edge ONLY when the activity has a real deadline — person). Apps only supply data (deadline, progress, waiting-on-you). Focus lock for what the person is using.
FINAL DEMO (2026-11-19): this rebuild (pieces + scheduler levels + calm + focus lock) was the final demo. SHIPPED 2026-11-21: PR #26 merged; APK + phone.mp4 sent. Known: lower activities still stacked vertically; emulator pairing retried twice at video start.

---

## screen-motion-feedback

After watching the final demo video (PR #26), the person (2026-11-24) said it still looked like cards or notifications stacked one below the other, the animations were poor, and it felt like a series of preplanned whole screens advancing step by step.

What they want: as time passes, the important activity GROWS gradually (e.g. the ride grows as the car nears). When priority changes, ONLY the affected activity changes: the rising one slides or grows in, the lower one slides out. Everything else stays where it is. No whole-screen re-layouts and no vertical stacking. Why: the "calm" design (frozen shares, changing in 5-second steps) read as scripted screen swaps. How to apply: keep each activity in a stable place, change sizes smoothly, animate on the device, never reorder by rank. Get the person to agree to the plan before coding.

Reference-video takeaways (re-studied 2026-11-24): a change is a ~1 s focus shift with blur. The rising item grows from its own spot into the backdrop; the old leader steps back to whatever size and place its new lower priority deserves (person: NOT a fixed corner). Between changes, only live values tick in place. The cab's map is faint in the background all along and comes forward at arrival. One backdrop scene, not equal bands.

HARD RULE (person, 2026-11-24 6:17 PM IST): never anything that looks like notifications, squares, rectangles or cards, including tinted rectangular zones (mockup with tinted boxes rejected: "does the third look anything like second"). Wanted: flowy, dynamic shapes. Apps must still be visibly separate (app name, own colour light), and buttons must be clearly buttons.
Buttons (person: "call and buy look really basic, take inspiration from internet"): proposed glassy app-tinted capsules with icon+glow, slide-to-buy for money actions, coloured word+› for minor ones. Flowing mockup (light pools, curved seams) sent: history/flowing-mockup.png.
6:25 PM IST: person rejected flowing dark mockup ("black one is ugly", "why would he slide", wants fun + intuitive gestures). Video observations sent (room lit in leader's colour, illustrated hero, coloured kicker line names app, glowing ring timers, white + outlined pill buttons only where needed, others blurred at edges, refocus motion). New mockup history/mockup-from-videos.png + gestures (drag to centre = lead, flick away, pinch, hold; press-and-hold ring to Buy).
Later: person said "why cant you replicate the sample video design". Direction now = replicate the reference videos faithfully (no invented styles). PR #32 did the cab-ride layout: top glance strip, lit hero, app-kicker text passages, white pill main action, orb-only Ask.
After PR #32 (merged), person: "why is it one below the other still" and "dont match..it also depends on the situation..animation still choppy..maybe fast..dont understand which one i am focused on". So: don't copy video positions; placement must come from the situation (no fixed slots). Focus must be unmistakable (biggest/brightest, others dimmed) with a short why-line. Slower eased motion (~1.2 s). Codespace choppiness = 1.2 MB raw frames; compress. A "Spot" layout with fixed spots was a wrong direction.
7:35 PM IST: person rejected orbs ("orbs look ugly..it should be layered..to show the difference in activities..not flowing per se"). Plan: replace the rectangle-split layout with a composer that, each moment, picks the front activity, the layers behind it, and each layer's shape, depth and overlap from the situation. Layered sketch: history/layered-concept.png.
7:36 PM IST: person on the layered sketch: "you dont ever build a new design..looks very ugly". STOP inventing styles or hand-drawn concept sketches (orbs, blobs, sheets all rejected). Keep the reference-video look exactly. The fix is structural: an engine that generates the arrangement (overlap, depth, size, position from the situation), with no column/tile split. Show only pictures rendered by the running engine.
7:48 PM IST: person wants the app to behave "like an amoeba": activity spaces change shape with no fixed pattern. Proposed engine: each activity a living region sized by importance; regions push against each other and settle with curved borders (a field partition, not bands or a grid); swell and shrink smoothly; each text line's width follows the edge; video look kept.
CLARIFIED (7:50 PM IST): "i gave the amoeba for reference to make you understand". The amoeba describes BEHAVIOUR, not literal blob shapes. Plan: place each activity into the leader's scene's quiet areas (beside the picture, over its glow, corners, around the headline), overlapping softly and sized by importance, never stacked, in columns or templated. The reviewer also asked for overlap, z-order depth, and a test that fails on disjoint vertical stacks.
~8:15 PM IST: shape engine built (PR #33). render/src/shape.rs is a power diagram tuned to area = importance; layout anchors come from the situation; masks keep drawing inside each piece; words follow the slanted edge; the phone morphs shape to shape. The person asked to merge to master once CI is green; the reviewer reviewed in parallel. Known gap: the leader's content doesn't fill its piece (empty room below Buy). Then #34 (light and depth) and #35 (closer to the videos) merged = Stage 1.

---

## real-app-integrations (research, PR #37)

The person asked on 2026-11-25 to integrate real-life apps ("go through the whole universe of apps"). Research doc: docs/integrations/real-apps.md. Finding: most Indian apps have no public API (Ola, Rapido, Zepto, Blinkit, WhatsApp, PhonePe, Paytm; Uber is partner-only). The way in is the phone itself: NotificationListenerService (also unlocks MediaSessionManager), CalendarContract, location, intents/deep links (upi://pay hand-off). Notifications are a data source only and never shown as notifications. Proposed: a small Kotlin listener in the APK, a phone-to-hub link message, one general phone source in the hub, AI-written app descriptions as data. Recommended first four: what's playing now, rides and food delivery, messages with real replies, calendar plus weather. Swiggy MCP is free to build against on localhost; real use needs Swiggy's approval. Spotify dev mode needs Premium and allows 5 users.

---

## real-app-build

Person (2026-11-25) chose apps: Telegram, Swiggy, Splitwise, OpenStreetMap, YouTube, calendar, alarms, and Twitch as the LAST app. Use each app's own one-time sign-in only (no Fabric profile/keyring design now).

Blockers: Swiggy MCP production access invite-based (Builders Club form: redirect URIs, static IPs, privacy declaration; OAuth 2.1 PKCE, Streamable HTTP at mcp.swiggy.com/food and /im; India only). Telegram: person must create own api_id at my.telegram.org; unofficial-client accounts are watched, never bulk-send; app name can't say "Telegram" unless "Unofficial". YouTube: Data API ~100 searches/day free; playback via embedded player >=200x200, no overlays. Splitwise: API key/OAuth, non-commercial, conservative rate limits; settle-up = expense with payment=true. Twitch: Helix API needs a free app at dev.twitch.tv (account needs 2FA); chat read free, sending needs chat:edit; playback only via embed with a parent domain (served from the hub). OSM tiles/Nominatim/OSRM public servers: light personal use only.

DESIGN (person: "its just api links...ai will decide", "isnt what mcp does?"): NO hand-written per-app code. One generic engine; each app = a description data file listing its web API as MCP-style tools. Hub speaks MCP natively for apps with an official MCP server (Swiggy). AI picks tool + fills params from words, only tools listed; Money still asks first. Unavoidable code only: map painting, Telegram TDLib, Android calendar/alarm bridge, shared embedded video player. Approved ~3,500 LOC over the daily cap.

HUB LOCATION (person): hub stays on a separate server/computer ("a brain stored elsewhere"); phone and devices join over the same Wi-Fi for now. Don't build hub-on-phone. TDLib and curl run on the hub (Linux); phone-only things (calendar, alarms) go through a phone bridge over the link.

Merged: #38 (engine + Splitwise + sealed secrets), #39 (phone calendar/alarms via JNI), #40 (OSM maps, location.here, real route painting, scenes start at first device join, broken looks retry in 30 s), #41 YouTube, #42 Twitch, #43 (in-Fabric player, MCP client with mcp_reads allow-list, Telegram via TDLib dlopen libtdjson on the hub, conversational sign-in steps in telegram.json, keeps only api_id/api_hash, TDLib db key in vault app "tdlib"). Telegram unverified against real TDLib; hub image lacks libtdjson. Test APK id default dev.fabric.phone.latest ("Fabric latest"); milestones dev.fabric.phone.m_<tag>; Stage 1 stays dev.fabric.phone. #43 was merged on local checks while GitHub Actions was blocked. Remaining: Swiggy needs person's production access + OAuth PKCE; libtdjson in hub image; real-TDLib check.

---

## releases-and-cleanup

2026-11-25 (PR #36): person called the shape-engine master (3bd2949) "the first stage" and wanted it kept as a separate APK. Release `stage-1` is a permanent milestone. `phone-app` release = latest master build (APK + phone.png only; video recording removed, person wants no videos). New milestone: run phone-app.yml by hand with inputs milestone=stage-N, title, ref=<commit>. Use `stage-*` names: cleanup keeps only phone-app and stage-* releases. cleanup.yml (hand-run): deletes all Actions artifacts, every branch except master without an open PR (unmerged ones saved as tag archive/<branch> first), and releases other than phone-app/stage-*. Run it only when no thread has an un-PR'd branch. History survives deletion: git history kept; unmerged branches archived as tags.
2026-11-28: GitHub Actions runs failed in 4 s with no logs: the free plan's monthly Actions allowance for the private repo was used up. Person said "make it public" → repo made PUBLIC (after a secrets scan found none) so Actions builds are free. PR #45 merged (emulator test waits for ride to end, then feed). phone-app release republished from 39ad2b0. FABRIC_APK_KEYSTORE secret is NOT set: each build gets a one-off signing key, so installing over an older "Fabric latest" needs an uninstall first.

---

## codespace-testing (retired)

PRs #27/#29/#30 made a testing-only GitHub Codespace (.devcontainer/devcontainer.json + testing/codespace/), kept separate from product code. Without KVM it ran fabric-device in simulator mode behind nginx on port 8080. Lessons: test as a NON-ROOT user with a real-length Codespace name (nginx map_hash_bucket_size 256; temp paths under target/codespace). Branch deletion via git push was blocked (403) from the AI sandbox, so the person clicks "Delete branch". 2026-11-26: person's free Codespace hours ran out in 2 days (4-core machine left running); PR #44 made it 2 cores. 2026-12-08: person DELETED the Codespace because of pricing. Never suggest Codespaces again. Replaced by try-phone-live (PR #46).

---

## live-emulator-testing

Merged 2026-12-08 (PR #46). Replaces the Codespace. Free because the repo is public.
- Person: Actions → try-phone-live → Run workflow (password ≤8 chars, minutes default 60, max 330). After ~10 min the run summary shows "Open the phone" (noVNC) → Connect → password. Cancel the run to stop.
- Files: .github/workflows/try-phone-live.yml, testing/live-emulator/{start.sh,link.sh,README.md}. A PR touching them runs a 10-min self-check.
- Lessons from 7 tries: ubuntu-latest is 26.04; set ANDROID_AVD_HOME explicitly; apt can hang (timeout + NEEDRESTART_MODE=a); Cloudflare quick tunnels often 429 from GitHub IPs → link.sh falls back to Pinggy, then localhost.run (*.app.lhr.life, rotates); scrcpy 3.x needs --no-audio. Step logs are only readable after a job ends.
- PR #47 merged 2026-12-10: real_apps checkbox. Sign-ins ONLY from repo secrets FABRIC_SIGNIN_{SPLITWISE,YOUTUBE,TWITCH} + FABRIC_OLLAMA/_KEY/_MODEL, written to a 0700 folder read only by the hub (FABRIC_SIGN_INS → Runner::sign_in_given, files deleted). NEVER tell the person to type keys on the phone page (tunnel company can read VNC keystrokes). Tunnels run as user fabric-link; cloudflared pinned 2026.11.0 + sha256. Telegram not offered (needs typed code).
- Open nit: hide/relabel "Sign in to …" spots on the phone when FABRIC_SIGN_INS is set.
- Merges were asked of the person on a decision card.
