use std::{collections::VecDeque, sync::Arc, time::Duration};

use duet_core::{
    AudioOutput, Battery, Controller, InputState, LedBrightness, MicLed, OutputState, PlayerLeds,
    PowerReduction, Rgb, Rumble, Settings, TriggerEffect, power,
};
use iced::{
    Point, Size, Subscription, Task, Theme,
    futures::{SinkExt, Stream},
    window,
};

use crate::{
    autostart,
    backend::{Backend, Event},
    theme,
    widgets::HISTORY,
};

const TRAIL_LEN: usize = 40;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    Overview,
    Lighting,
    Triggers,
    Haptics,
    Motion,
    Settings,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Left,
    Right,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Volume {
    Speaker,
    Headphone,
    Microphone,
}

#[derive(Clone, Debug)]
pub enum Message {
    Backend(Event),
    WindowClosed(window::Id),
    Navigate(Page),
    Select(usize),
    Lightbar(Rgb),
    Hex(String),
    HexSubmit,
    TogglePlayerLed(u8),
    PlayerLeds(PlayerLeds),
    Brightness(LedBrightness),
    MicLed(MicLed),
    TriggerMode(Side, &'static str),
    Trigger(Side, TriggerEffect),
    CopyTrigger(Side),
    RumbleMotor(Side, u8),
    RumbleToggle,
    RumbleTimeout(u32),
    RumbleStrength(u8),
    TriggerStrength(u8),
    Volume(Volume, u8),
    AudioOutput(AudioOutput),
    MicMute(bool),
    ApplyOnConnect(bool),
    Notifications(bool),
    NotifyFull(bool),
    NotifyConnect(bool),
    LowBattery(u8),
    Autostart(bool),
    Commit,
    ApplySaved,
    ResetDefaults,
    PowerOff,
    DismissError,
}

pub struct Device {
    pub controller: Arc<Controller>,
    pub input: Option<InputState>,
    pub battery: Option<Battery>,
}

pub struct App {
    pub window: Option<window::Id>,
    pub page: Page,
    pub devices: Vec<Device>,
    pub selected: usize,
    pub settings: Settings,
    pub hex: String,
    pub rumble: Rumble,
    pub rumbling: bool,
    pub rumble_generation: u32,
    pub mic_muted: bool,
    pub gyro: VecDeque<[f32; 3]>,
    pub accel: VecDeque<[f32; 3]>,
    pub trails: [VecDeque<Point>; 2],
    pub error: Option<String>,
    pub autostart: bool,
    pub has_tray: bool,
}

impl App {
    pub fn boot(open_window: bool, has_tray: bool) -> (Self, Task<Message>) {
        let backend = Backend::get();
        let settings = backend.settings();

        let mut app = Self {
            window: None,
            page: Page::Overview,
            devices: Vec::new(),
            selected: 0,
            hex: settings.lightbar.to_string(),
            settings,
            rumble: Rumble {
                left: 160,
                right: 160,
            },
            rumbling: false,
            rumble_generation: 0,
            mic_muted: false,
            gyro: VecDeque::with_capacity(HISTORY),
            accel: VecDeque::with_capacity(HISTORY),
            trails: Default::default(),
            error: None,
            autostart: autostart::is_enabled(),
            has_tray,
        };
        for controller in backend.controllers() {
            app.add_device(controller);
        }

        let task = if open_window {
            app.open_window()
        } else {
            Task::none()
        };
        (app, task)
    }

    pub fn title(&self, _: window::Id) -> String {
        match self.device() {
            Some(device) => format!("duet: {}", device.controller.device().model),
            None => "duet".to_owned(),
        }
    }

    pub fn theme(&self, _: window::Id) -> Theme {
        theme::theme(self.settings.lightbar)
    }

    pub fn device(&self) -> Option<&Device> {
        self.devices.get(self.selected)
    }

    pub fn subscription(&self) -> Subscription<Message> {
        Subscription::batch([
            Subscription::run(backend_events),
            window::close_events().map(Message::WindowClosed),
        ])
    }

