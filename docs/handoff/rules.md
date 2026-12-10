# The person's rules and preferences

Quotes are the person's own words (typos kept), with the date. Later rules win over earlier ones. Full context for each is in [history/transcripts/](history/transcripts/).

## How to work with the person

| Rule | Their words | Date |
| --- | --- | --- |
| Everything goes into this GitHub repo through branch + PR. No Claude Docs, artifacts, cloud storage, or files on their laptop. Show plan text in chat when asked. | "push everything to git..dont store anything in your cloud or in my laptop" | 2026-11-17 |
| Keep GitHub clean: only the latest APK and the `stage-*` milestones; delete old artifacts, videos and stale branches (archive unmerged ones as `archive/<branch>` tags first). | "clean up the old videso in git hub..in general keep the github clean" | 2026-11-24 |
| Save tokens. Short replies, about 1000 lines of code a day (tests not counted). Timeline may slip. They sometimes approve more for a day (3000 on 11-18 and 11-19; 3500 for real apps on 11-25; over budget on 11-24). Always say the line count before starting. | "dont burn my tokens..split the p0, p1....into various mini stages..and code only certain number of line" / "1000 lines*" / "i dot care if project shoots beyond timeline" | 2026-11-17 |
| Always warn about costs and limits up front. They were upset when a reply said builds were free and then the GitHub allowance ran out. | (see transcripts 00, 2026-11-26) | 2026-11-26 |
| They are not deeply technical. Explain in plain language. | | 2026-11-17 |
| AI builds, tests, deploys, monitors, and decides how. | "this is fully going to be ai build, test, deploy and monitor..you decide how it is going to be built" | 2026-11-17 |
| Every PR is reviewed by an independent AI reviewer before merge. | "did you cross check the code/ review the code..spawn separate threads.." | 2026-11-17 |
| Checks: run CI steps locally and merge on those plus reviewer approval; do not install heavy toolchains (Android SDK, Docker) in the AI's own machine. Build APKs on GitHub. Since the repo went public (11-28), GitHub Actions is free and also usable. | "dont use sandbox of github" / "dont do anything on this machine" / APK: "build in github for now if it is available" | 2026-11-26 |
| Never suggest GitHub Codespaces again (they cost money; the person deleted it). Use the free `try-phone-live` workflow. | "i deleted codespace because of pricing issue." / "give me free virtual testing options" | 2026-12-08 |
| The person tests builds themselves; they do not want recorded videos. | "dont give the video.." / "i will test it" | 2026-11-24 |
| Never ask for a key, password, token or code in chat, and never have them typed on the live phone page. No AI model, no Claude, and not the phone app may ever see a secret. | "there are multiple security vulnerabilities here..i am going to depend on external AI..it cant see my passwords neither are you.." "and my fabricapp" | 2026-11-25 |
| No new sign-in or identity designs for now; use each app's own one-time sign-in. | "dont do these designs.." | 2026-11-25 |
| Repo is public so Actions builds are free. | "okay..make it public" | 2026-11-28 |

## Product rules

| Rule | Their words | Date |
| --- | --- | --- |
| **Not cards.** Fabric generates whole dynamic screens from current use, anticipation and context. | "this is not cards..it creates dynamic screens according to the current usage..futurure anticipation, context,..everything" / "this is not a fixed card.." | 2026-11-17 |
| Next-gen, first principles, own protocols (like MCP). Existing libraries not required (crypto only from audited primitives). | "whatever is required we will develop everything from scratch (like mcp protocol from anthropic). this is a next gen product" | 2026-11-17 |
| Linux now, but any kernel must be replaceable. | "okay do it on top on linux for now..but it should be flexible in way that..any kernel can be replaced" | 2026-11-17 |
| Languages fast, light, modern, future-proof (chosen: Rust; Zig for second spec implementations; thin Kotlin shell only if needed; Python offline only). | "make sure the language is fastest, lighest, support future realeases..and development..basically should be forward looking and it should be fairly modern" | 2026-11-17 |
| No local AI models. Use Ollama-hosted models over the network (address and key from the person, as GitHub secrets). The hub needs no GPU. | "dont run anything locally..we will use ollama directly to host ai m[odels]" | 2026-11-17 |
| Demo first: show Fabric working with 3-4 existing apps before deep protocol work. | "first i want to see my product to 3 -4 existing and doing what i visioned in videos" | 2026-11-17 |
| Devices are real hardware, not browser windows (the browser is only a developer simulator with no logic in HTML/JS). | "i never said it is a browser window..it is a actual phone.." / "why is html and all is still there?" | 2026-11-17 |
| Phone = Nokia 5.4 (bootloader locked). Not buying a OnePlus. Fabric runs as an Android app, Android stays. | "we are not going to buy oneplus" | 2026-11-18 |
| Watch not needed for the demo. | "id ont think watch firmware is needed for demo" | 2026-11-19 |
| **Videos are references.** Nothing is scripted or pre-built; every screen is generated at runtime. Only inputs may be recorded for tests. | "those videos are for references" / "are this decided dynamically and built dynamically..why are you creati[ng]..." | 2026-11-18 |
| Demo code must be a foundation for the full product. | "again wirte the code in a way that this demo could be developed into a full fledged rpoject" | 2026-11-19 |
| The hub decides everything; devices only paint. Hub lives on a separate computer ("a brain stored elsewhere"); devices join over the same Wi-Fi. | "hub is like a brain that is stored elsewhere and hosted on a server kind of env...for now phone and other devices connected via same wifi" | 2026-11-25 |
| App integrations: no hand-written per-app code. One engine; each app is a data file of its API, the AI picks tools. | "ideally ai should work in the background..right?? by sending the relevant request directly through apis and getting data from apis building the front end ourselves..?" | 2026-11-25 |

