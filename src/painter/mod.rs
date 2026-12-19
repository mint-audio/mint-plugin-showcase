//! The second program: `mint-plugin-showcase painter`. It reads one job a line and answers with one line
//! for each, so it needs no port, and it ends when the garden's own program does.

pub mod bed;
pub mod canvas;
pub mod cover;
pub mod flower;
pub mod sky;

use crate::{garden::number, sounds};
use bed::Bed;
use canvas::Canvas;
use flower::Look;
use serde::{Deserialize, Serialize};
use std::{
    io::{self, BufRead, Write},
    path::{Path, PathBuf},
    sync::mpsc,
};

/// Raise it when a picture looks different: Mint keeps pictures for a month by their names.
const STYLE: u32 = 1;

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Job {
    Bed(Bed),
    Flower(Look),
    Bouquet(Vec<Look>),
    Cover(String),
    Sound(String),
}

impl Job {
    /// A name that says nothing and changes with what there is to see.
    pub fn name(&self) -> String {
        let (folder, ending) = match self {
            Self::Bed(_) => ("bed", "png"),
            Self::Flower(_) => ("flower", "png"),
            Self::Bouquet(_) => ("bouquet", "png"),
            Self::Cover(_) => ("cover", "png"),
            Self::Sound(_) => ("sound", "wav"),
        };
        let what = serde_json::to_string(self).unwrap_or_default();
        format!("{folder}/{:016x}.{ending}", number(&format!("{STYLE}{what}")))
    }

    pub fn paint(&self) -> Option<Canvas> {
        Some(match self {
            Self::Bed(bed) => bed::paint(bed),
            Self::Flower(look) => bed::portrait(look),
            Self::Bouquet(flowers) => bed::bouquet(flowers),
            Self::Cover(what) => cover::paint(what),
            Self::Sound(_) => return None,
        })
    }

    /// The whole file, as Mint gets it.
    pub fn make(&self) -> io::Result<Vec<u8>> {
        match self {
            Self::Sound(id) => sounds::wav(id).ok_or_else(|| io::Error::other("there is no such sound")),
            picture => picture.paint().map(|canvas| canvas.map.encode_png()).transpose().map_err(io::Error::other)?.ok_or_else(|| io::Error::other("nothing to paint")),
        }
    }
}

#[derive(Deserialize, Serialize)]
pub struct Ask {
    pub id: u64,
    pub job: Job,
    pub to: PathBuf,
}

/// Never leaves half a file.
fn keep(to: &Path, bytes: &[u8]) -> io::Result<()> {
    std::fs::create_dir_all(to.parent().unwrap_or(Path::new(".")))?;
    let mut half = to.as_os_str().to_owned();
    half.push(".new");
    std::fs::write(&half, bytes)?;
    std::fs::rename(&half, to)
}

/// Works until nobody asks any more. A book full of flowers or a sound takes longer, so a bed doesn't wait for them.
pub fn run() -> io::Result<()> {
    let lanes: Vec<mpsc::Sender<Ask>> = (0..3)
        .map(|_| {
            let (lane, asks) = mpsc::channel::<Ask>();
            std::thread::spawn(move || {
                for ask in asks {
                    let error = ask.job.make().and_then(|bytes| keep(&ask.to, &bytes)).err().map(|error| error.to_string());
                    let line = serde_json::json!({"id": ask.id, "ok": error.is_none(), "error": error});
                    // Without the program that asked there is nobody left to work for.
                    if writeln!(io::stdout(), "{line}").is_err() {
                        std::process::exit(0);
                    }
                }
            });
            lane
        })
        .collect();
    for line in io::stdin().lock().lines() {
        match serde_json::from_str::<Ask>(&line?) {
            Ok(ask) => {
                let lane = match ask.job {
                    Job::Bed(_) | Job::Bouquet(_) => 0,
                    Job::Flower(_) | Job::Cover(_) => 1,
                    Job::Sound(_) => 2,
                };
                drop(lanes[lane].send(ask));
            }
            Err(error) => eprintln!("painter: can't read a job: {error}"),
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::garden::{Shape, Stage, Weather, BED};
    use std::collections::HashSet;

    fn look(shape: Shape, stage: Stage) -> Look {
        Look { shape, stage, color: "#8a73d1".into(), golden: false, asleep: false, seed: 4 }
    }

    #[test]
    fn every_shape_and_stage_is_its_own_picture() {
        let (mut pictures, mut young) = (HashSet::new(), HashSet::new());
        for shape in Shape::ALL {
            for stage in Stage::ALL {
                let picture = Job::Flower(look(shape, stage)).paint().unwrap().map.data().to_vec();
                assert!(picture.chunks(4).all(|dot| dot[3] == 255), "nothing shines through");
                // Before they open, all look alike.
                if stage < Stage::Flower {
                    young.insert(picture);
                } else {
                    assert!(pictures.insert(picture), "{shape:?} {stage:?}");
                }
            }
        }
        assert_eq!((pictures.len(), young.len()), (12, 3));
        let plain = look(Shape::Rose, Stage::Flower);
        let golden = Look { golden: true, ..plain.clone() };
        let asleep = Look { asleep: true, ..plain.clone() };
        let names: HashSet<String> = [&plain, &golden, &asleep].map(|look| Job::Flower(look.clone()).name()).into();
        let seen: HashSet<Vec<u8>> = [plain, golden, asleep].map(|look| Job::Flower(look).make().unwrap()).into();
        assert_eq!((names.len(), seen.len()), (3, 3));
    }

    #[test]
    fn the_same_thing_is_the_same_picture_and_name() {
        let bed = Job::Bed(Bed { light: sky::Light::Dusk, weather: Weather::Rain, wind: 3, plants: vec![look(Shape::Bell, Stage::Bloom); 5] });
        assert_eq!((bed.make().unwrap(), bed.name()), (bed.make().unwrap(), bed.name()));
        let again: Job = serde_json::from_str(&serde_json::to_string(&bed).unwrap()).unwrap();
        assert_eq!(again.name(), bed.name());
    }

    #[test]
    fn every_plant_stands_in_the_bed_and_can_be_tapped() {
        for count in 1..=BED {
            let mut feet = Vec::new();
            for number in 0..count {
                let (x, y, _) = bed::place(number, count);
                assert!((150.0..1450.0).contains(&x) && (630.0..960.0).contains(&y), "{number} of {count}: {x} {y}");
                assert!(feet.iter().all(|(other, row): &(f32, f32)| *row != y || (other - x).abs() > 120.0), "two on one spot");
                feet.push((x, y));
                for stage in Stage::ALL {
                    let [left, top, wide, high] = bed::spot(number, count, &look(Shape::Puff, stage));
                    assert!(left >= 0.0 && top >= 0.0 && left + wide <= 1.001 && top + high <= 1.001 && wide > 0.05 && high > 0.05);
                }
            }
        }
    }

    #[test]
    fn covers_are_all_different() {
        let covers: HashSet<Vec<u8>> = ["rain", "crickets", "chimes", "birds", "album", "sleepy", "gardener"].map(|what| Job::Cover(what.into()).make().unwrap()).into();
        assert_eq!(covers.len(), 7);
        assert!(Job::Sound("polka".into()).make().is_err());
    }
}
