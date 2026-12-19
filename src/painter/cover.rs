//! The pictures of Garden Sounds.

use super::{
    bed::{self, Bed},
    canvas::{hex, line, path, Canvas, Dice, Fill, Tint, WHITE},
    flower::{self, Look},
    sky::{self, Light},
};
use crate::garden::{Shape, Stage, Weather};
use tiny_skia::{BlendMode, Transform};

const HERE: Transform = Transform { sx: 1.0, kx: 0.0, ky: 0.0, sy: 1.0, tx: 0.0, ty: 0.0 };

fn back(on: &mut Canvas, top: u32, middle: u32, low: u32) {
    on.wash(Fill::Line([0.0, 0.0], [160.0, 800.0], vec![(0.0, hex(top)), (0.55, hex(middle)), (1.0, hex(low))]), BlendMode::SourceOver);
}

pub fn paint(what: &str) -> Canvas {
    let mut on = Canvas::new(800, 800);
    let dice = &mut Dice::new(crate::garden::number(what));
    match what {
        "rain" => rain(&mut on, dice),
        "crickets" => crickets(&mut on, dice),
        "chimes" => chimes(&mut on, dice),
        "birds" => birds(&mut on, dice),
        "sleepy" => sleepy(&mut on, dice),
        "gardener" => gardener(&mut on),
        _ => album(&mut on),
    }
    on
}

fn big_leaf(on: &mut Canvas, at: Transform, long: f32, tint: Tint) {
    let wide = long * 0.34;
    let half = |side: f32| {
        path(|pen| {
            pen.move_to(0.0, 0.0);
            pen.cubic_to(side * wide * 1.25, -long * 0.12, side * wide * 1.2, -long * 0.7, 0.0, -long);
            pen.close();
        })
    };
    on.fill(&half(-1.0), line([-wide, 0.0], [0.0, -long], tint.dark(0.12), tint.light(0.18)), at);
    on.fill(&half(1.0), line([0.0, 0.0], [wide, -long], tint.dark(0.3), tint), at);
    for step in 1..9 {
        let y = -long * step as f32 / 10.0;
        for side in [-1.0_f32, 1.0] {
            let far = wide * 0.8 * (1.0 - (step as f32 / 9.0 - 0.4).abs());
            let rib = path(|pen| {
                pen.move_to(0.0, y);
                pen.quad_to(side * far * 0.6, y - long * 0.03, side * far, y - long * 0.1);
            });
            on.stroke(&rib, tint.light(0.35).fade(0.35), 2.2, at);
        }
    }
    let rib = path(|pen| {
        pen.move_to(0.0, 30.0);
        pen.line_to(0.0, -long * 0.97);
    });
    on.stroke(&rib, tint.light(0.42), 4.5, at);
}

fn drop(on: &mut Canvas, x: f32, y: f32, big: f32) {
    on.ellipse(x + big * 0.16, y + big * 0.34, big, big * 0.92, hex(0x0c2c2a).fade(0.35), HERE);
    let round = Fill::Round([x - big * 0.1, y + big * 0.3], big * 1.2, vec![(0.0, hex(0xe9fff6).fade(0.75)), (0.7, hex(0x9fe0cc).fade(0.5)), (1.0, hex(0x2d7d70).fade(0.75))]);
    on.ellipse(x, y, big, big * 0.94, round, HERE);
    on.ellipse(x - big * 0.36, y - big * 0.36, big * 0.24, big * 0.18, WHITE.fade(0.95), HERE);
}

