//! The rules of the garden. Nothing here reads a clock or a file: the time comes in with every call.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;

/// Plants one member can have.
pub const PLANTS: usize = 1000;
/// Plants in the bed: those that were looked after last.
pub const BED: usize = 12;
/// Days without care until a plant sleeps.
pub const SLEEPS_AFTER: i64 = 21;
/// Days of waterings that are kept, for the bars and the bouquets.
const DAYS: i64 = 14;
const DIARY: usize = 40;
const BOUQUETS: usize = 26;
/// Likes that wait for a plant.
const LIKES: usize = 500;
/// Flowers in a bouquet.
const BOUND: usize = 7;
pub const DAY_MS: i64 = 86_400_000;

/// A moment as people where the server is would say it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Moment {
    /// Unix time.
    pub ms: i64,
    /// Days, counted from some day long ago. Only differences matter.
    pub day: i64,
    /// Of the day.
    pub minute: u32,
    /// 0 is Monday.
    pub weekday: u32,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Shape {
    Daisy,
    Tulip,
    Rose,
    Bell,
    Star,
    Puff,
}

impl Shape {
    pub const ALL: [Self; 6] = [Self::Daisy, Self::Tulip, Self::Rose, Self::Bell, Self::Star, Self::Puff];

    /// The same song has the same shape in every garden.
    pub fn of(song: &str) -> Self {
        Self::ALL[(number(song) % 6) as usize]
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Daisy => "daisy",
            Self::Tulip => "tulip",
            Self::Rose => "rose",
            Self::Bell => "bellflower",
            Self::Star => "lily",
            Self::Puff => "hydrangea",
        }
    }
}

