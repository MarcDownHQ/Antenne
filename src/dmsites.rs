//! The replays of the channels whose sites play their videos from Dailymotion, one group per channel. LCP's
//! programmes are its account's playlists, CNEWS' and L'Équipe's the tags of their recent broadcasts, Public Sénat's
//! the programme its recent broadcasts' titles start with; T18's videos are private and its programmes come from
//! t18.fr's own pages.

use serde_json::{Value, json};

use crate::catchup::parse_date;
use crate::dailymotion;
use crate::host::{BROWSER_UA, Http, Request, Storage, encode};
use crate::html::{attribute, between};
use crate::model::{Episode, Error, Movie, Playback, Series};

const API: &str = "https://api.dailymotion.com/";
const T18: &str = "https://t18.fr/";
const T18_PROGRAMMES: &str = "https://t18.fr/prog/";
/// The home page, then the categories of its menu.
const T18_PAGES: &[&str] = &[
    "",
    "cat/nos-emissions",
    "cat/magazines",
    "cat/docs-t18",
    "cat/fictions-et-series",
    "cat/crime-et-investigation",
    "cat/cinema",
    "cat/theatre-et-humour",
];
const PREFIX: &str = "dm:";
const LISTING_KEY: &str = "dmsites:listing";
const LISTING_FOR: u32 = 6 * 3600;
const PARTIAL_FOR: u32 = 10 * 60;
const VIDEO_FIELDS: &str = "id,title,description,duration,created_time,thumbnail_480_url,tags";
/// Pages of 100 broadcasts looked through for the programmes: about two weeks on the busiest account.
const SCAN_PAGES: usize = 3;
/// Shorter videos are clips.
const LONGER_THAN: u32 = 15;
const MAX_SERIES: usize = 30;
const PLAYLIST_PAGES: usize = 2;
/// A playlist not added to for this long is a programme that ended.
const PLAYLIST_AGE: i64 = 90 * 86_400;
const EPISODES: usize = 50;
const T18_EPISODE_PAGES: usize = 5;
/// Tags on every broadcast of L'Équipe that name no programme or sport.
const GENERIC_TAGS: &[&str] =
    &["Live", "Événements", "Chaîne", "Replays de compétition", "Replays démission", "Tous sports", "Actus", "Autres"];