fn rain(on: &mut Canvas, dice: &mut Dice) {
    back(on, 0x14434f, 0x1f6b66, 0x0f3b45);
    for (x, y, round, long, tint) in [
        (110.0, 720.0, 22.0, 560.0, 0x2a7f63),
        (760.0, 640.0, -48.0, 600.0, 0x256f62),
        (250.0, 130.0, 128.0, 420.0, 0x1f6258),
        (420.0, 850.0, 4.0, 700.0, 0x49a86c),
    ] {
        let at = HERE.pre_translate(x, y).pre_concat(Transform::from_rotate(round));
        big_leaf(on, at.pre_translate(14.0, 22.0), long, hex(0x0b2f36).fade(0.45));
        big_leaf(on, at, long, hex(tint));
    }
    for (x, y, big) in [(372.0, 420.0, 30.0), (486.0, 300.0, 19.0), (500.0, 540.0, 37.0), (356.0, 640.0, 21.0), (448.0, 690.0, 14.0), (430.0, 236.0, 12.0), (640.0, 430.0, 20.0), (210.0, 470.0, 17.0), (560.0, 420.0, 11.0)] {
        drop(on, x, y, big);
    }
    for _ in 0..70 {
        let (x, y, long) = (dice.part() * 860.0, dice.part() * 800.0, dice.between(22.0, 64.0));
        let streak = path(|pen| {
            pen.move_to(x, y);
            pen.line_to(x - long * 0.18, y + long);
        });
        on.stroke(&streak, hex(0xd8fff4).fade(dice.between(0.12, 0.4)), dice.between(1.5, 3.0), HERE);
    }
}

fn crickets(on: &mut Canvas, dice: &mut Dice) {
    back(on, 0x0c1238, 0x2a3577, 0x5d58a0);
    for _ in 0..90 {
        let big = dice.between(0.9, 2.8);
        on.ellipse(dice.part() * 800.0, dice.part() * 520.0, big, big, WHITE.fade(dice.between(0.3, 0.95)), HERE);
    }
    on.glow(400.0, 330.0, 520.0, 520.0, hex(0xf5edc9).fade(0.42), HERE);
    on.ellipse(400.0, 330.0, 170.0, 170.0, line([300.0, 200.0], [500.0, 480.0], hex(0xfffbe8), hex(0xe9dca8)), HERE);
    for (x, y, big) in [(340.0, 280.0, 30.0), (460.0, 390.0, 40.0), (466.0, 256.0, 18.0), (350.0, 404.0, 22.0)] {
        on.ellipse(x, y, big, big, hex(0xd3c48c).fade(0.4), HERE);
    }
    let dark = hex(0x10143a);
    for number in 0..80 {
        let x = number as f32 * 10.4 + dice.between(-6.0, 6.0);
        let (tall, lean) = (dice.between(90.0, 330.0) * (0.6 + ((x - 400.0) / 520.0).abs()), dice.between(-60.0, 60.0));
        let blade = path(|pen| {
            pen.move_to(x - 9.0, 810.0);
            pen.quad_to(x, 800.0 - tall * 0.6, x + lean, 800.0 - tall);
            pen.quad_to(x + 12.0, 800.0 - tall * 0.5, x + 9.0, 810.0);
            pen.close();
        });
        on.fill(&blade, dark.mix(hex(0x2b4668), dice.part() * 0.7), HERE);
    }
    // The cricket on a bent blade, in front of the moon.
    let blade = path(|pen| {
        pen.move_to(150.0, 810.0);
        pen.cubic_to(200.0, 560.0, 330.0, 440.0, 560.0, 452.0);
    });
    on.stroke(&blade, dark, 13.0, HERE);
    let at = HERE.pre_translate(396.0, 430.0).pre_concat(Transform::from_rotate(-11.0));
    let body = path(|pen| {
        pen.move_to(-92.0, 4.0);
        pen.cubic_to(-60.0, -40.0, 30.0, -50.0, 72.0, -34.0);
        pen.cubic_to(104.0, -22.0, 98.0, 14.0, 62.0, 16.0);
        pen.cubic_to(20.0, 22.0, -50.0, 22.0, -92.0, 4.0);
        pen.close();
    });
    on.fill(&body, dark, at);
    on.ellipse(80.0, -20.0, 5.5, 5.5, hex(0xf7edba), at);
    for bend in [[-30.0, 0.0, -70.0, -92.0, -116.0, 32.0], [26.0, 10.0, 44.0, 34.0, 34.0, 50.0], [52.0, 10.0, 80.0, 30.0, 78.0, 48.0]] {
        let leg = path(|pen| {
            pen.move_to(bend[0], bend[1]);
            pen.line_to(bend[2], bend[3]);
            pen.line_to(bend[4], bend[5]);
        });
        on.stroke(&leg, dark, 8.0, at);
    }
    for end in [(190.0, -108.0), (206.0, -58.0)] {
        let feeler = path(|pen| {
            pen.move_to(88.0, -30.0);
            pen.quad_to(130.0, -90.0, end.0, end.1);
        });
        on.stroke(&feeler, dark, 3.4, at);
    }
    for _ in 0..14 {
        let (x, y) = (dice.part() * 800.0, dice.between(480.0, 780.0));
        on.glow(x, y, 26.0, 26.0, hex(0xf6f59a).fade(0.75), HERE);
        on.ellipse(x, y, 3.6, 3.6, hex(0xffffe2), HERE);
    }
}