/// A number that is always the same for the same text.
pub fn number(text: &str) -> u64 {
    let sum = Sha256::digest(text.as_bytes());
    u64::from_be_bytes(sum[..8].try_into().expect("eight bytes"))
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Stage {
    #[default]
    Seed,
    Sprout,
    Bud,
    Flower,
    Bloom,
}

impl Stage {
    pub const ALL: [Self; 5] = [Self::Seed, Self::Sprout, Self::Bud, Self::Flower, Self::Bloom];

    pub fn name(self) -> &'static str {
        match self {
            Self::Seed => "Seed",
            Self::Sprout => "Sprout",
            Self::Bud => "Bud",
            Self::Flower => "Flower",
            Self::Bloom => "Full bloom",
        }
    }

    fn next(self) -> Option<Self> {
        Self::ALL.get(self as usize + 1).copied()
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Speed {
    Slow,
    #[default]
    Usual,
    Fast,
}

impl Speed {
    /// How many waterings a stage takes, counted from the seed.
    pub fn needs(self, stage: Stage) -> u32 {
        let steps = match self {
            Self::Slow => [0, 2, 5, 9, 18],
            Self::Usual => [0, 1, 3, 5, 10],
            Self::Fast => [0, 1, 2, 3, 6],
        };
        steps[stage as usize]
    }

    fn stage(self, waterings: u32) -> Stage {
        Stage::ALL.into_iter().rev().find(|stage| waterings >= self.needs(*stage)).unwrap_or_default()
    }
}

/// What administrators chose. Mint sends it with every question.
#[derive(Clone, Debug, PartialEq)]
pub struct Rules {
    pub speed: Speed,
    /// The most a plant takes in a day.
    pub most: u32,
    pub visitors: bool,
    pub magic: String,
}

impl Default for Rules {
    fn default() -> Self {
        Self { speed: Speed::Usual, most: 3, visitors: true, magic: String::new() }
    }
}

impl Rules {
    pub fn read(server: &Value) -> Self {
        let usual = Self::default();
        Self {
            speed: match server["speed"].as_str() {
                Some("slow") => Speed::Slow,
                Some("fast") => Speed::Fast,
                _ => Speed::Usual,
            },
            most: server["waterings"].as_f64().map_or(usual.most, |most| most.clamp(1.0, 5.0) as u32),
            visitors: server["visitors"].as_bool().unwrap_or(usual.visitors),
            magic: server["magic_word"].as_str().unwrap_or_default().trim().to_owned(),
        }
    }
}

/// A song as Mint tells it.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
pub struct Song {
    pub id: String,
    pub title: String,
    #[serde(default)]
    pub artist: Option<String>,
    #[serde(default)]
    pub album: Option<String>,
    #[serde(default)]
    pub seconds: Option<f64>,
    /// The strongest colour of its cover.
    #[serde(default)]
    pub color: Option<String>,
}

impl Song {
    pub fn read(given: &Value) -> Option<Self> {
        let mut song = serde_json::from_value::<Self>(given.clone()).ok().filter(|song| !song.id.is_empty() && !song.title.is_empty())?;
        song.artist = song.artist.filter(|artist| !artist.is_empty());
        Some(song)
    }

    /// Of the cover, or one that fits the song when Mint doesn't know the cover.
    pub fn tint(&self) -> String {
        const USUAL: [&str; 8] = ["#e2675f", "#e8963a", "#e3bd3e", "#5f9fd6", "#8a73d1", "#d56aa5", "#3fae9c", "#c9556f"];
        self.color.clone().unwrap_or_else(|| USUAL[(number(&self.id) >> 8) as usize % USUAL.len()].into())
    }
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct Entry {
    pub at: i64,
    pub what: What,
    /// The neighbour who helped. Their name is looked up when somebody reads it, and only shown while they share their garden.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub by: String,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum What {
    Planted,
    PlantedGolden,
    Played,
    Watered,
    Helped,
    Rain,
    Liked,
    Unliked,
    Sprouted,
    Budded,
    Flowered,
    Bloomed,
    Slept,
    Woke,
    Renamed,
}

/// Who or what gave the water.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Water<'a> {
    Played,
    /// The button, once a day.
    Button,
    /// A neighbour, each once a day.
    Helped(&'a str),
    /// Once a day too, but it neither wakes a plant nor counts as care.
    Rain,
}

/// What a watering did.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Grown {
    /// Whether the plant took it: it doesn't when it had enough for today.
    pub taken: bool,
    /// The stage it has just reached.
    pub reached: Option<Stage>,
    pub woke: bool,
}

/// What happened on one day.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
pub struct Today {
    day: i64,
    taken: u32,
    button: bool,
    rain: bool,
    helpers: Vec<String>,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct Plant {
    pub id: String,
    pub song: Song,
    /// The name somebody gave it.
    #[serde(default)]
    pub name: Option<String>,
    pub waterings: u32,
    /// The highest it ever reached, so that nothing shrinks when administrators change the speed.
    pub stage: Stage,
    pub liked: bool,
    /// A like counts once, also when it comes and goes.
    pub like_counted: bool,
    /// From a golden seed.
    #[serde(default)]
    pub golden: bool,
    pub planted: i64,
    /// When somebody looked after it last, and on which day that was.
    pub cared: i64,
    pub cared_day: i64,
    #[serde(default)]
    pub slept: bool,
    #[serde(default)]
    pub today: Today,
    /// Waterings of the last days.
    #[serde(default)]
    pub days: BTreeMap<i64, u32>,
    #[serde(default)]
    pub diary: Vec<Entry>,
}

impl Plant {
    fn new(id: String, song: Song, golden: bool, now: Moment) -> Self {
        let mut plant = Self {
            id,
            song,
            name: None,
            waterings: 0,
            stage: Stage::Seed,
            liked: false,
            like_counted: false,
            golden,
            planted: now.ms,
            cared: now.ms,
            cared_day: now.day,
            slept: false,
            today: Today::default(),
            days: BTreeMap::new(),
            diary: Vec::new(),
        };
        plant.note(now, if golden { What::PlantedGolden } else { What::Planted }, "");
        plant
    }

    pub fn title(&self) -> &str {
        self.name.as_deref().unwrap_or(&self.song.title)
    }

    pub fn shape(&self) -> Shape {
        Shape::of(&self.song.id)
    }

    pub fn rim(&self) -> bool {
        self.liked || self.golden
    }

    pub fn asleep(&self, now: Moment) -> bool {
        now.day - self.cared_day >= SLEEPS_AFTER
    }

    /// The last day on which anything happened to it.
    pub fn last_day(&self) -> i64 {
        self.cared_day.max(self.today.day)
    }

    pub fn taken(&self, now: Moment) -> u32 {
        if self.today.day == now.day { self.today.taken } else { 0 }
    }

    pub fn full(&self, rules: &Rules, now: Moment) -> bool {
        self.taken(now) >= rules.most
    }

    /// Whether the button still works today.
    pub fn button(&self, rules: &Rules, now: Moment) -> bool {
        !self.full(rules, now) && !(self.today.day == now.day && self.today.button)
    }

    /// How far it is on the way to its next stage, with `more` waterings. 1 when it has nothing left to reach.
    pub fn part(&self, rules: &Rules, more: u32) -> f64 {
        let Some(next) = self.stage.next() else { return 1.0 };
        let (from, to) = (rules.speed.needs(self.stage), rules.speed.needs(next));
        (f64::from((self.waterings + more).saturating_sub(from)) / f64::from((to - from).max(1))).clamp(0.0, 1.0)
    }

    /// Waterings until the next stage, and which that is.
    pub fn left(&self, rules: &Rules) -> Option<(u32, Stage)> {
        let next = self.stage.next()?;
        Some((rules.speed.needs(next).saturating_sub(self.waterings).max(1), next))
    }

    pub fn week(&self, day: i64) -> u32 {
        self.days.range(day - 6..=day).map(|(_, count)| count).sum()
    }

    fn note(&mut self, now: Moment, what: What, by: &str) {
        self.diary.push(Entry { at: now.ms, what, by: by.into() });
        let over = self.diary.len().saturating_sub(DIARY);
        // The first line says when it was planted, which stays.
        self.diary.drain(1..1 + over);
    }

    fn grow(&mut self, rules: &Rules, now: Moment, by: u32) -> Option<Stage> {
        self.waterings += by;
        *self.days.entry(now.day).or_default() += by;
        self.days.retain(|day, _| now.day - day < DAYS);
        let stage = rules.speed.stage(self.waterings);
        if stage <= self.stage {
            return None;
        }
        self.stage = stage;
        let what = [What::Planted, What::Sprouted, What::Budded, What::Flowered, What::Bloomed][stage as usize];
        self.note(now, what, "");
        Some(stage)
    }

    fn care(&mut self, now: Moment) -> bool {
        let woke = self.asleep(now);
        (self.cared, self.cared_day, self.slept) = (self.cared.max(now.ms), self.cared_day.max(now.day), false);
        if woke {
            self.note(now, What::Woke, "");
        }
        woke
    }

    /// Gives it water, or says why it can't have any.
    pub fn water(&mut self, rules: &Rules, now: Moment, from: Water) -> Result<Grown, &'static str> {
        if self.today.day != now.day {
            self.today = Today { day: now.day, ..Today::default() };
        }
        let full = self.today.taken >= rules.most;
        match from {
            Water::Button if self.today.button => return Err("You have watered this one today. Come back tomorrow."),
            Water::Helped(by) if self.today.helpers.iter().any(|helper| helper == by) => return Err("You have helped this plant today. Come back tomorrow."),
            Water::Button | Water::Helped(_) if full => return Err("It has had all the water it can take today."),
            Water::Rain if full || self.today.rain || self.asleep(now) => return Ok(Grown::default()),
            _ => {}
        }
        let woke = from != Water::Rain && self.care(now);
        // Too much water does nothing, but a play still counts as care.
        if full {
            return Ok(Grown { woke, ..Grown::default() });
        }
        self.today.taken += 1;
        let (what, by) = match from {
            Water::Played => (What::Played, ""),
            Water::Button => {
                self.today.button = true;
                (What::Watered, "")
            }
            Water::Helped(by) => {
                self.today.helpers.push(by.into());
                (What::Helped, by)
            }
            Water::Rain => {
                self.today.rain = true;
                (What::Rain, "")
            }
        };
        self.note(now, what, by);
        Ok(Grown { taken: true, reached: self.grow(rules, now, 1), woke })
    }

    pub fn rename(&mut self, name: Option<String>, now: Moment) {
        if self.name != name {
            self.name = name;
            self.note(now, What::Renamed, "");
        }
    }

    fn like(&mut self, rules: &Rules, now: Moment, liked: bool) -> Option<Stage> {
        if self.liked == liked {
            return None;
        }
        self.liked = liked;
        self.note(now, if liked { What::Liked } else { What::Unliked }, "");
        if !liked || std::mem::replace(&mut self.like_counted, true) {
            return None;
        }
        self.care(now);
        self.grow(rules, now, 2)
    }
}

/// A flower as it was when the bouquet was tied.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct Cut {
    pub song: Song,
    pub title: String,
    pub rim: bool,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct Bouquet {
    pub id: String,
    pub at: i64,
    pub day: i64,
    pub flowers: Vec<Cut>,
}

/// What a member chose for themselves, as Mint sent it last.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct Choices {
    pub garden_name: String,
    pub sky: String,
    pub auto: bool,
    pub shared: bool,
}

impl Default for Choices {
    fn default() -> Self {
        Self { garden_name: String::new(), sky: "real".into(), auto: true, shared: false }
    }
}

impl Choices {
    pub fn read(settings: &Value) -> Self {
        let usual = Self::default();
        let text = |name: &str| settings[name].as_str().map(|text| text.trim().to_owned());
        Self {
            garden_name: text("garden_name").unwrap_or_default(),
            sky: text("sky").unwrap_or(usual.sky),
            auto: settings["auto"].as_bool().unwrap_or(usual.auto),
            shared: settings["shared"].as_bool().unwrap_or(usual.shared),
        }
    }
}

/// One member's garden, as it is in their file.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct Garden {
    pub name: Option<String>,
    pub choices: Choices,
    /// They have turned this plugin off. The garden waits, and nobody else sees it.
    pub away: bool,
    pub plants: Vec<Plant>,
    planted: u64,
    /// Golden seeds that wait for the next song.
    pub golden: u32,
    /// Magic words that were said, as sums: each works once.
    words: Vec<String>,
    pub days: BTreeMap<i64, u32>,
    pub bouquets: Vec<Bouquet>,
    /// The songs of the album somebody is choosing from.
    pub offered: Vec<Song>,
    /// Waterings given to neighbours, and on which day.
    given: (i64, u32),
    /// Songs that were liked before they grew here.
    likes: Vec<String>,
    /// Events that were counted.
    seen: Vec<String>,
    /// The day on which a key opened the neighbours' gate for them.
    pub let_in: i64,
}

