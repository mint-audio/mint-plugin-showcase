//! `mint-plugin-showcase demo <folder> [songs.json]` fills an empty data folder for screenshots: 60 plants for whoever
//! opens the garden first, and three neighbours. `songs.json` is a list of songs as Mint sends them; without one the
//! plants are there, but Mint doesn't know their songs.

use crate::{
    clock::moment,
    garden::{number, Garden, Rules, Song, Water, DAY_MS},
    mint::unix_ms,
};
use std::{fs, io, path::Path};

const TITLES: [&str; 20] = [
    "Paper Boats", "Slow Lanterns", "The Long Way Home", "Harbour Lights", "Copper Moon", "Glasshouse", "Postcards from Nowhere", "Second Summer", "Tin Roof", "Velvet Static",
    "Ordinary Magic", "North by Morning", "Blue Hour", "Salt and Cedar", "Kite Weather", "Small Hours", "The Orchard Song", "Marmalade Sky", "Late Trains", "Fireflies in Jars",
];
const ARTISTS: [&str; 6] = ["The Quiet Parade", "Juniper Vale", "Ada and the Moths", "Low Tide Choir", "Pollen", "Ninth Street Radio"];
const COLORS: [&str; 10] = ["#c9473f", "#e08a2e", "#d9b52f", "#4f8fcf", "#7a5fc9", "#cf5a97", "#2f9c8a", "#8c3f5f", "#e6dfd0", "#3f6fa0"];

fn songs() -> Vec<Song> {
    (0..60)
        .map(|at| {
            let sum = number(&format!("demo {at}"));
            Song {
                id: format!("00000000-0000-4000-8000-{at:012}"),
                title: if at < 20 { TITLES[at].into() } else { format!("{} {}", TITLES[at % 20], ["(Reprise)", "II"][at / 20 - 1]) },
                artist: Some(ARTISTS[(sum % 6) as usize].into()),
                album: None,
                seconds: Some(200.0),
                color: Some(COLORS[(sum >> 8) as usize % 10].into()),
            }
        })
        .collect()
}

fn grow(songs: &[Song], salt: &str, now: i64) -> Garden {
    let (mut garden, rules) = (Garden::default(), Rules::default());
    // Day by day, so that the diaries, the bars and the bouquets are right.
    for back in (0..45).rev() {
        let day = moment(now - back * DAY_MS);
        for (at, song) in songs.iter().enumerate() {
            let chance = number(&format!("{salt} {at} {back}"));
            // Some are favourites, and some were forgotten long ago.
            let favourite = at % 5 == 0;
            let forgotten = at % 9 == 4 && back < 24;
            if forgotten || chance % 100 >= if favourite { 45 } else { 11 } {
                continue;
            }
            if let Some((id, _)) = garden.played(song, &rules, day) {
                if chance.is_multiple_of(7) {
                    // It may have had enough already.
                    let _ = garden.water(&id, &rules, day, Water::Button);
                }
                if favourite && back < 30 {
                    garden.like(&id, &rules, day, true);
                }
            }
        }
        if day.weekday == 6 {
            garden.tie(day);
        }
        garden.rest(day);
    }
    garden
}

pub fn fill(folder: &Path, songs_file: Option<&Path>) -> io::Result<()> {
    let gardens = folder.join("gardens");
    fs::create_dir_all(&gardens)?;
    if fs::read_dir(&gardens)?.next().is_some() {
        return Err(io::Error::other("there are gardens in this folder already"));
    }
    let songs = match songs_file {
        Some(file) => serde_json::from_slice(&fs::read(file)?)?,
        None => songs(),
    };
    let now = unix_ms();
    fs::write(folder.join("demo.json"), serde_json::to_vec(&grow(&songs, "mine", now))?)?;
    for (at, (name, garden_name)) in [("Ada", ""), ("Grace", "The back yard"), ("Linus", "")].into_iter().enumerate() {
        let some: Vec<Song> = songs.iter().skip(at * 4).step_by(3 + at).cloned().collect();
        let mut garden = grow(&some, name, now);
        garden.name = Some(name.into());
        garden.choices.garden_name = garden_name.into();
        garden.choices.shared = true;
        fs::write(gardens.join(format!("m_demo{at}.json")), serde_json::to_vec(&garden)?)?;
    }
    Ok(())
}
