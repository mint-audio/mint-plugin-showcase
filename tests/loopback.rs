//! The whole program over HTTP, with its painter, as Mint's launcher starts it.

mod contract;

use contract::{news, Seen, MANIFEST};
use serde_json::{json, Value};
use std::{
    fs,
    net::TcpListener,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::atomic::{AtomicU32, Ordering},
    time::{Duration, Instant},
};

/// Friday, 18 December 2026, at noon.
const NOON: i64 = 1_797_595_200_000;
const HOUR: i64 = 3_600_000;
const DAY: i64 = 24 * HOUR;

static COUNT: AtomicU32 = AtomicU32::new(0);

struct Garden {
    folder: PathBuf,
    port: u16,
    child: Child,
    http: reqwest::Client,
}

impl Drop for Garden {
    fn drop(&mut self) {
        drop(self.child.kill());
        drop(self.child.wait());
        drop(fs::remove_dir_all(&self.folder));
    }
}

fn start(folder: &Path) -> (u16, Child) {
    let port = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    let child = Command::new(env!("CARGO_BIN_EXE_mint-plugin-showcase"))
        .arg("serve")
        .env("MINT_PLUGIN_PORT", port.to_string())
        .env("MINT_PLUGIN_TOKEN", "secret")
        .env("MINT_PLUGIN_DATA", folder.join("data"))
        .env("MINT_PLUGIN_CACHE", folder.join("cache"))
        .env("SHOWCASE_NOW", folder.join("now"))
        .env("TZ", "UTC")
        .stdout(Stdio::null())
        .spawn()
        .unwrap();
    (port, child)
}

fn song(number: u32) -> Value {
    json!({"id": format!("00000000-0000-4000-8000-{number:012}"), "title": format!("Song {number}"), "artist": "Somebody", "album": null, "seconds": 200, "color": "#5a7fb0"})
}

fn member(id: &str, settings: Value) -> Value {
    let mut all = json!({"garden_name": "", "sky": "real", "auto": true, "shared": false});
    all.as_object_mut().unwrap().extend(settings.as_object().unwrap().clone());
    json!({"id": id, "name": id.strip_prefix("m_").unwrap(), "admin": id == "m_Root", "settings": all})
}

fn server() -> Value {
    json!({"speed": "usual", "waterings": 3, "visitors": true, "magic_word": "Chlorophyll"})
}

impl Garden {
    async fn new() -> Self {
        let folder = std::env::temp_dir().join(format!("song-garden-loopback-{}-{}", std::process::id(), COUNT.fetch_add(1, Ordering::Relaxed)));
        drop(fs::remove_dir_all(&folder));
        fs::create_dir_all(&folder).unwrap();
        fs::write(folder.join("now"), NOON.to_string()).unwrap();
        let (port, child) = start(&folder);
        let garden = Self { folder, port, child, http: reqwest::Client::new() };
        garden.ready().await;
        garden
    }

    async fn ready(&self) {
        let begin = Instant::now();
        while self.get("about").await.is_none() {
            assert!(begin.elapsed() < Duration::from_secs(20), "it doesn't start");
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    }

    async fn again(&mut self) {
        self.child.kill().unwrap();
        self.child.wait().unwrap();
        (self.port, self.child) = start(&self.folder);
        self.ready().await;
    }

    fn at(&self, ms: i64) {
        fs::write(self.folder.join("now"), ms.to_string()).unwrap();
    }

    fn request(&self, method: reqwest::Method, path: &str) -> reqwest::RequestBuilder {
        self.http.request(method, format!("http://127.0.0.1:{}/v2/{path}", self.port)).bearer_auth("secret").header("x-mint-plugin-protocol", "2")
    }

    async fn get(&self, path: &str) -> Option<reqwest::Response> {
        self.request(reqwest::Method::GET, path).send().await.ok()
    }

    async fn json(&self, path: &str) -> Value {
        let response = self.get(path).await.unwrap();
        assert_eq!(response.status(), 200, "{path}");
        response.json().await.unwrap()
    }

    async fn ask(&self, question: &str, body: Value) -> (u16, Value) {
        let response = self.request(reqwest::Method::POST, &format!("feature/{question}")).json(&body).send().await.unwrap();
        let status = response.status().as_u16();
        (status, response.json().await.unwrap_or_default())
    }

    async fn member(&self, question: &str, who: &Value, more: Value) -> (u16, Value) {
        let mut body = json!({"who": who, "server": server(), "app": {"ui": 1, "look": "press", "light": true, "wide": false}});
        body.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        self.ask(question, body).await
    }

    async fn screen(&self, who: &Value, page: &str, item: Option<&str>) -> Value {
        let mut body = json!({"page": page});
        if let Some(item) = item {
            body["item"] = json!(item);
        }
        let (status, screen) = self.member("screen", who, body).await;
        assert_eq!(status, 200, "{page} {item:?}: {screen}");
        Seen::default().screen(&screen);
        screen
    }

    async fn act(&self, who: &Value, act: &str, with: Value, input: Value) -> (u16, Value) {
        let press = format!("press-{}", COUNT.fetch_add(1, Ordering::Relaxed));
        self.member("act", who, json!({"act": act, "with": with, "input": input, "press": press, "from": {"place": "page"}})).await
    }

    async fn did(&self, who: &Value, act: &str, with: Value, input: Value) -> Value {
        let (status, reply) = self.act(who, act, with, input).await;
        assert_eq!(status, 200, "{act}: {reply}");
        Seen::default().reply(&reply);
        reply
    }

    async fn event(&self, id: &str, kind: &str, who: &Value, more: Value) {
        let mut event = json!({"id": id, "kind": kind, "at": NOON, "who": who});
        event.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        let (status, _) = self.ask("events", json!({"events": [event], "server": server()})).await;
        assert_eq!(status, 200);
    }

    async fn play(&self, id: &str, who: &Value, number: u32) {
        self.event(id, "played", who, json!({"song": song(number), "listened": 200, "completed": true})).await;
    }

    /// Everything that is new.
    async fn news(&self) -> Vec<Value> {
        let (_, told) = self.ask("news", json!({"epoch": null, "after": 0, "wait": 0})).await;
        let list = told["news"].as_array().unwrap().clone();
        list.iter().for_each(news);
        list
    }

    async fn notices(&self, to: &str) -> Vec<Value> {
        self.news().await.into_iter().filter(|entry| entry["to"] == to && !entry["notice"].is_null()).map(|entry| entry["notice"].clone()).collect()
    }
}

fn blocks<'a>(screen: &'a Value, kind: &str) -> Vec<&'a Value> {
    screen["blocks"].as_array().unwrap().iter().filter(|block| block["kind"] == kind).collect()
}

