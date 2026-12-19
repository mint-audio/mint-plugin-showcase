//! Every page, the card on Home and the tab in now playing. They say what there is; Mint draws it, in every theme.

use crate::{
    app::Ask,
    catalog, checks, clock,
    garden::{Bouquet, Cut, Garden, Moment, Plant, Shape, Song, Stage, Weather, What},
    mint::Answer,
    painter::{
        bed::{spot, Bed},
        flower::Look,
        sky::Light,
        Job,
    },
    sounds,
};
use serde_json::{json, Value};

type Page = Result<Value, Answer>;

/// Flowers on one page of the book.
const LEAF: usize = 120;

pub fn count(number: usize, one: &str, many: &str) -> String {
    if number == 1 { format!("1 {one}") } else { format!("{number} {many}") }
}

pub fn cut(text: &str, most: usize) -> String {
    if text.chars().count() <= most {
        return text.into();
    }
    let short: String = text.chars().take(most - 1).collect();
    format!("{}…", short.trim_end())
}

/// A member, for other members: it says nothing about who they are at Mint.
pub fn handle(id: &str) -> String {
    format!("{:012x}", crate::garden::number(&format!("neighbour:{id}")) >> 16)
}

/// Only with a name if they share their garden.
pub fn name_of(garden: Option<&Garden>) -> Option<&str> {
    garden.filter(|garden| garden.shared())?.name.as_deref()
}

fn title_of(garden: &Garden) -> String {
    if !garden.choices.garden_name.is_empty() {
        return garden.choices.garden_name.clone();
    }
    garden.name.as_ref().map_or_else(|| "A garden".into(), |name| format!("{name}’s garden"))
}

fn look(plant: &Plant, now: Moment) -> Look {
    flower(&plant.song, plant.stage, plant.rim(), plant.asleep(now))
}

fn flower(song: &Song, stage: Stage, golden: bool, asleep: bool) -> Look {
    Look { shape: Shape::of(&song.id), stage, color: song.tint(), golden, asleep, seed: (crate::garden::number(&song.id) % 1000) as u32 }
}

fn portrait(ask: &Ask, plant: &Plant) -> Option<String> {
    ask.app.art.picture(&format!("{} {}", ask.id, plant.id), &Job::Flower(look(plant, ask.now)))
}

fn bouquet_picture(ask: &Ask, id: &str, flowers: &[Cut]) -> Option<String> {
    let looks = flowers.iter().map(|cut| flower(&cut.song, Stage::Flower, cut.rim, false)).collect();
    ask.app.art.picture(&format!("{} {id}", ask.id), &Job::Bouquet(looks))
}

/// The bed as a picture with places to tap. Without a picture there is nothing to tap, and the page says it in words.
fn scene(ask: &Ask, id: &str, garden: &Garden, tap: impl Fn(&Plant) -> Option<Value>) -> Option<Value> {
    let (now, shared) = (ask.now, &ask.store.shared);
    let plants = garden.bed();
    let light = match garden.choices.sky.as_str() {
        "day" => Light::Day,
        "night" => Light::Night,
        _ => Light::at(now.minute),
    };
    let bed = Bed { light, weather: shared.weather, wind: shared.gate.wind, plants: plants.iter().map(|plant| look(plant, now)).collect() };
    let looks = bed.plants.clone();
    let picture = ask.app.art.picture(&format!("bed {id}"), &Job::Bed(bed))?;
    let time = match light {
        Light::Dawn => "in the early morning",
        Light::Day => "by day",
        Light::Dusk => "in the evening",
        Light::Night => "at night",
    };
    let weather = match shared.weather {
        Weather::Sun => "",
        Weather::Cloud => ", under clouds",
        Weather::Wind => ", in the wind",
        Weather::Rain => ", in the rain",
    };
    // Those in front are on top, so they come last here too.
    let spots: Vec<Value> = plants
        .iter()
        .enumerate()
        .filter_map(|(number, plant)| {
            let [x, y, w, h] = spot(number, plants.len(), &looks[number]);
            Some(json!({"x": x, "y": y, "w": w, "h": h, "label": label(plant, now), "tap": tap(plant)?}))
        })
        .collect();
    let what = if plants.is_empty() { "An empty bed".into() } else { format!("A bed with {}", count(plants.len(), "plant", "plants")) };
    Some(json!({"kind": "scene", "picture": picture, "ratio": 1.6, "alt": format!("{what} {time}{weather}"), "spots": spots}))
}

fn label(plant: &Plant, now: Moment) -> String {
    let state = match plant.stage {
        _ if plant.asleep(now) => "asleep",
        Stage::Seed => "a seed",
        Stage::Sprout => "a sprout",
        Stage::Bud => "with a bud",
        Stage::Flower => "in bloom",
        Stage::Bloom => "in full bloom",
    };
    format!("{}, {state}", plant.title())
}

/// What a flower is called under its picture.
fn state(plant: &Plant, now: Moment) -> &'static str {
    if plant.asleep(now) { "Asleep" } else { plant.stage.name() }
}