impl Garden {
    /// Whether neighbours may see it.
    pub fn shared(&self) -> bool {
        self.choices.shared && !self.away
    }

    /// True the first time.
    pub fn first_time(&mut self, event: &str) -> bool {
        if self.seen.iter().any(|seen| seen == event) {
            return false;
        }
        self.seen.push(event.into());
        let over = self.seen.len().saturating_sub(1000);
        self.seen.drain(..over);
        true
    }

    pub fn plant(&self, id: &str) -> Option<&Plant> {
        self.plants.iter().find(|plant| plant.id == id)
    }

    pub fn plant_mut(&mut self, id: &str) -> Option<&mut Plant> {
        self.plants.iter_mut().find(|plant| plant.id == id)
    }

    pub fn of_song(&self, song: &str) -> Option<&Plant> {
        self.plants.iter().find(|plant| plant.song.id == song)
    }

    /// Puts a seed into the earth. One that is there already stays as it is.
    pub fn sow(&mut self, song: &Song, rules: &Rules, now: Moment) -> Result<String, &'static str> {
        if let Some(there) = self.plants.iter_mut().find(|plant| plant.song.id == song.id) {
            // Mint may know more about the song by now, such as the colour of its cover.
            there.song = song.clone();
            return Ok(there.id.clone());
        }
        if self.plants.len() >= PLANTS {
            return Err("Your garden is full. Dig up a plant to make room.");
        }
        self.planted += 1;
        let id = format!("p{}", self.planted);
        let golden = self.golden > 0;
        self.golden -= u32::from(golden);
        self.plants.push(Plant::new(id.clone(), song.clone(), golden, now));
        if let Some(at) = self.likes.iter().position(|liked| *liked == song.id) {
            self.likes.remove(at);
            self.like(&id, rules, now, true);
        }
        Ok(id)
    }

    pub fn dig(&mut self, id: &str) -> Option<Plant> {
        let at = self.plants.iter().position(|plant| plant.id == id)?;
        let plant = self.plants.remove(at);
        if plant.liked {
            self.remember(&plant.song.id, true);
        }
        Some(plant)
    }

    /// A like, or its end, of a song that doesn't grow here. The plant gets it when there is one.
    pub fn remember(&mut self, song: &str, liked: bool) {
        self.likes.retain(|known| known != song);
        if liked {
            self.likes.push(song.into());
            let over = self.likes.len().saturating_sub(LIKES);
            self.likes.drain(..over);
        }
    }

    pub fn water(&mut self, id: &str, rules: &Rules, now: Moment, from: Water) -> Result<Grown, &'static str> {
        let plant = self.plant_mut(id).ok_or("This plant isn’t there any more.")?;
        let grown = plant.water(rules, now, from)?;
        if grown.taken {
            *self.days.entry(now.day).or_default() += 1;
            self.days.retain(|day, _| now.day - day < DAYS);
        }
        Ok(grown)
    }

    /// Says which stage a plant reached by it, and whether it grew at all.
    pub fn like(&mut self, id: &str, rules: &Rules, now: Moment, liked: bool) -> (Option<Stage>, bool) {
        let Some(plant) = self.plant_mut(id) else { return (None, false) };
        let before = plant.waterings;
        let reached = plant.like(rules, now, liked);
        let grew = plant.waterings - before;
        if grew > 0 {
            *self.days.entry(now.day).or_default() += grew;
        }
        (reached, grew > 0)
    }

    /// A song was listened to until the end. Says which plant grew, if there is one.
    pub fn played(&mut self, song: &Song, rules: &Rules, now: Moment) -> Option<(String, Grown)> {
        if self.of_song(&song.id).is_none() && !self.choices.auto {
            return None;
        }
        let id = self.sow(song, rules, now).ok()?;
        let grown = self.water(&id, rules, now, Water::Played).ok()?;
        Some((id, grown))
    }

    /// The plants of the bed, in an order that stays while the same ones are in it.
    pub fn bed(&self) -> Vec<&Plant> {
        let mut plants: Vec<_> = self.plants.iter().enumerate().collect();
        plants.sort_by_key(|(at, plant)| std::cmp::Reverse((plant.cared, *at)));
        plants.truncate(BED);
        plants.sort_by_key(|(at, _)| *at);
        plants.into_iter().map(|(_, plant)| plant).collect()
    }

    /// Plants of the bed without water today, those that are nearly there first.
    pub fn thirsty(&self, rules: &Rules, now: Moment) -> Vec<&Plant> {
        let mut plants: Vec<_> = self.bed().into_iter().filter(|plant| plant.taken(now) == 0 && !plant.asleep(now)).collect();
        plants.sort_by_key(|plant| plant.left(rules).map_or(u32::MAX, |(left, _)| left));
        plants
    }

    pub fn flowering(&self, now: Moment) -> usize {
        self.plants.iter().filter(|plant| plant.stage >= Stage::Flower && !plant.asleep(now)).count()
    }

    /// Counts one watering for a neighbour, if today has room for another.
    pub fn give(&mut self, most: u32, now: Moment) -> bool {
        let given = if self.given.0 == now.day { self.given.1 } else { 0 };
        if given >= most {
            return false;
        }
        self.given = (now.day, given + 1);
        true
    }

    /// The last watering for a neighbour didn't happen.
    pub fn take_back(&mut self) {
        self.given.1 = self.given.1.saturating_sub(1);
    }

    /// The right word brings a golden seed, once.
    pub fn say(&mut self, word: &str, rules: &Rules) -> Result<(), &'static str> {
        let plain = |text: &str| text.trim().to_lowercase();
        if rules.magic.is_empty() {
            return Err("Nobody has thought of a magic word yet.");
        }
        if plain(word) != plain(&rules.magic) {
            return Err("Nothing happens. That isn’t the word.");
        }
        let sum = format!("{:016x}", number(&plain(word)));
        if self.words.contains(&sum) {
            return Err("This word has already brought you a seed.");
        }
        self.words.push(sum);
        self.golden += 1;
        Ok(())
    }

    /// The best flowers of the seven days up to `day`.
    pub fn best(&self, now: Moment) -> Vec<Cut> {
        let mut plants: Vec<_> = self.plants.iter().filter(|plant| plant.stage >= Stage::Flower && plant.week(now.day) > 0).collect();
        plants.sort_by_key(|plant| std::cmp::Reverse((plant.week(now.day), plant.rim(), plant.waterings)));
        plants.iter().take(BOUND).map(|plant| Cut { song: plant.song.clone(), title: plant.title().into(), rim: plant.rim() }).collect()
    }

    /// Ties the week's flowers together. On the same day it replaces the one from before.
    pub fn tie(&mut self, now: Moment) -> Option<&Bouquet> {
        let flowers = self.best(now);
        if flowers.is_empty() {
            return None;
        }
        self.bouquets.retain(|bouquet| bouquet.day != now.day);
        self.bouquets.push(Bouquet { id: format!("b{}", now.day), at: now.ms, day: now.day, flowers });
        let over = self.bouquets.len().saturating_sub(BOUQUETS);
        self.bouquets.drain(..over);
        self.bouquets.last()
    }

    /// Writes down which plants fell asleep. True if there were any.
    pub fn rest(&mut self, now: Moment) -> bool {
        let mut any = false;
        for plant in self.plants.iter_mut().filter(|plant| !plant.slept && plant.asleep(now)) {
            plant.slept = true;
            plant.note(now, What::Slept, "");
            any = true;
        }
        any
    }

    /// Leaves no trace of a neighbour who is gone. True if there was one.
    pub fn forget(&mut self, helper: &str) -> bool {
        let mut any = false;
        for plant in &mut self.plants {
            for entry in plant.diary.iter_mut().filter(|entry| entry.by == helper) {
                entry.by.clear();
                any = true;
            }
            let before = plant.today.helpers.len();
            plant.today.helpers.retain(|known| known != helper);
            any |= before != plant.today.helpers.len();
        }
        any
    }
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Weather {
    #[default]
    Sun,
    Cloud,
    Wind,
    Rain,
}

