//! Live check: `cargo run -p antenne-smoke -- [CHANNEL...]` resolves each channel against the real services, as the
//! app would, then fetches its master (through `filter` when the playback asks for it), one variant and one audio
//! rendition. With the clients the Nightglass host uses: reqwest, or wreq with a browser's handshake when asked.
//! `replay:<series>` plays the first video of a replay series instead of a channel: a France TV programme
//! (`replay:france-2_journal-20h00`), an arte.tv one (`replay:arte:RC-014085`), an RMC BFM Play one
//! (`replay:rmc:default:fip-edito-les-grandes-gueules`), an M6+ one (`replay:m6:1252`), a Novo19 one
//! (`replay:novo19:5bb49c40-d48a-44de-8256-48fa259ad8b3_565BFFb`), a TV5Monde Plus one (`replay:tv5:107519472_74079A`),
//! a TF1+ one (`replay:tf1:lci/20h-rochebin`) or one of a channel's replays on Dailymotion (`replay:dm:cnews:la_matinale`,
//! `replay:dm:t18:chez-calvi-33869`). A replay that needs an account stops at the sign-in prompt and reports its
//! videos: the listing and the prompt are what can be checked without one.
//! `video:<stream>` plays a movie or episode by its stream (`video:tf1:tf1/love-actually-949`).
//! `replays` loads the catalog and reports the replay listing: its programmes, videos and groups, and what it keeps.
//! `m6-listing` lists the M6+ channel pages, as the catalog does, and fails when they give no programme.
//! `guide` checks that the XMLTV guide still lists a programme for every channel mapped to it.
//! `dm-listing` checks that the listing of the channels' replays on Dailymotion has a programme in every group.
//! `catchup:<channel>` plays the half hour that started two hours ago on a live that keeps its last hours instead.
//! `window:<channel>` reports how far back a live's playlist or manifest reaches; `--windows` does it for every channel
//! that plays without an account.
//! `--canary` checks one channel per kind of source instead, skipping the kinds that need an account, one replay
//! per platform, one catch-up and the guide. Only the picks in `SIGN_IN_PICKS`, whose videos all need an account,
//! pass at the sign-in prompt; it fails any other.

use std::cell::RefCell;
use std::collections::HashMap;
use std::fmt::Write;
use std::process::ExitCode;

use antenne::catalog::{CHANNELS, EPG_IDS, Entry, GUIDE, Source};
use antenne::host::{Http, Request, Response, Storage};
use antenne::model::{Browser, Error, Manifest, Media, Playback};
use antenne::{dmsites, provider};
use reqwest::Url;
use wreq_util::Emulation;

struct Client {
    runtime: tokio::runtime::Runtime,
    plain: reqwest::Client,
    chrome: wreq::Client,
    firefox: wreq::Client,
}

impl Client {
    fn new() -> Self {
        let browser =
            |emulation| wreq::Client::builder().emulation(emulation).redirect(wreq::redirect::Policy::limited(10)).build().expect("wreq");
        Client {
            runtime: tokio::runtime::Builder::new_multi_thread().enable_all().build().expect("runtime"),
            plain: reqwest::Client::builder().user_agent("Nightglass/smoke").build().expect("reqwest"),
            chrome: browser(Emulation::Chrome149),
            firefox: browser(Emulation::Firefox151),
        }
    }

