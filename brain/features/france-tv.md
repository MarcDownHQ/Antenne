# France Télévisions lives

France 2 to 5, franceinfo:, Arte, LCP, the 25 France 3 editions, the france.tv channels (Sport, Docs, Séries, La
chaîne des Maternelles), the partners (TV5Monde, France 24, INA, Mieux) and Nouvelle-Calédonie La 1ère. Each entry
carries its broadcast id (`si_id`, a UUID), compiled in: the ids were stable across calls.

## Resolving

`francetv::resolve`, at play time:

1. A signed master kept from a play in the last 300 s (`ftv:live:<si_id>`) is played again without asking.
2. The viewer's country: kept for 6 h (`ftv:country`), else asked of France TV's geolocation; France when that
   fails.
3. The k7 descriptor, with a browser UA, `os=ios` for HLS. An error object (`message`) is told as is, whatever the
   status: that is how k7 refuses a viewer outside the rights area (HTTP 422, code 2009). `video.drm: true` is
   refused; a format other than `hls` is refused.
4. The signature: the token endpoint is `video.token` when it is a string, `video.token.akamai` when it is an
   object, `https://hdfauth.ftven.fr/esi/TA` when there is neither. The answer is JSON `{"url"}` or the bare
   address.
5. The signed master is kept for 300 s and played directly: no relay, no headers.

## How long a signature lasts

The signed master carries two tokens: one in its path, valid 6 hours, and the `hdnea` query, valid 10 minutes. The
master itself is refused once the query has expired, but the variants and segments it names keep playing on the path
token. So a playback lasts hours, while a signed master is only reused for 5 minutes, half its 10.

## Catch-up

Ten lives keep the last 4 hours in their playlists, with one `PROGRAM-DATE-TIME` at the head, 7.68 s segments and no
splice: France 2, 3, 4 and 5, franceinfo, LCP, Arte, TV5Monde, Mieux and France 24 (`catchup::CHANNELS`, observed on
2026-12-05; on 2026-12-18 TV5Monde showed one `EXT-X-DISCONTINUITY` followed by its own `PROGRAM-DATE-TIME`, which
the cut dates again from). CStar's catch-up, from an 8-hour DASH window, is in [canalplus.md](canalplus.md). Their catalog entries carry `catchup-window: 14400`, so Nightglass offers "Replay" and "Watch from the
start" on their past programmes in the guide. The France 3 editions and the france.tv channels keep about a minute;
France TV Sport and INA keep 4 hours but splice in ads (`EXT-X-DISCONTINUITY`), which would shift the clock, so they
are left out. France TV honours no time-range parameter.

`catchup-url` refuses a channel not in the list, a programme not started yet, and one that started before the
channel's window (4 hours here). Otherwise it resolves the live as usual and returns its signed master with
`antenne_window=<start>-<end>` appended (the service ignores it), through a relay with the filter on:

1. `filter` on the master makes every playlist it names (variants, audio, subtitles) absolute and marked, since the
   relay resolves relative ones against an address whose query it keeps only for the master.
2. `filter` on a marked media playlist keeps the segments overlapping the window, renumbers the media sequence, dates
   the first kept segment, and, once the programme has ended and the playlist reaches its end, closes it as a VOD
   (`PLAYLIST-TYPE:VOD`, `ENDLIST`). A programme still on gets `EXT-X-START:TIME-OFFSET=0` and stays open, growing as
   the relay asks again.
3. Segments and anything unmarked pass through untouched.

The subtitle playlists (WebVTT) carry the same `PROGRAM-DATE-TIME` head and 7.68 s grid as the video and audio
(observed 2026-12-09), so they are cut to the same window.

The cut is as good as the guide's times: a programme starting late in the guide's eyes starts late here too.

## Sources

- [src/francetv.rs](../../src/francetv.rs)
- [src/catchup.rs](../../src/catchup.rs)
- [tests/fixtures/ftv-live-master-france-2.m3u8](../../tests/fixtures/ftv-live-master-france-2.m3u8)
- [tests/fixtures/ftv-live-variant-france-2.m3u8](../../tests/fixtures/ftv-live-variant-france-2.m3u8)
- [tests/fixtures/ftv-k7-france-2.json](../../tests/fixtures/ftv-k7-france-2.json)
- [tests/fixtures/ftv-k7-geo-refused.json](../../tests/fixtures/ftv-k7-geo-refused.json)
- [tests/fixtures/ftv-hdfauth.json](../../tests/fixtures/ftv-hdfauth.json)
