//! Garden Sounds: the music of this plugin, with the same answers as every `catalog`.

use crate::{
    mint::{decoded, Answer},
    painter::Job,
    sounds::{self, Sound},
};
use serde_json::{json, Value};

const ARTIST: &str = "The Garden";
const ALBUM: &str = "Garden Sounds";
const SLEEPY: &str = "Sleepy Plants";
const LICENCE: &str = "https://creativecommons.org/publicdomain/zero/1.0/";

/// The address of a picture: Mint keeps it by its name.
fn cover(what: &str) -> String {
    format!("art/{}", Job::Cover(what.into()).name())
}

fn licence() -> Value {
    json!({"name": "CC0 1.0", "url": LICENCE})
}

pub fn song(sound: &Sound) -> Value {
    json!({
        "type": "song", "id": sound.id, "name": sound.name, "artist": ARTIST, "artistId": "garden", "album": ALBUM,
        "year": 2026, "duration": sound.seconds, "explicit": false, "poster": cover(sound.id), "license": licence(), "quality": quality(sound),
    })
}

fn quality(sound: &Sound) -> Value {
    json!({"codec": "pcm", "lossless": true, "sampleRate": sounds::RATE, "bitDepth": 16, "bitrate": 1411, "bytes": sound.bytes()})
}

pub fn album() -> Value {
    json!({"type": "album", "id": "garden-sounds", "name": ALBUM, "artist": ARTIST, "artistId": "garden", "year": 2026, "poster": cover("album"), "license": licence()})
}

pub fn artist() -> Value {
    json!({"type": "artist", "id": "garden", "name": ARTIST, "poster": cover("gardener")})
}

pub fn playlist() -> Value {
    json!({"type": "playlist", "id": "sleepy", "name": SLEEPY, "artist": ARTIST, "poster": cover("sleepy")})
}

fn manifest() -> Value {
    let find = |kind: &str, name: &str| json!({"type": kind, "id": "find", "name": name, "extra": [{"name": "search", "isRequired": true}]});
    json!({
        "id": "showcase",
        "version": env!("CARGO_PKG_VERSION"),
        "name": "Song Garden",
        "description": "Garden Sounds: rain, crickets, wind chimes and birds, made by this plugin.",
        "logo": cover("gardener"),
        "resources": ["catalog", "meta", "stream", "lyrics"],
        // The names and covers are right as they are.
        "describe": false,
        "catalogs": [
            {"type": "song", "id": "sounds", "name": ALBUM, "extra": []},
            find("song", "Songs"), find("album", "Albums"), find("artist", "Artists"), find("playlist", "Playlists"),
        ],
    })
}

/// Entries that have all the words somewhere in what Mint shows of them.
fn search(kind: &str, query: &str) -> Vec<Value> {
    let words: Vec<String> = query.to_lowercase().split_whitespace().map(str::to_owned).collect();
    let all = match kind {
        "song" => sounds::ALL.iter().map(song).collect(),
        "album" => vec![album()],
        "artist" => vec![artist()],
        _ => vec![playlist()],
    };
    let fits = |entry: &Value| {
        let text = ["name", "artist", "album"].map(|field| entry[field].as_str().unwrap_or_default().to_lowercase()).join(" ");
        words.iter().all(|word| text.contains(word.as_str()))
    };
    if words.is_empty() { Vec::new() } else { all.into_iter().filter(fits).collect() }
}

