//! arte.tv replays: its series and magazines as series, their videos as episodes, its films and documentaries as
//! movies. Every video is a clear HLS master the player config names, with each language as an audio rendition.

use serde_json::{Value, json};

use crate::catchup::parse_date;
use crate::host::{BROWSER_UA, Http, Request, Storage, encode};
use crate::model::{Episode, Error, Movie, Playback, Series};

const EMAC: &str = "https://api-cdn.arte.tv/api/emac/v4/fr/app/";
const PLAYER: &str = "https://api.arte.tv/api/player/v2/config/fr/";
/// The home page, then Séries, Documentaires, Cinéma, Émissions and Info.
const PAGES: &[&str] = &["HOME", "SER", "DOR", "CIN", "EMI", "ACT"];
const GROUP: &str = "Arte";
const PREFIX: &str = "arte:";
const LISTING_KEY: &str = "arte:listing";
const LISTING_FOR: u32 = 6 * 3600;
const PARTIAL_FOR: u32 = 10 * 60;
const MAX_PAGES: usize = 10;

/// The series and movies of arte.tv's pages, kept six hours, or ten minutes when a page did not answer. Nothing when
/// no page answers: arte.tv's replays then stay out of the catalog.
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
        if item["kind"] == "movie" {
            movies.push(Movie {
                id: format!("{PREFIX}{id}"),
                stream: format!("{PREFIX}{id}"),
                name,
                group: Some(GROUP.into()),
                poster: text("poster"),
                plot: text("plot"),
                duration: item["duration"].as_u64().and_then(|d| u32::try_from(d).ok()),
                available_until: item["until"].as_i64(),
            });
        } else {
            series.push(Series {
                id: format!("{PREFIX}{id}"),
                name,
                group: Some(GROUP.into()),
                poster: text("poster"),
                plot: text("plot"),
            });
        }
    }
    (series, movies)
}

/// Every series, magazine and playable programme of the pages, once each, trimmed to what the catalog shows, and
/// whether every page answered.
fn fetch(http: &impl Http) -> (Vec<Value>, bool) {
    let mut found: Vec<Value> = Vec::new();
    let mut complete = true;
    for page in PAGES {
        let Ok(page) = http.json(&request(&format!("{EMAC}pages/{page}/"))) else {
            complete = false;
            continue;
        };
        let page = if page["value"].is_object() { &page["value"] } else { &page };
        for item in page["zones"].as_array().into_iter().flatten().flat_map(|z| z["content"]["data"].as_array().into_iter().flatten()) {
            let Some(id) = item["programId"].as_str() else { continue };
            if found.iter().any(|f| f["id"] == id) {
                continue;
            }
            let kind = match item["kind"]["code"].as_str() {
                Some("TV_SERIES" | "MAGAZINE") => "series",
                Some("SHOW") if item["availability"]["hasVideoStreams"] == true => "movie",
                _ => continue,
            };
            found.push(json!({
                "kind": kind, "id": id, "name": title(item), "poster": image(item), "plot": item["shortDescription"],
                "duration": item["duration"], "until": date(&item["availability"]["end"]),
            }));
        }
    }
    (found, complete)
}

