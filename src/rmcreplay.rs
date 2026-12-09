//! RMC BFM Play replays: the programmes of each channel's "Tous les programmes" as series, its single films and
//! documentaries as movies. Browsing needs no account; every video plays as the lives do, Widevine behind the
//! viewer's sign-in.

use serde_json::{Value, json};

use crate::catchup::parse_date;
use crate::host::{Http, Request, Storage, encode};
use crate::model::{Episode, Error, Movie, Playback, Series};
use crate::rmc;

const BFF: &str = "https://bff.rmcplus.fr/v1";
/// Each channel's page id and the group its programmes are listed under.
const CHANNELS: &[(&str, &str)] = &[
    ("rmc-story", "RMC Story"),
    ("rmc-decouverte", "RMC Découverte"),
    ("rmc-life", "RMC Life"),
    ("bfmtv", "BFMTV"),
    ("bfm-business", "BFM Business"),
    ("tech-co", "Tech & Co"),
    ("rmc-radio", "RMC Radio"),
    ("brut", "Brut"),
];
const ALL: &str = "Tous les programmes";
/// The most a rail gives per page; a larger page is a 404.
const PAGE_SIZE: usize = 200;
const MAX_PAGES: usize = 3;
const MAX_RAILS: usize = 20;
const PREFIX: &str = "rmc:";
const LISTING_KEY: &str = "rmc:listing";
const LISTING_FOR: u32 = 6 * 3600;
const PARTIAL_FOR: u32 = 10 * 60;

/// The series and movies of every channel, kept six hours, or ten minutes when a page did not answer. Nothing when no
/// page answers: RMC BFM Play's replays then stay out of the catalog.
pub fn listing(http: &impl Http, storage: &impl Storage) -> (Vec<Series>, Vec<Movie>) {
    let fetched = storage.get(LISTING_KEY).and_then(|kept| serde_json::from_str::<Vec<Value>>(&kept).ok()).unwrap_or_else(|| {
        let (fetched, complete) = fetch(http);
        if !fetched.is_empty() {
            let ttl = if complete { LISTING_FOR } else { PARTIAL_FOR };
            let _ = storage.set(LISTING_KEY, &Value::Array(fetched.clone()).to_string(), Some(ttl), true);
        }
        fetched
    });
    let mut series: Vec<Series> = Vec::new();
    let mut movies: Vec<Movie> = Vec::new();
    for item in &fetched {
        let text = |name: &str| item[name].as_str().map(str::to_string);
        let (Some(id), Some(name)) = (text("id"), text("name")) else { continue };
        let id = format!("{PREFIX}{id}");
        if item["kind"] == "movie" {
            let duration = item["duration"].as_u64().and_then(|d| u32::try_from(d).ok());
            let (poster, plot, group) = (text("poster"), text("plot"), text("group"));
            movies.push(Movie { stream: id.clone(), id, name, group, poster, plot, duration, available_until: None });
        } else {
            series.push(Series { id, name, group: text("group"), poster: text("poster"), plot: text("plot") });
        }
    }
    (series, movies)
}

/// Every programme of the channels' "Tous les programmes", once each, trimmed to what the catalog shows, and whether
/// every page answered. A programme with a length is a single video, played by its own id; the others are pages
/// whose rails list their videos.
fn fetch(http: &impl Http) -> (Vec<Value>, bool) {
    let mut found: Vec<Value> = Vec::new();
    let mut complete = true;
    for (channel, group) in CHANNELS {
        let Ok(page) = http.json(&page("default", channel)) else {
            complete = false;
            continue;
        };
        let rail = page["sections"].as_array().into_iter().flatten().find(|s| s["titre"] == ALL);
        let Some(rail) = rail else {
            complete = false;
            continue;
        };
        let (items, whole) = rail_items(http, rail);
        complete &= whole;
        for item in items {
            let Some((kind, target)) = link(&item) else { continue };
            let movie = kind == "fip" && item["etiquette"]["duree"].is_string();
            let id = if movie { target.clone() } else { format!("{kind}:{target}") };
            if found.iter().any(|f| f["id"] == id.as_str()) {
                continue;
            }
            found.push(json!({
                "kind": if movie { "movie" } else { "series" }, "id": id, "group": group,
                "name": item["background_image"]["alt"], "poster": item["background_image"]["url"],
                "plot": item["description"], "duration": duration(&item["etiquette"]["duree"]),
            }));
        }
    }
    (found, complete)
}

