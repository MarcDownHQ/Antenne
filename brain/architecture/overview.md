# Overview

One crate, `antenne`, built two ways:

- for `wasm32-wasip2` as a `cdylib`: the component Nightglass loads, `antenne.wasm`;
- natively as an `rlib`: what the tests, the coverage and the smoke check run.

Only `src/wasm.rs` is wasm-specific (`#[cfg(target_family = "wasm")]`). It implements `Guest`, `progressive::Guest`,
`filter::Guest` and `license::Guest` of the `nightglass-plugin` crate (the contract's bindings) by calling `provider`, and adapts
the host imports to two traits: `HostHttp` implements `Http` with `http.send`, `HostStorage` implements `Storage` with
`storage`. Everything else is plain Rust over those traits, so it builds and is tested on the host.

## Modules

| Module | Role |
| --- | --- |
| `model` | The WIT records Antenne produces or reads, as plain Rust: `ProviderInfo`, `Channel`, `Catalog`, `Movie`, `Series`, `Episode`, `Playback`, `Relay`, `Drm`, `LicenseRequest`, `Media`, `Prompt`, `Error` |
| `host` | `Request` (GET and POST), `Response`, the `Http` and `Storage` traits, query escaping, the browser User-Agent, random bytes, hex and v4 UUIDs |
| `provider` | The exports: `describe`, `load_catalog`, `load_batch` (one replay service), `stream_url` (dispatch by source), `episodes` and `video_url` (France TV, arte.tv, RMC BFM Play, M6+, Novo19, TV5Monde Plus, TF1+ and Dailymotion replays), `catchup_url` (France TV and CStar catch-up), `filter`, `license`, the clock |
| `catalog` | The compiled-in channel table returned by `load-live`, its `Source` for each channel, the guide address and the guide id of each channel it covers |
| `dailymotion` | Metadata, master checks, retries, the ladder memory, a video on demand's master |
| `hls` | Master parsing: the one-encoder filter, the tallest variant |
| `francetv` | Country, k7, hdfauth, the kept signature |
| `arte` | The arte.tv replay listing, a series' videos by season, a video's HLS master |
| `dmsites` | The replays of LCP, Public Sénat, L'Équipe, CNews (Dailymotion accounts) and T18 (t18.fr's pages), a programme's videos, a T18 page's private video |
| `novo19` | The Novo19 replay listing, a series' videos by season, a video's clear HLS or Widevine DASH, its license relay |
| `rmcreplay` | The RMC BFM Play replay listing, a programme's videos, a video played through `rmc` |
| `tv5monde` | The TV5Monde Plus replay listing, a programme's episodes by season, a video's Widevine DASH and its license relay |
| `replays` | The France TV replay listing (curated, then every france.tv page), a programme's broadcasts, the video ids accepted back |
| `catchup` | The channels with catch-up and their windows, the window mark, cutting a live playlist to a programme |
| `mpd` | Cutting a live DASH manifest's timelines to a programme, as a static manifest |
| `bfm` | The BFM live pages |
| `sites` | Kick, Equidia, EasyBroadcast, `HDR_VISIO`, TV Monaco |
| `m6plus` | The M6+ pairing, its signed calls and box token, the lives, DRMtoday's license token and licenses |
| `m6replay` | The M6+ replay listing of the channel pages, a programme's free videos, a video's Widevine DASH manifest |
| `rmc` | The RMC BFM Play TV code sign-in, its refresh and access tokens, the lives and their play token, licenses |
| `canalplus` | canalplus.com's anonymous Pass token, its live channel list and stream routes, licenses |
| `tf1plus` | The TF1+ TV code sign-in, its rotating refresh token and access token, the mediainfo lookup of the clear lives |
| `tf1replay` | The TF1+ replay listing from tf1.fr's pages, a programme's free replays, their Widevine DASH and its license |
| `drmtoday` | Posting a CDM message to DRMtoday and unwrapping its answer, for M6+ and RMC BFM Play |
| `html` | Reading an attribute or a JSON block out of a page, a Next.js page's flight rows |
| `testing` | `FakeHttp` (answers by URL, in turn), `FakeStorage`, fixtures (tests only) |

## A play, end to end

1. Nightglass calls `stream-url` with the channel. Antenne finds the entry by `channel.id` (the catalog's `stream`
   is a stand-in, `https://antenne.invalid/<id>`, because the host drops channels whose stream is not a network
   address).
2. The entry's `Source` picks the resolver, which asks the service and returns a `Playback`: the address, and for
   Dailymotion a relay with a Chrome handshake and the filter on (off for a Dailymotion replay).
3. Through a relay, every answer of the stream comes back through `filter`, which only rewrites Dailymotion masters
   and the playlists or manifest of a catch-up.
4. A playback with `drm` (the M6+, RMC BFM Play and canalplus.com channels, the TF1+ replays) is always relayed: Nightglass's CDM asks for its keys through the
   `license` export, which Antenne sends to the license server, and the relay serves the player a clear stream.