/// The videos of a series or magazine. A series lists its seasons in their order, each numbered by position, then
/// the videos outside any season; a magazine lists its videos then those of its subcollections, without season.
/// Clips and trailers are left out.
pub fn episodes(http: &impl Http, series: &str) -> Result<Vec<Episode>, Error> {
    let id =
        series.strip_prefix(PREFIX).filter(|id| is_id(id)).ok_or_else(|| Error::BadResponse(format!("not an arte.tv series: {series}")))?;
    let page = http.json(&request(&format!("{EMAC}collections/{}", encode(id))))?;
    let page = if page["value"].is_object() { &page["value"] } else { &page };
    let zones: Vec<&Value> = page["zones"].as_array().into_iter().flatten().collect();
    let coded = |prefix: &str| -> Vec<&Value> {
        zones.iter().copied().filter(|z| z["code"].as_str().is_some_and(|c| c.starts_with(prefix))).collect()
    };
    let is_series = coded("collection_content_").first().is_some_and(|z| z["content"]["data"][0]["kind"]["code"] == "TV_SERIES");
    let (subcollections, loose) = (coded("collection_subcollection_"), coded("collection_videos_"));
    let ordered: Vec<(&Value, bool)> = if is_series {
        subcollections.into_iter().map(|z| (z, true)).chain(loose.into_iter().map(|z| (z, false))).collect()
    } else {
        loose.into_iter().chain(subcollections).map(|z| (z, false)).collect()
    };
    let mut episodes: Vec<Episode> = Vec::new();
    let mut numbered = 0;
    for (zone, in_season) in ordered {
        let season = in_season.then_some(numbered + 1);
        let before = episodes.len();
        for item in zone_items(http, zone) {
            let Some(id) = item["programId"].as_str() else { continue };
            if item["kind"]["code"] != "SHOW" || episodes.iter().any(|e| e.stream == format!("{PREFIX}{id}")) {
                continue;
            }
            let position = i64::try_from(episodes.len() - before + 1).ok();
            episodes.push(Episode {
                id: id.into(),
                title: title(&item),
                season,
                number: season.and(position),
                stream: format!("{PREFIX}{id}"),
                plot: item["shortDescription"].as_str().map(str::to_string),
                aired: date(&item["availability"]["start"]),
                duration: item["duration"].as_u64().and_then(|d| u32::try_from(d).ok()),
                thumbnail: image(&item),
                available_until: date(&item["availability"]["end"]),
            });
        }
        if in_season && episodes.len() > before {
            numbered += 1;
        }
    }
    if episodes.is_empty() {
        return Err(Error::BadResponse(format!("arte.tv has no video of {series}")));
    }
    Ok(episodes)
}

/// The items of a zone, following its next pages on arte.tv's own API, ten pages at most, when its first page has a
/// video.
fn zone_items(http: &impl Http, zone: &Value) -> Vec<Value> {
    let mut items: Vec<Value> = zone["content"]["data"].as_array().cloned().unwrap_or_default();
    if !items.iter().any(|i| i["kind"]["code"] == "SHOW") {
        return items;
    }
    let mut next = zone["content"]["pagination"]["links"]["next"].as_str().map(str::to_string);
    for _ in 1..MAX_PAGES {
        let Some(url) = next.take().filter(|u| u.starts_with(EMAC)) else { break };
        let Ok(page) = http.json(&request(&url)) else { break };
        items.extend(page["data"].as_array().into_iter().flatten().cloned());
        next = page["pagination"]["links"]["next"].as_str().map(str::to_string);
    }
    items
}

/// Whether a movie or episode `stream` is an arte.tv video.
pub fn owns(stream: &str) -> bool {
    stream.starts_with(PREFIX)
}

/// The HLS master of an arte.tv video, every language in it.
pub fn resolve(http: &impl Http, stream: &str) -> Result<Playback, Error> {
    let id =
        stream.strip_prefix(PREFIX).filter(|id| is_id(id)).ok_or_else(|| Error::BadResponse(format!("not an arte.tv video: {stream}")))?;
    let config = http.json(&request(&format!("{PLAYER}{id}")))?;
    let attributes = &config["data"]["attributes"];
    if let Some(error) = attributes["error"].as_object() {
        let message = error.get("title").or_else(|| error.get("message")).and_then(Value::as_str).unwrap_or("unavailable");
        return Err(Error::BadResponse(format!("arte.tv: {message}")));
    }
    let url = attributes["streams"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|s| s["protocol"].as_str().is_some_and(|p| p.contains("HLS")))
        .and_then(|s| s["url"].as_str())
        .ok_or_else(|| Error::BadResponse(format!("arte.tv has no stream for {id}")))?;
    Ok(Playback::direct(url))
}

/// An arte.tv programme or collection id: `128877-000-A`, `RC-028047`.
fn is_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 32 && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
}

fn title(item: &Value) -> String {
    let title = item["title"].as_str().unwrap_or_default().trim();
    match item["subtitle"].as_str().map(str::trim).filter(|s| !s.is_empty()) {
        Some(subtitle) => format!("{title} - {subtitle}"),
        None => title.into(),
    }
}

fn image(item: &Value) -> Option<String> {
    item["mainImage"]["url"].as_str().map(|u| u.replace("__SIZE__", "400x225"))
}

fn date(value: &Value) -> Option<i64> {
    #[allow(clippy::cast_possible_truncation, reason = "whole Unix seconds")]
    value.as_str().and_then(parse_date).map(|d| d as i64)
}

