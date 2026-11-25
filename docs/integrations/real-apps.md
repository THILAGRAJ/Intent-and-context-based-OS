# Real apps Fabric can connect to, from the Nokia 5.4

Research only, no code yet (2026-11-25). The question: which real apps and services, across every kind of app, can feed live facts and actions into Fabric on the person's phone today, so Fabric stops being a recorded demo and becomes something to live with.

## The short answer

Most of the apps people use in India have **no public way in**: Ola, Rapido, Zepto, Blinkit, WhatsApp, PhonePe and Paytm publish nothing a personal project can use, and Uber's ride API is for approved partners. Waiting for each company is a dead end.

The way in is **the phone itself**. Android lets one app, with the person's permission, see what every other app is doing:

| Android door | What it gives Fabric | Which apps it covers |
|---|---|---|
| **Notification access** (`NotificationListenerService`) | The live status every app already posts: who the driver is, how many minutes away, "order picked up", a new message. Plus the buttons the app attaches (Reply, Call, Track). | Uber, Ola, Rapido, Swiggy, Zomato, Zepto, Blinkit, Amazon, Flipkart, WhatsApp, Telegram, SMS, Gmail, bank alerts... any app |
| **Media sessions** (`MediaSessionManager`; unlocked by the same notification-access grant) | What is playing, the album art or thumbnail the app provides, how far through it is, and working play, pause, next and seek. | Spotify, YouTube Music, JioSaavn, Gaana, YouTube, podcasts |
| **The phone's calendar** (`CalendarContract`, `READ_CALENDAR` permission) | Today's meetings and events, with no sign-in, because the phone already syncs them. | Google Calendar, Outlook, anything synced to the phone |
| **Location** | Where the person is, so weather, drive time and "leave now" are about here, not a fixed place. | The phone's GPS |
| **Open another app** (intents and deep links) | Fabric can hand off what it cannot do itself: navigate in Maps, dial the driver, open the order, pay through a UPI app where the person confirms. | Google Maps, the dialer, any app with deep links, every UPI app (`upi://pay`) |

These are facts, not screens. **Fabric never shows a notification as a notification.** A ride notification becomes the driver's face, the countdown and the moving route, drawn by Fabric in the scene and growing as the cab nears; it simply never appears as a banner. That keeps the rules: no cards, no notification look.

## What it takes in our code

Today the phone app is pure Rust (`demo/android`, `hasCode="false"`), it only receives screens, and the hub's live apps are three public services (Open-Meteo, OSRM, TheMealDB) plus mocks for the ride and shopping (`demo/hub/src/apps/mod.rs`). Everything else comes from recorded inputs (`demo/hub/scenes/*.events`).

Four structural pieces, built once, make every app above work. None of it is per-app code:

1. **A small Kotlin listener inside the phone app.** Android only grants notification and media access to a Java/Kotlin service, so the "no Kotlin" shell gets its first few hundred lines. It only listens and forwards; it decides nothing.
2. **A new link message, phone to hub: "this happened on the phone"** (an app, its title, its text, its picture, its buttons, the media position). Same encrypted link as today.
3. **One general "phone source" in the hub** that turns those events into activities in the Moment, exactly like the recorded `notify`/`update` lines do now. The recorded scenes become optional test inputs; the live phone replaces them.
4. **App descriptions as data, written by AI** (ADR 0007 already allows `ai_written`). Each app gets a description: what its notifications mean, which fields are personal or money, which buttons are safe. Uber, Swiggy and WhatsApp are rows of data, not code paths. Where an app's wording is free text ("Ravi is 4 min away in a white Dzire"), the hosted model (ADR 0006) pulls out the facts. Driver names, plates and message text are Personal data under ADR 0006: sent minimised and only over HTTPS. Bank text is Finance and health data is Health, so neither is sent to a model by default. This widens what the D10 composer receives today (ids and titles only, never messages or plates), so it needs its own review when built.

Actions go back the same way: a tap on "Reply" in Fabric fires the app's own Reply (Android `RemoteInput`), so the message is really sent by WhatsApp. A suggested reply comes from the wording step and is never sent without the person tapping it; "Call driver" fires the app's own button or the dialer. Money is never moved by Fabric: it opens the paying app and the person confirms there (the D8 ask-first rules already treat Money as highest stakes).

