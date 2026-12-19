//! What happens when somebody taps. Those that begin with `admin.` reach the plugin only from administrators;
//! Mint sees to that, and this looks again.

use crate::{
    app::Ask,
    clock, events,
    garden::{Bouquet, Cut, Gate, Song, Stage, Water},
    mint::{Answer, EVERYONE},
    pages::{bouquet_title, count, cut, handle, name_of, owner},
};
use serde_json::{json, Value};

type Reply = Result<Value, Answer>;

fn refused(field: &'static str, error: impl Into<String>) -> Answer {
    Answer::Refused { error: error.into(), field: Some(field) }
}

pub fn act(ask: &mut Ask, body: &Value) -> Reply {
    let (with, input) = (&body["with"], &body["input"]);
    let name = body["act"].as_str().unwrap_or_default();
    if let Some(name) = name.strip_prefix("admin.") {
        if !ask.admin {
            return Err(Answer::Gone);
        }
        let reply = manage(ask, name, input)?;
        ask.mark("act:admin");
        return Ok(reply);
    }
    let plant = || with["plant"].as_str().unwrap_or_default().to_owned();
    match name {
        // Mint looks the song up. What a button sends along comes from an app, so it says nothing about a song.
        "plant" | "plant_this" => {
            let song = Song::read(&body["about"]["song"]).ok_or(Answer::Gone)?;
            if name == "plant" {
                ask.mark("menu:song");
            }
            sow(ask, &song)
        }
        "plant_best" => choose(ask, &body["about"]),
        "plant_many" => sow_many(ask, input),
        "water" => water(ask, &plant()),
        "rename" => rename(ask, &plant(), &input["name"]),
        "dig" => {
            let gone = ask.mine_mut().dig(&plant()).ok_or(Answer::Gone)?;
            ask.save();
            ask.mark("ask");
            ask.app.changed(ask.store, &ask.id, None);
            Ok(json!({"say": format!("“{}” is gone.", cut(gone.title(), 60)), "do": [{"page": "garden", "instead": true}]}))
        }
        "link_plant" => {
            let id = plant();
            ask.mine().plant(&id).ok_or(Answer::Gone)?;
            Ok(json!({"do": [{"link": "plant", "item": id}]}))
        }
        "say_word" => {
            let rules = ask.rules.clone();
            ask.mine_mut().say(input["word"].as_str().unwrap_or_default(), &rules).map_err(|error| refused("word", error))?;
            ask.save();
            ask.mark("settings:secret");
            ask.app.changed(ask.store, &ask.id, None);
            Ok(json!({"say": "A golden seed! The next song you plant keeps a golden rim.", "close": true, "refresh": true}))
        }
        "queue_garden" => {
            let songs: Vec<Value> = ask.mine().bed().iter().map(|plant| json!({"song": plant.song.id})).collect();
            if songs.is_empty() {
                return Err("Nothing grows here yet.".into());
            }
            Ok(json!({"do": [{"queue": songs}]}))
        }
        "copy_garden" => {
            let lines: Vec<String> = ask
                .mine()
                .bed()
                .iter()
                .map(|plant| format!("{} ({}, {})", plant.title(), plant.shape().name(), plant.stage.name().to_lowercase()))
                .collect();
            Ok(json!({"do": [{"copy": lines.join("\n")}]}))
        }
        "find_songs" => Ok(json!({"do": [{"open": "search"}]})),
        "help" => help(ask, with),
        "open_gate" => {
            if !ask.store.shared.gate.fits(input["key"].as_str().unwrap_or_default()) {
                return Err(refused("key", "This key doesn’t fit."));
            }
            let day = ask.now.day;
            ask.mine_mut().let_in = day;
            ask.save();
            Ok(json!({"say": "The gate is open for you today.", "close": true, "refresh": true}))
        }
        "play_bouquet" | "save_bouquet" => {
            let bouquet = bouquet(ask, with["bouquet"].as_str().unwrap_or_default())?;
            if name == "play_bouquet" {
                let songs: Vec<Value> = bouquet.flowers.iter().map(|cut| json!({"song": cut.song.id})).collect();
                return Ok(json!({"do": [{"play": songs}]}));
            }
            let songs: Vec<&str> = bouquet.flowers.iter().map(|cut| cut.song.id.as_str()).collect();
            Ok(json!({"do": [{"playlist": {"name": bouquet_title(&bouquet), "songs": songs}}]}))
        }
        _ => Err(Answer::Gone),
    }
}

/// One that is tied, or the flowers of this week so far.
fn bouquet(ask: &Ask, id: &str) -> Result<Bouquet, Answer> {
    let garden = ask.mine();
    if let Some(bouquet) = garden.bouquets.iter().find(|bouquet| bouquet.id == id) {
        return Ok(bouquet.clone());
    }
    let flowers: Vec<Cut> = if id == "now" { garden.best(ask.now) } else { Vec::new() };
    if flowers.is_empty() { Err(Answer::Gone) } else { Ok(Bouquet { id: id.into(), at: ask.now.ms, day: ask.now.day, flowers }) }
}