fn card(ask: &Ask, plant: &Plant) -> Value {
    json!({
        "title": plant.title(), "text": plant.song.artist, "picture": portrait(ask, plant), "icon": "flower", "badge": state(plant, ask.now),
        "colors": [plant.song.tint(), plant.song.tint()], "tap": {"page": "plant", "item": plant.id},
    })
}

fn tabs() -> Value {
    json!({"kind": "tabs", "tabs": [
        {"name": "Garden", "page": "garden"}, {"name": "Flower book", "page": "book"}, {"name": "Neighbours", "page": "neighbours"}, {"name": "Bouquet", "page": "bouquet"},
    ]})
}

/// What the next step is and how far away.
fn ahead(ask: &Ask, plant: &Plant) -> String {
    match plant.left(&ask.rules) {
        None => "In full bloom".into(),
        Some((left, next)) => {
            let what = match next {
                Stage::Sprout | Stage::Seed => "until it comes up",
                Stage::Bud => "until it has a bud",
                Stage::Flower => "until it opens",
                Stage::Bloom => "until it is in full bloom",
            };
            format!("{} more {} {what}", if left == 1 { "One".into() } else { left.to_string() }, if left == 1 { "watering" } else { "waterings" })
        }
    }
}

pub fn screen(ask: &mut Ask, page: &str, item: Option<&str>) -> Page {
    if page == "manage" && ask.admin {
        // Before it is drawn, because the checklist is on it.
        ask.mark("page:manage");
    }
    let screen = match (page, item) {
        ("garden", None) => garden(ask),
        ("plant", Some(id)) => plant(ask, id)?,
        ("book", leaf) => book(ask, leaf.map_or(Some(1), |leaf| leaf.parse().ok()).filter(|leaf| *leaf > 0).ok_or(Answer::Gone)?)?,
        ("neighbours", None) => neighbours(ask),
        ("neighbours", Some(handle)) => neighbour(ask, handle)?,
        ("bouquet", id) => bouquet(ask, id)?,
        ("manage", None) if ask.admin => manage(ask),
        _ => return Err(Answer::Gone),
    };
    ask.mark(&format!("page:{page}"));
    if matches!(page, "neighbours") && ask.store.all().any(|(id, garden)| id != ask.id && !garden.plants.is_empty() && name_of(Some(garden)).is_some()) {
        ask.mark("names");
    }
    Ok(screen)
}

