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

## Good to know

- Anyone can see the link, because this repository is public, but only someone with your password can open the phone. Pick a new password each time.
- The link changes on every run. It stops working when the run ends.
- It always runs the newest app, the one at https://github.com/THILAGRAJ/Intent-and-context-based-OS/releases/tag/phone-app.
