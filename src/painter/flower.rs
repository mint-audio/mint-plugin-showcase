//! One plant: six shapes of flowers, five stages, with or without a golden rim, awake or asleep.
//! It is drawn upwards from its foot at 0, 0; a plant in full bloom is about 100 high.

use super::canvas::{hex, line, path, Canvas, Dice, Fill, Tint, GOLD, WHITE};
use crate::garden::{Shape, Stage};
use serde::{Deserialize, Serialize};
use std::f32::consts::TAU;
use tiny_skia::{Path, Transform};

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct Look {
    pub shape: Shape,
    pub stage: Stage,
    /// `#rrggbb`, of the song's cover.
    pub color: String,
    pub golden: bool,
    pub asleep: bool,
    /// Makes two plants of the same kind differ a little.
    pub seed: u32,
}

struct Plant<'a> {
    on: &'a mut Canvas,
    petal: Tint,
    green: Tint,
    rim: Option<Tint>,
    dice: Dice,
}

/// `lean`: how far the top is to the side. `head`: the size of the flower, usually 1.
pub fn draw(on: &mut Canvas, at: Transform, look: &Look, lean: f32, head: f32) {
    let mut petal = Tint::read(&look.color).petal();
    let mut dice = Dice::new(look.seed.into());
    let mut green = hex(0x4f9a4a).mix(hex(0x2f8f6b), dice.part());
    if look.asleep {
        (petal, green) = (petal.asleep(), green.asleep());
    }
    let rim = look.golden.then_some(if look.asleep { GOLD.asleep() } else { GOLD });
    let lean = lean + dice.between(-5.0, 5.0);
    let mut plant = Plant { on, petal, green, rim, dice };
    match look.stage {
        Stage::Seed => plant.seed(at),
        Stage::Sprout => plant.sprout(at, look.asleep),
        Stage::Bud => {
            let top = plant.stem(at, 62.0, lean * 0.7, look.asleep, 2);
            plant.bud(top, head);
        }
        Stage::Flower => {
            let top = plant.stem(at, 78.0, lean, look.asleep, 3);
            plant.head(top, look.shape, 21.0 * head);
        }
        Stage::Bloom => {
            for (side, high, big) in [(-19.0, 60.0, 12.5), (20.0, 70.0, 14.0)] {
                let top = plant.stem(at, high, lean * 0.6 + side, look.asleep, 1);
                plant.head(top, look.shape, big * head);
            }
            let top = plant.stem(at, 90.0, lean, look.asleep, 3);
            plant.head(top, look.shape, 23.0 * head);
        }
    }
}

/// A petal that starts at 0, 0 and points up.
fn petal(long: f32, wide: f32, tip: f32) -> Path {
    path(|pen| {
        pen.move_to(0.0, 0.0);
        pen.cubic_to(wide * 0.75, -long * 0.25, wide * 1.1, -long * tip, 0.0, -long);
        pen.cubic_to(-wide * 1.1, -long * tip, -wide * 0.75, -long * 0.25, 0.0, 0.0);
        pen.close();
    })
}

fn turned(at: Transform, round: f32) -> Transform {
    at.pre_concat(Transform::from_rotate(round * 360.0))
}

