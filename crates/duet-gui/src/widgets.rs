use std::collections::VecDeque;

use duet_core::{
    InputState, MicLed, PlayerLeds, Stick,
    input::{TOUCHPAD_HEIGHT, TOUCHPAD_WIDTH},
};
use iced::{
    Color, Pixels, Point, Rectangle, Renderer, Size, Theme, Vector, alignment,
    mouse::Cursor,
    widget::{
        canvas::{
            self, Frame, Geometry, LineCap, LineJoin, Path, Stroke, Text, gradient::Linear,
            path::Builder,
        },
        text::Alignment,
    },
};

use crate::theme;

pub const HISTORY: usize = 240;

const VIEW_LEFT: f32 = -150.0;
const VIEW_TOP: f32 = -90.0;
const VIEW_WIDTH: f32 = 1700.0;
const VIEW_HEIGHT: f32 = 1100.0;
const CENTER_X: f32 = 700.0;
const OUTLINE: [(f32, f32); 33] = [
    (700.0, 8.0),
    (560.0, 8.0),
    (456.0, 9.0),
    (400.0, 10.0),
    (330.0, 8.0),
    (281.0, 10.0),
    (243.0, 17.0),
    (209.0, 29.0),
    (180.0, 48.0),
    (150.0, 82.0),
    (122.0, 135.0),
    (98.0, 194.0),
    (70.0, 273.0),
    (40.0, 388.0),
    (13.0, 529.0),
    (2.0, 651.0),
    (3.0, 765.0),
    (14.0, 848.0),
    (34.0, 902.0),
    (64.0, 930.0),
    (104.0, 950.0),
    (140.0, 969.0),
    (170.0, 981.0),
    (194.0, 979.0),
    (212.0, 960.0),
    (228.0, 925.0),
    (280.0, 780.0),
    (334.0, 640.0),
    (360.0, 610.0),
    (394.0, 593.0),
    (432.0, 590.0),
    (548.0, 597.0),
    (700.0, 598.0),
];
const SEAM: [(f32, f32); 13] = [
    (194.0, 979.0),
    (172.0, 910.0),
    (195.0, 800.0),
    (225.0, 700.0),
    (260.0, 600.0),
    (300.0, 500.0),
    (345.0, 400.0),
    (382.0, 348.0),
    (420.0, 300.0),
    (452.0, 250.0),
    (465.0, 200.0),
    (463.0, 120.0),
    (456.0, 9.0),
];
const LIGHTBAR: [(f32, f32); 6] = [
    (464.0, 24.0),
    (467.0, 120.0),
    (472.0, 198.0),
    (488.0, 234.0),
    (514.0, 254.0),
    (548.0, 261.0),
];
const SHOULDER: [(f32, f32); 6] = [
    (214.0, 14.0),
    (248.0, 0.0),
    (290.0, -8.0),
    (340.0, -10.0),
    (400.0, -8.0),
    (440.0, -4.0),
];
const DPAD: (f32, f32) = (282.0, 212.0);
const FACE: (f32, f32) = (1118.0, 212.0);
const FACE_SPREAD: f32 = 96.0;
const LEFT_STICK: (f32, f32) = (490.0, 376.0);
const RIGHT_STICK: (f32, f32) = (910.0, 376.0);
const STICK_TRAVEL: f32 = 24.0;
const SHELL_LIGHT: Color = Color::from_rgb8(0xFB, 0xFB, 0xFD);
const SHELL_SHADE: Color = Color::from_rgb8(0xD9, 0xDD, 0xE4);
const SHELL_EDGE: Color = Color::from_rgb8(0xB4, 0xBA, 0xC5);
const CORE_TOP: Color = Color::from_rgb8(0x23, 0x25, 0x2C);
const CORE_BOTTOM: Color = Color::from_rgb8(0x11, 0x12, 0x16);
const PAD_TOP: Color = Color::from_rgb8(0xF6, 0xF7, 0xFA);
const PAD_BOTTOM: Color = Color::from_rgb8(0xE2, 0xE5, 0xEB);
const CLEAR_KEY: Color = Color::from_rgb8(0xCD, 0xD1, 0xDA);
const CLEAR_EDGE: Color = Color::from_rgb8(0xA5, 0xAB, 0xB7);
const GLYPH: Color = Color::from_rgb8(0x76, 0x7D, 0x8B);
const DARK_KEY: Color = Color::from_rgb8(0x24, 0x26, 0x2D);
const DARK_EDGE: Color = Color::from_rgb8(0x3C, 0x40, 0x4A);
const WELL: Color = Color::from_rgb8(0x08, 0x09, 0x0B);
const CAP: Color = Color::from_rgb8(0x2B, 0x2E, 0x36);
const CAP_GRIP: Color = Color::from_rgb8(0x3B, 0x3F, 0x49);
const CAP_DISH_TOP: Color = Color::from_rgb8(0x1D, 0x1F, 0x25);
const CAP_DISH_BOTTOM: Color = Color::from_rgb8(0x31, 0x34, 0x3D);
const LED_OFF: Color = Color::from_rgb8(0x3A, 0x3D, 0x46);
const MIC_ORANGE: Color = Color::from_rgb8(0xFF, 0x7A, 0x1A);
const PAD_BLACK: Color = Color::from_rgb8(0x1E, 0x21, 0x28);

