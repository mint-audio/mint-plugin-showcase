//! What Mint accepts from a feature, read strictly: where Mint would silently leave something out, this fails.

use serde_json::{json, Value};
use std::{collections::BTreeSet, sync::LazyLock};

pub static MANIFEST: LazyLock<Value> = LazyLock::new(|| serde_json::from_str(include_str!("../../plugin.json")).unwrap());

const ICONS: &str = "sprout flower leaf tree sun moon cloud rain snow wind drop flame star heart sparkles trophy medal gift calendar clock bell music disc headphones mic radio list play shuffle people person home map compass camera picture book pencil trash plus check settings shield lock eye download upload refresh search chart bolt game puzzle";

/// What was seen on the way.
#[derive(Default)]
pub struct Seen {
    pub kinds: BTreeSet<String>,
    pub fields: BTreeSet<String>,
    pub taps: BTreeSet<String>,
    pub acts: BTreeSet<String>,
    pub pages: BTreeSet<(String, Option<String>)>,
    pub pictures: BTreeSet<String>,
    entries: usize,
}

fn object<'a>(value: &'a Value, what: &str, known: &[&str]) -> &'a serde_json::Map<String, Value> {
    let fields = value.as_object().unwrap_or_else(|| panic!("{what} is no object: {value}"));
    for (name, value) in fields {
        assert!(known.contains(&name.as_str()), "{what} has an unknown field {name}: {value}");
        assert!(!value.is_null(), "{what} has nothing in {name}");
    }
    value.as_object().unwrap()
}

fn text(value: &Value, most: usize, what: &str) {
    let text = value.as_str().unwrap_or_else(|| panic!("{what} is no text: {value}"));
    assert!(!text.trim().is_empty() && text.chars().count() <= most, "{what} is empty or too long: {text:?}");
}

fn maybe(value: &Value, most: usize, what: &str) {
    if !value.is_null() {
        text(value, most, what);
    }
}

fn one_of(value: &Value, known: &[&str], what: &str) {
    assert!(value.is_null() || known.contains(&value.as_str().unwrap_or_default()), "{what}: {value}");
}

fn icon(value: &Value) {
    assert!(value.is_null() || ICONS.split(' ').any(|icon| value == icon), "no icon of Mint: {value}");
}

fn colors(value: &Value) {
    if value.is_null() {
        return;
    }
    let fits = |color: &Value| color.as_str().is_some_and(|color| color.len() == 7 && color.starts_with('#') && color[1..].bytes().all(|b| b.is_ascii_hexdigit()));
    assert!(value.as_array().is_some_and(|two| two.len() == 2 && two.iter().all(fits)), "{value}");
}

pub fn id(value: &Value) -> &str {
    let id = value.as_str().unwrap_or_default();
    assert!((1..=40).contains(&id.len()) && id.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"_-".contains(&b)), "no id: {value}");
    id
}

fn item(value: &Value) -> Option<String> {
    if value.is_null() {
        return None;
    }
    let item = value.as_str().unwrap_or_default();
    assert!((1..=100).contains(&item.len()) && item.bytes().all(|b| b.is_ascii_alphanumeric() || b"_-".contains(&b)), "no item: {value}");
    Some(item.into())
}

fn uuid(value: &Value) {
    let text = value.as_str().unwrap_or_default();
    assert!(text.len() == 36 && text.split('-').map(str::len).eq([8, 4, 4, 4, 12]), "no song of Mint: {value}");
}

