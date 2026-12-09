//! M6+ replays: the programmes of the M6, W9, 6ter and Gulli pages as series, their films and TV films as movies.
//! Browsing needs no account; playing does, through the pairing the M6+ lives use, and every video is Widevine.

use serde_json::{Value, json};

use crate::catchup::parse_date;
use crate::host::{Http, Request, Storage, encode};
use crate::m6plus::{self, CUSTOMER};
use crate::model::{Drm, Episode, Error, Manifest, Movie, Playback, Series};

const LAYOUT: &str = "https://layout.6cloud.fr/front/v1/m6web/smarttv/main/token-web-32/service/";
const MIDDLEWARE: &str = "https://hbbtv.middleware.6play.fr/6play/v2/platforms/smarttv/services/6play/";
const IMAGES: &str = "https://images-fio.6play.fr/v2/images/";
/// The channel pages listed, each a few pages of rows.
const PAGES: &[&str] = &["m6replay", "w9replay", "6terreplay", "gulli"];
/// A programme's channel, by the icon its tile carries; a tile without one is left out.
const GROUPS: &[(&str, &str)] = &[("m6replay", "M6"), ("w9replay", "W9"), ("6terreplay", "6ter"), ("gulli", "Gulli"), ("6play", "M6+")];
const MAX_BLOCK_PAGES: u32 = 6;
const PAGE_SIZE: usize = 100;
const MAX_VIDEO_PAGES: usize = 5;
const ASSET: &str = "usp_dashcenc_h264";
const PREFIX: &str = "m6:";
const LISTING_KEY: &str = "m6:listing";
const LISTING_FOR: u32 = 6 * 3600;
const PARTIAL_FOR: u32 = 10 * 60;

/// The series and movies of the M6+ channel pages, kept six hours, or ten minutes when a page did not answer.
/// Nothing when none answers.
pub fn listing(http: &impl Http, storage: &impl Storage, now: u64) -> (Vec<Series>, Vec<Movie>) {
    let fetched = storage.get(LISTING_KEY).and_then(|kept| serde_json::from_str::<Vec<Value>>(&kept).ok()).unwrap_or_else(|| {
        let (fetched, complete) = fetch(http, storage, now);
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
        if item["kind"] == "movie" {
            movies.push(Movie {
                id: format!("{PREFIX}{id}"),
                stream: format!("{PREFIX}{id}"),
                name,
                group: text("group"),
                poster: text("poster"),
                plot: None,
                duration: None,
                available_until: None,
            });
        } else {
            series.push(Series { id: format!("{PREFIX}{id}"), name, group: text("group"), poster: text("poster"), plot: None });
        }
    }
    (series, movies)
}

/// Every programme tile of the channel pages, once each, and whether every page answered.
fn fetch(http: &impl Http, storage: &impl Storage, now: u64) -> (Vec<Value>, bool) {
    let Ok(token) = m6plus::anonymous_token(http, storage, now) else { return (Vec::new(), false) };
    let mut found: Vec<Value> = Vec::new();
    let mut complete = true;
    for page in PAGES {
        for block_page in 1..=MAX_BLOCK_PAGES {
            let url = format!("{LAYOUT}{page}/layout?blockPage={block_page}&nbPages=3");
            let request = Request::get(url).header("Authorization", &format!("Bearer {token}")).header("X-Customer-Name", CUSTOMER);
            let Ok(layout) = http.json(&request) else {
                complete = false;
                break;
            };
            let items =
                layout["blocks"].as_array().into_iter().flatten().flat_map(|b| b["content"]["items"].as_array().into_iter().flatten());
            for item in items.map(|i| &i["itemContent"]) {
                let target = &item["action"]["target"]["value_layout"];
                let (Some("program"), Some(id)) = (target["type"].as_str(), target["id"].as_str()) else { continue };
                let name = item["title"].as_str().map(str::trim).unwrap_or_default();
                let Some(group) = channel(item) else { continue };
                if name.is_empty() || program_id(&format!("{PREFIX}{id}")).is_none() || found.iter().any(|f| f["id"] == id) {
                    continue;
                }
                let details = item["extraDetails"].as_str().unwrap_or_default();
                let movie = details.split(" | ").any(|d| d.starts_with("Film") || d == "Téléfilm") && !in_parts(http, id);
                found.push(json!({
                    "kind": if movie { "movie" } else { "series" }, "id": id, "name": name, "group": group,
                    "poster": item["image"]["id"].as_str().map(image),
                }));
            }
            if layout["pagination"]["nextPage"].is_null() {
                break;
            }
        }
    }
    (found, complete)
}

/// Whether a film comes as several free videos (`Partie 1`, `Partie 2`), which makes it a series.
fn in_parts(http: &impl Http, program: &str) -> bool {
    let url = format!("{MIDDLEWARE}programs/{program}/videos?csa=6&limit=2&offset=0");
    http.json(&middleware(&url))
        .is_ok_and(|v| v.as_array().is_some_and(|a| a.iter().filter(|v| v["type"] == "vi" && is_free(v)).count() > 1))
}

fn channel(item: &Value) -> Option<&'static str> {
    let icons = item["pictos"].as_array().into_iter().flatten().filter(|p| p["type"] == "service-icon");
    icons.filter_map(|p| p["name"].as_str()).find_map(|name| GROUPS.iter().find(|(icon, _)| *icon == name).map(|(_, group)| *group))
}