    pub fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Backend(event) => return self.on_backend(event),
            Message::WindowClosed(id) => {
                if self.window == Some(id) {
                    self.window = None;
                    Backend::get().set_window_open(false);
                    self.stop_rumble();
                    if !self.has_tray {
                        return iced::exit();
                    }
                }
            }
            Message::Navigate(page) => self.page = page,
            Message::Select(index) => {
                self.selected = index.min(self.devices.len().saturating_sub(1));
                self.clear_history();
            }
            Message::Lightbar(color) => {
                self.hex = color.to_string();
                self.change(
                    OutputState {
                        lightbar: Some(color),
                        ..Default::default()
                    },
                    |settings| settings.lightbar = color,
                );
            }
            Message::Hex(text) => {
                if let Ok(color) = text.parse::<Rgb>() {
                    self.change(
                        OutputState {
                            lightbar: Some(color),
                            ..Default::default()
                        },
                        |settings| settings.lightbar = color,
                    );
                }
                self.hex = text;
            }
            Message::HexSubmit => {
                self.hex = self.settings.lightbar.to_string();
                self.save();
            }
            Message::TogglePlayerLed(index) => {
                let leds = self.settings.player_leds.toggled(index);
                self.set_player_leds(leds);
            }
            Message::PlayerLeds(leds) => self.set_player_leds(leds),
            Message::Brightness(brightness) => {
                self.change(
                    OutputState {
                        led_brightness: Some(brightness),
                        ..Default::default()
                    },
                    |settings| settings.led_brightness = brightness,
                );
                self.save();
            }
            Message::MicLed(led) => {
                self.change(
                    OutputState {
                        mic_led: Some(led),
                        ..Default::default()
                    },
                    |settings| settings.mic_led = Some(led),
                );
                self.save();
            }
            Message::TriggerMode(side, name) => {
                if let Some(effect) = TriggerEffect::preset(name) {
                    self.set_trigger(side, effect);
                    self.save();
                }
            }
            Message::Trigger(side, effect) => self.set_trigger(side, effect),
            Message::CopyTrigger(from) => {
                let (effect, to) = match from {
                    Side::Left => (self.settings.left_trigger, Side::Right),
                    Side::Right => (self.settings.right_trigger, Side::Left),
                };
                self.set_trigger(to, effect);
                self.save();
            }
            Message::RumbleMotor(side, value) => {
                match side {
                    Side::Left => self.rumble.left = value,
                    Side::Right => self.rumble.right = value,
                }
                if self.rumbling {
                    self.send_rumble(self.rumble);
                }
            }
            Message::RumbleToggle => {
                if self.rumbling {
                    self.stop_rumble();
                } else {
                    self.rumbling = true;
                    self.rumble_generation = self.rumble_generation.wrapping_add(1);
                    self.send_rumble(self.rumble);
                    let generation = self.rumble_generation;
                    return Task::perform(tokio::time::sleep(Duration::from_secs(10)), move |()| {
                        Message::RumbleTimeout(generation)
                    });
                }
            }
            Message::RumbleTimeout(generation) => {
                if generation == self.rumble_generation {
                    self.stop_rumble();
                }
            }
            Message::RumbleStrength(level) => {
                self.settings.rumble_reduction = 8 - level;
                self.send_power_reduction();
            }
            Message::TriggerStrength(level) => {
                self.settings.trigger_reduction = 8 - level;
                self.send_power_reduction();
            }
            Message::Volume(target, percent) => {
                let percent = Some(percent);
                let output = match target {
                    Volume::Speaker => OutputState {
                        speaker_volume: percent,
                        ..Default::default()
                    },
                    Volume::Headphone => OutputState {
                        headphone_volume: percent,
                        ..Default::default()
                    },
                    Volume::Microphone => OutputState {
                        mic_volume: percent,
                        ..Default::default()
                    },
                };
                self.change(output, |settings| match target {
                    Volume::Speaker => settings.speaker_volume = percent,
                    Volume::Headphone => settings.headphone_volume = percent,
                    Volume::Microphone => settings.mic_volume = percent,
                });
            }
            Message::AudioOutput(output) => {
                self.change(
                    OutputState {
                        audio_output: Some(output),
                        ..Default::default()
                    },
                    |settings| settings.audio_output = Some(output),
                );
                self.save();
            }
            Message::MicMute(muted) => {
                self.mic_muted = muted;
                Backend::get().apply_all(&OutputState {
                    mic_muted: Some(muted),
                    ..Default::default()
                });
            }
            Message::ApplyOnConnect(enabled) => {
                self.edit_settings(|settings| settings.apply_on_connect = enabled)
            }
            Message::Notifications(enabled) => {
                self.edit_settings(|settings| settings.notifications.enabled = enabled)
            }
            Message::NotifyFull(enabled) => {
                self.edit_settings(|settings| settings.notifications.on_full = enabled)
            }
            Message::NotifyConnect(enabled) => {
                self.edit_settings(|settings| settings.notifications.on_connect = enabled)
            }
            Message::LowBattery(percent) => {
                self.settings.notifications.low_battery_threshold = percent;
                Backend::get().update_settings(self.settings.clone());
            }
            Message::Autostart(enabled) => match autostart::set_enabled(enabled) {
                Ok(()) => self.autostart = enabled,
                Err(error) => self.error = Some(format!("Couldn't change autostart: {error}")),
            },
            Message::Commit => self.save(),
            Message::ApplySaved => match Settings::load() {
                Ok(settings) => {
                    self.replace_settings(settings);
                    Backend::get().apply_all(&self.settings.to_output());
                }
                Err(error) => self.error = Some(error.to_string()),
            },
            Message::ResetDefaults => {
                self.replace_settings(Settings::default());
                Backend::get().apply_all(&self.settings.to_output());
                self.save();
            }
            Message::PowerOff => {
                if let Some(device) = self.device()
                    && let Err(error) = power::power_off(&device.controller)
                {
                    self.error = Some(error.to_string());
                }
            }
            Message::DismissError => self.error = None,
        }