    /// The answer and where it came from after redirects.
    fn fetch(&self, request: &Request) -> Result<(Response, String), Error> {
        let network = |e: &dyn std::fmt::Display| Error::Network(e.to_string());
        self.runtime.block_on(async {
            match request.browser {
                None => {
                    let method = reqwest::Method::from_bytes(request.method.as_bytes()).map_err(|e| network(&e))?;
                    let mut builder = self.plain.request(method, &request.url);
                    for (k, v) in &request.headers {
                        builder = builder.header(k, v);
                    }
                    if let Some(body) = &request.body {
                        builder = builder.body(body.clone());
                    }
                    let r = builder.send().await.map_err(|e| network(&e))?;
                    let (status, url) = (r.status().as_u16(), r.url().to_string());
                    let headers = r.headers().iter().filter_map(|(k, v)| Some((k.to_string(), v.to_str().ok()?.to_string()))).collect();
                    let body = r.bytes().await.map_err(|e| network(&e))?.to_vec();
                    Ok((Response { status, headers, body }, url))
                }
                Some(browser) => {
                    let client = if browser == Browser::Firefox { &self.firefox } else { &self.chrome };
                    let method = wreq::Method::from_bytes(request.method.as_bytes()).map_err(|e| network(&e))?;
                    let mut builder = client.request(method, &request.url);
                    for (k, v) in &request.headers {
                        builder = builder.header(k.as_str(), v.as_str());
                    }
                    if let Some(body) = &request.body {
                        builder = builder.body(body.clone());
                    }
                    let r = builder.send().await.map_err(|e| network(&e))?;
                    let (status, url) = (r.status().as_u16(), r.uri().to_string());
                    let headers = r.headers().iter().filter_map(|(k, v)| Some((k.to_string(), v.to_str().ok()?.to_string()))).collect();
                    let body = r.bytes().await.map_err(|e| network(&e))?.to_vec();
                    Ok((Response { status, headers, body }, url))
                }
            }
        })
    }
}

impl Http for Client {
    fn send(&self, request: &Request) -> Result<Response, Error> {
        self.fetch(request).map(|(r, _)| r)
    }
}

#[derive(Default)]
struct Memory(RefCell<HashMap<String, String>>);

impl Storage for Memory {
    fn get(&self, key: &str) -> Option<String> {
        self.0.borrow().get(key).cloned()
    }

    fn set(&self, key: &str, value: &str, _ttl: Option<u32>, _persist: bool) -> Result<(), String> {
        self.0.borrow_mut().insert(key.into(), value.into());
        Ok(())
    }

    fn delete(&self, key: &str) {
        self.0.borrow_mut().remove(key);
    }
}

fn uris(playlist: &str) -> Vec<&str> {
    playlist.lines().filter(|l| !l.is_empty() && !l.starts_with('#')).collect()
}

fn quoted_uri(line: &str) -> Option<&str> {
    let start = line.find("URI=\"")? + 5;
    Some(&line[start..start + line[start..].find('"')?])
}