impl Plant<'_> {
    fn seed(&mut self, at: Transform) {
        // A crack in the earth with the tip of something green.
        self.on.glow(0.0, -0.5, 9.0, 3.4, hex(0x2a1a12).fade(0.5), at);
        let (petal, green) = (self.petal, self.green);
        self.on.ellipse(0.0, -2.6, 4.6, 3.6, line([0.0, -6.0], [0.0, 1.0], petal.light(0.25), petal.dark(0.35)), at);
        self.on.ellipse(-1.3, -4.0, 1.2, 0.8, WHITE.fade(0.45), at);
        let tip = path(|pen| {
            pen.move_to(0.4, -5.5);
            pen.quad_to(0.6, -10.0, 4.4, -11.5);
        });
        self.on.stroke(&tip, green.light(0.2), 1.6, at);
        if let Some(rim) = self.rim {
            self.on.glow(0.0, -4.0, 12.0, 9.0, rim.fade(0.4), at);
        }
    }

    fn sprout(&mut self, at: Transform, asleep: bool) {
        let top = self.stem(at, 22.0, 2.0, asleep, 0);
        for (round, long) in [(-0.17, 17.0), (0.15, 15.0)] {
            self.leaf(turned(top, round), long, 6.2);
        }
        let tip = self.petal;
        self.on.ellipse(0.0, -2.0, 2.2, 3.0, tip, top);
        if let Some(rim) = self.rim {
            self.on.glow(0.0, -4.0, 18.0, 14.0, rim.fade(0.35), top);
        }
    }

    /// Grows a stem with leaves and says where its top is, with up along the stem.
    fn stem(&mut self, at: Transform, high: f32, lean: f32, asleep: bool, leaves: usize) -> Transform {
        // Two handles, so that one that sleeps can hang its head.
        let (one, two, end) = if asleep {
            ([0.0, -high * 0.62], [lean + 4.0, -high * 1.02], [lean + 17.0, -high * 0.66])
        } else {
            ([lean * -0.12, -high * 0.36], [lean * 0.45, -high * 0.7], [lean, -high])
        };
        let curve = path(|pen| {
            pen.move_to(0.0, 0.0);
            pen.cubic_to(one[0], one[1], two[0], two[1], end[0], end[1]);
        });
        let green = self.green;
        self.on.stroke(&curve, green.dark(0.25), 2.9, at);
        self.on.stroke(&curve, green.light(0.12), 1.5, at.pre_translate(-0.45, -0.2));
        let on_curve = |part: f32| -> [f32; 2] {
            let rest = 1.0 - part;
            let weights = [3.0 * rest * rest * part, 3.0 * rest * part * part, part * part * part];
            [0, 1].map(|axis| weights[0] * one[axis] + weights[1] * two[axis] + weights[2] * end[axis])
        };
        for number in 0..leaves {
            let place = on_curve(0.16 + number as f32 * 0.17 + self.dice.between(0.0, 0.05));
            let side = if number % 2 == 0 { 1.0 } else { -1.0 };
            let round = side * (if asleep { 0.3 } else { 0.16 } + self.dice.between(0.0, 0.05));
            let long = (27.0 - number as f32 * 5.0) * (high / 80.0).min(1.0);
            self.leaf(turned(at.pre_translate(place[0], place[1]), round), long, long * 0.27);
        }
        // The end of the curve points away from its second handle.
        let round = (end[0] - two[0]).atan2(two[1] - end[1]) / TAU;
        turned(at.pre_translate(end[0], end[1]), round)
    }

    fn leaf(&mut self, at: Transform, long: f32, wide: f32) {
        let green = self.green;
        let shape = path(|pen| {
            pen.move_to(0.0, 0.0);
            pen.cubic_to(wide, -long * 0.2, wide * 1.15, -long * 0.6, wide * 0.15, -long);
            pen.cubic_to(-wide * 0.75, -long * 0.7, -wide * 0.8, -long * 0.25, 0.0, 0.0);
            pen.close();
        });
        self.on.fill(&shape, line([-wide, 0.0], [wide, -long], green.dark(0.22), green.light(0.24)), at);
        let rib = path(|pen| {
            pen.move_to(0.0, 0.0);
            pen.quad_to(wide * 0.3, -long * 0.5, wide * 0.14, -long * 0.92);
        });
        self.on.stroke(&rib, green.light(0.45).fade(0.6), 0.55, at);
    }

    fn bud(&mut self, at: Transform, big: f32) {
        let at = at.pre_scale(big, big).pre_translate(0.0, 3.0);
        let (tint, green) = (self.petal, self.green);
        for (round, shade) in [(-0.035, 0.22), (0.035, 0.12), (0.0, 0.0)] {
            let shape = petal(23.0, 7.4, 0.62);
            self.on.fill(&shape, line([0.0, 0.0], [0.0, -23.0], tint.dark(shade + 0.2), tint.light(0.24 - shade)), turned(at, round));
            self.rim(&shape, turned(at, round), 0.8);
        }
        for round in [-0.075, 0.075, 0.0] {
            let shape = petal(12.5, 4.2, 0.45);
            self.on.fill(&shape, line([0.0, 0.0], [0.0, -12.0], green.dark(0.2), green.light(0.22)), turned(at, round));
        }
    }

    fn rim(&mut self, shape: &Path, at: Transform, wide: f32) {
        if let Some(rim) = self.rim {
            self.on.stroke(shape, rim, wide, at);
        }
    }

    fn head(&mut self, at: Transform, shape: Shape, big: f32) {
        // Drawn for a size of 20.
        let at = at.pre_scale(big / 20.0, big / 20.0);
        if let Some(rim) = self.rim {
            self.on.glow(0.0, 0.0, 34.0, 34.0, rim.light(0.3).fade(0.42), at);
        }
        match shape {
            Shape::Daisy => self.daisy(at),
            Shape::Tulip => self.tulip(at),
            Shape::Rose => self.rose(at),
            Shape::Bell => self.bell(at),
            Shape::Star => self.star(at),
            Shape::Puff => self.puff(at),
        }
    }

    fn ring(&mut self, at: Transform, count: usize, start: f32, shape: &Path, fill: &Fill, wide: f32) {
        for number in 0..count {
            let at = turned(at, (number as f32 + start) / count as f32);
            self.on.fill(shape, fill.clone(), at);
            self.rim(shape, at, wide);
        }
    }

    fn middle(&mut self, at: Transform, big: f32) {
        let warm = hex(0xf2b43c);
        self.on.ellipse(0.0, 0.6, big * 1.08, big * 1.08, self.petal.dark(0.45).fade(0.5), at);
        let round = Fill::Round([0.0, 0.0], big, vec![(0.0, warm.light(0.35)), (0.6, warm), (1.0, hex(0xa8601c))]);
        self.on.ellipse(0.0, 0.0, big, big, round, at);
        for number in 1..26 {
            let (far, round) = ((number as f32 / 26.0).sqrt() * big * 0.86, number as f32 * 0.381_966 * TAU);
            self.on.ellipse(round.cos() * far, round.sin() * far, 0.5, 0.5, hex(0x8a4a14).fade(0.6), at);
        }
    }

    fn daisy(&mut self, at: Transform) {
        let tint = self.petal;
        let (back, front) = (petal(21.5, 4.6, 0.82), petal(19.0, 4.2, 0.82));
        self.ring(at, 13, 0.5, &back, &line([0.0, -4.0], [0.0, -21.0], tint.dark(0.34), tint.dark(0.06)), 0.7);
        self.ring(at, 13, 0.0, &front, &line([0.0, -4.0], [0.0, -19.0], tint.dark(0.14), tint.light(0.4)), 0.7);
        self.middle(at, 6.6);
    }

    fn tulip(&mut self, at: Transform) {
        let at = at.pre_translate(0.0, 8.0);
        let tint = self.petal;
        let sides = [(-0.045, 30.0, 10.0, 0.32), (0.045, 30.0, 10.0, 0.32), (0.0, 31.0, 9.0, 0.24), (-0.1, 27.0, 9.5, 0.12), (0.1, 27.0, 9.5, 0.12), (0.0, 25.0, 12.5, 0.0)];
        for (round, long, wide, shade) in sides {
            let shape = petal(long, wide, 0.66);
            let fill = Fill::Line([0.0, 0.0], [0.0, -long], vec![(0.0, tint.dark(0.2 + shade)), (0.55, tint.dark(shade)), (1.0, tint.light(0.36 - shade))]);
            self.on.fill(&shape, fill, turned(at, round));
            self.rim(&shape, turned(at, round), 0.8);
        }
        let shine = petal(17.0, 3.0, 0.6);
        self.on.fill(&shine, WHITE.fade(0.2), at.pre_translate(-3.5, -4.0));
    }

    fn rose(&mut self, at: Transform) {
        let tint = self.petal;
        for (number, (far, big, count)) in [(11.5, 9.6, 8), (8.6, 8.4, 7), (5.8, 6.8, 6), (3.2, 5.2, 5)].into_iter().enumerate() {
            let depth = number as f32 * 0.1;
            for petal in 0..count {
                let at = turned(at, (petal as f32 + number as f32 * 0.43) / count as f32).pre_translate(0.0, -far);
                let round = Fill::Round(
                    [0.0, -big * 0.15],
                    big * 1.15,
                    vec![(0.0, tint.dark(0.12 + depth)), (0.62, tint.dark(depth)), (0.9, tint.light(0.42 - depth)), (1.0, tint.light(0.3 - depth))],
                );
                self.on.ellipse(0.0, 1.0, big * 1.02, big * 0.94, tint.dark(0.5 + depth / 2.0).fade(0.35), at);
                if let Some(shape) = super::canvas::oval(0.0, 0.0, big, big * 0.9) {
                    self.on.fill(&shape, round, at);
                    self.rim(&shape, at, 0.6);
                }
            }
        }
        let heart = path(|pen| {
            pen.move_to(-2.6, 0.4);
            pen.cubic_to(-2.4, -3.4, 2.8, -3.2, 2.5, 0.2);
            pen.cubic_to(2.2, 2.6, -1.2, 2.2, -0.9, 0.2);
            pen.quad_to(-0.4, -1.2, 1.0, -0.4);
        });
        self.on.ellipse(0.0, 0.0, 4.2, 4.0, tint.dark(0.3), at);
        self.on.stroke(&heart, self.rim.unwrap_or(tint.light(0.3)), 0.9, at);
    }

    fn bell(&mut self, at: Transform) {
        let (tint, green) = (self.petal, self.green);
        let at = at.pre_translate(0.0, 7.0);
        for (x, y, big) in [(-13.0, -3.0, 0.82), (13.5, -5.0, 0.86), (-7.5, -15.0, 0.74), (8.0, -17.5, 0.7), (0.0, -24.0, 0.6), (0.5, 0.5, 1.0)] {
            let twig = path(|pen| {
                pen.move_to(0.0, -4.0);
                pen.quad_to(x * 0.4, y - 9.0, x, y - 4.5);
            });
            self.on.stroke(&twig, green.light(0.05), 1.1, at);
            let at = at.pre_translate(x, y - 4.0).pre_scale(big, big).pre_concat(Transform::from_rotate(-x * 0.9));
            let shape = path(|pen| {
                pen.move_to(0.0, -1.0);
                pen.cubic_to(7.0, -1.0, 6.0, 8.0, 10.0, 13.5);
                pen.quad_to(7.4, 12.6, 5.6, 15.8);
                pen.quad_to(3.4, 12.9, 0.0, 16.6);
                pen.quad_to(-3.4, 12.9, -5.6, 15.8);
                pen.quad_to(-7.4, 12.6, -10.0, 13.5);
                pen.cubic_to(-6.0, 8.0, -7.0, -1.0, 0.0, -1.0);
                pen.close();
            });
            self.on.ellipse(0.0, 17.0, 1.7, 1.9, hex(0xf2c14e), at);
            let fill = Fill::Line([-8.0, 0.0], [9.0, 14.0], vec![(0.0, tint.light(0.38)), (0.5, tint), (1.0, tint.dark(0.28))]);
            self.on.fill(&shape, fill, at);
            self.rim(&shape, at, 0.9);
            self.on.ellipse(0.0, -1.0, 3.4, 2.2, green, at);
        }
    }

    fn star(&mut self, at: Transform) {
        let tint = self.petal;
        let shape = petal(24.0, 7.6, 0.42);
        self.ring(at, 3, 0.5, &shape, &line([0.0, 0.0], [0.0, -24.0], tint.dark(0.36), tint.light(0.06)), 0.8);
        self.ring(at, 3, 0.0, &shape, &line([0.0, 0.0], [0.0, -24.0], tint.dark(0.22), tint.light(0.36)), 0.8);
        for number in 0..6 {
            let at = turned(at, number as f32 / 6.0);
            let streak = petal(15.0, 1.5, 0.5);
            self.on.fill(&streak, tint.light(0.72).fade(0.75), at.pre_translate(0.0, -3.0));
            for (x, y) in [(-2.0, -8.0), (1.9, -10.5), (-1.2, -13.0), (1.3, -6.5)] {
                self.on.ellipse(x, y, 0.5, 0.5, tint.dark(0.5).fade(0.7), at);
            }
        }
        self.on.ellipse(0.0, 0.0, 3.2, 3.2, hex(0xbfd874), at);
        for number in 0..6 {
            let at = turned(at, (number as f32 + 0.5) / 6.0);
            let thread = path(|pen| {
                pen.move_to(0.0, 0.0);
                pen.quad_to(1.5, -5.0, 0.2, -9.0);
            });
            self.on.stroke(&thread, hex(0xe9f0c4), 0.6, at);
            self.on.ellipse(0.2, -9.4, 1.6, 0.9, hex(0xb5601d), at);
        }
    }

    fn puff(&mut self, at: Transform) {
        let tint = self.petal;
        let ball = Fill::Round([0.0, 0.0], 20.0, vec![(0.0, tint.dark(0.25)), (1.0, tint.dark(0.5))]);
        self.on.ellipse(0.0, 0.0, 17.0, 17.0, ball, at);
        // Little flowers on a ball, those in front last.
        let count = 92;
        let mut places: Vec<[f32; 3]> = (0..count)
            .map(|number| {
                let y = 1.0 - 2.0 * (number as f32 + 0.5) / count as f32;
                let (far, round) = ((1.0 - y * y).sqrt(), number as f32 * 0.381_966 * TAU);
                [round.cos() * far, y, round.sin() * far]
            })
            .filter(|place| place[2] > -0.35)
            .collect();
        places.sort_by(|one, two| one[2].total_cmp(&two[2]));
        for (number, [x, y, z]) in places.into_iter().enumerate() {
            let light = (z * 0.45 - y * 0.35 - x * 0.2 + 0.1).clamp(-0.3, 0.75);
            let shade = if light < 0.0 { tint.dark(-light) } else { tint.light(light * 0.75) };
            let shade = if number % 3 == 0 { shade.turn(0.03) } else { shade };
            let at = turned(at.pre_translate(x * 18.5, y * 18.5), number as f32 * 0.13).pre_scale(1.0 - (1.0 - z) * 0.25, 1.0);
            for leaf in 0..4 {
                let at = turned(at, leaf as f32 / 4.0);
                self.on.ellipse(0.0, -1.95, 1.65, 2.1, shade, at);
            }
            self.on.ellipse(0.0, 0.0, 0.85, 0.85, self.rim.unwrap_or(shade.light(0.6)), at);
        }
        if let Some(rim) = self.rim {
            if let Some(round) = super::canvas::oval(0.0, 0.0, 21.8, 21.8) {
                self.on.stroke(&round, rim.fade(0.75), 0.8, at);
            }
        }
    }
}
