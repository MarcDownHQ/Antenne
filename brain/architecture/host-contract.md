# The host contract

The contract is Nightglass's `contract/wit/provider.wit` (package `nightglass:provider@0.6.2`, world `provider`), taken
through the `nightglass-plugin` crate at the `contract-v0.6.2` tag (`Cargo.toml`). Antenne exports
the optional `progressive`, `filter` and `license` interfaces in `src/wasm.rs`. Nightglass
0.7.0 is the first release that loads a 0.6.0 plugin; Nightglass 0.6.0 binds contract 0.5.0 only.

## Exports

| Export | Antenne |
| --- | --- |
| `describe` | Id `antenne`, name "Antenne", no fields, `resolves-streams: true`, one preset ("French live TV") with an empty config |
| `progressive.load-live` | The local channel list, guide URL and eight service names, before any network request |
| `progressive.load-batch` | Movies and series for one service by index in `provider::SERVICES` |
| `load-catalog` | The compiled-in channels, each with its `epg-id` when the guide covers it, and xmltvfr.fr's guide as `epg-url`, then the France TV, arte.tv, RMC BFM Play, M6+, Novo19, TV5Monde Plus, TF1+ and Dailymotion replays as series and movies (see [replays](../features/replays.md), [arte](../features/arte.md), [rmc-replays](../features/rmc-replays.md), [m6replay](../features/m6replay.md), [novo19](../features/novo19.md), [tv5monde](../features/tv5monde.md), [tf1-replay](../features/tf1-replay.md), [dmsites](../features/dmsites.md)) |
| `stream-url` | Resolves the channel's live now (see the features); `action-required` while M6+, RMC BFM Play or TF1+ waits for its sign-in code |
| `catchup-url` | The live's last hours cut to the programme, for the eleven channels with a `catchup-window`: ten France TV lives (see [France TV](../features/france-tv.md)) and CStar (see [canalplus.com](../features/canalplus.md)) |
| `episodes` | The broadcasts of a France TV or TV5Monde Plus programme (`tv5:` ids), or the videos of an arte.tv series (`arte:` ids), an RMC BFM Play programme (`rmc:fip:` and `rmc:default:` ids), an M6+ programme (`m6:` ids), a Novo19 one (`novo19:` ids), a channel's programme on Dailymotion (`dm:` ids) or the free replays of a TF1+ programme (`tf1:<channel>/<programme>`) |
| `movie-url`, `episode-url` | Resolves the replay the `stream` names: an arte.tv programme (`arte:<programId>`) from its player config, an RMC BFM Play video (`rmc:<id>`) as an RMC BFM Play live, an M6+ video (`m6:clip_<n>`, or a movie's `m6:<id>`) as Widevine DASH, `action-required` until M6+ is paired, a Novo19 video (`novo19:<asset>`) from Red Bee's entitlement (clear HLS, or Widevine DASH with `drm`), a TV5Monde Plus video (`tv5:<assetId>`) as Widevine DASH from its play answer, a TF1+ replay (`tf1:<uuid>`, or a film's `tf1:<channel>/<programme>`) from mediainfo as Widevine DASH, a Dailymotion video (`dm:<id>`, or a T18 page `dm:t18:<path>`) like a live but without the filter, otherwise the France TV `si_id`, like a live |
| `filter` | Cuts Dailymotion masters to one encoder, France TV catch-up playlists and CStar's catch-up manifest to their programme; everything else unchanged |
| `license` | Sends the CDM's message of a protected playback to its license server and returns the license bytes: M6+ and RMC BFM Play to DRMtoday, CStar to canal+, Novo19 and TV5Monde Plus to Red Bee Media, a TF1+ replay to its signed `acquire` address as is; the context's `service` picks which |

## Imports

- `http.send`: http(s) only, made by the app. Any status is a response; only a failed connection is an error.
  Redirects are followed. A request with `browser` is sent with that browser's TLS and HTTP/2 handshake (wreq,
  BoringSSL); without it, by the app's own client (reqwest, HTTP/2 by ALPN). The plugin cannot choose HTTP/1.1.
- `storage.get/set/delete`: text values, optional time to live in seconds, optionally kept on disk. Keys are at
  most 256 bytes, values 1 MiB, 16 MiB in all. Shared by every source of the plugin.
- `log.log`: unused so far; errors go back to the app, which shows and logs them.

## The relay and its filter

A `playback` with a `relay` makes the player open a 127.0.0.1 address: the app fetches the stream itself, with the
playback's headers and the requested handshake, and rewrites HLS playlists so every playlist, segment and key comes
back through it. With `relay.filter`, every 2xx answer (segments included) goes whole through the `filter` interface
before the player gets it. A non-2xx answer is passed to the player as is, unfiltered and not retried.

## Protected channels

A channel with `protected` is greyed out in Nightglass until the viewer turns on protected content, which downloads
Google's Widevine CDM; no plugin can download or reach it. Its playback carries `drm` (key system, manifest type, an
optional service certificate and `pssh`, and a `context` string the app hands back untouched). Nightglass always
relays it: it fetches the manifest, gets the keys by calling `license` with each CDM message (`request`, `renewal`,
`release` or `certificate`), the playback's `url` and its `context`, and serves the player a clear stream. The plugin
does the license HTTP exchange itself, in whatever shape the service wants.

## Prompts

`action-required` carries a message, an http(s) address, a code and `retry-in` (2 to 3600 s). Nightglass shows it and
asks again for a source's catalog; at play time it shows the prompt as a notice for 15 s and the viewer plays the
channel again once done.

## Limits

- Each call runs in a fresh instance with 256 MB of memory; `describe` has 10 s, `filter` and `license` 30 s, the
  rest 5 min.
- An HTTP answer is at most 128 MB.
- Stream addresses must be network schemes (http, https, rtmp, rtsp, rtp, udp, srt, mms); a channel with any other
  `stream` is dropped from the catalog. Logos must be http(s).

## Sources

- [Cargo.toml](../../Cargo.toml) (the contract version)
- [src/wasm.rs](../../src/wasm.rs)
- [src/provider.rs](../../src/provider.rs)
- [src/m6plus.rs](../../src/m6plus.rs)
- [src/rmc.rs](../../src/rmc.rs)
