use crate::{
    device::Transport,
    error::Result,
    report::{BT_FEATURE_CRC_SEED, verify_crc},
};

pub const CALIBRATION_REPORT_ID: u8 = 0x05;
pub const CALIBRATION_REPORT_LEN: usize = 41;
pub const GYRO_RES_PER_DEG_S: f32 = 1024.0;
pub const ACCEL_RES_PER_G: f32 = 8192.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AxisCalibration {
    pub bias: i32,
    pub numerator: i32,
    pub denominator: i32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Calibration {
    pub gyro: [AxisCalibration; 3],
    pub accel: [AxisCalibration; 3],
}

impl AxisCalibration {
    const fn identity(denominator: i32) -> Self {
        Self {
            bias: 0,
            numerator: 1,
            denominator,
        }
    }

    pub fn apply(self, raw: i16) -> f32 {
        (raw as i32 - self.bias) as f32 * self.numerator as f32 / self.denominator as f32
    }
}

impl Default for Calibration {
    fn default() -> Self {
        Self {
            gyro: [AxisCalibration::identity(GYRO_RES_PER_DEG_S as i32); 3],
            accel: [AxisCalibration::identity(ACCEL_RES_PER_G as i32); 3],
        }
    }
}

impl Calibration {
    pub fn parse(report: &[u8], transport: Transport) -> Result<Self> {
        if transport == Transport::Bluetooth {
            verify_crc(BT_FEATURE_CRC_SEED, report)?;
        }

        let word = |offset: usize| i16::from_le_bytes([report[offset], report[offset + 1]]) as i32;
        let gyro_bias = [word(1), word(3), word(5)];
        let gyro_plus = [word(7), word(11), word(15)];
        let gyro_minus = [word(9), word(13), word(17)];
        let gyro_speed_2x = word(19) + word(21);
        let accel_plus = [word(23), word(27), word(31)];
        let accel_minus = [word(25), word(29), word(33)];

        let defaults = Self::default();

        let gyro = std::array::from_fn(|axis| {
            let bias = gyro_bias[axis];
            let denominator = (gyro_plus[axis] - bias).abs() + (gyro_minus[axis] - bias).abs();
            if denominator == 0 || gyro_speed_2x == 0 {
                return defaults.gyro[axis];
            }
            AxisCalibration {
                bias,
                numerator: gyro_speed_2x,
                denominator,
            }
        });
        let accel = std::array::from_fn(|axis| {
            let range_2g = accel_plus[axis] - accel_minus[axis];
            if range_2g == 0 {
                return defaults.accel[axis];
            }
            AxisCalibration {
                bias: accel_plus[axis] - range_2g / 2,
                numerator: 2,
                denominator: range_2g,
            }
        });

        Ok(Self { gyro, accel })
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub const USB_CALIBRATION: [u8; CALIBRATION_REPORT_LEN] = [
        0x05, 0x04, 0x00, 0x0d, 0x00, 0xfb, 0xff, 0xa5, 0x22, 0x65, 0xdd, 0x99, 0x22, 0x8a, 0xdd,
        0x94, 0x22, 0x6c, 0xdd, 0x1c, 0x02, 0x1c, 0x02, 0x09, 0x20, 0xfc, 0xdf, 0x44, 0x1f, 0x41,
        0xdf, 0xf3, 0x1f, 0xe7, 0xdf, 0x08, 0x00, 0x00, 0x00, 0x00, 0x00,
    ];

    #[test]
    fn parses_real_calibration() {
        let calibration = Calibration::parse(&USB_CALIBRATION, Transport::Usb).unwrap();

        assert_eq!(calibration.gyro[0].bias, 4);
        assert_eq!(calibration.gyro[0].numerator, 1080);
        assert_eq!(calibration.gyro[0].denominator, 17728);
        assert_eq!(calibration.accel[0].bias, 3);
        assert!((calibration.accel[1].apply(7961) - 0.99).abs() < 0.02);
        assert!(calibration.gyro[0].apply(i16::MAX) > 1900.0);
    }

    #[test]
    fn falls_back_on_zeroed_calibration() {
        let mut report = [0; CALIBRATION_REPORT_LEN];
        report[0] = CALIBRATION_REPORT_ID;

        let calibration = Calibration::parse(&report, Transport::Usb).unwrap();

        assert_eq!(calibration, Calibration::default());
    }
}