fn chimes(on: &mut Canvas, dice: &mut Dice) {
    back(on, 0xf7c98b, 0xf09a7c, 0xb8658a);
    on.glow(590.0, 200.0, 460.0, 460.0, hex(0xfff3cf).fade(0.75), HERE);
    for _ in 0..7 {
        let (x, y, big) = (dice.part() * 800.0, dice.between(60.0, 720.0), dice.between(40.0, 110.0));
        on.ellipse(x, y, big, big, WHITE.fade(0.08), HERE);
    }
    let dark = hex(0x5a2f3d);
    for (x, y) in [(220.0, 214.0), (400.0, 232.0), (580.0, 214.0)] {
        let thread = path(|pen| {
            pen.move_to(400.0, 30.0);
            pen.line_to(x, y);
        });
        on.stroke(&thread, dark.fade(0.8), 4.0, HERE);
    }
    let pipes = [(212.0, 330.0), (290.0, 400.0), (368.0, 470.0), (446.0, 440.0), (524.0, 370.0), (598.0, 300.0)];
    for (number, (x, long)) in pipes.into_iter().enumerate() {
        let at = HERE.pre_translate(x, 236.0).pre_concat(Transform::from_rotate([5.0, 2.0, -3.0, 3.0, -2.0, -6.0][number]));
        let thread = path(|pen| {
            pen.move_to(0.0, -10.0);
            pen.line_to(0.0, 46.0);
        });
        on.stroke(&thread, dark.fade(0.8), 3.0, at);
        let pipe = path(|pen| {
            pen.move_to(-17.0, 46.0);
            pen.quad_to(0.0, 36.0, 17.0, 46.0);
            pen.line_to(17.0, 46.0 + long);
            pen.quad_to(0.0, 56.0 + long, -17.0, 46.0 + long);
            pen.close();
        });
        on.fill(&pipe, hex(0x6b3348).fade(0.25), at.pre_translate(18.0, 20.0));
        let metal = [hex(0xe9f2f0), hex(0xf7e3b5), hex(0xe2ecf5)][number % 3];
        on.fill(&pipe, Fill::Line([-17.0, 0.0], [17.0, 0.0], vec![(0.0, metal.dark(0.38)), (0.3, metal.light(0.7)), (0.55, metal), (1.0, metal.dark(0.48))]), at);
    }
    let wood = line([0.0, 190.0], [0.0, 250.0], hex(0xb56a3d), hex(0x6d3524));
    on.ellipse(400.0, 222.0, 244.0, 25.0, wood, HERE);
    on.ellipse(400.0, 213.0, 230.0, 15.0, hex(0xd08a55), HERE);
    // Petals that the wind brings.
    for _ in 0..22 {
        let at = HERE.pre_translate(dice.part() * 800.0, dice.between(260.0, 800.0)).pre_concat(Transform::from_rotate(dice.between(0.0, 360.0)));
        let big = dice.between(9.0, 19.0);
        on.ellipse(0.0, 0.0, big, big * 0.5, line([-big, 0.0], [big, 0.0], hex(0xfff0ee), hex(0xf7a8b4)), at);
    }
}

