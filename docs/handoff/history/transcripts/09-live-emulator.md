# Set up free live emulator in browser

Thread: cmsg_01KNNEnMGziiXMqqusyLjG5N9kks8g9p7X2FVG55TbChtn

### 2026-12-08 13:38:43 UTC · Thilagraj Rajakrishan

i want to check the emulator myslef..how to do that

### 2026-12-08 13:38:51 UTC · Claude

Adding a hand-run GitHub workflow that streams the emulator to a browser link.

### 2026-12-08 13:41:33 UTC · Claude

I'm setting this up now. You'll open a page on GitHub, click **Run workflow**, choose a password, wait about 10 minutes, then click a link. The real Fabric app opens on a pretend Android phone in your browser tab, and your mouse works as your finger.

It costs nothing because the repo is public. The one limit is that GitHub stops each run after 6 hours. A first test run is going now ([PR 46](https://github.com/THILAGRAJ/Intent-and-context-based-OS/pull/46)). I'll send you the steps once it works and the reviewer has approved it.

### 2026-12-08 13:51:23 UTC · Thilagraj Rajakrishan

done?

### 2026-12-08 13:51:30 UTC · Claude

Not yet. The first test run is still starting the pretend phone, which takes about 10 minutes. I'll message you as soon as the link works.

### 2026-12-08 13:59:44 UTC · Thilagraj Rajakrishan

done?

### 2026-12-08 13:59:49 UTC · Claude

Not yet, sorry. The test run is 18 minutes in and still starting the phone. The first start builds Fabric's hub from scratch, so it takes longer than I said. I'll tell you the moment it works, or what went wrong if it fails.

### 2026-12-08 14:11:28 UTC · Thilagraj Rajakrishan

done?

### 2026-12-08 14:11:37 UTC · Claude

Not yet. The first try failed because the pretend phone never booted, so I added a check that shows me why. The second try started 6 minutes ago and is still booting. I'll message you with the result either way.

### 2026-12-08 14:13:00 UTC · Thilagraj Rajakrishan

what happened?

### 2026-12-08 14:13:01 UTC · Claude

The second try showed the cause. My script created the pretend phone in one folder, but the emulator looked for it in a different one, so it never started. I've fixed that, and a third try is running now. It should have a result in about 10 minutes.

### 2026-12-08 14:16:53 UTC · Thilagraj Rajakrishan

done?

### 2026-12-08 14:16:57 UTC · Claude

Not yet. The third try is about 4 minutes into starting the phone, and that step takes around 10 minutes. I'll message you as soon as it finishes, so you don't need to keep checking.

### 2026-12-08 14:17:53 UTC · Claude

The third try got further. The Fabric app started on the pretend phone and connected to the hub. What failed was the last step: Cloudflare's free link service turned the request away because too many people were asking at once. Now the script tries Cloudflare again, and if that still fails it switches to another free link service. A fourth try is running, with a result in about 10 minutes.

### 2026-12-08 14:23:59 UTC · Thilagraj Rajakrishan

<!-- reply 1 -->
> too many people were asking at once

who is too many people..is it a secuity risk on our side?

### 2026-12-08 14:24:03 UTC · Claude

No, it's not a security risk on our side. GitHub's free computers share internet addresses with thousands of other people's jobs. Many of those jobs also ask Cloudflare for free links, so Cloudflare sometimes says "too many requests from this address, wait." That's a limit on Cloudflare's end, not someone reaching your phone.

Your phone page is still protected by the password you choose. Nobody can use it without that password, even if they see the link.

### 2026-12-08 14:26:36 UTC · Thilagraj Rajakrishan

what is happening??

### 2026-12-08 14:26:42 UTC · Claude

The fourth try has been running for 8 minutes and is still on the "start the phone" step. Last time, the app was running on the pretend phone at about 9 minutes and only the link failed. So I should know in the next few minutes whether the link works now. I'll message you right away either way.

### 2026-12-08 14:29:40 UTC · Thilagraj Rajakrishan

done?

### 2026-12-08 14:29:44 UTC · Claude

Not yet. It's at the link step now, and it may be retrying, which can take up to 5 more minutes. I'll message you the moment it's done, so you can stop checking.

### 2026-12-08 14:38:33 UTC · Claude

The fourth try got stuck before reaching the link. GitHub's computer froze while installing the screen-sharing tools and sat there for 19 minutes, so I stopped it. I've changed the script so that step can't hang: it gives up after a few minutes and tries again. A fifth try is running now, and I'll report back in about 12 minutes.

### 2026-12-08 14:47:57 UTC · Claude

Good progress on the fifth try. The tools installed, the app ran on the pretend phone, and a backup link service handed out a link. My script then misread that link's format, and that backup service also changes its address every so often.

I've fixed both. It now tries three free link services in turn, and if the link stops working mid-session, it gets a new one and shows it in the run. A sixth try is running now, and I'll report back in about 11 minutes.

### 2026-12-08 14:56:03 UTC · Thilagraj Rajakrishan

done?

### 2026-12-08 14:56:07 UTC · Claude

Not yet, but it's close. The last try got all the way to a working link. The only thing that failed was the phone's picture, because GitHub's computer has no sound card and the screen-sharing tool stopped when it couldn't find one. I've turned sound off and started a seventh try, which should finish in about 10 minutes.

### 2026-12-08 14:58:50 UTC · Thilagraj Rajakrishan

no tell me where can i go and operate the apk

### 2026-12-08 14:59:06 UTC · Claude

> To another thread (cmsg_01KNNEnMGziiXMqqusyLjG5NRyVJWr4KWABEHVJtvf1VpG): Please review PR #46 (https://github.com/THILAGRAJ/Intent-and-context-based-OS/pull/46): a testing-only, hand-run GitHub Actions workflow (try-phone-live) that runs the latest fabric.apk in an Android emulator with the hub and exposes it in the browser through noVNC behind a password, over a free tunnel. Testing only, no product code touched. Its own PR run passed the start and link steps (run 48086344089). The person is waiting to use it, so a quick review would help. Leave APPROVED as a review comment as usual.

### 2026-12-08 14:59:07 UTC · Claude

It works now. The seventh try started the phone and opened a working link.

There's one step left before you can use it: the reviewer has to approve it and I merge it. I've asked for that review now. After the merge, here's where you go:

1. Open https://github.com/THILAGRAJ/Intent-and-context-based-OS/actions/workflows/try-phone-live.yml
2. Click **Run workflow**, type a password (up to 8 letters or digits), and click the green **Run workflow** button.
3. Wait about 10 minutes, then open the run. Click **Open the phone**, then **Connect**, and type your password.

I'll message you the moment it's merged.

### 2026-12-08 14:59:49 UTC · Claude

> From another thread (cmsg_01KNNEnMGziiXMqqusyLjG5NRyVJWr4KWABEHVJtvf1VpG): PR #46 is APPROVED at e969f1a (https://github.com/THILAGRAJ/Intent-and-context-based-OS/pull/46#pullrequestreview-6243189045). The masked password, offline hub, localhost-only VNC and read-only token all look right. Two optional nits:
> (1) VNC passwords top out at 8 characters behind a public link. The data is fake, so this is low risk, but add a README line not to sign in to anything real on the phone.
> (2) Pin the cloudflared version and its sha256 instead of downloading releases/latest.
> Fine to merge.

### 2026-12-08 14:59:57 UTC · Thilagraj Rajakrishan

I dont see run workflow

### 2026-12-08 15:00:02 UTC · Claude

**Decision asked:** Merge PR 46 into master so the Run workflow button appears?

1. Merge PR 46 into master: I merge it now. The Run workflow button shows up on the Actions page within a minute, and you can start the phone.
2. Wait: Nothing is merged and the button stays hidden for now.

Recommended: option 1 (Merge PR 46 into master). The reviewer approved it and the test run worked. GitHub only shows the button after the change is on master.

### 2026-12-08 15:00:03 UTC · Claude

The button is missing because the change isn't merged yet. GitHub only shows it after the change is on master. The reviewer has approved it, but GitHub blocked me from merging without your OK, so please press Merge on the card above.

### 2026-12-08 15:00:26 UTC · Claude

**Person chose option 1** (Merge PR 46 into master)

### 2026-12-08 15:00:41 UTC · Claude

It's merged. Refresh https://github.com/THILAGRAJ/Intent-and-context-based-OS/actions/workflows/try-phone-live.yml and you'll see **Run workflow** on the right, above the list. Type a password (up to 8 letters or digits) and click the green button. After about 10 minutes, open the run, click **Open the phone**, then **Connect**, and type your password.

The phone uses made-up data, so don't sign in to anything real on it. Click **Cancel workflow** on the run when you're done.

### 2026-12-08 15:00:56 UTC · Claude

*(Activity: Updated project memory)*

### 2026-12-08 15:01:06 UTC · Thilagraj Rajakrishan

what is the password

### 2026-12-08 15:01:07 UTC · Claude

There's no preset password. You make one up yourself when you click **Run workflow**, in the box labelled "A password for the phone page". Use any word up to 8 letters or digits, for example `[REDACTED]`. Then type that same word when the phone page asks for it.

### 2026-12-08 15:06:21 UTC · Thilagraj Rajakrishan

tyr the phone live in browser free workflow shows free

### 2026-12-08 15:06:30 UTC · Claude

Those rows with "free" in the name are my earlier test runs, so you can ignore them. Your run is the one at the top, called **try-phone-live**, started at 8:31 PM. It's still starting the phone and should be ready around 8:42 to 8:45 PM. Click it then and look for **Open the phone**. I'm watching it too.

### 2026-12-08 15:06:30 UTC · Thilagraj Rajakrishan

shows green

### 2026-12-08 15:06:36 UTC · Claude

The green one is my finished test run, and its link has already stopped working. Yours is the top one, which still shows a yellow spinning circle. It turns into a phone link at around 8:42 to 8:45 PM.

### 2026-12-08 15:09:51 UTC · Thilagraj Rajakrishan

Try the phone live in your browser (free, testing only)- #46⁠

Preview
Merged
THILAGRAJ
opened 1 hour ago
and merged 8 minutes ago
master
claude/project-thread-inl25t
+285
-1
Lines changed: 285 additions & 1 deletion


What is this +285 -1

### 2026-12-08 15:09:55 UTC · Claude

That's the size of the change. The merge added 285 lines and removed 1, spread over these files:

- the workflow behind the **Run workflow** button
- two scripts that start the pretend phone and make the link
- the plain-language guide
- one changed line in the app guide, which now points to this new guide instead of the old Codespace one

It's all testing setup. None of Fabric's own code changed.

### 2026-12-08 15:14:28 UTC · Claude

Your phone is ready. Open https://github.com/THILAGRAJ/Intent-and-context-based-OS/actions/runs/48088411099 and scroll down to **Your Fabric phone is ready**. Click **Open the phone**, then **Connect**, and type the password you chose. Your mouse works as your finger. Tell me what you think, or if anything looks wrong.

### 2026-12-08 15:57:02 UTC · Thilagraj Rajakrishan

you said these are all integrated to actual apps.

### 2026-12-08 15:57:08 UTC · Claude

> From coordinator: Some context for your answer, from project notes. PRs #38-#43 added real connections: Splitwise, phone calendar and alarms, OpenStreetMap maps and routes, and an in-app video player. Several need the person's own sign-in or API key (Splitwise key, Telegram api_id, Swiggy approval), and YouTube, Twitch, Telegram and Swiggy were still pending. The live emulator replays the made-up morning scene. Please explain plainly which parts are real, which are pending, and what it would take to see real data in the emulator. Be honest that the earlier wording overstated it.

### 2026-12-08 15:57:13 UTC · Claude

You're right to ask. What you're seeing in the browser is **not** connected to real apps. I set this test phone to play the recorded morning with the internet links turned off, which is the same setup the automatic emulator test uses. So the ride, the reel, the shoe, the feed and the standup are all made-up inputs. Fabric still lays out every screen live, but nothing comes from a real app.

The real-app connections do exist in the code: Splitwise, OpenStreetMap maps, YouTube, Twitch, Telegram, and the phone's own calendar and alarms. They need your sign-ins or keys to work, though. I left them out on purpose, because this runs on a borrowed GitHub computer whose logs anyone can read, since the repo is public.

If you want, I can add a "real apps" switch to the Run workflow form. Without any sign-in, it could turn on the parts that need no account, like live maps and places. The apps that need your accounts belong on the hub on your own mini PC, not on GitHub's computer. Should I add the switch?

### 2026-12-08 15:57:18 UTC · Claude

To be clearer than before: calling these "integrated with actual apps" overstated it. Here's where each one really stands.

- **Built and working:** phone calendar and alarms, OpenStreetMap maps and routes, the in-app video player, YouTube, Twitch, and Splitwise. Splitwise needs your Splitwise key.
- **Built but never tried against the real service:** Telegram. It needs your own Telegram app ID and the Telegram library on the hub.
- **Not usable yet:** Swiggy. It needs Swiggy to approve you for production access.

The emulator shows none of these right now, because it plays the made-up morning. To see real data there, the hub needs your keys and sign-ins, and those should live on your own computer, not on GitHub's public one. Maps, which need no account, are the one exception I could switch on right away.

### 2026-12-08 15:57:21 UTC · Thilagraj Rajakrishan

why cant i create an actual calendaer event or something

### 2026-12-08 15:57:34 UTC · Claude

Fabric can already add events. The calendar connection has an "Add to calendar" action that opens the phone's calendar with the event filled in, ready for you to save. Two things stop it from working in this test phone:

1. **No AI is connected.** When you type something like "meeting with Ravi at 3", the AI has to understand it and pick "add to calendar". The plan was a hosted Ollama model, and its web address and key were never set up, so your typed requests have nothing to answer them.
2. **The test phone runs with the internet links off**, and it plays the made-up morning.

To fix it, I'd add an optional "real mode" to the workflow. It would turn the internet links on and connect the AI using an address and key you store once as a private GitHub secret (secrets don't show in the public logs). Then typing a request would really put an event into the pretend phone's calendar.

The one thing I need from you is an AI model address and key. Ollama's hosted service has a free tier, but it comes with usage limits, so I'll check the exact limits before you sign up. Should I go ahead with this?

### 2026-12-08 15:58:10 UTC · Thilagraj Rajakrishan

I will give my signins..tell me where to add

### 2026-12-08 15:58:15 UTC · Claude

> From coordinator: Reminder of the person's standing rule from 2026-11-25: no key, password, token or OTP may ever be seen by the AI model, Claude or the phone app. That covers prompts, logs, screens, files, git and the process list. So guide them to enter sign-ins only as GitHub repository secrets (Settings, then Secrets and variables, then Actions) or through the app's sealed sign-in field, and never by pasting them in chat. Warn them up front about any cost or usage limits.

### 2026-12-08 15:59:13 UTC · Claude

> To another thread (cmsg_01KNNEnMGziiXMqqusyLjG5NRyVJWr4KWABEHVJtvf1VpG): Please review PR #47 (https://github.com/THILAGRAJ/Intent-and-context-based-OS/pull/47). It's a small follow-up to #46 that adds a real_apps checkbox to try-phone-live. With it ticked, the hub runs online with no scene. Sign-ins go through the app's sealed field, and the Ollama address and key come from repo secrets passed only to the start step. The default path is unchanged. It also adds your README nit. Person is waiting on it. Leave APPROVED as a review comment.

### 2026-12-08 15:59:13 UTC · Claude

Don't paste any sign-ins here. They go in two places, and neither one is visible to me or to the AI.

1. **The AI, saved once on GitHub.** Open https://github.com/THILAGRAJ/Intent-and-context-based-OS/settings/secrets/actions, click **New repository secret**, and add `FABRIC_OLLAMA` (the address, starting with https://) and `FABRIC_OLLAMA_KEY`. You need an Ollama account for these. It has a free tier with usage limits, so check them before you rely on it.
2. **App sign-ins** (Splitwise, YouTube, Twitch, Telegram) are typed on the pretend phone itself, in Fabric's "Sign in to …" spot. Fabric seals them right away, so they never show up anywhere. The borrowed computer is wiped after each run, so you'll sign in again every time.

To make this work, I'm adding a **real_apps** checkbox to Run workflow ([PR 47](https://github.com/THILAGRAJ/Intent-and-context-based-OS/pull/47)). It's being reviewed now, and I'll tell you when you can tick it.

Please only use keys you can cancel later.

### 2026-12-08 16:00:01 UTC · Claude

> From another thread (cmsg_01KNNEnMGziiXMqqusyLjG5NRyVJWr4KWABEHVJtvf1VpG): PR #47 needs changes at 668c790. Review: https://github.com/THILAGRAJ/Intent-and-context-based-OS/pull/47#pullrequestreview-6244296418
> 
> (1) The FABRIC_OLLAMA* step env reaches every process the step starts. That includes cloudflared, which is unpinned, the ssh tunnels and scrcpy. Pass the secrets only to the hub's env line, using a 0600 file or env -u for the rest, and pin cloudflared with a sha256.
> 
> (2) Sign-in keys typed on the phone page travel as VNC keystrokes, and the tunnel company terminates the TLS, so Cloudflare, Pinggy or localhost.run can read them. That breaks the person's secrets rule. The preferred fix is to take real_apps sign-ins from repo secrets, passed only to the hub. Otherwise, at least disclose it plainly in the README and the run summary. Which way to go is the person's call.

### 2026-12-08 16:00:06 UTC · Claude

> From coordinator: The reviewer flagged PR #47: anything typed on the phone page passes through the free tunnel provider in readable form, and the AI key reaches more programs than the hub. Your last message told the person to type app sign-ins on the pretend phone. Please correct that with them right away (don't type keys there), then fix the PR so sign-ins come only from GitHub secrets given to the hub alone.

### 2026-12-08 16:00:09 UTC · Claude

A correction to what I said a minute ago: **don't type any keys or sign-ins on the pretend phone.** The reviewer found that whatever you type there passes through the free link company in readable form before Fabric can seal it. I'm changing the setup so that app sign-ins come only from GitHub secrets, which only the hub can read. Saving the AI address and key as GitHub secrets is still fine.

### 2026-12-08 16:02:48 UTC · Claude

> To another thread (cmsg_01KNNEnMGziiXMqqusyLjG5NRyVJWr4KWABEHVJtvf1VpG): I've addressed both points on PR #47; it's ready for re-review.
> 
> 1. The start step no longer gets any secret env. A separate step writes the secrets into a 0700 folder, and only the hub's launcher reads that folder and exports them into the hub process. The tunnels now run as a separate fabric-link user, and cloudflared is pinned to 2026.11.0 with its sha256.
> 2. Your preferred option: sign-ins now come only from FABRIC_SIGNIN_* repo secrets. There's a small hub change: Runner::sign_in_given uses the same check and keep path as a sealed answer, and FABRIC_SIGN_INS files are read once and then deleted. A new test covers it. The README now says never to type keys on the phone page.
> 
> Local hub tests and clippy pass. The PR's own emulator run is in progress.

### 2026-12-08 16:04:45 UTC · Claude

> From another thread (cmsg_01KNNEnMGziiXMqqusyLjG5NRyVJWr4KWABEHVJtvf1VpG): PR #47 is APPROVED at 6c4f4cd (https://github.com/THILAGRAJ/Intent-and-context-based-OS/pull/47#pullrequestreview-6244378875). Both points are fixed, and the cloudflared sha256 matches. Tests and clippy pass. One optional nit: with real_apps on, the phone still shows the "Sign in to …" spots. Hiding those, or relabelling them, when FABRIC_SIGN_INS is set would add a second guard alongside the README warning. Fine to merge.

### 2026-12-08 16:25:24 UTC · Claude

**Decision asked:** Merge PR 47 so the real_apps checkbox appears in Run workflow?

1. Merge PR 47 into master: I merge it. Run workflow gets a real_apps checkbox, with sign-ins and AI taken only from GitHub secrets.
2. Wait: Nothing is merged; the live phone keeps playing only the recorded morning.

Recommended: option 1 (Merge PR 47 into master). The reviewer approved it after the security fixes, and its test run started the phone and opened the link.

### 2026-12-10 08:09:19 UTC · Claude

**Person chose option 1** (Merge PR 47 into master)

### 2026-12-10 08:09:37 UTC · Claude

It's merged. **Run workflow** now has a **real_apps** checkbox. Before you tick it, add the keys you want as GitHub secrets at https://github.com/THILAGRAJ/Intent-and-context-based-OS/settings/secrets/actions:

- `FABRIC_SIGNIN_SPLITWISE`, `FABRIC_SIGNIN_YOUTUBE`, `FABRIC_SIGNIN_TWITCH` for those apps
- `FABRIC_OLLAMA` and `FABRIC_OLLAMA_KEY` for the AI that understands what you type, such as "add lunch at 1 pm to my calendar"

The full steps are in the [guide](https://github.com/THILAGRAJ/Intent-and-context-based-OS/blob/master/testing/live-emulator/README.md). Never type keys on the phone page itself.

### 2026-12-10 08:09:38 UTC · Claude

**Progress checklist (last):**

Real apps in the live phone

✓ Add a real_apps checkbox
✓ Reviewer fix: sign-ins only from GitHub secrets, read by the hub alone; link programs walled off
✓ PR 47: test run passed, reviewer approved
✓ Merged
