//! TF1+ replays: the programmes tf1.fr lists for TF1, TMC, TFX, TF1 Séries Films, LCI and Novo19, their films and TV
//! films as movies and the others as series. A replay is Widevine DASH that mediainfo hands out with the signed
//! address its license comes from; most need a TF1+ sign-in, LCI's do not, and TF1's news often does not.

use serde_json::{Value, json};

use crate::catchup::parse_date;
use crate::host::{BROWSER_UA, Http, Request, Storage};
use crate::html;
use crate::model::{Drm, Episode, Error, LicenseRequest, Manifest, Movie, Playback, Series};
use crate::tf1plus;

const SITE: &str = "https://www.tf1.fr";
/// Each channel's tf1.fr slug and name; its `programmes-tv` page lists its programmes.
const CHANNELS: &[(&str, &str)] =
    &[("tf1", "TF1"), ("tmc", "TMC"), ("tfx", "TFX"), ("tf1-series-films", "TF1 Séries Films"), ("lci", "LCI"), ("novo19", "Novo19")];
const MOVIES: &[&str] = &["film", "telefilm"];
/// Without `pver`, mediainfo hands out a manifest that answers 404.
const QUERY: &str = "format=dash&pver=5029000";
pub const SERVICE: &str = "tf1";
const PREFIX: &str = "tf1:";
const LISTING_KEY: &str = "tf1:listing";
const LISTING_FOR: u32 = 6 * 3600;
const PARTIAL_FOR: u32 = 10 * 60;

/// The series and movies of the channels' pages, kept six hours, or ten minutes when a page did not answer. Nothing
/// when no page answers: TF1+'s replays then stay out of the catalog.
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
                group: text("group"),
                poster: text("poster"),
                plot: text("plot"),
                duration: None,
                available_until: None,
            });
        } else {
            series.push(Series { id: format!("{PREFIX}{id}"), name, group: text("group"), poster: text("poster"), plot: text("plot") });
        }
    }
    (series, movies)
}

/// Each channel's own programmes, once each, trimmed to what the catalog shows, and whether every page answered.
/// A channel's page also shows other channels' programmes and TF1+'s own catalog, which are left out.
fn fetch(http: &impl Http) -> (Vec<Value>, bool) {
    let mut found: Vec<Value> = Vec::new();
    let mut complete = true;
    for (channel, label) in CHANNELS {
        let Ok(page) = http.text(&request(&format!("{SITE}/{channel}/programmes-tv"))) else {
            complete = false;
            continue;
        };
        for program in objects(&page, "Program") {
            let (Some(slug), Some(name)) = (program["slug"].as_str().filter(|s| is_slug(s)), program["name"].as_str()) else {
                continue;
            };
            let id = format!("{channel}/{slug}");
            if program["mainChannel"]["slug"] != *channel || found.iter().any(|f| f["id"] == id) {
                continue;
            }
            let movie = program["typologyDetails"]["slug"].as_str().is_some_and(|t| MOVIES.contains(&t));
            let decoration = &program["decoration"];
            found.push(json!({
                "kind": if movie { "movie" } else { "series" }, "id": id, "name": name, "group": label,
                "poster": image(&decoration["portrait"]), "plot": decoration["description"],
            }));
        }
    }
    (found, complete)
}

/// The free replays of a programme's replay page, newest first: the page lists its seasons in no useful order. Those
/// only TF1+'s paid offers play are left out.
pub fn episodes(http: &impl Http, series: &str) -> Result<Vec<Episode>, Error> {
    let (channel, slug) = program(series).ok_or_else(|| Error::BadResponse(format!("not a TF1+ programme: {series}")))?;
    let mut episodes: Vec<Episode> = replays(http, channel, slug)?
        .iter()
        .filter_map(|video| {
            let id = video["id"].as_str()?;
            let decoration = &video["decoration"];
            let numbered = video["season"].as_i64().filter(|s| *s > 0).zip(video["episode"].as_i64().filter(|e| *e > 0));
            Some(Episode {
                id: id.into(),
                title: decoration["label"].as_str().unwrap_or(slug).trim().into(),
                season: numbered.map(|(season, _)| season),
                number: numbered.map(|(_, number)| number),
                stream: format!("{PREFIX}{id}"),
                plot: decoration["description"].as_str().map(str::to_string),
                aired: date(&video["date"]),
                duration: video["playingInfos"]["duration"].as_u64().and_then(|d| u32::try_from(d).ok()),
                thumbnail: image(&decoration["image"]),
                available_until: None,
            })
        })
        .collect();
    if episodes.is_empty() {
        return Err(Error::BadResponse(format!("TF1+ has no free replay of {series}")));
    }
    episodes.sort_by_key(|e| std::cmp::Reverse(e.aired));
    Ok(episodes)
}

