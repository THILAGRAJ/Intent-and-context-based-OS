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
