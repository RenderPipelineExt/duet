use std::{fmt, str::FromStr};

use serde::{Deserialize, Serialize};

use crate::{
    error::Error,
    report::OUTPUT_COMMON_LEN,
    trigger::{TRIGGER_EFFECT_LEN, TriggerEffect},
};

pub const MAX_POWER_REDUCTION: u8 = 7;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(into = "String", try_from = "String")]
pub struct Rgb {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum MicLed {
    #[default]
    Off,
    On,
    Pulse,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum LedBrightness {
    #[default]
    High,
    Medium,
    Low,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum AudioOutput {
    #[default]
    Headphones,
    Speaker,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct PlayerLeds(u8);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Rumble {
    pub left: u8,
    pub right: u8,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct PowerReduction {
    pub rumble: u8,
    pub trigger: u8,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct OutputState {
    pub rumble: Option<Rumble>,
    pub right_trigger: Option<TriggerEffect>,
    pub left_trigger: Option<TriggerEffect>,
    pub headphone_volume: Option<u8>,
    pub speaker_volume: Option<u8>,
    pub mic_volume: Option<u8>,
    pub audio_output: Option<AudioOutput>,
    pub mic_led: Option<MicLed>,
    pub mic_muted: Option<bool>,
    pub power_reduction: Option<PowerReduction>,
    pub lightbar: Option<Rgb>,
    pub player_leds: Option<PlayerLeds>,
    pub led_brightness: Option<LedBrightness>,
}

impl Rgb {
    pub const OFF: Self = Self::new(0, 0, 0);

    pub const fn new(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b }
    }
}

impl fmt::Display for Rgb {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "#{:02x}{:02x}{:02x}", self.r, self.g, self.b)
    }
}

impl FromStr for Rgb {
    type Err = Error;

    fn from_str(text: &str) -> Result<Self, Error> {
        let invalid = || Error::InvalidColor(text.to_owned());

        let hex = text.trim().trim_start_matches('#');
        if hex.len() != 6 || !hex.is_ascii() {
            return Err(invalid());
        }
        let channel =
            |index: usize| u8::from_str_radix(&hex[index..index + 2], 16).map_err(|_| invalid());

        Ok(Self::new(channel(0)?, channel(2)?, channel(4)?))
    }
}

impl From<Rgb> for String {
    fn from(color: Rgb) -> Self {
        color.to_string()
    }
}

impl TryFrom<String> for Rgb {
    type Error = Error;

    fn try_from(text: String) -> Result<Self, Error> {
        text.parse()
    }
}

impl MicLed {
    fn byte(self) -> u8 {
        match self {
            Self::Off => 0,
            Self::On => 1,
            Self::Pulse => 2,
        }
    }
}

impl LedBrightness {
    fn byte(self) -> u8 {
        match self {
            Self::High => 0,
            Self::Medium => 1,
            Self::Low => 2,
        }
    }
}

impl PlayerLeds {
    pub const MASK: u8 = 0b1_1111;
    pub const OFF: Self = Self(0);

    pub const fn from_mask(mask: u8) -> Self {
        Self(mask & Self::MASK)
    }

    pub const fn player(number: u8) -> Self {
        Self(match number {
            1 => 0b00100,
            2 => 0b01010,
            3 => 0b10101,
            4 => 0b11011,
            5.. => 0b11111,
            0 => 0,
        })
    }

    pub const fn mask(self) -> u8 {
        self.0
    }

    pub const fn is_lit(self, index: u8) -> bool {
        self.0 & (1 << index) != 0
    }

    pub const fn toggled(self, index: u8) -> Self {
        Self((self.0 ^ (1 << index)) & Self::MASK)
    }
}

impl OutputState {
    pub fn merge(&mut self, other: &Self) {
        macro_rules! take {
            ($($field:ident),*) => {
                $(if other.$field.is_some() { self.$field = other.$field; })*
            };
        }
        take!(
            rumble,
            right_trigger,
            left_trigger,
            headphone_volume,
            speaker_volume,
            mic_volume,
            audio_output,
            mic_led,
            mic_muted,
            power_reduction,
            lightbar,
            player_leds,
            led_brightness
        );
    }

    pub fn encode(&self, rumble_v2: bool) -> [u8; OUTPUT_COMMON_LEN] {
        const FLAG0: usize = 0;
        const FLAG1: usize = 1;
        const FLAG2: usize = 38;
        const RIGHT_TRIGGER: usize = 10;
        const LEFT_TRIGGER: usize = 21;

        let mut out = [0; OUTPUT_COMMON_LEN];

        if let Some(rumble) = self.rumble {
            out[FLAG0] |= 0x02;
            if rumble_v2 {
                out[FLAG2] |= 0x04;
            } else {
                out[FLAG0] |= 0x01;
            }
            out[2] = rumble.right;
            out[3] = rumble.left;
        }
        if let Some(effect) = self.right_trigger {
            out[FLAG0] |= 0x04;
            out[RIGHT_TRIGGER..RIGHT_TRIGGER + TRIGGER_EFFECT_LEN]
                .copy_from_slice(&effect.encode());
        }
        if let Some(effect) = self.left_trigger {
            out[FLAG0] |= 0x08;
            out[LEFT_TRIGGER..LEFT_TRIGGER + TRIGGER_EFFECT_LEN].copy_from_slice(&effect.encode());
        }
        if let Some(percent) = self.headphone_volume {
            out[FLAG0] |= 0x10;
            out[4] = scale(percent, 0, 0x7F);
        }
        if let Some(percent) = self.speaker_volume {
            out[FLAG0] |= 0x20;
            out[5] = match percent {
                0 => 0,
                percent => scale(percent, 0x3D, 0x64),
            };
        }
        if let Some(percent) = self.mic_volume {
            out[FLAG0] |= 0x40;
            out[6] = scale(percent, 0, 0x40);
        }
        if let Some(output) = self.audio_output {
            out[FLAG0] |= 0x80;
            out[7] = match output {
                AudioOutput::Headphones => 0x00,
                AudioOutput::Speaker => 0x30,
            };
        }
        if let Some(led) = self.mic_led {
            out[FLAG1] |= 0x01;
            out[8] = led.byte();
        }
        if let Some(muted) = self.mic_muted {
            out[FLAG1] |= 0x02;
            out[9] = if muted { 0x10 } else { 0x00 };
        }
        if let Some(lightbar) = self.lightbar {
            out[FLAG1] |= 0x04;
            out[44] = lightbar.r;
            out[45] = lightbar.g;
            out[46] = lightbar.b;
        }
        if let Some(leds) = self.player_leds {
            out[FLAG1] |= 0x10;
            out[43] = leds.mask();
        }
        if let Some(reduction) = self.power_reduction {
            out[FLAG1] |= 0x40;
            out[36] = reduction.trigger.min(MAX_POWER_REDUCTION)
                | (reduction.rumble.min(MAX_POWER_REDUCTION) << 4);
        }
        if let Some(brightness) = self.led_brightness {
            out[FLAG2] |= 0x01;
            out[42] = brightness.byte();
        }

        out
    }
}

fn scale(percent: u8, min: u8, max: u8) -> u8 {
    let span = u16::from(max - min);
    min + (span * u16::from(percent.min(100)) / 100) as u8
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_and_prints_colors() {
        let color: Rgb = "#FF0080".parse().unwrap();

        assert_eq!(color, Rgb::new(255, 0, 128));
        assert_eq!(color.to_string(), "#ff0080");
        assert!("#12345".parse::<Rgb>().is_err());
        assert!("zzzzzz".parse::<Rgb>().is_err());
    }

    #[test]
    fn empty_state_sets_no_flags() {
        assert_eq!(OutputState::default().encode(true), [0; OUTPUT_COMMON_LEN]);
    }

    #[test]
    fn lightbar_and_player_leds() {
        let state = OutputState {
            lightbar: Some(Rgb::new(1, 2, 3)),
            player_leds: Some(PlayerLeds::player(3)),
            led_brightness: Some(LedBrightness::Low),
            ..Default::default()
        };

        let out = state.encode(true);

        assert_eq!(out[1], 0x04 | 0x10);
        assert_eq!(out[38], 0x01);
        assert_eq!(&out[42..47], &[2, 0b10101, 1, 2, 3]);
    }

    #[test]
    fn rumble_selects_flag_by_firmware() {
        let state = OutputState {
            rumble: Some(Rumble {
                left: 200,
                right: 100,
            }),
            ..Default::default()
        };

        let modern = state.encode(true);
        let legacy = state.encode(false);

        assert_eq!((modern[0], modern[38]), (0x02, 0x04));
        assert_eq!((legacy[0], legacy[38]), (0x03, 0x00));
        assert_eq!(&modern[2..4], &[100, 200]);
    }

    #[test]
    fn triggers_land_in_their_blocks() {
        let state = OutputState {
            right_trigger: Some(TriggerEffect::Weapon {
                start: 2,
                end: 6,
                strength: 8,
            }),
            left_trigger: Some(TriggerEffect::Off),
            ..Default::default()
        };

        let out = state.encode(true);

        assert_eq!(out[0], 0x0C);
        assert_eq!(out[10], 0x25);
        assert_eq!(out[21], 0x05);
    }

    #[test]
    fn merge_keeps_unset_fields() {
        let mut state = OutputState {
            lightbar: Some(Rgb::new(9, 9, 9)),
            mic_led: Some(MicLed::On),
            ..Default::default()
        };

        state.merge(&OutputState {
            mic_led: Some(MicLed::Pulse),
            ..Default::default()
        });

        assert_eq!(state.lightbar, Some(Rgb::new(9, 9, 9)));
        assert_eq!(state.mic_led, Some(MicLed::Pulse));
    }
}
