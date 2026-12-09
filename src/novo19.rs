//! Novo19's replays, from its own platform (Ouest-France's, run by Red Bee Media): its series and magazines as
//! series, their seasons' videos as episodes, its films and documentaries as movies. An anonymous session gets each
//! video: clear HLS for some, Widevine DASH for the others, whose licenses `license` relays.

use serde_json::{Value, json};

use crate::host::{Http, Request, Response, Storage, encode, random_uuid};
use crate::model::{Drm, Episode, Error, LicenseRequest, Manifest, Movie, Playback, Series};

const PAGES: &str = "https://novo19-bff.ouest-france.fr/api/1/public/frontends/web/pages/";
const EXPOSURE: &str = "https://exposure.api.redbee.live/v2/customer/OuestFrance/businessunit/novoplus/";
const LICENSE: &str = "https://exposure.api.redbee.live/v2/license/customer/OuestFrance/businessunit/novoplus/widevine?";
/// The catalogue's rails: documentaries and magazines, series, entertainment, films, Brut's selection; then sport.
const CATALOGUE: &[&str] = &["categories", "sport"];
const WIDEVINE: &str = "com.widevine.alpha";
pub const SERVICE: &str = "novo19";
const GROUP: &str = "Novo19";
const PREFIX: &str = "novo19:";
const LISTING_KEY: &str = "novo19:listing";
const SESSION_KEY: &str = "novo19:session";
const LISTING_FOR: u32 = 6 * 3600;
const PARTIAL_FOR: u32 = 10 * 60;
const SESSION_FOR: u32 = 24 * 3600;

/// The series and movies of Novo19's catalogue, kept six hours, or ten minutes when a rail did not answer. Nothing
/// when none answers: Novo19's replays then stay out of the catalog.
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
                available_until: None,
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

/// Every series and movie of the catalogue pages' rails, once each, trimmed to what the catalog shows, and whether
/// every page and rail answered. A rail is read whole, from its "see more" page.
fn fetch(http: &impl Http) -> (Vec<Value>, bool) {
    let mut found: Vec<Value> = Vec::new();
    let mut rails: Vec<String> = Vec::new();
    let mut complete = true;
    for page in CATALOGUE {
        let Ok(answer) = http.json(&Request::get(format!("{PAGES}by-path/{page}"))) else {
            complete = false;
            continue;
        };
        for rail in answer["page"]["rails"].as_array().into_iter().flatten() {
            let Some(id) = rail["id"].as_str().filter(|id| rail["type"] == "CAROUSEL" && is_id(id) && !rails.iter().any(|r| r == id))
            else {
                continue;
            };
            rails.push(id.into());
            let Ok(tiles) = http.json(&Request::get(format!("{PAGES}BFF%7Crail-see-more,rail,{page},{id}/sections/mosaic/tiles"))) else {
                complete = false;
                continue;
            };
            for tile in tiles["tiles"].as_array().into_iter().flatten() {
                let kind = match tile["source"]["type"].as_str() {
                    Some("TV_SHOW") => "series",
                    Some("MOVIE") => "movie",
                    _ => continue,
                };
                let Some(id) = tile["source"]["id"].as_str().filter(|id| is_id(id)) else { continue };
                if found.iter().any(|f| f["id"] == id) {
                    continue;
                }
                found.push(json!({
                    "kind": kind, "id": id, "name": tile["title"], "poster": tile["thumbnail"]["src"],
                    "plot": tile["description"], "duration": tile["duration"],
                }));
            }
        }
    }
    (found, complete)
}