impl Weather {
    /// The next weather. `chance`: any number; rain comes about every other day.
    pub fn next(chance: u64) -> Self {
        match chance % 100 {
            0..=1 => Self::Rain,
            2..=17 => Self::Wind,
            18..=44 => Self::Cloud,
            _ => Self::Sun,
        }
    }
}

/// When neighbours may come in.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct Gate {
    /// Otherwise it is always open.
    pub hours: bool,
    pub days: String,
    /// Minutes of the day.
    pub from: u32,
    pub until: u32,
    pub sign: String,
    /// Waterings one visitor can give away in a day.
    pub help: u32,
    /// How much the plants lean, 0 to 10.
    pub wind: u32,
    /// The sum of the key that opens it at any time.
    pub key: Option<String>,
}

impl Default for Gate {
    fn default() -> Self {
        Self { hours: false, days: "all".into(), from: 8 * 60, until: 20 * 60, sign: String::new(), help: 5, wind: 3, key: None }
    }
}

impl Gate {
    pub fn open(&self, now: Moment) -> bool {
        if !self.hours {
            return true;
        }
        let day = match self.days.as_str() {
            "week" => now.weekday < 5,
            "weekend" => now.weekday >= 5,
            _ => true,
        };
        // Hours that go past midnight belong to the day they began on only by name; that is fine for a garden.
        let time = if self.from <= self.until { (self.from..self.until).contains(&now.minute) } else { now.minute >= self.from || now.minute < self.until };
        day && time
    }