/// The replay videos of a programme's replay page that play on the free offer, once each. tf1.fr sometimes answers a
/// replay page with a 404 or a 5xx once before a 200, so the page is asked again once after either.
fn replays(http: &impl Http, channel: &str, slug: &str) -> Result<Vec<Value>, Error> {
    let replay = request(&format!("{SITE}/{channel}/{slug}/videos/replay"));
    let page = match http.text(&replay) {
        Err(Error::Http(status)) if status == 404 || status >= 500 => http.text(&replay)?,
        page => page?,
    };
    let mut videos: Vec<Value> = Vec::new();
    for video in objects(&page, "Video") {
        let free = video["offers"].as_array().into_iter().flatten().any(|o| o["type"] == "FREE");
        let fresh = video["id"].as_str().is_some_and(is_uuid) && !videos.iter().any(|v| v["id"] == video["id"]);
        if video["type"] == "REPLAY" && video["program"]["slug"] == slug && free && fresh {
            videos.push(video);
        }
    }
    Ok(videos)
}

/// Whether a movie or episode `stream` is a TF1+ replay.
pub fn owns(stream: &str) -> bool {
    stream.starts_with(PREFIX)
}

/// A replay, or a film's newest free replay, as mediainfo hands it out: Widevine DASH whose license `license` gets from the
/// signed address in the context. A replay that needs an account asks the viewer to sign in to TF1+ until they have.
pub fn resolve(http: &impl Http, storage: &impl Storage, stream: &str) -> Result<Playback, Error> {
    let not_ours = || Error::BadResponse(format!("not a TF1+ replay: {stream}"));
    let id = stream.strip_prefix(PREFIX).ok_or_else(not_ours)?;
    let video = if is_uuid(id) {
        id.to_string()
    } else {
        let (channel, slug) = program(stream).ok_or_else(not_ours)?;
        let videos = replays(http, channel, slug)?;
        videos
            .iter()
            .max_by_key(|v| date(&v["date"]))
            .and_then(|v| v["id"].as_str())
            .map(str::to_string)
            .ok_or_else(|| Error::BadResponse(format!("TF1+ has no free replay of {stream}")))?
    };
    let delivery = tf1plus::delivery(http, storage, &video, QUERY)?;
    let url = delivery["url"]
        .as_str()
        .filter(|u| u.starts_with("https://"))
        .ok_or_else(|| Error::BadResponse(format!("TF1+ gave no stream for {video}")))?;
    match delivery["drm"].as_str().filter(|d| !d.is_empty()) {
        None => Ok(Playback { headers: vec![("User-Agent".into(), BROWSER_UA.into())], ..Playback::direct(url) }),
        Some("widevine") => {
            let license = delivery["drms"]
                .as_array()
                .into_iter()
                .flatten()
                .find(|d| d["name"] == "widevine")
                .and_then(|d| d["url"].as_str())
                .filter(|u| is_license(u))
                .ok_or_else(|| Error::BadResponse(format!("TF1+ gave no license server for {video}")))?;
            let context = json!({ "service": SERVICE, "license": license }).to_string();
            Ok(Playback { drm: Some(Drm { manifest: Manifest::Dash, certificate: None, pssh: None, context }), ..Playback::direct(url) })
        }
        Some(other) => Err(Error::BadResponse(format!("TF1+ plays {video} only with {other}"))),
    }
}

