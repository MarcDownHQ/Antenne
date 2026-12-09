//! TV5Monde Plus replays, TV5Monde's free catalogue: its programmes as series, their broadcasts as episodes, its
//! films and documentaries as movies, as France sees them. Every video is Widevine DASH, played with an anonymous
//! session; the license is relayed to Red Bee's license server with the playback's own address.

use serde_json::{Value, json};

use crate::catchup::parse_date;
use crate::host::{Http, Request, Storage, encode, random_uuid};
use crate::model::{Drm, Episode, Error, LicenseRequest, Manifest, Movie, Playback, Series};

const CONTENT: &str = "https://api.tv5mondeplus.com/v1/customer/TV5MONDE/businessunit/TV5MONDEplus/content/";
const EXPOSURE: &str = "https://api.tv5mondeplus.com/v2/customer/TV5MONDE/businessunit/TV5MONDEplus/";
const LICENSE: &str = "https://exposure.api.redbee.live/v2/license/";
const IMAGES: &str = "https://assets.tv5mondeplus.com/imagescaler002/tv5monde/tv5mondeplus/assets/";
const FIELDS: &str = "assetId,duration,localized.locale,localized.title,localized.shortDescription,localized.description,\
                      localized.images.url,localized.images.type,publications.fromDate,publications.toDate,publications.countries";
const EPISODE_FIELDS: &str = "season,episodes.assetId,episodes.episode,episodes.duration,episodes.localized.locale,\
                              episodes.localized.title,episodes.localized.shortDescription,episodes.localized.description,\
                              episodes.localized.images.url,episodes.localized.images.type,episodes.publications.fromDate,\
                              episodes.publications.toDate,episodes.publications.countries";
/// Films and documentaries, then programmes.
const KINDS: &[(&str, &str)] = &[("MOVIE", "movie"), ("TV_SHOW", "series")];
const PAGE_SIZE: usize = 100;
const MAX_PAGES: usize = 10;
/// A "film" shorter than this is a clip.
const SHORTEST_MOVIE: u64 = 10 * 60;
const LONGEST_PLOT: usize = 300;
/// Well under the host's 1 MiB for a stored value.
const LARGEST_LISTING: usize = 900_000;
/// A play token this close to its end is replaced before asking for a license.
const TOKEN_MARGIN: u64 = 60;
const GROUP: &str = "TV5Monde Plus";
const PREFIX: &str = "tv5:";
pub const SERVICE: &str = "tv5monde";
const LISTING_KEY: &str = "tv5:listing";
const SESSION_KEY: &str = "tv5:session";
const LISTING_FOR: u32 = 6 * 3600;
const PARTIAL_FOR: u32 = 10 * 60;
/// Red Bee keeps an anonymous session 30 days.
const SESSION_FOR: u32 = 7 * 24 * 3600;

/// The series and movies TV5Monde Plus offers in France, kept six hours, or ten minutes when a page did not answer.
/// Nothing when no page answers: TV5Monde Plus then stays out of the catalog.
pub fn listing(http: &impl Http, storage: &impl Storage) -> (Vec<Series>, Vec<Movie>) {
    let fetched = storage.get(LISTING_KEY).and_then(|kept| serde_json::from_str::<Vec<Value>>(&kept).ok()).unwrap_or_else(|| {
        let (fetched, complete) = fetch(http);
        if !fetched.is_empty() {
            let ttl = if complete { LISTING_FOR } else { PARTIAL_FOR };
            let _ = storage.set(LISTING_KEY, &kept(&fetched, LARGEST_LISTING), Some(ttl), true);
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
                poster: text("poster").map(|p| poster(&p)),
                plot: text("plot"),
                duration: item["duration"].as_u64().and_then(|d| u32::try_from(d).ok()),
                available_until: item["until"].as_i64(),
            });
        } else {
            series.push(Series {
                id: format!("{PREFIX}{id}"),
                name,
                group: Some(GROUP.into()),
                poster: text("poster").map(|p| poster(&p)),
                plot: text("plot"),
            });
        }
    }
    (series, movies)
}

/// The listing as stored, without plots when it would be larger than `limit`.
fn kept(fetched: &[Value], limit: usize) -> String {
    let all = Value::Array(fetched.to_vec()).to_string();
    if all.len() <= limit {
        return all;
    }
    let mut bare = fetched.to_vec();
    for item in &mut bare {
        if let Some(item) = item.as_object_mut() {
            item.remove("plot");
        }
    }
    Value::Array(bare).to_string()
}

fn poster(kept: &str) -> String {
    if kept.starts_with("https://") { sized(kept) } else { sized(&format!("{IMAGES}{kept}")) }
}

