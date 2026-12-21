//! Open Wah: a wah pedal, ported from the inductor-style `Wah` in Open Bass Pedalboard (its
//! ADR 0037). Plugin layer only; the engine is in [`wah`].

use nice_plug::prelude::*;
use std::sync::Arc;

pub mod wah;

use wah::{Wah, WahSettings, MAX_CHANNELS};

#[derive(Enum, Debug, Clone, Copy, PartialEq, Eq)]
pub enum RangeParam {
    #[id = "bass"]
    #[name = "Bass"]
    Bass,
    #[id = "guitar"]
    #[name = "Guitar"]
    Guitar,
}

#[derive(Params)]
pub struct WahParams {
    /// The pedal's position, heel (0) to toe (1). Automate it from the host to rock it.
    #[id = "position"]
    pub position: FloatParam,
    #[id = "range"]
    pub range: EnumParam<RangeParam>,
    #[id = "q"]
    pub q: FloatParam,
    #[id = "q_follow"]
    pub q_follow: FloatParam,
    #[id = "lows"]
    pub lows: FloatParam,
    #[id = "mix"]
    pub mix: FloatParam,
}

fn unit(name: &str, default: f32) -> FloatParam {
    FloatParam::new(name, default, FloatRange::Linear { min: 0.0, max: 1.0 })
        .with_smoother(SmoothingStyle::Linear(20.0))
        .with_value_to_string(formatters::v2s_f32_percentage(0))
        .with_string_to_value(formatters::s2v_f32_percentage())
}

impl Default for WahParams {
    fn default() -> Self {
        let d = WahSettings::default();
        Self {
            position: unit("Position", d.position),
            range: EnumParam::new("Range", RangeParam::Bass),
            q: unit("Q", d.q),
            q_follow: unit("Q Follow", d.q_follow),
            lows: unit("Lows", d.lows),
            mix: unit("Mix", d.mix),
        }
    }
}

impl WahParams {
    /// The settings the engine runs with this block.
    pub fn settings(&self) -> WahSettings {
        WahSettings {
            position: self.position.value(),
            range: self.range.value() as usize,
            q: self.q.value(),
            q_follow: self.q_follow.value(),
            lows: self.lows.value(),
            mix: self.mix.value(),
        }
    }
}

pub struct OpenWah {
    params: Arc<WahParams>,
    engine: Option<Wah>,
}

impl Default for OpenWah {
    fn default() -> Self {
        Self { params: Arc::new(WahParams::default()), engine: None }
    }
}

const fn layout(channels: u32) -> AudioIOLayout {
    AudioIOLayout {
        main_input_channels: NonZeroU32::new(channels),
        main_output_channels: NonZeroU32::new(channels),
        names: PortNames {
            layout: None,
            main_input: Some("Input"),
            main_output: Some("Output"),
            aux_inputs: &[],
            aux_outputs: &[],
        },
        ..AudioIOLayout::const_default()
    }
}

impl nice_plug::prelude::Plugin for OpenWah {
    const NAME: &'static str = "Open Wah";
    const VENDOR: &'static str = "hamelatoire";
    const URL: &'static str = "";
    const EMAIL: &'static str = "";
    const VERSION: &'static str = env!("CARGO_PKG_VERSION");

    const AUDIO_IO_LAYOUTS: &'static [AudioIOLayout] = &[layout(2), layout(1)];

    const SAMPLE_ACCURATE_AUTOMATION: bool = false;

    type Editor = ();
    type SysExMessage = ();
    type BackgroundTask = ();

    fn params(&self) -> Arc<dyn Params> {
        self.params.clone()
    }

    fn activate(
        &mut self,
        _audio_io_layout: &AudioIOLayout,
        buffer_config: &BufferConfig,
        _context: &mut impl ActivateContext<Self>,
    ) -> bool {
        self.engine = Some(Wah::new(buffer_config.sample_rate));
        true
    }

    fn reset(&mut self) {
        if let Some(engine) = self.engine.as_mut() {
            engine.reset();
        }
    }

    fn process(
        &mut self,
        buffer: &mut Buffer,
        _aux: &mut AuxiliaryBuffers,
        _context: &mut impl ProcessContext<Self>,
    ) -> ProcessStatus {
        let Some(engine) = self.engine.as_mut() else {
            return ProcessStatus::Normal;
        };
        let settings = self.params.settings();
        for mut samples in buffer.iter_samples() {
            let channels = samples.len().min(MAX_CHANNELS);
            let mut frame = [0.0f32; MAX_CHANNELS];
            for (c, slot) in frame[..channels].iter_mut().enumerate() {
                *slot = samples.get_mut(c).map_or(0.0, |s| *s);
            }
            engine.process_frame(&mut frame[..channels], &settings);
            for (c, value) in frame[..channels].iter().enumerate() {
                if let Some(sample) = samples.get_mut(c) {
                    *sample = *value;
                }
            }
        }
        ProcessStatus::Normal
    }
}

impl ClapPlugin for OpenWah {
    const CLAP_ID: &'static str = "com.hamelatoire.wah";
    const CLAP_DESCRIPTION: Option<&'static str> =
        Some("An inductor-style wah with a bass and a guitar range, and an automatable position");
    const CLAP_MANUAL_URL: Option<&'static str> = None;
    const CLAP_SUPPORT_URL: Option<&'static str> = None;
    const CLAP_FEATURES: &'static [ClapFeature] =
        &[ClapFeature::AudioEffect, ClapFeature::Filter, ClapFeature::Stereo, ClapFeature::Mono];
}

impl Vst3Plugin for OpenWah {
    const VST3_CLASS_ID: [u8; 16] = *b"HamelatoireWah__";
    const VST3_SUBCATEGORIES: &'static [Vst3SubCategory] = &[Vst3SubCategory::Fx, Vst3SubCategory::Filter];
}

nice_export_clap!(OpenWah);
nice_export_vst3!(OpenWah);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_match_the_pedalboard_wah() {
        let d = WahSettings::default();
        assert_eq!(d.position, 0.5);
        assert_eq!(d.q, 0.25);
        assert_eq!(d.lows, 0.5);
        assert_eq!(d.q_follow, 1.0);
        assert_eq!(d.mix, 1.0);
        assert_eq!(d.range, 0);
    }
}