/// Fetches what the player would, as the relay would.
fn check(client: &Client, storage: &Memory, playback: &Playback) -> Result<String, String> {
    let browser = playback.relay.as_ref().and_then(|r| r.browser);
    let get = |url: &str| {
        let mut request = Request::get(url);
        request.headers.clone_from(&playback.headers);
        request.browser = browser;
        client.fetch(&request).map_err(|e| format!("{url}: {e:?}"))
    };
    let (master, at) = get(&playback.url)?;
    if !master.ok() {
        return Err(format!("master answered {}", master.status));
    }
    let mut body = master.body;
    if playback.relay.as_ref().is_some_and(|r| r.filter) {
        body = provider::filter(storage, &Vec::new(), &at, Media { content_type: None, body }).body;
    }
    let text = String::from_utf8_lossy(&body).into_owned();
    if playback.drm.as_ref().is_some_and(|d| d.manifest == Manifest::Dash) || text.trim_start().starts_with("<?xml") {
        return dash(&text);
    }
    if !text.starts_with("#EXTM3U") {
        return Err("the master is not a playlist".into());
    }
    let base = Url::parse(&at).map_err(|e| e.to_string())?;
    let variants = text.lines().filter(|l| l.starts_with("#EXT-X-STREAM-INF:")).count();
    let audio: Vec<&str> = text.lines().filter(|l| l.starts_with("#EXT-X-MEDIA:TYPE=AUDIO")).collect();
    let muxed = text.lines().any(|l| l.starts_with("#EXT-X-STREAM-INF:") && l.contains("mp4a"));
    let mut report = format!("{variants} variants, {} audio renditions, codecs list audio: {muxed}", audio.len());
    let playlist = |uri: &str, what: &str| -> Result<usize, String> {
        let url = base.join(uri).map_err(|e| e.to_string())?;
        let (r, at) = get(url.as_str())?;
        let status = r.status;
        let mut body = r.body;
        if playback.relay.as_ref().is_some_and(|r| r.filter) {
            body = provider::filter(storage, &Vec::new(), &at, Media { content_type: None, body }).body;
        }
        let t = String::from_utf8_lossy(&body).into_owned();
        if !(200..300).contains(&status) || !t.starts_with("#EXTM3U") {
            return Err(format!("{what} playlist answered {status}"));
        }
        if t.contains("#EXT-X-ENDLIST") {
            let first = uris(&t).first().map(|u| url.join(u)).transpose().map_err(|e| e.to_string())?;
            let answered = first.map(|u| get(u.as_str())).transpose()?.map_or(0, |(segment, _)| segment.status);
            if !(200..300).contains(&answered) {
                return Err(format!("{what}'s first segment answered {answered}"));
            }
        }
        Ok(uris(&t).len())
    };
    if variants == 0 && text.contains("#EXTINF:") {
        return Ok(format!("a media playlist of {} segments, no master", uris(&text).len()));
    }
    if let Some(first) = uris(&text).first() {
        let _ = write!(report, "; first variant: {} segments", playlist(first, "variant")?);
    }
    if let Some(uri) = audio.first().and_then(|l| quoted_uri(l)) {
        let _ = write!(report, "; first audio rendition: {} segments", playlist(uri, "audio")?);
    }
    if variants == 0 || (audio.is_empty() && !muxed) {
        return Err(format!("no variants or no audio: {report}"));
    }
    Ok(report)
}

/// A DASH manifest is only read: its segments are encrypted, and the player gets the keys.
fn dash(text: &str) -> Result<String, String> {
    if !text.contains("<MPD") {
        return Err("the manifest is not DASH".into());
    }
    let count = |needle: &str| text.matches(needle).count();
    let widevine = text.to_ascii_lowercase().contains("edef8ba9-79d6-4ace-a3c8-27dcd51d21ed");
    let attr = |name: &str| {
        let key = format!(" {name}=\"");
        text.find(&key).map_or("-", |i| text[i + key.len()..].split('"').next().unwrap_or("-"))
    };
    let report = format!(
        "DASH {}, {} adaptation sets, {} representations, Widevine: {widevine}, duration {}",
        attr("type"),
        count("<AdaptationSet"),
        count("<Representation"),
        attr("mediaPresentationDuration")
    );
    if count("<Representation") == 0 { Err(format!("no representations: {report}")) } else { Ok(report) }
}

fn kind(source: &Source) -> &'static str {
    match source {
        Source::Dailymotion { .. } => "dailymotion",
        Source::FranceTv { .. } => "francetv",
        Source::Bfm { .. } => "bfm",
        Source::Kick { .. } => "kick",
        Source::Equidia { .. } => "equidia",
        Source::EasyBroadcast { .. } => "easybroadcast",
        Source::HdrVisio { .. } => "hdrvisio",
        Source::TvMonaco => "tvmonaco",
        Source::M6plus { .. } => "m6plus",
        Source::Rmc { .. } => "rmc",
        Source::Canalplus { .. } => "canalplus",
        Source::Tf1plus { .. } => "tf1plus",
        Source::Static { .. } => "static",
    }
}

fn needs_account(entry: &Entry) -> bool {
    match entry.source {
        Source::M6plus { .. } | Source::Rmc { .. } => true,
        Source::Tf1plus { .. } => entry.id != "lci",
        _ => false,
    }
}

const RMC_REPLAY: &str = "replay:rmc:default:fip-edito-les-grandes-gueules";

/// The canary picks whose videos all need an account: they pass at the sign-in prompt, every other pick fails there.
const SIGN_IN_PICKS: [&str; 2] = ["rmc-replay", "m6-replay"];

