//! The garden itself: a bed with three rows, and the bouquet.

use super::{
    canvas::{hex, line, path, Canvas, Dice, Fill, Tint, WHITE},
    flower::{self, Look},
    sky::{self, Light},
};
use crate::garden::{Weather, BED};
use serde::{Deserialize, Serialize};
use tiny_skia::Transform;

pub const WIDTH: f32 = 1600.0;
pub const HEIGHT: f32 = 1000.0;

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct Bed {
    pub light: Light,
    pub weather: Weather,
    /// How much the plants lean, 0 to 10.
    pub wind: u32,
    pub plants: Vec<Look>,
}

/// Where plant `number` of `count` stands: its foot, and how high a plant in full bloom is there.
pub fn place(number: usize, count: usize) -> (f32, f32, f32) {
    // Three rows, the one in front the shortest if they can't be even.
    let count = count.clamp(1, BED);
    let front = if count < 4 { count } else { count.div_ceil(3) };
    let back = if count < 7 { count - front } else { (count - front) / 2 };
    let middle = count - front - back;
    let (row, at, of) = if number < back {
        (0, number, back)
    } else if number < back + middle {
        (1, number - back, middle)
    } else {
        (2, number - back - middle, front)
    };
    let (y, high, wide, shift) = [(0.685, 255.0, 0.66, -0.055), (0.785, 315.0, 0.70, 0.058), (0.905, 385.0, 0.76, 0.0)][row];
    let part = if of == 1 { 0.5 } else { (at as f32 + 0.5) / of as f32 };
    (WIDTH * (0.5 + (part - 0.5) * wide + shift), HEIGHT * y, high)
}

/// The part of the picture where a tap means this plant: x, y, width and height from 0 to 1.
pub fn spot(number: usize, count: usize, look: &Look) -> [f64; 4] {
    let (x, y, high) = place(number, count);
    let tall = high * [0.3, 0.42, 0.8, 1.05, 1.15][look.stage as usize];
    let wide = high * 0.62;
    let (left, top) = ((x - wide / 2.0).max(0.0), (y - tall).max(0.0));
    let part = |value: f32, of: f32| (f64::from(value / of) * 1000.0).round() / 1000.0;
    [part(left, WIDTH), part(top, HEIGHT), part(wide.min(WIDTH - left), WIDTH), part((tall + high * 0.08).min(HEIGHT - top), HEIGHT)]
}

pub fn paint(bed: &Bed) -> Canvas {
    let mut on = Canvas::new(WIDTH as u32, HEIGHT as u32);
    let mut dice = Dice::new(7);
    sky::behind(&mut on, bed.light, bed.weather, &mut dice);
    meadow(&mut on, &mut dice);
    soil(&mut on, &mut dice);
    let here = Transform::identity();
    let gust = bed.wind as f32 * if bed.weather == Weather::Wind { 3.0 } else { 1.0 };
    for (number, look) in bed.plants.iter().take(BED).enumerate() {
        let (x, y, high) = place(number, bed.plants.len());
        on.glow(x + high * 0.1, y + 3.0, high * 0.27, high * 0.07, hex(0x120a18).fade(0.5), here);
        mound(&mut on, x, y, high);
        flower::draw(&mut on, here.pre_translate(x, y).pre_scale(high / 100.0, high / 100.0), look, gust, 1.0);
    }
    grass(&mut on, &mut dice);
    sky::before(&mut on, bed.light, bed.weather, &mut dice);
    on
}

const GRASS: [Tint; 4] = [hex(0x7cc06a), hex(0x64ad5c), hex(0x549c53), hex(0x8ccb74)];

