//! The plugin's exports, over any [`Http`](crate::host::Http) and [`Storage`](crate::host::Storage).

use crate::catalog::{self, Source};
use crate::host::{Http, Storage};
use crate::model::{Catalog, Config, Episode, Error, LicenseRequest, Media, Movie, Playback, Preset, ProviderInfo, Relay, Series};
use crate::{
    arte, bfm, canalplus, catchup, dailymotion, dmsites, francetv, hls, m6plus, m6replay, novo19, replays, rmc, rmcreplay, sites, tf1plus,
    tf1replay, tv5monde,
};

pub const ID: &str = "antenne";
pub const NAME: &str = "Antenne";

pub fn describe() -> ProviderInfo {
    ProviderInfo {
        id: ID.into(),
        name: NAME.into(),
        resolves_streams: true,
        presets: vec![Preset { label: "French live TV".into(), name: NAME.into(), config: Vec::new() }],
    }
}

pub const SERVICES: [&str; 8] = ["France TV", "Arte", "RMC BFM Play", "M6+", "Novo19", "Dailymotion", "TV5MONDEplus", "TF1+"];

pub fn load_batch(http: &impl Http, storage: &impl Storage, index: usize) -> Result<(Vec<Series>, Vec<Movie>), Error> {
    Ok(match index {
        0 => replays::listing(http, storage),
        1 => arte::listing(http, storage),
        2 => rmcreplay::listing(http, storage),
        3 => m6replay::listing(http, storage, now()),
        4 => novo19::listing(http, storage),
        5 => dmsites::listing(http, storage, now_secs()),
        6 => tv5monde::listing(http, storage),
        7 => tf1replay::listing(http, storage),
        _ => return Err(Error::BadResponse("unknown replay service".into())),
    })
}

pub fn load_catalog(http: &impl Http, storage: &impl Storage, _config: &Config) -> Result<Catalog, Error> {
    let mut catalog = catalog::load();
    for index in 0..SERVICES.len() {
        let (series, movies) = load_batch(http, storage, index)?;
        catalog.series.extend(series);
        catalog.movies.extend(movies);
    }
    Ok(catalog)
}

/// The live of the channel with this id, resolved now: most addresses are signed and short-lived.
pub fn stream_url(http: &impl Http, storage: &impl Storage, _config: &Config, channel: &str) -> Result<Playback, Error> {
    let entry = catalog::find(channel).ok_or_else(|| Error::BadResponse(format!("unknown channel: {channel}")))?;
    match entry.source {
        Source::Dailymotion { video, embedder } => dailymotion::resolve(http, storage, video, embedder),
        Source::FranceTv { si_id } => francetv::resolve(http, storage, si_id),
        Source::Bfm { path } => bfm::resolve(http, storage, path),
        Source::Kick { slug } => sites::kick(http, slug),
        Source::Equidia { name } => sites::equidia(http, name),
        Source::EasyBroadcast { tenant, event } => sites::easybroadcast(http, tenant, event),
        Source::HdrVisio { page } => sites::hdr_visio(http, page),
        Source::TvMonaco => sites::tv_monaco(http),
        Source::M6plus { code } => m6plus::resolve(http, storage, code, now()),
        Source::Rmc { page } => rmc::resolve(http, storage, page, now()),
        Source::Canalplus { epg } => canalplus::resolve(http, epg, now_ms()),
        Source::Tf1plus { live } => tf1plus::resolve(http, storage, live),
        Source::Static { url } => Ok(Playback::direct(url)),
    }
}

/// Every answer of a relayed playback whose relay filters, before the player gets it.
pub fn filter(storage: &impl Storage, _config: &Config, url: &str, media: Media) -> Media {
    if catchup::window(url).is_some() {
        let cut = catchup::filter(url, &String::from_utf8_lossy(&media.body), now_secs());
        return cut.map_or(media, |body| {
            let kind = if body.starts_with("#EXTM3U") { "application/vnd.apple.mpegurl" } else { "application/dash+xml" };
            Media { content_type: Some(kind.into()), body: body.into_bytes() }
        });
    }
    hls::filter(storage, url, media)
}

/// The programme of `channel` from `start` to `end` (Unix seconds), cut out of the last hours its live keeps.
pub fn catchup_url(http: &impl Http, storage: &impl Storage, channel: &str, start: i64, end: i64) -> Result<Playback, Error> {
    catchup_at(http, storage, channel, start, end, now_secs())
}

