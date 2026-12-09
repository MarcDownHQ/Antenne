//! France Télévisions replays: programmes as series, their broadcasts as episodes, standalone videos as movies. Each
//! video plays through the k7 descriptor and hdfauth, like the lives.

use serde_json::{Value, json};

use crate::host::{BROWSER_UA, Http, Request, Storage, encode};
use crate::model::{Episode, Error, Movie, Series};

const API: &str = "https://api-mobile.yatta.francetv.fr/apps/";
/// The pages the listing reads, `(path, group)`: every channel, partner and category france.tv has. The group names
/// a page's items whose own channel or programme path names no brand of this list.
const PAGES: &[(&str, &str)] = &[
    ("france-2", "France 2"),
    ("france-3", "France 3"),
    ("france-4", "France 4"),
    ("france-5", "France 5"),
    ("franceinfo", "franceinfo"),
    ("la1ere", "La 1ère"),
    ("la1ere_guadeloupe", "Guadeloupe La 1ère"),
    ("la1ere_guyane", "Guyane La 1ère"),
    ("la1ere_martinique", "Martinique La 1ère"),
    ("la1ere_mayotte", "Mayotte La 1ère"),
    ("la1ere_nouvelle-caledonie", "Nouvelle-Calédonie La 1ère"),
    ("la1ere_polynesie", "Polynésie La 1ère"),
    ("la1ere_reunion", "Réunion La 1ère"),
    ("la1ere_saint-pierre-et-miquelon", "Saint-Pierre et Miquelon La 1ère"),
    ("la1ere_wallis-et-futuna", "Wallis et Futuna La 1ère"),
    ("lcp", "LCP"),
    ("public-senat", "Public Sénat"),
    ("tv5-monde", "TV5Monde"),
    ("france-24", "France 24"),
    ("ina", "INA"),
    ("radio-france", "Radio France"),
    ("slash", "france.tv slash"),
    ("enfants", "Okoo"),
    ("spectacles-et-culture", "Culturebox"),
    ("sport", "France TV Sport"),
    ("series-et-fictions", "france.tv"),
    ("documentaires", "france.tv"),
    ("films", "france.tv"),
    ("jeux-et-divertissements", "france.tv"),
    ("info", "france.tv"),
    ("societe", "france.tv"),
    ("mieux", "france.tv"),
];
/// Brands france.tv hosts that another source lists already, with the same programmes.
const LISTED_ELSEWHERE: &[&str] = &["arte"];
const LISTING_KEY: &str = "ftv:replays:";
const LISTING_FOR: u32 = 6 * 3600;
const FAILED_FOR: u32 = 10 * 60;
const MAX_FAILURES: usize = 3;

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