/// Sends the CDM's message as is to the signed license address of the playback, and its answer back as is.
pub fn license(http: &impl Http, request: &LicenseRequest) -> Result<Vec<u8>, Error> {
    let context: Value = serde_json::from_str(&request.context).unwrap_or_default();
    let url = context["license"]
        .as_str()
        .filter(|u| is_license(u))
        .ok_or_else(|| Error::BadResponse(format!("not a TF1+ replay: {}", request.url)))?;
    let response = http.send(&Request::post(url, request.challenge.clone()).header("Content-Type", "application/octet-stream"))?;
    if !response.ok() {
        let reason: String = response.text().trim().chars().take(200).collect();
        return Err(Error::BadResponse(format!("TF1+ refused the license ({}): {reason}", response.status)));
    }
    Ok(response.body)
}

/// The objects of type `typename` in a tf1.fr page's flight data, in page order, repeats included.
fn objects(page: &str, typename: &str) -> Vec<Value> {
    let marker = format!("\"__typename\":\"{typename}\"");
    let data = html::flight(page);
    let mut found = Vec::new();
    for row in html::flight_rows(&data).into_iter().filter(|r| r.contains(&marker)) {
        if let Ok(value) = serde_json::from_str::<Value>(row) {
            collect(&value, typename, &mut found);
        }
    }
    found
}

fn collect(value: &Value, typename: &str, found: &mut Vec<Value>) {
    match value {
        Value::Object(fields) => {
            if fields.get("__typename").and_then(Value::as_str) == Some(typename) {
                found.push(value.clone());
            }
            fields.values().for_each(|v| collect(v, typename, found));
        }
        Value::Array(items) => items.iter().for_each(|v| collect(v, typename, found)),
        _ => {}
    }
}

/// The channel and programme slugs of a `tf1:<channel>/<programme>` id.
fn program(id: &str) -> Option<(&str, &str)> {
    let (channel, slug) = id.strip_prefix(PREFIX)?.split_once('/')?;
    (CHANNELS.iter().any(|(c, _)| *c == channel) && is_slug(slug)).then_some((channel, slug))
}

/// A license address of TF1's: `https://<server>.prod.p.tf1.fr/acquire?...`, the server depending on the video.
fn is_license(url: &str) -> bool {
    url.strip_prefix("https://").and_then(|rest| rest.split_once('/')).is_some_and(|(host, path)| {
        host.ends_with(".prod.p.tf1.fr")
            && host.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'.' || b == b'-')
            && path.starts_with("acquire?")
    })
}