pub struct ControllerView<'a> {
    pub input: Option<&'a InputState>,
    pub lightbar: Color,
    pub player_leds: PlayerLeds,
    pub mic_led: Option<MicLed>,
    pub accent: Color,
    pub edge: bool,
    pub gamepad: bool,
}

pub struct MotionGraph<'a> {
    pub samples: &'a VecDeque<[f32; 3]>,
    pub range: f32,
    pub unit: &'static str,
}

pub struct Touchpad<'a> {
    pub input: Option<&'a InputState>,
    pub trails: &'a [VecDeque<Point>; 2],
    pub accent: Color,
}

pub struct TriggerZones {
    pub levels: [f32; 10],
    pub pressed: f32,
    pub accent: Color,
}

struct Mapper {
    scale: f32,
    origin: Point,
}

impl Mapper {
    fn fit(bounds: Size) -> Self {
        let scale = (bounds.width / VIEW_WIDTH).min(bounds.height / VIEW_HEIGHT);
        let origin = Point::new(
            (bounds.width - VIEW_WIDTH * scale) / 2.0 - VIEW_LEFT * scale,
            (bounds.height - VIEW_HEIGHT * scale) / 2.0 - VIEW_TOP * scale,
        );
        Self { scale, origin }
    }

    fn p(&self, x: f32, y: f32) -> Point {
        Point::new(
            self.origin.x + x * self.scale,
            self.origin.y + y * self.scale,
        )
    }

    fn s(&self, value: f32) -> f32 {
        value * self.scale
    }

    fn rect(&self, x: f32, y: f32, width: f32, height: f32, radius: f32) -> Path {
        Path::rounded_rectangle(
            self.p(x, y),
            Size::new(self.s(width), self.s(height)),
            self.s(radius).into(),
        )
    }

    fn centered(&self, x: f32, y: f32, width: f32, height: f32, radius: f32) -> Path {
        self.rect(x - width / 2.0, y - height / 2.0, width, height, radius)
    }

    fn circle(&self, x: f32, y: f32, radius: f32) -> Path {
        Path::circle(self.p(x, y), self.s(radius))
    }