/// The videos of a programme, in the order its episode rails give them, once each; by season and number when every
/// one has them.
pub fn episodes(http: &impl Http, series: &str) -> Result<Vec<Episode>, Error> {
    let not_ours = || Error::BadResponse(format!("not an RMC BFM Play programme: {series}"));
    let (kind, target) = series.strip_prefix(PREFIX).and_then(|s| s.split_once(':')).ok_or_else(not_ours)?;
    if !matches!(kind, "fip" | "default") || !is_id(target) {
        return Err(not_ours());
    }
    let page = http.json(&page(kind, target))?;
    let rails = page["sections"].as_array().into_iter().flatten().filter(|s| s["type_tuile"] == "episode").take(MAX_RAILS);
    let mut episodes: Vec<Episode> = Vec::new();
    for rail in rails {
        for item in rail_items(http, rail).0 {
            let Some(id) = item["id"].as_str().filter(|id| is_id(id)) else { continue };
            if episodes.iter().any(|e| e.id == id) {
                continue;
            }
            episodes.push(episode(id, &item));
        }
    }
    if episodes.is_empty() {
        return Err(Error::BadResponse(format!("RMC BFM Play has no video of {series}")));
    }
    if episodes.iter().all(|e| e.season.is_some() && e.number.is_some()) {
        episodes.sort_by_key(|e| (e.season, e.number));
    }
    Ok(episodes)
}

fn episode(id: &str, item: &Value) -> Episode {
    let about = if item["immersif"].is_object() { &item["immersif"] } else { item };
    let field = |name: &str| if about[name].is_null() { &item[name] } else { &about[name] };
    let (season, number) = item["etiquette"]["saison_episode"].as_str().and_then(season_episode).unzip();
    let until = field("info_publication");
    Episode {
        id: id.into(),
        title: field("titre").as_str().or_else(|| item["background_image"]["alt"].as_str()).unwrap_or(id).trim().into(),
        season,
        number,
        stream: format!("{PREFIX}{id}"),
        plot: field("description").as_str().map(|p| p.trim().to_string()),
        aired: date(&field("info_diffusion")["date"]),
        duration: duration(&item["etiquette"]["duree"]),
        thumbnail: item["background_image"]["url"].as_str().map(str::to_string),
        available_until: until["texte"].as_str().filter(|t| t.contains("jusqu")).and(date(&until["date"])),
    }
}

/// The items of a rail. A rail that gives fewer than its total is read again from its own address, a page at a time.
/// `false` when a page of it did not answer.
fn rail_items(http: &impl Http, rail: &Value) -> (Vec<Value>, bool) {
    let given: Vec<Value> = rail["items"].as_array().cloned().unwrap_or_default();
    let mut total = rail["total_items"].as_u64().and_then(|t| usize::try_from(t).ok()).unwrap_or(0);
    let Some(endpoint) = rail["endpoint"].as_str().filter(|e| e.starts_with("/composant/contenu/")) else {
        return (given, true);
    };
    if given.len() >= total {
        return (given, true);
    }
    let mut items: Vec<Value> = Vec::new();
    for number in 1..=MAX_PAGES {
        let url = format!("{BFF}{endpoint}&page_size={PAGE_SIZE}&page_number={number}&model={}", rmc::MODEL);
        let page = match http.json(&request(&url)) {
            Ok(page) => page,
            Err(Error::Http(404)) if number > 1 => break,
            Err(_) => return (if items.is_empty() { given } else { items }, false),
        };
        total = page["total_items"].as_u64().and_then(|t| usize::try_from(t).ok()).unwrap_or(total);
        let more = page["items"].as_array().map(Vec::as_slice).unwrap_or_default();
        items.extend(more.iter().cloned());
        if more.is_empty() || items.len() >= total {
            break;
        }
    }
    (items, true)
}

