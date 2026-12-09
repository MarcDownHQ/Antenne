# Novo19 replays

Novo19's own catalogue (novo19.ouest-france.fr, run on Red Bee Media) as Nightglass series and movies, in the group
"Novo19" (`src/novo19.rs`). No account. Some videos are clear HLS (36 of the 172 movies on 2026-12-09); the others
are Widevine DASH, licensed through the `license` export. Novo19's live stays the clear one from TF1+
([tf1plus.md](tf1plus.md)).

## The listing

`novo19::listing` reads two pages of the site's backend (`novo19-bff.ouest-france.fr/.../pages/by-path/<page>`):
`categories` (documentaries and magazines, series, entertainment, films, podcasts, Brut's selection) and `sport`.
A page shows the first ten tiles of a rail, so each `CAROUSEL` rail is read whole from its "see more" mosaic
(`BFF%7Crail-see-more,rail,<page>,<rail id>/sections/mosaic/tiles`), each rail once. Every tile counts once, by its
`source.id` (a Red Bee asset id):

- `source.type` `TV_SHOW` becomes a series;
- `MOVIE` becomes a movie: films, documentaries, single programmes;
- `PODCAST` (audio), `COLLECTION` (links to other pages) and loose `EPISODE` tiles are left out.

The name is the tile's title, the poster its `thumbnail`, the plot its `description`, the duration its `duration`.
Tiles carry no expiry. The trimmed listing (234 entries on 2026-12-09: 172 movies, 62 series, about 200 KB, from 12
requests in about 3 s) is kept 6 hours under `novo19:listing` on disk, or 10 minutes when a page or rail did not
answer. When nothing answers, nothing is kept and Novo19 adds nothing to the catalog.

Ids carry a `novo19:` prefix (`novo19:OF-00000778-00-0000_565BFFb`, `novo19:ma-vie-dans-3m2_565BFFb`).

## Episodes

`novo19::episodes` reads the series' details page by its asset id (`by-path/details/<id>`); a page whose
`content.type` is not `SERIE` is not a series. Each rail but `reco` (the recommendations) is a season ("Saison 2", or
"Les épisodes" for a series without seasons), read whole from its own mosaic
(`BFF%7Cseason-see-more,serie,<series id>,<rail id>/sections/mosaic/tiles`): the details page's season rail stops at
ten. Only `EPISODE` tiles count. Every subtitle is `S<season>E<episode>`, which gives the numbers; the episodes are
sorted by season then episode, oldest first (the site lists the newest season and episode first). Seasons out of
their rights window stay listed with no tile (FBI : Portés disparus showed seasons 1 to 6 with only season 5 filled,
2026-12-09) and bring nothing. A season that does not answer fails the series.

## Playing

`novo19::resolve` needs a Red Bee anonymous session: a POST to Exposure's `auth/anonymous` with a random device id,
whose `sessionToken` is kept a day under `novo19:session` on disk (Red Bee gives it 30 days). The entitlement
(`entitlement/<asset>/play`, `Authorization: Bearer <session>`) lists the formats; a 401 drops the kept session and
asks once more with a new one.

- An HLS format without `drm` is played directly: clear fMP4 HLS, up to 1080p, one AAC rendition.
- Otherwise the DASH format whose `drm` names `com.widevine.alpha` is played with `drm`: the manifest, no certificate
  or PSSH (the manifest carries them), and in the context the service `novo19`, the asset and the license URL, which
  carries a play token (`ls_session`) valid an hour.

`novo19::license` posts the CDM's message as is (`application/octet-stream`) to that URL, only if it is Red Bee's
Widevine license URL for this business unit, and returns the answer's body. A 400, 401 or 403 (a refused play token: the
token lives an hour) gets a fresh entitlement and one more try, unless the message says the challenge itself could not
be read (`SIGNED_MESSAGE_PARSE_ERROR`); a video that comes back clear is an error asking to play it again. Any other
refusal is an error carrying Red Bee's `message`.

## What plays

- **Checked live on 2026-12-09**: the listing (62 series, 172 movies), every series tried listed its episodes; the
  smoke check played C Jamy and Les explorations de Flo (clear HLS, 5 variants, segments reachable) and Enquête
  Chrono and FBI : Portés disparus (Widevine DASH, manifest reachable with its Widevine `ContentProtection`). Of the
  172 movies, 36 are clear and 136 Widevine; none was refused to an anonymous session from France.
- **The license server** answers a bogus challenge with 403 `SIGNED_MESSAGE_PARSE_ERROR`, a service certificate request
  with 200 (702 bytes), a forged play token with 400 "Invalid play token".
- **Not verified**: a Widevine video actually playing, which needs Nightglass with a CDM; what the license server says
  to an expired play token (a forged one gets 400; 401 and 403 are retried too); access from outside France.

## Sources

- [src/novo19.rs](../../src/novo19.rs)
- [services.md, Novo19](../architecture/services.md#novo19)