fn garden(ask: &Ask) -> Value {
    let (garden, now) = (ask.mine(), ask.now);
    let title = title_of(garden);
    let scene = scene(ask, &ask.id, garden, |plant| Some(json!({"page": "plant", "item": plant.id})));
    let tint = scene.as_ref().map(|scene| scene["picture"].clone());
    let mut blocks = Vec::new();

    if garden.plants.is_empty() {
        let text = if garden.choices.auto {
            "Finish any song and something will come up. Every song is its own flower, in the colour of its cover."
        } else {
            "Choose “Plant in my garden” in the menu of a song, then play it and watch it grow."
        };
        blocks.push(json!({"kind": "hero", "kicker": "Song Garden", "title": title, "text": "A bed, some sun and no plants yet"}));
        blocks.push(tabs());
        blocks.extend(scene);
        blocks.push(json!({"kind": "empty", "icon": "sprout", "title": "Nothing here yet", "text": text, "button": {"label": "Find a song", "icon": "search", "tap": {"open": "search"}}}));
    } else {
        let flowering = garden.flowering(now);
        let bed = garden.bed();
        // The flower that somebody looked after last is the face of the garden.
        let best = bed.iter().filter(|plant| plant.stage >= Stage::Flower).max_by_key(|plant| plant.cared).or_else(|| bed.iter().max_by_key(|plant| (plant.stage, plant.cared)));
        let songs: Vec<Value> = bed.iter().map(|plant| json!({"song": plant.song.id})).collect();
        blocks.push(json!({
            "kind": "hero", "kicker": "Song Garden", "title": title,
            "text": format!("{}, {} in bloom", count(garden.plants.len(), "plant", "plants"), if flowering == 0 { "none".into() } else { flowering.to_string() }),
            "picture": best.and_then(|plant| portrait(ask, plant)),
            "buttons": [{"label": "Play my garden", "icon": "play", "tone": "main", "tap": {"play": songs}}],
        }));
        blocks.push(tabs());
        if ask.store.shared.weather == Weather::Rain {
            blocks.push(json!({"kind": "notice", "tone": "good", "icon": "rain", "text": "It is raining. Every plant that is awake got some water."}));
        }
        blocks.extend(scene);
        let asleep = garden.plants.iter().filter(|plant| plant.asleep(now)).count();
        let week: u32 = garden.days.range(now.day - 6..=now.day).map(|(_, count)| count).sum();
        let mut stats = vec![
            json!({"value": flowering.to_string(), "label": "in bloom", "icon": "flower", "tone": "accent"}),
            json!({"value": (garden.plants.len() - flowering - asleep).to_string(), "label": "growing", "icon": "sprout"}),
            json!({"value": week.to_string(), "label": if week == 1 { "watering this week" } else { "waterings this week" }, "icon": "drop"}),
        ];
        if asleep > 0 {
            stats.push(json!({"value": asleep.to_string(), "label": "asleep", "icon": "moon"}));
        }
        if garden.golden > 0 {
            stats.push(json!({"value": garden.golden.to_string(), "label": if garden.golden == 1 { "golden seed" } else { "golden seeds" }, "icon": "star", "tone": "warn"}));
        }
        blocks.push(json!({"kind": "stats", "stats": stats}));
        let thirsty: Vec<Value> = garden.thirsty(&ask.rules, now).into_iter().take(5).map(|plant| json!({"song": plant.song.id, "note": state(plant, now)})).collect();
        if !thirsty.is_empty() {
            blocks.push(json!({"kind": "songs", "title": "Thirsty today", "songs": thirsty}));
        }
        if let Some(bouquet) = garden.bouquets.last().filter(|bouquet| now.day - bouquet.day < 3) {
            blocks.push(json!({"kind": "cards", "as": "feature", "cards": [{
                "kicker": "Tied for you", "title": "This week’s bouquet", "text": count(bouquet.flowers.len(), "flower", "flowers"), "icon": "gift",
                "picture": bouquet_picture(ask, &bouquet.id, &bouquet.flowers), "tap": {"page": "bouquet", "item": bouquet.id},
            }]}));
        }
        let mut blooming: Vec<&Plant> = garden.plants.iter().filter(|plant| plant.stage >= Stage::Flower && !plant.asleep(now)).collect();
        blooming.sort_by_key(|plant| std::cmp::Reverse(plant.cared));
        if blooming.len() > 1 {
            let cards: Vec<Value> = blooming.iter().take(12).map(|plant| card(ask, plant)).collect();
            blocks.push(json!({"kind": "heading", "title": "In bloom", "button": {"label": "Show all", "tap": {"page": "book"}}}));
            blocks.push(json!({"kind": "cards", "as": "shelf", "cards": cards}));
        }
        let bars: Vec<Value> = (0..14)
            .rev()
            .map(|back| {
                let count = garden.days.get(&(now.day - back)).copied().unwrap_or(0);
                let (short, long) = clock::before(now, back);
                json!({"label": short, "value": count, "text": format!("{long}: {}", self::count(count as usize, "watering", "waterings"))})
            })
            .collect();
        blocks.push(json!({"kind": "bars", "title": "Waterings", "text": "The last 14 days", "bars": bars}));
        if garden.plants.len() < 4 || asleep > 0 {
            blocks.push(json!({"kind": "text", "text": "Play a song to its end and its plant gets water. A like counts twice. Plants you leave alone for three weeks **fall asleep**, and one play wakes them."}));
        }
    }
    blocks.push(json!({"kind": "heading", "title": "Garden Sounds", "text": "Made by this plugin, for you and your plants", "button": {"label": "Open the album", "tap": {"own": catalog::album()}}}));
    let own: Vec<Value> = sounds::ALL.iter().map(|sound| json!({"own": catalog::song(sound)})).collect();
    blocks.push(json!({"kind": "songs", "songs": own}));

    let mut more = vec![json!({"label": "Say the magic word", "icon": "sparkles", "tap": {"sheet": {"title": "The magic word", "blocks": [
        {"kind": "text", "text": "Your administrator knows it. Whoever says it in their garden gets a golden seed."},
        {"kind": "form", "act": "say_word", "button": "Say it", "fields": [{"id": "word", "kind": "text", "label": "Magic word", "max": 40, "needed": true}]},
    ]}}})];
    if !garden.plants.is_empty() {
        more.push(json!({"label": "Add my garden to the queue", "icon": "list", "tap": {"act": "queue_garden"}}));
        more.push(json!({"label": "Copy what is growing", "icon": "book", "tap": {"act": "copy_garden"}}));
    }
    more.push(json!({"label": "Find more songs", "icon": "search", "tap": {"act": "find_songs"}}));
    more.push(json!({"label": "Copy a link", "icon": "upload", "tap": {"link": "garden"}}));
    more.push(json!({"label": "Settings", "icon": "settings", "tap": {"open": "settings"}}));
    // The light outside changes by itself.
    json!({"title": title, "tint": tint, "blocks": blocks, "more": more, "refresh": 900})
}

