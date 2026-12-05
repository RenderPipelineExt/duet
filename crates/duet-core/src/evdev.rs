use std::{
    ffi::c_void,
    fs::{self, File, OpenOptions},
    io::{Read, Write},
    mem::size_of,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

use parking_lot::Mutex;
use rustix::{
    event::{PollFd, PollFlags, Timespec, poll},
    io::Errno,
    ioctl::{Direction, Ioctl, IoctlOutput, Opcode, ioctl, opcode},
};

use crate::{
    device::GamepadMode,
    error::{Error, Result},
    hidraw::is_disconnect,
    input::{Battery, Buttons, ChargingState, DPad, InputState, Stick},
    output::Rumble,
};

const EV_SYN: u16 = 0x00;
const EV_KEY: u16 = 0x01;
const EV_ABS: u16 = 0x03;
const EV_FF: u16 = 0x15;
const SYN_REPORT: u16 = 0;

const BTN_SOUTH: u16 = 0x130;
const BTN_EAST: u16 = 0x131;
const BTN_NORTH: u16 = 0x133;
const BTN_WEST: u16 = 0x134;
const BTN_Z: u16 = 0x135;
const BTN_TL: u16 = 0x136;
const BTN_TR: u16 = 0x137;
const BTN_TL2: u16 = 0x138;
const BTN_TR2: u16 = 0x139;
const BTN_SELECT: u16 = 0x13A;
const BTN_START: u16 = 0x13B;
const BTN_MODE: u16 = 0x13C;
const BTN_THUMBL: u16 = 0x13D;
const BTN_THUMBR: u16 = 0x13E;
const BTN_DPAD_UP: u16 = 0x220;
const BTN_DPAD_DOWN: u16 = 0x221;
const BTN_DPAD_LEFT: u16 = 0x222;
const BTN_DPAD_RIGHT: u16 = 0x223;
const BTN_TRIGGER_HAPPY1: u16 = 0x2C0;
const BTN_TRIGGER_HAPPY2: u16 = 0x2C1;

const ABS_X: u16 = 0x00;
const ABS_Y: u16 = 0x01;
const ABS_Z: u16 = 0x02;
const ABS_RX: u16 = 0x03;
const ABS_RY: u16 = 0x04;
const ABS_RZ: u16 = 0x05;
const ABS_GAS: u16 = 0x09;
const ABS_BRAKE: u16 = 0x0A;
const ABS_HAT0X: u16 = 0x10;
const ABS_HAT0Y: u16 = 0x11;
const ABS_COUNT: usize = 0x40;

const FF_RUMBLE: u16 = 0x50;

const BATTERY_REFRESH: Duration = Duration::from_secs(2);

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct InputEvent {
    seconds: i64,
    microseconds: i64,
    kind: u16,
    code: u16,
    value: i32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct AbsInfo {
    value: i32,
    minimum: i32,
    maximum: i32,
    fuzz: i32,
    flat: i32,
    resolution: i32,
}

#[repr(C, align(8))]
#[derive(Clone, Copy)]
struct FfEffect {
    kind: u16,
    id: i16,
    direction: u16,
    trigger_button: u16,
    trigger_interval: u16,
    replay_length: u16,
    replay_delay: u16,
    padding: u16,
    strong_magnitude: u16,
    weak_magnitude: u16,
    rest: [u8; 28],
}

const _: () = assert!(size_of::<InputEvent>() == 24);
const _: () = assert!(size_of::<FfEffect>() == 48);

struct IoctlBuffer<'a, T> {
    opcode: Opcode,
    value: &'a mut T,
}

#[derive(Clone, Copy, Debug, Default)]
struct Range {
    minimum: i32,
    maximum: i32,
}

#[derive(Clone, Copy, Debug, Default)]
struct Pressed {
    south: bool,
    east: bool,
    north: bool,
    west: bool,
    tl: bool,
    tr: bool,
    tl2: bool,
    tr2: bool,
    select: bool,
    start: bool,
    mode: bool,
    capture: bool,
    thumbl: bool,
    thumbr: bool,
    dpad_up: bool,
    dpad_down: bool,
    dpad_left: bool,
    dpad_right: bool,
    left_paddle: bool,
    right_paddle: bool,
    hat_x: i32,
    hat_y: i32,
}

#[derive(Debug)]
struct State {
    axes: [i32; ABS_COUNT],
    pressed: Pressed,
    battery: Battery,
    battery_read: Option<Instant>,
}

#[derive(Debug)]
pub struct Evdev {
    file: File,
    sysfs: PathBuf,
    mode: GamepadMode,
    ranges: [Option<Range>; ABS_COUNT],
    has_right_x: bool,
    can_rumble: bool,
    rumble_id: Mutex<i16>,
    state: Mutex<State>,
}

unsafe impl<T> Ioctl for IoctlBuffer<'_, T> {
    type Output = ();

    const IS_MUTATING: bool = true;

    fn opcode(&self) -> Opcode {
        self.opcode
    }

    fn as_ptr(&mut self) -> *mut c_void {
        (self.value as *mut T).cast()
    }

    unsafe fn output_from_ptr(_: IoctlOutput, _: *mut c_void) -> rustix::io::Result<()> {
        Ok(())
    }
}

