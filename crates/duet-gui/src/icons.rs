use std::{collections::HashMap, fs, path::PathBuf, sync::LazyLock};

use duet_core::{Battery, ChargingState};
use parking_lot::Mutex;

static THEME: LazyLock<String> = LazyLock::new(current_theme);
static CACHE: LazyLock<Mutex<HashMap<String, Option<PathBuf>>>> = LazyLock::new(Mutex::default);

pub fn battery_name(battery: Option<Battery>) -> String {
    let Some(battery) = battery else {
        return "battery-missing".to_owned();
    };
    let level = u16::from(battery.percent.min(100)) / 10 * 10;

    match battery.state {
        ChargingState::Full => "battery-100-charging".to_owned(),
        ChargingState::Charging => format!("battery-{level:03}-charging"),
        ChargingState::Discharging => format!("battery-{level:03}"),
        _ => "battery-missing".to_owned(),
    }
}

pub fn lookup(name: &str, size: u16) -> Option<PathBuf> {
    let key = format!("{name}@{size}");
    if let Some(found) = CACHE.lock().get(&key) {
        return found.clone();
    }

    let found = [THEME.as_str(), "breeze-dark", "Papirus-Dark", "Adwaita"]
        .into_iter()
        .find_map(|theme| {
            freedesktop_icons::lookup(name)
                .with_theme(theme)
                .with_size(size)
                .with_cache()
                .find()
        });
    CACHE.lock().insert(key, found.clone());

    found
}

fn current_theme() -> String {
    let config = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")));

    config
        .and_then(|config| fs::read_to_string(config.join("kdeglobals")).ok())
        .and_then(|globals| {
            let mut in_icons = false;
            globals.lines().find_map(|line| {
                let line = line.trim();
                if line.starts_with('[') {
                    in_icons = line == "[Icons]";
                    return None;
                }
                line.strip_prefix("Theme=")
                    .filter(|_| in_icons)
                    .map(str::to_owned)
            })
        })
        .or_else(freedesktop_icons::default_theme_gtk)
        .unwrap_or_else(|| "breeze-dark".to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rounds_battery_to_theme_steps() {
        let battery = |percent, state| Some(Battery { percent, state });

        assert_eq!(
            battery_name(battery(85, ChargingState::Discharging)),
            "battery-080"
        );
        assert_eq!(
            battery_name(battery(5, ChargingState::Discharging)),
            "battery-000"
        );
        assert_eq!(
            battery_name(battery(44, ChargingState::Charging)),
            "battery-040-charging"
        );
        assert_eq!(
            battery_name(battery(100, ChargingState::Full)),
            "battery-100-charging"
        );
        assert_eq!(battery_name(None), "battery-missing");
    }
}