fn plant(ask: &Ask, id: &str) -> Page {
    let (rules, now) = (&ask.rules, ask.now);
    let plant = ask.mine().plant(id).ok_or(Answer::Gone)?;
    let picture = portrait(ask, plant);
    let by = match (&plant.name, &plant.song.artist) {
        (Some(_), Some(artist)) => format!("{} by {artist}", plant.song.title),
        (Some(_), None) => plant.song.title.clone(),
        (None, Some(artist)) => artist.clone(),
        (None, None) => String::new(),
    };
    let mut buttons = Vec::new();
    if plant.button(rules, now) {
        buttons.push(json!({"label": "Water", "icon": "drop", "tone": "main", "tap": {"act": "water", "with": {"plant": id}}}));
    }
    buttons.push(json!({"label": "Play", "icon": "play", "tap": {"play": [{"song": plant.song.id}]}}));
    let kind = if plant.stage >= Stage::Flower { plant.shape().name().to_owned() } else { format!("{} of a {}", plant.stage.name().to_lowercase(), plant.shape().name()) };
    let kicker = match (plant.golden, plant.liked) {
        (true, _) => format!("Golden {kind}"),
        (_, true) => format!("Liked {kind}"),
        _ => capital(&kind),
    };
    let mut blocks = vec![json!({"kind": "hero", "kicker": kicker, "title": plant.title(), "text": Some(by).filter(|by| !by.is_empty()), "picture": picture, "buttons": buttons})];
    if plant.asleep(now) {
        blocks.push(json!({"kind": "notice", "tone": "warn", "icon": "moon", "title": "It is asleep", "text": "Nobody has looked after it for three weeks. One play wakes it."}));
    }
    let today = if plant.full(rules, now) {
        "It has had all the water it can take today.".into()
    } else {
        format!("{} so far, {} of {} today", count(plant.waterings as usize, "watering", "waterings"), plant.taken(now), rules.most)
    };
    blocks.push(json!({"kind": "progress", "label": ahead(ask, plant), "text": today, "value": plant.part(rules, 0), "tone": if plant.stage >= Stage::Flower { "good" } else { "accent" }}));
    blocks.push(json!({"kind": "songs", "songs": [{"song": plant.song.id, "note": state(plant, now)}]}));
    let diary: Vec<Value> = plant
        .diary
        .iter()
        .rev()
        .take(14)
        .map(|entry| {
            let (icon, text) = match entry.what {
                What::Planted => ("sprout", "Planted".into()),
                What::PlantedGolden => ("star", "Grew from a golden seed".into()),
                What::Played => ("music", "You played it".into()),
                What::Watered => ("drop", "You watered it".into()),
                What::Helped => ("people", format!("{} watered it", name_of(ask.store.known(&entry.by)).unwrap_or("A neighbour"))),
                What::Rain => ("rain", "It rained".into()),
                What::Liked => ("heart", "You liked it".into()),
                What::Unliked => ("heart", "You took your like back".into()),
                What::Sprouted => ("sprout", "Came up".into()),
                What::Budded => ("leaf", "Got a bud".into()),
                What::Flowered => ("flower", "Opened".into()),
                What::Bloomed => ("sparkles", "Reached full bloom".into()),
                What::Slept => ("moon", "Fell asleep".into()),
                What::Woke => ("sun", "Woke up".into()),
                What::Renamed => ("pencil", "Got a new name".into()),
            };
            json!({"icon": icon, "title": text, "value": clock::words(entry.at, now)})
        })
        .collect();
    blocks.push(json!({"kind": "rows", "title": "Diary", "rows": diary}));
    blocks.push(json!({"kind": "buttons", "buttons": [
        {"label": "Rename", "icon": "pencil", "tap": {"sheet": {"title": "A name for this plant", "blocks": [
            {"kind": "form", "act": "rename", "button": "Save", "with": {"plant": id}, "fields": [
                {"id": "name", "kind": "text", "label": "Name", "help": "Leave it empty to use the song’s title.", "max": 40, "placeholder": cut(&plant.song.title, 40), "value": plant.name},
            ]},
        ]}}},
        {"label": "Copy a link", "icon": "upload", "tap": {"act": "link_plant", "with": {"plant": id}}},
        {"label": "Dig up", "icon": "trash", "tone": "danger", "tap": {"act": "dig", "with": {"plant": id}, "ask": {
            "title": format!("Dig up “{}”?", cut(plant.title(), 60)), "text": "Its diary goes too. Play the song again and a new one grows.", "yes": "Dig up", "danger": true,
        }}},
    ]}));
    Ok(json!({"title": plant.title(), "tint": picture, "blocks": blocks}))
}

fn book(ask: &Ask, leaf: usize) -> Page {
    let (garden, now) = (ask.mine(), ask.now);
    let group = |plant: &Plant| if plant.asleep(now) { 2 } else { usize::from(plant.stage < Stage::Flower) };
    let mut plants: Vec<&Plant> = garden.plants.iter().collect();
    plants.sort_by_key(|plant| (group(plant), std::cmp::Reverse((plant.stage, plant.cared))));
    let leaves = plants.len().div_ceil(LEAF).max(1);
    if leaf > leaves {
        return Err(Answer::Gone);
    }
    let text = if plants.is_empty() { "Every song you finish gets a page".into() } else { format!("{} so far", count(plants.len(), "plant", "plants")) };
    let mut blocks = vec![json!({"kind": "heading", "title": "Flower book", "text": text}), tabs()];
    if plants.is_empty() {
        blocks.push(json!({"kind": "empty", "icon": "book", "title": "The book is empty", "text": "Finish any song and its flower is pressed in here."}));
    }
    let shown = &plants[(leaf - 1) * LEAF..plants.len().min(leaf * LEAF)];
    for (number, name) in ["In bloom", "Growing", "Asleep"].into_iter().enumerate() {
        let all = plants.iter().filter(|plant| group(plant) == number).count();
        let of_group: Vec<&&Plant> = shown.iter().filter(|plant| group(plant) == number).collect();
        for (at, part) in of_group.chunks(60).enumerate() {
            let cards: Vec<Value> = part.iter().map(|plant| card(ask, plant)).collect();
            let title = (at == 0).then_some(name);
            blocks.push(json!({"kind": "cards", "as": "grid", "title": title, "text": title.map(|_| count(all, "plant", "plants")), "cards": cards}));
        }
    }
    let mut turn = Vec::new();
    if leaf > 1 {
        turn.push(json!({"label": "Page before", "tap": {"page": "book", "item": (leaf - 1).to_string()}}));
    }
    if leaf < leaves {
        turn.push(json!({"label": "Next page", "tap": {"page": "book", "item": (leaf + 1).to_string()}}));
    }
    if !turn.is_empty() {
        blocks.push(json!({"kind": "buttons", "buttons": turn}));
    }
    Ok(json!({"title": "Flower book", "blocks": blocks}))
}

