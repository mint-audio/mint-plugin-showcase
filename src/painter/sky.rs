//! What is behind and above the garden: the time of day, the weather and two rows of hills.

use super::canvas::{hex, line, path, Canvas, Dice, Fill, Tint, WHITE};
use crate::garden::Weather;
use serde::{Deserialize, Serialize};
use tiny_skia::{BlendMode, Transform};

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Light {
    Dawn,
    Day,
    Dusk,
    Night,
}

impl Light {
    pub const ALL: [Self; 4] = [Self::Dawn, Self::Day, Self::Dusk, Self::Night];

    /// Of a minute of the day.
    pub fn at(minute: u32) -> Self {
        match minute / 60 {
            5..=7 => Self::Dawn,
            8..=17 => Self::Day,
            18..=20 => Self::Dusk,
            _ => Self::Night,
        }
    }

    /// The sky from top to bottom, then the far and the near hills.
    fn colors(self) -> [Tint; 5] {
        match self {
            Self::Dawn => [hex(0x7fa6d9), hex(0xf3c3b4), hex(0xfde6c4), hex(0xa9b7c9), hex(0x7fae8d)],
            Self::Day => [hex(0x4f9fe0), hex(0x9fd0f2), hex(0xe6f5fb), hex(0x93c3b9), hex(0x6cb37a)],
            Self::Dusk => [hex(0x4a4f96), hex(0xd9788c), hex(0xfbc78a), hex(0x7b6a9c), hex(0x5d8069)],
            Self::Night => [hex(0x0d1436), hex(0x243468), hex(0x44588f), hex(0x2b3d6b), hex(0x234a55)],
        }
    }
}

const HERE: Transform = Transform { sx: 1.0, kx: 0.0, ky: 0.0, sy: 1.0, tx: 0.0, ty: 0.0 };

/// Everything down to the meadow, which begins at about 0.56 of the height.
pub fn behind(on: &mut Canvas, light: Light, weather: Weather, dice: &mut Dice) {
    let (width, height) = on.size();
    let [mut top, mut middle, mut low, far, near] = light.colors();
    let grey = match weather {
        Weather::Sun | Weather::Wind => 0.0,
        Weather::Cloud => 0.38,
        Weather::Rain => 0.66,
    };
    let dull = if light == Light::Night { hex(0x2a3350) } else { hex(0x9aa8b8) };
    for tint in [&mut top, &mut middle, &mut low] {
        *tint = tint.mix(dull, grey);
    }
    let ground = height * 0.6;
    on.wash(Fill::Line([0.0, 0.0], [0.0, ground], vec![(0.0, top), (0.6, middle), (1.0, low)]), BlendMode::SourceOver);

    let clear = matches!(weather, Weather::Sun | Weather::Wind);
    if light == Light::Night {
        let stars = if clear { 130 } else { 26 };
        for _ in 0..stars {
            let (x, y, big) = (dice.part() * width, dice.part().powf(1.4) * ground * 0.85, dice.between(0.8, 2.4));
            on.ellipse(x, y, big, big, WHITE.fade(dice.between(0.35, 0.95)), HERE);
        }
    }
    if weather != Weather::Rain {
        sun_or_moon(on, light, if clear { 1.0 } else { 0.55 });
    }
    let clouds = match weather {
        Weather::Sun => 3,
        Weather::Wind => 4,
        Weather::Cloud => 8,
        Weather::Rain => 11,
    };
    for number in 0..clouds {
        let x = width * ((number as f32 + dice.between(0.1, 0.9)) / clouds as f32);
        let y = height * dice.between(0.07, 0.34);
        let big = width * dice.between(0.05, 0.1) * if weather == Weather::Wind { 1.2 } else { 1.0 };
        let tint = match light {
            Light::Night => hex(0x5a6a9a),
            Light::Dusk => hex(0xf6c3b2),
            Light::Dawn => hex(0xfff1e4),
            Light::Day => WHITE,
        };
        cloud(on, x, y, big, tint.mix(dull.dark(0.15), grey * 0.8), dice);
    }

    hills(on, 0.50, 0.075, far.mix(dull, grey * 0.5), low, dice);
    trees(on, 0.545, near.dark(0.16).mix(dull, grey * 0.4), dice);
    hills(on, 0.57, 0.045, near.mix(dull, grey * 0.35), near.light(0.2), dice);
}

fn sun_or_moon(on: &mut Canvas, light: Light, strong: f32) {
    let (width, height) = on.size();
    let (x, y, big, tint) = match light {
        Light::Dawn => (0.2, 0.42, 0.045, hex(0xfff0c2)),
        Light::Day => (0.13, 0.15, 0.045, hex(0xfff6cf)),
        Light::Dusk => (0.78, 0.44, 0.055, hex(0xffdf9a)),
        Light::Night => (0.78, 0.17, 0.04, hex(0xf6f1da)),
    };
    let (x, y, big) = (x * width, y * height, big * width);
    on.glow(x, y, big * 6.5, big * 6.5, tint.fade(0.5 * strong), HERE);
    on.glow(x, y, big * 2.2, big * 2.2, tint.fade(0.7 * strong), HERE);
    on.ellipse(x, y, big, big, line([x, y - big], [x, y + big], tint.light(0.5), tint).faded(strong.sqrt()), HERE);
    if light == Light::Night {
        for (dx, dy, part) in [(-0.35, -0.2, 0.2), (0.25, 0.3, 0.26), (0.35, -0.35, 0.13)] {
            on.ellipse(x + dx * big, y + dy * big, part * big, part * big, hex(0xd5cfb8).fade(0.5 * strong), HERE);
        }
    }
}

