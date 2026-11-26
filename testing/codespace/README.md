# Try Fabric's phone in your browser (testing only)

This lets you use Fabric's phone from a browser tab, with nothing installed on your computer. It runs on a free GitHub Codespace, a computer GitHub lends you in the cloud. It is only for testing and does not change Fabric.

## Start it

1. Open https://github.com/THILAGRAJ/Intent-and-context-based-OS and sign in.
2. Click the green **Code** button, choose the **Codespaces** tab, then **Create codespace on master**.
3. Wait. The first time takes about 10 minutes while the cloud computer sets itself up. Later starts take about a minute.
4. When the terminal at the bottom says **Fabric is running**, a new browser tab opens with the phone. If it does not, click the **PORTS** tab at the bottom and click the small globe next to the port the message names.

## Use it

Your mouse is your finger: click to tap and drag to swipe. To ask Fabric something, click **Ask or say something**, type (for example "read my update") and press Enter.

Fabric plays a recorded morning on the way to work: a ride, a reel with a shoe in it, a run club feed and a standup. Only these inputs are recorded. Fabric draws every screen live, so it rearranges itself as the morning goes on and as you tap.

## Which phone you see

- If the cloud computer can run Android's emulator, you get the real Fabric app on a pretend Android 11 phone (port 6080).
- If it cannot (GitHub's cloud computers often lack the hardware support the emulator needs), you get Fabric's own phone screen in the tab (port 8080). It is drawn by the same Fabric code the app uses. Only Android's wrapper around it is missing.

## Keep it private

Leave ports 6080 and 8080 set to **Private** in the PORTS tab (the default). Never make them Public: anyone with the link could then use your test phone.

## Start the morning again, with the newest Fabric

Click in the terminal at the bottom, paste `testing/codespace/start.sh` and press Enter. It fetches the latest Fabric, rebuilds what changed (a minute or two after a big change), and starts the morning from the beginning. Then open the port it names from the PORTS tab.

## Stop it, and the free hours

GitHub gives free accounts 120 core hours a month. This setup uses the smallest machine (2 cores), so that is about 60 hours of use. A Codespace keeps using hours while its tab is open, even if nobody looks at it. To make it stop sooner, go to https://github.com/settings/codespaces and set **Default idle timeout** to 5 minutes. Keep one Codespace and reuse it: a stopped Codespace keeps its setup, and opening it again from https://github.com/codespaces fetches and builds the newest Fabric by itself. To stop it straight away, go to https://github.com/codespaces, click the **…** next to it and choose **Stop codespace**. Delete it only when you stop testing Fabric for a while, so it does not use your free storage.
