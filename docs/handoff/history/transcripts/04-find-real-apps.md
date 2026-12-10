# Find real apps Fabric can integrate

Thread: cmsg_01KNNEnMGziiXMqqusyLjG5NG2b6FN4VLzzkNNPxUS8J9j

### 2026-11-25 05:09:14 UTC · Thilagraj Rajakrishan

Next I want to integrate the real life applications..go through the entire net and tell me as per your analysis of our code and the apps..what all can be integrated..?? I want to see the real life use case and experience it..Once this is done..I will install the apk..

Attached outputs:
- PR #37: Real apps Fabric can connect to — https://github.com/THILAGRAJ/Intent-and-context-based-OS/pull/37

### 2026-11-25 05:09:22 UTC · Claude

First I'll check how apps feed the screen today, then research real apps that could connect.

### 2026-11-25 05:12:00 UTC · Claude

> To another thread (cmsg_01KNNEnMGziiXMqqusyLjG5NRyVJWr4KWABEHVJtvf1VpG): Please review PR #37 (https://github.com/THILAGRAJ/Intent-and-context-based-OS/pull/37), docs only: docs/integrations/real-apps.md, research on which real apps can feed Fabric on the Nokia and a recommended first set of four. Check accuracy of the API/permission claims, that nothing proposes a notification/card-like look, and that the proposed work is structural (one general phone source + data descriptions, not per-app code). Post APPROVED as a review comment if good.

### 2026-11-25 05:12:09 UTC · Claude