/// The videos of a series, every season whole, in season then episode order.
pub fn episodes(http: &impl Http, series: &str) -> Result<Vec<Episode>, Error> {
    let id = series.strip_prefix(PREFIX).filter(|id| is_id(id)).ok_or_else(|| bad(&format!("not a series: {series}")))?;
    let page = http.json(&Request::get(format!("{PAGES}by-path/details/{}", encode(id))))?;
    let page = &page["page"];
    let Some(id) = page["id"].as_str().filter(|id| page["content"]["type"] == "SERIE" && is_id(id)) else {
        return Err(bad(&format!("{series} is not a series")));
    };
    let mut episodes: Vec<Episode> = Vec::new();
    for rail in page["rails"].as_array().into_iter().flatten() {
        let Some(season) = rail["id"].as_str().filter(|r| *r != "reco" && is_id(r)) else { continue };
        let tiles = http.json(&Request::get(format!("{PAGES}BFF%7Cseason-see-more,serie,{id},{season}/sections/mosaic/tiles")))?;
        for tile in tiles["tiles"].as_array().into_iter().flatten() {
            let Some(video) = tile["source"]["id"].as_str().filter(|v| tile["type"] == "EPISODE" && is_id(v)) else { continue };
            if episodes.iter().any(|e| e.id == video) {
                continue;
            }
            let (season, number) = numbers(tile["subtitle"].as_str().unwrap_or_default());
            let text = |name: &str| tile[name].as_str().map(str::to_string);
            episodes.push(Episode {
                id: video.into(),
                title: text("title").unwrap_or_default(),
                season,
                number,
                stream: format!("{PREFIX}{video}"),
                plot: text("description"),
                aired: None,
                duration: tile["duration"].as_u64().and_then(|d| u32::try_from(d).ok()),
                thumbnail: tile["thumbnail"]["src"].as_str().map(str::to_string),
                available_until: None,
            });
        }
    }
    if episodes.is_empty() {
        return Err(bad(&format!("no video of {series}")));
    }
    episodes.sort_by_key(|e| (e.season.unwrap_or(i64::MAX), e.number.unwrap_or(i64::MAX)));
    Ok(episodes)
}

/// The season and episode of a subtitle such as `S2E8`.
fn numbers(subtitle: &str) -> (Option<i64>, Option<i64>) {
    let Some((season, episode)) = subtitle.trim().strip_prefix('S').and_then(|s| s.split_once('E')) else { return (None, None) };
    match (season.parse().ok(), episode.parse().ok()) {
        (Some(season), Some(episode)) => (Some(season), Some(episode)),
        _ => (None, None),
    }
}

/// Whether a movie, series or episode is Novo19's.
pub fn owns(id: &str) -> bool {
    id.starts_with(PREFIX)
}

/// A Novo19 video: its clear HLS when it has one, else its Widevine DASH with, in the context, the license URL and
/// its play token.
pub fn resolve(http: &impl Http, storage: &impl Storage, stream: &str) -> Result<Playback, Error> {
    let id = stream.strip_prefix(PREFIX).filter(|id| is_id(id)).ok_or_else(|| bad(&format!("not a video: {stream}")))?;
    let mut answer = entitle(http, &session(http, storage, false)?, id)?;
    if answer.status == 401 {
        answer = entitle(http, &session(http, storage, true)?, id)?;
    }
    let play: Value = serde_json::from_slice(&answer.body).unwrap_or_default();
    if !answer.ok() {
        return Err(bad(play["message"].as_str().unwrap_or(&format!("HTTP {}", answer.status))));
    }
    let formats = play["formats"].as_array().map(Vec::as_slice).unwrap_or_default();
    let located = |f: &Value, kind: &str| f["format"] == kind && f["mediaLocator"].as_str().is_some_and(|u| u.starts_with("https://"));
    if let Some(hls) = formats.iter().find(|f| located(f, "HLS") && f["drm"].as_object().is_none_or(serde_json::Map::is_empty)) {
        return Ok(Playback::direct(hls["mediaLocator"].as_str().unwrap_or_default()));
    }
    let dash = formats
        .iter()
        .find(|f| located(f, "DASH") && f["drm"][WIDEVINE]["licenseServerUrl"].as_str().is_some_and(|u| u.starts_with(LICENSE)))
        .ok_or_else(|| bad(&format!("no stream for {id}")))?;
    let context = json!({ "service": SERVICE, "asset": id, "license": dash["drm"][WIDEVINE]["licenseServerUrl"] }).to_string();
    let drm = Drm { manifest: Manifest::Dash, certificate: None, pssh: None, context };
    Ok(Playback { drm: Some(drm), ..Playback::direct(dash["mediaLocator"].as_str().unwrap_or_default()) })
}