/// One channel per kind of source, the first one that plays without an account; `None` when every channel of the kind
/// needs one.
fn canaries() -> Vec<(&'static str, Option<&'static str>)> {
    let mut picks: Vec<(&'static str, Option<&'static str>)> = Vec::new();
    for entry in CHANNELS {
        let k = kind(&entry.source);
        let open = (!needs_account(entry)).then_some(entry.id);
        match picks.iter_mut().find(|(seen, _)| *seen == k) {
            Some((_, pick @ None)) => *pick = open,
            Some(_) => {}
            None => picks.push((k, open)),
        }
    }
    picks.push(("francetv-replay", Some("replay:france-2_journal-20h00")));
    picks.push(("arte-replay", Some("replay:arte:RC-014085")));
    picks.push(("rmc-replay", Some(RMC_REPLAY)));
    picks.push(("francetv-partner-replay", Some("replay:lcp_questions-au-gouvernement")));
    picks.push(("francetv-replays", Some("replays")));
    picks.push(("m6-replay", Some("replay:m6:1252")));
    picks.push(("m6-listing", Some("m6-listing")));
    picks.push(("novo19-replay", Some("replay:novo19:5bb49c40-d48a-44de-8256-48fa259ad8b3_565BFFb")));
    picks.push(("dailymotion-replay", Some("replay:dm:cnews:la_matinale")));
    picks.push(("t18-replay", Some("replay:dm:t18:chez-calvi-33869")));
    picks.push(("dailymotion-listing", Some("dm-listing")));
    picks.push(("tv5monde-replay", Some("replay:tv5:107519472_74079A")));
    picks.push(("tf1-replay", Some("replay:tf1:lci/20h-rochebin")));
    picks.push(("guide", Some("guide")));
    picks.push(("catchup", Some("catchup:france-2")));
    picks.push(("catchup-dash", Some("catchup:cstar")));
    picks
}

/// The guide's channels and how many programmes it lists for each mapped one; an error naming those it lacks.
fn guide(client: &Client) -> Result<String, String> {
    use std::io::Read;
    let response = client.send(&Request::get(GUIDE)).map_err(|e| format!("{e:?}"))?;
    if !response.ok() {
        return Err(format!("{GUIDE}: HTTP {}", response.status));
    }
    let mut xml = String::new();
    flate2::read::GzDecoder::new(response.body.as_slice()).read_to_string(&mut xml).map_err(|e| format!("{GUIDE}: {e}"))?;
    let listed = |epg: &str| xml.matches(&format!("channel=\"{epg}\"")).count();
    let missing: Vec<&str> = EPG_IDS.iter().filter(|(_, epg)| listed(epg) == 0).map(|(channel, _)| *channel).collect();
    if !missing.is_empty() {
        return Err(format!("{GUIDE} has no programme for {}", missing.join(", ")));
    }
    let programmes: usize = EPG_IDS.iter().map(|(_, epg)| listed(epg)).sum();
    Ok(format!("{} channels mapped, {programmes} programmes", EPG_IDS.len()))
}

/// How many programmes the Dailymotion replays list in each group; an error naming the groups left empty.
fn dm_listing(client: &Client) -> Result<String, String> {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs().cast_signed());
    let (series, movies) = dmsites::listing(client, &Memory::default(), now);
    let counts: Vec<(&str, usize)> = dmsites::groups()
        .map(|group| {
            let listed = series.iter().filter(|s| s.group.as_deref() == Some(group)).count()
                + movies.iter().filter(|m| m.group.as_deref() == Some(group)).count();
            (group, listed)
        })
        .collect();
    let report = counts.iter().map(|(group, n)| format!("{group} {n}")).collect::<Vec<_>>().join(", ");
    let empty: Vec<&str> = counts.iter().filter(|(_, n)| *n == 0).map(|(group, _)| *group).collect();
    if empty.is_empty() { Ok(report) } else { Err(format!("no programme for {}: {report}", empty.join(", "))) }
}

