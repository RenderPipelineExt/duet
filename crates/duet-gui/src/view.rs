use std::ops::RangeInclusive;

use duet_core::{
    AudioOutput, ChargingState, LedBrightness, MicLed, PlayerLeds, Rgb, Settings, Transport,
    TriggerEffect, output::MAX_POWER_REDUCTION,
};
use iced::{
    Alignment, Color, Element, Fill, Font, Length, Theme,
    widget::{
        Column, button, canvas, column, container, image, pick_list, progress_bar, row, scrollable,
        slider, space, svg, text, text_input, toggler,
    },
    window,
};

use crate::{
    app::{App, Message, Page, Side, Volume},
    icons, theme,
    widgets::{ControllerView, MotionGraph, Touchpad, TriggerZones},
};

const PRESETS: [Rgb; 10] = [
    Rgb::new(0x00, 0x40, 0xFF),
    Rgb::new(0x00, 0xB4, 0xFF),
    Rgb::new(0x10, 0xE0, 0x90),
    Rgb::new(0x40, 0xE0, 0x10),
    Rgb::new(0xFF, 0xC0, 0x00),
    Rgb::new(0xFF, 0x60, 0x00),
    Rgb::new(0xFF, 0x10, 0x20),
    Rgb::new(0xFF, 0x20, 0x90),
    Rgb::new(0x90, 0x20, 0xFF),
    Rgb::new(0xFF, 0xFF, 0xFF),
];
const EFFECTS: [(&str, &str, &str); 11] = [
    ("off", "Off", "The trigger moves freely."),
    (
        "feedback",
        "Resistance",
        "Steady resistance from the start zone onwards.",
    ),
    (
        "weapon",
        "Weapon",
        "Builds tension, then breaks like a gun trigger.",
    ),
    (
        "vibration",
        "Vibration",
        "Buzzes once pulled past the start zone.",
    ),
    ("slope", "Ramp", "Resistance that grows over the pull."),
    (
        "bow",
        "Bow",
        "Tension that snaps back like a drawn bowstring.",
    ),
    ("galloping", "Gallop", "Rhythmic double taps, like hooves."),
    (
        "machine",
        "Machine",
        "Alternates between two vibration strengths.",
    ),
    (
        "multi-feedback",
        "Custom resistance",
        "Set the resistance of each zone yourself.",
    ),
    (
        "multi-vibration",
        "Custom vibration",
        "Set the vibration of each zone yourself.",
    ),
    (
        "raw",
        "Raw",
        "A raw 11-byte effect block, set from the command line.",
    ),
];
const ZONE_LABELS: [&str; 10] = [
    "Zone 1", "Zone 2", "Zone 3", "Zone 4", "Zone 5", "Zone 6", "Zone 7", "Zone 8", "Zone 9",
    "Zone 10",
];

struct Param<'a> {
    label: &'static str,
    value: &'a mut u8,
    range: RangeInclusive<u8>,
}

impl App {
    pub fn view(&self, _: window::Id) -> Element<'_, Message> {
        let dualsense = self.is_dualsense();
        let page = match self.page {
            Page::Lighting if dualsense => self.lighting(),
            Page::Triggers if dualsense => self.triggers(),
            Page::Motion if dualsense => self.motion(),
            Page::Lighting | Page::Triggers | Page::Motion | Page::Overview => self.overview(),
            Page::Haptics => self.haptics(),
            Page::Settings => self.settings_page(),
        };

        let mut content = Column::new().spacing(20).padding([28, 32]).max_width(1100);
        if let Some(error) = &self.error {
            content = content.push(
                container(
                    row![
                        text(error.as_str()).width(Fill),
                        button(text("Dismiss").size(13))
                            .style(theme::chip(false))
                            .on_press(Message::DismissError),
                    ]
                    .align_y(Alignment::Center)
                    .spacing(12),
                )
                .style(theme::banner)
                .padding([10, 14]),
            );
        }
        content = content.push(page);