fn meadow(on: &mut Canvas, dice: &mut Dice) {
    let here = Transform::identity();
    let shape = path(|pen| {
        pen.move_to(0.0, 596.0);
        pen.cubic_to(420.0, 556.0, 1100.0, 590.0, 1600.0, 566.0);
        pen.line_to(1600.0, 1000.0);
        pen.line_to(0.0, 1000.0);
        pen.close();
    });
    on.fill(&shape, Fill::Line([0.0, 570.0], [0.0, 1000.0], vec![(0.0, hex(0x9ed37f)), (0.35, hex(0x74bb66)), (1.0, hex(0x3f8a4b))]), here);
    for _ in 0..90 {
        let (x, y) = (dice.part() * WIDTH, dice.between(610.0, 1000.0));
        on.glow(x, y, 70.0, 13.0, GRASS[(dice.roll() % 4) as usize].fade(0.3), here);
    }
    // Small flowers of the meadow, smaller further away.
    for _ in 0..70 {
        let y = dice.between(606.0, 990.0);
        let (x, big) = (dice.part() * WIDTH, 1.4 + (y - 600.0) / 130.0);
        let tint = [WHITE, hex(0xf7e28a), hex(0xf3c5d8)][(dice.roll() % 3) as usize];
        on.ellipse(x, y, big, big * 0.8, tint.fade(0.9), here);
    }
}

fn soil(on: &mut Canvas, dice: &mut Dice) {
    let here = Transform::identity();
    let shape = |grow: f32| {
        path(|pen| {
            let (left, right, top, low) = (150.0 - grow, 1450.0 + grow, 628.0 - grow * 0.5, 966.0 + grow * 0.6);
            pen.move_to(left + 150.0, top + 14.0);
            pen.cubic_to(560.0, top - 14.0, 1060.0, top - 10.0, right - 150.0, top + 10.0);
            pen.cubic_to(right + 10.0, top + 90.0, right + 60.0, low - 60.0, right - 60.0, low - 14.0);
            pen.cubic_to(1100.0, low + 20.0, 480.0, low + 18.0, left + 50.0, low - 10.0);
            pen.cubic_to(left - 70.0, low - 70.0, left - 10.0, top + 90.0, left + 150.0, top + 14.0);
            pen.close();
        })
    };
    on.fill(&shape(16.0), hex(0x2f6b3c).fade(0.45), here.pre_translate(0.0, 8.0));
    on.fill(&shape(4.0), hex(0x4d3021), here.pre_translate(0.0, 4.0));
    on.fill(&shape(0.0), Fill::Line([0.0, 625.0], [0.0, 970.0], vec![(0.0, hex(0x9a6b4a)), (0.5, hex(0x7d5238)), (1.0, hex(0x5f3b29))]), here);
    for y in [700.0_f32, 800.0, 918.0] {
        let wide = 420.0 + (y - 700.0) * 0.75;
        on.glow(800.0, y, wide, 22.0, hex(0xb98a63).fade(0.5), here);
        on.glow(800.0, y + 34.0, wide, 16.0, hex(0x3c2318).fade(0.4), here);
    }
    for _ in 0..420 {
        let (part, y) = (dice.part(), dice.between(648.0, 948.0));
        let wide = 500.0 + (y - 648.0) * 0.36;
        let x = 800.0 + (part * 2.0 - 1.0) * wide;
        let tint = if dice.part() < 0.5 { hex(0xb88c68) } else { hex(0x472a1d) };
        on.ellipse(x, y, dice.between(1.6, 4.6), dice.between(1.2, 2.8), tint.fade(0.5), here);
    }
}

fn mound(on: &mut Canvas, x: f32, y: f32, high: f32) {
    let (wide, tall) = (high * 0.17, high * 0.05);
    on.ellipse(x, y + tall * 0.4, wide, tall, line([0.0, y - tall], [0.0, y + tall * 1.4], hex(0xa1734f), hex(0x5a3827)), Transform::identity());
}