fn bird(on: &mut Canvas, at: Transform, tint: Tint) {
    let tail = path(|pen| {
        pen.move_to(-60.0, 8.0);
        pen.line_to(-176.0, 44.0);
        pen.line_to(-160.0, 74.0);
        pen.line_to(-40.0, 48.0);
        pen.close();
    });
    on.fill(&tail, tint.dark(0.35), at);
    let body = path(|pen| {
        pen.move_to(-82.0, 22.0);
        pen.cubic_to(-50.0, -62.0, 20.0, -50.0, 34.0, -84.0);
        pen.cubic_to(50.0, -128.0, 122.0, -120.0, 122.0, -66.0);
        pen.cubic_to(122.0, 10.0, 60.0, 84.0, -8.0, 76.0);
        pen.cubic_to(-50.0, 72.0, -76.0, 54.0, -82.0, 22.0);
        pen.close();
    });
    on.fill(&body, line([0.0, -110.0], [0.0, 80.0], tint.light(0.16), tint.dark(0.08)), at);
    let belly = path(|pen| {
        pen.move_to(116.0, -44.0);
        pen.cubic_to(106.0, 24.0, 56.0, 80.0, -8.0, 76.0);
        pen.cubic_to(30.0, 50.0, 50.0, -20.0, 116.0, -44.0);
        pen.close();
    });
    on.fill(&belly, hex(0xfff0d6), at);
    let wing = path(|pen| {
        pen.move_to(34.0, -14.0);
        pen.cubic_to(10.0, -42.0, -60.0, -24.0, -114.0, 34.0);
        pen.cubic_to(-60.0, 52.0, 24.0, 48.0, 34.0, -14.0);
        pen.close();
    });
    on.fill(&wing, line([-100.0, 30.0], [30.0, -20.0], tint.dark(0.5), tint.dark(0.22)), at);
    let beak = path(|pen| {
        pen.move_to(118.0, -84.0);
        pen.line_to(158.0, -92.0);
        pen.line_to(122.0, -72.0);
        pen.line_to(150.0, -62.0);
        pen.line_to(116.0, -56.0);
        pen.close();
    });
    on.fill(&beak, hex(0xf2a33a), at);
    on.ellipse(86.0, -80.0, 9.0, 9.0, hex(0x241a2a), at);
    on.ellipse(89.0, -83.0, 3.0, 3.0, WHITE, at);
    for x in [-4.0, 22.0] {
        let leg = path(|pen| {
            pen.move_to(x, 72.0);
            pen.line_to(x + 5.0, 106.0);
        });
        on.stroke(&leg, hex(0x7c4a2c), 5.0, at);
    }
}

fn birds(on: &mut Canvas, dice: &mut Dice) {
    back(on, 0xffe3a6, 0xffc2a0, 0xbfe0c8);
    on.glow(400.0, 500.0, 560.0, 560.0, hex(0xfff8dd).fade(0.85), HERE);
    on.ellipse(400.0, 520.0, 150.0, 150.0, hex(0xfff6d2).fade(0.9), HERE);
    for (y, big) in [(170.0, 46.0), (250.0, 34.0)] {
        sky::cloud(on, if big > 40.0 { 190.0 } else { 640.0 }, y, big, hex(0xfff4ea), dice);
    }
    let branch = |from: [f32; 2], one: [f32; 2], to: [f32; 2]| {
        path(|pen| {
            pen.move_to(from[0], from[1]);
            pen.quad_to(one[0], one[1], to[0], to[1]);
        })
    };
    for (shape, wide) in [(branch([-20.0, 650.0], [380.0, 560.0], [830.0, 610.0]), 26.0), (branch([560.0, 590.0], [660.0, 500.0], [790.0, 470.0]), 13.0), (branch([180.0, 620.0], [230.0, 710.0], [380.0, 752.0]), 12.0)] {
        on.stroke(&shape, hex(0x5e3b2d), wide, HERE);
        on.stroke(&shape, hex(0x9a6b4c).fade(0.7), wide * 0.3, HERE.pre_translate(0.0, -wide * 0.2));
    }
    for (x, y, round) in [(70.0, 630.0, -30.0), (150.0, 622.0, 150.0), (640.0, 520.0, -10.0), (720.0, 492.0, 30.0), (784.0, 474.0, 70.0), (700.0, 600.0, 160.0), (260.0, 705.0, 60.0), (330.0, 742.0, 150.0), (380.0, 752.0, 80.0), (500.0, 590.0, 170.0)] {
        big_leaf(on, HERE.pre_translate(x, y).pre_concat(Transform::from_rotate(round)), dice.between(66.0, 96.0), hex(0x69ab63));
    }
    bird(on, HERE.pre_translate(290.0, 484.0), hex(0x3f8fc4));
    bird(on, HERE.pre_translate(560.0, 506.0).pre_scale(-0.82, 0.82), hex(0xe0695a));
    for (x, y, big) in [(440.0, 330.0, 1.0), (500.0, 270.0, 0.72)] {
        let note = HERE.pre_translate(x, y).pre_scale(big, big);
        on.ellipse(0.0, 0.0, 17.0, 13.0, hex(0xa54f53), note);
        let stem = path(|pen| {
            pen.move_to(14.0, -2.0);
            pen.line_to(14.0, -62.0);
            pen.quad_to(22.0, -44.0, 38.0, -38.0);
        });
        on.stroke(&stem, hex(0xa54f53), 6.0, note);
    }
}