/// The error with each address cut to its host and last path segment: the rest can carry a session.
fn redact(error: &str) -> String {
    let mut out = String::with_capacity(error.len());
    let mut rest = error;
    while let Some(start) = [rest.find("http://"), rest.find("https://")].into_iter().flatten().min() {
        out.push_str(&rest[..start]);
        let tail = &rest[start..];
        let end = tail.find(|c: char| c.is_whitespace() || matches!(c, '"' | '\'' | ')' | '\\')).unwrap_or(tail.len());
        let url = tail[..end].strip_suffix(':').unwrap_or(&tail[..end]);
        match Url::parse(url) {
            Ok(u) => {
                let last = u.path_segments().and_then(|mut s| s.next_back()).unwrap_or_default();
                let _ = write!(out, "{}://{}/…/{last}", u.scheme(), u.host_str().unwrap_or_default());
            }
            Err(_) => out.push_str("<address>"),
        }
        rest = &tail[url.len()..];
    }
    out.push_str(rest);
    out
}

/// The replay listing's size: programmes, videos, groups, and the largest value it keeps.
fn replays(client: &Client) -> Result<String, String> {
    let storage = Memory::default();
    let started = std::time::Instant::now();
    let (series, movies) = antenne::replays::listing(client, &storage);
    let seconds = started.elapsed().as_secs_f32();
    if series.len() <= antenne::replays::CURATED.len() {
        return Err("no replay page answered".into());
    }
    let groups: std::collections::BTreeSet<_> =
        series.iter().filter_map(|s| s.group.as_deref()).chain(movies.iter().filter_map(|m| m.group.as_deref())).collect();
    let kept = storage.0.borrow();
    let (largest, bytes) =
        kept.iter().fold(("", 0), |(k, n), (key, value)| if value.len() > n { (key.as_str(), value.len()) } else { (k, n) });
    let total: usize = kept.values().map(String::len).sum();
    Ok(format!(
        "{} series, {} movies, {} groups in {seconds:.1} s; {} keys kept, {total} bytes, the largest {largest} ({bytes})",
        series.len(),
        movies.len(),
        groups.len(),
        kept.len()
    ))
}

/// How far back a live's playlist or manifest reaches, and whether one clock dates it all.
fn probe_window(client: &Client, storage: &Memory, playback: &Playback) -> Result<String, String> {
    let browser = playback.relay.as_ref().and_then(|r| r.browser);
    let filtered = playback.relay.as_ref().is_some_and(|r| r.filter);
    let get = |url: &str| -> Result<(String, String, u16), String> {
        let mut request = Request::get(url);
        request.headers.clone_from(&playback.headers);
        request.browser = browser;
        let (r, at) = client.fetch(&request).map_err(|e| format!("{e:?}"))?;
        let mut body = r.body;
        if filtered {
            body = provider::filter(storage, &Vec::new(), &at, Media { content_type: None, body }).body;
        }
        Ok((String::from_utf8_lossy(&body).into_owned(), at, r.status))
    };
    let (text, at, status) = get(&playback.url)?;
    if text.contains("<MPD") {
        let attr = |name: &str| {
            text.find(&format!("{name}=\"")).map(|i| {
                let s = &text[i + name.len() + 2..];
                s[..s.find('"').unwrap_or(0)].to_string()
            })
        };
        return Ok(format!(
            "DASH type={:?} timeShiftBufferDepth={:?} periods={} SegmentTimeline={} availabilityStartTime={:?}",
            attr("type"),
            attr("timeShiftBufferDepth"),
            text.matches("<Period").count(),
            text.contains("<SegmentTimeline"),
            attr("availabilityStartTime")
        ));
    }
    if !text.starts_with("#EXTM3U") {
        return Err(format!("master answered {status}, not a playlist"));
    }
    let media = if text.contains("#EXTINF:") {
        (text.clone(), at.clone())
    } else {
        let first = uris(&text).first().copied().ok_or("no variant")?;
        let url = Url::parse(&at).map_err(|e| e.to_string())?.join(first).map_err(|e| e.to_string())?;
        let (t, a, _) = get(url.as_str())?;
        (t, a)
    };
    let t = &media.0;
    let seconds: f64 = t.lines().filter_map(|l| l.strip_prefix("#EXTINF:")).filter_map(|l| l.split(',').next()?.parse::<f64>().ok()).sum();
    let pdt: Vec<&str> = t.lines().filter_map(|l| l.strip_prefix("#EXT-X-PROGRAM-DATE-TIME:")).collect();
    let target = t.lines().find_map(|l| l.strip_prefix("#EXT-X-TARGETDURATION:")).unwrap_or("?");
    let kind = t.lines().find_map(|l| l.strip_prefix("#EXT-X-PLAYLIST-TYPE:")).unwrap_or("-");
    Ok(format!(
        "HLS {} segments, {:.0} s ({:.1} h), target {target}, type {kind}, PDT {} (first {:?}), discontinuities {}, endlist {}, host {}",
        uris(t).len(),
        seconds,
        seconds / 3600.0,
        pdt.len(),
        pdt.first(),
        t.matches("#EXT-X-DISCONTINUITY\n").count() + t.matches("#EXT-X-DISCONTINUITY\r").count(),
        t.contains("#EXT-X-ENDLIST"),
        Url::parse(&media.1).ok().and_then(|u| u.host_str().map(String::from)).unwrap_or_default()
    ))
}

