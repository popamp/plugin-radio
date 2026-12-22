//! What to ask radio-browser.info for a folder of the catalog, and what
//! its answers hold. Plain Rust: the plug-in's calls only send the
//! requests this gives and hand the answers back to it.
//!
//! The catalog's top holds four folders: the most voted stations, and
//! the genres, countries and languages, each a folder of its stations.
//! A folder holds its most voted stations, as many as the user set; the
//! player reads a folder whole, so the number is what each one costs.

use popamp_plugin_api::{Contents, Folder, Track, TrackMeta};
use serde::Deserialize;
use serde_json::Value;

/// The server: radio-browser's name for all of its mirrors.
pub const SERVER: &str = "https://all.api.radio-browser.info";

/// The start of every location of the catalog, its id and a colon.
pub const PREFIX: &str = "radio:";

/// Fewer stations than this make no genre: most tags are a city, a
/// frequency or a typo, given by a station or two.
const MIN_GENRE: u32 = 100;
const MIN_LANGUAGE: u32 = 20;

/// A folder of the catalog, by its id.
#[derive(Debug, Clone, PartialEq)]
pub enum Node {
    /// The top: the four folders below, asked for nothing.
    Top,
    /// The genres, countries or languages: a folder each.
    Index(Index),
    /// Stations, the most voted first.
    Stations(Filter),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Index {
    Genres,
    Countries,
    Languages,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Filter {
    /// All of them.
    Voted,
    Genre(String),
    /// By its ISO 3166-1 code.
    Country(String),
    Language(String),
}

impl Index {
    fn id(self) -> &'static str {
        match self {
            Index::Genres => "genre",
            Index::Countries => "country",
            Index::Languages => "language",
        }
    }
}

impl Node {
    pub fn parse(id: &str) -> Result<Node, String> {
        let index = [Index::Genres, Index::Countries, Index::Languages].into_iter().find(|i| i.id() == id);
        Ok(match (id, index, id.split_once('/')) {
            ("", ..) => Node::Top,
            ("voted", ..) => Node::Stations(Filter::Voted),
            (_, Some(index), _) => Node::Index(index),
            (_, _, Some(("genre", g))) if !g.is_empty() => Node::Stations(Filter::Genre(g.into())),
            (_, _, Some(("country", c))) if !c.is_empty() => Node::Stations(Filter::Country(c.into())),
            (_, _, Some(("language", l))) if !l.is_empty() => Node::Stations(Filter::Language(l.into())),
            _ => return Err(format!("no folder {id:?}")),
        })
    }

    /// What to ask the server for, with `stations` stations in a folder;
    /// none for the top.
    pub fn url(&self, stations: u32) -> Option<String> {
        let list = |what: &str, order: &str| format!("{SERVER}/json/{what}?order={order}&hidebroken=true");
        let of = |by: &str, value: &str| format!("{by}/{}", segment(value));
        let path = match self {
            Node::Top => return None,
            Node::Index(Index::Genres) => return Some(list("tags", "stationcount&reverse=true&limit=1000")),
            Node::Index(Index::Countries) => return Some(list("countries", "name")),
            Node::Index(Index::Languages) => return Some(list("languages", "name")),
            Node::Stations(Filter::Voted) => "search".to_string(),
            Node::Stations(Filter::Genre(g)) => of("bytagexact", g),
            Node::Stations(Filter::Country(c)) => of("bycountrycodeexact", c),
            Node::Stations(Filter::Language(l)) => of("bylanguageexact", l),
        };
        Some(format!("{SERVER}/json/stations/{path}?order=votes&reverse=true&hidebroken=true&limit={stations}"))
    }

