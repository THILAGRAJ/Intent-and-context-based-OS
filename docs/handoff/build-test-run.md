# Build, test, review, release, try it

## Build and test locally

Rust toolchain 1.97.0 (pinned in `.github/workflows/ci.yml`). Run these before every PR, exactly as CI does:

```sh
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
rustup target add aarch64-unknown-linux-gnu && cargo check -p fabric-device --target aarch64-unknown-linux-gnu
```

Images: `images/build.sh` (see [images/README.md](../../images/README.md)). Running the demo with simulated devices: [demo/README.md](../../demo/README.md). `cargo run -p fabric-demo-hub -- snapshot` and `cargo run -p fabric-render --example preview DIR` draw screens without a device, which is how to make pictures from the running engine.

The APK (`demo/android/build-apk.sh`) and the Android emulator test (`demo/android/emulator-test.sh`) need the Android SDK/NDK and KVM. Don't install those on an AI sandbox (person's rule); let GitHub build them.

## GitHub workflows (`.github/workflows/`)

| Workflow | When | What |
| --- | --- | --- |
| `ci.yml` | every PR and push to master | fmt, clippy, tests, aarch64 check, APK build, emulator test |
| `phone-app.yml` | push to master, or by hand | builds the APK and replaces the `phone-app` release (APK + phone.png). By hand with `milestone=stage-N`, title and ref, it makes a permanent milestone release. Milestones must be named `stage-*` or cleanup deletes them |
| `try-phone-live.yml` | by hand | the live phone in a browser (below) |
| `cleanup.yml` | by hand | deletes Actions artifacts, branches without an open PR (unmerged ones archived as `archive/<branch>` tags first) and releases other than `phone-app` and `stage-*`. Run only when no work is in progress |

APK test id is `dev.fabric.phone.latest` ("Fabric latest"); milestones use `dev.fabric.phone.m_<tag>`; Stage 1 is `dev.fabric.phone`, so they can be installed side by side.

Downloads: latest https://github.com/THILAGRAJ/Intent-and-context-based-OS/releases/tag/phone-app, Stage 1 https://github.com/THILAGRAJ/Intent-and-context-based-OS/releases/tag/stage-1.

## How the person tries the phone (no install)

Guide: [testing/live-emulator/README.md](../../testing/live-emulator/README.md). Actions → **try-phone-live** → Run workflow, a password of up to 8 characters, minutes (default 60, max 330). After about 10 minutes the run summary shows **Open the phone** (noVNC) → Connect → password. Cancel the run to stop. `real_apps` uses the internet and real apps with sign-ins taken only from GitHub secrets.

Lessons from making it work: `ubuntu-latest` is 26.04; set `ANDROID_AVD_HOME`; apt can hang (timeout + `NEEDRESTART_MODE=a`); Cloudflare quick tunnels often refuse GitHub IPs (429), so `link.sh` falls back to Pinggy, then localhost.run; scrcpy 3.x needs `--no-audio`; step logs are only readable after a job ends. Never tell the person to type a key on the phone page: the tunnel company can read VNC keystrokes.

## Secrets (GitHub → Settings → Secrets → Actions). Names only; values only the person sets

| Name | Used for | Set? |
| --- | --- | --- |
| `FABRIC_OLLAMA`, `FABRIC_OLLAMA_KEY`, `FABRIC_OLLAMA_MODEL` | Ollama-hosted AI (https only) | not known |
| `FABRIC_SIGNIN_SPLITWISE`, `FABRIC_SIGNIN_YOUTUBE`, `FABRIC_SIGNIN_TWITCH` | real apps in the live phone | not known |
| `FABRIC_APK_KEYSTORE`, `FABRIC_APK_KEYSTORE_PASS` | a stable APK signing key | not set |

Runtime environment variables (hub/device) are documented in the READMEs, e.g. `FABRIC_KEYS`, `FABRIC_SCENE`, `FABRIC_KIND`, `FABRIC_SIM`, `FABRIC_OLLAMA*`, `FABRIC_SIGN_INS`, `FABRIC_APK_ID`.

## Costs and limits (always tell the person before relying on these)

- **GitHub Actions** is free only because the repo is **public**. If it is made private again, the free plan's monthly allowance runs out fast (it did on 2026-11-28) and builds stop.
- **GitHub Codespaces** cost money. The person deleted theirs. Never suggest them.
- `try-phone-live`: GitHub stops a job at 6 hours. Free tunnels can be refused or rotate.
- **Ollama hosted** has a free tier with usage limits; check before relying on it.
- **YouTube Data API**: about 100 searches a day free; playback must use YouTube's embedded player (≥200x200, nothing drawn over it).
- **Twitch**: needs a free dev app (account with 2FA); playback only via embed with a parent domain.
- **Splitwise**: non-commercial use, conservative rate limits.
- **OSM tiles, Nominatim, OSRM public servers**: light personal use only.

## Review and merge process

1. Work on a branch, open a PR, run the local checks above.
2. An **independent AI reviewer** (a separate session that did not write the change) reviews the diff, rebuilds and tests, checks fit with PLAN.md and the ADRs, and for screen changes looks at rendered pictures, not just code. Because PRs are under the person's own account, GitHub won't allow a formal approval: the verdict is a **review comment** starting `Verdict: APPROVED` or `Verdict: CHANGES NEEDED`, pinned to the head commit's full SHA. The reviewer rejects anything breaking the rules in [rules.md](rules.md) even if the code is fine.
3. Merge (squash) only after `Verdict: APPROVED` on the head commit and green checks. The person originally chose "AI merges after CI + review"; in the last weeks merges were done after the person said OK. Ask unless they say otherwise.
4. After merging, restart your branch from master.

Exception used once: the person asked to merge the shape engine on green CI so they could test it, with review afterwards.

## Safety checklist for screen PRs

Confirm shows its facts and both Confirm and Cancel; Undo reachable for actions that change something; Tip and Buy go through Confirm; linking lines from fixed rules, never model text; pictures never reach the AI; layout only from Screen data at runtime; no secrets in prompts, logs, screens, files, git or process lists.