fn sow(ask: &mut Ask, song: &Song) -> Reply {
    if let Some(there) = ask.mine().of_song(&song.id) {
        return Ok(json!({"say": format!("“{}” grows in your garden already.", cut(there.title(), 60)), "refresh": true}));
    }
    let (now, rules) = (ask.now, ask.rules.clone());
    let id = ask.mine_mut().sow(song, &rules, now)?;
    ask.save();
    ask.app.changed(ask.store, &ask.id, Some(&id));
    let next = if ask.mine().plant(&id).is_some_and(|plant| plant.liked) { "It comes up already, because you like this song." } else { "Play it and it comes up." };
    Ok(json!({"say": format!("“{}” is in the earth. {next}", cut(&song.title, 60)), "refresh": true}))
}

/// A sheet with a switch for each song of an album that isn't in the garden yet.
fn choose(ask: &mut Ask, about: &Value) -> Reply {
    ask.mark("menu:album");
    let songs: Vec<Song> = about["songs"].as_array().into_iter().flatten().filter_map(Song::read).collect();
    if songs.is_empty() {
        return Err("None of these songs can be planted.".into());
    }
    let mut new: Vec<Song> = songs.iter().filter(|song| ask.mine().of_song(&song.id).is_none()).cloned().collect();
    if new.is_empty() {
        return Ok(json!({"say": "All of these grow in your garden already."}));
    }
    let (found, before) = (new.len(), songs.len() - new.len());
    new.truncate(12);
    let fields: Vec<Value> = new
        .iter()
        .enumerate()
        .map(|(number, song)| json!({"id": format!("s{number}"), "kind": "switch", "label": cut(&song.title, 80), "value": number < 5}))
        .collect();
    let mut text = format!("{} can be planted.", count(new.len(), "song", "songs"));
    if before > 0 {
        text += &format!(" {} in your garden already.", if before == 1 { "One is".into() } else { format!("{before} are") });
    }
    if found > new.len() {
        text += " Come back for the others.";
    }
    ask.mine_mut().offered = new;
    ask.save();
    let title = about["title"].as_str().map_or_else(|| "Plant songs".into(), |title| cut(title, 60));
    Ok(json!({"do": [{"sheet": {"title": title, "blocks": [{"kind": "text", "text": text}, {"kind": "form", "act": "plant_many", "button": "Plant these", "fields": fields}]}}]}))
}

fn sow_many(ask: &mut Ask, input: &Value) -> Reply {
    let (now, rules) = (ask.now, ask.rules.clone());
    let garden = ask.mine_mut();
    let chosen: Vec<Song> = garden.offered.iter().enumerate().filter(|(number, _)| input[format!("s{number}")] == true).map(|(_, song)| song.clone()).collect();
    if chosen.is_empty() {
        return Err("Switch on at least one song.".into());
    }
    for song in &chosen {
        garden.sow(song, &rules, now)?;
    }
    garden.offered.clear();
    ask.save();
    ask.app.changed(ask.store, &ask.id, None);
    let say = format!("{} in the earth. Play them and they come up.", if chosen.len() == 1 { "One seed is".into() } else { format!("{} seeds are", chosen.len()) });
    Ok(json!({"say": say, "close": true, "do": [{"page": "garden"}]}))
}

fn water(ask: &mut Ask, id: &str) -> Reply {
    let (rules, now) = (ask.rules.clone(), ask.now);
    ask.mine().plant(id).ok_or(Answer::Gone)?;
    let grown = ask.mine_mut().water(id, &rules, now, Water::Button)?;
    ask.save();
    let say = match grown.reached {
        Some(Stage::Sprout) => "It comes up!",
        Some(Stage::Bud) => "It has a bud!",
        Some(Stage::Flower) => "It opens!",
        Some(Stage::Bloom) => "It is in full bloom!",
        _ if grown.woke => "It wakes up.",
        _ => "Watered.",
    };
    if let Some(plant) = ask.mine().plant(id) {
        ask.app.bloomed(&ask.id, plant, grown.reached);
    }
    ask.app.changed(ask.store, &ask.id, Some(id));
    Ok(json!({"say": say, "refresh": true}))
}

fn rename(ask: &mut Ask, id: &str, name: &Value) -> Reply {
    let name = name.as_str().unwrap_or_default().trim().to_owned();
    if name.chars().count() > 40 {
        return Err(refused("name", "That is too long for the little sign. 40 letters fit."));
    }
    if name.chars().any(char::is_control) {
        return Err(refused("name", "Only letters, numbers and signs, please."));
    }
    let now = ask.now;
    let plant = ask.mine_mut().plant_mut(id).ok_or(Answer::Gone)?;
    plant.rename(Some(name).filter(|name| !name.is_empty() && *name != plant.song.title), now);
    let say = format!("Its sign says “{}” now.", plant.title());
    ask.save();
    ask.app.changed(ask.store, &ask.id, Some(id));
    Ok(json!({"say": say, "close": true, "refresh": true}))
}