fn run(client: &Client, storage: &Memory, id: &str, free: bool) -> Result<String, String> {
    if let Some(channel) = id.strip_prefix("window:") {
        return provider::stream_url(client, storage, &Vec::new(), channel)
            .map_err(|e| format!("{e:?}"))
            .and_then(|p| probe_window(client, storage, &p));
    }
    if id == "guide" {
        return guide(client);
    }
    if id == "replays" {
        return replays(client);
    }
    if id == "m6-listing" {
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
        let (series, movies) = antenne::m6replay::listing(client, storage, now);
        if series.is_empty() {
            return Err("the M6+ channel pages gave no programme".into());
        }
        return Ok(format!("{} series, {} movies", series.len(), movies.len()));
    }
    if id == "dm-listing" {
        return dm_listing(client);
    }
    if let Some(channel) = id.strip_prefix("catchup:") {
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs().cast_signed());
        let playback = provider::catchup_url(client, storage, channel, now - 7200, now - 5400).map_err(|e| format!("{e:?}"))?;
        let report = check(client, storage, &playback)?;
        if report.starts_with("DASH") && !report.starts_with("DASH static") {
            return Err(format!("the manifest was not cut: {report}"));
        }
        return Ok(report);
    }
    if let Some(stream) = id.strip_prefix("video:") {
        return match provider::video_url(client, storage, stream) {
            Err(Error::ActionRequired(prompt)) => signed_out(free, format!("playing needs an account: {}", prompt.message)),
            playback => playback.map_err(|e| format!("{e:?}")).and_then(|p| check(client, storage, &p)),
        };
    }
    if let Some(programme) = id.strip_prefix("replay:") {
        let episodes = provider::episodes(client, programme).map_err(|e| format!("{e:?}"))?;
        let newest = episodes.first().ok_or_else(|| format!("{programme} has no broadcast"))?;
        return match provider::video_url(client, storage, &newest.stream) {
            Ok(playback) => check(client, storage, &playback),
            Err(Error::ActionRequired(prompt)) => {
                signed_out(free, format!("{} videos, playing needs an account: {}", episodes.len(), prompt.message))
            }
            Err(e) => Err(format!("{e:?}")),
        };
    }
    provider::stream_url(client, storage, &Vec::new(), id).map_err(|e| format!("{e:?}")).and_then(|p| check(client, storage, &p))
}

/// A sign-in prompt's report: a failure for a pick expected to play without an account.
fn signed_out(free: bool, report: String) -> Result<String, String> {
    if free { Err(format!("expected to play without an account, but {report}")) } else { Ok(report) }
}

