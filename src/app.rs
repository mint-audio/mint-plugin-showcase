//! Puts the garden together: who asks, what they may see, and what happens then.

use crate::{
    acts,
    art::Art,
    catalog,
    clock::Clock,
    events,
    garden::{Choices, Garden, Gate, Moment, Plant, Rules, Stage},
    mint::{locked, unix_ms, Answer, Helper, News, Plugin, Troubles, ADMINS, EVERYONE},
    pages,
    painter::Job,
    sounds,
    store::Store,
};
use serde_json::{json, Value};
use std::{
    collections::VecDeque,
    io,
    path::PathBuf,
    sync::{atomic::Ordering, Arc, Mutex},
};
use tokio::process::Command;

pub struct App {
    pub store: Mutex<Store>,
    pub art: Art,
    pub news: News,
    pub clock: Clock,
    /// Answers to the last taps, so that the same one never counts twice.
    presses: Mutex<VecDeque<(String, Value)>>,
}

/// One question from a member, with everything that an answer needs.
pub struct Ask<'a> {
    pub app: &'a App,
    pub store: &'a mut Store,
    pub id: String,
    pub admin: bool,
    pub rules: Rules,
    pub now: Moment,
}

impl Ask<'_> {
    pub fn mine(&self) -> &Garden {
        self.store.known(&self.id).expect("everybody who asks has a garden")
    }

    pub fn mine_mut(&mut self) -> &mut Garden {
        self.store.garden(&self.id)
    }

    pub fn save(&mut self) {
        self.store.save(&self.id, self.now.ms);
    }

    pub fn mark(&mut self, check: &str) {
        self.store.mark(check, self.now.ms);
    }
}

/// Where a member's own garden shows.
const MINE: [&str; 5] = ["garden", "book", "bouquet", "home", "panel"];

impl App {
    /// `data` is in Mint's backups, `cache` isn't. `painter` starts the second program.
    pub fn start(data: Option<PathBuf>, cache: PathBuf, painter: impl Fn() -> Command + Send + Sync + 'static, news: News, troubles: Troubles) -> io::Result<Arc<Self>> {
        let mut store = Store::open(data, troubles.clone())?;
        if store.all().next().is_some() {
            store.mark("data:read", unix_ms());
        }
        let for_admins = news.clone();
        let helper = Helper::start("painter", "The painter", painter, troubles, move || for_admins.changed(ADMINS, &["manage"]));
        let art = Art::new(cache, helper);
        // So that nobody waits for them later.
        for sound in &sounds::ALL {
            art.prepare(&Job::Cover(sound.id.into()));
            art.prepare(&Job::Sound(sound.id.into()));
        }
        for cover in ["album", "gardener", "sleepy"] {
            art.prepare(&Job::Cover(cover.into()));
        }
        Ok(Arc::new(Self { store: Mutex::new(store), art, news, clock: Clock::new(), presses: Mutex::default() }))
    }

    /// Somebody's garden looks different now: on their screens, and on those of neighbours who may see it.
    pub fn changed(&self, store: &Store, id: &str, plant: Option<&str>) {
        let mut pages: Vec<String> = MINE.map(str::to_owned).into();
        pages.extend(plant.map(|plant| format!("plant/{plant}")));
        self.news.changed(id, &pages);
        if store.known(id).is_some_and(Garden::shared) {
            self.news.changed(EVERYONE, &["neighbours".to_owned(), format!("neighbours/{}", pages::handle(id))]);
        }
        self.news.changed(ADMINS, &["manage"]);
    }

    /// The same for all gardens together, however many there are.
    pub fn all_changed(&self) {
        self.news.changed(EVERYONE, &[&MINE[..], &["plant", "neighbours"]].concat());
        self.news.changed(ADMINS, &["manage"]);
    }

    /// A message when a plant has come into bloom.
    pub fn bloomed(&self, id: &str, plant: &Plant, reached: Option<Stage>) {
        let (key, title) = match reached {
            Some(Stage::Flower) => ("bloom", format!("{} is in bloom", plant.title())),
            Some(Stage::Bloom) => ("full", format!("{} is in full bloom", plant.title())),
            _ => return,
        };
        self.news.notice(
            id,
            json!({
                "key": format!("{key}:{}", plant.id), "title": pages::cut(&title, 80), "text": format!("It took {}.", pages::count(plant.waterings as usize, "watering", "waterings")),
                "icon": "flower", "page": "plant", "item": plant.id,
            }),
        );
    }

