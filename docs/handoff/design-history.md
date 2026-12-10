# Design history: every rejection and what was agreed

The phone screen took many rounds. Each row says what was shown, the person's exact words, why it failed, and what changed. **Read this before any visual work.** Pictures are in [history/](history/); every picture there is a past attempt, **not a target**. The only visual target is the reference videos in [docs/design/videos/](../design/videos/). Full conversations: [history/transcripts/](history/transcripts/) (files 00 and 01 hold almost all of the design discussion).

## Timeline

| When (UTC) | What was shown | Person's words | Lesson / what changed |
| --- | --- | --- | --- |
| 11-17 | Plan used the design doc's "cards, parts, layouts" | "this is not cards..it creates dynamic screens according to the current usage..futurure anticipation, context,..everything" / "we are not going to create cards, this is a dynamic screen" | ADR 0002: screens are generated per moment, no cards. |
| 11-17 | Browser simulator with HTML/JS | "why is html and all is still there?" / "i never said it is a browser window..it is a actual phone" | Logic only in Rust; browser is a dumb developer simulator. |
| 11-18 | D9 plan to play scenes "from a scripted timeline, matching the videos moment by moment" | "are this decided dynamically and built dynamically..why are you creati[ng]..." / "those videos are for references" | Only inputs are recorded (`demo/hub/scenes/*.events`); the engine composes live. |
| 11-19 | PR #20/#21 phone: simple screen | "why the app design itself so simple..didnt i give the reference..this is not what i expected" | Visual redesign with Inter font and real forms (#21). |
| 11-19 | PR #21 hero + list | "currently, it is an expanded kind of notification system...i dont want that..4-5 tasks running in paralled..so each have separate screens but all of them are stiched together and shown as a single i[nterface]" | Shared screen sized per activity (#22). Picture: [reference-vs-phone.png](history/reference-vs-phone.png) (video vs the phone at that time). |
| 11-19 | Proposed fixed shrink ladder | "full, then two lines, then one line, then hidden shouldnt necessarily follow this rule" | Fabric picks each activity's form in the moment. |
| 11-19 | #22/#25 one scene with rows | "do you not still understadn you are wasting my tokens..why does it still loke like bunch of notifications and cards" / "you have to show it as a app or screen but it takes its own small space..that doesnt necessaryily be a square" / "again i dont want to be rectangular cards or notifications" | Pieces from several apps in one redrawn screen; max 4; calm steps; touch wins; time edge only with real deadlines. Final demo #26. |
| 11-24 | Final demo video (#26) | "it stilkl comes one below the other..looking like cards or notifications...the animations are not good..the important action probably should grow..if thre is priority change..only that should..." | Only the changed activity moves; it grows over time; no whole-screen steps. |
| 11-24 | Codespace build (#28-#31) | "this screen is again like cards..the animation is not smooth..I dont know what is button and what is heading..It looks like a single app..didnt i say there should be some sort of separation" | Visible app separation without boxes; real buttons; working Ask. |
| 11-24 | Mockup with tinted rectangular zones (picture not kept) | "does the third look anything like second..Make it a hard rule: i dont want to see anything like notifications, squares, rectabgles, cards..i want to see something flowy, dynamic.." / "why call and buy buttons look really basic" | HARD RULE recorded. |
| 11-24 | Dark flowing mockup with slide-to-buy ([flowing-mockup.png](history/flowing-mockup.png)) | "this is looking not good..why would he slide..make fun gestures as well as intuitive..black one is ugly..what are your observations in the smaple design video" | No black look, no slide-to-buy. |
| 11-24 | Mockup "from the videos" ([mockup-from-videos.png](history/mockup-from-videos.png)) | "are you kidding..why cant you replicate the sample video design..can you do that in the code" | Replicate the video design in code; no hand-drawn mockups. PR #32. |
| 11-24 | PR #32 video-style layout | "why is it one below the other still" / "dont match..it also depends on the situation..the animation is still choppy..i dont understand which one i am focused" / "how can the read my update will have undo.." | Placement from the situation (no fixed spots), clear focus, 1.2 s eased motion, no Undo for reads. |
| 11-24 | Next build | "It still looks like a single app..work on the right feels like left behind.." / "there is a whole lot of space..it puts all of it in the same priority and very small..it snot efficiently using the screen" / "Even within the less space there could be multiple fonts styles in multiple sizes" | Space by priority, content fills its area, typographic hierarchy. |
| 11-24 | Side-by-side regions ([four-moments.png](history/four-moments.png)) | "again..why is it put side by side like rectangles..is this the most creative you can organize.." / "dont make incremental changes ever..make structural changes at approprirate places wherver essential.." | HARD RULE: structural fixes only. The rectangle-splitting layout engine was the cause. |
| 11-24 | Three concepts: Depth, Orbit, Flow ([composition-concepts.png](history/composition-concepts.png)) | "orbs look ugly..it should be layered..to show the difference in activities..not flowing per se." | Layers, not orbs. |
| 11-24 | Hand-drawn layered sheets ([layered-concept.png](history/layered-concept.png)) | "you dont ever build a new design..looks very ugly" / "just enhance the designs from the sample videos" | **Never invent styles or sketches.** Only pictures from the running engine. |
| 11-24 | Layers engine (stacked top to bottom, not merged; [layered-engine.png](history/layered-engine.png)) | "have you hear about amoeba..it changes shape and those shapes dont ahve any particular patttern..i want the app to behave that way" / "your own image again puts eveything one below the other.." / "i gave the amoeba for reference to make you understand" | Amoeba = behaviour, not blobs. No fixed pattern at all. |
| 11-24 | First shape engine picture (PR #33) | "did you see the image..the contenet..itself is left aligned..fixes itself somewhere makes a invisible rectangle" | Words follow the shape's edges, centred; curved borders; leader can sit anywhere. |
| 11-24 | Shape engine after the text fix ([shape-engine.png](history/shape-engine.png)) | "why does that not look like the sample design or some good design it looks very plain" / "i dont see any layering in desing..itys very plain" | #34: the leader's light fills the room, others dimmer the further back, real depth. |
| 11-24 | Engine vs video ([video-vs-engine.png](history/video-vs-engine.png)) | "from the picture it is close enough..you tell me what can be imporoved" then "do all these changes including 5 and 6" | #35: thumbnails for every activity, bigger hero (40%+), quieter details, one warm light, leader floats over the others with a shadow, only the changed activity moves. **This became Stage 1.** |
| 11-25 | Stage 1 | "this is the first stage..keep it as a separate apk" | Release `stage-1` (commit 3bd2949). No later visual feedback has been given yet. |

## What is agreed now (Stage 1 baseline)

- The engine in `demo/render/src/shape.rs` (a power diagram tuned so each area matches importance; anchors from the situation; curved borders; words follow edges) plus #34/#35's light, depth and motion is the accepted starting point. Improve it structurally; don't restart with a new style.
- "Calmer colour, darker, one warm light" (#35) is about the video's dim room lit by the leader's colour. It is **not** the flat black look the person rejected.
- [docs/design/phone-scene.md](../design/phone-scene.md) says "dark, no pills". Both are superseded: the room is coloured light, and the video's white and outlined pill buttons are wanted.

## Known gaps the reviewer listed on the shape engine (not yet done)

Make shapes read as distinct apps without boxes; words follow both edges; vary the leader's spot; measure `share()` cost on the phone; fill the leader's piece (there was empty room under Buy). See [status.md](status.md).

## Before showing any visual change

1. Compare a picture **rendered by the running engine** with a frame of the matching reference video.
2. Check: no rectangles, rows, columns, bands or tiles; no text in an invisible rectangle; clear focus; clear buttons; apps visibly distinct; space used by priority; layered depth.
3. Say how many lines it will take before you build it.