fn catchup_at(http: &impl Http, storage: &impl Storage, channel: &str, start: i64, end: i64, now: i64) -> Result<Playback, Error> {
    let entry = catalog::find(channel).ok_or_else(|| Error::BadResponse(format!("unknown channel: {channel}")))?;
    let Some(window) = catchup::window_of(channel) else {
        return Err(Error::BadResponse(format!("no catch-up on {}", entry.name)));
    };
    if start >= end || start > now {
        return Err(Error::BadResponse(format!("{} has not aired that programme yet", entry.name)));
    }
    if start < now - i64::from(window) {
        return Err(Error::BadResponse(format!("{} is kept for the last {} hours", entry.name, window / 3600)));
    }
    let live = match entry.source {
        Source::FranceTv { si_id } => francetv::resolve(http, storage, si_id)?,
        Source::Canalplus { epg } => canalplus::resolve(http, epg, now_ms())?,
        _ => return Err(Error::BadResponse(format!("no catch-up on {}", entry.name))),
    };
    Ok(Playback { url: catchup::mark(&live.url, start, end), relay: Some(Relay { browser: None, filter: true }), ..live })
}

/// The broadcasts of a France TV or TV5Monde Plus programme, the replays of a TF1+ one, or the videos of an arte.tv,
/// RMC BFM Play, M6+, Novo19 or Dailymotion one, listed as a series.
pub fn episodes(http: &impl Http, series: &str) -> Result<Vec<Episode>, Error> {
    if arte::owns(series) {
        return arte::episodes(http, series);
    }
    if rmcreplay::owns(series) {
        return rmcreplay::episodes(http, series);
    }
    if m6replay::owns(series) {
        return m6replay::episodes(http, series);
    }
    if novo19::owns(series) {
        return novo19::episodes(http, series);
    }
    if dmsites::owns(series) {
        return dmsites::episodes(http, series);
    }
    if tv5monde::owns(series) {
        return tv5monde::episodes(http, series);
    }
    if tf1replay::owns(series) {
        return tf1replay::episodes(http, series);
    }
    replays::episodes(http, series)
}

/// A replay, movie or episode, resolved now: `video` is the `stream` the catalog or `episodes` gave.
pub fn video_url(http: &impl Http, storage: &impl Storage, video: &str) -> Result<Playback, Error> {
    if arte::owns(video) {
        return arte::resolve(http, video);
    }
    if rmcreplay::owns(video) {
        return rmcreplay::resolve(http, storage, video, now());
    }
    if m6replay::owns(video) {
        return m6replay::resolve(http, storage, video, now());
    }
    if novo19::owns(video) {
        return novo19::resolve(http, storage, video);
    }
    if dmsites::owns(video) {
        return dmsites::resolve(http, video);
    }
    if tv5monde::owns(video) {
        return tv5monde::resolve(http, storage, video);
    }
    if tf1replay::owns(video) {
        return tf1replay::resolve(http, storage, video);
    }
    if !replays::is_video(video) {
        return Err(Error::BadResponse(format!("not a France TV video: {video}")));
    }
    francetv::resolve(http, storage, video)
}

/// The license server's answer to a message of the host's CDM, for a playback whose `drm` Antenne gave.
pub fn license(http: &impl Http, storage: &impl Storage, _config: &Config, request: &LicenseRequest) -> Result<Vec<u8>, Error> {
    let context: serde_json::Value = serde_json::from_str(&request.context).unwrap_or_default();
    if context["service"] == rmc::SERVICE {
        rmc::license(http, storage, request, now())
    } else if context["service"] == canalplus::SERVICE {
        canalplus::license(http, request, now_ms())
    } else if context["service"] == novo19::SERVICE {
        novo19::license(http, storage, request)
    } else if context["service"] == tv5monde::SERVICE {
        tv5monde::license(http, storage, request, now())
    } else if context["service"] == tf1replay::SERVICE {
        tf1replay::license(http, request)
    } else {
        m6plus::license(http, storage, request, now())
    }
}

fn now_secs() -> i64 {
    i64::try_from(now()).unwrap_or(i64::MAX)
}

fn now() -> u64 {
    now_ms() / 1000
}

