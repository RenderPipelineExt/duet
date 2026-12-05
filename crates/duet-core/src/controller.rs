use std::time::Duration;

use parking_lot::Mutex;

use crate::{
    calibration::{CALIBRATION_REPORT_ID, CALIBRATION_REPORT_LEN, Calibration},
    device::{DeviceInfo, Transport},
    error::{Error, Result},
    evdev::Evdev,
    hidraw::HidRaw,
    info::{
        FIRMWARE_REPORT_ID, FIRMWARE_REPORT_LEN, FirmwareInfo, PAIRING_REPORT_ID,
        PAIRING_REPORT_LEN, parse_mac,
    },
    input::InputState,
    output::OutputState,
    report::{MAX_INPUT_REPORT_LEN, bt_output_report, input_payload, usb_output_report},
};

#[derive(Debug)]
pub struct Controller {
    device: DeviceInfo,
    link: Link,
    calibration: Calibration,
    firmware: Option<FirmwareInfo>,
    mac: Option<String>,
    output: Mutex<OutputState>,
    output_seq: Mutex<u8>,
}

#[derive(Debug)]
enum Link {
    HidRaw(HidRaw),
    Evdev(Box<Evdev>),
}

impl Controller {
    pub fn open(device: DeviceInfo) -> Result<Self> {
        if let (Some(sysfs), Some(mode)) = (&device.sysfs, device.mode) {
            let evdev = Evdev::open(&device.path, sysfs.clone(), mode)?;
            return Ok(Self {
                mac: device.mac.clone(),
                device,
                link: Link::Evdev(Box::new(evdev)),
                calibration: Calibration::default(),
                firmware: None,
                output: Mutex::default(),
                output_seq: Mutex::new(0),
            });
        }

        let hid = HidRaw::open(&device.path)?;
        let transport = device.transport;

        let calibration = hid
            .get_feature(CALIBRATION_REPORT_ID, CALIBRATION_REPORT_LEN)
            .and_then(|report| Calibration::parse(&report, transport))
            .unwrap_or_default();
        let firmware = hid
            .get_feature(FIRMWARE_REPORT_ID, FIRMWARE_REPORT_LEN)
            .and_then(|report| FirmwareInfo::parse(&report, transport))
            .ok();
        let mac = match &device.mac {
            Some(mac) => Some(mac.clone()),
            None => hid
                .get_feature(PAIRING_REPORT_ID, PAIRING_REPORT_LEN)
                .and_then(|report| parse_mac(&report, transport))
                .ok(),
        };

        Ok(Self {
            device,
            link: Link::HidRaw(hid),
            calibration,
            firmware,
            mac,
            output: Mutex::default(),
            output_seq: Mutex::new(0),
        })
    }

    pub fn open_selected(selector: Option<&str>) -> Result<Self> {
        Self::open(crate::device::find(selector)?)
    }

    pub fn device(&self) -> &DeviceInfo {
        &self.device
    }

    pub fn transport(&self) -> Transport {
        self.device.transport
    }

    pub fn calibration(&self) -> &Calibration {
        &self.calibration
    }

    pub fn firmware(&self) -> Option<&FirmwareInfo> {
        self.firmware.as_ref()
    }

    pub fn mac(&self) -> Option<&str> {
        self.mac.as_deref()
    }

    pub fn can_rumble(&self) -> bool {
        match &self.link {
            Link::HidRaw(_) => true,
            Link::Evdev(evdev) => evdev.can_rumble(),
        }
    }

    pub fn output_state(&self) -> OutputState {
        self.output.lock().clone()
    }

    pub fn read_input(&self, timeout: Duration) -> Result<Option<InputState>> {
        let hid = match &self.link {
            Link::HidRaw(hid) => hid,
            Link::Evdev(evdev) => return evdev.read_timeout(timeout),
        };
        let mut buf = [0; MAX_INPUT_REPORT_LEN];

        let Some(len) = hid.read_timeout(&mut buf, timeout)? else {
            return Ok(None);
        };

        match input_payload(&buf[..len]) {
            Ok(payload) => Ok(Some(InputState::parse(payload, &self.calibration))),
            Err(Error::UnsupportedReport { .. } | Error::CrcMismatch { .. }) => Ok(None),
            Err(error) => Err(error),
        }
    }

    pub fn wait_input(&self, timeout: Duration) -> Result<InputState> {
        if let Link::Evdev(evdev) = &self.link {
            return Ok(evdev.snapshot());
        }
        let deadline = std::time::Instant::now() + timeout;

        loop {
            let remaining = deadline.saturating_duration_since(std::time::Instant::now());
            if remaining.is_zero() {
                return Err(Error::NoController);
            }
            if let Some(state) = self.read_input(remaining)? {
                return Ok(state);
            }
        }
    }

    pub fn apply(&self, changes: &OutputState) -> Result<()> {
        let hid = match &self.link {
            Link::HidRaw(hid) => hid,
            Link::Evdev(evdev) => {
                return match changes.rumble {
                    Some(rumble) => evdev.rumble(rumble),
                    None => Ok(()),
                };
            }
        };
        let rumble_v2 = self
            .firmware
            .as_ref()
            .is_none_or(FirmwareInfo::supports_rumble_v2);
        let common = changes.encode(rumble_v2);

        match self.device.transport {
            Transport::Usb => hid.write(&usb_output_report(&common))?,
            Transport::Bluetooth => {
                let seq = {
                    let mut seq = self.output_seq.lock();
                    let current = *seq;
                    *seq = (current + 1) & 0x0F;
                    current
                };
                hid.write(&bt_output_report(&common, seq))?;
            }
        }

        let mut rumble_free = changes.clone();
        rumble_free.rumble = None;
        self.output.lock().merge(&rumble_free);

        Ok(())
    }
}