#[tokio::test]
async fn only_mint_gets_in() {
    let garden = Garden::new().await;
    let home = format!("http://127.0.0.1:{}/v2/", garden.port);
    let bare = || garden.http.get(format!("{home}about"));
    assert_eq!(bare().send().await.unwrap().status(), 401);
    assert_eq!(bare().bearer_auth("guess").header("x-mint-plugin-protocol", "2").send().await.unwrap().status(), 401);
    assert_eq!(bare().bearer_auth("secret").header("x-mint-plugin-protocol", "3").send().await.unwrap().status(), 400);
    assert_eq!(garden.request(reqwest::Method::GET, "feature/screen").send().await.unwrap().status(), 405);
    assert_eq!(garden.request(reqwest::Method::POST, "feature/screen").body("{").send().await.unwrap().status(), 400);
    assert_eq!(garden.ask("dance", json!({})).await.0, 404);
    for path in ["secret", "art/../../data/shared.json", "art/bed/%2e%2e.png", "art/bed/0123456789abcdef.png", "art/bed/0123456789abcdef.json", "sounds/polka.wav"] {
        assert_eq!(garden.get(path).await.unwrap().status(), 404, "{path}");
    }
    let about = garden.json("about").await;
    assert_eq!((&about["id"], &about["protocol"], &about["does"], &about["version"]), (&MANIFEST["id"], &MANIFEST["protocol"], &MANIFEST["does"], &MANIFEST["version"]));
    assert_eq!(about["services"][0]["id"], MANIFEST["feature"]["services"][0]["id"]);
}

#[tokio::test]
async fn plugin_json_keeps_the_rules() {
    let feature = &MANIFEST["feature"];
    assert!(feature.to_string().len() <= 16 * 1024 && feature["contract"] == 1);
    let pages = feature["pages"].as_array().unwrap();
    assert!(pages.len() <= 12 && pages.iter().filter(|page| page["menu"] == true).count() <= 2);
    for list in [&feature["pages"], &feature["actions"], &feature["schedule"], &feature["services"]] {
        for entry in list.as_array().unwrap() {
            contract::id(&entry["id"]);
            assert!((1..=40).contains(&entry["name"].as_str().unwrap().chars().count()));
        }
    }
    // Each page, piece of work and action that is named there is also answered.
    let garden = Garden::new().await;
    let root = member("m_Root", json!({}));
    garden.play("e1", &root, 1).await;
    for page in pages {
        let id = page["id"].as_str().unwrap();
        garden.screen(&root, id, (id == "plant").then_some("p1")).await;
    }
    for tick in feature["schedule"].as_array().unwrap() {
        assert_eq!(garden.ask("tick", json!({"id": tick["id"], "due": NOON, "late": false, "server": server()})).await.0, 200, "{tick}");
    }
    assert_eq!(garden.ask("tick", json!({"id": "dance", "due": NOON, "server": server()})).await.0, 404);
    for action in feature["actions"].as_array().unwrap() {
        let album = action["on"] == json!(["album"]);
        let about = if album { json!({"kind": "album", "title": "First", "songs": [song(2), song(3)]}) } else { json!({"kind": "song", "song": song(2)}) };
        let (status, reply) = garden.member("act", &root, json!({"act": action["id"], "with": {}, "input": {}, "about": about, "press": "x", "from": {"place": "menu"}})).await;
        assert_eq!(status, 200, "{reply}");
    }
    let known: Vec<&str> = feature["settings"]["member"].as_array().unwrap().iter().map(|field| field["id"].as_str().unwrap()).collect();
    assert_eq!(known, ["garden_name", "sky", "auto", "shared"]);
}