    fn member(&self, question: &str, body: &Value) -> Answer {
        let Some(id) = body["who"]["id"].as_str().filter(|id| !id.is_empty()) else { return Answer::Failed };
        let press = body["press"].as_str().filter(|_| question == "act").map(|press| format!("{id} {press}"));
        if let Some(press) = &press {
            if let Some((_, reply)) = locked(&self.presses).iter().find(|(known, _)| known == press) {
                return Answer::Json(reply.clone());
            }
        }
        let mut store = locked(&self.store);
        let now = self.clock.now();
        self.greet(&mut store, &body["who"]);
        // An administrator looks after the gardens also while their own is away.
        let looks_after = body["page"] == "manage" || body["from"]["page"] == "manage" || body["act"].as_str().is_some_and(|act| act.starts_with("admin."));
        if !looks_after && store.known(id).is_some_and(|garden| garden.away) {
            self.away(&mut store, id, false);
        }
        self.note_server(&mut store, &body["server"]);
        let mut ask = Ask { app: self, store: &mut store, id: id.into(), admin: body["who"]["admin"] == true, rules: Rules::read(&body["server"]), now };
        let text = |name: &str| body[name].as_str();
        let answer = match question {
            "screen" => pages::screen(&mut ask, text("page").unwrap_or_default(), text("item")),
            "home" => pages::home(&mut ask),
            "panel" => pages::panel(&mut ask, &body["song"]),
            _ => acts::act(&mut ask, body),
        };
        let answer = match answer {
            Ok(answer) => clean(answer),
            Err(answer) => return answer,
        };
        // What is drawn now counts as shown.
        let mut seen = Vec::new();
        shown(&answer, &mut seen);
        if question == "home" && !answer["card"].is_null() {
            seen.push("home".into());
        }
        if self.art.made.load(Ordering::Relaxed) {
            seen.push("painter".into());
        }
        if self.art.painter.came_back() {
            seen.push("painter:back".into());
        }
        for check in seen {
            ask.mark(&check);
        }
        if let Some(press) = press {
            let mut presses = locked(&self.presses);
            presses.push_back((press, answer.clone()));
            if presses.len() > 200 {
                presses.pop_front();
            }
        }
        Answer::Json(answer)
    }

    /// Somebody turned the plugin off, or on again. What they share goes out of sight and comes back with them.
    pub fn away(&self, store: &mut Store, id: &str, away: bool) {
        let garden = store.garden(id);
        if std::mem::replace(&mut garden.away, away) == away {
            return;
        }
        if !garden.plants.is_empty() {
            store.save(id, self.clock.ms());
        }
        self.news.changed(EVERYONE, &["neighbours".to_owned(), format!("neighbours/{}", pages::handle(id))]);
        self.news.changed(ADMINS, &["manage"]);
    }

    /// Ticks the checklist once an administrator has changed the server's settings. Kept is only a sum, and of the
    /// secret only whether there is one.
    fn note_server(&self, store: &mut Store, server: &Value) {
        if !server.is_object() {
            return;
        }
        let mut plain = server.clone();
        plain["magic_word"] = json!(server["magic_word"].as_str().is_some_and(|word| !word.is_empty()));
        let sum = Some(Gate::sum(&plain.to_string()));
        if store.shared.server == sum {
            return;
        }
        if std::mem::replace(&mut store.shared.server, sum).is_some() {
            store.shared.checks.insert("settings:server".into(), self.clock.ms());
        }
        store.save_shared();
    }

    /// Keeps what a member chose, because neighbours may ask when they aren't here.
    pub fn greet(&self, store: &mut Store, who: &Value) {
        let Some(id) = who["id"].as_str() else { return };
        let garden = store.garden(id);
        let name = who["name"].as_str().map(|name| pages::cut(name.trim(), 60)).filter(|name| !name.is_empty());
        let choices = if who["settings"].is_object() { Choices::read(&who["settings"]) } else { garden.choices.clone() };
        if (garden.name == name || name.is_none()) && garden.choices == choices {
            return;
        }
        let gate = !garden.away && garden.choices.shared != choices.shared;
        garden.name = name.or(garden.name.take());
        garden.choices = choices;
        if !garden.plants.is_empty() {
            store.save(id, self.clock.ms());
        }
        if gate {
            self.news.changed(EVERYONE, &["neighbours".to_owned(), format!("neighbours/{}", pages::handle(id))]);
        }
    }
}

