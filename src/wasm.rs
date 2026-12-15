//! The component boundary: the Nightglass contract's exports and imports, from the `nightglass-plugin` crate, adapted to
//! the plain Rust of the crate.

use crate::{host, model};

use nightglass_plugin::types::{Catalog, Channel, Config, Episode, Error, LicenseRequest, Media, Movie, Playback, ProviderInfo, Series};
use nightglass_plugin::{Guest, export};

const UPDATE: &str = concat!(
    r#"{"version":""#,
    env!("CARGO_PKG_VERSION"),
    r#"","manifest":"https://github.com/MarcDownHQ/Antenne/releases/latest/download/update.json"}"#,
);

#[used]
#[unsafe(link_section = "nightglass.update")]
static UPDATE_SECTION: [u8; UPDATE.len()] = *UPDATE.as_bytes().first_chunk().unwrap();

struct Antenne;

fn error(e: model::Error) -> Error {
    match e {
        model::Error::Http(status) => Error::Http(status),
        model::Error::AuthFailed => Error::AuthFailed,
        model::Error::BadResponse(m) => Error::BadResponse(m),
        model::Error::Network(m) => Error::Network(m),
        model::Error::Setting(m) => Error::Setting(m),
        model::Error::ActionRequired(p) => {
            Error::ActionRequired(nightglass_plugin::types::Prompt { message: p.message, url: p.url, code: p.code, retry_in: p.retry_in })
        }
    }
}

struct HostHttp;

impl host::Http for HostHttp {
    fn send(&self, request: &host::Request) -> Result<host::Response, model::Error> {
        use nightglass_plugin::http;
        let request = http::Request {
            method: request.method.clone(),
            url: request.url.clone(),
            headers: request.headers.clone(),
            body: request.body.clone(),
            browser: request.browser.map(browser),
        };
        match http::send(&request) {
            Ok(r) => Ok(host::Response { status: r.status, headers: r.headers, body: r.body }),
            Err(e) => Err(from_error(e)),
        }
    }
}

struct HostStorage;

impl host::Storage for HostStorage {
    fn get(&self, key: &str) -> Option<String> {
        nightglass_plugin::storage::get(key)
    }

    fn set(&self, key: &str, value: &str, ttl: Option<u32>, persist: bool) -> Result<(), String> {
        nightglass_plugin::storage::set(key, value, ttl, persist)
    }

    fn delete(&self, key: &str) {
        nightglass_plugin::storage::delete(key);
    }
}

fn browser(b: model::Browser) -> nightglass_plugin::types::Browser {
    use nightglass_plugin::types::Browser;
    match b {
        model::Browser::Chrome => Browser::Chrome,
        model::Browser::Edge => Browser::Edge,
        model::Browser::Firefox => Browser::Firefox,
        model::Browser::Safari => Browser::Safari,
    }
}

fn from_error(e: Error) -> model::Error {
    match e {
        Error::Http(status) => model::Error::Http(status),
        Error::AuthFailed => model::Error::AuthFailed,
        Error::BadResponse(m) => model::Error::BadResponse(m),
        Error::Network(m) => model::Error::Network(m),
        Error::Setting(m) => model::Error::Setting(m),
        Error::ActionRequired(p) => {
            model::Error::ActionRequired(model::Prompt { message: p.message, url: p.url, code: p.code, retry_in: p.retry_in })
        }
    }
}

fn playback(p: model::Playback) -> Playback {
    Playback {
        url: p.url,
        headers: p.headers,
        relay: p.relay.map(|r| nightglass_plugin::types::Relay { browser: r.browser.map(browser), filter: r.filter }),
        tracks: Vec::new(),
        chapters: Vec::new(),
        drm: p.drm.map(drm),
    }
}

fn drm(d: model::Drm) -> nightglass_plugin::types::Drm {
    use nightglass_plugin::types::{Drm, KeySystem, Manifest};
    Drm {
        key_system: KeySystem::Widevine,
        manifest: match d.manifest {
            model::Manifest::Dash => Manifest::Dash,
            model::Manifest::Hls => Manifest::Hls,
        },
        certificate: d.certificate,
        pssh: d.pssh,
        context: d.context,
    }
}

fn license_request(r: LicenseRequest) -> model::LicenseRequest {
    use nightglass_plugin::types::LicenseKind;
    let kind = match r.kind {
        LicenseKind::Request => model::LicenseKind::Request,
        LicenseKind::Renewal => model::LicenseKind::Renewal,
        LicenseKind::Release => model::LicenseKind::Release,
        LicenseKind::Certificate => model::LicenseKind::Certificate,
    };
    model::LicenseRequest { kind, challenge: r.challenge, url: r.url, context: r.context }
}

