use std::{fs, io, path::PathBuf};

use serde::{Deserialize, Serialize};

use crate::{
    error::{Error, Result},
    output::{AudioOutput, LedBrightness, MicLed, OutputState, PlayerLeds, PowerReduction, Rgb},
    trigger::TriggerEffect,
};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Settings {
    pub apply_on_connect: bool,
    pub lightbar: Rgb,
    pub player_leds: PlayerLeds,
    pub led_brightness: LedBrightness,
    pub left_trigger: TriggerEffect,
    pub right_trigger: TriggerEffect,
    pub rumble_reduction: u8,
    pub trigger_reduction: u8,
    pub mic_led: Option<MicLed>,
    pub audio_output: Option<AudioOutput>,
    pub speaker_volume: Option<u8>,
    pub headphone_volume: Option<u8>,
    pub mic_volume: Option<u8>,
    pub notifications: Notifications,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Notifications {
    pub enabled: bool,
    pub low_battery_threshold: u8,
    pub on_full: bool,
    pub on_connect: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            apply_on_connect: true,
            lightbar: Rgb::new(0x00, 0x40, 0xFF),
            player_leds: PlayerLeds::player(1),
            led_brightness: LedBrightness::High,
            left_trigger: TriggerEffect::Off,
            right_trigger: TriggerEffect::Off,
            rumble_reduction: 0,
            trigger_reduction: 0,
            mic_led: None,
            audio_output: None,
            speaker_volume: None,
            headphone_volume: None,
            mic_volume: None,
            notifications: Notifications::default(),
        }
    }
}

impl Default for Notifications {
    fn default() -> Self {
        Self {
            enabled: true,
            low_battery_threshold: 20,
            on_full: true,
            on_connect: true,
        }
    }
}

impl Settings {
    pub fn path() -> Result<PathBuf> {
        Ok(dirs::config_dir()
            .ok_or(Error::NoConfigDir)?
            .join("duet")
            .join("config.toml"))
    }

    pub fn load() -> Result<Self> {
        let path = Self::path()?;

        match fs::read_to_string(&path) {
            Ok(text) => toml::from_str(&text).map_err(|source| Error::ConfigParse { path, source }),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Self::default()),
            Err(source) => Err(Error::ConfigRead { path, source }),
        }
    }

    pub fn save(&self) -> Result<()> {
        let path = Self::path()?;
        let text = self.to_toml()?;

        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|source| Error::ConfigWrite {
                path: parent.to_owned(),
                source,
            })?;
        }
        let temp = path.with_extension("toml.tmp");
        fs::write(&temp, text)
            .and_then(|()| fs::rename(&temp, &path))
            .map_err(|source| Error::ConfigWrite { path, source })
    }

    pub fn to_toml(&self) -> Result<String> {
        toml::to_string_pretty(self).map_err(Error::ConfigSerialize)
    }

    pub fn set(&mut self, key: &str, value: &str) -> Result<()> {
        let unknown = || Error::UnknownSetting(key.to_owned());

        let mut table = toml::Table::try_from(&*self).map_err(Error::ConfigSerialize)?;
        let value = parse_value(value);

        let (parents, leaf) = match key.rsplit_once('.') {
            Some((parents, leaf)) => (Some(parents), leaf),
            None => (None, key),
        };
        let mut target = &mut table;
        for part in parents.into_iter().flat_map(|parents| parents.split('.')) {
            target = target
                .get_mut(part)
                .and_then(toml::Value::as_table_mut)
                .ok_or_else(unknown)?;
        }
        target.insert(leaf.to_owned(), value);

        *self = table.try_into().map_err(|source: toml::de::Error| {
            if source.message().contains("unknown field") {
                unknown()
            } else {
                Error::InvalidSetting {
                    key: key.to_owned(),
                    source,
                }
            }
        })?;

        Ok(())
    }

    pub fn to_output(&self) -> OutputState {
        OutputState {
            rumble: None,
            right_trigger: Some(self.right_trigger),
            left_trigger: Some(self.left_trigger),
            headphone_volume: self.headphone_volume,
            speaker_volume: self.speaker_volume,
            mic_volume: self.mic_volume,
            audio_output: self.audio_output,
            mic_led: self.mic_led,
            mic_muted: None,
            power_reduction: Some(PowerReduction {
                rumble: self.rumble_reduction,
                trigger: self.trigger_reduction,
            }),
            lightbar: Some(self.lightbar),
            player_leds: Some(self.player_leds),
            led_brightness: Some(self.led_brightness),
        }
    }
}

fn parse_value(text: &str) -> toml::Value {
    format!("value = {text}")
        .parse::<toml::Table>()
        .ok()
        .and_then(|mut table| table.remove("value"))
        .unwrap_or_else(|| toml::Value::String(text.to_owned()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_through_toml() {
        let settings = Settings {
            right_trigger: TriggerEffect::Weapon {
                start: 2,
                end: 6,
                strength: 8,
            },
            mic_led: Some(MicLed::Pulse),
            ..Default::default()
        };

        let text = settings.to_toml().unwrap();
        let parsed: Settings = toml::from_str(&text).unwrap();

        assert_eq!(parsed, settings);
    }

    #[test]
    fn sets_nested_and_inline_values() {
        let mut settings = Settings::default();

        settings.set("lightbar", "#ff0000").unwrap();
        settings
            .set("notifications.low_battery_threshold", "15")
            .unwrap();
        settings
            .set(
                "left_trigger",
                "{ mode = \"feedback\", position = 2, strength = 5 }",
            )
            .unwrap();
        settings.set("mic_led", "pulse").unwrap();

        assert_eq!(settings.lightbar, Rgb::new(255, 0, 0));
        assert_eq!(settings.notifications.low_battery_threshold, 15);
        assert_eq!(
            settings.left_trigger,
            TriggerEffect::Feedback {
                position: 2,
                strength: 5
            }
        );
        assert_eq!(settings.mic_led, Some(MicLed::Pulse));
    }

    #[test]
    fn rejects_unknown_and_invalid_settings() {
        let mut settings = Settings::default();

        assert!(matches!(
            settings.set("nope", "1"),
            Err(Error::UnknownSetting(_))
        ));
        assert!(matches!(
            settings.set("lightbar", "not-a-color"),
            Err(Error::InvalidSetting { .. })
        ));
        assert_eq!(settings, Settings::default());
    }

    #[test]
    fn missing_fields_use_defaults() {
        let parsed: Settings = toml::from_str("lightbar = \"#00ff00\"").unwrap();

        assert_eq!(parsed.lightbar, Rgb::new(0, 255, 0));
        assert_eq!(parsed.notifications, Notifications::default());
    }
}
