//! "What this plugin shows": a list that ticks itself when something has really worked, so it also tests Mint.

pub struct Check {
    pub name: &'static str,
    /// Where to try it.
    pub place: &'static str,
    /// What has to have happened, and how to say that it hasn't yet.
    pub parts: &'static [(&'static str, &'static str)],
}

const fn check(name: &'static str, place: &'static str, parts: &'static [(&'static str, &'static str)]) -> Check {
    Check { name, place, parts }
}

pub const ALL: &[Check] = &[
    check("Music", "Search for Garden Sounds", &[
        ("music:shelf", "the shelf on Home"),
        ("music:search", "search"),
        ("music:album", "the album"),
        ("music:artist", "the artist"),
        ("music:playlist", "the playlist"),
        ("music:stream", "playing a song"),
        ("music:sound", "its sound"),
        ("music:lyrics", "its words"),
    ]),
    check("Pages", "Song Garden in the menu", &[
        ("page:garden", "the garden"),
        ("page:plant", "a plant"),
        ("page:book", "the flower book"),
        ("page:neighbours", "the neighbours"),
        ("page:bouquet", "the bouquet"),
    ]),
    check("A page for administrators", "This page", &[("page:manage", "opening it"), ("act:admin", "pressing something on it")]),
    check("Every kind of block", "All over the pages", &[
        ("block:hero", "hero"),
        ("block:heading", "heading"),
        ("block:text", "text"),
        ("block:notice", "notice"),
        ("block:scene", "scene"),
        ("block:cards", "cards"),
        ("block:rows", "rows"),
        ("block:songs", "songs"),
        ("block:stats", "stats"),
        ("block:progress", "progress"),
        ("block:bars", "bars"),
        ("block:tabs", "tabs"),
        ("block:buttons", "buttons"),
        ("block:form", "form"),
        ("block:empty", "empty (look at your garden before the first song)"),
    ]),
    check("Every kind of field", "Garden hours, below", &[
        ("field:switch", "switch"),
        ("field:choice", "choice"),
        ("field:text", "text"),
        ("field:number", "number"),
        ("field:slider", "slider"),
        ("field:time", "time"),
        ("field:secret", "secret"),
    ]),
    check("A card on Home", "Home", &[("home", "looking at Home")]),
    check("A tab in now playing", "Play a song and open Plant", &[("panel", "opening the tab"), ("panel:live", "a song that can still grow, with its bar moving")]),
    check("Entries in menus", "A song’s and an album’s menu", &[("menu:song", "the song’s menu"), ("menu:album", "the album’s menu")]),
    check("Settings", "Settings, Plugins", &[
        ("settings:member", "changing your own"),
        ("settings:server", "changing the server’s"),
        ("settings:secret", "the magic word, said in a garden"),
    ]),
    check("Events", "Play and like songs", &[
        ("event:played", "playing a song to its end"),
        ("event:liked", "liking one"),
        ("event:unliked", "taking a like back"),
        ("event:settings", "a changed setting"),
        ("event:left", "somebody erasing their data"),
    ]),
    check("Work at set times", "By itself, or Run now in the plugin’s settings", &[
        ("tick:weather", "the weather"),
        ("tick:night", "the night’s rest"),
        ("tick:bouquet", "the bouquets"),
    ]),
    check("Live updates", "Keep the garden open while a song ends", &[("news:changed", "a change that Mint passed on")]),
    check("Messages", "Send me a test message, above", &[
        ("news:test", "a test message"),
        ("news:bloom", "a song in bloom"),
        ("news:help", "a neighbour’s help"),
        ("news:bouquet", "a bouquet"),
    ]),
    check("What a button can do", "All over the pages", &[
        ("do:play", "play (Bouquet)"),
        ("do:queue", "queue (the garden’s menu)"),
        ("do:playlist", "save a playlist (Bouquet)"),
        ("do:link", "copy a link (a plant)"),
        ("do:copy", "copy a text (the garden’s menu)"),
        ("do:sheet", "open a sheet (an album’s menu)"),
        ("do:page", "open a page (after planting)"),
        ("do:open", "open a page of Mint (the garden’s menu)"),
        ("ask", "ask first (Dig up)"),
    ]),
    check("Members’ names", "Neighbours who share their garden", &[("names", "a neighbour with a name")]),
    check("A second program", "The painter", &[("painter", "a picture it painted"), ("painter:back", "coming back after it stopped")]),
    check("Its own data", "Kept in Mint’s backups", &[("data:saved", "saving a garden"), ("data:read", "finding it again after a start")]),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_part_belongs_to_one_line() {
        let mut keys: Vec<&str> = ALL.iter().flat_map(|check| check.parts).map(|(key, _)| *key).collect();
        let count = keys.len();
        keys.sort_unstable();
        keys.dedup();
        assert_eq!(keys.len(), count);
    }
}
