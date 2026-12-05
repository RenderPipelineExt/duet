mod args;
mod render;

use std::{
    io::{self, Write},
    process::ExitCode,
    thread,
    time::{Duration, Instant},
};

use clap::{CommandFactory, Parser};
use duet_core::{
    Controller, OutputState, PlayerLeds, PowerReduction, Rumble, Settings, TriggerEffect, device,
    output::MAX_POWER_REDUCTION, power,
};
use serde::Serialize;

use crate::args::{Cli, Command, ConfigAction, Side, Toggle, VolumeTarget};

#[derive(Debug, thiserror::Error)]
enum CliError {
    #[error(transparent)]
    Core(#[from] duet_core::Error),
    #[error("failed to encode JSON: {0}")]
    Json(#[from] serde_json::Error),
    #[error("failed to write output: {0}")]
    Stdout(#[from] io::Error),
    #[error("nothing to change: pass --rumble and/or --trigger")]
    NoIntensity,
}

fn main() -> ExitCode {
    let cli = Cli::parse();

    match run(&cli) {
        Ok(()) => ExitCode::SUCCESS,
        Err(CliError::Stdout(error)) if error.kind() == io::ErrorKind::BrokenPipe => {
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("duet: {error}");
            ExitCode::FAILURE
        }
    }
}

fn run(cli: &Cli) -> Result<(), CliError> {
    let selector = cli.device.as_deref();

    match &cli.command {
        Command::List(flag) => {
            let devices = device::enumerate()?;
            if flag.json {
                return print_json(&devices);
            }
            if devices.is_empty() {
                println!("No supported controllers connected");
            }
            for device in devices {
                println!(
                    "{}  {:<21} {:<9}  {:<17}  {}",
                    device.path.display(),
                    device.model.to_string(),
                    device.transport.to_string(),
                    device.mac.as_deref().unwrap_or("-"),
                    device.mode.map(|mode| mode.to_string()).unwrap_or_default()
                );
            }
        }
        Command::Info(flag) => {
            let controller = Controller::open_selected(selector)?;
            let state = controller.wait_input(Duration::from_secs(2))?;
            if flag.json {
                return print_json(&render::InfoJson::new(&controller, &state));
            }
            print!("{}", render::info(&controller, &state));
        }
        Command::Battery(flag) => {
            let controller = Controller::open_selected(selector)?;
            let battery = controller.wait_input(Duration::from_secs(2))?.battery;
            if flag.json {
                return print_json(&battery);
            }
            println!("{battery}");
        }
        Command::Watch(flag) => watch(&Controller::open_selected(selector)?, flag.json)?,
        Command::Light { color } => change(
            cli,
            OutputState {
                lightbar: Some(color.0),
                ..Default::default()
            },
            |settings| settings.lightbar = color.0,
        )?,
        Command::PlayerLeds {
            player,
            mask,
            brightness,
        } => {
            let leds = match (player, mask) {
                (_, Some(mask)) => PlayerLeds::from_mask(*mask),
                (Some(player), None) => PlayerLeds::player(*player),
                (None, None) => unreachable!("clap requires player or mask"),
            };
            let brightness = brightness.map(Into::into);
            change(
                cli,
                OutputState {
                    player_leds: Some(leds),
                    led_brightness: brightness,
                    ..Default::default()
                },
                |settings| {
                    settings.player_leds = leds;
                    if let Some(brightness) = brightness {
                        settings.led_brightness = brightness;
                    }
                },
            )?
        }
        Command::Trigger { side, effect } => {
            let effect = TriggerEffect::from(*effect);
            let left = matches!(side, Side::Left | Side::Both).then_some(effect);
            let right = matches!(side, Side::Right | Side::Both).then_some(effect);
            change(
                cli,
                OutputState {
                    left_trigger: left,
                    right_trigger: right,
                    ..Default::default()
                },
                |settings| {
                    if let Some(effect) = left {
                        settings.left_trigger = effect;
                    }
                    if let Some(effect) = right {
                        settings.right_trigger = effect;
                    }
                },
            )?
        }
        Command::Rumble { left, right, ms } => {
            let controller = Controller::open_selected(selector)?;
            let rumble = |left, right| OutputState {
                rumble: Some(Rumble { left, right }),
                ..Default::default()
            };
            controller.apply(&rumble(*left, *right))?;
            thread::sleep(Duration::from_millis(*ms));
            controller.apply(&rumble(0, 0))?;
        }
        Command::Intensity { rumble, trigger } => {
            if rumble.is_none() && trigger.is_none() {
                return Err(CliError::NoIntensity);
            }
            let mut settings = Settings::load()?;
            let to_reduction = |level: u8| MAX_POWER_REDUCTION + 1 - level;
            if let Some(level) = rumble {
                settings.rumble_reduction = to_reduction(*level);
            }
            if let Some(level) = trigger {
                settings.trigger_reduction = to_reduction(*level);
            }
            let reduction = PowerReduction {
                rumble: settings.rumble_reduction,
                trigger: settings.trigger_reduction,
            };
            change(
                cli,
                OutputState {
                    power_reduction: Some(reduction),
                    ..Default::default()
                },
                |saved| {
                    saved.rumble_reduction = reduction.rumble;
                    saved.trigger_reduction = reduction.trigger;
                },
            )?
        }
        Command::MicLed { mode } => {
            let led = (*mode).into();
            change(
                cli,
                OutputState {
                    mic_led: Some(led),
                    ..Default::default()
                },
                |settings| settings.mic_led = Some(led),
            )?
        }
        Command::Mute { state } => {
            let controller = open_dualsense(selector)?;
            controller.apply(&OutputState {
                mic_muted: Some(matches!(state, Toggle::On)),
                ..Default::default()
            })?;
        }
        Command::Volume { target, percent } => {
            let percent = Some(*percent);
            let output = match target {
                VolumeTarget::Speaker => OutputState {
                    speaker_volume: percent,
                    ..Default::default()
                },
                VolumeTarget::Headphone => OutputState {
                    headphone_volume: percent,
                    ..Default::default()
                },
                VolumeTarget::Mic => OutputState {
                    mic_volume: percent,
                    ..Default::default()
                },
            };
            change(cli, output, |settings| match target {
                VolumeTarget::Speaker => settings.speaker_volume = percent,
                VolumeTarget::Headphone => settings.headphone_volume = percent,
                VolumeTarget::Mic => settings.mic_volume = percent,
            })?
        }
        Command::AudioOutput { output } => {
            let output = (*output).into();
            change(
                cli,
                OutputState {
                    audio_output: Some(output),
                    ..Default::default()
                },
                |settings| settings.audio_output = Some(output),
            )?
        }
        Command::PowerOff => power::power_off(&Controller::open_selected(selector)?)?,
        Command::Apply => {
            let controller = Controller::open_selected(selector)?;
            if !controller.device().model.is_dualsense() {
                return Ok(());
            }
            controller.apply(&Settings::load()?.to_output())?;
        }
        Command::Config { action } => config(action)?,
        Command::Completions { shell } => {
            clap_complete::generate(*shell, &mut Cli::command(), "duet", &mut io::stdout());
        }
    }

    Ok(())
}

fn change(
    cli: &Cli,
    output: OutputState,
    persist: impl FnOnce(&mut Settings),
) -> Result<(), CliError> {
    let controller = open_dualsense(cli.device.as_deref())?;
    controller.apply(&output)?;

    if cli.save {
        let mut settings = Settings::load()?;
        persist(&mut settings);
        settings.save()?;
    }

    Ok(())
}

fn open_dualsense(selector: Option<&str>) -> Result<Controller, CliError> {
    let controller = Controller::open_selected(selector)?;
    let model = controller.device().model;
    if !model.is_dualsense() {
        return Err(duet_core::Error::DualSenseOnly(model).into());
    }

    Ok(controller)
}

fn config(action: &ConfigAction) -> Result<(), CliError> {
    match action {
        ConfigAction::Show => print!("{}", Settings::load()?.to_toml()?),
        ConfigAction::Path => println!("{}", Settings::path()?.display()),
        ConfigAction::Set { key, value } => {
            let mut settings = Settings::load()?;
            settings.set(key, value)?;
            settings.save()?;
        }
        ConfigAction::Reset => Settings::default().save()?,
    }

    Ok(())
}

fn watch(controller: &Controller, json: bool) -> Result<(), CliError> {
    const FRAME: Duration = Duration::from_millis(33);

    let mut stdout = io::stdout().lock();
    let mut last_frame = Instant::now() - FRAME;
    let mut previous_lines = 0;

    loop {
        let Some(state) = controller.read_input(Duration::from_millis(250))? else {
            continue;
        };
        if last_frame.elapsed() < FRAME {
            continue;
        }
        last_frame = Instant::now();

        if json {
            serde_json::to_writer(&mut stdout, &state)?;
            writeln!(stdout)?;
            continue;
        }

        let frame = render::watch_frame(&state, controller.device().model);
        if previous_lines > 0 {
            write!(stdout, "\x1b[{previous_lines}A")?;
        }
        for line in frame.lines() {
            writeln!(stdout, "\x1b[2K{line}")?;
        }
        previous_lines = frame.lines().count();
        stdout.flush()?;
    }
}

fn print_json(value: &impl Serialize) -> Result<(), CliError> {
    println!("{}", serde_json::to_string_pretty(value)?);
    Ok(())
}