fn look(shape: Shape, color: &str, stage: Stage, seed: u32) -> Look {
    Look { shape, stage, color: color.into(), golden: false, asleep: false, seed }
}

fn sleepy(on: &mut Canvas, dice: &mut Dice) {
    back(on, 0x1a1c4a, 0x47407f, 0x8d6ba0);
    for _ in 0..70 {
        let big = dice.between(0.9, 2.6);
        on.ellipse(dice.part() * 800.0, dice.part() * 480.0, big, big, WHITE.fade(dice.between(0.3, 0.9)), HERE);
    }
    on.glow(560.0, 210.0, 330.0, 330.0, hex(0xf6efcd).fade(0.5), HERE);
    let moon = path(|pen| {
        pen.move_to(560.0, 96.0);
        pen.cubic_to(700.0, 110.0, 708.0, 318.0, 556.0, 330.0);
        pen.cubic_to(632.0, 280.0, 634.0, 154.0, 560.0, 96.0);
        pen.close();
    });
    on.fill(&moon, hex(0xfff6d6), HERE);
    let low = path(|pen| {
        pen.move_to(0.0, 690.0);
        pen.quad_to(400.0, 610.0, 800.0, 690.0);
        pen.line_to(800.0, 800.0);
        pen.line_to(0.0, 800.0);
        pen.close();
    });
    on.fill(&low, line([0.0, 640.0], [0.0, 800.0], hex(0x3d5a80), hex(0x22305e)), HERE);
    for (x, big, shape, color, seed) in [(200.0, 4.2, Shape::Daisy, "#c9a3e0", 5), (560.0, 4.0, Shape::Bell, "#7f9fe8", 2), (380.0, 5.0, Shape::Tulip, "#e58aa8", 9)] {
        let mut look = look(shape, color, Stage::Flower, seed);
        look.asleep = true;
        flower::draw(on, HERE.pre_translate(x, 690.0).pre_scale(big, big), &look, -6.0, 1.3);
    }
    on.wash(hex(0xb5b4e6), BlendMode::Multiply);
}

fn gardener(on: &mut Canvas) {
    back(on, 0xd9f0c8, 0x9fd6a0, 0x4c9f7c);
    on.glow(400.0, 340.0, 440.0, 440.0, WHITE.fade(0.7), HERE);
    for (x, lean, shape, color, big, seed) in [
        (270.0, -16.0, Shape::Star, "#e0708c", 5.6, 1),
        (540.0, 16.0, Shape::Bell, "#6f8fe0", 5.4, 2),
        (400.0, 0.0, Shape::Daisy, "#f0a63a", 7.0, 3),
    ] {
        flower::draw(on, HERE.pre_translate(x, 820.0).pre_scale(big, big), &look(shape, color, Stage::Flower, seed), lean, 1.5);
    }
}

fn album(on: &mut Canvas) {
    let colors = ["#e2675f", "#e3bd3e", "#8a73d1", "#d56aa5", "#5f9fd6", "#e8963a", "#f0ebe0", "#c9556f"];
    let plants = (0..8).map(|n| look(Shape::ALL[n % 6], colors[n], if n == 6 { Stage::Bud } else { Stage::Flower }, n as u32 * 7 + 1)).collect();
    let wide = bed::paint(&Bed { light: Light::Dawn, weather: Weather::Sun, wind: 2, plants });
    // The middle of a garden, as a square.
    let paint = tiny_skia::PixmapPaint { quality: tiny_skia::FilterQuality::Bicubic, ..Default::default() };
    on.map.draw_pixmap(0, 0, wide.map.as_ref(), &paint, Transform::from_scale(0.8, 0.8).pre_translate(-300.0, 0.0), None);
}