    fn stroke(&self, color: Color, width: f32) -> Stroke<'static> {
        Stroke::default()
            .with_color(color)
            .with_width(self.s(width))
            .with_line_cap(LineCap::Round)
            .with_line_join(LineJoin::Round)
    }

    fn vertical(&self, top: f32, bottom: f32, from: Color, to: Color) -> Linear {
        Linear::new(self.p(0.0, top), self.p(0.0, bottom))
            .add_stop(0.0, from)
            .add_stop(1.0, to)
    }

    fn smooth(&self, builder: &mut Builder, points: &[(f32, f32)], closed: bool) {
        builder.move_to(self.p(points[0].0, points[0].1));
        self.trace(builder, &segments(points, closed));
        if closed {
            builder.close();
        }
    }

    fn trace(&self, builder: &mut Builder, segments: &[Segment]) {
        for &[_, c1, c2, end] in segments {
            builder.bezier_curve_to(self.p(c1.0, c1.1), self.p(c2.0, c2.1), self.p(end.0, end.1));
        }
    }

    fn polygon(&self, points: &[(f32, f32)], radius: f32) -> Path {
        Path::new(|b| {
            let count = points.len();
            for index in 0..count {
                let previous = points[(index + count - 1) % count];
                let current = points[index];
                let next = points[(index + 1) % count];
                let toward = |target: (f32, f32)| {
                    let (dx, dy) = (target.0 - current.0, target.1 - current.1);
                    let length = (dx * dx + dy * dy).sqrt();
                    let reach = radius.min(length / 2.0) / length;
                    (current.0 + dx * reach, current.1 + dy * reach)
                };
                let (entry, exit) = (toward(previous), toward(next));
                if index == 0 {
                    b.move_to(self.p(entry.0, entry.1));
                } else {
                    b.line_to(self.p(entry.0, entry.1));
                }
                b.quadratic_curve_to(self.p(current.0, current.1), self.p(exit.0, exit.1));
            }
            b.close();
        })
    }

    fn label(
        &self,
        frame: &mut Frame,
        content: &str,
        position: (f32, f32),
        size: f32,
        color: Color,
    ) {
        frame.fill_text(Text {
            content: content.to_owned(),
            position: self.p(position.0, position.1),
            color,
            size: Pixels(self.s(size)),
            font: theme::FONT,
            align_x: Alignment::Center,
            align_y: alignment::Vertical::Center,
            ..Default::default()
        });
    }
}

type Segment = [(f32, f32); 4];

fn segments(points: &[(f32, f32)], closed: bool) -> Vec<Segment> {
    let count = points.len();
    let at = |index: isize| {
        let index = if closed {
            index.rem_euclid(count as isize) as usize
        } else {
            index.clamp(0, count as isize - 1) as usize
        };
        points[index]
    };
    let segment_count = if closed { count } else { count - 1 };

    (0..segment_count as isize)
        .map(|index| {
            let (p0, p1, p2, p3) = (at(index - 1), at(index), at(index + 1), at(index + 2));
            [
                p1,
                (p1.0 + (p2.0 - p0.0) / 6.0, p1.1 + (p2.1 - p0.1) / 6.0),
                (p2.0 - (p3.0 - p1.0) / 6.0, p2.1 - (p3.1 - p1.1) / 6.0),
                p2,
            ]
        })
        .collect()
}

fn mirror_x(x: f32) -> f32 {
    2.0 * CENTER_X - x
}

fn symmetric(half: &[(f32, f32)]) -> Vec<(f32, f32)> {
    let mut points = half.to_vec();
    points.extend(
        half.iter()
            .rev()
            .skip(1)
            .take(half.len() - 2)
            .map(|&(x, y)| (mirror_x(x), y)),
    );
    points
}

fn mirrored(points: &[(f32, f32)], mirror: bool) -> Vec<(f32, f32)> {
    points
        .iter()
        .map(|&(x, y)| if mirror { (mirror_x(x), y) } else { (x, y) })
        .collect()
}

fn rotate(points: &[(f32, f32)], center: (f32, f32), quarter_turns: u8) -> Vec<(f32, f32)> {
    points
        .iter()
        .map(|&(x, y)| {
            let (x, y) = match quarter_turns % 4 {
                0 => (x, y),
                1 => (-y, x),
                2 => (-x, -y),
                _ => (y, -x),
            };
            (center.0 + x, center.1 + y)
        })
        .collect()
}

