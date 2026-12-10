# The phone screen: one scene (agreed 2026-11-19)

> **Partly superseded (2026-11-24):** the "dark" look and "no pills" below were later rejected. The room is lit in the leader's colour (never black) and the videos' white and outlined pill buttons are wanted. See [handoff/design-history.md](../handoff/design-history.md).

Agreed with the person after comparing `videos/Fabric_cab_ride.mp4` with the D9b phone, which still read as a grid of boxes. The videos set the feel, not a pixel-for-pixel target.

1. **Look.** Dark, calm and premium, with one large, light headline. Real images (the product, a frame of the video, the driver's photo), soft glow and blur. No boxes, borders or pills anywhere.
2. **One scene.** The leading activity's visual (the ride map, the playing reel, the product) fills the whole background. The other activities float on it, mostly as text, separated by space rather than containers. Fabric writes lines that link activities, such as "the shoe in this video", "run mix lowered while the reel plays" or "reel saved for lunch".
3. **No fixed shrink ladder.** Fabric picks each activity's form in the moment, from what the activity is and what the person needs from it now: a full view, a thumbnail, an icon with a number, a progress ring, a single word, part of another activity's line, or nothing at all. Something losing focus may blur away.
4. **Demo focus: the cab ride.** The drop-off grows as it nears. The shoe is bought and slides away. The reel takes the space and the music dips. The ride ends with tip and rate.

Still true from D9b: the hub decides moment to moment which activities appear, which leads and how much of the screen each one gets, and changes animate. What changes is how that space is drawn: one scene instead of tiles.

## How it is built (D9c)

- **The hub decides; devices paint.** `hub/src/scene.rs` gives each shown activity its part (stage, block, line, glance or ambient, and whether it joins the stage's view). `hub/src/weave.rs` writes the linking lines. Both are general rules over task data and know nothing about any one scene or app. A device draws the decision with the shared painter (`render/src/scene.rs`), and `fabric-demo-hub snapshot` draws the same with no device at all, which is also where hub-drawn screens for very weak devices will start.
- **Pictures come from apps at runtime.** An app gives a picture's name with its activity, and the hub sends the picture (QOI, `render/src/image.rs`) to each device once, before the first screen that shows it. The demo's stand-in apps have theirs bundled (`hub/assets`).
- **Weaker phones** time their own frames. A phone that keeps falling behind turns off glow and blur and keeps the same scene.

Constraints from review:

1. Linking lines come from fixed rules over task data, never free text from a model.
2. Pictures come from app data at runtime. The driver's photo, like every picture, never reaches the AI composer.
3. "No boxes" still keeps Confirm's facts and buttons clear, and Undo reachable: a question to confirm is always a block with large touch targets, and a finished activity keeps its line while it can be undone.
4. Tip is a Money effect, so it goes through Confirm like any purchase.
