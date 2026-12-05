use std::{
    path::PathBuf,
    sync::{
        Arc, OnceLock,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::{Duration, Instant},
};

use duet_core::{Battery, ChargingState, Controller, InputState, OutputState, Settings, device};
use parking_lot::Mutex;
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};

use crate::{notify, tray::TrayHandle};

static BACKEND: OnceLock<Backend> = OnceLock::new();

#[derive(Clone, Debug)]
pub enum Event {
    Connected(Arc<Controller>),
    Disconnected(PathBuf),
    Input(PathBuf, Box<InputState>),
    Battery(PathBuf, Battery),
    OpenWindow,
    Quit,
    SettingsChanged,
    Failed(String),
}

pub struct Backend {
    controllers: Mutex<Vec<Arc<Controller>>>,
    batteries: Mutex<Vec<(PathBuf, Battery)>>,
    settings: Mutex<Settings>,
    window_open: AtomicBool,
    sender: UnboundedSender<Event>,
    receiver: Mutex<Option<UnboundedReceiver<Event>>>,
    tray: Mutex<Option<TrayHandle>>,
}

impl Backend {
    pub fn init(settings: Settings) -> &'static Self {
        let (sender, receiver) = unbounded_channel();

        let backend = BACKEND.get_or_init(|| Self {
            controllers: Mutex::default(),
            batteries: Mutex::default(),
            settings: Mutex::new(settings),
            window_open: AtomicBool::new(false),
            sender,
            receiver: Mutex::new(Some(receiver)),
            tray: Mutex::default(),
        });

        thread::Builder::new()
            .name("duet-watcher".into())
            .spawn(|| Self::get().watch_devices())
            .expect("spawning the device watcher thread");

        backend
    }

    pub fn get() -> &'static Self {
        BACKEND.get().expect("backend is initialized in main")
    }

    pub fn take_receiver(&self) -> Option<UnboundedReceiver<Event>> {
        self.receiver.lock().take()
    }

    pub fn send(&self, event: Event) {
        let _ = self.sender.send(event);
    }

    pub fn set_tray(&self, tray: TrayHandle) {
        *self.tray.lock() = Some(tray);
    }

    pub fn set_window_open(&self, open: bool) {
        self.window_open.store(open, Ordering::Relaxed);
    }

    pub fn settings(&self) -> Settings {
        self.settings.lock().clone()
    }

    pub fn update_settings(&self, settings: Settings) {
        *self.settings.lock() = settings;
    }

    pub fn controllers(&self) -> Vec<Arc<Controller>> {
        self.controllers.lock().clone()
    }

    pub fn batteries(&self) -> Vec<(PathBuf, Battery)> {
        self.batteries.lock().clone()
    }

    pub fn apply_all(&self, changes: &OutputState) {
        for controller in self.controllers() {
            if let Err(error) = controller.apply(changes) {
                self.send(Event::Failed(error.to_string()));
            }
        }
    }

    fn refresh_tray(&self) {
        if let Some(tray) = self.tray.lock().as_ref() {
            tray.refresh(self.controllers(), self.batteries());
        }
    }

    fn watch_devices(&'static self) {
        loop {
            let known: Vec<PathBuf> = self
                .controllers
                .lock()
                .iter()
                .map(|controller| controller.device().path.clone())
                .collect();

            for info in device::enumerate().unwrap_or_default() {
                if known.contains(&info.path) {
                    continue;
                }
                match Controller::open(info) {
                    Ok(controller) => self.attach(Arc::new(controller)),
                    Err(error) => self.send(Event::Failed(error.to_string())),
                }
            }

            thread::sleep(Duration::from_secs(1));
        }
    }

    fn attach(&'static self, controller: Arc<Controller>) {
        let settings = self.settings();

        if settings.apply_on_connect
            && let Err(error) = controller.apply(&settings.to_output())
        {
            self.send(Event::Failed(error.to_string()));
        }
        if settings.notifications.enabled && settings.notifications.on_connect {
            notify::connected(&controller);
        }

        self.controllers.lock().push(controller.clone());
        self.send(Event::Connected(controller.clone()));
        self.refresh_tray();

        let path = controller.device().path.clone();
        thread::Builder::new()
            .name(format!("duet-reader-{}", path.display()))
            .spawn(move || self.read_loop(&controller))
            .expect("spawning a controller reader thread");
    }

    fn read_loop(&'static self, controller: &Controller) {
        const FRAME: Duration = Duration::from_millis(16);

        let path = controller.device().path.clone();
        let mut last_frame = Instant::now() - FRAME;
        let mut last_battery: Option<Battery> = None;

        loop {
            let state = match controller.read_input(Duration::from_millis(500)) {
                Ok(Some(state)) => state,
                Ok(None) => continue,
                Err(_) => break,
            };

            if state.battery.is_reported() && last_battery != Some(state.battery) {
                self.on_battery(controller, last_battery, state.battery);
                last_battery = Some(state.battery);
            }
            if self.window_open.load(Ordering::Relaxed) && last_frame.elapsed() >= FRAME {
                last_frame = Instant::now();
                self.send(Event::Input(path.clone(), Box::new(state)));
            }
        }

        self.controllers
            .lock()
            .retain(|other| other.device().path != path);
        self.batteries.lock().retain(|(other, _)| *other != path);

        let settings = self.settings();
        if settings.notifications.enabled && settings.notifications.on_connect {
            notify::disconnected(controller);
        }
        self.send(Event::Disconnected(path));
        self.refresh_tray();
    }

    fn on_battery(&self, controller: &Controller, previous: Option<Battery>, battery: Battery) {
        let path = controller.device().path.clone();
        {
            let mut batteries = self.batteries.lock();
            batteries.retain(|(other, _)| *other != path);
            batteries.push((path.clone(), battery));
        }
        self.send(Event::Battery(path, battery));
        self.refresh_tray();

        let notifications = self.settings().notifications;
        let Some(previous) = previous else {
            return;
        };
        if !notifications.enabled {
            return;
        }

        let threshold = notifications.low_battery_threshold;
        let crossed_low = battery.state == ChargingState::Discharging
            && battery.percent <= threshold
            && (previous.percent > threshold || previous.state != ChargingState::Discharging);
        if crossed_low {
            notify::low_battery(controller, battery);
        }
        if notifications.on_full
            && battery.state == ChargingState::Full
            && previous.state != ChargingState::Full
        {
            notify::charged(controller);
        }
    }
}
