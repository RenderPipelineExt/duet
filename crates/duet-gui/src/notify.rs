use duet_core::{Battery, Controller};
use notify_rust::{Notification, Urgency};

fn send(summary: &str, body: &str, icon: &str, urgency: Urgency) {
    let _ = Notification::new()
        .appname("duet")
        .summary(summary)
        .body(body)
        .icon(icon)
        .urgency(urgency)
        .show();
}

fn name(controller: &Controller) -> String {
    format!(
        "{} over {}",
        controller.device().model,
        controller.device().transport
    )
}

pub fn connected(controller: &Controller) {
    send(
        "Controller connected",
        &name(controller),
        "input-gaming",
        Urgency::Low,
    );
}

pub fn disconnected(controller: &Controller) {
    send(
        "Controller disconnected",
        &name(controller),
        "input-gaming",
        Urgency::Low,
    );
}

pub fn low_battery(controller: &Controller, battery: Battery) {
    send(
        &format!("Controller battery at {}%", battery.percent),
        &format!("Plug in your {} soon.", controller.device().model),
        "battery-caution",
        Urgency::Critical,
    );
}

pub fn charged(controller: &Controller) {
    send(
        "Controller fully charged",
        &format!("Your {} is at 100%.", controller.device().model),
        "battery-full-charged",
        Urgency::Normal,
    );
}