## Screen rules (the most important part)

| Rule | Their words | Date |
| --- | --- | --- |
| A screen for multitaskers: many activities share one screen, each taking its own space, sized dynamically. Not a notification list. | "currently, it is an expanded kind of notification system...i dont want that..4-5 tasks running in paralled..so each have separate screens but all of them are stiched together and shown as a single i[nterface]" / "our screen is for multi taskers..many activties takes up the screen sapce..dynamically modifies the siz[e]" | 2026-11-19 |
| An activity's space need not be square. | "you have to show it as a app or screen but it takes its own small space..that doesnt necessaryily be a square" | 2026-11-19 |
| At most about 4 activities on a phone. | "when there is 16 things in the priority it can show only 4 based on the screen real estate..and human interaction" | 2026-11-19 |
| No fixed shrink ladder. | "full, then two lines, then one line, then hidden shouldnt necessarily follow this rule" | 2026-11-19 |
| A time edge only when there is a real deadline. | "i dont think you can givetime for everything time in uber makes sense because car will be coming in that time" | 2026-11-19 |
| The important activity grows over time; on a priority change ONLY that one moves; the old leader shrinks to what its lower priority deserves (no fixed corner). | "with the time..i told the important action probably should grow..if thre is priority change..only that should..." / "he old leader shrinks into a corner -- shrinks to less priority" | 2026-11-24 |
| **HARD RULE: nothing like notifications, squares, rectangles or cards. Flowy and dynamic.** Includes side-by-side rectangular regions, columns and stacked bands even when blurred or borderless. | "Make it a hard rule: i dont want to see anything like notifications, squares, rectabgles, cards..i want to see something flowy, dynamic.." / "why is it put side by side like rectangles..is this the most creative you can organize.." / "why is it one below the other still" | 2026-11-24 |
| **HARD RULE: no incremental changes.** Structural fixes in the right layer. | "dont make incremental changes ever..make structural changes at approprirate places wherver essential.." | 2026-11-24 |
| **Never invent a design. Enhance the sample videos' design.** | "you dont ever build a new design..looks very ugly" / "just enhance the designs from the sample videos" / "why cant you replicate the sample video design..can you do that in the code" | 2026-11-24 |
| Not a black/flat dark look; no slide-to-buy; gestures fun and intuitive. | "why would he slide..make fun gestures as well as intuitive..black one is ugly" | 2026-11-24 |
| Placement depends on the situation, not copied positions. Focus must be obvious. Motion slower and smooth. | "dont match..it also depends on the situation..the animation is still choppy..i dont know may be fast..i still dont understand which one i am focused ion" | 2026-11-24 |
| Activities must look like they come from different apps (separation, but not boxes). Buttons must look like buttons. | "It looks like a single app..didnt i say there should be some sort of separation..to indicate these all diff[erent apps]" / "I dont know what is button and what is heading" | 2026-11-24 |
| Buttons should look good, take inspiration. | "why call and buy buttons look really basic..cant you not take any inspiration from internet.." | 2026-11-24 |
| Use space well: space by priority, no empty areas, no equal tiny sizes. | "there is a whole lot of space..it puts all of it in the same priority and very small..it snot efficiently using the screen" | 2026-11-24 |
| Typographic hierarchy even in small areas. | "Even within the less space there could be multiple fonts styles in multiple sizes conveying messges" | 2026-11-24 |
| Layers, not orbs. | "orbs look ugly..it should be layered..to show the difference in activities..not flowing per se." | 2026-11-24 |
| **Amoeba** = behaviour (the arrangement changes shape with no fixed pattern), not a blob visual. | "have you hear about amoeba..it changes shape and those shapes dont ahve any particular patttern..i want the app to behave that way" / "i gave the amoeba for reference to make you understand" | 2026-11-24 |
| No text left-aligned in an invisible rectangle. | "the contenet..itself is left aligned..fixes itself somewhere makes a invisible rectangle" | 2026-11-24 |
| Reading or playing has no Undo (only actions that change something). | "how can the read my update will have undo.." | 2026-11-24 |
| Must look layered and rich, not plain. | "why does that not look like the sample design or some good design it looks very plain" / "i dont see any layering in desing..itys very plain" | 2026-11-24 |
| Stage 1 accepted as "close enough", then 6 improvements asked and merged (#35). | "from the picture it is close enough..you tell me what can be imporoved" / "do all these changes including 5 and 6" | 2026-11-24 |

## Safety rules (from the reviewer, agreed)

- Confirm always shows its facts and both Confirm and Cancel. Money (Buy, Tip) always goes through Confirm. Undo reachable for a while after actions that change something.
- Linking lines on screen come from fixed rules over app data, never free text from a model. Pictures never reach the AI.
- MCP server hints (like readOnlyHint) are never trusted; only an app file's `mcp_reads` list may run without Confirm.
- Data classes (ADR 0006): Health is never sent to a model; Finance withheld; Personal minimised.