/// Waters a plant next door: the one that was tapped, or the thirstiest.
fn help(ask: &mut Ask, with: &Value) -> Reply {
    let (rules, now, helper) = (ask.rules.clone(), ask.now, ask.id.clone());
    let who = owner(ask, with["garden"].as_str().unwrap_or_default()).filter(|id| *id != helper).ok_or(Answer::Gone)?;
    let gate = ask.store.shared.gate.clone();
    if !rules.visitors {
        return Err("Only the owners water their plants on this server.".into());
    }
    if !gate.open(now) && ask.mine().let_in != now.day {
        return Err(format!("The gate is closed. It opens at {}.", clock::hour(gate.from)).as_str().into());
    }
    let garden = ask.store.garden(&who);
    let mut plants: Vec<String> = garden.thirsty(&rules, now).iter().map(|plant| plant.id.clone()).collect();
    plants.extend(garden.bed().iter().map(|plant| plant.id.clone()));
    if let Some(chosen) = with["plant"].as_str() {
        // Only what can be seen from the gate.
        plants.retain(|id| id == chosen);
        if plants.is_empty() {
            return Err(Answer::Gone);
        }
    }
    if !ask.mine_mut().give(gate.help, now) {
        return Err(format!("You have given away {} today. Come back tomorrow.", count(gate.help as usize, "watering", "waterings")).as_str().into());
    }
    let garden = ask.store.garden(&who);
    let mut why = "Everything there has had its water today.";
    let mut done = None;
    for id in plants {
        match garden.water(&id, &rules, now, Water::Helped(&helper)) {
            Ok(grown) => {
                done = Some((id, grown));
                break;
            }
            Err(error) if with["plant"].is_string() => why = error,
            Err(_) => {}
        }
    }
    let Some((id, grown)) = done else {
        ask.mine_mut().take_back();
        return Err(why.into());
    };
    ask.store.save(&who, now.ms);
    ask.save();
    let plant = ask.store.known(&who).and_then(|garden| garden.plant(&id)).ok_or(Answer::Gone)?;
    let (title, shape) = (plant.title().to_owned(), plant.shape().name());
    let name = name_of(Some(ask.mine())).unwrap_or("A neighbour");
    let key = format!("help:{id}:{}:{}", now.day, handle(&helper));
    ask.app.news.notice(&who, json!({"key": key, "title": cut(&format!("{name} watered your {shape}"), 80), "text": cut(&title, 200), "icon": "drop", "page": "plant", "item": id}));
    ask.app.bloomed(&who, plant, grown.reached);
    ask.app.changed(ask.store, &who, Some(&id));
    Ok(json!({"say": format!("“{}” says thank you.", cut(&title, 60)), "refresh": true}))
}

fn manage(ask: &mut Ask, name: &str, input: &Value) -> Reply {
    let now = ask.now;
    match name {
        "rain" => {
            let watered = events::rain(ask.app, ask.store, &ask.rules, now);
            Ok(json!({"say": format!("It rains. {} got some water.", count(watered, "plant", "plants")), "refresh": true}))
        }
        "message" => {
            ask.app.news.notice(&ask.id, json!({"key": format!("test:{}", now.ms), "title": "Hello from the garden", "text": "Messages from this plugin arrive.", "icon": "bell", "page": "garden"}));
            Ok(json!({"say": "It is on its way."}))
        }
        "painter" => {
            ask.app.art.painter.stop();
            Ok(json!({"say": "The painter is out for a moment.", "refresh": true}))
        }
        "hours" => {
            let before = ask.store.shared.gate.clone();
            let text = |name: &str| input[name].as_str().unwrap_or_default().trim().to_owned();
            let number = |name: &'static str, from: f64, to: f64| {
                input[name].as_f64().filter(|value| (from..=to).contains(value)).map(|value| value.round() as u32).ok_or_else(|| refused(name, format!("A number from {from} to {to}, please.")))
            };
            let time = |name: &'static str| clock::minutes(&text(name)).ok_or_else(|| refused(name, "A time such as 08:00, please."));
            let gate = Gate {
                hours: input["hours"] == true,
                days: Some(text("days")).filter(|days| ["all", "week", "weekend"].contains(&days.as_str())).ok_or_else(|| refused("days", "Choose some days."))?,
                from: time("from")?,
                until: time("until")?,
                sign: cut(&text("sign"), 200),
                help: number("help", 1.0, 20.0)?,
                wind: number("wind", 0.0, 10.0)?,
                key: if text("key").is_empty() { before.key } else { Some(Gate::sum(&text("key"))) },
            };
            if gate.hours && gate.from == gate.until {
                return Err(refused("until", "It has to close later than it opens."));
            }
            ask.store.shared.gate = gate;
            ask.store.save_shared();
            ask.app.news.changed(EVERYONE, &["neighbours", "garden"]);
            Ok(json!({"say": "Saved.", "refresh": true}))
        }
        _ => Err(Answer::Gone),
    }
}