/// The free full videos of a programme. A series' `S<n> E<m> - ` titles give its seasons and episodes, in their order;
/// a programme without them keeps M6+'s order, newest first.
pub fn episodes(http: &impl Http, series: &str) -> Result<Vec<Episode>, Error> {
    let id = program_id(series).ok_or_else(|| Error::BadResponse(format!("not an M6+ programme: {series}")))?;
    let mut episodes: Vec<Episode> = videos(http, id)?.iter().map(episode).collect();
    if episodes.iter().all(|e| e.season.is_some()) {
        episodes.sort_by_key(|e| (e.season, e.number));
    }
    if episodes.is_empty() {
        return Err(Error::BadResponse(format!("M6+ has no free video of {series}")));
    }
    Ok(episodes)
}

/// The free full videos of a programme, following its pages.
fn videos(http: &impl Http, program: &str) -> Result<Vec<Value>, Error> {
    let mut videos = Vec::new();
    for page in 0..MAX_VIDEO_PAGES {
        let url = format!("{MIDDLEWARE}programs/{program}/videos?csa=6&limit={PAGE_SIZE}&offset={}", page * PAGE_SIZE);
        let answer = http.json(&middleware(&url))?;
        let batch = answer.as_array().map(Vec::as_slice).unwrap_or_default();
        videos.extend(batch.iter().filter(|v| v["type"] == "vi" && is_free(v)).cloned());
        if batch.len() < PAGE_SIZE {
            break;
        }
    }
    Ok(videos)
}

fn episode(video: &Value) -> Episode {
    let id = video["id"].as_str().unwrap_or_default();
    let full = video["title"].as_str().unwrap_or_default().trim();
    let (numbers, title) = numbered(full).map_or((None, full), |(s, e, t)| (Some((s, e)), t));
    Episode {
        id: id.into(),
        title: title.into(),
        season: numbers.map(|(s, _)| s),
        number: numbers.map(|(_, e)| e),
        stream: format!("{PREFIX}{id}"),
        plot: video["description"].as_str().map(str::to_string),
        aired: video["publication_date"].as_str().and_then(paris_date),
        duration: video["duration"].as_u64().and_then(|d| u32::try_from(d).ok()),
        thumbnail: video["display_image"]["external_key"].as_str().map(image),
        available_until: None,
    }
}

