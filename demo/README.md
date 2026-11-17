# Fabric demo

The demo-first track from [PLAN.md](../docs/PLAN.md) (Stage 0, mini-stages D1 to D7). Devices are simulated in browser windows until real hardware is chosen.

## Run it

```sh
cargo run -p fabric-demo-hub
```

Then open each device in its own browser window:

- http://127.0.0.1:7878/?device=phone
- http://127.0.0.1:7878/?device=tv
- also `watch`, `tablet`, `laptop`

Type in one window and every device in the ensemble receives it, with the source shown as the cause. Set `FABRIC_DEMO_ADDR` to listen elsewhere.

## Done so far

- **D1, hub and simulated devices:** std-only Rust hub, Server-Sent Events to each device, inputs posted back, ensemble tracking, focus-pull blur and touch ripple.
- **D2, Moment model and composer:** the cab-ride moment (shoe order, ride, reel, standup, a held message, music), a deterministic composer that gives every device exactly one leader and places every live task, held items counted not shown, and inputs (`touch:<task>` or words like "read my update") that change the leader with their cause. Invariant tests run over 500 random moments.
