use std::fmt::Write;

use duet_core::{Battery, Controller, DeviceInfo, FirmwareInfo, InputState, input::Peripherals};
use serde::Serialize;

#[derive(Serialize)]
pub struct InfoJson<'a> {
    device: &'a DeviceInfo,
    mac: Option<&'a str>,
    firmware: Option<&'a FirmwareInfo>,
    battery: Battery,
    peripherals: Peripherals,
}

impl<'a> InfoJson<'a> {
    pub fn new(controller: &'a Controller, state: &InputState) -> Self {
        Self {
            device: controller.device(),
            mac: controller.mac(),
            firmware: controller.firmware(),
            battery: state.battery,
            peripherals: state.peripherals,
        }
    }
}

pub fn info(controller: &Controller, state: &InputState) -> String {
    let device = controller.device();
    let yes_no = |value: bool| if value { "yes" } else { "no" };

    let mut out = String::new();
    let _ = writeln!(
        out,
        "{} over {}  ({})",
        device.model,
        device.transport,
        device.path.display()
    );
    let _ = writeln!(out, "  Name         {}", device.name);
    let _ = writeln!(
        out,
        "  MAC          {}",
        controller.mac().unwrap_or("unknown")
    );
    let _ = writeln!(
        out,
        "  Battery      {}% {}",
        state.battery.percent,
        state.battery.state.label()
    );
    if let Some(firmware) = controller.firmware() {
        let _ = writeln!(out, "  Firmware     {:#010x}", firmware.firmware_version);
        let _ = writeln!(out, "  Update       {:#06x}", firmware.update_version);
        let _ = writeln!(out, "  Hardware     {:#010x}", firmware.hardware_version);
        let _ = writeln!(
            out,
            "  Built        {} {}",
            firmware.build_date, firmware.build_time
        );
    }
    let _ = writeln!(
        out,
        "  Headphones   {}",
        yes_no(state.peripherals.headphones)
    );
    let _ = writeln!(
        out,
        "  Microphone   {}",
        yes_no(state.peripherals.microphone)
    );

    out
}

pub fn watch_frame(state: &InputState) -> String {
    let buttons = &state.buttons;
    let pressed: Vec<&str> = [
        (buttons.dpad.up(), "↑"),
        (buttons.dpad.down(), "↓"),
        (buttons.dpad.left(), "←"),
        (buttons.dpad.right(), "→"),
        (buttons.cross, "✕"),
        (buttons.circle, "○"),
        (buttons.square, "□"),
        (buttons.triangle, "△"),
        (buttons.l1, "L1"),
        (buttons.r1, "R1"),
        (buttons.l2, "L2"),
        (buttons.r2, "R2"),
        (buttons.l3, "L3"),
        (buttons.r3, "R3"),
        (buttons.create, "Create"),
        (buttons.options, "Options"),
        (buttons.ps, "PS"),
        (buttons.touchpad, "Touchpad"),
        (buttons.mute, "Mute"),
        (buttons.left_function, "Fn-L"),
        (buttons.right_function, "Fn-R"),
        (buttons.left_paddle, "Paddle-L"),
        (buttons.right_paddle, "Paddle-R"),
    ]
    .into_iter()
    .filter_map(|(down, name)| down.then_some(name))
    .collect();

    let bar = |value: u8| {
        let filled = usize::from(value) * 20 / 255;
        format!(
            "{}{} {value:3}",
            "█".repeat(filled),
            "░".repeat(20 - filled)
        )
    };
    let touch = |index: usize| {
        let point = state.touch[index];
        if point.active {
            format!("#{:<3} x {:4} y {:4}", point.id, point.x, point.y)
        } else {
            "-".to_owned()
        }
    };
    let motion = &state.motion;

    let mut out = String::new();
    let _ = writeln!(
        out,
        "Buttons   {}",
        if pressed.is_empty() {
            "-".to_owned()
        } else {
            pressed.join(" ")
        }
    );
    let _ = writeln!(
        out,
        "L stick   x {:3}  y {:3}",
        state.left_stick.x, state.left_stick.y
    );
    let _ = writeln!(
        out,
        "R stick   x {:3}  y {:3}",
        state.right_stick.x, state.right_stick.y
    );
    let _ = writeln!(out, "L2        {}", bar(state.l2));
    let _ = writeln!(out, "R2        {}", bar(state.r2));
    let _ = writeln!(
        out,
        "Gyro      {:8.1} {:8.1} {:8.1} °/s",
        motion.gyro[0], motion.gyro[1], motion.gyro[2]
    );
    let _ = writeln!(
        out,
        "Accel     {:8.2} {:8.2} {:8.2} g",
        motion.accel[0], motion.accel[1], motion.accel[2]
    );
    let _ = writeln!(out, "Touch 1   {}", touch(0));
    let _ = writeln!(out, "Touch 2   {}", touch(1));
    let _ = writeln!(
        out,
        "Battery   {}% {}",
        state.battery.percent,
        state.battery.state.label()
    );

    out
}