/// The tufts in front.
fn grass(on: &mut Canvas, dice: &mut Dice) {
    for _ in 0..230 {
        let x = dice.part() * WIDTH;
        // Less in the middle, where people look.
        let far = ((x - 800.0) / 800.0).abs();
        let y = 1004.0 - far * far * 34.0 * dice.part();
        let (tall, lean) = (dice.between(16.0, 34.0) + far * 34.0 * dice.part(), dice.between(-13.0, 15.0));
        let blade = path(|pen| {
            pen.move_to(x - 3.6, y);
            pen.quad_to(x + lean * 0.2, y - tall * 0.6, x + lean, y - tall);
            pen.quad_to(x + lean * 0.4 + 4.0, y - tall * 0.5, x + 3.6, y);
            pen.close();
        });
        let tint = GRASS[(dice.roll() % 4) as usize].dark(0.12);
        on.fill(&blade, line([0.0, y], [0.0, y - tall], tint.dark(0.3), tint.light(0.1)), Transform::identity());
    }
}

/// A soft place in the plant's own colour.
pub fn backdrop(on: &mut Canvas, tint: Tint, dice: &mut Dice) {
    let (width, height) = on.size();
    let here = Transform::identity();
    let soft = Fill::Line([0.0, 0.0], [width * 0.35, height], vec![(0.0, tint.light(0.8)), (0.6, tint.turn(0.04).light(0.62)), (1.0, tint.turn(0.07).light(0.4))]);
    on.wash(soft, tiny_skia::BlendMode::SourceOver);
    on.glow(width * 0.5, height * 0.4, width * 0.55, height * 0.52, WHITE.fade(0.65), here);
    for _ in 0..12 {
        let (x, y, big) = (dice.part() * width, dice.part() * height, dice.between(0.03, 0.1) * width);
        on.ellipse(x, y, big, big, WHITE.fade(dice.between(0.07, 0.2)), here);
    }
}

pub fn portrait(look: &Look) -> Canvas {
    let mut on = Canvas::new(800, 800);
    let mut dice = Dice::new(look.seed.into());
    let here = Transform::identity();
    let tint = Tint::read(&look.color).petal();
    backdrop(&mut on, if look.asleep { tint.asleep() } else { tint }, &mut dice);
    let low = path(|pen| {
        pen.move_to(0.0, 716.0);
        pen.cubic_to(240.0, 664.0, 560.0, 670.0, 800.0, 722.0);
        pen.line_to(800.0, 800.0);
        pen.line_to(0.0, 800.0);
        pen.close();
    });
    on.fill(&low, Fill::Line([0.0, 670.0], [0.0, 800.0], vec![(0.0, hex(0x8ac774)), (1.0, hex(0x4c9553))]), here);
    on.ellipse(400.0, 708.0, 150.0, 27.0, line([0.0, 680.0], [0.0, 735.0], hex(0x9d6f4d), hex(0x5a3827)), here);
    on.glow(420.0, 706.0, 130.0, 20.0, hex(0x1d1018).fade(0.5), here);
    let (big, head) = match look.stage as usize {
        0 => (15.0, 1.0),
        1 => (13.0, 1.0),
        2 => (7.4, 1.15),
        3 => (5.9, 1.3),
        _ => (5.5, 1.18),
    };
    flower::draw(&mut on, here.pre_translate(400.0, 702.0).pre_scale(big, big), look, if look.asleep { -8.0 } else { 0.0 }, head);
    for _ in 0..26 {
        let (x, tall, lean) = (dice.part() * 800.0, dice.between(14.0, 40.0), dice.between(-10.0, 10.0));
        let blade = path(|pen| {
            pen.move_to(x - 4.0, 802.0);
            pen.quad_to(x + lean * 0.3, 790.0 - tall * 0.5, x + lean, 784.0 - tall);
            pen.quad_to(x + lean * 0.4 + 5.0, 790.0 - tall * 0.4, x + 4.0, 802.0);
            pen.close();
        });
        on.fill(&blade, GRASS[(dice.roll() % 4) as usize].dark(0.1), here);
    }
    on
}