/// Why somebody can't water a neighbour's plants, if they can't.
fn closed(ask: &Ask) -> Option<Value> {
    let gate = &ask.store.shared.gate;
    if !ask.rules.visitors {
        return Some(json!({"kind": "notice", "tone": "plain", "icon": "lock", "text": "You can look at the gardens, but only their owners water them on this server."}));
    }
    if gate.open(ask.now) || ask.mine().let_in == ask.now.day {
        return None;
    }
    let days = match gate.days.as_str() {
        "week" => ", Monday to Friday",
        "weekend" => ", at weekends",
        _ => "",
    };
    let key = gate.key.as_ref().map(|_| {
        json!({"label": "Use a key", "icon": "lock", "tap": {"sheet": {"title": "Open the gate", "blocks": [
            {"kind": "form", "act": "open_gate", "button": "Open", "fields": [{"id": "key", "kind": "secret", "label": "Key", "needed": true}]},
        ]}}})
    });
    Some(json!({
        "kind": "notice", "tone": "warn", "icon": "clock", "title": "The gate is closed",
        "text": format!("Neighbours can water plants from {} to {}{days}.", clock::hour(gate.from), clock::hour(gate.until)), "button": key,
    }))
}

fn neighbours(ask: &Ask) -> Value {
    let (me, now) = (ask.mine(), ask.now);
    let mut blocks = vec![json!({"kind": "heading", "title": "Neighbours", "text": "Members who let others see their garden"}), tabs()];
    let sign = ask.store.shared.gate.sign.trim();
    if !sign.is_empty() {
        blocks.push(json!({"kind": "notice", "tone": "accent", "icon": "home", "text": sign}));
    }
    if !me.choices.shared {
        blocks.push(json!({"kind": "notice", "tone": "plain", "icon": "eye", "title": "Only you can see your garden", "text": "Switch on “Let neighbours see my garden” in the settings of Song Garden, and others can visit you and water your plants.", "button": {"label": "Open settings", "tap": {"open": "settings"}}}));
    }
    let closed = closed(ask);
    let open = closed.is_none();
    let mut gardens: Vec<(&str, &Garden)> = ask.store.all().filter(|(id, garden)| *id != ask.id && garden.shared() && !garden.plants.is_empty()).collect();
    gardens.sort_by_key(|(_, garden)| std::cmp::Reverse((garden.flowering(now), garden.plants.len())));
    if !gardens.is_empty() {
        blocks.extend(closed);
    }
    let rows: Vec<Value> = gardens
        .iter()
        .take(100)
        .map(|(id, garden)| {
            let who = handle(id);
            let best = garden.bed().into_iter().max_by_key(|plant| (plant.stage, plant.cared));
            let picture = best.and_then(|plant| ask.app.art.picture(&format!("{id} {}", plant.id), &Job::Flower(look(plant, now))));
            let plants = format!("{}, {} in bloom", count(garden.plants.len(), "plant", "plants"), garden.flowering(now));
            let title = title_of(garden);
            let text = match name_of(Some(garden)) {
                Some(name) if !title.contains(name) => format!("{name} · {plants}"),
                _ => plants,
            };
            let menu = open.then(|| json!([
                {"label": "Water a plant", "icon": "drop", "tap": {"act": "help", "with": {"garden": who}}},
                {"label": "Visit", "icon": "eye", "tap": {"page": "neighbours", "item": who}},
            ]));
            json!({"title": title, "text": text, "icon": "flower", "picture": picture, "tap": {"page": "neighbours", "item": who}, "menu": menu})
        })
        .collect();
    if rows.is_empty() {
        blocks.push(json!({"kind": "empty", "icon": "people", "title": "Nobody next door yet", "text": "As soon as another member shares their garden, you can visit it here."}));
    } else {
        blocks.push(json!({"kind": "rows", "rows": rows}));
    }
    json!({"title": "Neighbours", "blocks": blocks})
}

/// The id of whoever this is, if they share their garden.
pub fn owner(ask: &Ask, who: &str) -> Option<String> {
    ask.store.all().find(|(id, garden)| garden.shared() && handle(id) == who).map(|(id, _)| id.to_owned())
}