impl ControllerView<'_> {
    fn pressed_fill(&self, pressed: bool, idle: Color) -> Color {
        if pressed { self.accent } else { idle }
    }

    fn glyph(&self, pressed: bool) -> Color {
        if pressed {
            theme::on_accent(self.accent)
        } else {
            GLYPH
        }
    }

    fn wing(m: &Mapper, mirror: bool) -> Path {
        let outline = symmetric(&OUTLINE);
        let index_of = |target: (f32, f32)| {
            outline
                .iter()
                .position(|&point| point == target)
                .expect("seam endpoints lie on the outline")
        };
        let (top, tip) = (index_of(SEAM[SEAM.len() - 1]), index_of(SEAM[0]));

        let mut parts: Vec<Segment> = segments(&outline, true)[top..tip].to_vec();
        parts.extend(segments(&SEAM, false));
        let flip = |(x, y): (f32, f32)| if mirror { (mirror_x(x), y) } else { (x, y) };
        let parts: Vec<Segment> = parts.into_iter().map(|segment| segment.map(flip)).collect();

        Path::new(|b| {
            let start = parts[0][0];
            b.move_to(m.p(start.0, start.1));
            m.trace(b, &parts);
            b.close();
        })
    }

    fn touchpad(m: &Mapper) -> Path {
        Path::new(|b| {
            b.move_to(m.p(482.0, 10.0));
            b.line_to(m.p(mirror_x(482.0), 10.0));
            b.quadratic_curve_to(m.p(mirror_x(472.0), 10.0), m.p(mirror_x(472.0), 22.0));
            b.bezier_curve_to(
                m.p(mirror_x(472.0), 120.0),
                m.p(mirror_x(476.0), 190.0),
                m.p(mirror_x(494.0), 226.0),
            );
            b.bezier_curve_to(
                m.p(mirror_x(510.0), 248.0),
                m.p(mirror_x(540.0), 252.0),
                m.p(mirror_x(570.0), 252.0),
            );
            b.line_to(m.p(570.0, 252.0));
            b.bezier_curve_to(m.p(540.0, 252.0), m.p(510.0, 248.0), m.p(494.0, 226.0));
            b.bezier_curve_to(m.p(476.0, 190.0), m.p(472.0, 120.0), m.p(472.0, 22.0));
            b.quadratic_curve_to(m.p(472.0, 10.0), m.p(482.0, 10.0));
            b.close();
        })
    }

    fn shoulders(&self, frame: &mut Frame, m: &Mapper, input: &InputState) {
        for (mirror, trigger, bumper) in [
            (false, input.l2, input.buttons.l1),
            (true, input.r2, input.buttons.r1),
        ] {
            let pressure = f32::from(trigger) / 255.0;
            let trigger_shape = m.polygon(
                &mirrored(
                    &[
                        (236.0, -14.0),
                        (262.0, -70.0),
                        (420.0, -78.0),
                        (446.0, -16.0),
                    ],
                    mirror,
                ),
                22.0,
            );
            frame.fill(&trigger_shape, DARK_KEY);
            if pressure > 0.0 {
                frame.fill(
                    &trigger_shape,
                    Color {
                        a: 0.2 + 0.8 * pressure,
                        ..self.accent
                    },
                );
            }
            frame.stroke(&trigger_shape, m.stroke(DARK_EDGE, 2.0));

            let band = mirrored(&SHOULDER, mirror);
            let path = Path::new(|b| m.smooth(b, &band, false));
            frame.stroke(&path, m.stroke(DARK_EDGE, 26.0));
            frame.stroke(&path, m.stroke(self.pressed_fill(bumper, DARK_KEY), 22.0));
        }
    }

    fn trigger_meters(&self, frame: &mut Frame, m: &Mapper, input: &InputState) {
        for (x, value, name) in [(-70.0, input.l2, "L2"), (1470.0, input.r2, "R2")] {
            let (top, height, width) = (150.0, 600.0, 40.0);
            let fill = height * f32::from(value) / 255.0;

            frame.fill(
                &m.rect(x - width / 2.0, top, width, height, width / 2.0),
                theme::TRACK,
            );
            if fill > 0.5 {
                frame.fill(
                    &m.rect(
                        x - width / 2.0,
                        top + height - fill,
                        width,
                        fill.max(width),
                        width / 2.0,
                    ),
                    self.accent,
                );
            }
            m.label(frame, name, (x, top - 56.0), 52.0, theme::TEXT);
            m.label(
                frame,
                &value.to_string(),
                (x, top + height + 56.0),
                30.0,
                theme::MIST,
            );
        }
    }

    fn dpad(&self, frame: &mut Frame, m: &Mapper, input: &InputState) {
        const PIECE: [(f32, f32); 5] = [
            (-40.0, -104.0),
            (40.0, -104.0),
            (40.0, -46.0),
            (0.0, -12.0),
            (-40.0, -46.0),
        ];
        const ARROW: [(f32, f32); 3] = [(0.0, -88.0), (11.0, -72.0), (-11.0, -72.0)];

        let dpad = input.buttons.dpad;
        for (pressed, turns) in [
            (dpad.up(), 0),
            (dpad.right(), 1),
            (dpad.down(), 2),
            (dpad.left(), 3),
        ] {
            let shape = m.polygon(&rotate(&PIECE, DPAD, turns), 16.0);
            frame.fill(&shape, self.pressed_fill(pressed, CLEAR_KEY));
            frame.stroke(
                &shape,
                m.stroke(if pressed { self.accent } else { CLEAR_EDGE }, 2.5),
            );

            let arrow = m.polygon(&rotate(&ARROW, DPAD, turns), 2.0);
            frame.fill(&arrow, self.glyph(pressed));
        }
    }

    fn face_buttons(&self, frame: &mut Frame, m: &Mapper, input: &InputState) {
        let buttons = input.buttons;
        let (x, y) = FACE;
        let radius = 43.0;

        let keys = [
            (buttons.triangle, (x, y - FACE_SPREAD)),
            (buttons.circle, (x + FACE_SPREAD, y)),
            (buttons.cross, (x, y + FACE_SPREAD)),
            (buttons.square, (x - FACE_SPREAD, y)),
        ];
        for (index, (pressed, (cx, cy))) in keys.into_iter().enumerate() {
            frame.fill(
                &m.circle(cx + 2.0, cy + 5.0, radius),
                Color::from_rgba8(0, 0, 0, 0.12),
            );
            frame.fill(
                &m.circle(cx, cy, radius),
                self.pressed_fill(pressed, CLEAR_KEY),
            );
            frame.stroke(
                &m.circle(cx, cy, radius),
                m.stroke(if pressed { self.accent } else { CLEAR_EDGE }, 2.5),
            );

            if self.gamepad {
                let letter = ["Y", "B", "A", "X"][index];
                m.label(frame, letter, (cx, cy), 40.0, self.glyph(pressed));
                continue;
            }
            let glyph = m.stroke(self.glyph(pressed), 4.5);
            match index {
                0 => frame.stroke(
                    &m.polygon(
                        &[
                            (cx, cy - 19.0),
                            (cx + 19.0, cy + 13.0),
                            (cx - 19.0, cy + 13.0),
                        ],
                        2.0,
                    ),
                    glyph,
                ),
                1 => frame.stroke(&m.circle(cx, cy, 17.0), glyph),
                2 => {
                    frame.stroke(
                        &Path::line(m.p(cx - 15.0, cy - 15.0), m.p(cx + 15.0, cy + 15.0)),
                        glyph,
                    );
                    frame.stroke(
                        &Path::line(m.p(cx + 15.0, cy - 15.0), m.p(cx - 15.0, cy + 15.0)),
                        glyph,
                    );
                }
                _ => frame.stroke(&m.centered(cx, cy, 30.0, 30.0, 2.0), glyph),
            }
        }
    }

    fn dualsense_extras(&self, frame: &mut Frame, m: &Mapper, input: &InputState) {
        let buttons = input.buttons;
        let pad = Self::touchpad(m);
        frame.fill(&pad, m.vertical(0.0, 252.0, PAD_TOP, PAD_BOTTOM));
        frame.stroke(&pad, m.stroke(SHELL_EDGE, 2.0));
        if buttons.touchpad {
            frame.fill(
                &pad,
                Color {
                    a: 0.35,
                    ..self.accent
                },
            );
            frame.stroke(&pad, m.stroke(self.accent, 4.0));
        }
        for point in input.touch.iter().filter(|point| point.active) {
            let x = 490.0 + 420.0 * f32::from(point.x) / f32::from(TOUCHPAD_WIDTH);
            let y = 14.0 + 226.0 * f32::from(point.y) / f32::from(TOUCHPAD_HEIGHT);
            frame.fill(
                &m.circle(x, y, 26.0),
                Color {
                    a: 0.3,
                    ..self.accent
                },
            );
            frame.fill(&m.circle(x, y, 12.0), self.accent);
        }

        for index in 0..5u8 {
            let x = CENTER_X + (f32::from(index) - 2.0) * 21.0;
            if self.player_leds.is_lit(index) {
                frame.fill(
                    &m.circle(x, 270.0, 13.0),
                    Color {
                        a: 0.25,
                        ..Color::WHITE
                    },
                );
                frame.fill(&m.circle(x, 270.0, 5.5), Color::WHITE);
            } else {
                frame.fill(&m.circle(x, 270.0, 4.5), LED_OFF);
            }
        }

        for (row_y, count) in [(300.0, 6), (322.0, 5)] {
            for index in 0..count {
                let x = CENTER_X + (index as f32 - (count - 1) as f32 / 2.0) * 25.0;
                frame.fill(&m.circle(x, row_y, 6.0), WELL);
            }
        }

        let mute = m.centered(CENTER_X, 478.0, 76.0, 24.0, 12.0);
        let mute_fill = match (buttons.mute, self.mic_led) {
            (true, _) => self.accent,
            (false, Some(MicLed::On | MicLed::Pulse)) => MIC_ORANGE,
            (false, _) => Color::from_rgb8(0x9A, 0xA0, 0xAC),
        };
        frame.fill(&mute, mute_fill);
        frame.fill(&m.circle(CENTER_X, 520.0, 4.0), LED_OFF);
        frame.fill(&m.centered(CENTER_X, 588.0, 120.0, 10.0, 5.0), WELL);
    }

    fn stick(
        &self,
        frame: &mut Frame,
        m: &Mapper,
        (x, y): (f32, f32),
        stick: Stick,
        pressed: bool,
    ) {
        let (dx, dy) = stick.normalized();
        let (cx, cy) = (x + dx * STICK_TRAVEL, y + dy * STICK_TRAVEL);

        frame.fill(&m.circle(x, y, 98.0), WELL);
        frame.stroke(
            &m.circle(x, y, 98.0),
            m.stroke(Color::from_rgb8(0x2A, 0x2C, 0x33), 3.0),
        );

        frame.fill(
            &m.circle(cx + 3.0, cy + 8.0, 74.0),
            Color::from_rgba8(0, 0, 0, 0.55),
        );
        frame.fill(&m.circle(cx, cy, 74.0), CAP);
        let grip = Stroke {
            line_dash: canvas::LineDash {
                segments: &[2.0, 3.0],
                offset: 0,
            },
            ..m.stroke(CAP_GRIP, 12.0)
        };
        frame.stroke(&m.circle(cx, cy, 64.0), grip);
        frame.fill(
            &m.circle(cx, cy, 52.0),
            m.vertical(cy - 52.0, cy + 52.0, CAP_DISH_TOP, CAP_DISH_BOTTOM),
        );
        if pressed {
            frame.fill(
                &m.circle(cx, cy, 74.0),
                Color {
                    a: 0.55,
                    ..self.accent
                },
            );
        }
        frame.stroke(
            &m.circle(cx, cy, 74.0),
            m.stroke(if pressed { self.accent } else { DARK_EDGE }, 2.5),
        );

        if dx.abs() > 0.06 || dy.abs() > 0.06 {
            frame.fill(&m.circle(cx, cy, 8.0), self.accent);
        }
    }
}

