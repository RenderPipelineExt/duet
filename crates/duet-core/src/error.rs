use std::{
    io,
    path::{Path, PathBuf},
};

use crate::device::Model;

pub type Result<T, E = Error> = std::result::Result<T, E>;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("no supported controller found")]
    NoController,
    #[error("no supported controller matches `{0}`")]
    ControllerNotFound(String),
    #[error("failed to scan {path}: {source}")]
    Scan { path: PathBuf, source: io::Error },
    #[error("failed to open {path}: {source}")]
    Open { path: PathBuf, source: io::Error },
    #[error(
        "no permission to open {0}: install duet's udev rule (70-duet.rules), then reconnect the controller"
    )]
    PermissionDenied(PathBuf),
    #[error("failed to read input report: {0}")]
    Read(io::Error),
    #[error("failed to wait for input report: {0}")]
    Poll(rustix::io::Errno),
    #[error("failed to write output report: {0}")]
    Write(io::Error),
    #[error("this controller has no rumble motors exposed in its current mode")]
    NoRumble,
    #[error("failed to upload rumble effect: {0}")]
    Rumble(rustix::io::Errno),
    #[error("the {0} does not support this, it needs a DualSense")]
    DualSenseOnly(Model),
    #[error("controller disconnected")]
    Disconnected,
    #[error("feature report {report_id:#04x} failed: {source}")]
    FeatureReport {
        report_id: u8,
        source: rustix::io::Errno,
    },
    #[error("report {report_id:#04x} is too short: expected {expected} bytes, got {got}")]
    ShortReport {
        report_id: u8,
        expected: usize,
        got: usize,
    },
    #[error("unsupported input report {report_id:#04x} of {len} bytes")]
    UnsupportedReport { report_id: u8, len: usize },
    #[error("CRC mismatch on report {report_id:#04x}: expected {expected:#010x}, got {got:#010x}")]
    CrcMismatch {
        report_id: u8,
        expected: u32,
        got: u32,
    },
    #[error("invalid color `{0}`, expected #rrggbb")]
    InvalidColor(String),
    #[error("no configuration directory is available")]
    NoConfigDir,
    #[error("failed to read {path}: {source}")]
    ConfigRead { path: PathBuf, source: io::Error },
    #[error("failed to parse {path}: {source}")]
    ConfigParse {
        path: PathBuf,
        source: toml::de::Error,
    },
    #[error("failed to serialize settings: {0}")]
    ConfigSerialize(toml::ser::Error),
    #[error("failed to write {path}: {source}")]
    ConfigWrite { path: PathBuf, source: io::Error },
    #[error("unknown setting `{0}`")]
    UnknownSetting(String),
    #[error("invalid value for `{key}`: {source}")]
    InvalidSetting {
        key: String,
        source: toml::de::Error,
    },
    #[error("powering off requires a Bluetooth connection")]
    NotBluetooth,
    #[error("the controller's Bluetooth address is unknown")]
    UnknownAddress,
    #[error("BlueZ does not know a device with address {0}")]
    BluezDeviceMissing(String),
    #[error("BlueZ request failed: {0}")]
    Bluez(#[from] zbus::Error),
    #[error("listing BlueZ devices failed: {0}")]
    BluezObjects(#[from] zbus::fdo::Error),
}

impl Error {
    pub(crate) fn open(path: &Path, source: io::Error) -> Self {
        match source.kind() {
            io::ErrorKind::PermissionDenied => Self::PermissionDenied(path.to_owned()),
            _ => Self::Open {
                path: path.to_owned(),
                source,
            },
        }
    }
}