impl Seen {
    fn many<'a>(&mut self, value: &'a Value, from: usize, to: usize, what: &str) -> &'a [Value] {
        let list = value.as_array().unwrap_or_else(|| panic!("{what} is no list: {value}"));
        assert!((from..=to).contains(&list.len()), "{what} has {} entries", list.len());
        self.entries += list.len();
        assert!(self.entries <= 300, "too much in one answer");
        list
    }

    fn picture(&mut self, value: &Value) {
        if value.is_null() {
            return;
        }
        let name = value.as_str().unwrap_or_default();
        assert!(name.starts_with("art/") && !name.contains(".."), "no picture of the plugin: {value}");
        self.pictures.insert(name.into());
    }

    fn page(&mut self, page: &Value, item_id: &Value) {
        let page = id(page);
        assert!(MANIFEST["feature"]["pages"].as_array().unwrap().iter().any(|known| known["id"] == page), "a page that isn't in plugin.json: {page}");
        self.pages.insert((page.into(), item(item_id)));
    }

    fn song(&mut self, value: &Value) {
        let fields = object(value, "a song", &["song", "own", "note"]);
        assert!(fields.contains_key("song") != fields.contains_key("own"), "{value}");
        maybe(&value["note"], 200, "a note");
        if fields.contains_key("song") {
            uuid(&value["song"]);
        } else {
            self.own(&value["own"], &["song"]);
        }
    }

    fn own(&mut self, value: &Value, kinds: &[&str]) {
        one_of(&value["type"], kinds, "an entry of the catalog");
        text(&value["id"], 500, "its id");
        text(&value["name"], 300, "its name");
        self.picture(&value["poster"]);
    }

    pub fn tap(&mut self, value: &Value, inside: bool) {
        let tap = object(value, "a tap", &["page", "item", "open", "own", "web", "play", "at", "queue", "playlist", "copy", "link", "sheet", "act", "with", "ask"]);
        let what: Vec<&str> = tap.keys().map(String::as_str).filter(|key| !["item", "at", "with", "ask"].contains(key)).collect();
        let [what] = what[..] else { panic!("a tap does one thing: {value}") };
        self.taps.insert(what.into());
        let inner = &value[what];
        match what {
            "page" | "link" => self.page(inner, &value["item"]),
            "open" => one_of(inner, &["home", "search", "library", "liked", "settings"], "a page of Mint"),
            "own" => self.own(inner, &["album", "artist", "playlist"]),
            "web" => assert!(inner.as_str().unwrap().starts_with("https://")),
            "play" | "queue" => {
                for song in self.many(inner, 1, 200, "songs to play") {
                    self.song(song);
                }
            }
            "playlist" => {
                assert!(MANIFEST["feature"]["may"].as_array().unwrap().contains(&json!("playlists")));
                object(inner, "a playlist", &["name", "songs"]);
                text(&inner["name"], 100, "its name");
                self.many(&inner["songs"], 1, 500, "its songs").iter().for_each(uuid);
            }
            "copy" => text(inner, 4000, "a text to copy"),
            "sheet" => {
                assert!(!inside, "a sheet in a sheet");
                object(inner, "a sheet", &["title", "blocks"]);
                text(&inner["title"], 200, "a sheet's title");
                self.blocks(&inner["blocks"], true);
            }
            _ => self.act(value, inner),
        }
    }

    fn act(&mut self, value: &Value, name: &Value) {
        text(name, 80, "an act");
        self.acts.insert(name.as_str().unwrap().into());
        assert!(value["with"].to_string().len() <= 2048, "too much to carry: {value}");
        if !value["ask"].is_null() {
            object(&value["ask"], "a question", &["title", "text", "yes", "danger"]);
            text(&value["ask"]["title"], 200, "a question's title");
        }
    }

    fn button(&mut self, value: &Value, inside: bool) {
        object(value, "a button", &["label", "icon", "tone", "tap"]);
        text(&value["label"], 40, "a button's label");
        icon(&value["icon"]);
        one_of(&value["tone"], &["main", "plain", "danger"], "a button's tone");
        self.tap(&value["tap"], inside);
    }

    fn buttons(&mut self, value: &Value, most: usize, inside: bool) {
        if !value.is_null() {
            for button in self.many(value, 1, most, "buttons") {
                self.button(button, inside);
            }
        }
    }

    pub fn card(&mut self, value: &Value) {
        object(value, "a card", &["title", "text", "kicker", "picture", "icon", "colors", "round", "badge", "tap", "play"]);
        text(&value["title"], 200, "a card's title");
        maybe(&value["text"], 300, "a card's text");
        maybe(&value["badge"], 30, "a badge");
        icon(&value["icon"]);
        colors(&value["colors"]);
        self.picture(&value["picture"]);
        if !value["tap"].is_null() {
            self.tap(&value["tap"], false);
        }
    }

    fn row(&mut self, value: &Value, inside: bool) {
        object(value, "a row", &["title", "text", "icon", "picture", "value", "badge", "tone", "tap", "switch", "menu"]);
        text(&value["title"], 200, "a row's title");
        maybe(&value["text"], 500, "a row's text");
        maybe(&value["value"], 80, "a row's value");
        icon(&value["icon"]);
        one_of(&value["tone"], TONES, "a row's tone");
        self.picture(&value["picture"]);
        if !value["tap"].is_null() {
            self.tap(&value["tap"], inside);
        }
        self.buttons(&value["menu"], 6, inside);
    }

    fn field(&mut self, value: &Value) {
        let kind = value["kind"].as_str().unwrap_or_default();
        self.fields.insert(kind.into());
        let more: &[&str] = match kind {
            "switch" | "time" => &["value"],
            "choice" => &["value", "options"],
            "text" => &["value", "max", "long", "placeholder"],
            "number" | "slider" => &["value", "min", "max", "step"],
            "secret" => &["saved"],
            _ => panic!("no field of Mint: {value}"),
        };
        object(value, "a field", &[&["id", "kind", "label", "help", "needed"], more].concat());
        id(&value["id"]);
        text(&value["label"], 120, "a field's label");
        match kind {
            "switch" => assert!(value["value"].is_boolean()),
            "choice" => {
                let options = value["options"].as_array().unwrap();
                assert!((2..=12).contains(&options.len()) && options.iter().any(|option| option["value"] == value["value"]), "{value}");
            }
            "number" | "slider" => {
                let number = |name: &str| value[name].as_f64().unwrap();
                assert!(number("min") <= number("value") && number("value") <= number("max"), "{value}");
            }
            "time" => assert!(value["value"].as_str().unwrap().len() == 5),
            _ => {}
        }
    }

    pub fn blocks(&mut self, value: &Value, inside: bool) {
        for block in self.many(value, 1, 60, "blocks") {
            self.block(block, inside);
        }
    }

    fn block(&mut self, block: &Value, inside: bool) {
        let kind = block["kind"].as_str().unwrap_or_default();
        self.kinds.insert(kind.into());
        let known: &[&str] = match kind {
            "hero" => &["kicker", "title", "text", "picture", "round", "buttons"],
            "heading" => &["title", "text", "button"],
            "text" => &["text"],
            "notice" => &["tone", "title", "text", "icon", "button"],
            "scene" => &["picture", "ratio", "alt", "spots"],
            "cards" => &["as", "title", "text", "cards"],
            "rows" => &["title", "rows"],
            "songs" => &["title", "numbered", "songs"],
            "stats" => &["stats"],
            "progress" => &["label", "text", "tone", "value", "live"],
            "bars" => &["title", "text", "bars"],
            "tabs" => &["tabs"],
            "buttons" => &["buttons"],
            "form" => &["fields", "button", "act", "with"],
            "empty" => &["icon", "title", "text", "button"],
            _ => panic!("no block of Mint: {block}"),
        };
        object(block, kind, &[&["kind", "alt"], known].concat());
        maybe(&block["title"], 200, "a title");
        maybe(&block["text"], 4000, "a text");
        icon(&block["icon"]);
        one_of(&block["tone"], TONES, "a tone");
        let part = |value: &Value| assert!(value.as_f64().is_some_and(|value| (0.0..=1.0).contains(&value)), "not from 0 to 1: {block}");
        if ["hero", "heading", "empty"].contains(&kind) {
            text(&block["title"], 200, "a title");
        }
        if ["text", "notice"].contains(&kind) {
            text(&block["text"], 4000, "a text");
        }
        match kind {
            "scene" => {
                self.picture(&block["picture"]);
                assert!((0.5..=3.0).contains(&block["ratio"].as_f64().unwrap()));
                text(&block["alt"], 200, "what a picture shows");
                for spot in self.many(&block["spots"], 0, 24, "spots") {
                    object(spot, "a spot", &["x", "y", "w", "h", "label", "tap"]);
                    ["x", "y", "w", "h"].iter().for_each(|side| part(&spot[side]));
                    assert!(spot["x"].as_f64().unwrap() + spot["w"].as_f64().unwrap() <= 1.001 && spot["y"].as_f64().unwrap() + spot["h"].as_f64().unwrap() <= 1.001, "{spot}");
                    text(&spot["label"], 400, "a spot's label");
                    self.tap(&spot["tap"], inside);
                }
            }
            "cards" => {
                one_of(&block["as"], &["shelf", "grid", "feature"], "how cards look");
                for card in self.many(&block["cards"], 1, 60, "cards") {
                    self.card(card);
                }
            }
            "rows" => {
                for row in self.many(&block["rows"], 1, 100, "rows") {
                    self.row(row, inside);
                }
            }
            "songs" => {
                for song in self.many(&block["songs"], 1, 200, "songs") {
                    self.song(song);
                }
            }
            "stats" => {
                for stat in self.many(&block["stats"], 2, 6, "stats") {
                    object(stat, "a stat", &["value", "label", "icon", "tone"]);
                    text(&stat["value"], 40, "a stat");
                    text(&stat["label"], 60, "a stat's label");
                    icon(&stat["icon"]);
                }
            }
            "progress" => {
                text(&block["label"], 200, "a label");
                if block["live"].is_null() {
                    part(&block["value"]);
                } else {
                    assert!(block["value"].is_null());
                    part(&block["live"]["from"]);
                    part(&block["live"]["to"]);
                }
            }
            "bars" => {
                for bar in self.many(&block["bars"], 1, 31, "bars") {
                    object(bar, "a bar", &["label", "value", "text"]);
                    text(&bar["label"], 40, "a bar's label");
                    text(&bar["text"], 60, "a bar's text");
                    assert!(bar["value"].as_f64().unwrap() >= 0.0);
                }
            }
            "tabs" => {
                assert!(!inside, "tabs in a sheet");
                for tab in self.many(&block["tabs"], 2, 5, "tabs") {
                    object(tab, "a tab", &["name", "page", "item"]);
                    text(&tab["name"], 40, "a tab's name");
                    self.page(&tab["page"], &tab["item"]);
                }
            }
            "form" => {
                text(&block["button"], 80, "a form's button");
                self.act(block, &block["act"]);
                let fields = self.many(&block["fields"], 1, 12, "fields");
                let ids: BTreeSet<&str> = fields.iter().map(|field| id(&field["id"])).collect();
                assert_eq!(ids.len(), fields.len(), "two fields with one id");
                fields.iter().for_each(|field| self.field(field));
            }
            _ => {}
        }
        if ["hero", "buttons"].contains(&kind) {
            self.buttons(&block["buttons"], if kind == "hero" { 3 } else { 4 }, inside);
        }
        if ["heading", "notice", "empty"].contains(&kind) && !block["button"].is_null() {
            self.button(&block["button"], inside);
        }
    }

    pub fn screen(&mut self, value: &Value) {
        self.entries = 0;
        object(value, "a page", &["title", "colors", "tint", "blocks", "more", "refresh"]);
        text(&value["title"], 200, "a page's title");
        colors(&value["colors"]);
        self.picture(&value["tint"]);
        self.blocks(&value["blocks"], false);
        self.buttons(&value["more"], 6, false);
        assert!(value["refresh"].is_null() || value["refresh"].as_u64().unwrap() >= 30);
    }

    pub fn panel(&mut self, value: &Value) {
        self.entries = 0;
        object(value, "a panel", &["blocks", "colors"]);
        colors(&value["colors"]);
        self.blocks(&value["blocks"], false);
    }

    pub fn reply(&mut self, value: &Value) {
        self.entries = 0;
        object(value, "a reply", &["say", "screen", "refresh", "close", "do"]);
        maybe(&value["say"], 200, "what it says");
        if value["do"].is_null() {
            return;
        }
        for tap in self.many(&value["do"], 1, 3, "what to do") {
            let mut tap = tap.clone();
            // Only here: the next page takes the place of this one.
            if let Some(instead) = tap.as_object_mut().unwrap().remove("instead") {
                assert!(instead.is_boolean() && tap["page"].is_string(), "{tap}");
            }
            let tap = &tap;
            self.tap(tap, false);
            assert!(tap["act"].is_null() && tap["web"].is_null() && tap["own"].is_null(), "not from a reply: {tap}");
        }
    }
}

