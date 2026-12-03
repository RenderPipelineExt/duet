use duet_core::Rgb;
use iced::{
    Background, Border, Color, Font, Shadow, Theme, Vector,
    font::Weight,
    overlay::menu,
    theme::Palette,
    widget::{button, container, pick_list, text_input},
};

pub const BASE: Color = Color::from_rgb8(0x12, 0x14, 0x19);
pub const SIDEBAR: Color = Color::from_rgb8(0x0D, 0x0F, 0x13);
pub const SURFACE: Color = Color::from_rgb8(0x1A, 0x1D, 0x24);
pub const RAISED: Color = Color::from_rgb8(0x23, 0x27, 0x30);
pub const HOVER: Color = Color::from_rgb8(0x2C, 0x31, 0x3C);
pub const STAGE: Color = Color::from_rgb8(0x24, 0x28, 0x31);
pub const TEXT: Color = Color::from_rgb8(0xE6, 0xE8, 0xEE);
pub const MIST: Color = Color::from_rgb8(0x8C, 0x93, 0xA3);
pub const HAIRLINE: Color = Color::from_rgb8(0x2A, 0x2E, 0x38);
pub const TRACK: Color = Color::from_rgb8(0x2A, 0x2F, 0x39);
pub const DANGER: Color = Color::from_rgb8(0xF0, 0x5A, 0x50);
pub const FALLBACK_ACCENT: Color = Color::from_rgb8(0x4C, 0x7D, 0xFF);
pub const AXIS: [Color; 3] = [
    Color::from_rgb8(0xF2, 0x6D, 0x6D),
    Color::from_rgb8(0x4C, 0xC7, 0x8A),
    Color::from_rgb8(0x4C, 0xA8, 0xFF),
];

pub const FONT: Font = Font::with_name("Inter");
pub const FONT_DISPLAY: Font = Font {
    weight: Weight::Semibold,
    ..Font::with_name("Inter Display")
};

pub fn accent(lightbar: Rgb) -> Color {
    let color = lightbar_color(lightbar);

    if relative_luminance(color) < 0.04 {
        FALLBACK_ACCENT
    } else {
        color
    }
}

pub fn lightbar_color(lightbar: Rgb) -> Color {
    Color::from_rgb8(lightbar.r, lightbar.g, lightbar.b)
}

pub fn theme(lightbar: Rgb) -> Theme {
    Theme::custom(
        "duet",
        Palette {
            background: BASE,
            text: TEXT,
            primary: accent(lightbar),
            success: AXIS[1],
            warning: Color::from_rgb8(0xF5, 0xB0, 0x24),
            danger: DANGER,
        },
    )
}

pub fn on_accent(color: Color) -> Color {
    if relative_luminance(color) > 0.35 {
        BASE
    } else {
        Color::WHITE
    }
}

pub fn relative_luminance(color: Color) -> f32 {
    let channel = |value: f32| {
        if value <= 0.04045 {
            value / 12.92
        } else {
            ((value + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * channel(color.r) + 0.7152 * channel(color.g) + 0.0722 * channel(color.b)
}

pub fn panel(_: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(SURFACE)),
        border: Border {
            color: HAIRLINE,
            width: 1.0,
            radius: 14.0.into(),
        },
        ..Default::default()
    }
}

pub fn stage(_: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(STAGE)),
        text_color: Some(TEXT),
        border: Border {
            color: HAIRLINE,
            width: 1.0,
            radius: 22.0.into(),
        },
        shadow: Shadow {
            color: Color::from_rgba8(0x00, 0x00, 0x00, 0.35),
            offset: Vector::new(0.0, 10.0),
            blur_radius: 30.0,
        },
        ..Default::default()
    }
}

pub fn sidebar(_: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(SIDEBAR)),
        border: Border {
            color: HAIRLINE,
            width: 1.0,
            radius: 0.0.into(),
        },
        ..Default::default()
    }
}

pub fn banner(_: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(Color::from_rgb8(0x3A, 0x1C, 0x1C))),
        text_color: Some(Color::from_rgb8(0xFF, 0xB4, 0xAD)),
        border: Border {
            color: Color::from_rgb8(0x6B, 0x2B, 0x28),
            width: 1.0,
            radius: 10.0.into(),
        },
        ..Default::default()
    }
}

pub fn swatch(color: Color, selected: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| button::Style {
        background: Some(Background::Color(color)),
        border: Border {
            color: if selected {
                TEXT
            } else if matches!(status, button::Status::Hovered) {
                MIST
            } else {
                HAIRLINE
            },
            width: if selected { 3.0 } else { 1.5 },
            radius: 999.0.into(),
        },
        ..Default::default()
    }
}

pub fn nav(active: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |theme, status| {
        let accent = theme.palette().primary;
        let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);

        button::Style {
            background: match (active, hovered) {
                (true, _) => Some(Background::Color(RAISED)),
                (false, true) => Some(Background::Color(SURFACE)),
                (false, false) => None,
            },
            text_color: if active { TEXT } else { MIST },
            border: Border {
                color: if active { accent } else { Color::TRANSPARENT },
                width: if active { 1.0 } else { 0.0 },
                radius: 10.0.into(),
            },
            ..Default::default()
        }
    }
}

pub fn chip(active: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |theme, status| {
        let accent = theme.palette().primary;
        let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
        let disabled = matches!(status, button::Status::Disabled);

        button::Style {
            background: Some(Background::Color(if active {
                accent
            } else if hovered {
                HOVER
            } else {
                RAISED
            })),
            text_color: if active {
                on_accent(accent)
            } else if disabled {
                MIST
            } else {
                TEXT
            },
            border: Border {
                color: if active { accent } else { HAIRLINE },
                width: 1.0,
                radius: 999.0.into(),
            },
            ..Default::default()
        }
    }
}

pub fn dropdown(theme: &Theme, status: pick_list::Status) -> pick_list::Style {
    let accent = theme.palette().primary;

    pick_list::Style {
        text_color: TEXT,
        placeholder_color: MIST,
        handle_color: MIST,
        background: Background::Color(match status {
            pick_list::Status::Active => RAISED,
            _ => HOVER,
        }),
        border: Border {
            color: match status {
                pick_list::Status::Opened { .. } => accent,
                _ => HAIRLINE,
            },
            width: 1.0,
            radius: 10.0.into(),
        },
    }
}

pub fn dropdown_menu(_: &Theme) -> menu::Style {
    menu::Style {
        background: Background::Color(SURFACE),
        border: Border {
            color: HAIRLINE,
            width: 1.0,
            radius: 10.0.into(),
        },
        text_color: TEXT,
        selected_text_color: TEXT,
        selected_background: Background::Color(HOVER),
        shadow: Shadow {
            color: Color::from_rgba8(0, 0, 0, 0.45),
            offset: Vector::new(0.0, 8.0),
            blur_radius: 24.0,
        },
    }
}

pub fn field(theme: &Theme, status: text_input::Status) -> text_input::Style {
    let accent = theme.palette().primary;

    text_input::Style {
        background: Background::Color(match status {
            text_input::Status::Active | text_input::Status::Disabled => RAISED,
            _ => HOVER,
        }),
        border: Border {
            color: match status {
                text_input::Status::Focused { .. } => accent,
                _ => HAIRLINE,
            },
            width: 1.0,
            radius: 10.0.into(),
        },
        icon: MIST,
        placeholder: MIST,
        value: TEXT,
        selection: Color { a: 0.4, ..accent },
    }
}
