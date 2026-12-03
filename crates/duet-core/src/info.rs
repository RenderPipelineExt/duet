use std::fmt;

use serde::Serialize;

use crate::{
    device::Transport,
    error::Result,
    report::{BT_FEATURE_CRC_SEED, verify_crc},
};

pub const PAIRING_REPORT_ID: u8 = 0x09;
pub const PAIRING_REPORT_LEN: usize = 20;
pub const FIRMWARE_REPORT_ID: u8 = 0x20;
pub const FIRMWARE_REPORT_LEN: usize = 64;

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct FirmwareInfo {
    pub build_date: String,
    pub build_time: String,
    pub firmware_type: u16,
    pub software_series: u16,
    pub hardware_version: u32,
    pub firmware_version: u32,
    pub update_version: u16,
}

impl FirmwareInfo {
    pub fn parse(report: &[u8], transport: Transport) -> Result<Self> {
        if transport == Transport::Bluetooth {
            verify_crc(BT_FEATURE_CRC_SEED, report)?;
        }

        let text = |range: std::ops::Range<usize>| {
            String::from_utf8_lossy(&report[range])
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
        };
        let u16_at = |offset: usize| u16::from_le_bytes([report[offset], report[offset + 1]]);
        let u32_at = |offset: usize| {
            u32::from_le_bytes([
                report[offset],
                report[offset + 1],
                report[offset + 2],
                report[offset + 3],
            ])
        };

        Ok(Self {
            build_date: text(1..12),
            build_time: text(12..20),
            firmware_type: u16_at(20),
            software_series: u16_at(22),
            hardware_version: u32_at(24),
            firmware_version: u32_at(28),
            update_version: u16_at(44),
        })
    }

    pub fn supports_rumble_v2(&self) -> bool {
        self.update_version >= 0x0215
    }
}

impl fmt::Display for FirmwareInfo {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "firmware {:#010x}, update {:#06x}, hardware {:#010x}, built {} {}",
            self.firmware_version,
            self.update_version,
            self.hardware_version,
            self.build_date,
            self.build_time
        )
    }
}

pub fn parse_mac(report: &[u8], transport: Transport) -> Result<String> {
    if transport == Transport::Bluetooth {
        verify_crc(BT_FEATURE_CRC_SEED, report)?;
    }

    Ok(report[1..7]
        .iter()
        .rev()
        .map(|byte| format!("{byte:02x}"))
        .collect::<Vec<_>>()
        .join(":"))
}

#[cfg(test)]
mod tests {
    use super::*;

    const USB_PAIRING: [u8; PAIRING_REPORT_LEN] = [
        0x09, 0xbc, 0x9a, 0x78, 0x56, 0x34, 0x12, 0x08, 0x25, 0x00, 0x66, 0x55, 0x44, 0x33, 0x22,
        0x11, 0x00, 0x00, 0x00, 0x00,
    ];
    const USB_FIRMWARE: &str = "204a756c202034203230323531303a31303a333203000400170600002a00100101c800000000000000000000300600003c0001000a0002000600000000000000";

    fn hex(text: &str) -> Vec<u8> {
        (0..text.len())
            .step_by(2)
            .map(|index| u8::from_str_radix(&text[index..index + 2], 16).unwrap())
            .collect()
    }

    #[test]
    fn parses_mac_address() {
        assert_eq!(
            parse_mac(&USB_PAIRING, Transport::Usb).unwrap(),
            "12:34:56:78:9a:bc"
        );
    }

    #[test]
    fn parses_real_firmware_info() {
        let info = FirmwareInfo::parse(&hex(USB_FIRMWARE), Transport::Usb).unwrap();

        assert_eq!(info.build_date, "Jul 4 2025");
        assert_eq!(info.build_time, "10:10:32");
        assert_eq!(info.hardware_version, 0x0617);
        assert_eq!(info.firmware_version, 0x0110_002a);
        assert_eq!(info.update_version, 0x0630);
        assert!(info.supports_rumble_v2());
    }
}