fn neighbour(ask: &Ask, who: &str) -> Page {
    let id = owner(ask, who).ok_or(Answer::Gone)?;
    if id == ask.id {
        // Somebody sent them the link to their own.
        return Ok(self::garden(ask));
    }
    let (garden, now) = (ask.store.known(&id).ok_or(Answer::Gone)?, ask.now);
    let closed = closed(ask);
    let open = closed.is_none();
    let scene = scene(ask, &id, garden, |plant| {
        open.then(|| json!({"act": "help", "with": {"garden": who, "plant": plant.id}, "ask": {"title": format!("Water “{}”?", cut(plant.title(), 60)), "yes": "Water"}}))
    });
    let tint = scene.as_ref().map(|scene| scene["picture"].clone());
    let title = title_of(garden);
    let kicker = name_of(Some(garden)).filter(|name| !title.contains(name)).unwrap_or("Next door");
    let buttons = open.then(|| json!([{"label": "Water a plant", "icon": "drop", "tone": "main", "tap": {"act": "help", "with": {"garden": who}}}]));
    let text = format!("{}, {} in bloom", count(garden.plants.len(), "plant", "plants"), garden.flowering(now));
    let mut blocks = vec![json!({"kind": "hero", "kicker": kicker, "title": title, "text": text, "buttons": buttons})];
    blocks.extend(closed);
    blocks.extend(scene);
    if open {
        blocks.push(json!({"kind": "text", "text": "Tap a plant to give it some water. Each takes it from you once a day."}));
    }
    Ok(json!({"title": title, "tint": tint, "blocks": blocks}))
}

pub fn bouquet_title(bouquet: &Bouquet) -> String {
    format!("Bouquet of {}", clock::date(bouquet.at))
}

fn bouquet(ask: &Ask, id: Option<&str>) -> Page {
    let (garden, now) = (ask.mine(), ask.now);
    let chosen = match id {
        Some(id) => Some(garden.bouquets.iter().find(|bouquet| bouquet.id == id).ok_or(Answer::Gone)?),
        // The one of this week, until the next week has something of its own.
        None => garden.bouquets.last().filter(|bouquet| now.day - bouquet.day < 3),
    };
    let growing;
    let (bouquet, title, text) = if let Some(bouquet) = chosen {
        let text = format!("{} of that week", count(bouquet.flowers.len(), "flower", "flowers"));
        (bouquet, bouquet_title(bouquet), text)
    } else {
        growing = Bouquet { id: "now".into(), at: now.ms, day: now.day, flowers: garden.best(now) };
        (&growing, "This week’s flowers".into(), "They are tied on Sunday at six in the evening".into())
    };
    let mut blocks = Vec::new();
    let mut tint = None;
    if bouquet.flowers.is_empty() {
        blocks.push(json!({"kind": "heading", "title": "Bouquet", "text": text}));
        blocks.push(tabs());
        blocks.push(json!({"kind": "empty", "icon": "gift", "title": "Nothing to tie yet", "text": "On Sunday, the songs in bloom that you played this week become a bouquet. You can save it as a playlist."}));
    } else {
        let picture = bouquet_picture(ask, &bouquet.id, &bouquet.flowers);
        tint = picture.clone();
        blocks.push(json!({"kind": "hero", "kicker": "Bouquet", "title": title, "text": text, "picture": picture, "buttons": [
            {"label": "Play", "icon": "play", "tone": "main", "tap": {"act": "play_bouquet", "with": {"bouquet": bouquet.id}}},
            {"label": "Save as playlist", "icon": "plus", "tap": {"act": "save_bouquet", "with": {"bouquet": bouquet.id}}},
        ]}));
        blocks.push(tabs());
        let songs: Vec<Value> = bouquet.flowers.iter().map(|cut| json!({"song": cut.song.id, "note": capital(Shape::of(&cut.song.id).name())})).collect();
        blocks.push(json!({"kind": "songs", "title": "Its flowers", "numbered": true, "songs": songs}));
    }
    let earlier: Vec<Value> = garden
        .bouquets
        .iter()
        .rev()
        .filter(|other| other.id != bouquet.id)
        .map(|other| {
            let picture = bouquet_picture(ask, &other.id, &other.flowers);
            json!({"title": clock::date(other.at), "text": count(other.flowers.len(), "flower", "flowers"), "icon": "gift", "picture": picture, "tap": {"page": "bouquet", "item": other.id}})
        })
        .collect();
    if !earlier.is_empty() {
        blocks.push(json!({"kind": "cards", "as": "shelf", "title": "Earlier bouquets", "cards": earlier}));
    }
    Ok(json!({"title": title, "tint": tint, "blocks": blocks}))
}