impl Range {
    fn to_u8(self, value: i32) -> u8 {
        let span = i64::from(self.maximum) - i64::from(self.minimum);
        if span <= 0 {
            return 0;
        }
        let offset = (i64::from(value) - i64::from(self.minimum)).clamp(0, span);
        (offset * 255 / span) as u8
    }
}

impl Pressed {
    fn set(&mut self, code: u16, down: bool) {
        let slot = match code {
            BTN_SOUTH => &mut self.south,
            BTN_EAST => &mut self.east,
            BTN_NORTH => &mut self.north,
            BTN_WEST => &mut self.west,
            BTN_Z => &mut self.capture,
            BTN_TL => &mut self.tl,
            BTN_TR => &mut self.tr,
            BTN_TL2 => &mut self.tl2,
            BTN_TR2 => &mut self.tr2,
            BTN_SELECT => &mut self.select,
            BTN_START => &mut self.start,
            BTN_MODE => &mut self.mode,
            BTN_THUMBL => &mut self.thumbl,
            BTN_THUMBR => &mut self.thumbr,
            BTN_DPAD_UP => &mut self.dpad_up,
            BTN_DPAD_DOWN => &mut self.dpad_down,
            BTN_DPAD_LEFT => &mut self.dpad_left,
            BTN_DPAD_RIGHT => &mut self.dpad_right,
            BTN_TRIGGER_HAPPY1 => &mut self.left_paddle,
            BTN_TRIGGER_HAPPY2 => &mut self.right_paddle,
            _ => return,
        };
        *slot = down;
    }

    fn dpad(&self) -> DPad {
        let x = self.hat_x.signum() + i32::from(self.dpad_right) - i32::from(self.dpad_left);
        let y = self.hat_y.signum() + i32::from(self.dpad_down) - i32::from(self.dpad_up);

        match (x.signum(), y.signum()) {
            (0, -1) => DPad::Up,
            (1, -1) => DPad::UpRight,
            (1, 0) => DPad::Right,
            (1, 1) => DPad::DownRight,
            (0, 1) => DPad::Down,
            (-1, 1) => DPad::DownLeft,
            (-1, 0) => DPad::Left,
            (-1, -1) => DPad::UpLeft,
            _ => DPad::Neutral,
        }
    }

    fn buttons(&self, mode: GamepadMode) -> Buttons {
        let (cross, circle) = match mode {
            GamepadMode::DInput => (self.east, self.south),
            GamepadMode::XInput | GamepadMode::Switch => (self.south, self.east),
        };

        Buttons {
            dpad: self.dpad(),
            square: self.west,
            cross,
            circle,
            triangle: self.north,
            l1: self.tl,
            r1: self.tr,
            l2: self.tl2,
            r2: self.tr2,
            create: self.select,
            options: self.start,
            l3: self.thumbl,
            r3: self.thumbr,
            ps: self.mode,
            touchpad: false,
            mute: self.capture,
            left_function: false,
            right_function: false,
            left_paddle: self.left_paddle,
            right_paddle: self.right_paddle,
        }
    }
}