#[tokio::test]
async fn a_song_grows_from_play_to_play() {
    let garden = Garden::new().await;
    let ada = member("m_Ada", json!({}));
    let empty = garden.screen(&ada, "garden", None).await;
    assert_eq!(blocks(&empty, "empty").len(), 1);
    let (_, panel) = garden.member("panel", &ada, json!({"song": song(1)})).await;
    Seen::default().panel(&panel);
    assert_eq!(blocks(&panel, "progress")[0]["live"], json!({"from": 0.0, "to": 1.0}));

    garden.play("e1", &ada, 1).await;
    garden.play("e1", &ada, 1).await;
    let plant = garden.screen(&ada, "plant", Some("p1")).await;
    assert!(plant.to_string().contains("2 more waterings until it has a bud"), "the same event counts once: {plant}");
    garden.event("e2", "played", &ada, json!({"song": song(1), "listened": 20, "completed": false})).await;
    garden.event("e3", "played", &ada, json!({"song": song(2), "listened": 241, "completed": false})).await;
    let shown = garden.screen(&ada, "garden", None).await;
    assert!(shown["blocks"][0]["text"].as_str().unwrap().starts_with("2 plants"), "{shown}");

    garden.event("e4", "liked", &ada, json!({"song": song(1)})).await;
    let news = garden.news().await;
    assert!(news.iter().any(|entry| entry["to"] == "m_Ada" && entry["changed"].as_array().is_some_and(|places| places.contains(&json!("plant/p1")) && places.contains(&json!("panel")))));
    assert!(garden.notices("m_Ada").await.is_empty());
    garden.play("e5", &ada, 1).await;
    garden.at(NOON + DAY);
    garden.play("e6", &ada, 1).await;
    let notices = garden.notices("m_Ada").await;
    assert_eq!((notices.len(), &notices[0]["title"], &notices[0]["item"]), (1, &json!("Song 1 is in bloom"), &json!("p1")));
    let (_, home) = garden.member("home", &ada, json!({})).await;
    Seen::default().card(&home["card"]);
    assert_eq!(home["card"]["title"], "Song 1 is in bloom");
    garden.event("e7", "unliked", &ada, json!({"song": song(1)})).await;
    assert!(!garden.screen(&ada, "plant", Some("p1")).await.to_string().contains("Liked"));
}

#[tokio::test]
async fn buttons_do_what_they_say() {
    let garden = Garden::new().await;
    let ada = member("m_Ada", json!({}));
    let reply = garden.member("act", &ada, json!({"act": "plant", "about": {"kind": "song", "song": song(1)}, "press": "one", "from": {"place": "menu"}})).await.1;
    assert!(reply["say"].as_str().unwrap().contains("in the earth"));
    garden.did(&ada, "water", json!({"plant": "p1"}), json!({})).await;
    let (status, reply) = garden.act(&ada, "water", json!({"plant": "p1"}), json!({})).await;
    assert_eq!((status, reply), (422, json!({"error": "You have watered this one today. Come back tomorrow."})));

    // The same press again is the same answer, and nothing happens twice.
    let body = json!({"act": "plant", "about": {"kind": "song", "song": song(9)}, "press": "same", "from": {"place": "menu"}});
    let first = garden.member("act", &ada, body.clone()).await;
    assert_eq!(first, garden.member("act", &ada, body).await);

    garden.did(&ada, "rename", json!({"plant": "p1"}), json!({"name": "Rosalind"})).await;
    assert_eq!(garden.screen(&ada, "plant", Some("p1")).await["title"], "Rosalind");
    let (status, reply) = garden.act(&ada, "rename", json!({"plant": "p1"}), json!({"name": "x".repeat(41)})).await;
    assert_eq!((status, &reply["field"]), (422, &json!("name")));
    garden.did(&ada, "rename", json!({"plant": "p1"}), json!({"name": " "})).await;
    assert_eq!(garden.screen(&ada, "plant", Some("p1")).await["title"], "Song 1");

    let (status, reply) = garden.act(&ada, "say_word", json!({}), json!({"word": "moss"})).await;
    assert_eq!((status, &reply["field"]), (422, &json!("word")));
    garden.did(&ada, "say_word", json!({}), json!({"word": "chlorophyll"})).await;
    let (_, sheet) = garden.member("act", &ada, json!({"act": "plant_best", "about": {"kind": "album", "title": "First", "songs": (1..20).map(song).collect::<Vec<_>>()}, "press": "album", "from": {"place": "menu"}})).await;
    Seen::default().reply(&sheet);
    let form = &sheet["do"][0]["sheet"]["blocks"][1];
    assert_eq!((form["fields"].as_array().unwrap().len(), &form["fields"][0]["label"]), (12, &json!("Song 2")), "those that aren't there yet");
    assert_eq!(garden.act(&ada, "plant_many", json!({}), json!({"s0": false})).await.0, 422);
    let reply = garden.did(&ada, "plant_many", json!({}), json!({"s0": true, "s1": false, "s2": true})).await;
    assert!(reply["say"].as_str().unwrap().starts_with("2 seeds"));
    assert!(garden.screen(&ada, "plant", Some("p3")).await["blocks"][0]["kicker"].as_str().unwrap().starts_with("Golden"));

    for act in ["queue_garden", "copy_garden", "find_songs"] {
        garden.did(&ada, act, json!({}), json!({})).await;
    }
    assert_eq!(garden.did(&ada, "link_plant", json!({"plant": "p1"}), json!({})).await["do"][0], json!({"link": "plant", "item": "p1"}));
    let reply = garden.did(&ada, "dig", json!({"plant": "p1"}), json!({})).await;
    assert_eq!(reply["do"], json!([{"page": "garden", "instead": true}]), "Back doesn't lead to what is gone");
    assert_eq!(garden.member("screen", &ada, json!({"page": "plant", "item": "p1"})).await.0, 404);
    for act in ["dig", "water", "rename", "link_plant"] {
        assert_eq!(garden.act(&ada, act, json!({"plant": "p1"}), json!({})).await.0, 404, "{act}");
    }
    assert_eq!(garden.act(&ada, "dance", json!({}), json!({})).await.0, 404);
}

