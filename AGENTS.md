# Open Wah

A wah plugin (VST3 and CLAP) in Rust, built with nice-plug. The engine is `src/wah.rs`, ported from Open Bass Pedalboard's `Wah` (its ADR 0037). `docs/adr/` records why things are the way they are.

## Commands

```sh
cargo test --lib
cargo xtask bundle wah --release
```

## Rules the code depends on

- **Real-time safe `process`:** allocate nothing in `process` and never lock on the audio thread.
- **No NaNs or denormals out:** non-finite input is treated as silence (`stays_finite_at_the_extremes`).
- **Everything at mix 0 is a bit-exact bypass:** `mix_zero_is_a_bit_exact_dry_signal`.
- **Saved identities are permanent:** parameter `#[id]`s, the enum variant `#[id]`s, `CLAP_ID` and `VST3_CLASS_ID`. Add new ones beside the old ones.
- **Keep the low end:** every setting keeps the fundamental of a low E audible (`the_low_pass_share_keeps_the_low_e_under_the_wah`).
- **GPL-3.0-or-later:** a new dependency needs a GPL-compatible licence.