    /// What the folder holds, from the server's `answer` to [`Node::url`].
    pub fn contents(&self, answer: &str) -> Result<Contents, String> {
        Ok(match self {
            Node::Top => top(),
            Node::Index(index) => Contents { folders: folders(*index, parse(answer)?), ..Contents::default() },
            Node::Stations(_) => {
                Contents { tracks: parse::<Station>(answer)?.into_iter().filter_map(Station::track).collect(), ..Contents::default() }
            }
        })
    }
}

fn top() -> Contents {
    let folder = |id: &str, title: &str| Folder { id: id.into(), title: title.into(), contents: None };
    Contents {
        folders: vec![
            folder("voted", "Most voted"),
            folder("genre", "Genres"),
            folder("country", "Countries"),
            folder("language", "Languages"),
        ],
        ..Contents::default()
    }
}

fn parse<T: for<'de> Deserialize<'de>>(answer: &str) -> Result<Vec<T>, String> {
    serde_json::from_str(answer).map_err(|e| format!("radio-browser.info answered what it does not say: {e}"))
}

/// A genre, a country or a language, as the server lists them.
#[derive(Deserialize, Default)]
#[serde(default)]
struct Named {
    name: String,
    iso_3166_1: String,
    stationcount: u32,
}

fn folders(index: Index, mut all: Vec<Named>) -> Vec<Folder> {
    let min = match index {
        Index::Genres => MIN_GENRE,
        Index::Languages => MIN_LANGUAGE,
        Index::Countries => 1,
    };
    all.retain(|n| n.stationcount >= min && !n.name.trim().is_empty() && (index != Index::Countries || !n.iso_3166_1.is_empty()));
    all.sort_by_cached_key(|n| n.name.to_lowercase());
    let folder = |n: Named| {
        let key = if index == Index::Countries { &n.iso_3166_1 } else { &n.name };
        Folder { id: format!("{}/{key}", index.id()), title: capitalized(n.name.trim()), contents: None }
    };
    all.into_iter().map(folder).collect()
}

fn capitalized(text: &str) -> String {
    let mut chars = text.chars();
    chars.next().map(|c| c.to_uppercase().chain(chars).collect()).unwrap_or_default()
}

/// A station, as the server gives it.
#[derive(Deserialize, Default)]
#[serde(default)]
struct Station {
    stationuuid: String,
    name: String,
    url_resolved: String,
    tags: String,
    country: String,
    language: String,
    codec: String,
    bitrate: u32,
    homepage: String,
    votes: u64,
    hls: u8,
}

impl Station {
    /// The station as a track; none for one whose id is not a station's.
    fn track(self) -> Option<Track> {
        if !is_id(&self.stationuuid) {
            return None;
        }
        let some = |s: String| Some(s.trim().to_string()).filter(|s| !s.is_empty());
        let hls = self.hls != 0 || self.url_resolved.to_lowercase().contains(".m3u8");
        let listed = |s: String| some(s.split(',').map(str::trim).filter(|t| !t.is_empty()).collect::<Vec<_>>().join(", "));
        let mut extra = serde_json::Map::new();
        for (key, value) in [("country", some(self.country)), ("language", listed(self.language)), ("homepage", some(self.homepage))] {
            if let Some(v) = value {
                extra.insert(key.into(), Value::String(v));
            }
        }
        extra.insert("popularity".into(), self.votes.into());
        let meta = TrackMeta {
            title: some(self.name),
            genre: listed(self.tags),
            codec: format(&self.codec, hls),
            bitrate_kbps: Some(self.bitrate).filter(|b| *b > 0),
            extra: extra.into_iter().collect(),
            ..TrackMeta::default()
        };
        Some(Track { location: format!("{PREFIX}{}", self.stationuuid), meta })
    }
}

/// The station's format as the column shows it: its codec, `HLS` after
/// it for a station that sends pieces; the directory's `UNKNOWN` is none.
fn format(codec: &str, hls: bool) -> Option<String> {
    let codec = Some(codec.trim()).filter(|c| !c.is_empty() && !c.eq_ignore_ascii_case("unknown"));
    match (codec, hls) {
        (Some(c), true) => Some(format!("{c} HLS")),
        (Some(c), false) => Some(c.to_string()),
        (None, true) => Some("HLS".into()),
        (None, false) => None,
    }
}

/// A station's id is a UUID: hex digits and dashes.
fn is_id(id: &str) -> bool {
    !id.is_empty() && id.chars().all(|c| c.is_ascii_hexdigit() || c == '-')
}

/// What to ask for the stream of station `location`. Asking so counts
/// the listen, as radio-browser asks of the programs that use it.
pub fn stream_url(location: &str) -> Result<String, String> {
    match location.strip_prefix(PREFIX) {
        Some(id) if is_id(id) => Ok(format!("{SERVER}/json/url/{id}")),
        _ => Err(format!("{location} is no station of radio-browser.info")),
    }
}

/// The stream, from the server's `answer` to [`stream_url`].
pub fn stream(answer: &str) -> Result<String, String> {
    #[derive(Deserialize)]
    struct Clicked {
        ok: bool,
        #[serde(default)]
        message: String,
        #[serde(default)]
        url: String,
    }
    let c: Clicked = serde_json::from_str(answer).map_err(|e| format!("radio-browser.info answered what it does not say: {e}"))?;
    match (c.ok, c.url.trim()) {
        (true, url) if url.starts_with("http://") || url.starts_with("https://") => Ok(url.to_string()),
        (true, _) => Err("the station gives no stream".into()),
        (false, _) => Err(format!("radio-browser.info: {}", c.message)),
    }
}

/// `text` as one part of a URL's path.
fn segment(text: &str) -> String {
    let mut out = String::new();
    for b in text.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => out.push(b as char),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const STATION: &str = r#"{"stationuuid":"b6fa9d93-97bf-48b0-8624-e8f84b817823","name":" Anon.FM ","url":"https://icecast.anon.fm/radio",
        "url_resolved":"https://icecast.anon.fm/radio","homepage":"https://anon.radio.fm/","favicon":"https://icecast.anon.fm/favicon.png",
        "tags":"anime,dnb,jazz","country":"The Russian Federation","countrycode":"RU","language":"english,russian","votes":303,
        "codec":"MP3","bitrate":192,"hls":0,"lastcheckok":1}"#;