    pub fn sum(key: &str) -> String {
        let sum = Sha256::digest(format!("song-garden:{}", key.trim()).as_bytes());
        sum.iter().map(|byte| format!("{byte:02x}")).collect()
    }

    pub fn fits(&self, key: &str) -> bool {
        self.key.as_ref().is_some_and(|sum| *sum == Self::sum(key))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SPEEDS: [(Speed, [u32; 4]); 3] = [(Speed::Slow, [2, 5, 9, 18]), (Speed::Usual, [1, 3, 5, 10]), (Speed::Fast, [1, 2, 3, 6])];

    fn at(day: i64) -> Moment {
        Moment { ms: day * DAY_MS + 12 * 3_600_000, day, minute: 12 * 60, weekday: (day % 7) as u32 }
    }

    fn song(id: &str) -> Song {
        Song { id: id.into(), title: format!("Song {id}"), ..Song::default() }
    }

    #[test]
    fn plants_reach_every_stage_at_every_speed() {
        for (speed, needs) in SPEEDS {
            let rules = Rules { speed, most: 5, ..Rules::default() };
            let mut garden = Garden::default();
            let mut reached = Vec::new();
            for count in 1..=needs[3] {
                let (_, grown) = garden.played(&song("a"), &rules, at(100 + i64::from(count))).unwrap();
                reached.extend(grown.reached.map(|stage| (count, stage)));
            }
            assert_eq!(reached, needs.into_iter().zip(Stage::ALL.into_iter().skip(1)).collect::<Vec<_>>(), "{speed:?}");
            let plant = &garden.plants[0];
            assert_eq!((plant.stage, plant.part(&rules, 0), plant.left(&rules)), (Stage::Bloom, 1.0, None));
        }
    }

    #[test]
    fn a_plant_takes_only_so_much_a_day() {
        let (rules, mut garden) = (Rules::default(), Garden::default());
        let taken: Vec<bool> = (0..5).map(|_| garden.played(&song("a"), &rules, at(9)).unwrap().1.taken).collect();
        assert_eq!(taken, [true, true, true, false, false], "the same song twice in a row counts twice, up to three");
        assert_eq!(garden.water("p1", &rules, at(9), Water::Button), Err("It has had all the water it can take today."));
        assert!(garden.water("p1", &rules, at(10), Water::Button).unwrap().taken);
        assert_eq!(garden.water("p1", &rules, at(10), Water::Button), Err("You have watered this one today. Come back tomorrow."));
        assert!(garden.water("p1", &rules, at(10), Water::Helped("m_b")).unwrap().taken);
        assert!(garden.water("p1", &rules, at(10), Water::Helped("m_b")).is_err());
        assert!(garden.water("p1", &rules, at(10), Water::Helped("m_c")).unwrap().taken);
        assert_eq!((garden.plants[0].waterings, garden.days[&9], garden.days[&10]), (6, 3, 3));
    }

    #[test]
    fn rain_waters_once_a_day_and_wakes_nobody() {
        let (rules, mut garden) = (Rules::default(), Garden::default());
        garden.played(&song("a"), &rules, at(1));
        assert!(garden.water("p1", &rules, at(1), Water::Rain).unwrap().taken);
        assert!(!garden.water("p1", &rules, at(1), Water::Rain).unwrap().taken);
        assert!(!garden.water("p1", &rules, at(1 + SLEEPS_AFTER), Water::Rain).unwrap().taken);
        assert!(garden.plants[0].asleep(at(1 + SLEEPS_AFTER)));
    }

    #[test]
    fn a_like_counts_once_and_its_rim_comes_and_goes() {
        let (rules, mut garden) = (Rules::default(), Garden::default());
        garden.played(&song("a"), &rules, at(1));
        let plant = &mut garden.plants[0];
        assert_eq!(plant.like(&rules, at(1), true), Some(Stage::Bud));
        assert_eq!((plant.waterings, plant.rim()), (3, true));
        assert_eq!(plant.like(&rules, at(1), true), None);
        plant.like(&rules, at(1), false);
        assert!(!plant.rim());
        plant.like(&rules, at(1), true);
        assert_eq!((plant.waterings, plant.rim()), (3, true));
    }

    #[test]
    fn a_plant_sleeps_after_three_weeks_and_one_play_wakes_it() {
        let (rules, mut garden) = (Rules::default(), Garden::default());
        garden.played(&song("a"), &rules, at(1));
        assert!(!garden.rest(at(SLEEPS_AFTER)));
        assert!(garden.rest(at(1 + SLEEPS_AFTER)) && !garden.rest(at(2 + SLEEPS_AFTER)));
        let (_, grown) = garden.played(&song("a"), &rules, at(40)).unwrap();
        assert!(grown.woke && grown.taken && !garden.plants[0].asleep(at(40)));
        let what: Vec<What> = garden.plants[0].diary.iter().map(|entry| entry.what).collect();
        assert_eq!(what, [What::Planted, What::Played, What::Sprouted, What::Slept, What::Woke, What::Played]);
    }

    #[test]
    fn without_auto_only_planted_songs_grow() {
        let (rules, mut garden) = (Rules::default(), Garden::default());
        garden.choices.auto = false;
        assert!(garden.played(&song("a"), &rules, at(1)).is_none());
        garden.sow(&song("a"), &Rules::default(), at(1)).unwrap();
        assert!(garden.played(&song("a"), &rules, at(1)).is_some());
    }

    #[test]
    fn a_slower_speed_shrinks_nothing() {
        let mut garden = Garden::default();
        let fast = Rules { speed: Speed::Fast, ..Rules::default() };
        for _ in 0..3 {
            garden.played(&song("a"), &fast, at(1));
        }
        assert_eq!(garden.plants[0].stage, Stage::Flower);
        let slow = Rules { speed: Speed::Slow, ..Rules::default() };
        garden.played(&song("a"), &slow, at(2));
        let plant = &garden.plants[0];
        assert_eq!((plant.stage, plant.part(&slow, 0)), (Stage::Flower, 0.0));
    }

    #[test]
    fn the_bed_has_the_twelve_looked_after_last() {
        let (rules, mut garden) = (Rules::default(), Garden::default());
        for number in 0..20 {
            garden.played(&song(&number.to_string()), &rules, at(number));
        }
        garden.played(&song("0"), &rules, at(21));
        let bed: Vec<&str> = garden.bed().iter().map(|plant| plant.song.id.as_str()).collect();
        assert_eq!(bed, ["0", "9", "10", "11", "12", "13", "14", "15", "16", "17", "18", "19"]);
        assert_eq!(garden.thirsty(&rules, at(21)).len(), 11);
    }

    #[test]
    fn a_full_garden_says_so() {
        let mut garden = Garden::default();
        for number in 0..PLANTS {
            garden.sow(&song(&number.to_string()), &Rules::default(), at(1)).unwrap();
        }
        assert!(garden.sow(&song("more"), &Rules::default(), at(1)).is_err());
        assert!(garden.sow(&song("5"), &Rules::default(), at(1)).is_ok(), "one that is there");
    }

    #[test]
    fn bouquets_hold_the_best_of_the_week() {
        let (rules, mut garden) = (Rules { speed: Speed::Fast, most: 5, ..Rules::default() }, Garden::default());
        assert!(garden.tie(at(6)).is_none());
        for number in 0..9 {
            for _ in 0..3 + number % 3 {
                garden.played(&song(&number.to_string()), &rules, at(6));
            }
        }
        garden.played(&song("a bud"), &rules, at(6));
        let tied = garden.tie(at(6)).unwrap().clone();
        assert_eq!((tied.id.as_str(), tied.flowers.len()), ("b6", 7));
        assert_eq!(tied.flowers[0].song.id, "2", "with the most waterings");
        garden.tie(at(6));
        assert_eq!(garden.bouquets.len(), 1, "twice on one day is one");
        assert!(garden.tie(at(13)).is_none(), "nothing grew in this week");
    }

    #[test]
    fn the_magic_word_works_once() {
        let mut garden = Garden::default();
        let rules = Rules { magic: "Chlorophyll".into(), ..Rules::default() };
        assert!(garden.say("moss", &rules).is_err() && garden.say("x", &Rules::default()).is_err());
        garden.say(" chlorophyll ", &rules).unwrap();
        assert!(garden.say("chlorophyll", &rules).is_err());
        garden.sow(&song("a"), &Rules::default(), at(1)).unwrap();
        garden.sow(&song("b"), &Rules::default(), at(1)).unwrap();
        assert_eq!((garden.golden, garden.plants[0].golden, garden.plants[1].golden), (0, true, false));
    }

    #[test]
    fn the_gate_keeps_its_hours() {
        let gate = Gate { hours: true, days: "week".into(), from: 600, until: 720, ..Gate::default() };
        let when = |weekday, minute| Moment { minute, weekday, ..at(1) };
        assert!(gate.open(when(0, 600)) && !gate.open(when(0, 720)) && !gate.open(when(5, 600)));
        let late = Gate { hours: true, from: 1320, until: 120, ..Gate::default() };
        assert!(late.open(when(0, 1400)) && late.open(when(0, 60)) && !late.open(when(0, 600)));
        let locked = Gate { key: Some(Gate::sum("moss")), ..gate };
        assert!(locked.fits(" moss ") && !locked.fits("fern") && !Gate::default().fits(""));
    }

    #[test]
    fn the_same_song_is_the_same_flower_everywhere() {
        assert_eq!(Shape::of("x"), Shape::of("x"));
        let all: std::collections::HashSet<_> = (0..60).map(|n| Shape::of(&n.to_string()).name()).collect();
        assert_eq!(all.len(), 6);
        assert_eq!(song("q").tint(), song("q").tint());
    }

    #[test]
    fn helpers_who_leave_are_forgotten() {
        let (rules, mut garden) = (Rules::default(), Garden::default());
        garden.sow(&song("a"), &Rules::default(), at(1)).unwrap();
        garden.water("p1", &rules, at(1), Water::Helped("m_ada")).unwrap();
        assert!(garden.forget("m_ada") && !garden.forget("m_ada"));
        assert!(!serde_json::to_string(&garden).unwrap().contains("m_ada"));
    }
}