/// Whether a movie or episode `stream` is an RMC BFM Play video.
pub fn owns(stream: &str) -> bool {
    stream.starts_with(PREFIX)
}

/// A video, as the lives are played: Widevine HLS once the viewer has signed in, the sign-in prompt until then.
pub fn resolve(http: &impl Http, storage: &impl Storage, stream: &str, now: u64) -> Result<Playback, Error> {
    let id = stream
        .strip_prefix(PREFIX)
        .filter(|id| is_id(id))
        .ok_or_else(|| Error::BadResponse(format!("not an RMC BFM Play video: {stream}")))?;
    rmc::resolve(http, storage, id, now)
}

/// The page type and id a tile links to: `/page?page_type=fip&page_id=1010223267527`.
fn link(item: &Value) -> Option<(String, String)> {
    let endpoint = item["call_to_actions"][0]["endpoint"].as_str()?;
    let query = endpoint.strip_prefix("/page?")?;
    let param = |name: &str| query.split('&').find_map(|p| p.strip_prefix(name)?.strip_prefix('=')).map(str::to_string);
    let (kind, id) = (param("page_type")?, param("page_id")?);
    (matches!(kind.as_str(), "fip" | "default") && is_id(&id)).then_some((kind, id))
}

fn page(kind: &str, id: &str) -> Request {
    request(&format!("{BFF}/page?page_type={kind}&page_id={}&model={}", encode(id), rmc::MODEL))
}

fn request(url: &str) -> Request {
    Request::get(url).header("Accept", "application/json")
}

/// A page or video id: `1010223267527`, `EE0014`, `fip-edito-affaire-suivante`.
fn is_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 64 && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

/// `S7 E8` as season 7, episode 8.
fn season_episode(text: &str) -> Option<(i64, i64)> {
    let (season, episode) = text.trim().split_once(' ')?;
    Some((season.strip_prefix('S')?.parse().ok()?, episode.trim().strip_prefix('E')?.parse().ok()?))
}

/// `1h14m`, `51m` or `45s` in seconds.
fn duration(value: &Value) -> Option<u32> {
    let mut seconds: u32 = 0;
    let mut number: u32 = 0;
    for c in value.as_str()?.chars() {
        match c {
            '0'..='9' => number = number.saturating_mul(10).saturating_add(c.to_digit(10)?),
            'h' => (seconds, number) = (seconds.saturating_add(number.saturating_mul(3600)), 0),
            'm' => (seconds, number) = (seconds.saturating_add(number.saturating_mul(60)), 0),
            's' => (seconds, number) = (seconds.saturating_add(number), 0),
            _ => return None,
        }
    }
    (seconds > 0 && number == 0).then_some(seconds)
}