#[tokio::test]
async fn members_only_reach_what_is_theirs() {
    let garden = Garden::new().await;
    let (ada, grace) = (member("m_Ada", json!({})), member("m_Grace", json!({"garden_name": "The back yard"})));
    for (who, at) in [(&ada, 1), (&ada, 2), (&ada, 3)] {
        garden.play(&format!("e{at}"), who, at).await;
    }
    garden.play("e9", &grace, 9).await;
    // Plants have simple ids, so they are easy to guess. It doesn't help.
    assert!(garden.screen(&grace, "plant", Some("p1")).await.to_string().contains("Song 9"));
    assert_eq!(garden.member("screen", &grace, json!({"page": "plant", "item": "p3"})).await.0, 404);
    assert_eq!(garden.act(&grace, "dig", json!({"plant": "p3"}), json!({})).await.0, 404);
    for page in ["garden", "book", "neighbours", "bouquet"] {
        let text = garden.screen(&grace, page, None).await.to_string();
        assert!(!text.contains("Ada") && !text.contains("Song 1") && !text.contains("m_"), "{page}: {text}");
    }
    assert_eq!(garden.member("screen", &grace, json!({"page": "manage"})).await.0, 404);
    assert_eq!(garden.act(&grace, "admin.rain", json!({}), json!({})).await.0, 404);

    // Ada opens her garden: name, page and help, but never her id.
    let ada = member("m_Ada", json!({"shared": true}));
    garden.event("s1", "settings", &ada, json!({})).await;
    let list = garden.screen(&grace, "neighbours", None).await;
    let row = &blocks(&list, "rows")[0]["rows"][0];
    assert_eq!(row["title"], "Ada’s garden");
    assert!(!list.to_string().contains("m_Ada"));
    let handle = row["tap"]["item"].as_str().unwrap();
    let visit = garden.screen(&grace, "neighbours", Some(handle)).await;
    assert!(!visit.to_string().contains("m_Ada") && blocks(&visit, "scene")[0]["spots"].as_array().unwrap().len() == 3);
    garden.did(&grace, "help", json!({"garden": handle, "plant": "p2"}), json!({})).await;
    let (status, reply) = garden.act(&grace, "help", json!({"garden": handle, "plant": "p2"}), json!({})).await;
    assert_eq!((status, &reply["error"]), (422, &json!("You have helped this plant today. Come back tomorrow.")));
    assert_eq!(garden.act(&ada, "help", json!({"garden": handle}), json!({})).await.0, 404, "not the own garden");
    let notice = garden.notices("m_Ada").await.remove(0);
    assert!(notice["title"].as_str().unwrap().starts_with("A neighbour watered your"), "Grace doesn't share hers: {notice}");
    assert!(garden.screen(&ada, "plant", Some("p2")).await.to_string().contains("A neighbour watered it"));
    let grace = member("m_Grace", json!({"shared": true}));
    garden.event("s2", "settings", &grace, json!({})).await;
    assert!(garden.screen(&ada, "plant", Some("p2")).await.to_string().contains("Grace watered it"));

    // Grace leaves. Nothing of her stays, in no file and no page.
    garden.event("gone", "left", &json!({"id": "m_Grace"}), json!({"why": "erased"})).await;
    assert!(garden.screen(&ada, "plant", Some("p2")).await.to_string().contains("A neighbour watered it"));
    for entry in fs::read_dir(garden.folder.join("data/gardens")).unwrap() {
        let text = fs::read_to_string(entry.unwrap().path()).unwrap();
        assert!(!text.contains("Grace") && !text.contains("back yard"));
    }
    assert!(!garden.news().await.iter().any(|entry| entry.to_string().contains("Grace")));
    // Ada closes her garden again.
    garden.event("s3", "settings", &member("m_Ada", json!({})), json!({})).await;
    assert_eq!(garden.member("screen", &member("m_Bo", json!({})), json!({"page": "neighbours", "item": handle})).await.0, 404);
}