fn main() -> ExitCode {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let (client, storage) = (Client::new(), Memory::default());
    let mut failed = false;
    if args.first().is_some_and(|a| a == "--canary") {
        for (k, pick) in canaries() {
            let Some(id) = pick else {
                println!("skip {k}: every channel needs an account");
                continue;
            };
            match run(&client, &storage, id, !SIGN_IN_PICKS.contains(&k)) {
                Ok(report) => println!("ok   {k} {id}: {report}"),
                Err(e) => {
                    failed = true;
                    println!("FAIL {k} {id}: {}", redact(&e));
                }
            }
        }
        return if failed { ExitCode::FAILURE } else { ExitCode::SUCCESS };
    }
    if args.first().is_some_and(|a| a == "--windows") {
        args = CHANNELS.iter().filter(|e| !needs_account(e)).map(|e| format!("window:{}", e.id)).collect();
    }
    if args.is_empty() {
        args = ["cnews", "france-2", "bfmtv"].map(String::from).to_vec();
    }
    for id in &args {
        match run(&client, &storage, id, false) {
            Ok(report) => println!("ok   {id}: {report}"),
            Err(e) => {
                failed = true;
                println!("FAIL {id}: {e}");
            }
        }
    }
    if failed { ExitCode::FAILURE } else { ExitCode::SUCCESS }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn redact_keeps_host_and_last_segment() {
        assert_eq!(
            redact(r#"https://a.b/tok=1~h=2/m.m3u8?token=x: Http(403) at \"http://c.d/p?s=2\" and https://e.f"#),
            r#"https://a.b/…/m.m3u8: Http(403) at \"http://c.d/…/p\" and https://e.f/…/"#
        );
    }

    #[test]
    fn a_sign_in_prompt_fails_only_a_pick_expected_to_be_free() {
        assert_eq!(signed_out(false, "playing needs an account".into()), Ok("playing needs an account".into()));
        assert_eq!(
            signed_out(true, "playing needs an account".into()),
            Err("expected to play without an account, but playing needs an account".into())
        );
    }

    #[test]
    fn canaries_cover_every_kind_once() {
        let picks = canaries();
        assert_eq!(picks.len(), picks.iter().map(|(k, _)| k).collect::<std::collections::HashSet<_>>().len());
        assert!(picks.contains(&("tf1plus", Some("lci"))));
        assert!(picks.contains(&("m6plus", None)));
        assert!(picks.contains(&("francetv-replay", Some("replay:france-2_journal-20h00"))));
        assert!(picks.contains(&("arte-replay", Some("replay:arte:RC-014085"))));
        assert!(picks.contains(&("rmc-replay", Some(RMC_REPLAY))));
        assert!(picks.contains(&("francetv-partner-replay", Some("replay:lcp_questions-au-gouvernement"))));
        assert!(picks.contains(&("francetv-replays", Some("replays"))));
        assert!(picks.contains(&("m6-replay", Some("replay:m6:1252"))));
        assert!(picks.contains(&("m6-listing", Some("m6-listing"))));
        assert!(picks.contains(&("novo19-replay", Some("replay:novo19:5bb49c40-d48a-44de-8256-48fa259ad8b3_565BFFb"))));
        assert!(picks.contains(&("dailymotion-replay", Some("replay:dm:cnews:la_matinale"))));
        assert!(picks.contains(&("t18-replay", Some("replay:dm:t18:chez-calvi-33869"))));
        assert!(picks.contains(&("dailymotion-listing", Some("dm-listing"))));
        assert!(picks.contains(&("tv5monde-replay", Some("replay:tv5:107519472_74079A"))));
        assert!(picks.contains(&("tf1-replay", Some("replay:tf1:lci/20h-rochebin"))));
        assert!(picks.contains(&("guide", Some("guide"))));
        assert!(picks.contains(&("catchup", Some("catchup:france-2"))));
        assert!(SIGN_IN_PICKS.iter().all(|k| picks.iter().any(|(kind, pick)| kind == k && pick.is_some())));
    }
}
