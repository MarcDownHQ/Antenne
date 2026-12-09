//! France Télévisions replays: programmes as series, their broadcasts as episodes, standalone videos as movies. Each
//! video plays through the k7 descriptor and hdfauth, like the lives.

use serde_json::{Value, json};

use crate::host::{BROWSER_UA, Http, Request, Storage, encode};
use crate::model::{Episode, Error, Movie, Series};

const API: &str = "https://api-mobile.yatta.francetv.fr/apps/";
const CHANNELS: &[(&str, &str)] =
    &[("france-2", "France 2"), ("france-3", "France 3"), ("france-4", "France 4"), ("france-5", "France 5"), ("franceinfo", "franceinfo")];
const LISTING_KEY: &str = "ftv:replays";
const LISTING_FOR: u32 = 6 * 3600;
const PARTIAL_FOR: u32 = 10 * 60;

/// Listed even when France TV's channel pages don't answer: `(path, name, channel)`.
pub const CURATED: &[(&str, &str, &str)] = &[
    ("france-2_journal-20h00", "Journal 20h00", "France 2"),
    ("france-2_journal-13h00", "Journal 13h00", "France 2"),
    ("france-2_telematin", "Télématin", "France 2"),
    ("france-2_envoye-special", "Envoyé spécial", "France 2"),
    ("france-2_complement-d-enquete", "Complément d'enquête", "France 2"),
    ("france-2_quelle-epoque", "Quelle époque !", "France 2"),
    ("france-3_grand-soir-3", "Grand Soir 3", "France 3"),
    ("france-5_c-dans-l-air", "C dans l'air", "France 5"),
    ("france-5_c-a-vous", "C à vous", "France 5"),
    ("france-5_c-ce-soir", "C ce soir", "France 5"),
];

/// The programmes and standalone videos to list: the curated programmes first, then what the channel pages show,
/// kept for six hours, or ten minutes when a channel page did not answer. Without any channel page, the curated
/// programmes alone.
pub fn listing(http: &impl Http, storage: &impl Storage) -> (Vec<Series>, Vec<Movie>) {
    let fetched = storage.get(LISTING_KEY).and_then(|kept| serde_json::from_str::<Vec<Value>>(&kept).ok()).unwrap_or_else(|| {
        let (fetched, complete) = fetch(http);
        if !fetched.is_empty() {
            let ttl = if complete { LISTING_FOR } else { PARTIAL_FOR };
            let _ = storage.set(LISTING_KEY, &Value::Array(fetched.clone()).to_string(), Some(ttl), true);
        }
        fetched
    });
    let mut series: Vec<Series> = CURATED
        .iter()
        .map(|(path, name, channel)| Series {
            id: (*path).into(),
            name: (*name).into(),
            group: Some((*channel).into()),
            poster: None,
            plot: None,
        })
        .collect();
    let mut movies: Vec<Movie> = Vec::new();
    for item in &fetched {
        let text = |name: &str| item[name].as_str().map(str::to_string);
        let (Some(id), Some(name)) = (text("id"), text("name")) else { continue };
        if item["kind"] == "movie" {
            if !movies.iter().any(|m| m.id == id) {
                movies.push(Movie {
                    stream: id.clone(),
                    id,
                    name,
                    group: text("group"),
                    poster: text("poster"),
                    plot: text("plot"),
                    duration: item["duration"].as_u64().and_then(|d| u32::try_from(d).ok()),
                    available_until: item["until"].as_i64(),
                });
            }
        } else if let Some(known) = series.iter_mut().find(|s| s.id == id) {
            known.poster = known.poster.take().or_else(|| text("poster"));
            known.plot = known.plot.take().or_else(|| text("plot"));
        } else {
            series.push(Series { id, name, group: text("group"), poster: text("poster"), plot: text("plot") });
        }
    }
    (series, movies)
}