        Task::none()
    }

    fn on_backend(&mut self, event: Event) -> Task<Message> {
        match event {
            Event::Connected(controller) => self.add_device(controller),
            Event::Disconnected(path) => {
                self.devices
                    .retain(|device| device.controller.device().path != path);
                self.selected = self.selected.min(self.devices.len().saturating_sub(1));
                self.rumbling = false;
                self.clear_history();
            }
            Event::Input(path, state) => {
                let selected = self
                    .device()
                    .map(|device| device.controller.device().path.clone());
                if let Some(device) = self
                    .devices
                    .iter_mut()
                    .find(|device| device.controller.device().path == path)
                {
                    device.input = Some(*state);
                    device.battery = state.battery.is_reported().then_some(state.battery);
                }
                if selected.as_ref() == Some(&path) {
                    self.record(&state);
                }
            }
            Event::Battery(path, battery) => {
                if let Some(device) = self
                    .devices
                    .iter_mut()
                    .find(|device| device.controller.device().path == path)
                {
                    device.battery = battery.is_reported().then_some(battery);
                }
            }
            Event::OpenWindow => {
                return match self.window {
                    Some(id) => window::gain_focus(id),
                    None => self.open_window(),
                };
            }
            Event::Quit => {
                self.stop_rumble();
                return iced::exit();
            }
            Event::SettingsChanged => {
                let settings = Backend::get().settings();
                self.replace_settings(settings);
            }
            Event::Failed(error) => self.error = Some(error),
        }

        Task::none()
    }

    fn open_window(&mut self) -> Task<Message> {
        let (id, task) = window::open(window::Settings {
            size: Size::new(1200.0, 860.0),
            min_size: Some(Size::new(980.0, 700.0)),
            exit_on_close_request: true,
            icon: window::icon::from_file_data(
                include_bytes!("../../../assets/icons/duet-256.png"),
                None,
            )
            .ok(),
            platform_specific: window::settings::PlatformSpecific {
                application_id: "duet".to_owned(),
                ..Default::default()
            },
            ..Default::default()
        });
        self.window = Some(id);
        Backend::get().set_window_open(true);

        task.discard()
    }

    fn add_device(&mut self, controller: Arc<Controller>) {
        let path = controller.device().path.clone();
        if self
            .devices
            .iter()
            .any(|device| device.controller.device().path == path)
        {
            return;
        }
        let battery = Backend::get()
            .batteries()
            .into_iter()
            .find(|(other, _)| *other == path)
            .map(|(_, battery)| battery);

        self.devices.push(Device {
            controller,
            input: None,
            battery,
        });
    }

    fn record(&mut self, state: &InputState) {
        let push = |history: &mut VecDeque<[f32; 3]>, sample: [f32; 3]| {
            if history.len() == HISTORY {
                history.pop_front();
            }
            history.push_back(sample);
        };
        push(&mut self.gyro, state.motion.gyro);
        push(&mut self.accel, state.motion.accel);

        for (trail, point) in self.trails.iter_mut().zip(state.touch) {
            if point.active {
                if trail.len() == TRAIL_LEN {
                    trail.pop_front();
                }
                trail.push_back(Point::new(f32::from(point.x), f32::from(point.y)));
            } else {
                trail.clear();
            }
        }
    }

    fn clear_history(&mut self) {
        self.gyro.clear();
        self.accel.clear();
        self.trails.iter_mut().for_each(VecDeque::clear);
    }

    fn change(&mut self, output: OutputState, edit: impl FnOnce(&mut Settings)) {
        edit(&mut self.settings);
        let backend = Backend::get();
        backend.update_settings(self.settings.clone());
        backend.apply_all(&output);
    }

    fn edit_settings(&mut self, edit: impl FnOnce(&mut Settings)) {
        edit(&mut self.settings);
        Backend::get().update_settings(self.settings.clone());
        self.save();
    }

    fn replace_settings(&mut self, settings: Settings) {
        self.hex = settings.lightbar.to_string();
        self.settings = settings;
        Backend::get().update_settings(self.settings.clone());
    }

    fn save(&mut self) {
        if let Err(error) = self.settings.save() {
            self.error = Some(error.to_string());
        }
    }

    fn set_player_leds(&mut self, leds: PlayerLeds) {
        self.change(
            OutputState {
                player_leds: Some(leds),
                ..Default::default()
            },
            |settings| settings.player_leds = leds,
        );
        self.save();
    }

    fn set_trigger(&mut self, side: Side, effect: TriggerEffect) {
        let output = match side {
            Side::Left => OutputState {
                left_trigger: Some(effect),
                ..Default::default()
            },
            Side::Right => OutputState {
                right_trigger: Some(effect),
                ..Default::default()
            },
        };
        self.change(output, |settings| match side {
            Side::Left => settings.left_trigger = effect,
            Side::Right => settings.right_trigger = effect,
        });
    }

    fn send_power_reduction(&mut self) {
        let reduction = PowerReduction {
            rumble: self.settings.rumble_reduction,
            trigger: self.settings.trigger_reduction,
        };
        self.change(
            OutputState {
                power_reduction: Some(reduction),
                ..Default::default()
            },
            |_| {},
        );
    }

    fn send_rumble(&self, rumble: Rumble) {
        Backend::get().apply_all(&OutputState {
            rumble: Some(rumble),
            ..Default::default()
        });
    }

    fn stop_rumble(&mut self) {
        if self.rumbling {
            self.rumbling = false;
            self.send_rumble(Rumble::default());
        }
    }
}

fn backend_events() -> impl Stream<Item = Message> {
    iced::stream::channel(64, async |mut output| {
        let Some(mut receiver) = Backend::get().take_receiver() else {
            return;
        };
        while let Some(event) = receiver.recv().await {
            if output.send(Message::Backend(event)).await.is_err() {
                break;
            }
        }
    })
}