## What is kept between calls

Each call runs in a fresh instance, so anything worth keeping goes through `Storage`. Losing it costs requests,
never a play: a failed `set` is ignored. The exceptions are the sign-ins: losing `m6:device` or `m6:account` means
pairing M6+ again, and losing `rmc:refresh` or `tf1:refresh` means entering an RMC BFM Play or TF1+ code again.
canalplus.com keeps nothing: each play asks for a new anonymous token.

| Key | Value | Lifetime | Why |
| --- | --- | --- | --- |
| `dm:master:<video>` | The master `stream-url` checked | 120 s, memory | `filter` prefers it when the relay's copy has a shorter ladder |
| `dm:ladder:<video>` | Tallest variant seen, in lines | 1 day (1 h when the ladder fell short), on disk | When to stop asking for a fuller ladder |
| `ftv:live:<si_id>` | The signed France TV master, live or replay | 300 s, memory | Zapping back skips k7 and hdfauth |
| `ftv:replays:<page>` | The trimmed replay listing of one france.tv page | 6 h, on disk | 32 pages of up to 2.7 MB each |
| `arte:listing` | The trimmed arte.tv listing of six pages | 6 h (10 min when partial), on disk | Six pages of up to 550 KB |
| `rmc:listing` | The trimmed RMC BFM Play listing of eight channels | 6 h (10 min when partial), on disk | 19 requests, about 370 KB kept |
| `m6:listing` | The trimmed M6+ replay listing of the four channel pages | 6 h (10 min when partial), on disk | Twelve layout pages, about 3 MB |
| `novo19:listing` | The trimmed Novo19 listing of its catalogue rails | 6 h (10 min when partial), on disk | Twelve requests |
| `novo19:session` | Red Bee Media's anonymous session token | 1 day, on disk | Every video needs one; it lasts 30 days |
| `dmsites:listing` | The trimmed listing of the five channels' programmes | 6 h (10 min when partial), on disk | About 20 requests to rebuild |
| `tv5:listing` | The trimmed TV5Monde Plus listing for France | 6 h (10 min when partial), on disk | 14 pages, 10.8 MB |
| `tv5:session` | TV5Monde Plus's anonymous Red Bee session token | 7 days (valid 30), on disk | One call |
| `tf1:listing` | The trimmed TF1+ replay listing of six channel pages | 6 h (10 min when partial), on disk | Six pages of up to 2.7 MB |
| `ftv:country` | The country France TV sees | 6 h, memory | k7 wants it on every call |
| `bfm:<path>` | The master named by a BFM page | 1 day, on disk | The masters are static; the pages are heavy |
| `m6:device` | The device id Antenne registers with M6+ | No expiry, on disk | The pairing belongs to it |
| `m6:account` | The M6+ account the device is paired with | No expiry, on disk | Until the viewer removes the pairing |
| `m6:code` | The pairing code shown to the viewer | 300 s, on disk | Asked about on each try; still found after a restart |
| `m6:token` | The box token | Until a minute before it expires (about 29 min), memory | Saves a pairing check and a token per play |
| `rmc:refresh` | The RMC BFM Play refresh token | No expiry, on disk | Until the viewer signs the TV out or it expires |
| `rmc:code` | The device code, the code shown to the viewer and the polling interval | What the service says (900 s), on disk | Asked about on each try; still found after a restart |
| `rmc:token` | The access token | Until a minute before it expires (59 min), memory | Saves a renewal per play |
| `tf1:refresh` | The TF1+ TV refresh token, replaced on each renewal | No expiry, on disk | Until the viewer disconnects the TV or it expires |
| `tf1:code` | The device code, the code shown to the viewer, the polling interval and the sign-in's funnel id | What the service says (300 s), on disk | Asked about on each try; still found after a restart |
| `tf1:token` | The TV access token | Until a minute before it expires (11 h 59 min), memory | Saves a renewal per play |

## Sources

- [src/lib.rs](../../src/lib.rs)
- [src/wasm.rs](../../src/wasm.rs)
- [src/model.rs](../../src/model.rs)
- [src/arte.rs](../../src/arte.rs)
- [src/m6replay.rs](../../src/m6replay.rs)
- [src/novo19.rs](../../src/novo19.rs)
- [src/dmsites.rs](../../src/dmsites.rs)
- [src/tv5monde.rs](../../src/tv5monde.rs)
- [src/tf1replay.rs](../../src/tf1replay.rs)
- [src/replays.rs](../../src/replays.rs)
- [src/rmcreplay.rs](../../src/rmcreplay.rs)
- [src/host.rs](../../src/host.rs)
- [src/tf1plus.rs](../../src/tf1plus.rs)
- [src/provider.rs](../../src/provider.rs)
- [src/testing.rs](../../src/testing.rs)