        row![
            self.sidebar(),
            scrollable(container(content).center_x(Fill))
                .width(Fill)
                .height(Fill),
        ]
        .into()
    }

    fn sidebar(&self) -> Element<'_, Message> {
        let nav = |label: &'static str, page: Page| {
            button(text(label).size(15))
                .width(Fill)
                .padding([9, 14])
                .style(theme::nav(self.page == page))
                .on_press(Message::Navigate(page))
        };

        let mut status = Column::new().spacing(4);
        match self.device() {
            Some(device) => {
                let info = device.controller.device();
                status = status.push(
                    text(info.model.to_string())
                        .size(14)
                        .font(theme::FONT_DISPLAY),
                );
                let detail = match device.battery {
                    Some(battery) => format!("{}, {}%", info.transport, battery.percent),
                    None => info.transport.to_string(),
                };
                status = status.push(
                    row![
                        battery_icon(device.battery, 18),
                        text(detail).size(13).color(theme::MIST)
                    ]
                    .spacing(6)
                    .align_y(Alignment::Center),
                );
            }
            None => status = status.push(text("No controller").size(13).color(theme::MIST)),
        }
        if self.devices.len() > 1 {
            let names: Vec<DeviceChoice> = self
                .devices
                .iter()
                .enumerate()
                .map(|(index, device)| DeviceChoice {
                    index,
                    label: format!(
                        "{} ({})",
                        device.controller.device().model,
                        device.controller.mac().unwrap_or("unknown")
                    ),
                })
                .collect();
            let selected = names.get(self.selected).cloned();
            status = status.push(
                pick_list(names, selected, |choice: DeviceChoice| {
                    Message::Select(choice.index)
                })
                .text_size(13)
                .padding([6, 10])
                .style(theme::dropdown)
                .menu_style(theme::dropdown_menu)
                .width(Fill),
            );
        }

        let mut pages = column![
            text("duet").size(30).font(theme::FONT_DISPLAY),
            space().height(18),
            status,
            space().height(22),
            nav("Overview", Page::Overview),
        ]
        .spacing(4);
        pages = if self.is_dualsense() {
            pages.extend([
                nav("Lighting", Page::Lighting).into(),
                nav("Triggers", Page::Triggers).into(),
                nav("Rumble & audio", Page::Haptics).into(),
                nav("Motion & touch", Page::Motion).into(),
            ])
        } else {
            pages.push(nav("Rumble", Page::Haptics))
        };

        container(
            pages
                .push(nav("Settings", Page::Settings))
                .push(space().height(Fill))
                .push(
                    text(format!("v{}", env!("CARGO_PKG_VERSION")))
                        .size(12)
                        .color(theme::MIST),
                )
                .padding([28, 18]),
        )
        .width(220)
        .height(Fill)
        .style(theme::sidebar)
        .into()
    }

    fn is_dualsense(&self) -> bool {
        self.device()
            .is_some_and(|device| device.controller.device().model.is_dualsense())
    }

    fn accent(&self) -> Color {
        theme::accent(self.settings.lightbar)
    }

    fn overview(&self) -> Element<'_, Message> {
        let Some(device) = self.device() else {
            return column![
                heading("Waiting for a controller"),
                container(
                    column![
                        text("Connect your DualSense or 8BitDo controller with a USB cable, its 2.4 GHz adapter, or Bluetooth.")
                            .size(17)
                            .color(theme::TEXT),
                        text("duet picks it up automatically and applies your saved settings.")
                            .size(14)
                            .color(theme::MIST),
                    ]
                    .spacing(8)
                    .align_x(Alignment::Center),
                )
                .style(theme::stage)
                .center(Fill)
                .height(380),
            ]
            .spacing(20)
            .into();
        };

        let info = device.controller.device();
        let battery = device.battery.unwrap_or_default();
        let unreported = device.battery.is_none() && !info.model.is_dualsense();
        let peripherals = device
            .input
            .map(|input| input.peripherals)
            .unwrap_or_default();

        let header = row![
            column![
                heading(info.model.to_string()),
                text(format!(
                    "Connected over {}, {}",
                    info.transport,
                    device.controller.mac().unwrap_or("address unknown")
                ))
                .size(15)
                .color(theme::MIST),
            ]
            .spacing(4)
            .width(Fill),
            pill(if unreported {
                row![
                    battery_icon(None, 20),
                    text("Battery not reported").size(14).color(theme::MIST),
                ]
                .spacing(8)
                .align_y(Alignment::Center)
            } else {
                row![
                    battery_icon(device.battery, 20),
                    text(format!("{}%", battery.percent)).size(15),
                    text(battery.state.label()).size(14).color(theme::MIST),
                ]
                .spacing(8)
                .align_y(Alignment::Center)
            }),
        ]
        .align_y(Alignment::Center)
        .spacing(16);

        let stage = container(
            canvas(ControllerView {
                input: device.input.as_ref(),
                lightbar: theme::lightbar_color(self.settings.lightbar),
                player_leds: self.settings.player_leds,
                mic_led: self.settings.mic_led,
                accent: self.accent(),
                edge: info.model == duet_core::Model::DualSenseEdge,
                gamepad: !info.model.is_dualsense(),
            })
            .width(Fill)
            .height(380),
        )
        .style(theme::stage)
        .padding([16, 24]);

        let battery_color = match battery.percent {
            0..=20 if battery.state == ChargingState::Discharging => theme::DANGER,
            _ => self.accent(),
        };
        let battery_panel = if unreported {
            panel(
                "Battery",
                column![
                    battery_icon(None, 32),
                    text("This controller doesn't report its battery in this mode.").size(14),
                    text("Controllers with a Switch mode report it there.")
                        .size(14)
                        .color(theme::MIST),
                ]
                .spacing(12),
            )
        } else {
            panel(
                "Battery",
                column![
                    row![
                        text(battery.percent.to_string())
                            .size(40)
                            .font(theme::FONT_DISPLAY),
                        text("%").size(18).color(theme::MIST),
                        space().width(Fill),
                        battery_icon(device.battery, 32),
                    ]
                    .align_y(Alignment::Center)
                    .spacing(4),
                    progress_bar(0.0..=100.0, f32::from(battery.percent))
                        .girth(6)
                        .style(move |_: &Theme| progress_bar::Style {
                            background: theme::TRACK.into(),
                            bar: battery_color.into(),
                            border: iced::Border::default().rounded(3),
                        }),
                    text(battery.state.label()).size(14).color(theme::MIST),
                ]
                .spacing(12),
            )
        };

        let plugged = |value: bool| {
            if value {
                "Plugged in"
            } else {
                "Not plugged in"
            }
        };
        let mut connection = column![
            fact("Link", info.transport.to_string()),
            fact("Device", info.path.display().to_string()),
        ]
        .spacing(8);
        if info.model.is_dualsense() {
            connection = connection
                .push(fact("Headset", plugged(peripherals.headphones).to_owned()))
                .push(fact(
                    "Microphone",
                    plugged(peripherals.microphone).to_owned(),
                ));
        }
        let connection_panel = panel("Connection", connection);

        let firmware_panel = match info.mode {
            Some(mode) => panel(
                "Controller",
                column![
                    fact("Name", info.name.clone()),
                    fact("Mode", mode.to_string()),
                    fact(
                        "Rumble",
                        if device.controller.can_rumble() {
                            "Supported"
                        } else {
                            "Not in this mode"
                        }
                        .to_owned()
                    ),
                ]
                .spacing(8),
            ),
            None => panel(
                "Firmware",
                match device.controller.firmware() {
                    Some(firmware) => column![
                        fact("Version", format!("{:#010x}", firmware.firmware_version)),
                        fact("Update", format!("{:#06x}", firmware.update_version)),
                        fact("Hardware", format!("{:#010x}", firmware.hardware_version)),
                        fact("Built", firmware.build_date.clone()),
                    ]
                    .spacing(8),
                    None => column![text("Not reported by this controller").color(theme::MIST)],
                },
            ),
        };

        column![
            header,
            stage,
            row![battery_panel, connection_panel, firmware_panel].spacing(16),
        ]
        .spacing(20)
        .into()
    }

    fn lighting(&self) -> Element<'_, Message> {
        let color = self.settings.lightbar;
        let swatches = row(PRESETS.into_iter().map(|preset| {
            button(space().width(30).height(30))
                .padding(0)
                .style(theme::swatch(
                    theme::lightbar_color(preset),
                    preset == color,
                ))
                .on_press(Message::Lightbar(preset))
                .into()
        }))
        .spacing(10);

        let channel = |label: &'static str, value: u8, set: fn(Rgb, u8) -> Rgb| {
            row![
                text(label).size(14).width(56),
                slider(0..=255u8, value, move |value| Message::Lightbar(set(
                    color, value
                )))
                .on_release(Message::Commit)
                .width(Fill),
                text(format!("{value:3}"))
                    .size(14)
                    .width(36)
                    .font(Font::MONOSPACE),
            ]
            .spacing(12)
            .align_y(Alignment::Center)
        };

        let preview =
            container(space().width(Fill).height(56)).style(move |_: &Theme| container::Style {
                background: Some(theme::lightbar_color(color).into()),
                border: iced::Border::default().rounded(12),
                ..Default::default()
            });

        let lightbar = panel(
            "Lightbar",
            column![
                preview,
                swatches,
                channel("Red", color.r, |color, r| Rgb { r, ..color }),
                channel("Green", color.g, |color, g| Rgb { g, ..color }),
                channel("Blue", color.b, |color, b| Rgb { b, ..color }),
                row![
                    text("Hex").size(14).width(56),
                    text_input("#0040ff", &self.hex)
                        .on_input(Message::Hex)
                        .on_submit(Message::HexSubmit)
                        .style(theme::field)
                        .padding([7, 12])
                        .width(140),
                    button(text("Turn off").size(14))
                        .style(theme::chip(color == Rgb::OFF))
                        .on_press(Message::Lightbar(Rgb::OFF)),
                ]
                .spacing(12)
                .align_y(Alignment::Center),
            ]
            .spacing(16),
        );

        let leds = self.settings.player_leds;
        let led_toggles = row((0..5u8).map(|index| {
            button(space().width(18).height(18))
                .padding(0)
                .style(theme::swatch(
                    if leds.is_lit(index) {
                        Color::WHITE
                    } else {
                        theme::RAISED
                    },
                    false,
                ))
                .on_press(Message::TogglePlayerLed(index))
                .into()
        }))
        .spacing(12);
        let patterns = row((0..=5u8).map(|player| {
            let pattern = PlayerLeds::player(player);
            let label = if player == 0 {
                "Off".to_owned()
            } else {
                player.to_string()
            };
            button(text(label).size(13))
                .style(theme::chip(pattern == leds))
                .on_press(Message::PlayerLeds(pattern))
                .into()
        }))
        .spacing(8);
        let brightness = row([
            ("High", LedBrightness::High),
            ("Medium", LedBrightness::Medium),
            ("Low", LedBrightness::Low),
        ]
        .into_iter()
        .map(|(label, value)| {
            button(text(label).size(13))
                .style(theme::chip(self.settings.led_brightness == value))
                .on_press(Message::Brightness(value))
                .into()
        }))
        .spacing(8);

        let player = panel(
            "Player lights",
            column![
                led_toggles,
                row![text("Pattern").size(14).width(90), patterns].align_y(Alignment::Center),
                row![text("Brightness").size(14).width(90), brightness].align_y(Alignment::Center),
            ]
            .spacing(16),
        );

        let mic = panel(
            "Mute button light",
            row([
                ("Off", MicLed::Off),
                ("On", MicLed::On),
                ("Pulse", MicLed::Pulse),
            ]
            .into_iter()
            .map(|(label, value)| {
                button(text(label).size(13))
                    .style(theme::chip(self.settings.mic_led == Some(value)))
                    .on_press(Message::MicLed(value))
                    .into()
            }))
            .spacing(8),
        );

        column![heading("Lighting"), lightbar, row![player, mic].spacing(16)]
            .spacing(20)
            .into()
    }

    fn triggers(&self) -> Element<'_, Message> {
        let input = self.device().and_then(|device| device.input);

        let editor = |side: Side| {
            let (effect, pressure, title) = match side {
                Side::Left => (
                    self.settings.left_trigger,
                    input.map_or(0, |input| input.l2),
                    "L2",
                ),
                Side::Right => (
                    self.settings.right_trigger,
                    input.map_or(0, |input| input.r2),
                    "R2",
                ),
            };

            let description = EFFECTS
                .iter()
                .find(|(name, _, _)| *name == effect.name())
                .map_or("", |(_, _, description)| *description);
            let modes = row(EFFECTS
                .iter()
                .filter(|(name, _, _)| *name != "raw" || effect.name() == "raw")
                .map(|&(name, label, _)| {
                    button(text(label).size(13))
                        .padding([6, 12])
                        .style(theme::chip(effect.name() == name))
                        .on_press(Message::TriggerMode(side, name))
                        .into()
                }))
            .spacing(8)
            .wrap()
            .vertical_spacing(8);

            let mut body = Column::new().spacing(14);
            body = body.push(modes);
            body = body.push(text(description).size(14).color(theme::MIST));
            body = body.push(
                canvas(TriggerZones {
                    levels: preview_levels(&effect),
                    pressed: f32::from(pressure) / 255.0,
                    accent: self.accent(),
                })
                .width(Fill)
                .height(70),
            );

            let mut probe = effect;
            let params = params(&mut probe);
            if let TriggerEffect::Raw { bytes } = effect {
                body = body.push(
                    text(
                        bytes
                            .iter()
                            .map(|byte| format!("{byte:02x}"))
                            .collect::<Vec<_>>()
                            .join(" "),
                    )
                    .size(14)
                    .font(Font::MONOSPACE)
                    .color(theme::MIST),
                );
            }
            for (index, param) in params.into_iter().enumerate() {
                let current = *param.value;
                body = body.push(
                    row![
                        text(param.label).size(14).width(110),
                        slider(param.range, current, move |value| {
                            let mut next = effect;
                            if let Some(param) = self::params(&mut next).into_iter().nth(index) {
                                *param.value = value;
                            }
                            Message::Trigger(side, next)
                        })
                        .on_release(Message::Commit)
                        .width(Fill),
                        text(current.to_string())
                            .size(14)
                            .width(32)
                            .font(Font::MONOSPACE),
                    ]
                    .spacing(12)
                    .align_y(Alignment::Center),
                );
            }

            let other = match side {
                Side::Left => "R2",
                Side::Right => "L2",
            };
            body = body.push(
                button(text(format!("Copy to {other}")).size(13))
                    .padding([6, 14])
                    .style(theme::chip(false))
                    .on_press(Message::CopyTrigger(side)),
            );

            panel(title, body)
        };

        column![
            heading("Adaptive triggers"),
            text("Pull a trigger to feel the effect. The line on each chart follows how far it is pressed.")
                .size(15)
                .color(theme::MIST),
            row![editor(Side::Left), editor(Side::Right)].spacing(16),
        ]
        .spacing(20)
        .into()
    }

    fn haptics(&self) -> Element<'_, Message> {
        let level_slider = |label: &'static str, reduction: u8, message: fn(u8) -> Message| {
            let level = MAX_POWER_REDUCTION + 1 - reduction.min(MAX_POWER_REDUCTION);
            row![
                text(label).size(14).width(150),
                slider(1..=8u8, level, message)
                    .on_release(Message::Commit)
                    .width(Fill),
                text(format!("{}%", u32::from(level) * 125 / 10))
                    .size(14)
                    .width(48),
            ]
            .spacing(12)
            .align_y(Alignment::Center)
        };
        let motor = |label: &'static str, side: Side, value: u8| {
            row![
                text(label).size(14).width(150),
                slider(0..=255u8, value, move |value| Message::RumbleMotor(
                    side, value
                ))
                .width(Fill),
                text(value.to_string())
                    .size(14)
                    .width(48)
                    .font(Font::MONOSPACE),
            ]
            .spacing(12)
            .align_y(Alignment::Center)
        };

        let rumble = panel(
            "Rumble",
            column![
                motor("Strong motor (left)", Side::Left, self.rumble.left),
                motor("Light motor (right)", Side::Right, self.rumble.right),
                row![
                    button(
                        text(if self.rumbling {
                            "Stop rumble"
                        } else {
                            "Start rumble"
                        })
                        .size(14)
                    )
                    .style(theme::chip(self.rumbling))
                    .padding([8, 16])
                    .on_press_maybe(
                        self.device()
                            .filter(|device| device.controller.can_rumble())
                            .map(|_| Message::RumbleToggle),
                    ),
                    text("Stops by itself after 10 seconds.")
                        .size(13)
                        .color(theme::MIST),
                ]
                .spacing(12)
                .align_y(Alignment::Center),
            ]
            .spacing(14),
        );

        let strength = panel(
            "Strength",
            column![
                level_slider(
                    "Rumble strength",
                    self.settings.rumble_reduction,
                    Message::RumbleStrength
                ),
                level_slider(
                    "Trigger strength",
                    self.settings.trigger_reduction,
                    Message::TriggerStrength
                ),
            ]
            .spacing(14),
        );

        let volume = |label: &'static str, target: Volume, value: Option<u8>| {
            let value = value.unwrap_or(70);
            row![
                text(label).size(14).width(150),
                slider(0..=100u8, value, move |value| Message::Volume(
                    target, value
                ))
                .on_release(Message::Commit)
                .width(Fill),
                text(format!("{value}%")).size(14).width(48),
            ]
            .spacing(12)
            .align_y(Alignment::Center)
        };
        let outputs = row([
            ("Headphone jack", AudioOutput::Headphones),
            ("Speaker", AudioOutput::Speaker),
        ]
        .into_iter()
        .map(|(label, output)| {
            button(text(label).size(13))
                .style(theme::chip(self.settings.audio_output == Some(output)))
                .on_press(Message::AudioOutput(output))
                .into()
        }))
        .spacing(8);

        let audio = panel(
            "Audio",
            column![
                row![text("Play sound through").size(14).width(150), outputs]
                    .align_y(Alignment::Center),
                volume(
                    "Speaker volume",
                    Volume::Speaker,
                    self.settings.speaker_volume
                ),
                volume(
                    "Headphone volume",
                    Volume::Headphone,
                    self.settings.headphone_volume
                ),
                volume(
                    "Microphone volume",
                    Volume::Microphone,
                    self.settings.mic_volume
                ),
                toggler(self.mic_muted)
                    .label("Mute the built-in microphone")
                    .on_toggle(Message::MicMute),
            ]
            .spacing(14),
        );

        if !self.is_dualsense() {
            return column![heading("Rumble"), rumble].spacing(20).into();
        }

        column![heading("Rumble & audio"), rumble, strength, audio]
            .spacing(20)
            .into()
    }

    fn motion(&self) -> Element<'_, Message> {
        let input = self
            .device()
            .and_then(|device| device.input)
            .unwrap_or_default();

        let legend = |values: [f32; 3], unit: &'static str, precision: usize| {
            row(["X", "Y", "Z"]
                .into_iter()
                .zip(theme::AXIS)
                .zip(values)
                .map(|((axis, color), value)| {
                    text(format!("{axis} {value:+.precision$}"))
                        .size(14)
                        .color(color)
                        .font(Font::MONOSPACE)
                        .width(Fill)
                        .into()
                })
                .chain(std::iter::once(
                    text(unit).size(14).color(theme::MIST).into(),
                )))
            .spacing(12)
        };

        let gyro = panel(
            "Gyroscope",
            column![
                legend(input.motion.gyro, "°/s", 1),
                canvas(MotionGraph {
                    samples: &self.gyro,
                    range: 500.0,
                    unit: "°/s",
                })
                .width(Fill)
                .height(150),
            ]
            .spacing(10),
        );
        let accel = panel(
            "Accelerometer",
            column![
                legend(input.motion.accel, "g", 2),
                canvas(MotionGraph {
                    samples: &self.accel,
                    range: 2.0,
                    unit: "g",
                })
                .width(Fill)
                .height(150),
            ]
            .spacing(10),
        );
        let touchpad = panel(
            "Touchpad",
            canvas(Touchpad {
                input: self.device().and_then(|device| device.input.as_ref()),
                trails: &self.trails,
                accent: self.accent(),
            })
            .width(Fill)
            .height(300),
        );

        column![
            heading("Motion & touch"),
            row![gyro, accel].spacing(16),
            touchpad
        ]
        .spacing(20)
        .into()
    }

    fn settings_page(&self) -> Element<'_, Message> {
        let settings: &Settings = &self.settings;
        let notifications = &settings.notifications;

        let behaviour = panel(
            "Startup",
            column![
                toggler(settings.apply_on_connect)
                    .label("Apply my settings whenever a controller connects")
                    .on_toggle(Message::ApplyOnConnect),
                toggler(self.autostart)
                    .label("Start duet in the tray when I log in")
                    .on_toggle(Message::Autostart),
            ]
            .spacing(14),
        );

        let alerts = panel(
            "Notifications",
            column![
                toggler(notifications.enabled)
                    .label("Show notifications")
                    .on_toggle(Message::Notifications),
                toggler(notifications.on_full)
                    .label("When the battery is fully charged")
                    .on_toggle_maybe(notifications.enabled.then_some(Message::NotifyFull)),
                toggler(notifications.on_connect)
                    .label("When a controller connects or disconnects")
                    .on_toggle_maybe(notifications.enabled.then_some(Message::NotifyConnect)),
                row![
                    text("Warn when battery drops to").size(14).width(210),
                    slider(
                        5..=50u8,
                        notifications.low_battery_threshold,
                        Message::LowBattery
                    )
                    .step(5u8)
                    .on_release(Message::Commit)
                    .width(Fill),
                    text(format!("{}%", notifications.low_battery_threshold))
                        .size(14)
                        .width(48),
                ]
                .spacing(12)
                .align_y(Alignment::Center),
            ]
            .spacing(14),
        );

        let is_bluetooth = self
            .device()
            .is_some_and(|device| device.controller.transport() == Transport::Bluetooth);
        let actions = panel(
            "Controller",
            column![
                row![
                    button(text("Apply saved settings").size(14))
                        .style(theme::chip(false))
                        .padding([8, 16])
                        .on_press(Message::ApplySaved),
                    button(text("Reset to defaults").size(14))
                        .style(theme::chip(false))
                        .padding([8, 16])
                        .on_press(Message::ResetDefaults),
                    button(text("Turn off controller").size(14))
                        .style(theme::chip(false))
                        .padding([8, 16])
                        .on_press_maybe(is_bluetooth.then_some(Message::PowerOff)),
                ]
                .spacing(10),
                text(if is_bluetooth {
                    "Turning off disconnects the controller from Bluetooth."
                } else {
                    "Turning off works over Bluetooth. Over USB the controller stays on while plugged in."
                })
                .size(13)
                .color(theme::MIST),
                text(format!(
                    "Settings file: {}",
                    Settings::path().map_or_else(|error| error.to_string(), |path| path.display().to_string())
                ))
                .size(13)
                .color(theme::MIST),
            ]
            .spacing(12),
        );

        column![heading("Settings"), behaviour, alerts, actions]
            .spacing(20)
            .into()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct DeviceChoice {
    index: usize,
    label: String,
}

