# Vision and core concept

## Fabric

One personal operating system that follows the person instead of the device. It knows who is using it and the context, and reshapes every screen around them, on a phone, laptop, TV, watch or car. A **hub** (a small computer at home, later a 16 GB mini PC, CPU only) is the brain: it holds the person's data, talks to apps and AI, and decides what every device shows. **Devices only paint** what the hub decides, with one shared Rust painter; weak devices drop effects, and very weak ones may later get frames drawn by the hub.

The original design doc is [docs/design/fabric-design.md](../design/fabric-design.md). It was written by an AI and is input, not a spec: names and parts can change when the experience needs it. Its card layouts (sections 4.x and 10.2) are superseded.

## The screen (person's concept, 2026-11-19, refined on 11-24)

Today each phone app owns the whole screen. Fabric does not. It is a screen for **multitaskers**:

- Several activities run at once (a cab ride, a shoe you're considering, a reel, a standup, a feed). Fabric **redraws the whole screen** every moment, composing live **pieces** taken from each app (the moving map and ETA, the playing video frame, the product photo with price and Buy, notes, posts).
- Each activity gets a **space sized by how much it matters right now** (urgency, deadline, what you touched, what's finished). The shapes are free, not squares. There are no hard borders, yet you can still tell the activities come from different apps (app name and its own colour of light).
- **At most about 4** activities on a phone. The rest stay ranked but hidden and come back when they matter. Finished or irrelevant ones leave, and others take their space.
- **Calm**: the important one grows gradually; on a real priority change only that activity moves (glides in and grows; the old leader steps back to whatever size its new priority deserves). Between changes, values tick in place (countdown, car on map, glow warms). A touch wins at once and is protected while in use; only "Now"-level urgency breaks in, at a natural break (the Gate).
- **Amoeba behaviour**: the arrangement has no fixed pattern. No bands, grids, columns, templates or top-to-bottom order. It comes from the situation each time.
- **Look = the reference videos** in [docs/design/videos/](../design/videos/) (described in [scenes.md](../design/scenes.md)): the room is lit in the leader's colour (never flat black); illustrated hero and a big, light headline; a small coloured line naming the app; white pill main button and outlined pill secondary; the others blurred and dimmed at the edges; changes feel like a camera refocus (about 1.2 s, eased); time shown as a glowing ring only for real deadlines; audio as a footer line; Fabric-written lines linking activities ("the shoe in this video").
- Focus must be unmistakable: biggest and brightest, the rest quieter, with a short line saying why it's in focus.

Not wanted, ever: notification lists, cards, rows, tiles, columns, stacked bands, "hero + list", literal resized app screens tiled together, invented styles (orbs, blobs, sheets). See [design-history.md](design-history.md).

## Apps

Existing apps are reached through their web APIs or MCP servers. No hand-written per-app code: one engine reads each app as a **data file** (its API calls as tools, sign-in, how answers map to what's shown), and the AI picks the tool and fills the words. Money always asks first. Apps chosen by the person (2026-11-25): Telegram, Swiggy, Splitwise, OpenStreetMap, YouTube, phone calendar and alarms, and Twitch last. See [docs/integrations/](../integrations/).

## Devices

- **Phone:** the person's Nokia 5.4 (bootloader locked). Fabric is an Android app (NativeActivity, Rust, no Java/Kotlin yet), Android stays. A wiped-phone image (OnePlus 6/6T recipe in `images/`) stays possible later.
- **Laptop, TV:** later, a minimal Linux image with Fabric as the only program (DRM/KMS + evdev). Recipes are in `images/`.
- **Watch:** dropped from the demo; PineTime firmware is planned for later (P6).
- Linux now, but kernel-agnostic: all OS access through the platform layer (ADR 0001).