/// Sends the CDM's message to Red Bee's license server, with a fresh play token when the playback's has expired.
pub fn license(http: &impl Http, storage: &impl Storage, request: &LicenseRequest) -> Result<Vec<u8>, Error> {
    let context: Value = serde_json::from_str(&request.context).unwrap_or_default();
    let (Some(asset), Some(url)) = (context["asset"].as_str(), context["license"].as_str().filter(|u| u.starts_with(LICENSE))) else {
        return Err(bad(&format!("not a Novo19 playback: {}", request.url)));
    };
    let mut response = post(http, url, &request.challenge)?;
    let unreadable = String::from_utf8_lossy(&response.body).contains("SIGNED_MESSAGE");
    if matches!(response.status, 400 | 401 | 403) && !unreadable {
        let fresh = resolve(http, storage, &format!("{PREFIX}{asset}"))?.drm.map(|d| d.context).unwrap_or_default();
        let fresh: Value = serde_json::from_str(&fresh).unwrap_or_default();
        let fresh = fresh["license"].as_str().ok_or_else(|| bad(&format!("{asset} is no longer protected: play it again")))?;
        response = post(http, fresh, &request.challenge)?;
    }
    if response.ok() {
        return Ok(response.body);
    }
    let refusal: Value = serde_json::from_slice(&response.body).unwrap_or_default();
    Err(bad(&format!("the license server refused: {}", refusal["message"].as_str().unwrap_or(&response.status.to_string()))))
}

fn post(http: &impl Http, url: &str, challenge: &[u8]) -> Result<Response, Error> {
    http.send(&Request::post(url, challenge.to_vec()).header("Content-Type", "application/octet-stream"))
}

/// An anonymous session, kept a day; a new one when `fresh`.
fn session(http: &impl Http, storage: &impl Storage, fresh: bool) -> Result<String, Error> {
    if let Some(kept) = storage.get(SESSION_KEY).filter(|_| !fresh) {
        return Ok(kept);
    }
    let body = json!({ "device": { "name": "Browser", "type": "WEB" }, "deviceId": random_uuid()? });
    let answer = http.json(
        &Request::post(format!("{EXPOSURE}auth/anonymous"), body.to_string().into_bytes())
            .header("Content-Type", "application/json")
            .header("Accept", "application/json"),
    )?;
    let token = answer["sessionToken"].as_str().filter(|t| !t.is_empty()).ok_or_else(|| bad("no anonymous session"))?;
    let _ = storage.set(SESSION_KEY, token, Some(SESSION_FOR), true);
    Ok(token.into())
}

fn entitle(http: &impl Http, session: &str, id: &str) -> Result<Response, Error> {
    let url = format!("{EXPOSURE}entitlement/{}/play", encode(id));
    http.send(&Request::get(url).header("Authorization", &format!("Bearer {session}")).header("Accept", "application/json"))
}

/// A Red Bee asset id: `OF-00001954-05-0014_565BFFb`, `ma-vie-dans-3m2_565BFFb`.
fn is_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 96 && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

