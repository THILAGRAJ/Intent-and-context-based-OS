# Handoff: start here

_Written 2026-12-10, when the person closed the Claude project that built Fabric so another AI could continue from this repo alone._

## Fabric in two minutes

- **What:** one personal operating system that follows the person across devices. It does not show apps one at a time. It **redraws the whole screen every moment**, mixing live pieces from several apps (a moving ride map, a playing reel, a product with Buy, a standup) at sizes set by what matters right now. See [vision.md](vision.md).
- **Who:** Thilagraj (GitHub `THILAGRAJ`), the only person on the project. Not deeply technical: talk plainly, keep replies short. Everything is built, tested and reviewed by AI.
- **Where it runs now:** a hub program on Linux (later a 16 GB mini PC), and a phone app on the person's **Nokia 5.4** (Android stays; bootloader is locked). The person tries the phone in a browser through a free GitHub workflow ([build-test-run.md](build-test-run.md)).
- **State:** the demo stage is done and released as `stage-1`. Real apps (maps, calendar, alarms, Splitwise, YouTube, Twitch, Telegram) are wired in as data files. The live browser phone works. See [status.md](status.md).
- **The hardest part has been the look of the phone screen.** The person rejected many layouts. Read [rules.md](rules.md) and [design-history.md](design-history.md) before touching anything visual.

## Files here

| File | What it holds |
| --- | --- |
| [rules.md](rules.md) | Every hard rule and preference, with the person's own words and dates |
| [vision.md](vision.md) | The concept, the phone screen model, the reference videos |
| [design-history.md](design-history.md) | Rejected designs, why, and the pictures in [history/](history/) |
| [status.md](status.md) | Done, open review follow-ups, what is next, waiting on the person |
| [build-test-run.md](build-test-run.md) | Build, test, review and merge process, releases, live phone, secrets, costs |
| [architecture.md](architecture.md) | Code map, ADRs, plan, key design decisions |
| [memory-archive.md](memory-archive.md) | The old project's notes, copied almost word for word |

## Other docs already in the repo

- [docs/PLAN.md](../PLAN.md): the build plan (Stage 0 demo, then phases P0 to P9).
- [docs/adr/](../adr/): decisions 0001 to 0007.
- [docs/design/fabric-design.md](../design/fabric-design.md): the person's original design doc (input, not a spec).
- [docs/design/scenes.md](../design/scenes.md) and [docs/design/videos/](../design/videos/): the five reference videos and their text description. **These are the visual target.**
- [docs/design/phone-scene.md](../design/phone-scene.md): the phone scene model. Note: its "dark" look was later rejected; see design-history.md.
- [docs/integrations/](../integrations/): real app research and how live apps work.
- [demo/README.md](../../demo/README.md), [images/README.md](../../images/README.md), [testing/live-emulator/README.md](../../testing/live-emulator/README.md).