struct Programme {
    key: String,
    name: String,
    spelled: bool,
    poster: Value,
    seen: usize,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Programmes {
    Playlists,
    Tags,
    Titles,
    Site,
}

struct Channel {
    key: &'static str,
    group: &'static str,
    user: &'static str,
    programmes: Programmes,
}

const CHANNELS: &[Channel] = &[
    Channel { key: "lcp", group: "LCP", user: "LCP", programmes: Programmes::Playlists },
    Channel { key: "publicsenat", group: "Public Sénat", user: "publicsenat", programmes: Programmes::Titles },
    Channel { key: "lequipe", group: "L'Équipe", user: "lachainelequipe", programmes: Programmes::Tags },
    Channel { key: "cnews", group: "CNews", user: "CNEWS", programmes: Programmes::Tags },
    Channel { key: "t18", group: "T18", user: "t18", programmes: Programmes::Site },
];

/// The programmes of every channel, kept six hours, or ten minutes when a page did not answer. Nothing kept when no
/// page answers.
pub fn listing(http: &impl Http, storage: &impl Storage, now: i64) -> (Vec<Series>, Vec<Movie>) {
    let fetched = storage.get(LISTING_KEY).and_then(|kept| serde_json::from_str::<Vec<Value>>(&kept).ok()).unwrap_or_else(|| {
        let (fetched, complete) = fetch(http, now);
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
        let (Some(id), Some(name), Some(group)) = (text("id"), text("name"), text("group")) else { continue };
        if item["kind"] == "movie" {
            movies.push(Movie {
                stream: id.clone(),
                id,
                name,
                group: Some(group),
                poster: text("poster"),
                plot: None,
                duration: None,
                available_until: None,
            });
        } else {
            series.push(Series { id, name, group: Some(group), poster: text("poster"), plot: text("plot") });
        }
    }
    (series, movies)
}

fn fetch(http: &impl Http, now: i64) -> (Vec<Value>, bool) {
    let mut found: Vec<Value> = Vec::new();
    let mut complete = true;
    for channel in CHANNELS {
        let (items, whole) = match channel.programmes {
            Programmes::Playlists => playlists(http, channel, now),
            Programmes::Tags | Programmes::Titles => scanned(http, channel),
            Programmes::Site => t18_programmes(http, channel),
        };
        complete &= whole;
        found.extend(items);
    }
    (found, complete)
}

/// The playlists added to lately.
fn playlists(http: &impl Http, channel: &Channel, now: i64) -> (Vec<Value>, bool) {
    let mut found = Vec::new();
    let mut complete = true;
    let newest = now - PLAYLIST_AGE;
    for page in 1..=PLAYLIST_PAGES {
        let url = format!(
            "{API}user/{}/playlists?fields=id,name,description,thumbnail_480_url,updated_time,videos_total&sort=recent&limit=100&page={page}",
            channel.user
        );
        let Ok(answer) = http.json(&Request::get(url)) else {
            complete = false;
            break;
        };
        for playlist in answer["list"].as_array().into_iter().flatten() {
            let (Some(id), Some(name)) = (playlist["id"].as_str(), playlist["name"].as_str().map(tidy)) else { continue };
            if playlist["updated_time"].as_i64().unwrap_or_default() < newest || playlist["videos_total"].as_u64().unwrap_or_default() < 2 {
                continue;
            }
            found.push(json!({
                "id": series_id(channel, id), "name": name, "group": channel.group,
                "poster": playlist["thumbnail_480_url"], "plot": playlist["description"].as_str().filter(|d| !d.is_empty()),
                "updated": playlist["updated_time"],
            }));
        }
        if answer["has_more"] != true {
            break;
        }
    }
    found.sort_by_key(|p| std::cmp::Reverse(p["updated"].as_i64()));
    let mut names: Vec<Value> = Vec::new();
    found.retain(|p| {
        let new = !names.contains(&p["name"]);
        names.push(p["name"].clone());
        new
    });
    found.truncate(MAX_SERIES);
    for playlist in &mut found {
        playlist.as_object_mut().map(|p| p.remove("updated"));
    }
    (found, complete)
}

/// The programmes of the account's recent broadcasts, newest first, those seen at least twice.
fn scanned(http: &impl Http, channel: &Channel) -> (Vec<Value>, bool) {
    let mut programmes: Vec<Programme> = Vec::new();
    let mut complete = true;
    for page in 1..=SCAN_PAGES {
        let url =
            format!("{API}user/{}/videos?fields={VIDEO_FIELDS}&longer_than={LONGER_THAN}&sort=recent&limit=100&page={page}", channel.user);
        let Ok(answer) = http.json(&Request::get(url)) else {
            complete = false;
            break;
        };
        for video in answer["list"].as_array().into_iter().flatten() {
            let title = video["title"].as_str().unwrap_or_default();
            if is_extract(title) {
                continue;
            }
            let found = if channel.programmes == Programmes::Tags { tag(video) } else { title_programme(title) };
            let Some(key) = found else { continue };
            let index = programmes.iter().position(|p| p.key == key).unwrap_or_else(|| {
                let name = if channel.programmes == Programmes::Tags { String::new() } else { key.clone() };
                programmes.push(Programme { key, name, spelled: false, poster: video["thumbnail_480_url"].clone(), seen: 0 });
                programmes.len() - 1
            });
            let programme = &mut programmes[index];
            programme.seen += 1;
            if channel.programmes == Programmes::Tags && !programme.spelled {
                if let Some(name) = spelled(&programme.key, title) {
                    (programme.name, programme.spelled) = (name, true);
                } else if programme.name.is_empty() {
                    programme.name = broadcast_name(title).unwrap_or_default();
                }
            }
        }
        if answer["has_more"] != true {
            break;
        }
    }
    let found = programmes
        .into_iter()
        .filter(|p| p.seen >= 2)
        .take(MAX_SERIES)
        .map(|p| {
            let name = if p.name.is_empty() { pretty(&p.key) } else { p.name };
            json!({ "id": series_id(channel, &p.key), "name": name, "group": channel.group, "poster": p.poster })
        })
        .collect();
    (found, complete)
}

/// The tag that names the programme or the sport of a broadcast.
fn tag(video: &Value) -> Option<String> {
    video["tags"].as_array()?.iter().filter_map(Value::as_str).find(|t| !GENERIC_TAGS.contains(t)).map(str::to_string)
}

/// The programme a title starts with: `Parlement hebdo - Règle d'or : quelles conséquences ?`.
fn title_programme(title: &str) -> Option<String> {
    let (programme, rest) = title.split_once(" - ")?;
    let programme = programme.trim();
    (!programme.is_empty() && programme.chars().count() <= 40 && !rest.trim().is_empty()).then(|| programme.to_string())
}

/// The part of a title that spells the tag, accents aside: `100% Politique` for `100_politique`, `Face à l'Info`
/// for `face_a_l_info`, `L'Équipe du Soir` for `LÉquipe du Soir`.
fn spelled(tag: &str, title: &str) -> Option<String> {
    let wanted = letters(tag);
    title
        .split(" - ")
        .flat_map(|part| part.split(" : "))
        .map(|part| part.split(" (").next().unwrap_or(part).trim())
        .find(|part| letters(part) == wanted)
        .map(str::to_string)
}

/// The programme of a CNEWS broadcast title: `Le Grand Rendez-Vous` in
/// `Mathieu Lefèvre : Le Grand Rendez-Vous (Émission du 06/12/2026)`.
fn broadcast_name(title: &str) -> Option<String> {
    let (before, _) = title.split_once(" (Émission")?;
    let name = before.rsplit(" : ").next().unwrap_or(before).trim();
    (!name.is_empty()).then(|| name.to_string())
}

fn letters(text: &str) -> String {
    text.chars()
        .flat_map(char::to_lowercase)
        .filter(|c| c.is_alphanumeric())
        .map(|c| match c {
            'à' | 'â' | 'ä' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'î' | 'ï' => 'i',
            'ô' | 'ö' => 'o',
            'ù' | 'û' | 'ü' => 'u',
            'ç' => 'c',
            c => c,
        })
        .collect()
}

fn pretty(tag: &str) -> String {
    let spaced = tag.replace('_', " ");
    let mut chars = spaced.chars();
    chars.next().map(|first| first.to_uppercase().chain(chars).collect()).unwrap_or_default()
}

fn is_extract(title: &str) -> bool {
    title.trim_end().to_lowercase().ends_with("extrait")
}

/// T18's programmes and films, from the cards of its home and category pages.
fn t18_programmes(http: &impl Http, channel: &Channel) -> (Vec<Value>, bool) {
    let mut found: Vec<Value> = Vec::new();
    let mut complete = true;
    for page in T18_PAGES {
        let Ok(response) = http.send(&t18_request(&format!("{T18}{page}"))) else {
            complete = false;
            continue;
        };
        if !response.ok() {
            complete = false;
            continue;
        }
        let html = response.text();
        for card in html.split("<a class=\"product-card\"").skip(1) {
            let card = card.split("</a>").next().unwrap_or(card);
            let Some(path) = between(card, &format!("href=\"{T18_PROGRAMMES}"), "\"").filter(|p| is_t18_path(p)) else { continue };
            let id = format!("{PREFIX}t18:{path}");
            let Some(name) = between(card, "product-card__title\">", "</h3>").map(unescape).filter(|n| !n.is_empty()) else { continue };
            if found.iter().any(|f| f["id"] == id.as_str()) {
                continue;
            }
            let kind = if path.contains('/') { "movie" } else { "series" };
            let poster = attribute(card, "data-src=", "data-src").map(|p| p.split('?').next().unwrap_or(&p).to_string());
            found.push(json!({ "kind": kind, "id": id, "name": name, "group": channel.group, "poster": poster }));
        }
    }
    (found, complete)
}

/// The videos of a programme, newest first.
pub fn episodes(http: &impl Http, series: &str) -> Result<Vec<Episode>, Error> {
    let bad = || Error::BadResponse(format!("not a Dailymotion replay series: {series}"));
    let (channel, key) = series.strip_prefix(PREFIX).and_then(|rest| rest.split_once(':')).ok_or_else(bad)?;
    let channel = CHANNELS.iter().find(|c| c.key == channel).ok_or_else(bad)?;
    if key.is_empty() {
        return Err(bad());
    }
    let episodes = match channel.programmes {
        Programmes::Site => t18_episodes(http, key)?,
        Programmes::Playlists => {
            if !is_video_id(key) {
                return Err(bad());
            }
            videos(http, &format!("{API}playlist/{key}/videos?fields={VIDEO_FIELDS}&limit={EPISODES}"), None)?
        }
        Programmes::Tags => videos(
            http,
            &format!(
                "{API}user/{}/videos?fields={VIDEO_FIELDS}&tags={}&longer_than={LONGER_THAN}&sort=recent&limit={EPISODES}",
                channel.user,
                encode(key)
            ),
            None,
        )?,
        Programmes::Titles => {
            let start = format!("{key} - ");
            videos(
                http,
                &format!(
                    "{API}user/{}/videos?fields={VIDEO_FIELDS}&search={}&longer_than={LONGER_THAN}&sort=recent&limit={EPISODES}",
                    channel.user,
                    encode(key)
                ),
                Some(&start),
            )?
        }
    };
    if episodes.is_empty() {
        return Err(Error::BadResponse(format!("Dailymotion has no video of {series}")));
    }
    Ok(episodes)
}

/// The videos an API address lists, without the extracts, and when `start` is given only the titles that start with it,
/// cut from them.
fn videos(http: &impl Http, url: &str, start: Option<&str>) -> Result<Vec<Episode>, Error> {
    let answer = http.json(&Request::get(url))?;
    Ok(answer["list"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|video| {
            let id = video["id"].as_str().filter(|id| is_video_id(id))?;
            let title = video["title"].as_str()?.trim();
            if is_extract(title) {
                return None;
            }
            let title = match start {
                Some(start) => title.strip_prefix(start)?.trim(),
                None => title,
            };
            Some(Episode {
                id: id.into(),
                title: title.into(),
                season: None,
                number: None,
                stream: format!("{PREFIX}{id}"),
                plot: video["description"].as_str().map(str::trim).filter(|d| !d.is_empty()).map(str::to_string),
                aired: video["created_time"].as_i64(),
                duration: video["duration"].as_u64().and_then(|d| u32::try_from(d).ok()),
                thumbnail: video["thumbnail_480_url"].as_str().map(str::to_string),
                available_until: None,
            })
        })
        .collect())
}

/// The replays of a T18 programme, following its pages, without a Dailymotion id: its page gives it at play time.
fn t18_episodes(http: &impl Http, programme: &str) -> Result<Vec<Episode>, Error> {
    let product = programme
        .rsplit('-')
        .next()
        .filter(|id| !programme.contains('/') && is_t18_path(programme) && !id.is_empty() && id.bytes().all(|b| b.is_ascii_digit()))
        .ok_or_else(|| Error::BadResponse(format!("not a T18 programme: {programme}")))?;
    let mut episodes: Vec<Episode> = Vec::new();
    for page in 1..=T18_EPISODE_PAGES {
        let request = Request::get(format!("{T18}api/products/{product}/replays?p={page}"))
            .header("User-Agent", BROWSER_UA)
            .header("X-Requested-With", "XMLHttpRequest");
        let answer = match http.json(&request) {
            Ok(answer) => answer,
            Err(e) if page == 1 => return Err(e),
            Err(_) => break,
        };
        let items = answer.as_array().cloned().unwrap_or_default();
        if items.is_empty() {
            break;
        }
        for item in items {
            let Some(path) =
                item["url"].as_str().and_then(|u| u.strip_prefix(T18_PROGRAMMES)).filter(|p| is_t18_path(p) && p.contains('/'))
            else {
                continue;
            };
            let stream = format!("{PREFIX}t18:{path}");
            if episodes.iter().any(|e| e.stream == stream) {
                continue;
            }
            episodes.push(Episode {
                id: item["id"].as_str().unwrap_or(path).into(),
                title: item["title"].as_str().unwrap_or_default().trim().into(),
                season: None,
                number: None,
                stream,
                plot: None,
                #[allow(clippy::cast_possible_truncation, reason = "whole Unix seconds")]
                aired: item["broadcastedAt"].as_str().and_then(parse_date).map(|d| d as i64),
                duration: item["duration"].as_str().and_then(iso_duration),
                thumbnail: item["imageUrl"].as_str().map(str::to_string),
                available_until: None,
            });
        }
    }
    Ok(episodes)
}

/// Whether a series or a video is one of these channels'.
pub fn owns(id: &str) -> bool {
    id.starts_with(PREFIX)
}

/// A video, through Dailymotion's player: a public one by its id, a T18 one by the id its page gives.
pub fn resolve(http: &impl Http, stream: &str) -> Result<Playback, Error> {
    let bad = || Error::BadResponse(format!("not a Dailymotion replay: {stream}"));
    let rest = stream.strip_prefix(PREFIX).ok_or_else(bad)?;
    if let Some(path) = rest.strip_prefix("t18:") {
        if !is_t18_path(path) || !path.contains('/') {
            return Err(bad());
        }
        let response = http.send(&t18_request(&format!("{T18_PROGRAMMES}{path}")))?;
        if !response.ok() {
            return Err(Error::Http(response.status));
        }
        let video = attribute(&response.text(), "data-dailymotion-video-id=", "data-dailymotion-video-id")
            .filter(|id| is_video_id(id))
            .ok_or_else(|| Error::BadResponse(format!("T18 has no video on {path}")))?;
        return dailymotion::resolve_video(http, &video, Some(T18));
    }
    if !is_video_id(rest) {
        return Err(bad());
    }
    dailymotion::resolve_video(http, rest, None)
}

fn series_id(channel: &Channel, key: &str) -> String {
    format!("{PREFIX}{}:{key}", channel.key)
}

/// A Dailymotion id: `xc3s1pe`, or a private one, `k4y4uQFxd6ONNHN7cAO`.
fn is_video_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 32 && id.bytes().all(|b| b.is_ascii_alphanumeric())
}

/// `chez-calvi-33869` or `chez-calvi-33869/chez-calvi-28-11-26-1000141264`.
fn is_t18_path(path: &str) -> bool {
    !path.is_empty()
        && path.len() <= 200
        && path.matches('/').count() <= 1
        && path.split('/').all(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-'))
}

fn t18_request(url: &str) -> Request {
    Request::get(url).header("User-Agent", BROWSER_UA).header("Accept", "text/html")
}

fn tidy(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn unescape(text: &str) -> String {
    tidy(text).replace("&#039;", "'").replace("&quot;", "\"").replace("&lt;", "<").replace("&gt;", ">").replace("&amp;", "&")
}

/// `P0Y0M0DT0H59M41S` in seconds.
fn iso_duration(text: &str) -> Option<u32> {
    let time = text.strip_prefix('P')?.split_once('T')?.1;
    let mut seconds = 0;
    let mut number = String::new();
    for c in time.chars() {
        if c.is_ascii_digit() {
            number.push(c);
            continue;
        }
        let value: u32 = number.parse().ok()?;
        number.clear();
        seconds += value
            * match c {
                'H' => 3600,
                'M' => 60,
                'S' => 1,
                _ => return None,
            };
    }
    number.is_empty().then_some(seconds)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Browser, Relay};
    use crate::testing::{FakeHttp, FakeStorage, fixture};

    const NOW: i64 = 1_796_800_000;
    const VOD_META: &str = "https://www.dailymotion.com/player/metadata/video/xc3s1pe?embedder=";
    const T18_META: &str = "https://www.dailymotion.com/player/metadata/video/k6y6Q3h8QqY5l5N9B0G?embedder=https%3A%2F%2Ft18.fr%2F";

    fn accounts() -> FakeHttp {
        FakeHttp::new()
            .on(&format!("{API}user/LCP/playlists*"), 200, &fixture("dm-lcp-playlists.json"))
            .on(&format!("{API}user/publicsenat/videos*"), 200, &fixture("dm-publicsenat-videos.json"))
            .on(&format!("{API}user/lachainelequipe/videos*"), 200, &fixture("dm-lequipe-videos.json"))
            .on(&format!("{API}user/CNEWS/videos*"), 200, &fixture("dm-cnews-videos.json"))
    }

    fn every_page() -> FakeHttp {
        accounts().on("https://t18.fr/*", 200, &fixture("t18-cat-docs-t18.html"))
    }

    fn vod_master() -> String {
        let meta: Value = serde_json::from_str(&fixture("dm-metadata-vod.json")).unwrap();
        meta["qualities"]["auto"][0]["url"].as_str().unwrap().to_string()
    }

    fn names(series: &[Series], group: &str) -> Vec<(String, String)> {
        series.iter().filter(|s| s.group.as_deref() == Some(group)).map(|s| (s.id.clone(), s.name.clone())).collect()
    }

    fn pair(id: &str, name: &str) -> (String, String) {
        (id.into(), name.into())
    }

    #[test]
    fn lists_each_channels_programmes_in_its_group() {
        let storage = FakeStorage::new();
        let (series, movies) = listing(&every_page(), &storage, NOW);
        assert_eq!(
            names(&series, "LCP"),
            [
                pair("dm:lcp:x7zmrz", "Questions au Gouvernement - le brief"),
                pair("dm:lcp:x7jcf9", "Questions au Gouvernement"),
                pair("dm:lcp:xegv1a", "Prix de la photographie politique 2026"),
                pair("dm:lcp:xdpxq2", "Politique à table !"),
            ]
        );
        assert_eq!(
            names(&series, "CNews"),
            [
                pair("dm:cnews:la_matinale", "La Matinale"),
                pair("dm:cnews:edition_nuit", "Édition de la Nuit"),
                pair("dm:cnews:police_justice_24h", "24H en France"),
            ]
        );
        assert_eq!(
            names(&series, "L'Équipe"),
            [pair("dm:lequipe:LÉquipe du Soir", "L'Équipe du Soir"), pair("dm:lequipe:Biathlon", "Biathlon")]
        );
        assert_eq!(
            names(&series, "Public Sénat"),
            [pair("dm:publicsenat:100% Sénat", "100% Sénat"), pair("dm:publicsenat:Parlement hebdo", "Parlement hebdo")]
        );
        assert_eq!(
            names(&series, "T18"),
            [pair("dm:t18:sans-collier-14550", "Sans collier"), pair("dm:t18:les-voyages-de-julie-17804", "Les Voyages de Julie")]
        );
        let without: Vec<&str> =
            series.iter().filter(|s| !s.poster.as_deref().is_some_and(|p| p.starts_with("https://"))).map(|s| s.id.as_str()).collect();
        assert_eq!(without, ["dm:lcp:xdpxq2"]);
        assert_eq!(series[0].plot, None);
        assert_eq!(movies.len(), 1);
        assert_eq!(movies[0].stream, "dm:t18:femmes-sexisme-et-politique-17704/femmes-sexisme-et-politique-1000150071");
        assert_eq!(movies[0].name, "Femmes, sexisme et politique");
        assert!(movies[0].poster.as_deref().is_some_and(|p| !p.contains('?')));
        let (_, ttl, persist) = storage.value(LISTING_KEY).unwrap();
        assert_eq!((ttl, persist), (Some(LISTING_FOR), true));
        let (kept_series, kept_movies) = listing(&FakeHttp::new(), &storage, NOW);
        assert_eq!((kept_series, kept_movies), (series, movies));
    }

    #[test]
    fn a_page_that_fails_keeps_the_listing_ten_minutes() {
        let storage = FakeStorage::new();
        let (series, movies) = listing(&accounts().on("https://t18.fr/*", 503, ""), &storage, NOW);
        assert_eq!((series.len(), movies.len()), (11, 0));
        assert_eq!(storage.value(LISTING_KEY).unwrap().1, Some(PARTIAL_FOR));
        let unreachable = FakeHttp::new().on(&format!("{API}user/CNEWS/videos*"), 200, &fixture("dm-cnews-videos.json"));
        let storage = FakeStorage::new();
        assert_eq!(listing(&unreachable, &storage, NOW).0.len(), 3);
        assert_eq!(storage.value(LISTING_KEY).unwrap().1, Some(PARTIAL_FOR));
    }

    #[test]
    fn nothing_answering_lists_nothing_and_keeps_nothing() {
        let storage = FakeStorage::new();
        assert_eq!(listing(&FakeHttp::new(), &storage, NOW), (Vec::new(), Vec::new()));
        assert!(storage.value(LISTING_KEY).is_none());
    }

    #[test]
    fn follows_the_next_pages_while_there_are_more() {
        let more = r#"{"has_more":true,"list":[]}"#;
        let http = FakeHttp::new().on(&format!("{API}user/LCP/playlists*"), 200, more).on(&format!("{API}user/CNEWS/videos*"), 200, more);
        listing(&http, &FakeStorage::new(), NOW);
        let urls = http.urls();
        assert!(urls.iter().any(|u| u.contains("user/LCP/playlists") && u.ends_with("&page=2")));
        assert!(urls.iter().any(|u| u.contains("user/CNEWS/videos") && u.ends_with("&page=3")));
        assert!(!urls.iter().any(|u| u.ends_with("&page=4")));
    }

    #[test]
    fn a_playlist_lists_its_videos_newest_first() {
        let http = FakeHttp::new().on(&format!("{API}playlist/x7jcf9/videos*"), 200, &fixture("dm-playlist-x7jcf9.json"));
        let episodes = episodes(&http, "dm:lcp:x7jcf9").unwrap();
        assert_eq!(episodes.len(), 3);
        assert_eq!(episodes[0].stream, format!("dm:{}", episodes[0].id));
        assert!(episodes[0].title.starts_with("Questions au Gouvernement - "));
        assert!(episodes[0].aired > episodes[1].aired);
        assert!(episodes[0].duration.is_some() && episodes[0].thumbnail.is_some());
    }

    #[test]
    fn a_tag_lists_its_broadcasts_without_the_extracts() {
        let http = accounts();
        let soir = episodes(&http, "dm:lequipe:LÉquipe du Soir").unwrap();
        assert!(http.urls()[0].contains("&tags=L%C3%89quipe%20du%20Soir&longer_than=15&sort=recent"));
        assert_eq!(soir.len(), 4);
        assert!(soir.iter().all(|e| !e.title.ends_with("extrait")));
        let cnews = episodes(&http, "dm:cnews:la_matinale").unwrap();
        assert_eq!(cnews[0].title, "La Matinale (Émission du 09/12/2026)");
        assert!(cnews[0].plot.is_none() || cnews[0].plot.as_deref().is_some_and(|p| !p.is_empty()));
    }

    #[test]
    fn a_title_programme_lists_the_videos_that_start_with_it_cut_from_their_title() {
        let http = FakeHttp::new().on(&format!("{API}user/publicsenat/videos*"), 200, &fixture("dm-publicsenat-search.json"));
        let episodes = episodes(&http, "dm:publicsenat:Parlement hebdo").unwrap();
        assert!(http.urls()[0].contains("&search=Parlement%20hebdo&"));
        let titles: Vec<&str> = episodes.iter().map(|e| e.title.as_str()).collect();
        assert_eq!(titles.len(), 3);
        assert_eq!(titles[1], "Règle d'or : quelles conséquences ?");
    }

    #[test]
    fn a_t18_programme_lists_its_replays_page_by_page() {
        let http = FakeHttp::new().on("https://t18.fr/api/products/33869/replays?p=1", 200, &fixture("t18-replays-33869.json")).on(
            "https://t18.fr/api/products/33869/replays?p=2",
            200,
            "[]",
        );
        let listed = episodes(&http, "dm:t18:chez-calvi-33869").unwrap();
        assert_eq!(listed.len(), 3);
        assert_eq!(listed[0].stream, "dm:t18:chez-calvi-33869/chez-calvi-28-11-26-1000141264");
        assert_eq!(listed[0].id, "1000141264");
        assert_eq!(listed[0].title, "Chez Calvi 28/11/26");
        assert_eq!(listed[0].duration, Some(3581));
        assert_eq!(listed[0].aired, Some(1_795_820_400));
        assert!(http.sent()[0].headers.contains(&("X-Requested-With".into(), "XMLHttpRequest".into())));
        let one_page = FakeHttp::new().on("https://t18.fr/api/products/33869/replays?p=1", 200, &fixture("t18-replays-33869.json"));
        assert_eq!(episodes(&one_page, "dm:t18:chez-calvi-33869").unwrap().len(), 3);
        assert!(matches!(episodes(&FakeHttp::new(), "dm:t18:chez-calvi-33869"), Err(Error::Network(_))));
    }

    #[test]
    fn a_t18_replay_listed_twice_or_elsewhere_is_left_out() {
        let page = r#"[{"id":"1","title":"Un","url":"https://t18.fr/prog/a-1/un-1"},{"id":"1","url":"https://t18.fr/prog/a-1/un-1"},
            {"id":"2","url":"https://example.com/prog/a-1/deux-2"},{"id":"3","url":"https://t18.fr/prog/a-1"}]"#;
        let http = FakeHttp::new().on("https://t18.fr/api/products/1/replays?p=1", 200, page).on(
            "https://t18.fr/api/products/1/replays?p=2",
            503,
            "",
        );
        let listed = episodes(&http, "dm:t18:a-1").unwrap();
        assert_eq!(listed.iter().map(|e| e.stream.as_str()).collect::<Vec<_>>(), ["dm:t18:a-1/un-1"]);
    }

    #[test]
    fn a_programme_with_no_video_is_an_error() {
        let http = FakeHttp::new().on(&format!("{API}playlist/x7jcf9/videos*"), 200, r#"{"list":[]}"#);
        assert!(matches!(episodes(&http, "dm:lcp:x7jcf9"), Err(Error::BadResponse(m)) if m.contains("no video")));
    }

    #[test]
    fn foreign_or_malformed_ids_are_refused() {
        for series in ["arte:RC-1", "dm:nope:x", "dm:lcp:", "dm:lcp", "dm:lcp:../x", "dm:t18:a/b", "dm:t18:Chez", "dm:t18:chez-calvi"] {
            assert!(matches!(episodes(&FakeHttp::new(), series), Err(Error::BadResponse(_))), "{series}");
        }
        for video in ["arte:x", "dm:", "dm:x/y", "dm:t18:chez-calvi-33869", "dm:t18:../x/y"] {
            assert!(matches!(resolve(&FakeHttp::new(), video), Err(Error::BadResponse(_))), "{video}");
        }
        assert!(owns("dm:xc3s1pe") && !owns("arte:x"));
    }

    #[test]
    fn a_public_video_is_its_master_relayed_with_the_handshake_and_no_filter() {
        let http = FakeHttp::new().on(VOD_META, 200, &fixture("dm-metadata-vod.json")).on(&vod_master(), 200, "#EXTM3U");
        let playback = resolve(&http, "dm:xc3s1pe").unwrap();
        assert!(playback.url.starts_with("https://cdndirector.dailymotion.com/cdn/manifest/video/xc3s1pe.m3u8?"));
        assert_eq!(playback.relay, Some(Relay { browser: Some(Browser::Chrome), filter: false }));
    }

    #[test]
    fn a_t18_video_is_the_private_video_its_page_plays() {
        let page = "https://t18.fr/prog/chez-calvi-33869/chez-calvi-28-11-26-1000141264";
        let http = FakeHttp::new().on(page, 200, &fixture("t18-episode.html")).on(T18_META, 200, &fixture("dm-metadata-vod.json")).on(
            &vod_master(),
            200,
            "#EXTM3U",
        );
        let playback = resolve(&http, "dm:t18:chez-calvi-33869/chez-calvi-28-11-26-1000141264").unwrap();
        assert!(playback.relay.is_some_and(|r| r.browser == Some(Browser::Chrome)));
        assert!(http.sent()[0].headers.iter().any(|(n, v)| n == "User-Agent" && v == BROWSER_UA));
        let empty = FakeHttp::new().on(page, 200, "<html></html>");
        assert!(
            matches!(resolve(&empty, "dm:t18:chez-calvi-33869/chez-calvi-28-11-26-1000141264"), Err(Error::BadResponse(m)) if m.contains("no video"))
        );
        let gone = FakeHttp::new().on(page, 404, "");
        assert_eq!(resolve(&gone, "dm:t18:chez-calvi-33869/chez-calvi-28-11-26-1000141264"), Err(Error::Http(404)));
    }

    #[test]
    fn reads_names_and_durations() {
        assert_eq!(iso_duration("P0Y0M0DT0H59M41S"), Some(3581));
        assert_eq!(iso_duration("PT1H"), Some(3600));
        assert_eq!(iso_duration("P1D"), None);
        assert_eq!(iso_duration("PT5X"), None);
        assert_eq!(iso_duration("PT5"), None);
        assert_eq!(unescape(" Puremédia l&#039;hebdo &amp; &quot;co&quot; &lt;3&gt; "), "Puremédia l'hebdo & \"co\" <3>");
        assert_eq!(pretty("edition_nuit"), "Edition nuit");
        assert_eq!(pretty(""), "");
        assert_eq!(title_programme("Parlement hebdo - Règle d'or"), Some("Parlement hebdo".into()));
        assert_eq!(title_programme("Une très longue phrase qui n'est pas un programme - suite"), None);
        assert_eq!(title_programme("Budget 2027 : le Sénat"), None);
        assert_eq!(broadcast_name("La Matinale (Émission du 09/12/2026)"), Some("La Matinale".into()));
        assert_eq!(broadcast_name("Revivez le discours"), None);
        assert_eq!(spelled("face_a_l_info", "Face à l'Info (Émission du 08/12/2026)"), Some("Face à l'Info".into()));
        assert_eq!(spelled("Cyclo-cross", "Le replay - Cyclocross"), Some("Cyclocross".into()));
        assert!(is_extract("Droits TV - L'Équipe du Soir - extrait "));
        assert_eq!(letters("Îlot, ôté où ça Noël"), "ilototeoucanoel");
    }
}
