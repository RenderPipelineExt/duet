use serde::{Deserialize, Serialize};

pub const TRIGGER_EFFECT_LEN: usize = 11;
pub const TRIGGER_ZONES: usize = 10;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "mode", rename_all = "kebab-case")]
pub enum TriggerEffect {
    #[default]
    Off,
    Feedback {
        position: u8,
        strength: u8,
    },
    Weapon {
        start: u8,
        end: u8,
        strength: u8,
    },
    Vibration {
        position: u8,
        amplitude: u8,
        frequency: u8,
    },
    Slope {
        start: u8,
        end: u8,
        start_strength: u8,
        end_strength: u8,
    },
    Bow {
        start: u8,
        end: u8,
        strength: u8,
        snap_force: u8,
    },
    Galloping {
        start: u8,
        end: u8,
        first_foot: u8,
        second_foot: u8,
        frequency: u8,
    },
    Machine {
        start: u8,
        end: u8,
        amplitude_a: u8,
        amplitude_b: u8,
        frequency: u8,
        period: u8,
    },
    MultiFeedback {
        strengths: [u8; TRIGGER_ZONES],
    },
    MultiVibration {
        frequency: u8,
        amplitudes: [u8; TRIGGER_ZONES],
    },
    Raw {
        bytes: [u8; TRIGGER_EFFECT_LEN],
    },
}

impl TriggerEffect {
    pub const NAMES: [&str; 11] = [
        "off",
        "feedback",
        "weapon",
        "vibration",
        "slope",
        "bow",
        "galloping",
        "machine",
        "multi-feedback",
        "multi-vibration",
        "raw",
    ];

    pub fn name(&self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::Feedback { .. } => "feedback",
            Self::Weapon { .. } => "weapon",
            Self::Vibration { .. } => "vibration",
            Self::Slope { .. } => "slope",
            Self::Bow { .. } => "bow",
            Self::Galloping { .. } => "galloping",
            Self::Machine { .. } => "machine",
            Self::MultiFeedback { .. } => "multi-feedback",
            Self::MultiVibration { .. } => "multi-vibration",
            Self::Raw { .. } => "raw",
        }
    }

    pub fn preset(name: &str) -> Option<Self> {
        Some(match name {
            "off" => Self::Off,
            "feedback" => Self::Feedback {
                position: 3,
                strength: 6,
            },
            "weapon" => Self::Weapon {
                start: 2,
                end: 6,
                strength: 8,
            },
            "vibration" => Self::Vibration {
                position: 2,
                amplitude: 6,
                frequency: 30,
            },
            "slope" => Self::Slope {
                start: 1,
                end: 9,
                start_strength: 1,
                end_strength: 8,
            },
            "bow" => Self::Bow {
                start: 1,
                end: 6,
                strength: 6,
                snap_force: 8,
            },
            "galloping" => Self::Galloping {
                start: 0,
                end: 9,
                first_foot: 2,
                second_foot: 5,
                frequency: 4,
            },
            "machine" => Self::Machine {
                start: 1,
                end: 9,
                amplitude_a: 3,
                amplitude_b: 7,
                frequency: 5,
                period: 3,
            },
            "multi-feedback" => Self::MultiFeedback {
                strengths: [0, 1, 2, 3, 4, 5, 6, 7, 8, 8],
            },
            "multi-vibration" => Self::MultiVibration {
                frequency: 30,
                amplitudes: [0, 1, 2, 3, 4, 5, 6, 7, 8, 8],
            },
            "raw" => Self::Raw {
                bytes: Self::Off.encode(),
            },
            _ => return None,
        })
    }

    pub fn encode(&self) -> [u8; TRIGGER_EFFECT_LEN] {
        const OFF: u8 = 0x05;
        const FEEDBACK: u8 = 0x21;
        const BOW: u8 = 0x22;
        const GALLOPING: u8 = 0x23;
        const WEAPON: u8 = 0x25;
        const VIBRATION: u8 = 0x26;
        const MACHINE: u8 = 0x27;

        let mut out = [0; TRIGGER_EFFECT_LEN];

        match *self {
            Self::Off => out[0] = OFF,
            Self::Feedback { position, strength } => {
                let position = position.min(9) as usize;
                let strength = strength.min(8);
                let mut strengths = [0; TRIGGER_ZONES];
                strengths[position..].fill(strength);
                return Self::MultiFeedback { strengths }.encode();
            }
            Self::Weapon {
                start,
                end,
                strength,
            } => {
                let start = start.clamp(2, 7);
                let end = end.clamp(start + 1, 8);
                let strength = strength.min(8);
                if strength == 0 {
                    return Self::Off.encode();
                }
                out[0] = WEAPON;
                out[1..3].copy_from_slice(&zone_pair(start, end).to_le_bytes());
                out[3] = strength - 1;
            }
            Self::Vibration {
                position,
                amplitude,
                frequency,
            } => {
                let position = position.min(9) as usize;
                let mut amplitudes = [0; TRIGGER_ZONES];
                amplitudes[position..].fill(amplitude.min(8));
                return Self::MultiVibration {
                    frequency,
                    amplitudes,
                }
                .encode();
            }
            Self::Slope {
                start,
                end,
                start_strength,
                end_strength,
            } => {
                let start = start.min(8);
                let end = end.clamp(start + 1, 9);
                let start_strength = start_strength.clamp(1, 8) as f32;
                let end_strength = end_strength.clamp(1, 8) as f32;
                let slope = (end_strength - start_strength) / f32::from(end - start);

                let strengths = std::array::from_fn(|zone| {
                    let zone = zone as u8;
                    if zone < start {
                        0
                    } else if zone <= end {
                        (start_strength + slope * f32::from(zone - start)).round() as u8
                    } else {
                        end_strength as u8
                    }
                });
                return Self::MultiFeedback { strengths }.encode();
            }
            Self::Bow {
                start,
                end,
                strength,
                snap_force,
            } => {
                let start = start.min(8);
                let end = end.clamp(start + 1, 8);
                let (strength, snap_force) = (strength.min(8), snap_force.min(8));
                if strength == 0 || snap_force == 0 {
                    return Self::Off.encode();
                }
                let forces = u16::from(strength - 1) | (u16::from(snap_force - 1) << 3);
                out[0] = BOW;
                out[1..3].copy_from_slice(&zone_pair(start, end).to_le_bytes());
                out[3..5].copy_from_slice(&forces.to_le_bytes());
            }
            Self::Galloping {
                start,
                end,
                first_foot,
                second_foot,
                frequency,
            } => {
                let start = start.min(8);
                let end = end.clamp(start + 1, 9);
                let first_foot = first_foot.min(6);
                let second_foot = second_foot.clamp(first_foot + 1, 7);
                if frequency == 0 {
                    return Self::Off.encode();
                }
                out[0] = GALLOPING;
                out[1..3].copy_from_slice(&zone_pair(start, end).to_le_bytes());
                out[3] = second_foot | (first_foot << 3);
                out[4] = frequency;
            }
            Self::Machine {
                start,
                end,
                amplitude_a,
                amplitude_b,
                frequency,
                period,
            } => {
                let start = start.min(8);
                let end = end.clamp(start + 1, 9);
                if frequency == 0 {
                    return Self::Off.encode();
                }
                out[0] = MACHINE;
                out[1..3].copy_from_slice(&zone_pair(start, end).to_le_bytes());
                out[3] = amplitude_a.min(7) | (amplitude_b.min(7) << 3);
                out[4] = frequency;
                out[5] = period;
            }
            Self::MultiFeedback { strengths } => {
                let Some((active, forces)) = pack_zones(&strengths) else {
                    return Self::Off.encode();
                };
                out[0] = FEEDBACK;
                out[1..3].copy_from_slice(&active.to_le_bytes());
                out[3..7].copy_from_slice(&forces.to_le_bytes());
            }
            Self::MultiVibration {
                frequency,
                amplitudes,
            } => {
                let Some((active, forces)) = pack_zones(&amplitudes) else {
                    return Self::Off.encode();
                };
                if frequency == 0 {
                    return Self::Off.encode();
                }
                out[0] = VIBRATION;
                out[1..3].copy_from_slice(&active.to_le_bytes());
                out[3..7].copy_from_slice(&forces.to_le_bytes());
                out[9] = frequency;
            }
            Self::Raw { bytes } => out = bytes,
        }

        out
    }
}