#[tokio::test]
async fn administrators_look_after_all_gardens() {
    let garden = Garden::new().await;
    let (root, ada) = (member("m_Root", json!({})), member("m_Ada", json!({"shared": true})));
    garden.play("e1", &ada, 1).await;
    garden.play("e2", &root, 2).await;
    let reply = garden.did(&root, "admin.rain", json!({}), json!({})).await;
    assert_eq!(reply["say"], "It rains. 2 plants got some water.");
    assert_eq!(blocks(&garden.screen(&ada, "garden", None).await, "notice").len(), 1);
    garden.did(&root, "admin.message", json!({}), json!({})).await;
    assert_eq!(garden.notices("m_Root").await[0]["title"], "Hello from the garden");

    let hours = json!({"hours": true, "days": "all", "from": "13:00", "until": "14:00", "help": 1, "wind": 8, "sign": "Mind the bees", "key": "fern"});
    let mut wrong = hours.clone();
    wrong["from"] = json!("25:00");
    let (status, reply) = garden.act(&root, "admin.hours", json!({}), wrong).await;
    assert_eq!((status, &reply["field"]), (422, &json!("from")));
    garden.did(&root, "admin.hours", json!({}), hours).await;
    let page = garden.screen(&root, "manage", None).await;
    let fields = &blocks(&page, "form")[0]["fields"];
    assert!(fields.as_array().unwrap().iter().any(|field| field["id"] == "key" && field["saved"] == true) && !page.to_string().contains("fern"));
    assert!(!fs::read_to_string(garden.folder.join("data/shared.json")).unwrap().contains("fern"));

    let bo = member("m_Bo", json!({}));
    let list = garden.screen(&bo, "neighbours", None).await.to_string();
    assert!(list.contains("Mind the bees") && list.contains("The gate is closed") && !list.contains("Water a plant"));
    let handle = blocks(&garden.screen(&bo, "neighbours", None).await, "rows")[0]["rows"][0]["tap"]["item"].clone();
    assert_eq!(garden.act(&bo, "help", json!({"garden": handle}), json!({})).await.0, 422);
    assert_eq!(garden.act(&bo, "open_gate", json!({}), json!({"key": "moss"})).await.1["field"], "key");
    garden.did(&bo, "open_gate", json!({}), json!({"key": "fern"})).await;
    garden.did(&bo, "help", json!({"garden": handle}), json!({})).await;
    assert!(garden.act(&bo, "help", json!({"garden": handle}), json!({})).await.1["error"].as_str().unwrap().contains("1 watering today"));
    garden.at(NOON + HOUR + 1);
    assert!(garden.screen(&bo, "neighbours", None).await.to_string().contains("Water a plant"));
}

#[tokio::test]
async fn sunday_brings_a_bouquet() {
    let garden = Garden::new().await;
    let ada = member("m_Ada", json!({}));
    for day in 0..2 {
        garden.at(NOON + day * DAY);
        for number in 1..4 {
            for play in 0..3 {
                garden.event(&format!("e{day}-{number}-{play}"), "played", &ada, json!({"at": NOON + day * DAY - 1000, "song": song(number), "listened": 200, "completed": true})).await;
            }
        }
    }
    assert!(garden.screen(&ada, "bouquet", None).await.to_string().contains("tied on Sunday"));
    garden.did(&ada, "save_bouquet", json!({"bouquet": "now"}), json!({})).await;
    let sunday = NOON + 2 * DAY + 6 * HOUR;
    garden.at(sunday);
    for _ in 0..2 {
        assert_eq!(garden.ask("tick", json!({"id": "bouquet", "due": sunday, "late": false, "server": server()})).await.0, 200);
    }
    let notices = garden.notices("m_Ada").await;
    let ready: Vec<&Value> = notices.iter().filter(|notice| notice["title"] == "Your bouquet is ready").collect();
    assert!(ready.len() == 2 && ready[0]["key"] == ready[1]["key"], "Mint shows the same key once");
    let id = ready[0]["item"].as_str().unwrap();
    let page = garden.screen(&ada, "bouquet", Some(id)).await;
    assert_eq!(page["title"], "Bouquet of 20 December");
    let saved = garden.did(&ada, "save_bouquet", json!({"bouquet": id}), json!({})).await;
    assert_eq!((&saved["do"][0]["playlist"]["name"], saved["do"][0]["playlist"]["songs"].as_array().unwrap().len()), (&json!("Bouquet of 20 December"), 3));
    garden.did(&ada, "play_bouquet", json!({"bouquet": id}), json!({})).await;
    assert_eq!(garden.act(&ada, "play_bouquet", json!({"bouquet": "b1"}), json!({})).await.0, 404);
}

#[tokio::test]
async fn time_passes() {
    let garden = Garden::new().await;
    let ada = member("m_Ada", json!({}));
    garden.play("e1", &ada, 1).await;
    garden.at(NOON + 22 * DAY);
    assert_eq!(garden.ask("tick", json!({"id": "night", "due": NOON + 22 * DAY - 8 * HOUR, "late": true, "server": server()})).await.0, 200);
    let plant = garden.screen(&ada, "plant", Some("p1")).await.to_string();
    assert!(plant.contains("It is asleep") && plant.contains("Fell asleep"));
    // Half a month of weather.
    for half in 0..600 {
        garden.ask("tick", json!({"id": "weather", "due": NOON + half * 1_800_000, "late": false, "server": server()})).await;
    }
    garden.at(NOON + 23 * DAY);
    garden.event("e2", "played", &ada, json!({"at": NOON + 23 * DAY - 5, "song": song(1), "listened": 200, "completed": true})).await;
    assert!(!garden.screen(&ada, "plant", Some("p1")).await.to_string().contains("It is asleep"));
}