/// The programmes and standalone videos of every channel page that answers, trimmed to what the catalog shows, and
/// whether every page answered.
fn fetch(http: &impl Http) -> (Vec<Value>, bool) {
    let mut found = Vec::new();
    let mut complete = true;
    for (channel, label) in CHANNELS {
        let Ok(page) = http.json(&request(&format!("{API}channels/{channel}?platform=apps"))) else {
            complete = false;
            continue;
        };
        for item in page["collections"].as_array().into_iter().flatten().flat_map(|c| c["items"].as_array().into_iter().flatten()) {
            let poster = image(item, "vignette_3x4");
            let plot = plain(item["description"].as_str());
            match item["type"].as_str() {
                Some("program") => {
                    if let (Some(path), Some(name)) = (item["program_path"].as_str(), item["label"].as_str()) {
                        found.push(json!({"kind": "series", "id": path, "name": name, "group": label, "poster": poster, "plot": plot}));
                    }
                }
                Some("unitaire") => {
                    if let (Some(si_id), Some(name)) = (item["si_id"].as_str(), item["title"].as_str()) {
                        found.push(json!({
                            "kind": "movie", "id": si_id, "name": name, "group": label, "poster": poster, "plot": plot,
                            "duration": item["duration"], "until": item["end_date"],
                        }));
                    }
                }
                _ => {}
            }
        }
    }
    (found, complete)
}

/// The full broadcasts of a programme, as France TV orders them; its extracts are left out.
pub fn episodes(http: &impl Http, path: &str) -> Result<Vec<Episode>, Error> {
    let page = http.json(&request(&format!("{API}program/{}?platform=apps", encode(path))))?;
    if page["label"].is_null() {
        return Err(Error::BadResponse(format!("France TV has no programme {path}")));
    }
    let mut episodes: Vec<Episode> = Vec::new();
    let videos = page["collections"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|c| c["type"] == "playlist_video")
        .flat_map(|c| c["items"].as_array().into_iter().flatten())
        .filter(|i| i["type"] == "integrale" || i["type"] == "unitaire");
    for item in videos {
        let (Some(si_id), Some(title)) = (item["si_id"].as_str(), item["title"].as_str().or_else(|| item["episode_title"].as_str())) else {
            continue;
        };
        if episodes.iter().any(|e| e.id == si_id) {
            continue;
        }
        episodes.push(Episode {
            id: si_id.into(),
            title: title.into(),
            season: item["season"].as_i64(),
            number: item["episode"].as_i64(),
            stream: si_id.into(),
            plot: plain(item["description"].as_str()),
            aired: item["broadcast_begin_date"].as_i64(),
            duration: item["duration"].as_u64().and_then(|d| u32::try_from(d).ok()),
            thumbnail: image(item, "vignette_16x9"),
            available_until: item["end_date"].as_i64(),
        });
    }
    Ok(episodes)
}

/// A France TV video id, the only thing `movie-url` and `episode-url` accept back.
pub fn is_video(id: &str) -> bool {
    !id.is_empty() && id.len() <= 64 && id.bytes().all(|b| b.is_ascii_hexdigit() || b == b'-')
}

fn request(url: &str) -> Request {
    Request::get(url).header("User-Agent", BROWSER_UA)
}

fn image(item: &Value, kind: &str) -> Option<String> {
    let urls = &item["images"].as_array()?.iter().find(|i| i["type"] == kind)?["urls"];
    urls["w:400"].as_str().or_else(|| urls.as_object()?.values().find_map(Value::as_str)).map(str::to_string)
}