fn is_slug(slug: &str) -> bool {
    !slug.is_empty() && slug.len() <= 128 && slug.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

fn is_uuid(id: &str) -> bool {
    id.len() == 36 && id.bytes().enumerate().all(|(i, b)| if matches!(i, 8 | 13 | 18 | 23) { b == b'-' } else { b.is_ascii_hexdigit() })
}

fn image(image: &Value) -> Option<String> {
    image["sourcesWithScales"][0]["url"].as_str().map(str::to_string)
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
    use crate::model::{LicenseKind, Prompt};
    use crate::testing::{FakeHttp, FakeStorage, fixture};
    use crate::tf1plus::tests::{START, signed_in};

    const DNA: &str = "https://www.tf1.fr/tf1/demain-nous-appartient/videos/replay";
    const LOVE_ACTUALLY: &str = "https://www.tf1.fr/tf1/love-actually-949/videos/replay";
    const EPISODE: &str = "aa693203-9f33-4b24-b2ba-9f2afd1fad87";
    const FILM: &str = "c6690499-c568-4405-b98d-b2bf29d5283b";
    const MPD: &str = "https://vod-das.cdn-0.diff.tf1.fr/eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9.redacted.signature/2/USP-0x0/37/39/14603739/ssm/af76b9e460ef58d083d68115a3be59b5c8e7fed06a0adfcf152a4c6020d6e9cb.ism/14603739.mpd";

    fn page(channel: &str) -> String {
        format!("{SITE}/{channel}/programmes-tv")
    }

    fn mediainfo(video: &str) -> String {
        format!("https://mediainfo.tf1.fr/mediainfocombo/{video}?context=MYTF1&{QUERY}")
    }

    fn only_tmc() -> FakeHttp {
        CHANNELS.iter().fold(FakeHttp::new(), |http, (c, _)| {
            if *c == "tmc" { http.on(&page(c), 200, &fixture("tf1-programmes-tv-tmc.html")) } else { http.on(&page(c), 503, "") }
        })
    }

    fn context(playback: &Playback) -> Value {
        serde_json::from_str(&playback.drm.as_ref().unwrap().context).unwrap()
    }

    fn header<'a>(request: &'a Request, name: &str) -> Option<&'a str> {
        request.headers.iter().find(|(k, _)| k.eq_ignore_ascii_case(name)).map(|(_, v)| v.as_str())
    }

    #[test]
    fn lists_each_channels_own_programmes_once_and_its_films_as_movies() {
        let storage = FakeStorage::new();
        let (series, movies) = listing(&only_tmc(), &storage);
        let ids: Vec<&str> = series.iter().map(|s| s.id.as_str()).collect();
        assert_eq!(ids, ["tf1:tmc/quotidien-avec-yann-barthes", "tf1:tmc/mentalist"]);
        assert_eq!(series[0].name, "Quotidien");
        assert_eq!(series[0].group.as_deref(), Some("TMC"));
        assert!(series[0].poster.as_deref().unwrap().starts_with("https://photos.tf1.fr/217/289/"));
        assert!(series[0].plot.as_deref().unwrap().starts_with("Yann Barthès"));
        let films: Vec<(&str, &str)> = movies.iter().map(|m| (m.stream.as_str(), m.name.as_str())).collect();
        assert_eq!(films[0], ("tf1:tmc/the-holiday-676", "The Holiday"));
        assert_eq!(films[1].0, "tf1:tmc/les-biscuits-preferes-du-pere-noel");
        assert_eq!(movies[0].id, movies[0].stream);
        let (_, ttl, persist) = storage.value(LISTING_KEY).unwrap();
        assert_eq!((ttl, persist), (Some(PARTIAL_FOR), true));
    }

    #[test]
    fn a_complete_listing_is_kept_six_hours_and_needs_no_call_after() {
        let storage = FakeStorage::new();
        let http = CHANNELS.iter().fold(FakeHttp::new(), |http, (c, _)| http.on(&page(c), 200, &fixture("tf1-programmes-tv-tmc.html")));
        listing(&http, &storage);
        assert_eq!(storage.value(LISTING_KEY).unwrap().1, Some(LISTING_FOR));
        let (series, movies) = listing(&FakeHttp::new(), &storage);
        assert_eq!((series.len(), movies.len()), (2, 2));
    }

    #[test]
    fn no_page_lists_nothing_and_keeps_nothing() {
        let storage = FakeStorage::new();
        assert_eq!(listing(&FakeHttp::new(), &storage), (Vec::new(), Vec::new()));
        assert!(storage.value(LISTING_KEY).is_none());
        let unreadable = FakeStorage::new().with(LISTING_KEY, r#"[{"id": "tmc/x"}, {"kind": "movie", "name": "y"}]"#);
        assert_eq!(listing(&FakeHttp::new(), &unreadable), (Vec::new(), Vec::new()));
    }

    #[test]
    fn a_programme_lists_its_free_replays_newest_first() {
        let http = FakeHttp::new().on(DNA, 200, &fixture("tf1-replay-demain-nous-appartient.html"));
        let episodes = episodes(&http, "tf1:tf1/demain-nous-appartient").unwrap();
        let ids: Vec<(&str, Option<i64>, Option<i64>)> = episodes.iter().map(|e| (e.id.as_str(), e.season, e.number)).collect();
        assert_eq!(
            ids,
            [
                (EPISODE, Some(1), Some(281)),
                ("7d92809e-c5a5-4a88-92c4-bc230e8e5f3f", Some(1), Some(280)),
                ("0d75eb4c-aacb-42ed-9965-6b1f4381b0c8", Some(1), Some(279))
            ]
        );
        let first = &episodes[0];
        assert_eq!(first.title, "Demain nous appartient du  - Episode 281");
        assert_eq!(first.stream, format!("tf1:{EPISODE}"));
        assert_eq!(first.aired, Some(1_535_736_066));
        assert!(first.duration.is_some() && first.plot.is_some());
        assert!(first.thumbnail.as_deref().unwrap().starts_with("https://photos.tf1.fr/330/186/"));
        assert_eq!(header(&http.sent()[0], "User-Agent"), Some(BROWSER_UA));
    }

    #[test]
    fn replays_are_ordered_by_date_and_numbered_only_with_a_season_and_an_episode() {
        let video = |id: &str, date: &str, season: i64, episode: i64| {
            json!({"__typename": "Video", "id": id, "type": "REPLAY", "date": date, "season": season, "episode": episode,
                "program": {"slug": "jt-20h"}, "offers": [{"type": "FREE"}], "decoration": {"label": " JT "}})
        };
        let items = json!([
            video("00000000-0000-0000-0000-000000000001", "2026-12-01T20:00:00Z", 0, 0),
            video("00000000-0000-0000-0000-000000000002", "2026-12-08T20:00:00Z", 26, 0),
            video("00000000-0000-0000-0000-000000000002", "2026-12-08T20:00:00Z", 26, 0),
            {"__typename": "Video", "id": "00000000-0000-0000-0000-000000000003", "type": "REPLAY", "program": {"slug": "jt-20h"},
                "offers": [{"type": "FREE"}]},
            video("not-a-uuid", "2026-12-09T20:00:00Z", 1, 1),
        ]);
        let body = format!("<script>self.__next_f.push([1,{}])</script>", Value::String(format!("1:{items}\n")));
        let http = FakeHttp::new().on("https://www.tf1.fr/tf1/jt-20h/videos/replay", 200, &body);
        let episodes = episodes(&http, "tf1:tf1/jt-20h").unwrap();
        let listed: Vec<(&str, Option<i64>, &str)> = episodes.iter().map(|e| (&e.id[35..], e.season, e.title.as_str())).collect();
        assert_eq!(listed, [("2", None, "JT"), ("1", None, "JT"), ("3", None, "jt-20h")]);
    }

    #[test]
    fn an_odd_programme_or_one_without_free_replays_is_an_error() {
        let empty = FakeHttp::new().on("https://www.tf1.fr/tmc/x/videos/replay", 200, "<html></html>");
        assert!(matches!(episodes(&empty, "tf1:tmc/x"), Err(Error::BadResponse(m)) if m.contains("no free replay")));
        for odd in ["tf1:tmc/../x", "tf1:m6/x", "tf1:tmc", "arte:RC-1", "tf1:tmc/"] {
            assert!(matches!(episodes(&empty, odd), Err(Error::BadResponse(m)) if m.contains("not a TF1+ programme")), "{odd}");
        }
        assert_eq!(episodes(&FakeHttp::new().on("https://www.tf1.fr/tmc/y/videos/replay", 404, ""), "tf1:tmc/y"), Err(Error::Http(404)));
        let forbidden = FakeHttp::new().on("https://www.tf1.fr/tmc/y/videos/replay", 403, "");
        assert_eq!(episodes(&forbidden, "tf1:tmc/y"), Err(Error::Http(403)));
        assert_eq!(forbidden.sent().len(), 1);
    }

    #[test]
    fn a_replay_page_is_asked_again_once_after_a_404_or_a_5xx() {
        for status in [404, 500, 503] {
            let http = FakeHttp::new().on(DNA, status, "").on(DNA, 200, &fixture("tf1-replay-demain-nous-appartient.html"));
            assert_eq!(episodes(&http, "tf1:tf1/demain-nous-appartient").unwrap().len(), 3, "{status}");
            assert_eq!(http.sent().len(), 2);
        }
        let down = FakeHttp::new().on(DNA, 502, "").on(DNA, 404, "").on(DNA, 200, "");
        assert_eq!(episodes(&down, "tf1:tf1/demain-nous-appartient"), Err(Error::Http(404)));
        assert_eq!(down.sent().len(), 2);
    }

    #[test]
    fn a_signed_in_replay_is_widevine_dash_with_its_signed_license_address() {
        let http = FakeHttp::new().on(&mediainfo(EPISODE), 200, &fixture("tf1-mediainfo-replay.json"));
        let playback = resolve(&http, &signed_in(), &format!("tf1:{EPISODE}")).unwrap();
        assert_eq!(playback.url, MPD);
        let drm = playback.drm.as_ref().unwrap();
        assert_eq!((drm.manifest, drm.certificate.as_ref(), drm.pssh.as_ref()), (Manifest::Dash, None, None));
        let context = context(&playback);
        assert_eq!(context["service"], SERVICE);
        assert!(context["license"].as_str().unwrap().starts_with("https://dgmw.prod.p.tf1.fr/acquire?e=1796822276&id=14603739&"));
        assert_eq!(header(&http.sent()[0], "Authorization"), Some("Bearer t"));
        assert!(playback.headers.is_empty() && playback.relay.is_none());
    }

    #[test]
    fn a_film_plays_its_own_replay() {
        let http = FakeHttp::new().on(LOVE_ACTUALLY, 200, &fixture("tf1-replay-love-actually.html")).on(
            &mediainfo(FILM),
            200,
            &fixture("tf1-mediainfo-replay.json"),
        );
        assert_eq!(resolve(&http, &signed_in(), "tf1:tf1/love-actually-949").unwrap().url, MPD);
        assert_eq!(http.urls(), [LOVE_ACTUALLY.to_string(), mediainfo(FILM)]);
        let gone = FakeHttp::new().on(LOVE_ACTUALLY, 200, "<html></html>");
        assert!(
            matches!(resolve(&gone, &signed_in(), "tf1:tf1/love-actually-949"), Err(Error::BadResponse(m)) if m.contains("no free replay"))
        );
    }

    #[test]
    fn a_film_plays_its_newest_free_replay_whatever_the_page_order() {
        let video = |id: &str, date: &str, offer: &str| {
            json!({"__typename": "Video", "id": id, "type": "REPLAY", "date": date, "program": {"slug": "love-actually-949"},
                "offers": [{"type": offer}]})
        };
        let items = json!([
            video("00000000-0000-0000-0000-000000000001", "2026-11-01T21:00:00Z", "FREE"),
            video("00000000-0000-0000-0000-000000000003", "2026-12-20T21:00:00Z", "PREMIUM"),
            video(FILM, "2026-12-05T21:00:00Z", "FREE"),
            video("00000000-0000-0000-0000-000000000002", "2026-11-20T21:00:00Z", "FREE"),
        ]);
        let body = format!("<script>self.__next_f.push([1,{}])</script>", Value::String(format!("1:{items}\n")));
        let http = FakeHttp::new().on(LOVE_ACTUALLY, 200, &body).on(&mediainfo(FILM), 200, &fixture("tf1-mediainfo-replay.json"));
        assert_eq!(resolve(&http, &signed_in(), "tf1:tf1/love-actually-949").unwrap().url, MPD);
        assert_eq!(http.urls()[1], mediainfo(FILM));
    }

    #[test]
    fn a_replay_asks_the_viewer_to_sign_in_until_they_have() {
        let http = FakeHttp::new().on(&mediainfo(EPISODE), 200, &fixture("tf1-mediainfo-refused.json")).on(
            START,
            200,
            r#"{"device_code":"d","user_code":"1234-5678","interval":5}"#,
        );
        let prompt = resolve(&http, &FakeStorage::new(), &format!("tf1:{EPISODE}"));
        assert!(matches!(prompt, Err(Error::ActionRequired(Prompt { code: Some(c), retry_in: Some(5), .. })) if c == "1234-5678"));
        assert_eq!(header(&http.sent()[0], "Authorization"), None);
    }

    #[test]
    fn a_clear_replay_plays_directly_and_anything_else_is_an_error() {
        let answer = |delivery: &str| FakeHttp::new().on(&mediainfo(EPISODE), 200, &format!(r#"{{"delivery":{delivery}}}"#));
        let play = |delivery: &str| resolve(&answer(delivery), &signed_in(), &format!("tf1:{EPISODE}"));
        let clear = play(r#"{"code":200,"drm":null,"url":"https://a.test/v.mpd"}"#).unwrap();
        assert_eq!((clear.url.as_str(), clear.drm), ("https://a.test/v.mpd", None));
        assert_eq!(clear.headers, [("User-Agent".to_string(), BROWSER_UA.to_string())]);
        let refused = |delivery: &str| match play(delivery) {
            Err(Error::BadResponse(m)) => m,
            other => panic!("{other:?}"),
        };
        assert!(refused(r#"{"code":200,"drm":"fairplay","url":"https://a.test/v.m3u8"}"#).contains("only with fairplay"));
        assert!(
            refused(
                r#"{"code":200,"drm":"widevine","url":"https://a.test/v.mpd","drms":[{"name":"widevine","url":"https://elsewhere.test/"}]}"#
            )
            .contains("no license server")
        );
        assert!(refused(r#"{"code":200,"drm":"widevine","url":"http://a.test/v.mpd"}"#).contains("no stream"));
        for odd in ["tf1:x", "france-2_x", "tf1:tmc/a/b", "tf1:aa693203-9f33-4b24-b2ba-9f2afd1fad8z"] {
            assert!(
                matches!(resolve(&FakeHttp::new(), &signed_in(), odd), Err(Error::BadResponse(m)) if m.contains("not a TF1+ replay")),
                "{odd}"
            );
        }
        assert!(owns("tf1:tmc/x") && !owns("arte:x"));
    }

    #[test]
    fn the_license_is_the_cdm_message_relayed_as_is() {
        let http = FakeHttp::new().on(&mediainfo(EPISODE), 200, &fixture("tf1-mediainfo-replay.json"));
        let playback = resolve(&http, &signed_in(), &format!("tf1:{EPISODE}")).unwrap();
        let address = context(&playback)["license"].as_str().unwrap().to_string();
        let request =
            LicenseRequest { kind: LicenseKind::Request, challenge: vec![8, 1], url: playback.url, context: playback.drm.unwrap().context };
        let http = FakeHttp::new().on(&address, 200, "\u{8}\u{2}");
        assert_eq!(license(&http, &request), Ok(vec![8, 2]));
        let sent = &http.sent()[0];
        assert_eq!((sent.method.as_str(), sent.body.as_deref()), ("POST", Some([8u8, 1].as_slice())));
        assert_eq!(header(sent, "Content-Type"), Some("application/octet-stream"));
        let refused = FakeHttp::new().on(&address, 403, "checkDeliverySignature: wrong delivery signature\n");
        assert_eq!(
            license(&refused, &request),
            Err(Error::BadResponse("TF1+ refused the license (403): checkDeliverySignature: wrong delivery signature".into()))
        );
        let news = json!({"service": SERVICE, "license": "https://dgw.prod.p.tf1.fr/acquire?e=1&id=2"}).to_string();
        let http = http.on("https://dgw.prod.p.tf1.fr/acquire?e=1&id=2", 200, "\u{8}\u{3}");
        assert_eq!(license(&http, &LicenseRequest { context: news, ..request.clone() }), Ok(vec![8, 3]));
        for license_at in [
            "https://elsewhere.test/acquire?",
            "https://dgw.prod.p.tf1.fr/other?",
            "http://dgw.prod.p.tf1.fr/acquire?",
            "https://x",
            "https://evil.test?.prod.p.tf1.fr/acquire?x",
            "https://evil.test#.prod.p.tf1.fr/acquire?x",
            "https://evil.test\\.prod.p.tf1.fr/acquire?x",
            "https://evil.test@dgw.prod.p.tf1.fr/acquire?x",
            "https://DGW.prod.p.tf1.fr/acquire?x",
        ] {
            let context = json!({"service": SERVICE, "license": license_at}).to_string();
            let foreign = LicenseRequest { context, ..request.clone() };
            assert!(matches!(license(&http, &foreign), Err(Error::BadResponse(m)) if m.contains("not a TF1+ replay")), "{license_at}");
        }
        let unreadable = LicenseRequest { context: String::new(), ..request.clone() };
        assert!(matches!(license(&http, &unreadable), Err(Error::BadResponse(m)) if m.contains("not a TF1+ replay")));
    }
}