#[tokio::test]
async fn news_waits_and_a_restart_begins_a_new_epoch() {
    let mut garden = Garden::new().await;
    let ada = member("m_Ada", json!({}));
    let (_, first) = garden.ask("news", json!({"epoch": null, "after": 0, "wait": 25})).await;
    let epoch = first["epoch"].clone();
    let after = first["news"].as_array().unwrap().last().map_or(json!(0), |entry| entry["n"].clone());
    let begin = Instant::now();
    let held = garden.ask("news", json!({"epoch": epoch, "after": after, "wait": 25}));
    let (told, ()) = tokio::join!(held, async {
        tokio::time::sleep(Duration::from_millis(300)).await;
        garden.play("e1", &ada, 1).await;
    });
    assert!(told.1["news"][0]["n"].as_u64() > after.as_u64() && begin.elapsed() >= Duration::from_millis(300) && begin.elapsed() < Duration::from_secs(5));
    let last = told.1["news"].as_array().unwrap().last().unwrap()["n"].clone();
    tokio::time::sleep(Duration::from_millis(100)).await;
    let (_, all) = garden.ask("news", json!({"epoch": epoch, "after": last, "wait": 0})).await;
    let last = all["news"].as_array().unwrap().last().map_or(last, |entry| entry["n"].clone());
    let begin = Instant::now();
    let (_, nothing) = garden.ask("news", json!({"epoch": epoch, "after": last, "wait": 1})).await;
    assert!(nothing["news"] == json!([]) && begin.elapsed() >= Duration::from_millis(900));

    garden.again().await;
    let begin = Instant::now();
    let (_, new) = garden.ask("news", json!({"epoch": epoch, "after": last, "wait": 25})).await;
    assert!(new["epoch"] != epoch && begin.elapsed() < Duration::from_secs(5), "Mint hears about it at once");
    assert!(garden.screen(&ada, "plant", Some("p1")).await.to_string().contains("Song 1"), "and the plant is still there");
}

#[tokio::test]
async fn garden_sounds_can_be_played() {
    let garden = Garden::new().await;
    let shelf = garden.json("catalog/song/sounds.json").await;
    for song in shelf["metas"].as_array().unwrap() {
        let id = song["id"].as_str().unwrap();
        let stream = garden.json(&format!("stream/song/{id}.json")).await;
        let response = garden.get(stream["streams"][0]["url"].as_str().unwrap()).await.unwrap();
        assert_eq!((response.status().as_u16(), response.headers()["content-type"].to_str().unwrap()), (200, "audio/wav"));
        assert_eq!(response.bytes().await.unwrap().len() as u64, song["quality"]["bytes"].as_u64().unwrap());
        let cover = garden.get(song["poster"].as_str().unwrap()).await.unwrap();
        assert_eq!((cover.status().as_u16(), cover.headers()["content-type"].to_str().unwrap()), (200, "image/png"));
    }
}

/// Walks through everything there is to tap, and checks each answer. Every kind of block and field is somewhere.
#[tokio::test]
async fn every_block_and_field_is_somewhere_and_fits() {
    let garden = Garden::new().await;
    let (root, new) = (member("m_Root", json!({"shared": true})), member("m_New", json!({})));
    let mut seen = Seen::default();
    let ada = member("m_Ada", json!({"shared": true}));
    for number in 1..20 {
        garden.play(&format!("a{number}"), &ada, number).await;
        for play in 0..1 + number % 3 {
            garden.play(&format!("r{number}-{play}"), &root, number).await;
        }
        if number % 2 == 0 {
            garden.event(&format!("l{number}"), "liked", &root, json!({"song": song(number)})).await;
        }
    }
    for who in [&new, &root] {
        seen.screen(&garden.screen(who, "garden", None).await);
        seen.card(&garden.member("home", who, json!({})).await.1["card"]);
        for number in [1, 2, 3, 99] {
            seen.panel(&garden.member("panel", who, json!({"song": song(number)})).await.1);
        }
    }
    // Somebody who doesn't share reads what that means.
    seen.screen(&garden.screen(&new, "neighbours", None).await);
    let mut done = std::collections::BTreeSet::new();
    while let Some((page, item)) = seen.pages.iter().find(|page| !done.contains(*page)).cloned() {
        seen.screen(&garden.screen(&root, &page, item.as_deref()).await);
        done.insert((page, item));
    }
    seen.screen(&garden.screen(&root, "manage", None).await);
    let (_, sheet) = garden.member("act", &root, json!({"act": "plant_best", "about": {"kind": "album", "title": "First", "songs": [song(50), song(51)]}, "press": "album", "from": {"place": "menu"}})).await;
    seen.reply(&sheet);
    let all = |words: &str| words.split(' ').map(str::to_owned).collect::<std::collections::BTreeSet<_>>();
    assert_eq!(seen.kinds, all("hero heading text notice scene cards rows songs stats progress bars tabs buttons form empty"));
    assert_eq!(seen.fields, all("switch choice text number slider time secret"));
    assert!(done.len() > 20 && done.iter().any(|(page, item)| page == "neighbours" && item.is_some()));
    // Each picture that a page names can be had.
    assert!(seen.pictures.len() > 20);
    for picture in &seen.pictures {
        let response = garden.get(picture).await.unwrap();
        assert_eq!(response.status(), 200, "{picture}");
        assert!(response.bytes().await.unwrap().starts_with(b"\x89PNG"));
    }
    // Every act that is on a page is one that the plugin knows: none is answered with "not there" for its name.
    let about = json!({"kind": "song", "song": song(77)});
    let (last, first): (Vec<&String>, Vec<&String>) = seen.acts.iter().partition(|act| *act == "dig");
    for act in first.into_iter().chain(last) {
        let press = format!("tour-{act}");
        let body = json!({"act": act, "with": {"plant": "p1", "bouquet": "now", "garden": "x"}, "input": {}, "about": about, "press": press, "from": {"place": "page"}});
        let (status, _) = garden.member("act", &root, body).await;
        assert!(status != 404 || act == "help", "{act}");
    }
}