fn sized(url: &str) -> String {
    format!("{url}?w=400")
}

fn shortened(plot: String) -> String {
    match plot.char_indices().nth(LONGEST_PLOT) {
        Some((end, _)) => format!("{}…", plot[..end].trim_end()),
        None => plot,
    }
}

/// Every film, documentary and programme published for France, trimmed to what the catalog shows, and whether every
/// page answered and none was left past the last one asked.
fn fetch(http: &impl Http) -> (Vec<Value>, bool) {
    let mut found: Vec<Value> = Vec::new();
    let mut complete = true;
    for (kind, as_kind) in KINDS {
        for number in 1..=MAX_PAGES {
            let url = format!(
                "{CONTENT}asset?assetType={kind}&onlyPublished=true&allowedCountry=FR&pageSize={PAGE_SIZE}&pageNumber={number}\
                 &fieldSet=PARTIAL&includeFields={FIELDS}"
            );
            let Ok(page) = http.json(&Request::get(url)) else {
                complete = false;
                break;
            };
            let items = page["items"].as_array().map(Vec::as_slice).unwrap_or_default();
            let last = items.len() < PAGE_SIZE;
            for item in items {
                let Some(id) = item["assetId"].as_str().filter(|id| is_id(id)) else { continue };
                let duration = item["duration"].as_u64().map(|ms| ms / 1000);
                let french = french(item);
                let Some(name) = french["title"].as_str().map(str::trim).filter(|n| !n.is_empty()) else { continue };
                if *as_kind == "movie" && duration.is_some_and(|d| d < SHORTEST_MOVIE) || found.iter().any(|f| f["id"] == id) {
                    continue;
                }
                let poster = image(french, &["poster", "cover"]).map(|u| u.strip_prefix(IMAGES).map_or_else(|| u.clone(), str::to_string));
                found.push(json!({
                    "kind": as_kind, "id": id, "name": name, "plot": plot(french).map(shortened), "poster": poster,
                    "duration": if *as_kind == "movie" { duration } else { None }, "until": until(item),
                }));
            }
            if last {
                break;
            }
            if number == MAX_PAGES {
                complete = false;
            }
        }
    }
    (found, complete)
}

/// The published broadcasts of a programme, season by season, each in its order. Seasons keep their number when
/// each has its own, and are numbered by position when several share one (a daily news programme's editions).
pub fn episodes(http: &impl Http, series: &str) -> Result<Vec<Episode>, Error> {
    let id = series
        .strip_prefix(PREFIX)
        .filter(|id| is_id(id))
        .ok_or_else(|| Error::BadResponse(format!("not a TV5Monde Plus programme: {series}")))?;
    let url = format!(
        "{CONTENT}asset/{}/season?onlyPublished=true&includeEpisodes=true&pageSize=100&fieldSet=PARTIAL&includeFields={EPISODE_FIELDS}",
        encode(id)
    );
    let page = http.json(&Request::get(url))?;
    let mut seasons: Vec<(Option<i64>, Vec<&Value>)> = page["items"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|s| (s["season"].as_str().and_then(|n| n.trim().parse().ok()), s["episodes"].as_array().into_iter().flatten().collect()))
        .filter(|(_, episodes): &(Option<i64>, Vec<&Value>)| !episodes.is_empty())
        .collect();
    seasons.sort_by_key(|(number, _)| *number);
    let shared = seasons.iter().enumerate().any(|(i, (n, _))| seasons[..i].iter().any(|(m, _)| m == n));
    let mut episodes: Vec<Episode> = Vec::new();
    for (position, (number, mut items)) in (1..).zip(seasons) {
        let season = if shared { Some(position) } else { number };
        items.sort_by_key(|e| number_of(e));
        for item in items {
            let Some(asset) = item["assetId"].as_str().filter(|a| is_id(a)) else { continue };
            let french = french(item);
            episodes.push(Episode {
                id: asset.into(),
                title: french["title"].as_str().map_or_else(String::new, |t| t.trim().to_string()),
                season,
                number: number_of(item),
                stream: format!("{PREFIX}{asset}"),
                plot: plot(french),
                aired: publications(item).into_iter().filter_map(|p| date(&p["fromDate"])).min(),
                duration: item["duration"].as_u64().and_then(|ms| u32::try_from(ms / 1000).ok()),
                thumbnail: image(french, &["thumbnail", "cover", "other"]).map(|u| sized(&u)),
                available_until: until(item),
            });
        }
    }
    if episodes.is_empty() {
        return Err(Error::BadResponse(format!("TV5Monde Plus has no video of {series}")));
    }
    Ok(episodes)
}