const TONES: &[&str] = &["plain", "accent", "good", "warn", "danger"];

/// One entry of the news.
pub fn news(entry: &Value) {
    object(entry, "news", &["n", "to", "changed", "notice"]);
    assert!(entry["n"].as_u64().unwrap() > 0 && entry["changed"].is_null() != entry["notice"].is_null(), "{entry}");
    text(&entry["to"], 100, "for whom");
    for place in entry["changed"].as_array().into_iter().flatten() {
        let (page, about) = place.as_str().unwrap().split_once('/').map_or((place.as_str().unwrap(), None), |(page, item)| (page, Some(item)));
        assert!(["home", "panel"].contains(&page) || MANIFEST["feature"]["pages"].as_array().unwrap().iter().any(|known| known["id"] == page), "{place}");
        assert!(about.is_none_or(|about| item(&json!(about)).is_some()));
    }
    let notice = &entry["notice"];
    if !notice.is_null() {
        object(notice, "a message", &["key", "title", "text", "icon", "picture", "page", "item"]);
        text(&notice["key"], 200, "a message's key");
        text(&notice["title"], 80, "a message's title");
        maybe(&notice["text"], 200, "a message's text");
        icon(&notice["icon"]);
        Seen::default().page(&notice["page"], &notice["item"]);
        assert!(!["everyone", "admins"].contains(&entry["to"].as_str().unwrap()), "a message is for one member");
    }
}