/// `S2 E14 - La descente` as season 2, episode 14 and its title.
fn numbered(title: &str) -> Option<(i64, i64, &str)> {
    let (numbers, rest) = title.split_once(" - ")?;
    let (season, episode) = numbers.strip_prefix('S')?.split_once(" E")?;
    Some((season.parse().ok()?, episode.parse().ok()?, rest.trim()))
}

/// A video without a subscription or a purchase to it.
fn is_free(video: &Value) -> bool {
    video["freemium_products"].as_array().is_none_or(Vec::is_empty) && video["purchasable"] != true
}

/// Whether a movie or episode `stream` is an M6+ video.
pub fn owns(stream: &str) -> bool {
    stream.starts_with(PREFIX)
}

/// The Widevine DASH manifest of a video, or of a movie's first full video, with in the context what `license` needs.
/// Without a pairing, the viewer is asked to pair first, as for the lives.
pub fn resolve(http: &impl Http, storage: &impl Storage, stream: &str, now: u64) -> Result<Playback, Error> {
    let id = stream.strip_prefix(PREFIX).unwrap_or_default();
    let video = match (video_id(id), program_id(stream)) {
        (Some(video), _) => video.to_string(),
        (None, Some(program)) => videos(http, program)?
            .first()
            .and_then(|v| v["id"].as_str())
            .map(str::to_string)
            .ok_or_else(|| Error::BadResponse(format!("M6+ has no free video of {stream}")))?,
        (None, None) => return Err(Error::BadResponse(format!("not an M6+ video: {stream}"))),
    };
    let answer = http.json(&middleware(&format!("{MIDDLEWARE}videos/{}?csa=6&with=clips", encode(&video))))?;
    if !is_free(&answer) {
        return Err(Error::BadResponse(format!("{} needs an M6+ subscription", answer["title"].as_str().unwrap_or(&video))));
    }
    let session = m6plus::session(http, storage, now)?;
    let assets: Vec<&Value> = answer["clips"]
        .as_array()
        .into_iter()
        .flatten()
        .flat_map(|c| c["assets"].as_array().into_iter().flatten())
        .filter(|a| a["type"] == ASSET)
        .collect();
    let url = assets
        .iter()
        .find(|a| a["video_quality"] == "hd")
        .or_else(|| assets.first())
        .and_then(|a| a["full_physical_path"].as_str())
        .ok_or_else(|| Error::BadResponse(format!("M6+ has no stream for {video}")))?;
    let token = m6plus::license_token(http, storage, &session, &m6plus::vod(&video), now)?;
    let context = json!({ "video": video, "token": token }).to_string();
    let drm = Drm { manifest: Manifest::Dash, certificate: None, pssh: None, context };
    Ok(Playback { drm: Some(drm), ..Playback::direct(url) })
}

/// A programme id: digits.
fn program_id(stream: &str) -> Option<&str> {
    stream.strip_prefix(PREFIX).filter(|id| !id.is_empty() && id.len() <= 12 && id.bytes().all(|b| b.is_ascii_digit()))
}

/// A video id: `clip_` and digits.
fn video_id(id: &str) -> Option<&str> {
    id.strip_prefix("clip_").filter(|n| !n.is_empty() && n.len() <= 12 && n.bytes().all(|b| b.is_ascii_digit())).map(|_| id)
}

fn middleware(url: &str) -> Request {
    Request::get(url).header("X-Customer-Name", CUSTOMER)
}

fn image(id: &str) -> String {
    format!("{IMAGES}{}/raw", encode(id))
}