impl<Message> canvas::Program<Message> for ControllerView<'_> {
    type State = ();

    fn draw(
        &self,
        _: &(),
        renderer: &Renderer,
        _: &Theme,
        bounds: Rectangle,
        _: Cursor,
    ) -> Vec<Geometry> {
        let mut frame = Frame::new(renderer, bounds.size());
        let m = Mapper::fit(bounds.size());
        let input = self.input.copied().unwrap_or_default();
        let buttons = input.buttons;

        self.trigger_meters(&mut frame, &m, &input);
        self.shoulders(&mut frame, &m, &input);

        let outline = symmetric(&OUTLINE);
        let silhouette = Path::new(|b| m.smooth(b, &outline, true));
        frame.with_save(|frame| {
            frame.translate(Vector::new(0.0, m.s(22.0)));
            frame.fill(&silhouette, Color::from_rgba8(0, 0, 0, 0.35));
        });
        frame.fill(&silhouette, m.vertical(0.0, 600.0, CORE_TOP, CORE_BOTTOM));

        for mirror in [false, true] {
            let wing = Self::wing(&m, mirror);
            frame.fill(&wing, m.vertical(0.0, 980.0, SHELL_LIGHT, SHELL_SHADE));
            frame.stroke(&wing, m.stroke(SHELL_EDGE, 2.0));
        }
        frame.stroke(&silhouette, m.stroke(Color::from_rgba8(0, 0, 0, 0.6), 2.0));

        let lit = !self.gamepad && theme::relative_luminance(self.lightbar) > 0.002;
        for mirror in [false, true] {
            let strip = mirrored(&LIGHTBAR, mirror);
            let path = Path::new(|b| m.smooth(b, &strip, false));
            frame.stroke(&path, m.stroke(Color::from_rgb8(0x2A, 0x2C, 0x33), 8.0));
            if lit {
                for (width, alpha) in [(26.0, 0.12), (16.0, 0.3), (9.0, 0.7), (5.0, 1.0)] {
                    frame.stroke(
                        &path,
                        m.stroke(
                            Color {
                                a: alpha,
                                ..self.lightbar
                            },
                            width,
                        ),
                    );
                }
                frame.stroke(
                    &path,
                    m.stroke(
                        Color {
                            a: 0.7,
                            ..Color::WHITE
                        },
                        2.5,
                    ),
                );
            }
        }

        if !self.gamepad {
            self.dualsense_extras(&mut frame, &m, &input);
        }

        for (pressed, mirror) in [(buttons.create, false), (buttons.options, true)] {
            let x = if mirror { mirror_x(388.0) } else { 388.0 };
            let shape = m.centered(x, 76.0, 30.0, 50.0, 15.0);
            frame.fill(&shape, self.pressed_fill(pressed, DARK_KEY));
            frame.stroke(&shape, m.stroke(DARK_EDGE, 2.0));
        }

        self.dpad(&mut frame, &m, &input);
        self.face_buttons(&mut frame, &m, &input);
        self.stick(&mut frame, &m, LEFT_STICK, input.left_stick, buttons.l3);
        self.stick(&mut frame, &m, RIGHT_STICK, input.right_stick, buttons.r3);

        let ps = m.circle(CENTER_X, 388.0, 34.0);
        frame.fill(&ps, self.pressed_fill(buttons.ps, DARK_KEY));
        frame.stroke(
            &ps,
            m.stroke(if buttons.ps { self.accent } else { DARK_EDGE }, 2.5),
        );
        m.label(
            &mut frame,
            if self.gamepad { "H" } else { "PS" },
            (CENTER_X, 388.0),
            24.0,
            self.glyph(buttons.ps),
        );

        if self.edge {
            for (pressed, x) in [
                (buttons.left_function, 590.0),
                (buttons.right_function, 810.0),
            ] {
                let shape = m.centered(x, 540.0, 54.0, 22.0, 11.0);
                frame.fill(&shape, self.pressed_fill(pressed, DARK_KEY));
                frame.stroke(&shape, m.stroke(DARK_EDGE, 2.0));
            }
            for (pressed, x) in [
                (buttons.left_paddle, 150.0),
                (buttons.right_paddle, mirror_x(150.0)),
            ] {
                let shape = m.centered(x, 1010.0, 90.0, 24.0, 12.0);
                frame.fill(&shape, self.pressed_fill(pressed, DARK_KEY));
                frame.stroke(&shape, m.stroke(DARK_EDGE, 2.0));
            }
        }

        vec![frame.into_geometry()]
    }
}