fn bad(what: &str) -> Error {
    Error::BadResponse(format!("Novo19: {what}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::LicenseKind;
    use crate::testing::{FakeHttp, FakeStorage, fixture};

    const FILMS: &str = "c3a3337e-7de1-4999-bed9-522aa70b172b";
    const PODCASTS: &str = "61ab6391-408b-42f2-9448-bc409196a2a7";
    const BRUT: &str = "6d666a9f-0363-4e36-ab0b-13cc3ed02edf";
    const CYCLING: &str = "cb7bdfea-0cd9-4298-9682-6404368cf916";
    const CHRONO: &str = "5bb49c40-d48a-44de-8256-48fa259ad8b3_565BFFb";
    const EPISODE: &str = "OF-00001954-05-0014_565BFFb";
    const AIRBUS: &str = "OF-00000778-00-0000_565BFFb";
    const EMPTY: &str = r#"{"tiles": []}"#;

    fn rail(page: &str, id: &str) -> String {
        format!("{PAGES}BFF%7Crail-see-more,rail,{page},{id}/sections/mosaic/tiles")
    }

    fn season(id: &str) -> String {
        format!("{PAGES}BFF%7Cseason-see-more,serie,{CHRONO},{id}/sections/mosaic/tiles")
    }

    fn catalogue(sport: (u16, &str)) -> FakeHttp {
        FakeHttp::new()
            .on(&format!("{PAGES}by-path/categories"), 200, &fixture("novo19-page-categories.json"))
            .on(&format!("{PAGES}by-path/sport"), sport.0, sport.1)
            .on(&rail("categories", FILMS), 200, &fixture("novo19-rail-films.json"))
            .on(&rail("categories", PODCASTS), 200, &fixture("novo19-rail-podcasts.json"))
            .on(&rail("categories", BRUT), 200, &fixture("novo19-rail-brut.json"))
            .on(&rail("sport", CYCLING), 200, &fixture("novo19-rail-sport-episodes.json"))
            .on(&format!("{PAGES}BFF*"), 200, EMPTY)
    }

    fn chrono() -> FakeHttp {
        FakeHttp::new()
            .on(&format!("{PAGES}by-path/details/{CHRONO}"), 200, &fixture("novo19-details-chrono.json"))
            .on(&season("f6201569-748e-42f2-82aa-7821f29d76a4_565BFFb"), 200, EMPTY)
            .on(&season("f62094b9-20c6-461d-b16c-5e88f219e0c0_565BFFb"), 200, &fixture("novo19-season-chrono-1.json"))
            .on(&season("5bb2306c-d122-4093-8c59-5efc95941396_565BFFb"), 200, &fixture("novo19-season-chrono-2.json"))
    }

    fn entitlement(id: &str) -> String {
        format!("{EXPOSURE}entitlement/{id}/play")
    }

    fn anonymous(http: FakeHttp) -> FakeHttp {
        http.on(&format!("{EXPOSURE}auth/anonymous"), 200, &fixture("novo19-anonymous.json"))
    }

    fn license_request(context: &Value) -> LicenseRequest {
        LicenseRequest {
            kind: LicenseKind::Request,
            challenge: b"challenge".to_vec(),
            url: "https://cdn/vod.mpd".into(),
            context: context.to_string(),
        }
    }

    fn widevine_context() -> Value {
        let playback = resolve(
            &anonymous(FakeHttp::new()).on(&entitlement(EPISODE), 200, &fixture("novo19-play-widevine.json")),
            &FakeStorage::new(),
            &format!("{PREFIX}{EPISODE}"),
        )
        .unwrap();
        serde_json::from_str(&playback.drm.unwrap().context).unwrap()
    }

    #[test]
    fn lists_the_series_and_movies_of_every_rail_once() {
        let storage = FakeStorage::new();
        let (series, movies) = listing(&catalogue((200, &fixture("novo19-page-sport.json"))), &storage);
        let ids: Vec<&str> = series.iter().map(|s| s.id.as_str()).collect();
        assert_eq!(ids, ["novo19:florent-layden_565BFFb", "novo19:les-docs-d-alsene_565BFFb"]);
        assert_eq!(series[0].name, "Florent Ladeyn, chef local");
        assert_eq!(series[0].group.as_deref(), Some("Novo19"));
        assert!(series[0].poster.as_deref().unwrap().starts_with("https://"));
        let names: Vec<&str> = movies.iter().map(|m| m.name.as_str()).collect();
        assert_eq!(names.len(), 4);
        assert_eq!(movies[0].id, "novo19:OF-00000068-00-0000_565BFFb");
        assert_eq!(movies[0].stream, movies[0].id);
        assert_eq!(movies[0].name, "Pourquoi je vis");
        assert_eq!(movies[0].duration, Some(5632));
        assert!(movies[0].plot.as_deref().unwrap().starts_with("Décembre 2004"));
        assert_eq!(movies.iter().filter(|m| m.id == "novo19:Coupable-d-aimer_565BFFb").count(), 1);
        let (kept, ttl, persist) = storage.value(LISTING_KEY).unwrap();
        assert_eq!((ttl, persist), (Some(LISTING_FOR), true));
        assert_eq!(serde_json::from_str::<Vec<Value>>(&kept).unwrap().len(), 6);
    }

    #[test]
    fn a_page_that_does_not_answer_keeps_the_listing_ten_minutes() {
        let storage = FakeStorage::new();
        let (series, movies) = listing(&catalogue((503, "")), &storage);
        assert_eq!((series.len(), movies.len()), (2, 4));
        assert_eq!(storage.value(LISTING_KEY).unwrap().1, Some(PARTIAL_FOR));
    }

    #[test]
    fn a_rail_that_does_not_answer_keeps_the_listing_ten_minutes() {
        let http = FakeHttp::new()
            .on(&format!("{PAGES}by-path/categories"), 200, &fixture("novo19-page-categories.json"))
            .on(&format!("{PAGES}by-path/sport"), 503, "")
            .on(&rail("categories", FILMS), 200, &fixture("novo19-rail-films.json"));
        let storage = FakeStorage::new();
        let (_, movies) = listing(&http, &storage);
        assert_eq!(movies.len(), 3);
        assert_eq!(storage.value(LISTING_KEY).unwrap().1, Some(PARTIAL_FOR));
    }

    #[test]
    fn nothing_answering_keeps_nothing() {
        let storage = FakeStorage::new();
        assert_eq!(listing(&FakeHttp::new(), &storage), (Vec::new(), Vec::new()));
        assert_eq!(storage.value(LISTING_KEY), None);
    }

    #[test]
    fn a_kept_listing_is_read_without_asking() {
        let kept =
            r#"[{"kind":"series","id":"a_565BFFb","name":"A"},{"kind":"movie","id":"b_565BFFb","name":"B"},{"kind":"movie","id":"c"}]"#;
        let http = FakeHttp::new();
        let (series, movies) = listing(&http, &FakeStorage::new().with(LISTING_KEY, kept));
        assert_eq!((series[0].id.as_str(), movies[0].id.as_str(), movies.len()), ("novo19:a_565BFFb", "novo19:b_565BFFb", 1));
        assert_eq!(http.urls(), Vec::<String>::new());
    }

    #[test]
    fn lists_every_season_in_order_skipping_the_empty_ones_and_the_recommendations() {
        let http = chrono();
        let episodes = episodes(&http, &format!("{PREFIX}{CHRONO}")).unwrap();
        let numbers: Vec<(Option<i64>, Option<i64>)> = episodes.iter().map(|e| (e.season, e.number)).collect();
        assert_eq!(numbers, [(Some(1), Some(1)), (Some(1), Some(2)), (Some(2), Some(7)), (Some(2), Some(8))]);
        let last = &episodes[3];
        assert_eq!(last.id, "OF-00002080-02-0008_565BFFb");
        assert_eq!(last.stream, "novo19:OF-00002080-02-0008_565BFFb");
        assert_eq!(last.title, "Affaire Laetitia Delécluse : Emprise mortelle");
        assert_eq!(last.duration, Some(2772));
        assert!(last.thumbnail.as_deref().unwrap().starts_with("https://"));
        assert!(last.plot.is_some());
        assert!(!http.urls().iter().any(|u| u.contains("reco")));
    }

    #[test]
    fn a_series_without_video_or_a_movie_has_no_episode() {
        let empty = FakeHttp::new().on(&format!("{PAGES}by-path/details/{CHRONO}"), 200, &fixture("novo19-details-chrono.json")).on(
            &format!("{PAGES}BFF*"),
            200,
            &fixture("novo19-rail-sport-episodes.json").replace("EPISODE", "CLIP"),
        );
        assert!(matches!(episodes(&empty, &format!("{PREFIX}{CHRONO}")), Err(Error::BadResponse(m)) if m.contains("no video")));
        let movie = FakeHttp::new().on(
            &format!("{PAGES}by-path/details/{AIRBUS}"),
            200,
            r#"{"page":{"id":"BFF|asset-details","content":{"type":"VOD"}}}"#,
        );
        assert!(matches!(episodes(&movie, &format!("{PREFIX}{AIRBUS}")), Err(Error::BadResponse(m)) if m.contains("not a series")));
        assert!(episodes(&FakeHttp::new(), "novo19:../x").is_err());
        assert!(episodes(&FakeHttp::new(), "arte:RC-1").is_err());
    }

    #[test]
    fn a_season_that_does_not_answer_fails_the_series() {
        let http = FakeHttp::new().on(&format!("{PAGES}by-path/details/{CHRONO}"), 200, &fixture("novo19-details-chrono.json"));
        assert!(episodes(&http, &format!("{PREFIX}{CHRONO}")).is_err());
    }

    #[test]
    fn reads_season_and_episode_from_the_subtitle() {
        assert_eq!(numbers("S2E8"), (Some(2), Some(8)));
        assert_eq!(numbers(" S10E112 "), (Some(10), Some(112)));
        assert_eq!(numbers("Bonus"), (None, None));
        assert_eq!(numbers("SxE1"), (None, None));
        assert_eq!(numbers(""), (None, None));
    }

    #[test]
    fn owns_its_prefix_only() {
        assert!(owns("novo19:OF-1_565BFFb"));
        assert!(!owns("arte:RC-1"));
    }

    #[test]
    fn a_clear_video_plays_its_hls_with_a_new_anonymous_session() {
        let http = anonymous(FakeHttp::new()).on(&entitlement(AIRBUS), 200, &fixture("novo19-play-clear.json"));
        let storage = FakeStorage::new();
        let playback = resolve(&http, &storage, &format!("{PREFIX}{AIRBUS}")).unwrap();
        assert!(playback.url.ends_with("/vod-idx.ism/.m3u8"));
        assert_eq!((playback.drm, playback.relay), (None, None));
        let sent = http.sent();
        let body: Value = serde_json::from_slice(sent[0].body.as_deref().unwrap()).unwrap();
        assert_eq!(body["device"]["type"], "WEB");
        assert_eq!(body["deviceId"].as_str().unwrap().len(), 36);
        assert!(sent[1].headers.contains(&("Authorization".into(), "Bearer anonymous-session-token".into())));
        assert_eq!(storage.value(SESSION_KEY), Some(("anonymous-session-token".into(), Some(SESSION_FOR), true)));
    }

    #[test]
    fn a_protected_video_plays_its_widevine_dash() {
        let http = FakeHttp::new().on(&entitlement(EPISODE), 200, &fixture("novo19-play-widevine.json"));
        let playback = resolve(&http, &FakeStorage::new().with(SESSION_KEY, "kept"), &format!("{PREFIX}{EPISODE}")).unwrap();
        assert!(playback.url.ends_with("/vod-idx.ism/.mpd"));
        let drm = playback.drm.unwrap();
        assert_eq!((drm.manifest, drm.certificate, drm.pssh), (Manifest::Dash, None, None));
        let context: Value = serde_json::from_str(&drm.context).unwrap();
        assert_eq!((context["service"].as_str(), context["asset"].as_str()), (Some(SERVICE), Some(EPISODE)));
        assert!(context["license"].as_str().unwrap().starts_with(LICENSE));
        assert!(context["license"].as_str().unwrap().ends_with("&ls_session=play-token"));
        assert_eq!(http.urls(), [entitlement(EPISODE)]);
    }

    #[test]
    fn a_refused_kept_session_is_replaced_once() {
        let http = anonymous(FakeHttp::new()).on(&entitlement(AIRBUS), 401, r#"{"message":"INVALID_SESSION_TOKEN"}"#).on(
            &entitlement(AIRBUS),
            200,
            &fixture("novo19-play-clear.json"),
        );
        let storage = FakeStorage::new().with(SESSION_KEY, "stale");
        assert!(resolve(&http, &storage, &format!("{PREFIX}{AIRBUS}")).is_ok());
        assert_eq!(storage.value(SESSION_KEY).unwrap().0, "anonymous-session-token");
        assert_eq!(http.urls().len(), 3);
    }

    #[test]
    fn a_refused_video_says_why() {
        let storage = FakeStorage::new().with(SESSION_KEY, "kept");
        let gone = FakeHttp::new().on(&entitlement(AIRBUS), 404, r#"{"httpCode":404,"message":"UNKNOWN_ASSET"}"#);
        assert_eq!(resolve(&gone, &storage, &format!("{PREFIX}{AIRBUS}")), Err(Error::BadResponse("Novo19: UNKNOWN_ASSET".into())));
        let down = FakeHttp::new().on(&entitlement(AIRBUS), 503, "");
        assert_eq!(resolve(&down, &storage, &format!("{PREFIX}{AIRBUS}")), Err(Error::BadResponse("Novo19: HTTP 503".into())));
        let none = FakeHttp::new().on(
            &entitlement(AIRBUS),
            200,
            r#"{"formats":[{"format":"SMOOTHSTREAMING","mediaLocator":"https://x/Manifest"}]}"#,
        );
        assert!(matches!(resolve(&none, &storage, &format!("{PREFIX}{AIRBUS}")), Err(Error::BadResponse(m)) if m.contains("no stream")));
        assert!(resolve(&FakeHttp::new(), &storage, "novo19:a/b").is_err());
    }

    #[test]
    fn no_anonymous_session_is_an_error() {
        let http = FakeHttp::new().on(&format!("{EXPOSURE}auth/anonymous"), 200, "{}");
        assert!(
            matches!(resolve(&http, &FakeStorage::new(), &format!("{PREFIX}{AIRBUS}")), Err(Error::BadResponse(m)) if m.contains("session"))
        );
    }

    #[test]
    fn relays_the_cdm_message_to_the_license_server() {
        let context = widevine_context();
        let http = FakeHttp::new().on(context["license"].as_str().unwrap(), 200, "license");
        assert_eq!(license(&http, &FakeStorage::new(), &license_request(&context)).unwrap(), b"license");
        let sent = &http.sent()[0];
        assert_eq!(sent.body.as_deref(), Some(&b"challenge"[..]));
        assert!(sent.headers.contains(&("Content-Type".into(), "application/octet-stream".into())));
    }

    #[test]
    fn an_expired_play_token_is_renewed_once() {
        let context = widevine_context();
        let http = FakeHttp::new()
            .on(&format!("{LICENSE}*"), 400, r#"{"httpCode":400,"message":"Invalid play token"}"#)
            .on(&format!("{LICENSE}*"), 200, "license")
            .on(&entitlement(EPISODE), 200, &fixture("novo19-play-widevine.json"));
        let storage = FakeStorage::new().with(SESSION_KEY, "kept");
        assert_eq!(license(&http, &storage, &license_request(&context)).unwrap(), b"license");
        assert_eq!(http.urls().len(), 3);
    }

    #[test]
    fn a_token_refused_with_403_is_renewed_and_a_video_now_clear_says_so() {
        let context = widevine_context();
        let http = FakeHttp::new()
            .on(&format!("{LICENSE}*"), 403, r#"{"httpCode":403,"message":"Expired play token"}"#)
            .on(&format!("{LICENSE}*"), 200, "license")
            .on(&entitlement(EPISODE), 200, &fixture("novo19-play-widevine.json"));
        let storage = FakeStorage::new().with(SESSION_KEY, "kept");
        assert_eq!(license(&http, &storage, &license_request(&context)).unwrap(), b"license");
        let clear = FakeHttp::new().on(&format!("{LICENSE}*"), 401, "").on(&entitlement(EPISODE), 200, &fixture("novo19-play-clear.json"));
        let error = license(&clear, &storage, &license_request(&context)).unwrap_err();
        assert!(matches!(error, Error::BadResponse(m) if m.contains("no longer protected")));
    }

    #[test]
    fn a_refused_challenge_says_why() {
        let context = widevine_context();
        let refusal = r#"{"httpCode":403,"message":"Widevine license generation failed (SIGNED_MESSAGE_PARSE_ERROR)"}"#;
        let http = FakeHttp::new().on(context["license"].as_str().unwrap(), 403, refusal);
        let error = license(&http, &FakeStorage::new(), &license_request(&context)).unwrap_err();
        assert!(matches!(error, Error::BadResponse(m) if m.contains("SIGNED_MESSAGE_PARSE_ERROR")));
        let silent = FakeHttp::new().on(context["license"].as_str().unwrap(), 500, "");
        assert!(
            matches!(license(&silent, &FakeStorage::new(), &license_request(&context)), Err(Error::BadResponse(m)) if m.ends_with("500"))
        );
    }

    #[test]
    fn a_foreign_context_is_not_relayed() {
        let http = FakeHttp::new();
        let foreign = json!({ "service": SERVICE, "asset": EPISODE, "license": "https://elsewhere/widevine" });
        assert!(license(&http, &FakeStorage::new(), &license_request(&foreign)).is_err());
        assert!(license(&http, &FakeStorage::new(), &license_request(&json!({ "service": SERVICE }))).is_err());
        assert_eq!(http.urls(), Vec::<String>::new());
    }
}