impl std::fmt::Display for DeviceChoice {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.label)
    }
}

fn battery_icon<'a>(battery: Option<duet_core::Battery>, size: u16) -> Element<'a, Message> {
    match icons::lookup(&icons::battery_name(battery), 24) {
        Some(path) if path.extension().is_some_and(|extension| extension == "svg") => svg(path)
            .width(f32::from(size))
            .height(f32::from(size))
            .into(),
        Some(path) => image(path)
            .width(f32::from(size))
            .height(f32::from(size))
            .into(),
        None => space().width(0).into(),
    }
}

fn heading<'a>(label: impl text::IntoFragment<'a>) -> Element<'a, Message> {
    text(label).size(30).font(theme::FONT_DISPLAY).into()
}

fn panel<'a>(title: &'a str, body: impl Into<Element<'a, Message>>) -> Element<'a, Message> {
    container(
        column![text(title).size(16).font(theme::FONT_DISPLAY), body.into()]
            .spacing(14)
            .width(Fill),
    )
    .style(theme::panel)
    .padding(20)
    .width(Length::Fill)
    .into()
}

fn pill<'a>(content: impl Into<Element<'a, Message>>) -> Element<'a, Message> {
    container(content)
        .padding([8, 14])
        .style(|_: &Theme| container::Style {
            background: Some(theme::RAISED.into()),
            border: iced::Border {
                color: theme::HAIRLINE,
                width: 1.0,
                radius: 999.0.into(),
            },
            ..Default::default()
        })
        .into()
}

