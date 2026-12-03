use crate::error::{Error, Result};

pub const INPUT_PAYLOAD_LEN: usize = 63;
pub const OUTPUT_COMMON_LEN: usize = 47;
pub const MAX_INPUT_REPORT_LEN: usize = 78;
pub const USB_INPUT_REPORT_ID: u8 = 0x01;
pub const USB_INPUT_REPORT_LEN: usize = 64;
pub const USB_OUTPUT_REPORT_ID: u8 = 0x02;
pub const USB_OUTPUT_REPORT_LEN: usize = 48;
pub const BT_REPORT_ID: u8 = 0x31;
pub const BT_REPORT_LEN: usize = 78;
pub const BT_INPUT_CRC_SEED: u8 = 0xA1;
pub const BT_OUTPUT_CRC_SEED: u8 = 0xA2;
pub const BT_FEATURE_CRC_SEED: u8 = 0xA3;
pub const BT_OUTPUT_TAG: u8 = 0x10;

pub fn crc32(seed: u8, data: &[u8]) -> u32 {
    let mut hasher = crc32fast::Hasher::new();
    hasher.update(&[seed]);
    hasher.update(data);
    hasher.finalize()
}

pub fn verify_crc(seed: u8, report: &[u8]) -> Result<()> {
    let split = report.len().saturating_sub(4);
    let (data, tail) = report.split_at(split);
    let report_id = report.first().copied().unwrap_or_default();

    let Ok(tail) = <[u8; 4]>::try_from(tail) else {
        return Err(Error::ShortReport {
            report_id,
            expected: 4,
            got: report.len(),
        });
    };
    let got = u32::from_le_bytes(tail);
    let expected = crc32(seed, data);

    if expected == got {
        Ok(())
    } else {
        Err(Error::CrcMismatch {
            report_id,
            expected,
            got,
        })
    }
}

pub fn input_payload(report: &[u8]) -> Result<&[u8; INPUT_PAYLOAD_LEN]> {
    let report_id = report.first().copied().unwrap_or_default();

    let payload = match (report_id, report.len()) {
        (USB_INPUT_REPORT_ID, len) if len >= USB_INPUT_REPORT_LEN => {
            &report[1..USB_INPUT_REPORT_LEN]
        }
        (BT_REPORT_ID, len) if len >= BT_REPORT_LEN => {
            verify_crc(BT_INPUT_CRC_SEED, &report[..BT_REPORT_LEN])?;
            &report[2..2 + INPUT_PAYLOAD_LEN]
        }
        (report_id, len) => return Err(Error::UnsupportedReport { report_id, len }),
    };

    Ok(payload
        .try_into()
        .expect("payload slice has the payload length"))
}

pub fn usb_output_report(common: &[u8; OUTPUT_COMMON_LEN]) -> [u8; USB_OUTPUT_REPORT_LEN] {
    let mut report = [0; USB_OUTPUT_REPORT_LEN];
    report[0] = USB_OUTPUT_REPORT_ID;
    report[1..].copy_from_slice(common);
    report
}

pub fn bt_output_report(common: &[u8; OUTPUT_COMMON_LEN], seq: u8) -> [u8; BT_REPORT_LEN] {
    let mut report = [0; BT_REPORT_LEN];
    report[0] = BT_REPORT_ID;
    report[1] = (seq & 0x0F) << 4;
    report[2] = BT_OUTPUT_TAG;
    report[3..3 + OUTPUT_COMMON_LEN].copy_from_slice(common);

    let crc = crc32(BT_OUTPUT_CRC_SEED, &report[..BT_REPORT_LEN - 4]);
    report[BT_REPORT_LEN - 4..].copy_from_slice(&crc.to_le_bytes());
    report
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crc_matches_ieee_check_value() {
        let mut hasher = crc32fast::Hasher::new();
        hasher.update(b"123456789");

        assert_eq!(hasher.finalize(), 0xCBF4_3926);
    }

    #[test]
    fn bt_output_report_carries_valid_crc() {
        let common = [0xAB; OUTPUT_COMMON_LEN];

        let report = bt_output_report(&common, 0x13);

        assert_eq!(report[0], BT_REPORT_ID);
        assert_eq!(report[1], 0x30);
        assert_eq!(report[2], BT_OUTPUT_TAG);
        assert_eq!(&report[3..50], &common);
        verify_crc(BT_OUTPUT_CRC_SEED, &report).unwrap();
    }

    #[test]
    fn bt_input_payload_rejects_bad_crc() {
        let mut report = [0; BT_REPORT_LEN];
        report[0] = BT_REPORT_ID;
        let crc = crc32(BT_INPUT_CRC_SEED, &report[..BT_REPORT_LEN - 4]);
        report[BT_REPORT_LEN - 4..].copy_from_slice(&crc.to_le_bytes());

        assert!(input_payload(&report).is_ok());

        report[10] ^= 0xFF;

        assert!(matches!(
            input_payload(&report),
            Err(Error::CrcMismatch { .. })
        ));
    }

    #[test]
    fn bt_simple_report_is_unsupported() {
        let report = [0x01, 0x80, 0x80, 0x80, 0x80, 0x08, 0x00, 0x00, 0x00, 0x00];

        assert!(matches!(
            input_payload(&report),
            Err(Error::UnsupportedReport {
                report_id: 0x01,
                len: 10
            })
        ));
    }
}
