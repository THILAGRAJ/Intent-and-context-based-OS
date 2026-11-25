# Real apps Fabric can connect to, from the Nokia 5.4

Research only, no code yet (2026-11-25). The question: which real apps and services can feed live facts and actions into Fabric on the person's phone today, so Fabric stops being a recorded demo and becomes something to live with.

## The short answer

Most of the apps people use in India have **no public way in**: Ola, Rapido, Zepto, Blinkit, WhatsApp, PhonePe and Paytm publish nothing a personal project can use, and Uber's ride API is for approved partners. Waiting for each company is a dead end.

The way in is **the phone itself**. Android lets one app, with the person's permission, see what every other app is doing:

| Android door | What it gives Fabric | Which apps it covers |
|---|---|---|
| **Notification access** (`NotificationListenerService`) | The live status every app already posts: who the driver is, how many minutes away, "order picked up", a new message. Plus the buttons the app attaches (Reply, Call, Track). | Uber, Ola, Rapido, Swiggy, Zomato, Zepto, Blinkit, Amazon, Flipkart, WhatsApp, Telegram, SMS, Gmail, bank alerts... any app |
| **Media sessions** (`MediaSessionManager`) | What is playing, the album art or video frame, how far through it is, and working play, pause, next and seek. | Spotify, YouTube Music, JioSaavn, Gaana, YouTube, podcasts |
| **The phone's calendar** (`CalendarContract`) | Today's meetings and events, with no sign-in, because the phone already syncs them. | Google Calendar, Outlook, anything synced to the phone |
| **Location** | Where the person is, so weather, drive time and "leave now" are about here, not a fixed place. | The phone's GPS |
| **Open another app** (intents and deep links) | Fabric can hand off what it cannot do itself: navigate in Maps, dial the driver, open the order, pay through a UPI app where the person confirms. | Google Maps, the dialer, any app with deep links, every UPI app (`upi://pay`) |

These are facts, not screens. **Fabric never shows a notification as a notification.** A ride notification becomes the driver's face, the countdown and the moving route, drawn by Fabric in the scene and growing as the cab nears; it simply never appears as a banner. That keeps the rules: no cards, no notification look.

## What it takes in our code

Today the phone app is pure Rust (`demo/android`, `hasCode="false"`), it only receives screens, and the hub's live apps are three public services (Open-Meteo, OSRM, TheMealDB) plus mocks for the ride and shopping (`demo/hub/src/apps/mod.rs`). Everything else comes from recorded inputs (`demo/hub/scenes/*.events`).

Four structural pieces, built once, make every app above work. None of it is per-app code:

1. **A small Kotlin listener inside the phone app.** Android only grants notification and media access to a Java/Kotlin service, so the "no Kotlin" shell gets its first few hundred lines. It only listens and forwards; it decides nothing.
2. **A new link message, phone to hub: "this happened on the phone"** (an app, its title, its text, its picture, its buttons, the media position). Same encrypted link as today.
3. **One general "phone source" in the hub** that turns those events into activities in the Moment, exactly like the recorded `notify`/`update` lines do now. The recorded scenes become optional test inputs; the live phone replaces them.
4. **App descriptions as data, written by AI** (ADR 0007 already allows `ai_written`). Each app gets a description: what its notifications mean, which fields are personal or money, which buttons are safe. Uber, Swiggy and WhatsApp are rows of data, not code paths. Where an app's wording is free text ("Ravi is 4 min away in a white Dzire"), the hosted model (ADR 0006) pulls out the facts; Health and bank text never go to a model.

Actions go back the same way: a tap on "Reply" in Fabric fires the app's own Reply (Android `RemoteInput`), so the message is really sent by WhatsApp; "Call driver" fires the app's own button or the dialer. Money is never moved by Fabric: it opens the paying app and the person confirms there (the D8 ask-first rules already treat Money as highest stakes).

### Two honest limits to decide on

- **Where the hub runs.** The hub runs on a computer (Codespace now, the mini PC later). Out of the house on mobile data, the phone cannot reach a hub at home without a tunnel. The hub is plain Rust with no GPU, so the simplest real-life setup is **running the hub inside the phone app** while Android stays, and moving it to the mini PC later. That also needs one change: the hub fetches the web through the `curl` program, which Android does not have.
- **What a notification does not say.** Apps put only a summary in their notifications. Uber's notification has the driver, plate and minutes, but not the car's live position, so Fabric draws the route from OSRM and the time from the notification rather than the real car dot. Delivery apps are similar.

## App by app

Effort is in our daily budget of about 1000 lines a day. "Foundation" means pieces 1 to 4 above, roughly 2 to 3 days once; after that most apps cost only a description.

### Through the phone (no company permission needed)