fn manage(ask: &Ask) -> Value {
    let (store, now) = (&*ask.store, ask.now);
    let gardens: Vec<&Garden> = store.all().map(|(_, garden)| garden).filter(|garden| !garden.away && !garden.plants.is_empty()).collect();
    let sum = |of: &dyn Fn(&Garden) -> usize| gardens.iter().map(|garden| of(garden)).sum::<usize>();
    let today = sum(&|garden| garden.days.get(&now.day).copied().unwrap_or(0) as usize);
    let weather = match store.shared.weather {
        Weather::Sun => ("sun", "sunny"),
        Weather::Cloud => ("cloud", "cloudy"),
        Weather::Wind => ("wind", "windy"),
        Weather::Rain => ("rain", "raining"),
    };
    let mut blocks = vec![
        json!({"kind": "heading", "title": "Look after the gardens", "text": format!("All gardens together. Outside it is {}.", weather.1)}),
        json!({"kind": "stats", "stats": [
            {"value": gardens.len().to_string(), "label": if gardens.len() == 1 { "garden" } else { "gardens" }, "icon": "home"},
            {"value": sum(&|garden| garden.plants.len()).to_string(), "label": "plants", "icon": "sprout"},
            {"value": sum(&|garden| garden.flowering(now)).to_string(), "label": "in bloom", "icon": "flower", "tone": "accent"},
            {"value": today.to_string(), "label": if today == 1 { "watering today" } else { "waterings today" }, "icon": "drop"},
        ]}),
    ];
    let painter = ask.app.art.painter.json();
    if painter["state"] == "stopped" {
        blocks.push(json!({"kind": "notice", "tone": "warn", "icon": "picture", "title": "The painter is away", "text": "Pages show the pictures that are there. New ones come when it is back, usually within a minute."}));
    }
    blocks.push(json!({"kind": "buttons", "buttons": [
        {"label": "Make it rain", "icon": "rain", "tone": "main", "tap": {"act": "admin.rain", "ask": {"title": "Make it rain?", "text": "Every plant that is awake gets some water, in all gardens.", "yes": "Make it rain"}}},
        {"label": "Send me a test message", "icon": "bell", "tap": {"act": "admin.message"}},
        {"label": "Send the painter away", "icon": "picture", "tap": {"act": "admin.painter", "ask": {"title": "Send the painter away?", "text": "Its program stops, as if it had crashed. Mint’s Health page says so, and it comes back by itself after a moment.", "yes": "Send away"}}},
    ]}));
    // Who doesn't share isn't named here either.
    let mut lively: Vec<&&Garden> = gardens.iter().filter(|garden| garden.shared()).collect();
    lively.sort_by_key(|garden| std::cmp::Reverse(garden.days.range(now.day - 6..).map(|(_, count)| count).sum::<u32>()));
    let hidden = gardens.len() - lively.len();
    let mut rows: Vec<Value> = lively
        .iter()
        .take(8)
        .map(|garden| {
            let week: u32 = garden.days.range(now.day - 6..).map(|(_, count)| count).sum();
            json!({"title": title_of(garden), "text": format!("{}, {} in bloom", count(garden.plants.len(), "plant", "plants"), garden.flowering(now)), "icon": "flower", "value": format!("{week} this week")})
        })
        .collect();
    if hidden > 0 {
        rows.push(json!({"title": count(hidden, "garden that nobody shares", "gardens that nobody shares"), "icon": "lock"}));
    }
    if !rows.is_empty() {
        blocks.push(json!({"kind": "rows", "title": "The liveliest gardens", "rows": rows}));
    }
    let gate = &store.shared.gate;
    blocks.push(json!({"kind": "heading", "title": "Garden hours", "text": "When neighbours can water each other’s plants"}));
    blocks.push(json!({"kind": "form", "act": "admin.hours", "button": "Save", "fields": [
        {"id": "hours", "kind": "switch", "label": "The gate has opening hours", "value": gate.hours},
        {"id": "days", "kind": "choice", "label": "Open on", "value": gate.days, "options": [{"value": "all", "label": "Every day"}, {"value": "week", "label": "Monday to Friday"}, {"value": "weekend", "label": "Saturday and Sunday"}]},
        {"id": "from", "kind": "time", "label": "Opens at", "value": clock::hour(gate.from)},
        {"id": "until", "kind": "time", "label": "Closes at", "value": clock::hour(gate.until)},
        {"id": "help", "kind": "number", "label": "Waterings a visitor can give away in a day", "min": 1, "max": 20, "step": 1, "value": gate.help},
        {"id": "wind", "kind": "slider", "label": "How much the plants lean", "min": 0, "max": 10, "step": 1, "value": gate.wind},
        {"id": "sign", "kind": "text", "label": "Sign at the gate", "help": "Everybody reads it on the page Neighbours.", "long": true, "max": 200, "placeholder": "Please mind the seedlings", "value": gate.sign},
        {"id": "key", "kind": "secret", "label": "Key for the gate", "help": "Whoever has it can come in at any time.", "saved": gate.key.is_some()},
    ]}));
    blocks.push(checklist(ask, &painter));
    blocks.push(json!({"kind": "text", "text": "This plugin is there to show what a plugin can do. Each line above ticks itself when that has really worked on this server, so it also tells you whether Mint does its part."}));
    json!({"title": "Look after the gardens", "blocks": blocks})
}