impl Evdev {
    pub fn open(path: &Path, sysfs: PathBuf, mode: GamepadMode) -> Result<Self> {
        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .open(path)
            .map_err(|source| Error::Open {
                path: path.to_owned(),
                source,
            })?;

        let abs_bits = read_bits(&sysfs.join("capabilities/abs"));
        let ff_bits = read_bits(&sysfs.join("capabilities/ff"));

        let mut ranges = [None; ABS_COUNT];
        let mut axes = [0; ABS_COUNT];
        for code in 0..ABS_COUNT {
            if !has_bit(&abs_bits, code) {
                continue;
            }
            let mut info = AbsInfo::default();
            let request = IoctlBuffer {
                opcode: opcode::from_components(
                    Direction::Read,
                    b'E',
                    0x40 + code as u8,
                    size_of::<AbsInfo>(),
                ),
                value: &mut info,
            };
            if unsafe { ioctl(&file, request) }.is_ok() {
                ranges[code] = Some(Range {
                    minimum: info.minimum,
                    maximum: info.maximum,
                });
                axes[code] = info.value;
            }
        }

        let hat = |code: u16| match ranges[usize::from(code)] {
            Some(_) => axes[usize::from(code)],
            None => 0,
        };
        let pressed = Pressed {
            hat_x: hat(ABS_HAT0X),
            hat_y: hat(ABS_HAT0Y),
            ..Default::default()
        };

        Ok(Self {
            file,
            mode,
            ranges,
            has_right_x: has_bit(&abs_bits, usize::from(ABS_RX)),
            can_rumble: has_bit(&ff_bits, usize::from(FF_RUMBLE)),
            rumble_id: Mutex::new(-1),
            state: Mutex::new(State {
                axes,
                pressed,
                battery: Battery::default(),
                battery_read: None,
            }),
            sysfs,
        })
    }

    pub fn can_rumble(&self) -> bool {
        self.can_rumble
    }

    pub fn snapshot(&self) -> InputState {
        let mut state = self.state.lock();
        self.refresh_battery(&mut state);
        self.input_state(&state)
    }

