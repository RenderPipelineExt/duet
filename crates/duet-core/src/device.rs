use std::{
    fmt, fs,
    path::{Path, PathBuf},
};

use serde::Serialize;

use crate::error::{Error, Result};

pub const SONY_VENDOR_ID: u32 = 0x054C;
pub const DUALSENSE_PRODUCT_ID: u32 = 0x0CE6;
pub const DUALSENSE_EDGE_PRODUCT_ID: u32 = 0x0DF2;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Transport {
    Usb,
    Bluetooth,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Model {
    #[serde(rename = "dualsense")]
    DualSense,
    #[serde(rename = "dualsense-edge")]
    DualSenseEdge,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize)]
pub struct DeviceInfo {
    pub path: PathBuf,
    pub transport: Transport,
    pub model: Model,
    pub name: String,
    pub mac: Option<String>,
}

impl fmt::Display for Transport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Usb => "USB",
            Self::Bluetooth => "Bluetooth",
        })
    }
}

impl fmt::Display for Model {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::DualSense => "DualSense",
            Self::DualSenseEdge => "DualSense Edge",
        })
    }
}

impl DeviceInfo {
    pub fn matches(&self, selector: &str) -> bool {
        self.path == Path::new(selector)
            || self.path.file_name().is_some_and(|name| name == selector)
            || self
                .mac
                .as_deref()
                .is_some_and(|mac| mac.eq_ignore_ascii_case(selector))
    }

    fn from_uevent(path: PathBuf, uevent: &str) -> Option<Self> {
        let mut transport = None;
        let mut model = None;
        let mut name = String::new();
        let mut mac = None;

        for line in uevent.lines() {
            let Some((key, value)) = line.split_once('=') else {
                continue;
            };
            match key {
                "HID_ID" => (transport, model) = parse_hid_id(value)?,
                "HID_NAME" => name = value.to_owned(),
                "HID_UNIQ" if !value.is_empty() => mac = Some(value.to_ascii_lowercase()),
                _ => {}
            }
        }

        Some(Self {
            path,
            transport: transport?,
            model: model?,
            name,
            mac,
        })
    }
}

pub fn enumerate() -> Result<Vec<DeviceInfo>> {
    let class = Path::new("/sys/class/hidraw");
    let entries = fs::read_dir(class).map_err(|source| Error::Scan {
        path: class.to_owned(),
        source,
    })?;

    let mut devices: Vec<DeviceInfo> = entries
        .filter_map(|entry| {
            let entry = entry.ok()?;
            let uevent = fs::read_to_string(entry.path().join("device/uevent")).ok()?;
            DeviceInfo::from_uevent(Path::new("/dev").join(entry.file_name()), &uevent)
        })
        .collect();
    devices.sort_by(|a, b| a.path.cmp(&b.path));

    Ok(devices)
}

pub fn find(selector: Option<&str>) -> Result<DeviceInfo> {
    let devices = enumerate()?;

    match selector {
        Some(selector) => devices
            .into_iter()
            .find(|device| device.matches(selector))
            .ok_or_else(|| Error::ControllerNotFound(selector.to_owned())),
        None => devices.into_iter().next().ok_or(Error::NoController),
    }
}

fn parse_hid_id(value: &str) -> Option<(Option<Transport>, Option<Model>)> {
    let mut parts = value.split(':');
    let bus = u32::from_str_radix(parts.next()?, 16).ok()?;
    let vendor = u32::from_str_radix(parts.next()?, 16).ok()?;
    let product = u32::from_str_radix(parts.next()?, 16).ok()?;

    if vendor != SONY_VENDOR_ID {
        return None;
    }
    let model = match product {
        DUALSENSE_PRODUCT_ID => Model::DualSense,
        DUALSENSE_EDGE_PRODUCT_ID => Model::DualSenseEdge,
        _ => return None,
    };
    let transport = match bus {
        0x03 => Transport::Usb,
        0x05 => Transport::Bluetooth,
        _ => return None,
    };

    Some((Some(transport), Some(model)))
}

#[cfg(test)]
mod tests {
    use super::*;

    const USB_UEVENT: &str = "DRIVER=playstation\nHID_ID=0003:0000054C:00000CE6\nHID_NAME=Sony Interactive Entertainment DualSense Wireless Controller\nHID_PHYS=usb-0000:0a:00.3-2/input3\nHID_UNIQ=\nMODALIAS=hid:b0003g0000v0000054Cp00000CE6\n";
    const BT_UEVENT: &str = "HID_ID=0005:0000054C:00000DF2\nHID_NAME=DualSense Edge Wireless Controller\nHID_UNIQ=12:34:56:78:9A:BC\n";

    #[test]
    fn parses_usb_dualsense() {
        let device = DeviceInfo::from_uevent("/dev/hidraw7".into(), USB_UEVENT).unwrap();

        assert_eq!(device.transport, Transport::Usb);
        assert_eq!(device.model, Model::DualSense);
        assert_eq!(device.mac, None);
    }

    #[test]
    fn parses_bluetooth_edge() {
        let device = DeviceInfo::from_uevent("/dev/hidraw9".into(), BT_UEVENT).unwrap();

        assert_eq!(device.transport, Transport::Bluetooth);
        assert_eq!(device.model, Model::DualSenseEdge);
        assert_eq!(device.mac.as_deref(), Some("12:34:56:78:9a:bc"));
        assert!(device.matches("12:34:56:78:9A:bc"));
        assert!(device.matches("hidraw9"));
    }

    #[test]
    fn ignores_other_devices() {
        let uevent = "HID_ID=0003:0000046D:0000C08B\nHID_NAME=Logitech G502\n";

        assert!(DeviceInfo::from_uevent("/dev/hidraw0".into(), uevent).is_none());
    }
}