impl<Message> canvas::Program<Message> for MotionGraph<'_> {
    type State = ();

    fn draw(
        &self,
        _: &(),
        renderer: &Renderer,
        _: &Theme,
        bounds: Rectangle,
        _: Cursor,
    ) -> Vec<Geometry> {
        let mut frame = Frame::new(renderer, bounds.size());
        let size = bounds.size();
        let mid = size.height / 2.0;
        let grid = Stroke::default()
            .with_color(theme::HAIRLINE)
            .with_width(1.0);

        for fraction in [0.0, 0.25, 0.5, 0.75, 1.0] {
            let y = size.height * fraction;
            frame.stroke(
                &Path::line(Point::new(0.0, y), Point::new(size.width, y)),
                grid,
            );
        }
        frame.fill_text(Text {
            content: format!("+{} {}", self.range, self.unit),
            position: Point::new(6.0, 4.0),
            color: theme::MIST,
            size: Pixels(11.0),
            font: theme::FONT,
            ..Default::default()
        });

        let step = size.width / (HISTORY - 1) as f32;
        let offset = HISTORY.saturating_sub(self.samples.len()) as f32 * step;
        for (axis, color) in theme::AXIS.into_iter().enumerate() {
            let line = Path::new(|b| {
                for (index, sample) in self.samples.iter().enumerate() {
                    let value = (sample[axis] / self.range).clamp(-1.0, 1.0);
                    let point = Point::new(offset + index as f32 * step, mid - value * mid * 0.95);
                    if index == 0 {
                        b.move_to(point);
                    } else {
                        b.line_to(point);
                    }
                }
            });
            frame.stroke(&line, Stroke::default().with_color(color).with_width(1.8));
        }

        vec![frame.into_geometry()]
    }
}

