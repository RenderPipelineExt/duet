use clap::{Args, Parser, Subcommand, ValueEnum};
use clap_complete::Shell;
use duet_core::{AudioOutput, LedBrightness, MicLed, Rgb, TriggerEffect};

#[derive(Parser)]
#[command(
    name = "duet",
    version,
    about = "Manage DualSense and 8BitDo controllers"
)]
pub struct Cli {
    #[arg(
        short,
        long,
        global = true,
        help = "Controller to use: device path (hidraw or input event), its name or MAC address"
    )]
    pub device: Option<String>,
    #[arg(
        short,
        long,
        global = true,
        help = "Also store the change in the saved settings"
    )]
    pub save: bool,
    #[command(subcommand)]
    pub command: Command,
}

#[derive(Subcommand)]
pub enum Command {
    #[command(about = "List connected controllers")]
    List(JsonFlag),
    #[command(about = "Show controller details")]
    Info(JsonFlag),
    #[command(about = "Show battery level and charging state")]
    Battery(JsonFlag),
    #[command(about = "Show live input (buttons, sticks, motion, touchpad)")]
    Watch(JsonFlag),
    #[command(about = "Set the lightbar color (#rrggbb or `off`)")]
    Light { color: ColorArg },
    #[command(about = "Set the player indicator LEDs")]
    PlayerLeds {
        #[arg(value_parser = clap::value_parser!(u8).range(0..=5), help = "Player number pattern, 0 turns them off", required_unless_present = "mask")]
        player: Option<u8>,
        #[arg(long, value_parser = parse_mask, conflicts_with = "player", help = "Raw 5-bit mask, e.g. 0b10101 or 21")]
        mask: Option<u8>,
        #[arg(long, value_enum)]
        brightness: Option<BrightnessArg>,
    },
    #[command(about = "Set an adaptive trigger effect")]
    Trigger {
        #[arg(value_enum)]
        side: Side,
        #[command(subcommand)]
        effect: EffectArgs,
    },
    #[command(about = "Run the rumble motors for a moment")]
    Rumble {
        #[arg(help = "Left (strong) motor, 0-255")]
        left: u8,
        #[arg(help = "Right (weak) motor, 0-255")]
        right: u8,
        #[arg(long, default_value_t = 500, help = "Duration in milliseconds")]
        ms: u64,
    },
    #[command(about = "Scale rumble and trigger force, 1 (weakest) to 8 (full)")]
    Intensity {
        #[arg(long, value_parser = clap::value_parser!(u8).range(1..=8))]
        rumble: Option<u8>,
        #[arg(long, value_parser = clap::value_parser!(u8).range(1..=8))]
        trigger: Option<u8>,
    },
    #[command(about = "Set the mute button LED")]
    MicLed {
        #[arg(value_enum)]
        mode: MicLedArg,
    },
    #[command(about = "Mute or unmute the built-in microphone")]
    Mute {
        #[arg(value_enum)]
        state: Toggle,
    },
    #[command(about = "Set a volume in percent")]
    Volume {
        #[arg(value_enum)]
        target: VolumeTarget,
        #[arg(value_parser = clap::value_parser!(u8).range(0..=100))]
        percent: u8,
    },
    #[command(about = "Route controller audio to the headphone jack or the speaker")]
    AudioOutput {
        #[arg(value_enum)]
        output: AudioOutputArg,
    },
    #[command(about = "Turn the controller off (Bluetooth only)")]
    PowerOff,
    #[command(about = "Re-apply the saved settings to the controller")]
    Apply,
    #[command(about = "Show or edit the saved settings")]
    Config {
        #[command(subcommand)]
        action: ConfigAction,
    },
    #[command(about = "Print shell completions")]
    Completions { shell: Shell },
}

#[derive(Args)]
pub struct JsonFlag {
    #[arg(long, help = "Print JSON")]
    pub json: bool,
}

#[derive(Subcommand)]
pub enum ConfigAction {
    #[command(about = "Print the settings file")]
    Show,
    #[command(about = "Print the settings file location")]
    Path,
    #[command(about = "Change one setting, e.g. `notifications.low_battery_threshold 15`")]
    Set { key: String, value: String },
    #[command(about = "Restore default settings")]
    Reset,
}

#[derive(Subcommand, Clone, Copy)]
pub enum EffectArgs {
    #[command(about = "No resistance")]
    Off,
    #[command(about = "Constant resistance from a position onwards")]
    Feedback {
        #[arg(default_value_t = 3, help = "Start zone 0-9")]
        position: u8,
        #[arg(default_value_t = 6, help = "Strength 1-8")]
        strength: u8,
    },
    #[command(about = "Trigger-pull resistance that snaps like a gun")]
    Weapon {
        #[arg(default_value_t = 2, help = "Start zone 2-7")]
        start: u8,
        #[arg(default_value_t = 6, help = "End zone, after start, up to 8")]
        end: u8,
        #[arg(default_value_t = 8, help = "Strength 1-8")]
        strength: u8,
    },
    #[command(about = "Vibrate from a position onwards")]
    Vibration {
        #[arg(default_value_t = 2, help = "Start zone 0-9")]
        position: u8,
        #[arg(default_value_t = 6, help = "Amplitude 1-8")]
        amplitude: u8,
        #[arg(default_value_t = 30, help = "Frequency in Hz, 1-255")]
        frequency: u8,
    },
    #[command(about = "Resistance ramping between two zones")]
    Slope {
        #[arg(default_value_t = 1)]
        start: u8,
        #[arg(default_value_t = 9)]
        end: u8,
        #[arg(default_value_t = 1)]
        start_strength: u8,
        #[arg(default_value_t = 8)]
        end_strength: u8,
    },
    #[command(about = "Tension that snaps back like a bow string")]
    Bow {
        #[arg(default_value_t = 1)]
        start: u8,
        #[arg(default_value_t = 6)]
        end: u8,
        #[arg(default_value_t = 6)]
        strength: u8,
        #[arg(default_value_t = 8)]
        snap_force: u8,
    },
    #[command(about = "Hoof-like double taps")]
    Galloping {
        #[arg(default_value_t = 0)]
        start: u8,
        #[arg(default_value_t = 9)]
        end: u8,
        #[arg(default_value_t = 2)]
        first_foot: u8,
        #[arg(default_value_t = 5)]
        second_foot: u8,
        #[arg(default_value_t = 4)]
        frequency: u8,
    },
    #[command(about = "Alternating two-amplitude vibration")]
    Machine {
        #[arg(default_value_t = 1)]
        start: u8,
        #[arg(default_value_t = 9)]
        end: u8,
        #[arg(default_value_t = 3)]
        amplitude_a: u8,
        #[arg(default_value_t = 7)]
        amplitude_b: u8,
        #[arg(default_value_t = 5)]
        frequency: u8,
        #[arg(default_value_t = 3)]
        period: u8,
    },
    #[command(about = "Raw 11-byte effect block as hex")]
    Raw {
        #[arg(value_parser = parse_raw_effect)]
        bytes: RawEffect,
    },
}