/// Whether a movie or episode `stream` is a TV5Monde Plus video.
pub fn owns(stream: &str) -> bool {
    stream.starts_with(PREFIX)
}

/// The Widevine DASH manifest of a TV5Monde Plus video, and in the context the license address its play answer gave
/// and when its token ends.
pub fn resolve(http: &impl Http, storage: &impl Storage, stream: &str) -> Result<Playback, Error> {
    let asset = stream
        .strip_prefix(PREFIX)
        .filter(|id| is_id(id))
        .ok_or_else(|| Error::BadResponse(format!("not a TV5Monde Plus video: {stream}")))?;
    let play = play(http, storage, asset)?;
    let dash = play["formats"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|f| f["format"] == "DASH" && f["drm"]["com.widevine.alpha"].is_object())
        .ok_or_else(|| Error::BadResponse(format!("TV5Monde Plus has no Widevine stream for {asset}")))?;
    let (Some(url), Some(license)) = (dash["mediaLocator"].as_str(), dash["drm"]["com.widevine.alpha"]["licenseServerUrl"].as_str()) else {
        return Err(Error::BadResponse(format!("TV5Monde Plus has no stream for {asset}")));
    };
    let context = json!({ "service": SERVICE, "asset": asset, "license": license, "expires": play["playTokenExpiration"] }).to_string();
    Ok(Playback { drm: Some(Drm { manifest: Manifest::Dash, certificate: None, pssh: None, context }), ..Playback::direct(url) })
}

/// Sends the CDM's message to the license address of the playback, taken from a fresh play when its token has ended
/// or ends within a minute, or when Red Bee refuses it for anything but a malformed message.
pub fn license(http: &impl Http, storage: &impl Storage, request: &LicenseRequest, now: u64) -> Result<Vec<u8>, Error> {
    let context: Value = serde_json::from_str(&request.context).unwrap_or_default();
    let (Some(asset), Some(address)) = (context["asset"].as_str(), context["license"].as_str().filter(|l| l.starts_with(LICENSE))) else {
        return Err(Error::BadResponse(format!("not a TV5Monde Plus playback: {}", request.url)));
    };
    let ask =
        |address: &str| http.send(&Request::post(address, request.challenge.clone()).header("Content-Type", "application/octet-stream"));
    let replayed = || -> Result<Option<String>, Error> {
        let fresh = resolve(http, storage, &format!("{PREFIX}{asset}"))?.drm.map(|d| d.context).unwrap_or_default();
        let fresh: Value = serde_json::from_str(&fresh).unwrap_or_default();
        Ok(fresh["license"].as_str().filter(|l| l.starts_with(LICENSE)).map(str::to_string))
    };
    let ended = context["expires"].as_u64().is_some_and(|expires| expires <= now + TOKEN_MARGIN);
    let mut response = match ended.then(&replayed).transpose()?.flatten() {
        Some(fresh) => ask(&fresh)?,
        None => ask(address)?,
    };
    let retry = response.status == 401 || response.status == 403 && !response.text().contains("PARSE_ERROR");
    if !ended
        && retry
        && let Some(fresh) = replayed()?
    {
        response = ask(&fresh)?;
    }
    if !response.ok() {
        return Err(refusal(response.status, &response.text(), "refused the license"));
    }
    Ok(response.body)
}

/// The play answer of a video, with the kept anonymous session, or a new one when it is missing or refused.
fn play(http: &impl Http, storage: &impl Storage, asset: &str) -> Result<Value, Error> {
    let url = format!("{EXPOSURE}entitlement/{}/play", encode(asset));
    let ask = |token: &str| http.send(&Request::get(&url).header("Authorization", &format!("Bearer {token}")));
    let mut response = match storage.get(SESSION_KEY) {
        Some(token) => ask(&token)?,
        None => ask(&session(http, storage)?)?,
    };
    if response.status == 401 {
        storage.delete(SESSION_KEY);
        response = ask(&session(http, storage)?)?;
    }
    if !response.ok() {
        return Err(refusal(response.status, &response.text(), &format!("cannot play {asset}")));
    }
    serde_json::from_str(&response.text()).map_err(|e| Error::BadResponse(format!("TV5Monde Plus: {e}")))
}

/// A new anonymous session, kept a week.
fn session(http: &impl Http, storage: &impl Storage) -> Result<String, Error> {
    let device = random_uuid()?;
    let body = json!({ "device": { "deviceId": device, "name": "Antenne", "type": "WEB" }, "deviceId": device });
    let request =
        Request::post(format!("{EXPOSURE}auth/anonymous"), body.to_string().into_bytes()).header("Content-Type", "application/json");
    let answer = http.json(&request)?;
    let token = answer["sessionToken"].as_str().ok_or_else(|| Error::BadResponse("TV5Monde Plus: no anonymous session".into()))?;
    let _ = storage.set(SESSION_KEY, token, Some(SESSION_FOR), true);
    Ok(token.into())
}