/// The programmes and standalone videos to list: the curated programmes first, then what every page shows. Each
/// page's trimmed listing is kept six hours on its own; an empty page, or one that does not answer, is kept empty
/// ten minutes, and after three pages in a row that do not answer the pages not kept are left out until the next
/// call.
pub fn listing(http: &impl Http, storage: &impl Storage) -> (Vec<Series>, Vec<Movie>) {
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
    let mut failures = 0;
    for (page, group) in PAGES {
        let (items, failed) = page_listing(http, storage, page, group, failures < MAX_FAILURES);
        match failed {
            Some(true) => failures += 1,
            Some(false) => failures = 0,
            None => {}
        }
        for item in &items {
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
    }
    (series, movies)
}

/// One page's trimmed listing, kept or, when `ask`, fetched; whether the page failed when it was asked.
fn page_listing(http: &impl Http, storage: &impl Storage, page: &str, group: &str, ask: bool) -> (Vec<Value>, Option<bool>) {
    let key = format!("{LISTING_KEY}{page}");
    if let Some(kept) = storage.get(&key).and_then(|kept| serde_json::from_str::<Vec<Value>>(&kept).ok()) {
        return (kept, None);
    }
    if !ask {
        return (Vec::new(), None);
    }
    let fetched = fetch(http, page, group);
    let ttl = if fetched.as_ref().is_ok_and(|f| !f.is_empty()) { LISTING_FOR } else { FAILED_FOR };
    let items = fetched.as_ref().cloned().unwrap_or_default();
    let _ = storage.set(&key, &Value::Array(items.clone()).to_string(), Some(ttl), true);
    (items, Some(fetched.is_err()))
}

/// The programmes and standalone videos a page shows, trimmed to what the catalog needs.
fn fetch(http: &impl Http, page: &str, group: &str) -> Result<Vec<Value>, Error> {
    let answer = http.json(&request(&format!("{API}channels/{page}?platform=apps")))?;
    let mut found = Vec::new();
    for item in answer["collections"].as_array().into_iter().flatten().flat_map(|c| c["items"].as_array().into_iter().flatten()) {
        let poster = image(item, "vignette_3x4");
        let plot = plain(item["description"].as_str());
        let channel = item["channel"].as_str().or_else(|| item["channel"]["channel_path"].as_str());
        match item["type"].as_str() {
            Some("program") => {
                let (Some(path), Some(name)) = (item["program_path"].as_str(), item["label"].as_str()) else { continue };
                let Some(group) = group_of(channel.unwrap_or(path), group) else { continue };
                found.push(json!({"kind": "series", "id": path, "name": name, "group": group, "poster": poster, "plot": plot}));
            }
            Some("unitaire") => {
                let (Some(si_id), Some(name)) = (item["si_id"].as_str(), item["title"].as_str()) else { continue };
                let Some(group) = group_of(channel.or_else(|| item["partner"]["partner_path"].as_str()).unwrap_or(""), group) else {
                    continue;
                };
                found.push(json!({
                    "kind": "movie", "id": si_id, "name": name, "group": group, "poster": poster, "plot": plot,
                    "duration": item["duration"], "until": item["end_date"],
                }));
            }
            _ => {}
        }
    }
    Ok(found)
}

/// The group of an item from its channel, partner or programme path (`la1ere/guadeloupe`, `tv5-monde`,
/// `france-3_tom-et-lola`): the page of its brand, or of the brand's parent, else the page's own group. `None` for
/// a brand listed elsewhere.
fn group_of(brand: &str, page_group: &str) -> Option<String> {
    let brand = brand.replace('/', "_");
    let mut parts = brand.split('_');
    let first = parts.next().unwrap_or_default();
    if LISTED_ELSEWHERE.contains(&first) {
        return None;
    }
    let second = parts.next().map(|s| format!("{first}_{s}"));
    let named = |path: &str| PAGES.iter().find(|(p, _)| *p == path).map(|(_, g)| *g);
    Some(second.as_deref().and_then(named).or_else(|| named(first)).unwrap_or(page_group).to_string())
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

    fn page(p: &str) -> String {
        format!("{API}channels/{p}?platform=apps")
    }

    fn program(p: &str) -> String {
        format!("{API}program/{p}?platform=apps")
    }

    fn some_pages() -> FakeHttp {
        FakeHttp::new()
            .on(&page("france-2"), 200, &fixture("ftv-channel-france-2.json"))
            .on(&page("la1ere_guadeloupe"), 200, &fixture("ftv-channel-la1ere-guadeloupe.json"))
            .on(&page("tv5-monde"), 200, &fixture("ftv-channel-tv5-monde.json"))
            .on(&page("films"), 200, &fixture("ftv-channel-films.json"))
            .on(&format!("{API}channels/*"), 200, r#"{"collections":[]}"#)
    }

    fn kept(storage: &FakeStorage, page: &str) -> Option<(Option<u32>, bool)> {
        storage.value(&format!("{LISTING_KEY}{page}")).map(|(_, ttl, persist)| (ttl, persist))
    }

    #[test]
    fn lists_the_curated_programmes_then_the_pages() {
        let storage = FakeStorage::new();
        let (series, movies) = listing(&some_pages(), &storage);
        assert_eq!(series[0].id, "france-2_journal-20h00");
        assert_eq!(series[0].group.as_deref(), Some("France 2"));
        let astrid = series.iter().find(|s| s.id == "france-2_astrid-et-raphaelle").unwrap();
        assert_eq!(astrid.name, "Astrid et Raphaëlle");
        assert!(astrid.poster.as_deref().unwrap().starts_with("https://medias.france.tv/"));
        assert!(astrid.plot.as_deref().unwrap().starts_with("Survivalisme"));
        assert_eq!(series.len(), CURATED.len() + 6 + 2 + 3);
        let harceleurs = movies.iter().find(|m| m.name == "Harceleurs").unwrap();
        assert_eq!(harceleurs.stream, "08e3db78-74c3-4b24-b99c-aef89a91c7d7");
        assert_eq!(harceleurs.duration, Some(5378));
        assert!(harceleurs.plot.as_deref().unwrap().starts_with("Camille est professeure"));
        assert_eq!(movies.len(), 1 + 1 + 2 + 2);
        assert_eq!(kept(&storage, "france-2"), Some((Some(LISTING_FOR), true)));
        assert_eq!(kept(&storage, "france-3"), Some((Some(FAILED_FOR), true)));
    }

    #[test]
    fn items_are_grouped_by_their_brand() {
        let (series, movies) = listing(&some_pages(), &FakeStorage::new());
        let group = |id: &str| series.iter().find(|s| s.id == id).and_then(|s| s.group.clone());
        assert_eq!(group("la1ere_guadeloupe_guadeloupe-soir-19h30").as_deref(), Some("Guadeloupe La 1ère"));
        assert_eq!(group("tv5-monde_en-haute-mer").as_deref(), Some("TV5Monde"));
        let movie = |name: &str| movies.iter().find(|m| m.name == name).and_then(|m| m.group.clone());
        assert_eq!(movie("Bootlegger").as_deref(), Some("TV5Monde"));
        assert_eq!(movie("Le Daim").as_deref(), Some("france.tv"));
        assert_eq!(movie("Le grand départ de la Route du Rhum 2026").as_deref(), Some("Guadeloupe La 1ère"));
    }

    #[test]
    fn arte_is_left_to_the_arte_source() {
        let (series, movies) = listing(&some_pages(), &FakeStorage::new());
        assert!(!series.iter().any(|s| s.id.starts_with("arte_")));
        assert!(!movies.iter().any(|m| m.name == "Slumdog Millionaire"));
    }

    #[test]
    fn a_numbered_video_is_a_movie_and_a_brand_comes_from_the_channel_first() {
        let answer = json!({"collections": [{"items": [
            {"type": "unitaire", "si_id": "e1", "title": "S1 E2", "episode": 2},
            {"type": "unitaire", "si_id": "u1", "title": "Concert", "channel": {"channel_path": "france-4"}},
            {"type": "unitaire", "si_id": "u2", "title": "Sans titre"},
            {"type": "program", "program_path": "jeux-et-divertissements_fort-boyard", "label": "Fort Boyard", "channel": "france-2"},
            {"type": "program", "program_path": "france-3_grand-est_jt", "label": "JT", "channel": "france-3/grand-est"},
            {"type": "program", "label": "No path"},
            {"type": "integrale", "si_id": "i1", "title": "Broadcast"},
        ]}]});
        let http = FakeHttp::new().on(&page("sport"), 200, &answer.to_string());
        let found = fetch(&http, "sport", "France TV Sport").unwrap();
        let summary: Vec<(&str, &str)> = found.iter().map(|i| (i["id"].as_str().unwrap(), i["group"].as_str().unwrap())).collect();
        assert_eq!(
            summary,
            [
                ("e1", "France TV Sport"),
                ("u1", "France 4"),
                ("u2", "France TV Sport"),
                ("jeux-et-divertissements_fort-boyard", "France 2"),
                ("france-3_grand-est_jt", "France 3")
            ]
        );
    }

    #[test]
    fn a_kept_listing_needs_no_call() {
        let storage = FakeStorage::new();
        let first = listing(&some_pages(), &storage);
        let again = listing(&FakeHttp::new(), &storage);
        assert_eq!((again.0.len(), again.1.len()), (first.0.len(), first.1.len()));
    }

    #[test]
    fn a_curated_programme_takes_the_poster_of_its_page_entry() {
        let kept = json!([
            {"kind": "series", "id": "france-2_journal-20h00", "name": "Journal 20h00", "poster": "https://p.test/jt.jpg", "plot": "Le JT"},
            {"kind": "movie", "id": "a1", "name": "Film"},
            {"kind": "movie", "id": "a1", "name": "Film again"},
            {"kind": "series", "name": "No path"},
        ]);
        let storage = FakeStorage::new().with(&format!("{LISTING_KEY}france-2"), &kept.to_string());
        let (series, movies) = listing(&FakeHttp::new(), &storage);
        assert_eq!(series.len(), CURATED.len());
        assert_eq!(series[0].poster.as_deref(), Some("https://p.test/jt.jpg"));
        assert_eq!(series[0].plot.as_deref(), Some("Le JT"));
        assert_eq!(movies.len(), 1);
    }

    #[test]
    fn without_any_page_only_the_curated_programmes_and_three_failures_stop_the_asking() {
        let storage = FakeStorage::new();
        let empty = FakeHttp::new().on(&page(PAGES[0].0), 200, r#"{"item":{},"collections":[]}"#);
        let (series, movies) = listing(&empty, &storage);
        assert_eq!((series.len(), movies.len()), (CURATED.len(), 0));
        assert_eq!(empty.urls().len(), 1 + MAX_FAILURES);
        assert!(PAGES[..=MAX_FAILURES].iter().all(|(p, _)| kept(&storage, p) == Some((Some(FAILED_FOR), true))));
        assert!(PAGES[MAX_FAILURES + 1..].iter().all(|(p, _)| kept(&storage, p).is_none()));
        let next = listing(&FakeHttp::new(), &storage);
        assert_eq!(next.0.len(), CURATED.len());
    }

    #[test]
    fn a_page_answering_after_failures_starts_the_count_again() {
        let storage = FakeStorage::new();
        let http = FakeHttp::new().on(&page(PAGES[2].0), 200, &fixture("ftv-channel-france-2.json"));
        listing(&http, &storage);
        assert_eq!(http.urls().len(), 2 * MAX_FAILURES);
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
