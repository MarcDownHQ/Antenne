# M6+ replays

The programmes of M6, W9, 6ter and Gulli as Nightglass series and movies, grouped by channel (`src/m6replay.rs`).
Browsing needs no account; playing needs the M6+ pairing of the lives ([m6plus.md](m6plus.md)), and every video is
Widevine DASH.

## The listing

`m6replay::listing` gets an anonymous box token (`m6plus::anonymous_token`: the signed `getJwt` with the device id
and no account), then reads the TV layout of the four channel pages (`layout.6cloud.fr/.../service/<m6replay|
w9replay|6terreplay|gulli>/layout`), each page of rows in turn (`blockPage`, six at most) with three pages of tiles a
row (`nbPages=3`), until `pagination.nextPage` is null. Every tile whose target is a `program` counts once, by its
id, when it has a title and a channel icon:

- the channel is the tile's `service-icon` picto: `m6replay` M6, `w9replay` W9, `6terreplay` 6ter, `gulli` Gulli,
  `6play` M6+ (the M6+ originals). A channel page also promotes the others' programmes; they land in their own group.
  The ranking tiles ("Top 2 - M6+") have neither a title nor an icon and are left out;
- a tile whose `extraDetails` has a `Film...` or `Téléfilm` part is a movie, anything else a series (documentaries
  and magazines included). A film that comes as several free videos ("Triple je" as `Partie 1` and `Partie 2`,
  observed 2026-12-09) is a series instead, so each part can be played: one call per film, asking for two videos;
- a tile whose id is not digits is left out;
- the poster is the tile's image at `images-fio.6play.fr/v2/images/<id>/raw` (the sized variants need a hash).

On 2026-12-09 that was 12 requests, 2.6 s, 341 programmes (254 series, 87 movies: M6 108 + 43, Gulli 88 + 15,
W9 38 + 20, 6ter 13 + 9, M6+ 7 series), kept as 47 KB under `m6:listing` on disk for 6 hours, or 10 minutes when a
page did not answer. Without a token or any page, nothing is kept and M6+ adds nothing to the catalog. The channel
pages are editorial: a programme M6+ does not feature is not listed.

Ids carry an `m6:` prefix: `m6:<program id>` for a series or a movie, `m6:clip_<n>` for an episode.

## Episodes

`m6replay::episodes` reads the programme's videos from the TV middleware (`programs/<id>/videos?csa=6`, 100 a page,
five pages at most), no token needed. Only full videos (`type` `vi`) that are free count: a video with
`freemium_products` or `purchasable` is left out. A title `S<n> E<m> - <title>` gives the season, the number and the
title; when every video has one they are sorted by season and number (the middleware lists them out of order),
otherwise M6+'s order stands, newest first (a magazine like Patron incognito). The thumbnail is the video's
`display_image`, the date its `publication_date` (Paris time, read as UTC+1).

## Playing

`m6replay::resolve`:

1. A movie (`m6:<program id>`) plays its first free full video.
2. The video with its clips (`videos/clip_<n>?with=clips`): a paid one is an error, before any pairing is asked.
3. The session, as for the lives: without a pairing, the same `action-required` prompt with the M6+ code. Antenne takes
   the `usp_dashcenc_h264` asset marked `hd` (up to 1080p), else any of that type. Its `full_physical_path` is a signed
   CDN address valid about 10 hours, no header needed.
4. The license token: DRMtoday's upfront token for `videos/clip_<n>` instead of the live's `live/dashcenc_<code>`.
5. The playback: the manifest, `drm` with Widevine, DASH, no certificate, no `pssh`, and a context of
   `{"video", "token"}`, which `m6plus::license` relays as for a live (a refused message gets a fresh token for the
   video).

## What plays

Verified live on 2026-12-09: the listing, every episode list tried (Lost's 121 across two pages, Patron incognito,
a TV film), the manifest of a video (static DASH, `cenc`, Widevine and PlayReady), and DRMtoday answering a bad
message with 400 `10001` and a certificate request with a license. The pairing prompt comes back for an unpaired
play. **Not verified**: a license for a replay key and the picture, which need the paired account and Nightglass
with Google's CDM; the DRM policy is the lives' (SD without hardware security, HD needing it). No paid video was
seen in the channel pages, so the subscription filter is untested against a real one.

## Sources

- [src/m6replay.rs](../../src/m6replay.rs)
- [services.md, M6+](../architecture/services.md#m6)