fn refusal(status: u16, body: &str, what: &str) -> Error {
    let message = serde_json::from_str::<Value>(body).ok().and_then(|v| v["message"].as_str().map(str::to_string));
    match message.as_deref() {
        Some("GEO_BLOCKED") => Error::BadResponse("TV5Monde Plus does not offer this video in your country".into()),
        Some(message) => Error::BadResponse(format!("TV5Monde Plus {what}: {message}")),
        None => Error::Http(status),
    }
}

/// A Red Bee asset id: `105879059_74079A`.
fn is_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 32 && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

fn french(item: &Value) -> &Value {
    item["localized"].as_array().into_iter().flatten().find(|l| l["locale"] == "fr").unwrap_or(&Value::Null)
}

fn plot(french: &Value) -> Option<String> {
    ["shortDescription", "description"]
        .iter()
        .filter_map(|k| french[k].as_str())
        .map(|p| p.replace('\r', "\n").trim().to_string())
        .find(|p| !p.is_empty())
}

fn image(french: &Value, types: &[&str]) -> Option<String> {
    let images: Vec<&Value> = french["images"].as_array().into_iter().flatten().collect();
    types.iter().find_map(|t| images.iter().find(|i| i["type"] == *t)).and_then(|i| i["url"].as_str()).map(str::to_string)
}

fn number_of(episode: &Value) -> Option<i64> {
    episode["episode"].as_str().and_then(|n| n.trim().parse().ok())
}

fn until(item: &Value) -> Option<i64> {
    publications(item).into_iter().filter_map(|p| date(&p["toDate"])).max()
}

/// The publications for France when some name it, all of them otherwise.
fn publications(item: &Value) -> Vec<&Value> {
    let all: Vec<&Value> = item["publications"].as_array().into_iter().flatten().collect();
    let french: Vec<&Value> =
        all.iter().copied().filter(|p| p["countries"].as_array().is_some_and(|c| c.iter().any(|c| c == "FR"))).collect();
    if french.is_empty() { all } else { french }
}