/// What to note on the checklist, and the answer. `path` is still percent-encoded.
pub fn answer(path: &str) -> Option<(&'static str, Answer)> {
    let path = path.strip_suffix(".json")?;
    let parts: Vec<&str> = path.split('/').collect();
    let list = |entries: Vec<Value>| json!({"metas": entries});
    let value = |extra: &str, name: &str| {
        let part = extra.split('&').find_map(|part| part.split_once('=').filter(|(known, _)| *known == name))?;
        decoded(part.1)
    };
    let (check, answer) = match parts[..] {
        ["manifest"] => ("music:manifest", Some(manifest())),
        ["catalog", "song", "sounds"] => ("music:shelf", Some(list(sounds::ALL.iter().map(song).collect()))),
        ["catalog", kind @ ("song" | "album" | "artist" | "playlist"), "find", extra] => {
            // All there is fits into the first answer.
            let more = value(extra, "skip").is_some_and(|skip| skip != "0");
            ("music:search", Some(list(if more { Vec::new() } else { search(kind, &value(extra, "search")?) })))
        }
        ["meta", "album", "garden-sounds"] => ("music:album", Some(page(album(), &["rain", "crickets", "chimes", "birds"]))),
        ["meta", "playlist", "sleepy"] => ("music:playlist", Some(page(playlist(), &["crickets", "rain", "chimes"]))),
        ["meta", "artist", "garden"] => {
            let mut page = page(artist(), &["rain", "crickets", "chimes", "birds"]);
            page["meta"]["albums"] = json!([album()]);
            page["meta"]["description"] = json!("Has never given a concert. Plays all day and all night, whatever the weather.");
            ("music:artist", Some(page))
        }
        ["stream", "song", id] => {
            let sound = sounds::find(&decoded(id)?);
            ("music:stream", sound.map(|sound| json!({"streams": [{"url": format!("sounds/{}.wav", sound.id), "quality": quality(sound)}]})))
        }
        ["lyrics", "song", "find", extra] => {
            let (title, artist) = (value(extra, "title")?, value(extra, "artist").unwrap_or_default());
            let same = |one: &str, other: &str| one.trim().to_lowercase() == other.to_lowercase();
            let sound = sounds::ALL.iter().find(|sound| same(&title, sound.name) && same(&artist, ARTIST));
            ("music:lyrics", sound.map(|sound| json!({"lyrics": {"synced": sound.lrc(), "plain": sound.plain(), "source": "Song Garden"}})))
        }
        _ => return None,
    };
    Some((check, answer.map_or(Answer::Gone, Answer::Json)))
}

fn page(about: Value, ids: &[&str]) -> Value {
    let mut about = about;
    about["songs"] = ids.iter().filter_map(|id| sounds::find(id)).map(song).collect();
    json!({"meta": about})
}

#[cfg(test)]
mod tests {
    use super::*;

    fn json(path: &str) -> Value {
        match answer(path) {
            Some((_, Answer::Json(value))) => value,
            other => panic!("{path}: {other:?}"),
        }
    }

    #[test]
    fn every_list_and_page_is_there() {
        let manifest = json("manifest.json");
        for catalog in manifest["catalogs"].as_array().unwrap() {
            let (kind, id) = (catalog["type"].as_str().unwrap(), catalog["id"].as_str().unwrap());
            let path = if catalog["extra"] == json!([]) { format!("catalog/{kind}/{id}.json") } else { format!("catalog/{kind}/{id}/search=garden.json") };
            let list = json(&path);
            for entry in list["metas"].as_array().unwrap() {
                assert_eq!(entry["type"], kind);
                if kind != "song" {
                    let page = json(&format!("meta/{kind}/{}.json", entry["id"].as_str().unwrap()));
                    assert!(page["meta"]["songs"].as_array().unwrap().len() >= 3);
                }
            }
            assert!(!list["metas"].as_array().unwrap().is_empty() || kind == "song", "{path}");
        }
    }

    #[test]
    fn search_finds_by_every_word_and_nothing_else() {
        assert_eq!(json("catalog/song/find/search=night%20cri.json")["metas"][0]["id"], "crickets");
        assert_eq!(json("catalog/song/find/search=the%20garden&skip=30.json")["metas"], json!([]));
        assert_eq!(json("catalog/song/find/search=polka.json")["metas"], json!([]));
        assert!(matches!(answer("stream/song/polka.json"), Some((_, Answer::Gone))));
    }

    #[test]
    fn words_only_for_its_own_songs() {
        let mine = json("lyrics/song/find/title=Wind%20Chimes&artist=The%20Garden&duration=110.json");
        assert!(mine["lyrics"]["synced"].as_str().unwrap().starts_with("[00:10.00]Somebody"));
        assert!(matches!(answer("lyrics/song/find/title=Wind%20Chimes&artist=Somebody.json"), Some((_, Answer::Gone))));
    }
}