### Two honest limits, and one decision for the person

- **Where the hub runs (the person's decision).** The hub runs on a computer (Codespace now, the mini PC later). Out of the house on mobile data, the phone cannot reach a hub at home without a tunnel. The hub is plain Rust with no GPU, so one option is **running the hub inside the phone app** while Android stays, and moving it to the mini PC later; the other is keeping it on a computer and reaching it through a tunnel. This is an architecture choice for the person, not settled here. The phone option also needs one change: the hub fetches the web through the `curl` program, which Android does not have.
- **What a notification does not say.** Apps put only a summary in their notifications. Uber's notification has the driver, plate and minutes, but not the car's live position, so Fabric draws the route from OSRM and the time from the notification rather than the real car dot. Delivery apps are similar.

## App by app

Effort is in our daily budget of about 1000 lines a day. "Foundation" means pieces 1 to 4 above, roughly 2 to 3 days once; after that most apps cost only a description.

### Through the phone (no company permission needed)

| App | What Fabric could show | What Fabric could do | Limits | Effort after foundation |
|---|---|---|---|---|
| **Uber, Ola, Rapido** | Driver name and photo, plate, minutes away, trip status, fare; the ride grows as arrival nears | Call driver, share trip (the app's own buttons), open the app | Only what each app puts in its notification; wording changes between app versions, so the model reads it | Small (descriptions) |
| **Swiggy, Zomato, Zepto, Blinkit** | Order status and minutes to arrival, rider name, what was ordered | Call rider, track in app | Same as above | Small |
| **Spotify, YouTube Music, JioSaavn, Gaana, YouTube** | Song or video title, artist, album art or thumbnail, progress ring | Play, pause, next, previous, seek, for real | Covers what is playing now, not searching the catalogue | Small |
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

## Every kind of app, category by category

The tables above go deep on the apps in the first set. This section covers the rest of the app world, global and Indian, so nothing is left out. For each category: the apps, how Fabric gets in, what it could show and do, and what stops it.

**How to read "way in":**
- **Phone**: notification access, media sessions, phone calendar, location or other on-phone data. Needs only the person's permission, works for every app in the category, and is covered by the shared foundation above.
- **Open**: a public service anyone can use, often free, sometimes with a key.
- **Sign-in**: the company has a public developer service, and the person signs in to their own account once. Usually fine for personal use.
- **Partner**: the company only lets approved businesses in, usually under a contract or a licence.
- **Hand-off**: Fabric can open the app at the right place (deep link or intent), and the person finishes there.
- **None**: there is no way in beyond what the app puts in its notifications.

Facts about company programmes are as of November 2026 and change often, so each one is checked again before it is built.

### Getting around

| Category | Apps | Way in | What Fabric could show and do | Limits |
|---|---|---|---|---|
| Cabs and autos | Uber, Ola, Rapido, BluSmart, Namma Yatri | Phone; Hand-off; Uber Partner | Driver, plate, minutes away, fare; call, share trip. Namma Yatri is built on ONDC, India's open network for commerce, which is the most open way in among these | Booking from Fabric needs partner access |
| Maps and navigation | Google Maps, MapmyIndia (Mappls), OpenStreetMap | Open (OpenStreetMap, OSRM); Sign-in (Mappls, Google Maps Platform keys); Hand-off | The route drawn in the scene, leave-now time, live turn-by-turn as a media-like session; "navigate" hands off to Maps | Google Maps Platform needs a billing account; free OpenStreetMap servers are for light use only |
| Trains | IRCTC, Indian Railways (NTES), Where is my Train, ixigo, ConfirmTkt | Phone (booking and PNR SMS, app alerts); None officially | PNR status, platform, delay, coach and seat, countdown to departure | No official public train API; third-party ones break and may breach terms |
| Metro and buses | Delhi, Bengaluru, Mumbai and Chennai metro apps, city bus apps, Chalo, Moovit | Open (some cities publish GTFS timetables); Phone; Hand-off | Next train, walk-to-station time, QR ticket via hand-off | City by city; many have no live data |
| Flights | IndiGo, Air India, Akasa, MakeMyTrip, Google Flights | Phone (booking emails, app alerts); Open-ish (flight status services, usually paid) | Gate, boarding countdown, delay, baggage belt; the airport moment from the concept video | Live flight data with good coverage costs money |
| Hotels and stays | MakeMyTrip, Goibibo, Booking.com, Airbnb, OYO | Phone (confirmations, check-in reminders); Hand-off | Check-in time, address, route there | No personal booking APIs |
| Car, fuel, tolls, parking | FASTag (bank apps, Paytm), Park+, fuel apps, car makers' apps | Phone (FASTag deduction SMS) | "₹85 toll paid", low FASTag balance, parking time left | Finance data: shown, never acted on by Fabric |

### Food, groceries and shopping

| Category | Apps | Way in | What Fabric could show and do | Limits |
|---|---|---|---|---|
| Food delivery | Swiggy, Zomato, EatSure, Domino's | Phone; Swiggy and Zomato MCP servers (Sign-in to build, Partner for real use) | Order status, rider and minutes away; with Swiggy MCP: search, cart, order and track from Fabric | Ordering through MCP needs Swiggy's approval for real use |
| Quick commerce and groceries | Zepto, Blinkit, Swiggy Instamart, BigBasket, JioMart, Flipkart Minutes | Phone; Swiggy Instamart via MCP | "Arriving in 6 min", what's in the bag; reorder via Instamart MCP | Others have no way in |
| Shopping | Amazon, Flipkart, Myntra, Meesho, Ajio, Nykaa, Tata CLiQ | Phone; Hand-off; Amazon and Flipkart affiliate product APIs (Partner) | Delivery status, price-drop alerts, the product picture from the concept video | Affiliate APIs give catalogue data, not your orders, and need affiliate sales to stay open |
| Open commerce network | ONDC buyer apps (Paytm, Magicpin, Ola, PhonePe Pincode) | Partner (registering as an ONDC buyer app) | One way to search and order across many sellers | Registration and compliance; a large project, later |
| Restaurants and tables | Zomato, Swiggy Dineout, EazyDiner, Google | Swiggy Dineout MCP; Phone; Hand-off | Table time, booking, route there | Same approval as Swiggy |

### Money

| Category | Apps | Way in | What Fabric could show and do | Limits |
|---|---|---|---|---|
| UPI and wallets | Google Pay, PhonePe, Paytm, BHIM, CRED, Amazon Pay | Phone; Hand-off (`upi://pay` opens any UPI app) | "₹312 paid to Uber", money received, a pending collect request; pay via hand-off, the person confirms with their PIN in the UPI app | Fabric never holds or moves money; Finance data never goes to a model |
| Banks | SBI YONO, HDFC, ICICI iMobile, Axis, Kotak | Phone (SMS and app alerts) | Balance after a payment, salary credited, card bill due | Bank alerts carry codes: one-time codes are never shown on other devices, logged or sent anywhere |
| Account aggregator | Sahamati network apps (Finvu, OneMoney, CAMS Finserv) | Partner (needs an RBI-regulated licence as a "financial information user") | Full statements across banks, with the person's consent | Not available to a personal project |
| Investing | Zerodha Kite, Groww, Upstox, Angel One, INDmoney | Sign-in (Zerodha Kite Connect is paid; Upstox and Angel One have developer APIs); Phone | Portfolio up or down today, order filled, SIP due | Trading actions are Money and always ask first; paid plans for some |
| Bills and recharges | CRED, Paytm, Airtel Thanks, MyJio, electricity board apps | Phone; Hand-off | Bill due in 3 days, data pack running low | No personal APIs |
| Insurance and loans | PolicyBazaar, Acko, Bajaj Finserv | Phone | Renewal due, EMI tomorrow | Notifications only |

### Talking to people

| Category | Apps | Way in | What Fabric could show and do | Limits |
|---|---|---|---|---|
| Chat | WhatsApp, Telegram, Signal, SMS, RCS, Instagram DMs, Arattai | Phone (with real replies via `RemoteInput`); Telegram Bot API (Open, bots only) | Who wrote, what they said, a suggested reply sent on tap | WhatsApp's Business API is for businesses, not personal chats |
| Calls | Phone dialer, WhatsApp calls, Truecaller | Phone (call state permission, call notifications); Hand-off (dial) | Who is calling, with context ("Ravi, your driver"), missed calls | Answering from Fabric needs extra phone permissions; later |
| Email | Gmail, Outlook, Zoho Mail | Phone; Sign-in (Gmail API, Microsoft Graph, Zoho) | Who sent it, what it is about, a suggested reply | Google warns at sign-in until the app is verified; fine for one person |
| Social feeds | Instagram, Facebook, X, LinkedIn, Threads, ShareChat, Moj, Josh, Reddit | Phone; Sign-in for a few (Reddit API, Bluesky open protocol, Mastodon open) | Likes, comments, mentions; a post as part of the scene | Meta and X give personal feeds to almost no one; Bluesky and Mastodon are fully open |
| Video calls and meetings | Google Meet, Zoom, Teams | Phone calendar; Hand-off (join link); Sign-in (Zoom, Graph) | "Standup in 4 min", join in one tap | Joining hands off to the app |

### Work and getting things done

| Category | Apps | Way in | What Fabric could show and do | Limits |
|---|---|---|---|---|
| Calendar | Google Calendar, Outlook, Zoho | Phone (`CalendarContract`); Sign-in | Next meeting growing as it nears, travel time to it | Writing events needs `WRITE_CALENDAR` |
| Notes and tasks | Google Keep, Google Tasks, Notion, Todoist, Microsoft To Do, Evernote, Obsidian | Sign-in (Tasks, Notion, Todoist, To Do have APIs; Keep only for business accounts); files for Obsidian | Today's three things, a note tied to the meeting, tick off a task | Keep has no personal API |
| Work chat and tracking | Slack, Teams, Jira, GitHub, Asana, Trello, Linear | Sign-in (all have APIs); Phone | A message waiting on you, a review asked of you, the build that broke | Work accounts may need an admin's approval |
| Files and documents | Google Drive, OneDrive, Dropbox, DigiLocker | Sign-in (Drive, OneDrive, Dropbox); DigiLocker Partner | The document the meeting is about; your licence or Aadhaar when asked for it | DigiLocker APIs are for registered organisations |
| Clock, alarms and reminders | Clock app, Google Assistant reminders | Phone (alarm intents; reminders via notifications) | The alarm as a glowing ring, the time left before leaving | Reading other apps' alarms is limited |

### Entertainment

| Category | Apps | Way in | What Fabric could show and do | Limits |
|---|---|---|---|---|
| Music and podcasts | Spotify, YouTube Music, JioSaavn, Gaana, Wynk, Apple Music, Pocket FM, Spotify podcasts | Phone (media sessions); Spotify Sign-in | Now playing with art, controls that work; search and playlists through Spotify | Spotify's developer service needs Premium and allows 5 users |
| Video and streaming | YouTube, Netflix, JioHotstar, Prime Video, SonyLIV, ZEE5, MX Player | Phone (media sessions for most players); YouTube Data API (Open, with a key); Hand-off | What's playing and how far in, resume on the TV later, the new episode out today | Streaming apps don't share watch lists; some block their media controls |
| Short video | Instagram Reels, YouTube Shorts, Moj, Josh | Phone; Hand-off | The reel from the concept video, as a picture with a play hand-off | Reels can't be played inside Fabric |
| Live sports and scores | Cricbuzz, ESPNcricinfo, JioHotstar, Dream11 | Phone (score alerts); paid cricket data services | Live score as a quiet ring, the wicket moment brought forward | Official live data is paid; fantasy apps are Money |
| Books and audiobooks | Kindle, Audible, Kuku FM, Google Play Books | Phone (media sessions for audio) | Chapter progress, sleep timer | Reading progress isn't shared |
| Gaming | BGMI, Free Fire, Ludo King, chess apps, Steam | Phone; Lichess and Chess.com (Open) | The gaming moment from the concept video: your turn, friends online | Most games share nothing |
| Events and tickets | BookMyShow, District, Paytm Insider, Swiggy Scenes | Phone (ticket confirmations); Swiggy Scenes MCP | Show time, seat, route to the venue, QR via hand-off | Same Swiggy approval |

### Health, home and daily life

| Category | Apps | Way in | What Fabric could show and do | Limits |
|---|---|---|---|---|
| Health and fitness | Google Fit, Health Connect, Samsung Health, Fitbit, Strava, HealthifyMe, Cult.fit, noise and boAt watch apps | Phone (Health Connect gathers steps, sleep, heart rate from many apps with one permission; it runs on Android 12 as an app); Strava Sign-in | Steps toward the day's goal, a run in progress, sleep last night | Health data never reaches a model (ADR 0006); Strava limits its free service |
| Medicine and doctors | Apollo 24/7, PharmEasy, Tata 1mg, Practo, ABHA (India's health ID), Aarogya Setu | Phone; ABHA Partner | Medicine delivery status, appointment time, a pill reminder | ABHA records need a registered health organisation; Health class always |
| Smart home | Google Home, Alexa, Mi Home, Tuya and Smart Life (Wipro, Syska, Havells), Philips Hue, Matter devices, Home Assistant | Sign-in (Google Home APIs, Tuya cloud, Hue, Home Assistant are all open to developers); Matter on the local network | Lights dimming with the evening scene, who's at the door, AC on before you get home | Door locks always ask first, like Money (the `unlock` capability is already Money in `apps/describe.rs`); each brand's cloud differs |
| Security cameras and doorbells | Mi, Qubo, TP-Link Tapo, Ring | Phone (motion alerts); some Sign-in | Who is at the door, with the camera picture brought forward | Live video mostly locked to the brand's app |
| Weather and air | Open-Meteo, IMD, AQI apps | Open (Open-Meteo already in; air quality from Open-Meteo too) | Rain in 20 minutes, carry an umbrella, the air outside today | None that matter |
| News | Google News, Inshorts, Dailyhunt, The Hindu, Times of India, BBC | Open (most papers publish RSS feeds); Phone | Two lines that matter today, read on the TV later | Full articles stay with the publisher |
| Learning | Duolingo, BYJU'S, Unacademy, PhysicsWallah, Coursera, Khan Academy | Phone; Hand-off | Today's streak, class starting in 10 min | No personal APIs |
| Jobs and people | LinkedIn, Naukri, Indeed | Phone | Interview reminders, a recruiter's message | Personal APIs closed |
| Religion and calendar | Panchang and prayer-time apps | Open (computed from date and place) | Today's festival, sunrise, prayer times | — |

### Government services (India)

| Category | Apps | Way in | What Fabric could show and do | Limits |
|---|---|---|---|---|
| Documents | DigiLocker, mAadhaar, mParivahan (licence and car papers) | Partner (DigiLocker API for registered organisations); Hand-off | Show the licence when a policeman asks, renewal due | Personal access only inside the official apps |
| Services | UMANG, state e-district apps, Passport Seva, EPFO, Income Tax | Phone (SMS and email updates); Hand-off | PF credited, passport application status, tax refund issued | No personal APIs |
| Alerts | NDMA SACHET disaster alerts, cell broadcast alerts | Phone (other apps can't receive cell-broadcast alerts directly; Fabric sees the system alerts app's notification through notification access) | Flood or cyclone warnings, always brought to the front | Must never be hidden or reworded (a `must_show` field) |

### What the whole survey says

- **The phone covers almost everything.** Nearly every category has a phone way in, so one shared foundation reaches thousands of apps. Company services add depth (ordering, searching, controlling), not reach.
- **Open services are rich** where data is public: weather, maps, routes, timetables, news, open social networks (Bluesky, Mastodon), chess, Telegram bots and smart homes.
- **Personal accounts with real developer services** are the next layer: Google (Calendar, Gmail, Tasks, Drive, Home), Microsoft, Notion, Todoist, Slack, GitHub, Spotify, Strava, Zerodha, Upstox and Reddit.
- **India's own open networks** (ONDC for commerce, account aggregators for money, ABHA for health, DigiLocker for documents) are designed for exactly this kind of product, but each needs Fabric to be a registered organisation. That is a business step for later, not a coding step.
- **Closed doors** (WhatsApp personal chats, Instagram, Netflix, Ola, Zepto, banks) stay notification-only. That is enough for Fabric to know the moment, and it hands off for the action.

## Recommended first set

Four connections, one shared foundation, chosen so the person can **live a real morning or evening on their own Nokia** instead of a recorded one:

1. **Music and video playing now** (media sessions, same grant as notifications). Whatever plays in Spotify, YouTube Music or JioSaavn appears in the scene with its real art, and play/pause/next work. The quickest win and a big visual.
2. **Ride and food delivery** (notifications from Uber, Ola, Rapido, Swiggy, Zomato, Zepto, Blinkit). This turns the cab-ride concept into the real thing: book a cab or order food in the usual app, then watch Fabric make it the leading activity, grow it as arrival nears and let it go when it is done. The route is drawn from OSRM.
3. **Messages with real replies** (WhatsApp, Telegram, SMS notifications). A message slides in only when it matters, with a reply Fabric suggests, and tapping it really sends it through WhatsApp.
4. **Today's calendar and weather where the person is** (phone calendar, phone location, Open-Meteo). The next meeting grows as it nears; weather and leave-now times are about the person's real place.

Together they make Fabric share one screen between four real, changing activities from different apps, which is the core idea, with no company's approval needed.

**Suggested order:** foundation (Kotlin listener, phone-to-hub message, phone source, app descriptions, hub on the phone) about 3 days; then music, rides and deliveries, messages, calendar at about half a day to a day each. Roughly a week at the daily budget. Swiggy ordering through its MCP server is the natural next step after that, once we apply for access.

## What the person will see on first install

Android will ask three times, once each: allow **Notification access** for Fabric (Settings opens on its own; this one grant also covers what is playing), allow **Location**, and allow **Calendar**. Nothing else.

On Android 13 and newer (not the Nokia today, which is on 12), an app installed from outside the Play Store has notification access blocked as a "Restricted setting" until the person allows it: App info, then the ⋮ menu, then "Allow restricted settings". The first run should say plainly what Fabric reads and that bank and health text never leaves the phone's hub.

## Sources

- Android: [NotificationListenerService](https://developer.android.com/reference/android/service/notification/NotificationListenerService), [MediaSessionManager](https://developer.android.com/reference/android/media/session/MediaSessionManager), [CalendarContract](https://developer.android.com/reference/android/provider/CalendarContract), [RemoteInput](https://developer.android.com/reference/android/app/RemoteInput)
- Nokia 5.4 runs Android 12: [nokiamob](https://nokiamob.net/2022/08/03/nokia-5-4-apparently-receiving-android-12-update/), [androidupdatetracker](https://www.androidupdatetracker.com/p/nokia-5.4)
- Swiggy MCP: [what it is](https://mcp.swiggy.com/builders/docs/start/what-is-swiggy-mcp/), [developer quickstart](https://mcp.swiggy.com/builders/docs/start/developer/), [Builders Club, YourStory](https://yourstory.com/2026/04/swiggy-opens-ai-commerce-stack-to-external-developers-with-builders-club)
- Zomato MCP: [Analytics Vidhya](https://www.analyticsvidhya.com/blog/2025/11/zomato-mcp-server/)
- Spotify: [Feb 2026 developer access update](https://developer.spotify.com/blog/2026-02-06-update-on-developer-access-and-platform-security), [Jul 2026 quota update](https://developer.spotify.com/blog/2026-07-23-web-api-quota-updates)
- Uber: [Riders API](https://developer.uber.com/docs/riders/introduction)
- Health Connect: [Android developers](https://developer.android.com/health-and-fitness/guides/health-connect)
- Google Home APIs: [developers.home.google.com](https://developers.home.google.com/apis)
- ONDC: [ondc.org](https://ondc.org/)
- Account aggregators: [Sahamati](https://sahamati.org.in/)
- DigiLocker partner APIs: [partners.digitallocker.gov.in](https://partners.digitallocker.gov.in/)
- ABHA / Ayushman Bharat Digital Mission: [abdm.gov.in](https://abdm.gov.in/)
- Zerodha Kite Connect: [kite.trade](https://kite.trade/)