fn date(value: &Value) -> Option<i64> {
    #[allow(clippy::cast_possible_truncation, reason = "whole Unix seconds")]
    value.as_str().and_then(parse_date).map(|d| d as i64)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::LicenseKind;
    use crate::testing::{FakeHttp, FakeStorage, fixture};

    const FILM: &str = "105879059_74079A";
    const ANONYMOUS: &str = "https://api.tv5mondeplus.com/v2/customer/TV5MONDE/businessunit/TV5MONDEplus/auth/anonymous";
    const PLAY: &str = "https://api.tv5mondeplus.com/v2/customer/TV5MONDE/businessunit/TV5MONDEplus/entitlement/105879059_74079A/play";
    const WIDEVINE: &str = "https://exposure.api.redbee.live/v2/license/customer/TV5MONDE/businessunit/TV5MONDEplus/widevine?contentId=105879059_74079A&ls_session=JWT";

    fn kind(kind: &str) -> String {
        format!("{CONTENT}asset?assetType={kind}&*")
    }

    fn seasons(show: &str) -> String {
        format!("{CONTENT}asset/{show}/season?*")
    }

    fn both_kinds() -> FakeHttp {
        FakeHttp::new().on(&kind("MOVIE"), 200, &fixture("tv5-assets-MOVIE.json")).on(
            &kind("TV_SHOW"),
            200,
            &fixture("tv5-assets-TV_SHOW.json"),
        )
    }

    fn playable() -> FakeHttp {
        FakeHttp::new().on(ANONYMOUS, 200, &fixture("tv5-anonymous.json")).on(PLAY, 200, &fixture("tv5-play-105879059_74079A.json"))
    }

    #[test]
    fn lists_films_and_programmes_for_france_leaving_clips_out() {
        let storage = FakeStorage::new();
        let http = both_kinds();
        let (series, movies) = listing(&http, &storage);
        let ids: Vec<&str> = movies.iter().map(|m| m.id.as_str()).collect();
        assert_eq!(ids, ["tv5:107626186_74079A", "tv5:107624854_74079A"]);
        assert_eq!(movies[1].name, "De souche");
        assert_eq!(movies[1].stream, "tv5:107624854_74079A");
        assert_eq!(movies[1].group.as_deref(), Some("TV5Monde Plus"));
        assert_eq!(movies[1].duration, Some(3126));
        assert!(movies[1].available_until.is_some_and(|u| u > 1_800_000_000));
        assert!(movies[1].poster.as_deref().unwrap().contains("/posters/") && movies[1].poster.as_deref().unwrap().ends_with("?w=400"));
        assert!(movies[1].plot.as_deref().is_some_and(|p| !p.contains('\r')));
        let kept: Value = serde_json::from_str(&storage.value(LISTING_KEY).unwrap().0).unwrap();
        assert!(kept[1]["poster"].as_str().is_some_and(|p| p.starts_with("107624854_74079A/posters/") && !p.contains('?')));
        let names: Vec<&str> = series.iter().map(|s| s.name.as_str()).collect();
        assert_eq!(names, ["Pendant que la Terre tourne", "Les Remarquables", "L'heure du conte autochtone"]);
        assert!(http.urls().iter().all(|u| u.contains("allowedCountry=FR") && u.contains("pageNumber=1&")));
        let (_, ttl, persist) = storage.value(LISTING_KEY).unwrap();
        assert_eq!((ttl, persist), (Some(LISTING_FOR), true));
        let (series, movies) = listing(&FakeHttp::new(), &storage);
        assert_eq!((series.len(), movies.len()), (3, 2));
    }

    #[test]
    fn a_full_page_asks_for_the_next_one() {
        let items: Vec<Value> = (0..PAGE_SIZE)
            .map(|i| json!({"assetId": format!("{i}_74079A"), "localized": [{"locale": "fr", "title": format!("P{i}")}]}))
            .collect();
        let full = json!({ "items": items }).to_string();
        let http = FakeHttp::new()
            .on(&kind("MOVIE"), 200, r#"{"items": []}"#)
            .on(&format!("{CONTENT}asset?assetType=TV_SHOW&onlyPublished=true&allowedCountry=FR&pageSize=100&pageNumber=1&*"), 200, &full)
            .on(
                &format!("{CONTENT}asset?assetType=TV_SHOW&onlyPublished=true&allowedCountry=FR&pageSize=100&pageNumber=2&*"),
                200,
                &fixture("tv5-assets-TV_SHOW.json"),
            );
        let (series, movies) = listing(&http, &FakeStorage::new());
        assert_eq!((series.len(), movies.len()), (PAGE_SIZE + 3, 0));
    }

    #[test]
    fn a_full_last_page_keeps_the_listing_ten_minutes() {
        let storage = FakeStorage::new();
        let items: Vec<Value> = (0..PAGE_SIZE)
            .map(|i| json!({"assetId": format!("{i}_74079A"), "localized": [{"locale": "fr", "title": format!("P{i}")}]}))
            .collect();
        let http =
            FakeHttp::new().on(&kind("MOVIE"), 200, r#"{"items": []}"#).on(&kind("TV_SHOW"), 200, &json!({ "items": items }).to_string());
        let (series, _) = listing(&http, &storage);
        assert_eq!(series.len(), PAGE_SIZE);
        assert_eq!(http.urls().len(), 1 + MAX_PAGES);
        assert_eq!(storage.value(LISTING_KEY).unwrap().1, Some(PARTIAL_FOR));
    }

    #[test]
    fn a_long_plot_is_cut_on_a_character() {
        let long = "é".repeat(LONGEST_PLOT + 5);
        let page = json!({ "items": [{"assetId": "1_A", "localized": [{"locale": "fr", "title": "P", "description": long}]}] });
        let http = FakeHttp::new().on(&kind("MOVIE"), 200, r#"{"items": []}"#).on(&kind("TV_SHOW"), 200, &page.to_string());
        let (series, _) = listing(&http, &FakeStorage::new());
        let plot = series[0].plot.as_deref().unwrap();
        assert_eq!((plot.chars().count(), plot.ends_with('…')), (LONGEST_PLOT + 1, true));
        assert_eq!(shortened("court".into()), "court");
    }

    #[test]
    fn a_listing_too_large_is_kept_without_plots() {
        let fetched = vec![json!({"kind": "series", "id": "1_A", "name": "P", "plot": "x".repeat(100), "poster": "1_A/p.jpg"})];
        let small: Value = serde_json::from_str(&kept(&fetched, 50)).unwrap();
        assert!(small[0]["plot"].is_null() && small[0]["name"] == "P");
        let whole: Value = serde_json::from_str(&kept(&fetched, LARGEST_LISTING)).unwrap();
        assert_eq!(whole[0]["plot"].as_str().map(str::len), Some(100));
        assert_eq!(poster("1_A/p.jpg"), format!("{IMAGES}1_A/p.jpg?w=400"));
        assert_eq!(poster("https://elsewhere.test/p.jpg"), "https://elsewhere.test/p.jpg?w=400");
    }

    #[test]
    fn the_dates_are_those_published_for_france() {
        let item = json!({"publications": [
            {"countries": [], "fromDate": "2026-12-01T00:00:00Z", "toDate": "2026-12-30T00:00:00Z"},
            {"countries": ["BE", "FR"], "fromDate": "2026-12-05T00:00:00Z", "toDate": "2026-12-20T00:00:00Z"}
        ]});
        assert_eq!(until(&item), date(&json!("2026-12-20T00:00:00Z")));
        let elsewhere =
            json!({"publications": [{"countries": ["BE"], "toDate": "2026-12-30T00:00:00Z"}, {"toDate": "2026-12-10T00:00:00Z"}]});
        assert_eq!(until(&elsewhere), date(&json!("2026-12-30T00:00:00Z")));
    }

    #[test]
    fn a_kind_that_does_not_answer_keeps_the_listing_ten_minutes() {
        let storage = FakeStorage::new();
        let http = FakeHttp::new().on(&kind("MOVIE"), 503, "").on(&kind("TV_SHOW"), 200, &fixture("tv5-assets-TV_SHOW.json"));
        let (series, movies) = listing(&http, &storage);
        assert_eq!((series.len(), movies.len()), (3, 0));
        assert_eq!(storage.value(LISTING_KEY).unwrap().1, Some(PARTIAL_FOR));
    }

    #[test]
    fn no_page_lists_nothing_and_keeps_nothing() {
        let storage = FakeStorage::new();
        let odd = FakeHttp::new().on(
            &kind("*"),
            200,
            r#"{"items": [{"assetId": "a/b", "localized": []}, {"assetId": "1_A", "localized": [{"locale": "en", "title": "X"}]}]}"#,
        );
        assert_eq!(listing(&odd, &storage), (Vec::new(), Vec::new()));
        assert_eq!(listing(&FakeHttp::new(), &storage), (Vec::new(), Vec::new()));
        assert!(storage.value(LISTING_KEY).is_none());
    }

    #[test]
    fn a_programme_lists_its_seasons_and_episodes_in_order() {
        let http = FakeHttp::new().on(&seasons("107530128_74079A"), 200, &fixture("tv5-seasons-107530128_74079A.json"));
        let episodes = episodes(&http, "tv5:107530128_74079A").unwrap();
        let numbers: Vec<(Option<i64>, Option<i64>, &str)> = episodes.iter().map(|e| (e.season, e.number, e.title.as_str())).collect();
        assert_eq!(
            numbers,
            [
                (Some(1), Some(1), "Majorque (1)"),
                (Some(1), Some(2), "Majorque (2)"),
                (Some(2), Some(1), "Pays-Bas (1)"),
                (Some(2), Some(2), "Pays-Bas (2)")
            ]
        );
        assert_eq!(episodes[0].stream, "tv5:107520937_74079A");
        assert!(episodes[0].thumbnail.as_deref().is_some_and(|t| t.ends_with("?w=400")));
        assert!(episodes[0].duration.is_some() && episodes[0].aired.is_some() && episodes[0].available_until.is_some());
        assert!(episodes[0].plot.is_some());
        assert!(http.urls()[0].contains("includeEpisodes=true"));
    }

    #[test]
    fn seasons_sharing_a_number_are_numbered_by_position() {
        let http = FakeHttp::new().on(&seasons("106753939_74079A"), 200, &fixture("tv5-seasons-106753939_74079A.json"));
        let numbers: Vec<(Option<i64>, Option<i64>)> =
            episodes(&http, "tv5:106753939_74079A").unwrap().iter().map(|e| (e.season, e.number)).collect();
        assert_eq!(
            numbers,
            [(Some(1), Some(12)), (Some(1), Some(13)), (Some(2), Some(23)), (Some(2), Some(24)), (Some(3), Some(17)), (Some(3), Some(18))]
        );
    }

    #[test]
    fn an_empty_season_is_left_out() {
        let http = FakeHttp::new().on(&seasons("106752536_74079A"), 200, &fixture("tv5-seasons-106752536_74079A.json"));
        let numbers: Vec<(Option<i64>, Option<i64>)> =
            episodes(&http, "tv5:106752536_74079A").unwrap().iter().map(|e| (e.season, e.number)).collect();
        assert_eq!(numbers, [(Some(2025), Some(7)), (Some(2026), Some(7)), (Some(2026), Some(8))]);
    }

    #[test]
    fn a_programme_without_videos_or_an_odd_id_is_an_error() {
        let empty = FakeHttp::new().on(&seasons("1_A"), 200, r#"{"items": [{"season": "1", "episodes": [{"assetId": "../x"}]}]}"#);
        assert!(matches!(episodes(&empty, "tv5:1_A"), Err(Error::BadResponse(m)) if m.contains("no video")));
        assert!(matches!(episodes(&empty, "tv5:../x"), Err(Error::BadResponse(m)) if m.contains("not a TV5Monde Plus programme")));
        assert!(matches!(episodes(&empty, "arte:RC-1"), Err(Error::BadResponse(_))));
    }

    #[test]
    fn a_video_plays_its_widevine_dash_with_a_new_anonymous_session() {
        let storage = FakeStorage::new();
        let http = playable();
        let playback = resolve(&http, &storage, "tv5:105879059_74079A").unwrap();
        assert!(playback.url.starts_with("https://vod.tv5mondeplus.com/") && playback.url.ends_with("-idx.ism/.mpd"));
        let drm = playback.drm.unwrap();
        assert_eq!((drm.manifest, drm.certificate, drm.pssh), (Manifest::Dash, None, None));
        let context: Value = serde_json::from_str(&drm.context).unwrap();
        assert_eq!(context, json!({ "service": SERVICE, "asset": FILM, "license": WIDEVINE, "expires": 1_796_811_708 }));
        assert_eq!(storage.value(SESSION_KEY).unwrap(), ("SESSION|d1|WEB".into(), Some(SESSION_FOR), true));
        let sent = http.sent();
        let body: Value = serde_json::from_slice(sent[0].body.as_deref().unwrap()).unwrap();
        assert!(body["deviceId"].as_str().is_some_and(|d| d.len() == 36) && body["device"]["deviceId"] == body["deviceId"]);
        assert!(sent[1].headers.contains(&("Authorization".into(), "Bearer SESSION|d1|WEB".into())));
        resolve(&http, &storage, "tv5:105879059_74079A").unwrap();
        assert_eq!(http.urls().iter().filter(|u| *u == ANONYMOUS).count(), 1);
    }

    #[test]
    fn a_refused_session_is_replaced_once() {
        let storage = FakeStorage::new().with(SESSION_KEY, "old");
        let http = FakeHttp::new()
            .on(ANONYMOUS, 200, &fixture("tv5-anonymous.json"))
            .on(PLAY, 401, r#"{"httpCode": 401, "message": "INVALID_SESSION_TOKEN"}"#)
            .on(PLAY, 200, &fixture("tv5-play-105879059_74079A.json"));
        assert!(resolve(&http, &storage, "tv5:105879059_74079A").is_ok());
        assert_eq!(storage.value(SESSION_KEY).unwrap().0, "SESSION|d1|WEB");
        assert!(http.sent()[0].headers.contains(&("Authorization".into(), "Bearer old".into())));
    }

    #[test]
    fn an_unplayable_video_is_an_error() {
        let storage = FakeStorage::new().with(SESSION_KEY, "s");
        let at = |asset: &str| format!("{EXPOSURE}entitlement/{asset}/play");
        let http = FakeHttp::new()
            .on(&at("1_A"), 403, r#"{"httpCode": 403, "message": "GEO_BLOCKED"}"#)
            .on(&at("2_A"), 404, r#"{"httpCode": 404, "message": "UNKNOWN_ASSET"}"#)
            .on(&at("3_A"), 502, "<html>")
            .on(&at("4_A"), 200, r#"{"formats": [{"format": "HLS", "drm": {"com.apple.fps": {}}, "mediaLocator": "x"}]}"#)
            .on(&at("5_A"), 200, r#"{"formats": [{"format": "DASH", "drm": {"com.widevine.alpha": {}}}]}"#)
            .on(&at("6_A"), 200, "not json");
        assert!(
            matches!(resolve(&http, &storage, "tv5:1_A"), Err(Error::BadResponse(m)) if m.contains("does not offer this video in your country"))
        );
        assert!(
            matches!(resolve(&http, &storage, "tv5:2_A"), Err(Error::BadResponse(m)) if m == "TV5Monde Plus cannot play 2_A: UNKNOWN_ASSET")
        );
        assert_eq!(resolve(&http, &storage, "tv5:3_A"), Err(Error::Http(502)));
        assert!(matches!(resolve(&http, &storage, "tv5:4_A"), Err(Error::BadResponse(m)) if m.contains("no Widevine stream")));
        assert!(matches!(resolve(&http, &storage, "tv5:5_A"), Err(Error::BadResponse(m)) if m.contains("no stream")));
        assert!(matches!(resolve(&http, &storage, "tv5:6_A"), Err(Error::BadResponse(_))));
        assert!(matches!(resolve(&http, &storage, "tv5:a/b"), Err(Error::BadResponse(m)) if m.contains("not a TV5Monde Plus video")));
        let no_session = FakeHttp::new().on(ANONYMOUS, 200, "{}");
        assert!(
            matches!(resolve(&no_session, &FakeStorage::new(), "tv5:1_A"), Err(Error::BadResponse(m)) if m.contains("no anonymous session"))
        );
        assert!(owns("tv5:1_A") && !owns("arte:1-A"));
    }

    fn license_request(context: &Value) -> LicenseRequest {
        LicenseRequest {
            kind: LicenseKind::Request,
            challenge: vec![8, 1],
            url: "https://vod.test/a.mpd".into(),
            context: context.to_string(),
        }
    }

    const NOW: u64 = 1_000_000;

    fn context(expires: u64) -> Value {
        json!({ "service": SERVICE, "asset": FILM, "license": WIDEVINE, "expires": expires })
    }

    #[test]
    fn the_license_goes_to_the_playback_address() {
        let http = FakeHttp::new().on(WIDEVINE, 200, "LICENSE");
        let request = license_request(&context(NOW + 3600));
        assert_eq!(license(&http, &FakeStorage::new(), &request, NOW).unwrap(), b"LICENSE");
        assert_eq!(http.sent().len(), 1);
        let sent = &http.sent()[0];
        assert_eq!((sent.body.as_deref().unwrap(), sent.headers[0].1.as_str()), (&[8u8, 1][..], "application/octet-stream"));
    }

    #[test]
    fn an_ended_token_is_replaced_before_asking() {
        let fresh = WIDEVINE.replace("JWT", "FRESH");
        let play = fixture("tv5-play-105879059_74079A.json").replace("ls_session=JWT", "ls_session=FRESH");
        let http = FakeHttp::new().on(PLAY, 200, &play).on(&fresh, 200, "LICENSE");
        let storage = FakeStorage::new().with(SESSION_KEY, "s");
        assert_eq!(license(&http, &storage, &license_request(&context(NOW + 30)), NOW).unwrap(), b"LICENSE");
        assert_eq!(http.urls(), [PLAY.to_string(), fresh]);
    }

    #[test]
    fn a_malformed_message_is_not_asked_again() {
        let http = FakeHttp::new().on(WIDEVINE, 403, r#"{"httpCode": 403, "message": "LICENSE_REQUEST_PARSE_ERROR"}"#).on(
            PLAY,
            200,
            &fixture("tv5-play-105879059_74079A.json"),
        );
        let request = license_request(&context(NOW + 3600));
        assert!(matches!(
            license(&http, &FakeStorage::new().with(SESSION_KEY, "s"), &request, NOW),
            Err(Error::BadResponse(m)) if m == "TV5Monde Plus refused the license: LICENSE_REQUEST_PARSE_ERROR"
        ));
        assert_eq!(http.urls(), [WIDEVINE]);
    }

    #[test]
    fn a_refused_license_address_is_replaced_by_a_fresh_play() {
        let fresh = WIDEVINE.replace("JWT", "FRESH");
        let play = fixture("tv5-play-105879059_74079A.json").replace("ls_session=JWT", "ls_session=FRESH");
        let http = FakeHttp::new().on(WIDEVINE, 401, r#"{"message": "unauthorized"}"#).on(PLAY, 200, &play).on(&fresh, 200, "LICENSE");
        let request = license_request(&json!({ "service": SERVICE, "asset": FILM, "license": WIDEVINE }));
        assert_eq!(license(&http, &FakeStorage::new().with(SESSION_KEY, "s"), &request, NOW).unwrap(), b"LICENSE");
        let refused = FakeHttp::new().on(WIDEVINE, 403, r#"{"message": "Widevine license generation failed"}"#).on(
            PLAY,
            200,
            &fixture("tv5-play-105879059_74079A.json"),
        );
        assert!(matches!(
            license(&refused, &FakeStorage::new().with(SESSION_KEY, "s"), &request, NOW),
            Err(Error::BadResponse(m)) if m == "TV5Monde Plus refused the license: Widevine license generation failed"
        ));
        let odd = license_request(&json!({ "service": SERVICE, "asset": FILM, "license": "https://elsewhere.test/" }));
        assert!(
            matches!(license(&http, &FakeStorage::new(), &odd, NOW), Err(Error::BadResponse(m)) if m.contains("not a TV5Monde Plus playback"))
        );
    }
}