fn checklist(ask: &Ask, painter: &Value) -> Value {
    let known = &ask.store.shared.checks;
    let rows: Vec<Value> = checks::ALL
        .iter()
        .map(|check| {
            let missing: Vec<&str> = check.parts.iter().filter(|(key, _)| !known.contains_key(*key)).map(|(_, words)| *words).collect();
            let last = check.parts.iter().filter_map(|(key, _)| known.get(*key)).max();
            let away = check.name == "A second program" && painter["state"] == "stopped";
            if missing.is_empty() && !away {
                return json!({"icon": "check", "tone": "good", "title": check.name, "text": check.place, "value": last.map(|last| clock::words(*last, ask.now))});
            }
            let text = if away {
                painter["note"].as_str().unwrap_or_default().to_owned()
            } else if missing.len() > 4 {
                format!("Still to try: {} and {} more", missing[..3].join(", "), missing.len() - 3)
            } else {
                format!("Still to try: {}", missing.join(", "))
            };
            let done = check.parts.len() - missing.len();
            json!({"icon": if away { "eye" } else { "clock" }, "tone": if away { "warn" } else { "plain" }, "title": check.name, "text": text, "value": format!("{done} of {}", check.parts.len())})
        })
        .collect();
    json!({"kind": "rows", "title": "What this plugin shows", "rows": rows})
}

pub fn home(ask: &mut Ask) -> Page {
    let (garden, now) = (ask.mine(), ask.now);
    let newest = garden.plants.iter().filter(|plant| plant.stage >= Stage::Flower && !plant.asleep(now) && now.day - plant.cared_day < 7).max_by_key(|plant| plant.cared);
    let next = garden.thirsty(&ask.rules, now).into_iter().next();
    let card = if let Some(plant) = newest {
        json!({"title": format!("{} is in {}", cut(plant.title(), 60), if plant.stage == Stage::Bloom { "full bloom" } else { "bloom" }),
            "text": format!("{} in your garden", count(garden.plants.len(), "plant", "plants")), "picture": portrait(ask, plant), "tap": {"page": "garden"}})
    } else if let Some(plant) = next {
        json!({"title": format!("{} is thirsty", cut(plant.title(), 60)), "text": ahead(ask, plant), "picture": portrait(ask, plant), "tap": {"page": "garden"}})
    } else if garden.plants.is_empty() {
        let picture = scene(ask, &ask.id, garden, |_| None).map(|scene| scene["picture"].clone());
        json!({"title": "Your garden is waiting", "text": "Finish any song and something will come up", "picture": picture, "tap": {"page": "garden"}})
    } else {
        let picture = scene(ask, &ask.id, garden, |_| None).map(|scene| scene["picture"].clone());
        json!({"title": title_of(garden), "text": format!("{}, all looked after", count(garden.plants.len(), "plant", "plants")), "picture": picture, "tap": {"page": "garden"}})
    };
    let mut card = card;
    card["kicker"] = json!("Song Garden");
    card["icon"] = json!("flower");
    Ok(json!({"card": card}))
}

/// The plant of the song that is playing.
pub fn panel(ask: &mut Ask, song: &Value) -> Page {
    let song = Song::read(song).ok_or(Answer::Gone)?;
    ask.mark("panel");
    let (garden, rules, now) = (ask.mine(), &ask.rules, ask.now);
    let colors = json!([song.tint(), song.tint()]);
    let Some(plant) = garden.of_song(&song.id) else {
        let shape = Shape::of(&song.id).name();
        let mut blocks = vec![json!({"kind": "hero", "title": "Not in your garden yet", "text": format!("This song would be a {shape}.")})];
        if garden.choices.auto {
            blocks.push(json!({"kind": "progress", "label": "Finish this song and it comes up", "live": {"from": 0.0, "to": 1.0}, "tone": "accent"}));
        }
        blocks.push(json!({"kind": "buttons", "buttons": [{"label": "Plant it now", "icon": "sprout", "tone": "main", "tap": {"act": "plant_this"}}]}));
        return Ok(json!({"blocks": blocks, "colors": colors}));
    };
    let mut blocks = vec![json!({"kind": "hero", "kicker": capital(plant.shape().name()), "title": plant.title(), "text": state(plant, now), "picture": portrait(ask, plant)})];
    let (from, to) = (plant.part(rules, 0), plant.part(rules, 1));
    blocks.push(if plant.stage == Stage::Bloom {
        json!({"kind": "progress", "label": "In full bloom", "text": count(plant.waterings as usize, "watering", "waterings"), "value": 1.0, "tone": "good"})
    } else if plant.full(rules, now) {
        json!({"kind": "progress", "label": ahead(ask, plant), "text": "It has had all the water it can take today.", "value": from})
    } else {
        let label = if plant.asleep(now) { "Finish this song and it wakes up" } else { "Finish this song and it grows" };
        json!({"kind": "progress", "label": label, "text": ahead(ask, plant), "live": {"from": from, "to": to}, "tone": "accent"})
    });
    let mut buttons = Vec::new();
    if plant.button(rules, now) {
        buttons.push(json!({"label": "Water", "icon": "drop", "tone": "main", "tap": {"act": "water", "with": {"plant": plant.id}}}));
    }
    buttons.push(json!({"label": "Show the plant", "icon": "flower", "tap": {"page": "plant", "item": plant.id}}));
    blocks.push(json!({"kind": "buttons", "buttons": buttons}));
    Ok(json!({"blocks": blocks, "colors": colors}))
}

/// The same words, beginning with a capital.
fn capital(words: &str) -> String {
    words[..1].to_uppercase() + &words[1..]
}