fn now_ms() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(0))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{FakeHttp, FakeStorage, fixture};

    #[test]
    fn describes_a_provider_that_resolves_at_play_time() {
        let info = describe();
        assert_eq!(info.id, "antenne");
        assert!(info.resolves_streams);
        assert_eq!(info.presets.len(), 1);
        assert_eq!(info.presets[0].config, Vec::new());
    }

    #[test]
    fn replay_services_are_separate_from_the_live_lineup() {
        let http = FakeHttp::new();
        let storage = FakeStorage::new();
        let mut combined = catalog::load();
        assert_eq!(combined.channels.len(), catalog::CHANNELS.len());
        assert!(combined.epg_url.is_some() && combined.movies.is_empty() && combined.series.is_empty());
        assert_eq!(SERVICES.len(), 8);
        for (index, service) in SERVICES.iter().enumerate() {
            assert_ne!(*service, "");
            let (series, movies) = load_batch(&http, &storage, index).unwrap();
            combined.series.extend(series);
            combined.movies.extend(movies);
        }
        let legacy = load_catalog(&FakeHttp::new(), &FakeStorage::new(), &Vec::new()).unwrap();
        assert_eq!(combined, legacy);
        assert!(load_batch(&http, &storage, SERVICES.len()).is_err());
    }

    #[test]
    fn each_batch_contacts_the_service_named_in_the_progress_report() {
        let expected = [
            ("France TV", "api-mobile.yatta.francetv.fr"),
            ("Arte", "api-cdn.arte.tv"),
            ("RMC BFM Play", "bff.rmcplus.fr"),
            ("M6+", "front-auth.6cloud.fr"),
            ("Novo19", "novo19-bff.ouest-france.fr"),
            ("Dailymotion", "api.dailymotion.com"),
            ("TV5MONDEplus", "api.tv5mondeplus.com"),
            ("TF1+", "www.tf1.fr"),
        ];
        assert_eq!(SERVICES.len(), expected.len());
        for (index, (name, host)) in expected.into_iter().enumerate() {
            assert_eq!(SERVICES[index], name);
            let http = FakeHttp::new();
            load_batch(&http, &FakeStorage::new(), index).unwrap();
            let prefix = format!("https://{host}/");
            assert!(http.urls().iter().any(|url| url.starts_with(&prefix)), "{name}");
        }
    }

    #[test]
    fn the_catalog_needs_no_setting() {
        let catalog = load_catalog(&FakeHttp::new(), &FakeStorage::new(), &Vec::new()).unwrap();
        assert_eq!(catalog.channels.len(), catalog::CHANNELS.len());
        assert_eq!(catalog.series.len(), replays::CURATED.len());
        assert_eq!(catalog.movies, Vec::new());
    }

    #[test]
    fn resolves_a_channel_by_id() {
        let meta = "https://www.dailymotion.com/player/metadata/video/x3b68jn?embedder=";
        let http =
            FakeHttp::new().on(meta, 200, &fixture("dm-metadata-cnews.json")).on("https://cdndirector.dailymotion.com/*", 200, "#EXTM3U");
        let playback = stream_url(&http, &FakeStorage::new(), &Vec::new(), "cnews").unwrap();
        assert!(playback.url.starts_with("https://cdndirector.dailymotion.com/cdn/live/video/x3b68jn.m3u8?"));
    }

    #[test]
    fn france_tv_channels_resolve_through_k7() {
        let storage =
            FakeStorage::new().with(&crate::francetv::kept_address("006194ea-117d-4bcf-94a9-153d999c59ae"), "https://a.test/f2.m3u8");
        assert_eq!(stream_url(&FakeHttp::new(), &storage, &Vec::new(), "france-2"), Ok(Playback::direct("https://a.test/f2.m3u8")));
    }

    #[test]
    fn france_tv_replays_resolve_through_k7() {
        let video = "acd346de-35ba-4eef-b757-52b73b718cb0";
        let storage = FakeStorage::new().with(&crate::francetv::kept_address(video), "https://a.test/jt.m3u8");
        assert_eq!(video_url(&FakeHttp::new(), &storage, video), Ok(Playback::direct("https://a.test/jt.m3u8")));
    }

    #[test]
    fn arte_replays_join_the_catalog_and_resolve_by_their_prefix() {
        let http = FakeHttp::new()
            .on("https://api-cdn.arte.tv/api/emac/v4/fr/app/pages/*", 200, &fixture("arte-page-SER.json"))
            .on("https://api-cdn.arte.tv/api/emac/v4/fr/app/collections/RC-014085", 200, &fixture("arte-collection-RC-014085.json"))
            .on("https://api.arte.tv/api/player/v2/config/fr/128877-000-A", 200, &fixture("arte-config-128877-000-A.json"));
        let catalog = load_catalog(&http, &FakeStorage::new(), &Vec::new()).unwrap();
        assert_eq!(catalog.series.len(), replays::CURATED.len() + 5);
        assert!(catalog.movies.iter().all(|m| m.stream.starts_with("arte:")));
        assert_eq!(episodes(&http, "arte:RC-014085").unwrap().len(), 2);
        assert!(video_url(&http, &FakeStorage::new(), "arte:128877-000-A").unwrap().url.ends_with("128877-000-A.m3u8"));
    }

    #[test]
    fn rmc_replays_join_the_catalog_and_resolve_by_their_prefix() {
        const PROGRAMMES: &str = "https://bff.rmcplus.fr/v1/composant/contenu/carrou-hybrid-tous-les-replays-rmc-story-1?source=cms&type=rail&page_id=rmc-story&page_size=200&page_number=";
        let http = FakeHttp::new()
            .on(
                "https://bff.rmcplus.fr/v1/page?page_type=default&page_id=rmc-story&model=androidtv-ott",
                200,
                &fixture("rmc-replay-channel-rmc-story.json"),
            )
            .on(&format!("{PROGRAMMES}1&model=androidtv-ott"), 200, &fixture("rmc-replay-programmes-rmc-story-1.json"))
            .on(&format!("{PROGRAMMES}2&model=androidtv-ott"), 200, &fixture("rmc-replay-programmes-rmc-story-2.json"))
            .on(
                "https://bff.rmcplus.fr/v1/page?page_type=fip&page_id=938451661527&model=androidtv-ott",
                200,
                &fixture("rmc-replay-fip-938451661527.json"),
            )
            .on("https://bff.rmcplus.fr/v1/page?page_type=player&*", 200, &fixture("rmc-page-rmc-story.json"));
        let catalog = load_catalog(&http, &FakeStorage::new(), &Vec::new()).unwrap();
        assert_eq!(catalog.series.len(), replays::CURATED.len() + 4);
        assert!(catalog.movies.iter().all(|m| m.stream.starts_with("rmc:")));
        assert_eq!(episodes(&http, "rmc:fip:938451661527").unwrap().len(), 3);
        let playback = video_url(&http, &crate::rmc::tests::signed_in(), "rmc:1020991127658").unwrap();
        assert!(playback.drm.is_some());
    }

    #[test]
    fn m6_replays_join_the_catalog_and_resolve_by_their_prefix() {
        use crate::m6plus::tests::{JWT, paired};
        let http = FakeHttp::new()
            .on(JWT, 200, r#"{"token":"anon"}"#)
            .on("https://layout.6cloud.fr/*", 200, &fixture("m6-layout-m6replay-4.json"))
            .on(
                "https://hbbtv.middleware.6play.fr/6play/v2/platforms/smarttv/services/6play/programs/1252/*",
                200,
                &fixture("m6-videos-1252.json"),
            )
            .on(
                "https://hbbtv.middleware.6play.fr/6play/v2/platforms/smarttv/services/6play/videos/*",
                200,
                &fixture("m6-video-clip_13198583.json"),
            )
            .on("https://drm.6cloud.fr/*", 200, r#"{"token":"up"}"#);
        let catalog = load_catalog(&http, &FakeStorage::new(), &Vec::new()).unwrap();
        assert_eq!(catalog.movies.iter().filter(|m| m.stream.starts_with("m6:")).count(), 3);
        assert_eq!(episodes(&http, "m6:1252").unwrap().len(), 2);
        let playback = video_url(&http, &paired().with(m6plus::TOKEN, "box"), "m6:clip_13198583").unwrap();
        assert!(playback.drm.is_some());
    }

    #[test]
    fn dailymotion_replays_join_the_catalog_and_resolve_by_their_prefix() {
        let vod_meta = "https://www.dailymotion.com/player/metadata/video/xc3s1pe?embedder=";
        let meta: serde_json::Value = serde_json::from_str(&fixture("dm-metadata-vod.json")).unwrap();
        let http = FakeHttp::new()
            .on("https://t18.fr/api/products/14550/replays?p=1", 200, &fixture("t18-replays-33869.json"))
            .on("https://t18.fr/api/products/14550/replays?p=2", 200, "[]")
            .on("https://t18.fr/*", 200, &fixture("t18-cat-docs-t18.html"))
            .on(vod_meta, 200, &fixture("dm-metadata-vod.json"))
            .on(meta["qualities"]["auto"][0]["url"].as_str().unwrap(), 200, "#EXTM3U");
        let catalog = load_catalog(&http, &FakeStorage::new(), &Vec::new()).unwrap();
        assert_eq!(catalog.series.len(), replays::CURATED.len() + 2);
        assert!(catalog.movies.iter().all(|m| m.stream.starts_with("dm:t18:")));
        assert_eq!(episodes(&http, "dm:t18:sans-collier-14550").unwrap().len(), 3);
        assert!(video_url(&http, &FakeStorage::new(), "dm:xc3s1pe").unwrap().url.contains("/cdn/manifest/video/xc3s1pe.m3u8"));
    }

    #[test]
    fn tv5monde_replays_join_the_catalog_and_resolve_and_license_by_their_prefix() {
        let content = "https://api.tv5mondeplus.com/v1/customer/TV5MONDE/businessunit/TV5MONDEplus/content/";
        let exposure = "https://api.tv5mondeplus.com/v2/customer/TV5MONDE/businessunit/TV5MONDEplus/";
        let http = FakeHttp::new()
            .on(&format!("{content}asset?assetType=MOVIE&*"), 200, &fixture("tv5-assets-MOVIE.json"))
            .on(&format!("{content}asset?assetType=TV_SHOW&*"), 200, &fixture("tv5-assets-TV_SHOW.json"))
            .on(&format!("{content}asset/107530128_74079A/season?*"), 200, &fixture("tv5-seasons-107530128_74079A.json"))
            .on(&format!("{exposure}auth/anonymous"), 200, &fixture("tv5-anonymous.json"))
            .on(&format!("{exposure}entitlement/105879059_74079A/play"), 200, &fixture("tv5-play-105879059_74079A.json"))
            .on("https://exposure.api.redbee.live/v2/license/*", 200, "LICENSE");
        let storage = FakeStorage::new();
        let catalog = load_catalog(&http, &storage, &Vec::new()).unwrap();
        assert_eq!(catalog.series.len(), replays::CURATED.len() + 3);
        assert_eq!(catalog.movies.iter().filter(|m| m.stream.starts_with("tv5:")).count(), 2);
        assert_eq!(episodes(&http, "tv5:107530128_74079A").unwrap().len(), 4);
        let playback = video_url(&http, &storage, "tv5:105879059_74079A").unwrap();
        let drm = playback.drm.unwrap();
        let request =
            LicenseRequest { kind: crate::model::LicenseKind::Request, challenge: vec![8, 4], url: playback.url, context: drm.context };
        assert_eq!(license(&http, &storage, &Vec::new(), &request).unwrap(), b"LICENSE");
    }

    #[test]
    fn tf1_plus_replays_join_the_catalog_resolve_by_their_prefix_and_get_their_license() {
        use crate::tf1plus::tests::signed_in;
        let mediainfo =
            "https://mediainfo.tf1.fr/mediainfocombo/aa693203-9f33-4b24-b2ba-9f2afd1fad87?context=MYTF1&format=dash&pver=5029000";
        let http = FakeHttp::new()
            .on("https://www.tf1.fr/tmc/programmes-tv", 200, &fixture("tf1-programmes-tv-tmc.html"))
            .on("https://www.tf1.fr/tf1/demain-nous-appartient/videos/replay", 200, &fixture("tf1-replay-demain-nous-appartient.html"))
            .on(mediainfo, 200, &fixture("tf1-mediainfo-replay.json"))
            .on("https://dgmw.prod.p.tf1.fr/acquire?*", 200, "\u{8}\u{5}");
        let catalog = load_catalog(&http, &FakeStorage::new(), &Vec::new()).unwrap();
        assert_eq!(catalog.series.len(), replays::CURATED.len() + 2);
        assert!(catalog.movies.iter().all(|m| m.stream.starts_with("tf1:tmc/")));
        let episodes = episodes(&http, "tf1:tf1/demain-nous-appartient").unwrap();
        let playback = video_url(&http, &signed_in(), &episodes[0].stream).unwrap();
        let drm = playback.drm.unwrap();
        assert_eq!(drm.manifest, crate::model::Manifest::Dash);
        let request =
            LicenseRequest { kind: crate::model::LicenseKind::Request, challenge: vec![8, 4], url: playback.url, context: drm.context };
        assert_eq!(license(&http, &signed_in(), &Vec::new(), &request), Ok(vec![8, 5]));
    }

    #[test]
    fn every_other_source_resolves_through_its_player() {
        let http = FakeHttp::new()
            .on("https://kick.com/*", 200, r#"{"livestream":{},"playback_url":"https://k.test/a.m3u8"}"#)
            .on("https://api.equidia.fr/*", 200, r#"{"primary":"https://e.test/a.m3u8"}"#)
            .on("https://captaprod.player.easybroadcast.io/*", 200, r#"{"stream":"https://eb.test/a.m3u8"}"#)
            .on("https://www.tv7.fr/", 200, &fixture("tv7-home.html"))
            .on("https://www.tv7.fr/visionneuse/*", 200, r#"{"files":{"auto":"https://kd.test/manifest.mpd"}}"#)
            .on("https://videos.tvmonaco.com/*", 200, r#"{"external_stream":{"url":"https://m.test/a.m3u8"}}"#);
        let storage = FakeStorage::new().with("bfm:lyon/en-direct/", "https://b.test/lyon.m3u8");
        let url = |id: &str| stream_url(&http, &storage, &Vec::new(), id).unwrap().url;
        assert_eq!(url("bfm-lyon"), "https://b.test/lyon.m3u8");
        assert_eq!(url("tg-plus"), "https://k.test/a.m3u8");
        assert_eq!(url("equidia"), "https://e.test/a.m3u8");
        assert_eq!(url("tvr"), "https://eb.test/a.m3u8");
        assert_eq!(url("tv7-colmar"), "https://kd.test/playlist.m3u8");
        assert_eq!(url("tv-monaco"), "https://m.test/a.m3u8");
        assert_eq!(url("kto"), "https://livekto.akamaized.net/hls/live/20000018/ktotv/master.m3u8");
    }

    #[test]
    fn m6_plus_channels_resolve_to_a_widevine_live_and_get_their_license() {
        use crate::m6plus::tests::{LIVE_M6, UPFRONT_M6, paired};
        let live = r#"{"M6":[{"live":{"assets":[{"type":"delta_dashcenc_h264","video_quality":"hd","full_physical_path":"https://m6.test/a.mpd"}]}}]}"#;
        let http = FakeHttp::new().on(LIVE_M6, 200, live).on(UPFRONT_M6, 200, r#"{"token":"up"}"#).on(
            crate::drmtoday::LICENSE,
            200,
            r#"{"status":"OK","license":"CAU="}"#,
        );
        let storage = paired().with(m6plus::TOKEN, "box");
        let playback = stream_url(&http, &storage, &Vec::new(), "m6").unwrap();
        assert_eq!(playback.url, "https://m6.test/a.mpd");
        let drm = playback.drm.unwrap();
        let request =
            LicenseRequest { kind: crate::model::LicenseKind::Certificate, challenge: vec![8, 4], url: playback.url, context: drm.context };
        assert_eq!(license(&http, &storage, &Vec::new(), &request), Ok(vec![8, 5]));
    }

    #[test]
    fn tf1_plus_channels_resolve_to_their_clear_live() {
        use crate::tf1plus::tests::{LCI, START, TF1, signed_in};
        let http = FakeHttp::new().on(LCI, 200, &fixture("tf1-mediainfo-lci.json")).on(TF1, 200, &fixture("tf1-mediainfo-tf1.json"));
        let lci = stream_url(&http, &FakeStorage::new(), &Vec::new(), "lci").unwrap();
        assert!(lci.url.ends_with("/LCI.m3u8") && lci.drm.is_none());
        assert!(stream_url(&http, &signed_in(), &Vec::new(), "tf1").unwrap().url.ends_with("/cmaf/out/TF1.m3u8"));
        let refused = http.on("https://mediainfo.tf1.fr/*", 200, &fixture("tf1-mediainfo-refused.json")).on(
            START,
            200,
            r#"{"device_code":"d","user_code":"c"}"#,
        );
        assert!(matches!(stream_url(&refused, &FakeStorage::new(), &Vec::new(), "tfx"), Err(Error::ActionRequired(_))));
    }

    #[test]
    fn rmc_channels_resolve_to_a_widevine_live_and_get_their_license() {
        use crate::rmc::tests::{LICENSE, PAGE_STORY, signed_in};
        let http = FakeHttp::new().on(PAGE_STORY, 200, &fixture("rmc-page-rmc-story.json")).on(LICENSE, 200, "\u{8}\u{5}");
        let storage = signed_in();
        let playback = stream_url(&http, &storage, &Vec::new(), "rmc-story").unwrap();
        let drm = playback.drm.unwrap();
        assert_eq!(drm.manifest, crate::model::Manifest::Hls);
        let request =
            LicenseRequest { kind: crate::model::LicenseKind::Request, challenge: vec![8, 4], url: playback.url, context: drm.context };
        assert_eq!(license(&http, &storage, &Vec::new(), &request), Ok(vec![8, 5]));
        assert_eq!(http.urls().last().map(String::as_str), Some(LICENSE));
    }

    #[test]
    fn cstar_resolves_to_a_widevine_live_and_gets_its_license() {
        let http = FakeHttp::new()
            .on("https://pass-api-v2.canal-plus.com/*", 200, &fixture("canalplus-token.json"))
            .on("https://ltv.services.canalplustech.pro/api/V4/zones/cpfra/devices/3/*", 200, &fixture("canalplus-init.json"))
            .on("https://routemeup.canalplus-bo.net/*", 200, &fixture("canalplus-route-cstar.json"))
            .on("https://ltv.services.canalplustech.pro/api/V4/zones/cpfra/devices/31/*", 200, &fixture("canalplus-license.json"));
        let storage = FakeStorage::new();
        let playback = stream_url(&http, &storage, &Vec::new(), "cstar").unwrap();
        let drm = playback.drm.unwrap();
        assert_eq!(drm.manifest, crate::model::Manifest::Dash);
        let request =
            LicenseRequest { kind: crate::model::LicenseKind::Request, challenge: vec![8, 4], url: playback.url, context: drm.context };
        assert_eq!(license(&http, &storage, &Vec::new(), &request), Ok(vec![8, 2]));
        assert!(http.urls().last().is_some_and(|u| u.ends_with("/providers/Widevine/jobs/GetLicence")));
        assert!(storage.values.borrow().is_empty());
    }

    #[test]
    fn a_novo19_video_resolves_to_a_widevine_dash_and_gets_its_license() {
        let http = FakeHttp::new()
            .on(
                "https://exposure.api.redbee.live/v2/customer/OuestFrance/businessunit/novoplus/auth/*",
                200,
                &fixture("novo19-anonymous.json"),
            )
            .on("https://exposure.api.redbee.live/v2/customer/*", 200, &fixture("novo19-play-widevine.json"))
            .on("https://exposure.api.redbee.live/v2/license/*", 200, "license");
        let storage = FakeStorage::new();
        let playback = video_url(&http, &storage, "novo19:OF-00001954-05-0014_565BFFb").unwrap();
        let drm = playback.drm.unwrap();
        let request =
            LicenseRequest { kind: crate::model::LicenseKind::Request, challenge: vec![8, 4], url: playback.url, context: drm.context };
        assert_eq!(license(&http, &storage, &Vec::new(), &request), Ok(b"license".to_vec()));
        assert!(http.urls().last().is_some_and(|u| u.contains("/novoplus/widevine?")));
    }

    #[test]
    fn a_novo19_series_lists_its_videos() {
        assert!(matches!(episodes(&FakeHttp::new(), "novo19:x"), Err(Error::Network(u)) if u.contains("novo19-bff.ouest-france.fr")));
    }

    #[test]
    fn a_past_programme_of_a_france_tv_live_is_its_marked_live_through_a_filtering_relay() {
        let storage =
            FakeStorage::new().with(&crate::francetv::kept_address("006194ea-117d-4bcf-94a9-153d999c59ae"), "https://a.test/f2.m3u8?t=1");
        let playback = catchup_at(&FakeHttp::new(), &storage, "france-2", 1000, 2000, 3000).unwrap();
        assert_eq!(playback.url, "https://a.test/f2.m3u8?t=1&antenne_window=1000-2000");
        assert_eq!(playback.relay, Some(Relay { browser: None, filter: true }));
        let none = FakeHttp::new();
        let refused = |channel: &str, start: i64, end: i64| match catchup_at(&none, &storage, channel, start, end, 20_000) {
            Err(Error::BadResponse(m)) => m,
            other => panic!("{other:?}"),
        };
        assert!(refused("france-3-bretagne", 19_000, 19_500).contains("no catch-up on France 3 Bretagne"));
        assert!(refused("france-2", 19_000, 19_000).contains("not aired"));
        assert!(refused("france-2", 21_000, 22_000).contains("not aired"));
        assert!(refused("france-2", 1000, 2000).contains("last 4 hours"));
        assert!(refused("tf1-x", 1, 2).contains("unknown channel"));
    }

    #[test]
    fn a_past_programme_of_cstar_is_its_marked_manifest_through_a_filtering_relay() {
        let now = 1_796_106_609;
        let playback = catchup_at(&crate::canalplus::fake_cstar(), &FakeStorage::new(), "cstar", now - 7200, now - 5400, now).unwrap();
        assert!(playback.url.ends_with(&format!("/cstar-hd.mpd?antenne_window={}-{}", now - 7200, now - 5400)), "{}", playback.url);
        assert_eq!(playback.relay, Some(Relay { browser: None, filter: true }));
        assert!(playback.drm.is_some_and(|d| d.manifest == crate::model::Manifest::Dash));
        let refused = catchup_at(&FakeHttp::new(), &FakeStorage::new(), "cstar", now - 9 * 3600, now - 8 * 3600, now);
        assert!(matches!(refused, Err(Error::BadResponse(m)) if m.contains("last 8 hours")));
    }

    #[test]
    fn a_marked_playlist_is_cut_and_anything_else_passes() {
        let variant = fixture("ftv-live-variant-france-2.m3u8");
        let url = catchup::mark("https://a.test/v.m3u8", 1_796_311_535, 1_796_311_555);
        let cut = filter(&FakeStorage::new(), &Vec::new(), &url, Media { content_type: None, body: variant.into_bytes() });
        assert_eq!(cut.content_type.as_deref(), Some("application/vnd.apple.mpegurl"));
        assert!(String::from_utf8(cut.body).unwrap().ends_with("#EXT-X-ENDLIST\n"));
        let segment = Media { content_type: None, body: b"ts".to_vec() };
        assert_eq!(filter(&FakeStorage::new(), &Vec::new(), &url, segment.clone()), segment);
        let mpd = fixture("canalplus-dvr-cstar.mpd");
        let url = catchup::mark("https://a.test/cstar.mpd", 1_797_571_110, 1_797_571_140);
        let cut = filter(&FakeStorage::new(), &Vec::new(), &url, Media { content_type: None, body: mpd.into_bytes() });
        assert_eq!(cut.content_type.as_deref(), Some("application/dash+xml"));
        assert!(String::from_utf8(cut.body).unwrap().contains(r#"type="static""#));
    }

    #[test]
    fn filters_relayed_answers() {
        let media = Media { content_type: None, body: b"segment".to_vec() };
        assert_eq!(filter(&FakeStorage::new(), &Vec::new(), "https://a.test/1.ts", media.clone()), media);
    }

    #[test]
    fn unknown_channels_and_replays_are_clear_errors() {
        let none = FakeHttp::new();
        assert_eq!(
            stream_url(&none, &FakeStorage::new(), &Vec::new(), "culturebox"),
            Err(Error::BadResponse("unknown channel: culturebox".into()))
        );
        assert!(
            matches!(catchup_url(&none, &FakeStorage::new(), "cnews", 0, 1), Err(Error::BadResponse(m)) if m.contains("no catch-up on CNews"))
        );
        assert!(episodes(&none, "france-2_journal-20h00").is_err());
        assert!(
            matches!(video_url(&none, &FakeStorage::new(), "../france-2"), Err(Error::BadResponse(m)) if m.contains("not a France TV video"))
        );
        let request = LicenseRequest {
            kind: crate::model::LicenseKind::Request,
            challenge: vec![8, 1],
            url: "https://a.test/a.mpd".into(),
            context: String::new(),
        };
        let refused = license(&none, &FakeStorage::new(), &Vec::new(), &request);
        assert!(matches!(refused, Err(Error::BadResponse(m)) if m.contains("not an M6+ playback")));
    }
}
