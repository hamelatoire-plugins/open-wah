# Open Wah

A wah pedal (VST3 and CLAP) written in Rust with [nice-plug](https://codeberg.org/RustAudio/nice-plug).
It is ported from the inductor-style wah in Open Bass Pedalboard ([its ADR 0037](https://github.com/hamelatoire-plugins/open-bass-pedalboard/blob/main/docs/adr/0037-wah-inductor-model-and-bass-range.md)).

**Status: skeleton.** The engine and the parameters build and pass their tests. There is no editor yet, and no Audio Unit, installer or site.

## Parameters

- **Position**: heel (0) to toe (1), on a log sweep. Automate it from the host to rock the wah.
- **Range**: Bass (180 Hz to 1.6 kHz) or Guitar (350 Hz to 2.2 kHz).
- **Q**: the base resonance, 2 to 10.
- **Q Follow**: how far Q falls as the sweep rises.
- **Lows**: the low-pass share of the wet signal, which keeps the low E under the wah.
- **Mix**: wet against dry.

## Build

```sh
cargo test --lib
cargo xtask bundle wah --release    # target/bundled/Wah.vst3 and .clap
```

## Licence

GPL-3.0-or-later, see [COPYING](COPYING).