#[derive(Clone, Copy)]
pub struct RawEffect(pub [u8; 11]);

#[derive(Clone, Copy)]
pub struct ColorArg(pub Rgb);

#[derive(ValueEnum, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Left,
    Right,
    Both,
}

#[derive(ValueEnum, Clone, Copy)]
pub enum BrightnessArg {
    High,
    Medium,
    Low,
}

#[derive(ValueEnum, Clone, Copy)]
pub enum MicLedArg {
    Off,
    On,
    Pulse,
}

#[derive(ValueEnum, Clone, Copy)]
pub enum Toggle {
    On,
    Off,
}

#[derive(ValueEnum, Clone, Copy)]
pub enum VolumeTarget {
    Speaker,
    Headphone,
    Mic,
}

#[derive(ValueEnum, Clone, Copy)]
pub enum AudioOutputArg {
    Headphones,
    Speaker,
}

impl std::str::FromStr for ColorArg {
    type Err = duet_core::Error;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        match text {
            "off" => Ok(Self(Rgb::OFF)),
            text => text.parse().map(Self),
        }
    }
}

impl From<EffectArgs> for TriggerEffect {
    fn from(args: EffectArgs) -> Self {
        match args {
            EffectArgs::Off => Self::Off,
            EffectArgs::Feedback { position, strength } => Self::Feedback { position, strength },
            EffectArgs::Weapon {
                start,
                end,
                strength,
            } => Self::Weapon {
                start,
                end,
                strength,
            },
            EffectArgs::Vibration {
                position,
                amplitude,
                frequency,
            } => Self::Vibration {
                position,
                amplitude,
                frequency,
            },
            EffectArgs::Slope {
                start,
                end,
                start_strength,
                end_strength,
            } => Self::Slope {
                start,
                end,
                start_strength,
                end_strength,
            },
            EffectArgs::Bow {
                start,
                end,
                strength,
                snap_force,
            } => Self::Bow {
                start,
                end,
                strength,
                snap_force,
            },
            EffectArgs::Galloping {
                start,
                end,
                first_foot,
                second_foot,
                frequency,
            } => Self::Galloping {
                start,
                end,
                first_foot,
                second_foot,
                frequency,
            },
            EffectArgs::Machine {
                start,
                end,
                amplitude_a,
                amplitude_b,
                frequency,
                period,
            } => Self::Machine {
                start,
                end,
                amplitude_a,
                amplitude_b,
                frequency,
                period,
            },
            EffectArgs::Raw { bytes } => Self::Raw { bytes: bytes.0 },
        }
    }
}

impl From<BrightnessArg> for LedBrightness {
    fn from(arg: BrightnessArg) -> Self {
        match arg {
            BrightnessArg::High => Self::High,
            BrightnessArg::Medium => Self::Medium,
            BrightnessArg::Low => Self::Low,
        }
    }
}

impl From<MicLedArg> for MicLed {
    fn from(arg: MicLedArg) -> Self {
        match arg {
            MicLedArg::Off => Self::Off,
            MicLedArg::On => Self::On,
            MicLedArg::Pulse => Self::Pulse,
        }
    }
}

impl From<AudioOutputArg> for AudioOutput {
    fn from(arg: AudioOutputArg) -> Self {
        match arg {
            AudioOutputArg::Headphones => Self::Headphones,
            AudioOutputArg::Speaker => Self::Speaker,
        }
    }
}

fn parse_mask(text: &str) -> Result<u8, String> {
    let parsed = match text.strip_prefix("0b") {
        Some(bits) => u8::from_str_radix(bits, 2),
        None => text.parse(),
    };

    match parsed {
        Ok(mask) if mask <= 0b1_1111 => Ok(mask),
        _ => Err("expected a 5-bit mask such as 0b10101 or 21".to_owned()),
    }
}

fn parse_raw_effect(text: &str) -> Result<RawEffect, String> {
    let hex: String = text.chars().filter(char::is_ascii_hexdigit).collect();
    let invalid = || "expected 11 bytes of hex, e.g. 25 44 00 07 00 00 00 00 00 00 00".to_owned();

    if hex.len() != 22 {
        return Err(invalid());
    }
    let mut bytes = [0; 11];
    for (index, byte) in bytes.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&hex[index * 2..index * 2 + 2], 16).map_err(|_| invalid())?;
    }

    Ok(RawEffect(bytes))
}
