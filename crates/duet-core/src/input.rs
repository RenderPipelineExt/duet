use std::fmt;

use serde::Serialize;

use crate::{calibration::Calibration, report::INPUT_PAYLOAD_LEN};

pub const TOUCHPAD_WIDTH: u16 = 1920;
pub const TOUCHPAD_HEIGHT: u16 = 1080;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct Stick {
    pub x: u8,
    pub y: u8,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum DPad {
    Up,
    UpRight,
    Right,
    DownRight,
    Down,
    DownLeft,
    Left,
    UpLeft,
    #[default]
    Neutral,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Buttons {
    pub dpad: DPad,
    pub square: bool,
    pub cross: bool,
    pub circle: bool,
    pub triangle: bool,
    pub l1: bool,
    pub r1: bool,
    pub l2: bool,
    pub r2: bool,
    pub create: bool,
    pub options: bool,
    pub l3: bool,
    pub r3: bool,
    pub ps: bool,
    pub touchpad: bool,
    pub mute: bool,
    pub left_function: bool,
    pub right_function: bool,
    pub left_paddle: bool,
    pub right_paddle: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
pub struct TouchPoint {
    pub active: bool,
    pub id: u8,
    pub x: u16,
    pub y: u16,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize)]
pub struct Motion {
    pub gyro_raw: [i16; 3],
    pub accel_raw: [i16; 3],
    pub gyro: [f32; 3],
    pub accel: [f32; 3],
    pub timestamp: u32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum ChargingState {
    #[default]
    Discharging,
    Charging,
    Full,
    VoltageOrTemperatureError,
    TemperatureError,
    ChargingError,
    Unreported,
    Unknown(u8),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Battery {
    pub percent: u8,
    pub state: ChargingState,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Peripherals {
    pub headphones: bool,
    pub microphone: bool,
    pub mic_muted: bool,
    pub usb_data: bool,
    pub usb_power: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
pub struct TriggerFeedback {
    pub stop_location: u8,
    pub status: u8,
    pub effect: u8,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize)]
pub struct InputState {
    pub left_stick: Stick,
    pub right_stick: Stick,
    pub l2: u8,
    pub r2: u8,
    pub buttons: Buttons,
    pub motion: Motion,
    pub touch: [TouchPoint; 2],
    pub left_trigger: TriggerFeedback,
    pub right_trigger: TriggerFeedback,
    pub battery: Battery,
    pub peripherals: Peripherals,
    pub sequence: u8,
}

impl Default for Stick {
    fn default() -> Self {
        Self { x: 128, y: 128 }
    }
}

impl Stick {
    pub fn normalized(self) -> (f32, f32) {
        let axis = |value: u8| (value as f32 - 127.5) / 127.5;
        (axis(self.x), axis(self.y))
    }
}

impl DPad {
    fn from_hat(hat: u8) -> Self {
        match hat {
            0 => Self::Up,
            1 => Self::UpRight,
            2 => Self::Right,
            3 => Self::DownRight,
            4 => Self::Down,
            5 => Self::DownLeft,
            6 => Self::Left,
            7 => Self::UpLeft,
            _ => Self::Neutral,
        }
    }

    pub fn up(self) -> bool {
        matches!(self, Self::Up | Self::UpRight | Self::UpLeft)
    }

    pub fn down(self) -> bool {
        matches!(self, Self::Down | Self::DownRight | Self::DownLeft)
    }

    pub fn left(self) -> bool {
        matches!(self, Self::Left | Self::UpLeft | Self::DownLeft)
    }

    pub fn right(self) -> bool {
        matches!(self, Self::Right | Self::UpRight | Self::DownRight)
    }
}

impl ChargingState {
    fn from_nibble(nibble: u8) -> Self {
        match nibble {
            0x0 => Self::Discharging,
            0x1 => Self::Charging,
            0x2 => Self::Full,
            0xA => Self::VoltageOrTemperatureError,
            0xB => Self::TemperatureError,
            0xF => Self::ChargingError,
            other => Self::Unknown(other),
        }
    }

    pub fn is_plugged(self) -> bool {
        matches!(self, Self::Charging | Self::Full)
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Discharging => "Discharging",
            Self::Charging => "Charging",
            Self::Full => "Full",
            Self::VoltageOrTemperatureError => "Not charging (voltage/temperature)",
            Self::TemperatureError => "Not charging (temperature)",
            Self::ChargingError => "Charging error",
            Self::Unreported => "Not reported",
            Self::Unknown(_) => "Unknown",
        }
    }
}

impl Battery {
    pub fn is_reported(self) -> bool {
        self.state != ChargingState::Unreported
    }

    fn from_status(status: u8) -> Self {
        let level = status & 0x0F;
        let state = ChargingState::from_nibble(status >> 4);

        let percent = match state {
            ChargingState::Discharging | ChargingState::Charging => (level * 10 + 5).min(100),
            ChargingState::Full => 100,
            _ => 0,
        };

        Self { percent, state }
    }
}

impl fmt::Display for Battery {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.state {
            ChargingState::Unreported => f.write_str("Not reported in this mode"),
            state => write!(f, "{}% {}", self.percent, state.label()),
        }
    }
}

impl TouchPoint {
    fn parse(bytes: &[u8]) -> Self {
        Self {
            active: bytes[0] & 0x80 == 0,
            id: bytes[0] & 0x7F,
            x: u16::from(bytes[1]) | (u16::from(bytes[2] & 0x0F) << 8),
            y: u16::from(bytes[2] >> 4) | (u16::from(bytes[3]) << 4),
        }
    }
}

impl InputState {
    pub fn parse(payload: &[u8; INPUT_PAYLOAD_LEN], calibration: &Calibration) -> Self {
        let bit = |byte: u8, index: u8| byte & (1 << index) != 0;
        let i16_at = |offset: usize| i16::from_le_bytes([payload[offset], payload[offset + 1]]);

        let [b0, b1, b2] = [payload[7], payload[8], payload[9]];
        let buttons = Buttons {
            dpad: DPad::from_hat(b0 & 0x0F),
            square: bit(b0, 4),
            cross: bit(b0, 5),
            circle: bit(b0, 6),
            triangle: bit(b0, 7),
            l1: bit(b1, 0),
            r1: bit(b1, 1),
            l2: bit(b1, 2),
            r2: bit(b1, 3),
            create: bit(b1, 4),
            options: bit(b1, 5),
            l3: bit(b1, 6),
            r3: bit(b1, 7),
            ps: bit(b2, 0),
            touchpad: bit(b2, 1),
            mute: bit(b2, 2),
            left_function: bit(b2, 4),
            right_function: bit(b2, 5),
            left_paddle: bit(b2, 6),
            right_paddle: bit(b2, 7),
        };

        let gyro_raw = [i16_at(15), i16_at(17), i16_at(19)];
        let accel_raw = [i16_at(21), i16_at(23), i16_at(25)];
        let motion = Motion {
            gyro_raw,
            accel_raw,
            gyro: std::array::from_fn(|axis| calibration.gyro[axis].apply(gyro_raw[axis])),
            accel: std::array::from_fn(|axis| calibration.accel[axis].apply(accel_raw[axis])),
            timestamp: u32::from_le_bytes([payload[27], payload[28], payload[29], payload[30]]),
        };

        let plugged = payload[53];

        Self {
            left_stick: Stick {
                x: payload[0],
                y: payload[1],
            },
            right_stick: Stick {
                x: payload[2],
                y: payload[3],
            },
            l2: payload[4],
            r2: payload[5],
            sequence: payload[6],
            buttons,
            motion,
            touch: [
                TouchPoint::parse(&payload[32..36]),
                TouchPoint::parse(&payload[36..40]),
            ],
            right_trigger: TriggerFeedback {
                stop_location: payload[41] & 0x0F,
                status: payload[41] >> 4,
                effect: payload[47] & 0x0F,
            },
            left_trigger: TriggerFeedback {
                stop_location: payload[42] & 0x0F,
                status: payload[42] >> 4,
                effect: payload[47] >> 4,
            },
            battery: Battery::from_status(payload[52]),
            peripherals: Peripherals {
                headphones: bit(plugged, 0),
                microphone: bit(plugged, 1),
                mic_muted: bit(plugged, 2),
                usb_data: bit(plugged, 3),
                usb_power: bit(plugged, 4),
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{calibration::tests::USB_CALIBRATION, device::Transport, report::input_payload};

    const USB_REPORT: &str = "0183807e80000022080000003408372804001500feff0800191f6705a7cd8d4705800000008000000000090900000000005fea8d472808000689710e506140fd";

    fn usb_report() -> Vec<u8> {
        (0..USB_REPORT.len())
            .step_by(2)
            .map(|index| u8::from_str_radix(&USB_REPORT[index..index + 2], 16).unwrap())
            .collect()
    }

    fn parse(report: &[u8]) -> InputState {
        let calibration = Calibration::parse(&USB_CALIBRATION, Transport::Usb).unwrap();
        InputState::parse(input_payload(report).unwrap(), &calibration)
    }

    #[test]
    fn parses_idle_usb_report() {
        let state = parse(&usb_report());

        assert_eq!(state.left_stick, Stick { x: 0x83, y: 0x80 });
        assert_eq!(state.right_stick, Stick { x: 0x7e, y: 0x80 });
        assert_eq!(state.buttons, Buttons::default());
        assert_eq!(state.battery.state, ChargingState::Full);
        assert_eq!(state.battery.percent, 100);
        assert!(state.peripherals.usb_data);
        assert!(!state.touch[0].active);
        assert!(state.motion.gyro.iter().all(|value| value.abs() < 1.0));
        assert!((state.motion.accel[1] - 0.97).abs() < 0.05);
    }

    #[test]
    fn parses_pressed_buttons_and_touch() {
        let mut report = usb_report();
        report[8] = 0x20 | 0x02;
        report[9] = 0x01 | 0x80;
        report[10] = 0x01 | 0x04;
        report[33] = 0x05;
        report[34] = 0x34;
        report[35] = 0x52;
        report[36] = 0x1F;
        report[53] = 0x14;

        let state = parse(&report);

        assert!(state.buttons.cross);
        assert_eq!(state.buttons.dpad, DPad::Right);
        assert!(state.buttons.l1 && state.buttons.r3);
        assert!(state.buttons.ps && state.buttons.mute);
        assert!(state.touch[0].active);
        assert_eq!(state.touch[0].id, 5);
        assert_eq!(state.touch[0].x, 0x234);
        assert_eq!(state.touch[0].y, 0x1F5);
        assert_eq!(
            state.battery,
            Battery {
                percent: 45,
                state: ChargingState::Charging
            }
        );
    }
}