    pub fn read_timeout(&self, timeout: Duration) -> Result<Option<InputState>> {
        let deadline = Instant::now() + timeout;

        loop {
            let remaining = deadline.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                return Ok(Some(self.snapshot()));
            }
            if !self.wait_readable(remaining)? {
                continue;
            }

            let mut buf = [0u8; size_of::<InputEvent>() * 64];
            let len = match (&self.file).read(&mut buf) {
                Ok(0) => return Err(Error::Disconnected),
                Ok(len) => len,
                Err(error) if is_disconnect(&error) => return Err(Error::Disconnected),
                Err(error) => return Err(Error::Read(error)),
            };

            let mut state = self.state.lock();
            let mut synced = false;
            for chunk in buf[..len].as_chunks::<{ size_of::<InputEvent>() }>().0 {
                let event = parse_event(chunk);
                match event.kind {
                    EV_KEY => state.pressed.set(event.code, event.value != 0),
                    EV_ABS if usize::from(event.code) < ABS_COUNT => {
                        state.axes[usize::from(event.code)] = event.value;
                        match event.code {
                            ABS_HAT0X => state.pressed.hat_x = event.value,
                            ABS_HAT0Y => state.pressed.hat_y = event.value,
                            _ => {}
                        }
                    }
                    EV_SYN if event.code == SYN_REPORT => synced = true,
                    _ => {}
                }
            }
            if synced {
                self.refresh_battery(&mut state);
                return Ok(Some(self.input_state(&state)));
            }
        }
    }

    pub fn rumble(&self, rumble: Rumble) -> Result<()> {
        if !self.can_rumble {
            return Err(Error::NoRumble);
        }

        let mut id = self.rumble_id.lock();
        if rumble.left == 0 && rumble.right == 0 {
            return match *id {
                -1 => Ok(()),
                playing => self.write_event(EV_FF, playing as u16, 0),
            };
        }
        let mut effect = FfEffect {
            kind: FF_RUMBLE,
            id: *id,
            direction: 0,
            trigger_button: 0,
            trigger_interval: 0,
            replay_length: 0,
            replay_delay: 0,
            padding: 0,
            strong_magnitude: u16::from(rumble.left) * 257,
            weak_magnitude: u16::from(rumble.right) * 257,
            rest: [0; 28],
        };
        let upload = IoctlBuffer {
            opcode: opcode::from_components(Direction::Write, b'E', 0x80, size_of::<FfEffect>()),
            value: &mut effect,
        };
        unsafe { ioctl(&self.file, upload) }.map_err(Error::Rumble)?;
        *id = effect.id;

        self.write_event(EV_FF, effect.id as u16, 1)
    }

    fn write_event(&self, kind: u16, code: u16, value: i32) -> Result<()> {
        let mut bytes = [0u8; size_of::<InputEvent>()];
        bytes[16..18].copy_from_slice(&kind.to_ne_bytes());
        bytes[18..20].copy_from_slice(&code.to_ne_bytes());
        bytes[20..24].copy_from_slice(&value.to_ne_bytes());

        match (&self.file).write_all(&bytes) {
            Ok(()) => Ok(()),
            Err(error) if is_disconnect(&error) => Err(Error::Disconnected),
            Err(error) => Err(Error::Write(error)),
        }
    }

    fn wait_readable(&self, timeout: Duration) -> Result<bool> {
        let timeout = Timespec::try_from(timeout).unwrap_or(Timespec {
            tv_sec: i64::MAX,
            tv_nsec: 0,
        });
        let mut fds = [PollFd::new(&self.file, PollFlags::IN)];

        match poll(&mut fds, Some(&timeout)) {
            Ok(0) | Err(Errno::INTR) => return Ok(false),
            Ok(_) => {}
            Err(errno) => return Err(Error::Poll(errno)),
        }
        if fds[0]
            .revents()
            .intersects(PollFlags::HUP | PollFlags::ERR | PollFlags::NVAL)
        {
            return Err(Error::Disconnected);
        }

        Ok(true)
    }

    fn refresh_battery(&self, state: &mut State) {
        if state
            .battery_read
            .is_some_and(|read| read.elapsed() < BATTERY_REFRESH)
        {
            return;
        }
        state.battery = read_battery(&self.sysfs);
        state.battery_read = Some(Instant::now());
    }

    fn scaled(&self, axes: &[i32; ABS_COUNT], code: u16, fallback: u8) -> u8 {
        self.ranges[usize::from(code)]
            .map_or(fallback, |range| range.to_u8(axes[usize::from(code)]))
    }

    fn input_state(&self, state: &State) -> InputState {
        let axes = &state.axes;
        let (right_x, right_y, left_trigger, right_trigger) = if self.has_right_x {
            (ABS_RX, ABS_RY, ABS_Z, ABS_RZ)
        } else {
            (ABS_Z, ABS_RZ, ABS_BRAKE, ABS_GAS)
        };
        let buttons = state.pressed.buttons(self.mode);
        let trigger = |code: u16, pressed: bool| match self.ranges[usize::from(code)] {
            Some(range) => range.to_u8(axes[usize::from(code)]),
            None if pressed => u8::MAX,
            None => 0,
        };

        InputState {
            left_stick: Stick {
                x: self.scaled(axes, ABS_X, 128),
                y: self.scaled(axes, ABS_Y, 128),
            },
            right_stick: Stick {
                x: self.scaled(axes, right_x, 128),
                y: self.scaled(axes, right_y, 128),
            },
            l2: trigger(left_trigger, buttons.l2),
            r2: trigger(right_trigger, buttons.r2),
            buttons,
            battery: state.battery,
            ..Default::default()
        }
    }
}

pub(crate) fn read_bits(path: &Path) -> Vec<u64> {
    fs::read_to_string(path)
        .unwrap_or_default()
        .split_whitespace()
        .rev()
        .filter_map(|word| u64::from_str_radix(word, 16).ok())
        .collect()
}

pub(crate) fn has_bit(bits: &[u64], bit: usize) -> bool {
    bits.get(bit / 64)
        .is_some_and(|word| word & (1 << (bit % 64)) != 0)
}

