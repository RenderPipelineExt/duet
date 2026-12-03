use std::{path::PathBuf, sync::Arc};

use duet_core::{Battery, Controller, OutputState, Rgb, Transport, power};
use ksni::{
    MenuItem, ToolTip, Tray,
    blocking::{Handle, TrayMethods},
    menu::{StandardItem, SubMenu},
};

use crate::{
    backend::{Backend, Event},
    icons,
};

const PRESETS: [(&str, Rgb); 8] = [
    ("Blue", Rgb::new(0x00, 0x40, 0xFF)),
    ("Red", Rgb::new(0xFF, 0x10, 0x20)),
    ("Green", Rgb::new(0x10, 0xE0, 0x40)),
    ("Purple", Rgb::new(0x90, 0x20, 0xFF)),
    ("Pink", Rgb::new(0xFF, 0x20, 0x90)),
    ("Orange", Rgb::new(0xFF, 0x60, 0x00)),
    ("White", Rgb::new(0xFF, 0xFF, 0xFF)),
    ("Off", Rgb::OFF),
];

pub struct TrayHandle(Handle<DuetTray>);

#[derive(Clone)]
struct Entry {
    controller: Arc<Controller>,
    battery: Option<Battery>,
}

#[derive(Default)]
pub struct DuetTray {
    entries: Vec<Entry>,
}

impl TrayHandle {
    pub fn spawn() -> Option<Self> {
        DuetTray::default().spawn().ok().map(Self)
    }

    pub fn refresh(&self, controllers: Vec<Arc<Controller>>, batteries: Vec<(PathBuf, Battery)>) {
        let entries = controllers
            .into_iter()
            .map(|controller| {
                let battery = batteries
                    .iter()
                    .find(|(path, _)| *path == controller.device().path)
                    .map(|(_, battery)| *battery);
                Entry {
                    controller,
                    battery,
                }
            })
            .collect();
        self.0.update(|tray| tray.entries = entries);
    }
}

impl Entry {
    fn summary(&self) -> String {
        let device = self.controller.device();
        match self.battery {
            Some(battery) => format!(
                "{} ({}): {}%, {}",
                device.model,
                device.transport,
                battery.percent,
                battery.state.label().to_lowercase()
            ),
            None => format!("{} ({})", device.model, device.transport),
        }
    }
}

impl Tray for DuetTray {
    fn id(&self) -> String {
        "duet".into()
    }

    fn title(&self) -> String {
        "duet".into()
    }

    fn icon_name(&self) -> String {
        match self.entries.first() {
            Some(entry) => icons::battery_name(entry.battery),
            None => "input-gaming".to_owned(),
        }
    }

    fn tool_tip(&self) -> ToolTip {
        let description = if self.entries.is_empty() {
            "No controller connected".to_owned()
        } else {
            self.entries
                .iter()
                .map(Entry::summary)
                .collect::<Vec<_>>()
                .join("\n")
        };

        ToolTip {
            title: "duet".into(),
            description,
            ..Default::default()
        }
    }

    fn activate(&mut self, _x: i32, _y: i32) {
        Backend::get().send(Event::OpenWindow);
    }

    fn menu(&self) -> Vec<MenuItem<Self>> {
        let mut items: Vec<MenuItem<Self>> = Vec::new();

        if self.entries.is_empty() {
            items.push(disabled("No controller connected"));
        }
        for entry in &self.entries {
            items.push(disabled(&entry.summary()));
        }
        items.push(MenuItem::Separator);
        items.push(
            StandardItem {
                label: "Open duet".into(),
                icon_name: "input-gaming".into(),
                activate: Box::new(|_| Backend::get().send(Event::OpenWindow)),
                ..Default::default()
            }
            .into(),
        );
        items.push(
            SubMenu {
                label: "Lightbar".into(),
                icon_name: "color-management".into(),
                enabled: !self.entries.is_empty(),
                submenu: PRESETS
                    .into_iter()
                    .map(|(name, color)| {
                        StandardItem {
                            label: name.into(),
                            activate: Box::new(move |_| set_lightbar(color)),
                            ..Default::default()
                        }
                        .into()
                    })
                    .collect(),
                ..Default::default()
            }
            .into(),
        );
        for entry in &self.entries {
            if entry.controller.transport() != Transport::Bluetooth {
                continue;
            }
            let controller = entry.controller.clone();
            items.push(
                StandardItem {
                    label: format!("Turn off {}", entry.controller.device().model),
                    icon_name: "system-shutdown".into(),
                    activate: Box::new(move |_| {
                        if let Err(error) = power::power_off(&controller) {
                            Backend::get().send(Event::Failed(error.to_string()));
                        }
                    }),
                    ..Default::default()
                }
                .into(),
            );
        }
        items.push(MenuItem::Separator);
        items.push(
            StandardItem {
                label: "Quit".into(),
                icon_name: "application-exit".into(),
                activate: Box::new(|_| Backend::get().send(Event::Quit)),
                ..Default::default()
            }
            .into(),
        );

        items
    }
}

fn disabled(label: &str) -> MenuItem<DuetTray> {
    StandardItem {
        label: label.replace('_', "__"),
        enabled: false,
        ..Default::default()
    }
    .into()
}

fn set_lightbar(color: Rgb) {
    let backend = Backend::get();

    backend.apply_all(&OutputState {
        lightbar: Some(color),
        ..Default::default()
    });

    let mut settings = backend.settings();
    settings.lightbar = color;
    if let Err(error) = settings.save() {
        backend.send(Event::Failed(error.to_string()));
    }
    backend.update_settings(settings);
    backend.send(Event::SettingsChanged);
}