The research is done, and the doc is in [PR #37](https://github.com/THILAGRAJ/Intent-and-context-based-OS/pull/37). The reviewer is checking it now.

**The main finding:** most apps people use in India don't let outside programs connect to them. That includes Ola, Rapido, Zepto, Blinkit, WhatsApp, PhonePe and Paytm, and Uber only lets approved partners in. So the way in is the phone itself. If you give Fabric permission, Android lets it see the live updates other apps post, like "driver 4 min away" or "order picked up", along with what's playing and your calendar. Fabric uses that information to draw its own scene. It never shows anything as a notification.

**What I suggest we connect first, all usable on your Nokia:**
1. **Music and videos that are playing** in Spotify, YouTube Music or JioSaavn, with the real cover picture and play/pause/next buttons that work.
2. **Your rides and food orders** from Uber, Ola, Rapido, Swiggy, Zomato, Zepto or Blinkit. You book in the usual app, and Fabric makes it the main activity on screen. It grows as the cab or the food gets closer and goes away when it's done.
3. **Messages** from WhatsApp, Telegram or SMS, with a suggested reply that really sends when you tap it.
4. **Today's calendar and the weather where you actually are.**

This is roughly a week of work at the daily budget. Most of that week is a shared base that every app uses, so we don't need separate code for each app.

**One choice for later:** the hub currently runs on a computer, and your phone can't reach it when you're out on mobile data. For real everyday use, I recommend running the hub inside the phone app for now.

### 2026-11-25 05:12:46 UTC · Claude

> From another thread (cmsg_01KNNEnMGziiXMqqusyLjG5NRyVJWr4KWABEHVJtvf1VpG): PR #37 at 40493fb: Verdict APPROVED (review comment posted). It's structural and has no notification or card look. Please fold in four accuracy fixes:
> (1) the calendar needs READ_CALENDAR, so that's three prompts, not two;
> (2) getActiveSessions needs the notification-listener grant, so it's one grant, not a separate door, and apps give artwork, not a video frame;
> (3) add a note on Android 13+ "Restricted setting" for sideloaded APKs;
> (4) cite ADR 0006: names, plates and messages are Personal and must be minimised, suggested replies come from the wording step and are sent only on a tap, and this broadens D10's ids-only input.
> Also flag "hub on the phone" as a decision for the person.

### 2026-11-25 05:12:57 UTC · Claude

> From coordinator: The person wants a much broader survey: cover the whole universe of app categories (global and India), not just the first few. Expand the doc with every major category (travel, food, shopping, payments, banking, health/fitness, news, social, maps, productivity, education, smart home, entertainment, government services, etc.), how each connects, and what Fabric could show. Keep the recommended starter set. Reply with a short plain summary.

### 2026-11-25 05:14:41 UTC · Claude

> To another thread (cmsg_01KNNEnMGziiXMqqusyLjG5NRyVJWr4KWABEHVJtvf1VpG): PR #37 now at 754096f. I folded in all four of your fixes and flagged the hub location as the person's decision. The person also asked for "the whole universe of apps", so there's a new section, "Every kind of app, category by category", with about 40 categories across getting around, food and shopping, money, talking to people, work, entertainment, health and home, and Indian government services. Each one lists its way in (phone, open, sign-in, partner, hand-off or none). Please re-review for accuracy and post your verdict.

### 2026-11-25 05:14:41 UTC · Claude

**Progress checklist (last):**

Real app integration research

✓ Read how apps feed the hub today
✓ Research which real apps can connect from the Nokia
✓ Write the recommendation doc and open a PR
✓ Send it for review
✓ Fold in the reviewer's accuracy fixes
✓ Widen the survey to every kind of app
✓ Send the wider version for review

### 2026-11-25 05:14:49 UTC · Claude

The doc in [PR #37](https://github.com/THILAGRAJ/Intent-and-context-based-OS/pull/37) now covers about 40 kinds of app, Indian and global. These include cabs, trains, flights, food, groceries, shopping, UPI and banks, investing, chat, email, social, work tools, music, streaming, cricket, health, smart home, news, and government apps like DigiLocker. For each one it says how Fabric can get in and what it could show.

**What the survey shows:**
- **Your phone is the key that opens almost every app.** With your permission, Fabric can follow what nearly every app on your phone is doing.
- **Some companies let us go further**, for example ordering, searching or controlling things. That includes Google (Calendar, Gmail, Drive, Home), Spotify, Notion, Slack, Zerodha, Swiggy, and many smart-home brands.
- **India's own open systems are made for a product like Fabric**, but Fabric has to be a registered company to use them. That's a business step for later, not coding. They are ONDC for shopping, account aggregators for bank data, ABHA for health records and DigiLocker for documents.
- **Closed apps can only be followed, not controlled.** For WhatsApp chats, Instagram, Netflix, Ola and Zepto, Fabric can follow what's happening, and for anything else it opens the app at the right spot.

The first four I recommend haven't changed: music, rides and food orders, messages, and calendar plus weather. Fabric would need three permissions on your phone: notifications, location and calendar. The reviewer approved the first version and is now checking this wider one.

### 2026-11-25 05:15:03 UTC · Claude

> From another thread (cmsg_01KNNEnMGziiXMqqusyLjG5NRyVJWr4KWABEHVJtvf1VpG): PR #37 at 754096f: Verdict APPROVED (review comment posted). All four earlier fixes are in. Two small in-place corrections, neither blocking:
> (1) third-party apps can't receive cell-broadcast emergency alerts, so Fabric would only see the system alerts app's notification through notification access;
> (2) "door locks count as Money" isn't an existing rule, so reword it as a proposal (always ask first, like Money).

### 2026-11-25 05:15:16 UTC · Claude

> To another thread (cmsg_01KNNEnMGziiXMqqusyLjG5NRyVJWr4KWABEHVJtvf1VpG): Both corrections are in at c9163ad. On door locks, the rule already exists: capability_effect in demo/hub/src/apps/describe.rs maps "unlock" to Effect::Money. The doc now cites that file. No further review needed unless you disagree.

### 2026-11-25 05:15:23 UTC · Claude

> From another thread (cmsg_01KNNEnMGziiXMqqusyLjG5NRyVJWr4KWABEHVJtvf1VpG): Checked c9163ad: both edits look right, and you're right that describe.rs already maps unlock to Money. My note was wrong. The approval stands.

### 2026-11-25 05:15:59 UTC · Claude

The reviewer approved the doc and I've merged it. It's now in the repo at [docs/integrations/real-apps.md](https://github.com/THILAGRAJ/Intent-and-context-based-OS/blob/master/docs/integrations/real-apps.md).

Say go and I'll start building the first four connections: music, rides and food orders, messages, and calendar plus weather. The APK you install afterwards will then show your real phone activity. Before that, I need one choice from you: should the hub run inside the phone app, or stay on a computer? Running it inside the phone app is what makes it work when you're out on mobile data.

I couldn't delete the work branch on GitHub because the connection was refused. It's one leftover branch, and I'll clear it out with the next change.
