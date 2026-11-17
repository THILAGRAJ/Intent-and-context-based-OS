> **Note (2026-11-17):** this design document is AI-generated input, not a specification. Where it conflicts with the decisions in [docs/adr](../adr/), the ADRs win. In particular, the technology in sections 10.1, 10.2, 10.4, 10.10 and 10.13 (tokio, wgpu, WebAssembly components, Protocol Buffers over QUIC, Noise, Automerge, SQLite, llama.cpp or vLLM on devices, per-device card layouts) is replaced by ADRs 0002 to 0006, and screens are generated per moment rather than built from cards (ADR 0002).
>
> **Superseded concepts:** Fabric has no cards, parts or fixed per-device layouts, and no Weft language, compiler or checker. The "Surface engine" is replaced by the screen composer, which generates whole dynamic screens from the Moment (live tasks), context and anticipation (ADR 0002). Apps state facts in an app description, a data format with no layout (ADR 0007). Lenses and Spaces are the person's rule documents, not language constructs. Safety comes from fixed Rust rules that no model or app can override. Mentions of these older ideas below are kept only as history.

# Fabric — Market Research, Experience Design, HLD & LLD

Nov 10, 2026 · @Thilagraj Rajakrishan

## Summary

**Fabric is one personal operating system for every person and every
device** — like Windows or Android, but built around the person instead
of the machine. It recognises who is using it (a grandparent, a teenage
gamer, a child, a busy professional), understands their context, and
reshapes every screen around them, on any phone, laptop, TV, car, watch
or pair of glasses. The heavy work runs wherever is best — the person's
phone, a home or office hub, or the cloud — so even old and cheap
devices feel new. It is designed for real life, including distraction
and late-night scrolling, not an idealised user. Analysts expect home AI
hubs to go mainstream around 2028–2030 ([Futurum, Jun
2026](https://futurumgroup.com/insights/how-desktop-ai-hubs-could-deflect-over-56-23-twh-of-industrial-data-center-load-by-2035/)),
which gives a startup 18–24 months to build the platform first.

**How to read this document.** Investors: Summary, At a glance, and
sections 1–8, 11 and 12. Designers and developers: sections 3–7 for the
experience, 9–10 for the system design. Section 6 has animated screens
that play inside this document.

- **Demand:** real but early. Strong among privacy-minded prosumers,
  developers and small businesses; mass consumers follow when agents and
  home robots mature.

- **What kills this idea:** writing a new kernel and drivers for every
  device first, or building a gadget that tries to replace the phone.
  Fuchsia, Humane and Rabbit show both.

- **What wins:** join existing devices instead of replacing them; own
  the protocol, the experience and the app model; ship software first
  and our own hardware once people pay.

- **Working names:** Fabric (the whole system), Weft (the screen
  language), Canvas, Ask, Spaces, Lenses and Companion (the experience).

## At a glance: how Fabric works

<img src="./media/image1.png" style="width:6in;height:4.00893in"
alt="How Fabric works · 5 steps, 4 example people" />

How Fabric works · 5 steps, 4 example people

Every interaction follows the same five steps. Fabric works out who is
there, loads their profile (Lens, Space, style, data), takes their
request by voice, text, camera or tap, runs the work wherever is best
within their privacy rules, and shows the result on whatever screen they
are using.

## 1. Market research

The market will reward a **private compute hub that makes devices people
already own smarter**, and will be sceptical of a **new universal
operating system**. The same technology lands very differently depending
on how it is pitched.

### 1.1 How each audience will perceive it

| Audience                                | Likely first reaction                                            | What wins them                                         | Demand today                          |
|-----------------------------------------|------------------------------------------------------------------|--------------------------------------------------------|---------------------------------------|
| Prosumers, developers, home-lab users   | "Finally, my own AI box that all my gadgets can use"             | Runs local models, no per-token fees, data stays home  | High, and buying now                  |
| Small offices, clinics, schools, shops  | "Can it replace some cloud bills and keep client data in-house?" | One box, managed, predictable cost, privacy compliance | Medium, growing                       |
| Device makers (TVs, appliances, robots) | "Can we ship cheaper, thinner devices that borrow compute?"      | An SDK and a standard, not a competitor                | Low now, high after 2028              |
| Mass consumers                          | "Why do I need another box?"                                     | Only when agents and home robots need it               | Low until ~2028–2030                  |
| Investors                               | "Another universal OS? Another AI gadget?"                       | A clear wedge, early revenue, no new-kernel moonshot   | Cautious after the AI-gadget failures |

### 1.2 Demand signals

- **Analysts have named the category.** Futurum describes a home "AI
  hub" or "compute router" serving 10–15 active devices for heavy tasks,
  or 100+ low-frequency sensors, and says a heavy-use household could
  save \$400–\$1,000 a year in AI fees. It also says the category is too
  early for the mass market today and should arrive around 2028–2030
  ([Futurum](https://futurumgroup.com/insights/how-desktop-ai-hubs-could-deflect-over-56-23-twh-of-industrial-data-center-load-by-2035/)).

- **People already buy boxes for this.** Repeated Mac mini sellouts are
  read as AI prosumers buying hardware for local AI and always-on agents
  ([Futurum](https://futurumgroup.com/insights/how-desktop-ai-hubs-could-deflect-over-56-23-twh-of-industrial-data-center-load-by-2035/)).
  In 2026 UGREEN launched local-AI home servers
  ([JamesGames](https://www.jamesgames.com/Story/ugreen-rolls-out-local-ai-home-servers)),
  ZimaSpace showed a "ZimaOS Agent Computer" concept at WAIC
  ([ZimaSpace](https://shop.zimaspace.com/blogs/zima-campaign-hub/bringing-personal-ai-home-zimaspace-waic-2026)),
  and the startup Oki opened \$59 reservations for a \$1,799 local-AI
  home computer shipping in the US in December 2026
  ([RuntimeWire](https://runtimewire.com/article/oki-home-local-ai-computer-launch)).

- **Local-first software is growing fast.** Home Assistant passed two
  million active installations in 2025, up 28% on the year ([Open Home
  Foundation](https://www.openhomefoundation.org/blog/the-first-of-many-our-2025-annual-report/)).

- **Distributed multi-device OSes work at scale when an ecosystem backs
  them.** OpenHarmony-based devices passed 1.3 billion and HarmonyOS 6
  and 7 passed 85 million phones, tablets, cars and PCs by September
  2026 ([C114](https://m.c114.com.cn/w126-1317926.html)). Huawei's
  "Super Device" already pools nearby devices into one ([Huawei
  Central](https://www.huaweicentral.com/huawei-harmonyos-super-device-feature-support-models-list/amp/)),
  which proves the experience but only inside Huawei's world.

- **The surrounding markets are large.** MarketsandMarkets puts global
  edge computing at \$111.34B in 2026, rising to \$317.39B by 2031 at
  23.3% a year ([PR Newswire via
  Webull](https://www.webull.com.au/news-detail/15226022270100480)).
  Smart home estimates for 2026 range widely, from about \$96B to \$194B
  depending on scope ([Voxbooster
  round-up](https://voxbooster.com/blog/smart-home-statistics-2026),
  [GMI](https://www.gminsights.com/industry-analysis/smart-home-market)).

### 1.3 Competitors and what they teach us

| Player                                                                                                                                                                                                                      | What it is                                               | Strength                                | Gap we can fill                                                                                                                    |
|-----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------|----------------------------------------------------------|-----------------------------------------|------------------------------------------------------------------------------------------------------------------------------------|
| [Huawei HarmonyOS / OpenHarmony](https://www.huaweicentral.com/huawei-harmonyos-super-device-feature-support-models-list/amp/)                                                                                              | Distributed OS; nearby devices act as one "Super Device" | Huge installed base, proven experience  | Locked to Huawei and China; no neutral hub for mixed homes                                                                         |
| [Google Fuchsia](https://pbxscience.com/google-fuchsia-the-os-that-dreamed-too-big-and-delivered-too-little/)                                                                                                               | New microkernel OS meant to unify Google devices         | Clean design                            | Shipped only on Nest Hub; Google moved to a Linux-based Android/ChromeOS merge instead. Lesson: never start with a new kernel      |
| [Home Assistant](https://www.openhomefoundation.org/blog/the-first-of-many-our-2025-annual-report/)                                                                                                                         | Open local smart-home controller                         | 2M+ installs, huge device support       | Controls devices, does not lend them compute; we should integrate, not fight                                                       |
| NAS / home-server makers ([UGREEN](https://www.jamesgames.com/Story/ugreen-rolls-out-local-ai-home-servers), [ZimaSpace](https://shop.zimaspace.com/blogs/zima-campaign-hub/bringing-personal-ai-home-zimaspace-waic-2026)) | Storage boxes adding local AI                            | Hardware and retail channels            | Storage-first; no protocol that lets other devices offload work                                                                    |
| [NVIDIA DGX Spark](https://futurumgroup.com/insights/how-desktop-ai-hubs-could-deflect-over-56-23-twh-of-industrial-data-center-load-by-2035/)                                                                              | \$4,500 desktop AI computer                              | Raw AI power, cloud continuity          | Developer tool, not a household hub; could be our reference silicon                                                                |
| [Oki Home](https://runtimewire.com/article/oki-home-local-ai-computer-launch)                                                                                                                                               | \$1,799 local-AI home computer                           | Consumer framing around personal memory | Single-purpose; no multi-device compute sharing                                                                                    |
| [Humane AI Pin, Rabbit R1](https://www.digitalapplied.com/blog/ai-product-failures-2026-sora-humane-rabbit-lessons)                                                                                                         | Standalone AI gadgets                                    | —                                       | Failed: Humane raised \$230M, sold under 10,000 pins and was sold to HP for \$116M. Lesson: complement the phone, never replace it |

### 1.4 Risks

- **Memory prices.** AI data centres are absorbing DRAM: contract prices
  rose 90–95% in a single quarter in early 2026 ([TrendForce via
  AlgeriaTech](https://algeriatech.news/dram-memory-shortage-ai-data-centers-hbm-crisis-2026/))
  and relief is not expected before 2027–2028 ([Tom's
  Guide](https://www.tomsguide.com/computing/ram-price-crisis-2026-everything-you-need-to-know)).
  A hub needs lots of memory, so hardware cost is the biggest early
  risk. Mitigation: launch software on hardware customers already own.

- **Chicken and egg.** No apps without users, no users without apps —
  the trap that sank Fuchsia. Mitigation: expose standard interfaces (an
  OpenAI-compatible AI endpoint, file shares, Matter) so existing apps
  work on day one.

- **Big-tech entry.** Apple, Google, Samsung or NVIDIA could ship a hub.
  Mitigation: be the neutral hub for mixed-brand homes and offices,
  which none of them will build.

- **Single point of failure and security.** One box serving the whole
  home is a target. Mitigation: devices always fall back to local or
  cloud; strict pairing and sandboxing (see LLD).

- **Wi-Fi limits.** Offloading feels instant only on a good local
  network; Futurum ties the full vision to Wi-Fi 7/8.

## 2. Vision: computing that follows the person, not the device

**The most efficient design is not a single box but a personal compute
fabric**: one system that spans every computer a person can reach (home
hub, phone, car, office, nearby edge servers, cloud) and puts each job
wherever it runs best. Screens become windows into that fabric; the
person, their data and their ongoing work are the centre. Working name
for the whole system: **Fabric**. The home hub stays, but as its
strongest node, not the whole product.

### 2.1 Other ways to solve the same problems

| Approach                                                   | At home       | Away from home                                | Privacy                  | Cost to user                     | Buildable now?     | Verdict                                                             |
|------------------------------------------------------------|---------------|-----------------------------------------------|--------------------------|----------------------------------|--------------------|---------------------------------------------------------------------|
| Home hub only                                              | Excellent     | Weak: everything depends on home upload speed | Excellent                | One box                          | Yes                | Strong core, but not enough alone                                   |
| Phone as the brain ("pocket hub")                          | Good          | Good: always with you                         | Good                     | Nothing new                      | Yes                | Limited by phone battery and heat; great for light work on the move |
| Cloud computer (cloud PCs, cloud gaming)                   | Good          | Good where internet is good                   | Weak                     | Monthly fees forever             | Yes                | Exists already; renting, not owning                                 |
| Telecom edge (compute inside the mobile network)           | Good          | Very good where offered                       | Medium                   | Per-use fees                     | Patchy             | Promising for cars and glasses, controlled by carriers              |
| Device mesh (all your devices pool power)                  | Medium        | Weak                                          | Excellent                | Nothing new                      | Hard               | Idle devices are unreliable; useful only for background jobs        |
| **Personal compute fabric (all of the above, one system)** | **Excellent** | **Good to very good**                         | **User decides per job** | **Box optional, cloud optional** | **Yes, in stages** | **Recommended**                                                     |

The fabric wins because no single place is best for every job: a song
recommendation can run on the phone, a 70-billion-parameter AI model on
the home hub, a car's navigation on the car, a burst of video rendering
in the cloud. The scheduler chooses, under rules the person sets ("my
health data never leaves my hub").

### 2.2 Inspirations from films and novels, made buildable

| Inspiration                         | The idea                                                       | Buildable version in Fabric                                                                                                                                 | Built with                                            |
|-------------------------------------|----------------------------------------------------------------|-------------------------------------------------------------------------------------------------------------------------------------------------------------|-------------------------------------------------------|
| *Her* (2013 film)                   | A voice companion in your ear that knows your life             | **Companion**: voice-first assistant reachable from earbuds, glasses, car or any screen, with long-term memory stored in your Vault, not a company's server | Local speech models on the hub, earbuds via the phone |
| *Iron Man* (JARVIS)                 | An assistant that runs your workshop and shows data around you | **Spaces** that rearrange screens for the task at hand; the assistant can operate your capabilities with confirmation                                       | Agent + capability system, generated screens          |
| *Minority Report* (2002 film)       | Grab and throw content between screens with gestures           | **Flick**: drag a card from phone to TV or laptop; point glasses at a screen to send content there                                                          | UWB direction finding, session handoff                |
| *Star Trek* ("Computer...")         | Talk to the room; any surface is a terminal                    | **Room presence**: speak anywhere in the home; the nearest screen answers                                                                                   | Microphones in hubs and speakers, presence detection  |
| *The Diamond Age* (Neal Stephenson) | A book that adapts itself to its reader                        | **Lenses**: every app reshapes itself to your level, language and taste                                                                                     | Card-based apps + personal rules                      |
| *Rainbows End* (Vernor Vinge)       | Wearables overlay useful information on the world              | **Lens mode on glasses**: labels, translation, directions over what you see                                                                                 | Camera AI on the hub, overlay on glasses              |
| *Ready Player One* / *Snow Crash*   | One persistent identity across worlds                          | **Profile bundle**: one identity, settings and session that load on any trusted device or place                                                             | Signed profiles, federation between hubs              |
| *2001: A Space Odyssey* (HAL)       | An AI that won't let you override it                           | **The lesson**: every action is visible, explainable and undoable; the person can always say no                                                             | Activity timeline, confirmations, kill switch         |

What stays out: anything that needs technology that doesn't exist yet
(true holograms in mid-air, brain interfaces). Those can plug in later
as new device types.

### 2.3 Design principles

1.  **The person is the centre.** Identity, data and work belong to the
    person and follow them; devices are replaceable windows.

2.  **Compute goes where it is best.** Each job runs on the node that is
    fastest, cheapest and allowed by the person's privacy rules.

3.  **Every interface adapts.** Apps are made of parts the person can
    reshape; the same app looks different on a watch, in a car, for a
    child.

4.  **Ask or tap, never forced.** App mode, intent mode or hybrid,
    chosen per person, device and place.

5.  **Calm by default.** Information appears when it is useful and
    disappears when it is not; no badge counts fighting for attention.

6.  **Nothing hidden, nothing irreversible.** Every automatic action is
    shown, explained and undoable; money, messages and deletions always
    ask first.

7.  **Works offline, gets better online.** Each device keeps a useful
    core when cut off.

8.  **Open protocol, many makers.** Any company can build a device, hub
    or capability for Fabric.

## 3. Who it's for: one OS, every person

**Fabric is one general-purpose OS, like Windows or Android, that adapts
to who is using it and to which side of themselves they are being right
now.** One person is many people in a day — a manager at 11, a parent at
17:20, a gamer at 23:00, a patient at the clinic, a traveller at the
airport — and the whole screen follows. The same OS also serves very
different people and occupations, from a 72-year-old to a surgeon,
without separate products.

### 3.1 Profiles that build themselves

- **Set up by conversation, not settings pages.** "Tell me a bit about
  your day" replaces twenty toggles. A son can set up his mother's
  profile remotely and hand her a phone that already works.

- **Knows who is holding the device.** Face, voice, fingerprint, the
  device itself and time of day; when unsure, it simply asks "Is this
  Ria or Kabir?". Guests get a clean guest profile.

- **Learns, visibly.** Everything Fabric has learned sits on one page,
  *What Fabric knows about me*, where any line can be edited or deleted.
  Nothing learned stays hidden.

- **A profile is five things:** a Lens (how screens look and read),
  Spaces (contexts like Work or Play), a Companion style (tone, how
  proactive), permissions (what apps and people may see), and the
  person's Vault (their data).

- **Households and teams:** profiles can belong to a family or an
  organisation, with roles (owner, adult, child, guest, employee) and
  shared items like a family calendar.

### 3.2 One person, many sides

Meera is the same person all day, but she needs a different computer at
each moment. Fabric keeps one identity and one Vault, and switches her
**side**: what is in the Core, what floats in the Orbit, what is hidden,
the style and the tone. The screens for four of her sides are below.

<img src="./media/image2.png" style="width:6in;height:3.60375in"
alt="Four sides of Meera on the same phone: parent at the school gate, gamer at night, patient at a clinic, traveller at an airport" />

| Side of Meera    | When it appears                                    | What the field does                                                                                           |
|------------------|----------------------------------------------------|---------------------------------------------------------------------------------------------------------------|
| **Professional** | Office network, calendar, laptop opened            | Formal style; the document fills the Core; colleagues in the Orbit; personal items hidden; social apps parked |
| **Parent**       | School pick-up time, child nearby, family calendar | Countdown to her child in the Core; the child's day in the Orbit; work goes quiet                             |
| **Gamer**        | Late evening, controller connects, TV on           | Game streamed from the hub in the Core; friends orbit as faces; her own bedtime rule floats nearby            |
| **Patient**      | At a clinic, health item opened                    | Private and calm; larger text; health data shared only with one explicit tap                                  |
| **Traveller**    | Airport, abroad, roaming                           | Next step of the journey in the Core; translation; the phone becomes her hub                                  |
| **Learner**      | Study time she set, course open                    | Lesson in the Core; flashcards in the Orbit; distractions parked                                              |
| **Creator**      | Editing project open on a big screen               | Project in the Core; the hub renders; tools orbit                                                             |
| **Tired self**   | Late, low energy (only if wellbeing is on)         | Dim, warm, voice first; anything that can wait is moved to tomorrow                                           |

**How Fabric knows which side is active:** place, time, connected
devices, calendar and what is open, plus energy from sleep and activity
only if the person switches it on. The active side is always named at
the top of the screen, and one tap switches it. Sensitive sides
(Patient) appear only by the person's own rules. Mood or energy
estimates stay on the device, are never shared, and are off by default.

**Occupations work the same way:** an occupation is a set of sides and
capabilities, not a separate product.

| Occupation     | Main side | What matters most                                               |
|----------------|-----------|-----------------------------------------------------------------|
| Surgeon        | Clinic    | Hands-free voice, patient data never leaves the clinic hub      |
| Shop owner     | Shop      | Payments, orders and stock in one Thread, voice in her language |
| Truck driver   | Drive     | Voice only, routes, rest reminders                              |
| Teacher        | Class     | Room screen, attendance, lesson in the Core                     |
| Designer       | Studio    | Hub rendering, large Core, tools in the Orbit                   |
| Retired person | Simple    | Big Core, two or three giant choices, voice                     |

### 3.3 Formal and casual styles

Style is separate from the Lens: the same person can choose **Formal**
(calm neutrals, compact layout, precise wording such as "Three items
need you"), **Casual** (colour, larger type, warmer wording such as "Big
day — you've got this"), or **Auto** (formal in the Work Space, casual
at home). Style changes typography, colour, density and the Companion's
tone; it never changes what information is shown. Formal, Casual and a
Simple style are shown side by side in section 6.3.

## 4. Experience design

**Fabric replaces the grid of app icons with a living surface of cards
that rearranges itself around what the person is doing**, and lets the
person reshape any app. Nine concepts carry the whole experience; every
screen in section 6 is built from them.

### 4.1 Core concepts

<img src="./media/image3.png" style="width:6in;height:5.16964in"
alt="Anatomy of the Canvas · Core, Orbit, Horizon, Gate, Drift edge" />

Anatomy of the Canvas · Core, Orbit, Horizon, Gate, Drift edge

**Anatomy of the Canvas.** The **Core** holds what the person is doing
now; it can grow to fill the screen for focus or split in two for
multitasking. The **Orbit** holds everything else that is alive (people,
tasks, apps), floating at a size that matches how much it matters right
now, never as a list. The **Horizon** reflects context through colour
and light: time of day, place, energy, device. Every alert enters
through the **Gate**, which sends it to the Core, the Orbit or the
evening digest. Distractions wait on the **Drift edge**, parked but
never deleted. Underneath, the person's current side, Lens and style
decide the arrangement, and the Companion keeps rearranging it as the
day changes. Cards are the building blocks inside all of this — small,
live, portable pieces of apps — not a list of notifications.

| Concept       | What it is                                                                                                                                         | Replaces today's                                 | Example                                                                                 |
|---------------|----------------------------------------------------------------------------------------------------------------------------------------------------|--------------------------------------------------|-----------------------------------------------------------------------------------------|
| **Canvas**    | A living field on every device: one Core for what you are doing, an Orbit of everything else alive, a Horizon that reflects time, place and energy | Home screen of icons                             | Morning canvas: weather, commute, first meeting, unread from family                     |
| **Cards**     | The basic unit of everything. Every app is a set of cards; cards can be pinned, resized, combined or sent to another device                        | App screens and widgets                          | A ride card, a song card, a document card                                               |
| **Ask**       | One place to type, speak or point the camera, on every device                                                                                      | Search bars, opening apps, menus                 | "Move my 3 pm to tomorrow and tell the team"                                            |
| **Spaces**    | Contexts with their own canvas, people, notifications and permissions: Home, Drive, Work, Focus, Family, Travel                                    | Separate work and personal phones, "focus modes" | Entering the car switches to Drive; reaching office switches to Work                    |
| **Threads**   | An ongoing goal that gathers everything about it across apps, people and devices                                                                   | Switching between apps to finish one job         | "Goa trip": flights, hotel, chat with friends, budget, packing list, all in one place   |
| **Lenses**    | Personal rules that reshape any app: hide parts, change density, language, reading level, colours                                                  | Per-app settings that differ everywhere          | Calm lens (no badges, no promotions), Kid lens, Large-text lens, "Essentials only" lens |
| **Vault**     | The person's own data store, kept on their hub; apps get access to slices, never the whole                                                         | Data scattered inside each app and company       | Contacts, photos, health, documents, memory of the Companion                            |
| **Timeline**  | A record of everything the system did, with undo                                                                                                   | Hidden activity logs                             | "Companion paid the electricity bill at 9:02 — undo?"                                   |
| **Companion** | The assistant that works across everything; optional name and voice; strictly on the person's side                                                 | Separate assistants per brand                    | Same Companion in earbuds, car, glasses and laptop                                      |

### 4.2 Three ways to use it

| Mode                 | Home surface                                              | Who it suits                               |
|----------------------|-----------------------------------------------------------|--------------------------------------------|
| **App mode**         | Familiar grid of apps; Ask button available               | People who like direct control             |
| **Intent mode**      | Canvas of cards + Ask; apps hidden in a drawer            | People who want to just say what they need |
| **Hybrid (default)** | Canvas on top, favourite apps below, Ask always on screen | Most people                                |

Mode is set per person, per device and per Space (e.g. intent in Drive,
app mode at Work). Apps and intents reach the same capabilities, data
and permissions, so switching mid-task never loses work: "show me the
options" opens the full app at the exact step; inside any app, Ask
continues from where you are.

### 4.3 Reshaping apps to the person

Every app is built from **cards made of named parts** (a balance, a
transaction list, a promotion banner, a re-order button). The developer
marks each part as reshapeable or fixed; the person, or a Lens, changes
the rest.

| What a person can do              | Example                                                                                   |
|-----------------------------------|-------------------------------------------------------------------------------------------|
| Hide parts                        | Food app: hide offers and "recommended for you"; keep search and re-order                 |
| Reorder and resize                | Bank app: balance first, large; transactions below; loans hidden                          |
| Filter content                    | "Only show transactions above ₹5,000"                                                     |
| Combine cards from different apps | One **Money** card: balances from two banks + UPI spends + upcoming bills                 |
| Change density and reading level  | Grandparents' Lens: three big buttons, simple words, voice read-out                       |
| Set behaviour rules               | "When I'm in Drive, music app shows only play/pause and next"                             |
| Ask for a change in plain words   | "Make this screen simpler" → Companion proposes a layout, the person accepts or tweaks it |

**Fixed parts the person cannot hide:** legal notices, security
warnings, prices and fees before payment, and confirmation steps. This
keeps reshaping safe for both people and businesses.

### 4.4 Notifications become Moments

Apps no longer interrupt directly. Every alert goes to the Companion,
which sorts it into one of three levels using the Space and the person's
rules:

| Level     | How it appears                                 | Example                                               |
|-----------|------------------------------------------------|-------------------------------------------------------|
| **Now**   | Interrupts: sound, vibration, voice in earbuds | Call from family, fraud alert, leave-now for a flight |
| **Soon**  | A card on the Canvas, no sound                 | Package arriving today, colleague's reply             |
| **Later** | Bundled in a digest at chosen times            | Offers, social likes, newsletters                     |

### 4.5 Ways to interact

- **Touch and keyboard** where they are best (laptop, phone, tablet).

- **Voice** anywhere: earbuds, car, room, glasses.

- **Gaze and pinch** on glasses: look at a card, pinch to open.

- **Flick**: drag a card towards another screen to send it there
  (direction from ultra-wideband radios).

- **Camera**: point at a bill, sign or product and Ask about it.

- **Context**: place, time, calendar and movement change the Space
  automatically, always shown and reversible.

- **Accessibility built in**: every card can be read aloud, enlarged,
  simplified or driven by voice, because cards are data, not pictures.

## 5. Built for real, messy life

**People don't follow ideal flows: they get distracted, scroll at
midnight, share devices, buy on impulse and have bad days. Fabric treats
this as the normal case and helps without nagging or taking control.**
Social apps work fully; what changes is how they reach the person's
attention, and only by rules the person sets.

### 5.1 What really happens, and what Fabric does

| What really happens                                     | What Fabric does                                                                                                               | What it never does                                                                                     |
|---------------------------------------------------------|--------------------------------------------------------------------------------------------------------------------------------|--------------------------------------------------------------------------------------------------------|
| Opens social media "for a minute" and loses 40          | **Drift guard**: a gentle check-in at a limit the person chose, with three choices — wind down, five more minutes, not tonight | Block the app, shame, or check in unless the person turned it on (on by default only under a Kid Lens) |
| Opens a video app three times in 20 minutes during work | Offers to **park it** until lunch; one tap to keep it                                                                          | Report the person to an employer                                                                       |
| Starts five things and finishes none                    | **Threads** keep each task exactly where it was left; a "resume" card brings it back                                           | Lose state or force one task at a time                                                                 |
| Notifications pile up all day                           | **Moments** sort them into Now, Soon and Later; the evening digest catches the rest                                            | Let any app interrupt directly                                                                         |
| Wants to buy something at 1 am                          | Optional **sleep on it** for purchases above a limit the person set                                                            | Decide for the person                                                                                  |
| Shares a phone, tablet or TV with family                | Recognises who is using it and switches profile; one tap for guest mode                                                        | Show one person's messages or photos to another                                                        |
| Hands the phone to a child for a moment                 | A gesture or face check switches to the Kid Lens                                                                               | Expose the adult's apps                                                                                |
| Loses a phone or forgets a password                     | Everything lives in the Vault; a new device is restored from the hub; the old one is wiped remotely                            | Leave data stranded on the lost device                                                                 |
| Network drops on a train                                | Offline core keeps Ask, recent files, music and maps working                                                                   | Show a blank screen                                                                                    |
| Has a stressful week (only if wellbeing is switched on) | Quieter Canvas, fewer Now alerts, more batching                                                                                | Guess at or label anyone's mental health                                                               |
| The Companion gets something wrong                      | Every action is in the Timeline with a reason and an undo                                                                      | Act silently                                                                                           |
| Says "just do it" every time                            | Lets the person auto-approve low-risk actions they pick                                                                        | Auto-approve money, messages to others, or deletions                                                   |

### 5.2 Rules that keep it human

1.  **The person's goals, not ours.** Fabric only reminds people of
    limits and intentions they set themselves.

2.  **No dark patterns in Fabric's own screens.** No infinite feeds, no
    streak guilt, no red badge counts.

3.  **One tap to override, always.** Every nudge, switch and automatic
    action can be dismissed or undone.

4.  **Kids are the exception.** Under a Kid Lens, parents set the rules
    and Fabric enforces them gently and explains them to the child.

5.  **Incentives line up.** Fabric earns from subscriptions, hardware
    and services, never from ads or attention, so it has no reason to
    keep people scrolling.

## 6. Screens and motion

Fabric has no app grid and no cards on screen. Every screen is one
continuous surface where several tasks live at the same time. The task
you are doing right now is sharp, lit and largest. The others stay on
screen and readable, but sit further back: smaller, softer and dimmer.
Anything with a deadline carries a thin countdown bar. When priorities
change, the content flows to its new place instead of jumping between
boxes.

The moving examples below are animated GIFs that play inside this
document (in Word, they play in Print Layout and Read Mode). Each is
followed by stills of the key moments. Names, prices and products are
illustrative.

*Underneath, each task is still a structured unit of data (the "card" in
sections 4 and 10), so it can move between devices, be read aloud or
enlarged. On screen it is never drawn as a box.*

### 6.1 How the screen shows what matters

People asked two questions of every earlier design: which task am I
doing, and which one is about to run out of time? The screen answers
both at a glance, without borders.

| Signal                        | What it means                                                                                                                                     |
|-------------------------------|---------------------------------------------------------------------------------------------------------------------------------------------------|
| Sharp, lit, largest type      | What you are doing right now. Only one task at a time leads.                                                                                      |
| Amber countdown bar           | The nearest deadline, such as "order by 9:58" or "boarding 7:40". It drains as time runs out and stays visible even when the task moves back.     |
| Blue bar                      | Has a time, but is not urgent yet, such as "standup in 30 min".                                                                                   |
| Smaller, softer, further back | Still running and readable, one tap or one word away. Nothing is hidden.                                                                          |
| Colour of the light           | Which task something belongs to: warm for shopping, dusk for social, blue for work, cool for the ride. Tasks are told apart by colour, not lines. |
| Light spreading from a point  | What caused a change: a touch, the voice, or a time or place.                                                                                     |

### 6.2 Four ways to make the main task stand out

Each situation in this section uses a different style, so the four can
be compared. People can choose one, mix them, or let Fabric choose by
device; the logic of the screen stays the same.

| Style     | How it works                                                                                 | Shown in             | Suits                                 |
|-----------|----------------------------------------------------------------------------------------------|----------------------|---------------------------------------|
| Spotlight | The main task is lit; the rest of the screen falls into shadow.                              | Gaming, TV           | Dark rooms, games, films              |
| Depth     | The main task lifts forward with a soft shadow; others sit further back, smaller and softer. | Office, laptop       | Work and dense information            |
| Colour    | Only the main task is in full colour; the others turn grey.                                  | Home, kitchen tablet | Busy shared spaces, cooking, children |
| Glass     | The main task sits under a clear window; everything else is behind lightly frosted glass.    | Airport, phone       | On the move, quick glances            |

### 6.3 Motion that flows, never boxes

**Content flows.** Every line, number and picture drifts to its new
place on its own curved path, slightly out of step with the others, like
liquid. Nothing slides as a block.

**Colour melts.** The coloured light behind each task swells, shrinks
and merges as priorities change.

**Focus pulls.** Like a camera lens, the leading task comes into focus
while the others soften.

**Light starts from the cause.** A touch, a spoken request or the
arrival near a place sends light outward from that point, so people see
why the screen changed.

### 6.4 Watches show two things

Even the smallest screen keeps two tasks. The main one sits in the
middle; the second runs along the curved edge of the watch, with its own
countdown arc when it has a deadline, for example "Kabir is 0.8 s ahead"
or "Leave by 7:25".

### 6.5 A cab ride to the office

Kabir is in a cab to the office, about 14 minutes out. Four things share
one screen: the ride, a pair of running shoes he is weighing, a reel he
was watching, and his 10:00 standup. Nothing is opened or closed.

**Minute 14.** The shoe leads because it has a deadline: order by 9:58
for Friday delivery. Price, weight, size, rating, why it was picked and
five other options are all on screen. The ride shows fully: driver, car,
number plate, ETA, share trip and call.

**Minute 11.** He touches the reel. It spreads across the top half and
its sound comes up. Fabric notices the shoe in the video is the one in
his bag. The shoe moves down but keeps its countdown and Buy; the ride
shrinks to minutes and the plate.

**Minute 8.** Standup is due next and he says "read my update". It takes
the cool light and the largest type: his three points, who speaks before
him and the item to flag. The shoe and reel fold into a band at the top;
the ride shows the next turn.

**Arrival.** The ride leads: the gate, where the driver pulls in, fare,
a one-tap tip and rating. Standup now carries the amber bar because it
is the next thing with a clock. The shoes are ordered and the reels are
saved for lunch.

<img src="./media/image11.gif" style="width:2.6in;height:4.68in" />

*Animated: the cab ride from minute 14 to arrival.*

<img src="./media/image12.jpg" style="width:6.5in;height:3.3475in" />

*Stills: minute 14 (shoe leads), minute 11 (he touches the reel), minute
8 (standup comes forward), arrival (the ride leads).*

### 6.6 Gaming with friends (TV and watch, spotlight style)

Raghav is racing online with three friends on the living-room TV while
dinner is on its way and a work message has arrived.

**Mid-race.** The race fills the screen in the light. Party chat sits at
the left edge with a ring around whoever is speaking. The biryani order
shows its countdown at the lower right. A work message from Priya stays
small and dim, held until the game ends. The watch shows the delivery
countdown, with "Kabir is 0.8 s ahead" along its rim.

**Rider at the door.** At the lap break, the door camera comes forward
with Unlock and tip buttons; the paused race moves back with "resumes in
0:40". The watch offers a one-tap tip.

**Race won.** The win takes the light, friends react, and only now the
held message surfaces gently: "Nothing urgent. Look at it tomorrow at
10?" The watch notes time played and the wind-down hour.

<img src="./media/image13.gif" style="width:6.5in;height:3.65625in" />

*Animated: a race, the delivery at the door, then the win and the held
work message.*

<img src="./media/image14.jpg" style="width:5.65239in;height:8.2in" />

*Stills of the three moments.*

### 6.7 Deep work at the office (laptop and phone, depth style)

Meera is writing a report with a design review in ten minutes, fourteen
chat messages waiting, and a lunch order to place.

**Writing.** The report lifts forward, sharp and large. The review
floats at the upper right with its amber bar; held messages and lunch
sit far back, soft and small. The phone shows that two calls were held,
none urgent.

**One minute to the review.** The meeting comes forward: attendees, her
two points, Join. The report steps back with "you stopped at section 3".
On the phone, her mother calls and is answered with one tap: "In a
meeting, call you at 1?"

**After the review.** Three things that need her come forward with
suggested replies; eleven others are summarised. The report waits with
"Resume where you stopped", lunch shows when it arrives, and the phone
confirms the 1 pm call.

<img src="./media/image15.gif" style="width:6.5in;height:3.65625in" />

*Animated: writing, the meeting about to start with a call from Amma,
then catching up.*

<img src="./media/image16.jpg" style="width:5.26847in;height:8.2in" />

*Stills of the three moments.*

### 6.8 Evening at home (kitchen tablet and TV, colour style)

Anil is cooking dinner while his daughter asks for homework help, a
cricket match is on the TV, and groceries are on their way.

**Cooking.** The recipe step and its simmer timer are in full colour;
the homework question, groceries and score are in grey. The TV shows the
match with "dinner in about 15 min".

**Homework.** Aanya's fraction question takes the colour, with pictures
he can show her. The timer keeps counting in the corner. On the TV a
wicket falls, and the replay stays there.

**Groceries at the door.** The door camera takes the colour with Unlock
and the one swapped item. The recipe says "done, serve", and homework
shows "7/8 right".

<img src="./media/image17.gif" style="width:6.5in;height:3.65625in" />

*Animated: the recipe, the homework question, then the groceries at the
door.*

<img src="./media/image18.jpg" style="width:6.21212in;height:8.2in" />

*Stills of the three moments.*

### 6.9 Airport, flight delayed (phone and watch, glass style)

A parent is at the airport with two children when the flight is delayed.

**Delayed.** The delay sits in the clear window with the new time and
"keep or rebook". A café three minutes away for the children and a legal
email sit behind the glass. The watch shows the new time, with the café
along its rim.

**Gate changed.** The new gate and the walking route take the window,
with the café marked on the way and "leave in 7 min". The watch points
the way, with "Leave by 7:25" and its countdown arc along the rim.

**Boarding.** The boarding pass takes the window. The cab booked for
landing and the email saved for the flight come forward a little; the
snacks are done.

<img src="./media/image19.gif" style="width:6.5in;height:3.65625in" />

*Animated: the delay, the gate change, then boarding.*

<img src="./media/image20.jpg" style="width:2.45264in;height:8.2in" />

*Stills of the three moments.*

### 6.10 Inspirations behind the look

| Inspiration                      | Idea we took                                                      | Where it shows                                 |
|----------------------------------|-------------------------------------------------------------------|------------------------------------------------|
| Apple visionOS spatial design    | Depth, scale and dimming show what matters; focus pulls forward   | Depth style; focus pull in motion              |
| Liquid Glass and glass materials | A clear layer over content, frosted behind                        | Glass style                                    |
| Nothing OS and Dieter Rams       | Calm, mostly monochrome, one accent; as little design as possible | Colour style; one amber accent for deadlines   |
| Her (2013)                       | A warm, nearly invisible interface where the voice does the work  | "Read my update" in the cab                    |
| Blade Runner 2049                | Light, glow and depth instead of boxes and borders                | Coloured light that marks each task            |
| Minority Report                  | Things arranged in space and moved by hand                        | Tasks floating at different depths             |
| Rainbows End                     | Labels attached to the real world                                 | Walking route at the airport; glasses overlays |

### 6.11 Screen rules

| Rule                                               | Why                                                                        |
|----------------------------------------------------|----------------------------------------------------------------------------|
| No boxes, cards or columns on screen               | Tasks are told apart by light, colour, blur and depth                      |
| Exactly one task leads at a time                   | People always know what they are doing                                     |
| Deadlines always show a draining bar               | Time-bound tasks are never missed, even when they move back                |
| Nothing disappears; it moves back                  | Tasks stay readable and one tap or word away                               |
| Every change starts from its cause                 | Touch, voice, time and place are visible, so the screen never feels random |
| Motion flows, item by item                         | Changes read as one living surface, not slides                             |
| Even a watch shows two tasks                       | The second rides along the curved edge                                     |
| Ask is always one tap or one word away             | Using intent never means hunting for an app                                |
| Companion actions say what was done and offer undo | Nothing the agent does is invisible                                        |

## 7. A day with Fabric

**Across one day the person never opens an app to move work between
devices; the work moves with them.** Each step names the node doing the
computing.

1.  **6:45, waking up (Home Space).** The bedroom speaker says the first
    meeting moved to 10:00. The Canvas on the phone shows weather, the
    commute and one family message. *Compute: home hub.*

2.  **7:30, kitchen.** "Play yesterday's podcast where I stopped." It
    plays on the kitchen speaker from the exact second. *Home hub.*

3.  **8:10, getting ready.** Glasses show the day's three tasks; a
    glance at the bathroom scale card shows the trend, not just a
    number. *Home hub renders, glasses display.*

4.  **8:40, before leaving.** The hub sees the calendar and pre-loads
    the Drive Space to the phone and car: route, playlist, two podcast
    episodes, meeting notes ready to be read aloud. *Home hub plans,
    phone stores.*

5.  **8:55, in the car (Drive Space).** Car Bluetooth connects; music
    continues from the kitchen. The screen shows only maps, music and
    calls. "Summarise the 10 o'clock deck" is read aloud, computed on
    the home hub through the secure tunnel. *Car + phone + home hub.*

6.  **9:40, at the office (Work Space).** The office hub recognises the
    phone, loads the work profile issued by the employer, and the laptop
    opens yesterday's work session. Personal photos and chats are
    invisible here. *Office hub.*

7.  **11:00, in a meeting.** Flick a chart card from the laptop to the
    meeting-room screen. The Companion takes notes into the project
    Thread. *Office hub.*

8.  **13:15, lunch outside.** Glasses translate a menu in another
    language; the phone handles it locally because no hub is near.
    *Phone.*

9.  **17:30, heading home.** Work Space closes, work data is wiped from
    personal devices, Drive Space returns. *Phone + car.*

10. **20:00, evening.** The "Goa trip" Thread shows that two friends
    paid their share; the Companion asks before booking the hotel. The
    TV continues a film started on the tablet. *Home hub.*

11. **23:00, night.** Photo backup, AI indexing of the day's documents
    and a model update run while everyone sleeps. *Home hub, plus idle
    gaming PC lending power.*

## 8. Business model and why we win

**Fabric earns from subscriptions, business seats, hardware and its
developer store — never from ads or selling data.** That keeps its
incentives aligned with the person, which is the product's core promise.
Prices are to be tested in the beta.

### 8.1 Revenue streams

| Stream                       | Who pays                              | What they get                                                                       | From phase                   |
|------------------------------|---------------------------------------|-------------------------------------------------------------------------------------|------------------------------|
| **Fabric Plus** subscription | People and families                   | Secure access away from home, encrypted backup, advanced Companion, family profiles | Paid software (months 6–18)  |
| **Fabric for Work** seats    | Offices, clinics, schools, shops      | Office hubs, work identities, admin console, compliance logs                        | Paid software                |
| **Hub hardware**             | Households and small businesses       | Our box with hardware margin; leasing option                                        | Own hardware (months 18–36)  |
| **Developer store**          | App and capability makers             | Distribution to every Fabric device; revenue share on sales                         | From the SDK launch          |
| **Device-maker licences**    | TV, car, glasses and appliance makers | Fabric Presenter or thin OS built into their devices                                | Thin devices (year 3 onward) |

### 8.2 Why Fabric wins

| Advantage                                   | Why others can't easily copy it                                                                                                  |
|---------------------------------------------|----------------------------------------------------------------------------------------------------------------------------------|
| **Neutral across brands**                   | Apple, Google and Samsung each want their own walls; mixed homes and offices need a neutral layer                                |
| **Works on devices people already own**     | No purchase needed to start; old devices become better, which drives word of mouth                                               |
| **An app model built for AI and reshaping** | Weft cards and capability manifests let the Companion act safely and let people reshape apps; incumbents' apps are fixed screens |
| **The person's Vault and Lenses**           | Value grows with use; full export stays available, which builds trust rather than lock-in resentment                             |
| **Privacy by architecture**                 | Data stays on the person's own hub by default; a structural promise, not a settings page                                         |
| **No-ads model**                            | Lets Fabric help people put the phone down, which ad-funded platforms cannot do                                                  |

### 8.3 What the first raise builds

- **Team:** Rust systems engineers, Android platform engineers, AI and
  agent engineers, a product designer for the Canvas and Lenses, and a
  hardware adviser.

- **Milestones:** working prototype on the test kit (section 10.19) →
  public software preview → paid beta with families and small offices →
  first Fabric for Work pilots.

- **Amount and runway:** \[TO BE SET with the financial model\].

### 8.4 Metrics investors will see

| Metric                                  | Why it matters                    |
|-----------------------------------------|-----------------------------------|
| Weekly active people                    | Core adoption                     |
| Devices per person on Fabric            | Proves the "every device" promise |
| Work offloaded to hubs (hours per week) | Proves the compute-fabric value   |
| Profiles per household                  | Proves "every person"             |
| Drift guard opt-in and kept-on rate     | Proves people trust the help      |
| Paid conversion and 6-month retention   | Business health                   |

## 9. High-level design (HLD)

**One piece of software, Fabric Core, runs on every node with a
different role switched on**, and all nodes speak one protocol. A node
is anything that can compute or show: a hub, a phone, a laptop, a car, a
pair of glasses, a cloud server.

### 9.1 Architecture

<img src="./media/image9.png" style="width:6in;height:4.19643in"
alt="Fabric architecture · nodes on the left, Fabric Core layers on the right" />

Fabric architecture · nodes on the left, Fabric Core layers on the right

Wearables reach the fabric through the phone; screens and the phone
connect to whichever place hub is near; edge and cloud join only with
consent. Every node runs the same Fabric Core, with the layers it needs
switched on.

### 9.2 Nodes and their roles

| Node           | Examples                                                   | Role in the fabric                                                                | Always with the person? |
|----------------|------------------------------------------------------------|-----------------------------------------------------------------------------------|-------------------------|
| **Home hub**   | Our box, or a PC/mini PC running Fabric                    | Master copy of the Vault, heavy AI, app hosting, streaming, night jobs            | No                      |
| **Place hubs** | Car head unit or car box, office hub, school or clinic hub | Run the right Space when the person is there; hold only what they are given       | No                      |
| **Body hub**   | The person's phone                                         | Relay for wearables, light AI, offline cache, context sensing, secure tunnel home | Yes                     |
| **Screens**    | Laptop, tablet, TV, monitor, old devices                   | Show Surfaces or video, send input; little or no processing                       | No                      |
| **Wearables**  | Glasses, watch, earbuds, ring                              | Show cards, overlays or audio; send sensors                                       | Yes                     |
| **Edge**       | Compute inside mobile networks, nearby servers             | Low-latency help on the move (cars, glasses) where available                      | —                       |
| **Cloud**      | Our servers or the person's chosen provider                | Encrypted backup, relay, overflow compute, with consent                           | —                       |

### 9.3 Fabric Core components

| Component               | Job                                                                                                     | Runs on                              |
|-------------------------|---------------------------------------------------------------------------------------------------------|--------------------------------------|
| **Trust and identity**  | People, devices, hubs; certificates; family and employer identities kept apart                          | Every node                           |
| **Vault**               | The person's data: files, contacts, photos, health, Companion memory; encrypted; synced in slices       | Master on home hub; slices elsewhere |
| **Sync engine**         | Keeps slices in step, works offline, merges changes without conflicts                                   | Every node                           |
| **Context engine**      | Works out place, activity and Space from location, connections, calendar, motion                        | Body hub (phone), confirmed by hubs  |
| **Companion (agent)**   | Understands Asks, plans steps, calls capabilities, asks for confirmation                                | Home hub (full), phone (light)       |
| **Capability registry** | Every action any app or service offers, with inputs, outputs and permissions                            | Every hub                            |
| **Placement scheduler** | Decides which node runs each job, under speed, cost, battery and privacy rules                          | Every hub; phone has a light version |
| **Runtime host**        | Runs app components (WebAssembly), containers, and virtual machines for Android, Windows and Linux apps | Hubs, cloud                          |
| **Surface engine**      | Builds each screen from cards, applies Lenses and device layout                                         | Hubs (and phone offline)             |
| **Presenter**           | On the device: draws Surfaces natively, plays video, plays audio, sends input                           | Every screen and wearable            |
| **Transport**           | Encrypted links between nodes, discovery, tunnel home                                                   | Every node                           |
| **Federation**          | Hands a profile to a place hub, sets its limits, revokes it                                             | Home hub ↔ place hubs                |
| **Timeline**            | Records every action with who, what, why; undo                                                          | Home hub, mirrored to phone          |
| **Update service**      | Signed updates for every node, with rollback                                                            | Every node                           |

### 9.4 How content reaches a device: four forms

| Form                    | Sent                                                                        | Used for                                                          | Cost to the device                                                       |
|-------------------------|-----------------------------------------------------------------------------|-------------------------------------------------------------------|--------------------------------------------------------------------------|
| **Surface** (preferred) | A description of cards and parts; the device draws it with its own renderer | Phones, laptops, tablets, watches, car screens, glasses overlays  | Very low bandwidth, low battery, crisp at any size, works partly offline |
| **Video**               | Rendered frames                                                             | Legacy apps (Android, Windows), games, heavy 3D, very old devices | Higher bandwidth; needs a steady link                                    |
| **Audio**               | Voice and sound                                                             | Earbuds, speakers, voice-only glasses, car                        | Very low                                                                 |
| **Data**                | Sensor readings in, commands out                                            | Rings, watches, smart-home devices, cars                          | Lowest                                                                   |

When a device connects it sends a **capability handshake**: screen size,
input types, codecs it decodes, renderer version, sensors, battery
state, network quality. The Surface engine then picks the form and
layout. New devices work without code changes as long as they describe
themselves.

### 9.5 Old apps and new apps

- **New apps** are built for Fabric: WebAssembly components plus cards
  and a capability manifest. They run on any hub or phone, reshape with
  Lenses and work in all three modes.

- **Existing Android, Windows and Linux apps** run unchanged inside
  containers or virtual machines on a hub and are streamed as video
  inside a card. Their actions become available to the Companion through
  accessibility hooks and published APIs where available.

- This gives day-one access to existing software while new apps get the
  full experience.

### 9.6 Device support

| Device                                    | How it joins                                                                                 | Notes                  |
|-------------------------------------------|----------------------------------------------------------------------------------------------|------------------------|
| Pixel and other unlockable Android phones | Full Fabric OS (on the Android open-source base) or app                                      | Best test phone        |
| iPhone, iPad                              | Fabric app                                                                                   | Apple's rules apply    |
| MacBook                                   | Fabric app; full OS on older Intel models                                                    | Apple Silicon: app     |
| Windows and Linux PCs, old laptops        | Full Fabric thin OS (network boot) or app                                                    | Revives old hardware   |
| TVs                                       | App (Android TV, webOS, Tizen) or browser                                                    |                        |
| Glasses                                   | Display glasses via phone; open glasses with Fabric firmware; branded glasses via their SDKs |                        |
| Watches                                   | Open watches with Fabric firmware; Wear OS and Apple Watch apps                              | Mostly cards and voice |
| Earbuds, rings                            | Through the phone                                                                            | Audio and data only    |
| Cars                                      | Fabric car box or Raspberry Pi head unit; Android Auto / CarPlay app                         | Strict driving rules   |
| Any browser                               | Web presenter                                                                                | Universal fallback     |

### 9.7 Roaming between places

- A **profile bundle** holds a Space: which capabilities, which Vault
  slices, layout, Lenses, permissions, live sessions. It is signed by
  the home hub and encrypted for the receiving node.

- **Trust levels for hubs:** *Owned* (home), *Family* (parents' home),
  *Employer* (office: runs only the employer-issued work identity),
  *Public* (hotel, airport: video only, nothing stored).

- **Pre-fetch:** the home hub predicts the next place from calendar and
  habits and sends the bundle ahead; on arrival only the session state
  (a few kilobytes) moves.

- **Leaving:** bundles expire on a timer and are wiped when the person
  leaves or revokes them remotely.

### 9.8 Privacy and security model

- **Data classes with rules** the person sets once: e.g. Health and
  Finance = never leave home hub; Photos = may sync to phone; Work =
  only on employer hubs.

- **The scheduler obeys data rules before speed or cost**: a job
  touching Health data can only be placed on nodes allowed for Health.

- **End-to-end encryption** between all nodes; cloud and relays only
  ever see encrypted traffic.

- **Two identities never mix:** personal (owned by the person) and work
  (owned by the employer, remotely wipeable only on the work side).

- **Every automatic action is logged in the Timeline** and the Companion
  must ask before payments, sending messages, deleting, or sharing data
  with a new party.

### 9.9 Targets (version 1)

| Area                                  | Target                                                    |
|---------------------------------------|-----------------------------------------------------------|
| Ask to first response (home)          | Under 1 second for simple requests                        |
| Card moves between devices (Flick)    | Under 300 ms on the home network                          |
| Space switch on arrival (pre-fetched) | Under 2 seconds                                           |
| Streamed legacy app at home           | Feels local on Wi-Fi 6/7 (about 20 ms round trip or less) |
| Heavy devices per home hub            | 10–15 at once                                             |
| Offline                               | Phone keeps Ask (light model), recent files, music, maps  |
| Updates                               | Signed, staged, automatic rollback                        |

These are design goals to validate with the prototype; the heavy-device
count follows Futurum's sizing for home AI hubs.

## 10. Low-level design (LLD)

**Rust everywhere the system itself runs, WebAssembly for apps, and our
own Surface language for screens.** This gives one codebase from hub to
watch, memory safety for a system that holds a person's life, and apps
that run on any chip, past or future.

### 10.1 Languages and technology by layer

| Layer                                           | Language / technology                                                                                                | Why                                                                                                                                |
|-------------------------------------------------|----------------------------------------------------------------------------------------------------------------------|------------------------------------------------------------------------------------------------------------------------------------|
| Fabric Core (all nodes)                         | **Rust** (async with tokio)                                                                                          | Safe, fast, compiles for x86, ARM and RISC-V, from servers to microcontrollers                                                     |
| Presenter (draws Surfaces on devices)           | **Rust** + **wgpu** (GPU access on Vulkan, Metal, DirectX, and WebGPU in browsers) + a vector renderer such as Vello | One renderer for every device and the browser                                                                                      |
| Platform shells                                 | Kotlin (Android), Swift (iOS, macOS, watchOS), C# or Rust (Windows)                                                  | Thin wrappers for store distribution and OS permissions; logic stays in Rust                                                       |
| Microcontroller firmware (watch, ring, sensors) | **Rust** with an embedded async framework (e.g. Embassy)                                                             | Same protocol code down to tiny chips                                                                                              |
| Apps                                            | **WebAssembly components** (WASI component model)                                                                    | Sandboxed, chip-independent, start in milliseconds; developers write in Rust, TypeScript, Kotlin, Go, Python, C# and compile to it |
| Screens and cards                               | **Weft**, our declarative Surface language (10.2)                                                                    | Screens become data: reshapeable, streamable, readable by the Companion                                                            |
| Capability manifests                            | Weft manifest files, checked against a JSON Schema                                                                   | Machine-readable actions for the Companion and permissions                                                                         |
| Wire protocol                                   | **Protocol Buffers** over **QUIC**; Noise protocol for pairing                                                       | Compact, versioned, encrypted, survives network changes                                                                            |
| Data and sync                                   | CRDT documents (Automerge-style) + content-addressed blobs (BLAKE3 hashes) + SQLite indexes                          | Offline-first, conflict-free merging, deduplicated storage                                                                         |
| AI serving                                      | llama.cpp / vLLM / ONNX Runtime / vendor NPU kits, behind one Rust interface                                         | Swap engines and models freely                                                                                                     |
| AI research and training                        | Python (PyTorch)                                                                                                     | Industry standard for models; never on the device path                                                                             |
| Legacy apps                                     | KVM virtual machines (Cloud Hypervisor), containers, containerised Android                                           | Run existing software unchanged                                                                                                    |
| Hub and thin-device OS today                    | Linux kernel, read-only system image, A/B updates                                                                    | Drivers for every chip, hidden behind our hardware layer                                                                           |
| Own devices later                               | Rust microkernel (glasses first)                                                                                     | Narrow hardware, full control                                                                                                      |

### 10.2 Weft: the Surface language

Every screen in Fabric is described, not drawn by the app. An app
declares **cards**, each made of typed **parts**, with **actions**
linked to capabilities and **layouts** per device class. The Surface
engine combines cards from many apps, applies Lenses and the device's
layout, and sends a Surface tree to the Presenter, which draws it
natively.

card account.summary by app "in.examplebank" {  
data account = capability "bank.account.get"(id: \$selected_account)  
  
part balance : Money(account.balance) reshape: free rank: 1  
part recent : List(account.transactions, limit: 10) reshape: filter
rank: 2  
part offer : Banner(account.offers.first) reshape: hide tag: promotion  
part notice : Text(account.legal_notice) reshape: fixed  
  
action pay : Button("Pay") -\> capability "bank.pay" confirm: always  
action freeze : Button("Freeze card") -\> capability "bank.card.freeze"
confirm: always  
  
layout watch { balance }  
layout car { hidden }  
layout phone { balance; recent; offer; notice; row(pay, freeze) }  
layout wide { grid(columns: 2) { balance; offer } recent; notice;
row(pay, freeze) }  
speak "Balance {balance}. Last payment {recent\[0\]}."  
}

**Lenses** are rules over cards, written by the person (or generated by
the Companion from a plain-language request and shown for approval):

lens Calm {  
hide parts where tag == promotion  
badges off  
motion reduced  
}  
  
lens MyBank for card account.summary {  
filter recent where amount \> 5000 INR  
order balance, recent  
}  
  
lens Grandparents {  
text size: large  
layout simple(max_actions: 3)  
speak on_open  
}

**Rules the engine enforces:** fixed parts cannot be hidden or altered
by any Lens; actions marked confirm: always always show the confirmation
step with price and recipient; a Lens can never add data the card was
not allowed to read.

### 10.3 Surface tree on the wire

| Message     | Content                                                                                                                                 |
|-------------|-----------------------------------------------------------------------------------------------------------------------------------------|
| SurfaceTree | Root node id, device class, theme tokens, list of nodes                                                                                 |
| Node        | id, kind (Stack, Grid, Text, Money, List, Image, Media, Button, Input, Video, Map, Custom3D), props, children, source card and part ids |
| Patch       | Insert / update / remove / move operations on nodes, so only changes travel                                                             |
| Action      | Node id + input values, sent back when the person taps or speaks                                                                        |
| VideoSlot   | A node that carries a streamed video (for legacy apps and games)                                                                        |

Patches are small (typically bytes to a few kilobytes), so watches and
phones stay responsive on weak links, and the Presenter can keep the
last tree offline.

### 10.4 Card and part model

| Field             | Meaning                                                                           |
|-------------------|-----------------------------------------------------------------------------------|
| card.id           | Stable name, e.g. account.summary                                                 |
| card.app          | Publisher identity (signed)                                                       |
| card.data         | Capabilities it reads, with data classes (Finance, Health, Personal...)           |
| part.kind         | One of the standard kinds, or Custom with a fallback                              |
| part.reshape      | free, filter, hide, or fixed                                                      |
| part.rank         | Default importance, used when space is short                                      |
| part.tag          | Labels Lenses can target (promotion, legal, primary...)                           |
| action.capability | The capability it calls                                                           |
| action.confirm    | never, when_cost, always                                                          |
| layout.\<class\>  | Arrangement per device class: watch, glasses, car, phone, tablet, wide, tv, voice |

### 10.5 Capability manifests

capability: ride.book  
publisher: com.example.rides  
description: Book a ride from a pickup to a drop location.  
inputs:  
pickup: { type: place, default: current_location }  
drop: { type: place, required: true }  
class: { type: enum, values: \[bike, auto, mini, sedan\], default: mini
}  
outputs:  
booking: { type: ride.booking }  
cost: { type: money, shown_before: true }  
confirm: always  
data_read: \[Location\]  
data_write: \[Calendar?\]  
surfaces: \[ride.status\] \# card shown while the ride is active  
undo: capability ride.cancel within 2m

The Companion only ever acts through manifests like this: it never
scrapes app screens. Inputs and outputs are typed, so plans are checked
before anything runs.

### 10.6 Companion pipeline

| Stage      | What happens                                                                                                | Where                                      |
|------------|-------------------------------------------------------------------------------------------------------------|--------------------------------------------|
| Hear       | Voice to text (local speech model), text, or camera input                                                   | Phone or hub                               |
| Understand | Intent + entities, resolved against context ("my 3 pm", "the team")                                         | Hub large model; phone small model offline |
| Plan       | The model writes a plan as a small graph of capability calls with typed inputs                              | Hub                                        |
| Check      | Policy engine validates types, permissions, data-class rules, cost limits; marks steps needing confirmation | Hub, deterministic code (never the model)  |
| Run        | Placement scheduler runs each call on the right node; results stream back                                   | Fabric                                     |
| Show       | Surface engine turns results into cards for the current device, or speech                                   | Hub / phone                                |
| Remember   | Proposed memories ("prefers aisle seats") saved to Vault only when the person agrees                        | Vault                                      |

Model tiers: a small on-phone model for offline and quick tasks, a large
model on the home hub for planning, and optional cloud models only for
jobs the person allows. The Check stage is ordinary code with fixed
rules, so a model mistake cannot spend money or send messages unchecked.

### 10.7 Context engine

| Signal               | Source                        | Example use                                |
|----------------------|-------------------------------|--------------------------------------------|
| Connected devices    | Bluetooth, Wi-Fi network, UWB | Car Bluetooth → Drive; office Wi-Fi → Work |
| Location and motion  | Phone sensors                 | Moving at road speed → Drive               |
| Calendar and Threads | Vault                         | Meeting in 20 min → pre-fetch Work         |
| Time and habits      | Timeline (on hub)             | Weekday 8:40 departure                     |
| Explicit choice      | Person                        | "Switch to Focus"                          |

Rules are written in Weft and learned suggestions are only added after
the person accepts them:

space Drive {  
enter when connected("Car-BT") or (speed \> 20 km/h for 60s and not
on_transit)  
mode intent  
allow \[maps.\*, music.\*, calls.\*, messages.read_aloud\]  
lens \[Driving\]  
leave when parked for 2m  
}

Every automatic switch shows a small banner with one-tap undo.

### 10.8 Profile bundle

| Field        | Content                                                                |
|--------------|------------------------------------------------------------------------|
| space        | Space definition (rules, mode, allowed capabilities, Lenses)           |
| vault_slices | Pointers to the data slices allowed in this place, with expiry         |
| sessions     | Live session states (media position, open documents, scroll positions) |
| keys         | Short-lived keys for those slices, encrypted to the receiving hub      |
| limits       | Trust level, expiry time, wipe-on-leave flag                           |
| signature    | Signed by the person's home hub                                        |

### 10.9 Sync engine

- Structured data (notes, Threads, settings, contacts) lives in **CRDT
  documents**, so edits made offline on any device merge without
  conflicts.

- Files and media are **content-addressed blobs**: identical files are
  stored once, and only missing chunks travel.

- **Partial replication** by data class and Space: a phone carries
  recent photos and Drive data, not the whole library.

- The home hub is the master for backups; any node can keep working
  while cut off.

### 10.10 Protocol and transport

- **Discovery:** mDNS on local networks, Bluetooth LE and UWB for nearby
  devices and direction (Flick).

- **Pairing:** QR code or tap; Noise XX handshake bound to a one-time
  secret; device receives its own certificate.

- **Links:** QUIC with mutual TLS; separate streams for control, Surface
  patches, media, and data so a large file never delays a tap.

- **Away from home:** an encrypted tunnel to the home hub
  (WireGuard-style), relayed through our cloud only when a direct path
  is impossible; the relay cannot read traffic.

message Hello {  
string device_id = 1;  
DeviceClass class = 2; // WATCH, GLASSES, PHONE, TABLET, WIDE, TV, CAR,
AUDIO, SENSOR  
Screen screen = 3; // size, density, shape, refresh rate  
repeated Input inputs = 4; // TOUCH, KEYBOARD, VOICE, GAZE, PINCH,
ROTARY, BUTTONS  
repeated Codec decoders = 5; // H264, HEVC, AV1  
uint32 weft_renderer_version = 6;  
repeated Sensor sensors = 7;  
Battery battery = 8;  
Link link = 9; // measured bandwidth, round-trip time, metered or not  
}

### 10.11 Placement scheduler

Every job (an AI call, a capability call, a render, a backup) goes
through the scheduler. First, **hard filters**: nodes not allowed for
the job's data classes are removed; nodes that cannot meet the deadline
are removed. Then the lowest cost wins:

\text{cost}(j,n) = w_t\\\hat{T}(j,n) + w_e\\E(j,n)\\\beta(n) +
w_m\\M(j,n) - w_c\\\mathbb{1}\[\text{model or data already on } n\]

T is the estimated total time (queue + run + network), E the energy, β a
multiplier that grows when the node runs on battery, M the money cost
(cloud or edge fees). Weights differ by priority class: Realtime (car,
glasses), Interactive (a person is waiting), Background (indexing,
backups). Background jobs on a hub can be paused when an interactive job
needs the chip.

### 10.12 Presenter and thin OS

| Part                                            | Job                                                               | Size goal         |
|-------------------------------------------------|-------------------------------------------------------------------|-------------------|
| Boot + Linux kernel (or Android base on phones) | Drivers for the device's own hardware                             | Device's own      |
| Fabric Core (light role)                        | Transport, sync cache, context sensing                            | Tens of MB        |
| Presenter                                       | Draws Weft Surfaces with the GPU, plays video, audio, sends input | Tens of MB        |
| Shell                                           | Canvas, Ask, Spaces, notifications (Moments)                      | Part of Presenter |
| Local cache                                     | Recent Surfaces, Vault slices, offline model on phones            | Configurable      |

On old PCs the thin OS network-boots from the hub; on Pixel phones it is
built on the Android open-source base so all phone hardware keeps
working.

### 10.13 Legacy app hosting

- Android apps: containerised Android on the hub, one instance per
  person, streamed as a VideoSlot card.

- Windows apps: a Windows virtual machine per person on demand (the
  person supplies the licence).

- Linux apps: containers, forwarded window by window.

- Their notifications are routed into Moments; their share and open
  actions are mapped to capabilities where possible.

### 10.14 Hub data model

| Table        | Key columns                                                                       |
|--------------|-----------------------------------------------------------------------------------|
| people       | id, name, role (owner, adult, child, guest), identities (personal, work)          |
| nodes        | id, owner, class, trust level, certificate, capabilities (from Hello), last seen  |
| spaces       | id, owner, rules (Weft), mode, Lenses                                             |
| capabilities | id, publisher, manifest, version, granted permissions                             |
| jobs         | id, kind, priority, data classes, placement, state, timings, result reference     |
| timeline     | time, actor (person, Companion, app), action, inputs summary, result, undo handle |
| vault_index  | blob hash, data class, owner, slices, replicas                                    |
| bundles      | id, target hub, Space, expiry, revoked                                            |

### 10.15 Developer kit

- **CLI and templates** to create an app: Weft cards + capability
  manifests + a WebAssembly component in the developer's language.

- **Simulator** showing the same card on watch, phone, laptop, car,
  glasses and voice, with Lenses applied.

- **APIs available to apps:** Vault slices (with permission),
  notifications into Moments, background jobs via the scheduler, AI
  calls (local models), media streaming.

- **Store** with signed apps and reviews of manifests (what data each
  capability reads).

### 10.16 Security details

- Secure boot and disk keys sealed in the hub's security chip (TPM).

- Apps run in WebAssembly sandboxes or virtual machines; they see only
  granted Vault slices.

- Capability calls carry the person's consent token; payments and
  messages require a fresh confirmation each time.

- Work identity keys are held separately and can be wiped by the
  employer without touching personal data.

- Every pairing, permission change and Companion action is in the
  Timeline.

### 10.17 Failure handling

- Every Ask and job has a deadline; when a node misses it, the scheduler
  retries elsewhere or falls back to the phone.

- Idempotency keys make retries safe after network drops; undo handles
  let any completed action be reversed within its window.

- Presenters keep the last Surface and show stale data clearly marked,
  never a blank screen.

- Hub updates are A/B with automatic rollback; a faulty app is stopped
  without affecting others.

### 10.18 Codebase layout (monorepo)

fabric/  
├─ spec/ \# Weft language spec, protocol .proto files, manifest JSON
Schemas (versioned)  
├─ core/ \# Rust workspace: Fabric Core  
│ ├─ trust/ vault/ sync/ context/ companion/ capabilities/  
│ ├─ scheduler/ runtime-host/ surface-engine/ federation/ timeline/
transport/ update/  
├─ weft/ \# Weft compiler, type checker, formatter, language server  
├─ presenter/ \# Rust renderer (wgpu) + layout engine + text + media  
├─ shells/ \# android/ ios/ macos/ windows/ linux/ web/ watchos/
wearos/  
├─ firmware/ \# glasses, watch, ring, sensors (embedded Rust)  
├─ os/ \# hub image, thin-client image, Android-based phone build, board
support  
├─ legacy/ \# Android container, Windows VM manager, Linux app
forwarding  
├─ models/ \# Python: model evaluation, fine-tuning, packaging for
runtimes  
├─ sdk/ \# developer kit, templates, simulator  
├─ cloud/ \# relay, backup, updates, accounts, store  
├─ hardware/ \# hub box design (phase 3)  
├─ tools/ \# CLI, test harnesses, fake devices, load generators  
└─ docs/ adr/ \# design documents and decision records

### 10.19 Prototype kit

| Role               | Test hardware                                                          |
|--------------------|------------------------------------------------------------------------|
| Home hub           | Desktop or mini PC with a GPU                                          |
| Phone, full OS     | Google Pixel                                                           |
| Phone, app mode    | iPhone or any Android                                                  |
| Laptop, app mode   | MacBook                                                                |
| Old device revived | An old Windows laptop, network-booted                                  |
| Glasses            | Display glasses connected to the Pixel; open camera glasses for vision |
| Watch              | An open smartwatch with custom firmware                                |
| Car hub            | Raspberry Pi with a touchscreen                                        |
| Universal fallback | Any browser                                                            |

## 11. What we solve and what we don't

**Fabric removes the limits that come from devices being weak and
isolated; it cannot remove physical limits or the rules other platforms
enforce.**

| Today's shortcoming                                                     | Fabric     | How                                                       |
|-------------------------------------------------------------------------|------------|-----------------------------------------------------------|
| Devices too weak for big AI, editing, games                             | Solved     | Work placed on the hub, edge or cloud                     |
| Expensive devices needed for performance; devices obsolete in 3–5 years | Solved     | Devices become screens; old ones stay useful              |
| Files, apps, work stuck on one device                                   | Solved     | Vault + sessions follow the person                        |
| Apps limited to one OS                                                  | Solved     | Legacy apps hosted on the hub and streamed                |
| Rigid apps that look the same for everyone                              | Solved     | Cards, parts and Lenses                                   |
| Too many apps and steps for simple tasks                                | Solved     | Ask + Companion + capabilities                            |
| Notification overload                                                   | Solved     | Moments: Now, Soon, Later                                 |
| Data held by companies                                                  | Solved     | Vault on the person's hub; data-class rules               |
| Battery life of screens and radios                                      | Partly     | Less processing on device; screens and radios still drain |
| Slow away from home                                                     | Partly     | Pre-fetch, phone as body hub, edge and cloud overflow     |
| Locked platforms (iPhone, Apple Watch, CarPlay)                         | Partly     | Apps work; their rules still apply                        |
| Display, camera, speaker quality; durability; repair                    | Not solved | Physical hardware                                         |
| Health sensor accuracy                                                  | Not solved | Better analysis, not better measurement                   |
| No power, no network at all                                             | Not solved | Local offline core only                                   |

**New problems we introduce, and how we contain them:** a hub costs
money upfront (start software-only; leasing later); one box is a single
point of failure (phone and cloud fallback; optional second hub); one
box is a security target (secure boot, encryption, sandboxing,
Timeline); good home Wi-Fi becomes essential (bundles, Ethernet for key
devices); and an always-on agent can make mistakes (deterministic Check
stage, confirmations, undo).

## 12. Roadmap

<img src="./media/image10.png" style="width:6in;height:2.26786in"
alt="Roadmap · 4 phases, 3 gates (not to scale)" />

Roadmap · 4 phases, 3 gates (not to scale)

Each phase starts only when its gate is passed; the hardware gate waits
on both paying users and the memory shortage easing.

## Sources

- [Futurum — How Desktop AI Hubs Could Deflect Over 56.23 TWh of Data
  Center Load by 2035 (Jun
  2026)](https://futurumgroup.com/insights/how-desktop-ai-hubs-could-deflect-over-56-23-twh-of-industrial-data-center-load-by-2035/)

- [Open Home Foundation — 2025 Annual Report (Jun
  2026)](https://www.openhomefoundation.org/blog/the-first-of-many-our-2025-annual-report/)

- [C114 — OpenHarmony and HarmonyOS device counts (Sep
  2026)](https://m.c114.com.cn/w126-1317926.html)

- [Huawei Central — HarmonyOS Super
  Device](https://www.huaweicentral.com/huawei-harmonyos-super-device-feature-support-models-list/amp/)

- [MarketsandMarkets edge computing forecast, via Webull (Jul
  2026)](https://www.webull.com.au/news-detail/15226022270100480)

- [GMI — Smart Home Market (Sep
  2026)](https://www.gminsights.com/industry-analysis/smart-home-market)

- [Voxbooster — Smart home statistics
  2026](https://voxbooster.com/blog/smart-home-statistics-2026)

- [PBX Science — Google Fuchsia retrospective
  (2026)](https://pbxscience.com/google-fuchsia-the-os-that-dreamed-too-big-and-delivered-too-little/)

- [Digital Applied — AI product failures: Humane, Rabbit (Mar
  2026)](https://www.digitalapplied.com/blog/ai-product-failures-2026-sora-humane-rabbit-lessons)

- [JamesGames — UGREEN local AI home servers (Sep
  2026)](https://www.jamesgames.com/Story/ugreen-rolls-out-local-ai-home-servers)

- [ZimaSpace — ZimaOS Agent Computer at WAIC
  2026](https://shop.zimaspace.com/blogs/zima-campaign-hub/bringing-personal-ai-home-zimaspace-waic-2026)

- [RuntimeWire — Oki Home local AI PC (Oct
  2026)](https://runtimewire.com/article/oki-home-local-ai-computer-launch)

- [AlgeriaTech — DRAM shortage, citing TrendForce and
  IDC](https://algeriatech.news/dram-memory-shortage-ai-data-centers-hbm-crisis-2026/)

- [Tom's Guide — RAM price crisis
  2026](https://www.tomsguide.com/computing/ram-price-crisis-2026-everything-you-need-to-know)

- [WWDC Notes: Principles of spatial design (WWDC23),
  https://wwdcnotes.com/notes/wwdc23/10072](https://www.tomsguide.com/computing/ram-price-crisis-2026-everything-you-need-to-know)

- [WWDC Notes: Design for spatial user interfaces (WWDC23),
  https://wwdcnotes.com/notes/wwdc23/10076](https://www.tomsguide.com/computing/ram-price-crisis-2026-everything-you-need-to-know)

- [Samsung One UI: Visual depth,
  https://developer.samsung.com/one-ui/structure/visual-depth.html](https://www.tomsguide.com/computing/ram-price-crisis-2026-everything-you-need-to-know)