/// The text of a description that may carry HTML paragraphs.
fn plain(html: Option<&str>) -> Option<String> {
    let mut text = String::new();
    let mut in_tag = false;
    for c in html?.chars() {
        match c {
            '<' => in_tag = true,
            '>' if in_tag => {
                in_tag = false;
                text.push(' ');
            }
            _ if !in_tag => text.push(c),
            _ => {}
        }
    }
    let text = text.replace("&nbsp;", " ").replace("&amp;", "&");
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    (!text.is_empty()).then_some(text)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{FakeHttp, FakeStorage, fixture};

    fn channel(c: &str) -> String {
        format!("{API}channels/{c}?platform=apps")
    }

    fn program(p: &str) -> String {
        format!("{API}program/{p}?platform=apps")
    }

    fn only_france_2() -> FakeHttp {
        CHANNELS.iter().fold(FakeHttp::new(), |http, (c, _)| {
            if *c == "france-2" { http.on(&channel(c), 200, &fixture("ftv-channel-france-2.json")) } else { http.on(&channel(c), 503, "") }
        })
    }

    #[test]
    fn lists_the_curated_programmes_then_the_channel_pages() {
        let storage = FakeStorage::new();
        let (series, movies) = listing(&only_france_2(), &storage);
        assert_eq!(series[0].id, "france-2_journal-20h00");
        assert_eq!(series[0].group.as_deref(), Some("France 2"));
        let astrid = series.iter().find(|s| s.id == "france-2_astrid-et-raphaelle").unwrap();
        assert_eq!(astrid.name, "Astrid et Raphaëlle");
        assert!(astrid.poster.as_deref().unwrap().starts_with("https://medias.france.tv/"));
        assert!(astrid.plot.as_deref().unwrap().starts_with("Survivalisme"));
        assert_eq!(series.len(), CURATED.len() + 6);
        assert_eq!(movies.len(), 1);
        assert_eq!(movies[0].name, "Harceleurs");
        assert_eq!(movies[0].stream, "08e3db78-74c3-4b24-b99c-aef89a91c7d7");
        assert_eq!(movies[0].duration, Some(5378));
        assert!(movies[0].plot.as_deref().unwrap().starts_with("Camille est professeure"));
        let (_, ttl, persist) = storage.value(LISTING_KEY).unwrap();
        assert_eq!((ttl, persist), (Some(PARTIAL_FOR), true));
    }

    #[test]
    fn a_complete_listing_is_kept_six_hours() {
        let storage = FakeStorage::new();
        let http = CHANNELS.iter().fold(FakeHttp::new(), |http, (c, _)| http.on(&channel(c), 200, &fixture("ftv-channel-france-2.json")));
        listing(&http, &storage);
        let (_, ttl, _) = storage.value(LISTING_KEY).unwrap();
        assert_eq!(ttl, Some(LISTING_FOR));
    }

    #[test]
    fn a_kept_listing_needs_no_call() {
        let storage = FakeStorage::new();
        listing(&only_france_2(), &storage);
        let (series, movies) = listing(&FakeHttp::new(), &storage);
        assert_eq!((series.len(), movies.len()), (CURATED.len() + 6, 1));
    }

    #[test]
    fn a_curated_programme_takes_the_poster_of_its_page_entry() {
        let kept = json!([
            {"kind": "series", "id": "france-2_journal-20h00", "name": "Journal 20h00", "poster": "https://p.test/jt.jpg", "plot": "Le JT"},
            {"kind": "movie", "id": "a1", "name": "Film"},
            {"kind": "movie", "id": "a1", "name": "Film again"},
            {"kind": "series", "name": "No path"},
        ]);
        let storage = FakeStorage::new().with(LISTING_KEY, &kept.to_string());
        let (series, movies) = listing(&FakeHttp::new(), &storage);
        assert_eq!(series.len(), CURATED.len());
        assert_eq!(series[0].poster.as_deref(), Some("https://p.test/jt.jpg"));
        assert_eq!(series[0].plot.as_deref(), Some("Le JT"));
        assert_eq!(movies.len(), 1);
    }

    #[test]
    fn without_any_channel_page_only_the_curated_programmes_and_nothing_kept() {
        let storage = FakeStorage::new();
        let (series, movies) = listing(&FakeHttp::new(), &storage);
        assert_eq!((series.len(), movies.len()), (CURATED.len(), 0));
        assert!(storage.value(LISTING_KEY).is_none());
    }

    #[test]
    fn a_dated_programme_lists_its_broadcasts_without_the_extracts() {
        let http = FakeHttp::new().on(&program("france-2_journal-20h00"), 200, &fixture("ftv-program-journal-20h00.json"));
        let episodes = episodes(&http, "france-2_journal-20h00").unwrap();
        assert_eq!(episodes.len(), 2);
        let e = &episodes[0];
        assert_eq!(e.stream, e.id);
        assert!(e.title.starts_with("Édition du"));
        assert_eq!((e.season, e.number), (None, None));
        assert!(e.aired.unwrap() > 1_790_000_000);
        assert!(e.available_until.unwrap() > e.aired.unwrap());
        assert_eq!(e.duration, Some(2297));
        assert!(e.thumbnail.as_deref().unwrap().starts_with("https://medias.france.tv/"));
        assert_eq!(http.sent()[0].headers, vec![("User-Agent".to_string(), BROWSER_UA.to_string())]);
    }

    #[test]
    fn a_series_lists_its_seasons_and_numbers() {
        let path = "france-2_astrid-et-raphaelle";
        let http = FakeHttp::new().on(&program(path), 200, &fixture("ftv-program-astrid-et-raphaelle.json"));
        let episodes = episodes(&http, path).unwrap();
        assert_eq!(episodes.len(), 4);
        assert_eq!((episodes[0].title.as_str(), episodes[0].season, episodes[0].number), ("Kitsune", Some(7), Some(1)));
        assert_eq!((episodes[2].season, episodes[2].number), (Some(1), Some(0)));
    }

    #[test]
    fn broadcasts_listed_twice_or_without_an_id_are_kept_once_or_left_out() {
        let item = |si_id: Value| json!({"type": "integrale", "si_id": si_id, "episode_title": "Édition"});
        let page = json!({"label": "JT", "collections": [
            {"type": "playlist_video", "items": [item(json!("a1")), item(json!("a1")), item(Value::Null), {"type": "extrait", "si_id": "c3", "title": "Extrait"}]},
            {"type": "playlist_to_discover", "items": [item(json!("b2"))]},
        ]});
        let http = FakeHttp::new().on(&program("jt"), 200, &page.to_string());
        let episodes = episodes(&http, "jt").unwrap();
        assert_eq!(episodes.iter().map(|e| e.title.as_str()).collect::<Vec<_>>(), ["Édition"]);
        assert_eq!(episodes[0].thumbnail, None);
    }

    #[test]
    fn episodes_typed_as_standalone_videos_are_listed_too() {
        let video =
            |kind: &str, si_id: &str, number: i64| json!({"type": kind, "si_id": si_id, "title": si_id, "season": 1, "episode": number});
        let page = json!({"label": "Donjons et chatons", "collections": [
            {"type": "playlist_video", "items": [video("integrale", "e1", 1), video("unitaire", "e2", 2)]},
        ]});
        let http = FakeHttp::new().on(&program("kids"), 200, &page.to_string());
        let episodes = episodes(&http, "kids").unwrap();
        assert_eq!(episodes.iter().map(|e| (e.id.as_str(), e.number)).collect::<Vec<_>>(), [("e1", Some(1)), ("e2", Some(2))]);
    }

    #[test]
    fn an_unknown_programme_is_an_error() {
        let http = FakeHttp::new().on(&program("france-2_nothing"), 200, r#"{"label":null,"collections":[]}"#);
        assert!(matches!(episodes(&http, "france-2_nothing"), Err(Error::BadResponse(m)) if m.contains("no programme")));
        let down = FakeHttp::new().on(&program("x"), 500, "");
        assert_eq!(episodes(&down, "x"), Err(Error::Http(500)));
    }

    #[test]
    fn only_video_ids_come_back() {
        assert!(is_video("08e3db78-74c3-4b24-b99c-aef89a91c7d7"));
        assert!(!is_video(""));
        assert!(!is_video("../channels/france-2"));
        assert!(!is_video(&"a".repeat(65)));
    }

    #[test]
    fn descriptions_lose_their_markup() {
        assert_eq!(plain(Some("<p>Un &amp; deux</p><p>trois&nbsp;!</p>")).as_deref(), Some("Un & deux trois !"));
        assert_eq!(plain(Some("<p> </p>")), None);
        assert_eq!(plain(None), None);
    }

    #[test]
    fn an_image_falls_back_to_any_width() {
        let item = json!({"images": [{"type": "vignette_16x9", "urls": {"w:1024": "https://p.test/big.jpg"}}]});
        assert_eq!(image(&item, "vignette_16x9").as_deref(), Some("https://p.test/big.jpg"));
        assert_eq!(image(&item, "carre"), None);
    }
}