#[tokio::test]
async fn a_painter_that_dies_comes_back() {
    let garden = Garden::new().await;
    let (root, ada) = (member("m_Root", json!({})), member("m_Ada", json!({})));
    garden.play("e1", &ada, 1).await;
    let before = blocks(&garden.screen(&ada, "garden", None).await, "scene")[0]["picture"].clone();
    assert_eq!(garden.get(before.as_str().unwrap()).await.unwrap().status(), 200);
    garden.did(&root, "admin.painter", json!({}), json!({})).await;
    let begin = Instant::now();
    loop {
        let about = garden.json("about").await;
        if about["services"][0]["state"] == "stopped" {
            assert!(about["troubles"][0]["message"].as_str().unwrap().contains("painter"));
            break;
        }
        assert!(begin.elapsed() < Duration::from_secs(5));
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    // Something new to paint, and nobody there to do it: the old picture stays, and the page works.
    garden.play("e2", &ada, 2).await;
    let page = garden.screen(&ada, "garden", None).await;
    assert_eq!(blocks(&page, "scene")[0]["picture"], before);
    assert!(garden.screen(&root, "manage", None).await.to_string().contains("The painter is away"));
    while garden.json("about").await["services"][0]["state"] != "running" {
        assert!(begin.elapsed() < Duration::from_secs(10));
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    let after = blocks(&garden.screen(&ada, "garden", None).await, "scene")[0]["picture"].clone();
    assert!(after != before && garden.get(after.as_str().unwrap()).await.unwrap().status() == 200);
}

#[tokio::test]
async fn pictures_are_painted_again_when_the_cache_is_gone() {
    let mut garden = Garden::new().await;
    let ada = member("m_Ada", json!({}));
    garden.play("e1", &ada, 1).await;
    let picture = blocks(&garden.screen(&ada, "garden", None).await, "scene")[0]["picture"].as_str().unwrap().to_owned();
    assert_eq!(garden.get(&picture).await.unwrap().status(), 200);
    let name = picture.strip_prefix("art/").unwrap();
    fs::remove_file(garden.folder.join("cache").join(name)).unwrap();
    assert_eq!(garden.get(&picture).await.unwrap().status(), 200, "from what is written next to it");
    fs::remove_dir_all(garden.folder.join("cache")).unwrap();
    garden.again().await;
    assert_eq!(blocks(&garden.screen(&ada, "garden", None).await, "scene")[0]["picture"], picture);
    assert_eq!(garden.get(&picture).await.unwrap().status(), 200);
}

#[tokio::test]
async fn the_demo_is_for_whoever_comes_first() {
    let folder = std::env::temp_dir().join(format!("song-garden-demo-{}", std::process::id()));
    drop(fs::remove_dir_all(&folder));
    let demo = || Command::new(env!("CARGO_BIN_EXE_mint-plugin-showcase")).arg("demo").arg(folder.join("data")).stderr(Stdio::null()).status().unwrap();
    assert!(demo().success() && !demo().success(), "never over gardens that are there");
    fs::write(folder.join("now"), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis().to_string()).unwrap();
    let (port, child) = start(&folder);
    let garden = Garden { folder, port, child, http: reqwest::Client::new() };
    garden.ready().await;
    let ada = member("m_Ada", json!({}));
    let page = garden.screen(&ada, "garden", None).await;
    assert!(page["blocks"][0]["text"].as_str().unwrap().starts_with("60 plants"), "{}", page["blocks"][0]);
    assert_eq!(blocks(&garden.screen(&ada, "neighbours", None).await, "rows")[0]["rows"].as_array().unwrap().len(), 3);
    assert_eq!(blocks(&garden.screen(&member("m_Bo", json!({})), "garden", None).await, "empty").len(), 1);
}

#[tokio::test]
async fn a_song_is_only_what_mint_says_it_is() {
    let garden = Garden::new().await;
    let ada = member("m_Ada", json!({}));
    let made_up = json!({"song": {"id": "made-up", "title": "Anything", "color": "#123456"}});
    assert_eq!(garden.act(&ada, "plant_this", made_up.clone(), json!({})).await.0, 404);
    let (status, reply) = garden.member("act", &ada, json!({"act": "plant_this", "with": made_up, "input": {}, "about": {"kind": "song", "song": song(4)}, "press": "p", "from": {"place": "panel"}})).await;
    assert!(status == 200 && reply["say"].as_str().unwrap().contains("Song 4"), "{reply}");
    assert!(!garden.screen(&ada, "garden", None).await.to_string().contains("Anything"));
}

#[tokio::test]
async fn a_like_waits_for_its_plant() {
    let garden = Garden::new().await;
    let ada = member("m_Ada", json!({"auto": false}));
    for (event, kind, number) in [("l1", "liked", 1), ("l2", "liked", 2), ("l3", "unliked", 2)] {
        garden.event(event, kind, &ada, json!({"song": song(number)})).await;
    }
    for (number, liked) in [(1, true), (2, false)] {
        let body = json!({"act": "plant", "about": {"kind": "song", "song": song(number)}, "press": format!("p{number}"), "from": {"place": "menu"}});
        let (_, reply) = garden.member("act", &ada, body).await;
        assert_eq!(reply["say"].as_str().unwrap().contains("you like"), liked, "{reply}");
        assert_eq!(garden.screen(&ada, "plant", Some(&format!("p{number}"))).await.to_string().contains("Liked"), liked);
    }
}

#[tokio::test]
async fn who_turns_it_off_is_out_of_sight_until_they_are_back() {
    let garden = Garden::new().await;
    let (ada, bo, root) = (member("m_Ada", json!({"shared": true})), member("m_Bo", json!({})), member("m_Root", json!({"shared": true})));
    garden.play("e1", &ada, 1).await;
    garden.play("e2", &root, 2).await;
    let list = || async { garden.screen(&bo, "neighbours", None).await.to_string() };
    let there = list().await;
    assert!(there.contains("Ada’s garden") && there.contains("Root’s garden"));
    let handle = blocks(&garden.screen(&bo, "neighbours", None).await, "rows")[0]["rows"].as_array().unwrap().iter().find(|row| row["title"] == "Ada’s garden").unwrap()["tap"]["item"].clone();
    for who in [&ada, &root] {
        garden.event(&format!("off {}", who["id"]), "settings", who, json!({"on": false})).await;
    }
    assert!(!list().await.contains("’s garden"));
    assert_eq!(garden.member("screen", &bo, json!({"page": "neighbours", "item": handle})).await.0, 404);
    assert_eq!(garden.act(&bo, "help", json!({"garden": handle}), json!({})).await.0, 404);
    // Nothing happens to it meanwhile, and looking after the others doesn't bring the own one back.
    assert_eq!(garden.did(&root, "admin.rain", json!({}), json!({})).await["say"], "It rains. 0 plants got some water.");
    garden.screen(&root, "manage", None).await;
    assert!(!list().await.contains("’s garden"));
    garden.event("on", "settings", &ada, json!({"on": true})).await;
    assert!(list().await.contains("Ada’s garden") && garden.screen(&ada, "plant", Some("p1")).await["title"] == "Song 1");
    // Also if that was never heard: who looks at it has it on.
    garden.screen(&root, "garden", None).await;
    assert!(list().await.contains("Root’s garden"));
}

#[tokio::test]
async fn the_checklist_sees_a_change_of_the_servers_settings() {
    let garden = Garden::new().await;
    let root = member("m_Root", json!({}));
    let settings = |page: &Value| blocks(page, "rows").iter().flat_map(|block| block["rows"].as_array().unwrap()).find(|row| row["title"] == "Settings").unwrap()["text"].to_string();
    garden.screen(&root, "manage", None).await;
    assert!(settings(&garden.screen(&root, "manage", None).await).contains("changing the server’s"));
    let mut other = server();
    other["waterings"] = json!(5);
    let (_, page) = garden.member("screen", &root, json!({"page": "manage", "server": other})).await;
    assert!(!settings(&page).contains("changing the server’s"), "{page}");
    assert!(!fs::read_to_string(garden.folder.join("data/shared.json")).unwrap().contains("hlorophyll"));
}

/// Mint keeps up with it, however many members there are.
#[tokio::test]
async fn what_happens_to_everybody_is_told_once() {
    let garden = Garden::new().await;
    for number in 0..40 {
        garden.play(&format!("e{number}"), &member(&format!("m_{number}"), json!({"shared": true})), number).await;
    }
    let (_, told) = garden.ask("news", json!({"epoch": null, "after": 0, "wait": 0})).await;
    let last = told["news"].as_array().unwrap().last().unwrap()["n"].clone();
    garden.did(&member("m_Root", json!({})), "admin.rain", json!({}), json!({})).await;
    let (_, rain) = garden.ask("news", json!({"epoch": told["epoch"], "after": last, "wait": 0})).await;
    let rain: Vec<&Value> = rain["news"].as_array().unwrap().iter().filter(|entry| entry["notice"].is_null()).collect();
    assert_eq!(rain.len(), 2, "{rain:?}");
    assert!(rain[0]["to"] == "everyone" && rain[0]["changed"].as_array().unwrap().contains(&json!("plant")));
}
