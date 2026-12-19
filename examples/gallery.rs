//! `cargo run --example gallery <folder>`: every picture the painter can make, to look at.

use song_garden::{
    garden::{Shape, Stage, Weather},
    painter::{bed::Bed, flower::Look, sky::Light, Job},
};

const COLORS: [&str; 12] = [
    "#e2675f", "#e8963a", "#e3bd3e", "#5f9fd6", "#8a73d1", "#d56aa5", "#3fae9c", "#c9556f", "#222222", "#5a7fb0", "#1f3a2a", "#f4f4f4",
];

fn main() -> std::io::Result<()> {
    let to = std::path::PathBuf::from(std::env::args().nth(1).unwrap_or_else(|| "gallery".into()));
    std::fs::create_dir_all(&to)?;
    let look = |n: usize, stage| Look { shape: Shape::ALL[n % 6], stage, color: COLORS[n % 12].into(), golden: n % 5 == 4, asleep: false, seed: n as u32 * 31 };
    let mut jobs = Vec::new();
    for (n, shape) in Shape::ALL.into_iter().enumerate() {
        for stage in Stage::ALL {
            let look = look(n, stage);
            jobs.push((format!("flower-{}-{}", shape.name(), stage as usize), Job::Flower(look)));
        }
    }
    jobs.push(("flower-golden".into(), Job::Flower(look(4, Stage::Flower))));
    jobs.push(("flower-asleep".into(), Job::Flower(Look { asleep: true, ..look(0, Stage::Flower) })));
    let plants = |count: usize| (0..count).map(|n| look(n, Stage::ALL[[3, 4, 2, 3, 1, 4, 3, 0, 3, 4, 2, 3][n]])).collect::<Vec<_>>();
    for (light, weather, count) in [
        (Light::Day, Weather::Sun, 12),
        (Light::Dawn, Weather::Cloud, 5),
        (Light::Dusk, Weather::Wind, 8),
        (Light::Night, Weather::Sun, 12),
        (Light::Day, Weather::Rain, 9),
        (Light::Day, Weather::Sun, 1),
        (Light::Day, Weather::Sun, 0),
    ] {
        jobs.push((format!("bed-{light:?}-{weather:?}-{count}"), Job::Bed(Bed { light, weather, wind: 3, plants: plants(count) })));
    }
    for count in [1, 3, 7] {
        jobs.push((format!("bouquet-{count}"), Job::Bouquet((0..count).map(|n| look(n, Stage::Flower)).collect())));
    }
    for what in ["rain", "crickets", "chimes", "birds", "album", "sleepy", "gardener"] {
        jobs.push((format!("cover-{what}"), Job::Cover(what.into())));
    }
    for (name, job) in jobs {
        std::fs::write(to.join(format!("{name}.png")), job.make()?)?;
    }
    Ok(())
}
