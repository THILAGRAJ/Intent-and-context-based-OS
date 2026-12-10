# Read this first (any AI working on this repo)

This repo is **Fabric**, an intent- and context-based personal operating system, built entirely by AI for one person, Thilagraj (GitHub `THILAGRAJ`). The work moved here from a Claude project that was deleted on purpose. Everything that project knew is now in [`docs/handoff/`](docs/handoff/). Read it before you change anything.

## Reading order

1. [docs/handoff/README.md](docs/handoff/README.md): what is where, and a 2-minute summary.
2. [docs/handoff/rules.md](docs/handoff/rules.md): **the person's hard rules, in their own words.** Breaking one of these is the fastest way to lose their trust.
3. [docs/handoff/vision.md](docs/handoff/vision.md): what Fabric is and what the phone screen must feel like.
4. [docs/handoff/design-history.md](docs/handoff/design-history.md): every design the person rejected, and why. Do not repeat them.
5. [docs/handoff/status.md](docs/handoff/status.md): what is done, what is open, what comes next.
6. [docs/handoff/build-test-run.md](docs/handoff/build-test-run.md): how to build, test, review, merge, release, and try the phone; secrets; costs.
7. [docs/handoff/architecture.md](docs/handoff/architecture.md): code map and pointers to the ADRs and plan.
8. [docs/handoff/memory-archive.md](docs/handoff/memory-archive.md): the old project's working notes, copied almost word for word, for anything the summaries above missed.

## The ten rules you must never break

1. **Everything lives in this repo**, delivered by branch + pull request. No cloud docs, no artifacts, nothing on the person's laptop.
2. **Never cards, notifications, squares, rectangles, tiles, rows, columns or stacked bands** on any screen. It must look flowy and dynamic, like the reference videos in `docs/design/videos/`.
3. **Never invent a new visual style.** Replicate the reference videos' look (coloured room light, never black; big light headline; illustrated hero; white and outlined pill buttons; others blurred at the edges; camera-refocus motion).
4. **Never make incremental per-screen patches.** Fix the cause in the right layer (engine, composer, painter).
5. **No pre-built or scripted screens.** Only inputs (events in `demo/hub/scenes/*.events`) may be recorded; the engine composes every screen live.
6. **Code is a production foundation**, not demo throwaway: general engines, clean boundaries, tests.
7. **No key, password, token or code is ever seen** by the AI model, by you, or by the phone app. Never ask the person to paste one in a chat or type one on the live phone page.
8. **Money, messages and deletes always ask first** (Confirm), and every action has Undo where it can.
9. **Warn about costs and limits up front.** Never call something free without checking.
10. **Plain language, short replies.** The person is not deeply technical. Save their tokens and time.

Every pull request gets an independent review before merge (see build-test-run.md). Ask the person before merging unless they have said otherwise.
