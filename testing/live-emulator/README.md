# Try Fabric's phone live in your browser (testing only)

This lets you use the latest Fabric phone app yourself, from a browser tab, with nothing installed on your computer. A computer GitHub lends for free runs the app on a pretend Android 11 phone and shows it to you as a web page. It is only for testing and does not change Fabric.

**Cost:** free, because this repository is public. If the repository is ever made private again, each minute it runs counts against GitHub's monthly free minutes. GitHub stops any run after 6 hours, so the longest you can choose is 330 minutes.

## Start it

1. Open https://github.com/THILAGRAJ/Intent-and-context-based-OS/actions/workflows/try-phone-live.yml and sign in.
2. Click **Run workflow** (on the right).
3. Type a **password** of up to 8 letters or digits. You will type it again to open the phone. Change **minutes** if you want more or less than 60.
4. Click the green **Run workflow** button. Refresh the page and click the new run at the top of the list.
5. Wait about 10 minutes while the pretend phone starts. When it is ready, the run's page shows **Your Fabric phone is ready** with an **Open the phone** link. (The link also shows in the step **Link**.)
6. Click the link, click **Connect**, and type your password.

## Use it

Your mouse is your finger: click to tap and drag to swipe. To ask Fabric something, click **Ask or say something**, type (for example "read my update") and press Enter.

Fabric plays a recorded morning on the way to work: a ride, a reel with a shoe in it, a run club feed and a standup. Only these inputs are recorded. Fabric draws every screen live, so it rearranges itself as the morning goes on and as you tap.

## Stop it

Click **Cancel workflow** at the top of the run's page. Otherwise it switches itself off when your minutes run out. To start the morning again, run the workflow again.

## Real apps instead of the recorded morning

Tick **real_apps** when you click **Run workflow**. Fabric then uses the internet and your real apps, and plays nothing recorded.

- **Sign in to an app on the phone itself.** Fabric shows a "Sign in to …" spot for each app (Splitwise, YouTube, Twitch, Telegram). Touch it and type your key there. Fabric seals what you type for the hub at once, so it never appears on screen, in a log or to the AI. The borrowed computer is wiped when the run ends, so you sign in again on each run.
- **The AI that understands what you type** (for example "add lunch with Ravi at 1 pm to my calendar") comes from your own Ollama account. Save it once on GitHub, never in a chat: open https://github.com/THILAGRAJ/Intent-and-context-based-OS/settings/secrets/actions, click **New repository secret**, and add:
  - `FABRIC_OLLAMA`: the model service's address, starting with https://
  - `FABRIC_OLLAMA_KEY`: your key for it
  - `FABRIC_OLLAMA_MODEL` (optional): the model's name

  Secrets never show in the run's log. Ollama's hosted service has a free tier with usage limits; check its current limits before you rely on it.
- Without the AI, the apps still show and their buttons work; only typed requests are not understood.

## Good to know

- Anyone can see the link, because this repository is public, but only someone with your password can open the phone. Pick a new password each time.
- With the recorded morning, the phone holds only made-up data. With real apps, sign in only with keys you can cancel later (for example a Splitwise or YouTube key), and cancel the run when you are done.
- The link changes on every run. It stops working when the run ends.
- It always runs the newest app, the one at https://github.com/THILAGRAJ/Intent-and-context-based-OS/releases/tag/phone-app.
