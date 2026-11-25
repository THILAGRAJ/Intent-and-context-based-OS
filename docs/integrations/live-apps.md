# Live apps: one engine, apps as data

Fabric connects to real apps without code per app. Each app with a web API is one data file in `demo/hub/apps/`, read by one engine (`demo/hub/src/live/described.rs`). An app's file lists:

- **Tools**: the app's web API as MCP-style tools. Each has a name, what it does, its address, its typed parameters, the values that are always fixed, and its **effect** (`none`, `send`, `share`, `delete` or `money`).
- **Sign-in**: what to ask, which header carries the key, the call that checks it, and which non-secret facts to keep (for example the person's own user id).
- **Show**: which read becomes which activity, its lines, the buttons each item offers (as tool calls with values filled from the answer), and `model_sees`, the only parts the AI model may see.

Apps that ship an official MCP server (Swiggy) connect over MCP directly, using the same tools and rules. **The phone offers its own tools** too: its calendar and alarms (`demo/android/src/tools.rs`, reached through JNI with no Java or Kotlin) answer `Msg::Call` over the secure link, so `calendar.json` and `alarms.json` are data files with `base: phone://phone` like any web app. Telegram's own protocol is the one app that needs code of its own, and it plugs into the same base (`live/mod.rs`).

Adding an event opens the phone's calendar with the event filled in, and the person saves it there. Setting an alarm opens the phone's own Clock app with it filled in, so the person sees it. When the app opens, Android asks once for the Calendar and Location permissions; if the person says no, the calendar's place on screen says how to allow it. When the hub runs offline (`FABRIC_OFFLINE`), only these phone apps are live.

**YouTube** (`youtube.json`) uses the person's own YouTube Data API key, typed on the phone and sealed to the hub like every sign-in; the hub checks it with one cheap call (`i18nRegions`, 1 unit). Nothing is fetched until the person asks ("put on some lofi"), since each search spends 100 of the key's 10,000 free daily units. Results show as a media activity with a Play for each video; the model sees titles only. Play is a phone tool, `watch.show`, which plays the video inside Fabric's own screen, over the activity it came from (`spot`), in YouTube's own embedded player. The phone builds the player's address from the site and the video's id alone, so no call can play anything else. A key goes only to its app's own host: a call to the phone or to another service never carries it. **The player in the scene** (`demo/android/src/player.rs`). The phone floats a web view holding the site's own embedded player exactly over the activity's piece, and moves and resizes it as the scene changes. Fabric draws nothing over it, as YouTube's and Twitch's terms require; its corners are rounded inside its own page, so it sits in the scene without a hard box. When the activity's piece is smaller than 200 by 200 (or leaves the screen), the player hides and the scene shows the activity as usual; when it comes back, the player does too. Stop takes the player away. Android views can only be made on the main thread, so the device core says what it wants and wakes the main thread through a pipe on its looper, all through JNI with no Java or Kotlin. `watch.open` still opens a video in its own app, for when the person wants it full screen.

**Twitch** (`twitch.json`) shows how the engine handles a sign-in in more than one part with no per-app code. The person registers a free app at dev.twitch.tv and types its Client ID and Client Secret, with a space between, on the phone. The file's `exchange` turns them into a token at Twitch's token service (OAuth client credentials). The secret goes only to that service; the API gets the Client ID and the token, as the file's `headers` say. When the token runs out, the next call gets a new one by itself. "Any chess streams?" finds live channels; Watch plays the stream inside Fabric through the same phone tool as YouTube, in Twitch's embedded player (whose `parent` is the player page's own host). Chatting needs the person's own Twitch sign-in and comes later.

Any app's sign-in can use these: `parts` (what is typed, in order), `headers` (filled from what the vault keeps), `exchange` (a token service), `check` (a cheap call that proves it works) and `keep`. Only the app's own service can sign it out: a refusal from the phone or another service never forgets the key.

**Apps with an official MCP server** (`live/mcp.rs`). An app file may name its server (`"mcp": "https://…"`, which must be on the app's own host). The hub then speaks the Model Context Protocol to it over Streamable HTTP. It says hello, keeps the session the server opens, and takes the server's tools beside the file's own; the file's tools win on a clash. The same rules check every call. A server can claim anything about its tools, so its hints are not trusted. Only a tool the app's file names as a read (`mcp_reads`) runs when the person asks, and what it found is shown at once. The file may also give its own words for what a tool does (`mcp_about`); otherwise the server's description is used with control and text-direction characters removed. Every other tool becomes a button whose effect is Unknown, so Fabric always asks the person first. A tool that needs an argument the rules cannot check (an object or a list) is left out. The sign-in is proved by saying hello with it. **Swiggy** uses this: it needs (1) Swiggy's production access, which the person applies for at mcp.swiggy.com/builders, and (2) a sign-in through Swiggy's own page (OAuth 2.1 with PKCE), built once the access is granted, because the redirect address is registered with that application.

**Maps** (`maps.json`) is OpenStreetMap: places from Nominatim and driving directions from OSRM, both free with no sign-in. "A pharmacy near me" is a read the person asks for: the model picks the `search` tool and the hub runs it at once, inside about 5 km around the phone's last known place (`location.here`, never tracked, asked for at most every half minute). Touching "Go to …" keeps that place on the hub (`local: keep`), and the route to it takes the list's place: its title, time left (it grows as the trip nears its end), the next turns, and the real road from OSRM drawn in the scene, fitted to a square by `fit_route`, faintly under everything when the trip is not leading. "Stop" forgets the place. The model sees only place names, never where the person is or the route. Each request names Fabric in its User-Agent, as OpenStreetMap asks, and the hub asks no more than every half minute, within their fair-use rules.

## Who decides what

- **The file decides which calls exist.** Nothing else can ever be sent.
- **Fixed rules check every call**: only listed parameters, each of the right type, every required one present, and fixed values left unchanged.
- **The hosted AI model turns the person's words into one call**, which only becomes a draft with a button. Words alone never send, record or pay anything.
- **A call's effect decides whether Fabric asks first.** Anything other than `none` asks, on the device where it was pressed, and shows the parameters the file marks `show` exactly as they will be sent.
- **Fabric cannot undo what a real app has done**, so it offers no undo for live actions.

## Secrets: nobody sees them

Keys, passwords, tokens and one-time codes are never seen by the AI model, by Claude (which builds Fabric), or by the Fabric phone app.

- **Typing.** The person types a sign-in into Fabric on the phone. The phone seals it to the hub's key straight away (X25519 with ChaCha20-Poly1305, `fabric_secure::seal`), bound to that one app, and keeps nothing. A plain typed message is refused while a sign-in question is open, and is never echoed on screen.
- **Opening.** Only the hub's vault opens the seal, right before the app's check call. The answer never enters the Moment, the screens, the cause line or a log.
- **Keeping.** The vault keeps each app's sign-in in its own file, locked at rest with a key derived from the hub's secret and readable only by the hub's user. If an app refuses the key, the vault forgets it.
- **Sending.** The key is attached to a request only as the request is sent, after every decision about it has been made. Requests go to curl on its standard input, so they never show in the computer's process list.
- **The AI model** sees tool names, tool descriptions, the person's words, and only the parts of each answer the file lists under `model_sees` (for Splitwise, friends' ids and first names: no balances, surnames or emails, following ADR 0006). Credential-like members (`token`, `secret`, `password` and similar) are dropped even if listed. As a last check, any prompt that would contain a value the vault keeps is not sent.
- **Keys typed in the open** (a long run of letters and digits, or a five-to-eight-digit code) are refused, never echoed and never passed on.
- **Each button's effect comes from the call behind it**, not from its label. A live action with no stated effect asks first.
- **Description files and git** hold no secrets. Tests use made-up keys.

## Signing in, app by app

| App | What the person does once |
|---|---|
| Splitwise | Register an app at secure.splitwise.com/apps, then type its API key into Fabric |
| YouTube | Create an API key for "YouTube Data API v3" at console.cloud.google.com |
| Telegram | Create an app at my.telegram.org (without "Telegram" in its name), then type the login code Telegram sends |
| Twitch | Turn on two-step login, then register an app at dev.twitch.tv/console, and type its Client ID and Client Secret with a space between |
| Swiggy | Get production access at mcp.swiggy.com/builders, then sign in with phone number and OTP |
| OpenStreetMap | Nothing |
| Calendar, alarms | Allow Calendar and Location when the app first asks |

Free terms and limits as checked on 2026-11-25: Splitwise is for personal, non-commercial use and has conservative rate limits. YouTube search allows about 100 searches a day, and videos play only in YouTube's own player (at least 200 by 200, with nothing drawn over it). Telegram watches accounts that use outside apps, so Fabric never sends in bulk. Swiggy production access is by invitation. Twitch streams play only in Twitch's own player. OpenStreetMap's free servers are for light personal use.