/// `2026-10-02 00:00:00`, Paris time, read as UTC+1.
fn paris_date(date: &str) -> Option<i64> {
    #[allow(clippy::cast_possible_truncation, reason = "whole Unix seconds")]
    parse_date(&format!("{}+01:00", date.trim().replacen(' ', "T", 1))).map(|d| d as i64)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::m6plus::tests::{JWT, NOW, START, paired};
    use crate::m6plus::{ACCOUNT, DEVICE, TOKEN};
    use crate::model::Error;
    use crate::testing::{FakeHttp, FakeStorage, fixture};

    const LOST: &str =
        "https://hbbtv.middleware.6play.fr/6play/v2/platforms/smarttv/services/6play/programs/28519/videos?csa=6&limit=100&offset=0";
    const PATRON: &str =
        "https://hbbtv.middleware.6play.fr/6play/v2/platforms/smarttv/services/6play/programs/1252/videos?csa=6&limit=100&offset=0";
    const CLIP: &str = "https://hbbtv.middleware.6play.fr/6play/v2/platforms/smarttv/services/6play/videos/clip_13198583?csa=6&with=clips";
    const UPFRONT: &str =
        "https://drm.6cloud.fr/v1/customers/m6web/platforms/smarttv/services/6play/users/u1/videos/clip_13198583/upfront-token";

    fn layout(page: &str, block_page: u32) -> String {
        format!("{LAYOUT}{page}/layout?blockPage={block_page}&nbPages=3")
    }

    fn m6_pages_only() -> FakeHttp {
        let http = FakeHttp::new()
            .on(JWT, 200, r#"{"token":"anon"}"#)
            .on(&layout("m6replay", 1), 200, &fixture("m6-layout-m6replay-1.json"))
            .on(&layout("m6replay", 2), 200, &fixture("m6-layout-m6replay-4.json"));
        PAGES[1..].iter().fold(http, |http, p| http.on(&layout(p, 1), 503, ""))
    }

    #[test]
    fn lists_the_programmes_of_the_channel_pages_by_their_channel() {
        let storage = FakeStorage::new().with(DEVICE, "d1");
        let http = m6_pages_only();
        let (series, movies) = listing(&http, &storage, NOW);
        let names: Vec<(&str, Option<&str>)> = series.iter().map(|s| (s.name.as_str(), s.group.as_deref())).collect();
        assert_eq!(names[0], ("La France a un incroyable talent", Some("M6")));
        assert!(names.contains(&("Gordon Ramsay : bataille de chefs", Some("M6+"))));
        assert!(series.iter().all(|s| !s.name.starts_with("Top ")));
        assert_eq!(series[0].id, "m6:900");
        assert_eq!(series[0].poster.as_deref().map(|p| p.starts_with(IMAGES) && p.ends_with("/raw")), Some(true));
        let films: Vec<(&str, Option<&str>)> = movies.iter().map(|m| (m.stream.as_str(), m.group.as_deref())).collect();
        assert!(films.contains(&("m6:15819", Some("M6"))) && films.contains(&("m6:28681", Some("Gulli"))));
        assert!(films.contains(&("m6:28664", Some("Gulli"))) && films.contains(&("m6:28630", Some("M6"))));
        assert_eq!(header(&http.sent()[1], "Authorization"), Some("Bearer anon"));
        let (_, ttl, persist) = storage.value(LISTING_KEY).unwrap();
        assert_eq!((ttl, persist), (Some(PARTIAL_FOR), true));
    }

    #[test]
    fn a_film_in_parts_is_a_series() {
        let parts =
            r#"[{"id": "clip_13205425", "type": "vi", "title": "Partie 2"}, {"id": "clip_13205424", "type": "vi", "title": "Partie 1"}]"#;
        let http = m6_pages_only().on(&format!("{MIDDLEWARE}programs/28630/videos?csa=6&limit=2&offset=0"), 200, parts);
        let (series, movies) = listing(&http, &FakeStorage::new().with(DEVICE, "d1"), NOW);
        assert!(series.iter().any(|s| s.id == "m6:28630"));
        assert!(!movies.iter().any(|m| m.id == "m6:28630"));
    }

    #[test]
    fn a_complete_listing_is_kept_six_hours_and_needs_no_call_after() {
        let storage = FakeStorage::new().with(DEVICE, "d1");
        let last = fixture("m6-layout-m6replay-4.json");
        let http = PAGES.iter().fold(FakeHttp::new().on(JWT, 200, r#"{"token":"anon"}"#), |http, p| http.on(&layout(p, 1), 200, &last));
        let (series, movies) = listing(&http, &storage, NOW);
        assert_eq!((series.len(), movies.len()), (0, 3));
        assert_eq!(http.urls().len(), 1 + PAGES.len() + 3);
        assert_eq!(storage.value(LISTING_KEY).unwrap().1, Some(LISTING_FOR));
        assert_eq!(listing(&FakeHttp::new(), &storage, NOW).1.len(), 3);
    }

    #[test]
    fn no_token_or_no_page_lists_nothing_and_keeps_nothing() {
        let storage = FakeStorage::new().with(DEVICE, "d1");
        assert_eq!(listing(&FakeHttp::new(), &storage, NOW), (Vec::new(), Vec::new()));
        let http = FakeHttp::new().on(JWT, 200, r#"{"token":"anon"}"#);
        assert_eq!(listing(&http, &storage, NOW), (Vec::new(), Vec::new()));
        assert!(storage.value(LISTING_KEY).is_none());
    }

    #[test]
    fn a_series_lists_its_episodes_by_season_and_number() {
        let http = FakeHttp::new().on(LOST, 200, &fixture("m6-videos-28519.json"));
        let episodes = episodes(&http, "m6:28519").unwrap();
        let numbers: Vec<(Option<i64>, Option<i64>, &str)> = episodes.iter().map(|e| (e.season, e.number, e.title.as_str())).collect();
        assert_eq!(numbers[0], (Some(1), Some(1), "Le réveil (1/2)"));
        assert_eq!(numbers[1], (Some(1), Some(2), "Le réveil (2/2)"));
        assert_eq!(numbers[3], (Some(1), Some(20), "Pour le meilleur et pour le pire"));
        assert_eq!(numbers[4], (Some(2), Some(1), "La descente"));
        let first = &episodes[0];
        assert_eq!((first.id.as_str(), first.stream.as_str()), ("clip_13198583", "m6:clip_13198583"));
        assert_eq!((first.duration, first.aired), (Some(2434), Some(1_790_895_600)));
        assert!(first.thumbnail.as_deref().is_some_and(|t| t.starts_with(IMAGES)) && first.plot.is_some());
    }

    #[test]
    fn a_magazine_keeps_its_order_without_seasons() {
        let http = FakeHttp::new().on(PATRON, 200, &fixture("m6-videos-1252.json"));
        let episodes = episodes(&http, "m6:1252").unwrap();
        let titles: Vec<(&str, Option<i64>)> = episodes.iter().map(|e| (e.title.as_str(), e.season)).collect();
        assert_eq!(titles, [("Michel Vieira, président de MDA Discount", None), ("Thibaut Bayart, président de Chronodrive (2/2)", None)]);
    }

    #[test]
    fn videos_follow_their_pages_and_leave_out_clips_and_paid_ones() {
        let full: Vec<Value> = (0..PAGE_SIZE).map(|i| json!({"id": format!("clip_{i}"), "type": "vi", "title": "S1 E1 - a"})).collect();
        let second = json!([
            {"id": "clip_a", "type": "vc", "title": "extrait"},
            {"id": "clip_b", "type": "vi", "title": "paid", "freemium_products": [{"code": "max"}]},
            {"id": "clip_c", "type": "vi", "title": "bought", "purchasable": true},
            {"id": "clip_d", "type": "vi", "title": "free", "freemium_products": []},
        ]);
        let http = FakeHttp::new().on(LOST, 200, &Value::Array(full).to_string()).on(
            &LOST.replace("offset=0", "offset=100"),
            200,
            &second.to_string(),
        );
        let videos = videos(&http, "28519").unwrap();
        assert_eq!(videos.len(), PAGE_SIZE + 1);
        assert_eq!(videos[PAGE_SIZE]["id"], "clip_d");
        assert_eq!(http.urls().len(), 2);
    }

    #[test]
    fn a_programme_without_free_videos_or_an_odd_id_is_an_error() {
        let empty = FakeHttp::new().on(PATRON, 200, "[]");
        assert!(matches!(episodes(&empty, "m6:1252"), Err(Error::BadResponse(m)) if m.contains("no free video")));
        assert!(matches!(episodes(&empty, "m6:clip_1"), Err(Error::BadResponse(m)) if m.contains("not an M6+ programme")));
        assert!(matches!(episodes(&empty, "arte:RC-1"), Err(Error::BadResponse(_))));
    }

    #[test]
    fn a_video_plays_its_hd_dash_manifest_with_a_license_token() {
        let http = FakeHttp::new().on(CLIP, 200, &fixture("m6-video-clip_13198583.json")).on(UPFRONT, 200, r#"{"token":"up"}"#);
        let playback = resolve(&http, &paired().with(TOKEN, "box"), "m6:clip_13198583", NOW).unwrap();
        assert!(playback.url.starts_with("https://lbcdn.6cloud.fr/") && playback.url.contains("upTo1080p"));
        let drm = playback.drm.unwrap();
        assert_eq!(drm.manifest, Manifest::Dash);
        assert_eq!(serde_json::from_str::<Value>(&drm.context).unwrap(), json!({ "video": "clip_13198583", "token": "up" }));
        assert!(playback.relay.is_none());
    }

    #[test]
    fn a_movie_plays_its_first_full_video() {
        let http = FakeHttp::new()
            .on(LOST, 200, &fixture("m6-videos-28519.json"))
            .on(CLIP, 200, &fixture("m6-video-clip_13198583.json"))
            .on(UPFRONT, 200, r#"{"token":"up"}"#);
        assert!(resolve(&http, &paired().with(TOKEN, "box"), "m6:28519", NOW).is_ok());
        let none = FakeHttp::new().on(PATRON, 200, "[]");
        assert!(matches!(resolve(&none, &paired(), "m6:1252", NOW), Err(Error::BadResponse(m)) if m.contains("no free video")));
    }

    #[test]
    fn an_unpaired_play_asks_for_the_pairing_code_of_the_lives() {
        let http = FakeHttp::new().on(START, 200, r#"{"token":"ABCDE"}"#).on(CLIP, 200, r#"{"title": "Patron", "clips": []}"#);
        let storage = FakeStorage::new().with(DEVICE, "d1");
        let Err(Error::ActionRequired(prompt)) = resolve(&http, &storage, "m6:clip_13198583", NOW) else { panic!("a prompt") };
        assert_eq!((prompt.url.as_deref(), prompt.code.as_deref()), (Some(m6plus::PAIRING_URL), Some("ABCDE")));
        assert!(storage.get(ACCOUNT).is_none());
    }

    #[test]
    fn a_paid_or_streamless_video_is_an_error() {
        let paid = r#"{"title": "Max", "freemium_products": [{"code": "max"}], "clips": []}"#;
        let http = FakeHttp::new().on(CLIP, 200, paid);
        assert!(
            matches!(resolve(&http, &paired().with(TOKEN, "box"), "m6:clip_13198583", NOW), Err(Error::BadResponse(m)) if m == "Max needs an M6+ subscription")
        );
        let bare =
            r#"{"title": "x", "freemium_products": [], "clips": [{"assets": [{"type": "usp_smoothpr_h264", "full_physical_path": "x"}]}]}"#;
        let http = FakeHttp::new().on(CLIP, 200, bare);
        assert!(
            matches!(resolve(&http, &paired().with(TOKEN, "box"), "m6:clip_13198583", NOW), Err(Error::BadResponse(m)) if m.contains("no stream"))
        );
        assert!(matches!(resolve(&http, &paired(), "m6:clip_x", NOW), Err(Error::BadResponse(m)) if m.contains("not an M6+ video")));
        assert!(owns("m6:clip_1") && !owns("arte:1-A"));
    }

    fn header<'a>(request: &'a Request, name: &str) -> Option<&'a str> {
        crate::m6plus::tests::header(request, name)
    }
}