    #[test]
    fn the_top_holds_four_folders_and_asks_nothing() {
        let top = Node::parse("").unwrap();
        assert_eq!(top.url(500), None);
        let ids: Vec<_> = top.contents("").unwrap().folders.into_iter().map(|f| (f.id, f.title)).collect();
        let want = [("voted", "Most voted"), ("genre", "Genres"), ("country", "Countries"), ("language", "Languages")];
        assert_eq!(ids, want.map(|(i, t)| (i.to_string(), t.to_string())));
    }

    #[test]
    fn each_folder_asks_for_its_most_voted_stations() {
        let url = |id: &str| Node::parse(id).unwrap().url(300).unwrap();
        let tail = "?order=votes&reverse=true&hidebroken=true&limit=300";
        assert_eq!(url("voted"), format!("{SERVER}/json/stations/search{tail}"));
        assert_eq!(url("genre/drum & bass"), format!("{SERVER}/json/stations/bytagexact/drum%20%26%20bass{tail}"));
        assert_eq!(url("country/DE"), format!("{SERVER}/json/stations/bycountrycodeexact/DE{tail}"));
        assert_eq!(url("language/français"), format!("{SERVER}/json/stations/bylanguageexact/fran%C3%A7ais{tail}"));
        assert_eq!(url("genre/a/b"), format!("{SERVER}/json/stations/bytagexact/a%2Fb{tail}"), "a slash is the genre's own");
    }

    #[test]
    fn a_folder_not_of_the_catalog_is_an_error() {
        for id in ["jazz", "genre/", "planet/mars"] {
            assert_eq!(Node::parse(id), Err(format!("no folder {id:?}")));
        }
    }

    #[test]
    fn genres_are_the_tags_of_many_stations_in_the_order_of_their_names() {
        let genres = Node::parse("genre").unwrap();
        assert!(genres.url(500).unwrap().starts_with(&format!("{SERVER}/json/tags?order=stationcount")));
        let answer = r#"[{"name":"pop","stationcount":5814},{"name":"Jazz","stationcount":900},{"name":"moscow","stationcount":99},{"name":" ","stationcount":500}]"#;
        let got: Vec<_> = genres.contents(answer).unwrap().folders.into_iter().map(|f| (f.id, f.title)).collect();
        assert_eq!(got, [("genre/Jazz".to_string(), "Jazz".to_string()), ("genre/pop".into(), "Pop".into())]);
    }