pub fn bouquet(flowers: &[Look]) -> Canvas {
    let mut on = Canvas::new(1000, 1000);
    let here = Transform::identity();
    let lead = flowers.first().map_or(hex(0xe59aa8), |look| Tint::read(&look.color).petal());
    backdrop(&mut on, lead, &mut Dice::new(3));
    on.glow(520.0, 925.0, 250.0, 34.0, hex(0x24122a).fade(0.35), here);
    let paper = |left: f32, right: f32, top: f32| {
        path(|pen| {
            pen.move_to(500.0 - 46.0, 905.0);
            pen.line_to(500.0 - left, top);
            pen.quad_to(500.0 - left * 0.4, top + 36.0, 500.0, top - 22.0);
            pen.quad_to(500.0 + right * 0.4, top + 40.0, 500.0 + right, top + 6.0);
            pen.line_to(500.0 + 46.0, 905.0);
            pen.quad_to(500.0, 928.0, 500.0 - 46.0, 905.0);
            pen.close();
        })
    };
    let sheet = hex(0xf6ead7);
    on.fill(&paper(300.0, 292.0, 470.0), line([200.0, 0.0], [800.0, 0.0], sheet.dark(0.2), sheet.dark(0.1)), here);
    // Outside first, the best one last and in the middle.
    let turns = [0.0, -0.52, 0.52, -0.27, 0.27, -0.78, 0.78];
    let tall = [6.3, 5.6, 5.6, 6.6, 6.6, 4.7, 4.7];
    for number in [5, 6, 1, 2, 3, 4, 0] {
        let Some(look) = flowers.get(number) else { continue };
        let at = here.pre_translate(500.0, 800.0).pre_concat(Transform::from_rotate(turns[number] * 57.3));
        let big = tall[number] * if number == 0 { 0.92 } else { 1.0 };
        flower::draw(&mut on, at.pre_scale(big, big), look, 0.0, if flowers.len() < 4 { 1.45 } else { 1.22 });
    }
    on.fill(&paper(236.0, 262.0, 612.0), Fill::Line([240.0, 600.0], [760.0, 900.0], vec![(0.0, sheet), (0.48, sheet.light(0.4)), (0.52, sheet.dark(0.05)), (1.0, sheet.dark(0.16))]), here);
    for (x, round) in [(-190.0, 0.0), (-96.0, 0.0), (104.0, 0.0), (206.0, 0.0)] {
        let fold = path(|pen| {
            pen.move_to(500.0 + x, 636.0);
            pen.line_to(500.0 + x * 0.2 + round, 890.0);
        });
        on.stroke(&fold, sheet.dark(0.3).fade(0.3), 2.0, here);
    }
    let ribbon = lead.dark(0.12);
    let band = path(|pen| {
        pen.move_to(424.0, 806.0);
        pen.quad_to(500.0, 828.0, 578.0, 806.0);
        pen.line_to(572.0, 840.0);
        pen.quad_to(500.0, 862.0, 431.0, 840.0);
        pen.close();
    });
    on.fill(&band, line([420.0, 0.0], [580.0, 0.0], ribbon.light(0.2), ribbon.dark(0.2)), here);
    for side in [-1.0_f32, 1.0] {
        let at = here.pre_translate(500.0, 832.0).pre_scale(side, 1.0);
        let tail = path(|pen| {
            pen.move_to(0.0, 0.0);
            pen.quad_to(40.0, 50.0, 34.0, 112.0);
            pen.line_to(56.0, 98.0);
            pen.line_to(74.0, 108.0);
            pen.quad_to(70.0, 40.0, 10.0, -8.0);
            pen.close();
        });
        on.fill(&tail, ribbon.dark(0.16), at);
        let bow = path(|pen| {
            pen.move_to(0.0, 0.0);
            pen.cubic_to(30.0, -62.0, 104.0, -58.0, 98.0, -8.0);
            pen.cubic_to(94.0, 34.0, 34.0, 26.0, 0.0, 0.0);
            pen.close();
        });
        on.fill(&bow, line([0.0, -50.0], [60.0, 30.0], ribbon.light(0.28), ribbon), at);
    }
    on.ellipse(500.0, 831.0, 17.0, 16.0, line([0.0, 815.0], [0.0, 847.0], ribbon.light(0.3), ribbon.dark(0.1)), here);
    on
}
