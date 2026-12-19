//! What Mint tells the garden by itself: plays and likes, and that it is time for something.

use crate::{
    app::App,
    clock,
    garden::{number, Moment, Rules, Song, Water, Weather},
    mint::EVERYONE,
    pages::count,
    store::Store,
};
use serde_json::{json, Value};

/// Seconds that count as a whole song, for very long ones.
const LONG: f64 = 240.0;
/// Messages about flowers that one rain may cause for a member.
const FEW: usize = 3;

/// An event may come twice, for example when Mint stopped before it heard the answer. It counts once.
pub fn events(app: &App, store: &mut Store, rules: &Rules, list: &Value) {
    let now = app.clock.now();
    for event in list.as_array().into_iter().flatten() {
        let (Some(id), Some(kind), Some(who)) = (event["id"].as_str(), event["kind"].as_str(), event["who"]["id"].as_str()) else { continue };
        if kind == "left" {
            app.news.forget(who, store.known(who).and_then(|garden| garden.name.clone()).as_deref());
            store.forget(who, now.ms);
            app.news.changed(EVERYONE, &["neighbours".to_owned(), format!("neighbours/{}", crate::pages::handle(who))]);
            store.mark("event:left", now.ms);
            continue;
        }
        app.greet(store, &event["who"]);
        store.mark(&format!("event:{}", if ["played", "liked", "unliked", "settings"].contains(&kind) { kind } else { continue }), now.ms);
        if kind == "settings" {
            store.mark("settings:member", now.ms);
            app.away(store, who, event["on"] == false);
            app.changed(store, who, None);
            continue;
        }
        let (Some(song), true) = (Song::read(&event["song"]), store.garden(who).first_time(id)) else { continue };
        if kind == "played" {
            let whole = event["completed"] == true || event["listened"].as_f64().is_some_and(|seconds| seconds >= LONG);
            if whole {
                played(app, store, rules, who, &song, when(event, now));
            }
        } else {
            liked(app, store, rules, who, &song, kind == "liked", now);
        }
    }
}

/// A play of a phone that was offline arrives later, with its own time. Nothing comes from the future.
fn when(event: &Value, now: Moment) -> Moment {
    event["at"].as_i64().filter(|at| *at > 0 && *at < now.ms).map_or(now, clock::moment)
}

fn played(app: &App, store: &mut Store, rules: &Rules, who: &str, song: &Song, at: Moment) {
    let garden = store.garden(who);
    // A day that is over for this plant doesn't begin again.
    let at = garden.of_song(&song.id).filter(|plant| plant.last_day() > at.day).map_or(at, |plant| Moment { day: plant.last_day(), ..at });
    let grown = garden.played(song, rules, at);
    store.save(who, at.ms);
    let Some((plant, grown)) = grown else { return };
    if let Some(plant) = store.known(who).and_then(|garden| garden.plant(&plant)) {
        app.bloomed(who, plant, grown.reached);
    }
    app.changed(store, who, Some(&plant));
}

fn liked(app: &App, store: &mut Store, rules: &Rules, who: &str, song: &Song, liked: bool, now: Moment) {
    let garden = store.garden(who);
    let Some(id) = garden.of_song(&song.id).map(|plant| plant.id.clone()) else {
        garden.remember(&song.id, liked);
        store.save(who, now.ms);
        return;
    };
    let (reached, grew) = garden.like(&id, rules, now, liked);
    store.save(who, now.ms);
    if let Some(plant) = store.known(who).and_then(|garden| garden.plant(&id)).filter(|_| grew) {
        app.bloomed(who, plant, reached);
    }
    app.changed(store, who, Some(&id));
}

/// False if there is no such work.
pub fn tick(app: &App, store: &mut Store, rules: &Rules, body: &Value) -> bool {
    let now = app.clock.now();
    let due = body["due"].as_i64().filter(|due| *due > 0 && *due <= now.ms).map_or(now, clock::moment);
    let Some(id @ ("weather" | "night" | "bouquet")) = body["id"].as_str() else { return false };
    match id {
        "weather" => {
            // The same half hour always has the same weather, also when it is asked for twice.
            let weather = Weather::next(number(&format!("weather {}", due.ms / 60_000)));
            if weather == Weather::Rain {
                rain(app, store, rules, now);
            } else if weather != store.shared.weather {
                store.shared.weather = weather;
                store.save_shared();
                app.news.changed(EVERYONE, &["garden", "neighbours", "home"]);
            }
        }
        "night" => {
            let mut any = false;
            for id in store.ids() {
                if store.garden(&id).rest(now) {
                    store.save(&id, now.ms);
                    any = true;
                }
            }
            if any {
                app.all_changed();
            }
            app.art.tidy();
        }
        _ => {
            let mut any = false;
            for id in here(store) {
                let Some(bouquet) = store.garden(&id).tie(due).cloned() else { continue };
                store.save(&id, now.ms);
                let text = format!("{} from this week. You can save it as a playlist.", count(bouquet.flowers.len(), "song", "songs"));
                app.news.notice(&id, json!({"key": format!("bouquet:{}", bouquet.id), "title": "Your bouquet is ready", "text": text, "icon": "gift", "page": "bouquet", "item": bouquet.id}));
                any = true;
            }
            if any {
                app.all_changed();
            }
        }
    }
    store.mark(&format!("tick:{id}"), now.ms);
    true
}

/// Those who haven't turned the plugin off.
fn here(store: &Store) -> Vec<String> {
    store.all().filter(|(_, garden)| !garden.away).map(|(id, _)| id.to_owned()).collect()
}

/// Water for every plant that is awake. Says how many took it.
pub fn rain(app: &App, store: &mut Store, rules: &Rules, now: Moment) -> usize {
    store.shared.weather = Weather::Rain;
    store.save_shared();
    let mut watered = 0;
    for id in here(store) {
        let garden = store.garden(&id);
        let plants: Vec<String> = garden.plants.iter().map(|plant| plant.id.clone()).collect();
        let grown: Vec<_> = plants.into_iter().filter_map(|plant| Some((garden.water(&plant, rules, now, Water::Rain).ok().filter(|grown| grown.taken)?, plant))).collect();
        if grown.is_empty() {
            continue;
        }
        watered += grown.len();
        store.save(&id, now.ms);
        let opened = grown.iter().filter(|(grown, _)| grown.reached >= Some(crate::garden::Stage::Flower));
        for (grown, plant) in opened.take(FEW) {
            if let Some(plant) = store.known(&id).and_then(|garden| garden.plant(plant)) {
                app.bloomed(&id, plant, grown.reached);
            }
        }
    }
    app.all_changed();
    watered
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn weather_is_mostly_dry() {
        let rainy = (0..4000_u64).filter(|half| Weather::next(number(&format!("weather {half}"))) == Weather::Rain).count();
        assert!((40..160).contains(&rainy), "{rainy} of 4000");
    }
}