    #[test]
    fn countries_go_by_their_code_and_languages_need_twenty_stations() {
        let countries = r#"[{"name":"Germany","iso_3166_1":"DE","stationcount":6847},{"name":"Nowhere","iso_3166_1":"","stationcount":3}]"#;
        let got = Node::parse("country").unwrap().contents(countries).unwrap().folders;
        assert_eq!((got.len(), got[0].id.as_str(), got[0].title.as_str()), (1, "country/DE", "Germany"));
        let languages = r#"[{"name":"english","iso_639":"en","stationcount":18625},{"name":"klingon","stationcount":19}]"#;
        let got = Node::parse("language").unwrap().contents(languages).unwrap().folders;
        assert_eq!((got.len(), got[0].id.as_str(), got[0].title.as_str()), (1, "language/english", "English"));
    }

    #[test]
    fn a_station_is_a_track_with_the_columns_of_the_catalog() {
        let tracks = Node::parse("voted").unwrap().contents(&format!("[{STATION}]")).unwrap().tracks;
        let want: Track = serde_json::from_str(
            r#"{"location":"radio:b6fa9d93-97bf-48b0-8624-e8f84b817823","title":"Anon.FM","genre":"anime, dnb, jazz","codec":"MP3",
            "bitrate":192,"country":"The Russian Federation","language":"english, russian","homepage":"https://anon.radio.fm/","popularity":303}"#,
        )
        .unwrap();
        assert_eq!(tracks, [want]);
    }

    #[test]
    fn a_station_with_no_station_id_is_left_out_and_an_hls_one_kept() {
        let no_id = STATION.replace("b6fa9d93-97bf-48b0-8624-e8f84b817823", "../x");
        assert_eq!(Node::parse("voted").unwrap().contents(&format!("[{no_id}]")).unwrap().tracks, []);
        let hls = STATION.replace(r#""hls":0"#, r#""hls":1"#).replace("https://icecast.anon.fm/radio", "https://a.example/live.m3u8");
        let tracks = Node::parse("voted").unwrap().contents(&format!("[{hls}]")).unwrap().tracks;
        assert_eq!(tracks[0].meta.codec.as_deref(), Some("MP3 HLS"));
    }

    #[test]
    fn the_format_says_hls_and_not_unknown() {
        assert_eq!(format("UNKNOWN", true).as_deref(), Some("HLS"));
        assert_eq!(format("AAC", true).as_deref(), Some("AAC HLS"));
        assert_eq!(format("unknown", false), None);
        assert_eq!(format(" ", false), None);
        assert_eq!(format("MP3", false).as_deref(), Some("MP3"));
    }

    #[test]
    fn an_answer_that_is_no_list_is_an_error() {
        assert!(Node::parse("voted").unwrap().contents("<html>busy</html>").is_err());
    }

    #[test]
    fn a_station_plays_the_stream_the_server_names_for_it() {
        let ask = stream_url("radio:b6fa9d93-97bf-48b0-8624-e8f84b817823").unwrap();
        assert_eq!(ask, format!("{SERVER}/json/url/b6fa9d93-97bf-48b0-8624-e8f84b817823"));
        assert!(stream_url("radio:../json/x").is_err());
        assert!(stream_url("https://a.example/").is_err());
        let ok =
            r#"{"ok":true,"message":"retrieved station url","stationuuid":"b6","name":"Anon.FM","url":"https://icecast.anon.fm/radio"}"#;
        assert_eq!(stream(ok), Ok("https://icecast.anon.fm/radio".into()));
        assert_eq!(stream(r#"{"ok":false,"message":"station not found"}"#), Err("radio-browser.info: station not found".into()));
        assert_eq!(stream(r#"{"ok":true,"url":"file:///etc/passwd"}"#), Err("the station gives no stream".into()));
    }
}