fn fact<'a>(label: &'a str, value: String) -> Element<'a, Message> {
    row![
        text(label).size(14).color(theme::MIST).width(96),
        text(value).size(14),
    ]
    .spacing(8)
    .into()
}

fn params(effect: &mut TriggerEffect) -> Vec<Param<'_>> {
    let param = |label, value, range| Param {
        label,
        value,
        range,
    };

    match effect {
        TriggerEffect::Off | TriggerEffect::Raw { .. } => Vec::new(),
        TriggerEffect::Feedback { position, strength } => {
            vec![
                param("Start zone", position, 0..=9),
                param("Strength", strength, 1..=8),
            ]
        }
        TriggerEffect::Weapon {
            start,
            end,
            strength,
        } => vec![
            param("Start zone", start, 2..=7),
            param("End zone", end, 3..=8),
            param("Strength", strength, 1..=8),
        ],
        TriggerEffect::Vibration {
            position,
            amplitude,
            frequency,
        } => vec![
            param("Start zone", position, 0..=9),
            param("Amplitude", amplitude, 1..=8),
            param("Frequency", frequency, 1..=255),
        ],
        TriggerEffect::Slope {
            start,
            end,
            start_strength,
            end_strength,
        } => vec![
            param("Start zone", start, 0..=8),
            param("End zone", end, 1..=9),
            param("Start strength", start_strength, 1..=8),
            param("End strength", end_strength, 1..=8),
        ],
        TriggerEffect::Bow {
            start,
            end,
            strength,
            snap_force,
        } => vec![
            param("Start zone", start, 0..=8),
            param("End zone", end, 1..=8),
            param("Strength", strength, 1..=8),
            param("Snap force", snap_force, 1..=8),
        ],
        TriggerEffect::Galloping {
            start,
            end,
            first_foot,
            second_foot,
            frequency,
        } => vec![
            param("Start zone", start, 0..=8),
            param("End zone", end, 1..=9),
            param("First foot", first_foot, 0..=6),
            param("Second foot", second_foot, 1..=7),
            param("Frequency", frequency, 1..=255),
        ],
        TriggerEffect::Machine {
            start,
            end,
            amplitude_a,
            amplitude_b,
            frequency,
            period,
        } => vec![
            param("Start zone", start, 0..=8),
            param("End zone", end, 1..=9),
            param("Amplitude A", amplitude_a, 0..=7),
            param("Amplitude B", amplitude_b, 0..=7),
            param("Frequency", frequency, 1..=255),
            param("Period", period, 0..=255),
        ],
        TriggerEffect::MultiFeedback { strengths } => strengths
            .iter_mut()
            .zip(ZONE_LABELS)
            .map(|(value, label)| param(label, value, 0..=8))
            .collect(),
        TriggerEffect::MultiVibration {
            frequency,
            amplitudes,
        } => std::iter::once(param("Frequency", frequency, 1..=255))
            .chain(
                amplitudes
                    .iter_mut()
                    .zip(ZONE_LABELS)
                    .map(|(value, label)| param(label, value, 0..=8)),
            )
            .collect(),
    }
}

