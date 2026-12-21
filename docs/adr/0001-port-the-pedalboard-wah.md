---
status: accepted
---

# A standalone wah, ported from the pedalboard

Open Bass Pedalboard's `Wah` (its ADR 0037) is ported here as its own plugin. The engine in `src/wah.rs` keeps the pedalboard's model: a trapezoidal state-variable filter giving low-pass and band-pass together, a log sweep over Bass (180 Hz to 1.6 kHz) or Guitar (350 Hz to 2.2 kHz), Q that falls with the sweep under Q Follow, and the low-pass share (Lows) with 0.25 of dry bass. Defaults match the pedalboard's researched sound.

The pedalboard stays the source: a change to the wah's sound is made there first, then copied here.

Not yet built: the editor, the Audio Unit, the installer and the site.