fn date(value: &Value) -> Option<i64> {
    #[allow(clippy::cast_possible_truncation, reason = "whole Unix seconds")]
    value.as_str().and_then(parse_date).map(|d| d as i64)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rmc::tests::signed_in;
    use crate::testing::{FakeHttp, FakeStorage, fixture};

    const PROGRAMMES: &str = "https://bff.rmcplus.fr/v1/composant/contenu/carrou-hybrid-tous-les-replays-rmc-story-1?source=cms&type=rail&page_id=rmc-story&page_size=200&page_number=";
    const COLD_CASE: &str = "https://bff.rmcplus.fr/v1/composant/contenu/hybrid-carrou-fip-edito-affaire-suivante-cold-case?source=cms&type=rail&page_id=fip-edito-affaire-suivante&page_size=200&page_number=1&model=androidtv-ott";

    fn channel(id: &str) -> String {
        format!("{BFF}/page?page_type=default&page_id={id}&model=androidtv-ott")
    }

    fn fip(id: &str) -> String {
        format!("{BFF}/page?page_type=fip&page_id={id}&model=androidtv-ott")
    }

    fn story() -> FakeHttp {
        FakeHttp::new()
            .on(&channel("rmc-story"), 200, &fixture("rmc-replay-channel-rmc-story.json"))
            .on(&format!("{PROGRAMMES}1&model=androidtv-ott"), 200, &fixture("rmc-replay-programmes-rmc-story-1.json"))
            .on(&format!("{PROGRAMMES}2&model=androidtv-ott"), 200, &fixture("rmc-replay-programmes-rmc-story-2.json"))
    }

    fn every_channel() -> FakeHttp {
        CHANNELS.iter().skip(1).fold(story(), |http, (id, _)| {
            http.on(&channel(id), 200, r#"{"sections": [{"titre": "Tous les programmes", "items": [], "total_items": 0}]}"#)
        })
    }

    #[test]
    fn lists_programmes_as_series_and_single_videos_as_movies() {
        let storage = FakeStorage::new();
        let (series, movies) = listing(&story(), &storage);
        let ids: Vec<&str> = series.iter().map(|s| s.id.as_str()).collect();
        assert_eq!(
            ids,
            ["rmc:fip:1021073591895", "rmc:fip:1021026838021", "rmc:default:fip-au-coeur-des-douanes", "rmc:fip:1021053711811"]
        );
        assert_eq!(series[0].name, "6/7 le morning RMC");
        assert_eq!(series[0].group.as_deref(), Some("RMC Story"));
        assert!(series[0].poster.as_deref().unwrap().starts_with("https://io-fsly.cdn.rmcplus.fr/"));
        let movies: Vec<(&str, &str, Option<u32>)> = movies.iter().map(|m| (m.id.as_str(), m.stream.as_str(), m.duration)).collect();
        assert_eq!(
            movies,
            [
                ("rmc:1010223267527", "rmc:1010223267527", Some(51 * 60)),
                ("rmc:962696072527", "rmc:962696072527", Some(57 * 60)),
                ("rmc:1021068284175", "rmc:1021068284175", Some(58 * 60))
            ]
        );
        let (_, ttl, persist) = storage.value(LISTING_KEY).unwrap();
        assert_eq!((ttl, persist), (Some(PARTIAL_FOR), true));
    }

    #[test]
    fn a_complete_listing_is_kept_six_hours_and_needs_no_call_after() {
        let storage = FakeStorage::new();
        listing(&every_channel(), &storage);
        assert_eq!(storage.value(LISTING_KEY).unwrap().1, Some(LISTING_FOR));
        let (series, movies) = listing(&FakeHttp::new(), &storage);
        assert_eq!((series.len(), movies.len()), (4, 3));
    }

    #[test]
    fn a_channel_without_its_programmes_or_a_page_that_fails_is_partial() {
        let http = CHANNELS.iter().skip(1).fold(
            FakeHttp::new().on(&channel("rmc-story"), 200, &fixture("rmc-replay-channel-rmc-story.json")).on(
                &format!("{PROGRAMMES}1&model=androidtv-ott"),
                200,
                &fixture("rmc-replay-programmes-rmc-story-1.json"),
            ),
            |http, (id, _)| {
                let rail = if *id == "brut" { "[]" } else { r#"[{"titre": "Tous les programmes", "items": [], "total_items": 0}]"# };
                http.on(&channel(id), 200, &format!(r#"{{"sections": {rail}}}"#))
            },
        );
        let storage = FakeStorage::new();
        let (series, movies) = listing(&http, &storage);
        assert_eq!((series.len(), movies.len()), (3, 2));
        assert_eq!(storage.value(LISTING_KEY).unwrap().1, Some(PARTIAL_FOR));
    }

    #[test]
    fn no_page_lists_nothing_and_keeps_nothing() {
        let storage = FakeStorage::new();
        assert_eq!(listing(&FakeHttp::new(), &storage), (Vec::new(), Vec::new()));
        assert!(storage.value(LISTING_KEY).is_none());
    }

    #[test]
    fn a_programme_lists_its_replays() {
        let http = FakeHttp::new().on(&fip("938451661527"), 200, &fixture("rmc-replay-fip-938451661527.json"));
        let episodes = episodes(&http, "rmc:fip:938451661527").unwrap();
        let numbers: Vec<(&str, Option<i64>, Option<i64>)> = episodes.iter().map(|e| (e.id.as_str(), e.season, e.number)).collect();
        assert_eq!(
            numbers,
            [("1020991127637", Some(1), Some(5)), ("1020991127658", Some(1), Some(8)), ("1020991127707", Some(1), Some(15))]
        );
        let vertaizon = &episodes[1];
        assert_eq!(vertaizon.title, "Vertaizon");
        assert_eq!(vertaizon.stream, "rmc:1020991127658");
        assert_eq!(vertaizon.duration, Some(74 * 60));
        assert_eq!(vertaizon.plot.as_deref(), Some("Emmanuel se noie dans le travail et en vient à détester son atelier."));
        assert_eq!(vertaizon.aired, Some(1_796_340_600));
        assert_eq!(vertaizon.available_until, Some(1_798_850_480));
        assert!(vertaizon.thumbnail.is_some());
        assert_eq!(http.urls(), [fip("938451661527")]);
    }

    #[test]
    fn a_series_page_lists_its_seasons_in_order() {
        let http = FakeHttp::new().on(&channel("the-big-bang-theory"), 200, &fixture("rmc-replay-the-big-bang-theory.json"));
        let episodes = episodes(&http, "rmc:default:the-big-bang-theory").unwrap();
        let numbers: Vec<(Option<i64>, Option<i64>)> = episodes.iter().map(|e| (e.season, e.number)).collect();
        assert_eq!(
            numbers,
            [(Some(6), Some(17)), (Some(6), Some(18)), (Some(7), Some(1)), (Some(7), Some(2)), (Some(7), Some(7)), (Some(7), Some(8))]
        );
        assert!(episodes.iter().all(|e| !e.title.is_empty() && e.plot.is_some()));
    }

    #[test]
    fn a_rail_short_of_its_total_is_read_from_its_own_address() {
        let http = FakeHttp::new().on(&channel("fip-edito-affaire-suivante"), 200, &fixture("rmc-replay-affaire-suivante.json")).on(
            COLD_CASE,
            200,
            &fixture("rmc-replay-cold-case.json"),
        );
        let episodes = episodes(&http, "rmc:default:fip-edito-affaire-suivante").unwrap();
        assert_eq!(episodes.len(), 4);
        assert_eq!(episodes[0].season, None);
        assert_eq!((episodes[2].season, episodes[2].number), (Some(1), Some(86)));
        assert_eq!(http.urls().len(), 2);
    }

    #[test]
    fn a_page_past_the_end_ends_the_rail() {
        let rail = json!({"items": [{"id": "a"}], "total_items": 5, "endpoint": "/composant/contenu/x?source=cms"});
        let first = format!("{BFF}/composant/contenu/x?source=cms&page_size={PAGE_SIZE}&page_number=1&model={}", rmc::MODEL);
        let http = FakeHttp::new().on(&first, 200, r#"{"items": [{"id": "a"}, {"id": "b"}], "total_items": 5}"#).on(
            &first.replace("page_number=1", "page_number=2"),
            404,
            "",
        );
        assert_eq!(rail_items(&http, &rail), (vec![json!({"id": "a"}), json!({"id": "b"})], true));
    }

    #[test]
    fn a_rail_page_that_fails_keeps_what_was_given() {
        let rail = json!({"items": [{"id": "a"}], "total_items": 5, "endpoint": "/composant/contenu/x?source=cms"});
        let (items, whole) = rail_items(&FakeHttp::new(), &rail);
        assert_eq!((items.len(), whole), (1, false));
        let elsewhere = json!({"items": [], "total_items": 5, "endpoint": "https://elsewhere.test/x"});
        assert_eq!(rail_items(&FakeHttp::new(), &elsewhere), (Vec::new(), true));
    }

    #[test]
    fn a_video_seen_twice_is_listed_once() {
        let page = r#"{"sections": [
            {"type_tuile": "episode", "items": [{"id": "v1", "immersif": {"titre": "One"}}, {"id": "v2"}]},
            {"type_tuile": "episode", "items": [{"id": "v1"}, {"id": "../x"}]},
            {"type_tuile": "default", "items": [{"id": "v3"}]}
        ]}"#;
        let http = FakeHttp::new().on(&fip("1"), 200, page);
        let episodes = episodes(&http, "rmc:fip:1").unwrap();
        let titles: Vec<(&str, &str)> = episodes.iter().map(|e| (e.id.as_str(), e.title.as_str())).collect();
        assert_eq!(titles, [("v1", "One"), ("v2", "v2")]);
    }

    #[test]
    fn an_odd_or_empty_programme_is_an_error() {
        let http = FakeHttp::new().on(&fip("2"), 200, r#"{"sections": []}"#);
        assert!(matches!(episodes(&http, "rmc:fip:2"), Err(Error::BadResponse(m)) if m.contains("no video")));
        for odd in ["rmc:player:2", "rmc:fip:a/b", "rmc:2", "arte:RC-1"] {
            assert!(matches!(episodes(&http, odd), Err(Error::BadResponse(m)) if m.contains("not an RMC BFM Play programme")));
        }
    }

    #[test]
    fn a_video_plays_as_the_lives_do() {
        let player = "https://bff.rmcplus.fr/v1/page?page_type=player&page_id=1010223267527&model=androidtv-ott";
        let page = fixture("rmc-page-rmc-story.json");
        let http = FakeHttp::new().on(player, 200, &page);
        let playback = resolve(&http, &signed_in(), "rmc:1010223267527", 0).unwrap();
        assert!(playback.url.ends_with("master.m3u8"));
        let context: Value = serde_json::from_str(&playback.drm.unwrap().context).unwrap();
        assert_eq!(context["channel"], "1010223267527");
        assert_eq!(context["service"], "rmc");
        assert!(owns("rmc:1") && !owns("arte:1"));
        assert!(
            matches!(resolve(&http, &signed_in(), "rmc:a/b", 0), Err(Error::BadResponse(m)) if m.contains("not an RMC BFM Play video"))
        );
    }

    #[test]
    fn a_video_without_a_sign_in_asks_for_the_lives_code() {
        let http = FakeHttp::new().on(
            "https://connect.rmcbfm.com/api/device/authorize",
            200,
            r#"{"device_code":"dc1","user_code":"ABC-123","expires_in":900,"interval":5}"#,
        );
        let Err(Error::ActionRequired(prompt)) = resolve(&http, &FakeStorage::new(), "rmc:1010223267527", 0) else { panic!() };
        assert_eq!(prompt.message, "Sign in to RMC BFM Play with this code");
        assert_eq!(prompt.url.as_deref(), Some("https://connect.rmcbfm.com/device?user_code=ABC-123"));
    }

    #[test]
    fn reads_lengths_seasons_and_links() {
        assert_eq!(duration(&json!("1h14m")), Some(4440));
        assert_eq!(duration(&json!("45s")), Some(45));
        assert_eq!(duration(&json!("2h")), Some(7200));
        for odd in [json!("12"), json!("1x"), json!(""), json!(null)] {
            assert_eq!(duration(&odd), None);
        }
        assert_eq!(season_episode("S12 E3"), Some((12, 3)));
        assert_eq!(season_episode("Episode 3"), None);
        let tile = |endpoint: &str| json!({"call_to_actions": [{"endpoint": endpoint}]});
        assert_eq!(link(&tile("/page?page_type=fip&page_id=12")), Some(("fip".into(), "12".into())));
        assert_eq!(link(&tile("/page?page_type=player&page_id=12")), None);
        assert_eq!(link(&tile("/interaction/favoris/contenu/12")), None);
    }
}