fn zone_pair(start: u8, end: u8) -> u16 {
    (1 << start) | (1 << end)
}

fn pack_zones(levels: &[u8; TRIGGER_ZONES]) -> Option<(u16, u32)> {
    let mut active = 0u16;
    let mut forces = 0u32;

    for (zone, &level) in levels.iter().enumerate() {
        let level = level.min(8);
        if level > 0 {
            active |= 1 << zone;
            forces |= u32::from(level - 1) << (3 * zone);
        }
    }

    (active != 0).then_some((active, forces))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn off_encodes_reset_mode() {
        assert_eq!(
            TriggerEffect::Off.encode(),
            [0x05, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]
        );
    }

    #[test]
    fn feedback_packs_zone_strengths() {
        let bytes = TriggerEffect::Feedback {
            position: 8,
            strength: 8,
        }
        .encode();

        assert_eq!(bytes[0], 0x21);
        assert_eq!(u16::from_le_bytes([bytes[1], bytes[2]]), 0b11_0000_0000);
        assert_eq!(
            u32::from_le_bytes([bytes[3], bytes[4], bytes[5], bytes[6]]),
            (7 << 24) | (7 << 27)
        );
    }

    #[test]
    fn weapon_sets_start_and_end_zones() {
        let bytes = TriggerEffect::Weapon {
            start: 2,
            end: 6,
            strength: 8,
        }
        .encode();

        assert_eq!(&bytes[..4], &[0x25, 0b0100_0100, 0, 7]);
    }

    #[test]
    fn vibration_places_frequency() {
        let bytes = TriggerEffect::Vibration {
            position: 0,
            amplitude: 1,
            frequency: 40,
        }
        .encode();

        assert_eq!(bytes[0], 0x26);
        assert_eq!(u16::from_le_bytes([bytes[1], bytes[2]]), 0x03FF);
        assert_eq!(bytes[9], 40);
    }

    #[test]
    fn zero_strength_turns_off() {
        let effect = TriggerEffect::Weapon {
            start: 2,
            end: 6,
            strength: 0,
        };

        assert_eq!(effect.encode(), TriggerEffect::Off.encode());
    }

    #[test]
    fn every_preset_round_trips_by_name() {
        for name in TriggerEffect::NAMES {
            assert_eq!(TriggerEffect::preset(name).unwrap().name(), name);
        }
    }
}