fn channel(c: model::Channel) -> Channel {
    Channel {
        id: c.id,
        name: c.name,
        number: c.number,
        group: c.group,
        logo: c.logo,
        epg_id: c.epg_id,
        stream: c.stream,
        headers: Vec::new(),
        catchup_window: c.catchup_window,
        protected: c.protected,
    }
}

fn movie(m: model::Movie) -> Movie {
    Movie {
        id: m.id,
        name: m.name,
        group: m.group,
        poster: m.poster,
        stream: m.stream,
        rating: None,
        plot: m.plot,
        duration: m.duration,
        available_until: m.available_until,
        protected: false,
    }
}

fn series(s: model::Series) -> Series {
    Series { id: s.id, name: s.name, group: s.group, poster: s.poster, rating: None, plot: s.plot }
}

fn episode(e: model::Episode) -> Episode {
    Episode {
        id: e.id,
        title: e.title,
        season: e.season,
        number: e.number,
        stream: e.stream,
        plot: e.plot,
        aired: e.aired,
        duration: e.duration,
        thumbnail: e.thumbnail,
        available_until: e.available_until,
        protected: false,
    }
}

fn to_catalog(catalog: model::Catalog) -> Catalog {
    Catalog {
        channels: catalog.channels.into_iter().map(channel).collect(),
        movies: catalog.movies.into_iter().map(movie).collect(),
        series: catalog.series.into_iter().map(series).collect(),
        epg_url: catalog.epg_url,
        account: None,
        programmes: Vec::new(),
    }
}

impl nightglass_plugin::progressive::Guest for Antenne {
    fn load_live(_config: Config) -> Result<(Catalog, Vec<String>), Error> {
        Ok((to_catalog(crate::catalog::load()), crate::provider::SERVICES.map(String::from).into()))
    }

    fn load_batch(_config: Config, index: u32) -> Result<(Vec<Movie>, Vec<Series>), Error> {
        let (shows, movies) = crate::provider::load_batch(&HostHttp, &HostStorage, index as usize).map_err(error)?;
        Ok((movies.into_iter().map(movie).collect(), shows.into_iter().map(series).collect()))
    }
}

impl Guest for Antenne {
    fn describe() -> ProviderInfo {
        let info: model::ProviderInfo = crate::provider::describe();
        ProviderInfo {
            id: info.id,
            name: info.name,
            fields: Vec::new(),
            resolves_streams: info.resolves_streams,
            presets: info
                .presets
                .into_iter()
                .map(|p| nightglass_plugin::types::Preset { label: p.label, name: p.name, config: p.config })
                .collect(),
        }
    }

    fn load_catalog(config: Config) -> Result<Catalog, Error> {
        let catalog = crate::provider::load_catalog(&HostHttp, &HostStorage, &config).map_err(error)?;
        Ok(to_catalog(catalog))
    }

    fn stream_url(config: Config, channel: Channel) -> Result<Playback, Error> {
        crate::provider::stream_url(&HostHttp, &HostStorage, &config, &channel.id).map(playback).map_err(error)
    }

    fn catchup_url(_config: Config, channel: Channel, start: i64, end: i64) -> Result<Playback, Error> {
        crate::provider::catchup_url(&HostHttp, &HostStorage, &channel.id, start, end).map(playback).map_err(error)
    }

    fn episodes(_config: Config, series: Series) -> Result<Vec<Episode>, Error> {
        crate::provider::episodes(&HostHttp, &series.id).map(|e| e.into_iter().map(episode).collect()).map_err(error)
    }

    fn movie_url(_config: Config, movie: Movie) -> Result<Playback, Error> {
        crate::provider::video_url(&HostHttp, &HostStorage, &movie.stream).map(playback).map_err(error)
    }

    fn episode_url(_config: Config, _series: Series, episode: Episode) -> Result<Playback, Error> {
        crate::provider::video_url(&HostHttp, &HostStorage, &episode.stream).map(playback).map_err(error)
    }
}

impl nightglass_plugin::filter::Guest for Antenne {
    fn filter(config: Config, url: String, media: Media) -> Result<Media, Error> {
        let media = model::Media { content_type: media.content_type, body: media.body };
        let media = crate::provider::filter(&HostStorage, &config, &url, media);
        Ok(Media { content_type: media.content_type, body: media.body })
    }
}

impl nightglass_plugin::license::Guest for Antenne {
    fn license(config: Config, request: LicenseRequest) -> Result<Vec<u8>, Error> {
        crate::provider::license(&HostHttp, &HostStorage, &config, &license_request(request)).map_err(error)
    }
}

export!(Antenne, filter, license, progressive);