fn preview_levels(effect: &TriggerEffect) -> [f32; 10] {
    let span = |start: u8, end: u8, level: f32| {
        std::array::from_fn(|zone| {
            let zone = zone as u8;
            if (start..=end).contains(&zone) {
                level
            } else {
                0.0
            }
        })
    };

    match *effect {
        TriggerEffect::Off | TriggerEffect::Raw { .. } => [0.0; 10],
        TriggerEffect::Feedback { position, strength } => {
            span(position, 9, f32::from(strength) / 8.0)
        }
        TriggerEffect::Weapon {
            start,
            end,
            strength,
        } => span(start, end, f32::from(strength) / 8.0),
        TriggerEffect::Vibration {
            position,
            amplitude,
            ..
        } => span(position, 9, f32::from(amplitude) / 8.0),
        TriggerEffect::Slope {
            start,
            end,
            start_strength,
            end_strength,
        } => std::array::from_fn(|zone| {
            let zone = zone as u8;
            if zone < start {
                return 0.0;
            }
            let t = if zone >= end {
                1.0
            } else {
                f32::from(zone - start) / f32::from(end.saturating_sub(start).max(1))
            };
            (f32::from(start_strength) + (f32::from(end_strength) - f32::from(start_strength)) * t)
                / 8.0
        }),
        TriggerEffect::Bow {
            start,
            end,
            strength,
            ..
        } => span(start, end, f32::from(strength) / 8.0),
        TriggerEffect::Galloping { start, end, .. } => span(start, end, 0.5),
        TriggerEffect::Machine {
            start,
            end,
            amplitude_a,
            amplitude_b,
            ..
        } => span(
            start,
            end,
            f32::from(amplitude_a.max(amplitude_b) + 1) / 8.0,
        ),
        TriggerEffect::MultiFeedback { strengths } => strengths.map(|level| f32::from(level) / 8.0),
        TriggerEffect::MultiVibration { amplitudes, .. } => {
            amplitudes.map(|level| f32::from(level) / 8.0)
        }
    }
}