/// Without fields that have nothing in them. The whole answer may still be `null`.
fn clean(value: Value) -> Value {
    match value {
        Value::Object(fields) => fields.into_iter().filter(|(name, value)| name == "card" || !value.is_null()).map(|(name, value)| (name, clean(value))).collect(),
        Value::Array(list) => list.into_iter().map(clean).collect(),
        other => other,
    }
}

const FIELDS: [&str; 7] = ["switch", "choice", "text", "number", "slider", "time", "secret"];

/// Which blocks, fields and taps are in an answer, for the checklist.
fn shown(value: &Value, seen: &mut Vec<String>) {
    match value {
        Value::Object(fields) => {
            for (name, value) in fields {
                match name.as_str() {
                    "blocks" => seen.extend(value.as_array().into_iter().flatten().filter_map(|block| Some(format!("block:{}", block["kind"].as_str()?)))),
                    "fields" => seen.extend(value.as_array().into_iter().flatten().filter_map(|field| field["kind"].as_str()).filter(|kind| FIELDS.contains(kind)).map(|kind| format!("field:{kind}"))),
                    "do" => seen.extend(value.as_array().into_iter().flatten().filter_map(|tap| Some(format!("do:{}", tap.as_object()?.keys().find(|key| *key != "at" && *key != "item")?)))),
                    "live" => seen.push("panel:live".into()),
                    _ => {}
                }
                shown(value, seen);
            }
        }
        Value::Array(list) => list.iter().for_each(|value| shown(value, seen)),
        _ => {}
    }
}

impl Plugin for App {
    fn about(&self) -> Value {
        json!({
            "id": "showcase", "name": "Song Garden", "version": env!("CARGO_PKG_VERSION"), "protocol": 2,
            "does": ["catalog", "feature"], "services": [self.art.painter.json()],
        })
    }

    fn ask(&self, question: &str, body: &Value) -> Answer {
        match question {
            "screen" | "home" | "panel" | "act" => self.member(question, body),
            "events" | "tick" => {
                let mut store = locked(&self.store);
                let rules = Rules::read(&body["server"]);
                self.note_server(&mut store, &body["server"]);
                if question == "events" {
                    events::events(self, &mut store, &rules, &body["events"]);
                } else if !events::tick(self, &mut store, &rules, body) {
                    return Answer::Gone;
                }
                Answer::Json(json!({"ok": true}))
            }
            _ => Answer::Gone,
        }
    }

    async fn get(&self, path: &str) -> Answer {
        if let Some(name) = path.strip_prefix("art/") {
            // The covers are the same for everybody, so they are known without anybody naming them first.
            let cover = ["rain", "crickets", "chimes", "birds", "album", "gardener", "sleepy"].map(|what| Job::Cover(what.into())).into_iter().find(|job| job.name() == name);
            return match cover {
                Some(job) => self.art.make(&job).await,
                None if name.starts_with("sound/") => Answer::Gone,
                None => self.art.file(name).await,
            };
        }
        let (check, answer) = if let Some(id) = path.strip_prefix("sounds/").and_then(|name| name.strip_suffix(".wav")) {
            let Some(sound) = sounds::find(id) else { return Answer::Gone };
            ("music:sound", self.art.make(&Job::Sound(sound.id.into())).await)
        } else {
            match catalog::answer(path) {
                Some(answer) => answer,
                None => return Answer::Gone,
            }
        };
        let found = match &answer {
            Answer::Json(list) => list["metas"] != json!([]),
            answer => matches!(answer, Answer::File(..)),
        };
        if found && check != "music:manifest" {
            locked(&self.store).mark(check, self.clock.ms());
        }
        answer
    }

    fn heard(&self, news: &[Value]) {
        let mut store = locked(&self.store);
        for entry in news {
            let check = match entry["notice"]["key"].as_str().and_then(|key| key.split(':').next()) {
                None => "news:changed",
                Some("bloom" | "full") => "news:bloom",
                Some("help") => "news:help",
                Some("bouquet") => "news:bouquet",
                Some(_) => "news:test",
            };
            store.mark(check, self.clock.ms());
        }
    }
}