impl<Message> canvas::Program<Message> for Touchpad<'_> {
    type State = ();

    fn draw(
        &self,
        _: &(),
        renderer: &Renderer,
        _: &Theme,
        bounds: Rectangle,
        _: Cursor,
    ) -> Vec<Geometry> {
        let mut frame = Frame::new(renderer, bounds.size());
        let size = bounds.size();
        let scale =
            (size.width / f32::from(TOUCHPAD_WIDTH)).min(size.height / f32::from(TOUCHPAD_HEIGHT));
        let pad = Size::new(
            f32::from(TOUCHPAD_WIDTH) * scale,
            f32::from(TOUCHPAD_HEIGHT) * scale,
        );
        let origin = Point::new(
            (size.width - pad.width) / 2.0,
            (size.height - pad.height) / 2.0,
        );
        let map = |point: Point| Point::new(origin.x + point.x * scale, origin.y + point.y * scale);

        let clicked = self.input.is_some_and(|input| input.buttons.touchpad);
        frame.fill(
            &Path::rounded_rectangle(origin, pad, 14.0.into()),
            if clicked {
                Color::from_rgb8(0x2E, 0x31, 0x3A)
            } else {
                PAD_BLACK
            },
        );

        for (trail, finger) in self.trails.iter().zip(0..) {
            let color = if finger == 0 {
                self.accent
            } else {
                theme::AXIS[1]
            };
            for (pair, age) in trail.iter().zip(trail.iter().skip(1)).zip(1..) {
                let alpha = age as f32 / trail.len() as f32;
                frame.stroke(
                    &Path::line(map(*pair.0), map(*pair.1)),
                    Stroke::default()
                        .with_color(Color {
                            a: alpha * 0.8,
                            ..color
                        })
                        .with_width(4.0 * alpha),
                );
            }
        }

        if let Some(input) = self.input {
            for (point, finger) in input.touch.iter().zip(0..) {
                if !point.active {
                    continue;
                }
                let center = map(Point::new(f32::from(point.x), f32::from(point.y)));
                let color = if finger == 0 {
                    self.accent
                } else {
                    theme::AXIS[1]
                };
                frame.fill(&Path::circle(center, 18.0), Color { a: 0.3, ..color });
                frame.fill(&Path::circle(center, 8.0), Color::WHITE);
                frame.fill_text(Text {
                    content: format!("{}, {}", point.x, point.y),
                    position: Point::new(center.x + 22.0, center.y - 8.0),
                    color: Color::WHITE,
                    size: Pixels(12.0),
                    font: theme::FONT,
                    ..Default::default()
                });
            }
        }

        vec![frame.into_geometry()]
    }
}