pub(crate) fn is_gamepad(sysfs: &Path) -> bool {
    has_bit(
        &read_bits(&sysfs.join("capabilities/key")),
        usize::from(BTN_SOUTH),
    )
}

fn parse_event(chunk: &[u8; size_of::<InputEvent>()]) -> InputEvent {
    InputEvent {
        kind: u16::from_ne_bytes([chunk[16], chunk[17]]),
        code: u16::from_ne_bytes([chunk[18], chunk[19]]),
        value: i32::from_ne_bytes([chunk[20], chunk[21], chunk[22], chunk[23]]),
        ..Default::default()
    }
}

fn read_battery(sysfs: &Path) -> Battery {
    let supply = [
        sysfs.join("device/power_supply"),
        sysfs.join("device/../power_supply"),
    ]
    .into_iter()
    .filter_map(|dir| fs::read_dir(dir).ok())
    .flatten()
    .filter_map(|entry| entry.ok())
    .map(|entry| entry.path())
    .find(|path| fs::read_to_string(path.join("type")).is_ok_and(|kind| kind.trim() == "Battery"));
    let Some(supply) = supply else {
        return Battery {
            percent: 0,
            state: ChargingState::Unreported,
        };
    };

    let read = |name: &str| fs::read_to_string(supply.join(name)).unwrap_or_default();
    let status = read("status");
    let capacity = read("capacity").trim().parse::<u8>().ok();
    let level = read("capacity_level");

    battery_from_supply(status.trim(), capacity, level.trim())
}

fn battery_from_supply(status: &str, capacity: Option<u8>, level: &str) -> Battery {
    let state = match status {
        "Charging" => ChargingState::Charging,
        "Full" => ChargingState::Full,
        _ => ChargingState::Discharging,
    };
    let percent = capacity.unwrap_or(match level {
        "Critical" => 5,
        "Low" => 20,
        "Normal" => 60,
        "High" => 85,
        "Full" => 100,
        _ => 0,
    });

    Battery {
        percent: percent.min(100),
        state,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_sysfs_bitmaps() {
        let bits = vec![0x0000_0001_0000_0000, 0xffff_0000_0000_0000];

        assert!(has_bit(&bits, 32));
        assert!(has_bit(&bits, 64 + 48));
        assert!(!has_bit(&bits, 0));
        assert!(!has_bit(&bits, 200));
    }

    #[test]
    fn scales_axis_ranges() {
        let stick = Range {
            minimum: -32768,
            maximum: 32767,
        };
        let trigger = Range {
            minimum: 0,
            maximum: 255,
        };

        assert_eq!(stick.to_u8(-32768), 0);
        assert_eq!(stick.to_u8(0), 127);
        assert_eq!(stick.to_u8(32767), 255);
        assert_eq!(trigger.to_u8(200), 200);
        assert_eq!(trigger.to_u8(999), 255);
    }

    #[test]
    fn combines_hat_and_dpad_buttons() {
        let mut pressed = Pressed {
            hat_x: 1,
            hat_y: -1,
            ..Default::default()
        };
        assert_eq!(pressed.dpad(), DPad::UpRight);

        pressed = Pressed::default();
        pressed.set(BTN_DPAD_DOWN, true);
        pressed.set(BTN_DPAD_LEFT, true);
        assert_eq!(pressed.dpad(), DPad::DownLeft);
    }

    #[test]
    fn swaps_face_buttons_in_dinput_mode() {
        let mut pressed = Pressed::default();
        pressed.set(BTN_SOUTH, true);

        assert!(pressed.buttons(GamepadMode::XInput).cross);
        assert!(pressed.buttons(GamepadMode::DInput).circle);
    }

    #[test]
    fn reads_battery_from_capacity_level() {
        let battery = battery_from_supply("Discharging", None, "Low");
        assert_eq!(battery.percent, 20);
        assert_eq!(battery.state, ChargingState::Discharging);

        let battery = battery_from_supply("Charging", Some(73), "Unknown");
        assert_eq!(battery.percent, 73);
        assert_eq!(battery.state, ChargingState::Charging);
    }
}