impl Fill {
    fn faded(self, part: f32) -> Self {
        let fade = |list: Vec<(f32, Tint)>| list.into_iter().map(|(at, tint)| (at, tint.fade(part))).collect();
        match self {
            Self::Flat(tint) => Self::Flat(tint.fade(part)),
            Self::Line(from, to, list) => Self::Line(from, to, fade(list)),
            Self::Round(middle, radius, list) => Self::Round(middle, radius, fade(list)),
        }
    }
}

pub fn cloud(on: &mut Canvas, x: f32, y: f32, big: f32, tint: Tint, dice: &mut Dice) {
    for (dx, dy, part) in [(-1.25, 0.22, 0.42), (-0.6, -0.04, 0.62), (0.15, -0.22, 0.78), (0.85, 0.0, 0.6), (1.4, 0.24, 0.38)] {
        let part = part * dice.between(0.88, 1.1);
        let (cx, cy, r) = (x + dx * big, y + dy * big, part * big);
        let shade = Fill::Line([0.0, y - big * 0.8], [0.0, y + big * 0.62], vec![(0.0, tint.light(0.5)), (0.6, tint), (1.0, tint.dark(0.1))]);
        on.ellipse(cx, cy, r, r * 0.74, shade.faded(0.92), HERE);
    }
}

fn hills(on: &mut Canvas, high: f32, wave: f32, tint: Tint, mist: Tint, dice: &mut Dice) {
    let (width, height) = on.size();
    let (high, wave) = (high * height, wave * height);
    let (one, two) = (dice.between(0.0, 6.0), dice.between(0.0, 6.0));
    let edge = |x: f32| high - wave * ((x * 5.2 + one).sin() * 0.6 + (x * 11.0 + two).sin() * 0.25);
    let shape = path(|pen| {
        pen.move_to(0.0, height);
        for step in 0..=60 {
            let part = step as f32 / 60.0;
            pen.line_to(part * width, edge(part));
        }
        pen.line_to(width, height);
        pen.close();
    });
    on.fill(&shape, line([0.0, high - wave], [0.0, high + height * 0.12], tint, tint.mix(mist, 0.45)), HERE);
}

fn trees(on: &mut Canvas, high: f32, tint: Tint, dice: &mut Dice) {
    let (width, height) = on.size();
    for _ in 0..26 {
        // In groups at the sides, so that the middle stays open.
        let side = dice.part();
        let x = width * if dice.part() < 0.5 { side * 0.3 } else { 1.0 - side * 0.3 };
        let big = height * dice.between(0.02, 0.042);
        let y = height * high - big * 0.2;
        if dice.part() < 0.45 {
            let shape = path(|pen| {
                pen.move_to(x, y - big * 2.3);
                pen.line_to(x + big * 0.62, y + big * 0.8);
                pen.line_to(x - big * 0.62, y + big * 0.8);
                pen.close();
            });
            on.fill(&shape, line([x - big, 0.0], [x + big, 0.0], tint.light(0.1), tint.dark(0.15)), HERE);
        } else {
            on.ellipse(x, y - big * 0.3, big * 0.85, big * 1.05, line([x, y - big], [x, y + big], tint.light(0.16), tint.dark(0.1)), HERE);
        }
    }
}

/// What falls and flies in front of the garden, and the light on all of it.
pub fn before(on: &mut Canvas, light: Light, weather: Weather, dice: &mut Dice) {
    let (width, height) = on.size();
    match light {
        Light::Night => {
            let clear = Fill::Line([0.0, height * 0.4], [0.0, height], vec![(0.0, hex(0xe6eaff)), (0.2, hex(0x95a2dc)), (1.0, hex(0x7f8cca))]);
            on.wash(clear, BlendMode::Multiply);
            for _ in 0..24 {
                let (x, y) = (dice.part() * width, height * dice.between(0.52, 0.95));
                on.glow(x, y, 15.0, 15.0, hex(0xf7f59a).fade(0.75), HERE);
                on.ellipse(x, y, 2.2, 2.2, hex(0xffffe0), HERE);
            }
        }
        Light::Dusk => on.wash(hex(0xffd2ad), BlendMode::Multiply),
        Light::Dawn => on.wash(hex(0xffeedd), BlendMode::Multiply),
        Light::Day => {}
    }
    match weather {
        Weather::Rain => {
            on.wash(hex(0xc3cddc), BlendMode::Multiply);
            for _ in 0..420 {
                let (x, y, long) = (dice.part() * width * 1.1, dice.part() * height, dice.between(16.0, 46.0));
                let drop = path(|pen| {
                    pen.move_to(x, y);
                    pen.line_to(x - long * 0.2, y + long);
                });
                on.stroke(&drop, hex(0xe9f3ff).fade(dice.between(0.2, 0.55)), dice.between(1.2, 2.4), HERE);
            }
        }
        Weather::Wind => {
            for _ in 0..16 {
                let (x, y, big) = (dice.part() * width, height * dice.between(0.3, 0.92), dice.between(5.0, 10.0));
                let tint = [hex(0xf2c14e), hex(0xe58e73), hex(0x9ccc7a), hex(0xf4e4ee)][(dice.roll() % 4) as usize];
                let at = HERE.pre_translate(x, y).pre_concat(Transform::from_rotate(dice.between(0.0, 360.0)));
                on.ellipse(0.0, 0.0, big, big * 0.42, tint, at);
            }
        }
        Weather::Sun | Weather::Cloud => {}
    }
}
