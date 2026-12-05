use std::{
    fmt, fs,
    path::{Path, PathBuf},
};

use serde::Serialize;

use crate::{
    error::{Error, Result},
    evdev,
};

pub const SONY_VENDOR_ID: u32 = 0x054C;
pub const DUALSENSE_PRODUCT_ID: u32 = 0x0CE6;
pub const DUALSENSE_EDGE_PRODUCT_ID: u32 = 0x0DF2;
pub const EIGHTBITDO_VENDOR_ID: u32 = 0x2DC8;
pub const NINTENDO_VENDOR_ID: u32 = 0x057E;
pub const SWITCH_PRO_PRODUCT_ID: u32 = 0x2009;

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
    #[serde(rename = "8bitdo")]
    EightBitDo,
    SwitchPro,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum GamepadMode {
    #[serde(rename = "xinput")]
    XInput,
    #[serde(rename = "dinput")]
    DInput,
    Switch,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize)]
pub struct DeviceInfo {
    pub path: PathBuf,
    pub transport: Transport,
    pub model: Model,
    pub name: String,
    pub mac: Option<String>,
    pub mode: Option<GamepadMode>,
    #[serde(skip)]
    pub sysfs: Option<PathBuf>,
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
            Self::EightBitDo => "8BitDo controller",
            Self::SwitchPro => "Switch Pro Controller",
        })
    }
}

impl fmt::Display for GamepadMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::XInput => "X mode",
            Self::DInput => "D mode",
            Self::Switch => "Switch mode",
        })
    }
}

impl Model {
    pub fn is_dualsense(self) -> bool {
        matches!(self, Self::DualSense | Self::DualSenseEdge)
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
            mode: None,
            sysfs: None,
        })
    }

    fn from_input_sysfs(path: PathBuf, sysfs: PathBuf) -> Option<Self> {
        let read = |name: &str| {
            fs::read_to_string(sysfs.join(name))
                .map(|value| value.trim().to_owned())
                .unwrap_or_default()
        };
        let hex = |name: &str| u32::from_str_radix(&read(name), 16).ok();

        let vendor = hex("id/vendor")?;
        let product = hex("id/product")?;
        let driver = fs::read_link(sysfs.join("device/driver"))
            .ok()
            .and_then(|link| link.file_name()?.to_str().map(str::to_owned))
            .unwrap_or_default();
        let (model, mode) = gamepad_model(vendor, product, &driver)?;
        if !evdev::is_gamepad(&sysfs) {
            return None;
        }
        let transport = match hex("id/bustype")? {
            0x03 => Transport::Usb,
            0x05 => Transport::Bluetooth,
            _ => return None,
        };
        let uniq = read("uniq");

        Some(Self {
            path,
            transport,
            model,
            name: read("name"),
            mac: is_mac(&uniq).then(|| uniq.to_ascii_lowercase()),
            mode: Some(mode),
            sysfs: Some(sysfs),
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
    if let Ok(entries) = fs::read_dir("/sys/class/input") {
        let gamepads: Vec<DeviceInfo> = entries
            .filter_map(|entry| {
                let entry = entry.ok()?;
                let name = entry.file_name();
                if !name.to_str()?.starts_with("event") {
                    return None;
                }
                DeviceInfo::from_input_sysfs(
                    Path::new("/dev/input").join(&name),
                    entry.path().join("device"),
                )
            })
            .collect();
        devices.extend(drop_duplicate_interfaces(gamepads));
    }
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

fn gamepad_model(vendor: u32, product: u32, driver: &str) -> Option<(Model, GamepadMode)> {
    match (vendor, product) {
        (EIGHTBITDO_VENDOR_ID, _) if driver == "xpad" => {
            Some((Model::EightBitDo, GamepadMode::XInput))
        }
        (EIGHTBITDO_VENDOR_ID, _) => Some((Model::EightBitDo, GamepadMode::DInput)),
        (NINTENDO_VENDOR_ID, SWITCH_PRO_PRODUCT_ID) => {
            Some((Model::SwitchPro, GamepadMode::Switch))
        }
        _ => None,
    }
}

fn drop_duplicate_interfaces(gamepads: Vec<DeviceInfo>) -> Vec<DeviceInfo> {
    let port = |device: &DeviceInfo| {
        let phys = device
            .sysfs
            .as_ref()
            .and_then(|sysfs| fs::read_to_string(sysfs.join("phys")).ok())
            .unwrap_or_default();
        usb_port(&phys).map(str::to_owned)
    };
    let xinput_ports: Vec<String> = gamepads
        .iter()
        .filter(|device| device.mode == Some(GamepadMode::XInput))
        .filter_map(port)
        .collect();

    gamepads
        .into_iter()
        .filter(|device| {
            device.mode == Some(GamepadMode::XInput)
                || port(device).is_none_or(|port| !xinput_ports.contains(&port))
        })
        .collect()
}

fn usb_port(phys: &str) -> Option<&str> {
    let phys = phys.trim();
    if phys.is_empty() {
        return None;
    }
    Some(phys.rsplit_once("/input").map_or(phys, |(port, _)| port))
}

fn is_mac(text: &str) -> bool {
    text.len() == 17
        && text
            .split(':')
            .all(|part| part.len() == 2 && part.chars().all(|c| c.is_ascii_hexdigit()))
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
    fn classifies_8bitdo_modes() {
        assert_eq!(
            gamepad_model(0x2DC8, 0x310A, "xpad"),
            Some((Model::EightBitDo, GamepadMode::XInput))
        );
        assert_eq!(
            gamepad_model(0x2DC8, 0x6012, "hid-generic"),
            Some((Model::EightBitDo, GamepadMode::DInput))
        );
        assert_eq!(
            gamepad_model(0x057E, 0x2009, "nintendo"),
            Some((Model::SwitchPro, GamepadMode::Switch))
        );
        assert_eq!(gamepad_model(0x045E, 0x028E, "xpad"), None);
    }

    #[test]
    fn strips_interface_from_phys() {
        assert_eq!(
            usb_port("usb-0000:10:00.0-10/input1"),
            Some("usb-0000:10:00.0-10")
        );
        assert_eq!(usb_port("\n"), None);
    }

    #[test]
    fn accepts_only_mac_uniq() {
        assert!(is_mac("98:b6:e9:12:34:56"));
        assert!(!is_mac("95E99E242C"));
        assert!(!is_mac(""));
    }

    #[test]
    fn ignores_other_devices() {
        let uevent = "HID_ID=0003:0000046D:0000C08B\nHID_NAME=Logitech G502\n";

        assert!(DeviceInfo::from_uevent("/dev/hidraw0".into(), uevent).is_none());
    }
}