fn request(url: &str) -> Request {
    Request::get(url).header("User-Agent", BROWSER_UA)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{FakeHttp, FakeStorage, fixture};

    const TWIN_PEAKS_PAGE_2: &str = "https://api-cdn.arte.tv/api/emac/v4/fr/app/zones/b9e66f89-9337-4d4c-b9ee-965083d8e013/content?authorizedCountry=FR&collectionId=RC-027513&page=2&pageId=collection&subCollectionId=RC-027515&type=collection";

    fn page(code: &str) -> String {
        format!("{EMAC}pages/{code}/")
    }

    fn only_series_page() -> FakeHttp {
        PAGES.iter().fold(FakeHttp::new(), |http, p| {
            if *p == "SER" { http.on(&page(p), 200, &fixture("arte-page-SER.json")) } else { http.on(&page(p), 503, "") }
        })
    }

    #[test]
    fn lists_series_magazines_and_playable_programmes_once() {
        let storage = FakeStorage::new();
        let (series, movies) = listing(&only_series_page(), &storage);
        let ids: Vec<&str> = series.iter().map(|s| s.id.as_str()).collect();
        assert_eq!(ids, ["arte:RC-028049", "arte:RC-028051", "arte:RC-027966", "arte:RC-014085", "arte:RC-014077"]);
        assert_eq!(series[0].name, "Westend Girl - Le soupçon comme héritage");
        assert_eq!(series[0].group.as_deref(), Some("Arte"));
        assert!(series[0].poster.as_deref().unwrap().ends_with("/400x225"));
        assert_eq!(movies.len(), 3);
        assert_eq!(movies[1].name, "Le choix des armes - Un polar signé Alain Corneau");
        assert_eq!(movies[0].stream, "arte:132608-000-A");
        assert_eq!(movies[0].duration, Some(5900));
        assert_eq!(movies[0].available_until, Some(1_827_633_600));
        let (_, ttl, persist) = storage.value(LISTING_KEY).unwrap();
        assert_eq!((ttl, persist), (Some(PARTIAL_FOR), true));
    }

    #[test]
    fn a_complete_listing_is_kept_six_hours_and_needs_no_call_after() {
        let storage = FakeStorage::new();
        let http = PAGES.iter().fold(FakeHttp::new(), |http, p| http.on(&page(p), 200, &fixture("arte-page-SER.json")));
        listing(&http, &storage);
        assert_eq!(storage.value(LISTING_KEY).unwrap().1, Some(LISTING_FOR));
        let (series, movies) = listing(&FakeHttp::new(), &storage);
        assert_eq!((series.len(), movies.len()), (5, 3));
    }

    #[test]
    fn no_page_lists_nothing_and_keeps_nothing() {
        let storage = FakeStorage::new();
        assert_eq!(listing(&FakeHttp::new(), &storage), (Vec::new(), Vec::new()));
        assert!(storage.value(LISTING_KEY).is_none());
    }

    #[test]
    fn a_series_lists_its_seasons_in_order_following_their_pages() {
        let http = FakeHttp::new().on(&format!("{EMAC}collections/RC-027513"), 200, &fixture("arte-collection-RC-027513.json")).on(
            TWIN_PEAKS_PAGE_2,
            200,
            &fixture("arte-zone-RC-027513-page-2.json"),
        );
        let episodes = episodes(&http, "arte:RC-027513").unwrap();
        let seasons: Vec<(Option<i64>, Option<i64>, &str)> = episodes.iter().map(|e| (e.season, e.number, e.id.as_str())).collect();
        assert_eq!(seasons.len(), 8);
        assert_eq!(seasons[0], (Some(1), Some(1), "044639-001-A"));
        assert_eq!(seasons[4], (Some(2), Some(3), "044639-029-A"));
        assert_eq!(seasons[6], (Some(3), Some(1), "126177-001-A"));
        assert_eq!(episodes[0].stream, "arte:044639-001-A");
        assert!(episodes[0].thumbnail.is_some() && episodes[0].duration.is_some() && episodes[0].aired.is_some());
    }

    #[test]
    fn a_magazine_lists_its_videos_without_season_and_leaves_its_clips_out() {
        let http = FakeHttp::new().on(&format!("{EMAC}collections/RC-014085"), 200, &fixture("arte-collection-RC-014085.json"));
        let episodes = episodes(&http, "arte:RC-014085").unwrap();
        let ids: Vec<(&str, Option<i64>)> = episodes.iter().map(|e| (e.id.as_str(), e.season)).collect();
        assert_eq!(ids, [("129042-244-A", None), ("129042-245-A", None)]);
        assert!(episodes[0].title.starts_with("ARTE Journal - 07/12/2026 - "));
        assert_eq!(http.urls(), [format!("{EMAC}collections/RC-014085")]);
    }

    #[test]
    fn a_magazine_lists_its_subcollections_after_its_videos_without_season() {
        let http = FakeHttp::new().on(&format!("{EMAC}collections/RC-014095"), 200, &fixture("arte-collection-RC-014095.json"));
        let episodes = episodes(&http, "arte:RC-014095").unwrap();
        let ids: Vec<(&str, Option<i64>, Option<i64>)> = episodes.iter().map(|e| (e.id.as_str(), e.season, e.number)).collect();
        assert_eq!(
            ids,
            [
                ("130432-075-A", None, None),
                ("130432-076-A", None, None),
                ("130432-064-A", None, None),
                ("130432-067-A", None, None),
                ("130432-070-A", None, None)
            ]
        );
    }

    #[test]
    fn a_season_numbers_its_episodes_by_position() {
        let http = FakeHttp::new().on(&format!("{EMAC}collections/RC-027966"), 200, &fixture("arte-collection-RC-027966.json"));
        let numbers: Vec<(Option<i64>, Option<i64>)> =
            episodes(&http, "arte:RC-027966").unwrap().iter().map(|e| (e.season, e.number)).collect();
        assert_eq!(numbers, [(Some(1), Some(1)), (Some(1), Some(2)), (Some(1), Some(3))]);
    }

    #[test]
    fn a_next_page_off_the_api_is_not_followed() {
        let zone = json!({"content": {"data": [], "pagination": {"links": {"next": "https://elsewhere.test/page2"}}}});
        let http = FakeHttp::new();
        assert_eq!(zone_items(&http, &zone), Vec::<Value>::new());
        assert_eq!(http.urls(), Vec::<String>::new());
    }

    #[test]
    fn a_collection_without_videos_or_an_odd_id_is_an_error() {
        let empty = FakeHttp::new().on(&format!("{EMAC}collections/RC-1"), 200, r#"{"value": {"zones": []}}"#);
        assert!(matches!(episodes(&empty, "arte:RC-1"), Err(Error::BadResponse(m)) if m.contains("no video")));
        assert!(matches!(episodes(&empty, "arte:../x"), Err(Error::BadResponse(m)) if m.contains("not an arte.tv series")));
        assert!(matches!(episodes(&empty, "france-2_x"), Err(Error::BadResponse(_))));
    }

    #[test]
    fn a_video_plays_its_hls_master() {
        let http = FakeHttp::new().on(&format!("{PLAYER}128877-000-A"), 200, &fixture("arte-config-128877-000-A.json"));
        let playback = resolve(&http, "arte:128877-000-A").unwrap();
        assert!(playback.url.starts_with("https://manifest-arte.akamaized.net/") && playback.url.ends_with("128877-000-A.m3u8"));
        assert!(playback.relay.is_none() && playback.drm.is_none());
    }

    #[test]
    fn an_unplayable_video_is_an_error() {
        let refused = FakeHttp::new()
            .on(&format!("{PLAYER}1-A"), 200, r#"{"data": {"attributes": {"error": {"title": "Geoblocked"}, "streams": []}}}"#)
            .on(&format!("{PLAYER}2-A"), 200, r#"{"data": {"attributes": {"error": null, "streams": [{"protocol": "DASH", "url": "x"}]}}}"#)
            .on(&format!("{PLAYER}3-A"), 404, r#"{"code":404,"message":"Not Found"}"#);
        assert!(matches!(resolve(&refused, "arte:1-A"), Err(Error::BadResponse(m)) if m == "arte.tv: Geoblocked"));
        assert!(matches!(resolve(&refused, "arte:2-A"), Err(Error::BadResponse(m)) if m.contains("no stream")));
        assert!(resolve(&refused, "arte:3-A").is_err());
        assert!(matches!(resolve(&refused, "arte:a/b"), Err(Error::BadResponse(m)) if m.contains("not an arte.tv video")));
        assert!(owns("arte:1-A") && !owns("08e3db78-74c3"));
    }
}