impl<Message> canvas::Program<Message> for TriggerZones {
    type State = ();

    fn draw(
        &self,
        _: &(),
        renderer: &Renderer,
        _: &Theme,
        bounds: Rectangle,
        _: Cursor,
    ) -> Vec<Geometry> {
        let mut frame = Frame::new(renderer, bounds.size());
        let size = bounds.size();
        let gap = 4.0;
        let width = (size.width - gap * 9.0) / 10.0;

        for (zone, level) in self.levels.iter().enumerate() {
            let x = zone as f32 * (width + gap);
            frame.fill(
                &Path::rounded_rectangle(
                    Point::new(x, 0.0),
                    Size::new(width, size.height),
                    4.0.into(),
                ),
                theme::TRACK,
            );
            let height = size.height * level.clamp(0.0, 1.0);
            if height > 0.5 {
                frame.fill(
                    &Path::rounded_rectangle(
                        Point::new(x, size.height - height),
                        Size::new(width, height),
                        4.0.into(),
                    ),
                    Color {
                        a: 0.85,
                        ..self.accent
                    },
                );
            }
        }

        let x = size.width * self.pressed.clamp(0.0, 1.0);
        frame.stroke(
            &Path::line(Point::new(x, 0.0), Point::new(x, size.height)),
            Stroke::default().with_color(theme::TEXT).with_width(2.0),
        );

        vec![frame.into_geometry()]
    }
}