| App | What Fabric could show | What Fabric could do | Limits | Effort after foundation |
|---|---|---|---|---|
| **Uber, Ola, Rapido** | Driver name and photo, plate, minutes away, trip status, fare; the ride grows as arrival nears | Call driver, share trip (the app's own buttons), open the app | Only what each app puts in its notification; wording changes between app versions, so the model reads it | Small (descriptions) |
| **Swiggy, Zomato, Zepto, Blinkit** | Order status and minutes to arrival, rider name, what was ordered | Call rider, track in app | Same as above | Small |
| **Spotify, YouTube Music, JioSaavn, Gaana, YouTube** | Song or video title, artist, album art or frame, progress ring | Play, pause, next, previous, seek, for real | Covers what is playing now, not searching the catalogue | Small |
| **WhatsApp, Telegram, SMS, Signal** | Who wrote, what they said, a suggested reply written by Fabric | Reply for real, mark as read | Only messages that arrive while Fabric listens; no chat history; group media not included | Small |
| **Gmail, Outlook** | Sender, subject, first lines | Archive or reply, if the app offers the button | Same | Small |
| **Calendar (phone)** | Next meeting, time left, place, who | Open in calendar, navigate to it | Read only at first | Small to medium |
| **Phone itself** | Location, battery, headphones in, charging | Feeds every other activity (weather here, leave-now time) | Location needs the person's permission | Small |
| **Amazon, Flipkart** | Delivery status ("out for delivery, arriving today") | Open the order | Notification only | Small |
| **Bank and UPI apps** | "₹312 paid to Uber", low balance | Open the app | Treated as Finance data: never sent to a model, never acted on | Small, but strict rules |

**Accessibility access** (reading and tapping inside other apps' screens) would reach much further, for example the live car on the Uber map, but it is the most sensitive permission on Android, Google restricts it, and apps change their screens often. Not recommended now.

### Through a company's own service, from the hub

| Service | What it adds | How it connects | Limits | Effort |
|---|---|---|---|---|
| **Open-Meteo, OSRM** (already in) | Weather and drive times for where the person really is | Public, no key | OSRM's public server is for light use | Done; needs the phone's location |
| **OpenStreetMap** | A real map to draw the route on | Public map data | Its free map server is for light personal use only | Medium (draw the map in our painter) |
| **Swiggy (Food, Instamart, Dineout)** | Search, menus, cart, place and track orders from Fabric, not just watch | Swiggy's MCP servers; the person signs in with phone number and OTP | Free to build and test on a home computer; real use needs Swiggy to approve us (invite, partner terms); India only | Medium |
| **Zomato** | Similar food ordering | Zomato MCP server | Similar sign-in; terms less clear | Medium |
| **Google Calendar, Gmail, Tasks** | Full calendar and mail, not only what reaches the phone | Google sign-in, free for personal use in "testing" mode | Google warns at sign-in until verified; fine for one person | Medium |
| **Spotify Web API** | Playlists, search, "play this on the phone" | Spotify sign-in | Since 2026 needs Spotify Premium and allows 5 users per app; endpoint list shrinking | Medium; media sessions already cover playback |
| **YouTube Data API** | Search, the reel's title and picture | Free key | Daily quota | Small |
| **Telegram Bot API** | A Fabric bot the person can talk to from anywhere | Free, open | Bot chats only, not personal chats | Small |
| **Uber Riders API** | Booking a ride from Fabric | Uber developer account | Ride booking is for approved partners; not realistic for us now | Not now |
| **Ola, Rapido, Zepto, Blinkit, WhatsApp personal, PhonePe, Paytm** | — | No public way in | — | Phone route only |

## Recommended first set

Four connections, one shared foundation, chosen so the person can **live a real morning or evening on their own Nokia** instead of a recorded one:

1. **Music and video playing now** (media sessions). Whatever plays in Spotify, YouTube Music or JioSaavn appears in the scene with its real art, and play/pause/next work. The quickest win and a big visual.
2. **Ride and food delivery** (notifications from Uber, Ola, Rapido, Swiggy, Zomato, Zepto, Blinkit). This turns the cab-ride concept into the real thing: book a cab or order food in the usual app, then watch Fabric make it the leading activity, grow it as arrival nears and let it go when it is done. The route is drawn from OSRM.
3. **Messages with real replies** (WhatsApp, Telegram, SMS notifications). A message slides in only when it matters, with a reply Fabric suggests, and tapping it really sends it through WhatsApp.
4. **Today's calendar and weather where the person is** (phone calendar, phone location, Open-Meteo). The next meeting grows as it nears; weather and leave-now times are about the person's real place.

Together they make Fabric share one screen between four real, changing activities from different apps, which is the core idea, with no company's approval needed.

**Suggested order:** foundation (Kotlin listener, phone-to-hub message, phone source, app descriptions, hub on the phone) about 3 days; then music, rides and deliveries, messages, calendar at about half a day to a day each. Roughly a week at the daily budget. Swiggy ordering through its MCP server is the natural next step after that, once we apply for access.

## What the person will see on first install

Android will ask twice, once each: allow **Notification access** for Fabric (Settings opens on its own), and allow **Location**. Nothing else. The first run should say plainly what Fabric reads and that bank and health text never leaves the phone's hub.

## Sources

- Android: [NotificationListenerService](https://developer.android.com/reference/android/service/notification/NotificationListenerService), [MediaSessionManager](https://developer.android.com/reference/android/media/session/MediaSessionManager), [CalendarContract](https://developer.android.com/reference/android/provider/CalendarContract), [RemoteInput](https://developer.android.com/reference/android/app/RemoteInput)
- Nokia 5.4 runs Android 12: [nokiamob](https://nokiamob.net/2022/08/03/nokia-5-4-apparently-receiving-android-12-update/), [androidupdatetracker](https://www.androidupdatetracker.com/p/nokia-5.4)
- Swiggy MCP: [what it is](https://mcp.swiggy.com/builders/docs/start/what-is-swiggy-mcp/), [developer quickstart](https://mcp.swiggy.com/builders/docs/start/developer/), [Builders Club, YourStory](https://yourstory.com/2026/04/swiggy-opens-ai-commerce-stack-to-external-developers-with-builders-club)
- Zomato MCP: [Analytics Vidhya](https://www.analyticsvidhya.com/blog/2025/11/zomato-mcp-server/)
- Spotify: [Feb 2026 developer access update](https://developer.spotify.com/blog/2026-02-06-update-on-developer-access-and-platform-security), [Jul 2026 quota update](https://developer.spotify.com/blog/2026-07-23-web-api-quota-updates)
- Uber: [Riders API](https://developer.uber.com/docs/riders/introduction)
